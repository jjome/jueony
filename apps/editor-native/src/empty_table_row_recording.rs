use super::{Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{CellParagraph, DocumentFormat, DocumentVersion, Jueony, TableDimensions};
use sha2::{Digest, Sha256};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct EmptyTableRowRecipe {
    cell: CellParagraph,
    hwpx: bool,
    source: [u8; 32],
}

impl EmptyTableRowRecipe {
    pub fn capture(editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat)
        -> Result<EmptyTableRowReview, ReplayError>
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
        -> Result<EmptyTableRowReview, ReplayError>
    {
        if self.cell.paragraph != 0 {
            return Err(ReplayError::ChangedTableTarget);
        }
        let dimensions = (|| -> Result<_, crate::DocumentError> {
            let mut copy = crate::open();
            let opened = copy.open_document(bytes)?;
            copy.cell_paragraph(opened, self.cell)?;
            let (edited, dimensions) = copy.delete_empty_table_row(opened, self.cell.table, self.cell.row)?;
            copy.open_document(&copy.encode_document(edited, format)?)?;
            Ok(dimensions)
        })().map_err(document_error).map_err(ReplayError::Recipe)?;
        Ok(EmptyTableRowReview { owner: editor.host_identity(), version, recipe: self.clone(), dimensions })
    }
}

pub struct EmptyTableRowReview {
    owner: Arc<()>,
    version: DocumentVersion,
    recipe: EmptyTableRowRecipe,
    dimensions: TableDimensions,
}

impl EmptyTableRowReview {
    pub fn review(&self) -> (CellParagraph, TableDimensions) { (self.recipe.cell, self.dimensions) }
    pub fn approve(self) -> ApprovedEmptyTableRow { ApprovedEmptyTableRow(self) }
}

pub struct ApprovedEmptyTableRow(EmptyTableRowReview);

impl ApprovedEmptyTableRow {
    pub fn result_caret_row(&self) -> u16 { self.0.recipe.cell.row.min(self.0.dimensions.rows - 1) }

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
        -> Result<DocumentVersion, ReplayError>
    {
        self.check(editor, version, cell, format)?;
        editor.delete_empty_table_row(version, cell.table, cell.row).map(|(version, _)| version)
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    pub fn apply_with_publication<P>(
        self, editor: &mut Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat,
        publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        self.check(editor, version, cell, format)?;
        let recipe = DocumentMacro { variables: Default::default(), commands: vec![Command::DeleteEmptyTableRow(self.0.recipe)] };
        editor.delete_empty_table_row_with_recording(version, cell.table, cell.row, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

impl DocumentMacro {
    pub fn preview_empty_table_row_delete(&self, editor: &Jueony, version: DocumentVersion, cell: CellParagraph,
        format: DocumentFormat) -> Result<EmptyTableRowReview, ReplayError>
    {
        let [Command::DeleteEmptyTableRow(recipe)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedTableTarget);
        };
        if !self.variables.is_empty() {
            return Err(ReplayError::ChangedTableTarget);
        }
        let bytes = recipe.verify(editor, version, cell, format)?;
        recipe.review(editor, version, &bytes, format)
    }
}
