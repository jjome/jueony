use ::rhwp::model::{
    document::DocInfo,
    raw_provenance::{bytes_digest, section_model_digest},
};

use super::{
    body_fonts::effective_shape_ids,
    nested_cell::resolve_leaf_model,
    preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild},
    body_paragraph, replacement_source, structurally_editable_paragraph, unmerged_cell, BodyParagraph, Control,
    EngineDocument,
};
use crate::{CharacterStyleRange, EditDocumentError, NestedCellAddress};

impl EngineDocument {
    pub(crate) fn character_style_declarations(&self) -> Vec<(u8, String)> {
        let resources = &self.core.document().doc_info;
        resources.styles.iter().take(usize::from(u8::MAX) + 1).enumerate().filter_map(|(id, style)| {
            character_shape_id(resources, id as u8).ok()?;
            let name = if style.local_name.is_empty() { &style.english_name } else { &style.local_name };
            Some((id as u8, name.clone()))
        }).collect()
    }

    pub(crate) fn apply_character_style(
        &mut self, range: CharacterStyleRange, style: u8,
    ) -> Result<bool, EditDocumentError> {
        let document = self.core.document();
        let shape_id = character_shape_id(&document.doc_info, style)?;
        let (anchor, paragraph, path, bytes) = match &range {
            CharacterStyleRange::Body(range) => (
                range.paragraph, structurally_editable_paragraph(&self.core, range.paragraph)?,
                Vec::new(), &range.bytes,
            ),
            CharacterStyleRange::NestedCell(range) => {
                // A direct cell paragraph or a nested leaf holds the text. A
                // cell paragraph that hosts another table is not a text range.
                if names_table_container(&self.core, &range.address) {
                    return Err(EditDocumentError::InvalidRange);
                }
                let (paragraph, path) = resolve_leaf_model(&self.core, &range.address)?;
                (range.address.anchor, paragraph, path, &range.bytes)
            }
        };
        let (before, selected) = replacement_source(&paragraph.text, bytes, "")?;
        let start = before.chars().count();
        let end = start + selected.chars().count();
        if start == end {
            return Ok(false);
        }
        if paragraph.char_offsets.len() != paragraph.text.chars().count()
            || !paragraph.char_shapes.is_sorted_by_key(|shape| shape.start_pos)
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mut intended: Vec<_> = effective_shape_ids(paragraph).collect();
        if intended.iter().any(|&id| id as usize >= document.doc_info.char_shapes.len()) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if intended[start..end].iter().all(|&id| id == shape_id) {
            return Ok(false);
        }
        intended[start..end].fill(shape_id);
        let BodyParagraph { section, paragraph } = anchor;
        let original = &document.sections[section];
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let resources = document_resource_state(document);
        let other_sections = other_section_state(document, section);
        let raw = document.doc_info.raw_stream.as_deref().map(bytes_digest);
        let seal = document.doc_info.raw_provenance.clone();
        self.atomic_edit(|core| {
            if path.is_empty() {
                core.set_char_shape_id_native(section, paragraph, start, end, shape_id)
            } else {
                core.set_char_shape_id_in_cell_by_path(section, paragraph, &path, start, end, shape_id)
            }.map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            let actual = &document.sections[section];
            let mut actual_leaf = &actual.paragraphs[paragraph];
            let mut expected_leaf = &mut expected.paragraphs[paragraph];
            for &(control, cell, para) in &path {
                let (Some(Control::Table(actual_table)), Some(Control::Table(expected_table))) =
                    (actual_leaf.controls.get(control), expected_leaf.controls.get_mut(control))
                else { return Err(EditDocumentError::EditFailed) };
                actual_leaf = actual_table.cells.get(cell).and_then(|cell| cell.paragraphs.get(para))
                    .ok_or(EditDocumentError::EditFailed)?;
                expected_leaf = &mut expected_table.cells[cell].paragraphs[para];
            }
            if !actual_leaf.char_shapes.is_sorted_by_key(|shape| shape.start_pos)
                || !effective_shape_ids(actual_leaf).eq(intended)
            {
                return Err(EditDocumentError::EditFailed);
            }
            // The native operation may reflow the target paragraph. Its content and
            // style link, and all other paragraphs, must still match the original.
            expected_leaf.char_shapes.clone_from(&actual_leaf.char_shapes);
            expected_leaf.line_segs.clone_from(&actual_leaf.line_segs);
            expected_leaf.layout_only_fill_lines = actual_leaf.layout_only_fill_lines;
            expected_leaf.hwpx_axis_shift = actual_leaf.hwpx_axis_shift;
            if section_model_digest(actual) != section_model_digest(&expected)
                || other_section_state(document, section) != other_sections
                || document_resource_state(document) != resources
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw
                || document.doc_info.raw_provenance != seal
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(true)
        })
    }
}

/// Whether the address leads, through existing tables, to a cell paragraph
/// that hosts another table.
fn names_table_container(core: &::rhwp::DocumentCore, address: &NestedCellAddress) -> bool {
    let Some(mut host) = body_paragraph(core, address.anchor) else { return false };
    for step in &address.path {
        let Some(Control::Table(table)) = host.controls.get(step.control) else { return false };
        let Ok((_, cell)) = unmerged_cell(table, step.row, step.column) else { return false };
        let Some(paragraph) = cell.paragraphs.get(step.paragraph) else { return false };
        host = paragraph;
    }
    !address.path.is_empty() && host.controls.iter().any(|control| matches!(control, Control::Table(_)))
}

fn character_shape_id(resources: &DocInfo, style: u8) -> Result<u32, EditDocumentError> {
    let style = resources.styles.get(usize::from(style)).filter(|style| style.style_type == 1)
        .ok_or(EditDocumentError::InvalidRange)?;
    let id = usize::from(style.char_shape_id);
    let shape = resources.char_shapes.get(id).ok_or(EditDocumentError::UnsupportedContent)?;
    if usize::from(shape.border_fill_id) > resources.border_fills.len()
        || shape.font_ids.iter().enumerate().any(|(language, &font)| {
            resources.font_faces.get(language).and_then(|faces| faces.get(usize::from(font))).is_none()
        })
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(u32::from(style.char_shape_id))
}

#[test]
fn n012_repointed_character_definition_preserves_existing_shape_references() {
    use ::rhwp::model::style::CharShapeMods;
    use crate::{DocumentEdit, DocumentFormat, NewDocument, TextRange, new_document, open_document};

    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    let first = || CharacterStyleRange::Body(TextRange { paragraph, bytes: 0..1 });
    let shape_ids = |document: &crate::Document| {
        effective_shape_ids(&document.inner.core.document().sections[0].paragraphs[0]).collect::<Vec<_>>()
    };
    let mut seed = new_document(NewDocument::default()).unwrap();
    seed.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "AB",
    }).unwrap();

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let original = seed.encode(format).unwrap();
        let donor = open_document(&original).unwrap();
        let donor_id = donor.character_style_declarations()[0].0;
        let mut target = open_document(&original).unwrap();
        let imported = target.import_character_style(&donor, donor_id, "N012 합성 글자 스타일").unwrap();
        let resources = &target.inner.core.document().doc_info;
        let old = character_shape_id(resources, imported).unwrap();
        let next_size = resources.char_shapes[old as usize].base_size + 100;
        let initial = target.inner.core.document_mut().find_or_create_char_shape(old, &CharShapeMods {
            base_size: Some(next_size + 100), ..CharShapeMods::default()
        });
        assert_ne!(initial, old);

        // B receives the same stored shape ID directly. A receives it through
        // the imported declaration. The files carry no per-character style ID.
        target.inner.core.set_char_shape_id_native(0, 0, 0, 1, initial).unwrap();
        target.inner.core.set_char_shape_id_native(0, 0, 1, 2, old).unwrap();
        assert!(target.apply_character_style(first(), imported).unwrap());
        let applied = target.encode(format).unwrap();
        let mut target = open_document(&applied).unwrap();
        assert_eq!(shape_ids(&target), [old, old]);
        assert_eq!(character_shape_id(&target.inner.core.document().doc_info, imported), Ok(old));

        // Simulate a different definition in a detached copy. There is no
        // product API here for editing a character-style declaration.
        let model = target.inner.core.document_mut();
        let new = model.find_or_create_char_shape(old, &CharShapeMods {
            base_size: Some(next_size), ..CharShapeMods::default()
        });
        assert_ne!(new, old);
        let declaration = &mut model.doc_info.styles[usize::from(imported)];
        declaration.char_shape_id = u16::try_from(new).unwrap();
        declaration.raw_data = None;
        model.doc_info.raw_stream_dirty = true;
        let redefined = target.encode(format).unwrap();
        let mut target = open_document(&redefined).unwrap();
        assert_eq!(character_shape_id(&target.inner.core.document().doc_info, imported), Ok(new));
        assert_eq!(shape_ids(&target), [old, old]);
        assert_eq!(target.paragraph_text(paragraph).unwrap(), "AB");
        assert_eq!(character_shape_id(&donor.inner.core.document().doc_info, donor_id), Ok(old));

        let before = target.encode(format).unwrap();
        let undo = target.checkpoint().unwrap();
        assert!(target.apply_character_style(first(), imported).unwrap());
        let reopened = open_document(&target.encode(format).unwrap()).unwrap();
        assert_eq!(shape_ids(&reopened), [new, old]);
        assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "AB");
        assert_eq!(character_shape_id(&reopened.inner.core.document().doc_info, imported), Ok(new));
        target.restore_checkpoint(&undo).unwrap();
        assert_eq!(target.encode(format).unwrap(), before);
        assert_eq!(shape_ids(&target), [old, old]);
    }
}
