use ::rhwp::model::{
    control::Control,
    document::Document,
    raw_provenance::{bytes_digest, section_model_digest},
    style::{Alignment, ParaShape, ParaShapeMods},
};

use super::{EngineDocument, resolve_cell_paragraph, table_rows::simple_grid_page};
use super::preservation::{
    copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild,
};
use crate::{CellParagraph, EditDocumentError, ParagraphAlignment, ParagraphGeometry};

impl EngineDocument {
    pub(crate) fn cell_centered(&self, cell: CellParagraph) -> Result<bool, EditDocumentError> {
        self.cell_alignment(cell).map(|alignment| alignment == ParagraphAlignment::Center)
    }

    pub(crate) fn cell_alignment(&self, cell: CellParagraph) -> Result<ParagraphAlignment, EditDocumentError> {
        let shape = self.simple_cell_paragraph_shape(cell)?;
        Ok(match shape.alignment {
            Alignment::Justify => ParagraphAlignment::Justify,
            Alignment::Left => ParagraphAlignment::Left,
            Alignment::Right => ParagraphAlignment::Right,
            Alignment::Center => ParagraphAlignment::Center,
            Alignment::Distribute => ParagraphAlignment::Distribute,
            Alignment::Split => ParagraphAlignment::Split,
        })
    }

    fn simple_cell_paragraph_shape(&self, cell: CellParagraph) -> Result<&ParaShape, EditDocumentError> {
        self.simple_cell_bold_source(cell)?;
        if simple_grid_page(&self.core, cell.table, 2, 2)?.is_none() {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let paragraph = resolve_cell_paragraph(&self.core, cell)?.paragraph;
        self.core.document().doc_info.para_shapes.get(usize::from(paragraph.para_shape_id))
            .ok_or(EditDocumentError::UnsupportedContent)
    }

    pub(crate) fn center_cell_paragraph(&mut self, target: CellParagraph) -> Result<bool, EditDocumentError> {
        self.set_cell_alignment(target, ParagraphAlignment::Center)
    }

    pub(crate) fn set_cell_alignment(
        &mut self, target: CellParagraph, requested_alignment: ParagraphAlignment,
    ) -> Result<bool, EditDocumentError> {
        if !matches!(requested_alignment, ParagraphAlignment::Left | ParagraphAlignment::Center | ParagraphAlignment::Right) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if self.cell_alignment(target)? == requested_alignment {
            return Ok(false);
        }
        let (alignment, properties) = super::paragraph_alignment::native_alignment(requested_alignment);
        let mods = ParaShapeMods { alignment: Some(alignment), ..ParaShapeMods::default() };
        self.apply_simple_cell_paragraph_shape(target, &mods, properties)
    }

    pub(crate) fn cell_paragraph_geometry(&self, target: CellParagraph) -> Result<ParagraphGeometry, EditDocumentError> {
        let shape = self.simple_cell_paragraph_shape(target)?;
        Ok(ParagraphGeometry {
            margin_left: shape.margin_left, margin_right: shape.margin_right, indent: shape.indent,
            spacing_before: shape.spacing_before, spacing_after: shape.spacing_after,
        })
    }

    pub(crate) fn set_cell_paragraph_margins(
        &mut self, target: CellParagraph, left: i32, right: i32,
    ) -> Result<bool, EditDocumentError> {
        if !(0..=999 * 200).contains(&left) || !(0..=999 * 200).contains(&right) {
            return Err(EditDocumentError::InvalidRange);
        }
        let shape = self.simple_cell_paragraph_shape(target)?;
        if (shape.margin_left, shape.margin_right) == (left, right) {
            return Ok(false);
        }
        if !super::paragraph_alignment::raw_shape_can_rebuild(shape) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mods = ParaShapeMods { margin_left: Some(left), margin_right: Some(right), ..ParaShapeMods::default() };
        let properties = format!(r#"{{"marginLeft":{left},"marginRight":{right}}}"#);
        self.apply_simple_cell_paragraph_shape(target, &mods, &properties)
    }

    fn apply_simple_cell_paragraph_shape(
        &mut self, target: CellParagraph, mods: &ParaShapeMods, properties: &str,
    ) -> Result<bool, EditDocumentError> {
        let page = simple_grid_page(&self.core, target.table, 2, 2)?
            .ok_or(EditDocumentError::UnsupportedContent)?;
        let resolved = resolve_cell_paragraph(&self.core, target)?;
        let cell_index = resolved.index;
        let paragraph_id = resolved.paragraph.para_shape_id;
        let document = self.core.document();
        let info = &document.doc_info;
        let mut plan = Document { doc_info: info.clone(), ..Document::default() };
        let requested = mods.apply_to(&info.para_shapes[usize::from(paragraph_id)]);
        let mapped = plan.find_or_create_para_shape(paragraph_id, mods);
        if plan.doc_info.para_shapes.get(usize::from(mapped)) != Some(&requested) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if plan.doc_info.para_shapes.len() != info.para_shapes.len() && !doc_info_can_rebuild(document) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let resources = document_resource_state_with_doc_info(document, &plan.doc_info);
        let raw_info = info.raw_stream.as_deref().map(bytes_digest);
        let info_seal = info.raw_provenance.clone();
        let anchor = target.table.anchor;
        let section = &document.sections[anchor.section];
        let neighbors = other_section_state(document, anchor.section);
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        self.atomic_edit(|core| {
            core.apply_para_format_in_cell_native(anchor.section, anchor.paragraph,
                target.table.control, cell_index, 0, properties)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let actual = resolve_cell_paragraph(core, target)?;
            if actual.index != cell_index || actual.paragraph.para_shape_id != mapped {
                return Err(EditDocumentError::EditFailed);
            }
            let Control::Table(table) = &mut expected.paragraphs[anchor.paragraph].controls[target.table.control] else {
                return Err(EditDocumentError::EditFailed);
            };
            let paragraph = &mut table.cells[cell_index].paragraphs[0];
            paragraph.para_shape_id = mapped;
            paragraph.line_segs.clone_from(&actual.paragraph.line_segs);
            paragraph.hwpx_axis_shift = actual.paragraph.hwpx_axis_shift;
            paragraph.layout_only_fill_lines = actual.paragraph.layout_only_fill_lines;
            let document = core.document();
            if core.page_count() != 1 || simple_grid_page(core, target.table, 2, 2)? != Some(page)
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
    fn a033_single_cell_alignment_round_trip() {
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
            assert_eq!(editor.cell_centered(cell), Ok(false));
            let baseline = editor.encode(format).unwrap();
            let checkpoint = editor.checkpoint().unwrap();
            assert_eq!(editor.center_cell_paragraph(CellParagraph { paragraph: 1, ..cell }), Err(EditDocumentError::ParagraphNotFound));
            assert!(editor.encode(format).unwrap() == baseline);
            assert_eq!(editor.center_cell_paragraph(cell), Ok(true), "{format:?}");
            assert_eq!(editor.center_cell_paragraph(cell), Ok(false));
            let reopened = open_document(&editor.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.cell_centered(cell), Ok(true));
            assert_eq!(reopened.cell_centered(neighbor), Ok(false));
            assert_eq!(reopened.cell_paragraph_text(cell), Ok("한🙂"));
            assert_eq!(reopened.cell_paragraph_text(neighbor), Ok("이웃"));
            let layout = reopened.layout(PageRange(0..1)).unwrap();
            assert_eq!(layout.total_pages, 1);
            let text_x = |layout: &crate::PageLayout, glyph: char| layout.pages[0].text.iter()
                .find(|run| run.text.contains(glyph)).unwrap().bounds.x;
            let before = open_document(&baseline).unwrap().layout(PageRange(0..1)).unwrap();
            assert!(text_x(&layout, '한') > text_x(&before, '한'));
            assert_eq!(text_x(&layout, '이'), text_x(&before, '이'));
            let original_document = open_document(&baseline).unwrap();
            for coordinate in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                assert_eq!(reopened.table_cell_size(table, coordinate), original_document.table_cell_size(table, coordinate));
                assert_eq!(reopened.table_cell_padding(table, coordinate), original_document.table_cell_padding(table, coordinate));
            }
            editor.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(editor.cell_centered(cell), Ok(false));
            assert_eq!(editor.set_cell_alignment(cell, ParagraphAlignment::Split), Err(EditDocumentError::UnsupportedContent));
            assert!(editor.encode(format).unwrap() == baseline);
            for alignment in [ParagraphAlignment::Left, ParagraphAlignment::Right] {
                assert_eq!(editor.set_cell_alignment(cell, alignment), Ok(true), "{format:?}/{alignment:?}");
                let reopened = open_document(&editor.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.cell_alignment(cell), Ok(alignment));
                assert_eq!(reopened.cell_alignment(neighbor), original_document.cell_alignment(neighbor));
                for coordinate in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    assert_eq!(reopened.table_cell_size(table, coordinate), original_document.table_cell_size(table, coordinate));
                    assert_eq!(reopened.table_cell_padding(table, coordinate), original_document.table_cell_padding(table, coordinate));
                }
                editor.restore_checkpoint(&checkpoint).unwrap();
            }
        }
    }
}
