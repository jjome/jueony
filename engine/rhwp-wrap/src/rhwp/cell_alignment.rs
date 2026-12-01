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
use crate::{CellParagraph, EditDocumentError, ParagraphAlignment, ParagraphGeometry, TableAddress};

const MARGIN_LIMIT: i32 = 999 * 200;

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
        self.apply_simple_cell_paragraph_shapes(target.table, &[(target, mods, properties.to_owned())])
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
        if !(0..=MARGIN_LIMIT).contains(&left) || !(0..=MARGIN_LIMIT).contains(&right) {
            return Err(EditDocumentError::InvalidRange);
        }
        let shape = self.simple_cell_paragraph_shape(target)?;
        if (shape.margin_left, shape.margin_right) == (left, right) {
            return Ok(false);
        }
        if !super::paragraph_alignment::raw_shape_can_rebuild(shape) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        self.apply_simple_cell_paragraph_shapes(target.table, &[margin_change(target, left, right)])
    }

    pub(crate) fn set_cell_paragraph_indent(
        &mut self, target: CellParagraph, indent: i32,
    ) -> Result<bool, EditDocumentError> {
        if !(-MARGIN_LIMIT..=MARGIN_LIMIT).contains(&indent) {
            return Err(EditDocumentError::InvalidRange);
        }
        let shape = self.simple_cell_paragraph_shape(target)?;
        if !(-MARGIN_LIMIT..=MARGIN_LIMIT).contains(&shape.indent) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if shape.indent == indent {
            return Ok(false);
        }
        if !super::paragraph_alignment::raw_shape_can_rebuild(shape) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mods = ParaShapeMods { indent: Some(indent), ..ParaShapeMods::default() };
        let properties = format!(r#"{{"indent":{indent}}}"#);
        self.apply_simple_cell_paragraph_shapes(target.table, &[(target, mods, properties)])
    }

    pub(crate) fn adjust_adjacent_cell_paragraph_margins(
        &mut self, targets: [CellParagraph; 2], left_delta: i32, right_delta: i32,
    ) -> Result<bool, EditDocumentError> {
        let [first, second] = targets;
        if first.table != second.table || [first.paragraph, second.paragraph] != [0, 0]
            || !matches!((first.row.abs_diff(second.row), first.column.abs_diff(second.column)), (0, 1) | (1, 0))
        {
            return Err(EditDocumentError::InvalidRange);
        }
        let mut changes = Vec::with_capacity(2);
        for target in targets {
            let shape = self.simple_cell_paragraph_shape(target)?;
            if !(0..=MARGIN_LIMIT).contains(&shape.margin_left) || !(0..=MARGIN_LIMIT).contains(&shape.margin_right) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            let left = shape.margin_left.saturating_add(left_delta).clamp(0, MARGIN_LIMIT);
            let right = shape.margin_right.saturating_add(right_delta).clamp(0, MARGIN_LIMIT);
            if (left, right) != (shape.margin_left, shape.margin_right) {
                if !super::paragraph_alignment::raw_shape_can_rebuild(shape) {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                changes.push(margin_change(target, left, right));
            }
        }
        self.apply_simple_cell_paragraph_shapes(first.table, &changes)
    }

    fn apply_simple_cell_paragraph_shapes(
        &mut self, table: TableAddress, changes: &[(CellParagraph, ParaShapeMods, String)],
    ) -> Result<bool, EditDocumentError> {
        if changes.is_empty() { return Ok(false); }
        let page = simple_grid_page(&self.core, table, 2, 2)?
            .ok_or(EditDocumentError::UnsupportedContent)?;
        let document = self.core.document();
        let info = &document.doc_info;
        let mut plan = Document { doc_info: info.clone(), ..Document::default() };
        let mut edits = Vec::with_capacity(changes.len());
        for (target, mods, properties) in changes {
            let resolved = resolve_cell_paragraph(&self.core, *target)?;
            let paragraph_id = resolved.paragraph.para_shape_id;
            let shape = info.para_shapes.get(usize::from(paragraph_id)).ok_or(EditDocumentError::UnsupportedContent)?;
            let requested = mods.apply_to(shape);
            let mapped = plan.find_or_create_para_shape(paragraph_id, mods);
            if plan.doc_info.para_shapes.get(usize::from(mapped)) != Some(&requested) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            edits.push((*target, resolved.index, mapped, properties.as_str()));
        }
        if plan.doc_info.para_shapes.len() != info.para_shapes.len() && !doc_info_can_rebuild(document) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let resources = document_resource_state_with_doc_info(document, &plan.doc_info);
        let raw_info = info.raw_stream.as_deref().map(bytes_digest);
        let info_seal = info.raw_provenance.clone();
        let anchor = table.anchor;
        let section = &document.sections[anchor.section];
        let neighbors = other_section_state(document, anchor.section);
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        self.atomic_edit(|core| {
            for &(_, cell_index, _, properties) in &edits {
                core.apply_para_format_in_cell_native(anchor.section, anchor.paragraph,
                    table.control, cell_index, 0, properties)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            let Control::Table(expected_table) = &mut expected.paragraphs[anchor.paragraph].controls[table.control] else {
                return Err(EditDocumentError::EditFailed);
            };
            for &(target, cell_index, mapped, _) in &edits {
                let actual = resolve_cell_paragraph(core, target)?;
                if actual.index != cell_index || actual.paragraph.para_shape_id != mapped {
                    return Err(EditDocumentError::EditFailed);
                }
                let paragraph = &mut expected_table.cells[cell_index].paragraphs[0];
                paragraph.para_shape_id = mapped;
                paragraph.line_segs.clone_from(&actual.paragraph.line_segs);
                paragraph.hwpx_axis_shift = actual.paragraph.hwpx_axis_shift;
                paragraph.layout_only_fill_lines = actual.paragraph.layout_only_fill_lines;
            }
            let document = core.document();
            if core.page_count() != 1 || simple_grid_page(core, table, 2, 2)? != Some(page)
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

fn margin_change(target: CellParagraph, left: i32, right: i32) -> (CellParagraph, ParaShapeMods, String) {
    let mods = ParaShapeMods { margin_left: Some(left), margin_right: Some(right), ..ParaShapeMods::default() };
    let properties = format!(r#"{{"marginLeft":{left},"marginRight":{right}}}"#);
    (target, mods, properties)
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
