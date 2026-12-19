//! Putting a picture, OLE object, shape, text box, form object or field in a paragraph outside the
//! body: a table's cell (merged and nested ones too) or a text box.
//!
//! Hangul 2024 runs the same insertion commands with the caret in a cell as in the body. Here the
//! object is made by the body's own command in a paragraph added for it at the end of the
//! section, then that paragraph's contents go where the caret is and the added paragraph goes
//! away; so every kind is stored the same way in both places. The whole is one edit.

use ::rhwp::model::shape::ShapeObject;

use super::character_conversion::{place_paragraph, place_paragraph_mut, Place};
use super::text_format::relayout_story;
use super::*;
use crate::{FieldInput, PageLength};

/// What [`crate::Document::insert_in_story`] puts in.
#[derive(Clone, Copy, Debug)]
pub enum StoryObject<'a> {
    /// An embedded PNG, JPEG, BMP or TIFF picture, 글자처럼 취급.
    Png { width: PageLength, height: PageLength, bytes: &'a [u8] },
    /// An OLE object's compound storage.
    Ole { storage: &'a [u8], width: PageLength, height: PageLength, icon: bool, link: bool },
    /// A drawn shape, by the kinds of [`crate::DocumentEdit::InsertShape`], 글자처럼 취급.
    Shape { kind: u8, width: PageLength, height: PageLength, text: &'a str },
    /// A form object, by the kinds of [`crate::DocumentEdit::InsertFormObject`].
    Form { kind: u8 },
    Field { input: &'a FieldInput, editable: bool },
    /// A 누름틀 with its guide.
    InputField { guide: &'a str },
    /// Linked text.
    Hyperlink { text: &'a str, uri: &'a str },
    Equation { script: &'a str },
    /// A table in a paragraph of its own between the halves of the caret's; what is returned is
    /// then that paragraph's place in the cell or box instead of a byte.
    Table { rows: u16, columns: u16 },
}

/// `byte` of `paragraph` counted as the engine's split counts it: letters and the objects before
/// that place.
pub(super) fn logical_offset(paragraph: &Paragraph, byte: usize) -> Option<usize> {
    let scalar = paragraph.text.get(..byte)?.chars().count();
    let objects = paragraph.controls.iter().zip(paragraph.control_text_positions())
        .filter(|(control, position)| {
            *position <= scalar && matches!(control, Control::Shape(_) | Control::Table(_) | Control::Picture(_) | Control::Equation(_)
                | Control::Footnote(_) | Control::Endnote(_) | Control::AutoNumber(_) | Control::CharOverlap(_))
        })
        .count();
    Some(scalar + objects)
}

impl EngineDocument {
    /// Puts `object` at `byte` of the paragraph at `place` and returns the byte after it.
    pub(crate) fn insert_in_story(&mut self, place: &Place, byte: usize, object: StoryObject<'_>) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound, RecoveryFailed, UnsupportedContent};
        if matches!(place, Place::Body(_)) {
            return Err(InvalidRange);
        }
        if let StoryObject::Table { rows, columns } = object {
            return self.insert_table_in_story(place, byte, rows, columns);
        }
        let section = place.anchor().section;
        let target = place_paragraph(&self.core, place).ok_or(ParagraphNotFound)?;
        target.text.get(..byte).ok_or(InvalidRange)?;
        // The new text (a field's) takes the shape at the caret.
        let scalar = target.text[..byte].chars().count();
        let shape = target.char_shape_id_at(scalar.saturating_sub(1)).unwrap_or(0);
        let body = &self.core.document().sections.get(section).ok_or(ParagraphNotFound)?.paragraphs;
        let (last, last_lines) = (body.len() - 1, body[body.len() - 1].line_segs.clone());
        let added = TextPosition { paragraph: BodyParagraph { section, paragraph: last + 1 }, byte: 0 };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<usize, EditDocumentError> {
            self.core.insert_paragraph_native(section, last + 1).map_err(|_| EditFailed)?;
            {
                let paragraph = &mut self.core.document_mut().sections[section].paragraphs[last + 1];
                (paragraph.para_shape_id, paragraph.style_id) = (0, 0);
                paragraph.set_single_char_shape(shape);
            }
            self.make_body_object(added, object)?;
            let made = self.core.document().sections[section].paragraphs.get(last + 1).ok_or(EditFailed)?.clone();
            if made.controls.is_empty() {
                return Err(UnsupportedContent);
            }
            self.core.delete_paragraph_native(section, last + 1).map_err(|_| EditFailed)?;
            self.core.document_mut().sections[section].paragraphs[last].line_segs = last_lines.clone();
            let paragraph = place_paragraph_mut(&mut self.core, place).ok_or(EditFailed)?;
            let (text, controls) = (paragraph.text.clone(), paragraph.controls.len());
            paragraph.align_ctrl_data_records();
            let at = logical_offset(paragraph, byte).ok_or(InvalidRange)?;
            let tail = paragraph.split_at(at);
            paragraph.merge_from(&made);
            paragraph.merge_from(&tail);
            let expected = format!("{}{}{}", &text[..byte], made.text, &text[byte..]);
            if paragraph.text != expected || paragraph.controls.len() != controls + made.controls.len() {
                return Err(EditFailed);
            }
            relayout_story(&mut self.core, place, true)?;
            Ok(byte + made.text.len())
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }

    /// Makes `object` at `at`, an empty body paragraph, with the body's own command.
    fn make_body_object(&mut self, at: TextPosition, object: StoryObject<'_>) -> Result<(), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        match object {
            StoryObject::Table { .. } => Err(unsupported),
            StoryObject::Png { width, height, bytes } => match self.insert_inline_picture(at, width, height, bytes) {
                Ok(_) => Ok(()),
                // Where the body's own rules do not take one (columns), a cell still does.
                Err(_) => self.make_plain_picture(at.paragraph, (width.0, height.0), bytes),
            },
            StoryObject::Ole { storage, width, height, icon, link } => {
                self.insert_ole_object(at, storage, width, height)?;
                let control = body_paragraph(&self.core, at.paragraph).and_then(|host| {
                    host.controls.iter().position(|control| matches!(control, Control::Shape(_)))
                }).ok_or(EditDocumentError::EditFailed)?;
                let object = crate::BodyObjectAddress { anchor: at.paragraph, control };
                if icon {
                    self.set_ole_object_icon(object, true)?;
                }
                if link {
                    self.set_ole_object_link(object, true)?;
                }
                self.make_object_inline(at.paragraph)
            }
            StoryObject::Shape { kind, width, height, text } => {
                let none = PageLength(0);
                self.insert_shape(at, kind, (width, height), (none, none), text)?;
                self.make_object_inline(at.paragraph)
            }
            StoryObject::Form { kind } => self.insert_form_object(at, kind).map(|_| ()),
            StoryObject::Field { input, editable } => self.insert_field_input(at, input, editable).map(|_| ()),
            StoryObject::InputField { guide } => self.insert_input_field(at, guide).map(|_| ()),
            StoryObject::Hyperlink { text, uri } => {
                let empty = TextRange { paragraph: at.paragraph, bytes: 0..0 };
                self.replace_text(empty, text)?;
                self.insert_hyperlink(TextRange { paragraph: at.paragraph, bytes: 0..text.len() }, uri).map(|_| ())
            }
            StoryObject::Equation { script } => {
                self.atomic_edit(|core| core.insert_equation_native(at.paragraph.section, at.paragraph.paragraph, 0, script, 1000, 0)
                    .map(|_| ()).map_err(|_| unsupported))
            }
        }
    }

    fn make_plain_picture(&mut self, at: BodyParagraph, (width, height): (u32, u32), bytes: &[u8]) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        let (format, natural_width, natural_height) = crate::PictureImageFormat::measure(bytes).map_err(|_| UnsupportedContent)?;
        let BodyParagraph { section, paragraph } = at;
        self.atomic_edit(|core| {
            core.insert_picture_native(
                section, paragraph, 0, &[], bytes, width.max(1), height.max(1), natural_width, natural_height, format.extension(), "", None, None,
            ).map_err(|_| UnsupportedContent)?;
            let control = body_paragraph(core, at).and_then(|host| host.controls.iter().position(|control| matches!(control, Control::Picture(_))))
                .ok_or(EditFailed)?;
            core.set_picture_properties_native(section, paragraph, control, r#"{"treatAsChar":true}"#).map(|_| ()).map_err(|_| EditFailed)
        })
    }

    /// 글자처럼 취급 for the shape just made in `paragraph`: in a cell it then takes its own line
    /// room, as an object in a cell does in Hangul.
    fn make_object_inline(&mut self, paragraph: BodyParagraph) -> Result<(), EditDocumentError> {
        let failed = EditDocumentError::EditFailed;
        let host = body_paragraph(&self.core, paragraph).ok_or(failed)?;
        let control = host.controls.iter().position(|control| matches!(control, Control::Shape(_))).ok_or(failed)?;
        if let Control::Shape(shape) = &host.controls[control] {
            if let ShapeObject::Ole(ole) = shape.as_ref() {
                if ole.common.treat_as_char {
                    return Ok(());
                }
            }
        }
        self.core.set_shape_properties_native(paragraph.section, paragraph.paragraph, control, r#"{"treatAsChar":true}"#)
            .map(|_| ()).map_err(|_| failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CellTextRange, ConversionPlace, DocumentEdit, DocumentFormat, NewDocument};

    #[test]
    fn a_text_box_goes_between_the_letters_of_a_cell_and_survives_saving() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::InsertTable { at: TextPosition { paragraph: first, byte: 0 }, rows: 1, columns: 2 }).unwrap();
        let table = document.tables_in_paragraph(first).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
        document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "앞뒤").unwrap();
        let place = ConversionPlace::Story { anchor: first, path: vec![(table.control, 1, 0)] };
        let size = PageLength(5000);
        let object = StoryObject::Shape { kind: 0, width: size, height: size, text: "상자" };
        assert_eq!(document.insert_in_story(&place, "앞".len(), object), Ok("앞".len()));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            let paragraph = place_paragraph(&reopened.inner.core, &place).unwrap();
            assert_eq!(paragraph.text, "앞뒤", "{format:?}");
            assert_eq!(paragraph.control_text_positions(), [1], "{format:?}");
        }
    }
}
