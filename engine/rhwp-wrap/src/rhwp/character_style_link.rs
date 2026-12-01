//! N012: the durable link between a named character style and the text that
//! uses it, and a definition edit that follows that link in every story.
//!
//! HWP and HWPX store no character-style ID on a run. A run stores only its
//! character-shape ID, so the link is the shape record itself. A named style
//! owns its link when no other style declaration and no numbering head or
//! bullet uses the same record. The pinned engine never resolves direct
//! formatting to a record that a character style declares, so direct
//! formatting with equal properties gets a different ID.
//!
//! Story contract. An owned record is referenced only by this style's text,
//! wherever that text is: body paragraphs, table cells, headers, footers,
//! footnotes, endnotes, hidden comments and field memos, text boxes, captions
//! and master pages, plus paragraph-end marks and overlapped characters. A
//! definition edit appends the new record and moves every stored reference of
//! the old record to it, then recomposes the document once. It changes no
//! text, no run boundary and no other record ID. It is refused when a stored
//! reference would remain, when a section cannot be rebuilt from its model,
//! or when the saved and reopened copy lists different linked ranges.

use ::rhwp::model::{
    control::Control,
    document::{Document as EngineModel, Section},
    paragraph::Paragraph,
    raw_provenance::{bytes_digest, record_digest, section_model_digest},
    shape::{Caption, DrawingObjAttr, ShapeObject},
    style::{CharShape, CharShapeMods},
};
use ::rhwp::serializer::doc_info::serialize_char_shape;

use super::{
    preservation::{
        copy_section_model, doc_info_can_rebuild, document_resource_state,
        document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild,
    },
    EngineDocument,
};
use crate::{
    BodyParagraph, CharacterStyleDefinitionChange, CharacterStyleDefinitionEdit, CharacterStyleLink,
    CharacterStyleLinkedRange, CharacterStyleOwnership, CharacterStyleStory, EditDocumentError, FontSlant,
    FontWeight,
};

/// Where a story paragraph sits: its section, the body paragraph that anchors
/// its outermost control, the story kind and whether it is inside a table.
#[derive(Clone, Copy)]
struct Place {
    section: usize,
    anchor: usize,
    story: CharacterStyleStory,
    in_table: bool,
}

impl EngineDocument {
    /// Reads how a named character style is tied to the text that uses it.
    pub(crate) fn character_style_link(&self, style: u8) -> Result<CharacterStyleLink, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let document = self.core.document();
        let info = &document.doc_info;
        let declaration = info.styles.get(usize::from(style)).filter(|entry| entry.style_type == 1)
            .ok_or(EditDocumentError::InvalidRange)?;
        let shape_id = declaration.char_shape_id;
        let shape = info.char_shapes.get(usize::from(shape_id)).ok_or(unsupported)?;
        let wanted = u32::from(shape_id);

        // Paragraph styles count too: their paragraphs store the same ID.
        let sharing: Vec<u8> = info.styles.iter().enumerate()
            .filter(|(index, other)| *index != usize::from(style) && other.char_shape_id == shape_id)
            .filter_map(|(index, _)| u8::try_from(index).ok())
            .collect();
        let shared = info.styles.iter().enumerate()
            .any(|(index, other)| index != usize::from(style) && other.char_shape_id == shape_id);
        let by_resources = info.numberings.iter()
            .any(|numbering| numbering.heads.iter().any(|head| head.char_shape_id == wanted))
            || info.bullets.iter().any(|bullet| bullet.char_shape_id == wanted);
        let ownership = if shared {
            CharacterStyleOwnership::SharedWithStyles(sharing)
        } else if by_resources {
            CharacterStyleOwnership::ReferencedByResources
        } else {
            CharacterStyleOwnership::Owned
        };

        let (linked, covered) = linked_ranges(document, wanted);
        let total = stored_reference_total(document, wanted)?;
        Ok(CharacterStyleLink {
            shape: shape_id,
            definition: definition_digest(style, shape_id, shape),
            ownership,
            linked,
            other_references: total.saturating_sub(covered),
        })
    }

    /// Gives the style a fresh copy of its character shape. Existing runs keep
    /// the previous record because their origin cannot be proven.
    pub(crate) fn dedicate_character_style_shape(
        &mut self, style: u8, definition: [u8; 32],
    ) -> Result<u16, EditDocumentError> {
        let link = self.character_style_link(style)?;
        if link.definition != definition {
            return Err(EditDocumentError::InvalidRange);
        }
        let current = &self.core.document().doc_info.char_shapes[usize::from(link.shape)];
        if !char_raw_can_rebuild(current) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mut copy = current.clone();
        copy.raw_data = None;
        self.install_definition_shape(style, copy, None)
    }

    /// Changes the definition of an owned character style and moves every
    /// stored reference of its record, in every story, to the new record.
    pub(crate) fn set_character_style_definition(
        &mut self, style: u8, definition: [u8; 32], change: CharacterStyleDefinitionChange,
    ) -> Result<CharacterStyleDefinitionEdit, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        if change.size.is_some_and(|size| !(100..=20000).contains(&size)) {
            return Err(EditDocumentError::InvalidRange);
        }
        let link = self.character_style_link(style)?;
        if link.definition != definition {
            return Err(EditDocumentError::InvalidRange);
        }
        let current = &self.core.document().doc_info.char_shapes[usize::from(link.shape)];
        if !char_raw_can_rebuild(current) {
            return Err(unsupported);
        }
        let mods = CharShapeMods {
            bold: change.weight.map(|weight| weight == FontWeight::Bold),
            italic: change.slant.map(|slant| slant == FontSlant::Italic),
            underline: change.underline,
            strikethrough: change.strikethrough,
            base_size: change.size,
            text_color: change.text_color.map(|[red, green, blue]| {
                u32::from(red) | (u32::from(green) << 8) | (u32::from(blue) << 16)
            }),
            ..CharShapeMods::default()
        };
        let updated = mods.apply_to(current);
        if updated == *current {
            return Ok(CharacterStyleDefinitionEdit { changed: false, shape: link.shape, ranges: 0 });
        }
        // A shared record cannot tell this style's text from another style's
        // text or from paragraph defaults.
        if link.ownership != CharacterStyleOwnership::Owned {
            return Err(unsupported);
        }
        let ranges = link.linked.len();
        let shape = self.install_definition_shape(style, updated, Some(u32::from(link.shape)))?;
        Ok(CharacterStyleDefinitionEdit { changed: true, shape, ranges })
    }

    /// Appends `shape` and points the declaration at it. With `replaced`,
    /// every stored reference of that previous ID moves to the new record.
    fn install_definition_shape(
        &mut self, style: u8, shape: CharShape, replaced: Option<u32>,
    ) -> Result<u16, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let document = self.core.document();
        if !doc_info_can_rebuild(document) || document.doc_info.styles.get(usize::from(style)).is_none() {
            return Err(unsupported);
        }
        let new_id = u16::try_from(document.doc_info.char_shapes.len()).map_err(|_| unsupported)?;
        let new_shape = u32::from(new_id);
        let raw = document.doc_info.raw_stream.as_deref().map(bytes_digest);
        let seal = document.doc_info.raw_provenance.clone();

        let Some(old) = replaced else {
            // Dedication: no text moves, so the layout stays as it is.
            let mut planned = document.doc_info.clone();
            planned.char_shapes.push(shape.clone());
            let declaration = &mut planned.styles[usize::from(style)];
            declaration.char_shape_id = new_id;
            declaration.raw_data = None;
            planned.raw_stream_dirty = true;
            let expected = document_resource_state_with_doc_info(document, &planned);
            let sections = other_section_state(document, usize::MAX);
            return self.atomic_edit(move |core| {
                {
                    let resources = &mut core.document_mut().doc_info;
                    resources.char_shapes.push(shape);
                    let declaration = &mut resources.styles[usize::from(style)];
                    declaration.char_shape_id = new_id;
                    declaration.raw_data = None;
                    resources.raw_stream_dirty = true;
                }
                let document = core.document();
                if document_resource_state(document) != expected
                    || other_section_state(document, usize::MAX) != sections
                    || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw
                    || document.doc_info.raw_provenance != seal
                {
                    return Err(failed);
                }
                Ok(new_id)
            });
        };

        let mut planned = document.clone();
        planned.doc_info.char_shapes.push(shape.clone());
        let declaration = &mut planned.doc_info.styles[usize::from(style)];
        declaration.char_shape_id = new_id;
        declaration.raw_data = None;
        planned.doc_info.raw_stream_dirty = true;
        let mut edited = Vec::new();
        for (index, section) in planned.sections.iter_mut().enumerate() {
            if remap_section(section, old, new_shape) == 0 {
                continue;
            }
            let original = &document.sections[index];
            if !raw_section_can_rebuild(original, &copy_section_model(original)) {
                return Err(unsupported);
            }
            section.raw_stream = None;
            edited.push(index);
        }
        // A reference the walk cannot reach would keep the old definition.
        if stored_reference_total(&planned, old)? != 0 {
            return Err(unsupported);
        }
        let moved = stored_reference_total(&planned, new_shape)?;
        let (expected_ranges, _) = linked_ranges(&planned, new_shape);
        let expected_resources = document_resource_state(&planned);
        let expected_sections = edited.iter().map(|&index| normalized_section(&planned.sections[index]))
            .collect::<Result<Vec<_>, _>>()?;
        let untouched: Vec<_> = document.sections.iter().enumerate()
            .filter(|(index, _)| !edited.contains(index))
            .map(|(index, section)| (
                index, section_model_digest(section),
                section.raw_stream.as_deref().map(bytes_digest), section.raw_provenance.clone(),
            )).collect();
        let format = self.opened_format;

        self.atomic_edit(move |core| {
            core.set_document(planned);
            let document = core.document();
            if document_resource_state(document) != expected_resources
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw
                || document.doc_info.raw_provenance != seal
            {
                return Err(failed);
            }
            for (index, digest, raw, provenance) in &untouched {
                let section = document.sections.get(*index).ok_or(failed)?;
                if section_model_digest(section) != *digest
                    || section.raw_stream.as_deref().map(bytes_digest) != *raw
                    || section.raw_provenance != *provenance
                {
                    return Err(failed);
                }
            }
            for (index, expected) in edited.iter().zip(&expected_sections) {
                // Recomposition may rewrite line layout. Everything else stays.
                if normalized_section(document.sections.get(*index).ok_or(failed)?)? != *expected {
                    return Err(failed);
                }
            }
            if stored_reference_total(document, old)? != 0 || stored_reference_total(document, new_shape)? != moved {
                return Err(failed);
            }
            if let Some(format) = format {
                let saved = match format {
                    crate::DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
                    crate::DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
                }.map_err(|_| unsupported)?;
                if !saved.content_loss().is_empty() {
                    return Err(unsupported);
                }
                let reopened = Self::open(&saved.into_bytes()).map_err(|_| unsupported)?;
                let model = reopened.core.document();
                let (ranges, _) = linked_ranges(model, new_shape);
                if ranges != expected_ranges
                    || stored_reference_total(model, old)? != 0
                    || model.doc_info.char_shapes.get(usize::from(new_id))
                        .is_none_or(|saved| char_shape_semantics(saved) != char_shape_semantics(&shape))
                    || model.doc_info.styles.get(usize::from(style)).map(|entry| entry.char_shape_id) != Some(new_id)
                {
                    return Err(failed);
                }
            }
            Ok(new_id)
        })
    }
}

/// What both writers keep of a character shape. `CharShapeMods::apply_to`
/// changes the flag fields but not the packed `attr` word; the HWP writer
/// packs the fields into `attr` and its reader stores that word, while the
/// HWPX reader rebuilds only a few of its bits.
fn char_shape_semantics(shape: &CharShape) -> [u8; 32] {
    let mut shape = shape.clone();
    shape.raw_data = None;
    shape.attr = 0;
    record_digest(&shape)
}

fn char_raw_can_rebuild(shape: &CharShape) -> bool {
    shape.raw_data.as_deref().is_none_or(|raw| raw == serialize_char_shape(shape))
}

/// Identity of a declaration and the content of its shape, without the stored record bytes.
fn definition_digest(style: u8, shape_id: u16, shape: &CharShape) -> [u8; 32] {
    let mut shape = shape.clone();
    shape.raw_data = None;
    record_digest(&(style, shape_id, &shape))
}

fn byte_at(text: &str, characters: usize) -> usize {
    text.char_indices().nth(characters).map_or(text.len(), |(byte, _)| byte)
}

#[path = "character_style_separation.rs"]
mod separation;

/// Every text range that stores `shape`, in story order, and the number of
/// stored run records those ranges cover.
fn linked_ranges(document: &EngineModel, shape: u32) -> (Vec<CharacterStyleLinkedRange>, usize) {
    let mut ranges = Vec::new();
    let mut covered = 0;
    for (index, section) in document.sections.iter().enumerate() {
        let mut found = Vec::new();
        for (anchor, paragraph) in section.paragraphs.iter().enumerate() {
            let place = Place { section: index, anchor, story: CharacterStyleStory::Body, in_table: false };
            walk(paragraph, place, &mut found);
        }
        // The section definition owns its master pages.
        let place = Place { section: index, anchor: 0, story: CharacterStyleStory::MasterPage, in_table: false };
        for master in &section.section_def.master_pages {
            walk_list(&master.paragraphs, place, &mut found);
        }
        for (paragraph, place) in found {
            covered += paragraph_runs(paragraph, place, shape, &mut ranges);
        }
    }
    (ranges, covered)
}

fn walk<'a>(paragraph: &'a Paragraph, place: Place, found: &mut Vec<(&'a Paragraph, Place)>) {
    found.push((paragraph, place));
    let story = |story| Place { story, in_table: false, ..place };
    for control in &paragraph.controls {
        match control {
            Control::Table(table) => {
                for cell in &table.cells {
                    walk_list(&cell.paragraphs, Place { in_table: true, ..place }, found);
                }
                walk_caption(&table.caption, place, found);
            }
            Control::Picture(picture) => walk_caption(&picture.caption, place, found),
            Control::Shape(object) => walk_shape(object, place, found),
            Control::Header(header) => walk_list(&header.paragraphs, story(CharacterStyleStory::Header), found),
            Control::Footer(footer) => walk_list(&footer.paragraphs, story(CharacterStyleStory::Footer), found),
            Control::Footnote(note) => walk_list(&note.paragraphs, story(CharacterStyleStory::Footnote), found),
            Control::Endnote(note) => walk_list(&note.paragraphs, story(CharacterStyleStory::Endnote), found),
            Control::HiddenComment(memo) => walk_list(&memo.paragraphs, story(CharacterStyleStory::Memo), found),
            Control::Field(field) => walk_list(&field.memo_paragraphs, story(CharacterStyleStory::Memo), found),
            // Master pages are listed once, from the section definition.
            _ => {}
        }
    }
}

fn walk_list<'a>(items: &'a [Paragraph], place: Place, found: &mut Vec<(&'a Paragraph, Place)>) {
    for paragraph in items {
        walk(paragraph, place, found);
    }
}

fn walk_caption<'a>(caption: &'a Option<Caption>, place: Place, found: &mut Vec<(&'a Paragraph, Place)>) {
    if let Some(caption) = caption {
        let place = Place { story: CharacterStyleStory::Caption, in_table: false, ..place };
        walk_list(&caption.paragraphs, place, found);
    }
}

fn walk_drawing<'a>(drawing: &'a DrawingObjAttr, place: Place, found: &mut Vec<(&'a Paragraph, Place)>) {
    if let Some(text) = &drawing.text_box {
        let place = Place { story: CharacterStyleStory::TextBox, in_table: false, ..place };
        walk_list(&text.paragraphs, place, found);
    }
    walk_caption(&drawing.caption, place, found);
}

fn walk_shape<'a>(object: &'a ShapeObject, place: Place, found: &mut Vec<(&'a Paragraph, Place)>) {
    match object {
        ShapeObject::Picture(picture) => walk_caption(&picture.caption, place, found),
        ShapeObject::Group(group) => {
            for child in &group.children {
                walk_shape(child, place, found);
            }
            walk_caption(&group.caption, place, found);
        }
        ShapeObject::Chart(chart) => {
            walk_drawing(&chart.drawing, place, found);
            walk_caption(&chart.caption, place, found);
        }
        ShapeObject::Ole(ole) => {
            walk_drawing(&ole.drawing, place, found);
            walk_caption(&ole.caption, place, found);
        }
        _ => {
            if let Some(drawing) = object.drawing() {
                walk_drawing(drawing, place, found);
            }
        }
    }
}

/// Records the text runs of one paragraph that store `shape`. Returns how
/// many stored run records cover those runs.
fn paragraph_runs(
    paragraph: &Paragraph, place: Place, shape: u32, ranges: &mut Vec<CharacterStyleLinkedRange>,
) -> usize {
    let entries = &paragraph.char_shapes;
    if !entries.iter().any(|entry| entry.char_shape_id == shape)
        || paragraph.char_offsets.len() != paragraph.text.chars().count()
        || !entries.is_sorted_by_key(|entry| entry.start_pos)
    {
        return 0;
    }
    // The same rule as `effective_shape_ids`: the first record applies until
    // a later record starts at or before the character.
    let mut covered = vec![false; entries.len()];
    let mut current = 0usize;
    let mut ids = Vec::with_capacity(paragraph.char_offsets.len());
    for &offset in &paragraph.char_offsets {
        while current + 1 < entries.len() && entries[current + 1].start_pos <= offset {
            current += 1;
        }
        covered[current] = true;
        ids.push(entries[current].char_shape_id);
    }
    let mut start = None;
    let mut push = |first: usize, end: usize| {
        let bytes = byte_at(&paragraph.text, first)..byte_at(&paragraph.text, end);
        ranges.push(CharacterStyleLinkedRange {
            anchor: BodyParagraph { section: place.section, paragraph: place.anchor },
            story: place.story,
            in_table: place.in_table,
            text: paragraph.text[bytes.clone()].to_owned(),
            bytes,
        });
    };
    for (index, &id) in ids.iter().enumerate() {
        match (id == shape, start) {
            (true, None) => start = Some(index),
            (false, Some(first)) => {
                push(first, index);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(first) = start {
        push(first, ids.len());
    }
    entries.iter().zip(&covered).filter(|(entry, covered)| **covered && entry.char_shape_id == shape).count()
}

/// Moves every stored reference of `old` to `new` in one section.
fn remap_section(section: &mut Section, old: u32, new: u32) -> usize {
    let mut changed = remap_list(&mut section.paragraphs, old, new);
    for master in &mut section.section_def.master_pages {
        changed += remap_list(&mut master.paragraphs, old, new);
    }
    changed
}

fn remap_list(items: &mut [Paragraph], old: u32, new: u32) -> usize {
    items.iter_mut().map(|paragraph| remap_paragraph(paragraph, old, new)).sum()
}

fn remap_paragraph(paragraph: &mut Paragraph, old: u32, new: u32) -> usize {
    let mut local = 0;
    for entry in &mut paragraph.char_shapes {
        if entry.char_shape_id == old {
            entry.char_shape_id = new;
            local += 1;
        }
    }
    let mut nested = 0;
    for control in &mut paragraph.controls {
        nested += match control {
            Control::Table(table) => {
                table.cells.iter_mut().map(|cell| remap_list(&mut cell.paragraphs, old, new)).sum::<usize>()
                    + remap_caption(&mut table.caption, old, new)
            }
            Control::Picture(picture) => remap_caption(&mut picture.caption, old, new),
            Control::Shape(object) => remap_shape(object, old, new),
            Control::Header(header) => remap_list(&mut header.paragraphs, old, new),
            Control::Footer(footer) => remap_list(&mut footer.paragraphs, old, new),
            Control::Footnote(note) => remap_list(&mut note.paragraphs, old, new),
            Control::Endnote(note) => remap_list(&mut note.paragraphs, old, new),
            Control::HiddenComment(memo) => remap_list(&mut memo.paragraphs, old, new),
            Control::Field(field) => remap_list(&mut field.memo_paragraphs, old, new),
            Control::SectionDef(definition) => definition.master_pages.iter_mut()
                .map(|master| remap_list(&mut master.paragraphs, old, new)).sum(),
            Control::CharOverlap(overlap) => {
                let mut count = 0;
                for id in &mut overlap.char_shape_ids {
                    if *id == old {
                        *id = new;
                        count += 1;
                    }
                }
                local += count;
                0
            }
            _ => 0,
        };
    }
    if local > 0 {
        // The stored line partition no longer matches its character input.
        paragraph.invalidate_layout_inputs();
    }
    local + nested
}

fn remap_caption(caption: &mut Option<Caption>, old: u32, new: u32) -> usize {
    caption.as_mut().map_or(0, |caption| remap_list(&mut caption.paragraphs, old, new))
}

fn remap_drawing(drawing: &mut DrawingObjAttr, old: u32, new: u32) -> usize {
    drawing.text_box.as_mut().map_or(0, |text| remap_list(&mut text.paragraphs, old, new))
        + remap_caption(&mut drawing.caption, old, new)
}

fn remap_shape(object: &mut ShapeObject, old: u32, new: u32) -> usize {
    match object {
        ShapeObject::Picture(picture) => remap_caption(&mut picture.caption, old, new),
        ShapeObject::Group(group) => {
            group.children.iter_mut().map(|child| remap_shape(child, old, new)).sum::<usize>()
                + remap_caption(&mut group.caption, old, new)
        }
        ShapeObject::Chart(chart) => remap_drawing(&mut chart.drawing, old, new) + remap_caption(&mut chart.caption, old, new),
        ShapeObject::Ole(ole) => remap_drawing(&mut ole.drawing, old, new) + remap_caption(&mut ole.caption, old, new),
        _ => object.drawing_mut().map_or(0, |drawing| remap_drawing(drawing, old, new)),
    }
}

/// The section model without line layout, which recomposition may rewrite.
fn normalized_section(section: &Section) -> Result<serde_json::Value, EditDocumentError> {
    let mut value = serde_json::to_value((&section.section_def, &section.paragraphs))
        .map_err(|_| EditDocumentError::UnsupportedContent)?;
    strip_layout(&mut value);
    Ok(value)
}

fn strip_layout(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(fields) => {
            for key in ["line_segs", "layout_only_fill_lines", "hwpx_axis_shift"] {
                fields.remove(key);
            }
            fields.values_mut().for_each(strip_layout);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(strip_layout),
        _ => {}
    }
}

/// Counts every stored run record and overlapped-character entry in any story
/// of the document that references `shape`. The count reads the serialized
/// model, so a story the walk above does not reach is still seen.
fn stored_reference_total(document: &EngineModel, shape: u32) -> Result<usize, EditDocumentError> {
    let mut total = 0usize;
    for section in &document.sections {
        total += stored_references(&section.paragraphs, shape)?;
        total += stored_references(&section.section_def, shape)?;
    }
    Ok(total)
}

fn stored_references<T: serde::Serialize>(model: &T, shape: u32) -> Result<usize, EditDocumentError> {
    let value = serde_json::to_value(model).map_err(|_| EditDocumentError::UnsupportedContent)?;
    Ok(count_references(&value, u64::from(shape)))
}

fn count_references(value: &serde_json::Value, shape: u64) -> usize {
    match value {
        serde_json::Value::Object(fields) => fields.iter().map(|(key, value)| match (key.as_str(), value) {
            ("char_shapes", serde_json::Value::Array(entries)) => entries.iter()
                .filter(|entry| entry.get("char_shape_id").and_then(serde_json::Value::as_u64) == Some(shape))
                .count(),
            ("char_shape_ids", serde_json::Value::Array(ids)) => {
                ids.iter().filter(|id| id.as_u64() == Some(shape)).count()
            }
            _ => count_references(value, shape),
        }).sum(),
        serde_json::Value::Array(items) => items.iter().map(|item| count_references(item, shape)).sum(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        new_document, open_document, CharacterFormat, CharacterStyleRange, DocumentEdit, DocumentFormat,
        NewDocument, TextPosition, TextRange,
    };
    use std::ops::Range;

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const TEXT: &str = "가나다라마";
    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    fn bytes(characters: Range<usize>) -> Range<usize> {
        byte_at(TEXT, characters.start)..byte_at(TEXT, characters.end)
    }

    fn range(characters: Range<usize>) -> TextRange {
        TextRange { paragraph: BODY, bytes: bytes(characters) }
    }

    /// A new document saved straight to HWP keeps template DocInfo records
    /// that the style ports refuse as opaque (see the G038 legacy case). The
    /// seed goes through HWPX first, like the other style order fixtures.
    fn seeded() -> crate::Document {
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
        }).unwrap();
        open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap()
    }

    fn shape_ids(document: &crate::Document) -> Vec<u32> {
        super::super::body_fonts::effective_shape_ids(&document.inner.core.document().sections[0].paragraphs[0])
            .collect()
    }

    fn declared(document: &crate::Document, style: u8) -> u32 {
        u32::from(document.inner.core.document().doc_info.styles[usize::from(style)].char_shape_id)
    }

    fn bold() -> CharacterStyleDefinitionChange {
        CharacterStyleDefinitionChange { weight: Some(FontWeight::Bold), ..Default::default() }
    }

    fn body(bytes: Range<usize>, text: &str) -> CharacterStyleLinkedRange {
        CharacterStyleLinkedRange {
            anchor: BODY, story: CharacterStyleStory::Body, in_table: false, bytes, text: text.into(),
        }
    }

    #[test]
    fn n012_owned_definition_edit_follows_linked_ranges_after_reopen_in_both_formats() {
        let seed = seeded();
        for format in FORMATS {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let plain = shape_ids(&document)[0];
            let style = document.create_body_character_style(range(0..1), "N012 강조").unwrap();
            let other = document.create_body_character_style(range(0..1), "N012 다른 이름").unwrap();

            // Both styles and the paragraph styles declare the plain shape.
            let shared = document.character_style_link(style).unwrap();
            assert_eq!(u32::from(shared.shape), plain);
            assert!(matches!(&shared.ownership, CharacterStyleOwnership::SharedWithStyles(ids) if ids.contains(&other)));
            let before = document.encode(format).unwrap();
            assert_eq!(
                document.set_character_style_definition(style, shared.definition, bold()),
                Err(EditDocumentError::UnsupportedContent), "{format:?}",
            );
            assert!(document.encode(format).unwrap() == before);

            // A dedicated record separates this style. Existing text keeps the shared record.
            let owned = document.dedicate_character_style_shape(style, shared.definition).unwrap();
            assert_ne!(u32::from(owned), plain);
            assert_eq!(declared(&document, style), u32::from(owned));
            assert_eq!(declared(&document, other), plain);
            assert_eq!(shape_ids(&document), [plain; 5]);
            assert_eq!(
                document.dedicate_character_style_shape(style, shared.definition),
                Err(EditDocumentError::InvalidRange),
            );
            let link = document.character_style_link(style).unwrap();
            assert_eq!(link.ownership, CharacterStyleOwnership::Owned);
            assert!(link.linked.is_empty());
            assert_eq!(link.other_references, 0);

            // "나다" receives the named style. "라" receives direct bold.
            assert_eq!(document.apply_character_style(CharacterStyleRange::Body(range(1..3)), style), Ok(true));
            document.set_body_character_format(range(3..4), CharacterFormat {
                weight: Some(FontWeight::Bold), slant: None,
            }).unwrap();
            let mut document = open_document(&document.encode(format).unwrap()).unwrap();
            let direct = shape_ids(&document)[3];
            assert_eq!(shape_ids(&document), [plain, u32::from(owned), u32::from(owned), direct, plain]);

            let link = document.character_style_link(style).unwrap();
            assert_eq!(link.ownership, CharacterStyleOwnership::Owned);
            assert_eq!(link.other_references, 0);
            assert_eq!(link.linked, [body(bytes(1..3), "나다")]);

            let saved = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            let edit = document.set_character_style_definition(style, link.definition, bold())
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert!(edit.changed);
            assert_eq!(edit.ranges, 1);
            let linked = u32::from(edit.shape);
            assert_ne!(linked, u32::from(owned));
            // The definition now looks like the direct bold but keeps its own record.
            assert_ne!(linked, direct);
            assert_eq!(shape_ids(&document), [plain, linked, linked, direct, plain]);
            assert_eq!(declared(&document, other), plain);
            // The identity captured before the edit is stale now.
            assert_eq!(
                document.set_character_style_definition(style, link.definition, bold()),
                Err(EditDocumentError::InvalidRange),
            );

            let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(declared(&reopened, style), linked);
            assert_eq!(shape_ids(&reopened), [plain, linked, linked, direct, plain]);
            assert_eq!(reopened.paragraph_text(BODY), Ok(TEXT));
            let weight = |document: &crate::Document, character: usize| {
                document.body_character_format_at(TextPosition { paragraph: BODY, byte: byte_at(TEXT, character) })
                    .unwrap().weight
            };
            assert_eq!(weight(&reopened, 0), FontWeight::Regular);
            assert_eq!(weight(&reopened, 1), FontWeight::Bold);
            assert_eq!(weight(&reopened, 2), FontWeight::Bold);

            // New direct bold with the same look never resolves to the definition record.
            reopened.set_body_character_format(range(4..5), CharacterFormat {
                weight: Some(FontWeight::Bold), slant: None,
            }).unwrap();
            let later_direct = shape_ids(&reopened)[4];
            assert_ne!(later_direct, linked);
            assert_ne!(later_direct, plain);
            assert_eq!(shape_ids(&reopened)[..4], [plain, linked, linked, direct]);

            // A second edit after the reopen still reaches only the linked range.
            let link = reopened.character_style_link(style).unwrap();
            assert_eq!(link.linked.len(), 1);
            let edit = reopened.set_character_style_definition(style, link.definition, CharacterStyleDefinitionChange {
                slant: Some(FontSlant::Italic), ..Default::default()
            }).unwrap();
            let slanted = u32::from(edit.shape);
            let last = open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(shape_ids(&last), [plain, slanted, slanted, direct, later_direct]);
            assert_eq!(declared(&last, style), slanted);
            assert_eq!(last.paragraph_text(BODY), Ok(TEXT));

            document.restore_checkpoint(&checkpoint).unwrap();
            assert!(document.encode(format).unwrap() == saved, "{format:?}");
            assert_eq!(shape_ids(&document), [plain, u32::from(owned), u32::from(owned), direct, plain]);
        }
    }

    #[test]
    fn n012_definition_edit_refuses_shapes_shared_with_numbering_or_bullets() {
        let seed = seeded();
        for format in FORMATS {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let style = document.create_owned_body_character_style(range(0..1), "N012 번호 머리", false).unwrap();
            let owned = declared(&document, style);
            assert_eq!(document.apply_character_style(CharacterStyleRange::Body(range(1..3)), style), Ok(true));

            // A bullet that draws with the same record makes the link ambiguous.
            let info = &mut document.inner.core.document_mut().doc_info;
            info.bullets.push(::rhwp::model::style::Bullet {
                bullet_char: '●', char_shape_id: owned, ..Default::default()
            });
            info.bullet_count = info.bullets.len() as u32;
            let link = document.character_style_link(style).unwrap();
            assert_eq!(link.ownership, CharacterStyleOwnership::ReferencedByResources);
            let ids = shape_ids(&document);
            assert_eq!(
                document.set_character_style_definition(style, link.definition, bold()),
                Err(EditDocumentError::UnsupportedContent), "{format:?}",
            );
            assert_eq!(shape_ids(&document), ids);
            assert_eq!(declared(&document, style), owned);

            // An unchanged definition is not an edit, also for a shared record.
            assert_eq!(
                document.set_character_style_definition(style, link.definition, CharacterStyleDefinitionChange::default()),
                Ok(CharacterStyleDefinitionEdit { changed: false, shape: link.shape, ranges: 0 }),
            );
            assert_eq!(
                document.set_character_style_definition(style, link.definition, CharacterStyleDefinitionChange {
                    size: Some(99), ..Default::default()
                }),
                Err(EditDocumentError::InvalidRange),
            );
        }
    }

    #[test]
    fn n012_definition_edit_reaches_a_linked_range_in_a_table_cell() {
        use crate::{CellParagraph, CellTextRange, PageRange};

        let mut seed = seeded();
        // The table gets its own paragraph so the first one stays plain text.
        seed.apply(DocumentEdit::SplitParagraph {
            at: TextPosition { paragraph: BODY, byte: TEXT.len() },
        }).unwrap();
        seed.apply(DocumentEdit::InsertTable {
            at: TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 1 }, byte: 0 }, rows: 1, columns: 1,
        }).unwrap();
        let table = seed.layout(PageRange(0..1)).unwrap().pages[0].table_cells[0].table;
        seed.replace_cell_text(CellTextRange {
            paragraph: CellParagraph { table, row: 0, column: 0, paragraph: 0 }, bytes: 0..0,
        }, "셀가나").unwrap();

        for format in FORMATS {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let style = document.create_owned_body_character_style(range(0..1), "N012 셀 강조", false).unwrap();
            let owned = declared(&document, style);
            let anchor = table.anchor;
            document.inner.core.set_char_shape_id_in_cell_by_path(
                anchor.section, anchor.paragraph, &[(table.control, 0, 0)], 1, 3, owned,
            ).unwrap();
            let mut document = open_document(&document.encode(format).unwrap()).unwrap();
            let link = document.character_style_link(style).unwrap();
            assert_eq!(link.ownership, CharacterStyleOwnership::Owned);
            assert_eq!(link.linked, [CharacterStyleLinkedRange {
                anchor, story: CharacterStyleStory::Body, in_table: true,
                bytes: "셀".len().."셀가나".len(), text: "가나".into(),
            }]);
            let edit = document.set_character_style_definition(style, link.definition, bold())
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!(edit.ranges, 1);
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let after = reopened.character_style_link(style).unwrap();
            assert_eq!(after.shape, edit.shape);
            assert_eq!(after.linked, link.linked);
            assert_eq!(after.other_references, 0);
            assert_eq!(reopened.paragraph_text(BODY), Ok(TEXT));
        }
    }

    #[test]
    fn n012_definition_edit_reaches_a_linked_header_story_in_both_formats() {
        use crate::{HeaderFooterKind, HeaderFooterPages};
        use ::rhwp::model::paragraph::CharShapeRef;

        const HEADER: &str = "머리 글😀";
        let seed = seeded();
        for format in FORMATS {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let plain = shape_ids(&document)[0];
            let style = document.create_owned_body_character_style(range(0..1), "N012 머리말 강조", false).unwrap();
            let owned = declared(&document, style);
            let address = document.create_header_footer(0, HeaderFooterKind::Header, HeaderFooterPages::All).unwrap();
            document.replace_header_footer_text(address, 0..0, HEADER).unwrap();
            // Store the style's record on the header text, as a header style command would.
            let model = document.inner.core.document_mut();
            let section = &mut model.sections[address.anchor.section];
            let Control::Header(header) = &mut section.paragraphs[address.anchor.paragraph].controls[address.control]
            else { panic!("{format:?}: header control") };
            header.paragraphs[0].char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: owned }];
            section.raw_stream = None;
            let mut document = open_document(&document.encode(format).unwrap()).unwrap();

            let link = document.character_style_link(style).unwrap();
            assert_eq!(link.ownership, CharacterStyleOwnership::Owned, "{format:?}");
            let header_range = CharacterStyleLinkedRange {
                anchor: address.anchor, story: CharacterStyleStory::Header, in_table: false,
                bytes: 0..HEADER.len(), text: HEADER.into(),
            };
            assert_eq!(link.linked, [header_range.clone()]);

            let before = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            let edit = document.set_character_style_definition(style, link.definition, bold())
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!(edit.ranges, 1);
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let after = reopened.character_style_link(style).unwrap();
            assert_eq!(after.shape, edit.shape);
            assert_eq!(after.linked, [header_range]);
            assert_eq!(after.other_references, 0);
            assert_eq!(reopened.header_footer_text(address).unwrap(), HEADER);
            assert_eq!(reopened.paragraph_text(BODY), Ok(TEXT));
            assert_eq!(shape_ids(&reopened), [plain; 5]);

            document.restore_checkpoint(&checkpoint).unwrap();
            assert!(document.encode(format).unwrap() == before, "{format:?}");
        }
    }
}
