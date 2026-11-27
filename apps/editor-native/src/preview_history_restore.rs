use super::{Preview, START, bookmark_navigation, first_page};
use jueony_editor_native::{
    document_history::VersionId,
    workspace_history_restore::{ApprovedWorkspaceRestore, RestoreError, WorkspaceRestoreReview},
    workspaces::{WorkspaceId, WorkspaceStore},
};

impl Preview {
    pub(crate) fn review_history_restore(
        &self, store: &mut WorkspaceStore, workspace: WorkspaceId, id: &VersionId,
    ) -> Result<WorkspaceRestoreReview, RestoreError> {
        self.editor.review_workspace_restore(self.version, store, workspace, id)
    }

    pub(crate) fn apply_history_restore(
        &mut self, store: &mut WorkspaceStore, approval: ApprovedWorkspaceRestore,
    ) -> Result<std::io::Result<String>, RestoreError> {
        let outcome = self.editor.apply_workspace_restore(store, approval)?;
        // The service has already retired the old document handle.
        let version = outcome.receipt.version;
        self.mark_saved(outcome.receipt);
        self.version = version;
        self.page = first_page(&self.editor, version).ok();
        self.caret = START;
        self.bookmark_history = bookmark_navigation::BookmarkHistory::default();
        self.selection.clear();
        self.block_selection = None;
        self.cell_focus = None;
        self.cell_view = None;
        self.merge_start = None;
        self.merged_cell = None;
        self.picture_focus = None;
        self.clear_picture_pair_focus();
        self.equation_focus = None;
        self.clear_rectangle_focus();
        self.text_box_focus = None;
        self.draft_text_box = None;
        self.cell_search = None;
        self.body_span_overlay = None;
        self.format_copy_source = None;
        self.cancel_pending_input();
        Ok(outcome.history)
    }
}
