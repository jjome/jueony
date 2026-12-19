use crate::recovery_store::{RecoveryError, RecoveryErrorKind, RecoveryId, RecoveryReadEvidence, RecoverySnapshot, RecoveryStore, encode_captured_page_candidate};
use crate::{BodyObjectAddress, Paragraph, DocumentError, DocumentFormat, DocumentVersion, Jueony};
use std::fmt;
use std::path::Path;

/// The record schema a draft is stored with when it records its verified original and that
/// original's identity, as every draft of a saved document does. Tests that read a stored header
/// compare against this rather than a number.
#[doc(hidden)]
pub const SCOPED_DRAFT_SCHEMA: u16 = crate::recovery_store::SCOPE_SCHEMA;

pub struct DraftRecovery {
    store: RecoveryStore,
}

#[derive(Clone, Eq, PartialEq)]
pub struct DraftId(RecoveryId);

#[cfg(windows)]
#[derive(Clone)]
pub struct DraftDiscardApproval(crate::recovery_store::RecoveryDiscardApproval);

/// Owns the Windows restore claim for one draft until it is dropped.
#[cfg(windows)]
pub struct DraftRestoreClaim {
    _claim: crate::recovery_store::RecoveryRestoreClaim,
}

impl fmt::Debug for DraftId {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("DraftId(..)")
    }
}

pub struct DraftRecoveryError(RecoveryError);

impl DraftRecoveryError {
    /// Path-free diagnostics for recovery logging.
    pub fn diagnostic(&self) -> String {
        self.0.diagnostic()
    }


    pub fn is_missing_entry(&self) -> bool {
        self.0.kind() == RecoveryErrorKind::MissingEntry
    }

    #[cfg(windows)]
    pub fn is_discard_changed(&self) -> bool {
        self.0.kind() == RecoveryErrorKind::DiscardChanged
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

/// What is being typed outside the document itself, for a draft that holds it too. The open document
/// does not change.
#[derive(Clone, Debug)]
pub enum TypedStory {
    /// An editing screen (바탕쪽, 머리말/꼬리말, 각주/미주, 숨은 설명): what it edits and holds now.
    Screen { target: crate::HiddenCommentAddress, story: Vec<u8> },
    /// A memo or form box being typed in.
    Box(crate::annotations::AnnotationEdit),
}

pub struct DraftSnapshot(RecoverySnapshot, RecoveryReadEvidence, Option<(u32, DraftTextBoxSelection)>);

/// Opaque file identity and content generation verified against the saved source at capture.
/// It records evidence for this draft and does not authorize a write to the source.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DraftSourceOrigin(pub(crate) [u8; 32]);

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

    /// The most paragraphs a text box story may hold for its last paragraph to carry a draft range.
    pub const MAX_STORY_PARAGRAPHS: usize = 32;

    /// Binds a range in the last paragraph of a multi-paragraph text box to the text of
    /// every paragraph. The record layout is unchanged: the digest is domain-separated,
    /// so a one-paragraph reader rejects the range and still restores the document.
    pub fn capture_story(owner: BodyObjectAddress, paragraphs: &[&str], range: (usize, usize)) -> Option<Self> {
        use sha2::{Digest, Sha256};
        let last = paragraphs.last()?;
        if !(2..=Self::MAX_STORY_PARAGRAPHS).contains(&paragraphs.len())
            || !last.is_char_boundary(range.0) || !last.is_char_boundary(range.1)
            || paragraphs.iter().any(|paragraph| paragraph.chars().any(char::is_control))
        {
            return None;
        }
        let mut digest = Sha256::new();
        digest.update(b"jueony.draft.text-box.story.v1\0");
        digest.update((paragraphs.len() as u32).to_le_bytes());
        for paragraph in paragraphs {
            digest.update((paragraph.len() as u64).to_le_bytes());
            digest.update(paragraph.as_bytes());
        }
        let selection = Self { owner, range, text: digest.finalize().into() };
        selection.encode()?;
        Some(selection)
    }

    /// Returns the range only for the same owner and the same complete story.
    pub fn restore_story(self, owner: BodyObjectAddress, paragraphs: &[&str]) -> Option<(usize, usize)> {
        (Self::capture_story(owner, paragraphs, self.range)? == self).then_some(self.range)
    }

    /// A range in the last paragraph of a rotated text box with one or more paragraphs. The
    /// digest also binds the painted rotation in hundredths of a degree, so one-paragraph and
    /// story readers reject it and an unrotated or re-rotated box never receives it.
    pub fn capture_rotated(
        owner: BodyObjectAddress, rotation: f64, paragraphs: &[&str], range: (usize, usize),
    ) -> Option<Self> {
        use sha2::{Digest, Sha256};
        let last = paragraphs.last()?;
        let centidegrees = (rotation * 100.0).round();
        if !centidegrees.is_finite() || centidegrees.abs() > f64::from(i32::MAX) || centidegrees == 0.0
            || paragraphs.len() > Self::MAX_STORY_PARAGRAPHS
            || !last.is_char_boundary(range.0) || !last.is_char_boundary(range.1)
            || paragraphs.iter().any(|paragraph| paragraph.chars().any(char::is_control))
        {
            return None;
        }
        let mut digest = Sha256::new();
        digest.update(b"jueony.draft.text-box.rotated.v1\0");
        digest.update((centidegrees as i32).to_le_bytes());
        digest.update((paragraphs.len() as u32).to_le_bytes());
        for paragraph in paragraphs {
            digest.update((paragraph.len() as u64).to_le_bytes());
            digest.update(paragraph.as_bytes());
        }
        let selection = Self { owner, range, text: digest.finalize().into() };
        selection.encode()?;
        Some(selection)
    }

    pub fn restore_rotated(self, owner: BodyObjectAddress, rotation: f64, paragraphs: &[&str]) -> Option<(usize, usize)> {
        (Self::capture_rotated(owner, rotation, paragraphs, self.range)? == self).then_some(self.range)
    }

    /// The most group levels a group child path may cross.
    pub const MAX_GROUP_PATH: usize = 8;

    /// A range in the one-line text box of a group child. `group` is the root body group and
    /// `path` the child index at each group level (one for a direct child, up to eight for deep groups).
    /// The digest binds the path and the line, so text box readers never accept it.
    pub fn capture_group(group: BodyObjectAddress, path: &[usize], text: &str, range: (usize, usize)) -> Option<Self> {
        use sha2::{Digest, Sha256};
        if !(1..=Self::MAX_GROUP_PATH).contains(&path.len()) || text.is_empty() || text.chars().any(char::is_control)
            || !text.is_char_boundary(range.0) || !text.is_char_boundary(range.1)
        {
            return None;
        }
        let mut digest = Sha256::new();
        digest.update(b"jueony.draft.group-child.v1\0");
        digest.update((path.len() as u32).to_le_bytes());
        for &child in path {
            digest.update(u32::try_from(child).ok()?.to_le_bytes());
        }
        digest.update((text.len() as u64).to_le_bytes());
        digest.update(text.as_bytes());
        let selection = Self { owner: group, range, text: digest.finalize().into() };
        selection.encode()?;
        Some(selection)
    }

    pub fn restore_group(self, group: BodyObjectAddress, path: &[usize], text: &str) -> Option<(usize, usize)> {
        (Self::capture_group(group, path, text, self.range)? == self).then_some(self.range)
    }

    /// A range in the last paragraph of a text box inside a direct table cell. The owner is
    /// the table; the digest binds the cell, cell paragraph and shape control with every story
    /// paragraph, so body text box, story, rotated and group readers never accept it.
    pub fn capture_cell(owner: crate::CellTextBoxAddress, paragraphs: &[&str], range: (usize, usize)) -> Option<Self> {
        use sha2::{Digest, Sha256};
        let last = paragraphs.last()?;
        if paragraphs.len() > Self::MAX_STORY_PARAGRAPHS
            || !last.is_char_boundary(range.0) || !last.is_char_boundary(range.1)
            || paragraphs.iter().any(|paragraph| paragraph.chars().any(char::is_control))
        {
            return None;
        }
        let mut digest = Sha256::new();
        digest.update(b"jueony.draft.cell-text-box.v1\0");
        for index in [owner.cell, owner.paragraph, owner.control] {
            digest.update(u32::try_from(index).ok()?.to_le_bytes());
        }
        digest.update((paragraphs.len() as u32).to_le_bytes());
        for paragraph in paragraphs {
            digest.update((paragraph.len() as u64).to_le_bytes());
            digest.update(paragraph.as_bytes());
        }
        let selection = Self { owner: owner.table, range, text: digest.finalize().into() };
        selection.encode()?;
        Some(selection)
    }

    pub fn restore_cell(self, owner: crate::CellTextBoxAddress, paragraphs: &[&str]) -> Option<(usize, usize)> {
        (Self::capture_cell(owner, paragraphs, self.range)? == self).then_some(self.range)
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

    #[cfg(windows)]
    pub fn try_claim_restore(&self, id: &DraftId) -> Result<Option<DraftRestoreClaim>, DraftRecoveryError> {
        self.store.try_claim_restore(&id.0)
            .map(|claim| claim.map(|claim| DraftRestoreClaim { _claim: claim }))
            .map_err(DraftRecoveryError)
    }

    pub fn drafts(&self) -> Result<Vec<DraftId>, DraftRecoveryError> {
        self.store.entries().map(|ids| ids.into_iter().map(DraftId).collect()).map_err(DraftRecoveryError)
    }

    pub fn read(&self, id: &DraftId) -> Result<Option<DraftSnapshot>, DraftRecoveryError> {
        self.store.read_with_integrity(&id.0)
            .map(|snapshot| snapshot.map(|(snapshot, verified)| DraftSnapshot(snapshot, verified, None)))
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

    #[cfg(windows)]
    pub fn inspect_for_discard(
        &self, id: &DraftId,
    ) -> Result<Option<(Option<DocumentFormat>, DraftDiscardApproval)>, DraftRecoveryError> {
        self.store.inspect_for_discard(&id.0)
            .map(|row| row.map(|(format, approval)| (format, DraftDiscardApproval(approval))))
            .map_err(DraftRecoveryError)
    }

    #[cfg(windows)]
    pub fn check_discard(&self, approval: &DraftDiscardApproval) -> Result<bool, DraftRecoveryError> {
        self.store.check_discard(&approval.0).map_err(DraftRecoveryError)
    }

    #[cfg(windows)]
    pub fn discard_approved(&self, approval: DraftDiscardApproval) -> Result<bool, DraftRecoveryError> {
        self.store.discard_approved(approval.0).map_err(DraftRecoveryError)
    }

    /// Publishes only optional selection evidence. The exact primary draft must already exist.
    pub fn publish_prepared_selection<G>(
        &self, id: &DraftId, snapshot: &DraftSnapshot, activation: impl FnOnce() -> Option<G>,
    ) -> bool {
        let Some((page, selection)) = snapshot.2 else { return false };
        let mut editor = crate::open();
        let Ok(version) = snapshot.restore(&mut editor) else { return false };
        let Ok(layout) = editor.page_layout(version, page..page + 1) else { return false };
        let owner = selection.owner();
        let [rendered] = layout.pages.as_slice() else { return false };
        let [item] = rendered.text_boxes.as_slice() else { return false };
        if rendered.index != page || item.owner != owner {
            return false;
        }
        let Some(index) = owner.anchor.index.checked_add(1) else { return false };
        let following = Paragraph { index, ..owner.anchor };
        if ![owner.anchor, following].into_iter().any(|paragraph| {
            editor.caret_rect(version, crate::TextPosition { paragraph, byte: 0 })
                .is_ok_and(|rect| rect.page_index == page)
        }) {
            return false;
        }
        let mut candidate = snapshot.0.clone();
        candidate.text_box = Some(selection);
        let encoded = if item.restorable_selection {
            let Ok(value) = editor.body_object_text(version, owner, crate::BodyObjectStory::TextBox, 0) else { return false };
            encode_captured_page_candidate(&id.0, &candidate, page, layout.total_pages, owner, value)
        } else {
            // A multi-paragraph story binds the range in its last paragraph to every paragraph.
            let Some(story) = text_box_story(&editor, version, owner) else { return false };
            if !story_item_supported(item, story.len()) {
                return false;
            }
            let story: Vec<&str> = story.iter().map(String::as_str).collect();
            crate::recovery_store::encode_verified_page_candidate(&id.0, &candidate, page, layout.total_pages,
                |selection| selection.restore_story(owner, &story).is_some())
        };
        let Some(bytes) = encoded else { return false };
        self.store.publish_companion_candidate(&id.0, &candidate, page, &bytes, activation, |stage, path| {
            stage.persist(path).map(|_| ()).map_err(|error| error.error)
        }).is_ok()
    }
}

/// Whether the engine marks the last of `paragraphs` paragraphs of `item` as a supported edit target.
pub fn story_item_supported(item: &crate::PageTextBox, paragraphs: usize) -> bool {
    // Captioned boxes carry their own count; the plain flags stay unset for them.
    if paragraphs >= 2 && item.captioned_story_paragraphs == Some(paragraphs) {
        return true;
    }
    match paragraphs {
        2 => item.restorable_second_paragraph,
        3 => item.restorable_middle_paragraph,
        4..=DraftTextBoxSelection::MAX_STORY_PARAGRAPHS => item.restorable_plain_paragraph_count == Some(paragraphs),
        _ => false,
    }
}

/// Every paragraph of a direct text box story with two to [`DraftTextBoxSelection::MAX_STORY_PARAGRAPHS`] paragraphs.
pub fn text_box_story(editor: &Jueony, version: DocumentVersion, owner: BodyObjectAddress) -> Option<Vec<String>> {
    let mut paragraphs = Vec::new();
    loop {
        match editor.body_object_text(version, owner, crate::BodyObjectStory::TextBox, paragraphs.len()) {
            Ok(text) if paragraphs.len() < DraftTextBoxSelection::MAX_STORY_PARAGRAPHS => paragraphs.push(text.to_owned()),
            Ok(_) => return None,
            Err(DocumentError::InvalidRange) => break,
            Err(_) => return None,
        }
    }
    (paragraphs.len() >= 2).then_some(paragraphs)
}

impl DraftSnapshot {
    pub fn capture(
        editor: &Jueony,
        version: DocumentVersion,
        format: DocumentFormat,
    ) -> Result<Self, DocumentError> {
        Self::capture_typed(editor, version, format, &[])
    }

    /// [`Self::capture`] with what is being typed outside the document put into the draft.
    pub fn capture_typed(
        editor: &Jueony, version: DocumentVersion, format: DocumentFormat, typed: &[TypedStory],
    ) -> Result<Self, DocumentError> {
        let bytes = if typed.is_empty() { editor.encode_draft(version, format)? } else { editor.encode_typed_draft(version, format, typed)? };
        // An encrypted draft holds no plain content, so it names no original for a conversion.
        #[cfg(windows)]
        if editor.document_protection(version).open_password {
            return Ok(Self(RecoverySnapshot { version, format, bytes, text_box: None, metadata: None, origin: None, scope: None },
                RecoveryReadEvidence::default(), None));
        }
        // Keep the draft publishable even if its saved source cannot be verified.
        #[cfg(windows)]
        let origin = editor.verified_streaming_view_source(version).ok().map(|source| DraftSourceOrigin(source.generation.0));
        // The original's identity lets a protected conversion find this plain draft later.
        #[cfg(windows)]
        let scope = origin.and_then(|_| editor.recovery_scope_key(version).ok());
        #[cfg(not(windows))]
        let origin = None;
        #[cfg(not(windows))]
        let scope = None;
        Ok(Self(RecoverySnapshot { version, format, bytes, text_box: None, metadata: None, origin, scope }, RecoveryReadEvidence::default(), None))
    }

    /// Legacy, unbound and unverifiable captures can still be restored without this evidence.
    pub fn source_origin(&self) -> Option<DraftSourceOrigin> { self.0.origin }

    /// The original file's identity, recorded only for a draft captured from a verified binding.
    pub fn source_scope(&self) -> Option<crate::RecoveryScopeKey> { self.0.scope }

    pub fn with_text_box_selection(mut self, selection: Option<DraftTextBoxSelection>) -> Self {
        self.0.text_box = selection;
        self.1 = RecoveryReadEvidence::default();
        self.2 = None;
        self
    }

    pub fn text_box_selection(&self) -> Option<DraftTextBoxSelection> {
        self.0.text_box
    }

    /// Separately exposes a v4 selection with its verified zero-based capture page.
    pub fn captured_text_box_selection(&self) -> Option<(u32, DraftTextBoxSelection)> {
        self.1.captured_text_box
    }

    /// Records the live selection claim. The publisher validates it against the serialized draft.
    pub fn prepare_later_text_box_selection(&mut self, page: u32, selection: DraftTextBoxSelection) {
        self.2 = ((2..u32::MAX).contains(&page) && self.0.text_box.is_none())
            .then_some((page, selection));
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

    /// Whether the draft is encrypted under the password of the document it was taken from.
    #[cfg(windows)]
    pub fn needs_password(&self) -> bool {
        crate::adapters::protected_format::is_password_protected(&self.0.bytes)
    }

    /// As `restore` for an encrypted draft; the opened document keeps the password.
    #[cfg(windows)]
    pub fn restore_with_password(&self, editor: &mut Jueony, password: &[u8]) -> Result<DocumentVersion, DocumentError> {
        editor.open_protected_draft(&self.0.bytes, self.0.format, password)
    }
}

#[cfg(all(test, windows))]
#[test]
fn public_recovery_diagnostics_distinguish_directory_and_publish_failure() {
    use std::fs;
    use crate::{Paragraph, ReplaceText, TextRange};

    let scratch = tempfile::tempdir().unwrap();
    let missing = scratch.path().join("synthetic-private-path");
    let directory = DraftRecovery::open(&missing).err().unwrap();
    let diagnostic = directory.diagnostic();
    assert!(diagnostic.contains("phase=Directory") && diagnostic.contains("io_kind=Some(NotFound)"));
    assert!(!diagnostic.contains("synthetic-private-path"));

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let directory = scratch.path().join(format!("{format:?}"));
        fs::create_dir(&directory).unwrap();
        let recovery = DraftRecovery::open(&directory).unwrap();
        let mut editor = crate::open();
        let first = editor.create_document().unwrap();
        let id = recovery.publish(None, &DraftSnapshot::capture(&editor, first, format).unwrap()).unwrap();
        let path = fs::read_dir(&directory).unwrap().map(|entry| entry.unwrap().path())
            .find(|entry| entry.extension().is_some_and(|ext| ext == "snapshot")).unwrap();
        let original = fs::read(&path).unwrap();
        let second = editor.replace_text(ReplaceText {
            version: first, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "synthetic",
        }).unwrap();
        let updated = DraftSnapshot::capture(&editor, second, format).unwrap();
        let mutable = fs::metadata(&path).unwrap().permissions();
        let mut readonly = mutable.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&path, readonly).unwrap();
        let result = recovery.publish(Some(&id), &updated);
        fs::set_permissions(&path, mutable).unwrap();
        let diagnostic = result.unwrap_err().diagnostic();
        assert!(diagnostic.contains("phase=Publish") && diagnostic.contains("os_code=Some(5)"), "{diagnostic}");
        assert!(!diagnostic.contains(".snapshot"));
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(recovery.drafts().unwrap(), [id.clone()]);
        assert!(!fs::read_dir(&directory).unwrap().any(|entry| {
            entry.unwrap().file_name().to_string_lossy().starts_with(".stage-")
        }));
        assert_eq!(recovery.publish(Some(&id), &updated).unwrap(), id);
        let reopened = DraftRecovery::open(&directory).unwrap();
        let mut editor = crate::open();
        let restored = reopened.read(&id).unwrap().unwrap().restore(&mut editor).unwrap();
        assert_eq!(editor.paragraph(restored, Paragraph { section: 0, index: 0 }).unwrap(), "synthetic");
        println!("{format:?}: {diagnostic}; old bytes preserved, same-ID retry reopened");
    }
    println!("missing directory: {}", directory.diagnostic());
}

#[cfg(test)]
#[test]
fn g091_story_selection_binds_every_paragraph_and_keeps_the_record_layout() {
    let owner = BodyObjectAddress { anchor: Paragraph { section: 0, index: 3 }, control: 2 };
    let story = ["가😀다", "", "나😀끝"];
    let range = ("나😀".len(), 0);
    assert!(DraftTextBoxSelection::capture_story(owner, &story, (1, 0)).is_none());
    assert!(DraftTextBoxSelection::capture_story(owner, &story[2..], range).is_none());
    assert!(DraftTextBoxSelection::capture_story(owner, &["가", "나\r\n다"], (0, 0)).is_none());
    let many = vec!["문단"; DraftTextBoxSelection::MAX_STORY_PARAGRAPHS + 1];
    assert!(DraftTextBoxSelection::capture_story(owner, &many, (0, 0)).is_none());
    assert!(DraftTextBoxSelection::capture_story(owner, &many[1..], (6, 0)).is_some());

    let selected = DraftTextBoxSelection::capture_story(owner, &story, range).unwrap();
    assert_eq!(selected.owner(), owner);
    assert_eq!(selected.restore_story(owner, &story), Some(range));
    // The fixed 52-byte record round-trips the same owner, range and digest.
    assert_eq!(DraftTextBoxSelection::decode(selected.encode().unwrap()), selected);
    for changed in [["가😀다", "", "나😀끝!"], ["가😀나", "", "나😀끝"], ["가😀다", " ", "나😀끝"]] {
        assert_eq!(selected.restore_story(owner, &changed), None, "{changed:?}");
    }
    // Paragraph boundaries are part of the digest, not only the joined text.
    assert_eq!(selected.restore_story(owner, &["가😀다", "나😀끝"]), None);
    assert_eq!(DraftTextBoxSelection::capture_story(owner, &["가", "나다"], (0, 0)).unwrap()
        .restore_story(owner, &["가나", "다"]), None);
    assert_eq!(selected.restore_story(BodyObjectAddress { control: 3, ..owner }, &story), None);
    // One-paragraph and story records never validate each other.
    assert_eq!(selected.restore(owner, "나😀끝"), None);
    assert_eq!(selected.restore(owner, "가😀다\r\n\r\n나😀끝"), None);
    let single = DraftTextBoxSelection::capture(owner, "나😀끝", range).unwrap();
    assert_eq!(single.restore_story(owner, &story), None);
    assert_ne!(single, selected);
}

#[cfg(test)]
#[test]
fn g091_rotated_selection_binds_rotation_and_rejects_other_record_kinds() {
    let owner = BodyObjectAddress { anchor: Paragraph { section: 0, index: 0 }, control: 2 };
    let story = ["가😀다", "나😀끝"];
    let range = ("나😀".len(), 0);
    let rotated = DraftTextBoxSelection::capture_rotated(owner, 15.0, &story, range).unwrap();
    assert_eq!(rotated.restore_rotated(owner, 15.0, &story), Some(range));
    assert_eq!(rotated.restore_rotated(owner, 15.004, &story), Some(range), "hundredths of a degree");
    assert_eq!(rotated.restore_rotated(owner, 16.0, &story), None);
    assert_eq!(rotated.restore_rotated(owner, -15.0, &story), None);
    assert_eq!(rotated.restore_rotated(owner, 15.0, &["가😀다", "나😀끝!"]), None);
    assert_eq!(rotated.restore_rotated(BodyObjectAddress { control: 3, ..owner }, 15.0, &story), None);
    assert_eq!(rotated.restore_story(owner, &story), None);
    assert_eq!(rotated.restore(owner, "나😀끝"), None);
    assert!(DraftTextBoxSelection::capture_rotated(owner, 0.0, &story, range).is_none(), "unrotated boxes use the other records");
    assert!(DraftTextBoxSelection::capture_rotated(owner, f64::NAN, &story, range).is_none());
    let single = DraftTextBoxSelection::capture_rotated(owner, 15.0, &["가😀다"], (3, 0)).unwrap();
    assert_eq!(single.restore_rotated(owner, 15.0, &["가😀다"]), Some((3, 0)));
    assert_eq!(single.restore(owner, "가😀다"), None);
    assert_eq!(DraftTextBoxSelection::capture(owner, "가😀다", (3, 0)).unwrap().restore_rotated(owner, 15.0, &["가😀다"]), None);
    assert_eq!(DraftTextBoxSelection::decode(rotated.encode().unwrap()), rotated);
}

#[cfg(test)]
#[test]
fn g091_group_child_selection_binds_the_child_path_and_line() {
    let group = BodyObjectAddress { anchor: Paragraph { section: 0, index: 1 }, control: 0 };
    let range = ("둘째".len(), "둘째".len());
    let direct = DraftTextBoxSelection::capture_group(group, &[1], "둘째 칸", range).unwrap();
    assert_eq!(direct.owner(), group);
    assert_eq!(direct.restore_group(group, &[1], "둘째 칸"), Some(range));
    assert_eq!(direct.restore_group(group, &[0], "둘째 칸"), None, "another child");
    assert_eq!(direct.restore_group(group, &[1, 0], "둘째 칸"), None, "a nested path");
    assert_eq!(direct.restore_group(group, &[1], "둘째 칠"), None, "another line");
    assert_eq!(direct.restore_group(BodyObjectAddress { control: 1, ..group }, &[1], "둘째 칸"), None);
    assert_eq!(direct.restore(group, "둘째 칸"), None, "text box records never match");
    assert_eq!(direct.restore_story(group, &["둘째 칸", "x"]), None);
    let nested = DraftTextBoxSelection::capture_group(group, &[1, 0], "둘째 칸", range).unwrap();
    assert_ne!(nested, direct);
    assert_eq!(nested.restore_group(group, &[1, 0], "둘째 칸"), Some(range));
    let deep = DraftTextBoxSelection::capture_group(group, &[1, 0, 2], "둘째 칸", range).unwrap();
    assert_ne!(deep, nested, "a deep path is bound like the others");
    assert_eq!(deep.restore_group(group, &[1, 0, 2], "둘째 칸"), Some(range));
    assert_eq!(deep.restore_group(group, &[1, 0], "둘째 칸"), None);
    for invalid in [&[][..], &[0; DraftTextBoxSelection::MAX_GROUP_PATH + 1][..]] {
        assert!(DraftTextBoxSelection::capture_group(group, invalid, "둘째 칸", range).is_none());
    }
    assert!(DraftTextBoxSelection::capture_group(group, &[1], "", (0, 0)).is_none());
    assert!(DraftTextBoxSelection::capture_group(group, &[1], "둘째 칸", (1, 1)).is_none());
    assert_eq!(DraftTextBoxSelection::decode(nested.encode().unwrap()), nested);
}

#[cfg(test)]
#[test]
fn g091_cell_text_box_selection_binds_the_cell_path_and_story() {
    let table = BodyObjectAddress { anchor: Paragraph { section: 0, index: 2 }, control: 0 };
    let owner = crate::CellTextBoxAddress { table, cell: 3, paragraph: 0, control: 1 };
    let range = ("셀".len(), "셀 글상자".len());
    let story = ["첫 줄", "셀 글상자"];
    let selection = DraftTextBoxSelection::capture_cell(owner, &story, range).unwrap();
    assert_eq!(selection.owner(), table);
    assert_eq!(selection.restore_cell(owner, &story), Some(range));
    for other in [
        crate::CellTextBoxAddress { cell: 2, ..owner },
        crate::CellTextBoxAddress { paragraph: 1, ..owner },
        crate::CellTextBoxAddress { control: 0, ..owner },
        crate::CellTextBoxAddress { table: BodyObjectAddress { control: 1, ..table }, ..owner },
    ] {
        assert_eq!(selection.restore_cell(other, &story), None, "{other:?}");
    }
    assert_eq!(selection.restore_cell(owner, &["첫 줄", "셀 글상자!"]), None, "another last paragraph");
    assert_eq!(selection.restore_cell(owner, &["셀 글상자"]), None, "another story");
    assert_eq!(selection.restore(table, "셀 글상자"), None, "body text box records never match");
    assert_eq!(selection.restore_story(table, &story), None);
    assert_eq!(selection.restore_group(table, &[3], "셀 글상자"), None);
    let single = DraftTextBoxSelection::capture_cell(owner, &["셀 글상자"], range).unwrap();
    assert_ne!(single, selection);
    assert!(DraftTextBoxSelection::capture_cell(owner, &[], (0, 0)).is_none());
    assert!(DraftTextBoxSelection::capture_cell(owner, &["셀\n글상자"], (0, 0)).is_none());
    assert!(DraftTextBoxSelection::capture_cell(owner, &story, (1, 1)).is_none());
    assert_eq!(DraftTextBoxSelection::decode(selection.encode().unwrap()), selection);
}
