use std::{path::PathBuf, sync::Arc};

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, FileError, Jueony, PageLength,
    view_preferences::DocumentContentFingerprint,
};

use super::{AgentEditError, AgentReviewText, document_error, preflight_document, verify_copy};

type Binding = (PathBuf, DocumentContentFingerprint);

pub(crate) struct SectionTabsReview {
    owner: Arc<()>,
    binding: Binding,
    format: DocumentFormat,
    version: DocumentVersion,
    section: usize,
    before: PageLength,
    after: PageLength,
}

pub(crate) struct ApprovedSectionTabs(SectionTabsReview);

pub(crate) struct SectionTabsTarget {
    pub(crate) tab: Option<u64>,
    pub(crate) review: SectionTabsReview,
}

impl SectionTabsReview {
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, section: usize, after: PageLength,
    ) -> Result<Self, AgentEditError> {
        let before = editor.section_default_tab_spacing(version, section).map_err(document_error)?;
        if !(10..=999_900).contains(&after.0) || before == after {
            return Err(AgentEditError::InvalidRange);
        }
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

    /// The default tab spacing of the section, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let section = format!("{}구역", self.section + 1);
        let spacing = |value: PageLength| format!("{} HWPUNIT", value.0);
        let (before, after) = (spacing(self.before), spacing(self.after));
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::replace(StructureKind::Section, &format!("{section} · 기본 탭 간격"), &before, &after))
            .both(&section).both(" · ").sides(&before, &after);
        text.finish()
    }

    pub(crate) fn authorize(self, confirmed: bool) -> Option<ApprovedSectionTabs> {
        confirmed.then_some(ApprovedSectionTabs(self))
    }

    pub(crate) fn check(
        &self, editor: &Jueony, current: DocumentVersion, current_section: usize,
    ) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) || self.version.document != current.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.version != current {
            return Err(AgentEditError::StaleRevision);
        }
        if self.section != current_section
            || editor.section_default_tab_spacing(current, current_section).map_err(document_error)? != self.before
        {
            return Err(AgentEditError::ChangedContext);
        }
        if source(editor, current)? != self.binding {
            return Err(AgentEditError::SourceChanged);
        }
        Ok(())
    }
}

impl ApprovedSectionTabs {
    pub(crate) fn apply(
        self, editor: &mut Jueony, current: DocumentVersion, current_section: usize,
    ) -> Result<DocumentVersion, AgentEditError> {
        let review = self.checked(editor, current, current_section)?;
        editor.set_section_default_tab_spacing(current, current_section, review.after).map_err(document_error)
    }

    /// G068: applies the approved spacing as one Undo step only after `validate` accepted the
    /// page at `caret` of the changed document. A refused page leaves the document, its revision
    /// and both history stacks as they were, so the caller keeps showing the page it had.
    pub(crate) fn apply_for_preview(
        self, editor: &mut Jueony, current: DocumentVersion, current_section: usize, caret: jueony_editor_native::TextPosition,
        displayed: u32, validate: impl Fn(jueony_editor_native::PageLayout, u32) -> Result<jueony_editor_native::DocumentPage, DocumentError>,
    ) -> Result<(DocumentVersion, Option<jueony_editor_native::DocumentPage>), AgentEditError> {
        let review = self.checked(editor, current, current_section)?;
        editor.set_section_default_tab_spacing_for_preview(current, current_section, review.after, caret, displayed, validate)
            .map_err(document_error)
    }

    /// The rechecks before an approved spacing may reach the document: the same editor, document,
    /// revision, section, spacing and bound source as at review, then a same-format copy that
    /// takes the change, saves, reopens and matches.
    fn checked(
        self, editor: &Jueony, current: DocumentVersion, current_section: usize,
    ) -> Result<SectionTabsReview, AgentEditError> {
        let Self(review) = self;
        review.check(editor, current, current_section)?;
        preflight_document(
            editor, current, review.format,
            |copy, version| copy.set_section_default_tab_spacing(version, current_section, review.after).map_err(document_error),
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, version, after, reopened| {
                verify_copy(before, version, after, reopened)?;
                let mut section = 0;
                loop {
                    match (before.section_default_tab_spacing(version, section), after.section_default_tab_spacing(reopened, section)) {
                        (Ok(left), Ok(right)) if left == right => section += 1,
                        (Err(DocumentError::InvalidRange), Err(DocumentError::InvalidRange)) => return Ok(()),
                        _ => return Err(AgentEditError::PreflightReadback),
                    }
                }
            },
        )?;
        Ok(review)
    }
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
    use jueony_editor_native::{open, Paragraph, ParagraphTabs, ParagraphTabStop, ReplaceText, TextPosition, TextRange};
    use std::fs;

    #[test]
    fn a042_section_tabs_approval_checks_scope_and_reopens_both_formats() {
        let mut seed = open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = seed.create_document().unwrap();
        let body = seed.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫째이웃",
        }).unwrap();
        let split = seed.insert_section_break(body, TextPosition { paragraph, byte: "첫째".len() }).unwrap().version;
        let explicit = ParagraphTabs {
            stops: vec![ParagraphTabStop { position: 18000, alignment: 0, leader: 0 }],
            ..Default::default()
        };
        let fixture = seed.set_paragraph_tabs(split, paragraph, explicit.clone()).unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let path = scratch.path().join(format!("source.{extension}"));
            let bytes = seed.encode_document(fixture, format).unwrap();
            fs::write(&path, &bytes).unwrap();
            let mut editor = open();
            let version = editor.open_file(path.clone()).unwrap();
            let old = editor.section_default_tab_spacing(version, 0).unwrap();
            let neighbor = editor.section_default_tab_spacing(version, 1).unwrap();
            let layout = editor.page_layout(version, 0..2).unwrap();
            let goal = PageLength(6500);
            let capture = |editor: &Jueony| SectionTabsReview::capture(editor, version, 0, goal).unwrap();
            let review = capture(&editor);
            let comparison = review.comparison();
            assert_eq!(comparison.before, format!("1구역 · {} HWPUNIT", old.0));
            assert_eq!(comparison.after, "1구역 · 6500 HWPUNIT");
            assert_eq!(comparison.changed, 1);
            assert!(review.authorize(false).is_none());
            for bad in [PageLength(0), PageLength(u32::MAX), old] {
                assert!(matches!(SectionTabsReview::capture(&editor, version, 0, bad), Err(AgentEditError::InvalidRange)));
            }
            assert!(matches!(SectionTabsReview::capture(&editor, version, 2, goal), Err(AgentEditError::InvalidRange)));
            let approve = |editor: &Jueony| capture(editor).authorize(true).unwrap();
            let wrong_section = approve(&editor);
            assert_eq!(wrong_section.apply(&mut editor, version, 1), Err(AgentEditError::ChangedContext));
            let mut twin = open();
            let twin_version = twin.open_file(path.clone()).unwrap();
            assert_eq!(approve(&editor).apply(&mut twin, twin_version, 0), Err(AgentEditError::StaleDocument));
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            assert_eq!(fs::read(&path).unwrap(), bytes);

            let changed_source = approve(&editor);
            fs::write(&path, b"synthetic external file change").unwrap();
            assert_eq!(changed_source.apply(&mut editor, version, 0), Err(AgentEditError::SourceChanged));
            assert_eq!(fs::read(&path).unwrap(), b"synthetic external file change");
            fs::write(&path, &bytes).unwrap();
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

            let stale = approve(&editor);
            let edited = approve(&editor).apply(&mut editor, version, 0).unwrap();
            assert_eq!(stale.apply(&mut editor, edited, 0), Err(AgentEditError::StaleRevision));
            assert_eq!(edited.revision, version.revision + 1);
            assert_eq!(editor.section_default_tab_spacing(edited, 0), Ok(goal));
            assert_eq!(editor.section_default_tab_spacing(edited, 1), Ok(neighbor));
            assert_eq!(editor.paragraph_tabs(edited, paragraph), Ok(explicit.clone()));
            assert_eq!(editor.page_layout(edited, 1..2).unwrap().pages[0], layout.pages[1]);

            let saved = scratch.path().join(format!("approved.{extension}"));
            editor.save_new_file(edited, saved.clone()).unwrap();
            let mut readback = open();
            let reopened = readback.open_file(saved).unwrap();
            assert_eq!(readback.section_default_tab_spacing(reopened, 0), Ok(goal));
            assert_eq!(readback.section_default_tab_spacing(reopened, 1), Ok(neighbor));
            assert_eq!(readback.paragraph_tabs(reopened, paragraph), Ok(explicit.clone()));
            assert_eq!(readback.page_layout(reopened, 0..2), editor.page_layout(edited, 0..2));
            let undone = editor.undo(edited).unwrap();
            assert_eq!(editor.section_default_tab_spacing(undone, 0), Ok(old));
            assert_eq!(editor.page_layout(undone, 0..2).unwrap(), layout);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            assert_eq!(fs::read(path).unwrap(), bytes);
        }
    }
}
