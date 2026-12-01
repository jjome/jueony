use super::*;
use super::month_fill_agent::{checked_cell, source, validate_flat_table};
use super::table_formula_fill::FormulaFillTarget;
use crate::{
    agent_review::{AgentReviewText, document_error, preflight_document, verify_copy},
    window::window_agent_review::RepeatedRowWorkspace,
};
use jueony_editor_native::view_preferences::DocumentContentFingerprint;

pub(crate) struct FormulaFillReview {
    tab: Option<u64>,
    pub(crate) workspace: RepeatedRowWorkspace,
    owner: Arc<()>,
    binding: (PathBuf, DocumentContentFingerprint),
    format: DocumentFormat,
    selection: FormulaFillTarget,
    template: String,
    cells: Vec<ReviewedFormula>,
}

struct ReviewedFormula {
    cell: CellParagraph,
    before: String,
    expression: String,
    value: String,
}

impl FormulaFillReview {
    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: self.cells.len() }
    }

    /// Each cell that receives a formula and its computed value, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes one line per cell and places a unit at each.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let mut text = ReviewTextBuilder::default();
        text.sides("", &format!("원본 수식 · {}\n", self.template));
        for (index, item) in self.cells.iter().enumerate() {
            if index > 0 {
                text.both("\n");
            }
            let location = format!("{}행 {}열", u32::from(item.cell.row) + 1, u32::from(item.cell.column) + 1);
            let formula = format!("{} → {}", item.expression, item.value);
            text.unit(if item.before.is_empty() {
                StructureUnit::insert(StructureKind::TableCell, &location, &formula)
            } else {
                StructureUnit::replace(StructureKind::TableCell, &location, &item.before, &formula)
            }).sides(&format!("{location} · {}", item.before), &format!("{location} · {formula}"));
        }
        text.finish()
    }

    fn verify_fields(&self, document: &Jueony, version: DocumentVersion) -> Result<(), AgentEditError> {
        for item in &self.cells {
            if document.stored_formula_parts(version, item.cell)
                != Some((item.expression.as_str(), "%.2f", item.value.as_str()))
            {
                return Err(AgentEditError::PreflightReadback);
            }
        }
        Ok(())
    }
}

impl Preview {
    pub(crate) fn capture_agent_formula_fill(
        &self, tab: Option<u64>, workspace: RepeatedRowWorkspace, selection: FormulaFillTarget, template: String,
    ) -> Result<FormulaFillReview, AgentEditError> {
        let TableFillSelection { version, page, .. } = selection.0;
        let request = selection.request(&template);
        let first = request.first;
        let dr = i32::from(request.through.0) - i32::from(first.row);
        let dc = i32::from(request.through.1) - i32::from(first.column);
        let columns = dc.unsigned_abs() as usize + 1;
        let count = (dr.unsigned_abs() as usize + 1) * columns;
        let maximum_cells = if selection.0.is_grid() { 24 } else { 8 };
        if self.formula_fill_target() != Some(selection) || page != 0
            || count > maximum_cells || template.len() > 128
        {
            return Err(AgentEditError::InvalidRange);
        }
        validate_flat_table(&self.editor, version, first.table)?;
        let binding = source(&self.editor, version)?;
        let format = self.preferred_format();
        let expressions = self.editor.preview_table_formulas(version, request).map_err(document_error)?;
        if expressions.len() != count { return Err(AgentEditError::PreflightReadback); }
        let mut cells = expressions.into_iter().enumerate().map(|(index, expression)| {
            let cell = CellParagraph {
                row: (i32::from(first.row) + dr.signum() * (index / columns) as i32) as u16,
                column: (i32::from(first.column) + dc.signum() * (index % columns) as i32) as u16,
                ..first
            };
            Ok(ReviewedFormula { cell, before: checked_cell(&self.editor, version, cell)?.to_owned(),
                expression, value: String::new() })
        }).collect::<Result<Vec<_>, AgentEditError>>()?;
        let mut copy = open();
        let bytes = self.editor.encode_document(version, format).map_err(|_| AgentEditError::PreflightSave)?;
        let copy_version = copy.open_document(&bytes).map_err(|_| AgentEditError::PreflightReadback)?;
        verify_copy(&self.editor, version, &copy, copy_version)?;
        let filled = copy.fill_table_formulas(copy_version, request).map_err(document_error)?;
        for item in &mut cells {
            let Some((expression, "%.2f", value)) = copy.stored_formula_parts(filled, item.cell) else {
                return Err(AgentEditError::PreflightReadback);
            };
            if expression != item.expression { return Err(AgentEditError::PreflightReadback); }
            item.value = value.to_owned();
        }
        Ok(FormulaFillReview { tab, workspace, owner: self.editor.review_identity(), binding,
            format, selection, template, cells })
    }

    pub(crate) fn check_agent_formula_fill(&self, tab: Option<u64>, target: &FormulaFillReview) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&target.owner, &self.editor.review_identity()) { return Err(AgentEditError::StaleDocument); }
        if self.version != target.selection.0.version { return Err(AgentEditError::StaleRevision); }
        if tab != target.tab || self.preferred_format() != target.format || self.formula_fill_target() != Some(target.selection) {
            return Err(AgentEditError::ChangedContext);
        }
        if source(&self.editor, self.version)? != target.binding { return Err(AgentEditError::SourceChanged); }
        Ok(())
    }

    pub(crate) fn apply_agent_formula_fill(&mut self, tab: Option<u64>, target: FormulaFillReview) -> Result<bool, AgentEditError> {
        self.check_agent_formula_fill(tab, &target)?;
        let version = target.selection.0.version;
        let request = target.selection.request(&target.template);
        preflight_document(
            &self.editor, version, target.format,
            |copy, version| {
                let filled = copy.fill_table_formulas(version, request).map_err(document_error)?;
                target.verify_fields(copy, filled)?;
                Ok(filled)
            },
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, version, after, reopened| {
                verify_copy(before, version, after, reopened)?;
                for item in &target.cells {
                    if before.stored_formula_parts(version, item.cell) != after.stored_formula_parts(reopened, item.cell) {
                        return Err(AgentEditError::PreflightReadback);
                    }
                }
                Ok(())
            },
        )?;
        self.check_agent_formula_fill(tab, &target)?;
        let preview = self.preview_formula_fill(target.selection, &target.template).map_err(document_error)?;
        self.apply_formula_fill(target.selection, &target.template, &preview).map_err(document_error)?;
        Ok(true)
    }
}
