use super::*;
use jueony_editor_native::TablePagination;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct TablePaginationTarget {
    version: DocumentVersion,
    page: u32,
    table: TableAddress,
    selection: CellViewLocation,
}

impl Preview {
    pub(crate) fn table_pagination_target(&self) -> Option<(TablePaginationTarget, TablePagination)> {
        let page = self.page()?.index;
        if let Some(focus) = self.cell_focus {
            if self.editor.cell_caret_rect(self.version, focus.caret).ok()?.page_index != page {
                return None;
            }
        }
        let (path, selection) = self.cell_view_location()?;
        if !path.owners().is_empty() {
            return None;
        }
        let table = path.root();
        let options = self.editor.table_pagination(self.version, table).ok()?;
        Some((TablePaginationTarget { version: self.version, page, table, selection }, options))
    }

    pub(crate) fn apply_table_pagination(
        &mut self, target: TablePaginationTarget, options: TablePagination,
    ) -> Result<bool, DocumentError> {
        if !self.table_pagination_target().is_some_and(|(current, _)| current == target) {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.set_table_pagination(target.version, target.table, options)?;
        if version == target.version {
            return Ok(false);
        }
        let caret = TextPosition { paragraph: target.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(true)
    }
}
