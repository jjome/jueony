use std::ops::Range;

use crate::{DocumentVersion, Paragraph, TextPosition};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyNoteKind {
    Footnote,
    Endnote,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyNoteAddress {
    pub anchor: Paragraph,
    pub control: usize,
    pub paragraph: usize,
    pub kind: BodyNoteKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FootnoteStyleAlignment {
    pub address: BodyNoteAddress,
    pub marker: TextPosition,
    pub style: u8,
    pub shape: u16,
    pub alignment: crate::ParagraphAlignment,
}

pub struct ReplaceBodyNoteText<'a> {
    pub version: DocumentVersion,
    pub address: BodyNoteAddress,
    pub bytes: Range<usize>,
    pub replacement: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyNoteEditReceipt {
    pub version: DocumentVersion,
    pub caret_byte: usize,
    pub return_to: TextPosition,
}

/// A footnote owned by a paragraph of a direct table cell, read whole from
/// the page it is drawn on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CellFootnoteView {
    pub cell: crate::CellParagraph,
    /// Control index of the footnote in the cell paragraph.
    pub control: usize,
    /// The number drawn with the footnote.
    pub number: u16,
    /// Plain text of the note's paragraphs joined by CRLF.
    pub text: String,
    /// Format digest of each note paragraph.
    pub style_fingerprints: Vec<[u8; 32]>,
}

/// The only footnote of a body text box, read whole from the page it is drawn on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextBoxFootnoteView {
    /// The text box's shape control in its body paragraph.
    pub owner: crate::BodyObjectAddress,
    /// Paragraph of the text box that owns the footnote.
    pub paragraph: usize,
    /// Control index of the footnote in that paragraph.
    pub control: usize,
    /// The number drawn with the footnote.
    pub number: u16,
    /// Plain text of the note's paragraphs joined by CRLF.
    pub text: String,
    /// Format digest of each note paragraph.
    pub style_fingerprints: Vec<[u8; 32]>,
}

impl CellFootnoteView {
    /// Chooses the cell footnote a page view opens: the first one owned by the
    /// caret's cell paragraph, then the first one in the caret's cell,
    /// otherwise the only cell footnote on the page.
    pub fn choose(views: Vec<Self>, caret: Option<crate::CellParagraph>) -> Option<Self> {
        if let Some(caret) = caret {
            let same_cell = |view: &Self| {
                (view.cell.table, view.cell.row, view.cell.column) == (caret.table, caret.row, caret.column)
            };
            let exact = views.iter().position(|view| view.cell == caret);
            if let Some(index) = exact.or_else(|| views.iter().position(same_cell)) {
                return views.into_iter().nth(index);
            }
        }
        let [only] = <[_; 1]>::try_from(views).ok()?;
        Some(only)
    }

    /// The cell footnote after `current` in the same cell, in page order,
    /// wrapping to the cell's first one. `None` when `current` is not on the page.
    pub fn next_after(views: Vec<Self>, current: (crate::CellParagraph, usize)) -> Option<Self> {
        let (cell, control) = current;
        let mut same_cell: Vec<Self> = views.into_iter()
            .filter(|view| (view.cell.table, view.cell.row, view.cell.column) == (cell.table, cell.row, cell.column))
            .collect();
        let index = same_cell.iter().position(|view| (view.cell, view.control) == (cell, control))?;
        let next = (index + 1) % same_cell.len();
        Some(same_cell.swap_remove(next))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyNoteCreationReceipt {
    pub version: DocumentVersion,
    pub address: BodyNoteAddress,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{open, DocumentError, DocumentFormat, ReplaceText, TextRange};

    #[test]
    #[ignore = "requires the serialized fixtures from invalid_named_footnote_style_preserves_document_and_checkpoint"]
    fn invalid_footnote_styles_leave_native_undo_and_redo_intact() {
        let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_G100_FIXTURES").unwrap());
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph, byte: "본".len() };
        let mut editor = open();
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            for invalid in ["unnamed", "renamed", "duplicate", "wrong-type", "style-index", "paragraph-reference", "character-reference"] {
                let path = directory.join(format!("{invalid}.{extension}"));
                let bytes = std::fs::read(&path).unwrap();
                let source = editor.open_document(&bytes).unwrap();
                let before = editor.encode_document(source, format).unwrap();
                assert_eq!(editor.add_body_note(source, at, BodyNoteKind::Footnote), Err(DocumentError::EngineFailure), "{path:?}");
                assert_eq!(editor.encode_document(source, format).unwrap(), before, "{path:?}");
                assert_eq!(editor.undo(source), Err(DocumentError::HistoryUnavailable));

                let changed = editor.replace_text(ReplaceText {
                    version: source,
                    range: TextRange { paragraph, bytes: "본문".len().."본문".len() },
                    replacement: "!",
                }).unwrap();
                let changed_bytes = editor.encode_document(changed, format).unwrap();
                assert_eq!(editor.add_body_note(changed, at, BodyNoteKind::Footnote), Err(DocumentError::EngineFailure), "{path:?}");
                assert_eq!(editor.encode_document(changed, format).unwrap(), changed_bytes);
                let undone = editor.undo(changed).unwrap();
                assert_eq!(editor.paragraph(undone, paragraph).unwrap(), "본문");
                assert_eq!(editor.add_body_note(undone, at, BodyNoteKind::Footnote), Err(DocumentError::EngineFailure), "{path:?}");
                let redone = editor.redo(undone).unwrap();
                assert_eq!(editor.paragraph(redone, paragraph).unwrap(), "본문!");
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
        }
    }
}
