use crate::recovery_store::{RecoveryError, RecoveryErrorKind, RecoveryId, RecoveryReadEvidence, RecoverySnapshot, RecoveryStore};
use crate::{BodyObjectAddress, Paragraph, DocumentError, DocumentFormat, DocumentVersion, Jueony};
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

    pub fn is_corrupt(&self) -> bool {
        self.0.kind() == RecoveryErrorKind::Corrupt
    }

    pub fn is_unsupported_schema(&self) -> bool {
        self.0.kind() == RecoveryErrorKind::UnsupportedSchema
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

pub struct DraftSnapshot(RecoverySnapshot, RecoveryReadEvidence);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DraftRecoveryMetadata {
    pub workspace_id: Option<u64>,
    pub display_name: String,
    pub dirty: bool,
    pub captured_at_ms: u64,
}

/// The range in a verified direct body Rectangle text box.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DraftTextBoxSelection {
    owner: BodyObjectAddress,
    range: (usize, usize),
    text: [u8; 32],
}

impl DraftTextBoxSelection {
    pub fn capture(owner: BodyObjectAddress, text: &str, range: (usize, usize)) -> Option<Self> {
        use sha2::{Digest, Sha256};
        if !text.is_char_boundary(range.0) || !text.is_char_boundary(range.1) {
            return None;
        }
        let selection = Self { owner, range, text: Sha256::digest(text.as_bytes()).into() };
        selection.encode()?;
        Some(selection)
    }

    pub fn owner(self) -> BodyObjectAddress {
        self.owner
    }

    pub fn restore(self, owner: BodyObjectAddress, text: &str) -> Option<(usize, usize)> {
        (Self::capture(owner, text, self.range)? == self).then_some(self.range)
    }

    pub(crate) const LENGTH: usize = 52;

    pub(crate) fn encode(self) -> Option<[u8; Self::LENGTH]> {
        let mut bytes = [0; Self::LENGTH];
        for (chunk, value) in bytes[..20].chunks_exact_mut(4).zip([
            self.owner.anchor.section, self.owner.anchor.index, self.owner.control, self.range.0, self.range.1,
        ]) {
            chunk.copy_from_slice(&u32::try_from(value).ok()?.to_le_bytes());
        }
        bytes[20..].copy_from_slice(&self.text);
        Some(bytes)
    }

    pub(crate) fn decode(bytes: [u8; Self::LENGTH]) -> Self {
        let read = |index| u32::from_le_bytes(bytes[index..index + 4].try_into().unwrap()) as usize;
        Self {
            owner: BodyObjectAddress { anchor: Paragraph { section: read(0), index: read(4) }, control: read(8) },
            range: (read(12), read(16)), text: bytes[20..].try_into().unwrap(),
        }
    }
}

impl DraftRecovery {
    /// Opens an existing, dedicated recovery directory.
    pub fn open(directory: &Path) -> Result<Self, DraftRecoveryError> {
        RecoveryStore::open(directory).map(|store| Self { store }).map_err(DraftRecoveryError)
    }

    pub fn drafts(&self) -> Result<Vec<DraftId>, DraftRecoveryError> {
        self.store.entries().map(|ids| ids.into_iter().map(DraftId).collect()).map_err(DraftRecoveryError)
    }

    pub fn read(&self, id: &DraftId) -> Result<Option<DraftSnapshot>, DraftRecoveryError> {
        self.store.read_with_integrity(&id.0)
            .map(|snapshot| snapshot.map(|(snapshot, verified)| DraftSnapshot(snapshot, verified)))
            .map_err(DraftRecoveryError)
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
        Ok(Self(RecoverySnapshot { version, format, bytes, text_box: None, metadata: None }, RecoveryReadEvidence::default()))
    }

    pub fn with_text_box_selection(mut self, selection: Option<DraftTextBoxSelection>) -> Self {
        self.0.text_box = selection;
        self.1 = RecoveryReadEvidence::default();
        self
    }

    pub fn text_box_selection(&self) -> Option<DraftTextBoxSelection> {
        self.0.text_box
    }

    /// Separately exposes a v4 selection with its verified zero-based capture page.
    pub fn captured_text_box_selection(&self) -> Option<(u32, DraftTextBoxSelection)> {
        self.1.captured_text_box
    }

    pub fn with_metadata(mut self, metadata: DraftRecoveryMetadata) -> Self {
        self.0.metadata = Some(metadata);
        self.1 = RecoveryReadEvidence::default();
        self
    }

    pub fn metadata(&self) -> Option<&DraftRecoveryMetadata> {
        self.0.metadata.as_ref()
    }

    /// Whether the snapshot was read from an intact integrity recovery envelope.
    pub fn has_verified_integrity_envelope(&self) -> bool {
        self.1.integrity_envelope
    }

    pub fn format(&self) -> DocumentFormat {
        self.0.format
    }

    /// Opens verified bytes as a new document without a file binding.
    pub fn restore(&self, editor: &mut Jueony) -> Result<DocumentVersion, DocumentError> {
        editor.open_document(&self.0.bytes)
    }
}
