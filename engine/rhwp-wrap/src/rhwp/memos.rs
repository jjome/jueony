//! The memos of body paragraphs, whether at a point or over some text as Hangul 2024 puts them.
//! Memos anywhere, cells and text boxes included, are in `annotations.rs`.

use ::rhwp::model::{
    control::{Control, FieldType},
    paragraph::Paragraph,
};

use super::EngineDocument;
use crate::{AnnotationEdit, BodyMemo, BodyMemoAddress, BodyMemoError, CommentParagraph, ControlPlace, EditDocumentError, TextPosition};

impl EngineDocument {
    pub(crate) fn body_memos(&self) -> Result<Vec<BodyMemo>, BodyMemoError> {
        Ok(self.memo_views().into_iter().filter_map(|memo| {
            let CommentParagraph::Body(anchor) = memo.place.paragraph else { return None };
            Some(BodyMemo {
                address: BodyMemoAddress { anchor, control: memo.place.control, field_id: memo.field_id },
                position: TextPosition { paragraph: anchor, byte: memo.bytes.start },
                author: memo.author,
                text: memo.text,
            })
        }).collect())
    }

    pub(crate) fn update_body_memo(&mut self, address: BodyMemoAddress, text: &str) -> Result<bool, BodyMemoError> {
        if text.is_empty() || text.encode_utf16().count() > 4000 || text.chars().any(char::is_control) {
            return Err(BodyMemoError::InvalidText);
        }
        let memo = self.memo_at(address)?;
        if memo.text == text {
            return Ok(false);
        }
        self.edit_annotation(&AnnotationEdit::SetMemo { place: place(address), text: text.to_owned() }).map_err(edit_error)?;
        Ok(true)
    }

    pub(crate) fn delete_body_memo(&mut self, address: BodyMemoAddress) -> Result<(), BodyMemoError> {
        self.memo_at(address)?;
        self.edit_annotation(&AnnotationEdit::DeleteMemo(place(address))).map_err(edit_error)
    }

    fn memo_at(&self, address: BodyMemoAddress) -> Result<BodyMemo, BodyMemoError> {
        self.body_memos()?.into_iter().find(|memo| memo.address == address).ok_or(BodyMemoError::NotFound)
    }
}

fn place(address: BodyMemoAddress) -> ControlPlace {
    ControlPlace { paragraph: CommentParagraph::Body(address.anchor), control: address.control }
}

fn edit_error(error: EditDocumentError) -> BodyMemoError {
    match error {
        EditDocumentError::RecoveryFailed => BodyMemoError::RecoveryFailed,
        EditDocumentError::UnsupportedContent => BodyMemoError::UnsupportedContent,
        _ => BodyMemoError::UpdateFailed,
    }
}

pub(super) fn is_memo_control(control: &Control) -> bool {
    matches!(control, Control::Field(field) if field.field_type == FieldType::Memo)
}

/// Every field of the paragraph is a memo, each with its place in the text; one that goes on into
/// the next paragraphs has no range of its own.
pub(super) fn only_memo_ranges(paragraph: &Paragraph) -> bool {
    paragraph.field_ranges.iter().all(|range| paragraph.controls.get(range.control_idx).is_some_and(is_memo_control))
        && paragraph.controls.iter().enumerate().filter(|(_, control)| is_memo_control(control))
            .all(|(index, _)| paragraph.field_ranges.iter().filter(|range| range.control_idx == index).count() <= 1)
}

/// Whether the paragraph holds an end of a memo (or other field) over several paragraphs.
pub(super) fn holds_span_mark(paragraph: &Paragraph) -> bool {
    !paragraph.orphan_field_ends.is_empty() || paragraph.controls.iter().enumerate().any(|(index, control)| {
        is_memo_control(control) && !paragraph.field_ranges.iter().any(|range| range.control_idx == index)
    })
}

impl EngineDocument {
    /// Enter and joining in a body paragraph holding an end of a memo over several paragraphs:
    /// the ends stay with their text. None for every other edit.
    pub(super) fn apply_beside_spans(&mut self, edit: &crate::DocumentEdit<'_>) -> Option<Result<crate::AppliedEdit, EditDocumentError>> {
        use crate::{AppliedEdit, BodyParagraph, DocumentEdit};
        let core = &self.core;
        let failed = |_| EditDocumentError::EditFailed;
        let (target, end, at) = match edit {
            DocumentEdit::SplitParagraph { at } => {
                let paragraph = super::body_paragraph(core, at.paragraph).filter(|paragraph| holds_span_mark(paragraph))?;
                let Some(before) = paragraph.text.get(..at.byte) else { return Some(Err(EditDocumentError::InvalidRange)) };
                let next = BodyParagraph { paragraph: at.paragraph.paragraph + 1, ..at.paragraph };
                (at.paragraph, TextPosition { paragraph: next, byte: 0 }, Some(before.chars().count()))
            }
            DocumentEdit::JoinParagraphs { first } => {
                let paragraph = super::body_paragraph(core, *first)?;
                let next = super::body_paragraph(core, BodyParagraph { paragraph: first.paragraph + 1, ..*first })?;
                if !holds_span_mark(paragraph) && !holds_span_mark(next) {
                    return None;
                }
                if next.controls.iter().any(|control| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::Table(_))) {
                    return Some(Err(EditDocumentError::UnsupportedContent));
                }
                (*first, TextPosition { paragraph: *first, byte: paragraph.text.len() }, None)
            }
            _ => return None,
        };
        let done = self.atomic_edit(|core| match at {
            Some(at) => core.split_body_at_gap_native(target.section, target.paragraph, at).map_err(failed),
            None => core.join_body_at_gap_native(target.section, target.paragraph).map_err(failed),
        });
        Some(done.map(|()| AppliedEdit { changed: true, affected_from: target, insertion_end: Some(end) }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument};

    #[test]
    fn point_memo_update_and_delete_preserve_text_author_and_anchor() {
        use crate::BodyParagraph;
        let mut fixture = new_document(NewDocument::default()).unwrap();
        let core = &mut fixture.inner.core;
        core.insert_text_native(0, 0, 0, "가😀나다다른구역").unwrap();
        core.insert_section_break_native(0, 0, 4).unwrap();
        core.insert_comment_at_cursor_v1(0, 0, 2, "원래 메모", "작성자").unwrap();
        core.insert_comment_at_cursor_v1(1, 0, 1, "다른 메모", "다른 작성자").unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let position = TextPosition { paragraph: anchor, byte: "가😀".len() };
        for storage in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&fixture.encode(storage).unwrap()).unwrap();
            let memos = document.body_memos().unwrap();
            assert_eq!(memos.len(), 2);
            let original = &memos[0];
            let neighbor = &memos[1];
            assert_eq!(original.position, position);
            assert_eq!(original.author, "작성자");
            assert_eq!(original.text, "원래 메모");
            assert!(document.caret_rect(position).is_ok());
            assert_eq!(document.update_body_memo(original.address, "줄\n바꿈"), Err(BodyMemoError::InvalidText));
            assert!(!document.update_body_memo(original.address, "원래 메모").unwrap());
            assert!(document.update_body_memo(original.address, "새 메모😀").unwrap());
            let mut document = open_document(&document.encode(storage).unwrap()).unwrap();
            let edited = document.body_memos().unwrap();
            assert_eq!(edited[0], BodyMemo { text: "새 메모😀".into(), ..original.clone() });
            assert_eq!(&edited[1], neighbor);
            let checkpoint = document.checkpoint().unwrap();
            document.delete_body_memo(edited[0].address).unwrap();
            let reopened = open_document(&document.encode(storage).unwrap()).unwrap();
            assert_eq!(reopened.body_memos().unwrap(), vec![neighbor.clone()]);
            assert_eq!(reopened.paragraph_text(anchor).unwrap(), "가😀나다");
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.body_memos().unwrap(), edited);
        }
    }
}
