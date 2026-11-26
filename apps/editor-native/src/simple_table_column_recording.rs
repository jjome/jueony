use super::{Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{CellParagraph, DocumentFormat, DocumentVersion, Jueony, TableColumnReceipt, TableColumnSide, TableDimensions};
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// One blank-column edit at an exact selected cell.
/// The encoded source fingerprint covers the original grid, geometry, and text.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct SimpleTableColumnRecipe {
    cell: CellParagraph,
    hwpx: bool,
    source: [u8; 32],
}

#[derive(Clone, Copy)]
enum ColumnEdit {
    Insert(TableColumnSide),
    Delete,
}

impl SimpleTableColumnRecipe {
    pub fn capture(editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat)
        -> Result<SimpleTableColumnReview, ReplayError>
    {
        Self::capture_edit(editor, version, cell, format, ColumnEdit::Insert(TableColumnSide::Right))
    }

    pub fn capture_delete(editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat)
        -> Result<SimpleTableColumnReview, ReplayError>
    {
        Self::capture_edit(editor, version, cell, format, ColumnEdit::Delete)
    }

    pub fn capture_left(editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat)
        -> Result<SimpleTableColumnReview, ReplayError>
    {
        Self::capture_edit(editor, version, cell, format, ColumnEdit::Insert(TableColumnSide::Left))
    }

    fn capture_edit(editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat, edit: ColumnEdit)
        -> Result<SimpleTableColumnReview, ReplayError>
    {
        let bytes = editor.encode_document(version, format).map_err(document_error).map_err(ReplayError::Recipe)?;
        Self { cell, hwpx: format == DocumentFormat::Hwpx, source: Sha256::digest(&bytes).into() }
            .review(editor, version, &bytes, format, edit)
    }

    fn verify(&self, editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat)
        -> Result<Vec<u8>, ReplayError>
    {
        if self.cell != cell || self.hwpx != (format == DocumentFormat::Hwpx) {
            return Err(ReplayError::ChangedTableTarget);
        }
        let bytes = editor.encode_document(version, format).map_err(document_error).map_err(ReplayError::Recipe)?;
        if <[u8; 32]>::from(Sha256::digest(&bytes)) != self.source {
            return Err(ReplayError::ChangedTableTarget);
        }
        Ok(bytes)
    }

    fn review(&self, editor: &Jueony, version: DocumentVersion, bytes: &[u8], format: DocumentFormat, edit: ColumnEdit)
        -> Result<SimpleTableColumnReview, ReplayError>
    {
        if self.cell.paragraph != 0 {
            return Err(ReplayError::ChangedTableTarget);
        }
        let (column, dimensions) = (|| -> Result<_, crate::DocumentError> {
            let mut copy = crate::open();
            let opened = copy.open_document(bytes)?;
            copy.cell_paragraph(opened, self.cell)?;
            let (edited, column, dimensions) = match edit {
                ColumnEdit::Delete => {
                    let (edited, dimensions) = copy.delete_empty_table_column(opened, self.cell.table, self.cell.column)?;
                    (edited, self.cell.column, dimensions)
                }
                ColumnEdit::Insert(side) => {
                    let receipt = copy.insert_table_column(opened, self.cell.table, self.cell.column, side)?;
                    (receipt.version, receipt.inserted_column, receipt.dimensions)
                }
            };
            let encoded = copy.encode_document(edited, format)?;
            copy.open_document(&encoded)?;
            Ok((column, dimensions))
        })().map_err(document_error).map_err(ReplayError::Recipe)?;
        Ok(SimpleTableColumnReview { owner: editor.host_identity(), version, recipe: self.clone(), column, dimensions, edit })
    }
}

pub struct SimpleTableColumnReview {
    owner: Arc<()>,
    version: DocumentVersion,
    recipe: SimpleTableColumnRecipe,
    column: u16,
    dimensions: TableDimensions,
    edit: ColumnEdit,
}

impl SimpleTableColumnReview {
    pub fn review(&self) -> (CellParagraph, u16, TableDimensions) {
        (self.recipe.cell, self.column, self.dimensions)
    }

    pub fn approve(self) -> ApprovedSimpleTableColumn { ApprovedSimpleTableColumn(self) }
}

pub struct ApprovedSimpleTableColumn(SimpleTableColumnReview);

impl ApprovedSimpleTableColumn {
    pub fn is_left_insertion(&self) -> bool {
        matches!(self.0.edit, ColumnEdit::Insert(TableColumnSide::Left))
    }

    pub fn result_caret_column(&self) -> u16 {
        match self.0.edit {
            ColumnEdit::Insert(TableColumnSide::Left) => self.0.recipe.cell.column + 1,
            _ => self.0.recipe.cell.column.min(self.0.dimensions.columns - 1),
        }
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat)
        -> Result<(), ReplayError>
    {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        self.0.recipe.verify(editor, version, cell, format)?;
        #[cfg(windows)]
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        Ok(())
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat)
        -> Result<TableColumnReceipt, ReplayError>
    {
        self.check(editor, version, cell, format)?;
        let ColumnEdit::Insert(side) = self.0.edit else { return Err(ReplayError::ChangedTableTarget); };
        editor.insert_table_column(version, cell.table, cell.column, side)
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    pub fn apply_delete(self, editor: &mut Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat)
        -> Result<DocumentVersion, ReplayError>
    {
        self.check(editor, version, cell, format)?;
        if !matches!(self.0.edit, ColumnEdit::Delete) { return Err(ReplayError::ChangedTableTarget); }
        editor.delete_empty_table_column(version, cell.table, cell.column).map(|(version, _)| version)
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    pub fn apply_with_publication<P>(
        self, editor: &mut Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat,
        publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        self.check(editor, version, cell, format)?;
        let command = match self.0.edit {
            ColumnEdit::Delete => Command::DeleteEmptyTableColumn(self.0.recipe),
            ColumnEdit::Insert(TableColumnSide::Right) => Command::InsertSimpleTableColumn(self.0.recipe),
            ColumnEdit::Insert(TableColumnSide::Left) => Command::InsertLeftTableColumn(self.0.recipe),
        };
        let recipe = DocumentMacro { variables: Default::default(), commands: vec![command] };
        let result = match self.0.edit {
            ColumnEdit::Delete => editor.delete_empty_table_column_with_recording(version, cell.table, cell.column, || publish(&recipe)),
            ColumnEdit::Insert(side) => editor.insert_table_column_with_recording(version, cell.table, cell.column, side, || publish(&recipe)),
        };
        result
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

impl DocumentMacro {
    pub fn preview_simple_table_column(
        &self, editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat,
    ) -> Result<SimpleTableColumnReview, ReplayError> {
        self.preview_column_edit(editor, version, cell, format, ColumnEdit::Insert(TableColumnSide::Right))
    }

    pub fn preview_delete_empty_table_column_macro(
        &self, editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat,
    ) -> Result<SimpleTableColumnReview, ReplayError> {
        self.preview_column_edit(editor, version, cell, format, ColumnEdit::Delete)
    }

    pub fn is_left_table_column_recording(&self) -> bool {
        matches!(self.commands.as_slice(), [Command::InsertLeftTableColumn(_)])
    }

    pub fn preview_insert_left_table_column(
        &self, editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat,
    ) -> Result<SimpleTableColumnReview, ReplayError> {
        self.preview_column_edit(editor, version, cell, format, ColumnEdit::Insert(TableColumnSide::Left))
    }

    fn preview_column_edit(&self, editor: &Jueony, version: DocumentVersion, cell: CellParagraph,
        format: DocumentFormat, edit: ColumnEdit) -> Result<SimpleTableColumnReview, ReplayError>
    {
        let recipe = match (self.commands.as_slice(), edit) {
            ([Command::InsertSimpleTableColumn(recipe)], ColumnEdit::Insert(TableColumnSide::Right)) => recipe,
            ([Command::InsertLeftTableColumn(recipe)], ColumnEdit::Insert(TableColumnSide::Left)) => recipe,
            ([Command::DeleteEmptyTableColumn(recipe)], ColumnEdit::Delete) => recipe,
            _ => return Err(ReplayError::ChangedTableTarget),
        };
        if !self.variables.is_empty() {
            return Err(ReplayError::ChangedTableTarget);
        }
        let bytes = recipe.verify(editor, version, cell, format)?;
        recipe.review(editor, version, &bytes, format, edit)
    }
}
