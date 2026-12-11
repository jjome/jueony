use super::*;

impl EngineDocument {
    pub(crate) fn copy_body_format(
        &mut self, source: TextPosition, start: TextPosition, end: TextPosition,
    ) -> Result<bool, EditDocumentError> {
        self.copy_body_format_parts(source, start, end, true, true)
    }

    /// 모양 복사 with Hangul's choice of 글자 모양, 문단 모양 or both.
    pub(crate) fn copy_body_format_parts(
        &mut self, source: TextPosition, start: TextPosition, end: TextPosition, characters: bool, paragraphs: bool,
    ) -> Result<bool, EditDocumentError> {
        if !characters && !paragraphs {
            return Err(EditDocumentError::InvalidRange);
        }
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
            let character_change = characters && range.clone().any(|at| paragraph.char_shape_id_at(at) != Some(char_shape));
            let paragraph_change = paragraphs && paragraph.para_shape_id != para_shape;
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
                if actual.text != text || (paragraphs && actual.para_shape_id != para_shape)
                    || (characters && range.clone().any(|at| actual.char_shape_id_at(at) != Some(char_shape)))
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

#[cfg(test)]
mod tests {
    use crate::{
        new_document, BodyParagraph, CharacterFormat, DocumentEdit, FontWeight, NewDocument, ParagraphAlignment, TextPosition, TextRange,
    };

    #[test]
    fn format_copy_takes_only_the_parts_hangul_chose() {
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let second = BodyParagraph { section: 0, paragraph: 1 };
        let at = |paragraph, byte| TextPosition { paragraph, byte };
        let make = || {
            let mut document = new_document(NewDocument::default()).unwrap();
            document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "원본대상" }).unwrap();
            document.apply(DocumentEdit::SplitParagraph { at: at(first, "원본".len()) }).unwrap();
            document.set_body_character_format(
                TextRange { paragraph: first, bytes: 0.."원본".len() },
                CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
            ).unwrap();
            document.set_body_paragraph_alignment(first, ParagraphAlignment::Center).unwrap();
            document
        };
        let bold = |document: &crate::Document| document.body_character_format_at(at(second, 0)).unwrap().weight == FontWeight::Bold;
        let centred = |document: &crate::Document| document.body_paragraph_alignment(second).unwrap() == ParagraphAlignment::Center;
        let target = (at(second, 0), at(second, "대상".len()));

        let mut characters = make();
        assert_eq!(characters.copy_body_format_parts(at(first, 0), target.0, target.1, true, false), Ok(true));
        assert!(bold(&characters) && !centred(&characters));

        let mut paragraphs = make();
        assert_eq!(paragraphs.copy_body_format_parts(at(first, 0), target.0, target.1, false, true), Ok(true));
        assert!(!bold(&paragraphs) && centred(&paragraphs));

        let mut both = make();
        assert_eq!(both.copy_body_format(at(first, 0), target.0, target.1), Ok(true));
        assert!(bold(&both) && centred(&both));

        let mut nothing = make();
        assert!(nothing.copy_body_format_parts(at(first, 0), target.0, target.1, false, false).is_err());
    }
}
