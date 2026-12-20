//! How each [`StoryEdit`](super::story_edit::StoryEdit) changes the model: paragraphs are read as
//! a [`Flow`], changed and written back, and laid out again by the engine. 차례 and 참고 문헌
//! blocks are in `story_block`.

use ::rhwp::document_core::{story_lists, StoryPlace};
use ::rhwp::model::control::{AutoNumber, AutoNumberType, Control, Field, FieldType, Parameter, ParameterList};
use ::rhwp::model::paragraph::{ColumnBreakType, Paragraph};
use ::rhwp::model::style::{Alignment, CharShapeMods, LineSpacingType, ParaShapeMods, UnderlineType};
use ::rhwp::DocumentCore;

use super::story_edit::{
    byte_scalar, field_text_stays, StoryCharacterFormat, StoryEdit, StoryEditOutcome, StoryField, StoryFormat, StoryParagraphFormat,
    BIBLIOGRAPHY_ID, CITATION_ID, CONTENTS_ID, MAX_DEPTH, TITLE_SLOT,
};
use super::story_block as block;
use super::story_flow::{Flow, Item, Slot};
use crate::EditDocumentError;

pub(super) type Outcome = Result<StoryEditOutcome, EditDocumentError>;

/// Makes `edit` in the model.
pub(super) fn apply(core: &mut DocumentCore, edit: &StoryEdit) -> Outcome {
    match edit {
        StoryEdit::Replace { changes, format } => replace(core, changes, format),
        StoryEdit::RemoveControls { targets, keep_text } => remove_controls(core, targets, *keep_text),
        StoryEdit::InsertPageNumber { at, total } => insert_page_number(core, at, *total),
        StoryEdit::InsertField { at, field, shown } => insert_field(core, at, field, shown),
        StoryEdit::InsertBlock { at, field, lines, tabs } => block::insert_block(core, at, field.as_ref(), lines, *tabs),
        StoryEdit::SetBlock { at, command, lines } => block::set_block(core, at, command.as_deref(), lines),
        StoryEdit::SetFields { fields } => set_fields(core, fields),
        StoryEdit::Many(edits) => {
            let mut all = StoryEditOutcome::default();
            for edit in edits {
                let one = apply(core, edit)?;
                all.changed += one.changed;
                all.kept += one.kept;
                all.after = one.after.or(all.after);
            }
            Ok(all)
        }
    }
}

pub(super) fn index_in_list(place: &StoryPlace) -> usize {
    place.steps.last().map_or(place.root, |step| step.2)
}

pub(super) fn paragraph_at<'a>(core: &'a DocumentCore, place: &StoryPlace) -> Option<&'a Paragraph> {
    core.story_list(place)?.get(index_in_list(place))
}

fn paragraph_at_mut<'a>(core: &'a mut DocumentCore, place: &StoryPlace) -> Option<&'a mut Paragraph> {
    core.story_list_mut(place)?.get_mut(index_in_list(place))
}

/// Paragraph `index` of the list `place` stands in.
pub(super) fn sibling(place: &StoryPlace, index: usize) -> StoryPlace {
    let mut place = place.clone();
    match place.steps.last_mut() {
        Some(step) => step.2 = index,
        None => place.root = index,
    }
    place
}

const ALIGNMENTS: [Alignment; 6] =
    [Alignment::Justify, Alignment::Left, Alignment::Right, Alignment::Center, Alignment::Distribute, Alignment::Split];

fn character_mods(core: &mut DocumentCore, format: &StoryCharacterFormat) -> Option<CharShapeMods> {
    if *format == StoryCharacterFormat::default() {
        return None;
    }
    let color = |value: Option<[u8; 3]>| value.map(|[red, green, blue]| u32::from_le_bytes([red, green, blue, 0]));
    let flag = |value: Option<bool>| value.map(u8::from);
    let mut font_ids = None;
    if let Some(name) = &format.font {
        let mut ids = [0_u16; 7];
        for (language, slot) in ids.iter_mut().enumerate() {
            let found = core.find_or_create_font_id_for_lang(language, name);
            let found = if found < 0 { core.find_or_create_font_id_native(name) } else { found };
            *slot = u16::try_from(found).unwrap_or(0);
        }
        font_ids = Some(ids);
    }
    Some(CharShapeMods {
        bold: format.bold, italic: format.italic, strikethrough: format.strike,
        underline_type: format.underline.map(|on| if on { UnderlineType::Bottom } else { UnderlineType::None }),
        outline_type: flag(format.outline), shadow_type: flag(format.shadow), emboss: format.emboss, engrave: format.engrave,
        superscript: format.superscript, subscript: format.subscript, base_size: format.size,
        text_color: color(format.color), shade_color: color(format.shade),
        ratios: format.ratio.map(|ratio| [ratio; 7]), spacings: format.spacing.map(|spacing| [spacing; 7]),
        font_ids, ..Default::default()
    })
}

fn paragraph_mods(format: &StoryParagraphFormat) -> Option<ParaShapeMods> {
    if *format == StoryParagraphFormat::default() {
        return None;
    }
    Some(ParaShapeMods {
        alignment: format.alignment.and_then(|code| ALIGNMENTS.get(usize::from(code)).copied()),
        margin_left: format.left, margin_right: format.right, indent: format.first_line,
        spacing_before: format.before, spacing_after: format.after,
        line_spacing: format.line_spacing, line_spacing_type: format.line_spacing.map(|_| LineSpacingType::Percent),
        ..Default::default()
    })
}

type Span<'a> = (std::ops::Range<usize>, Option<&'a str>);

pub(super) fn replace(
    core: &mut DocumentCore, changes: &[(StoryPlace, std::ops::Range<usize>, Option<String>)], format: &StoryFormat,
) -> Outcome {
    let character = character_mods(core, &format.character);
    let paragraph_change = paragraph_mods(&format.paragraph);
    let style = match format.style {
        Some(id) => {
            let style = core.document().doc_info.styles.get(usize::from(id)).ok_or(EditDocumentError::InvalidRange)?;
            Some((id, style.style_type, style.para_shape_id, u32::from(style.char_shape_id)))
        }
        None => None,
    };
    let mut grouped: std::collections::BTreeMap<&StoryPlace, Vec<Span<'_>>> = std::collections::BTreeMap::new();
    for (place, bytes, text) in changes {
        grouped.entry(place).or_default().push((bytes.clone(), text.as_deref()));
    }
    let mut outcome = StoryEditOutcome::default();
    let mut touched = Vec::new();
    for (place, mut group) in grouped {
        group.sort_by_key(|(bytes, _)| bytes.start);
        if group.windows(2).any(|pair| pair[1].0.start < pair[0].0.end) {
            return Err(EditDocumentError::InvalidRange);
        }
        let paragraph = paragraph_at(core, place).ok_or(EditDocumentError::ParagraphNotFound)?;
        let mut spans: Vec<(usize, usize, Option<&str>)> = Vec::new();
        for (bytes, text) in &group {
            let start = byte_scalar(&paragraph.text, bytes.start).ok_or(EditDocumentError::InvalidRange)?;
            let end = byte_scalar(&paragraph.text, bytes.end).ok_or(EditDocumentError::InvalidRange)?;
            if text.is_some_and(|text| text.chars().any(|ch| ch.is_control() && ch != '\t' && ch != '\n')) {
                return Err(EditDocumentError::InvalidRange);
            }
            spans.push((start, end, *text));
        }
        let (old_shape, old_style) = (paragraph.para_shape_id, paragraph.style_id);
        let Some(mut flow) = Flow::read(paragraph) else {
            outcome.kept += spans.len();
            continue;
        };
        let mut changed = 0;
        for &(start, end, text) in spans.iter().rev() {
            let length = text.map_or(end - start, |text| text.chars().count());
            let taken = match text {
                Some(text) => flow.replace_text(start, end, text),
                None => true,
            };
            if !taken {
                outcome.kept += 1;
                continue;
            }
            if let Some((_, 1, _, shape)) = style {
                flow.reshape(start, start + length, &mut |_| shape);
            }
            if let Some(mods) = &character {
                let document = core.document_mut();
                flow.reshape(start, start + length, &mut |old| document.find_or_create_char_shape(old, mods));
            }
            changed += 1;
        }
        if changed == 0 {
            continue;
        }
        let (mut shape_id, mut style_id) = (old_shape, old_style);
        if let Some((id, 0, shape, characters)) = style {
            // A paragraph style gives its paragraph shape, and its characters to those that had
            // the old style's own.
            let old_characters = core.document().doc_info.styles.get(usize::from(old_style)).map(|style| u32::from(style.char_shape_id));
            style_id = id;
            shape_id = shape;
            for slot in &mut flow.slots {
                if Some(slot.shape) == old_characters {
                    slot.shape = characters;
                }
            }
            if Some(flow.end_shape) == old_characters {
                flow.end_shape = characters;
            }
        }
        if let Some(mods) = &paragraph_change {
            shape_id = core.document_mut().find_or_create_para_shape(shape_id, mods);
        }
        let paragraph = paragraph_at_mut(core, place).ok_or(EditDocumentError::EditFailed)?;
        flow.write(paragraph);
        paragraph.para_shape_id = shape_id;
        paragraph.style_id = style_id;
        outcome.changed += changed;
        touched.push(place.clone());
    }
    if touched.is_empty() && outcome.kept > 0 {
        return Err(EditDocumentError::UnsupportedContent);
    }
    if !touched.is_empty() {
        core.relayout_story_places_native(&touched, false);
    }
    Ok(outcome)
}

/// Places below `owner` after the controls `gone` left it: those inside a control that went are
/// dropped, and a later control's places take its new index.
fn follow_removed(touched: &mut Vec<StoryPlace>, owner: &StoryPlace, gone: &[usize]) {
    let depth = owner.steps.len();
    touched.retain_mut(|place| {
        let below = place.section == owner.section && place.master == owner.master && place.root == owner.root
            && place.steps.len() > depth && place.steps[..depth] == owner.steps[..];
        if !below {
            return true;
        }
        let control = place.steps[depth].0;
        if gone.contains(&control) {
            return false;
        }
        place.steps[depth].0 = control - gone.iter().filter(|index| **index < control).count();
        true
    });
}

/// Takes the `index`th item of `flow` that `is` picks out of the row.
fn take_item(flow: &mut Flow, index: usize, is: impl Fn(&Item) -> bool) -> bool {
    let found = flow.slots.iter().enumerate().filter(|(_, slot)| is(&slot.item)).nth(index).map(|(at, _)| at);
    if let Some(at) = found {
        flow.slots.remove(at);
    }
    found.is_some()
}

pub(super) fn remove_controls(core: &mut DocumentCore, targets: &[(StoryPlace, usize)], keep_text: Option<bool>) -> Outcome {
    let mut outcome = StoryEditOutcome::default();
    let mut touched: Vec<StoryPlace> = Vec::new();
    let mut sections = Vec::new();
    let mut grouped: std::collections::BTreeMap<StoryPlace, Vec<usize>> = std::collections::BTreeMap::new();
    for (place, slot) in targets {
        grouped.entry(place.clone()).or_default().push(*slot);
    }
    // The deepest first: a control inside an object goes before the object itself, so every
    // place still names what it did.
    let mut grouped: Vec<(StoryPlace, Vec<usize>)> = grouped.into_iter().collect();
    grouped.sort_by_key(|(place, _)| std::cmp::Reverse(place.steps.len()));
    let mut closings: Vec<(StoryPlace, u32)> = Vec::new();
    for (place, slots) in &grouped {
        let Some(original) = paragraph_at(core, place) else { continue };
        let Some(mut flow) = Flow::read(original) else {
            outcome.kept += slots.len();
            continue;
        };
        let mut paragraph = original.clone();
        let mut removed = 0;
        let mut gone = Vec::new();
        let mut titles: Vec<usize> = slots.iter().filter_map(|slot| slot.checked_sub(TITLE_SLOT)).collect();
        titles.sort_unstable();
        for index in titles.into_iter().rev() {
            removed += usize::from(take_item(&mut flow, index, |item| matches!(item, Item::Title(_))));
        }
        let outermost = place.steps.is_empty() && place.master.is_none();
        for &slot in slots.iter().filter(|slot| **slot < TITLE_SLOT) {
            let taken = match original_control(core, place, slot) {
                None => false,
                Some(Control::SectionDef(_)) => {
                    // 구역 시작 goes by joining the section to the one before it.
                    if outermost && place.section > 0 && place.root == 0 {
                        sections.push(place.section);
                        outcome.changed += 1;
                    } else {
                        outcome.kept += 1;
                    }
                    false
                }
                // The section's own columns belong to it.
                Some(Control::ColumnDef(_)) if outermost && place.root == 0 => {
                    outcome.kept += 1;
                    false
                }
                Some(Control::ColumnDef(_)) => {
                    paragraph.column_type = ColumnBreakType::None;
                    paragraph.raw_break_type &= !0x02;
                    flow.remove_control(slot, false)
                }
                Some(Control::Field(field)) => {
                    let whole = flow.field_text(slot).is_some();
                    let stays = keep_text.unwrap_or_else(|| field_text_stays(field));
                    if !whole {
                        closings.push((place.clone(), field.field_id));
                    }
                    flow.remove_control(slot, whole && !stays)
                }
                Some(_) => flow.remove_control(slot, false),
            };
            if taken {
                removed += 1;
                gone.push(slot);
            }
        }
        if removed > 0 {
            flow.write(&mut paragraph);
            *paragraph_at_mut(core, place).ok_or(EditDocumentError::EditFailed)? = paragraph;
            outcome.changed += removed;
            follow_removed(&mut touched, place, &gone);
            touched.push(place.clone());
        }
    }
    // The end of a field that ran over several paragraphs stands in a later paragraph.
    for (place, id) in closings {
        let from = index_in_list(&place);
        let Some(list) = core.story_list_mut(&place) else { continue };
        for (at, paragraph) in list.iter_mut().enumerate().skip(from + 1) {
            let Some(end) = paragraph.orphan_field_ends.iter().position(|end| end.begin_id_ref == id) else { continue };
            let mut flow = Flow::read(paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
            take_item(&mut flow, end, |item| matches!(item, Item::OrphanEnd(_)));
            flow.write(paragraph);
            touched.push(sibling(&place, at));
            break;
        }
    }
    sections.sort_unstable();
    sections.dedup();
    for section in sections.iter().rev() {
        join_section(core, *section)?;
    }
    if !sections.is_empty() {
        // Places after a joined section have moved: the whole body is laid out again.
        touched = core.document().sections.iter().enumerate().flat_map(|(section, body)| {
            (0..body.paragraphs.len()).map(move |root| StoryPlace { section, master: None, root, steps: Vec::new() })
        }).collect();
    }
    if touched.is_empty() {
        return if outcome.kept > 0 { Err(EditDocumentError::UnsupportedContent) } else { Ok(outcome) };
    }
    core.relayout_story_places_native(&touched, !sections.is_empty());
    Ok(outcome)
}

fn original_control<'a>(core: &'a DocumentCore, place: &StoryPlace, slot: usize) -> Option<&'a Control> {
    paragraph_at(core, place)?.controls.get(slot)
}

/// Section `right`'s paragraphs go on at the end of the section before it, whose settings they
/// take.
fn join_section(core: &mut DocumentCore, right: usize) -> Result<(), EditDocumentError> {
    let document = core.document_mut();
    if right == 0 || right >= document.sections.len() {
        return Err(EditDocumentError::InvalidRange);
    }
    let mut moved = document.sections.remove(right);
    if let Some(first) = moved.paragraphs.first_mut() {
        let mut flow = Flow::read(first).ok_or(EditDocumentError::UnsupportedContent)?;
        let definitions: Vec<usize> = first.controls.iter().enumerate()
            .filter(|(_, control)| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_))).map(|(index, _)| index).collect();
        for id in definitions {
            flow.remove_control(id, false);
        }
        flow.write(first);
        first.column_type = ColumnBreakType::None;
        first.raw_break_type = 0;
        first.page_break_synthesized = false;
    }
    let left = document.sections.get_mut(right - 1).ok_or(EditDocumentError::EditFailed)?;
    if let Some(last) = left.paragraphs.last_mut() {
        last.char_count_msb = false;
    }
    left.paragraphs.append(&mut moved.paragraphs);
    left.raw_stream = None;
    document.doc_properties.section_count = u16::try_from(document.sections.len()).map_err(|_| EditDocumentError::EditFailed)?;
    document.doc_properties.raw_data = None;
    document.doc_info.raw_stream_dirty = true;
    Ok(())
}

pub(super) fn insert_page_number(core: &mut DocumentCore, at: &(StoryPlace, usize), total: bool) -> Outcome {
    let (place, byte) = at;
    let paragraph = paragraph_at(core, place).ok_or(EditDocumentError::ParagraphNotFound)?;
    let scalar = byte_scalar(&paragraph.text, *byte).ok_or(EditDocumentError::InvalidRange)?;
    let mut flow = Flow::read(paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
    let number = AutoNumber {
        number_type: if total { AutoNumberType::TotalPage } else { AutoNumberType::Page }, number: 1, assigned_number: 1, ..Default::default()
    };
    let slot = flow.insertion_slot(scalar);
    let shape = flow.shape_near(slot);
    let id = flow.fresh_id();
    flow.slots.insert(slot, Slot { item: Item::Control { id, item: Box::new(Control::AutoNumber(number)), data: None, blank: true }, shape });
    flow.write(paragraph_at_mut(core, place).ok_or(EditDocumentError::EditFailed)?);
    core.relayout_story_places_native(std::slice::from_ref(place), false);
    Ok(StoryEditOutcome { changed: 1, kept: 0, after: Some((place.clone(), byte + 1)) })
}

fn highest_field_id(paragraphs: &[Paragraph], depth: usize) -> u32 {
    let mut most = 0;
    for control in paragraphs.iter().flat_map(|paragraph| &paragraph.controls) {
        if let Control::Field(field) = control {
            most = most.max(field.field_id);
        }
        if depth < MAX_DEPTH {
            for list in story_lists(control) {
                most = most.max(highest_field_id(list, depth + 1));
            }
        }
    }
    most
}

/// A field ID above every field's of the document, with room for the links that go in with it.
pub(super) fn fresh_field_id(core: &DocumentCore) -> u32 {
    let used = core.document().sections.iter().map(|section| highest_field_id(&section.paragraphs, 0)).max().unwrap_or(0);
    used.checked_add(1).filter(|id| *id < u32::MAX - 100_000).unwrap_or(0x1A00_0001)
}

pub(super) fn field_control(field: &StoryField, id: u32) -> Field {
    let (field_type, ctrl_id, raw_type, command) = match field {
        StoryField::Contents { command } => (FieldType::TableOfContents, CONTENTS_ID, None, command),
        StoryField::Citation { command } => (FieldType::Unknown, CITATION_ID, Some("CITATION".to_owned()), command),
        StoryField::Bibliography { command } => (FieldType::Unknown, BIBLIOGRAPHY_ID, Some("BIBLIOGRAPHY".to_owned()), command),
    };
    Field {
        field_type, ctrl_id, raw_type, command: command.clone(), field_id: id, extra_properties: 0x8, parameters: command_parameters(command),
        ..Default::default()
    }
}

/// `Prop` and `Command`, which Hangul writes for every field.
fn command_parameters(command: &str) -> ParameterList {
    ParameterList { name: Some(String::new()), items: vec![
        Parameter::Integer { name: Some("Prop".to_owned()), value: 8 },
        Parameter::String { name: Some("Command".to_owned()), value: command.to_owned(), preserve_space: false },
    ] }
}

pub(super) fn set_command(field: &mut Field, command: &str) {
    if field.command != command {
        field.command = command.to_owned();
        field.parameters = command_parameters(command);
        field.raw_parameters_xml = None;
    }
}

pub(super) fn plain_line(text: &str) -> bool {
    !text.chars().any(|ch| ch.is_control() && ch != '\t')
}

pub(super) fn text_slots(text: &str, shape: u32) -> Vec<Slot> {
    text.chars().map(|ch| Slot { item: Item::Char { ch, tab: None }, shape }).collect()
}

pub(super) fn field_slot(id: usize, field: Field, shape: u32) -> Slot {
    Slot { item: Item::Control { id, item: Box::new(Control::Field(field)), data: None, blank: false }, shape }
}

pub(super) fn insert_field(core: &mut DocumentCore, at: &(StoryPlace, usize), field: &StoryField, shown: &str) -> Outcome {
    let (place, byte) = at;
    if !plain_line(shown) {
        return Err(EditDocumentError::InvalidRange);
    }
    let field = field_control(field, fresh_field_id(core));
    let paragraph = paragraph_at(core, place).ok_or(EditDocumentError::ParagraphNotFound)?;
    let scalar = byte_scalar(&paragraph.text, *byte).ok_or(EditDocumentError::InvalidRange)?;
    let mut flow = Flow::read(paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
    let slot = flow.insertion_slot(scalar);
    let shape = flow.shape_near(slot);
    let id = flow.fresh_id();
    let mut new = vec![field_slot(id, field, shape)];
    new.extend(text_slots(shown, shape));
    new.push(Slot { item: Item::End { id, end_field_id: 0 }, shape });
    flow.slots.splice(slot..slot, new);
    flow.write(paragraph_at_mut(core, place).ok_or(EditDocumentError::EditFailed)?);
    core.relayout_story_places_native(std::slice::from_ref(place), false);
    Ok(StoryEditOutcome { changed: 1, kept: 0, after: Some((place.clone(), byte + shown.len())) })
}

/// Puts `field` around `shown` where the characters `bytes` of `place` stood (개인 정보 보호).
pub(super) fn cover_with_field(
    core: &mut DocumentCore, place: &StoryPlace, bytes: &std::ops::Range<usize>, mut field: Field, shown: &str,
) -> Result<(), EditDocumentError> {
    field.field_id = fresh_field_id(core);
    let paragraph = paragraph_at(core, place).ok_or(EditDocumentError::ParagraphNotFound)?;
    let scalars = byte_scalar(&paragraph.text, bytes.start).zip(byte_scalar(&paragraph.text, bytes.end));
    let (start, end) = scalars.ok_or(EditDocumentError::InvalidRange)?;
    if start >= end {
        return Err(EditDocumentError::InvalidRange);
    }
    let mut flow = Flow::read(paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
    // From the first character to the last one: what stands beside them stays beside the field.
    let (first, last) = (flow.text_slot(start), flow.text_slot(end - 1));
    if last >= flow.slots.len() || flow.slots[first..=last].iter().any(|slot| !matches!(slot.item, Item::Char { .. })) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let shape = flow.slots[first].shape;
    let id = flow.fresh_id();
    let mut new = vec![field_slot(id, field, shape)];
    new.extend(text_slots(shown, shape));
    new.push(Slot { item: Item::End { id, end_field_id: 0 }, shape });
    flow.slots.splice(first..=last, new);
    flow.write(paragraph_at_mut(core, place).ok_or(EditDocumentError::EditFailed)?);
    core.relayout_story_places_native(std::slice::from_ref(place), false);
    Ok(())
}

/// Takes the field at control `control` of `place` away and puts `original` in place of its text.
pub(super) fn uncover_field(core: &mut DocumentCore, place: &StoryPlace, control: usize, original: &str) -> Result<(), EditDocumentError> {
    let paragraph = paragraph_at(core, place).ok_or(EditDocumentError::ParagraphNotFound)?;
    let mut flow = Flow::read(paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
    let begin = flow.slots.iter().position(|slot| matches!(&slot.item, Item::Control { id, .. } if *id == control));
    let end = flow.slots.iter().position(|slot| matches!(&slot.item, Item::End { id, .. } if *id == control));
    let (Some(begin), Some(end)) = (begin, end) else { return Err(EditDocumentError::UnsupportedContent) };
    if end <= begin || flow.slots[begin + 1..end].iter().any(|slot| !matches!(slot.item, Item::Char { .. })) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let shape = flow.slots[if begin + 1 < end { begin + 1 } else { begin }].shape;
    flow.slots.splice(begin..=end, text_slots(original, shape));
    flow.write(paragraph_at_mut(core, place).ok_or(EditDocumentError::EditFailed)?);
    core.relayout_story_places_native(std::slice::from_ref(place), false);
    Ok(())
}

/// The paragraph at `place`, to change a control of it without touching its text.
pub(super) fn story_paragraph_mut<'a>(core: &'a mut DocumentCore, place: &StoryPlace) -> Option<&'a mut Paragraph> {
    paragraph_at_mut(core, place)
}

pub(super) fn set_fields(core: &mut DocumentCore, fields: &[(StoryPlace, usize, String, Option<String>)]) -> Outcome {
    let mut outcome = StoryEditOutcome::default();
    let mut touched: Vec<StoryPlace> = Vec::new();
    for (place, slot, shown, command) in fields {
        if !plain_line(shown) {
            return Err(EditDocumentError::InvalidRange);
        }
        let paragraph = paragraph_at(core, place).ok_or(EditDocumentError::ParagraphNotFound)?;
        let Some(mut flow) = Flow::read(paragraph) else {
            outcome.kept += 1;
            continue;
        };
        // Changing a field's text leaves every control's index as it was.
        let begin = flow.slots.iter().position(|item| matches!(&item.item, Item::Control { id, .. } if id == slot));
        let end = flow.slots.iter().position(|item| matches!(&item.item, Item::End { id, .. } if id == slot));
        let (Some(begin), Some(end)) = (begin, end) else { continue };
        if end <= begin || flow.slots[begin + 1..end].iter().any(|item| matches!(item.item, Item::Control { .. } | Item::End { .. })) {
            outcome.kept += 1;
            continue;
        }
        let shape = flow.slots[if begin + 1 < end { begin + 1 } else { begin }].shape;
        flow.slots.splice(begin + 1..end, text_slots(shown, shape));
        if let (Some(command), Item::Control { item, .. }) = (command, &mut flow.slots[begin].item) {
            if let Control::Field(field) = item.as_mut() {
                set_command(field, command);
            }
        }
        flow.write(paragraph_at_mut(core, place).ok_or(EditDocumentError::EditFailed)?);
        outcome.changed += 1;
        touched.push(place.clone());
    }
    if !touched.is_empty() {
        core.relayout_story_places_native(&touched, false);
    }
    Ok(outcome)
}
