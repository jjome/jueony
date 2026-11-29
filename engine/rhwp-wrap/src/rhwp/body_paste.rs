use super::*;

impl EngineDocument {
    pub(crate) fn text_cut_bold_runs(
        &self, range: crate::ClipboardTextRange,
    ) -> Result<Vec<Range<usize>>, EditDocumentError> {
        use ::rhwp::serializer::doc_info::serialize_char_shape;
        use crate::ClipboardTextRange;

        let unsupported = EditDocumentError::UnsupportedContent;
        let (paragraph, bytes) = match range {
            ClipboardTextRange::Body(range) => (
                structurally_editable_paragraph(&self.core, range.paragraph)?, range.bytes,
            ),
            ClipboardTextRange::Cell(range) => {
                let target = resolve_cell_paragraph(&self.core, range.paragraph)?;
                if target.cell.cell_protect() || target.cell.field_name.is_some()
                    || target.cell.text_direction != 0 || has_unmapped_annotations(target.paragraph)
                {
                    return Err(unsupported);
                }
                (target.paragraph, range.bytes)
            }
            ClipboardTextRange::Nested(range) => {
                if range.address.path.len() < 2 {
                    return Err(unsupported);
                }
                (super::nested_cell::resolve_leaf_model(&self.core, &range.address)?.0, range.bytes)
            }
        };
        let (before, selected) = replacement_source(&paragraph.text, &bytes, "")?;
        if selected.is_empty() || selected.len() > 256 * 1024 {
            return Err(unsupported);
        }
        let signature = |shape: &CharShape| {
            let mut plain = shape.clone();
            plain.raw_data = None;
            plain.bold = false;
            plain.attr &= !2;
            serialize_char_shape(&plain)
        };
        let regular = character_shape(&self.core, 0).ok_or(unsupported)?;
        if regular.italic || shape_underline(regular) != BodyUnderline::Off {
            return Err(unsupported);
        }
        let regular = signature(regular);
        let shapes = super::preservation::character_shapes(paragraph).ok_or(unsupported)?;
        let mut checked = std::collections::HashMap::new();
        let mut bold_runs: Vec<Range<usize>> = Vec::new();
        for ((byte, character), id) in selected.char_indices().zip(shapes.into_iter().skip(before.chars().count())) {
            let bold = match checked.get(&id) {
                Some(&bold) => bold,
                None => {
                    let shape = character_shape(&self.core, id).ok_or(unsupported)?;
                    if shape.raw_data.as_deref().is_some_and(|raw| raw != serialize_char_shape(shape))
                        || signature(shape) != regular
                    {
                        return Err(unsupported);
                    }
                    checked.insert(id, shape.bold);
                    shape.bold
                }
            };
            if bold {
                let end = byte + character.len_utf8();
                if let Some(previous) = bold_runs.last_mut().filter(|previous| previous.end == byte) {
                    previous.end = end;
                } else {
                    bold_runs.push(byte..end);
                }
            }
        }
        Ok(bold_runs)
    }

    pub(crate) fn matching_body_weight_copy_format(
        &self, source: BodyParagraph, target: BodyParagraph,
    ) -> Result<bool, EditDocumentError> {
        let source = structurally_editable_paragraph(&self.core, source)?;
        let target = structurally_editable_paragraph(&self.core, target)?;
        let info = &self.core.document().doc_info;
        let base = info.char_shapes.first().ok_or(EditDocumentError::UnsupportedContent)?;
        let fonts_resolve = base.font_ids.iter().enumerate().all(|(language, id)| {
            info.font_faces.get(language).and_then(|faces| faces.get(usize::from(*id))).is_some()
        });
        Ok(fonts_resolve && source.para_shape_id == target.para_shape_id && source.style_id == target.style_id
            && info.para_shapes.get(usize::from(source.para_shape_id)).is_some()
            && info.styles.get(usize::from(source.style_id)).is_some())
    }

    pub(crate) fn matching_cross_document_body_weight_copy_format(
        &self, source: &Self, origin: BodyParagraph, target: BodyParagraph,
    ) -> Result<bool, EditDocumentError> {
        use ::rhwp::model::style::HeadType;
        use super::preservation::{body_weight_resource_state, doc_info_can_rebuild};

        let source_paragraph = structurally_editable_paragraph(&source.core, origin)?;
        let target_paragraph = structurally_editable_paragraph(&self.core, target)?;
        if self.opened_format.is_none() || self.opened_format != source.opened_format
            || source_paragraph.para_shape_id != target_paragraph.para_shape_id
            || source_paragraph.style_id != target_paragraph.style_id
        {
            return Ok(false);
        }
        let origin_model = source.core.document();
        let target_model = self.core.document();
        let shared_shapes = origin_model.doc_info.char_shapes.len().min(target_model.doc_info.char_shapes.len());
        let definitions = |document: &::rhwp::model::document::Document, address: BodyParagraph| {
            let info = &document.doc_info;
            let shape = info.para_shapes.get(usize::from(target_paragraph.para_shape_id))?;
            let style = info.styles.get(usize::from(target_paragraph.style_id))?;
            let base = info.char_shapes.first()?;
            if !doc_info_can_rebuild(document)
                || document.sections.len() != 1 || address.section != 0
                || document.provenance.hwp3_lineage
                || document.sections[0].section_def.text_direction != 0
                || !document.sections[0].paragraphs.iter().all(|paragraph| {
                    supports_plain_body_edit(paragraph)
                        && !paragraph.controls.iter().any(|control| {
                            matches!(control, Control::ColumnDef(columns) if columns.column_count != 1)
                        })
                })
                || shape.head_type != HeadType::None || style.style_type != 0
                || !info.bin_data_list.is_empty() || !document.bin_data_content.is_empty()
                || info.styles.iter().any(|style| usize::from(style.char_shape_id) >= shared_shapes)
                || !base.font_ids.iter().enumerate().all(|(language, id)| {
                    info.font_faces.get(language).and_then(|faces| faces.get(usize::from(*id))).is_some()
                })
            {
                return None;
            }
            // Bold edits may append shapes. Existing definition tables and every
            // shared shape must still match, including resolved font records.
            let mut info = info.clone();
            info.char_shapes.truncate(shared_shapes);
            Some(body_weight_resource_state(document, &info))
        };
        Ok(definitions(origin_model, origin).zip(definitions(target_model, target))
            .is_some_and(|(source, target)| source == target))
    }

    pub(crate) fn paste_inline_body(
        &mut self, range: TextRange, runs: &[(&str, bool)],
    ) -> Result<AppliedEdit, EditDocumentError> {
        let target = range.paragraph;
        let paragraph = structurally_editable_paragraph(&self.core, target)?;
        if runs.is_empty() || runs.len() > 128 || runs.iter().any(|(text, _)| text.is_empty())
            || runs.iter().map(|(text, _)| text.len()).try_fold(0_usize, usize::checked_add)
                .is_none_or(|bytes| bytes > 256 * 1024)
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let replacement: String = runs.iter().map(|(text, _)| *text).collect();
        let (before, selected) = replacement_source(&paragraph.text, &range.bytes, &replacement)?;
        let start = before.chars().count();
        let end = start + selected.chars().count();
        let mut spans = Vec::with_capacity(runs.len());
        let mut next = start;
        for &(text, bold) in runs {
            let limit = next + text.chars().count();
            spans.push((next..limit, bold));
            next = limit;
        }
        let mut receipt = AppliedEdit {
            changed: false,
            affected_from: target,
            insertion_end: Some(TextPosition { paragraph: target, byte: range.bytes.start + replacement.len() }),
        };
        let text_changed = selected != replacement;
        if !text_changed && inline_weights_match(&self.core, paragraph, &spans)? {
            return Ok(receipt);
        }
        let mut expected = paragraph.text.clone();
        expected.replace_range(range.bytes, &replacement);
        let paste = InlinePaste {
            target, range: start..end, replacement, text_changed, spans, expected,
            prefix: super::body_fonts::effective_shape_ids(paragraph).take(start).collect(),
            suffix: super::body_fonts::effective_shape_ids(paragraph).skip(end).collect(),
        };
        self.apply_inline_paste(paste)?;
        receipt.changed = true;
        Ok(receipt)
    }

    fn apply_inline_paste(&mut self, paste: InlinePaste) -> Result<(), EditDocumentError> {
        let InlinePaste { target, range, replacement, text_changed, spans, expected, prefix, suffix } = paste;
        let start = range.start;
        let end = spans.last().ok_or(EditDocumentError::InvalidRange)?.0.end;
        self.atomic_edit(|core| {
            if text_changed {
                replace_body_scalars(core, target, range, &replacement)?;
            }
            for (scalars, bold) in &spans {
                let current = body_paragraph(core, target).ok_or(EditDocumentError::EditFailed)?;
                if !character_shapes_match(core, current, scalars.clone(), &|shape| Ok(shape.bold == *bold))? {
                    let properties = if *bold { r#"{"bold":true}"# } else { r#"{"bold":false}"# };
                    core.apply_char_format_native(target.section, target.paragraph, scalars.start, scalars.end, properties)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                }
            }
            let actual = body_paragraph(core, target).ok_or(EditDocumentError::EditFailed)?;
            if actual.text != expected || !inline_weights_match(core, actual, &spans)?
                || !super::body_fonts::effective_shape_ids(actual).take(start).eq(prefix)
                || !super::body_fonts::effective_shape_ids(actual).skip(end).eq(suffix)
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        })
    }

    pub(crate) fn review_final_two_line_paste(
        &self, caret: TextPosition, lines: [&str; 2],
    ) -> Result<crate::FinalTwoLinePasteEvidence, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let model = self.core.document();
        let target = caret.paragraph;
        let paragraph = structurally_editable_paragraph(&self.core, target)?;
        if model.sections.len() != 1
            || model.sections[0].section_def.text_direction != 0
            || model.sections[0].paragraphs.len().checked_sub(1) != Some(target.paragraph)
            || paragraph.text.is_empty() || caret.byte != paragraph.text.len()
            || lines.iter().any(|line| line.is_empty() || line.chars().any(char::is_control))
        {
            return Err(unsupported);
        }
        let (style_names, direction, source_shapes) = self.final_paste_paragraph_evidence(target)?;
        let resolved_format = self.final_paste_resolved_format(target, &source_shapes).ok_or(unsupported)?;
        let insertion_shape = *source_shapes.last().ok_or(unsupported)?;
        let insertion_shape_bytes = self.final_paste_shape_bytes(insertion_shape).ok_or(unsupported)?;
        Ok(crate::FinalTwoLinePasteEvidence {
            target, source: paragraph.text.clone(), lines: lines.map(str::to_owned),
            style_names, direction, source_shapes, insertion_shape_bytes, resolved_format,
        })
    }

    pub(crate) fn verify_final_two_line_paste(
        &self, evidence: &crate::FinalTwoLinePasteEvidence,
    ) -> Result<(), EditDocumentError> {
        let mismatch = EditDocumentError::EditFailed;
        let sections = &self.core.document().sections;
        let first = evidence.target;
        let second = BodyParagraph { paragraph: first.paragraph + 1, ..first };
        if sections.len() != 1 || sections[0].section_def.text_direction != 0
            || sections[0].paragraphs.len() != second.paragraph + 1
        {
            return Err(mismatch);
        }
        let insertion_shape = *evidence.source_shapes.last().ok_or(mismatch)?;
        if self.final_paste_shape_bytes(insertion_shape).as_ref() != Some(&evidence.insertion_shape_bytes) {
            return Err(mismatch);
        }
        if self.final_paste_resolved_format(first, &evidence.source_shapes) != Some(evidence.resolved_format)
            || self.final_paste_resolved_format(first, &[]) != self.final_paste_resolved_format(second, &[])
        {
            return Err(mismatch);
        }
        let first_text = format!("{}{}", evidence.source, evidence.lines[0]);
        for (target, expected, prefix) in [
            (first, first_text.as_str(), evidence.source_shapes.as_slice()),
            (second, evidence.lines[1].as_str(), &[]),
        ] {
            require_body_text(&self.core, target, expected)?;
            let (names, direction, shapes) = self.final_paste_paragraph_evidence(target).map_err(|_| mismatch)?;
            if names != evidence.style_names || direction != evidence.direction
                || !shapes.starts_with(prefix)
                || shapes[prefix.len()..].iter().any(|shape| *shape != insertion_shape)
            {
                return Err(mismatch);
            }
        }
        Ok(())
    }

    fn final_paste_resolved_format(&self, target: BodyParagraph, shapes: &[u32]) -> Option<[u8; 32]> {
        self.resolved_paragraph_format(body_paragraph(&self.core, target)?, shapes)
    }

    pub(super) fn resolved_paragraph_format(&self, paragraph: &Paragraph, shapes: &[u32]) -> Option<[u8; 32]> {
        use ::rhwp::model::style::{FillType, HeadType};
        use sha2::{Digest, Sha256};
        use std::collections::HashMap;

        let info = &self.core.document().doc_info;
        let mut para = info.para_shapes.get(usize::from(paragraph.para_shape_id))?.clone();
        if para.head_type != HeadType::None || para.numbering_id != 0 {
            return None;
        }
        let border = |id: u16| {
            if id == 0 {
                return Some(None);
            }
            let mut definition = info.border_fills.get(usize::from(id - 1))?.clone();
            if definition.fill.image.is_some() || definition.fill.fill_type == FillType::Image {
                return None;
            }
            definition.raw_data = None;
            Some(Some(definition))
        };
        let para_border = border(para.border_fill_id)?;
        let mut tabs = info.tab_defs.get(usize::from(para.tab_def_id))?.clone();
        tabs.raw_data = None;
        para.raw_data = None;
        para.tab_def_id = 0;
        para.border_fill_id = 0;

        let mut digest = Sha256::new();
        digest.update(b"jueony/final-two-line/resolved-format/1\0");
        digest.update(Sha256::digest(serde_json::to_vec(&(para, tabs, para_border)).ok()?));
        let mut resolved = HashMap::new();
        for id in shapes {
            let shape_digest = if let Some(value) = resolved.get(id) {
                *value
            } else {
                let mut shape = character_shape(&self.core, *id)?.clone();
                let mut fonts = Vec::with_capacity(7);
                for (language, font_id) in shape.font_ids.iter().enumerate() {
                    let mut font = info.font_faces.get(language)?.get(usize::from(*font_id))?.clone();
                    if font.is_embedded || !font.bin_item_id_ref.is_empty() || font.resolved_bin_data_id.is_some()
                        || font.subst_font.as_ref().is_some_and(|font| {
                            font.is_embedded || !font.bin_item_id_ref.is_empty() || font.resolved_bin_data_id.is_some()
                        })
                    {
                        return None;
                    }
                    font.raw_data = None;
                    fonts.push(font);
                }
                let char_border = border(shape.border_fill_id)?;
                shape.raw_data = None;
                shape.font_ids = [0; 7];
                shape.border_fill_id = 0;
                let value = Sha256::digest(serde_json::to_vec(&(shape, fonts, char_border)).ok()?);
                resolved.insert(*id, value);
                value
            };
            digest.update(shape_digest);
        }
        Some(digest.finalize().into())
    }

    fn final_paste_shape_bytes(&self, id: u32) -> Option<Vec<u8>> {
        character_shape(&self.core, id).map(::rhwp::serializer::doc_info::serialize_char_shape)
    }

    fn final_paste_paragraph_evidence(
        &self, target: BodyParagraph,
    ) -> Result<((String, String), u8, Vec<u32>), EditDocumentError> {
        use ::rhwp::model::style::ParagraphTextDirection::{Ltr, Rtl};
        let unsupported = EditDocumentError::UnsupportedContent;
        let paragraph = structurally_editable_paragraph(&self.core, target)?;
        let section_start = target.paragraph == 0 && paragraph.raw_break_type & !0x03 == 0
            && matches!(paragraph.column_type, ColumnBreakType::None | ColumnBreakType::Section | ColumnBreakType::MultiColumn);
        if (!section_start && (paragraph.column_type != ColumnBreakType::None || paragraph.raw_break_type != 0))
            || paragraph.numbering_restart.is_some()
        {
            return Err(unsupported);
        }
        let info = &self.core.document().doc_info;
        let style = info.styles.get(usize::from(paragraph.style_id)).ok_or(unsupported)?;
        let shape = info.para_shapes.get(usize::from(paragraph.para_shape_id)).ok_or(unsupported)?;
        let direction = match (&shape.hwpx_text_direction, shape.attr2 & 0x0c) {
            (None, 0) => 0,
            (Some(Ltr), 0x08) => 1,
            (Some(Rtl), 0x04) => 2,
            _ => return Err(unsupported),
        };
        let shapes = super::preservation::character_shapes(paragraph).ok_or(unsupported)?;
        if shapes.iter().any(|&id| character_shape(&self.core, id).is_none()) {
            return Err(unsupported);
        }
        Ok(((style.local_name.clone(), style.english_name.clone()), direction, shapes))
    }

    pub(crate) fn body_span_cut_text(&self, start: TextPosition, end: TextPosition) -> Result<String, EditDocumentError> {
        use ::rhwp::model::style::HeadType;

        let unsupported = EditDocumentError::UnsupportedContent;
        let selected = self.body_span_plain_text(start, end)?;
        if selected.len() > 256 * 1024 {
            return Err(unsupported);
        }
        let first = start.paragraph;
        let last = end.paragraph;
        let original = structurally_editable_paragraph(&self.core, first)?;
        self.checked_body_join_scalars(first, last, original)?;
        // Unicode transfers paragraph breaks but cannot carry named paragraph
        // styles or direct paragraph formatting lost by joining the range.
        let info = &self.core.document().doc_info;
        let default = info.styles.first().ok_or(unsupported)?;
        let regular = character_shape(&self.core, 0).ok_or(unsupported)?;
        if original.style_id != 0 || original.para_shape_id != default.para_shape_id || default.char_shape_id != 0
            || info.para_shapes.get(usize::from(default.para_shape_id)).is_none_or(|shape| shape.head_type != HeadType::None)
            || regular.bold || regular.italic || shape_underline(regular) != BodyUnderline::Off
        {
            return Err(unsupported);
        }
        for index in first.paragraph..=last.paragraph {
            let address = BodyParagraph { paragraph: index, ..first };
            let paragraph = structurally_editable_paragraph(&self.core, address)?;
            let begin = if address == first { start.byte } else { 0 };
            let finish = if address == last { end.byte } else { paragraph.text.len() };
            if paragraph.text.is_empty() && paragraph.char_shapes.iter().any(|shape| shape.char_shape_id != 0) {
                return Err(unsupported);
            }
            if begin < finish && !self.text_cut_bold_runs(crate::ClipboardTextRange::Body(TextRange {
                paragraph: address, bytes: begin..finish,
            }))?.is_empty() {
                return Err(unsupported);
            }
        }
        Ok(selected)
    }

    fn checked_body_join_scalars(
        &self, first: BodyParagraph, last: BodyParagraph, original: &Paragraph,
    ) -> Result<usize, EditDocumentError> {
        if first == last {
            return Ok(0);
        }
        let mut scalars = original.text.chars().count();
        for index in first.paragraph + 1..=last.paragraph {
            let paragraph = structurally_editable_paragraph(&self.core, BodyParagraph { paragraph: index, ..first })?;
            if !paragraph.controls.is_empty()
                || paragraph.column_type != ColumnBreakType::None
                || paragraph.raw_break_type != 0
                || paragraph.numbering_restart.is_some()
                || paragraph.style_id != original.style_id
                || paragraph.para_shape_id != original.para_shape_id
            {
                return Err(EditDocumentError::UnsupportedContent);
            }
            if index < last.paragraph {
                scalars += paragraph.text.chars().count();
            }
        }
        Ok(scalars)
    }

    pub(crate) fn paste_body(
        &mut self, start: TextPosition, end: TextPosition, inserted: &[&str],
    ) -> Result<AppliedEdit, EditDocumentError> {
        let first = start.paragraph;
        let last = end.paragraph;
        if first.section != last.section || (first.paragraph, start.byte) > (last.paragraph, end.byte)
            || inserted.is_empty() || (start == end && inserted == [""])
        {
            return Err(EditDocumentError::InvalidRange);
        }
        if first == last && inserted.len() == 1 {
            return self.replace_text(TextRange { paragraph: first, bytes: start.byte..end.byte }, inserted[0]);
        }
        if inserted.iter().any(|text| text.chars().any(char::is_control)) {
            return Err(EditDocumentError::UnsupportedContent);
        }

        let original = structurally_editable_paragraph(&self.core, first)?;
        let prefix = original.text.get(..start.byte).ok_or(EditDocumentError::InvalidRange)?;
        let final_paragraph = structurally_editable_paragraph(&self.core, last)?;
        let suffix = final_paragraph.text.get(end.byte..).ok_or(EditDocumentError::InvalidRange)?;
        let joins = last.paragraph - first.paragraph;
        let selection_end = self.checked_body_join_scalars(first, last, original)?
            + final_paragraph.text[..end.byte].chars().count();
        let selection_start = prefix.chars().count();
        let splits = inserted.len() - 1;
        let caret = TextPosition {
            paragraph: BodyParagraph { paragraph: first.paragraph + splits, ..first },
            byte: if splits == 0 { start.byte + inserted[0].len() } else { inserted[splits].len() },
        };
        let mut expected: Vec<_> = inserted.iter().map(|text| text.to_string()).collect();
        expected[0].insert_str(0, prefix);
        expected[splits].push_str(suffix);
        self.apply_body_paste(first, joins, selection_start..selection_end, &inserted.concat(), &expected)?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: Some(caret) })
    }

    fn apply_body_paste(
        &mut self, first: BodyParagraph, joins: usize, range: Range<usize>, replacement: &str, expected: &[String],
    ) -> Result<(), EditDocumentError> {
        let count = self.core.document().sections[first.section].paragraphs.len();
        let splits = expected.len() - 1;
        self.atomic_edit(|core| {
            for _ in 0..joins {
                core.merge_paragraph_native(first.section, first.paragraph + 1)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            replace_body_scalars(core, first, range, replacement)?;
            for (offset, text) in expected[..splits].iter().enumerate() {
                core.split_paragraph_native(first.section, first.paragraph + offset, text.chars().count(), None)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            if core.document().sections[first.section].paragraphs.len() != count - joins + splits {
                return Err(EditDocumentError::EditFailed);
            }
            for (offset, text) in expected.iter().enumerate() {
                require_body_text(core, BodyParagraph { paragraph: first.paragraph + offset, ..first }, text)?;
            }
            Ok(())
        })
    }
}

struct InlinePaste {
    target: BodyParagraph,
    range: Range<usize>,
    replacement: String,
    text_changed: bool,
    spans: Vec<(Range<usize>, bool)>,
    expected: String,
    prefix: Vec<u32>,
    suffix: Vec<u32>,
}

fn inline_weights_match(
    core: &DocumentCore, paragraph: &Paragraph, spans: &[(Range<usize>, bool)],
) -> Result<bool, EditDocumentError> {
    for (scalars, bold) in spans {
        if !character_shapes_match(core, paragraph, scalars.clone(), &|shape| Ok(shape.bold == *bold))? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_paste_rolls_back_text_and_bold_after_late_verification_failure() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let target = BodyParagraph { section: 0, paragraph: 0 };
        let origin = TextPosition { paragraph: target, byte: 0 };
        document.paste_body(origin, origin, &["한🙂글"]).unwrap();
        let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
        let original = formats.map(|format| document.encode(format).unwrap());
        let shape_ids: Vec<_> = super::super::body_fonts::effective_shape_ids(
            body_paragraph(&document.core, target).unwrap(),
        ).collect();
        let shapes_before = document.core.document().doc_info.char_shapes.len();
        let result = document.apply_inline_paste(InlinePaste {
            target, range: 1..2, replacement: "🚀".to_owned(), text_changed: true,
            spans: vec![(1..2, true)], expected: "일부러 다른 원문".to_owned(),
            prefix: vec![shape_ids[0]], suffix: vec![shape_ids[2]],
        });
        assert_eq!(result, Err(EditDocumentError::EditFailed));
        assert_eq!(document.core.document().doc_info.char_shapes.len(), shapes_before);
        assert_eq!(formats.map(|format| document.encode(format).unwrap()), original);
    }

    #[test]
    fn body_paste_rolls_back_late_validation_failure_in_both_save_formats() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let second = BodyParagraph { paragraph: 1, ..first };
        let origin = TextPosition { paragraph: first, byte: 0 };
        document.paste_body(origin, origin, &["한📝", "글"]).unwrap();

        let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
        let original = formats.map(|format| document.encode(format).unwrap());
        // The edit joins, replaces, and splits before checking the deliberately incorrect suffix.
        let incorrect = ["한가".to_owned(), "틀림".to_owned()];
        assert_eq!(document.apply_body_paste(first, 1, 1..2, "가", &incorrect), Err(EditDocumentError::EditFailed));
        assert_eq!(body_paragraph(&document.core, first).unwrap().text, "한📝");
        assert_eq!(body_paragraph(&document.core, second).unwrap().text, "글");
        assert_eq!(formats.map(|format| document.encode(format).unwrap()), original);
    }
}
