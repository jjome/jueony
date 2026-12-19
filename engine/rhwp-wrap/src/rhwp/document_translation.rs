//! 번역: the text of a document in pieces a translator can take, and a copy of the document with
//! the translation in their place. Character and paragraph shapes, tables, pictures, notes and
//! every other object stay: a paragraph's text is cut where an object, a field or another 글자 모양
//! starts, and each part is put back where it was. The document itself is never changed.
use std::collections::BTreeSet;

use ::rhwp::model::{
    control::{Control, FieldType},
    document::{Document as EngineModel, Section},
    paragraph::{CharShapeRef, Paragraph},
    shape::{Caption, ShapeObject},
};
use ::rhwp::DocumentCore;

use super::EngineDocument;

/// With more changes of 글자 모양 than this, a paragraph's text is cut only at its objects and
/// fields: a sentence in many small parts cannot be translated well. Each part then takes the
/// shape most of it had.
const MOST_SHAPE_CUTS: usize = 8;

/// A part of a paragraph's text between two objects, fields or 글자 모양.
struct Part {
    /// Characters of the paragraph.
    start: usize,
    end: usize,
    /// The shape most of it has, when it has more than one.
    shape: Option<u32>,
    in_field: bool,
}

/// Stream units a character takes.
fn units(ch: char) -> u32 {
    if ch == '\t' { 8 } else { ch.len_utf16() as u32 }
}

/// The text of a field the program works out itself, which is not translated.
fn worked_out(kind: FieldType) -> bool {
    !matches!(kind, FieldType::Unknown | FieldType::Bookmark | FieldType::ClickHere | FieldType::Hyperlink | FieldType::Memo)
}

fn shape_at(paragraph: &Paragraph, position: u32) -> u32 {
    paragraph.char_shapes.iter().take_while(|run| run.start_pos <= position).last()
        .or(paragraph.char_shapes.first()).map_or(0, |run| run.char_shape_id)
}

/// The parts of `paragraph` that hold something to translate.
fn parts(paragraph: &Paragraph) -> Vec<Part> {
    let chars: Vec<char> = paragraph.text.chars().collect();
    let offsets = &paragraph.char_offsets;
    if chars.is_empty() || offsets.len() != chars.len() {
        return Vec::new();
    }
    let index_at = |position: u32| offsets.partition_point(|offset| *offset < position);
    let mut cuts: BTreeSet<usize> = (1..chars.len()).filter(|&at| offsets[at] != offsets[at - 1] + units(chars[at - 1])).collect();
    let mut fixed: Vec<bool> = chars.iter().map(|ch| ch.is_control() || *ch == '\u{fffc}').collect();
    let mut field = vec![false; chars.len()];
    for range in &paragraph.field_ranges {
        cuts.extend([range.start_char_idx, range.end_char_idx]);
        let Some(Control::Field(kind)) = paragraph.controls.get(range.control_idx) else { continue };
        for at in range.start_char_idx..range.end_char_idx.min(chars.len()) {
            field[at] = true;
            fixed[at] |= worked_out(kind.field_type);
        }
    }
    cuts.extend(paragraph.title_marks.iter().map(|mark| mark.char_idx));
    cuts.extend(paragraph.markpen_marks.iter().map(|mark| mark.char_idx));
    cuts.extend(paragraph.orphan_field_ends.iter().map(|end| end.char_idx));
    cuts.extend(paragraph.range_tags.iter().flat_map(|tag| [index_at(tag.start), index_at(tag.end)]));
    cuts.extend(paragraph.track.iter().flat_map(|span| [index_at(span.start), index_at(span.end)]));
    let shapes: Vec<usize> = paragraph.char_shapes.windows(2)
        .filter(|pair| pair[0].char_shape_id != pair[1].char_shape_id).map(|pair| index_at(pair[1].start_pos)).collect();
    if shapes.len() <= MOST_SHAPE_CUTS {
        cuts.extend(shapes);
    }
    let mut found = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        if fixed[start] {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        while end < chars.len() && !fixed[end] && !cuts.contains(&end) {
            end += 1;
        }
        if chars[start..end].iter().any(|ch| !ch.is_whitespace()) {
            found.push(Part { start, end, shape: most_used_shape(paragraph, &offsets[start..end]), in_field: field[start] });
        }
        start = end;
    }
    found
}

/// The shape most of the characters at `offsets` have; none when they all have one.
fn most_used_shape(paragraph: &Paragraph, offsets: &[u32]) -> Option<u32> {
    let mut counts: Vec<(u32, usize)> = Vec::new();
    for offset in offsets {
        let shape = shape_at(paragraph, *offset);
        match counts.iter_mut().find(|(known, _)| *known == shape) {
            Some((_, count)) => *count += 1,
            None => counts.push((shape, 1)),
        }
    }
    (counts.len() > 1).then(|| counts.into_iter().max_by_key(|(_, count)| *count).map_or(0, |(shape, _)| shape))
}

/// Puts `text` in place of `part`, keeping the space around the old text; everything after it moves.
fn put(paragraph: &mut Paragraph, part: &Part, text: &str) {
    let chars: Vec<char> = paragraph.text.chars().collect();
    let old = &chars[part.start..part.end];
    let lead = old.iter().take_while(|ch| ch.is_whitespace()).count();
    let tail = old.iter().rev().take_while(|ch| ch.is_whitespace()).count();
    let body: Vec<char> = text.trim().chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    if body.is_empty() && part.in_field {
        return;
    }
    let new: Vec<char> = old[..lead].iter().copied().chain(body).chain(old[old.len() - tail..].iter().copied()).collect();
    if new.as_slice() == old {
        return;
    }
    let first = paragraph.char_offsets[part.start];
    let last = paragraph.char_offsets[part.end - 1] + units(chars[part.end - 1]);
    let length: u32 = new.iter().map(|ch| units(*ch)).sum();
    let moved = |position: u32| match position {
        position if position <= first => position,
        position if position >= last => position - last + first + length,
        _ => first,
    };
    let (start, end, count) = (part.start, part.end, new.len());
    let index = |at: usize| if at >= end { at - end + start + count } else { at.min(start) };
    let after = shape_at(paragraph, last);

    let mut offset = first;
    let mut offsets = paragraph.char_offsets[..start].to_vec();
    for ch in &new {
        offsets.push(offset);
        offset += units(*ch);
    }
    offsets.extend(paragraph.char_offsets[end..].iter().map(|offset| moved(*offset)));
    paragraph.char_offsets = offsets;
    paragraph.text = chars[..start].iter().chain(&new).chain(&chars[end..]).collect();

    let mut shapes: Vec<CharShapeRef> = Vec::new();
    let mut add = |start_pos: u32, char_shape_id: u32| match shapes.last_mut() {
        Some(run) if run.start_pos == start_pos => run.char_shape_id = char_shape_id,
        _ => shapes.push(CharShapeRef { start_pos, char_shape_id }),
    };
    for run in paragraph.char_shapes.iter().filter(|run| run.start_pos <= first) {
        add(run.start_pos, run.char_shape_id);
    }
    if let Some(shape) = part.shape {
        add(first, shape);
        add(first + length, after);
    }
    for run in paragraph.char_shapes.iter().filter(|run| run.start_pos >= last) {
        add(moved(run.start_pos), run.char_shape_id);
    }
    paragraph.char_shapes = shapes;

    for range in &mut paragraph.field_ranges {
        range.start_char_idx = index(range.start_char_idx);
        range.end_char_idx = index(range.end_char_idx);
    }
    paragraph.title_marks.iter_mut().for_each(|mark| mark.char_idx = index(mark.char_idx));
    for mark in &mut paragraph.markpen_marks {
        mark.char_idx = index(mark.char_idx);
        mark.utf16_pos = mark.utf16_pos.map(moved);
    }
    paragraph.orphan_field_ends.iter_mut().for_each(|end| end.char_idx = index(end.char_idx));
    for tag in &mut paragraph.range_tags {
        (tag.start, tag.end) = (moved(tag.start), moved(tag.end));
    }
    for span in &mut paragraph.track {
        (span.start, span.end) = (moved(span.start), moved(span.end));
    }
    paragraph.char_count = paragraph.char_count + length - (last - first);
    // Its lines are laid out anew when the copy is opened.
    paragraph.line_segs.clear();
    paragraph.grid_folds.clear();
    paragraph.layout_space_metrics.clear();
    paragraph.layout_only_fill_lines = 0;
    paragraph.source_line_seg_vertical_pos = None;
    paragraph.invalidate_layout_inputs();
}

type Visit<'v> = dyn FnMut(&mut Paragraph) + 'v;

fn walk_section(section: &mut Section, visit: &mut Visit<'_>) {
    for page in &mut section.section_def.master_pages {
        walk(&mut page.paragraphs, &mut *visit);
    }
    walk(&mut section.paragraphs, visit);
}

/// Every paragraph in reading order: each one, then those of the objects in it.
fn walk(paragraphs: &mut [Paragraph], visit: &mut Visit<'_>) {
    for paragraph in paragraphs {
        visit(paragraph);
        for control in &mut paragraph.controls {
            match control {
                Control::Table(table) => {
                    for cell in &mut table.cells {
                        walk(&mut cell.paragraphs, &mut *visit);
                    }
                    walk_caption(table.caption.as_mut(), &mut *visit);
                }
                Control::Shape(shape) => walk_shape(shape, &mut *visit),
                Control::Picture(picture) => walk_caption(picture.caption.as_mut(), &mut *visit),
                Control::Header(story) => walk(&mut story.paragraphs, &mut *visit),
                Control::Footer(story) => walk(&mut story.paragraphs, &mut *visit),
                Control::Footnote(note) => walk(&mut note.paragraphs, &mut *visit),
                Control::Endnote(note) => walk(&mut note.paragraphs, &mut *visit),
                Control::HiddenComment(comment) => walk(&mut comment.paragraphs, &mut *visit),
                Control::Field(field) => walk(&mut field.memo_paragraphs, &mut *visit),
                Control::SectionDef(definition) => {
                    for page in &mut definition.master_pages {
                        walk(&mut page.paragraphs, &mut *visit);
                    }
                }
                _ => {}
            }
        }
    }
}

fn walk_caption(caption: Option<&mut Caption>, visit: &mut Visit<'_>) {
    if let Some(caption) = caption {
        walk(&mut caption.paragraphs, visit);
    }
}

fn walk_shape(shape: &mut ShapeObject, visit: &mut Visit<'_>) {
    match shape {
        ShapeObject::Group(group) => {
            for child in &mut group.children {
                walk_shape(child, &mut *visit);
            }
            return walk_caption(group.caption.as_mut(), visit);
        }
        ShapeObject::Picture(picture) => return walk_caption(picture.caption.as_mut(), visit),
        ShapeObject::Chart(chart) => walk_caption(chart.caption.as_mut(), &mut *visit),
        ShapeObject::Ole(ole) => walk_caption(ole.caption.as_mut(), &mut *visit),
        _ => {}
    }
    if let Some(drawing) = shape.drawing_mut() {
        if let Some(text) = drawing.text_box.as_mut() {
            walk(&mut text.paragraphs, &mut *visit);
        }
        walk_caption(drawing.caption.as_mut(), visit);
    }
}

fn read(bytes: &[u8]) -> Option<EngineModel> {
    let core = DocumentCore::from_bytes(bytes).ok()?;
    let header = &core.document().header;
    (!header.encrypted && !header.distribution).then(|| core.document().clone())
}

/// The text of every paragraph of the document in `bytes` that has any, in the parts it goes back
/// in: body, tables, text boxes, captions, 머리말/꼬리말, 바탕쪽, notes, memos and 숨은 설명.
pub fn translation_texts(bytes: &[u8]) -> Option<Vec<Vec<String>>> {
    let mut model = read(bytes)?;
    let mut texts = Vec::new();
    for section in &mut model.sections {
        walk_section(section, &mut |paragraph: &mut Paragraph| {
            let chars: Vec<char> = paragraph.text.chars().collect();
            let found: Vec<String> = parts(paragraph).iter().map(|part| chars[part.start..part.end].iter().collect()).collect();
            if !found.is_empty() {
                texts.push(found);
            }
        });
    }
    Some(texts)
}

/// A copy of the document in `bytes` as HWPX with `texts` in place of what [`translation_texts`]
/// gave, a list per paragraph; none leaves the paragraph as it is. With `on_new_line`, for a
/// clipboard piece that goes in at the end of a paragraph, its text starts a paragraph of its own.
pub fn translated_document(bytes: &[u8], texts: &[Option<Vec<String>>], on_new_line: bool) -> Option<Vec<u8>> {
    let mut model = read(bytes)?;
    let mut next = texts.iter();
    let mut fits = true;
    for section in &mut model.sections {
        walk_section(section, &mut |paragraph: &mut Paragraph| {
            let found = parts(paragraph);
            if found.is_empty() {
                return;
            }
            let Some(given) = next.next() else {
                fits = false;
                return;
            };
            let Some(given) = given else { return };
            if given.len() != found.len() {
                fits = false;
                return;
            }
            // The last part first: the places of those before it stay.
            for (part, text) in found.iter().zip(given).rev() {
                put(paragraph, part, text);
            }
        });
    }
    if !fits || next.next().is_some() {
        return None;
    }
    if on_new_line {
        let section = model.sections.first_mut()?;
        let blank = Paragraph::new_empty_like(section.paragraphs.get(1)?);
        section.paragraphs.insert(1, blank);
    }
    super::document_copies::prepare(&mut model);
    let hwpx = ::rhwp::serializer::serialize_hwpx(&model).ok()?;
    // Opened again, the copy's lines are laid out anew.
    EngineDocument::open(&hwpx).ok()?.conversion_hwpx()
}
