use ::rhwp::model::{
    control::Control,
    document::Document,
    raw_provenance::{bytes_digest, record_digest, section_model_digest},
    style::CharShapeMods,
};
use ::rhwp::serializer::doc_info::serialize_char_shape;

use super::{EngineDocument, body_table, has_unmapped_annotations, resolve_cell_paragraph};
use super::preservation::{
    character_shapes, copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild,
};
use crate::{CellParagraph, EditDocumentError};

impl EngineDocument {
    pub(crate) fn cell_bold(&self, target: CellParagraph) -> Result<bool, EditDocumentError> {
        let (shape, _) = self.simple_cell_bold_source(target)?;
        Ok(self.core.document().doc_info.char_shapes[shape as usize].bold)
    }

    pub(super) fn simple_cell_bold_source(&self, target: CellParagraph) -> Result<(u32, usize), EditDocumentError> {
        let resolved = resolve_cell_paragraph(&self.core, target)?;
        let paragraph = resolved.paragraph;
        let table = body_table(&self.core, target.table).ok_or(EditDocumentError::UnsupportedContent)?;
        if self.core.page_count() != 1 || table.caption.is_some()
            || table.cells.iter().any(|cell| cell.row_span != 1 || cell.col_span != 1)
            || resolved.cell.paragraphs.len() != 1 || resolved.cell.cell_protect()
            || resolved.cell.field_name.is_some() || resolved.cell.text_direction != 0
            || has_unmapped_annotations(paragraph)
            || paragraph.text.chars().any(|ch| ch.is_control() || ch == '\u{fffc}')
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let shapes = character_shapes(paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
        let id = *shapes.first().ok_or(EditDocumentError::UnsupportedContent)?;
        let source = self.core.document().doc_info.char_shapes.get(id as usize)
            .ok_or(EditDocumentError::UnsupportedContent)?;
        if shapes.iter().any(|&shape| shape != id)
            || source.raw_data.as_deref().is_some_and(|raw| raw != serialize_char_shape(source))
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok((id, resolved.index))
    }

    pub(crate) fn set_cell_bold(&mut self, target: CellParagraph, bold: bool) -> Result<bool, EditDocumentError> {
        let (id, cell_index) = self.simple_cell_bold_source(target)?;
        let document = self.core.document();
        let info = &document.doc_info;
        let source = &info.char_shapes[id as usize];
        if source.bold == bold {
            return Ok(false);
        }
        let mods = CharShapeMods { bold: Some(bold), ..CharShapeMods::default() };
        let mut planned = Document { doc_info: info.clone(), ..Document::default() };
        let mapped = planned.find_or_create_char_shape(id, &mods);
        let mut result_shape = planned.doc_info.char_shapes[mapped as usize].clone();
        if result_shape.raw_data.as_deref().is_some_and(|raw| raw != serialize_char_shape(&result_shape))
            || (planned.doc_info.char_shapes.len() != info.char_shapes.len() && !doc_info_can_rebuild(document))
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        result_shape.raw_data = None;
        if record_digest(&result_shape) != record_digest(&mods.apply_to(source)) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let resources = document_resource_state_with_doc_info(document, &planned.doc_info);
        let raw_info = info.raw_stream.as_deref().map(bytes_digest);
        let info_seal = info.raw_provenance.clone();
        let anchor = target.table.anchor;
        let section = &document.sections[anchor.section];
        let neighbors = other_section_state(document, anchor.section);
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let length = resolve_cell_paragraph(&self.core, target)?.paragraph.text.chars().count();
        let properties = if bold { r#"{"bold":true}"# } else { r#"{"bold":false}"# };
        self.atomic_edit(|core| {
            core.apply_char_format_in_cell_native(anchor.section, anchor.paragraph,
                target.table.control, cell_index, 0, 0, length, properties)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let actual = resolve_cell_paragraph(core, target)?;
            let ids = character_shapes(actual.paragraph).ok_or(EditDocumentError::EditFailed)?;
            if actual.index != cell_index || ids.len() != length || ids.iter().any(|&value| value != mapped) {
                return Err(EditDocumentError::EditFailed);
            }
            let Control::Table(table) = &mut expected.paragraphs[anchor.paragraph].controls[target.table.control] else {
                return Err(EditDocumentError::UnsupportedContent);
            };
            let paragraph = &mut table.cells[cell_index].paragraphs[0];
            paragraph.char_shapes.clone_from(&actual.paragraph.char_shapes);
            paragraph.line_segs.clone_from(&actual.paragraph.line_segs);
            paragraph.hwpx_axis_shift = actual.paragraph.hwpx_axis_shift;
            paragraph.layout_only_fill_lines = actual.paragraph.layout_only_fill_lines;
            let document = core.document();
            if core.page_count() != 1
                || section_model_digest(&document.sections[anchor.section]) != section_model_digest(&expected)
                || other_section_state(document, anchor.section) != neighbors
                || document_resource_state(document) != resources
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw_info
                || document.doc_info.raw_provenance != info_seal
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        })?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, BodyParagraph, CellTextRange, DocumentFormat, NewDocument, PageRange, TextPosition};

    #[test]
    fn a033_single_cell_bold_round_trip() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(crate::DocumentEdit::InsertTable { at: TextPosition { paragraph: body, byte: 0 }, rows: 2, columns: 2 }).unwrap();
        let table = seed.tables_in_paragraph(body).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        for (paragraph, value) in [(cell, "한🙂"), (neighbor, "이웃")] {
            seed.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, value).unwrap();
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = seed.encode(format).unwrap();
            let mut editor = open_document(&bytes).unwrap();
            assert_eq!(editor.cell_bold(cell), Ok(false));
            let baseline = editor.encode(format).unwrap();
            let checkpoint = editor.checkpoint().unwrap();
            assert_eq!(editor.set_cell_bold(CellParagraph { paragraph: 1, ..cell }, true), Err(EditDocumentError::ParagraphNotFound));
            assert!(editor.encode(format).unwrap() == baseline);
            assert_eq!(editor.set_cell_bold(cell, true), Ok(true), "{format:?}");
            assert_eq!(editor.set_cell_bold(cell, true), Ok(false));
            let reopened = open_document(&editor.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.cell_bold(cell), Ok(true));
            assert_eq!(reopened.cell_bold(neighbor), Ok(false));
            assert_eq!(reopened.cell_paragraph_text(cell), Ok("한🙂"));
            assert_eq!(reopened.cell_paragraph_text(neighbor), Ok("이웃"));
            let layout = reopened.layout(PageRange(0..1)).unwrap();
            assert_eq!(layout.total_pages, 1);
            assert!(layout.pages[0].text.iter().any(|run| run.text.contains('한') && run.font_weight == crate::FontWeight::Bold));
            editor.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(editor.cell_bold(cell), Ok(false));
        }
    }
}
