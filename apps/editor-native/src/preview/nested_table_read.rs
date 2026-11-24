use std::sync::Arc;

use jueony_editor_native::{NestedCellAddress, workspaces::{ThreadId, WorkspaceId}};

use super::{DocumentError, DocumentVersion, Preview, body_style_selection};

/// A local read handle. The caller must supply the current workspace and thread
/// again on use, from the live workspace session.
pub(crate) struct NestedTableReadTarget {
    editor: Arc<()>,
    workspace: WorkspaceId,
    thread: ThreadId,
    version: DocumentVersion,
    page: u32,
    address: NestedCellAddress,
}

impl NestedTableReadTarget {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn selected_address(&self) -> &NestedCellAddress {
        &self.address
    }

    pub(crate) fn description(&self) -> String {
        let [parent, cell] = self.address.path.as_slice() else { unreachable!("sealed single-level path") };
        format!("{}쪽 · 구역 {} · 문단 {}의 중첩 표\n부모 셀 {}행 {}열 · 부모 문단 {}\n선택 셀 {}행 {}열 · 문단 {}\n\n선택한 셀 문단을 이 창에 읽기 전용으로 표시할까요?",
            u64::from(self.page) + 1, self.address.anchor.section + 1, self.address.anchor.index + 1,
            u32::from(parent.row) + 1, u32::from(parent.column) + 1, parent.paragraph + 1,
            u32::from(cell.row) + 1, u32::from(cell.column) + 1, cell.paragraph + 1)
    }
}

impl Preview {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn advance_nested_read_test_revision(&mut self) -> Result<(), DocumentError> {
        let receipt = self.editor.replace_all_nested_cell_text(self.version, "오른쪽", "새내용")?;
        self.version = receipt.version;
        Ok(())
    }

    pub(crate) fn has_nested_read_selection(&self) -> bool {
        self.active_cell_view().is_some_and(|focus| !focus.path.owners().is_empty())
    }

    fn selected_single_nested_read_address(&self) -> Result<(u32, NestedCellAddress), DocumentError> {
        let focus = self.active_cell_view().ok_or(DocumentError::InvalidRange)?;
        if focus.path.owners().len() != 1 || focus.text_anchor.is_some() {
            return Err(DocumentError::Unsupported);
        }
        if focus.caret.is_none_or(|caret| caret.page_index != focus.page) {
            return Err(DocumentError::InvalidPageRange);
        }
        let (address, byte) = body_style_selection::nested_text_position(&focus.path, focus.location)
            .ok_or(DocumentError::InvalidRange)?;
        let text = self.editor.nested_cell_text(self.version, &address)?;
        if !text.is_char_boundary(byte) {
            return Err(DocumentError::InvalidRange);
        }
        Ok((focus.page, address))
    }

    pub(crate) fn capture_nested_table_read(
        &self, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<NestedTableReadTarget, DocumentError> {
        let (page, address) = self.selected_single_nested_read_address()?;
        Ok(NestedTableReadTarget {
            editor: self.editor.review_identity(), workspace, thread, version: self.version, page, address,
        })
    }

    pub(crate) fn read_nested_table_target(
        &self, target: &NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<&str, DocumentError> {
        if !Arc::ptr_eq(&self.editor.review_identity(), &target.editor) || self.version != target.version
            || workspace != target.workspace || thread != target.thread
        {
            return Err(DocumentError::StaleVersion);
        }
        let (page, address) = self.selected_single_nested_read_address().map_err(|_| DocumentError::StaleVersion)?;
        if page != target.page || address != target.address {
            return Err(DocumentError::StaleVersion);
        }
        self.editor.nested_cell_text(self.version, &target.address)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn n006_nested_read_rechecks_workspace_editor_and_cell() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("nested.hwpx");
        let bytes = include_bytes!("../../tests/fixtures/g132-nested-span.hwpx");
        std::fs::write(&path, bytes).unwrap();
        let workspace = serde_json::from_str("1").unwrap();
        let other_workspace = serde_json::from_str("2").unwrap();
        let thread = serde_json::from_str("1").unwrap();

        let mut preview = Preview::new().unwrap();
        preview.open_file(path.clone()).unwrap();
        let point = |preview: &mut Preview, text| {
            let rect = preview.page().unwrap().text.iter().find(|run| run.text == text).unwrap().bounds;
            assert!(preview.begin_text_drag(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0).is_some());
        };
        point(&mut preview, "왼쪽");
        let target = preview.capture_nested_table_read(workspace, thread).unwrap();
        assert_eq!(target.address.path.len(), 2);
        assert_eq!(preview.read_nested_table_target(&target, workspace, thread), Ok("왼쪽"));
        assert_eq!(preview.read_nested_table_target(&target, other_workspace, thread), Err(DocumentError::StaleVersion));
        point(&mut preview, "오른쪽");
        assert_eq!(preview.read_nested_table_target(&target, workspace, thread), Err(DocumentError::StaleVersion));

        let right = preview.capture_nested_table_read(workspace, thread).unwrap();
        assert_eq!(right.address.anchor, target.address.anchor);
        assert_eq!(right.address.path[0], target.address.path[0]);
        assert_ne!(right.address.path[1], target.address.path[1]);

        let edited = preview.editor.replace_all_nested_cell_text(preview.version, "오른쪽", "새내용").unwrap();
        assert_ne!(edited.version, target.version);
        preview.version = edited.version;
        assert_eq!(preview.read_nested_table_target(&target, workspace, thread), Err(DocumentError::StaleVersion));

        let mut other = Preview::new().unwrap();
        other.open_file(path.clone()).unwrap();
        point(&mut other, "왼쪽");
        assert_eq!(other.read_nested_table_target(&target, workspace, thread), Err(DocumentError::StaleVersion));
        assert_eq!(std::fs::read(path).unwrap(), bytes.as_slice());
    }
}
