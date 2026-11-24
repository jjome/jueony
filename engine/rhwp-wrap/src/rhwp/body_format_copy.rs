use super::*;

impl EngineDocument {
    pub(crate) fn copy_body_format(
        &mut self, source: TextPosition, start: TextPosition, end: TextPosition,
    ) -> Result<bool, EditDocumentError> {
        let section = start.paragraph.section;
        if source.paragraph.section != section || end.paragraph.section != section
            || (start.paragraph.paragraph, start.byte) >= (end.paragraph.paragraph, end.byte)
        {
            return Err(EditDocumentError::InvalidRange);
        }

        let origin = structurally_editable_paragraph(&self.core, source.paragraph)?;
        let prefix = origin.text.get(..source.byte).ok_or(EditDocumentError::InvalidRange)?;
        let scalar = prefix.chars().count().saturating_sub(usize::from(source.byte == origin.text.len()));
        let char_shape = origin.char_shape_id_at(scalar).unwrap_or(0);
        let para_shape = origin.para_shape_id;
        if character_shape(&self.core, char_shape).is_none()
            || self.core.document().doc_info.para_shapes.get(usize::from(para_shape)).is_none()
        {
            return Err(EditDocumentError::UnsupportedContent);
        }

        let mut targets = Vec::new();
        for index in start.paragraph.paragraph..=end.paragraph.paragraph {
            let target = BodyParagraph { section, paragraph: index };
            let paragraph = structurally_editable_paragraph(&self.core, target)?;
            let from = if target == start.paragraph { start.byte } else { 0 };
            let to = if target == end.paragraph { end.byte } else { paragraph.text.len() };
            let (prefix, selected) = replacement_source(&paragraph.text, &(from..to), "")?;
            if target == end.paragraph && to == 0 {
                continue;
            }
            let offset = prefix.chars().count();
            let range = offset..offset + selected.chars().count();
            let character_change = range.clone().any(|at| paragraph.char_shape_id_at(at) != Some(char_shape));
            let paragraph_change = paragraph.para_shape_id != para_shape;
            if character_change || paragraph_change {
                targets.push((target, paragraph.text.clone(), range, character_change, paragraph_change));
            }
        }
        if targets.is_empty() {
            return Ok(false);
        }

        self.atomic_edit(|core| {
            for (target, text, range, chars, para) in targets {
                if chars {
                    core.set_char_shape_id_native(section, target.paragraph, range.start, range.end, char_shape)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                }
                if para {
                    core.set_para_shape_id_native(section, target.paragraph, para_shape)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                }
                let actual = body_paragraph(core, target).ok_or(EditDocumentError::EditFailed)?;
                if actual.text != text || actual.para_shape_id != para_shape
                    || range.clone().any(|at| actual.char_shape_id_at(at) != Some(char_shape))
                {
                    return Err(EditDocumentError::EditFailed);
                }
            }
            Ok(true)
        })
    }

    pub(crate) fn check_body_format_source(&self, source: TextPosition) -> Result<(), EditDocumentError> {
        self.body_character_shape_at(source).map_err(|_| EditDocumentError::UnsupportedContent)?;
        let paragraph = structurally_editable_paragraph(&self.core, source.paragraph)?;
        self.core.document().doc_info.para_shapes.get(usize::from(paragraph.para_shape_id))
            .map(|_| ()).ok_or(EditDocumentError::UnsupportedContent)
    }
}
