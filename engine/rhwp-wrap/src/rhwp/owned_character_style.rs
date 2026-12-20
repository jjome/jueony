//! N012: character styles that start with a character-shape record of their own.
//!
//! The ordinary creation and import paths reuse an equal existing record. A
//! style declared on a shared record cannot later be told apart from the other
//! users of that record (see `character_style_link`). These entry points add a
//! dedicated copy of the resolved record in the same edit, so the new style is
//! `Owned` from the start and a later definition edit reaches exactly its text.

use std::ops::Range;

use super::*;

impl EngineDocument {
    /// Creates a character style from a uniformly formatted body selection.
    /// With `link_selection`, the selection is moved to the new record in the
    /// same edit and becomes the style's first linked range.
    pub(crate) fn create_owned_body_character_style(
        &mut self, range: crate::TextRange, name: &str, link_selection: bool,
    ) -> Result<u8, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let paragraph = crate::rhwp::formattable_paragraph(&self.core, range.paragraph)?;
        let (prefix, selected) = crate::rhwp::replacement_source(&paragraph.text, &range.bytes, "")?;
        if selected.is_empty() {
            return Err(EditDocumentError::InvalidRange);
        }
        if paragraph.char_offsets.len() != paragraph.text.chars().count()
            || !paragraph.char_shapes.is_sorted_by_key(|shape| shape.start_pos)
        {
            return Err(unsupported);
        }
        let start = prefix.chars().count();
        let characters = start..start + selected.chars().count();
        let ids: Vec<u32> = crate::rhwp::body_fonts::effective_shape_ids(paragraph).collect();
        let id = *ids.get(start).ok_or(unsupported)?;
        if ids[characters.clone()].iter().any(|&other| other != id) {
            return Err(unsupported);
        }
        let info = &self.core.document().doc_info;
        let source = info.char_shapes.get(id as usize).ok_or(unsupported)?;
        if source.raw_data.as_ref().is_some_and(|raw| *raw != serialize_char_shape(source))
            || usize::from(source.border_fill_id) > info.border_fills.len()
            || source.font_ids.iter().enumerate().any(|(language, &font)| {
                info.font_faces.get(language).and_then(|faces| faces.get(usize::from(font))).is_none()
            })
        {
            return Err(unsupported);
        }
        let mut shape = source.clone();
        shape.raw_data = None;
        let link = link_selection.then(|| (range.paragraph, characters, ids));
        self.install_owned_character_style(name, shape, link)
    }

    /// Imports a character style from another document onto a new record of
    /// its own, adding any missing basic resources it references.
    pub(crate) fn import_owned_character_style(
        &mut self, source: &Self, style: u8, name: &str,
    ) -> Result<u8, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let formats = source.opened_format.zip(self.opened_format).ok_or(unsupported)?;
        let from = &source.core.document().doc_info;
        let declaration = from.styles.get(usize::from(style)).filter(|entry| entry.style_type == 1)
            .ok_or(EditDocumentError::InvalidRange)?;
        if declaration.lock_form || declaration.para_shape_id != 0
            || (declaration.next_style_id != 0 && declaration.next_style_id != style)
            || declaration.raw_data.as_ref().is_some_and(|raw| *raw != serialize_style(declaration))
            || self.core.document().doc_info.para_shapes.is_empty()
        {
            return Err(unsupported);
        }
        let mut planned = self.core.document().doc_info.clone();
        let shape = declaration.char_shape_id;
        let mut original = OriginalCounts::of(&planned);
        let prepared = self.prepare_style_source(source, style, &mut planned, &mut original)?;
        let chars = copy_character_shape(&prepared, &mut planned, shape, formats)?;
        let chars = dedicated_record(&mut planned, chars, original.char_shapes)?;
        self.install_copied_style(planned, original, name, 1, 0, chars, Some(0))
    }

    /// Imports a portable v1 character style onto a new record of its own.
    /// The record content is resolved exactly like the shared import.
    pub(crate) fn import_owned_portable_character_style(
        &mut self, requested: &crate::PortableParagraphStyleDefinition,
        saved_format: Option<crate::DocumentFormat>,
    ) -> Result<u8, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let format = self.opened_format.or(saved_format).ok_or(unsupported)?;
        self.check_style_reference_resources()?;
        let document = self.core.document();
        let info = &document.doc_info;
        if document.layout_profile().hwp3_native_layout() || info.para_shapes.is_empty() {
            return Err(unsupported);
        }
        let first = info.styles.len();
        let id = u8::try_from(first).map_err(|_| unsupported)?;
        let mut checked = std::collections::HashSet::new();
        let mut matching = info.styles.iter().map(|style| style.char_shape_id)
            .filter(|char| checked.insert(*char) && portable_character_shape(info, *char).is_ok_and(|shape| shape == requested.character));
        let existing = matching.next();
        if matching.next().is_some() {
            return Err(unsupported);
        }
        let mut planned = document.clone();
        let original_chars = planned.doc_info.char_shapes.len();
        let resolved = match existing {
            Some(id) => id,
            None => {
                let (id, new_shape) = portable_character_binding(info, &requested.character)?;
                if let Some(shape) = new_shape {
                    planned.doc_info.char_shapes.push(shape);
                }
                id
            }
        };
        let char_shape_id = dedicated_record(&mut planned.doc_info, resolved, original_chars)?;
        let mut local_names = info.styles.iter().map(|style| normalized_style_name(&style.local_name))
            .collect::<Result<std::collections::HashSet<_>, _>>()?;
        let mut english_names = info.styles.iter().map(|style| normalized_style_name(&style.english_name))
            .collect::<Result<std::collections::HashSet<_>, _>>()?;
        planned.doc_info.styles.push(Style {
            raw_data: None,
            local_name: portable_import_name(&requested.name, false, &mut local_names)?,
            english_name: portable_import_name(&requested.english_name, true, &mut english_names)?,
            style_type: 1,
            next_style_id: 0,
            lang_id: 1042,
            para_shape_id: 0,
            char_shape_id,
            lock_form: false,
        });
        planned.doc_info.raw_stream_dirty = true;
        self.install_portable_styles(planned, first, format)?;
        Ok(id)
    }

    /// Appends `shape` and a style declaring it. With `link`, moves the given
    /// characters of one body paragraph to the new record in the same edit.
    fn install_owned_character_style(
        &mut self, name: &str, shape: CharShape, link: Option<(BodyParagraph, Range<usize>, Vec<u32>)>,
    ) -> Result<u8, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        if !valid_style_name(name) {
            return Err(EditDocumentError::InvalidRange);
        }
        let document = self.core.document();
        let name_key = normalized_style_name(name)?;
        for style in &document.doc_info.styles {
            if normalized_style_name(&style.local_name)? == name_key
                || normalized_style_name(&style.english_name)? == name_key
            {
                return Err(EditDocumentError::InvalidRange);
            }
        }
        if !doc_info_can_rebuild(document) || document.doc_info.para_shapes.is_empty() {
            return Err(unsupported);
        }
        let id = u8::try_from(document.doc_info.styles.len()).map_err(|_| unsupported)?;
        let shape_id = u16::try_from(document.doc_info.char_shapes.len()).map_err(|_| unsupported)?;
        let added = Style {
            raw_data: None,
            local_name: name.to_owned(),
            english_name: String::new(),
            style_type: 1,
            next_style_id: 0,
            lang_id: 1042,
            para_shape_id: 0,
            char_shape_id: shape_id,
            lock_form: false,
        };
        let mut planned = document.doc_info.clone();
        planned.char_shapes.push(shape.clone());
        planned.styles.push(added.clone());
        planned.raw_stream_dirty = true;
        let expected = document_resource_state_with_doc_info(document, &planned);
        let raw = document.doc_info.raw_stream.as_deref().map(bytes_digest);
        let seal = document.doc_info.raw_provenance.clone();
        let edited_section = link.as_ref().map_or(usize::MAX, |(paragraph, _, _)| paragraph.section);
        let sections = other_section_state(document, edited_section);
        let expected_section = match &link {
            Some((paragraph, _, _)) => {
                let original = document.sections.get(paragraph.section).ok_or(unsupported)?;
                let model = copy_section_model(original);
                if !raw_section_can_rebuild(original, &model) {
                    return Err(unsupported);
                }
                Some(model)
            }
            None => None,
        };
        self.atomic_edit(move |core| {
            let mut expected_section = expected_section;
            {
                let resources = &mut core.document_mut().doc_info;
                resources.char_shapes.push(shape);
                resources.styles.push(added);
                resources.raw_stream_dirty = true;
            }
            if let Some((paragraph, characters, ids)) = &link {
                let new_shape = u32::from(shape_id);
                core.set_char_shape_id_native(
                    paragraph.section, paragraph.paragraph, characters.start, characters.end, new_shape,
                ).map_err(|_| failed)?;
                let document = core.document();
                let actual = document.sections[paragraph.section].paragraphs.get(paragraph.paragraph).ok_or(failed)?;
                let intended = ids.iter().enumerate()
                    .map(|(index, &id)| if characters.contains(&index) { new_shape } else { id });
                if !actual.char_shapes.is_sorted_by_key(|entry| entry.start_pos)
                    || !crate::rhwp::body_fonts::effective_shape_ids(actual).eq(intended)
                {
                    return Err(failed);
                }
                let expected = expected_section.as_mut().ok_or(failed)?;
                let leaf = expected.paragraphs.get_mut(paragraph.paragraph).ok_or(failed)?;
                // The engine may reflow the paragraph. Its text and style
                // link, and every other paragraph, must stay as they were.
                leaf.char_shapes.clone_from(&actual.char_shapes);
                leaf.line_segs.clone_from(&actual.line_segs);
                leaf.layout_only_fill_lines = actual.layout_only_fill_lines;
                leaf.hwpx_axis_shift = actual.hwpx_axis_shift;
                if section_model_digest(&document.sections[paragraph.section]) != section_model_digest(expected) {
                    return Err(failed);
                }
            }
            let document = core.document();
            if document_resource_state(document) != expected
                || other_section_state(document, edited_section) != sections
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw
                || document.doc_info.raw_provenance != seal
            {
                return Err(failed);
            }
            Ok(id)
        })
    }
}

/// Returns `id` when it was appended for this edit, or appends a copy of the
/// existing record it names so the caller's style receives its own record.
fn dedicated_record(info: &mut DocInfo, id: u16, appended_from: usize) -> Result<u16, EditDocumentError> {
    if usize::from(id) >= appended_from {
        return Ok(id);
    }
    let unsupported = EditDocumentError::UnsupportedContent;
    let mut copy = info.char_shapes.get(usize::from(id)).ok_or(unsupported)?.clone();
    if copy.raw_data.as_ref().is_some_and(|raw| *raw != serialize_char_shape(&copy)) {
        return Err(unsupported);
    }
    copy.raw_data = None;
    let new_id = u16::try_from(info.char_shapes.len()).map_err(|_| unsupported)?;
    info.char_shapes.push(copy);
    Ok(new_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CharacterStyleOwnership, DocumentEdit, NewDocument, TextRange};

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const TEXT: &str = "가나다라마";

    fn at(characters: usize) -> usize {
        TEXT.char_indices().nth(characters).map_or(TEXT.len(), |(byte, _)| byte)
    }

    /// A new document saved straight to HWP keeps template DocInfo records
    /// that the style ports refuse as opaque, so the seed goes through HWPX.
    fn seeded(format: DocumentFormat) -> crate::Document {
        let mut seed = crate::new_document(NewDocument::default()).unwrap();
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
        }).unwrap();
        let seed = crate::open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        crate::open_document(&seed.encode(format).unwrap()).unwrap()
    }

    fn shape_ids(document: &crate::Document) -> Vec<u32> {
        crate::rhwp::body_fonts::effective_shape_ids(&document.inner.core.document().sections[0].paragraphs[0])
            .collect()
    }

    #[test]
    fn n012_created_character_style_owns_its_record_and_links_the_selection() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = seeded(format);
            let plain = shape_ids(&document)[0];
            let before = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            let selection = TextRange { paragraph: BODY, bytes: at(1)..at(3) };
            let style = document.create_owned_body_character_style(selection.clone(), "N012 소유 강조", true)
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let link = document.character_style_link(style).unwrap();
            assert_eq!(link.ownership, CharacterStyleOwnership::Owned, "{format:?}");
            assert_ne!(u32::from(link.shape), plain);
            assert_eq!(shape_ids(&document), [plain, u32::from(link.shape), u32::from(link.shape), plain, plain]);

            // A second style made from the same text still gets its own record.
            let second = document.create_owned_body_character_style(selection, "N012 둘째", false).unwrap();
            let second_link = document.character_style_link(second).unwrap();
            assert_eq!(second_link.ownership, CharacterStyleOwnership::Owned);
            assert!(second_link.linked.is_empty());
            assert_ne!(second_link.shape, link.shape);

            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            let link = reopened.character_style_link(style).unwrap();
            assert_eq!(link.ownership, CharacterStyleOwnership::Owned);
            assert_eq!(link.linked.len(), 1);
            assert_eq!(link.linked[0].text, "나다");
            assert_eq!(reopened.paragraph_text(BODY), Ok(TEXT));

            assert_eq!(
                document.create_owned_body_character_style(TextRange { paragraph: BODY, bytes: 0..0 }, "빈 선택", false),
                Err(EditDocumentError::InvalidRange),
            );
            document.restore_checkpoint(&checkpoint).unwrap();
            assert!(document.encode(format).unwrap() == before);
        }
    }

    #[test]
    fn n012_imported_character_styles_own_their_records_in_both_formats() {
        for from in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut source = seeded(from);
            let source_style = source.create_body_character_style(
                TextRange { paragraph: BODY, bytes: 0..at(1) }, "원본 글자 스타일",
            ).unwrap();
            let source = crate::open_document(&source.encode(from).unwrap()).unwrap();
            let package: serde_json::Value = serde_json::from_slice(
                &source.inner.export_portable_styles(source_style, None).unwrap(),
            ).unwrap();
            let portable = crate::PortableParagraphStyleDefinition {
                name: package["styles"][0]["name"].as_str().unwrap().to_owned(),
                english_name: package["styles"][0]["englishName"].as_str().unwrap().to_owned(),
                paragraph: package["styles"][0]["para"].clone(),
                character: package["styles"][0]["char"].clone(),
            };
            for to in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let mut target = seeded(to);
                let before = target.encode(to).unwrap();
                let checkpoint = target.checkpoint().unwrap();
                let imported = target.inner.import_owned_character_style(&source.inner, source_style, "가져온 소유 스타일")
                    .unwrap_or_else(|error| panic!("{from:?} -> {to:?}: {error:?}"));
                let link = target.character_style_link(imported).unwrap();
                assert_eq!(link.ownership, CharacterStyleOwnership::Owned, "{from:?} -> {to:?}");
                assert!(link.linked.is_empty());
                let reopened = crate::open_document(&target.encode(to).unwrap()).unwrap();
                assert_eq!(reopened.character_style_link(imported).unwrap().ownership, CharacterStyleOwnership::Owned);
                target.restore_checkpoint(&checkpoint).unwrap();
                assert!(target.encode(to).unwrap() == before);

                let portable_id = target.inner.import_owned_portable_character_style(&portable, None)
                    .unwrap_or_else(|error| panic!("portable {from:?} -> {to:?}: {error:?}"));
                let link = target.character_style_link(portable_id).unwrap();
                assert_eq!(link.ownership, CharacterStyleOwnership::Owned);
                let reopened = crate::open_document(&target.encode(to).unwrap()).unwrap();
                assert_eq!(reopened.character_style_link(portable_id).unwrap().shape, link.shape);
            }
        }
    }
}
