use super::*;

pub(crate) struct TableCellSizeTarget {
    editor: Arc<()>,
    version: DocumentVersion,
    file: Option<PathBuf>,
    page: u32,
    cell: CellParagraph,
    location: CellViewLocation,
    text_focus: Option<CellFocus>,
}

impl Preview {
    pub(crate) fn table_cell_size_target(&self) -> Option<(TableCellSizeTarget, (PageLength, PageLength))> {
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
        let size = self.editor.table_cell_size(self.version, cell).ok()?;
        let target = TableCellSizeTarget {
            editor: self.editor.review_identity(),
            version: self.version,
            file: self.file.clone(),
            page,
            cell,
            location,
            text_focus: self.cell_focus,
        };
        Some((target, size))
    }

    pub(crate) fn apply_table_cell_size(
        &mut self, target: TableCellSizeTarget, size: (PageLength, PageLength),
    ) -> Result<bool, DocumentError> {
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
        let version = self.editor.set_table_cell_size(target.version, target.cell, size)?;
        if version == target.version {
            return Ok(false);
        }
        let caret = TextPosition { paragraph: target.cell.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        self.set_cell_view(path, location);
        Ok(true)
    }
}
