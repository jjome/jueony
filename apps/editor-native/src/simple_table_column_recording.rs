use super::{Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{CellParagraph, DocumentFormat, DocumentVersion, Jueony, TableColumnReceipt, TableColumnSide, TableDimensions};
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// One blank column inserted to the right of an exact selected cell.
/// The encoded source fingerprint covers the original grid, geometry, and text.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct SimpleTableColumnRecipe {
    cell: CellParagraph,
    hwpx: bool,
    source: [u8; 32],
}

impl SimpleTableColumnRecipe {
    pub fn capture(editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat)
        -> Result<SimpleTableColumnReview, ReplayError>
    {
        let bytes = editor.encode_document(version, format).map_err(document_error).map_err(ReplayError::Recipe)?;
        Self { cell, hwpx: format == DocumentFormat::Hwpx, source: Sha256::digest(&bytes).into() }
            .review(editor, version, &bytes, format)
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

    fn review(&self, editor: &Jueony, version: DocumentVersion, bytes: &[u8], format: DocumentFormat)
        -> Result<SimpleTableColumnReview, ReplayError>
    {
        if self.cell.paragraph != 0 {
            return Err(ReplayError::ChangedTableTarget);
        }
        let (column, dimensions) = (|| -> Result<_, crate::DocumentError> {
            let mut copy = crate::open();
            let opened = copy.open_document(bytes)?;
            copy.cell_paragraph(opened, self.cell)?;
            let receipt = copy.insert_table_column(opened, self.cell.table, self.cell.column, TableColumnSide::Right)?;
            let encoded = copy.encode_document(receipt.version, format)?;
            copy.open_document(&encoded)?;
            Ok((receipt.inserted_column, receipt.dimensions))
        })().map_err(document_error).map_err(ReplayError::Recipe)?;
        Ok(SimpleTableColumnReview { owner: editor.host_identity(), version, recipe: self.clone(), column, dimensions })
    }
}

pub struct SimpleTableColumnReview {
    owner: Arc<()>,
    version: DocumentVersion,
    recipe: SimpleTableColumnRecipe,
    column: u16,
    dimensions: TableDimensions,
}

impl SimpleTableColumnReview {
    pub fn review(&self) -> (CellParagraph, u16, TableDimensions) {
        (self.recipe.cell, self.column, self.dimensions)
    }

    pub fn approve(self) -> ApprovedSimpleTableColumn { ApprovedSimpleTableColumn(self) }
}

pub struct ApprovedSimpleTableColumn(SimpleTableColumnReview);

impl ApprovedSimpleTableColumn {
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
        editor.insert_table_column(version, cell.table, cell.column, TableColumnSide::Right)
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    pub fn apply_with_publication<P>(
        self, editor: &mut Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat,
        publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        self.check(editor, version, cell, format)?;
        let recipe = DocumentMacro { variables: Default::default(), commands: vec![Command::InsertSimpleTableColumn(self.0.recipe)] };
        editor.insert_table_column_with_recording(version, cell.table, cell.column, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

impl DocumentMacro {
    pub fn preview_simple_table_column(
        &self, editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat,
    ) -> Result<SimpleTableColumnReview, ReplayError> {
        let [Command::InsertSimpleTableColumn(recipe)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedTableTarget);
        };
        if !self.variables.is_empty() {
            return Err(ReplayError::ChangedTableTarget);
        }
        let bytes = recipe.verify(editor, version, cell, format)?;
        recipe.review(editor, version, &bytes, format)
    }
}
