use std::ops::Range;

use jueony_editor_native::{DocumentSourceLocation, DocumentVersion, Paragraph};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreError {
    InvalidPosition,
    InvalidText,
    StaleVersion,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActiveEnd {
    Start,
    End,
    Unspecified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Selection {
    pub start: i32,
    pub end: i32,
    pub active: ActiveEnd,
    pub interim: bool,
}

impl Selection {
    pub fn caret(at: i32) -> Self {
        Self { start: at, end: at, active: ActiveEnd::End, interim: false }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextChange {
    pub start: i32,
    pub old_end: i32,
    pub new_end: i32,
}

#[derive(Debug, Eq, PartialEq)]
pub struct PendingEdit<T = Paragraph> {
    pub expected: DocumentVersion,
    pub paragraph: T,
    pub bytes: Range<usize>,
    pub replacement: String,
    pub caret: usize,
    pub restored_anchor: Option<usize>,
}

pub struct Preedit<T = Paragraph> {
    pub expected: DocumentVersion,
    pub paragraph: T,
    pub anchor: usize,
    pub acp_start: i32,
    pub caret: i32,
    pub text: String,
}

#[derive(Clone, Copy)]
pub struct ParagraphSnapshot<'a, T = Paragraph> {
    pub version: DocumentVersion,
    pub paragraph: T,
    pub text: &'a str,
    pub caret: usize,
    pub anchor: Option<usize>,
}

pub type TextSnapshot<'a> = ParagraphSnapshot<'a, DocumentSourceLocation>;
pub type LocatedPendingEdit = PendingEdit<DocumentSourceLocation>;
pub type LocatedPreedit = Preedit<DocumentSourceLocation>;

impl<'a> From<ParagraphSnapshot<'a>> for TextSnapshot<'a> {
    fn from(snapshot: ParagraphSnapshot<'a>) -> Self {
        Self {
            version: snapshot.version,
            paragraph: DocumentSourceLocation::Body(snapshot.paragraph),
            text: snapshot.text,
            caret: snapshot.caret,
            anchor: snapshot.anchor,
        }
    }
}

impl<T> ParagraphSnapshot<'_, T> {
    fn selection_acp(self) -> Result<Selection, StoreError> {
        let map = |byte| {
            let prefix = self.text.get(..byte).ok_or(StoreError::InvalidPosition)?;
            i32::try_from(prefix.encode_utf16().count()).map_err(|_| StoreError::InvalidPosition)
        };
        let caret = map(self.caret)?;
        let Some(anchor) = self.anchor else { return Ok(Selection::caret(caret)) };
        let anchor = map(anchor)?;
        Ok(Selection {
            start: anchor.min(caret),
            end: anchor.max(caret),
            active: if caret < anchor { ActiveEnd::Start } else { ActiveEnd::End },
            interim: false,
        })
    }
}

#[derive(Clone)]
pub(crate) struct CompositionStart {
    selection: Selection,
    staged_units: Option<Vec<u16>>,
}

pub struct TextStore {
    version: DocumentVersion,
    location: DocumentSourceLocation,
    committed: String,
    units: Vec<u16>,
    selection: Selection,
    composition_start: Option<CompositionStart>,
    restored_reverse_selection: bool,
}

impl TextStore {
    pub(crate) fn matches_snapshot(&self, snapshot: TextSnapshot<'_>) -> bool {
        self.matches_target(snapshot.version, snapshot.paragraph)
            && self.committed == snapshot.text
            && snapshot.selection_acp() == Ok(self.selection)
    }

    pub fn new<'a>(snapshot: impl Into<TextSnapshot<'a>>) -> Result<Self, StoreError> {
        let snapshot = snapshot.into();
        let units = project(snapshot.text)?;
        let selection = snapshot.selection_acp()?;
        Ok(Self {
            version: snapshot.version,
            location: snapshot.paragraph,
            committed: snapshot.text.to_owned(),
            units,
            selection,
            composition_start: None,
            restored_reverse_selection: false,
        })
    }

    pub fn end(&self) -> i32 {
        self.units.len() as i32
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    pub fn matches_target(&self, version: DocumentVersion, location: DocumentSourceLocation) -> bool {
        self.version == version && self.location == location
    }

    pub fn set_selection(&mut self, selection: Selection) -> Result<(), StoreError> {
        self.edit_range(selection.start, selection.end)?;
        self.selection = selection;
        self.restored_reverse_selection = false;
        Ok(())
    }

    pub fn units(&self, start: i32, end: i32) -> Result<&[u16], StoreError> {
        let end = if end == -1 { self.end() } else { end };
        let range = self.index_range(start, end)?;
        Ok(&self.units[range])
    }

    pub fn query_insert(&self, start: i32, end: i32, units: u32) -> Result<TextChange, StoreError> {
        let range = self.edit_range(start, end)?;
        let retained = self.units.len() - range.len();
        let staged_len = retained.checked_add(units as usize).ok_or(StoreError::InvalidPosition)?;
        i32::try_from(staged_len).map_err(|_| StoreError::InvalidPosition)?;
        let new_end = i32::try_from(range.start + units as usize).map_err(|_| StoreError::InvalidPosition)?;
        Ok(TextChange { start, old_end: end, new_end })
    }

    pub fn replace(&mut self, start: i32, end: i32, replacement: &[u16]) -> Result<TextChange, StoreError> {
        let count = u32::try_from(replacement.len()).map_err(|_| StoreError::InvalidPosition)?;
        let change = self.query_insert(start, end, count)?;
        if char::decode_utf16(replacement.iter().copied()).any(|unit| unit.is_err()) {
            return Err(StoreError::InvalidText);
        }
        self.units.splice(start as usize..end as usize, replacement.iter().copied());
        self.selection = Selection::caret(change.new_end);
        self.restored_reverse_selection = false;
        Ok(change)
    }

    #[cfg(test)]
    pub fn begin_composition(&mut self) -> bool {
        self.begin_composition_from(None)
    }

    pub(crate) fn begin_composition_from(&mut self, checkpoint: Option<CompositionStart>) -> bool {
        if self.is_composing() {
            return false;
        }
        self.restored_reverse_selection = false;
        self.composition_start = Some(checkpoint.unwrap_or_else(|| self.composition_checkpoint()));
        true
    }

    pub(crate) fn composition_checkpoint(&self) -> CompositionStart {
        let staged_units = (!self.units.iter().copied().eq(self.committed.encode_utf16()))
            .then(|| self.units.clone());
        CompositionStart { selection: self.selection, staged_units }
    }

    pub(crate) fn active_composition_checkpoint(&self) -> Option<CompositionStart> {
        self.composition_start.clone()
    }

    pub(crate) fn restore_composition_checkpoint(&mut self, start: CompositionStart) -> Option<TextChange> {
        let unchanged = match &start.staged_units {
            Some(units) => self.units.as_slice() == units.as_slice(),
            None => self.units.iter().copied().eq(self.committed.encode_utf16()),
        };
        let change = (!unchanged).then(|| {
            let old_end = self.end();
            self.units = start.staged_units.unwrap_or_else(|| self.committed.encode_utf16().collect());
            TextChange { start: 0, old_end, new_end: self.end() }
        });
        self.restore_composition_selection(start.selection);
        change
    }

    pub fn is_composing(&self) -> bool {
        self.composition_start.is_some()
    }

    pub fn appended_preedit(&self) -> Option<Preedit> {
        let DocumentSourceLocation::Body(paragraph) = self.location else { return None };
        self.project_preedit(paragraph)
    }

    pub fn appended_preedit_at(&self, version: DocumentVersion, location: DocumentSourceLocation) -> Option<LocatedPreedit> {
        if !self.matches_target(version, location) {
            return None;
        }
        self.project_preedit(location)
    }

    fn project_preedit<T>(&self, paragraph: T) -> Option<Preedit<T>> {
        if !self.is_composing() {
            return None;
        }
        let staged = String::from_utf16(&self.units).ok()?;
        let appended = staged.strip_prefix(&self.committed)?.to_owned();
        if appended.is_empty() {
            return None;
        }
        Some(Preedit {
            expected: self.version,
            paragraph,
            anchor: self.committed.len(),
            acp_start: self.committed.encode_utf16().count() as i32,
            caret: self.caret(),
            text: appended,
        })
    }

    pub fn end_composition(&mut self) -> bool {
        let Some(start) = self.composition_start.take() else { return false };
        // TSF reports composition end for both a commit and a cancellation.
        // Compare against the projection at composition start, including earlier writes.
        let unchanged = match start.staged_units {
            Some(units) => self.units == units,
            None => self.units.iter().copied().eq(self.committed.encode_utf16()),
        };
        if unchanged && self.selection != start.selection {
            self.restore_composition_selection(start.selection);
            return true;
        }
        false
    }

    fn restore_composition_selection(&mut self, selection: Selection) {
        self.selection = selection;
        self.restored_reverse_selection = selection.active == ActiveEnd::Start
            && selection.start < selection.end && !selection.interim;
    }

    pub fn pending_edit(&self, current: DocumentVersion, paragraph: Paragraph) -> Result<Option<PendingEdit>, StoreError> {
        self.edit_after_composition(current, DocumentSourceLocation::Body(paragraph), paragraph)
    }

    pub fn pending_edit_at(
        &self, current: DocumentVersion, location: DocumentSourceLocation,
    ) -> Result<Option<LocatedPendingEdit>, StoreError> {
        self.edit_after_composition(current, location, location)
    }

    fn edit_after_composition<T>(
        &self, current: DocumentVersion, location: DocumentSourceLocation, paragraph: T,
    ) -> Result<Option<PendingEdit<T>>, StoreError> {
        if !self.matches_target(current, location) {
            return Err(StoreError::StaleVersion);
        }
        if self.is_composing() {
            return Ok(None);
        }
        let staged = String::from_utf16(&self.units).map_err(|_| StoreError::InvalidText)?;
        if staged == self.committed {
            return Ok(None);
        }
        let start = equal_prefix(&self.committed, &staged);
        let suffix = equal_suffix(&self.committed[start..], &staged[start..]);
        Ok(Some(PendingEdit {
            expected: current,
            paragraph,
            bytes: start..self.committed.len() - suffix,
            replacement: staged[start..staged.len() - suffix].to_owned(),
            caret: byte_at_acp(&staged, self.caret())?,
            restored_anchor: self.restored_reverse_selection
                .then(|| byte_at_acp(&staged, self.selection.end)).transpose()?,
        }))
    }

    fn caret(&self) -> i32 {
        if self.selection.active == ActiveEnd::Start { self.selection.start } else { self.selection.end }
    }

    pub fn synchronize<'a>(&mut self, snapshot: impl Into<TextSnapshot<'a>>) -> Result<Option<TextChange>, StoreError> {
        let snapshot = snapshot.into();
        let selection = snapshot.selection_acp()?;
        let change = if self.units.iter().copied().eq(snapshot.text.encode_utf16()) {
            None
        } else {
            let units = project(snapshot.text)?;
            let change = TextChange { start: 0, old_end: self.end(), new_end: units.len() as i32 };
            self.units = units;
            Some(change)
        };
        if self.committed != snapshot.text {
            self.committed.clear();
            self.committed.push_str(snapshot.text);
        }
        self.version = snapshot.version;
        self.location = snapshot.paragraph;
        self.composition_start = None;
        self.restored_reverse_selection = false;
        self.selection = selection;
        Ok(change)
    }

    fn index_range(&self, start: i32, end: i32) -> Result<Range<usize>, StoreError> {
        if start < 0 || start > end || end > self.end() {
            return Err(StoreError::InvalidPosition);
        }
        Ok(start as usize..end as usize)
    }

    fn edit_range(&self, start: i32, end: i32) -> Result<Range<usize>, StoreError> {
        let range = self.index_range(start, end)?;
        if !self.is_scalar_boundary(range.start) || !self.is_scalar_boundary(range.end) {
            return Err(StoreError::InvalidPosition);
        }
        Ok(range)
    }

    fn is_scalar_boundary(&self, index: usize) -> bool {
        self.units.get(index).is_none_or(|unit| !(0xdc00..=0xdfff).contains(unit))
    }
}

fn project(text: &str) -> Result<Vec<u16>, StoreError> {
    let units: Vec<_> = text.encode_utf16().collect();
    i32::try_from(units.len()).map_err(|_| StoreError::InvalidPosition)?;
    Ok(units)
}

fn byte_at_acp(text: &str, acp: i32) -> Result<usize, StoreError> {
    let mut units = 0;
    for (byte, character) in text.char_indices() {
        if units == acp {
            return Ok(byte);
        }
        units += character.len_utf16() as i32;
    }
    if units == acp { Ok(text.len()) } else { Err(StoreError::InvalidPosition) }
}

fn equal_prefix(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum()
}

fn equal_suffix(a: &str, b: &str) -> usize {
    a.chars().rev().zip(b.chars().rev()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum()
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Access {
    Read,
    ReadWrite,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LockAction {
    Grant,
    Queue,
    DenySync,
}

#[derive(Default)]
pub struct Locks {
    held: Option<Access>,
    pending: Option<Access>,
}

impl Locks {
    pub fn holds(&self, minimum: Access) -> bool {
        self.held.is_some_and(|access| access >= minimum)
    }

    pub fn request(&mut self, access: Access, synchronous: bool, application_busy: bool) -> LockAction {
        if self.held.is_none() && !application_busy && (synchronous || self.pending.is_none()) {
            self.held = Some(access);
            // Only grant_pending consumes a request already promised asynchronously.
            LockAction::Grant
        } else if synchronous {
            LockAction::DenySync
        } else {
            self.pending = self.pending.max(Some(access));
            LockAction::Queue
        }
    }

    pub fn grant_pending(&mut self) -> Option<Access> {
        if self.held.is_some() {
            return None;
        }
        let access = self.pending.take()?;
        self.held = Some(access);
        Some(access)
    }

    pub fn release(&mut self) {
        self.held = None;
    }

    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{CellParagraph, ReplaceText, TableAddress, TextRange, open};

    const FIRST: Paragraph = Paragraph { section: 0, index: 0 };

    fn snapshot(version: DocumentVersion, text: &str) -> ParagraphSnapshot<'_> {
        ParagraphSnapshot { version, paragraph: FIRST, text, caret: text.len(), anchor: None }
    }

    #[test]
    fn reverse_unicode_selection_is_projected_in_acp_order() {
        let version = open().create_document().unwrap();
        let snapshot = ParagraphSnapshot { caret: 3, anchor: Some(7), ..snapshot(version, "한📝글") };
        let selected = TextStore::new(snapshot).unwrap().selection();
        assert_eq!(selected, Selection { start: 1, end: 3, active: ActiveEnd::Start, interim: false });
    }

    #[test]
    fn acp_reads_utf16_and_commits_a_scalar_bounded_span_at_composition_end() {
        let version = open().create_document().unwrap();
        let mut text = TextStore::new(snapshot(version, "한📝글")).unwrap();
        assert_eq!(text.end(), 4);
        assert_eq!(text.units(2, 3).unwrap(), &[0xdcdd]);
        assert_eq!(text.replace(2, 3, &[]), Err(StoreError::InvalidPosition));
        assert!(text.begin_composition());
        assert!(!text.begin_composition());
        assert_eq!(text.replace(1, 3, &[0xd800]), Err(StoreError::InvalidText));
        let replacement: Vec<_> = "가".encode_utf16().collect();
        text.replace(1, 3, &replacement).unwrap();
        assert!(text.pending_edit(version, FIRST).unwrap().is_none());
        text.end_composition();
        assert_eq!(text.pending_edit(version, FIRST).unwrap(), Some(PendingEdit {
            expected: version, paragraph: FIRST, bytes: 3..7, replacement: "가".into(), caret: 6, restored_anchor: None,
        }));
        let other_paragraph = Paragraph { section: 0, index: 1 };
        assert_eq!(text.pending_edit(version, other_paragraph), Err(StoreError::StaleVersion));
        let stale = DocumentVersion { revision: version.revision + 1, ..version };
        assert_eq!(text.pending_edit(stale, FIRST), Err(StoreError::StaleVersion));
        assert!(text.synchronize(snapshot(stale, "한가글")).unwrap().is_none());
        assert!(text.pending_edit(stale, FIRST).unwrap().is_none());
        assert!(text.synchronize(ParagraphSnapshot { paragraph: other_paragraph, caret: 3, ..snapshot(stale, "한가글") }).unwrap().is_none());
        assert_eq!(text.selection(), Selection::caret(1));
        assert!(text.pending_edit(stale, other_paragraph).unwrap().is_none());
    }

    #[test]
    fn composition_cancel_preserves_text_and_selection() {
        let version = open().create_document().unwrap();
        let mut text = TextStore::new(snapshot(version, "한")).unwrap();
        assert!(text.begin_composition());
        text.replace(1, 1, &[0x3131]).unwrap();
        assert_eq!(text.synchronize(snapshot(version, "한")).unwrap(), Some(TextChange { start: 0, old_end: 2, new_end: 1 }));
        assert_eq!(text.selection(), Selection::caret(1));
        assert!(text.pending_edit(version, FIRST).unwrap().is_none());
    }

    #[test]
    fn a_composition_that_restores_the_original_text_restores_the_backward_selection() {
        let version = open().create_document().unwrap();
        let mut text = TextStore::new(ParagraphSnapshot {
            caret: 3, anchor: Some(7), ..snapshot(version, "한📝글")
        }).unwrap();
        let before = text.selection();
        assert_eq!((before.start, before.end, before.active), (1, 3, ActiveEnd::Start));
        assert!(text.begin_composition());
        text.replace(1, 3, &[0xac00]).unwrap();
        let original: Vec<_> = "📝".encode_utf16().collect();
        text.replace(1, 2, &original).unwrap();
        assert!(text.end_composition());
        assert_eq!(text.selection(), before);
        assert!(text.pending_edit(version, FIRST).unwrap().is_none());
    }

    #[test]
    fn g019_cancel_restores_selection_without_discarding_earlier_staged_input() {
        let version = open().create_document().unwrap();
        let mut text = TextStore::new(snapshot(version, "한📝글")).unwrap();
        text.replace(4, 4, &[0xb098]).unwrap(); // A separate TSF write before the composition.
        let before = Selection { start: 1, end: 3, active: ActiveEnd::Start, interim: false };
        text.set_selection(before).unwrap();
        assert!(text.begin_composition());
        text.replace(1, 3, &[0xac00]).unwrap();
        let original: Vec<_> = "📝".encode_utf16().collect();
        text.replace(1, 2, &original).unwrap();
        assert!(text.end_composition());
        assert_eq!(text.selection(), before);
        let pending = text.pending_edit(version, FIRST).unwrap().unwrap();
        assert_eq!(pending.bytes, 10..10);
        assert_eq!(pending.replacement, "나");
        assert_eq!(pending.caret, 3);
        assert_eq!(pending.restored_anchor, Some(7));
        text.set_selection(Selection::caret(1)).unwrap();
        assert_eq!(text.pending_edit(version, FIRST).unwrap().unwrap().restored_anchor, None);

        text.set_selection(before).unwrap();
        let checkpoint = text.composition_checkpoint();
        text.replace(1, 3, &[0x3131]).unwrap(); // A TIP can insert a first jamo before OnStartComposition.
        assert!(text.begin_composition_from(Some(checkpoint.clone())));
        text.replace(1, 2, &[0xac00]).unwrap();
        assert!(!text.end_composition()); // The TIP can leave final units during Escape.
        assert_eq!(text.restore_composition_checkpoint(checkpoint),
            Some(TextChange { start: 0, old_end: 4, new_end: 5 }));
        assert_eq!(text.selection(), before);
        assert_eq!(text.pending_edit(version, FIRST).unwrap().unwrap(), pending);
    }

    #[test]
    fn cell_preedit_and_final_edit_require_the_exact_typed_location_and_version() {
        let mut editor = open();
        let version = editor.create_document().unwrap();
        let other_document = editor.create_document().unwrap();
        let table = TableAddress { anchor: FIRST, control: 0 };
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let target = DocumentSourceLocation::Cell(cell);
        let next_cell = DocumentSourceLocation::Cell(CellParagraph { column: 1, ..cell });
        let next_paragraph = DocumentSourceLocation::Cell(CellParagraph { paragraph: 1, ..cell });
        let next_table = DocumentSourceLocation::Cell(CellParagraph {
            table: TableAddress { control: 1, ..table }, ..cell
        });
        let initial = TextSnapshot { version, paragraph: target, text: "한📝", caret: 7, anchor: None };
        let mut store = TextStore::new(initial).unwrap();
        assert!(store.begin_composition());
        store.replace(3, 3, &[0xac00]).unwrap();
        let staged = store.appended_preedit_at(version, target).unwrap();
        assert_eq!((staged.expected, staged.paragraph), (version, target));
        assert_eq!((staged.anchor, staged.acp_start, staged.caret, staged.text.as_str()), (7, 3, 4, "가"));
        assert!(store.appended_preedit().is_none());
        assert!(store.pending_edit_at(version, target).unwrap().is_none());
        for other in [DocumentSourceLocation::Body(FIRST), next_cell, next_paragraph, next_table] {
            assert!(store.appended_preedit_at(version, other).is_none());
            assert_eq!(store.pending_edit_at(version, other), Err(StoreError::StaleVersion));
        }
        for changed in [other_document, DocumentVersion { revision: version.revision + 1, ..version }] {
            assert!(store.appended_preedit_at(changed, target).is_none());
            assert_eq!(store.pending_edit_at(changed, target), Err(StoreError::StaleVersion));
        }

        store.end_composition();
        assert!(store.appended_preedit_at(version, target).is_none());
        assert_eq!(store.pending_edit_at(version, next_cell), Err(StoreError::StaleVersion));
        assert_eq!(store.pending_edit(version, FIRST), Err(StoreError::StaleVersion));
        assert_eq!(store.pending_edit_at(version, target).unwrap(), Some(LocatedPendingEdit {
            expected: version, paragraph: target, bytes: 7..7, replacement: "가".into(), caret: 10, restored_anchor: None,
        }));

        let next = TextSnapshot { paragraph: next_cell, text: "한📝가", caret: 10, ..initial };
        assert!(store.synchronize(next).unwrap().is_none());
        assert_eq!(store.pending_edit_at(version, target), Err(StoreError::StaleVersion));
        assert!(store.pending_edit_at(version, next_cell).unwrap().is_none());
    }

    #[test]
    fn a_completed_composition_is_a_single_undoable_document_change() {
        let mut editor = open();
        let original = editor.create_document().unwrap();
        let mut store = TextStore::new(snapshot(original, editor.paragraph(original, FIRST).unwrap())).unwrap();
        assert!(store.begin_composition());
        store.replace(0, 0, &[0x314e]).unwrap();
        store.replace(0, 1, &[0xd558]).unwrap();
        store.replace(0, 1, &[0xd55c]).unwrap();
        let staged = store.appended_preedit().unwrap();
        assert_eq!((staged.anchor, staged.acp_start, staged.caret, staged.text.as_str()), (0, 0, 1, "한"));
        assert!(store.pending_edit(original, FIRST).unwrap().is_none());
        assert_eq!(editor.paragraph(original, FIRST).unwrap(), "");
        store.end_composition();
        assert!(store.appended_preedit().is_none());
        let edit = store.pending_edit(original, FIRST).unwrap().unwrap();
        let committed = editor.replace_text(ReplaceText {
            version: edit.expected,
            range: TextRange { paragraph: edit.paragraph, bytes: edit.bytes },
            replacement: &edit.replacement,
        }).unwrap();
        assert_eq!(editor.paragraph(committed, FIRST).unwrap(), "한");
        store.synchronize(snapshot(committed, "한")).unwrap();
        assert!(store.pending_edit(committed, FIRST).unwrap().is_none());
        let restored = editor.undo(committed).unwrap();
        assert_eq!(editor.paragraph(restored, FIRST).unwrap(), "");
    }

    #[test]
    fn synchronous_read_preserves_the_queued_composition_write() {
        let mut locks = Locks::default();
        assert_eq!(locks.request(Access::ReadWrite, false, true), LockAction::Queue);
        assert_eq!(locks.request(Access::Read, true, false), LockAction::Grant);
        assert!(locks.holds(Access::Read));
        assert!(!locks.holds(Access::ReadWrite));
        locks.release();
        assert_eq!(locks.grant_pending(), Some(Access::ReadWrite));
        locks.release();
        assert_eq!(locks.grant_pending(), None);
    }

    #[test]
    fn queued_lock_upgrades_without_interrupting_the_current_read() {
        let mut locks = Locks::default();
        assert_eq!(locks.request(Access::Read, true, false), LockAction::Grant);
        assert!(locks.holds(Access::Read));
        assert!(!locks.holds(Access::ReadWrite));
        assert_eq!(locks.request(Access::Read, false, false), LockAction::Queue);
        assert_eq!(locks.request(Access::ReadWrite, false, false), LockAction::Queue);
        assert_eq!(locks.request(Access::Read, true, false), LockAction::DenySync);
        assert_eq!(locks.grant_pending(), None);
        locks.release();
        assert!(locks.has_pending());
        assert_eq!(locks.request(Access::Read, false, false), LockAction::Queue);
        assert_eq!(locks.grant_pending(), Some(Access::ReadWrite));
        locks.release();
        assert!(!locks.has_pending());
    }
}
