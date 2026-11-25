use jueony_editor_native::{DocumentError, HeaderFooterKind, HeaderFooterPages, ParagraphAlignment};

use super::{HeaderFooterSelection, Preview};

pub(crate) struct HeaderFooterAlignmentReview {
    target: HeaderFooterSelection,
    before: ParagraphAlignment,
}

pub(crate) struct ApprovedHeaderFooterAlignment(HeaderFooterAlignmentReview);

impl HeaderFooterAlignmentReview {
    pub(crate) fn scope(&self) -> (usize, HeaderFooterKind) {
        (self.target.address.anchor.section, self.target.address.kind)
    }

    pub(crate) fn comparison(&self) -> (ParagraphAlignment, ParagraphAlignment) {
        (self.before, ParagraphAlignment::Center)
    }

    pub(crate) fn respond(self, accepted: bool) -> Option<ApprovedHeaderFooterAlignment> {
        accepted.then_some(ApprovedHeaderFooterAlignment(self))
    }
}

impl Preview {
    pub(crate) fn review_header_footer_alignment(
        &self, kind: HeaderFooterKind,
    ) -> Result<HeaderFooterAlignmentReview, DocumentError> {
        let target = self.header_footer_selection(kind, true)?.ok_or(DocumentError::Unsupported)?;
        if target.address.pages != HeaderFooterPages::All || target.original.is_empty() {
            return Err(DocumentError::Unsupported);
        }
        let before = self.editor.header_footer_alignment(target.version, target.address)?;
        if before == ParagraphAlignment::Center {
            return Err(DocumentError::InvalidRange);
        }
        Ok(HeaderFooterAlignmentReview { target, before })
    }

    pub(crate) fn check_header_footer_alignment_review(
        &self, review: &HeaderFooterAlignmentReview,
    ) -> Result<(), DocumentError> {
        self.verify_header_footer_selection(&review.target, true)?;
        if self.editor.header_footer_alignment(review.target.version, review.target.address)? != review.before {
            return Err(DocumentError::StaleVersion);
        }
        Ok(())
    }

    pub(crate) fn apply_header_footer_alignment_review(
        &mut self, approved: ApprovedHeaderFooterAlignment,
    ) -> Result<bool, DocumentError> {
        let review = approved.0;
        self.check_header_footer_alignment_review(&review)?;
        self.center_header_footer(review.target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::PageDirection;
    use jueony_editor_native::{DocumentPage, PageTextRun, open};
    use rhwp_wrap::{BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    fn run(page: &DocumentPage, text: &str) -> PageTextRun {
        page.text.iter().find(|run| run.text == text).unwrap_or_else(|| panic!("missing {text} on page {}: {:?}", page.index, page.text)).clone()
    }

    #[test]
    fn a023_approved_center_checks_owner_and_updates_later_pages_in_both_formats() {
        let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let start = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: start, bytes: 0..0 }, replacement: "FirstSecondThird",
        }).unwrap();
        seed.insert_page_break(TextPosition { paragraph: start, byte: "First".len() }).unwrap();
        seed.insert_section_break(TextPosition {
            paragraph: BodyParagraph { section: 0, paragraph: 1 }, byte: "Second".len(),
        }).unwrap();
        for (section, kind, text) in [
            (0, rhwp_wrap::HeaderFooterKind::Header, "Header target"),
            (0, rhwp_wrap::HeaderFooterKind::Footer, "Footer target"),
            (1, rhwp_wrap::HeaderFooterKind::Header, "Other section"),
            (1, rhwp_wrap::HeaderFooterKind::Footer, "Other footer"),
        ] {
            let address = seed.create_header_footer(section, kind, rhwp_wrap::HeaderFooterPages::All).unwrap();
            seed.replace_header_footer_text(address, 0..0, text).unwrap();
        }
        let scratch = tempfile::tempdir().unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode(format).unwrap();
            let path = scratch.path().join(format!("input.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            for (kind, target_text, sibling_text) in [
                (HeaderFooterKind::Header, "Header target", "Footer target"),
                (HeaderFooterKind::Footer, "Footer target", "Header target"),
            ] {
                let mut view = Preview::new().unwrap();
                view.open_file(path.clone()).unwrap();
                let version = view.version;
                let baseline = view.editor.page_layout(version, 0..3).unwrap().pages;
                assert_eq!(baseline.len(), 3);
                let review = view.review_header_footer_alignment(kind).unwrap();
                assert_ne!(review.comparison().0, ParagraphAlignment::Center);
                assert_eq!(review.comparison().1, ParagraphAlignment::Center);
                assert!(review.respond(false).is_none());
                assert_eq!(view.editor.undo(version), Err(DocumentError::HistoryUnavailable));

                let stale_page = view.review_header_footer_alignment(kind).unwrap().respond(true).unwrap();
                assert!(view.browse_page(PageDirection::Next).unwrap());
                assert_eq!(view.apply_header_footer_alignment_review(stale_page), Err(DocumentError::StaleVersion));
                assert!(view.browse_page(PageDirection::Previous).unwrap());

                let foreign = view.review_header_footer_alignment(kind).unwrap().respond(true).unwrap();
                let mut other = Preview::new().unwrap();
                other.open_file(path.clone()).unwrap();
                assert_eq!(other.apply_header_footer_alignment_review(foreign), Err(DocumentError::StaleVersion));
                assert_eq!(other.editor.undo(other.version), Err(DocumentError::HistoryUnavailable));

                let stale_revision = view.review_header_footer_alignment(kind).unwrap().respond(true).unwrap();
                let (current, address, original) = view.header_footer_for_edit(kind).unwrap().unwrap();
                let edited = format!("{original} changed");
                assert_eq!(view.apply_header_footer_text(current, address, &original, &edited), Ok(true));
                assert_eq!(view.version.revision, current.revision + 1);
                assert_eq!(view.apply_header_footer_alignment_review(stale_revision), Err(DocumentError::StaleVersion));
                view.open_file(path.clone()).unwrap();
                let version = view.version;
                let approved = view.review_header_footer_alignment(kind).unwrap().respond(true).unwrap();
                assert_eq!(view.apply_header_footer_alignment_review(approved), Ok(true));
                assert_eq!(view.version.revision, version.revision + 1);
                assert!(matches!(view.review_header_footer_alignment(kind), Err(DocumentError::InvalidRange)));
                let changed = view.editor.page_layout(view.version, 0..3).unwrap().pages;
                for index in [0, 1] {
                    assert!(run(&changed[index], target_text).bounds.x > run(&baseline[index], target_text).bounds.x);
                    assert_eq!(run(&changed[index], sibling_text), run(&baseline[index], sibling_text));
                }
                assert_eq!(changed[2], baseline[2]);

                let output = scratch.path().join(format!("saved-{kind:?}.{ext}"));
                view.save_new_file(output.clone()).unwrap();
                let mut reader = open();
                let saved = reader.open_file(output).unwrap();
                let address = reader.direct_page_header_footer(saved, 1, kind).unwrap().unwrap();
                assert_eq!(reader.header_footer_text(saved, address), Ok(target_text));
                assert_eq!(reader.header_footer_alignment(saved, address), Ok(ParagraphAlignment::Center));
                let restored = view.editor.undo(view.version).unwrap();
                assert_eq!(view.editor.page_layout(restored, 0..3).unwrap().pages, baseline);
                assert_eq!(view.editor.undo(restored), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            }
        }
    }

    #[test]
    fn a023_review_refuses_a_parity_only_slot() {
        let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let address = seed.create_header_footer(0, rhwp_wrap::HeaderFooterKind::Header, rhwp_wrap::HeaderFooterPages::Odd).unwrap();
        seed.replace_header_footer_text(address, 0..0, "Odd header").unwrap();
        let scratch = tempfile::tempdir().unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode(format).unwrap();
            let path = scratch.path().join(format!("odd.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            let mut view = Preview::new().unwrap();
            view.open_file(path.clone()).unwrap();
            let target = view.header_footer_for_format(HeaderFooterKind::Header).unwrap().unwrap();
            assert_eq!(target.address.pages, HeaderFooterPages::Odd);
            assert!(matches!(view.review_header_footer_alignment(HeaderFooterKind::Header), Err(DocumentError::Unsupported)));
            assert_eq!(view.editor.undo(view.version), Err(DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    }
}
