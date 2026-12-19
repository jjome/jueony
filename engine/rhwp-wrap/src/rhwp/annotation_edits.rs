//! Changes to memos, 각주/미주 and 양식 개체 wherever they are ([`AnnotationEdit`]), each one edit.

use ::rhwp::document_core::queries::field_query::{FieldLocation, NestedEntry};
use ::rhwp::model::control::{AutoNumber, AutoNumberType, Control, FormObject};
use ::rhwp::model::footnote::{Endnote, Footnote};
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::DocumentCore;

use super::annotations::{location_of, memo_shapes, note_text, MEMO_LINES, MEMO_SHAPE};
use super::EngineDocument;
use crate::{AnnotationEdit, ControlPlace, EditDocumentError, FormData, MemoShape};

const FAILED: EditDocumentError = EditDocumentError::EditFailed;
const MISSING: EditDocumentError = EditDocumentError::ParagraphNotFound;
const REFUSED: EditDocumentError = EditDocumentError::UnsupportedContent;

impl EngineDocument {
    pub(crate) fn edit_annotation(&mut self, edit: &AnnotationEdit) -> Result<(), EditDocumentError> {
        self.atomic_edit(|core| match edit {
            AnnotationEdit::InsertMemo { paragraph, bytes, last: Some((after, end)), text, author, created, .. } if *after > 0 => {
                let location = location_of(core, paragraph).ok_or(MISSING)?;
                let mut ending = location.clone();
                match ending.nested_path.last_mut() {
                    None => ending.para_index += after,
                    Some(NestedEntry::TableCell { para_index, .. } | NestedEntry::TextBox { para_index, .. }) => *para_index += after,
                }
                let scalar = |core: &DocumentCore, location: &FieldLocation, byte: usize| core.paragraph_at(location)
                    .and_then(|holder| holder.text.get(..byte)).map(|before| before.chars().count());
                let (Some(start), Some(end)) = (scalar(core, &location, bytes.start), scalar(core, &ending, *end)) else {
                    return Err(EditDocumentError::InvalidRange);
                };
                core.memo_insert_over(&location, start, *after, end, text, author, *created).map(drop).map_err(|_| REFUSED)
            }
            AnnotationEdit::InsertMemo { paragraph, bytes, word, text, author, created, .. } => {
                let location = location_of(core, paragraph).ok_or(MISSING)?;
                let holder = core.paragraph_at(&location).ok_or(FAILED)?;
                let scalar = |byte: usize| holder.text.get(..byte).map(|before| before.chars().count());
                let (Some(start), Some(end)) = (scalar(bytes.start), scalar(bytes.end)) else { return Err(EditDocumentError::InvalidRange) };
                let (start, end) = if *word && start == end { word_around(&holder.text, start) } else { (start, end) };
                core.memo_insert(&location, start, end, text, author, *created).map(drop).map_err(|_| REFUSED)
            }
            AnnotationEdit::SetMemo { place, text } => {
                let location = location_of(core, &place.paragraph).ok_or(MISSING)?;
                core.memo_replace_text(&location, place.control, text).map_err(|_| REFUSED)
            }
            AnnotationEdit::DeleteMemo(place) => {
                let location = location_of(core, &place.paragraph).ok_or(MISSING)?;
                core.memo_remove(&location, place.control).map_err(|_| REFUSED)
            }
            AnnotationEdit::MemoShape { shape, section } => {
                set_memo_shape(core, shape, *section);
                Ok(())
            }
            AnnotationEdit::DeleteNote(place) => {
                let location = location_of(core, &place.paragraph).ok_or(MISSING)?;
                let endnote = match core.paragraph_at(&location).and_then(|paragraph| paragraph.controls.get(place.control)) {
                    Some(Control::Footnote(_)) => false,
                    Some(Control::Endnote(_)) => true,
                    _ => return Err(EditDocumentError::InvalidRange),
                };
                core.take_control_at(&location, place.control).ok_or(FAILED)?;
                core.renumber_note_numbers(endnote);
                core.relayout_location(&location);
                Ok(())
            }
            AnnotationEdit::ConvertNotes(places) => convert_notes(core, places),
            AnnotationEdit::RestoreNoteNumber(place) => restore_note_number(core, place),
            AnnotationEdit::SetForms(forms) => forms.iter().try_for_each(|(place, data)| set_form(core, place, data)),
            AnnotationEdit::DeleteForms(places) => {
                // From the last of a paragraph back, so the ones before keep their places.
                let mut places: Vec<&ControlPlace> = places.iter().collect();
                places.sort_by_key(|place| std::cmp::Reverse(place.control));
                for place in places {
                    let location = location_of(core, &place.paragraph).ok_or(MISSING)?;
                    if !matches!(core.paragraph_at(&location).and_then(|paragraph| paragraph.controls.get(place.control)), Some(Control::Form(_))) {
                        return Err(EditDocumentError::InvalidRange);
                    }
                    core.take_control_at(&location, place.control).ok_or(FAILED)?;
                    core.relayout_location(&location);
                }
                Ok(())
            }
            AnnotationEdit::FormFont { places, font, size, bold, italic, color } => {
                for place in places {
                    let location = location_of(core, &place.paragraph).ok_or(MISSING)?;
                    let base = match core.paragraph_at(&location).and_then(|paragraph| paragraph.controls.get(place.control)) {
                        Some(Control::Form(form)) => form.properties.get("CharShapeID").and_then(|id| id.parse().ok()).unwrap_or(0),
                        _ => return Err(EditDocumentError::InvalidRange),
                    };
                    let shape = core.form_character_shape(base, font, *size, *bold, *italic);
                    let paragraph = core.paragraph_at_mut(&location).ok_or(FAILED)?;
                    if let Some(Control::Form(form)) = paragraph.controls.get_mut(place.control) {
                        form.properties.insert("CharShapeID".into(), shape.to_string());
                        form.properties.insert("FollowContext".into(), "0".into());
                        form.fore_color = *color;
                    }
                    core.relayout_location(&location);
                }
                Ok(())
            }
        })
    }
}

/// The word at scalar `at` of `text`: the letters up to the blanks on each side.
fn word_around(text: &str, at: usize) -> (usize, usize) {
    let letters: Vec<char> = text.chars().collect();
    let blank = |index: usize| letters[index].is_whitespace() || letters[index].is_control();
    let start = (0..at).rev().find(|&index| blank(index)).map_or(0, |index| index + 1);
    let end = (at..letters.len()).find(|&index| blank(index)).unwrap_or(letters.len());
    (start, end)
}

fn hex(color: u32) -> String {
    format!("#{:02X}{:02X}{:02X}", color & 0xff, color >> 8 & 0xff, color >> 16 & 0xff)
}

fn memo_shape_xml(number: usize, shape: &MemoShape) -> String {
    format!(
        r#"<hh:memoPr id="{number}" width="{}" lineWidth="{}" lineType="{}" lineColor="{}" fillColor="{}" activeColor="{}" memoType="NOMAL"/>"#,
        shape.width, shape.weight, shape.line, hex(shape.edge), hex(shape.fill), hex(shape.active),
    )
}

/// Adds `shape` to the document's 메모 모양 list, or finds it there; gives its number, from 1.
fn register_memo_shape(core: &mut DocumentCore, shape: &MemoShape) -> u16 {
    const CLOSE: &str = "</hh:memoProperties>";
    let known = memo_shapes(core);
    if let Some(index) = known.iter().position(|other| other == shape) {
        return index as u16 + 1;
    }
    let number = known.len() + 1;
    let line = MEMO_LINES.iter().find(|(name, _)| *name == shape.line).map_or(1, |(_, code)| *code);
    let mut data = Vec::with_capacity(22);
    data.extend_from_slice(&shape.width.to_le_bytes());
    data.extend_from_slice(&[line, shape.weight]);
    for word in [shape.edge, shape.fill, shape.active, 0] {
        data.extend_from_slice(&word.to_le_bytes());
    }
    let info = &mut core.document_mut().doc_info;
    info.extra_records.push(::rhwp::model::document::RawRecord { tag_id: MEMO_SHAPE, level: 1, data });
    info.memo_shape_count = number as u32;
    // The list as HWPX keeps it: the stored one with the new entry, or one made from the records.
    let stored = info.memo_properties_xml.as_deref()
        .and_then(|xml| Some(xml.get(xml.find('>')? + 1..xml.rfind(CLOSE)?)?.to_owned()));
    let inner = stored.unwrap_or_else(|| known.iter().enumerate().map(|(index, shape)| memo_shape_xml(index + 1, shape)).collect());
    info.memo_properties_xml = Some(format!(
        r#"<hh:memoProperties itemCnt="{number}">{inner}{}{CLOSE}"#, memo_shape_xml(number, shape),
    ));
    info.raw_stream = None;
    number as u16
}

/// 메모 모양: the section's shape and, as HWP keeps it, the shape number in each memo's command.
fn set_memo_shape(core: &mut DocumentCore, shape: &MemoShape, section: Option<usize>) {
    let number = register_memo_shape(core, shape);
    let wanted = |index: usize| section.is_none() || section == Some(index);
    for (_, model) in core.document_mut().sections.iter_mut().enumerate().filter(|(index, _)| wanted(*index)) {
        model.section_def.memo_shape_id = number;
        for control in model.paragraphs.iter_mut().flat_map(|paragraph| &mut paragraph.controls) {
            if let Control::SectionDef(definition) = control {
                definition.memo_shape_id = number;
            }
        }
        model.raw_stream = None;
    }
    let part = number.to_string();
    for memo in core.memo_records() {
        if !wanted(memo.location.section_index) {
            continue;
        }
        let Some(paragraph) = core.paragraph_at_mut(&memo.location) else { continue };
        if let Some(Control::Field(field)) = paragraph.controls.get_mut(memo.control) {
            let mut parts: Vec<&str> = field.command.split('/').collect();
            if let Some(id) = parts.get_mut(1) {
                *id = &part;
            }
            let command = parts.join("/");
            field.command = command;
            // The parameters are written again from the command.
            field.raw_parameters_xml = None;
            field.parameters = Default::default();
        }
    }
}

fn set_form(core: &mut DocumentCore, place: &ControlPlace, data: &FormData) -> Result<(), EditDocumentError> {
    let location = location_of(core, &place.paragraph).ok_or(MISSING)?;
    let paragraph = core.paragraph_at_mut(&location).ok_or(FAILED)?;
    let Some(Control::Form(form)) = paragraph.controls.get_mut(place.control) else { return Err(EditDocumentError::InvalidRange) };
    let form: &mut FormObject = form;
    form.name.clone_from(&data.name);
    form.caption.clone_from(&data.caption);
    form.text.clone_from(&data.text);
    form.value = data.value;
    (form.width, form.height) = (data.width, data.height);
    (form.common.width, form.common.height) = (data.width, data.height);
    (form.fore_color, form.back_color, form.enabled) = (data.fore, data.back, data.enabled);
    form.properties.retain(|key, _| !key.starts_with("listItem"));
    for (key, value) in &data.properties {
        form.properties.insert(key.clone(), value.clone());
    }
    for (index, (value, shown)) in data.items.iter().enumerate() {
        form.properties.insert(format!("listItem{index}"), value.clone());
        form.properties.insert(format!("listItemDisplay{index}"), shown.clone());
    }
    // The list HWP stores beside the object is written again from the new one; other data stays.
    if let Some(stored) = paragraph.ctrl_data_records.get_mut(place.control) {
        if stored.as_ref().is_some_and(|record| record.get(6..8) == Some(&[0x4a, 0x4f])) {
            *stored = None;
        }
    }
    core.relayout_location(&location);
    Ok(())
}

/// The paragraph style of 각주 or 미주: its number, paragraph and character shapes.
fn note_style(core: &DocumentCore, endnote: bool) -> Option<(u8, u16, u32)> {
    let (local, english) = if endnote { ("미주", "Endnote") } else { ("각주", "Footnote") };
    core.document().doc_info.styles.iter().enumerate()
        .find(|(_, style)| style.style_type == 0 && (style.local_name == local || style.english_name.eq_ignore_ascii_case(english)))
        .and_then(|(index, style)| Some((u8::try_from(index).ok()?, style.para_shape_id, u32::from(style.char_shape_id))))
}

/// A note's paragraphs as the other kind's: its number, and its style where the note used it.
fn other_kind(mut paragraphs: Vec<Paragraph>, to_endnote: bool, styles: &[Option<(u8, u16, u32)>; 2]) -> Vec<Paragraph> {
    for paragraph in &mut paragraphs {
        if let (Some(old), Some(new)) = (styles[usize::from(!to_endnote)], styles[usize::from(to_endnote)]) {
            if paragraph.style_id == old.0 {
                paragraph.style_id = new.0;
                if paragraph.para_shape_id == old.1 {
                    paragraph.para_shape_id = new.1;
                }
                for shape in paragraph.char_shapes.iter_mut().filter(|shape| shape.char_shape_id == old.2) {
                    shape.char_shape_id = new.2;
                }
            }
        }
        for inner in &mut paragraph.controls {
            if let Control::AutoNumber(number) = inner {
                if matches!(number.number_type, AutoNumberType::Footnote | AutoNumberType::Endnote) {
                    number.number_type = if to_endnote { AutoNumberType::Endnote } else { AutoNumberType::Footnote };
                }
            }
        }
    }
    paragraphs
}

fn convert_notes(core: &mut DocumentCore, places: &[ControlPlace]) -> Result<(), EditDocumentError> {
    let styles = [note_style(core, false), note_style(core, true)];
    let mut changed: Vec<(String, FieldLocation)> = Vec::new();
    for place in places {
        let location = location_of(core, &place.paragraph).ok_or(MISSING)?;
        let control = core.paragraph_at_mut(&location).and_then(|paragraph| paragraph.controls.get_mut(place.control)).ok_or(FAILED)?;
        let new = match control {
            Control::Footnote(note) => Control::Endnote(Box::new(Endnote {
                number: note.number, paragraphs: other_kind(std::mem::take(&mut note.paragraphs), true, &styles), user_char: note.user_char,
                before_decoration_letter: note.before_decoration_letter, after_decoration_letter: note.after_decoration_letter,
                number_shape: note.number_shape, instance_id: note.instance_id, list_header_property: note.list_header_property,
                decoration_is_user_char: note.decoration_is_user_char,
            })),
            Control::Endnote(note) => Control::Footnote(Box::new(Footnote {
                number: note.number, paragraphs: other_kind(std::mem::take(&mut note.paragraphs), false, &styles), user_char: note.user_char,
                before_decoration_letter: note.before_decoration_letter, after_decoration_letter: note.after_decoration_letter,
                number_shape: note.number_shape, instance_id: note.instance_id, list_header_property: note.list_header_property,
                decoration_is_user_char: note.decoration_is_user_char,
            })),
            _ => return Err(EditDocumentError::InvalidRange),
        };
        *control = new;
        core.apply_note_shape_at(&location, place.control);
        let key = format!("{location:?}");
        if !changed.iter().any(|(other, _)| *other == key) {
            changed.push((key, location));
        }
    }
    core.renumber_note_numbers(false);
    core.renumber_note_numbers(true);
    changed.iter().for_each(|(_, location)| core.relayout_location(location));
    Ok(())
}

/// 번호 다시 삽입: the note's number back at the start of its text, where Hangul puts it.
fn restore_note_number(core: &mut DocumentCore, place: &ControlPlace) -> Result<(), EditDocumentError> {
    const SLOT: u32 = 8;
    let location = location_of(core, &place.paragraph).ok_or(MISSING)?;
    let control = core.paragraph_at_mut(&location).and_then(|paragraph| paragraph.controls.get_mut(place.control)).ok_or(FAILED)?;
    let (kind, number, suffix, paragraphs) = match control {
        Control::Footnote(note) => (AutoNumberType::Footnote, note.number, note.after_decoration_letter, &mut note.paragraphs),
        Control::Endnote(note) => (AutoNumberType::Endnote, note.number, note.after_decoration_letter, &mut note.paragraphs),
        _ => return Err(EditDocumentError::InvalidRange),
    };
    if note_text(paragraphs, kind).1 {
        return Err(EditDocumentError::InvalidRange);
    }
    let first = paragraphs.first_mut().ok_or(FAILED)?;
    // The number stands at a blank of its own; the blank after it may still be there.
    let spaced = first.text.starts_with(' ');
    let (scalars, units) = if spaced { (1, SLOT) } else { (2, SLOT + 1) };
    first.align_ctrl_data_records();
    first.text.insert_str(0, if spaced { " " } else { "  " });
    first.char_offsets.iter_mut().for_each(|offset| *offset += units);
    first.char_offsets.splice(0..0, [0, SLOT].into_iter().take(scalars));
    for shape in first.char_shapes.iter_mut().filter(|shape| shape.start_pos != 0) {
        shape.start_pos += units;
    }
    for line in first.line_segs.iter_mut().skip(1) {
        line.text_start += units;
    }
    for tag in &mut first.range_tags {
        tag.start += units;
        tag.end += units;
    }
    for range in &mut first.field_ranges {
        range.start_char_idx += scalars;
        range.end_char_idx += scalars;
        range.control_idx += 1;
    }
    first.controls.insert(0, Control::AutoNumber(AutoNumber {
        number_type: kind, format: 0, superscript: false, number, assigned_number: number, user_symbol: '\0', prefix_char: '\0',
        suffix_char: char::from_u32(u32::from(suffix)).filter(|ch| *ch != '\0').unwrap_or(')'),
    }));
    first.ctrl_data_records.insert(0, None);
    first.char_count += units;
    first.control_mask |= 1 << 0x12;
    first.has_para_text = true;
    core.apply_note_shape_at(&location, place.control);
    core.renumber_note_numbers(kind == AutoNumberType::Endnote);
    core.relayout_location(&location);
    Ok(())
}
