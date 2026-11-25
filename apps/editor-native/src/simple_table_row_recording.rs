use super::{Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{DocumentFormat, DocumentVersion, Jueony, TableAddress, TableRowReceipt};
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// One insertion of an empty row in a simple, one-page table.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct SimpleTableRowRecipe {
    table: TableAddress,
    row: u16,
    hwpx: bool,
    source: [u8; 32],
}

impl SimpleTableRowRecipe {
    pub fn capture(
        editor: &Jueony, version: DocumentVersion, table: TableAddress, row: u16, format: DocumentFormat,
    ) -> Result<SimpleTableRowReview, ReplayError> {
        let bytes = editor.encode_document(version, format).map_err(document_error).map_err(ReplayError::Recipe)?;
        let recipe = Self { table, row, hwpx: format == DocumentFormat::Hwpx, source: Sha256::digest(&bytes).into() };
        recipe.review_copy(editor, version, &bytes)
    }

    pub fn preview(
        &self, editor: &Jueony, version: DocumentVersion, table: TableAddress, format: DocumentFormat,
    ) -> Result<SimpleTableRowReview, ReplayError> {
        let bytes = self.checked_source(editor, version, table, format)?;
        self.review_copy(editor, version, &bytes)
    }

    fn checked_source(
        &self, editor: &Jueony, version: DocumentVersion, table: TableAddress, format: DocumentFormat,
    ) -> Result<Vec<u8>, ReplayError> {
        if table != self.table || (format == DocumentFormat::Hwpx) != self.hwpx {
            return Err(ReplayError::ChangedTableTarget);
        }
        let bytes = editor.encode_document(version, format).map_err(document_error).map_err(ReplayError::Recipe)?;
        if <[u8; 32]>::from(Sha256::digest(&bytes)) != self.source {
            return Err(ReplayError::ChangedTableTarget);
        }
        Ok(bytes)
    }

    fn review_copy(
        &self, editor: &Jueony, version: DocumentVersion, bytes: &[u8],
    ) -> Result<SimpleTableRowReview, ReplayError> {
        let result = (|| -> Result<_, crate::DocumentError> {
            let mut copy = crate::open();
            let source = copy.open_document(bytes)?;
            let receipt = copy.insert_simple_table_row(source, self.table, self.row)?;
            let encoded = copy.encode_document(receipt.version, if self.hwpx { DocumentFormat::Hwpx } else { DocumentFormat::Hwp })?;
            copy.open_document(&encoded)?;
            Ok(receipt.dimensions)
        })().map_err(document_error).map_err(ReplayError::Recipe)?;
        Ok(SimpleTableRowReview {
            owner: editor.host_identity(), version, recipe: self.clone(), dimensions: result,
        })
    }
}

pub struct SimpleTableRowReview {
    owner: Arc<()>,
    version: DocumentVersion,
    recipe: SimpleTableRowRecipe,
    dimensions: crate::TableDimensions,
}

impl SimpleTableRowReview {
    /// The checked table, zero-based insertion index, and resulting table dimensions.
    pub fn review(&self) -> (TableAddress, u16, crate::TableDimensions) {
        (self.recipe.table, self.recipe.row, self.dimensions)
    }

    pub fn approve(self) -> ApprovedSimpleTableRow { ApprovedSimpleTableRow(self) }
}

pub struct ApprovedSimpleTableRow(SimpleTableRowReview);

impl ApprovedSimpleTableRow {
    pub fn insertion_row(&self) -> u16 { self.0.recipe.row }

    /// Apply the reviewed edit and return its in-process recipe only on success.
    pub fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, table: TableAddress, format: DocumentFormat,
    ) -> Result<(TableRowReceipt, SimpleTableRowRecipe), ReplayError> {
        let review = self.0;
        check_approval(&review.owner, review.version, editor, version)?;
        review.recipe.checked_source(editor, version, table, format)?;
        let receipt = editor.insert_simple_table_row(version, table, review.recipe.row)
            .map_err(document_error).map_err(ReplayError::Recipe)?;
        Ok((receipt, review.recipe))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentError, Paragraph};

    #[test]
    fn reviewed_simple_table_row_round_trips_and_rejects_a_different_table_or_tab() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut editor = crate::open();
            let source = editor.open_document(include_bytes!("../tests/fixtures/narrow-table.hwpx")).unwrap();
            let bytes = editor.encode_document(source, format).unwrap();
            let version = editor.open_document(&bytes).unwrap();
            let other = editor.open_document(&bytes).unwrap();
            let table = editor.page_layout(version, 0..1).unwrap().pages[0].table_cells[0].table;
            let wrong = TableAddress { anchor: Paragraph { index: table.anchor.index + 1, ..table.anchor }, ..table };
            assert!(SimpleTableRowRecipe::capture(&editor, version, table, u16::MAX, format).is_err());
            let preview = SimpleTableRowRecipe::capture(&editor, version, table, 1, format).unwrap();
            assert_eq!(preview.review().1, 1);
            assert!(preview.approve().apply(&mut editor, other, table, format).is_err());
            let preview = SimpleTableRowRecipe::capture(&editor, version, table, 1, format).unwrap();
            assert!(preview.approve().apply(&mut editor, version, wrong, format).is_err());
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            assert_eq!(editor.undo(other), Err(DocumentError::HistoryUnavailable));
            let (receipt, recipe) = SimpleTableRowRecipe::capture(&editor, version, table, 1, format).unwrap()
                .approve().apply(&mut editor, version, table, format).unwrap();
            let saved = editor.encode_document(receipt.version, format).unwrap();
            let reopened = editor.open_document(&saved).unwrap();
            assert_eq!(editor.page_layout(reopened, 0..1).unwrap().pages[0].table_cells.iter()
                .filter(|cell| cell.table == table).count(),
                usize::from(receipt.dimensions.rows) * usize::from(receipt.dimensions.columns));
            let restored = editor.undo(receipt.version).unwrap();
            assert_eq!(editor.encode_document(restored, format).unwrap(), editor.encode_document(other, format).unwrap());
            assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));
            assert!(recipe.preview(&editor, restored, wrong, format).is_err());
            let approved = recipe.preview(&editor, restored, table, format).unwrap().approve();
            assert_eq!(approved.apply(&mut editor, restored, table, format).unwrap().0.dimensions, receipt.dimensions);
        }
    }
}

impl DocumentMacro {
    pub fn preview_simple_table_row(
        &self, editor: &Jueony, version: DocumentVersion, table: TableAddress, format: DocumentFormat,
    ) -> Result<SimpleTableRowReview, ReplayError> {
        match self.commands.as_slice() {
            [Command::InsertSimpleTableRow(recipe)] if self.variables.is_empty() => recipe.preview(editor, version, table, format),
            _ => Err(ReplayError::ChangedTableTarget),
        }
    }
}

impl ApprovedSimpleTableRow {
    pub fn apply_with_publication<P>(
        self, editor: &mut Jueony, version: DocumentVersion, table: TableAddress, format: DocumentFormat,
        publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        let review = self.0;
        check_approval(&review.owner, review.version, editor, version)?;
        review.recipe.checked_source(editor, version, table, format)?;
        let row = review.recipe.row;
        let recording = DocumentMacro { variables: Default::default(), commands: vec![Command::InsertSimpleTableRow(review.recipe)] };
        editor.insert_simple_table_row_with_recording(version, table, row, || publish(&recording))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}
