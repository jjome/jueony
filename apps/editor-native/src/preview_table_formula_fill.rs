use super::*;
use jueony_editor_native::{TableFormulaFill, TablePrecision};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct FormulaFillTarget(pub(super) TableFillSelection);

impl FormulaFillTarget {
    pub(super) fn request(self, template: &str) -> TableFormulaFill<'_> {
        let (first, through) = if self.0.is_grid() {
            (self.0.top_left(), self.0.bottom_right())
        } else {
            (self.0.first, self.0.through)
        };
        TableFormulaFill {
            first, through, template,
            precision: TablePrecision::TwoDecimals, group_thousands: false,
        }
    }
}

impl Preview {
    pub(crate) fn formula_fill_target(&self) -> Option<FormulaFillTarget> {
        self.table_fill_selection(1).map(FormulaFillTarget)
    }

    pub(crate) fn manual_formula_fill_target(&self) -> Option<FormulaFillTarget> {
        self.table_fill_grid_selection().map(FormulaFillTarget).or_else(|| self.formula_fill_target())
    }

    pub(crate) fn preview_formula_fill(&self, target: FormulaFillTarget, template: &str) -> Result<String, DocumentError> {
        if self.manual_formula_fill_target() != Some(target) {
            return Err(DocumentError::StaleVersion);
        }
        let formulas = self.editor.preview_table_formulas(target.0.version, target.request(template))?;
        let sample = |formula: &str| -> String {
            if formula.len() <= 40 {
                return formula.to_owned();
            }
            format!("{}…", &formula[..formula.floor_char_boundary(39)])
        };
        let first = formulas.first().ok_or(DocumentError::InvalidRange)?;
        let last = formulas.last().ok_or(DocumentError::InvalidRange)?;
        Ok(format!("{}셀  {} → {}", formulas.len(), sample(first), sample(last)))
    }

    pub(crate) fn apply_formula_fill(
        &mut self, target: FormulaFillTarget, template: &str, approved: &str,
    ) -> Result<(), DocumentError> {
        if self.preview_formula_fill(target, template)? != approved {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.fill_table_formulas(target.0.version, target.request(template))?;
        let caret = TextPosition { paragraph: target.0.first.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formula_fill_menu_flow_previews_references_and_round_trips_both_formats() {
        let mut preview = Preview::new().unwrap();
        let insertion = preview.body_insertion().unwrap();
        preview.insert_table(insertion, TableDimensions { rows: 3, columns: 2 }, None).unwrap();
        let table = preview.cell_focus.unwrap().caret.paragraph.table;
        for (row, replacement) in [(0, "2"), (1, "4")] {
            let paragraph = CellParagraph { table, row, column: 0, paragraph: 0 };
            let range = CellTextRange { paragraph, bytes: 0..0 };
            preview.version = preview.editor.replace_cell_text(ReplaceCellText {
                version: preview.version, range, replacement,
            }).unwrap().version;
        }
        let caret = TextPosition { paragraph: table.anchor, byte: 0 };
        preview.apply_edit(Ok(EditReceipt { version: preview.version, caret }));
        let bounds = preview.page().unwrap().table_cells.iter().find(|cell| cell.row == 0 && cell.column == 1).unwrap().bounds;
        preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).unwrap();
        assert!(preview.toggle_cell_block());
        preview.move_cell_view(0, 1);

        let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
        let encode = |preview: &Preview| formats.map(|format| preview.editor.encode_document(preview.version, format).unwrap());
        let before = encode(&preview);
        let version = preview.version;
        let target = preview.formula_fill_target().unwrap();
        assert_eq!(preview.preview_formula_fill(target, "=A3"), Err(DocumentError::InvalidTableFormula));
        let template = "=A1+$A$1";
        let approved = preview.preview_formula_fill(target, template).unwrap();
        assert_eq!(approved, "2셀  =A1+A1 → =A2+A1");
        preview.move_cell_view(0, 1);
        assert_eq!(preview.apply_formula_fill(target, template, &approved), Err(DocumentError::StaleVersion));
        assert_eq!(preview.version, version);
        assert_eq!(encode(&preview), before);
        preview.move_cell_view(0, -1);
        preview.apply_formula_fill(target, template, &approved).unwrap();
        assert_eq!(preview.version.revision, version.revision + 1);
        let after = encode(&preview);
        preview.restore_history(false);
        assert_eq!(encode(&preview), before);
        preview.restore_history(true);
        assert_eq!(encode(&preview), after);

        let scratch = tempfile::tempdir().unwrap();
        for extension in ["hwp", "hwpx"] {
            let path = scratch.path().join(format!("formula-fill.{extension}"));
            preview.save_new_file(path.clone()).unwrap();
            let mut reopened = Preview::new().unwrap();
            reopened.open_file(path).unwrap();
            let page = reopened.page().unwrap();
            for result in ["4.00", "6.00"] {
                assert!(page.text.iter().any(|run| run.text == result));
            }
            let table = reopened.editor.tables(reopened.version, table.anchor).unwrap()[0];
            let left = CellParagraph { table, row: 1, column: 0, paragraph: 0 };
            assert_eq!(reopened.editor.cell_paragraph(reopened.version, left).unwrap(), "4");
        }
    }
}
