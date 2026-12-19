use super::*;

#[cfg(test)]
pub(crate) struct A036MergedColumnOwner {
    editor: Arc<()>,
    version: DocumentVersion,
    page: u32,
    pub(crate) cell: CellParagraph,
    source: (PathBuf, jueony_editor_native::view_preferences::DocumentContentFingerprint),
}

#[cfg(test)]
impl Preview {
    pub(crate) fn capture_a036_merged_column_owner_for_test(&self) -> Option<A036MergedColumnOwner> {
        if self.preferred_format() != DocumentFormat::Hwp {
            return None;
        }
        let cell = self.selected_merged_cell()?;
        if (cell.row, cell.column, cell.paragraph) != (0, 0, 0) {
            return None;
        }
        let page = self.page()?;
        let mut merged = page.merged_cells.iter().filter(|region| region.table == cell.table);
        if !merged.next().is_some_and(|region| (region.row, region.column) == (0, 0))
            || merged.next().is_some()
            || !page.table_cells.iter().filter(|region| region.table == cell.table)
                .map(|region| (region.row, region.column)).eq([(0, 1), (1, 1)])
        {
            return None;
        }
        Some(A036MergedColumnOwner {
            editor: self.editor.review_identity(),
            version: self.version,
            page: page.index,
            cell,
            source: self.view_source().ok()?,
        })
    }

    pub(crate) fn verify_a036_merged_column_owner_for_test(
        &self, captured: &A036MergedColumnOwner,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        use crate::agent_review::AgentEditError::ChangedContext;
        let current = self.capture_a036_merged_column_owner_for_test().ok_or(ChangedContext)?;
        if !Arc::ptr_eq(&captured.editor, &current.editor)
            || (captured.version, captured.page, captured.cell, &captured.source)
                != (current.version, current.page, current.cell, &current.source)
        {
            return Err(ChangedContext);
        }
        Ok(())
    }
}

#[path = "preview_agent_table_row_split.rs"]
mod agent_table_row_split;
pub(crate) use agent_table_row_split::TableRowSplitReview;

pub(crate) struct MergedParagraphTarget {
    editor: Arc<()>,
    version: DocumentVersion,
    page: u32,
    selection: CellParagraph,
}

pub(crate) enum ManualRowSplitTarget {
    Ordinary(TableCellTarget),
    Merged {
        editor: Arc<()>,
        version: DocumentVersion,
        page: u32,
        region: jueony_editor_native::TableCellRegion,
    },
    /// The caret row of a table in a body table's cell (Hangul 2024 splits those too, 12-17).
    Nested { version: DocumentVersion, path: CellTablePath, row: u16 },
}

pub(crate) type PreparedCellAlignment = (crate::document_tabs::DocumentTabId, TableCellTarget, crate::agent_review::agent_cell_alignment::CellAlignmentReview, crate::agent_review::AgentReviewText);
pub(crate) type PreparedCellBold = (crate::document_tabs::DocumentTabId, TableCellTarget, crate::agent_review::agent_cell_bold::CellBoldReview, crate::agent_review::AgentReviewText);
pub(crate) type PreparedCellPadding = (crate::document_tabs::DocumentTabId, TableCellTarget, crate::agent_review::agent_cell_padding::CellPaddingReview, crate::agent_review::AgentReviewText);
pub(crate) type PreparedRowHeight = (crate::document_tabs::DocumentTabId, TableCellTarget, crate::agent_review::agent_row_height::RowHeightReview, crate::agent_review::AgentReviewText);
pub(crate) type PreparedCellWidth = (TableCellTarget, crate::agent_review::agent_cell_width::CellWidthReview, crate::agent_review::AgentReviewText);

pub(crate) struct PreparedSimpleRow {
    pub(crate) repeated_workspace: Option<crate::window::window_agent_review::RepeatedRowWorkspace>,
    pub(crate) tab: Option<crate::document_tabs::DocumentTabId>,
    pub(crate) target: TableCellTarget,
    pub(crate) review: crate::agent_review::agent_simple_row::SimpleRowReview,
    pub(crate) comparison: crate::agent_review::AgentReviewText,
    merged: bool,
}

pub(crate) struct PreparedEmptyRowDelete {
    pub(crate) repeated_workspace: Option<crate::window::window_agent_review::RepeatedRowWorkspace>,
    pub(crate) tab: Option<crate::document_tabs::DocumentTabId>,
    pub(crate) target: TableCellTarget,
    pub(crate) review: crate::agent_review::agent_empty_row_delete::EmptyRowDeleteReview,
    pub(crate) comparison: crate::agent_review::AgentReviewText,
}

pub(crate) struct PreparedEmptyColumnDelete {
    pub(crate) tab: Option<crate::document_tabs::DocumentTabId>,
    pub(crate) target: TableCellTarget,
    pub(crate) review: crate::agent_review::agent_empty_column_delete::EmptyColumnDeleteReview,
    pub(crate) comparison: crate::agent_review::AgentReviewText,
}

pub(crate) struct PreparedSimpleColumn {
    pub(crate) tab: Option<crate::document_tabs::DocumentTabId>,
    pub(crate) target: TableCellTarget,
    pub(crate) review: crate::agent_review::agent_simple_column::SimpleColumnReview,
    pub(crate) comparison: crate::agent_review::AgentReviewText,
    pub(crate) merged: bool,
}

pub(crate) struct TableCellTarget {
    editor: Arc<()>,
    version: DocumentVersion,
    file: Option<PathBuf>,
    page: u32,
    cell: CellParagraph,
    location: CellViewLocation,
    text_focus: Option<CellFocus>,
}

impl TableCellTarget {
    /// G047·G048·G049: the first selected cell, which the table geometry Agent seals.
    pub(crate) fn cell(&self) -> CellParagraph { self.cell }
}

pub(crate) struct CellMarginTarget {
    primary: TableCellTarget,
    adjacent: Option<CellParagraph>,
}

/// The cell paragraph holding the innermost table of `path` and that table's control: the first
/// step is the body table's cell, each next one the cell of the table the step before holds.
pub(crate) fn nested_split_holder(path: &CellTablePath) -> (jueony_editor_native::NestedCellAddress, usize) {
    let root = path.root();
    let mut control = root.control;
    let mut steps = Vec::with_capacity(path.owners().len());
    for owner in path.owners() {
        steps.push(jueony_editor_native::CellPathStep {
            control, row: owner.cell.row, column: owner.cell.column, paragraph: owner.paragraph as usize,
        });
        control = owner.control as usize;
    }
    (jueony_editor_native::NestedCellAddress { anchor: root.anchor, path: steps }, control)
}

fn agent_join_context(target: &TableCellTarget, next: TableAddress, format: DocumentFormat, tab: Option<u64>) -> crate::agent_review::JoinTablesContext {
    crate::agent_review::JoinTablesContext { version: target.version, cell: target.cell, next, page: target.page, format, tab }
}

impl Preview {
    pub(crate) fn prepare_agent_simple_row(
        &self, tab: Option<crate::document_tabs::DocumentTabId>,
        insertion: crate::agent_review::agent_simple_row::RowInsertion,
    )
        -> Result<PreparedSimpleRow, crate::agent_review::AgentEditError>
    {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection, agent_simple_row::{RowInsertion, SimpleRowReview}};
        let merged = insertion == RowInsertion::AfterLastRepeatedTitleRow && self.selected_merged_cell().is_some();
        let (target, insertion) = if merged {
            let target = self.merged_table_cell_target().filter(|target| {
                (target.page, target.cell.row, target.cell.column) == (0, 1, 0)
            }).ok_or(AgentEditError::ProtectedRange)?;
            (target, RowInsertion::BeforeLastRepeatedTitleRow)
        } else {
            (self.single_table_cell_target().ok_or(AgentEditError::ProtectedRange)?, insertion)
        };
        let name = target.file.as_deref().and_then(std::path::Path::file_name)
            .ok_or(AgentEditError::SourceUnavailable)?.to_string_lossy();
        let selection = Selection { version: target.version, page: target.page, cell: target.cell, format: self.preferred_format() };
        let (review, mut comparison) = SimpleRowReview::prepare(&self.editor, selection, insertion)?;
        comparison.before = format!("{name}\r\n{}", comparison.before);
        Ok(PreparedSimpleRow { tab, target, review, comparison, repeated_workspace: None, merged })
    }

    pub(crate) fn verify_agent_simple_row_target(&self, prepared: &PreparedSimpleRow) -> Result<(), DocumentError> {
        if prepared.merged {
            self.verify_merged_table_cell_target(&prepared.target)
        } else {
            self.verify_table_cell_target(&prepared.target)
        }
    }

    pub(crate) fn apply_agent_simple_row(&mut self, prepared: PreparedSimpleRow) -> Result<bool, DocumentError> {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection};
        let PreparedSimpleRow { target, review, merged, .. } = prepared;
        let page = target.page;
        let format = self.preferred_format();
        let apply = |editor: &mut jueony_editor_native::Jueony, version, cell| {
            review.apply_approved(editor, Selection { version, page, cell, format }).map_err(|error| match error {
                AgentEditError::Engine(error) => error,
                _ => DocumentError::StaleVersion,
            })
        };
        if merged {
            self.verify_merged_table_cell_target(&target)?;
            let table = target.cell.table;
            let path = CellTablePath::new(table, &[]).map_err(|_| DocumentError::StaleVersion)?;
            let version = apply(&mut self.editor, target.version, target.cell)?;
            self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
            self.set_cell_view(path, target.location);
            return Ok(true);
        }
        self.apply_to_table_cell(target, apply)
    }

    pub(crate) fn apply_local_trailing_title_row(&mut self, prepared: PreparedSimpleRow) -> Result<bool, DocumentError> {
        if !prepared.review.inserts_trailing_title() {
            return Err(DocumentError::InvalidRange);
        }
        // The first body row used for approval becomes the address of the
        // inserted title row. Start at byte zero of its empty paragraph.
        let cell = prepared.target.cell;
        let path = CellTablePath::new(cell.table, &[]).map_err(|_| DocumentError::InvalidRange)?;
        let changed = self.apply_agent_simple_row(prepared)?;
        if changed && self.editor.cell_paragraph(self.version, cell) == Ok("") {
            self.set_cell_view(path, CellViewLocation::Caret {
                cell: CellCoordinate { row: cell.row, column: cell.column }, paragraph: 0, byte: 0,
            });
        }
        Ok(changed)
    }

    pub(crate) fn prepare_agent_empty_row_delete(
        &self, tab: Option<crate::document_tabs::DocumentTabId>,
        repeated_workspace: Option<crate::window::window_agent_review::RepeatedRowWorkspace>,
        kind: crate::agent_review::agent_empty_row_delete::RowDeletion,
    )
        -> Result<PreparedEmptyRowDelete, crate::agent_review::AgentEditError>
    {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection, agent_empty_row_delete::EmptyRowDeleteReview};
        let target = self.single_table_cell_target().ok_or(AgentEditError::ProtectedRange)?;
        let name = target.file.as_deref().and_then(std::path::Path::file_name)
            .ok_or(AgentEditError::SourceUnavailable)?.to_string_lossy();
        let selection = Selection { version: target.version, page: target.page, cell: target.cell, format: self.preferred_format() };
        let (review, mut comparison) = EmptyRowDeleteReview::prepare(&self.editor, selection, kind)?;
        comparison.before = format!("{name}\r\n{}", comparison.before);
        Ok(PreparedEmptyRowDelete { tab, target, review, comparison, repeated_workspace })
    }

    pub(crate) fn apply_agent_empty_row_delete(&mut self, prepared: PreparedEmptyRowDelete) -> Result<bool, DocumentError> {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection};
        let page = prepared.target.page;
        let format = self.preferred_format();
        self.apply_to_table_cell(prepared.target, |editor, version, cell| {
            prepared.review.apply_approved(editor, Selection { version, page, cell, format }).map_err(|error| match error {
                AgentEditError::Engine(error) => error,
                _ => DocumentError::StaleVersion,
            })
        })
    }

    pub(crate) fn prepare_agent_empty_column_delete(&self, tab: Option<crate::document_tabs::DocumentTabId>)
        -> Result<PreparedEmptyColumnDelete, crate::agent_review::AgentEditError>
    {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection, agent_empty_column_delete::EmptyColumnDeleteReview};
        let target = self.single_table_cell_target().ok_or(AgentEditError::ProtectedRange)?;
        let name = target.file.as_deref().and_then(std::path::Path::file_name)
            .ok_or(AgentEditError::SourceUnavailable)?.to_string_lossy();
        let selection = Selection { version: target.version, page: target.page, cell: target.cell, format: self.preferred_format() };
        let (review, mut comparison) = EmptyColumnDeleteReview::prepare(&self.editor, selection)?;
        comparison.before = format!("{name}\r\n{}", comparison.before);
        Ok(PreparedEmptyColumnDelete { tab, target, review, comparison })
    }

    pub(crate) fn apply_agent_empty_column_delete(&mut self, prepared: PreparedEmptyColumnDelete) -> Result<bool, DocumentError> {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection};
        let page = prepared.target.page;
        let format = self.preferred_format();
        self.apply_to_table_cell(prepared.target, |editor, version, cell| {
            prepared.review.apply_approved(editor, Selection { version, page, cell, format }).map_err(|error| match error {
                AgentEditError::Engine(error) => error,
                _ => DocumentError::StaleVersion,
            })
        })
    }

    pub(crate) fn verify_agent_empty_column_delete(&self, prepared: &PreparedEmptyColumnDelete) -> Result<(), DocumentError> {
        use crate::agent_review::agent_cell_width::Selection;
        let target = &prepared.target;
        self.verify_table_cell_target(target)?;
        if prepared.review.is_reverse() {
            prepared.review.verify(&self.editor, Selection {
                version: target.version, page: target.page, cell: target.cell, format: self.preferred_format(),
            }).map_err(|_| DocumentError::StaleVersion)?;
        }
        Ok(())
    }

    pub(crate) fn prepare_agent_simple_column(&self, tab: Option<crate::document_tabs::DocumentTabId>)
        -> Result<PreparedSimpleColumn, crate::agent_review::AgentEditError>
    {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection, agent_simple_column::SimpleColumnReview};
        let merged = self.selected_merged_cell().is_some();
        let target = if merged {
            self.merged_table_cell_target().ok_or(AgentEditError::ProtectedRange)?
        } else {
            self.single_table_cell_target().ok_or(AgentEditError::ProtectedRange)?
        };
        let name = target.file.as_deref().and_then(std::path::Path::file_name)
            .ok_or(AgentEditError::SourceUnavailable)?.to_string_lossy();
        let selection = Selection { version: target.version, page: target.page, cell: target.cell, format: self.preferred_format() };
        let (review, mut comparison) = if merged {
            SimpleColumnReview::prepare_merged(&self.editor, selection)?
        } else {
            SimpleColumnReview::prepare(&self.editor, selection)?
        };
        comparison.before = format!("{name}\r\n{}", comparison.before);
        Ok(PreparedSimpleColumn { tab, target, review, comparison, merged })
    }

    pub(crate) fn verify_agent_simple_column(&self, prepared: &PreparedSimpleColumn) -> Result<(), DocumentError> {
        use crate::agent_review::agent_cell_width::Selection;
        let target = &prepared.target;
        if !prepared.merged {
            return self.verify_table_cell_target(target);
        }
        self.verify_merged_table_cell_target(target)?;
        prepared.review.verify(&self.editor, Selection {
            version: self.version, page: target.page, cell: target.cell, format: self.preferred_format(),
        }).map_err(|_| DocumentError::StaleVersion)
    }

    pub(crate) fn apply_agent_simple_column(&mut self, prepared: PreparedSimpleColumn) -> Result<bool, DocumentError> {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection};
        let page = prepared.target.page;
        let format = self.preferred_format();
        if prepared.merged {
            self.verify_agent_simple_column(&prepared)?;
            let target = prepared.target;
            let version = prepared.review.apply_approved(&mut self.editor, Selection {
                version: target.version, page, cell: target.cell, format,
            }).map_err(|error| match error {
                AgentEditError::Engine(error) => error,
                _ => DocumentError::StaleVersion,
            })?;
            self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: target.cell.table.anchor, byte: 0 } }));
            return Ok(true);
        }
        self.apply_to_table_cell(prepared.target, |editor, version, cell| {
            prepared.review.apply_approved(editor, Selection { version, page, cell, format }).map_err(|error| match error {
                AgentEditError::Engine(error) => error,
                _ => DocumentError::StaleVersion,
            })
        })
    }

    pub(crate) fn prepare_agent_cell_width(&self, width: PageLength) -> Result<
        (TableCellTarget, crate::agent_review::agent_cell_width::CellWidthReview, crate::agent_review::AgentReviewText),
        crate::agent_review::AgentEditError,
    > {
        use crate::agent_review::{AgentEditError, agent_cell_width::{CellWidthReview, Selection}};
        let target = self.single_table_cell_target().ok_or(AgentEditError::ProtectedRange)?;
        let name = target.file.as_deref().and_then(std::path::Path::file_name)
            .ok_or(AgentEditError::SourceUnavailable)?.to_string_lossy();
        let selection = Selection { version: target.version, page: target.page, cell: target.cell, format: self.preferred_format() };
        let (review, mut text) = CellWidthReview::prepare(&self.editor, selection, width)?;
        text.before = format!("{name}\r\n{}", text.before);
        text.after = format!("{name}\r\n{}", text.after);
        Ok((target, review, text))
    }

    pub(crate) fn apply_agent_cell_width(
        &mut self, target: TableCellTarget, review: crate::agent_review::agent_cell_width::ApprovedCellWidth,
    ) -> Result<bool, DocumentError> {
        use crate::agent_review::agent_cell_width::Selection;
        let page = target.page;
        let format = self.preferred_format();
        self.apply_to_table_cell(target, |editor, version, cell| {
            review.apply(editor, Selection { version, page, cell, format }).map_err(|error| match error {
                crate::agent_review::AgentEditError::Engine(error) => error,
                _ => DocumentError::StaleVersion,
            })
        })
    }

    pub(crate) fn prepare_agent_row_height(&self, height: PageLength) -> Result<
        (TableCellTarget, crate::agent_review::agent_row_height::RowHeightReview, crate::agent_review::AgentReviewText),
        crate::agent_review::AgentEditError,
    > {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection, agent_row_height::RowHeightReview};
        let target = self.single_table_cell_target().ok_or(AgentEditError::ProtectedRange)?;
        let name = target.file.as_deref().and_then(std::path::Path::file_name)
            .ok_or(AgentEditError::SourceUnavailable)?.to_string_lossy();
        let selection = Selection { version: target.version, page: target.page, cell: target.cell, format: self.preferred_format() };
        let (review, mut text) = RowHeightReview::prepare(&self.editor, selection, height)?;
        text.before = format!("{name}\r\n{}", text.before);
        text.after = format!("{name}\r\n{}", text.after);
        Ok((target, review, text))
    }

    pub(crate) fn verify_agent_row_height(
        &self, target: &TableCellTarget, review: &crate::agent_review::agent_row_height::RowHeightReview,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        use crate::agent_review::{agent_cell_width::Selection, document_error};
        self.verify_table_cell_target(target).map_err(document_error)?;
        review.verify(&self.editor, Selection {
            version: target.version, page: target.page, cell: target.cell, format: self.preferred_format(),
        })
    }

    pub(crate) fn verify_agent_cell_padding(
        &self, target: &TableCellTarget, review: &crate::agent_review::agent_cell_padding::CellPaddingReview,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        use crate::agent_review::{agent_cell_width::Selection, document_error};
        self.verify_table_cell_target(target).map_err(document_error)?;
        review.verify(&self.editor, Selection {
            version: target.version, page: target.page, cell: target.cell, format: self.preferred_format(),
        })
    }

    pub(crate) fn apply_agent_row_height(
        &mut self, target: TableCellTarget, review: crate::agent_review::agent_row_height::ApprovedRowHeight,
    ) -> Result<bool, DocumentError> {
        use crate::agent_review::agent_cell_width::Selection;
        let page = target.page;
        let format = self.preferred_format();
        self.apply_to_table_cell(target, |editor, version, cell| {
            review.apply(editor, Selection { version, page, cell, format }).map_err(|error| match error {
                crate::agent_review::AgentEditError::Engine(error) => error,
                _ => DocumentError::StaleVersion,
            })
        })
    }

    pub(crate) fn prepare_agent_cell_bold(&self, value: Option<jueony_editor_native::CellCharacterFormat>) -> Result<
        (TableCellTarget, crate::agent_review::agent_cell_bold::CellBoldReview, crate::agent_review::AgentReviewText),
        crate::agent_review::AgentEditError,
    > {
        use crate::agent_review::{AgentEditError, agent_cell_bold::CellBoldReview, agent_cell_width::Selection};
        let target = self.single_table_cell_target().ok_or(AgentEditError::ProtectedRange)?;
        let name = target.file.as_deref().and_then(std::path::Path::file_name)
            .ok_or(AgentEditError::SourceUnavailable)?.to_string_lossy();
        let selection = Selection { version: target.version, page: target.page, cell: target.cell, format: self.preferred_format() };
        let (review, mut comparison) = match value {
            Some(value) => CellBoldReview::prepare_change(&self.editor, selection, Some(value)),
            None => CellBoldReview::prepare(&self.editor, selection),
        }?;
        comparison.before = format!("{name}\r\n{}", comparison.before);
        comparison.after = format!("{name}\r\n{}", comparison.after);
        Ok((target, review, comparison))
    }

    pub(crate) fn verify_agent_cell_bold(
        &self, target: &TableCellTarget, review: &crate::agent_review::agent_cell_bold::CellBoldReview,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        use crate::agent_review::{agent_cell_width::Selection, document_error};
        self.verify_table_cell_target(target).map_err(document_error)?;
        review.verify(&self.editor, Selection {
            version: target.version, page: target.page, cell: target.cell, format: self.preferred_format(),
        })
    }

    pub(crate) fn apply_agent_cell_bold(
        &mut self, target: TableCellTarget, review: crate::agent_review::agent_cell_bold::CellBoldReview,
    ) -> Result<bool, DocumentError> {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection};
        let page = target.page;
        let format = self.preferred_format();
        self.apply_to_table_cell(target, |editor, version, cell| {
            review.apply_after_confirmation(true, editor, Selection { version, page, cell, format }).map_err(|error| match error {
                AgentEditError::Engine(error) => error,
                _ => DocumentError::StaleVersion,
            })
        })
    }

    pub(crate) fn prepare_agent_cell_fill(&self, color: Option<[u8; 3]>) -> Result<
        (TableCellTarget, crate::agent_review::agent_cell_fill::CellFillReview, crate::agent_review::AgentReviewText),
        crate::agent_review::AgentEditError,
    > {
        use crate::agent_review::{AgentEditError, agent_cell_fill::CellFillReview, agent_cell_width::Selection};
        let target = self.single_table_cell_target().ok_or(AgentEditError::ProtectedRange)?;
        let name = target.file.as_deref().and_then(std::path::Path::file_name)
            .ok_or(AgentEditError::SourceUnavailable)?.to_string_lossy();
        let selection = Selection { version: target.version, page: target.page, cell: target.cell, format: self.preferred_format() };
        let (review, mut comparison) = CellFillReview::prepare(&self.editor, selection, color)?;
        comparison.before = format!("{name}\r\n{}", comparison.before);
        comparison.after = format!("{name}\r\n{}", comparison.after);
        Ok((target, review, comparison))
    }

    pub(crate) fn verify_agent_cell_fill(
        &self, target: &TableCellTarget, review: &crate::agent_review::agent_cell_fill::CellFillReview,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        use crate::agent_review::{agent_cell_width::Selection, document_error};
        self.verify_table_cell_target(target).map_err(document_error)?;
        review.verify(&self.editor, Selection {
            version: target.version, page: target.page, cell: target.cell, format: self.preferred_format(),
        })
    }

    pub(crate) fn apply_agent_cell_fill(
        &mut self, target: TableCellTarget, review: crate::agent_review::agent_cell_fill::CellFillReview,
    ) -> Result<bool, DocumentError> {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection};
        let page = target.page;
        let format = self.preferred_format();
        self.apply_to_table_cell(target, |editor, version, cell| {
            review.apply_after_confirmation(true, editor, Selection { version, page, cell, format }).map_err(|error| match error {
                AgentEditError::Engine(error) => error,
                _ => DocumentError::StaleVersion,
            })
        })
    }

    pub(crate) fn prepare_agent_cell_vertical_alignment(&self, alignment: jueony_editor_native::CellVerticalAlignment) -> Result<
        (TableCellTarget, crate::agent_review::agent_cell_vertical_alignment::CellVerticalAlignmentReview, crate::agent_review::AgentReviewText),
        crate::agent_review::AgentEditError,
    > {
        use crate::agent_review::{AgentEditError, agent_cell_vertical_alignment::CellVerticalAlignmentReview, agent_cell_width::Selection};
        let target = self.single_table_cell_target().ok_or(AgentEditError::ProtectedRange)?;
        let name = target.file.as_deref().and_then(std::path::Path::file_name)
            .ok_or(AgentEditError::SourceUnavailable)?.to_string_lossy();
        let selection = Selection { version: target.version, page: target.page, cell: target.cell, format: self.preferred_format() };
        let (review, mut comparison) = CellVerticalAlignmentReview::prepare(&self.editor, selection, alignment)?;
        comparison.before = format!("{name}\r\n{}", comparison.before);
        comparison.after = format!("{name}\r\n{}", comparison.after);
        Ok((target, review, comparison))
    }

    pub(crate) fn verify_agent_cell_vertical_alignment(
        &self, target: &TableCellTarget, review: &crate::agent_review::agent_cell_vertical_alignment::CellVerticalAlignmentReview,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        use crate::agent_review::{agent_cell_width::Selection, document_error};
        self.verify_table_cell_target(target).map_err(document_error)?;
        review.verify(&self.editor, Selection {
            version: target.version, page: target.page, cell: target.cell, format: self.preferred_format(),
        })
    }

    pub(crate) fn apply_agent_cell_vertical_alignment(
        &mut self, target: TableCellTarget, review: crate::agent_review::agent_cell_vertical_alignment::CellVerticalAlignmentReview,
    ) -> Result<bool, DocumentError> {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection};
        let page = target.page;
        let format = self.preferred_format();
        self.apply_to_table_cell(target, |editor, version, cell| {
            review.apply_after_confirmation(true, editor, Selection { version, page, cell, format }).map_err(|error| match error {
                AgentEditError::Engine(error) => error,
                _ => DocumentError::StaleVersion,
            })
        })
    }

    pub(crate) fn prepare_agent_cell_alignment(&self, alignment: jueony_editor_native::ParagraphAlignment) -> Result<
        (TableCellTarget, crate::agent_review::agent_cell_alignment::CellAlignmentReview, crate::agent_review::AgentReviewText),
        crate::agent_review::AgentEditError,
    > {
        use crate::agent_review::{AgentEditError, agent_cell_alignment::CellAlignmentReview, agent_cell_width::Selection};
        let target = self.single_table_cell_target().ok_or(AgentEditError::ProtectedRange)?;
        let name = target.file.as_deref().and_then(std::path::Path::file_name)
            .ok_or(AgentEditError::SourceUnavailable)?.to_string_lossy();
        let selection = Selection { version: target.version, page: target.page, cell: target.cell, format: self.preferred_format() };
        let (review, mut comparison) = CellAlignmentReview::prepare(&self.editor, selection, alignment)?;
        comparison.before = format!("{name}\r\n{}", comparison.before);
        comparison.after = format!("{name}\r\n{}", comparison.after);
        Ok((target, review, comparison))
    }

    pub(crate) fn verify_agent_cell_alignment(
        &self, target: &TableCellTarget, review: &crate::agent_review::agent_cell_alignment::CellAlignmentReview,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        use crate::agent_review::{agent_cell_width::Selection, document_error};
        self.verify_table_cell_target(target).map_err(document_error)?;
        review.verify(&self.editor, Selection {
            version: target.version, page: target.page, cell: target.cell, format: self.preferred_format(),
        })
    }

    pub(crate) fn apply_agent_cell_alignment(
        &mut self, target: TableCellTarget, review: crate::agent_review::agent_cell_alignment::CellAlignmentReview,
    ) -> Result<bool, DocumentError> {
        use crate::agent_review::{AgentEditError, agent_cell_width::Selection};
        let page = target.page;
        let format = self.preferred_format();
        self.apply_to_table_cell(target, |editor, version, cell| {
            review.apply_after_confirmation(true, editor, Selection { version, page, cell, format }).map_err(|error| match error {
                AgentEditError::Engine(error) => error,
                _ => DocumentError::StaleVersion,
            })
        })
    }

    pub(crate) fn prepare_cell_alignment_recording(
        &self, alignment: jueony_editor_native::ParagraphAlignment,
        saved: Option<&jueony_editor_native::macro_replay::DocumentMacro>,
    ) -> Result<(
        TableCellTarget,
        crate::agent_review::agent_cell_alignment::CellAlignmentReview,
        crate::agent_review::AgentReviewText,
        jueony_editor_native::macro_replay::CellAlignmentProposal,
    ), crate::agent_review::AgentEditError> {
        use crate::agent_review::AgentEditError;
        let (target, review, comparison) =
            self.prepare_agent_cell_alignment(alignment)?;
        let proposal = jueony_editor_native::macro_replay::CellAlignmentProposal::preview_alignment(
            &self.editor, target.version, target.cell, self.preferred_format(), alignment, saved,
        ).map_err(|_| AgentEditError::ProtectedRange)?;
        Ok((target, review, comparison, proposal))
    }

    pub(crate) fn apply_cell_alignment_recording(
        &mut self, target: TableCellTarget,
        review: crate::agent_review::agent_cell_alignment::CellAlignmentReview,
        proposal: jueony_editor_native::macro_replay::CellAlignmentProposal,
        publish: Option<impl FnOnce(&jueony_editor_native::macro_replay::DocumentMacro)
            -> Result<(), jueony_editor_native::macro_store::MacroStoreError>>,
    ) -> Result<bool, DocumentError> {
        self.verify_agent_cell_alignment(&target, &review).map_err(|_| DocumentError::StaleVersion)?;
        let format = self.preferred_format();
        self.apply_to_table_cell(target, |editor, version, cell| {
            proposal.apply_confirmed(editor, version, cell, format, publish)
                .map_err(|_| DocumentError::StaleVersion)?
                .map_err(|_| DocumentError::Unsupported)
        })
    }

    pub(crate) fn prepare_agent_cell_padding(&self, units: [i16; 4]) -> Result<
        (TableCellTarget, crate::agent_review::agent_cell_padding::CellPaddingReview, crate::agent_review::AgentReviewText),
        crate::agent_review::AgentEditError,
    > {
        self.prepare_agent_cell_padding_change(Some(units))
    }

    /// G045: an Agent review that returns the selected cell to the table default margins.
    pub(crate) fn prepare_agent_cell_padding_reset(&self) -> Result<
        (TableCellTarget, crate::agent_review::agent_cell_padding::CellPaddingReview, crate::agent_review::AgentReviewText),
        crate::agent_review::AgentEditError,
    > {
        self.prepare_agent_cell_padding_change(None)
    }

    fn prepare_agent_cell_padding_change(&self, units: Option<[i16; 4]>) -> Result<
        (TableCellTarget, crate::agent_review::agent_cell_padding::CellPaddingReview, crate::agent_review::AgentReviewText),
        crate::agent_review::AgentEditError,
    > {
        use crate::agent_review::{AgentEditError, agent_cell_padding::CellPaddingReview, agent_cell_width::Selection};
        let target = self.single_table_cell_target().ok_or(AgentEditError::ProtectedRange)?;
        let name = target.file.as_deref().and_then(std::path::Path::file_name)
            .ok_or(AgentEditError::SourceUnavailable)?.to_string_lossy();
        let selection = Selection { version: target.version, page: target.page, cell: target.cell, format: self.preferred_format() };
        let (review, mut text) = match units {
            Some(units) => CellPaddingReview::prepare(&self.editor, selection, units)?,
            None => CellPaddingReview::prepare_reset(&self.editor, selection)?,
        };
        text.before = format!("{name}\r\n{}", text.before);
        text.after = format!("{name}\r\n{}", text.after);
        Ok((target, review, text))
    }

    pub(crate) fn apply_agent_cell_padding(
        &mut self, target: TableCellTarget, review: crate::agent_review::agent_cell_padding::ApprovedCellPadding,
    ) -> Result<bool, DocumentError> {
        use crate::agent_review::agent_cell_width::Selection;
        let page = target.page;
        let format = self.preferred_format();
        self.apply_to_table_cell(target, |editor, version, cell| {
            review.apply(editor, Selection { version, page, cell, format }).map_err(|error| match error {
                crate::agent_review::AgentEditError::Engine(error) => error,
                _ => DocumentError::StaleVersion,
            })
        })
    }

    pub(crate) fn merged_paragraph_target(&self) -> Option<MergedParagraphTarget> {
        Some(MergedParagraphTarget {
            editor: self.editor.review_identity(),
            version: self.version,
            page: self.page()?.index,
            selection: self.selected_merged_cell()?,
        })
    }

    fn verify_merged_paragraph_target(&self, target: &MergedParagraphTarget) -> Result<(), DocumentError> {
        if !Arc::ptr_eq(&self.editor.review_identity(), &target.editor)
            || self.version != target.version || self.page().map(|page| page.index) != Some(target.page)
            || self.selected_merged_cell() != Some(target.selection)
        {
            return Err(DocumentError::StaleVersion);
        }
        Ok(())
    }

    pub(crate) fn merged_paragraph_original(&self, target: &MergedParagraphTarget, paragraph: usize) -> Result<&str, DocumentError> {
        self.verify_merged_paragraph_target(target)?;
        self.editor.merged_primary_paragraph(self.version, CellParagraph { paragraph, ..target.selection })
    }

    pub(crate) fn capture_agent_field_tail(
        &self, target: &MergedParagraphTarget, paragraph: usize, selected: &str,
    ) -> Result<crate::agent_review::ReplacePrimaryTarget, crate::agent_review::AgentEditError> {
        use crate::agent_review::{AgentEditError, ReplacePrimaryTarget};
        self.verify_merged_paragraph_target(target).map_err(|_| AgentEditError::ChangedContext)?;
        ReplacePrimaryTarget::capture_field_tail(&self.editor, self.version, target.page, target.selection,
            self.preferred_format(), paragraph, selected)
    }

    pub(crate) fn apply_merged_paragraph(
        &mut self, target: &MergedParagraphTarget, paragraph: usize, original: &str, replacement: &str,
    ) -> Result<bool, DocumentError> {
        self.verify_merged_paragraph_target(target)?;
        if original == replacement {
            return Ok(false);
        }
        // Hold the verified binding through the in-memory edit so a late
        // replacement or write lock cannot invalidate the reviewed source.
        let _source = if self.file_path().is_some() {
            let source = self.editor.hold_verified_source(self.version).map_err(|_| DocumentError::StaleVersion)?;
            if source.metadata().map_err(|_| DocumentError::StaleVersion)?.permissions().readonly() {
                return Err(DocumentError::ProtectedDocument);
            }
            Some(source)
        } else { None };
        let cell = CellParagraph { paragraph, ..target.selection };
        let version = self.editor.replace_merged_primary_paragraph(self.version, cell, original, replacement)?;
        let caret = TextPosition { paragraph: cell.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        self.merged_cell = Some((version, target.selection));
        Ok(true)
    }

    pub(crate) fn review_local_merged_field_text(
        &self, target: &MergedParagraphTarget, captured: crate::agent_review::ReplacePrimaryTarget, replacement: String,
    ) -> Result<(crate::agent_review::ReplacePrimaryReview, crate::agent_review::AgentReviewText), crate::agent_review::AgentEditError> {
        use crate::agent_review::{AgentEditError, ReplacePrimaryCall};
        self.verify_merged_paragraph_target(target).map_err(|_| AgentEditError::ChangedContext)?;
        let format = self.preferred_format();
        let (review, comparison) = captured.propose(&self.editor, target.version, target.page, Some(target.selection), format,
            &[ReplacePrimaryCall { slot: 0, replacement }])?;
        review.preflight(&self.editor, target.version, target.page, target.selection, format)?;
        Ok((review, comparison))
    }

    pub(crate) fn apply_local_merged_field_text(
        &mut self, target: &MergedParagraphTarget, reviewed: crate::agent_review::ReplacePrimaryReview,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        use crate::agent_review::AgentEditError;
        self.verify_merged_paragraph_target(target).map_err(|_| AgentEditError::ChangedContext)?;
        let format = self.preferred_format();
        let version = reviewed.approve().apply(&mut self.editor, target.version, target.page, target.selection, format)?;
        let caret = TextPosition { paragraph: target.selection.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        self.merged_cell = Some((version, target.selection));
        Ok(())
    }

    fn deletable_table_cell(&self, by_row: bool) -> Option<CellParagraph> {
        let cell = self.single_table_cell_target()?.cell;
        self.editor.can_delete_table_strip(self.version, cell, by_row).then_some(cell)
    }

    pub(crate) fn can_delete_table_strip(&self, by_row: bool) -> bool {
        self.deletable_table_cell(by_row).is_some() || self.table_op_target().is_some()
    }

    pub(crate) fn delete_table_strip(&mut self, by_row: bool) {
        let Some(source) = self.deletable_table_cell(by_row) else {
            // A block, merged cells, or a table inside a cell.
            return match self.delete_table_strips(by_row) {
                Ok(()) => self.show_notice(if by_row { "선택한 행을 삭제했습니다." } else { "선택한 열을 삭제했습니다." }),
                Err(_) => self.show_notice("이 표에서 선택한 행 또는 열을 삭제할 수 없습니다."),
            };
        };
        if !by_row && !matches!(self.view_source(), Ok(_) | Err(FileError::NoFileBinding)) {
            return self.show_notice("디스크의 원본 파일이 바뀌어 열을 삭제하지 않았습니다.");
        }
        let Ok((version, dimensions)) = self.editor.delete_table_strip(self.version, source, by_row) else {
            return self.show_notice("이 표에서 선택한 행 또는 열을 삭제할 수 없습니다.");
        };
        let paragraph = CellParagraph {
            row: source.row.min(dimensions.rows - 1),
            column: source.column.min(dimensions.columns - 1),
            ..source
        };
        let notice = if by_row { "선택한 행을 삭제했습니다." } else { "선택한 열을 삭제했습니다." };
        self.finish_table_structure(version, CellTextPosition { paragraph, byte: 0 }, notice);
    }

    pub(crate) fn capture_agent_join_tables(&self, tab: Option<u64>) -> Result<crate::agent_review::JoinTablesTarget, AgentEditError> {
        let (target, next) = self.next_table_join_target().ok_or(AgentEditError::ProtectedRange)?;
        crate::agent_review::JoinTablesTarget::capture(&self.editor, agent_join_context(&target, next, self.preferred_format(), tab))
    }

    pub(crate) fn check_agent_join_tables(&self, tab: Option<u64>, sealed: &crate::agent_review::JoinTablesTarget) -> Result<(), AgentEditError> {
        let (target, next) = self.next_table_join_target().ok_or(AgentEditError::ChangedContext)?;
        sealed.verify(&self.editor, agent_join_context(&target, next, self.preferred_format(), tab))
    }

    pub(crate) fn propose_agent_join_tables(
        &self, sealed: crate::agent_review::JoinTablesTarget, tab: Option<u64>,
    ) -> Result<(crate::agent_review::JoinTablesReview, crate::agent_review::AgentReviewText), AgentEditError> {
        let (target, next) = self.next_table_join_target().ok_or(AgentEditError::ChangedContext)?;
        sealed.propose(&self.editor, agent_join_context(&target, next, self.preferred_format(), tab))
    }

    pub(crate) fn apply_agent_join_tables(&mut self, review: crate::agent_review::ApprovedJoinTables, tab: Option<u64>) -> Result<(), AgentEditError> {
        let (target, next) = self.next_table_join_target().ok_or(AgentEditError::ChangedContext)?;
        review.checked_target(&self.editor, agent_join_context(&target, next, self.preferred_format(), tab))?;
        self.join_selected_with_next(target, next).map_err(AgentEditError::Engine)
    }

    pub(crate) fn next_table_join_target(&self) -> Option<(TableCellTarget, TableAddress)> {
        let target = self.single_table_cell_target()?;
        let front = target.cell.table;
        // 표 나누기 leaves the second table in the next paragraph (Hangul, and Jueony since 12-17); older
        // Jueony files have an empty paragraph between.
        [1, 2].into_iter().find_map(|apart| {
            let anchor = Paragraph { index: front.anchor.index.checked_add(apart)?, ..front.anchor };
            let tables = self.editor.tables(self.version, anchor).ok()?;
            let [rear] = tables.as_slice() else { return None };
            self.editor.can_join_table_with_next(self.version, front, *rear).then_some(*rear)
        }).map(|rear| (target, rear))
    }

    pub(crate) fn join_selected_with_next(&mut self, target: TableCellTarget, rear: TableAddress) -> Result<(), DocumentError> {
        self.verify_table_cell_target(&target)?;
        let version = self.editor.join_table_with_next(target.version, target.cell.table, rear)?;
        self.finish_table_structure(version, CellTextPosition { paragraph: target.cell, byte: 0 }, "다음 표를 붙였습니다.");
        Ok(())
    }

    pub(crate) fn table_row_split_target(&self) -> Option<TableCellTarget> {
        self.row_split_target()
    }

    pub(crate) fn manual_table_row_split_target(&self) -> Option<ManualRowSplitTarget> {
        if let Some(target) = self.body_row_split_target() {
            return Some(ManualRowSplitTarget::Ordinary(target));
        }
        if let Some(target) = self.nested_row_split_target() {
            return Some(target);
        }
        let cell = self.selected_merged_cell()?;
        let page = self.page()?;
        let [region] = page.merged_cells.as_slice() else { return None; };
        if !matches!(self.preferred_format(), DocumentFormat::Hwp | DocumentFormat::Hwpx)
            || (cell.row, cell.column, cell.paragraph) != (1, 0, 0)
            || (region.table, region.row, region.column) != (cell.table, cell.row, cell.column)
            || page.tables.len() != 1 || page.table_cells.len() != 2
            || ![0, 1].into_iter().all(|column| page.table_cells.iter().any(|other| {
                (other.table, other.row, other.column) == (cell.table, 0, column)
            }))
        {
            return None;
        }
        Some(ManualRowSplitTarget::Merged {
            editor: self.editor.review_identity(), version: self.version, page: page.index, region: *region,
        })
    }

    /// The cell 표 나누기 (Ctrl+N,A) splits above: Hangul 2024 splits a body table of any size, on
    /// one page or over pages, at the caret's row, and refuses the first row (12-17). The engine
    /// refuses what it cannot split as Hangul does (a cell merged down across the row).
    fn body_row_split_target(&self) -> Option<TableCellTarget> {
        let target = self.single_table_cell_target()?;
        (matches!(self.preferred_format(), DocumentFormat::Hwp | DocumentFormat::Hwpx) && target.cell.row >= 1)
            .then_some(target)
    }

    /// The caret row of a table in a body table's cell (or deeper), from its second row: Hangul 2024
    /// splits such a table into the next cell paragraph (12-17; two levels deep 12-18). The engine
    /// refuses the rest.
    fn nested_row_split_target(&self) -> Option<ManualRowSplitTarget> {
        let (path, location) = self.cell_view_location()?;
        let coordinate = match location {
            CellViewLocation::Caret { cell, .. } => cell,
            CellViewLocation::Block { anchor, focus } if anchor == focus => focus,
            _ => return None,
        };
        (!path.owners().is_empty() && coordinate.row >= 1
            && matches!(self.preferred_format(), DocumentFormat::Hwp | DocumentFormat::Hwpx))
            .then(|| ManualRowSplitTarget::Nested { version: self.version, path, row: coordinate.row })
    }

    fn row_split_target(&self) -> Option<TableCellTarget> {
        let target = self.single_table_cell_target()?;
        let page = self.page()?;
        // The model's 표 나누기 stays with one-page 2×2 tables; the engine now splits any table.
        if !matches!(self.preferred_format(), DocumentFormat::Hwp | DocumentFormat::Hwpx) || target.cell.row != 1
            || page.tables.len() != 1 || self.page_count() != Ok(1)
        {
            return None;
        }
        let has_cells = |coordinates: &[(u16, u16)]| {
            page.table_cells.len() == coordinates.len() && coordinates.iter().all(|&(row, column)| {
                page.table_cells.iter().any(|cell| cell.table == target.cell.table && cell.row == row && cell.column == column)
            })
        };
        match page.merged_cells.as_slice() {
            [] if has_cells(&[(0, 0), (0, 1), (1, 0), (1, 1)]) => Some(target),
            [merged] if merged.table == target.cell.table
                && (merged.row, merged.column) == (0, 0) && has_cells(&[(1, 0), (1, 1)]) =>
                Some(target),
            _ => None,
        }
    }

    pub(crate) fn split_selected_table_at_row(&mut self, target: TableCellTarget) -> Result<(), DocumentError> {
        self.verify_table_cell_target(&target)?;
        let (version, table) = self.editor.split_table_at_row(target.version, target.cell.table, target.cell.row)?;
        // Hangul 2024 leaves the caret in the first cell of the second table (12-17).
        let paragraph = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        self.finish_table_structure(version, CellTextPosition { paragraph, byte: 0 }, "표를 두 개로 나눴습니다.");
        Ok(())
    }

    pub(crate) fn split_manually_selected_table_at_row(&mut self, target: ManualRowSplitTarget) -> Result<(), DocumentError> {
        match target {
            ManualRowSplitTarget::Ordinary(target) => self.split_selected_table_at_row(target),
            ManualRowSplitTarget::Merged { editor, version, page, region } => {
                if !matches!(self.manual_table_row_split_target(),
                    Some(ManualRowSplitTarget::Merged { editor: current, version: shown, page: index, region: cell })
                        if Arc::ptr_eq(&editor, &current) && version == shown && page == index && region == cell)
                {
                    return Err(DocumentError::StaleVersion);
                }
                let (version, table) = self.editor.split_table_at_row(version, region.table, region.row)?;
                let caret = TextPosition { paragraph: table.anchor, byte: 0 };
                self.apply_edit(Ok(EditReceipt { version, caret }));
                if self.page().is_some_and(|page| page.merged_cells.iter().any(|cell| {
                    (cell.table, cell.row, cell.column) == (table, 0, 0)
                })) {
                    self.merged_cell = Some((version, CellParagraph { table, row: 0, column: 0, paragraph: 0 }));
                }
                self.show_notice("표를 두 개로 나눴습니다.");
                Ok(())
            }
            ManualRowSplitTarget::Nested { version, path, row } => {
                if version != self.version || self.nested_row_split_target().is_none_or(|current| {
                    !matches!(current, ManualRowSplitTarget::Nested { path: shown, row: at, .. } if shown == path && at == row)
                }) {
                    return Err(DocumentError::StaleVersion);
                }
                let path = match path.owners() {
                    [owner] => {
                        let holder = CellParagraph {
                            table: path.root(), row: owner.cell.row, column: owner.cell.column, paragraph: owner.paragraph as usize,
                        };
                        let (version, rear) = self.editor.split_nested_table_at_row(version, holder, owner.control as usize, row)?;
                        self.cancel_pending_input();
                        self.version = version;
                        // Hangul 2024 leaves the caret in the first cell of the second table (12-17).
                        let owner = jueony_editor_native::view_preferences::NestedTableOwner {
                            cell: CellCoordinate { row: rear.row, column: rear.column },
                            paragraph: u32::try_from(rear.paragraph).map_err(|_| DocumentError::InvalidRange)?,
                            control: 0,
                        };
                        CellTablePath::new(rear.table, &[owner]).map_err(|_| DocumentError::InvalidRange)?
                    }
                    [.., last] => {
                        // A table two or more levels deep (Hangul 2024, 12-18).
                        let (holder, control) = nested_split_holder(&path);
                        let (version, _) = self.editor.split_table_in_nested_cell(version, &holder, control, row)?;
                        self.cancel_pending_input();
                        self.version = version;
                        let mut owners = path.owners().to_vec();
                        let next = owners.len() - 1;
                        owners[next] = jueony_editor_native::view_preferences::NestedTableOwner {
                            paragraph: last.paragraph.checked_add(1).ok_or(DocumentError::InvalidRange)?, control: 0, ..*last
                        };
                        CellTablePath::new(path.root(), &owners).map_err(|_| DocumentError::InvalidRange)?
                    }
                    [] => return Err(DocumentError::InvalidRange),
                };
                let (version, anchor) = (self.version, path.root().anchor);
                let first = CellViewLocation::Caret { cell: CellCoordinate { row: 0, column: 0 }, paragraph: 0, byte: 0 };
                if self.set_cell_view(path, first).is_none() {
                    self.cell_focus = None;
                    self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: anchor, byte: 0 } }));
                }
                self.show_notice("표를 두 개로 나눴습니다.");
                Ok(())
            }
        }
    }

    pub(crate) fn single_table_cell_target(&self) -> Option<TableCellTarget> {
        let (path, location) = self.cell_view_location()?;
        let page = self.page()?.index;
        if !path.owners().is_empty() {
            return None;
        }
        let coordinate = match location {
            CellViewLocation::Caret { cell, .. } => cell,
            CellViewLocation::Block { anchor, focus } if anchor == focus => focus,
            _ => return None,
        };
        if let Some(focus) = self.cell_focus {
            if self.editor.cell_caret_rect(self.version, focus.caret).ok()?.page_index != page {
                return None;
            }
        }
        let cell = CellParagraph { table: path.root(), row: coordinate.row, column: coordinate.column, paragraph: 0 };
        Some(self.capture_table_cell_target(page, cell, location))
    }

    pub(crate) fn editable_cell_margin_target(&self) -> Option<CellMarginTarget> {
        if let Some(focus) = self.cell_focus {
            let primary = self.single_table_cell_target()?;
            return (focus.caret.paragraph == primary.cell).then_some(CellMarginTarget { primary, adjacent: None });
        }
        let view = self.active_cell_view()?;
        let selection = self.table_fill_selection(1)?;
        let peer = CellParagraph { row: selection.through.0, column: selection.through.1, ..selection.first };
        if view.block.len() != 2 || selection.first.row.abs_diff(peer.row) > 1 || selection.first.column.abs_diff(peer.column) > 1 {
            return None;
        }
        let page = self.page()?;
        if [selection.first, peer].iter().any(|cell| {
            page.table_cells.iter().filter(|region| {
                (region.table, region.row, region.column) == (cell.table, cell.row, cell.column)
            }).count() != 1
        }) {
            return None;
        }
        let primary = self.capture_table_cell_target(selection.page, selection.first, view.location);
        Some(CellMarginTarget { primary, adjacent: Some(peer) })
    }

    pub(crate) fn adjust_cell_paragraph_measure(
        &mut self, target: CellMarginTarget, left: i32, right: i32, indent: i32,
    ) -> Result<bool, DocumentError> {
        if let Some(peer) = target.adjacent {
            if indent != 0 { return Err(DocumentError::Unsupported); }
            return self.apply_to_table_cell(target.primary, |editor, version, cell| {
                editor.adjust_adjacent_cell_paragraph_margins(version, [cell, peer], left, right)
            });
        }
        const LIMIT: i32 = 999 * 200;
        let measure = |value: i32, delta, minimum| {
            (minimum..=LIMIT).contains(&value).then(|| value.saturating_add(delta).clamp(minimum, LIMIT))
                .ok_or(DocumentError::Unsupported)
        };
        self.apply_to_table_cell(target.primary, |editor, version, cell| {
            let geometry = editor.cell_paragraph_geometry(version, cell)?;
            if indent != 0 {
                let indent = measure(geometry.indent, indent, -LIMIT)?;
                return editor.set_cell_paragraph_indent(version, cell, indent);
            }
            let left = measure(geometry.margin_left, left, 0)?;
            let right = measure(geometry.margin_right, right, 0)?;
            editor.set_cell_paragraph_margins(version, cell, left, right)
        })
    }

    /// 셀 캐럿이 있는 셀 문단의 정렬(N021 표 셀의 Ctrl+Shift+L·C, 편집 › 문단 정렬).
    /// 셀 블록 두 칸 대상은 받지 않는다. 래퍼는 왼쪽·가운데·오른쪽만 셀에 적용한다.
    pub(crate) fn align_cell_paragraph(
        &mut self, target: CellMarginTarget, alignment: jueony_editor_native::ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        if target.adjacent.is_some() || self.cell_focus.is_none() {
            return Err(DocumentError::Unsupported);
        }
        self.apply_to_table_cell(target.primary, |editor, version, cell| editor.set_cell_alignment(version, cell, alignment))
    }

    #[cfg(all(test, feature = "model-loopback-tests"))]
    pub(crate) fn test_single_table_cell_owner(&self) -> Option<(u32, CellParagraph)> {
        self.single_table_cell_target().map(|target| (target.page, target.cell))
    }

    fn capture_table_cell_target(&self, page: u32, cell: CellParagraph, location: CellViewLocation) -> TableCellTarget {
        TableCellTarget {
            editor: self.editor.review_identity(),
            version: self.version,
            file: self.file.clone(),
            page,
            cell,
            location,
            text_focus: self.cell_focus,
        }
    }

    fn merged_table_cell_target(&self) -> Option<TableCellTarget> {
        let cell = self.selected_merged_cell()?;
        let page = self.page()?.index;
        let coordinate = CellCoordinate { row: cell.row, column: cell.column };
        Some(self.capture_table_cell_target(page, cell, CellViewLocation::Block { anchor: coordinate, focus: coordinate }))
    }

    fn verify_merged_table_cell_target(&self, target: &TableCellTarget) -> Result<(), DocumentError> {
        if !Arc::ptr_eq(&self.editor.review_identity(), &target.editor)
            || self.version != target.version || self.file != target.file
            || self.selected_merged_cell() != Some(target.cell)
            || self.page().map(|page| page.index) != Some(target.page)
        {
            return Err(DocumentError::StaleVersion);
        }
        Ok(())
    }

    pub(crate) fn direct_cell_block_for_size_shortcut(&self) -> bool {
        self.cell_view_location().is_some_and(|(path, location)| {
            path.owners().is_empty() && matches!(location, CellViewLocation::Block { .. })
        })
    }

    pub(crate) fn equal_columns_target(&self) -> Option<(TableCellTarget, u16, (u16, u16))> {
        self.equal_table_sizes_target(false)
    }

    pub(crate) fn equal_rows_target(&self) -> Option<(TableCellTarget, u16, (u16, u16))> {
        self.equal_table_sizes_target(true)
    }

    fn equal_table_sizes_target(&self, by_rows: bool) -> Option<(TableCellTarget, u16, (u16, u16))> {
        let (path, location) = self.cell_view_location()?;
        let CellViewLocation::Block { anchor, focus } = location else { return None; };
        let rows = (anchor.row.min(focus.row), anchor.row.max(focus.row));
        let columns = (anchor.column.min(focus.column), anchor.column.max(focus.column));
        let (cross, band) = if by_rows { (columns, rows) } else { (rows, columns) };
        if !path.owners().is_empty() || cross.0 != 0 || band.0 == band.1 {
            return None;
        }
        let count = cross.1.checked_add(1)?;
        let cell = CellParagraph { table: path.root(), row: rows.0, column: columns.0, paragraph: 0 };
        let pending = if by_rows {
            self.editor.equal_rows_pending(self.version, cell.table, count, band)
        } else {
            self.editor.equal_columns_pending(self.version, cell.table, count, band)
        };
        if !pending.ok()? {
            return None;
        }
        Some((self.capture_table_cell_target(self.page()?.index, cell, location), count, band))
    }

    /// 자릿점 넣기·빼기 (Hangul's 1,000 단위 구분 쉼표) work on an F5 block of a top-level table:
    /// the block's rows and columns. Hangul does nothing with only a caret or a text selection.
    pub(crate) fn thousands_separator_target(&self) -> Option<(TableCellTarget, (u16, u16), (u16, u16))> {
        let (path, location) = self.cell_view_location()?;
        let CellViewLocation::Block { anchor, focus } = location else { return None; };
        if !path.owners().is_empty() {
            return None;
        }
        let rows = (anchor.row.min(focus.row), anchor.row.max(focus.row));
        let columns = (anchor.column.min(focus.column), anchor.column.max(focus.column));
        let cell = CellParagraph { table: path.root(), row: rows.0, column: columns.0, paragraph: 0 };
        Some((self.capture_table_cell_target(self.page()?.index, cell, location), rows, columns))
    }

    /// Inserts (`insert`) or removes thousands separators in the block's cells as one edit, and
    /// keeps the block. Ok(false) when no number changed.
    pub(crate) fn apply_thousands_separators(
        &mut self, (target, rows, columns): (TableCellTarget, (u16, u16), (u16, u16)), insert: bool,
    ) -> Result<bool, DocumentError> {
        self.apply_to_table_cell(target, |editor, version, cell| {
            let edit = TableValueEdit::ThousandsSeparators { table: cell.table, rows, columns, insert };
            Ok(editor.edit_table_values(version, edit)?.version)
        })
    }

    pub(crate) fn apply_equal_columns(
        &mut self, (target, rows, columns): (TableCellTarget, u16, (u16, u16)),
    ) -> Result<bool, DocumentError> {
        self.apply_table_geometry(target, |editor, version, cell| editor.equalize_columns(version, cell.table, rows, columns))
    }

    pub(crate) fn apply_equal_rows(
        &mut self, (target, columns, rows): (TableCellTarget, u16, (u16, u16)),
    ) -> Result<bool, DocumentError> {
        self.apply_table_geometry(target, |editor, version, cell| editor.equalize_rows(version, cell.table, columns, rows))
    }

    pub(crate) fn table_cell_size_target(&self) -> Option<(TableCellTarget, (PageLength, PageLength))> {
        let target = self.single_table_cell_target()?;
        let size = self.editor.table_cell_size(self.version, target.cell).ok()?;
        Some((target, size))
    }

    pub(crate) fn table_cell_context_center(&self) -> Option<(f64, f64)> {
        let target = self.single_table_cell_target()?;
        let owner = (target.cell.table, target.cell.row, target.cell.column);
        let mut regions = self.page()?.table_cells.iter().filter(|region| {
            (region.table, region.row, region.column) == owner
        });
        let bounds = regions.next()?.bounds;
        if regions.next().is_some() || bounds.width <= 0.0 || bounds.height <= 0.0 {
            return None;
        }
        Some((bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0))
    }

    pub(crate) fn table_cell_size_context_target(&self, x: f64, y: f64) -> Option<(TableCellTarget, (PageLength, PageLength))> {
        if self.has_read_only_body_span() || self.has_read_only_direct_objects() {
            return None;
        }
        let (target, size) = self.table_cell_size_target()?;
        let page = self.page()?;
        let hits = |bounds: jueony_editor_native::PageRect| {
            x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
        };
        let mut regions = page.table_cells.iter().filter(|region| hits(region.bounds));
        let region = regions.next()?;
        let owner = (target.cell.table, target.cell.row, target.cell.column);
        if (region.table, region.row, region.column) != owner || regions.next().is_some()
            || page.merged_cell_at(x, y).is_some()
            || page.equation_at(x, y).is_some()
            || page.pictures.iter().any(|picture| hits(picture.bounds))
            || page.text_boxes.iter().any(|text_box| hits(text_box.bounds))
            || page.basic_rectangle.is_some_and(|rectangle| rectangle.hits(x, y))
            || self.nested_cell_hit(x, y).is_some_and(|(path, ..)| !path.owners().is_empty())
        {
            return None;
        }
        Some((target, size))
    }

    pub(crate) fn table_outer_margin_target(&self) -> Option<(TableCellTarget, [i16; 4])> {
        let target = self.single_table_cell_target()?;
        let margin = self.editor.table_outer_margin(self.version, target.cell.table).ok()?;
        Some((target, margin))
    }

    pub(crate) fn apply_table_outer_margin(
        &mut self, target: TableCellTarget, margin: [i16; 4],
    ) -> Result<bool, DocumentError> {
        self.apply_table_geometry(target, |editor, version, cell| editor.set_table_outer_margin(version, cell.table, margin))
    }

    /// 표마당: gives the whole table of `target` a look.
    pub(crate) fn apply_table_look(&mut self, target: TableCellTarget, look: [Option<[u8; 3]>; 4]) -> Result<bool, DocumentError> {
        self.apply_table_geometry(target, |editor, version, cell| editor.set_table_look(version, cell.table, look))
    }

    pub(crate) fn table_default_padding_target(&self) -> Option<(TableCellTarget, [i16; 4])> {
        let target = self.single_table_cell_target()?;
        let padding = self.editor.table_default_padding(self.version, target.cell.table).ok()?;
        Some((target, padding))
    }

    pub(crate) fn table_cell_padding_target(&self) -> Option<(TableCellTarget, jueony_editor_native::CellPadding)> {
        let target = self.single_table_cell_target()?;
        let padding = self.editor.table_cell_padding(self.version, target.cell).ok()?;
        Some((target, padding))
    }

    pub(crate) fn apply_table_cell_size(
        &mut self, target: TableCellTarget, size: (PageLength, PageLength),
    ) -> Result<bool, DocumentError> {
        self.apply_table_geometry(target, |editor, version, cell| editor.set_table_cell_size(version, cell, size))
    }

    pub(crate) fn apply_table_cell_padding(
        &mut self, target: TableCellTarget, padding: Option<[i16; 4]>,
    ) -> Result<bool, DocumentError> {
        self.apply_table_geometry(target, |editor, version, cell| editor.set_table_cell_padding(version, cell, padding))
    }

    pub(crate) fn apply_table_default_padding(
        &mut self, target: TableCellTarget, padding: [i16; 4],
    ) -> Result<bool, DocumentError> {
        self.apply_table_geometry(target, |editor, version, cell| editor.set_table_default_padding(version, cell.table, padding))
    }

    fn apply_table_geometry(
        &mut self, target: TableCellTarget,
        edit: impl FnOnce(&mut jueony_editor_native::Jueony, DocumentVersion, CellParagraph) -> Result<DocumentVersion, DocumentError>,
    ) -> Result<bool, DocumentError> {
        self.apply_to_table_cell(target, |editor, version, cell| {
            crate::agent_review::verify_bound_source(editor, version).map_err(|_| DocumentError::StaleVersion)?;
            edit(editor, version, cell)
        })
    }

    pub(crate) fn verify_table_cell_target(&self, target: &TableCellTarget) -> Result<(), DocumentError> {
        if !Arc::ptr_eq(&self.editor.review_identity(), &target.editor)
            || self.version != target.version
            || self.file != target.file
            || self.page().map(|page| page.index) != Some(target.page)
            || self.cell_focus != target.text_focus
        {
            return Err(DocumentError::StaleVersion);
        }
        let (path, location) = self.cell_view_location().ok_or(DocumentError::StaleVersion)?;
        if !path.owners().is_empty() || path.root() != target.cell.table || location != target.location {
            return Err(DocumentError::StaleVersion);
        }
        Ok(())
    }

    fn apply_to_table_cell(
        &mut self, target: TableCellTarget,
        edit: impl FnOnce(&mut jueony_editor_native::Jueony, DocumentVersion, CellParagraph) -> Result<DocumentVersion, DocumentError>,
    ) -> Result<bool, DocumentError> {
        self.verify_table_cell_target(&target)?;
        let (path, location) = self.cell_view_location().ok_or(DocumentError::StaleVersion)?;
        let version = edit(&mut self.editor, target.version, target.cell)?;
        if version == target.version {
            return Ok(false);
        }
        let caret = TextPosition { paragraph: target.cell.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        self.set_cell_view(path, location);
        if let Some(CellFocus { caret, anchor: Some(anchor) }) = target.text_focus {
            self.set_cell_selection(caret, anchor);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod thousands_separator_tests {
    use super::*;

    /// Hangul 2024 (measured 12-14): 자릿점 넣기·빼기 do nothing with only a caret, change the
    /// cells of an F5 block and nothing else, and each is one undo step.
    #[test]
    fn thousands_separators_change_a_cell_block_with_one_undo_each() {
        let mut preview = Preview::new().unwrap();
        let insertion = preview.body_insertion().unwrap();
        preview.insert_table(insertion, TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        let table = preview.cell_focus.unwrap().caret.paragraph.table;
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        for ((row, column), replacement) in [((0, 0), "1234567"), ((0, 1), "1,2345"), ((1, 0), "-1,2,34.56,78"), ((1, 1), "9999")] {
            let range = CellTextRange { paragraph: cell(row, column), bytes: 0..0 };
            preview.version = preview.editor.replace_cell_text(ReplaceCellText {
                version: preview.version, range, replacement,
            }).unwrap().version;
        }
        let caret = TextPosition { paragraph: table.anchor, byte: 0 };
        preview.apply_edit(Ok(EditReceipt { version: preview.version, caret }));
        let read = |preview: &Preview| [(0, 0), (0, 1), (1, 0), (1, 1)]
            .map(|(row, column)| preview.editor.cell_paragraph(preview.version, cell(row, column)).unwrap().to_owned());
        let original = read(&preview);

        let bounds = preview.page().unwrap().table_cells.iter().find(|cell| cell.row == 0 && cell.column == 0).unwrap().bounds;
        preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).unwrap();
        assert!(preview.thousands_separator_target().is_none(), "a caret in a cell is not a block");
        assert!(preview.toggle_cell_block());
        preview.move_cell_view(0, 1);
        let target = preview.thousands_separator_target().unwrap();
        assert_eq!((target.1, target.2), ((0, 1), (0, 0)));

        let version = preview.version;
        assert_eq!(preview.apply_thousands_separators(target, true), Ok(true));
        assert_eq!(preview.version.revision, version.revision + 1);
        let inserted = read(&preview);
        assert_eq!(inserted, ["1,234,567", "1,2345", "-1,234.5678", "9999"]);
        // The block stays, and a second 자릿점 넣기 changes nothing.
        let again = preview.thousands_separator_target().unwrap();
        assert_eq!(preview.apply_thousands_separators(again, true), Ok(false));
        assert_eq!(preview.version.revision, version.revision + 1);

        let target = preview.thousands_separator_target().unwrap();
        assert_eq!(preview.apply_thousands_separators(target, false), Ok(true));
        assert_eq!(read(&preview), ["1234567", "1,2345", "-1234.5678", "9999"]);

        preview.restore_history(false);
        assert_eq!(read(&preview), inserted);
        preview.restore_history(false);
        assert_eq!(read(&preview), original);
        preview.restore_history(true);
        assert_eq!(read(&preview), inserted);
    }
}
