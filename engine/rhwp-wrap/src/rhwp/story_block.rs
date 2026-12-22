//! 차례 and 참고 문헌 목록: a field that runs over several paragraphs, or the same lines as text.
//! The field begins in the first line and ends in the last, as Hangul writes it; making the list
//! again keeps the text around it and the shape each level's lines had.

use ::rhwp::document_core::StoryPlace;
use ::rhwp::model::control::{Control, Field, FieldType};
use ::rhwp::model::paragraph::{OrphanFieldEnd, Paragraph};
use ::rhwp::model::style::{ParaShapeMods, TabDef, TabItem};
use ::rhwp::DocumentCore;

use super::story_change::{field_control, field_slot, fresh_field_id, index_in_list, paragraph_at, plain_line, set_command, sibling, text_slots, Outcome};
use super::story_edit::{byte_scalar, StoryEditOutcome, StoryField, StoryLine, StoryLineTabs};
use super::story_flow::{Flow, Item, Slot};
use crate::EditDocumentError;

/// What Hangul's links carry in their properties.
const LINK_PROPERTIES: u32 = 0xA800;

/// What a line of a block is written with.
#[derive(Clone, Copy)]
struct LineShape {
    paragraph: u16,
    style: u8,
    character: u32,
}

/// The paragraph shape `shape` with the tabs `tabs` asks for.
fn tabbed_shape(core: &mut DocumentCore, shape: u16, tabs: StoryLineTabs) -> u16 {
    if !tabs.auto_right && tabs.right.is_none() {
        return shape;
    }
    let definition = TabDef {
        // Hangul 2024 (12-23) turns both automatic tabs on for 문단 오른쪽 끝 자동 탭.
        raw_data: None, attr: if tabs.auto_right { 3 } else { 0 },
        tabs: tabs.right.map(|(position, fill)| TabItem { position, tab_type: 1, fill_type: fill.min(3) }).into_iter().collect(),
        auto_tab_left: tabs.auto_right, auto_tab_right: tabs.auto_right,
    };
    let document = core.document_mut();
    let id = document.find_or_create_tab_def(definition);
    document.find_or_create_para_shape(shape, &ParaShapeMods { tab_def_id: Some(id), ..Default::default() })
}

fn line_shape(core: &mut DocumentCore, base: LineShape, level: u8, tabs: StoryLineTabs) -> LineShape {
    // 254 is an empty line between lists and 255 a list's heading in the 차례 제목 style.
    if level == 254 {
        return base;
    }
    if level == 255 {
        let found = core.document().doc_info.styles.iter().take(256).enumerate()
            .find(|(_, style)| style.style_type == 0 && style.local_name == "차례 제목")
            .map_or(base, |(id, style)| LineShape { paragraph: style.para_shape_id, style: id as u8, character: u32::from(style.char_shape_id) });
        // The heading takes the automatic tabs with the lines.
        return if tabs.auto_right { LineShape { paragraph: tabbed_shape(core, found.paragraph, tabs), ..found } } else { found };
    }
    let name = format!("차례 {}", level + 1);
    let styled = core.document().doc_info.styles.iter().take(256).enumerate()
        .find(|(_, style)| tabs.contents_styles && style.style_type == 0 && style.local_name == name)
        .map(|(id, style)| LineShape { paragraph: style.para_shape_id, style: id as u8, character: u32::from(style.char_shape_id) });
    let shape = styled.unwrap_or(base);
    let mut paragraph = shape.paragraph;
    if styled.is_none() && tabs.contents_styles && level > 0 {
        // Without a 차례 style each level is set in by 10 pt.
        let left = core.document().doc_info.para_shapes.get(usize::from(paragraph)).map_or(0, |shape| shape.margin_left);
        let mods = ParaShapeMods { margin_left: Some(left + 2000 * i32::from(level)), ..Default::default() };
        paragraph = core.document_mut().find_or_create_para_shape(paragraph, &mods);
    }
    LineShape { paragraph: tabbed_shape(core, paragraph, tabs), ..shape }
}

/// A new paragraph with `slots` in `shape`.
fn line_paragraph(template: &Paragraph, shape: LineShape, slots: Vec<Slot>) -> Result<Paragraph, EditDocumentError> {
    let mut paragraph = Paragraph::new_empty_like(template);
    let mut flow = Flow::read(&paragraph).ok_or(EditDocumentError::EditFailed)?;
    flow.slots = slots;
    flow.end_shape = shape.character;
    flow.write(&mut paragraph);
    paragraph.para_shape_id = shape.paragraph;
    paragraph.style_id = shape.style;
    Ok(paragraph)
}

/// Gives `slots` of one paragraph control ids that no other paragraph's slots have.
fn renumber(slots: &mut [Slot], offset: usize) {
    for slot in slots {
        if let Item::Control { id, .. } | Item::End { id, .. } = &mut slot.item {
            *id += offset;
        }
    }
}

/// Puts the content of `line` after `head`'s and writes both into `first`, in `line`'s shape.
fn join_line(head: &mut Flow, line: &Paragraph, first: &mut Paragraph) -> Result<(), EditDocumentError> {
    let mut flow = Flow::read(line).ok_or(EditDocumentError::EditFailed)?;
    renumber(&mut flow.slots, 1 << 20);
    head.slots.append(&mut flow.slots);
    head.end_shape = flow.end_shape;
    head.write(first);
    first.para_shape_id = line.para_shape_id;
    first.style_id = line.style_id;
    Ok(())
}

/// Links to outline paragraphs of this document give them the IDs the link tree offered.
fn claim_links(core: &mut DocumentCore, lines: &[StoryLine]) -> Result<(), EditDocumentError> {
    for command in lines.iter().filter_map(|line| line.link.as_deref()) {
        super::link_places::claim_link_target(core, command)?;
    }
    Ok(())
}

pub(super) fn insert_block(
    core: &mut DocumentCore, at: &(StoryPlace, usize), field: Option<&StoryField>, lines: &[StoryLine], tabs: StoryLineTabs,
) -> Outcome {
    let (place, byte) = at;
    if lines.is_empty() || lines.iter().any(|line| !plain_line(&line.text)) {
        return Err(EditDocumentError::InvalidRange);
    }
    claim_links(core, lines)?;
    let field_id = fresh_field_id(core);
    let paragraph = paragraph_at(core, place).ok_or(EditDocumentError::ParagraphNotFound)?.clone();
    let scalar = byte_scalar(&paragraph.text, *byte).ok_or(EditDocumentError::InvalidRange)?;
    let mut head = Flow::read(&paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
    let base = LineShape { paragraph: paragraph.para_shape_id, style: paragraph.style_id, character: head.end_shape };
    // What stands after the caret becomes a paragraph of its own below the block, empty or not.
    let cut = head.insertion_slot(scalar);
    let mut tail = head.slots.split_off(cut);
    // A heading's 차례 표식 stands before the letter it was put at, with the controls there, and
    // goes down with the heading.
    let from = head.slots.iter().rposition(Slot::is_text).map_or(0, |last| last + 1);
    let (marks, stay) = head.slots.split_off(from).into_iter().partition::<Vec<_>, _>(|slot| matches!(slot.item, Item::Title(_)));
    head.slots.extend(stay);
    tail.splice(0..0, marks);
    let begun = |id: &usize| head.slots.iter().any(|slot| matches!(&slot.item, Item::Control { id: begin, .. } if begin == id));
    if tail.iter().any(|slot| matches!(&slot.item, Item::End { id, .. } if begun(id))) {
        // The caret stands inside a field.
        return Err(EditDocumentError::UnsupportedContent);
    }
    let empty = head.slots.iter().all(|slot| match &slot.item {
        Item::Control { item, .. } => matches!(item.as_ref(), Control::SectionDef(_) | Control::ColumnDef(_)),
        Item::Char { .. } => false,
        _ => true,
    });
    let field = field.map(|field| field_control(field, field_id));
    let mut new = build_lines(core, &paragraph, base, field, lines, tabs, &[], field_id + 1)?;
    let mut first = paragraph.clone();
    if empty && lines[0].level != 255 {
        // The first line goes into the empty paragraph the caret stands in; a heading starts
        // below it, as in Hangul.
        let line = new.remove(0);
        join_line(&mut head, &line, &mut first)?;
    } else {
        head.write(&mut first);
    }
    let mut rest = line_paragraph(&paragraph, base, tail)?;
    rest.char_count_msb = paragraph.char_count_msb;
    first.char_count_msb = false;
    new.push(rest);
    let added = new.len();
    let index = index_in_list(place);
    let list = core.story_list_mut(place).ok_or(EditDocumentError::EditFailed)?;
    list[index] = first;
    list.splice(index + 1..index + 1, new);
    let touched: Vec<StoryPlace> = (index..=index + added).map(|at| sibling(place, at)).collect();
    core.relayout_story_places_native(&touched, true);
    Ok(StoryEditOutcome { changed: lines.len(), kept: 0, after: Some((sibling(place, index + added), 0)) })
}

/// The paragraphs of a block: the field begins in the first and ends in the last. `old` holds the
/// shapes earlier lines had, by the line's text up to its tab, for a list made again.
#[allow(clippy::too_many_arguments)]
fn build_lines(
    core: &mut DocumentCore, template: &Paragraph, base: LineShape, field: Option<Field>, lines: &[StoryLine], tabs: StoryLineTabs,
    old: &[(String, LineShape)], mut next_field: u32,
) -> Result<Vec<Paragraph>, EditDocumentError> {
    // The shape each level had, from the lines that are still there.
    let mut by_level: Vec<(u8, LineShape)> = Vec::new();
    for line in lines {
        let found = old.iter().find(|(text, _)| *text == line_title(&line.text)).map(|(_, shape)| *shape);
        let known = by_level.iter().any(|(level, _)| *level == line.level);
        if let Some(shape) = found.filter(|_| !known) {
            by_level.push((line.level, shape));
        }
    }
    let mut built = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate() {
        let kept = by_level.iter().find(|(level, _)| *level == line.level).map(|(_, shape)| *shape)
            .or_else(|| old.get(index).or(old.last()).map(|(_, shape)| *shape));
        let shape = match kept {
            Some(shape) => shape,
            None => line_shape(core, base, line.level, tabs),
        };
        let characters = shape.character;
        let mut slots = Vec::new();
        if let Some(field) = field.as_ref().filter(|_| index == 0) {
            slots.push(field_slot(0, field.clone(), characters));
        }
        match line.link.as_ref().filter(|_| !line.text.is_empty()) {
            Some(command) => {
                let link = Field {
                    field_type: FieldType::Hyperlink, ctrl_id: u32::from_be_bytes(*b"%hlk"), command: command.clone(), field_id: next_field,
                    properties: LINK_PROPERTIES, ..Default::default()
                };
                next_field += 1;
                slots.push(field_slot(1, link, characters));
                slots.extend(text_slots(&line.text, characters));
                slots.push(Slot { item: Item::End { id: 1, end_field_id: 0 }, shape: characters });
            }
            None => slots.extend(text_slots(&line.text, characters)),
        }
        if let Some(field) = field.as_ref().filter(|_| index + 1 == lines.len()) {
            let item = if lines.len() == 1 {
                Item::End { id: 0, end_field_id: 0 }
            } else {
                Item::OrphanEnd(OrphanFieldEnd {
                    char_idx: 0, begin_id_ref: field.field_id, field_id: field.instance_id.unwrap_or(0), begin_ctrl_id: field.ctrl_id,
                })
            };
            slots.push(Slot { item, shape: characters });
        }
        built.push(line_paragraph(template, shape, slots)?);
    }
    Ok(built)
}

/// A line's text before its tab and page number.
fn line_title(text: &str) -> String {
    text.split('\t').next().unwrap_or("").trim().to_owned()
}

/// The paragraph and orphan end that close the field `id` begun in paragraph `from` of `list`.
fn block_end(list: &[Paragraph], from: usize, id: u32) -> Option<(usize, usize)> {
    // By its ID when the file names it, else by nesting, as HWP pairs them.
    for (index, paragraph) in list.iter().enumerate().skip(from + 1) {
        if let Some(end) = paragraph.orphan_field_ends.iter().position(|end| id != 0 && end.begin_id_ref == id) {
            return Some((index, end));
        }
    }
    let mut depth = 1_usize;
    for (index, paragraph) in list.iter().enumerate().skip(from + 1) {
        for end in 0..paragraph.orphan_field_ends.len() {
            depth -= 1;
            if depth == 0 {
                return Some((index, end));
            }
        }
        depth += paragraph.controls.iter().enumerate().filter(|(control, item)| {
            matches!(item, Control::Field(_)) && !paragraph.field_ranges.iter().any(|range| range.control_idx == *control)
        }).count();
    }
    None
}

pub(super) fn set_block(core: &mut DocumentCore, at: &(StoryPlace, usize), command: Option<&str>, lines: &[StoryLine]) -> Outcome {
    let (place, slot) = at;
    if lines.is_empty() || lines.iter().any(|line| !plain_line(&line.text)) {
        return Err(EditDocumentError::InvalidRange);
    }
    claim_links(core, lines)?;
    let next_field = fresh_field_id(core);
    let index = index_in_list(place);
    let list = core.story_list(place).ok_or(EditDocumentError::ParagraphNotFound)?;
    let opening = list.get(index).ok_or(EditDocumentError::ParagraphNotFound)?.clone();
    let Some(Control::Field(field)) = opening.controls.get(*slot) else { return Err(EditDocumentError::InvalidRange) };
    let mut field = field.clone();
    let mut head = Flow::read(&opening).ok_or(EditDocumentError::UnsupportedContent)?;
    let begin = head.slots.iter().position(|item| matches!(&item.item, Item::Control { id, .. } if id == slot)).ok_or(EditDocumentError::EditFailed)?;
    let own_end = head.slots.iter().position(|item| matches!(&item.item, Item::End { id, .. } if id == slot));
    // Where the block ends and what follows its end in that paragraph.
    let (last, mut tail) = match own_end {
        Some(end) => (index, head.slots.split_off(end + 1)),
        None => {
            let (last, end) = block_end(list, index, field.field_id).ok_or(EditDocumentError::UnsupportedContent)?;
            let mut flow = Flow::read(&list[last]).ok_or(EditDocumentError::UnsupportedContent)?;
            let at = flow.slots.iter().enumerate().filter(|(_, item)| matches!(item.item, Item::OrphanEnd(_))).nth(end).map(|(at, _)| at)
                .ok_or(EditDocumentError::EditFailed)?;
            (last, flow.slots.split_off(at + 1))
        }
    };
    let old: Vec<(String, LineShape)> = list[index..=last].iter().map(|paragraph| {
        let end = paragraph.char_shapes.last().map_or(0, |run| run.char_shape_id);
        let character = paragraph.char_shape_id_at(0).unwrap_or(end);
        (line_title(&paragraph.text), LineShape { paragraph: paragraph.para_shape_id, style: paragraph.style_id, character })
    }).collect();
    let last_in_list = list[last].char_count_msb;
    head.slots.truncate(begin);
    if let Some(command) = command {
        set_command(&mut field, command);
    }
    if field.field_id == 0 {
        field.field_id = next_field;
    }
    let base = LineShape { paragraph: opening.para_shape_id, style: opening.style_id, character: head.end_shape };
    let mut built = build_lines(core, &opening, base, Some(field), lines, StoryLineTabs::default(), &old, next_field + 1)?;
    // Text before the field stays before the first line, text after it after the last.
    let line = built.remove(0);
    let mut first = opening.clone();
    join_line(&mut head, &line, &mut first)?;
    built.insert(0, first);
    if let Some(line) = built.last_mut().filter(|_| !tail.is_empty()) {
        let mut flow = Flow::read(line).ok_or(EditDocumentError::EditFailed)?;
        renumber(&mut tail, 1 << 22);
        flow.slots.append(&mut tail);
        flow.write(line);
    }
    let count = built.len();
    for (at, paragraph) in built.iter_mut().enumerate() {
        paragraph.char_count_msb = last_in_list && at + 1 == count;
    }
    let list = core.story_list_mut(place).ok_or(EditDocumentError::EditFailed)?;
    list.splice(index..=last, built);
    let touched: Vec<StoryPlace> = (index..index + count).map(|at| sibling(place, at)).collect();
    // Every line is a paragraph made anew, also when there are as many as before.
    core.relayout_story_places_native(&touched, true);
    Ok(StoryEditOutcome { changed: lines.len(), kept: 0, after: Some((sibling(place, index + count - 1), 0)) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, StoryEdit, TextRange};

    /// A 차례 put in front of a heading marked with 제목 차례 표시 leaves the mark with the
    /// heading, also after the list is gathered again.
    #[test]
    fn a_list_leaves_the_marks_with_their_headings() {
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let mut document = crate::new_document(NewDocument::A4Portrait).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "가나다" }).unwrap();
        for paragraph in 0..2 {
            let paragraph = BodyParagraph { section: 0, paragraph };
            document.apply(DocumentEdit::SplitParagraph { at: crate::TextPosition { paragraph, byte: "가".len() } }).unwrap();
        }
        for paragraph in [0, 2] {
            document.mark_contents(BodyParagraph { section: 0, paragraph }, false).unwrap();
        }
        let marked = |document: &crate::Document| -> Vec<String> {
            document.story_paragraphs().into_iter()
                .filter(|info| info.controls.iter().any(|control| control.label == "제목 차례 표시")).map(|info| info.text).collect()
        };
        assert_eq!(marked(&document), ["가", "다"]);
        let line = |text: &str| StoryLine { text: format!("{text}\t1"), level: 0, link: None };
        let at = document.story_paragraphs()[0].place.clone();
        document.apply_story_edit(&StoryEdit::InsertBlock {
            at: (at.clone(), 0), field: Some(StoryField::Contents { command: "TableOfContents".into() }), lines: vec![line("가"), line("다")],
            tabs: StoryLineTabs::default(),
        }).unwrap();
        assert_eq!(marked(&document), ["가", "다"]);
        // The same number of lines again: what follows stays below them.
        let slot = document.story_paragraphs()[0].controls.iter().find(|control| control.label == "차례").unwrap().slot;
        document.apply_story_edit(&StoryEdit::SetBlock { at: (at, slot), command: None, lines: vec![line("가"), line("다")] }).unwrap();
        let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
        let mut rows: Vec<f64> = page.text.iter().map(|run| run.baseline_y).collect();
        rows.dedup();
        assert_eq!(rows.len(), 5, "{rows:?}");
        assert!(rows.windows(2).all(|pair| pair[1] > pair[0] + 10.0), "{rows:?}");
        let mut reopened = crate::open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        for document in [&mut document, &mut reopened] {
            let infos = document.story_paragraphs();
            let slot = infos[0].controls.iter().find(|control| control.label == "차례").unwrap().slot;
            document.apply_story_edit(&StoryEdit::SetBlock { at: (infos[0].place.clone(), slot), command: None, lines: vec![line("가"), line("다"), line("라")] }).unwrap();
            assert_eq!(marked(document), ["가", "다"]);
        }
    }
}
