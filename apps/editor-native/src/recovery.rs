use crate::recovery_store::{RecoveryError, RecoveryErrorKind, RecoveryId, RecoverySnapshot, RecoveryStore};
use crate::{DocumentError, DocumentFormat, DocumentVersion, Jueony};
use std::fmt;
use std::path::Path;

pub struct DraftRecovery {
    store: RecoveryStore,
}

#[derive(Clone, Eq, PartialEq)]
pub struct DraftId(RecoveryId);

impl fmt::Debug for DraftId {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("DraftId(..)")
    }
}

pub struct DraftRecoveryError(RecoveryError);

impl DraftRecoveryError {
    pub fn is_missing_entry(&self) -> bool {
        self.0.kind() == RecoveryErrorKind::MissingEntry
    }
}

impl fmt::Debug for DraftRecoveryError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, output)
    }
}

impl fmt::Display for DraftRecoveryError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, output)
    }
}

impl std::error::Error for DraftRecoveryError {}

pub struct DraftSnapshot(RecoverySnapshot);

impl DraftRecovery {
    /// Opens an existing, dedicated recovery directory.
    pub fn open(directory: &Path) -> Result<Self, DraftRecoveryError> {
        RecoveryStore::open(directory).map(|store| Self { store }).map_err(DraftRecoveryError)
    }

    pub fn drafts(&self) -> Result<Vec<DraftId>, DraftRecoveryError> {
        self.store.entries().map(|ids| ids.into_iter().map(DraftId).collect()).map_err(DraftRecoveryError)
    }

    pub fn read(&self, id: &DraftId) -> Result<Option<DraftSnapshot>, DraftRecoveryError> {
        self.store.read(&id.0).map(|snapshot| snapshot.map(DraftSnapshot)).map_err(DraftRecoveryError)
    }

    pub fn publish(&self, previous: Option<&DraftId>, snapshot: &DraftSnapshot) -> Result<DraftId, DraftRecoveryError> {
        match previous {
            Some(id) => {
                self.store.publish(&id.0, &snapshot.0).map_err(DraftRecoveryError)?;
                Ok(id.clone())
            }
            None => self.store.create(&snapshot.0).map(DraftId).map_err(DraftRecoveryError),
        }
    }

    pub fn discard(&self, id: &DraftId) -> Result<bool, DraftRecoveryError> {
        self.store.discard(&id.0).map_err(DraftRecoveryError)
    }
}

impl DraftSnapshot {
    pub fn capture(
        editor: &Jueony,
        version: DocumentVersion,
        format: DocumentFormat,
    ) -> Result<Self, DocumentError> {
        let bytes = editor.encode_document(version, format)?;
        Ok(Self(RecoverySnapshot { version, format, bytes }))
    }

    pub fn format(&self) -> DocumentFormat {
        self.0.format
    }

    /// Opens verified bytes as a new document without a file binding.
    pub fn restore(&self, editor: &mut Jueony) -> Result<DocumentVersion, DocumentError> {
        editor.open_document(&self.0.bytes)
    }
}
