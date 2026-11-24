use std::sync::Arc;

use jueony_editor_native::{EditReceipt, NestedCellAddress, NestedCellTextMatch, TextPosition, workspaces::{ThreadId, WorkspaceId}};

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

pub(crate) struct NestedWordReview {
    target: NestedTableReadTarget,
    found: NestedCellTextMatch,
    source: String,
    replacement: String,
}

pub(crate) struct ApprovedNestedWord(NestedWordReview);

impl NestedWordReview {
    pub(crate) fn description(&self) -> String {
        format!("{}\n리비전 {}\n\n기존 단어: {}\n바꿀 단어: {}", self.target.location(),
            self.target.version.revision, self.source, self.replacement)
    }

    pub(crate) fn respond(self, approved: bool) -> Option<ApprovedNestedWord> {
        approved.then_some(ApprovedNestedWord(self))
    }
}

impl NestedTableReadTarget {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn selected_address(&self) -> &NestedCellAddress {
        &self.address
    }

    pub(crate) fn description(&self) -> String {
        format!("{}\n\n선택한 셀 문단을 이 창에 읽기 전용으로 표시할까요?", self.location())
    }

    fn location(&self) -> String {
        let [parent, cell] = self.address.path.as_slice() else { unreachable!("sealed single-level path") };
        format!("{}쪽 · 구역 {} · 문단 {}의 중첩 표\n부모 셀 {}행 {}열 · 부모 문단 {}\n선택 셀 {}행 {}열 · 문단 {}",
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

    /// Prepares one exact whole-cell word. Search alone never authorizes an edit.
    pub(crate) fn review_nested_word(
        &self, target: NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId, replacement: &str,
    ) -> Result<NestedWordReview, DocumentError> {
        let source = self.read_nested_table_target(&target, workspace, thread)?;
        let word = |text: &str| !text.is_empty() && text.chars().take(65).count() <= 64
            && text.chars().all(char::is_alphanumeric);
        if !word(source) || !word(replacement) || source == replacement {
            return Err(DocumentError::InvalidRange);
        }
        let matches = self.editor.find_nested_cell_text(target.version, source)?;
        let found = matches.matches.into_iter().find(|found| {
            found.address() == &target.address && found.bytes() == (0..source.len())
        }).ok_or(DocumentError::Unsupported)?;
        Ok(NestedWordReview {
            target, found, source: source.to_owned(), replacement: replacement.to_owned(),
        })
    }

    pub(crate) fn apply_nested_word(
        &mut self, approved: ApprovedNestedWord, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<(), DocumentError> {
        let NestedWordReview { target, found, source, replacement } = approved.0;
        if self.read_nested_table_target(&target, workspace, thread)? != source {
            return Err(DocumentError::StaleVersion);
        }
        let receipt = self.editor.replace_nested_cell_match(found, &source, &replacement)?;
        let caret = TextPosition { paragraph: target.address.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version: receipt.version, caret }));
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

    #[test]
    fn n006_approved_word_preserves_exact_parent_path_in_both_formats() {
        use jueony_editor_native::{DocumentFormat, open};
        let fixture = include_bytes!("../../tests/fixtures/g132-nested-span.hwpx");
        let folder = tempfile::tempdir().unwrap();
        let mut reader = open();
        let seed = reader.open_document(fixture).unwrap();
        let workspace = serde_json::from_str("1").unwrap();
        let other_workspace = serde_json::from_str("2").unwrap();
        let thread = serde_json::from_str("1").unwrap();

        for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
            let input = folder.path().join(format!("source.{ext}"));
            let bytes = reader.encode_document(seed, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(input.clone()).unwrap();
            let point = |preview: &mut Preview, word| {
                let rect = preview.page().unwrap().text.iter().find(|run| run.text == word).unwrap().bounds;
                assert!(preview.begin_text_drag(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0).is_some());
            };
            point(&mut preview, "오른쪽");
            let neighbor = preview.capture_nested_table_read(workspace, thread).unwrap().address;
            point(&mut preview, "왼쪽");
            let target = preview.capture_nested_table_read(workspace, thread).unwrap();
            let address = target.address.clone();
            assert_eq!(address.path[0], neighbor.path[0]);
            assert_ne!(address.path[1], neighbor.path[1]);
            let original = preview.version;
            let original_bytes = preview.editor.encode_document(original, format).unwrap();
            let request = |preview: &Preview| {
                let target = preview.capture_nested_table_read(workspace, thread).unwrap();
                preview.review_nested_word(target, workspace, thread, "가쪽").unwrap()
            };
            assert!(request(&preview).respond(false).is_none());
            let wrong_scope = request(&preview).respond(true).unwrap();
            assert_eq!(preview.apply_nested_word(wrong_scope, other_workspace, thread), Err(DocumentError::StaleVersion));
            let wrong_cell = request(&preview).respond(true).unwrap();
            point(&mut preview, "오른쪽");
            assert_eq!(preview.apply_nested_word(wrong_cell, workspace, thread), Err(DocumentError::StaleVersion));
            assert_eq!(preview.version, original);

            point(&mut preview, "왼쪽");
            let confirmed = request(&preview).respond(true).unwrap();
            preview.apply_nested_word(confirmed, workspace, thread).unwrap();
            assert_eq!(preview.version.revision, original.revision + 1);
            let copy = folder.path().join(format!("copy.{ext}"));
            preview.save_new_file(copy.clone()).unwrap();
            let reopened = reader.open_file(copy).unwrap();
            assert_eq!(reader.nested_cell_text(reopened, &address), Ok("가쪽"));
            assert_eq!(reader.nested_cell_text(reopened, &neighbor), Ok("오른쪽"));
            preview.restore_history(false);
            assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    }
}
