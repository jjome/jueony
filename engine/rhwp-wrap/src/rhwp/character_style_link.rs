//! N012: the durable link between a named character style and the text that
//! uses it, and a definition edit that follows that link.
//!
//! HWP and HWPX store no character-style ID on a run. A run stores only its
//! character-shape ID, so the link is the shape record itself. A named style
//! owns its link when no other style declaration uses the same record. The
//! pinned engine never resolves direct formatting to a record that a
//! character style declares, so direct formatting with equal properties gets
//! a different ID. Two styles that share one record are ambiguous: the
//! definition edit refuses them until one receives a dedicated record.

use std::ops::Range;

use ::rhwp::model::{
    control::Control,
    document::{Document as EngineModel, Section},
    paragraph::Paragraph,
    raw_provenance::{bytes_digest, record_digest, section_model_digest},
    style::{CharShape, CharShapeMods},
};
use ::rhwp::serializer::doc_info::serialize_char_shape;

use super::{
    body_fonts::effective_shape_ids,
    preservation::{
        copy_section_model, doc_info_can_rebuild, document_resource_state,
        document_resource_state_with_doc_info, raw_section_can_rebuild,
    },
    EngineDocument,
};
use crate::{
    BodyParagraph, CharacterStyleDefinitionChange, CharacterStyleDefinitionEdit, CharacterStyleLink,
    CharacterStyleLinkedRange, CharacterStyleOwnership, EditDocumentError, FontSlant, FontWeight,
};

/// One body or table-cell paragraph whose text stores the linked shape.
struct LinkedLeaf {
    section: usize,
    /// The body paragraph, or the body paragraph that anchors the table.
    paragraph: usize,
    /// Engine cell path: control, cell and paragraph index per table level.
    path: Vec<(usize, usize, usize)>,
    /// The effective shape ID of every character before the edit.
    ids: Vec<u32>,
    /// Half-open character ranges that store the linked shape.
    runs: Vec<Range<usize>>,
    public: Vec<CharacterStyleLinkedRange>,
}

impl EngineDocument {
    /// Reads how a named character style is tied to the text that uses it.
    pub(crate) fn character_style_link(&self, style: u8) -> Result<CharacterStyleLink, EditDocumentError> {
        self.character_style_link_model(style).map(|(link, _)| link)
    }

    fn character_style_link_model(
        &self, style: u8,
    ) -> Result<(CharacterStyleLink, Vec<LinkedLeaf>), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let document = self.core.document();
        let info = &document.doc_info;
        let declaration = info.styles.get(usize::from(style)).filter(|entry| entry.style_type == 1)
            .ok_or(EditDocumentError::InvalidRange)?;
        let shape_id = declaration.char_shape_id;
        let shape = info.char_shapes.get(usize::from(shape_id)).ok_or(unsupported)?;
        let wanted = u32::from(shape_id);

        // Paragraph styles count too: their paragraphs store the same ID.
        let mut shared = false;
        let mut sharing = Vec::new();
        for (index, other) in info.styles.iter().enumerate() {
            if index != usize::from(style) && other.char_shape_id == shape_id {
                shared = true;
                if let Ok(id) = u8::try_from(index) {
                    sharing.push(id);
                }
            }
        }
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

        let mut leaves = Vec::new();
        let mut rewritable = 0usize;
        for (section_index, section) in document.sections.iter().enumerate() {
            for (paragraph_index, paragraph) in section.paragraphs.iter().enumerate() {
                collect_linked(paragraph, section_index, paragraph_index, &[], wanted, &mut leaves, &mut rewritable);
            }
        }
        let total = stored_reference_total(document, wanted)?;
        let linked = leaves.iter().flat_map(|leaf| leaf.public.iter().cloned()).collect();
        let link = CharacterStyleLink {
            shape: shape_id,
            definition: definition_digest(style, shape_id, shape),
            ownership,
            linked,
            other_references: total.saturating_sub(rewritable),
        };
        Ok((link, leaves))
    }

    /// Gives the style a fresh copy of its character shape. Existing runs keep
    /// the previous record because their origin cannot be proven.
    pub(crate) fn dedicate_character_style_shape(
        &mut self, style: u8, definition: [u8; 32],
    ) -> Result<u16, EditDocumentError> {
        let (link, _) = self.character_style_link_model(style)?;
        if link.definition != definition {
            return Err(EditDocumentError::InvalidRange);
        }
        let current = &self.core.document().doc_info.char_shapes[usize::from(link.shape)];
        if !char_raw_can_rebuild(current) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mut copy = current.clone();
        copy.raw_data = None;
        self.install_definition_shape(style, copy, Vec::new(), None)
    }

    /// Changes the definition of an owned character style and moves every
    /// linked range to the new record in the same edit.
    pub(crate) fn set_character_style_definition(
        &mut self, style: u8, definition: [u8; 32], change: CharacterStyleDefinitionChange,
    ) -> Result<CharacterStyleDefinitionEdit, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        if change.size.is_some_and(|size| !(100..=20000).contains(&size)) {
            return Err(EditDocumentError::InvalidRange);
        }
        let (link, leaves) = self.character_style_link_model(style)?;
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
        // A shared record cannot tell this style's ranges from another style's
        // or from paragraph defaults. A reference outside rewritable text
        // would silently keep the old definition.
        if link.ownership != CharacterStyleOwnership::Owned || link.other_references != 0 {
            return Err(unsupported);
        }
        let ranges: usize = leaves.iter().map(|leaf| leaf.runs.len()).sum();
        let shape = self.install_definition_shape(style, updated, leaves, Some(u32::from(link.shape)))?;
        Ok(CharacterStyleDefinitionEdit { changed: true, shape, ranges })
    }

    /// Appends `shape`, points the declaration at it and moves the linked runs.
    /// With `replaced`, no stored reference to that previous ID may remain.
    fn install_definition_shape(
        &mut self, style: u8, shape: CharShape, leaves: Vec<LinkedLeaf>, replaced: Option<u32>,
    ) -> Result<u16, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let document = self.core.document();
        if !doc_info_can_rebuild(document) {
            return Err(unsupported);
        }
        let new_id = u16::try_from(document.doc_info.char_shapes.len()).map_err(|_| unsupported)?;
        let new_shape = u32::from(new_id);
        let mut planned = document.doc_info.clone();
        planned.char_shapes.push(shape.clone());
        let declaration = planned.styles.get_mut(usize::from(style)).ok_or(unsupported)?;
        declaration.char_shape_id = new_id;
        declaration.raw_data = None;
        planned.raw_stream_dirty = true;
        let expected_resources = document_resource_state_with_doc_info(document, &planned);
        let raw = document.doc_info.raw_stream.as_deref().map(bytes_digest);
        let seal = document.doc_info.raw_provenance.clone();

        let mut expected_sections: Vec<Option<Section>> = document.sections.iter().map(|_| None).collect();
        for leaf in &leaves {
            if expected_sections[leaf.section].is_none() {
                let original = &document.sections[leaf.section];
                let model = copy_section_model(original);
                if !raw_section_can_rebuild(original, &model) {
                    return Err(unsupported);
                }
                expected_sections[leaf.section] = Some(model);
            }
        }
        let untouched = |document: &EngineModel, edited: &[Option<Section>]| -> Vec<_> {
            document.sections.iter().enumerate().filter(|(index, _)| edited[*index].is_none())
                .map(|(_, section)| (
                    section_model_digest(section),
                    section.raw_stream.as_deref().map(bytes_digest),
                    section.raw_provenance.clone(),
                )).collect()
        };
        let other_sections = untouched(document, &expected_sections);

        self.atomic_edit(move |core| {
            let mut expected_sections = expected_sections;
            {
                let resources = &mut core.document_mut().doc_info;
                resources.char_shapes.push(shape);
                let declaration = &mut resources.styles[usize::from(style)];
                declaration.char_shape_id = new_id;
                declaration.raw_data = None;
                resources.raw_stream_dirty = true;
            }
            for leaf in &leaves {
                for run in &leaf.runs {
                    let applied = if leaf.path.is_empty() {
                        core.set_char_shape_id_native(leaf.section, leaf.paragraph, run.start, run.end, new_shape)
                    } else {
                        core.set_char_shape_id_in_cell_by_path(
                            leaf.section, leaf.paragraph, &leaf.path, run.start, run.end, new_shape,
                        )
                    };
                    applied.map_err(|_| failed)?;
                }
            }
            let document = core.document();
            for leaf in &leaves {
                let actual = leaf_paragraph(&document.sections[leaf.section], leaf).ok_or(failed)?;
                let intended = leaf.ids.iter().map(|&id| if Some(id) == replaced { new_shape } else { id });
                if !actual.char_shapes.is_sorted_by_key(|entry| entry.start_pos)
                    || !effective_shape_ids(actual).eq(intended)
                {
                    return Err(failed);
                }
                let expected = expected_sections[leaf.section].as_mut()
                    .and_then(|section| leaf_paragraph_mut(section, leaf)).ok_or(failed)?;
                // The engine may reflow each edited paragraph. Its text and
                // style link, and every other paragraph, must stay as they were.
                expected.char_shapes.clone_from(&actual.char_shapes);
                expected.line_segs.clone_from(&actual.line_segs);
                expected.layout_only_fill_lines = actual.layout_only_fill_lines;
                expected.hwpx_axis_shift = actual.hwpx_axis_shift;
            }
            for (index, expected) in expected_sections.iter().enumerate() {
                if expected.as_ref().is_some_and(|expected| {
                    section_model_digest(&document.sections[index]) != section_model_digest(expected)
                }) {
                    return Err(failed);
                }
            }
            if untouched(document, &expected_sections) != other_sections
                || document_resource_state(document) != expected_resources
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw
                || document.doc_info.raw_provenance != seal
            {
                return Err(failed);
            }
            if let Some(previous) = replaced {
                if stored_reference_total(document, previous)? != 0 {
                    return Err(unsupported);
                }
            }
            Ok(new_id)
        })
    }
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

/// Records the text runs of one paragraph that store `shape`, then descends
/// into its table cells. `rewritable` counts the stored run records covered.
fn collect_linked(
    paragraph: &Paragraph, section: usize, anchor: usize, path: &[(usize, usize, usize)], shape: u32,
    leaves: &mut Vec<LinkedLeaf>, rewritable: &mut usize,
) {
    let entries = &paragraph.char_shapes;
    if entries.iter().any(|entry| entry.char_shape_id == shape)
        && paragraph.char_offsets.len() == paragraph.text.chars().count()
        && entries.is_sorted_by_key(|entry| entry.start_pos)
    {
        // The same rule as `effective_shape_ids`: the first record applies
        // until a later record starts at or before the character.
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
        let mut runs = Vec::new();
        let mut start = None;
        for (index, &id) in ids.iter().enumerate() {
            match (id == shape, start) {
                (true, None) => start = Some(index),
                (false, Some(first)) => {
                    runs.push(first..index);
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(first) = start {
            runs.push(first..ids.len());
        }
        if !runs.is_empty() {
            *rewritable += entries.iter().zip(&covered)
                .filter(|(entry, covered)| **covered && entry.char_shape_id == shape).count();
            let public = runs.iter().map(|run| {
                let bytes = byte_at(&paragraph.text, run.start)..byte_at(&paragraph.text, run.end);
                CharacterStyleLinkedRange {
                    anchor: BodyParagraph { section, paragraph: anchor },
                    in_table: !path.is_empty(),
                    text: paragraph.text[bytes.clone()].to_owned(),
                    bytes,
                }
            }).collect();
            leaves.push(LinkedLeaf { section, paragraph: anchor, path: path.to_vec(), ids, runs, public });
        }
    }
    for (control, entry) in paragraph.controls.iter().enumerate() {
        let Control::Table(table) = entry else { continue };
        for (cell, contents) in table.cells.iter().enumerate() {
            for (index, inner) in contents.paragraphs.iter().enumerate() {
                let mut inner_path = path.to_vec();
                inner_path.push((control, cell, index));
                collect_linked(inner, section, anchor, &inner_path, shape, leaves, rewritable);
            }
        }
    }
}

fn leaf_paragraph<'a>(section: &'a Section, leaf: &LinkedLeaf) -> Option<&'a Paragraph> {
    let mut current = section.paragraphs.get(leaf.paragraph)?;
    for &(control, cell, paragraph) in &leaf.path {
        let Control::Table(table) = current.controls.get(control)? else { return None };
        current = table.cells.get(cell)?.paragraphs.get(paragraph)?;
    }
    Some(current)
}

fn leaf_paragraph_mut<'a>(section: &'a mut Section, leaf: &LinkedLeaf) -> Option<&'a mut Paragraph> {
    let mut current = section.paragraphs.get_mut(leaf.paragraph)?;
    for &(control, cell, paragraph) in &leaf.path {
        let Control::Table(table) = current.controls.get_mut(control)? else { return None };
        current = table.cells.get_mut(cell)?.paragraphs.get_mut(paragraph)?;
    }
    Some(current)
}

/// Counts every stored run record and overlapped-character entry in any story
/// of the document that references `shape`. Headers, notes, text boxes,
/// captions and master pages are found through the serialized model, so a
/// story this module cannot rewrite is still seen.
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

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const TEXT: &str = "가나다라마";

    fn bytes(characters: Range<usize>) -> Range<usize> {
        byte_at(TEXT, characters.start)..byte_at(TEXT, characters.end)
    }

    fn range(characters: Range<usize>) -> TextRange {
        TextRange { paragraph: BODY, bytes: bytes(characters) }
    }

    fn shape_ids(document: &crate::Document) -> Vec<u32> {
        effective_shape_ids(&document.inner.core.document().sections[0].paragraphs[0]).collect()
    }

    fn declared(document: &crate::Document, style: u8) -> u32 {
        u32::from(document.inner.core.document().doc_info.styles[usize::from(style)].char_shape_id)
    }

    fn bold() -> CharacterStyleDefinitionChange {
        CharacterStyleDefinitionChange { weight: Some(FontWeight::Bold), ..Default::default() }
    }

    #[test]
    fn n012_owned_definition_edit_follows_linked_ranges_after_reopen_in_both_formats() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
        }).unwrap();

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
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
            assert_eq!(link.linked, [CharacterStyleLinkedRange {
                anchor: BODY, in_table: false, bytes: bytes(1..3), text: "나다".into(),
            }]);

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
    fn n012_definition_edit_refuses_references_outside_rewritable_text() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
        }).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let style = document.create_body_character_style(range(0..1), "N012 번호 머리").unwrap();
            let shared = document.character_style_link(style).unwrap();
            let owned = document.dedicate_character_style_shape(style, shared.definition).unwrap();
            assert_eq!(document.apply_character_style(CharacterStyleRange::Body(range(1..3)), style), Ok(true));

            // A bullet that draws with the same record makes the link ambiguous.
            let info = &mut document.inner.core.document_mut().doc_info;
            info.bullets.push(::rhwp::model::style::Bullet {
                bullet_char: '●', char_shape_id: u32::from(owned), ..Default::default()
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
            assert_eq!(declared(&document, style), u32::from(owned));

            // An unchanged definition is not an edit, also for a shared record.
            assert_eq!(
                document.set_character_style_definition(style, link.definition, CharacterStyleDefinitionChange::default()),
                Ok(CharacterStyleDefinitionEdit { changed: false, shape: owned, ranges: 0 }),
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

        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
        }).unwrap();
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

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let style = document.create_body_character_style(range(0..1), "N012 셀 강조").unwrap();
            let shared = document.character_style_link(style).unwrap();
            let owned = document.dedicate_character_style_shape(style, shared.definition).unwrap();
            let anchor = table.anchor;
            document.inner.core.set_char_shape_id_in_cell_by_path(
                anchor.section, anchor.paragraph, &[(table.control, 0, 0)], 1, 3, u32::from(owned),
            ).unwrap();
            let mut document = open_document(&document.encode(format).unwrap()).unwrap();
            let link = document.character_style_link(style).unwrap();
            assert_eq!(link.ownership, CharacterStyleOwnership::Owned);
            assert_eq!(link.linked, [CharacterStyleLinkedRange {
                anchor, in_table: true, bytes: "셀".len().."셀가나".len(), text: "가나".into(),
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
}
