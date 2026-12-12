//! 복사한 모양 붙이기 on a cell block (F5→Alt+C in Hangul): the 글자 모양 and 문단 모양 copied
//! from a body position go onto every paragraph of the chosen cells.

use super::*;

impl EngineDocument {
    pub(crate) fn copy_body_format_to_cells(
        &mut self, source: TextPosition, cells: &[CellParagraph], characters: bool, paragraphs: bool,
    ) -> Result<bool, EditDocumentError> {
        if (!characters && !paragraphs) || cells.is_empty() {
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
        for &cell in cells {
            let resolved = resolve_cell_paragraph(&self.core, cell)?;
            let paragraph = resolved.paragraph;
            let count = paragraph.text.chars().count();
            let character_change = characters && (0..count).any(|at| paragraph.char_shape_id_at(at) != Some(char_shape));
            let paragraph_change = paragraphs && paragraph.para_shape_id != para_shape;
            if character_change || paragraph_change {
                targets.push((cell, resolved.index, paragraph.text.clone(), count, character_change, paragraph_change));
            }
        }
        if targets.is_empty() {
            return Ok(false);
        }

        self.atomic_edit(|core| {
            for (cell, index, text, count, chars, para) in targets {
                let (section, host, control) = (cell.table.anchor.section, cell.table.anchor.paragraph, cell.table.control);
                if chars {
                    core.set_char_shape_id_in_cell_native(section, host, control, index, cell.paragraph, 0, count, char_shape)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                }
                if para {
                    core.set_cell_para_shape_id_native(section, host, control, index, cell.paragraph, para_shape)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                }
                let actual = resolve_cell_paragraph(core, cell)?.paragraph;
                if actual.text != text || (paragraphs && actual.para_shape_id != para_shape)
                    || (characters && (0..count).any(|at| actual.char_shape_id_at(at) != Some(char_shape)))
                {
                    return Err(EditDocumentError::EditFailed);
                }
            }
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{BodyParagraph, CellParagraph, CellTextRange, CharacterFormat, DocumentEdit, DocumentFormat, FontWeight, NewDocument, TextPosition, TextRange, new_document, open_document};

    #[test]
    fn a_body_shape_goes_onto_the_chosen_cells_and_survives_saving() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "굵게" }).unwrap();
        let end = doc.paragraph_text(first).unwrap().len();
        doc.apply(DocumentEdit::InsertTable { at: TextPosition { paragraph: first, byte: end }, rows: 1, columns: 2 }).unwrap();
        let table = [first, BodyParagraph { section: 0, paragraph: 1 }].into_iter()
            .find_map(|paragraph| doc.tables_in_paragraph(paragraph).ok().and_then(|tables| tables.first().copied()))
            .expect("the table");
        let cell = |column| CellParagraph { table, row: 0, column, paragraph: 0 };
        for column in 0..2 {
            doc.replace_cell_text(CellTextRange { paragraph: cell(column), bytes: 0..0 }, "칸").unwrap();
        }
        // Bold only now, so the cells keep the plain shape they were typed in.
        let bold = CharacterFormat { weight: Some(FontWeight::Bold), slant: None };
        doc.set_body_character_format(TextRange { paragraph: first, bytes: 0.."굵게".len() }, bold).unwrap();
        let source = TextPosition { paragraph: first, byte: 0 };
        assert!(doc.copy_body_format_to_cells(source, &[cell(1)], true, false).unwrap());
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            assert!(reopened.cell_bold(cell(1)).unwrap(), "{format:?}: the chosen cell is bold");
            assert!(!reopened.cell_bold(cell(0)).unwrap(), "{format:?}: the other cell is not");
        }
        assert!(!doc.copy_body_format_to_cells(source, &[cell(1)], true, false).unwrap(), "a second paste changes nothing");
    }
}
