use std::sync::Arc;

use crate::{DocumentVersion, Jueony, TextRange, document_context::{ApprovedDocumentContext, ContextError}};

/// A local confirmation candidate. The window supplies its active body selection.
pub struct SelectionReadReview {
    owner: Arc<()>,
    version: DocumentVersion,
    range: TextRange,
}

pub struct ApprovedSelectionRead(SelectionReadReview);

impl SelectionReadReview {
    pub fn capture(editor: &Jueony, version: DocumentVersion, range: TextRange) -> Result<Self, ContextError> {
        let text = editor.paragraph(version, range.paragraph)?
            .get(range.bytes.clone()).ok_or(ContextError::InvalidRange)?;
        if text.is_empty() || text.chars().count() > crate::document_context::MAX_READ_CHARACTERS {
            return Err(ContextError::InvalidRange);
        }
        Ok(Self { owner: editor.review_identity(), version, range })
    }

    /// The returned text is for the local confirmation dialog.
    pub fn disclosure<'a>(&self, editor: &'a Jueony) -> Result<&'a str, ContextError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) {
            return Err(ContextError::WrongEditor);
        }
        editor.paragraph(self.version, self.range.paragraph)?
            .get(self.range.bytes.clone()).ok_or(ContextError::InvalidRange)
    }

    pub fn respond(self, accepted: bool) -> Option<ApprovedSelectionRead> {
        accepted.then_some(ApprovedSelectionRead(self))
    }
}

impl ApprovedSelectionRead {
    /// Consumes approval against the window's currently active selection and version.
    pub fn read(
        self, editor: &Jueony, active: DocumentVersion, selection: &TextRange,
    ) -> Result<String, ContextError> {
        let review = self.0;
        if review.version != active {
            return Err(crate::DocumentError::StaleVersion.into());
        }
        if review.range != *selection {
            return Err(ContextError::InvalidRange);
        }
        let text = review.disclosure(editor)?;
        let body = editor.paragraph(active, selection.paragraph)?;
        let start = body.get(..selection.bytes.start).ok_or(ContextError::InvalidRange)?.chars().count();
        let mut context = ApprovedDocumentContext::from_user_approval(editor, active, Vec::new())?;
        let result = context.read(editor, selection.paragraph, start, text.chars().count())?;
        Ok(result.text.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentError, DocumentFormat, Paragraph, TextPosition, open};

    #[test]
    fn local_selection_approval_binds_both_native_formats() {
        let mut author = open();
        let blank = author.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph, byte: 0 };
        let filled = author.paste_body(blank, at, at, "앞🧩뒤").unwrap().version;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = author.encode_document(filled, format).unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let path = scratch.path().join(match format { DocumentFormat::Hwp => "source.hwp", DocumentFormat::Hwpx => "source.hwpx" });
            std::fs::write(&path, &bytes).unwrap();
            let mut editor = open();
            let version = editor.open_file(path.clone()).unwrap();
            let range = TextRange { paragraph, bytes: 3..7 };
            let capture = |editor: &Jueony| SelectionReadReview::capture(editor, version, range.clone()).unwrap();
            assert_eq!(capture(&editor).disclosure(&editor), Ok("🧩"));
            assert!(capture(&editor).respond(false).is_none());
            assert_eq!(capture(&editor).respond(true).unwrap().read(&editor, version, &range), Ok("🧩".into()));
            let other = editor.open_file(path.clone()).unwrap();
            assert_eq!(capture(&editor).respond(true).unwrap().read(&editor, other, &range),
                Err(ContextError::Document(DocumentError::StaleVersion)));
            assert_eq!(capture(&editor).respond(true).unwrap().read(&open(), version, &range), Err(ContextError::WrongEditor));
            assert_eq!(capture(&editor).respond(true).unwrap().read(&editor, version, &TextRange { paragraph, bytes: 0..7 }),
                Err(ContextError::InvalidRange));
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            let stale = capture(&editor).respond(true).unwrap();
            editor.replace_text(crate::ReplaceText { version, range: range.clone(), replacement: "가" }).unwrap();
            assert_eq!(stale.read(&editor, version, &range), Err(ContextError::Document(DocumentError::StaleVersion)));
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            println!("{format:?}: cancel, exact selection, tab and stale rejection, source and Undo preserved");
        }
    }
}
