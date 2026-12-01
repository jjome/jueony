use std::{path::PathBuf, sync::Arc};

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, FileError, Jueony, PageOrientation, SectionPageSetup,
    view_preferences::DocumentContentFingerprint,
};

use super::{AgentEditError, AgentReviewText, document_error, preflight_document, verify_copy};

type Binding = (PathBuf, DocumentContentFingerprint);

pub(crate) struct SectionPaperTarget {
    pub(crate) tab: Option<u64>,
    pub(crate) review: SectionPaperReview,
}

pub(crate) struct SectionPaperReview {
    owner: Arc<()>,
    binding: Binding,
    format: DocumentFormat,
    version: DocumentVersion,
    section: usize,
    before: SectionPageSetup,
    after: SectionPageSetup,
}

impl SectionPaperReview {
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, section: usize, after: SectionPageSetup,
    ) -> Result<Self, AgentEditError> {
        let before = editor.section_page_setup(version, section).map_err(document_error)?;
        if before == after { return Err(AgentEditError::InvalidRange); }
        let binding = source(editor, version)?;
        let format = match binding.0.extension().and_then(|value| value.to_str()) {
            Some(ext) if ext.eq_ignore_ascii_case("hwp") => DocumentFormat::Hwp,
            Some(ext) if ext.eq_ignore_ascii_case("hwpx") => DocumentFormat::Hwpx,
            _ => return Err(AgentEditError::SourceUnavailable),
        };
        Ok(Self { owner: editor.review_identity(), binding, format, version, section, before, after })
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// Each paper, orientation and margin value of the section that changes, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text field by field and places a unit at each changed field.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        // Each field with the text written before it and what it is in the structure list.
        let fields = |setup: SectionPageSetup| {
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
        };
        let section = self.section + 1;
        let mut text = ReviewTextBuilder::default();
        text.both(&format!("{section}구역 · "));
        for ((separator, name, old), (_, _, new)) in fields(self.before).into_iter().zip(fields(self.after)) {
            text.both(separator);
            if old != new {
                text.unit(StructureUnit::replace(StructureKind::Section, &format!("{section}구역 · {name}"), &old, &new));
            }
            text.sides(&old, &new);
        }
        text.finish()
    }

    pub(crate) fn check(
        &self, editor: &Jueony, current: DocumentVersion, section: usize,
    ) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) || self.version.document != current.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.version != current { return Err(AgentEditError::StaleRevision); }
        if self.section != section || editor.section_page_setup(current, section).map_err(document_error)? != self.before {
            return Err(AgentEditError::ChangedContext);
        }
        if source(editor, current)? != self.binding { return Err(AgentEditError::SourceChanged); }
        Ok(())
    }

    pub(crate) fn preflight(&self, editor: &Jueony) -> Result<(), AgentEditError> {
        preflight_document(editor, self.version, self.format, |copy, before| {
            let edited = copy.set_section_page_setup(before, self.section, self.after).map_err(document_error)?;
            if edited == before { return Err(AgentEditError::PreflightReadback); }
            compare_sections(editor, self.version, copy, edited, Some((self.section, self.after)))?;
            Ok(edited)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, old, after, reopened| {
            verify_copy(before, old, after, reopened)?;
            compare_sections(before, old, after, reopened, None)
        })
    }

    pub(crate) fn setup(&self) -> SectionPageSetup { self.after }
}

fn compare_sections(
    before: &Jueony, old: DocumentVersion, after: &Jueony, new: DocumentVersion,
    changed: Option<(usize, SectionPageSetup)>,
) -> Result<(), AgentEditError> {
    for section in 0.. {
        match (before.section_page_setup(old, section), after.section_page_setup(new, section)) {
            (Ok(left), Ok(right)) if right == changed.filter(|(target, _)| *target == section).map_or(left, |(_, setup)| setup) => {}
            (Err(DocumentError::InvalidRange), Err(DocumentError::InvalidRange)) => return Ok(()),
            _ => return Err(AgentEditError::PreflightReadback),
        }
    }
    unreachable!()
}

fn source(editor: &Jueony, version: DocumentVersion) -> Result<Binding, AgentEditError> {
    editor.view_source(version).map_err(|error| match error {
        FileError::ExternalChange | FileError::NotFound => AgentEditError::SourceChanged,
        _ => AgentEditError::SourceUnavailable,
    })
}

#[cfg(test)]
#[test]
fn a034_paper_readback_and_stale_source_in_both_formats() {
    use jueony_editor_native::{PageLength, Paragraph, TextPosition, open};

    let scratch = tempfile::tempdir().unwrap();
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let at = TextPosition { paragraph, byte: 0 };
    let text = seed.paste_body(blank, at, at, "첫째이웃").unwrap().version;
    let split = seed.insert_section_break(text, TextPosition { paragraph, byte: "첫째".len() }).unwrap().version;
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = seed.encode_document(split, format).unwrap();
        let input = scratch.path().join(format!("paper.{ext}"));
        std::fs::write(&input, &bytes).unwrap();
        let mut editor = open();
        let version = editor.open_file(input.clone()).unwrap();
        let before = editor.section_page_setup(version, 0).unwrap();
        let mut after = before;
        after.orientation = PageOrientation::Landscape;
        after.paper_width = PageLength(56693);
        after.margins.left = PageLength(7200);
        let review = SectionPaperReview::capture(&editor, version, 0, after).unwrap();
        assert_eq!(review.check(&editor, version, 1), Err(AgentEditError::ChangedContext));
        review.preflight(&editor).unwrap();
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&input).unwrap(), bytes);
        let edited = editor.set_section_page_setup(version, 0, review.setup()).unwrap();
        assert_eq!(review.check(&editor, edited, 0), Err(AgentEditError::StaleRevision));
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.section_page_setup(undone, 0), Ok(before));
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let review = SectionPaperReview::capture(&editor, undone, 0, after).unwrap();
        std::fs::write(&input, b"synthetic replacement").unwrap();
        assert_eq!(review.check(&editor, undone, 0), Err(AgentEditError::SourceChanged));
    }
}
