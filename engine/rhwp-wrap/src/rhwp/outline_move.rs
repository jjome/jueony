//! N011: importing an outline paragraph style together with its section
//! outline definition.
//!
//! An outline paragraph shape draws its number from the section's outline
//! definition, not from the paragraph shape. The strict import therefore
//! requires the source and target outline definitions to be equal. This entry
//! point moves the source definition along instead: it appends the source
//! definition and points the target's single section at it. That would
//! renumber every outline paragraph already in the target, so it is refused
//! while any paragraph in any story uses an outline paragraph shape.

use super::*;

impl EngineDocument {
    /// Imports a paragraph style whose shape is an outline level, moving the
    /// source section outline definition into the target when they differ.
    pub(crate) fn import_outline_paragraph_style_with_definition(
        &mut self, source: &Self, style: u8, name: &str,
    ) -> Result<u8, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        if source.core.document().sections.len() != 1 || self.core.document().sections.len() != 1 {
            return Err(unsupported);
        }
        self.import_outline_paragraph_style_into_section(source, 0, style, name, 0)
    }

    /// Like `import_outline_paragraph_style_with_definition` for documents with
    /// several sections: the outline definition of `source_section` moves into
    /// `target_section`, whose paragraphs must not use an outline shape. Other
    /// sections keep their own outline definitions and are not changed.
    pub(crate) fn import_outline_paragraph_style_into_section(
        &mut self, source: &Self, source_section: usize, style: u8, name: &str, target_section: usize,
    ) -> Result<u8, EditDocumentError> {
        if source_section >= source.core.document().sections.len()
            || target_section >= self.core.document().sections.len()
        {
            return Err(EditDocumentError::InvalidRange);
        }
        match self.import_paragraph_style_with_resources(source, style, name) {
            Err(EditDocumentError::UnsupportedContent) => {}
            outcome => return outcome,
        }
        let unsupported = EditDocumentError::UnsupportedContent;
        let formats = source.opened_format.zip(self.opened_format).ok_or(unsupported)?;
        let cross_format = formats.0 != formats.1;
        let from = &source.core.document().doc_info;
        let (para, chars) = style_shapes(from, style)?;
        let declaration = &from.styles[usize::from(style)];
        let source_shape = &from.para_shapes[usize::from(para)];
        if declaration.lock_form
            || declaration.raw_data.as_ref().is_some_and(|raw| *raw != serialize_style(declaration))
            || source_shape.head_type != HeadType::Outline || source_shape.para_level > 6
            || !raw_shape_can_rebuild(source_shape)
        {
            return Err(unsupported);
        }
        let (source_outline_id, source_outline) = section_outline_at(&source.core, source_section)?;
        certify_section_outline(&source.core, source_outline_id)?;
        let next = declaration.next_style_id;
        let next = if next == style { None } else { Some(self.resolve_imported_next_style(source, next)?) };
        if !valid_style_name(name) {
            return Err(EditDocumentError::InvalidRange);
        }
        let document = self.core.document();
        let name_key = normalized_style_name(name)?;
        for existing in &document.doc_info.styles {
            if normalized_style_name(&existing.local_name)? == name_key
                || normalized_style_name(&existing.english_name)? == name_key
            {
                return Err(EditDocumentError::InvalidRange);
            }
        }
        let target = &document.sections[target_section];
        if outline_shapes_in_use(document, target)? {
            return Err(unsupported);
        }

        let mut planned = document.doc_info.clone();
        let mut original = OriginalCounts::of(&planned);
        let prepared = self.prepare_style_source(source, style, &mut planned, &mut original)?;
        let mut outline = source_outline.clone();
        outline.raw_data = None;
        outline.raw_para_heads = None;
        outline.raw_para_heads_namespaces = None;
        let outline_id = u16::try_from(planned.numberings.len() + 1).map_err(|_| unsupported)?;
        if planned.numberings.len() >= 200
            || document.sections.iter().any(|section| section.section_def.outline_numbering_id == outline_id)
            || planned.para_shapes.iter().any(|shape| {
                matches!(shape.head_type, HeadType::Number | HeadType::Outline) && shape.numbering_id == outline_id
            })
        {
            return Err(unsupported);
        }
        planned.numberings.push(outline);

        let mut shape = source_shape.clone();
        shape.raw_data = None;
        shape.border_fill_id = copy_border(&prepared, &mut planned, shape.border_fill_id, cross_format)?;
        shape.tab_def_id = copy_tab(&prepared, &mut planned, shape.tab_def_id)?;
        if shape.numbering_id != 0 {
            shape.numbering_id = outline_id;
        }
        if cross_format {
            let default_latin_break = shape.attr1 & (3 << 5) == 0;
            match formats.1 {
                DocumentFormat::Hwpx => {
                    if default_latin_break && shape.break_latin_word.is_none() {
                        shape.break_latin_word = Some("KEEP_WORD".to_owned());
                    }
                }
                DocumentFormat::Hwp => {
                    if shape.hwpx_text_direction.is_some()
                        || shape.break_latin_word.as_deref().is_some_and(|value| value != "KEEP_WORD" || !default_latin_break)
                    {
                        return Err(unsupported);
                    }
                    shape.break_latin_word = None;
                    shape.hwpx_plain_para_margin = false;
                    shape.hwpx_plain_para_margin_physical = false;
                }
            }
        }
        let para = match planned.para_shapes.iter().position(|candidate| *candidate == shape) {
            Some(index) => u16::try_from(index).map_err(|_| unsupported)?,
            None => {
                planned.para_shapes.push(shape);
                u16::try_from(planned.para_shapes.len() - 1).map_err(|_| unsupported)?
            }
        };
        let chars = copy_character_shape(&prepared, &mut planned, chars, formats)?;
        let id = u8::try_from(document.doc_info.styles.len()).map_err(|_| unsupported)?;
        let added = Style {
            raw_data: None,
            local_name: name.to_owned(),
            english_name: String::new(),
            style_type: 0,
            next_style_id: next.unwrap_or(id),
            lang_id: 1042,
            para_shape_id: para,
            char_shape_id: chars,
            lock_form: false,
        };
        self.install_outline_style(planned, original, added, outline_id, target_section, formats.1)
    }

    fn install_outline_style(
        &mut self, mut planned: DocInfo, mut original: OriginalCounts, added: Style, outline_id: u16,
        target_section: usize, format: DocumentFormat,
    ) -> Result<u8, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let document = self.core.document();
        if !doc_info_can_rebuild(document) || document.layout_profile().hwp3_native_layout() {
            return Err(unsupported);
        }
        let assets = std::mem::take(&mut original.assets);
        let first_asset = document.bin_data_content.len();
        let section = document.sections.get(target_section).ok_or(unsupported)?;
        let other_sections = other_section_state(document, target_section);
        let mut expected_section = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected_section) {
            return Err(unsupported);
        }
        repoint_section_outline(&mut expected_section, outline_id)?;
        let id = u8::try_from(document.doc_info.styles.len()).map_err(|_| unsupported)?;
        planned.styles.push(added.clone());
        planned.raw_stream_dirty = true;
        let expected = if assets.is_empty() {
            document_resource_state_with_doc_info(document, &planned)
        } else {
            let mut with_assets = document.clone();
            with_assets.bin_data_content.extend(assets.iter().cloned());
            document_resource_state_with_doc_info(&with_assets, &planned)
        };
        let raw = document.doc_info.raw_stream.as_deref().map(bytes_digest);
        let seal = document.doc_info.raw_provenance.clone();
        let added_digest = record_digest(&added);
        let outline_fingerprint = numbering_fingerprint(&planned.numberings[usize::from(outline_id - 1)]);
        let expected_section_digest = section_model_digest(&expected_section);
        self.atomic_edit(move |core| {
            {
                let model = core.document_mut();
                let resources = &mut model.doc_info;
                resources.border_fills.extend_from_slice(&planned.border_fills[original.border_fills..]);
                resources.tab_defs.extend_from_slice(&planned.tab_defs[original.tab_defs..]);
                resources.numberings.extend_from_slice(&planned.numberings[original.numberings..]);
                resources.para_shapes.extend_from_slice(&planned.para_shapes[original.para_shapes..]);
                resources.char_shapes.extend_from_slice(&planned.char_shapes[original.char_shapes..]);
                for (faces, (appended, from)) in resources.font_faces.iter_mut()
                    .zip(planned.font_faces.iter().zip(&original.font_faces))
                {
                    faces.extend_from_slice(&appended[*from..]);
                }
                resources.styles.push(added);
                resources.bin_data_list.extend_from_slice(&planned.bin_data_list[original.bin_data..]);
                resources.raw_stream_dirty = true;
                model.bin_data_content.extend(assets.iter().cloned());
                let section = &mut model.sections[target_section];
                repoint_section_outline(section, outline_id)?;
                section.raw_stream = None;
            }
            let document = core.document();
            if document_resource_state(document) != expected
                || section_model_digest(&document.sections[target_section]) != expected_section_digest
                || other_section_state(document, target_section) != other_sections
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw
                || document.doc_info.raw_provenance != seal
            {
                return Err(failed);
            }
            let saved = match format {
                DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
                DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
            }.map_err(|_| unsupported)?;
            if !saved.content_loss().is_empty() {
                return Err(unsupported);
            }
            let reopened = Self::open(&saved.into_bytes()).map_err(|_| unsupported)?;
            verify_copied_resources(&planned, &reopened.core.document().doc_info, &original, id, &[added_digest])?;
            if !super::image_assets::assets_saved(reopened.core.document(), first_asset, &assets) {
                return Err(failed);
            }
            let (saved_id, saved_outline) = section_outline_at(&reopened.core, target_section)?;
            if saved_id != outline_id || numbering_fingerprint(saved_outline) != outline_fingerprint {
                return Err(failed);
            }
            Ok(id)
        })
    }
}

/// Points the section and its section-definition control at `outline_id`.
fn repoint_section_outline(section: &mut Section, outline_id: u16) -> Result<(), EditDocumentError> {
    section.section_def.outline_numbering_id = outline_id;
    let mut owners = 0;
    for paragraph in &mut section.paragraphs {
        for control in &mut paragraph.controls {
            if let Control::SectionDef(definition) = control {
                definition.outline_numbering_id = outline_id;
                owners += 1;
            }
        }
    }
    if owners > 1 {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(())
}

/// The outline definition one section points at, with the same limits as
/// `section_outline_definition` applies to a single-section document.
fn section_outline_at(core: &DocumentCore, section: usize) -> Result<(u16, &Numbering), EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let document = core.document();
    let section = document.sections.get(section).ok_or(EditDocumentError::InvalidRange)?;
    let id = section.section_def.outline_numbering_id;
    let index = usize::from(id.checked_sub(1).ok_or(unsupported)?);
    let definition = document.doc_info.numberings.get(index).ok_or(unsupported)?;
    if definition.heads.iter().any(|head| head.char_shape_id != u32::MAX
        || head.attr & !0x1ff != 0 || head.attr & 3 == 3 || head.number_format > 14)
        || definition.level_formats.iter().any(|format| format.is_empty()
            || format.chars().count() > 500 || format.chars().any(char::is_control))
    {
        return Err(unsupported);
    }
    Ok((id, definition))
}

/// Whether any paragraph of `section`, in any story, uses an outline paragraph shape.
fn outline_shapes_in_use(
    document: &::rhwp::model::document::Document, section: &Section,
) -> Result<bool, EditDocumentError> {
    fn collect(value: &serde_json::Value, found: &mut std::collections::HashSet<u64>) {
        match value {
            serde_json::Value::Object(fields) => {
                if let Some(id) = fields.get("para_shape_id").and_then(serde_json::Value::as_u64) {
                    found.insert(id);
                }
                fields.values().for_each(|value| collect(value, found));
            }
            serde_json::Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
            _ => {}
        }
    }
    let mut used = std::collections::HashSet::new();
    let value = serde_json::to_value((&section.section_def, &section.paragraphs))
        .map_err(|_| EditDocumentError::UnsupportedContent)?;
    collect(&value, &mut used);
    Ok(used.into_iter().any(|id| {
        usize::try_from(id).ok().and_then(|id| document.doc_info.para_shapes.get(id))
            .is_some_and(|shape| shape.head_type == HeadType::Outline)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NewDocument;

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    #[test]
    fn n011_outline_style_moves_its_section_outline_definition_when_the_target_has_no_outline_text() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let blank = crate::new_document(NewDocument::default()).unwrap();
            let mut source = crate::open_document(&blank.encode(format).unwrap()).unwrap();
            let (outline_id, _) = section_outline_definition(&source.inner.core).unwrap();
            let definition = &mut source.inner.core.document_mut().doc_info.numberings[usize::from(outline_id - 1)];
            definition.level_formats[0] = "제^1편".into();
            definition.raw_data = None;
            definition.raw_para_heads = None;
            definition.raw_para_heads_namespaces = None;
            source.inner.core.document_mut().doc_info.raw_stream_dirty = true;
            let source = crate::open_document(&source.encode(format).unwrap()).unwrap();
            let style = source.paragraph_style_declarations().into_iter()
                .find(|(_, name)| name == "개요 1").unwrap().0;

            let mut target = crate::open_document(&blank.encode(format).unwrap()).unwrap();
            let before = target.encode(format).unwrap();
            assert_eq!(target.import_paragraph_style(&source, style, "거절"), Err(EditDocumentError::UnsupportedContent));
            let checkpoint = target.checkpoint().unwrap();
            let imported = target.inner.import_outline_paragraph_style_with_definition(&source.inner, style, "가져온 편 개요")
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let mut reopened = crate::open_document(&target.encode(format).unwrap()).unwrap();
            let (_, moved) = section_outline_definition(&reopened.inner.core).unwrap();
            assert_eq!(moved.level_formats[0], "제^1편", "{format:?}");
            assert!(reopened.set_body_paragraph_style(BODY, imported).unwrap().changed);
            let applied = crate::open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(applied.body_paragraph_style(BODY), Ok(imported));
            target.restore_checkpoint(&checkpoint).unwrap();
            assert!(target.encode(format).unwrap() == before);

            // An outline paragraph already in the target would be renumbered.
            let outline_style = target.paragraph_style_declarations().into_iter()
                .find(|(_, name)| name == "개요 2").unwrap().0;
            target.set_body_paragraph_style(BODY, outline_style).unwrap();
            let used = target.encode(format).unwrap();
            let mut target = crate::open_document(&used).unwrap();
            let before = target.encode(format).unwrap();
            assert_eq!(
                target.inner.import_outline_paragraph_style_with_definition(&source.inner, style, "거절"),
                Err(EditDocumentError::UnsupportedContent),
            );
            assert!(target.encode(format).unwrap() == before);
        }
    }

    #[test]
    fn n011_outline_definition_moves_into_a_chosen_section_of_a_multi_section_target() {
        use crate::{DocumentEdit, TextPosition, TextRange};
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let fresh = crate::new_document(NewDocument::default()).unwrap();
            let blank = crate::open_document(&fresh.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
            let mut source = crate::open_document(&blank.encode(format).unwrap()).unwrap();
            let (outline_id, _) = section_outline_definition(&source.inner.core).unwrap();
            let definition = &mut source.inner.core.document_mut().doc_info.numberings[usize::from(outline_id - 1)];
            definition.level_formats[0] = "제^1부".into();
            definition.raw_data = None;
            definition.raw_para_heads = None;
            definition.raw_para_heads_namespaces = None;
            source.inner.core.document_mut().doc_info.raw_stream_dirty = true;
            let source = crate::open_document(&source.encode(format).unwrap()).unwrap();
            let style = source.paragraph_style_declarations().into_iter()
                .find(|(_, name)| name == "개요 1").unwrap().0;

            // Two sections. The first already numbers a heading with its outline.
            let mut seed = crate::new_document(NewDocument::default()).unwrap();
            seed.apply(DocumentEdit::ReplaceText {
                range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: "앞 구역뒤 구역",
            }).unwrap();
            seed.insert_section_break(TextPosition { paragraph: BODY, byte: "앞 구역".len() }).unwrap();
            let heading = seed.paragraph_style_declarations().into_iter()
                .find(|(_, name)| name == "개요 2").unwrap().0;
            seed.set_body_paragraph_style(BODY, heading).unwrap();
            let seed = crate::open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
            let mut target = crate::open_document(&seed.encode(format).unwrap()).unwrap();
            let before = target.encode(format).unwrap();
            assert_eq!(
                target.inner.import_outline_paragraph_style_with_definition(&source.inner, style, "거절"),
                Err(EditDocumentError::UnsupportedContent),
            );
            assert_eq!(
                target.inner.import_outline_paragraph_style_into_section(&source.inner, 0, style, "거절", 0),
                Err(EditDocumentError::UnsupportedContent), "{format:?}",
            );
            assert!(target.encode(format).unwrap() == before);
            let first = section_outline_at(&target.inner.core, 0).unwrap().0;
            let imported = target.inner.import_outline_paragraph_style_into_section(&source.inner, 0, style, "가져온 부 개요", 1)
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let reopened = crate::open_document(&target.encode(format).unwrap()).unwrap();
            assert_eq!(section_outline_at(&reopened.inner.core, 0).unwrap().0, first);
            assert_eq!(section_outline_at(&reopened.inner.core, 1).unwrap().1.level_formats[0], "제^1부");
            assert!(reopened.paragraph_style_declarations().contains(&(imported, "가져온 부 개요".into())));
            assert_eq!(reopened.paragraph_text(BODY), Ok("앞 구역"));
        }
    }
}
