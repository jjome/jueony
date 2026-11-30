use serde::{Deserialize, Serialize};

use crate::{DocumentVersion, HeaderFooterAddress, HeaderFooterKind, Jueony, TextPosition};
use crate::story_evidence::StoryEvidenceFingerprint;

use std::{io::Write, path::PathBuf};

use super::{
    CellDocumentFingerprint, DocumentContentFingerprint, StoredBodySelection, ViewPreferencesError,
    ViewPreferencesStore, ViewSourceGeneration, checked_directory, lock_writers, snapshot_bytes,
    text_box_view::TextBoxView,
};

const TWO_PARAGRAPH_RECORD_LIMIT: u64 = 2048;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TwoParagraphStorySelection {
    fingerprint: CellDocumentFingerprint,
    generation: ViewSourceGeneration,
    owner: StoryOwner,
    page: u32,
    text: DocumentContentFingerprint,
    styles: [[u8; 32]; 2],
    range: (usize, usize),
    /// Owner, host context, text and per-paragraph format digest of the story.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evidence: Option<StoryEvidenceFingerprint>,
}

impl TwoParagraphStorySelection {
    /// Binds the selection to the story evidence read when it was made.
    pub fn bind_evidence(mut self, evidence: StoryEvidenceFingerprint) -> Self {
        self.evidence = Some(evidence);
        self
    }

    /// Hands the record on to `restore` only while the story evidence matches.
    /// A record written before story evidence existed carries none and passes.
    /// `restore` itself rejects a record that still carries evidence.
    pub fn for_evidence(mut self, current: Option<StoryEvidenceFingerprint>) -> Option<Self> {
        let stored = self.evidence.take();
        stored.is_none_or(|stored| current == Some(stored)).then_some(self)
    }

    pub fn capture(
        fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        owner: HeaderFooterAddress, page: u32, text: &str, styles: [[u8; 32]; 2],
        range: (usize, usize),
    ) -> Option<Self> {
        if text.split("\r\n").count() != 2 || !TextBoxView::paragraph_range_is_valid(text, range) {
            return None;
        }
        Some(Self {
            fingerprint, generation, owner: owner.try_into().ok()?, page,
            text: DocumentContentFingerprint::of(text.as_bytes()), styles, range, evidence: None,
        })
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        owner: HeaderFooterAddress, page: u32, text: &str, styles: [[u8; 32]; 2],
    ) -> Option<(usize, usize)> {
        (Self::capture(fingerprint, generation, owner, page, text, styles, self.range)? == self)
            .then_some(self.range)
    }
}

pub struct TwoParagraphStorySnapshot {
    target: PathBuf,
    bytes: Option<Vec<u8>>,
    pub selection: Option<TwoParagraphStorySelection>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TwoParagraphStoryRecord {
    schema: u32,
    selection: TwoParagraphStorySelection,
}

impl ViewPreferencesStore {
    pub fn load_two_paragraph_story(
        &self, kind: HeaderFooterKind,
    ) -> Result<TwoParagraphStorySnapshot, ViewPreferencesError> {
        self.load_two_paragraph_story_at(self.two_paragraph_story_path(kind)?, kind)
    }

    /// Loads the selection kept for one header or footer declaration. Each
    /// declaration has its own record; a record of the earlier single slot is
    /// read while the declaration has none of its own.
    pub fn load_two_paragraph_story_for(
        &self, owner: HeaderFooterAddress,
    ) -> Result<TwoParagraphStorySnapshot, ViewPreferencesError> {
        let story = StoryOwner::try_from(owner)?;
        let mut snapshot = self.load_two_paragraph_story_at(self.two_paragraph_story_owner_path(story)?, owner.kind)?;
        if snapshot.bytes.is_none() {
            snapshot.selection = self.load_two_paragraph_story(owner.kind).ok()
                .and_then(|earlier| earlier.selection).filter(|selection| selection.owner == story);
        } else if snapshot.selection.is_some_and(|selection| selection.owner != story) {
            return Err(ViewPreferencesError::Conflict);
        }
        Ok(snapshot)
    }

    pub fn save_two_paragraph_story_for(
        &self, expected: &TwoParagraphStorySnapshot, selection: TwoParagraphStorySelection,
    ) -> Result<(), ViewPreferencesError> {
        self.save_two_paragraph_story_at(self.two_paragraph_story_owner_path(selection.owner)?, expected, selection)
    }

    fn load_two_paragraph_story_at(
        &self, target: PathBuf, kind: HeaderFooterKind,
    ) -> Result<TwoParagraphStorySnapshot, ViewPreferencesError> {
        let _directory = checked_directory(&self.directory)?;
        let bytes = snapshot_bytes(&target, TWO_PARAGRAPH_RECORD_LIMIT)?;
        let selection = bytes.as_deref().map(|value| {
            let record: TwoParagraphStoryRecord = serde_json::from_slice(value)
                .map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
            if record.schema != 1 {
                return Err(ViewPreferencesError::UnsupportedSchema(record.schema));
            }
            if record.selection.fingerprint.scope != self.cell_scope()
                || record.selection.owner.kind != kind.into()
            {
                return Err(ViewPreferencesError::Conflict);
            }
            Ok(record.selection)
        }).transpose()?;
        Ok(TwoParagraphStorySnapshot { target, bytes, selection })
    }

    pub fn save_two_paragraph_story(
        &self, expected: &TwoParagraphStorySnapshot, selection: TwoParagraphStorySelection,
    ) -> Result<(), ViewPreferencesError> {
        self.save_two_paragraph_story_at(self.two_paragraph_story_path(selection.owner.kind.into())?, expected, selection)
    }

    fn save_two_paragraph_story_at(
        &self, target: PathBuf, expected: &TwoParagraphStorySnapshot, selection: TwoParagraphStorySelection,
    ) -> Result<(), ViewPreferencesError> {
        let _directory = checked_directory(&self.directory)?;
        if target != expected.target || selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        let _writer = lock_writers(&self.lock)?;
        let check_snapshot = || {
            if snapshot_bytes(&target, TWO_PARAGRAPH_RECORD_LIMIT)? != expected.bytes {
                return Err(ViewPreferencesError::Conflict);
            }
            Ok(())
        };
        check_snapshot()?;
        if expected.selection == Some(selection) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&TwoParagraphStoryRecord { schema: 1, selection })
            .map_err(|_| ViewPreferencesError::InvalidEntry)?;
        let mut stage = tempfile::NamedTempFile::new_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        check_snapshot()?;
        if expected.bytes.is_some() {
            stage.persist(target)
        } else {
            stage.persist_noclobber(target)
        }.map_err(|error| error.error)?;
        Ok(())
    }

    fn two_paragraph_story_path(&self, kind: HeaderFooterKind) -> Result<PathBuf, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        Ok(self.target.with_extension(two_paragraph_story_extension(kind)))
    }

    fn two_paragraph_story_owner_path(&self, owner: StoryOwner) -> Result<PathBuf, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let base = two_paragraph_story_extension(owner.kind.into());
        Ok(self.target.with_extension(super::footnote_view::owner_extension(base, &owner.key())))
    }
}

fn two_paragraph_story_extension(kind: HeaderFooterKind) -> &'static str {
    match kind {
        HeaderFooterKind::Header => "header-two-paragraphs.json",
        HeaderFooterKind::Footer => "footer-two-paragraphs.json",
    }
}

/// Paragraph counts handled by the read-only multi-paragraph header/footer
/// view. Two paragraphs keep their own record above.
pub const STORY_VIEW_PARAGRAPHS: std::ops::RangeInclusive<usize> = 3..=16;

/// A directed selection in a read-only header or footer of three to eight
/// paragraphs, bound to its owner, page, text and each paragraph's format.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParagraphStorySelection {
    fingerprint: CellDocumentFingerprint,
    generation: ViewSourceGeneration,
    owner: StoryOwner,
    page: u32,
    text: DocumentContentFingerprint,
    paragraphs: u8,
    /// Digest of the paragraphs' format digests in story order.
    styles: [u8; 32],
    range: (usize, usize),
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evidence: Option<StoryEvidenceFingerprint>,
}

fn styles_digest(styles: &[[u8; 32]]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(b"Jueony.StoryParagraphStyles.v1\0");
    for style in styles {
        hash.update(style);
    }
    hash.finalize().into()
}

pub type ParagraphStorySnapshot = super::footnote_view::ScopedSelectionSnapshot<ParagraphStorySelection>;

impl ParagraphStorySelection {
    pub fn range_is_valid(text: &str, styles: &[[u8; 32]], range: (usize, usize)) -> bool {
        let paragraphs = text.split("\r\n").count();
        STORY_VIEW_PARAGRAPHS.contains(&paragraphs) && styles.len() == paragraphs
            && text.encode_utf16().take(4097).count() <= 4096
            && TextBoxView::story_range_is_valid(text, range)
    }

    pub fn capture(
        fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        owner: HeaderFooterAddress, page: u32, text: &str, styles: &[[u8; 32]], range: (usize, usize),
    ) -> Option<Self> {
        if !Self::range_is_valid(text, styles, range) {
            return None;
        }
        Some(Self {
            fingerprint, generation, owner: owner.try_into().ok()?, page,
            text: DocumentContentFingerprint::of(text.as_bytes()), paragraphs: u8::try_from(styles.len()).ok()?,
            styles: styles_digest(styles), range, evidence: None,
        })
    }

    /// Binds the selection to the story evidence read when it was made.
    pub fn bind_evidence(mut self, evidence: StoryEvidenceFingerprint) -> Self {
        self.evidence = Some(evidence);
        self
    }

    /// Restores the range only for the same owner, page, text, paragraph
    /// formats, file generation and, when recorded, story evidence.
    pub fn restore(
        &self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        owner: HeaderFooterAddress, page: u32, text: &str, styles: &[[u8; 32]],
        evidence: Option<StoryEvidenceFingerprint>,
    ) -> Option<(usize, usize)> {
        if self.evidence.is_some_and(|stored| evidence != Some(stored)) {
            return None;
        }
        let mut current = Self::capture(fingerprint, generation, owner, page, text, styles, self.range)?;
        current.evidence = self.evidence;
        (current == *self).then_some(self.range)
    }
}

impl ViewPreferencesStore {
    /// Loads the selection kept for one header or footer declaration.
    pub fn load_paragraph_story(&self, owner: HeaderFooterAddress) -> Result<ParagraphStorySnapshot, ViewPreferencesError> {
        let story = StoryOwner::try_from(owner)?;
        let scope = self.cell_scope();
        self.load_scoped_selection(&paragraph_story_extension(story), move |selection: &ParagraphStorySelection| {
            selection.fingerprint.scope == scope && selection.owner == story
                && STORY_VIEW_PARAGRAPHS.contains(&usize::from(selection.paragraphs))
        })
    }

    pub fn save_paragraph_story(
        &self, expected: &ParagraphStorySnapshot, selection: ParagraphStorySelection,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(&paragraph_story_extension(selection.owner), expected, selection)
    }
}

fn paragraph_story_extension(owner: StoryOwner) -> String {
    let base = match HeaderFooterKind::from(owner.kind) {
        HeaderFooterKind::Header => "header-paragraphs.json",
        HeaderFooterKind::Footer => "footer-paragraphs.json",
    };
    super::footnote_view::owner_extension(base, &owner.key())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoryKind {
    Header,
    Footer,
}

impl From<HeaderFooterKind> for StoryKind {
    fn from(kind: HeaderFooterKind) -> Self {
        match kind {
            HeaderFooterKind::Header => Self::Header,
            HeaderFooterKind::Footer => Self::Footer,
        }
    }
}

impl From<StoryKind> for HeaderFooterKind {
    fn from(kind: StoryKind) -> Self {
        match kind {
            StoryKind::Header => Self::Header,
            StoryKind::Footer => Self::Footer,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoryPages {
    All,
    Even,
    Odd,
}

impl From<crate::HeaderFooterPages> for StoryPages {
    fn from(pages: crate::HeaderFooterPages) -> Self {
        use crate::HeaderFooterPages;
        match pages {
            HeaderFooterPages::All => Self::All,
            HeaderFooterPages::Even => Self::Even,
            HeaderFooterPages::Odd => Self::Odd,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoryOwner {
    section: u32,
    paragraph: u32,
    control: u32,
    kind: StoryKind,
    pages: StoryPages,
}

impl StoryOwner {
    /// File-name key of one declaration: section, paragraph, control and pages.
    fn key(self) -> String {
        let pages = match self.pages {
            StoryPages::All => "all",
            StoryPages::Even => "even",
            StoryPages::Odd => "odd",
        };
        format!("s{}-p{}-c{}-{pages}", self.section, self.paragraph, self.control)
    }
}

impl TryFrom<HeaderFooterAddress> for StoryOwner {
    type Error = ViewPreferencesError;

    fn try_from(owner: HeaderFooterAddress) -> Result<Self, Self::Error> {
        let narrow = |value| u32::try_from(value).map_err(|_| ViewPreferencesError::InvalidEntry);
        Ok(Self {
            section: narrow(owner.anchor.section)?,
            paragraph: narrow(owner.anchor.index)?,
            control: narrow(owner.control)?,
            kind: owner.kind.into(),
            pages: owner.pages.into(),
        })
    }
}

/// Directed selection in a supported header/footer and the original body caret.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredHeaderFooterSelection {
    fingerprint: CellDocumentFingerprint,
    page: u32,
    owner: StoryOwner,
    anchor: u32,
    focus: u32,
    body_return: StoredBodySelection,
    /// Owner, host context, text and format digest of the story. Records
    /// written before story evidence existed carry none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evidence: Option<StoryEvidenceFingerprint>,
}

/// Story evidence of an editable header or footer as the selection addresses it.
fn header_footer_evidence(
    editor: &Jueony, version: DocumentVersion, owner: HeaderFooterAddress, text: &str,
) -> Option<StoryEvidenceFingerprint> {
    editor.header_footer_story_evidence(version, owner)?.fingerprint(text)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RestoredHeaderFooterSelection {
    pub page: u32,
    pub owner: HeaderFooterAddress,
    pub anchor: usize,
    pub focus: usize,
    pub body_return: TextPosition,
}

impl StoredHeaderFooterSelection {
    pub(super) fn scope(&self) -> [u8; 32] {
        self.fingerprint.scope
    }
    pub fn capture(
        fingerprint: CellDocumentFingerprint, editor: &Jueony, version: DocumentVersion,
        selection: RestoredHeaderFooterSelection,
    ) -> Result<Self, ViewPreferencesError> {
        let narrow = |value| u32::try_from(value).map_err(|_| ViewPreferencesError::InvalidEntry);
        let body_return = StoredBodySelection::capture(
            fingerprint.content, selection.body_return, selection.body_return,
            |paragraph| editor.paragraph(version, paragraph).ok(),
        )?;
        let text = editor.header_footer_text(version, selection.owner).map_err(|_| ViewPreferencesError::InvalidEntry)?;
        let saved = Self {
            fingerprint, page: selection.page, owner: selection.owner.try_into()?,
            anchor: narrow(selection.anchor)?, focus: narrow(selection.focus)?, body_return,
            evidence: header_footer_evidence(editor, version, selection.owner, text),
        };
        saved.restore(fingerprint, editor, version)?;
        Ok(saved)
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, editor: &Jueony, version: DocumentVersion,
    ) -> Result<RestoredHeaderFooterSelection, ViewPreferencesError> {
        if fingerprint != self.fingerprint {
            return Err(ViewPreferencesError::DocumentChanged);
        }
        let owner = editor.page_header_footer(version, self.page, self.owner.kind.into())
            .map_err(|_| ViewPreferencesError::InvalidEntry)?
            .ok_or(ViewPreferencesError::InvalidEntry)?;
        if StoryOwner::try_from(owner)? != self.owner {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let text = editor.header_footer_text(version, owner).map_err(|_| ViewPreferencesError::InvalidEntry)?;
        let (anchor, focus) = (self.anchor as usize, self.focus as usize);
        if !text.is_char_boundary(anchor) || !text.is_char_boundary(focus) {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        if let Some(stored) = self.evidence {
            if header_footer_evidence(editor, version, owner, text) != Some(stored) {
                return Err(ViewPreferencesError::DocumentChanged);
            }
        }
        let (body_return, return_focus) = self.body_return.restore(
            fingerprint.content, |paragraph| editor.paragraph(version, paragraph).ok(),
        )?;
        if body_return != return_focus {
            return Err(ViewPreferencesError::InvalidBodyPosition);
        }
        Ok(RestoredHeaderFooterSelection { page: self.page, owner, anchor, focus, body_return })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HeaderFooterPages, Paragraph};

    fn owner(kind: HeaderFooterKind) -> HeaderFooterAddress {
        HeaderFooterAddress { anchor: Paragraph { section: 0, index: 0 }, control: 1, kind, pages: HeaderFooterPages::All }
    }

    fn evidence(byte: u8) -> StoryEvidenceFingerprint {
        serde_json::from_value(serde_json::to_value([byte; 32]).unwrap()).unwrap()
    }

    #[test]
    fn g099_three_and_four_paragraph_story_selection_is_bound_to_owner_page_text_and_formats() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "여러 문단 머리말" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.path().join("story.hwpx");
        std::fs::write(&source, b"synthetic source").unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        let fingerprint = store.cell_fingerprint_for_content(DocumentContentFingerprint::of(b"synthetic source")).unwrap();
        let generation = ViewSourceGeneration([9; 32]);
        let header = owner(HeaderFooterKind::Header);
        let text = "첫 문단 🙂\r\n둘째\r\n셋째 끝";
        let styles = [[1; 32], [2; 32], [1; 32]];
        let reverse = (text.len(), "첫 ".len());

        let saved = ParagraphStorySelection::capture(fingerprint, generation, header, 0, text, &styles, reverse).unwrap();
        assert_eq!(saved.restore(fingerprint, generation, header, 0, text, &styles, None), Some(reverse));
        // The same text with one paragraph's format changed is another story.
        assert_eq!(saved.restore(fingerprint, generation, header, 0, text, &[[1; 32], [3; 32], [1; 32]], None), None);
        assert_eq!(saved.restore(fingerprint, generation, header, 1, text, &styles, None), None);
        assert_eq!(saved.restore(fingerprint, ViewSourceGeneration([8; 32]), header, 0, text, &styles, None), None);
        assert_eq!(saved.restore(fingerprint, generation, HeaderFooterAddress { control: 2, ..header }, 0, text, &styles, None), None);
        assert_eq!(saved.restore(fingerprint, generation, owner(HeaderFooterKind::Footer), 0, text, &styles, None), None);
        assert_eq!(saved.restore(fingerprint, generation, header, 0, "첫 문단\r\n 🙂둘째\r\n셋째 끝", &styles, None), None);

        let carriage_return = text.find("\r\n").unwrap() + 1;
        assert!(ParagraphStorySelection::capture(fingerprint, generation, header, 0, text, &styles, (carriage_return, 0)).is_none());
        assert!(ParagraphStorySelection::capture(fingerprint, generation, header, 0, "가\r\n나", &[[1; 32]; 2], (0, 0)).is_none());
        assert!(ParagraphStorySelection::capture(fingerprint, generation, header, 0, text, &styles[..2], (0, 0)).is_none());
        let eight = "가\r\n나\r\n다\r\n라\r\n마\r\n바\r\n사\r\n아";
        let eight_styles = [[1; 32], [2; 32], [3; 32], [4; 32], [5; 32], [6; 32], [7; 32], [8; 32]];
        let longest = ParagraphStorySelection::capture(fingerprint, generation, header, 0, eight, &eight_styles, (eight.len(), 0)).unwrap();
        let mut reordered = eight_styles;
        reordered.swap(6, 7);
        assert_eq!(longest.restore(fingerprint, generation, header, 0, eight, &reordered, None), None);
        assert!(serde_json::to_vec(&longest).unwrap().len() < 1024);
        // Nine to sixteen paragraphs are kept like text box stories; seventeen are not.
        let rows = |count: usize| (0..count).map(|index| format!("문단{index}")).collect::<Vec<_>>().join("\r\n");
        let sixteen = rows(16);
        let widest = ParagraphStorySelection::capture(fingerprint, generation, header, 0, &sixteen, &[[7; 32]; 16], (sixteen.len(), 0)).unwrap();
        assert_eq!(widest.restore(fingerprint, generation, header, 0, &sixteen, &[[7; 32]; 16], None), Some((sixteen.len(), 0)));
        assert!(serde_json::to_vec(&widest).unwrap().len() < 1024);
        assert!(ParagraphStorySelection::capture(fingerprint, generation, header, 0, &rows(9), &[[1; 32]; 9], (0, 0)).is_some());
        assert!(ParagraphStorySelection::capture(fingerprint, generation, header, 0, &rows(17), &[[1; 32]; 17], (0, 0)).is_none());
        let four = "가\r\n나\r\n다\r\n라";
        assert!(ParagraphStorySelection::capture(fingerprint, generation, header, 0, four, &[[1; 32]; 4], (four.len(), 0)).is_some());

        // Story evidence is compared only when the record carries it.
        let bound = saved.clone().bind_evidence(evidence(5));
        assert_eq!(bound.restore(fingerprint, generation, header, 0, text, &styles, Some(evidence(5))), Some(reverse));
        assert_eq!(bound.restore(fingerprint, generation, header, 0, text, &styles, Some(evidence(6))), None);
        assert_eq!(bound.restore(fingerprint, generation, header, 0, text, &styles, None), None);
        assert_eq!(saved.restore(fingerprint, generation, header, 0, text, &styles, Some(evidence(6))), Some(reverse));

        let snapshot = store.load_paragraph_story(header).unwrap();
        assert!(snapshot.value().is_none());
        store.save_paragraph_story(&snapshot, bound.clone()).unwrap();
        assert_eq!(store.load_paragraph_story(header).unwrap().value(), Some(bound.clone()));
        assert!(store.load_paragraph_story(owner(HeaderFooterKind::Footer)).unwrap().value().is_none());
        assert!(matches!(store.save_paragraph_story(&snapshot, bound.clone()), Err(ViewPreferencesError::Conflict)));

        // Another declaration of the same kind keeps its own record.
        let odd = HeaderFooterAddress { control: 4, pages: HeaderFooterPages::Odd, ..header };
        let other = ParagraphStorySelection::capture(fingerprint, generation, odd, 1, text, &styles, (0, 0)).unwrap();
        let other_snapshot = store.load_paragraph_story(odd).unwrap();
        assert!(other_snapshot.value().is_none());
        store.save_paragraph_story(&other_snapshot, other.clone()).unwrap();
        assert_eq!(store.load_paragraph_story(odd).unwrap().value(), Some(other));
        assert_eq!(store.load_paragraph_story(header).unwrap().value(), Some(bound));
        assert!(store.load_two_paragraph_story(HeaderFooterKind::Header).unwrap().selection.is_none());
        assert_eq!(store.load().unwrap().value(), None);
        assert_eq!(std::fs::read(&source).unwrap(), b"synthetic source");
    }

    #[test]
    fn g099_two_paragraph_story_records_are_kept_per_declaration_and_read_the_earlier_slot() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "선언별 머리말" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.path().join("story.hwp");
        std::fs::write(&source, b"synthetic two stories").unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        let fingerprint = store.cell_fingerprint_for_content(DocumentContentFingerprint::of(b"synthetic two stories")).unwrap();
        let generation = ViewSourceGeneration([3; 32]);
        let text = "가🙂다\r\n라😀끝";
        let styles = [[1; 32], [2; 32]];
        let odd = HeaderFooterAddress { pages: HeaderFooterPages::Odd, ..owner(HeaderFooterKind::Header) };
        let even = HeaderFooterAddress { control: 2, pages: HeaderFooterPages::Even, ..odd };

        // A record in the earlier single slot is read for its own declaration only.
        let earlier = TwoParagraphStorySelection::capture(fingerprint, generation, odd, 0, text, styles, (text.len(), 0)).unwrap();
        store.save_two_paragraph_story(&store.load_two_paragraph_story(HeaderFooterKind::Header).unwrap(), earlier).unwrap();
        assert_eq!(store.load_two_paragraph_story_for(odd).unwrap().selection, Some(earlier));
        assert!(store.load_two_paragraph_story_for(even).unwrap().selection.is_none());

        let second = TwoParagraphStorySelection::capture(fingerprint, generation, even, 1, text, styles, (0, 3)).unwrap();
        store.save_two_paragraph_story_for(&store.load_two_paragraph_story_for(even).unwrap(), second).unwrap();
        let first = TwoParagraphStorySelection::capture(fingerprint, generation, odd, 0, text, styles, ("가".len(), 0)).unwrap();
        store.save_two_paragraph_story_for(&store.load_two_paragraph_story_for(odd).unwrap(), first).unwrap();
        assert_eq!(store.load_two_paragraph_story_for(odd).unwrap().selection, Some(first));
        assert_eq!(store.load_two_paragraph_story_for(even).unwrap().selection, Some(second));
        // The earlier slot is left as it was.
        assert_eq!(store.load_two_paragraph_story(HeaderFooterKind::Header).unwrap().selection, Some(earlier));
        // A stale snapshot of one declaration cannot overwrite it.
        let stale = store.load_two_paragraph_story_for(even).unwrap();
        store.save_two_paragraph_story_for(&stale, TwoParagraphStorySelection::capture(
            fingerprint, generation, even, 1, text, styles, (0, 0)).unwrap()).unwrap();
        assert!(matches!(store.save_two_paragraph_story_for(&stale, second), Err(ViewPreferencesError::Conflict)));
        assert_eq!(std::fs::read(&source).unwrap(), b"synthetic two stories");
    }
}
