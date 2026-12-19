//! NR-13 section layout proposals for the model menus (G053 and the items that follow it).
//!
//! The user picks the exact change locally. Only a fixed prompt and a strict one-slot tool call
//! cross the model port; the change stays on this machine. It is dry-run on a same-format copy
//! that is saved and reopened, shown with its structure units in the review queue, and applied
//! once after the approval rechecks the document, its revision, the section and the source file.

use std::{ops::Range, path::PathBuf, sync::Arc};

use jueony_editor_native::{
    BackgroundParity, DocumentError, DocumentFormat, DocumentVersion, FileError, Jueony, PageBorderInclusion,
    PageBorderPages, PageGradient, PageLength, PageOrientation, SectionPageBorderPolicy, SectionPageSetup,
    view_preferences::DocumentContentFingerprint,
};

use super::{AgentEditError, AgentReviewText, document_error, preflight_document, verify_copy};

type Binding = (PathBuf, DocumentContentFingerprint);

/// Which section layout a model menu proposes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SectionLayoutKind {
    /// G053: the page border scope and header/footer inclusion of the current section.
    PageBorder,
    /// G054: a two-color gradient page background of both, odd or even pages.
    Gradient,
    /// G056: the paper, orientation and margins of a section range, the current section or all.
    PaperRange,
    /// G057: the horizontal position of the section's basic one-line master text. The text
    /// itself goes through the existing one-line master menu (A045).
    MasterPosition,
}

/// The exact change the user chose locally. It is never sent to the model.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SectionLayoutChange {
    PageBorder(SectionPageBorderPolicy),
    /// `None` paints both parities.
    Gradient(Option<BackgroundParity>, PageGradient),
    /// Zero-based sections in document order.
    PaperRange(Range<usize>, SectionPageSetup),
    MasterPosition(PageLength),
}

/// What a change reads back from a document.
#[derive(Clone, Debug, PartialEq)]
enum SectionLayoutState {
    PageBorder(SectionPageBorderPolicy),
    Gradient(Option<PageGradient>),
    /// One setup per section of the range.
    PaperRange(Vec<SectionPageSetup>),
    MasterPosition(PageLength),
}

impl SectionLayoutChange {
    pub(crate) fn kind(&self) -> SectionLayoutKind {
        match self {
            Self::PageBorder(_) => SectionLayoutKind::PageBorder,
            Self::Gradient(..) => SectionLayoutKind::Gradient,
            Self::PaperRange(..) => SectionLayoutKind::PaperRange,
            Self::MasterPosition(_) => SectionLayoutKind::MasterPosition,
        }
    }

    /// Reads what the change sets. A range change reads its own sections, not `section`.
    fn read(&self, editor: &Jueony, version: DocumentVersion, section: usize) -> Result<SectionLayoutState, DocumentError> {
        Ok(match self {
            Self::PageBorder(_) => SectionLayoutState::PageBorder(editor.section_page_border_policy(version, section)?),
            Self::Gradient(parity, _) => SectionLayoutState::Gradient(editor.section_page_gradient(version, section, *parity)?),
            Self::PaperRange(range, _) => SectionLayoutState::PaperRange(
                range.clone().map(|index| editor.section_page_setup(version, index)).collect::<Result<_, _>>()?,
            ),
            Self::MasterPosition(_) => SectionLayoutState::MasterPosition(editor.section_master_position(version, section)?),
        })
    }

    fn expected(&self) -> SectionLayoutState {
        match self {
            Self::PageBorder(policy) => SectionLayoutState::PageBorder(*policy),
            Self::Gradient(_, gradient) => SectionLayoutState::Gradient(Some(*gradient)),
            Self::PaperRange(range, setup) => SectionLayoutState::PaperRange(vec![*setup; range.len()]),
            Self::MasterPosition(position) => SectionLayoutState::MasterPosition(*position),
        }
    }

    /// Makes the change as one undoable edit.
    fn apply(&self, editor: &mut Jueony, version: DocumentVersion, section: usize) -> Result<DocumentVersion, DocumentError> {
        match self {
            Self::PageBorder(policy) => editor.set_section_page_border_policy(version, section, *policy),
            Self::Gradient(parity, gradient) => editor.set_section_page_gradient(version, section, *parity, *gradient),
            Self::PaperRange(range, setup) => editor.set_section_range_page_setup(version, range.clone(), *setup),
            Self::MasterPosition(position) => editor.set_section_master_position(version, section, *position),
        }
    }

    /// The paper of every section a range change must leave alone; empty for the other kinds.
    fn other_sections(&self, editor: &Jueony, version: DocumentVersion) -> Result<Vec<SectionPageSetup>, DocumentError> {
        let Self::PaperRange(range, _) = self else { return Ok(Vec::new()) };
        let mut setups = Vec::new();
        for index in 0.. {
            if range.contains(&index) {
                continue;
            }
            match editor.section_page_setup(version, index) {
                Ok(setup) => setups.push(setup),
                Err(DocumentError::InvalidRange) => return Ok(setups),
                Err(error) => return Err(error),
            }
        }
        unreachable!()
    }

    /// The pages a gradient paints, as written in the approval text.
    fn scope(&self) -> &'static str {
        match self {
            Self::Gradient(Some(BackgroundParity::Odd), _) => "홀수 쪽",
            Self::Gradient(Some(BackgroundParity::Even), _) => "짝수 쪽",
            _ => "양쪽",
        }
    }
}

pub(crate) struct SectionLayoutTarget {
    pub(crate) tab: Option<u64>,
    pub(crate) review: SectionLayoutReview,
}

pub(crate) struct SectionLayoutReview {
    owner: Arc<()>,
    binding: Binding,
    format: DocumentFormat,
    version: DocumentVersion,
    section: usize,
    change: SectionLayoutChange,
    before: SectionLayoutState,
}

impl SectionLayoutReview {
    /// Captures `change` for `section` of a file-bound document. A change that keeps the current
    /// value is refused.
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, section: usize, change: SectionLayoutChange,
    ) -> Result<Self, AgentEditError> {
        let before = change.read(editor, version, section).map_err(document_error)?;
        if before == change.expected() {
            return Err(AgentEditError::InvalidRange);
        }
        let binding = source(editor, version)?;
        let format = match binding.0.extension().and_then(|value| value.to_str()) {
            Some(ext) if ext.eq_ignore_ascii_case("hwp") => DocumentFormat::Hwp,
            Some(ext) if ext.eq_ignore_ascii_case("hwpx") => DocumentFormat::Hwpx,
            _ => return Err(AgentEditError::SourceUnavailable),
        };
        Ok(Self { owner: editor.review_identity(), binding, format, version, section, change, before })
    }

    pub(crate) fn kind(&self) -> SectionLayoutKind {
        self.change.kind()
    }

    /// The fixed prompt of this kind. It carries none of the chosen values.
    pub(crate) fn prompt(&self) -> &'static str {
        use jueony_editor_native::model_runtime::OpenAiResponses;
        match self.kind() {
            SectionLayoutKind::PageBorder => OpenAiResponses::SECTION_PAGE_BORDER_PROMPT,
            SectionLayoutKind::Gradient => OpenAiResponses::SECTION_GRADIENT_PROMPT,
            SectionLayoutKind::PaperRange => OpenAiResponses::SECTION_PAPER_RANGE_PROMPT,
            SectionLayoutKind::MasterPosition => OpenAiResponses::MASTER_POSITION_PROMPT,
        }
    }

    /// Whether applying changes page sizes, so the view must lay the pages out again.
    pub(crate) fn changes_paper(&self) -> bool {
        self.kind() == SectionLayoutKind::PaperRange
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// Each value of the section that changes, for the structure list of the review queue.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    pub(crate) fn structure_kind(&self) -> crate::review_structure::StructureKind {
        use crate::review_structure::StructureKind;
        match self.kind() {
            SectionLayoutKind::PageBorder | SectionLayoutKind::Gradient | SectionLayoutKind::PaperRange => StructureKind::Section,
            SectionLayoutKind::MasterPosition => StructureKind::MasterPage,
        }
    }

    /// Writes the approval text field by field and places a unit at each changed field.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureUnit};
        let kind = self.structure_kind();
        let mut text = ReviewTextBuilder::default();
        let old = fields(&self.before, &self.change, self.section);
        let new = fields(&self.change.expected(), &self.change, self.section);
        for ((separator, name, before), (_, _, after)) in old.into_iter().zip(new) {
            text.both(&separator);
            if before != after {
                text.unit(StructureUnit::replace(kind, &name, &before, &after));
            }
            text.sides(&before, &after);
        }
        text.finish()
    }

    /// Refuses another editor, document, revision or section, a changed value and a changed
    /// source file.
    pub(crate) fn check(
        &self, editor: &Jueony, current: DocumentVersion, section: usize,
    ) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) || self.version.document != current.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.version != current {
            return Err(AgentEditError::StaleRevision);
        }
        if self.section != section || self.change.read(editor, current, section).map_err(document_error)? != self.before {
            return Err(AgentEditError::ChangedContext);
        }
        if source(editor, current)? != self.binding {
            return Err(AgentEditError::SourceChanged);
        }
        Ok(())
    }

    /// Dry-runs the change on a same-format copy, saves it, reopens it and compares the value
    /// and every page. The document, its history and its file stay as they are.
    pub(crate) fn preflight(&self, editor: &Jueony) -> Result<(), AgentEditError> {
        let section = self.section;
        preflight_document(editor, self.version, self.format, |copy, before| {
            let others = self.change.other_sections(copy, before).map_err(document_error)?;
            let edited = self.change.apply(copy, before, section).map_err(document_error)?;
            if edited == before
                || self.change.read(copy, edited, section).map_err(document_error)? != self.change.expected()
                || self.change.other_sections(copy, edited).map_err(document_error)? != others
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(edited)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, old, after, reopened| {
            verify_copy(before, old, after, reopened)?;
            if self.change.read(before, old, section).ok() != self.change.read(after, reopened, section).ok()
                || self.change.other_sections(before, old).ok() != self.change.other_sections(after, reopened).ok()
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })
    }

    /// Rechecks the approval and makes the change as one undoable edit of `current`.
    pub(crate) fn apply(
        &self, editor: &mut Jueony, current: DocumentVersion, section: usize,
    ) -> Result<DocumentVersion, AgentEditError> {
        self.check(editor, current, section)?;
        self.change.apply(editor, current, section).map_err(document_error)
    }
}

/// The written fields of a state: the text before each, its name in the structure list and its
/// value. `active` is the section a single-section change edits.
fn fields(state: &SectionLayoutState, change: &SectionLayoutChange, active: usize) -> Vec<(String, String, String)> {
    let color = |[r, g, b]: [u8; 3]| format!("#{r:02X}{g:02X}{b:02X}");
    let head = |section: usize| format!("{}구역 · ", section + 1);
    let named = |section: usize, name: &str| format!("{}구역 · {name}", section + 1);
    match state {
        SectionLayoutState::Gradient(gradient) => {
            let value = gradient.map_or_else(|| "그러데이션 없음".to_owned(),
                |gradient| format!("{} → {} · {}도", color(gradient.start), color(gradient.end), gradient.angle));
            vec![(head(active), named(active, "두 색 그러데이션"), format!("{} {value}", change.scope()))]
        }
        SectionLayoutState::MasterPosition(position) => vec![(
            head(active), named(active, "바탕쪽 가로 위치"), format!("바탕쪽 가로 위치 {} HWPUNIT", position.0),
        )],
        SectionLayoutState::PaperRange(setups) => {
            let sections = match change {
                SectionLayoutChange::PaperRange(range, _) => range.clone(),
                _ => 0..0,
            };
            let mut written = Vec::new();
            for (position, (section, setup)) in sections.zip(setups).enumerate() {
                for (field, (separator, name, value)) in paper_fields(*setup).into_iter().enumerate() {
                    let separator = match (position, field) {
                        (0, 0) => head(section),
                        (_, 0) => format!("\n{}", head(section)),
                        _ => separator.to_owned(),
                    };
                    written.push((separator, named(section, name), value));
                }
            }
            written
        }
        SectionLayoutState::PageBorder(policy) => {
            let pages = match policy.pages {
                PageBorderPages::All => "모든 쪽",
                PageBorderPages::FirstOnly => "첫 쪽만",
                PageBorderPages::ExceptFirst => "첫 쪽 제외",
            };
            let slot = |inclusion: PageBorderInclusion| match (inclusion.header, inclusion.footer) {
                (false, false) => "머리말·꼬리말 제외",
                (true, false) => "머리말 포함",
                (false, true) => "꼬리말 포함",
                (true, true) => "머리말·꼬리말 포함",
            };
            vec![
                (head(active), named(active, "쪽 테두리 표시"), format!("쪽 테두리 {pages}")),
                ("\n".to_owned(), named(active, "양쪽 테두리"), format!("양쪽 {}", slot(policy.both))),
                (" · ".to_owned(), named(active, "홀수 쪽 테두리"), format!("홀수 쪽 {}", slot(policy.odd))),
                (" · ".to_owned(), named(active, "짝수 쪽 테두리"), format!("짝수 쪽 {}", slot(policy.even))),
            ]
        }
    }
}

/// The paper, orientation and margin fields of one section, as the A034 paper review writes them.
fn paper_fields(setup: SectionPageSetup) -> [(&'static str, &'static str, String); 9] {
    let margins = setup.margins;
    [
        ("", "용지 크기", format!("{} × {} HWPUNIT", setup.paper_width.0, setup.paper_height.0)),
        (" · ", "용지 방향", match setup.orientation {
            PageOrientation::Portrait => "세로",
            PageOrientation::Landscape => "가로",
        }.to_owned()),
        ("\n", "여백", format!("왼쪽 {}", margins.left.0)),
        (" · ", "여백", format!("오른쪽 {}", margins.right.0)),
        (" · ", "여백", format!("위 {}", margins.top.0)),
        (" · ", "여백", format!("아래 {}", margins.bottom.0)),
        ("\n", "여백", format!("머리말 {}", margins.header.0)),
        (" · ", "여백", format!("꼬리말 {}", margins.footer.0)),
        (" · ", "여백", format!("제본 {} HWPUNIT", margins.gutter.0)),
    ]
}

fn source(editor: &Jueony, version: DocumentVersion) -> Result<Binding, AgentEditError> {
    editor.view_source(version).map_err(|error| match error {
        FileError::ExternalChange | FileError::NotFound => AgentEditError::SourceChanged,
        _ => AgentEditError::SourceUnavailable,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::model_runtime::{
        ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection, NetworkConsent,
        OPENAI_BOOKMARK_MODEL, StrictTool, StrictToolPort,
    };
    use jueony_editor_native::{PageLength, Paragraph, TextPosition, open};
    use std::sync::Mutex;
    use std::time::Duration;

    type Call = (String, String, serde_json::Value);

    /// A strict tool port that gives one scripted reply and records what reached it.
    struct ScriptedPort {
        calls: Mutex<Vec<Call>>,
        reply: Mutex<Option<String>>,
    }

    impl StrictToolPort for ScriptedPort {
        fn call_strict_tool(
            &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
            _: &ApiKey, _: &Cancellation, _: Duration,
        ) -> Result<String, ModelFailure> {
            assert!(references.is_none());
            assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
            self.calls.lock().unwrap().push((request.prompt.to_owned(), tool.name.to_owned(), tool.parameters));
            self.reply.lock().unwrap().take().ok_or(ModelFailure::InvalidResponse)
        }
    }

    /// Sends `target` through the port router's strict edit entry with an injected port.
    pub(super) fn propose(target: SectionLayoutTarget, reply: &str) -> (Result<SectionLayoutTarget, ModelFailure>, Vec<Call>) {
        use crate::model_job::{ModelJob, ModelOutput, OpenAiEditRequest};
        let port = Arc::new(ScriptedPort { calls: Mutex::new(Vec::new()), reply: Mutex::new(Some(reply.to_owned())) });
        let request = OpenAiEditRequest::SectionLayout(target);
        let prompt = request.prompt().to_owned();
        let model = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
        let consent = NetworkConsent::from_user_approval(&model);
        let key = Arc::new(ApiKey::new("synthetic-key".into()).unwrap());
        let job = ModelJob::spawn_openai_edit_with(port.clone(), request, model, prompt, consent, key, None).unwrap();
        let output = match job.finish().unwrap() {
            Ok(ModelOutput::OpenAiSectionLayout(target)) => Ok(target),
            Ok(_) => panic!("a section layout request returned another output"),
            Err(error) => Err(error),
        };
        let calls = std::mem::take(&mut *port.calls.lock().unwrap());
        (output, calls)
    }

    /// A two-section document `seed` builds, written to disk as `format` and opened from the file.
    pub(super) fn on_disk(
        format: DocumentFormat, scratch: &std::path::Path, name: &str, seed: fn(&mut Jueony) -> DocumentVersion,
    ) -> (Jueony, DocumentVersion, PathBuf, Vec<u8>) {
        let mut author = open();
        let document = seed(&mut author);
        let bytes = author.encode_document(document, format).unwrap();
        let input = scratch.join(match format {
            DocumentFormat::Hwp => format!("{name}.hwp"),
            DocumentFormat::Hwpx => format!("{name}.hwpx"),
        });
        std::fs::write(&input, &bytes).unwrap();
        let mut editor = open();
        let version = editor.open_file(input.clone()).unwrap();
        (editor, version, input, bytes)
    }

    /// Runs one kind from local capture to a single undoable apply in both formats:
    /// - the dry run leaves the document, its history and its file alone and the review queue
    ///   gets a structure unit;
    /// - only the fixed prompt and the one-slot `tool` reach the injected port, and a forged
    ///   reply stops the proposal;
    /// - the approval rechecks the section, the revision and the source file, applies once and
    ///   refuses to apply again;
    /// - the saved file reads back the change, `saved` checks the rest, and one Undo restores it.
    pub(super) fn exercise(
        name: &str, seed: fn(&mut Jueony) -> DocumentVersion, tool: &str,
        change: impl Fn(&Jueony, DocumentVersion) -> SectionLayoutChange,
        saved: impl Fn(&Jueony, DocumentVersion, &Jueony, DocumentVersion),
    ) {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let (mut editor, version, input, bytes) = on_disk(format, scratch.path(), name, seed);
            let chosen = change(&editor, version);
            let capture = |editor: &Jueony, version| SectionLayoutReview::capture(editor, version, 0, chosen.clone())
                .unwrap_or_else(|error| panic!("{name} {format:?}: capture: {error:?}"));
            let review = capture(&editor, version);
            assert!(!review.structure_units().is_empty(), "{name} {format:?}: the review queue gets a structure unit");
            let text = review.comparison();
            assert_ne!(text.before, text.after, "{name} {format:?}");
            review.preflight(&editor).unwrap_or_else(|error| panic!("{name} {format:?}: dry run: {error:?}"));
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{name} {format:?}");
            assert_eq!(std::fs::read(&input).unwrap(), bytes, "{name} {format:?}: the dry run leaves the file alone");
            let prompt = review.prompt();

            let (forged, calls) = propose(SectionLayoutTarget { tab: None, review }, r#"{"slot":0,"section":1}"#);
            assert!(matches!(forged, Err(ModelFailure::InvalidResponse)), "{name} {format:?}: a forged reply");
            assert_eq!(calls.len(), 1, "{name} {format:?}");
            assert_eq!((calls[0].0.as_str(), calls[0].1.as_str()), (prompt, tool), "{name} {format:?}");
            assert_eq!(calls[0].2["properties"], serde_json::json!({"slot":{"type":"integer","enum":[0]}}), "{name} {format:?}");
            assert_eq!(calls[0].2["additionalProperties"], serde_json::json!(false), "{name} {format:?}");

            let (proposed, calls) = propose(SectionLayoutTarget { tab: Some(7), review: capture(&editor, version) }, r#"{"slot":0}"#);
            assert_eq!(calls.len(), 1, "{name} {format:?}");
            let target = proposed.unwrap_or_else(|error| panic!("{name} {format:?}: proposal: {error:?}"));
            assert_eq!(target.tab, Some(7));
            let review = target.review;
            assert_eq!(review.check(&editor, version, 1), Err(AgentEditError::ChangedContext), "{name} {format:?}");
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{name} {format:?}");

            let applied = review.apply(&mut editor, version, 0)
                .unwrap_or_else(|error| panic!("{name} {format:?}: apply: {error:?}"));
            assert_eq!(applied.revision, version.revision + 1, "{name} {format:?}: one edit");
            assert_eq!(review.apply(&mut editor, applied, 0), Err(AgentEditError::StaleRevision), "{name} {format:?}");
            assert!(review.apply(&mut editor, version, 0).is_err(), "{name} {format:?}: the old revision is stale");

            let output = scratch.path().join(match format {
                DocumentFormat::Hwp => format!("{name}-applied.hwp"),
                DocumentFormat::Hwpx => format!("{name}-applied.hwpx"),
            });
            // Written beside the input so the editor stays bound to the input file.
            std::fs::write(&output, editor.encode_document(applied, format).unwrap()).unwrap();
            let mut reader = open();
            let reopened = reader.open_file(output).unwrap();
            assert_eq!(review.change.read(&reader, reopened, 0), Ok(review.change.expected()), "{name} {format:?}");
            let mut source = open();
            let original = source.open_file(input.clone()).unwrap();
            saved(&reader, reopened, &source, original);
            assert_eq!(SectionLayoutReview::capture(&reader, reopened, 0, chosen.clone()).err(),
                Some(AgentEditError::InvalidRange), "{name} {format:?}: a change that keeps the value");

            let undone = editor.undo(applied).unwrap();
            assert_eq!(review.change.read(&editor, undone, 0), Ok(review.before.clone()), "{name} {format:?}: one Undo");
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable), "{name} {format:?}");
            let again = capture(&editor, undone);
            std::fs::write(&input, b"synthetic replacement").unwrap();
            assert_eq!(again.check(&editor, undone, 0), Err(AgentEditError::SourceChanged), "{name} {format:?}");
            assert!(again.apply(&mut editor, undone, 0).is_err(), "{name} {format:?}");
            println!("{name} {format:?}: dry run, strict port, rechecks, one apply, reopen and one Undo passed");
        }
    }

    #[test]
    fn g053_agent_page_border_runs_through_an_injected_port_and_applies_once_in_both_formats() {
        fn fixture(author: &mut Jueony) -> DocumentVersion {
            author.open_document(include_bytes!("../tests/fixtures/section-default-tabs.hwpx")).unwrap()
        }
        exercise("g053", fixture, "set_section_page_border", |editor, version| {
            let mut policy = editor.section_page_border_policy(version, 0).unwrap();
            policy.pages = PageBorderPages::FirstOnly;
            policy.both = PageBorderInclusion { header: true, footer: true };
            policy.odd = PageBorderInclusion { header: true, footer: false };
            policy.even = PageBorderInclusion { header: false, footer: true };
            SectionLayoutChange::PageBorder(policy)
        }, |reader, reopened, source, original| {
            assert_eq!(reader.section_page_border_policy(reopened, 1), source.section_page_border_policy(original, 1));
            assert_eq!(reader.page_layout(reopened, 0..2), source.page_layout(original, 0..2));
        });
    }

    #[test]
    fn g054_agent_gradient_runs_through_an_injected_port_and_applies_once_in_both_formats() {
        const COMMON: PageGradient = PageGradient { start: [0x12, 0xAB, 0x34], end: [0x34, 0x90, 0xE5], angle: 90 };
        fn fixture(author: &mut Jueony) -> DocumentVersion {
            author.open_document(include_bytes!("../tests/fixtures/section-default-tabs.hwpx")).unwrap()
        }
        exercise("g054", fixture, "set_section_page_gradient", |_, _| SectionLayoutChange::Gradient(None, COMMON),
            |reader, reopened, source, original| {
                assert_eq!(reader.section_page_gradient(reopened, 1, None), source.section_page_gradient(original, 1, None));
                let pages = reader.page_layout(reopened, 0..1).unwrap();
                let paint = pages.pages[0].gradient_background.as_ref().expect("the first page is painted");
                assert_eq!(paint.stops.first().unwrap(), &(0.0, COMMON.start));
                assert_eq!(paint.stops.last().unwrap(), &(1.0, COMMON.end));
                assert_eq!(reader.page_layout(reopened, 1..2), source.page_layout(original, 1..2));
            });
    }

    /// Three one-page sections, "첫째", "둘째" and "셋째", from a new document.
    fn three_sections(author: &mut Jueony) -> DocumentVersion {
        let blank = author.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph: first, byte: 0 };
        let text = author.paste_body(blank, at, at, "첫째둘째셋째").unwrap().version;
        let split = author.insert_section_break(text, TextPosition { paragraph: first, byte: "첫째".len() }).unwrap().version;
        let second = Paragraph { section: 1, index: 0 };
        author.insert_section_break(split, TextPosition { paragraph: second, byte: "둘째".len() }).unwrap().version
    }

    #[test]
    fn g056_agent_section_range_paper_runs_through_an_injected_port_and_applies_once_in_both_formats() {
        exercise("g056", three_sections, "set_section_paper_range", |editor, version| {
            let mut setup = editor.section_page_setup(version, 0).unwrap();
            setup.orientation = PageOrientation::Landscape;
            setup.paper_width = PageLength(56693);
            setup.margins.left = PageLength(7200);
            SectionLayoutChange::PaperRange(0..2, setup)
        }, |reader, reopened, source, original| {
            let landscape = reader.section_page_setup(reopened, 0).unwrap();
            assert_eq!(reader.section_page_setup(reopened, 1), Ok(landscape));
            assert_ne!(Ok(landscape), source.section_page_setup(original, 0));
            assert_eq!(reader.section_page_setup(reopened, 2), source.section_page_setup(original, 2));
            for (index, text) in ["첫째", "둘째", "셋째"].into_iter().enumerate() {
                assert_eq!(reader.paragraph(reopened, Paragraph { section: index, index: 0 }), Ok(text));
            }
            let pages = reader.page_layout(reopened, 0..3).unwrap();
            assert_eq!(pages.total_pages, 3);
            assert_eq!(pages.pages[0].size, pages.pages[1].size);
            assert!(pages.pages[0].size.width > pages.pages[0].size.height);
            assert_eq!(reader.page_layout(reopened, 2..3), source.page_layout(original, 2..3));
        });
    }

    #[test]
    fn g057_agent_master_position_runs_through_an_injected_port_and_applies_once_in_both_formats() {
        const LINE: &str = "바탕쪽 문구";
        fn fixture(author: &mut Jueony) -> DocumentVersion {
            let blank = author.create_document().unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let at = TextPosition { paragraph, byte: 0 };
            let text = author.paste_body(blank, at, at, "첫째이웃").unwrap().version;
            let split = author.insert_section_break(text, TextPosition { paragraph, byte: "첫째".len() }).unwrap().version;
            author.set_section_master_line(split, 0, Some(LINE)).unwrap()
        }
        exercise("g057", fixture, "set_section_master_position", |_, _| SectionLayoutChange::MasterPosition(PageLength(2600)),
            |reader, reopened, source, original| {
                assert_eq!(reader.section_master_line(reopened, 0), Ok(Some(LINE.to_owned())), "the text is kept");
                assert_eq!(reader.section_master_line(reopened, 1), source.section_master_line(original, 1));
                let drawn_at = |editor: &Jueony, version| editor.page_layout(version, 0..1).unwrap().pages[0].text.iter()
                    .find(|run| run.text == LINE).map(|run| run.bounds.x).expect("the master line is drawn");
                assert!(drawn_at(reader, reopened) > drawn_at(source, original));
                // The next section has none of its own, so it goes on with this one (Hangul 2024, 12-20).
                let next = |editor: &Jueony, version| {
                    let page = editor.page_layout(version, 1..2).unwrap().pages.remove(0);
                    let line = page.text.iter().find(|run| run.text == LINE).map(|run| run.bounds.x).expect("the next section goes on with it");
                    let own: Vec<_> = page.text.into_iter().filter(|run| run.text != LINE).collect();
                    (line, own)
                };
                let (moved, body) = next(reader, reopened);
                let (before, same) = next(source, original);
                assert!(moved > before);
                assert_eq!(body, same, "its own text stays");
            });
    }
}
