use jueony_editor_native::{CellCharacterFormat, DocumentVersion, Jueony};

use super::agent_cell_width::{Selection, simple_grid};
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct CellBoldReview {
    owner: SplitPrimaryTarget,
    value: CellCharacterFormat,
    /// The structure list rows, recorded while the previous format and cell are known.
    units: Vec<crate::review_structure::StructureUnit>,
}

impl CellBoldReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection) -> Result<(Self, AgentReviewText), AgentEditError> {
        Self::prepare_change(editor, selection, None)
    }

    pub(crate) fn prepare_change(
        editor: &Jueony, selection: Selection, requested: Option<CellCharacterFormat>,
    ) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let original_grid = simple_grid(editor, selection)?;
        let original = editor.cell_character_format(version, cell, requested.unwrap_or(CellCharacterFormat::Bold(false)))
            .map_err(document_error)?;
        let value = requested.unwrap_or_else(|| CellCharacterFormat::Bold(original == CellCharacterFormat::Bold(false)));
        if original == value {
            return Err(AgentEditError::InvalidRange);
        }
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        owner.verify_writable_source()?;
        preflight_document(editor, version, format, |copy, version| {
            let changed = copy.set_cell_character_format(version, cell, value).map_err(document_error)?;
            let changed_grid = simple_grid(copy, Selection { version: changed, ..selection })?;
            if copy.cell_character_format(changed, cell, value).map_err(document_error)? != value
                || changed_grid.tables != original_grid.tables || changed_grid.table_cells != original_grid.table_cells
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(changed)
        }, |copy, changed, path| {
            copy.save_new_file(changed, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, version, reopened, saved| {
            verify_copy(before, version, reopened, saved)?;
            if before.cell_character_format(version, cell, value).map_err(document_error)?
                != reopened.cell_character_format(saved, cell, value).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        let state = |value| match value {
            CellCharacterFormat::Bold(true) => "굵게".to_owned(),
            CellCharacterFormat::Bold(false) => "보통".to_owned(),
            CellCharacterFormat::FontSize(size) => format!("글자 크기 {:.2} pt", f64::from(size) / 100.0),
            CellCharacterFormat::TextColor([red, green, blue]) => format!("글자색 #{red:02X}{green:02X}{blue:02X}"),
        };
        use crate::review_structure::{BuiltReviewText, StructureKind, StructureUnit};
        let location = format!("{}행 {}열 · 셀 문단 전체", cell.row + 1, cell.column + 1);
        let (old, new) = (state(original), state(value));
        let text = BuiltReviewText::one_line(StructureUnit::replace(StructureKind::TableCell, &location, &old, &new),
            &location, " · ", &old, &new);
        Ok((Self { owner, value, units: text.units }, AgentReviewText { before: text.before, after: text.after, changed: 1 }))
    }

    /// The cell character format the approval changes, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.units.clone()
    }

    pub(crate) fn is_bold_change(&self) -> bool { matches!(self.value, CellCharacterFormat::Bold(_)) }

    pub(crate) fn verify(&self, editor: &Jueony, selection: Selection) -> Result<(), AgentEditError> {
        self.owner.verify(editor, selection.version, selection.page, Some(selection.cell), selection.format)?;
        self.owner.verify_writable_source()
    }

    pub(crate) fn apply_after_confirmation(
        self, confirmed: bool, editor: &mut Jueony, selection: Selection,
    ) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, cell, .. } = selection;
        if !confirmed {
            return Ok(version);
        }
        self.verify(editor, selection)?;
        editor.set_cell_character_format(version, cell, self.value).map_err(document_error)
    }
}
