mod linked_folders;
mod linked_file;
pub use linked_file::{LinkedFileId, LinkedReferenceFile};
pub(crate) use linked_folders::CheckedDirectory;
mod model;
mod legacy_import;
mod store;
mod style_gallery_preview;
pub use style_gallery_preview::{StyleGalleryPreview, StyleGalleryPreviewError};

pub use linked_folders::{
    FolderEntry, FolderEntryKind, FolderId, FolderListing, FolderRelativePath, LinkedFolder,
    LinkedDocumentHold, LinkedFileIdentity, LinkedFolderError,
};
pub use model::{
    ChatMessage, ChatThread, MessageRole, ThreadId, Workspace, WorkspaceChange, WorkspaceCommand,
    WorkspaceError, WorkspaceId, WorkspaceState,
};
pub use store::{ImportedWorkspaceSummary, LegacyProfilePreview, WorkspaceStore, WorkspaceStoreError};

mod linked_original;
pub use linked_original::{LinkedOriginal, OpenedLinkedOriginal};
pub(crate) use linked_original::LinkedFileSnapshot;
mod work_root;
pub use work_root::{OpenedWorkspaceFile, ResolvedWorkspaceDirectory, WorkspaceRoot, WorkspaceRootError};
mod mutation_service;
pub use mutation_service::{PreparedWorkspaceCopy, PreparedWorkspaceEdit, WorkspaceMutations, save_owner};
