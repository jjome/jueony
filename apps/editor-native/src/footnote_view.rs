use super::*;
use crate::note_editing::{BodyNoteAddress, BodyNoteKind};
use crate::story_evidence::StoryEvidenceFingerprint;

const MAX_NOTE_BYTES: u64 = 2048;

/// Decides whether a saved selection may be compared with the current story.
/// A record written before story evidence existed carries none and passes;
/// a record that carries evidence needs the same evidence read again.
fn evidence_still_matches(stored: Option<StoryEvidenceFingerprint>, current: Option<StoryEvidenceFingerprint>) -> bool {
    stored.is_none_or(|stored| current == Some(stored))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SavedNoteKind {
    Endnote,
}

/// One saved root-note selection, independent of other note kinds and views.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyNoteView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kind: Option<SavedNoteKind>,
    fingerprint: CellDocumentFingerprint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generation: Option<ViewSourceGeneration>,
    section: usize,
    paragraph: usize,
    control: usize,
    marker_byte: usize,
    anchor: usize,
    focus: usize,
    /// Owner, context, text and format digest of a root footnote story.
    /// Endnotes carry none; records written before it existed carry none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evidence: Option<StoryEvidenceFingerprint>,
}

pub type FootnoteView = BodyNoteView;

fn root_footnote_evidence(
    editor: &crate::Jueony, version: crate::DocumentVersion, address: BodyNoteAddress, text: &str,
) -> Option<StoryEvidenceFingerprint> {
    if address.kind != BodyNoteKind::Footnote {
        return None;
    }
    editor.root_footnote_story_evidence(version, address)?.fingerprint(text)
}

fn paragraph_footnote_extension<const PARAGRAPHS: u8>() -> Result<&'static str, ViewPreferencesError> {
    match PARAGRAPHS {
        2 => Ok("footnote-two-paragraphs.json"),
        3 => Ok("footnote-three-paragraphs.json"),
        4 => Ok("footnote-four-paragraphs.json"),
        0 => Ok("footnote-extended-paragraphs.json"),
        _ => Err(ViewPreferencesError::InvalidEntry),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RootFootnoteOwner {
    section: u32,
    paragraph: u32,
    control: u32,
    marker_byte: u32,
}

/// A directed selection in a read-only root footnote with a fixed paragraph count.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParagraphFootnoteSelection<const PARAGRAPHS: u8> {
    fingerprint: CellDocumentFingerprint,
    generation: ViewSourceGeneration,
    owner: RootFootnoteOwner,
    page: u32,
    text: DocumentContentFingerprint,
    range: (usize, usize),
    /// Owner, context, text and per-paragraph format digest of the footnote story.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evidence: Option<StoryEvidenceFingerprint>,
}

impl<const PARAGRAPHS: u8> ParagraphFootnoteSelection<PARAGRAPHS> {
    /// Binds the selection to the story evidence read when it was made.
    pub fn bind_evidence(mut self, evidence: StoryEvidenceFingerprint) -> Self {
        self.evidence = Some(evidence);
        self
    }

    /// Hands the record on to `restore` only while the story evidence matches.
    /// `restore` itself rejects a record that still carries evidence.
    pub fn for_evidence(mut self, current: Option<StoryEvidenceFingerprint>) -> Option<Self> {
        evidence_still_matches(self.evidence.take(), current).then_some(self)
    }

    pub fn range_is_valid(text: &str, range: (usize, usize)) -> bool {
        match PARAGRAPHS {
            2 => {
                let Some((first, second)) = text.split_once("\r\n") else { return false };
                !first.is_empty() && !second.is_empty() && !second.contains("\r\n")
                    && text.encode_utf16().take(4097).count() <= 4096
                    && super::text_box_view::TextBoxView::paragraph_range_is_valid(text, range)
            }
            0 | 3 | 4 => text.encode_utf16().take(4097).count() <= 4096
                && {
                    let count = text.split("\r\n").count();
                    if PARAGRAPHS == 0 { (5..=16).contains(&count) }
                    else { count == usize::from(PARAGRAPHS) }
                }
                && text.split("\r\n").all(|paragraph| {
                    !paragraph.is_empty() && !paragraph.chars().any(char::is_control)
                })
                && [range.0, range.1].into_iter().all(|byte| text.is_char_boundary(byte))
                && text.match_indices("\r\n").all(|(start, _)| ![range.0, range.1].contains(&(start + 1))),
            _ => false,
        }
    }
    pub fn capture(
        fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        address: BodyNoteAddress, marker: TextPosition, page: u32,
        text: &str, range: (usize, usize),
    ) -> Option<Self> {
        if address.kind != BodyNoteKind::Footnote || address.paragraph != 0 || address.anchor != marker.paragraph {
            return None;
        }
        if !Self::range_is_valid(text, range) {
            return None;
        }
        let narrow = |value| u32::try_from(value).ok();
        let owner = RootFootnoteOwner {
            section: narrow(address.anchor.section)?,
            paragraph: narrow(address.anchor.index)?,
            control: narrow(address.control)?,
            marker_byte: narrow(marker.byte)?,
        };
        Some(Self {
            fingerprint, generation, owner, page, text: DocumentContentFingerprint::of(text.as_bytes()), range,
            evidence: None,
        })
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        address: BodyNoteAddress, marker: TextPosition, page: u32, text: &str,
    ) -> Option<(usize, usize)> {
        (Self::capture(fingerprint, generation, address, marker, page, text, self.range)? == self)
            .then_some(self.range)
    }
}

pub type TwoParagraphFootnoteSelection = ParagraphFootnoteSelection<2>;
pub type TwoParagraphFootnoteSnapshot = ScopedSelectionSnapshot<TwoParagraphFootnoteSelection>;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CellFootnoteOwner {
    section: u32,
    paragraph: u32,
    table: u32,
    row: u16,
    column: u16,
    cell_paragraph: u32,
    control: u32,
}

impl CellFootnoteOwner {
    fn of(cell: crate::CellParagraph, control: usize) -> Option<Self> {
        let narrow = |value: usize| u32::try_from(value).ok();
        Some(Self {
            section: narrow(cell.table.anchor.section)?, paragraph: narrow(cell.table.anchor.index)?,
            table: narrow(cell.table.control)?, row: cell.row, column: cell.column,
            cell_paragraph: narrow(cell.paragraph)?, control: narrow(control)?,
        })
    }

    fn key(self) -> String {
        format!("s{}-p{}-t{}-r{}-c{}-q{}-n{}", self.section, self.paragraph, self.table, self.row, self.column,
            self.cell_paragraph, self.control)
    }
}

/// A directed selection in the read-only view of a footnote owned by a
/// direct table cell, bound to the cell owner, page, drawn number, text,
/// paragraph formats and the physical file.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellFootnoteSelection {
    fingerprint: CellDocumentFingerprint,
    generation: ViewSourceGeneration,
    owner: CellFootnoteOwner,
    page: u32,
    number: u16,
    text: DocumentContentFingerprint,
    paragraphs: u8,
    /// Digest of the paragraphs' format digests in story order.
    styles: [u8; 32],
    range: (usize, usize),
}

pub type CellFootnoteSnapshot = ScopedSelectionSnapshot<CellFootnoteSelection>;

const CELL_FOOTNOTE_EXTENSION: &str = "cell-footnote.json";

impl CellFootnoteSelection {
    /// A range of one paragraph, or of two to sixteen paragraphs as in text box stories.
    pub fn range_is_valid(text: &str, range: (usize, usize)) -> bool {
        if text.encode_utf16().take(4097).count() > 4096 {
            return false;
        }
        if !text.contains("\r\n") {
            return !text.is_empty() && text.is_char_boundary(range.0) && text.is_char_boundary(range.1);
        }
        super::text_box_view::TextBoxView::story_range_is_valid(text, range)
    }

    pub fn capture(
        fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        view: &crate::note_editing::CellFootnoteView, range: (usize, usize),
    ) -> Option<Self> {
        let paragraphs = view.text.split("\r\n").count();
        if paragraphs != view.style_fingerprints.len() || !Self::range_is_valid(&view.text, range) {
            return None;
        }
        let styles = {
            use sha2::{Digest, Sha256};
            let mut hash = Sha256::new();
            hash.update(b"Jueony.CellFootnoteStyles.v1\0");
            for style in &view.style_fingerprints {
                hash.update(style);
            }
            hash.finalize().into()
        };
        Some(Self {
            fingerprint, generation, owner: CellFootnoteOwner::of(view.cell, view.control)?, page,
            number: view.number, text: DocumentContentFingerprint::of(view.text.as_bytes()),
            paragraphs: u8::try_from(paragraphs).ok()?, styles, range,
        })
    }

    /// Restores the range only for the same cell owner, page, number, text,
    /// paragraph formats and file generation.
    pub fn restore(
        &self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        view: &crate::note_editing::CellFootnoteView,
    ) -> Option<(usize, usize)> {
        (Self::capture(fingerprint, generation, page, view, self.range)? == *self).then_some(self.range)
    }
}

impl ViewPreferencesStore {
    /// Loads the selection kept for one cell footnote. Each owner has its own record.
    pub fn load_cell_footnote(
        &self, cell: crate::CellParagraph, control: usize,
    ) -> Result<CellFootnoteSnapshot, ViewPreferencesError> {
        let owner = CellFootnoteOwner::of(cell, control).ok_or(ViewPreferencesError::InvalidEntry)?;
        let scope = self.cell_scope();
        self.load_scoped_selection(&owner_extension(CELL_FOOTNOTE_EXTENSION, &owner.key()), move |selection: &CellFootnoteSelection| {
            selection.fingerprint.scope == scope && selection.owner == owner
        })
    }

    pub fn save_cell_footnote(
        &self, expected: &CellFootnoteSnapshot, selection: CellFootnoteSelection,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(&owner_extension(CELL_FOOTNOTE_EXTENSION, &selection.owner.key()), expected, selection)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TextBoxFootnoteOwner {
    section: u32,
    paragraph: u32,
    shape: u32,
    text_paragraph: u32,
    control: u32,
}

impl TextBoxFootnoteOwner {
    fn of(view: &crate::note_editing::TextBoxFootnoteView) -> Option<Self> {
        let narrow = |value: usize| u32::try_from(value).ok();
        Some(Self {
            section: narrow(view.owner.anchor.section)?, paragraph: narrow(view.owner.anchor.index)?,
            shape: narrow(view.owner.control)?, text_paragraph: narrow(view.paragraph)?, control: narrow(view.control)?,
        })
    }

    fn key(self) -> String {
        format!("s{}-p{}-o{}-q{}-n{}", self.section, self.paragraph, self.shape, self.text_paragraph, self.control)
    }
}

/// A directed selection in the read-only view of the only footnote of a body
/// text box, bound to the text box owner, page, drawn number, text, paragraph
/// formats and the physical file.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextBoxFootnoteSelection {
    fingerprint: CellDocumentFingerprint,
    generation: ViewSourceGeneration,
    owner: TextBoxFootnoteOwner,
    page: u32,
    number: u16,
    text: DocumentContentFingerprint,
    paragraphs: u8,
    /// Digest of the paragraphs' format digests in story order.
    styles: [u8; 32],
    range: (usize, usize),
}

pub type TextBoxFootnoteSnapshot = ScopedSelectionSnapshot<TextBoxFootnoteSelection>;

const TEXT_BOX_FOOTNOTE_EXTENSION: &str = "text-box-footnote.json";

impl TextBoxFootnoteSelection {
    /// The same ranges as a cell footnote view of one to sixteen paragraphs.
    pub fn range_is_valid(text: &str, range: (usize, usize)) -> bool {
        CellFootnoteSelection::range_is_valid(text, range)
    }

    pub fn capture(
        fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        view: &crate::note_editing::TextBoxFootnoteView, range: (usize, usize),
    ) -> Option<Self> {
        let paragraphs = view.text.split("\r\n").count();
        if paragraphs != view.style_fingerprints.len() || !Self::range_is_valid(&view.text, range) {
            return None;
        }
        let styles = {
            use sha2::{Digest, Sha256};
            let mut hash = Sha256::new();
            hash.update(b"Jueony.TextBoxFootnoteStyles.v1\0");
            for style in &view.style_fingerprints {
                hash.update(style);
            }
            hash.finalize().into()
        };
        Some(Self {
            fingerprint, generation, owner: TextBoxFootnoteOwner::of(view)?, page, number: view.number,
            text: DocumentContentFingerprint::of(view.text.as_bytes()), paragraphs: u8::try_from(paragraphs).ok()?,
            styles, range,
        })
    }

    /// Restores the range only for the same text box owner, page, number,
    /// text, paragraph formats and file generation.
    pub fn restore(
        &self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        view: &crate::note_editing::TextBoxFootnoteView,
    ) -> Option<(usize, usize)> {
        (Self::capture(fingerprint, generation, page, view, self.range)? == *self).then_some(self.range)
    }
}

impl ViewPreferencesStore {
    /// Loads the selection kept for the footnote of one body text box. Each owner has its own record.
    pub fn load_text_box_footnote(
        &self, view: &crate::note_editing::TextBoxFootnoteView,
    ) -> Result<TextBoxFootnoteSnapshot, ViewPreferencesError> {
        let owner = TextBoxFootnoteOwner::of(view).ok_or(ViewPreferencesError::InvalidEntry)?;
        let scope = self.cell_scope();
        self.load_scoped_selection(&owner_extension(TEXT_BOX_FOOTNOTE_EXTENSION, &owner.key()), move |selection: &TextBoxFootnoteSelection| {
            selection.fingerprint.scope == scope && selection.owner == owner
        })
    }

    pub fn save_text_box_footnote(
        &self, expected: &TextBoxFootnoteSnapshot, selection: TextBoxFootnoteSelection,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(&owner_extension(TEXT_BOX_FOOTNOTE_EXTENSION, &selection.owner.key()), expected, selection)
    }
}

impl BodyNoteView {
    pub fn bind_generation(mut self, generation: ViewSourceGeneration) -> Self {
        self.generation = Some(generation);
        self
    }

    pub fn for_generation(mut self, generation: ViewSourceGeneration) -> Option<Self> {
        if self.generation != Some(generation) { return None; }
        self.generation = None;
        Some(self)
    }

    pub fn capture(
        fingerprint: CellDocumentFingerprint,
        editor: &crate::Jueony,
        version: crate::DocumentVersion,
        address: BodyNoteAddress,
        range: (usize, usize),
    ) -> Option<Self> {
        if address.kind != BodyNoteKind::Footnote {
            return None;
        }
        Self::capture_note(fingerprint, editor, version, address, range)
    }

    pub fn capture_note(
        fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        address: BodyNoteAddress, range: (usize, usize),
    ) -> Option<Self> {
        if address.paragraph != 0 {
            return None;
        }
        let text = editor.body_note_view_text(version, address).ok()?;
        if !text.is_char_boundary(range.0) || !text.is_char_boundary(range.1) {
            return None;
        }
        let marker = editor.body_note_return_position(version, address).ok()?;
        Some(Self {
            kind: kind_tag(address.kind), generation: None,
            fingerprint, section: address.anchor.section, paragraph: address.anchor.index, control: address.control,
            marker_byte: marker.byte, anchor: range.0, focus: range.1,
            evidence: root_footnote_evidence(editor, version, address, text),
        })
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, editor: &crate::Jueony,
        version: crate::DocumentVersion, address: BodyNoteAddress,
    ) -> Option<(usize, usize)> {
        if address.kind != BodyNoteKind::Footnote {
            return None;
        }
        self.restore_note(fingerprint, editor, version, address)
    }

    pub fn restore_note(
        self, fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        address: BodyNoteAddress,
    ) -> Option<(usize, usize)> {
        let range = (self.anchor, self.focus);
        if self.fingerprint != fingerprint || self.kind != kind_tag(address.kind)
            || (self.section, self.paragraph, self.control)
                != (address.anchor.section, address.anchor.index, address.control)
        {
            return None;
        }
        let mut current = Self::capture_note(fingerprint, editor, version, address, range)?;
        if !evidence_still_matches(self.evidence, current.evidence) {
            return None;
        }
        // A record from before story evidence is compared on everything else.
        current.evidence = self.evidence;
        (current == self).then_some(range)
    }

    /// Restore only when the original marker is on the currently displayed page.
    pub fn restore_note_on_page(
        self, fingerprint: CellDocumentFingerprint, editor: &crate::Jueony,
        version: crate::DocumentVersion, address: BodyNoteAddress, page: u32,
    ) -> Option<(usize, usize)> {
        let range = self.restore_note(fingerprint, editor, version, address)?;
        let marker = editor.body_note_return_position(version, address).ok()?;
        (editor.caret_rect(version, marker).ok()?.page_index == page).then_some(range)
    }
}

#[derive(Clone, Debug)]
pub struct ScopedSelectionSnapshot<T> {
    target: PathBuf,
    bytes: Option<Vec<u8>>,
    value: Option<T>,
}

pub type BodyNoteViewSnapshot = ScopedSelectionSnapshot<BodyNoteView>;
pub type FootnoteViewSnapshot = BodyNoteViewSnapshot;

impl<T: Clone> ScopedSelectionSnapshot<T> {
    pub fn value(&self) -> Option<T> {
        self.value.clone()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved<T> {
    schema: u32,
    selection: T,
}

fn kind_tag(kind: BodyNoteKind) -> Option<SavedNoteKind> {
    match kind {
        BodyNoteKind::Footnote => None,
        BodyNoteKind::Endnote => Some(SavedNoteKind::Endnote),
    }
}

fn note_extension(kind: BodyNoteKind) -> &'static str {
    match kind {
        BodyNoteKind::Footnote => "footnote.json",
        BodyNoteKind::Endnote => "endnote.json",
    }
}

/// Names the record of one story owner next to the earlier single slot, so
/// notes and stories on the same page keep separate selections.
pub(super) fn owner_extension(base: &str, owner: &str) -> String {
    let stem = base.strip_suffix(".json").unwrap_or(base);
    format!("{stem}.{owner}.json")
}

fn note_owner(address: BodyNoteAddress) -> String {
    format!("s{}-p{}-c{}", address.anchor.section, address.anchor.index, address.control)
}

impl<T: Clone> ScopedSelectionSnapshot<T> {
    /// Reads a record of the earlier single slot while the owner has none yet.
    /// Saving still writes the owner's own record.
    fn or_earlier(mut self, earlier: impl FnOnce() -> Option<T>) -> Self {
        if self.bytes.is_none() {
            self.value = earlier();
        }
        self
    }
}

impl ViewPreferencesStore {
    pub fn load_two_paragraph_footnote(&self) -> Result<TwoParagraphFootnoteSnapshot, ViewPreferencesError> {
        self.load_paragraph_footnote::<2>()
    }

    pub fn save_two_paragraph_footnote(
        &self, expected: &TwoParagraphFootnoteSnapshot, selection: TwoParagraphFootnoteSelection,
    ) -> Result<(), ViewPreferencesError> {
        self.save_paragraph_footnote(expected, selection)
    }

    pub fn load_paragraph_footnote<const PARAGRAPHS: u8>(
        &self,
    ) -> Result<ScopedSelectionSnapshot<ParagraphFootnoteSelection<PARAGRAPHS>>, ViewPreferencesError> {
        self.load_scoped_selection(paragraph_footnote_extension::<PARAGRAPHS>()?, |selection: &ParagraphFootnoteSelection<PARAGRAPHS>| {
            selection.fingerprint.scope == self.cell_scope()
        })
    }

    pub fn save_paragraph_footnote<const PARAGRAPHS: u8>(
        &self,
        expected: &ScopedSelectionSnapshot<ParagraphFootnoteSelection<PARAGRAPHS>>,
        selection: ParagraphFootnoteSelection<PARAGRAPHS>,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(paragraph_footnote_extension::<PARAGRAPHS>()?, expected, selection)
    }

    /// Loads the selection kept for one root footnote of `PARAGRAPHS` paragraphs.
    /// Each footnote owner has its own record.
    pub fn load_paragraph_footnote_for<const PARAGRAPHS: u8>(
        &self, address: BodyNoteAddress,
    ) -> Result<ScopedSelectionSnapshot<ParagraphFootnoteSelection<PARAGRAPHS>>, ViewPreferencesError> {
        let owned = owner_extension(paragraph_footnote_extension::<PARAGRAPHS>()?, &note_owner(address));
        let scope = self.cell_scope();
        let owns = move |selection: &ParagraphFootnoteSelection<PARAGRAPHS>| {
            (selection.owner.section as usize, selection.owner.paragraph as usize, selection.owner.control as usize)
                == (address.anchor.section, address.anchor.index, address.control)
        };
        let snapshot = self.load_scoped_selection(&owned, move |selection: &ParagraphFootnoteSelection<PARAGRAPHS>| {
            selection.fingerprint.scope == scope && owns(selection)
        })?;
        Ok(snapshot.or_earlier(|| {
            self.load_paragraph_footnote::<PARAGRAPHS>().ok()?.value.filter(|selection| owns(selection))
        }))
    }

    pub fn save_paragraph_footnote_for<const PARAGRAPHS: u8>(
        &self,
        expected: &ScopedSelectionSnapshot<ParagraphFootnoteSelection<PARAGRAPHS>>,
        selection: ParagraphFootnoteSelection<PARAGRAPHS>,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        let owner = selection.owner;
        let owned = owner_extension(
            paragraph_footnote_extension::<PARAGRAPHS>()?,
            &format!("s{}-p{}-c{}", owner.section, owner.paragraph, owner.control),
        );
        self.save_scoped_selection(&owned, expected, selection)
    }

    /// Loads the selection kept for one root footnote or endnote. Each note
    /// owner has its own record.
    pub fn load_body_note_view_for(&self, address: BodyNoteAddress) -> Result<BodyNoteViewSnapshot, ViewPreferencesError> {
        let kind = address.kind;
        let owned = owner_extension(note_extension(kind), &note_owner(address));
        let scope = self.cell_scope();
        let owns = move |selection: &BodyNoteView| {
            selection.kind == kind_tag(kind)
                && (selection.section, selection.paragraph, selection.control)
                    == (address.anchor.section, address.anchor.index, address.control)
        };
        let snapshot = self.load_scoped_selection(&owned, move |selection: &BodyNoteView| {
            selection.fingerprint.scope == scope && owns(selection)
        })?;
        Ok(snapshot.or_earlier(|| self.load_body_note_view(kind).ok()?.value.filter(|selection| owns(selection))))
    }

    pub fn save_body_note_view_for(
        &self, address: BodyNoteAddress, expected: &BodyNoteViewSnapshot, selection: BodyNoteView,
    ) -> Result<(), ViewPreferencesError> {
        if selection.kind != kind_tag(address.kind) || selection.fingerprint.scope != self.cell_scope()
            || (selection.section, selection.paragraph, selection.control)
                != (address.anchor.section, address.anchor.index, address.control)
        {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(&owner_extension(note_extension(address.kind), &note_owner(address)), expected, selection)
    }

    pub fn load_footnote_view(&self) -> Result<FootnoteViewSnapshot, ViewPreferencesError> {
        self.load_body_note_view(BodyNoteKind::Footnote)
    }

    pub fn load_body_note_view(&self, kind: BodyNoteKind) -> Result<BodyNoteViewSnapshot, ViewPreferencesError> {
        self.load_scoped_selection(note_extension(kind), |selection: &BodyNoteView| {
            selection.kind == kind_tag(kind) && selection.fingerprint.scope == self.cell_scope()
        })
    }

    pub(super) fn load_scoped_selection<T: serde::de::DeserializeOwned>(
        &self, extension: &str, validate: impl FnOnce(&T) -> bool,
    ) -> Result<ScopedSelectionSnapshot<T>, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.target.with_extension(extension);
        let bytes = snapshot_bytes(&target, MAX_NOTE_BYTES)?;
        let value = bytes.as_deref().map(|bytes| {
            let invalid = |_| ViewPreferencesError::CorruptSnapshot;
            let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(invalid)?;
            if header.schema != 1 {
                return Err(ViewPreferencesError::UnsupportedSchema(header.schema));
            }
            let saved: Saved<T> = serde_json::from_slice(bytes).map_err(invalid)?;
            if !validate(&saved.selection) {
                return Err(ViewPreferencesError::Conflict);
            }
            Ok(saved.selection)
        }).transpose()?;
        Ok(ScopedSelectionSnapshot { target, bytes, value })
    }

    pub fn save_footnote_view(
        &self, expected: &FootnoteViewSnapshot, selection: FootnoteView,
    ) -> Result<(), ViewPreferencesError> {
        self.save_body_note_view(BodyNoteKind::Footnote, expected, selection)
    }

    pub fn save_body_note_view(
        &self, kind: BodyNoteKind, expected: &BodyNoteViewSnapshot, selection: BodyNoteView,
    ) -> Result<(), ViewPreferencesError> {
        if selection.kind != kind_tag(kind) || selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(note_extension(kind), expected, selection)
    }

    pub(super) fn save_scoped_selection<T: PartialEq + Serialize>(
        &self, extension: &str, expected: &ScopedSelectionSnapshot<T>, selection: T,
    ) -> Result<(), ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.target.with_extension(extension);
        if expected.target != target {
            return Err(ViewPreferencesError::Conflict);
        }
        let _writer = lock_writers(&self.lock)?;
        if snapshot_bytes(&target, MAX_NOTE_BYTES)? != expected.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if expected.value.as_ref() == Some(&selection) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&Saved { schema: 1, selection })
            .map_err(|_| ViewPreferencesError::InvalidEntry)?;
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        if snapshot_bytes(&target, MAX_NOTE_BYTES)? != expected.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if expected.bytes.is_some() {
            stage.persist(target)
        } else {
            stage.persist_noclobber(target)
        }.map_err(|error| ViewPreferencesError::Publish(error.error))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentFormat, ReplaceText, TextRange};
    use crate::note_editing::ReplaceBodyNoteText;

    #[test]
    fn g099_two_paragraph_footnote_scope_and_saved_range_are_strict() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "범위 보기" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.path().join("fixture.hwpx");
        std::fs::write(&source, b"synthetic source").unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        let fingerprint = store.cell_fingerprint_for_content(DocumentContentFingerprint::of(b"synthetic source")).unwrap();
        let generation = ViewSourceGeneration([9; 32]);
        let anchor = crate::Paragraph { section: 0, index: 1 };
        let marker = TextPosition { paragraph: anchor, byte: "본문".len() };
        let owner = BodyNoteAddress { anchor, control: 2, paragraph: 0, kind: BodyNoteKind::Footnote };
        let text = "  가🙂다\r\n라😀끝";
        let range = ("  가🙂다\r\n라😀".len(), "  가".len());
        let create = |value: &str, range| TwoParagraphFootnoteSelection::capture(
            fingerprint, generation, owner, marker, 0, value, range,
        );
        let selection = create(text, range).unwrap();
        assert_eq!(selection.restore(fingerprint, generation, owner, marker, 0, text), Some(range));
        assert_eq!(selection.restore(fingerprint, ViewSourceGeneration([10; 32]), owner, marker, 0, text), None);
        assert_eq!(selection.restore(fingerprint, generation, owner, marker, 1, text), None);
        assert_eq!(selection.restore(fingerprint, generation, BodyNoteAddress { control: 3, ..owner }, marker, 0, text), None);
        assert_eq!(selection.restore(fingerprint, generation, owner, TextPosition { byte: 0, ..marker }, 0, text), None);
        assert_eq!(selection.restore(fingerprint, generation, owner, marker, 0, "  가🙂다\r\n라😀뒤"), None);
        assert!(create(text, (range.0, "  가".len() + 1)).is_none()); // Inside the UTF-8 emoji.
        assert!(create(text, (range.0, "  가🙂다\r".len())).is_none()); // Inside CRLF.
        assert!(create("가\r\n나\r\n다", (0, 0)).is_none());
        assert!(create(&format!("{}\r\n나", "x".repeat(4096)), (0, 0)).is_none());

        let absent = store.load_two_paragraph_footnote().unwrap();
        store.save_two_paragraph_footnote(&absent, selection).unwrap();
        let saved = store.load_two_paragraph_footnote().unwrap();
        assert_eq!(saved.value(), Some(selection));
        assert!(matches!(store.save_two_paragraph_footnote(&absent, selection), Err(ViewPreferencesError::Conflict)));
        assert!(store.load_body_note_view(BodyNoteKind::Footnote).unwrap().value().is_none());
        assert!(store.load_body_note_view(BodyNoteKind::Endnote).unwrap().value().is_none());

        let mut unknown: serde_json::Value = serde_json::from_slice(saved.bytes.as_ref().unwrap()).unwrap();
        unknown["selection"]["owner"]["unknown"] = true.into();
        std::fs::write(&saved.target, serde_json::to_vec(&unknown).unwrap()).unwrap();
        assert!(matches!(store.load_two_paragraph_footnote(), Err(ViewPreferencesError::CorruptSnapshot)));
        std::fs::write(&saved.target, vec![b'x'; MAX_NOTE_BYTES as usize + 1]).unwrap();
        assert!(matches!(store.load_two_paragraph_footnote(), Err(ViewPreferencesError::TooLarge)));
        assert_eq!(std::fs::read(source).unwrap(), b"synthetic source");
    }

    #[test]
    fn g099_three_paragraph_footnote_selection_keeps_both_separator_boundaries() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "각주 범위" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.path().join("fixture.hwpx");
        std::fs::write(&source, b"synthetic source").unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        let fingerprint = store.cell_fingerprint_for_content(DocumentContentFingerprint::of(b"synthetic source")).unwrap();
        let generation = ViewSourceGeneration([9; 32]);
        let anchor = crate::Paragraph { section: 0, index: 0 };
        let owner = BodyNoteAddress { anchor, control: 2, paragraph: 0, kind: BodyNoteKind::Footnote };
        let marker = TextPosition { paragraph: anchor, byte: "본문".len() };
        let two = "  가🙂다\r\n라😀끝";
        let text = "  가🙂다\r\n라😀끝\r\n지원 범위 밖";
        let range = ("  가🙂다\r\n라😀끝\r\n지원".len(), "  가".len());
        let create = |range| ParagraphFootnoteSelection::<3>::capture(fingerprint, generation, owner, marker, 0, text, range);
        let stored = create(range).unwrap();
        for invalid in ["  가".len() + 1, "  가🙂다\r".len(), "  가🙂다\r\n라😀끝\r".len()] {
            assert!(create((range.0, invalid)).is_none());
        }
        assert!(!ParagraphFootnoteSelection::<3>::range_is_valid(two, (0, 0)));
        assert!(!TwoParagraphFootnoteSelection::range_is_valid(text, (0, 0)));
        let old = TwoParagraphFootnoteSelection::capture(fingerprint, generation, owner, marker, 0, two, (1, 0)).unwrap();
        let two_snapshot = store.load_two_paragraph_footnote().unwrap();
        store.save_two_paragraph_footnote(&two_snapshot, old).unwrap();
        let two_snapshot = store.load_two_paragraph_footnote().unwrap();
        let old_bytes = std::fs::read(&two_snapshot.target).unwrap();
        let three_snapshot = store.load_paragraph_footnote::<3>().unwrap();
        assert_ne!(three_snapshot.target, two_snapshot.target);
        assert!(three_snapshot.value().is_none());
        store.save_paragraph_footnote(&three_snapshot, stored).unwrap();
        let restored = store.load_paragraph_footnote::<3>().unwrap().value().unwrap();
        assert_eq!(restored.restore(fingerprint, generation, owner, marker, 0, text), Some(range));
        assert_eq!(restored.restore(fingerprint, ViewSourceGeneration([10; 32]), owner, marker, 0, text), None);
        assert_eq!(std::fs::read(&two_snapshot.target).unwrap(), old_bytes);
        assert_eq!(store.load_two_paragraph_footnote().unwrap().value(), Some(old));
        assert!(matches!(store.save_paragraph_footnote(&three_snapshot, stored), Err(ViewPreferencesError::Conflict)));
    }

    #[test]
    fn g099_four_paragraph_footnote_scope_preserves_existing_sidecars() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "각주 선택" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.path().join("fixture.hwpx");
        let original = b"synthetic source";
        std::fs::write(&source, original).unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        let fingerprint = store.cell_fingerprint_for_content(DocumentContentFingerprint::of(original)).unwrap();
        let generation = ViewSourceGeneration([9; 32]);
        let anchor = crate::Paragraph { section: 0, index: 0 };
        let owner = BodyNoteAddress { anchor, control: 2, paragraph: 0, kind: BodyNoteKind::Footnote };
        let marker = TextPosition { paragraph: anchor, byte: "본문".len() };
        let two_text = "  가🙂다\r\n라😀끝";
        let three_text = "  가🙂다\r\n라😀끝\r\n셋째 문단";
        let four_text = "  가🙂다\r\n라😀끝\r\n셋째 문단\r\n마🙂지막 줄";
        let range = ("  가🙂다\r\n라😀끝\r\n셋째 문단\r\n마🙂".len(), "  가".len());

        let two = TwoParagraphFootnoteSelection::capture(fingerprint, generation, owner, marker, 0, two_text, (1, 0)).unwrap();
        let three = ParagraphFootnoteSelection::<3>::capture(fingerprint, generation, owner, marker, 0, three_text, (1, 0)).unwrap();
        let absent_two = store.load_two_paragraph_footnote().unwrap();
        let absent_three = store.load_paragraph_footnote::<3>().unwrap();
        store.save_two_paragraph_footnote(&absent_two, two).unwrap();
        store.save_paragraph_footnote(&absent_three, three).unwrap();
        let old_bytes = [&absent_two.target, &absent_three.target].map(|path| std::fs::read(path).unwrap());

        let four = ParagraphFootnoteSelection::<4>::capture(fingerprint, generation, owner, marker, 0, four_text, range).unwrap();
        for invalid in [three_text, "가\r\n나\r\n다\r\n라\r\n마", "가\r\n\r\n다\r\n라", "가\t\r\n나\r\n다\r\n라"] {
            assert!(!ParagraphFootnoteSelection::<4>::range_is_valid(invalid, (0, 0)));
        }
        assert!(!ParagraphFootnoteSelection::<4>::range_is_valid(&format!("{}\r\n나\r\n다\r\n라", "x".repeat(4096)), (0, 0)));
        let absent_four = store.load_paragraph_footnote::<4>().unwrap();
        assert!(absent_four.value().is_none());
        assert_eq!(absent_four.target.extension().unwrap(), "json");
        assert!(absent_four.target.file_name().unwrap().to_string_lossy().ends_with("footnote-four-paragraphs.json"));
        assert_ne!(absent_four.target, absent_two.target);
        assert_ne!(absent_four.target, absent_three.target);
        store.save_paragraph_footnote(&absent_four, four).unwrap();
        let restored = store.load_paragraph_footnote::<4>().unwrap().value().unwrap();
        assert_eq!(restored.restore(fingerprint, generation, owner, marker, 0, four_text), Some(range));
        assert_eq!(restored.restore(fingerprint, ViewSourceGeneration([10; 32]), owner, marker, 0, four_text), None);
        assert_eq!(restored.restore(fingerprint, generation, BodyNoteAddress { paragraph: 1, ..owner }, marker, 0, four_text), None);
        assert_eq!(restored.restore(fingerprint, generation, owner, marker, 1, four_text), None);
        assert!(matches!(store.save_paragraph_footnote(&absent_four, four), Err(ViewPreferencesError::Conflict)));
        assert_eq!([&absent_two.target, &absent_three.target].map(|path| std::fs::read(path).unwrap()), old_bytes);
        assert_eq!(store.load_two_paragraph_footnote().unwrap().value(), Some(two));
        assert_eq!(store.load_paragraph_footnote::<3>().unwrap().value(), Some(three));
        assert_eq!(std::fs::read(source).unwrap(), original);
    }

    #[cfg(windows)]
    #[test]
    fn scoped_selection_publish_failure_preserves_existing_bytes() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "보기" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.path().join("fixture.hwpx");
        std::fs::write(&source, b"synthetic source").unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        let extension = "cell-input-field.json";
        let first = store.load_scoped_selection(extension, |_: &u32| true).unwrap();
        store.save_scoped_selection(extension, &first, 1u32).unwrap();
        let saved = store.load_scoped_selection(extension, |_: &u32| true).unwrap();
        let bytes = std::fs::read(&saved.target).unwrap();

        // Permit the store's snapshot reads, but deny deletion or replacement.
        let handle = std::fs::OpenOptions::new().read(true).share_mode(1)
            .open(&saved.target).unwrap();
        let failure = store.save_scoped_selection(extension, &saved, 2u32).unwrap_err();
        assert!(matches!(&failure, ViewPreferencesError::Publish(error)
            if matches!(error.raw_os_error(), Some(5 | 32))), "{failure:?}");
        eprintln!("isolated publication failure: {failure:?}");
        assert_eq!(std::fs::read(&saved.target).unwrap(), bytes);
        assert_eq!(std::fs::read(&source).unwrap(), b"synthetic source");
        drop(handle);

        store.save_scoped_selection(extension, &saved, 2u32).unwrap();
        let reopened = store.load_scoped_selection(extension, |_: &u32| true).unwrap();
        assert_eq!(reopened.value(), Some(2));
    }

    #[test]
    fn endnote_view_scope_and_kind_cannot_alias_footnote_storage() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "미주 보기" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut editor = crate::open();
        let paragraph = crate::Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let body = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "가😀나다",
        }).unwrap();
        let note = editor.add_body_note(body, crate::TextPosition { paragraph, byte: 7 }, BodyNoteKind::Endnote).unwrap();
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let path = root.path().join(format!("endnote.{extension}"));
            let original = editor.encode_document(note.version, format).unwrap();
            std::fs::write(&path, &original).unwrap();
            let store = ViewPreferencesStore::open_document(root.path(), workspace, &path).unwrap();
            let fingerprint = store.cell_document_fingerprint(&original).unwrap();
            let version = editor.open_document(&original).unwrap();
            let [address] = editor.body_notes(version, paragraph).unwrap().try_into().unwrap();
            let selection = BodyNoteView::capture_note(fingerprint, &editor, version, address, (0, 0)).unwrap();
            assert_eq!(selection.restore_note(fingerprint, &editor, version, address), Some((0, 0)));
            assert!(selection.restore_note(fingerprint, &editor, version,
                BodyNoteAddress { kind: BodyNoteKind::Footnote, ..address }).is_none());
            assert!(selection.restore_note(store.cell_document_fingerprint(b"different content").unwrap(),
                &editor, version, address).is_none());
            let footnote = store.load_footnote_view().unwrap();
            let endnote = store.load_body_note_view(BodyNoteKind::Endnote).unwrap();
            assert!(matches!(store.save_footnote_view(&footnote, selection), Err(ViewPreferencesError::Conflict)));
            store.save_body_note_view(BodyNoteKind::Endnote, &endnote, selection).unwrap();
            assert_eq!(store.load_footnote_view().unwrap().value(), None);
            assert_eq!(store.load_body_note_view(BodyNoteKind::Endnote).unwrap().value(), Some(selection));
            std::fs::copy(&endnote.target, &footnote.target).unwrap();
            assert!(matches!(store.load_footnote_view(), Err(ViewPreferencesError::Conflict)));
            assert_eq!(std::fs::read(path).unwrap(), original);
        }
    }

    #[test]
    fn endnote_view_rejects_another_supported_owner_with_the_same_fingerprint() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "미주 소유자" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut writer = crate::open();
        let first = crate::Paragraph { section: 0, index: 0 };
        let blank = writer.create_document().unwrap();
        let body = writer.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "가😀나가😀나",
        }).unwrap();
        let marker = "가😀".len();
        let split = writer.split_paragraph(body, TextPosition { paragraph: first, byte: "가😀나".len() }).unwrap();
        let second = split.caret.paragraph;
        let mut version = split.version;
        for paragraph in [first, second] {
            let note = writer.add_body_note(version, TextPosition { paragraph, byte: marker }, BodyNoteKind::Endnote).unwrap();
            let end = writer.body_note_text(note.version, note.address).unwrap().len();
            version = writer.replace_body_note_text(ReplaceBodyNoteText {
                version: note.version, address: note.address, bytes: end..end, replacement: "미😀끝",
            }).unwrap().version;
        }

        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let path = root.path().join(format!("same-value.{extension}"));
            let bytes = writer.encode_document(version, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let store = ViewPreferencesStore::open_document(root.path(), workspace, &path).unwrap();
            let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
            let mut reader = crate::open();
            let reopened = reader.open_document(&std::fs::read(&path).unwrap()).unwrap();
            let [owner] = reader.body_notes(reopened, first).unwrap().try_into().unwrap();
            let [neighbor] = reader.body_notes(reopened, second).unwrap().try_into().unwrap();
            let text = reader.body_note_text(reopened, owner).unwrap();
            assert_eq!(text, reader.body_note_text(reopened, neighbor).unwrap());
            let emoji_end = text.find('😀').unwrap() + '😀'.len_utf8();
            let reverse = (emoji_end, 0);
            let saved = BodyNoteView::capture_note(fingerprint, &reader, reopened, owner, reverse).unwrap();
            assert!(BodyNoteView::capture_note(fingerprint, &reader, reopened, neighbor, reverse).is_some());
            assert_eq!(saved.marker_byte, marker);
            assert_eq!(reader.body_note_return_position(reopened, neighbor).unwrap().byte, marker);
            let snapshot = store.load_body_note_view(BodyNoteKind::Endnote).unwrap();
            store.save_body_note_view(BodyNoteKind::Endnote, &snapshot, saved).unwrap();
            let saved = store.load_body_note_view(BodyNoteKind::Endnote).unwrap().value().unwrap();

            assert_eq!(saved.restore_note(fingerprint, &reader, reopened, owner), Some(reverse));
            assert_eq!(saved.restore_note(fingerprint, &reader, reopened, neighbor), None);
            assert_eq!(reader.paragraph(reopened, first).unwrap(), "가😀나");
            assert_eq!(reader.paragraph(reopened, second).unwrap(), "가😀나");
            assert_eq!(reader.undo(reopened), Err(crate::DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    }
    #[test]
    fn same_paragraph_endnotes_restore_only_the_saved_marker_and_page() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "같은 문단 미주" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut writer = crate::open();
        let paragraph = crate::Paragraph { section: 0, index: 0 };
        let blank = writer.create_document().unwrap();
        let body = "가😀나 다😀라";
        let mut version = writer.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: body,
        }).unwrap();
        let markers = ["가😀".len(), "가😀나 다😀".len()];
        for byte in markers {
            let note = writer.add_body_note(version, TextPosition { paragraph, byte }, BodyNoteKind::Endnote).unwrap();
            let end = writer.body_note_text(note.version, note.address).unwrap().len();
            version = writer.replace_body_note_text(ReplaceBodyNoteText {
                version: note.version, address: note.address, bytes: end..end, replacement: "미😀끝",
            }).unwrap().version;
        }
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let path = root.path().join(format!("same-paragraph.{extension}"));
            let bytes = writer.encode_document(version, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let store = ViewPreferencesStore::open_document(root.path(), workspace, &path).unwrap();
            let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
            let mut reader = crate::open();
            let reopened = reader.open_file(path.clone()).unwrap();
            let [first, second] = reader.body_notes(reopened, paragraph).unwrap().try_into().unwrap();
            let text = reader.body_note_text(reopened, second).unwrap();
            assert_eq!(text, reader.body_note_text(reopened, first).unwrap());
            let emoji = text.find('😀').unwrap();
            let reverse = (emoji + '😀'.len_utf8(), 0);
            assert!(BodyNoteView::capture_note(fingerprint, &reader, reopened, first, reverse).is_some());
            assert!(BodyNoteView::capture_note(fingerprint, &reader, reopened, second, (emoji + 1, 0)).is_none());
            let positions = [first, second].map(|address| reader.body_note_return_position(reopened, address).unwrap());
            assert_eq!(positions.map(|position| position.byte), markers);
            let page = reader.caret_rect(reopened, positions[1]).unwrap().page_index;
            assert_eq!(reader.caret_rect(reopened, positions[0]).unwrap().page_index, page);

            let snapshot = store.load_body_note_view(BodyNoteKind::Endnote).unwrap();
            let selection = BodyNoteView::capture_note(fingerprint, &reader, reopened, second, reverse).unwrap();
            store.save_body_note_view(BodyNoteKind::Endnote, &snapshot, selection).unwrap();
            let saved = store.load_body_note_view(BodyNoteKind::Endnote).unwrap();
            let encoded: serde_json::Value = serde_json::from_slice(saved.bytes.as_ref().unwrap()).unwrap();
            assert_eq!(encoded["schema"], 1);
            assert!(encoded["selection"].get("page").is_none());
            let saved = saved.value().unwrap();
            assert_eq!(saved.restore_note_on_page(fingerprint, &reader, reopened, second, page), Some(reverse));
            assert_eq!(saved.restore_note_on_page(fingerprint, &reader, reopened, first, page), None);
            assert_eq!(saved.restore_note_on_page(fingerprint, &reader, reopened, second, page + 1), None);
            let changed_source = store.cell_document_fingerprint(b"changed source").unwrap();
            assert_eq!(saved.restore_note_on_page(changed_source, &reader, reopened, second, page), None);
            assert_eq!(reader.paragraph(reopened, paragraph).unwrap(), body);
            assert_eq!(reader.undo(reopened), Err(crate::DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    }

    #[test]
    fn footnote_view_rejects_other_scope_revision_and_composite_notes_in_both_formats() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        let mut create_workspace = |name| {
            workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name }).unwrap();
            workspaces.state().active_workspace().unwrap()
        };
        let first_workspace = create_workspace("첫 업무");
        let second_workspace = create_workspace("다른 업무");
        let mut editor = crate::open();
        let paragraph = crate::Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "가😀나다",
        }).unwrap();
        let note = editor.add_body_note(version, TextPosition { paragraph, byte: "가😀".len() }, BodyNoteKind::Footnote).unwrap();
        let end = editor.body_note_text(note.version, note.address).unwrap().len();
        let output = editor.replace_body_note_text(ReplaceBodyNoteText {
            version: note.version, address: note.address, bytes: end..end, replacement: "각😀끝",
        }).unwrap();
        for (extension, format, composite) in [
            ("hwp", DocumentFormat::Hwp, include_bytes!("../tests/fixtures/win32-endnote-navigation.hwp").as_slice()),
            ("hwpx", DocumentFormat::Hwpx, include_bytes!("../tests/fixtures/win32-endnote-navigation.hwpx").as_slice()),
        ] {
            let path = root.path().join(format!("note.{extension}"));
            let bytes = editor.encode_document(output.version, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let store = ViewPreferencesStore::open_document(root.path(), first_workspace, &path).unwrap();
            let other = ViewPreferencesStore::open_document(root.path(), second_workspace, &path).unwrap();
            let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
            let version = editor.open_document(&bytes).unwrap();
            let [address] = editor.body_notes(version, paragraph).unwrap().try_into().unwrap();
            let chosen = FootnoteView::capture(fingerprint, &editor, version, address, (9, 2)).unwrap();
            assert_eq!(chosen.restore(fingerprint, &editor, version, address), Some((9, 2)));
            assert_eq!(chosen.restore(fingerprint, &editor, version, BodyNoteAddress { kind: BodyNoteKind::Endnote, ..address }), None);
            assert_eq!(chosen.restore(fingerprint, &editor, version, BodyNoteAddress { control: address.control + 1, ..address }), None);
            assert_eq!(chosen.restore(other.cell_document_fingerprint(&bytes).unwrap(), &editor, version, address), None);
            assert_eq!(chosen.restore(store.cell_document_fingerprint(b"changed file").unwrap(), &editor, version, address), None);
            assert!(FootnoteView::capture(fingerprint, &editor, version, address, (6, 2)).is_none());
            let snapshot = store.load_footnote_view().unwrap();
            store.save_footnote_view(&snapshot, chosen).unwrap();
            assert_eq!(store.load_footnote_view().unwrap().value(), Some(chosen));
            assert!(matches!(store.save_footnote_view(&snapshot, chosen), Err(ViewPreferencesError::Conflict)));
            assert_eq!(other.load_footnote_view().unwrap().value(), None);
            assert_eq!(store.load().unwrap().value(), None);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            let revision = editor.replace_body_note_text(ReplaceBodyNoteText {
                version, address, bytes: 2..5, replacement: "새",
            }).unwrap();
            let changed = editor.encode_document(revision.version, format).unwrap();
            assert_eq!(chosen.restore(store.cell_document_fingerprint(&changed).unwrap(),
                &editor, revision.version, address), None);
            assert_eq!(chosen.restore(fingerprint, &editor, version, address), None);
            let composite_version = editor.open_document(composite).unwrap();
            let notes = editor.body_notes(composite_version, paragraph).unwrap();
            assert!(notes.iter().any(|note| note.kind == BodyNoteKind::Endnote));
            let footnote = *notes.iter().find(|note| note.kind == BodyNoteKind::Footnote).unwrap();
            assert!(FootnoteView::capture(store.cell_document_fingerprint(composite).unwrap(),
                &editor, composite_version, footnote, (0, 0)).is_none());
            let endnote = *notes.iter().find(|note| note.kind == BodyNoteKind::Endnote).unwrap();
            assert!(BodyNoteView::capture_note(store.cell_document_fingerprint(composite).unwrap(),
                &editor, composite_version, endnote, (0, 0)).is_none());
        }
    }

    #[test]
    fn g099_footnotes_of_different_owners_keep_separate_records_and_read_the_earlier_slot() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "각주 소유자별" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut writer = crate::open();
        let first = crate::Paragraph { section: 0, index: 0 };
        let blank = writer.create_document().unwrap();
        let body = writer.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "가😀나가😀나",
        }).unwrap();
        let split = writer.split_paragraph(body, TextPosition { paragraph: first, byte: "가😀나".len() }).unwrap();
        let second = split.caret.paragraph;
        let mut version = split.version;
        for paragraph in [first, second] {
            let note = writer.add_body_note(version, TextPosition { paragraph, byte: "가😀".len() }, BodyNoteKind::Footnote).unwrap();
            let end = writer.body_note_text(note.version, note.address).unwrap().len();
            version = writer.replace_body_note_text(ReplaceBodyNoteText {
                version: note.version, address: note.address, bytes: end..end, replacement: "각😀끝",
            }).unwrap().version;
        }

        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let path = root.path().join(format!("two-footnotes.{extension}"));
            let bytes = writer.encode_document(version, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let store = ViewPreferencesStore::open_document(root.path(), workspace, &path).unwrap();
            let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
            let mut reader = crate::open();
            let reopened = reader.open_document(&bytes).unwrap();
            let [one] = reader.body_notes(reopened, first).unwrap().try_into().unwrap();
            let [two] = reader.body_notes(reopened, second).unwrap().try_into().unwrap();
            let text = reader.body_note_text(reopened, one).unwrap().len();
            let capture = |owner, range| BodyNoteView::capture_note(fingerprint, &reader, reopened, owner, range).unwrap();

            // A record in the earlier single slot still belongs to its own owner only.
            let earlier = capture(one, (text, 0));
            store.save_footnote_view(&store.load_footnote_view().unwrap(), earlier).unwrap();
            assert_eq!(store.load_body_note_view_for(one).unwrap().value(), Some(earlier));
            assert!(store.load_body_note_view_for(two).unwrap().value().is_none());

            let neighbor = capture(two, (0, text));
            store.save_body_note_view_for(two, &store.load_body_note_view_for(two).unwrap(), neighbor).unwrap();
            let changed = capture(one, (0, 0));
            store.save_body_note_view_for(one, &store.load_body_note_view_for(one).unwrap(), changed).unwrap();
            assert_eq!(store.load_body_note_view_for(one).unwrap().value(), Some(changed));
            assert_eq!(store.load_body_note_view_for(two).unwrap().value(), Some(neighbor));
            assert_eq!(store.load_footnote_view().unwrap().value(), Some(earlier));
            assert!(matches!(store.save_body_note_view_for(one, &store.load_body_note_view_for(one).unwrap(), neighbor),
                Err(ViewPreferencesError::Conflict)));
            assert_eq!(changed.restore_note(fingerprint, &reader, reopened, one), Some((0, 0)));
            assert_eq!(neighbor.restore_note(fingerprint, &reader, reopened, two), Some((0, text)));
            assert_eq!(neighbor.restore_note(fingerprint, &reader, reopened, one), None);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn g099_paragraph_footnote_records_are_kept_per_owner() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "여러 문단 각주 소유자" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.path().join("fixture.hwpx");
        std::fs::write(&source, b"synthetic paired notes").unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        let fingerprint = store.cell_fingerprint_for_content(DocumentContentFingerprint::of(b"synthetic paired notes")).unwrap();
        let generation = ViewSourceGeneration([4; 32]);
        let text = " 첫 각주\r\n둘째 문단";
        let address = |index, control| BodyNoteAddress {
            anchor: crate::Paragraph { section: 0, index }, control, paragraph: 0, kind: BodyNoteKind::Footnote,
        };
        let (one, two) = (address(0, 1), address(0, 2));
        let marker = |byte| TextPosition { paragraph: crate::Paragraph { section: 0, index: 0 }, byte };
        let first = TwoParagraphFootnoteSelection::capture(fingerprint, generation, one, marker(3), 0, text, (text.len(), 0)).unwrap();
        let second = TwoParagraphFootnoteSelection::capture(fingerprint, generation, two, marker(6), 0, text, (0, 1)).unwrap();

        // The earlier single slot holds the first note; it stays readable for that note only.
        store.save_two_paragraph_footnote(&store.load_two_paragraph_footnote().unwrap(), first).unwrap();
        assert_eq!(store.load_paragraph_footnote_for::<2>(one).unwrap().value(), Some(first));
        assert!(store.load_paragraph_footnote_for::<2>(two).unwrap().value().is_none());
        store.save_paragraph_footnote_for(&store.load_paragraph_footnote_for::<2>(two).unwrap(), second).unwrap();
        assert_eq!(store.load_paragraph_footnote_for::<2>(one).unwrap().value(), Some(first));
        assert_eq!(store.load_paragraph_footnote_for::<2>(two).unwrap().value(), Some(second));
        assert!(store.load_paragraph_footnote_for::<3>(two).unwrap().value().is_none());
        // A snapshot taken for one owner cannot publish another owner's record.
        assert!(matches!(store.save_paragraph_footnote_for(&store.load_paragraph_footnote_for::<2>(two).unwrap(), first),
            Err(ViewPreferencesError::Conflict)));
        assert_eq!(std::fs::read(&source).unwrap(), b"synthetic paired notes");
    }

    fn cell_footnote(column: u16, control: usize, text: &str) -> crate::note_editing::CellFootnoteView {
        let table = crate::TableAddress { anchor: crate::Paragraph { section: 0, index: 1 }, control: 0 };
        crate::note_editing::CellFootnoteView {
            cell: crate::CellParagraph { table, row: 0, column, paragraph: 0 }, control, number: 1,
            text: text.to_owned(), style_fingerprints: vec![[7; 32]; text.split("\r\n").count()],
        }
    }

    #[test]
    fn g099_cell_footnote_selection_restores_only_the_same_cell_owner_number_text_and_formats() {
        let fingerprint = CellDocumentFingerprint { scope: [1; 32], content: DocumentContentFingerprint::of(b"cell notes") };
        let generation = ViewSourceGeneration([2; 32]);
        let single = cell_footnote(1, 0, " 셀 각주");
        let range = (" 셀".len(), " 셀 각주".len());
        let saved = CellFootnoteSelection::capture(fingerprint, generation, 3, &single, range).unwrap();
        assert_eq!(saved.restore(fingerprint, generation, 3, &single), Some(range));
        assert_eq!(saved.restore(fingerprint, generation, 4, &single), None);
        assert_eq!(saved.restore(fingerprint, ViewSourceGeneration([9; 32]), 3, &single), None);
        for changed in [
            cell_footnote(2, 0, " 셀 각주"),
            cell_footnote(1, 1, " 셀 각주"),
            crate::note_editing::CellFootnoteView { number: 2, ..single.clone() },
            crate::note_editing::CellFootnoteView { style_fingerprints: vec![[8; 32]], ..single.clone() },
            cell_footnote(1, 0, " 셀 각주 바뀜"),
        ] {
            assert_eq!(saved.restore(fingerprint, generation, 3, &changed), None, "{changed:?}");
        }
        // A range inside a character or across the CRLF of a longer note is refused.
        assert!(CellFootnoteSelection::capture(fingerprint, generation, 3, &single, (2, 0)).is_none());
        let three = cell_footnote(1, 0, " 첫\r\n둘\r\n셋");
        let crlf = " 첫".len() + 1;
        assert!(CellFootnoteSelection::capture(fingerprint, generation, 3, &three, (crlf, 0)).is_none());
        let across = CellFootnoteSelection::capture(fingerprint, generation, 3, &three, (0, three.text.len())).unwrap();
        assert_eq!(across.restore(fingerprint, generation, 3, &three), Some((0, three.text.len())));
        // The paragraph count and the format digests must agree.
        let mismatched = crate::note_editing::CellFootnoteView { style_fingerprints: vec![[7; 32]; 2], ..three.clone() };
        assert!(CellFootnoteSelection::capture(fingerprint, generation, 3, &mismatched, (0, 0)).is_none());
        let seventeen = cell_footnote(1, 0, &vec!["가"; 17].join("\r\n"));
        assert!(CellFootnoteSelection::capture(fingerprint, generation, 3, &seventeen, (0, 0)).is_none());
    }

    #[test]
    fn g099_cell_footnote_view_opens_the_caret_cell_note_or_the_only_one() {
        use crate::note_editing::CellFootnoteView;
        let (left, right) = (cell_footnote(0, 0, " 왼쪽"), cell_footnote(1, 0, " 오른쪽"));
        let lower = CellFootnoteView { cell: crate::CellParagraph { paragraph: 2, ..left.cell }, ..left.clone() };
        let all = || vec![left.clone(), right.clone(), lower.clone()];
        // Without a caret in a cell, several cell notes leave the choice open.
        assert_eq!(CellFootnoteView::choose(all(), None), None);
        assert_eq!(CellFootnoteView::choose(all(), Some(right.cell)), Some(right.clone()));
        // The caret's own paragraph wins over an earlier note in the same cell.
        assert_eq!(CellFootnoteView::choose(all(), Some(lower.cell)), Some(lower.clone()));
        let empty_paragraph = crate::CellParagraph { paragraph: 1, ..left.cell };
        assert_eq!(CellFootnoteView::choose(all(), Some(empty_paragraph)), Some(left.clone()));
        let elsewhere = crate::CellParagraph { column: 5, ..left.cell };
        assert_eq!(CellFootnoteView::choose(all(), Some(elsewhere)), None);
        assert_eq!(CellFootnoteView::choose(vec![right.clone()], Some(elsewhere)), Some(right.clone()));
        assert_eq!(CellFootnoteView::choose(vec![right.clone()], None), Some(right));
        assert_eq!(CellFootnoteView::choose(Vec::new(), None), None);
    }

    fn text_box_footnote(shape: usize, text: &str) -> crate::note_editing::TextBoxFootnoteView {
        crate::note_editing::TextBoxFootnoteView {
            owner: crate::BodyObjectAddress { anchor: crate::Paragraph { section: 0, index: 0 }, control: shape },
            paragraph: 0, control: 0, number: 1, text: text.to_owned(),
            style_fingerprints: vec![[7; 32]; text.split("\r\n").count()],
        }
    }

    #[test]
    fn g099_text_box_footnote_selection_is_kept_per_text_box_and_restored_only_for_the_same_note() {
        use crate::note_editing::TextBoxFootnoteView;
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "글상자 각주" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.path().join("fixture.hwpx");
        std::fs::write(&source, b"synthetic text box notes").unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        let fingerprint = store.cell_fingerprint_for_content(DocumentContentFingerprint::of(b"synthetic text box notes")).unwrap();
        let generation = ViewSourceGeneration([6; 32]);
        let (first, second) = (text_box_footnote(1, " 첫\r\n둘째"), text_box_footnote(2, " 다른 글상자"));
        let range = (" 첫\r\n".len(), " 첫\r\n둘째".len());
        let saved = TextBoxFootnoteSelection::capture(fingerprint, generation, 0, &first, range).unwrap();
        assert_eq!(saved.restore(fingerprint, generation, 0, &first), Some(range));
        for changed in [
            TextBoxFootnoteView { number: 2, ..first.clone() },
            TextBoxFootnoteView { paragraph: 1, ..first.clone() },
            TextBoxFootnoteView { style_fingerprints: vec![[8; 32]; 2], ..first.clone() },
            text_box_footnote(1, " 첫\r\n바뀜"),
            second.clone(),
        ] {
            assert_eq!(saved.restore(fingerprint, generation, 0, &changed), None, "{changed:?}");
        }
        assert_eq!(saved.restore(fingerprint, generation, 1, &first), None);
        assert!(TextBoxFootnoteSelection::capture(fingerprint, generation, 0, &first, (" 첫".len() + 1, 0)).is_none());

        let absent = store.load_text_box_footnote(&first).unwrap();
        assert!(absent.value().is_none());
        assert!(absent.target.file_name().unwrap().to_string_lossy().ends_with("text-box-footnote.s0-p0-o1-q0-n0.json"));
        store.save_text_box_footnote(&absent, saved.clone()).unwrap();
        assert!(store.load_text_box_footnote(&second).unwrap().value().is_none());
        assert!(matches!(store.save_text_box_footnote(&store.load_text_box_footnote(&second).unwrap(), saved.clone()),
            Err(ViewPreferencesError::Conflict)));
        let reopened = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        let restored = reopened.load_text_box_footnote(&first).unwrap().value().unwrap();
        assert_eq!(restored.restore(fingerprint, generation, 0, &first), Some(range));
        assert_eq!(std::fs::read(&source).unwrap(), b"synthetic text box notes");
    }

    #[test]
    fn g099_next_cell_footnote_steps_through_one_cell_and_wraps() {
        use crate::note_editing::CellFootnoteView;
        let first = cell_footnote(0, 0, " 첫");
        let second = CellFootnoteView { control: 1, number: 2, ..cell_footnote(0, 0, " 둘") };
        let lower = CellFootnoteView { cell: crate::CellParagraph { paragraph: 2, ..first.cell }, number: 3, ..cell_footnote(0, 0, " 셋") };
        let other = cell_footnote(1, 0, " 옆 셀");
        let page = || vec![first.clone(), second.clone(), other.clone(), lower.clone()];
        let at = |view: &CellFootnoteView| (view.cell, view.control);
        assert_eq!(CellFootnoteView::next_after(page(), at(&first)), Some(second.clone()));
        assert_eq!(CellFootnoteView::next_after(page(), at(&second)), Some(lower.clone()), "another paragraph of the same cell");
        assert_eq!(CellFootnoteView::next_after(page(), at(&lower)), Some(first.clone()), "wraps within the cell");
        assert_eq!(CellFootnoteView::next_after(page(), at(&other)), Some(other.clone()), "the only note of its cell");
        let gone = (first.cell, 9);
        assert_eq!(CellFootnoteView::next_after(page(), gone), None);
    }

    #[test]
    fn g099_cell_footnote_records_are_kept_per_cell_owner_and_scope() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "표 셀 각주" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.path().join("fixture.hwpx");
        std::fs::write(&source, b"synthetic cell notes").unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        let fingerprint = store.cell_fingerprint_for_content(DocumentContentFingerprint::of(b"synthetic cell notes")).unwrap();
        let generation = ViewSourceGeneration([5; 32]);
        let (left, right) = (cell_footnote(0, 0, " 왼쪽\r\n둘째"), cell_footnote(1, 0, " 오른쪽"));
        let first = CellFootnoteSelection::capture(fingerprint, generation, 0, &left, (0, left.text.len())).unwrap();
        let second = CellFootnoteSelection::capture(fingerprint, generation, 0, &right, (1, 1)).unwrap();

        let absent = store.load_cell_footnote(left.cell, left.control).unwrap();
        assert!(absent.value().is_none());
        assert!(absent.target.file_name().unwrap().to_string_lossy().ends_with("cell-footnote.s0-p1-t0-r0-c0-q0-n0.json"));
        store.save_cell_footnote(&absent, first.clone()).unwrap();
        assert!(store.load_cell_footnote(right.cell, right.control).unwrap().value().is_none());
        store.save_cell_footnote(&store.load_cell_footnote(right.cell, right.control).unwrap(), second.clone()).unwrap();
        assert_eq!(store.load_cell_footnote(left.cell, left.control).unwrap().value(), Some(first.clone()));
        assert_eq!(store.load_cell_footnote(right.cell, right.control).unwrap().value(), Some(second.clone()));
        // A snapshot of one owner cannot publish another owner's record, and a stale snapshot is refused.
        assert!(matches!(store.save_cell_footnote(&store.load_cell_footnote(right.cell, right.control).unwrap(), first.clone()),
            Err(ViewPreferencesError::Conflict)));
        assert!(matches!(store.save_cell_footnote(&absent, first.clone()), Err(ViewPreferencesError::Conflict)));
        // A record of another document scope is refused on save.
        let foreign = CellFootnoteSelection::capture(
            CellDocumentFingerprint { scope: [3; 32], ..fingerprint }, generation, 0, &left, (0, 0),
        ).unwrap();
        assert!(matches!(store.save_cell_footnote(&store.load_cell_footnote(left.cell, left.control).unwrap(), foreign),
            Err(ViewPreferencesError::Conflict)));
        // The record survives reopening the store, as after a restart.
        let reopened = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        let restored = reopened.load_cell_footnote(left.cell, left.control).unwrap().value().unwrap();
        assert_eq!(restored.restore(fingerprint, generation, 0, &left), Some((0, left.text.len())));
        assert_eq!(std::fs::read(&source).unwrap(), b"synthetic cell notes");
    }
}
