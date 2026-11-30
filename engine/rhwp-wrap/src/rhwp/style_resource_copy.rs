//! N011: copies one stored style together with the referenced resources that
//! the target document does not have yet.
//!
//! The strict import in the parent module only reuses target resources and
//! refuses when one is missing or ambiguous. The entry points here try that
//! strict import first. Only when it reports unsupported content do they add
//! the missing basic records: a solid line border, a tab definition, a basic
//! numbering or bullet definition, the paragraph shape and the character
//! shape. Fonts are never added. Every appended record is saved and reopened
//! in the target format before the edit is kept.

use super::*;
use crate::DocumentFormat;

type Formats = (DocumentFormat, DocumentFormat);

// N012: created and imported character styles that start with their own record.
#[path = "owned_character_style.rs"]
mod owned_character_style;

/// Record counts of the target before any resource was appended.
struct OriginalCounts {
    border_fills: usize,
    tab_defs: usize,
    numberings: usize,
    bullets: usize,
    para_shapes: usize,
    char_shapes: usize,
}

impl OriginalCounts {
    fn of(info: &DocInfo) -> Self {
        Self {
            border_fills: info.border_fills.len(),
            tab_defs: info.tab_defs.len(),
            numberings: info.numberings.len(),
            bullets: info.bullets.len(),
            para_shapes: info.para_shapes.len(),
            char_shapes: info.char_shapes.len(),
        }
    }
}

impl EngineDocument {
    /// Imports a paragraph style like `import_paragraph_style`, and appends the
    /// basic resources it references when the target has no equal record.
    pub(crate) fn import_paragraph_style_with_resources(
        &mut self, source: &Self, style: u8, name: &str,
    ) -> Result<u8, EditDocumentError> {
        match self.import_paragraph_style(source, style, name) {
            Err(EditDocumentError::UnsupportedContent) => {}
            outcome => return outcome,
        }
        let unsupported = EditDocumentError::UnsupportedContent;
        let formats = source.opened_format.zip(self.opened_format).ok_or(unsupported)?;
        let from = &source.core.document().doc_info;
        let (para, chars) = style_shapes(from, style)?;
        let declaration = &from.styles[usize::from(style)];
        if declaration.lock_form
            || declaration.raw_data.as_ref().is_some_and(|raw| *raw != serialize_style(declaration))
        {
            return Err(unsupported);
        }
        let next = declaration.next_style_id;
        let next = if next == style { None } else { Some(self.resolve_imported_next_style(source, next)?) };
        let mut planned = self.core.document().doc_info.clone();
        let original = OriginalCounts::of(&planned);
        let para = self.plan_copied_paragraph_shape(source, &mut planned, para, formats)?;
        let chars = copy_character_shape(from, &mut planned, chars, formats)?;
        self.install_copied_style(planned, original, name, 0, para, chars, next)
    }

    /// Imports a character style like `import_character_style`, and appends
    /// its character shape or basic line border when the target has none.
    pub(crate) fn import_character_style_with_resources(
        &mut self, source: &Self, style: u8, name: &str,
    ) -> Result<u8, EditDocumentError> {
        match self.import_character_style(source, style, name) {
            Err(EditDocumentError::UnsupportedContent) => {}
            outcome => return outcome,
        }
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
        let original = OriginalCounts::of(&planned);
        let chars = copy_character_shape(from, &mut planned, declaration.char_shape_id, formats)?;
        self.install_copied_style(planned, original, name, 1, 0, chars, Some(0))
    }

    fn plan_copied_paragraph_shape(
        &self, source: &Self, planned: &mut DocInfo, para: u16, formats: Formats,
    ) -> Result<u16, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let cross_format = formats.0 != formats.1;
        let from = &source.core.document().doc_info;
        let mut para = from.para_shapes.get(usize::from(para)).ok_or(unsupported)?.clone();
        if !raw_shape_can_rebuild(&para) {
            return Err(unsupported);
        }
        para.raw_data = None;
        match para.head_type {
            HeadType::None if para.numbering_id == 0 => {}
            HeadType::Number if para.para_level <= 6 => {
                para.numbering_id = self.plan_copied_numbering(source, planned, para.numbering_id, formats)?;
            }
            HeadType::Bullet if para.para_level == 0 => {
                para.numbering_id = self.plan_copied_bullet(source, planned, para.numbering_id, formats)?;
            }
            // A section outline belongs to the target section definition and
            // stays with the strict import.
            _ => return Err(unsupported),
        }
        const CONNECT_BORDER: u32 = 1 << 28;
        let border = copy_border(from, planned, para.border_fill_id, cross_format)?;
        if border != para.border_fill_id && para.attr1 & CONNECT_BORDER != 0 {
            return Err(unsupported);
        }
        para.border_fill_id = border;
        para.tab_def_id = copy_tab(from, planned, para.tab_def_id)?;
        if cross_format {
            let default_latin_break = para.attr1 & (3 << 5) == 0;
            match formats.1 {
                DocumentFormat::Hwpx => {
                    // The HWP writer and HWPX serializer agree on this native default.
                    if default_latin_break && para.break_latin_word.is_none() {
                        para.break_latin_word = Some("KEEP_WORD".to_owned());
                    }
                }
                DocumentFormat::Hwp => {
                    if para.hwpx_text_direction.is_some()
                        || para.break_latin_word.as_deref().is_some_and(|value| {
                            value != "KEEP_WORD" || !default_latin_break
                        })
                    {
                        return Err(unsupported);
                    }
                    para.break_latin_word = None;
                    para.hwpx_plain_para_margin = false;
                    para.hwpx_plain_para_margin_physical = false;
                }
            }
        }
        let existing = existing_shape(&planned.para_shapes, &para, |shape| {
            if raw_shape_can_rebuild(shape) {
                shape.raw_data = None;
            }
            if cross_format && shape.attr1 & (3 << 5) == 0 && shape.break_latin_word.is_none() {
                shape.break_latin_word = Some("KEEP_WORD".to_owned());
            }
        });
        match existing {
            Ok(id) => Ok(id),
            Err(_) => {
                let id = u16::try_from(planned.para_shapes.len()).map_err(|_| unsupported)?;
                planned.para_shapes.push(para);
                Ok(id)
            }
        }
    }

    /// Numbered paragraphs that share a definition share its counter, so the
    /// copied style always receives an independent definition.
    fn plan_copied_numbering(
        &self, source: &Self, planned: &mut DocInfo, id: u16, formats: Formats,
    ) -> Result<u16, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        if !source.cloneable_basic_numberings()?.contains(&id) {
            return Err(unsupported);
        }
        let from = &source.core.document().doc_info;
        let mut definition = from.numberings[usize::from(id - 1)].clone();
        definition.raw_data = None;
        definition.raw_para_heads = None;
        definition.raw_para_heads_namespaces = None;
        for head in &mut definition.heads {
            if head.char_shape_id != u32::MAX {
                let shape = u16::try_from(head.char_shape_id).map_err(|_| unsupported)?;
                head.char_shape_id = u32::from(copy_character_shape(from, planned, shape, formats)?);
            }
        }
        let new_id = u16::try_from(planned.numberings.len() + 1).map_err(|_| unsupported)?;
        // A dangling stored reference must not start resolving to the new definition.
        if planned.numberings.len() >= 200
            || self.core.document().sections.iter().any(|section| section.section_def.outline_numbering_id == new_id)
            || planned.para_shapes.iter().any(|shape| {
                matches!(shape.head_type, HeadType::Number | HeadType::Outline) && shape.numbering_id == new_id
            })
        {
            return Err(unsupported);
        }
        planned.numberings.push(definition);
        Ok(new_id)
    }

    fn plan_copied_bullet(
        &self, source: &Self, planned: &mut DocInfo, id: u16, formats: Formats,
    ) -> Result<u16, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        source.validate_basic_bullet(id).map_err(|_| unsupported)?;
        let from = &source.core.document().doc_info;
        let mut bullet = from.bullets[usize::from(id - 1)].clone();
        bullet.raw_data = None;
        bullet.raw_para_head = None;
        bullet.raw_para_head_namespaces = None;
        if bullet.char_shape_id != u32::MAX {
            let shape = u16::try_from(bullet.char_shape_id).map_err(|_| unsupported)?;
            bullet.char_shape_id = u32::from(copy_character_shape(from, planned, shape, formats)?);
        }
        // Bullets keep no counter. An equal basic definition is interchangeable.
        let wanted = bullet_fingerprint(&bullet);
        if let Some(index) = planned.bullets.iter().position(|candidate| {
            candidate.image_bullet == 0 && candidate.image_data == [0; 4]
                && candidate.check_bullet_char == '\0' && bullet_fingerprint(candidate) == wanted
        }) {
            return u16::try_from(index + 1).map_err(|_| unsupported);
        }
        let new_id = u16::try_from(planned.bullets.len() + 1).map_err(|_| unsupported)?;
        if planned.bullets.len() >= 200
            || (formats.1 == DocumentFormat::Hwp && planned.bullet_count as usize != planned.bullets.len())
            || planned.para_shapes.iter().any(|shape| {
                shape.head_type == HeadType::Bullet && shape.numbering_id == new_id
            })
        {
            return Err(unsupported);
        }
        planned.bullets.push(bullet);
        planned.bullet_count = planned.bullets.len() as u32;
        Ok(new_id)
    }

    #[allow(clippy::too_many_arguments)]
    fn install_copied_style(
        &mut self, mut planned: DocInfo, original: OriginalCounts, name: &str, style_type: u8,
        para_shape_id: u16, char_shape_id: u16, next: Option<u8>,
    ) -> Result<u8, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        if !valid_style_name(name) {
            return Err(EditDocumentError::InvalidRange);
        }
        let format = self.opened_format.ok_or(unsupported)?;
        let document = self.core.document();
        let name_key = normalized_style_name(name)?;
        for style in &document.doc_info.styles {
            if normalized_style_name(&style.local_name)? == name_key
                || normalized_style_name(&style.english_name)? == name_key
            {
                return Err(EditDocumentError::InvalidRange);
            }
        }
        if !doc_info_can_rebuild(document) || document.layout_profile().hwp3_native_layout() {
            return Err(unsupported);
        }
        let id = u8::try_from(document.doc_info.styles.len()).map_err(|_| unsupported)?;
        let added = Style {
            raw_data: None,
            local_name: name.to_owned(),
            english_name: String::new(),
            style_type,
            next_style_id: next.unwrap_or(id),
            lang_id: 1042,
            para_shape_id,
            char_shape_id,
            lock_form: false,
        };
        planned.styles.push(added.clone());
        planned.raw_stream_dirty = true;
        let expected = document_resource_state_with_doc_info(document, &planned);
        let sections = other_section_state(document, usize::MAX);
        let section_models: Vec<_> = document.sections.iter().map(section_model_digest).collect();
        let raw = document.doc_info.raw_stream.as_deref().map(bytes_digest);
        let seal = document.doc_info.raw_provenance.clone();
        let added_digest = record_digest(&added);
        self.atomic_edit(move |core| {
            {
                // Unused definitions do not change layout. Applying the style
                // later goes through the normal style command.
                let resources = &mut core.document_mut().doc_info;
                resources.border_fills.extend_from_slice(&planned.border_fills[original.border_fills..]);
                resources.tab_defs.extend_from_slice(&planned.tab_defs[original.tab_defs..]);
                resources.numberings.extend_from_slice(&planned.numberings[original.numberings..]);
                resources.bullets.extend_from_slice(&planned.bullets[original.bullets..]);
                resources.bullet_count = planned.bullet_count;
                resources.para_shapes.extend_from_slice(&planned.para_shapes[original.para_shapes..]);
                resources.char_shapes.extend_from_slice(&planned.char_shapes[original.char_shapes..]);
                resources.styles.push(added);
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
            let saved = match format {
                DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
                DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
            }.map_err(|_| unsupported)?;
            if !saved.content_loss().is_empty() {
                return Err(unsupported);
            }
            let reopened = Self::open(&saved.into_bytes()).map_err(|_| unsupported)?;
            let result = reopened.core.document();
            verify_copied_resources(&planned, &result.doc_info, &original, id, added_digest)?;
            if !result.sections.iter().map(section_model_digest).eq(section_models) {
                return Err(failed);
            }
            Ok(id)
        })
    }
}

/// Finds the source border in the target or appends a basic line border.
/// Two equal candidates stay ambiguous and are refused.
fn copy_border(from: &DocInfo, to: &mut DocInfo, id: u16, cross_format: bool) -> Result<u16, EditDocumentError> {
    if matching_border(from, to, id, cross_format) {
        return Ok(id);
    }
    let unsupported = EditDocumentError::UnsupportedContent;
    let border = id.checked_sub(1).and_then(|index| from.border_fills.get(usize::from(index)))
        .ok_or(unsupported)?;
    if !basic_line_border(border, cross_format) {
        return Err(unsupported);
    }
    let wanted = border_fingerprint(border, true);
    let located: Vec<usize> = to.border_fills.iter().enumerate()
        .filter(|(_, candidate)| {
            candidate.fill.image.is_none() && candidate.fill.fill_type != FillType::Image
                && border_fingerprint(candidate, true) == wanted
        })
        .map(|(index, _)| index).take(2).collect();
    match located.as_slice() {
        [index] => u16::try_from(index + 1).map_err(|_| unsupported),
        [] => {
            let mut added = border.clone();
            added.raw_data = None;
            if transparent_unpatterned_fill(&added.fill) {
                added.fill = Fill::default();
            }
            to.border_fills.push(added);
            u16::try_from(to.border_fills.len()).map_err(|_| unsupported)
        }
        _ => Err(unsupported),
    }
}

fn tab_fingerprint(tab: &TabDef) -> [u8; 32] {
    let mut tab = tab.clone();
    if tab.raw_data.as_ref().is_some_and(|raw| *raw == serialize_tab_def(&tab)) {
        tab.raw_data = None;
    }
    record_digest(&tab)
}

fn copy_tab(from: &DocInfo, to: &mut DocInfo, id: u16) -> Result<u16, EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let source = from.tab_defs.get(usize::from(id)).ok_or(unsupported)?;
    let wanted = tab_fingerprint(source);
    if let Some(index) = to.tab_defs.iter().position(|candidate| tab_fingerprint(candidate) == wanted) {
        return u16::try_from(index).map_err(|_| unsupported);
    }
    if source.attr & !3 != 0 || source.tabs.len() > 32
        || source.tabs.iter().any(|stop| {
            !(1..=283465).contains(&stop.position) || stop.tab_type > 3 || stop.fill_type > 3
        })
        || source.tabs.windows(2).any(|pair| pair[0].position >= pair[1].position)
        || source.raw_data.as_deref().is_some_and(|raw| raw != serialize_tab_def(source))
    {
        return Err(unsupported);
    }
    let mut added = source.clone();
    added.raw_data = None;
    let id = u16::try_from(to.tab_defs.len()).map_err(|_| unsupported)?;
    to.tab_defs.push(added);
    Ok(id)
}

/// Resolves a source character shape in the target, appending it when no
/// equal record exists. Every referenced font must already be declared.
fn copy_character_shape(
    from: &DocInfo, to: &mut DocInfo, shape: u16, formats: Formats,
) -> Result<u16, EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let cross_format = formats.0 != formats.1;
    let mut chars = from.char_shapes.get(usize::from(shape)).ok_or(unsupported)?.clone();
    if chars.raw_data.as_ref().is_some_and(|raw| *raw != serialize_char_shape(&chars)) {
        return Err(unsupported);
    }
    chars.raw_data = None;
    chars.border_fill_id = copy_border(from, to, chars.border_fill_id, cross_format)?;
    for (slot, id) in chars.font_ids.iter_mut().enumerate() {
        let font = from.font_faces.get(slot).and_then(|fonts| fonts.get(usize::from(*id)))
            .ok_or(unsupported)?;
        if font.is_embedded || font.resolved_bin_data_id.is_some() || !font.bin_item_id_ref.is_empty()
            || font.subst_font.as_ref().is_some_and(|substitute| {
                substitute.is_embedded || substitute.resolved_bin_data_id.is_some()
                    || !substitute.bin_item_id_ref.is_empty()
            })
        {
            return Err(unsupported);
        }
        let fonts = to.font_faces.get(slot).ok_or(unsupported)?;
        *id = existing_shape(fonts, font, |font| {
            if cross_format { normalize_cross_format_font(font); }
        })?;
    }
    let existing = existing_shape(&to.char_shapes, &chars, |shape| {
        if shape.raw_data.as_ref().is_some_and(|raw| *raw == serialize_char_shape(shape)) {
            shape.raw_data = None;
        }
    });
    match existing {
        Ok(id) => Ok(id),
        Err(_) => {
            let id = u16::try_from(to.char_shapes.len()).map_err(|_| unsupported)?;
            to.char_shapes.push(chars);
            Ok(id)
        }
    }
}

fn numbering_fingerprint(definition: &Numbering) -> [u8; 32] {
    let heads: Vec<_> = definition.heads.iter().map(|head| (head.number_format, head.char_shape_id)).collect();
    record_digest(&(&definition.level_formats, definition.start_number, &definition.level_start_numbers, heads))
}

fn bullet_fingerprint(bullet: &Bullet) -> [u8; 32] {
    record_digest(&(
        bullet.bullet_char, bullet.char_shape_id, bullet.image_bullet, bullet.image_data, bullet.check_bullet_char,
    ))
}

/// Compares every appended record with the copy that was saved and reopened.
fn verify_copied_resources(
    planned: &DocInfo, saved: &DocInfo, original: &OriginalCounts, id: u8, added_digest: [u8; 32],
) -> Result<(), EditDocumentError> {
    let failed = EditDocumentError::EditFailed;
    let mut style = saved.styles.get(usize::from(id)).ok_or(failed)?.clone();
    style.raw_data = None;
    if record_digest(&style) != added_digest
        || saved.border_fills.len() != planned.border_fills.len()
        || saved.tab_defs.len() != planned.tab_defs.len()
        || saved.numberings.len() != planned.numberings.len()
        || saved.bullets.len() != planned.bullets.len()
        || saved.para_shapes.len() != planned.para_shapes.len()
        || saved.char_shapes.len() != planned.char_shapes.len()
    {
        return Err(failed);
    }
    let borders = planned.border_fills[original.border_fills..].iter()
        .zip(&saved.border_fills[original.border_fills..])
        .all(|(expected, actual)| border_fingerprint(expected, true) == border_fingerprint(actual, true));
    let tabs = planned.tab_defs[original.tab_defs..].iter()
        .zip(&saved.tab_defs[original.tab_defs..])
        .all(|(expected, actual)| tab_fingerprint(expected) == tab_fingerprint(actual));
    let numberings = planned.numberings[original.numberings..].iter()
        .zip(&saved.numberings[original.numberings..])
        .all(|(expected, actual)| numbering_fingerprint(expected) == numbering_fingerprint(actual));
    let bullets = planned.bullets[original.bullets..].iter()
        .zip(&saved.bullets[original.bullets..])
        .all(|(expected, actual)| bullet_fingerprint(expected) == bullet_fingerprint(actual));
    let paragraphs = planned.para_shapes[original.para_shapes..].iter()
        .zip(&saved.para_shapes[original.para_shapes..])
        .all(|(expected, actual)| same_target_shape(actual, expected));
    let characters = planned.char_shapes[original.char_shapes..].iter()
        .zip(&saved.char_shapes[original.char_shapes..])
        .all(|(expected, actual)| expected == actual);
    if borders && tabs && numberings && bullets && paragraphs && characters {
        Ok(())
    } else {
        Err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NewDocument;

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    const WANTED: u32 = 0x0012_3456;
    const OTHER: u32 = 0x0065_4321;

    fn append_line_borders(info: &mut DocInfo, colors: &[u32], selected: usize) -> u16 {
        let first = info.border_fills.len();
        for &color in colors {
            let line = BorderLine { line_type: BorderLineType::Solid, width: 8, color };
            info.border_fills.push(BorderFill { borders: [line; 4], ..BorderFill::default() });
        }
        u16::try_from(first + selected + 1).unwrap()
    }

    /// A document with one character style and one paragraph style whose
    /// shapes both reference the selected solid line border.
    fn bordered_styles(format: DocumentFormat, colors: &[u32], selected: usize) -> (Vec<u8>, u8, u8) {
        let mut seed = crate::new_document(NewDocument::default()).unwrap();
        seed.inner.core.insert_text_native(0, 0, 0, "유🙂지").unwrap();
        let character = seed.create_body_character_style(crate::TextRange {
            paragraph: BODY, bytes: 0.."유".len(),
        }, "합성 글자 모양").unwrap();
        let paragraph = seed.create_paragraph_style(0, "합성 문단 모양").unwrap();
        let info = &mut seed.inner.core.document_mut().doc_info;
        let border = append_line_borders(info, colors, selected);
        let mut chars = info.char_shapes[usize::from(info.styles[usize::from(character)].char_shape_id)].clone();
        chars.raw_data = None;
        chars.border_fill_id = border;
        let char_id = u16::try_from(info.char_shapes.len()).unwrap();
        info.char_shapes.push(chars);
        let mut para = info.para_shapes[usize::from(info.styles[usize::from(paragraph)].para_shape_id)].clone();
        para.raw_data = None;
        para.border_fill_id = border;
        para.attr1 &= !(1 << 28);
        let para_id = u16::try_from(info.para_shapes.len()).unwrap();
        info.para_shapes.push(para);
        for id in [character, paragraph] {
            info.styles[usize::from(id)].char_shape_id = char_id;
            info.styles[usize::from(id)].raw_data = None;
        }
        info.styles[usize::from(paragraph)].para_shape_id = para_id;
        info.raw_stream_dirty = true;
        (seed.encode(format).unwrap(), character, paragraph)
    }

    fn line_color(info: &DocInfo, border: u16) -> u32 {
        info.border_fills[usize::from(border) - 1].borders[0].color
    }

    #[test]
    fn n011_cross_format_styles_reuse_a_uniquely_matching_line_border() {
        for (from, to) in [
            (DocumentFormat::Hwp, DocumentFormat::Hwpx), (DocumentFormat::Hwpx, DocumentFormat::Hwp),
        ] {
            let (source_bytes, character, paragraph) = bordered_styles(from, &[WANTED], 0);
            let source = crate::open_document(&source_bytes).unwrap();
            let source_before = source.encode(from).unwrap();

            // No candidate and two equal candidates keep the target untouched.
            for colors in [&[OTHER, OTHER][..], &[OTHER, WANTED, WANTED][..]] {
                let (bytes, _, _) = bordered_styles(to, colors, 1);
                let mut target = crate::open_document(&bytes).unwrap();
                let before = target.encode(to).unwrap();
                assert_eq!(target.import_character_style(&source, character, "글자"), Err(EditDocumentError::UnsupportedContent), "{from:?} -> {to:?}");
                assert_eq!(target.import_paragraph_style(&source, paragraph, "문단"), Err(EditDocumentError::UnsupportedContent), "{from:?} -> {to:?}");
                assert!(target.encode(to).unwrap() == before);
            }

            let (bytes, existing_character, existing_paragraph) = bordered_styles(to, &[OTHER, WANTED], 1);
            let mut target = crate::open_document(&bytes).unwrap();
            let before = target.encode(to).unwrap();
            let checkpoint = target.checkpoint().unwrap();
            let info = &target.inner.core.document().doc_info;
            let expected_chars = info.styles[usize::from(existing_character)].char_shape_id;
            let expected_para = info.styles[usize::from(existing_paragraph)].para_shape_id;
            let target_border = info.char_shapes[usize::from(expected_chars)].border_fill_id;
            let source_info = &source.inner.core.document().doc_info;
            let source_chars = source_info.styles[usize::from(character)].char_shape_id;
            assert_ne!(target_border, source_info.char_shapes[usize::from(source_chars)].border_fill_id);
            let counts = (info.char_shapes.len(), info.para_shapes.len(), info.border_fills.len(), info.tab_defs.len());

            let c = target.import_character_style(&source, character, "교차 글자").unwrap_or_else(|error| panic!("{from:?} -> {to:?}: {error:?}"));
            let p = target.import_paragraph_style(&source, paragraph, "교차 문단").unwrap_or_else(|error| panic!("{from:?} -> {to:?}: {error:?}"));
            let range = crate::TextRange { paragraph: BODY, bytes: "유".len().."유🙂".len() };
            assert_eq!(target.apply_character_style(crate::CharacterStyleRange::Body(range), c), Ok(true));
            let reopened = crate::open_document(&target.encode(to).unwrap()).unwrap();
            let doc = reopened.inner.core.document();
            let info = &doc.doc_info;
            assert_eq!((info.char_shapes.len(), info.para_shapes.len(), info.border_fills.len(), info.tab_defs.len()), counts);
            assert_eq!(info.styles[usize::from(c)].char_shape_id, expected_chars);
            assert_eq!(style_shapes(info, p), Ok((expected_para, expected_chars)));
            assert_eq!(line_color(info, info.char_shapes[usize::from(expected_chars)].border_fill_id), WANTED);
            assert_eq!(line_color(info, info.para_shapes[usize::from(expected_para)].border_fill_id), WANTED);
            let body = &doc.sections[0].paragraphs[0];
            assert_eq!(body.text, "유🙂지");
            let ids: Vec<_> = super::super::super::body_fonts::effective_shape_ids(body).collect();
            assert_eq!(ids[1], u32::from(expected_chars));
            assert_eq!(ids[0], ids[2]);
            target.restore_checkpoint(&checkpoint).unwrap();
            assert!(target.encode(to).unwrap() == before);
            assert!(source.encode(from).unwrap() == source_before);
        }
    }

    #[test]
    fn n011_resource_copy_appends_a_missing_line_border_and_shapes_in_four_transfers() {
        for from in FORMATS {
            let (source_bytes, character, paragraph) = bordered_styles(from, &[WANTED], 0);
            let source = crate::open_document(&source_bytes).unwrap();
            let source_before = source.encode(from).unwrap();
            for to in FORMATS {
                let mut blank = crate::new_document(NewDocument::default()).unwrap();
                blank.inner.core.insert_text_native(0, 0, 0, "대상 본문 📝").unwrap();
                let mut target = crate::open_document(&blank.encode(to).unwrap()).unwrap();
                let before = target.encode(to).unwrap();
                let section = section_model_digest(&target.inner.core.document().sections[0]);
                let borders = target.inner.core.document().doc_info.border_fills.len();
                // The strict import still refuses a missing border.
                assert_eq!(target.import_character_style(&source, character, "거절"), Err(EditDocumentError::UnsupportedContent));
                assert_eq!(target.import_paragraph_style(&source, paragraph, "거절"), Err(EditDocumentError::UnsupportedContent));
                assert!(target.encode(to).unwrap() == before);

                let checkpoint = target.checkpoint().unwrap();
                let c = target.import_character_style_with_resources(&source, character, "복사한 글자")
                    .unwrap_or_else(|error| panic!("{from:?} -> {to:?} character: {error:?}"));
                let p = target.import_paragraph_style_with_resources(&source, paragraph, "복사한 문단")
                    .unwrap_or_else(|error| panic!("{from:?} -> {to:?} paragraph: {error:?}"));
                assert_eq!(section_model_digest(&target.inner.core.document().sections[0]), section);
                assert_eq!(
                    target.import_paragraph_style_with_resources(&source, paragraph, "복사한 문단"),
                    Err(EditDocumentError::InvalidRange),
                );
                let saved = target.encode(to).unwrap();
                let reopened = crate::open_document(&saved).unwrap();
                let info = &reopened.inner.core.document().doc_info;
                // One border serves both shapes.
                assert_eq!(info.border_fills.len(), borders + 1);
                let chars = info.styles[usize::from(c)].char_shape_id;
                let (para, para_chars) = style_shapes(info, p).unwrap();
                assert_eq!(para_chars, chars);
                assert_eq!(line_color(info, info.char_shapes[usize::from(chars)].border_fill_id), WANTED);
                assert_eq!(line_color(info, info.para_shapes[usize::from(para)].border_fill_id), WANTED);
                assert_eq!(reopened.paragraph_text(BODY), Ok("대상 본문 📝"));
                assert_eq!(reopened.next_paragraph_style(p), Ok(Some(p)));
                assert_eq!(reopened.body_paragraph_style(BODY), Ok(0));
                assert!(reopened.character_style_declarations().contains(&(c, "복사한 글자".into())));
                target.restore_checkpoint(&checkpoint).unwrap();
                assert!(target.encode(to).unwrap() == before, "{from:?} -> {to:?}");
            }
            assert!(source.encode(from).unwrap() == source_before);
        }
    }

    #[test]
    fn n011_resource_copy_appends_missing_tabs_and_refuses_ambiguous_borders() {
        for format in FORMATS {
            let mut seed = crate::new_document(NewDocument::default()).unwrap();
            seed.inner.core.insert_text_native(0, 0, 0, "탭\t원본").unwrap();
            let style = seed.create_paragraph_style(0, "합성 탭 스타일").unwrap();
            let info = &mut seed.inner.core.document_mut().doc_info;
            let tab_id = u16::try_from(info.tab_defs.len()).unwrap();
            info.tab_defs.push(TabDef {
                raw_data: None, attr: 0,
                tabs: vec![
                    TabItem { position: 4200, tab_type: 0, fill_type: 0 },
                    TabItem { position: 9000, tab_type: 1, fill_type: 3 },
                ],
                auto_tab_left: false, auto_tab_right: false,
            });
            let mut para = info.para_shapes[usize::from(info.styles[usize::from(style)].para_shape_id)].clone();
            para.raw_data = None;
            para.tab_def_id = tab_id;
            let para_id = u16::try_from(info.para_shapes.len()).unwrap();
            info.para_shapes.push(para);
            info.styles[usize::from(style)].para_shape_id = para_id;
            info.styles[usize::from(style)].raw_data = None;
            info.raw_stream_dirty = true;
            let source = crate::open_document(&seed.encode(format).unwrap()).unwrap();

            let blank = crate::new_document(NewDocument::default()).unwrap();
            let mut target = crate::open_document(&blank.encode(format).unwrap()).unwrap();
            let before = target.encode(format).unwrap();
            let tabs = target.inner.core.document().doc_info.tab_defs.len();
            assert_eq!(target.import_paragraph_style(&source, style, "거절"), Err(EditDocumentError::UnsupportedContent));
            let checkpoint = target.checkpoint().unwrap();
            let imported = target.import_paragraph_style_with_resources(&source, style, "복사한 탭")
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let mut reopened = crate::open_document(&target.encode(format).unwrap()).unwrap();
            let info = &reopened.inner.core.document().doc_info;
            assert_eq!(info.tab_defs.len(), tabs + 1);
            let (para, _) = style_shapes(info, imported).unwrap();
            let stored = &info.tab_defs[usize::from(info.para_shapes[usize::from(para)].tab_def_id)];
            let stops: Vec<_> = stored.tabs.iter().map(|stop| (stop.position, stop.tab_type, stop.fill_type)).collect();
            assert_eq!(stops, [(4200, 0, 0), (9000, 1, 3)]);
            assert!(reopened.set_body_paragraph_style(BODY, imported).unwrap().changed);
            let applied = crate::open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(applied.body_paragraph_tabs(BODY).unwrap().stops.len(), 2);
            target.restore_checkpoint(&checkpoint).unwrap();
            assert!(target.encode(format).unwrap() == before);

            // Two equal target borders cannot be told apart, also for the copy.
            let (source_bytes, character, paragraph) = bordered_styles(format, &[WANTED], 0);
            let source = crate::open_document(&source_bytes).unwrap();
            let (bytes, _, _) = bordered_styles(format, &[OTHER, WANTED, WANTED], 0);
            let mut target = crate::open_document(&bytes).unwrap();
            let before = target.encode(format).unwrap();
            assert_eq!(
                target.import_character_style_with_resources(&source, character, "모호"),
                Err(EditDocumentError::UnsupportedContent),
            );
            assert_eq!(
                target.import_paragraph_style_with_resources(&source, paragraph, "모호"),
                Err(EditDocumentError::UnsupportedContent),
            );
            assert!(target.encode(format).unwrap() == before);
        }
    }

    #[test]
    fn n011_resource_copy_gives_a_numbered_style_an_independent_basic_definition() {
        for format in FORMATS {
            let mut seed = crate::new_document(NewDocument::default()).unwrap();
            seed.inner.core.insert_text_native(0, 0, 0, "번호 원본").unwrap();
            let mut source = crate::open_document(&seed.encode(format).unwrap()).unwrap();
            let numbering = source.inner.create_basic_numbering(BODY, crate::BasicNumbering {
                pattern: crate::BasicNumberingPattern::Parenthesized, level: 0, start: 7,
            }).unwrap();
            let numbered = source.inner.core.document().sections[0].paragraphs[0].para_shape_id;
            let base = source.inner.body_paragraph_style(BODY).unwrap();
            let chars = style_shapes(&source.inner.core.document().doc_info, base).unwrap().1;
            let style = source.inner.add_style_definition("합성 번호 스타일", 0, numbered, chars, None, None).unwrap();
            let source = crate::open_document(&source.encode(format).unwrap()).unwrap();
            let from = &source.inner.core.document().doc_info;
            assert_eq!(from.para_shapes[usize::from(style_shapes(from, style).unwrap().0)].numbering_id, numbering);

            let mut blank = crate::new_document(NewDocument::default()).unwrap();
            blank.inner.core.insert_text_native(0, 0, 0, "번호 대상").unwrap();
            let mut target = crate::open_document(&blank.encode(format).unwrap()).unwrap();
            let before = target.encode(format).unwrap();
            let definitions = target.inner.core.document().doc_info.numberings.len();
            assert_eq!(target.import_paragraph_style(&source, style, "거절"), Err(EditDocumentError::UnsupportedContent));
            let checkpoint = target.checkpoint().unwrap();
            let imported = target.import_paragraph_style_with_resources(&source, style, "복사한 번호")
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let reopened = crate::open_document(&target.encode(format).unwrap()).unwrap();
            let info = &reopened.inner.core.document().doc_info;
            assert_eq!(info.numberings.len(), definitions + 1);
            let shape = &info.para_shapes[usize::from(style_shapes(info, imported).unwrap().0)];
            assert!(shape.head_type == HeadType::Number);
            assert_eq!(usize::from(shape.numbering_id), definitions + 1);
            let definition = &info.numberings[definitions];
            assert_eq!(definition.level_formats, basic_numbering_formats(crate::BasicNumberingPattern::Parenthesized));
            assert_eq!(definition.level_start_numbers[0], 7);
            assert_eq!(reopened.paragraph_text(BODY), Ok("번호 대상"));
            target.restore_checkpoint(&checkpoint).unwrap();
            assert!(target.encode(format).unwrap() == before);
        }
    }
}
