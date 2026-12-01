mod activity_record;
pub use activity_record::{ActivityEditOutcome, ActivityEnd, ActivityRecord, ActivityRecordReview, ActivityRecordScope, ActivityRunId, ActivityUsage, ApprovedActivityRecord};
pub use activity_record::{AgentRunActivity, AgentRunActivityReview, ApprovedAgentRunActivity};
mod linked_folders;
mod linked_observer;
pub use linked_observer::{LinkedFolderObserver, LinkedFolderChangeHint};
mod linked_file;
pub use linked_file::{LinkedFileId, LinkedReferenceFile};
pub(crate) use linked_folders::CheckedDirectory;
mod model;
mod legacy_import;
pub use legacy_import::{LegacyTabDocument, LegacyWorkspaceDocuments};
mod open_tabs;
pub use open_tabs::{MAX_OPEN_TABS, OpenTabList, OpenTabStore, OpenTabsError};
mod store;
pub(crate) use store::read_legacy_source;
mod style_gallery_preview;
pub(crate) use style_gallery_preview::{hold_portable_styles, PortableStyleScope};
pub(crate) use style_gallery_preview::{stored_portable_shapes, GalleryShortcutDefinition, PortableShapes};
pub use style_gallery_preview::{read_portable_paragraph_pair, read_portable_paragraph_styles, read_portable_styles, PortableStyleImportReview, StyleGalleryPreview, StyleGalleryPreviewError};

pub use linked_folders::{
    FolderEntry, FolderEntryKind, FolderId, FolderListing, FolderRelativePath, LinkedFolder,
    LinkedDocumentHold, LinkedFileIdentity, LinkedFolderError,
};
pub use model::{
    ChatMessage, ChatThread, MessageRole, ThreadId, Workspace, WorkspaceChange, WorkspaceCommand,
    WorkspaceError, WorkspaceId, WorkspaceState,
};
pub use store::{ImportedWorkspaceSummary, LegacyProfilePreview, ProtectedOriginalSaveApproval, WorkspaceStore, WorkspaceStoreError};

mod linked_original;
pub use linked_original::{LinkedOriginal, OpenedLinkedOriginal};
pub(crate) use linked_original::LinkedFileSnapshot;
mod work_root;
pub use work_root::{OpenedWorkspaceFile, ResolvedWorkspaceDirectory, WorkspaceRoot, WorkspaceRootError};
mod mutation_service;
mod create_folder;
mod import_copy;
pub use mutation_service::{SelectedWorkTreeItem, WorkTreeItemKind, WorkTreeProtection};
pub use mutation_service::{PreparedDocumentMove, PreparedDocumentRename, PreparedWorkspaceCopy, PreparedWorkspaceEdit, WorkspaceMutations, save_owner};
pub(crate) use mutation_service::WorkspaceEditHold;

pub(crate) fn hold_document_edit(profile: &std::path::Path, file: &std::path::Path)
    -> std::io::Result<Option<WorkspaceEditHold>> {
    use std::io;
    let store = WorkspaceStore::open(profile).map_err(io::Error::other)?;
    let roots = store.state().workspaces().iter()
        .filter_map(|workspace| Some((workspace.id(), workspace.work_root()?)));
    if roots.clone().next().is_none() {
        return Ok(None);
    }
    let target = file.canonicalize()?;
    let Some((owner, root, relative)) = save_owner(&target, roots)? else { return Ok(None) };
    let service = WorkspaceMutations::for_workspace(root, profile, owner)?;
    service.hold_edit(service.prepare_edit(relative)?).map(Some)
}
