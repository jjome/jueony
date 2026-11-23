use super::*;

impl EngineDocument {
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
        let mut selection_end = final_paragraph.text[..end.byte].chars().count();
        if joins > 0 {
            for index in first.paragraph..last.paragraph {
                let paragraph = structurally_editable_paragraph(&self.core, BodyParagraph { paragraph: index, ..first })?;
                selection_end += paragraph.text.chars().count();
            }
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
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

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
