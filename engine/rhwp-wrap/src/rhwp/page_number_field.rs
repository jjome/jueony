//! 쪽 번호 넣기 (a 쪽 번호 or 전체 쪽수 at the caret, as Hangul puts one in a 바탕쪽 or 머리말) and the
//! text edited beside such numbers: they move with the text around them, and one whose own letter
//! is taken out goes.

use ::rhwp::document_core::PageNumberEdit;
use ::rhwp::model::control::{AutoNumberType, Control};
use ::rhwp::model::paragraph::Paragraph;

use super::{body_paragraph, typable_paragraph, EngineDocument};
use crate::{AppliedEdit, BodyParagraph, DocumentEdit, EditDocumentError, TextPosition};

fn holds_numbers(paragraph: &Paragraph) -> bool {
    paragraph.controls.iter().any(|control| matches!(control,
        Control::AutoNumber(number) if matches!(number.number_type, AutoNumberType::Page | AutoNumberType::TotalPage)))
}

/// A paragraph whose other controls keep their place by the text alone.
fn editable(paragraph: &Paragraph) -> bool {
    paragraph.controls.iter().all(|control| matches!(control,
        Control::SectionDef(_) | Control::ColumnDef(_) | Control::AutoNumber(_) | Control::Field(_) | Control::NewNumber(_)
            | Control::Bookmark(_) | Control::HiddenComment(_) | Control::CharOverlap(_)))
}

fn failed<T>(_: T) -> EditDocumentError {
    EditDocumentError::EditFailed
}

impl EngineDocument {
    pub(crate) fn insert_page_number(&mut self, at: TextPosition, total: bool) -> Result<TextPosition, EditDocumentError> {
        let target = at.paragraph;
        let paragraph = typable_paragraph(&self.core, target, &(at.byte..at.byte))?;
        if !editable(paragraph) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let scalar = paragraph.text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?.chars().count();
        self.atomic_edit(|core| {
            core.edit_beside_page_numbers_native(target.section, target.paragraph, PageNumberEdit::Insert { at: scalar, total }).map_err(failed)
        })?;
        Ok(TextPosition { paragraph: target, byte: at.byte + 1 })
    }

    /// Typing, deleting, Enter and joining in a paragraph that holds 쪽 번호; none for every other
    /// edit.
    pub(super) fn apply_beside_page_numbers(&mut self, edit: &DocumentEdit<'_>) -> Option<Result<AppliedEdit, EditDocumentError>> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        let (target, joins) = match edit {
            DocumentEdit::ReplaceText { range, .. } => (range.paragraph, false),
            DocumentEdit::SplitParagraph { at } => (at.paragraph, false),
            DocumentEdit::JoinParagraphs { first } => (*first, true),
            _ => return None,
        };
        let paragraph = body_paragraph(&self.core, target)?;
        let next = if joins { body_paragraph(&self.core, BodyParagraph { paragraph: target.paragraph + 1, ..target }) } else { None };
        if !holds_numbers(paragraph) && !next.is_some_and(holds_numbers) {
            return None;
        }
        if !editable(paragraph) || next.is_some_and(|next| !editable(next)) || (joins && next.is_none()) {
            return Some(Err(UnsupportedContent));
        }
        let scalar = |byte: usize| paragraph.text.get(..byte).map(|text| text.chars().count());
        let (edit, changed, end) = match edit {
            DocumentEdit::ReplaceText { range, replacement } => {
                if replacement.chars().any(|ch| ch.is_control() && ch != '\t' && ch != '\n') {
                    return Some(Err(UnsupportedContent));
                }
                let (Some(start), Some(end)) = (scalar(range.bytes.start), scalar(range.bytes.end)) else { return Some(Err(InvalidRange)) };
                let Some(count) = end.checked_sub(start) else { return Some(Err(InvalidRange)) };
                let changed = count > 0 || !replacement.is_empty();
                (PageNumberEdit::Replace { start, count, text: (*replacement).to_owned() }, changed,
                    TextPosition { paragraph: target, byte: range.bytes.start + replacement.len() })
            }
            DocumentEdit::SplitParagraph { at } => {
                let Some(at) = scalar(at.byte) else { return Some(Err(InvalidRange)) };
                (PageNumberEdit::Split { at }, true, TextPosition { paragraph: BodyParagraph { paragraph: target.paragraph + 1, ..target }, byte: 0 })
            }
            _ => (PageNumberEdit::Join, true, TextPosition { paragraph: target, byte: paragraph.text.len() }),
        };
        if changed {
            let done = self.atomic_edit(|core| core.edit_beside_page_numbers_native(target.section, target.paragraph, edit).map_err(failed));
            if let Err(error) = done {
                return Some(Err(error));
            }
        }
        Some(Ok(AppliedEdit { changed, affected_from: target, insertion_end: Some(end) }))
    }
}
