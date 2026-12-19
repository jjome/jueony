//! 스타일마당: a set of paragraph styles put over the document's. A style of the same name takes the
//! set's shapes and the text using it follows, keeping its own direct settings; a style the document
//! lacks is added. The whole set is one edit.

use ::rhwp::model::style::{CharShapeMods, LineSpacingType, ParaShapeMods, Style};

use super::*;
use crate::ParagraphAlignment;

/// One style of a set. Lengths are in paragraph units (200 per point).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleSetEntry {
    pub name: String,
    /// Hundredths of a point.
    pub size: i32,
    pub bold: bool,
    pub color: [u8; 3],
    pub alignment: ParagraphAlignment,
    pub margin_left: i32,
    pub indent: i32,
    pub spacing_before: i32,
    pub spacing_after: i32,
    pub line_spacing: i32,
}

/// A style's shapes before and after the set: (style, (paragraph, character), (paragraph, character)).
type Moved = (u8, (u16, u32), (u16, u32));

fn follow(paragraphs: &mut [Paragraph], moved: &[Moved]) {
    for paragraph in paragraphs {
        if let Some((_, (old_para, old_char), (new_para, new_char))) = moved.iter().find(|(id, ..)| *id == paragraph.style_id) {
            if paragraph.para_shape_id == *old_para {
                paragraph.para_shape_id = *new_para;
            }
            paragraph.replace_style_char_shape_preserving_overrides(*old_char, *new_char);
        }
        for control in &mut paragraph.controls {
            match control {
                Control::Table(table) => {
                    for cell in &mut table.cells {
                        follow(&mut cell.paragraphs, moved);
                    }
                    if let Some(caption) = table.caption.as_mut() {
                        follow(&mut caption.paragraphs, moved);
                    }
                }
                Control::Shape(shape) => {
                    if let Some(text) = shape.drawing_mut().and_then(|drawing| drawing.text_box.as_mut()) {
                        follow(&mut text.paragraphs, moved);
                    }
                }
                Control::Header(story) => follow(&mut story.paragraphs, moved),
                Control::Footer(story) => follow(&mut story.paragraphs, moved),
                Control::Footnote(note) => follow(&mut note.paragraphs, moved),
                Control::Endnote(note) => follow(&mut note.paragraphs, moved),
                _ => {}
            }
        }
    }
}

impl EngineDocument {
    /// Puts `entries` over the document's paragraph styles, as one edit; false when every style
    /// already looks so.
    pub(crate) fn apply_style_set(&mut self, entries: &[StyleSetEntry]) -> Result<bool, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let document = self.core.document();
        let valid = |entry: &StyleSetEntry| {
            !entry.name.trim().is_empty() && entry.name.encode_utf16().count() <= 80 && !entry.name.chars().any(char::is_control)
                && (100..=409_600).contains(&entry.size) && (0..=500).contains(&entry.line_spacing)
        };
        if entries.is_empty() || !entries.iter().all(valid) {
            return Err(EditDocumentError::InvalidRange);
        }
        if document.header.distribution || document.header.encrypted || document.doc_info.styles.is_empty() {
            return Err(unsupported);
        }
        self.atomic_edit(|core| {
            let mut moved: Vec<Moved> = Vec::new();
            let mut added = false;
            for entry in entries {
                let model = core.document_mut();
                let found = model.doc_info.styles.iter().position(|style| style.style_type == 0 && style.local_name == entry.name);
                // A new style starts from 바탕글, so it keeps the document's fonts.
                let source = &model.doc_info.styles[found.unwrap_or(0)];
                let (para, character) = (source.para_shape_id, u32::from(source.char_shape_id));
                let characters = CharShapeMods {
                    base_size: Some(entry.size), bold: Some(entry.bold),
                    text_color: Some(u32::from_le_bytes([entry.color[0], entry.color[1], entry.color[2], 0])),
                    ..CharShapeMods::default()
                };
                let new_character = model.find_or_create_char_shape(character, &characters);
                let paragraphs = ParaShapeMods {
                    alignment: Some(super::text_format::native_alignment(entry.alignment)),
                    margin_left: Some(entry.margin_left), indent: Some(entry.indent),
                    spacing_before: Some(entry.spacing_before), spacing_after: Some(entry.spacing_after),
                    ..ParaShapeMods::default()
                };
                let mut shape = paragraphs.apply_to(model.doc_info.para_shapes.get(usize::from(para)).ok_or(unsupported)?);
                shape.line_spacing = entry.line_spacing;
                shape.line_spacing_v2 = entry.line_spacing as u32;
                shape.line_spacing_type = LineSpacingType::Percent;
                shape.attr1 &= !0x3;
                shape.attr3 &= !0xf;
                let info = &mut model.doc_info;
                let index = info.para_shapes.iter().position(|known| {
                    let mut known = known.clone();
                    known.raw_data = None;
                    known == shape
                }).unwrap_or(info.para_shapes.len());
                if index == info.para_shapes.len() {
                    info.para_shapes.push(shape);
                }
                let new_para = u16::try_from(index).map_err(|_| unsupported)?;
                let stored_character = u16::try_from(new_character).map_err(|_| unsupported)?;
                match found {
                    Some(id) => {
                        if (para, character) != (new_para, new_character) {
                            let style = &mut info.styles[id];
                            (style.para_shape_id, style.char_shape_id, style.raw_data) = (new_para, stored_character, None);
                            moved.push((u8::try_from(id).map_err(|_| unsupported)?, (para, character), (new_para, new_character)));
                        }
                    }
                    None => {
                        let id = u8::try_from(info.styles.len()).map_err(|_| unsupported)?;
                        info.styles.push(Style {
                            raw_data: None, local_name: entry.name.clone(), english_name: String::new(), style_type: 0,
                            next_style_id: id, lang_id: 1042, para_shape_id: new_para, char_shape_id: stored_character, lock_form: false,
                        });
                        added = true;
                    }
                }
                info.raw_stream_dirty = true;
            }
            if moved.is_empty() && !added {
                return Ok(false);
            }
            for section in &mut core.document_mut().sections {
                follow(&mut section.paragraphs, &moved);
                section.raw_stream = None;
            }
            if !moved.is_empty() {
                // Every paragraph and cell is laid out again with the styles' new sizes and gaps.
                core.relayout_for_compatible_document();
            }
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentFormat, NewDocument};

    #[test]
    fn a_set_changes_known_styles_and_adds_missing_ones() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let entry = |name: &str, size| StyleSetEntry {
            name: name.to_owned(), size, bold: true, color: [0, 0, 0], alignment: ParagraphAlignment::Left,
            margin_left: 0, indent: 0, spacing_before: 0, spacing_after: 200, line_spacing: 160,
        };
        let set = [entry("바탕글", 1100), entry("표제", 2000)];
        assert_eq!(document.apply_style_set(&set), Ok(true));
        assert_eq!(document.apply_style_set(&set), Ok(false));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            let styles = reopened.paragraph_style_declarations();
            let size = |name: &str| {
                let id = styles.iter().find(|(_, known)| known == name).unwrap().0;
                reopened.paragraph_style_details(id).unwrap().font_size
            };
            assert_eq!((size("바탕글"), size("표제")), (1100, 2000), "{format:?}");
        }
    }
}
