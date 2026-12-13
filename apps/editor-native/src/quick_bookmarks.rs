//! 쉬운 책갈피: Hangul 2024's 위치 기억 (Ctrl+K,1~0) and 기억된 위치로 (Ctrl+Q,1~0).
//!
//! As in Hangul, the ten slots belong to the user, not to a document: each holds a document path
//! and a paragraph, and the document itself is not changed (no undo, no 수정됨). Ctrl+K,n marks
//! the caret's paragraph; the same Ctrl+K,n in that paragraph removes the mark, and anywhere else
//! (this document or another) moves the slot there. Ctrl+Q,n goes to the start of the marked
//! paragraph, first bringing its document forward or opening it. Hangul keeps the slots in the
//! registry; Jueony keeps them in `%LOCALAPPDATA%\Jueony\QuickBookmarks\quick-bookmarks.json`.
//!
//! A marked paragraph follows the open document's text changes (`TextChange::map`): paragraphs
//! inserted or removed before it renumber it, and joining it onto a non-empty paragraph before it
//! removes the mark, as Hangul's help describes (joining onto an empty paragraph keeps it).

use std::fs;
use std::io::{self, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use jueony_editor_native::{
    CellParagraph, DocumentSourceLocation, DocumentVersion, Paragraph, StoryPosition, TableAddress, TextChange,
};
use serde::{Deserialize, Serialize};

pub(crate) const SLOTS: usize = 10;
const FILE: &str = "quick-bookmarks.json";
const SCHEMA: u32 = 1;
const MAX_BYTES: u64 = 256 * 1024;

/// The slot of a digit key (Ctrl+K,1 is slot 0, …, Ctrl+K,0 is slot 9).
pub(crate) fn slot_for_key(key: u16) -> Option<usize> {
    match key {
        0x31..=0x39 => Some(usize::from(key - 0x31)),
        0x30 => Some(9),
        _ => None,
    }
}

/// The digit that names a slot.
pub(crate) fn slot_digit(slot: usize) -> char {
    if slot >= 9 { '0' } else { char::from(b'1' + slot as u8) }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct QuickBookmark {
    pub(crate) path: PathBuf,
    pub(crate) place: DocumentSourceLocation,
}

pub(crate) type Slots = [Option<QuickBookmark>; SLOTS];

/// Whether two document paths name the same file (case and the `\\?\` prefix aside).
pub(crate) fn same_path(first: &Path, second: &Path) -> bool {
    fn key(path: &Path) -> String {
        let text = path.to_string_lossy().replace('/', "\\");
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{rest}").to_lowercase()
        } else {
            text.strip_prefix(r"\\?\").unwrap_or(&text).to_lowercase()
        }
    }
    key(first) == key(second)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    schema: u32,
    slots: Vec<Option<StoredBookmark>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StoredBookmark {
    /// The path's UTF-16 units, so any Windows path survives.
    path: Vec<u16>,
    place: StoredPlace,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum StoredPlace {
    Body { section: usize, paragraph: usize },
    Cell { section: usize, anchor: usize, control: usize, row: u16, column: u16, paragraph: usize },
}

impl From<DocumentSourceLocation> for StoredPlace {
    fn from(place: DocumentSourceLocation) -> Self {
        match place {
            DocumentSourceLocation::Body(paragraph) => Self::Body { section: paragraph.section, paragraph: paragraph.index },
            DocumentSourceLocation::Cell(cell) => Self::Cell {
                section: cell.table.anchor.section, anchor: cell.table.anchor.index, control: cell.table.control,
                row: cell.row, column: cell.column, paragraph: cell.paragraph,
            },
        }
    }
}

impl From<StoredPlace> for DocumentSourceLocation {
    fn from(place: StoredPlace) -> Self {
        match place {
            StoredPlace::Body { section, paragraph } => Self::Body(Paragraph { section, index: paragraph }),
            StoredPlace::Cell { section, anchor, control, row, column, paragraph } => Self::Cell(CellParagraph {
                table: TableAddress { anchor: Paragraph { section, index: anchor }, control },
                row, column, paragraph,
            }),
        }
    }
}

/// Reads the slots kept in `directory`. A missing folder or file has no marks.
pub(crate) fn load(directory: &Path) -> io::Result<Slots> {
    let file = directory.join(FILE);
    let bytes = match fs::metadata(&file) {
        Ok(metadata) if metadata.len() > MAX_BYTES => return Err(io::Error::new(io::ErrorKind::InvalidData, "too large")),
        Ok(_) => fs::read(&file)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Default::default()),
        Err(error) => return Err(error),
    };
    let invalid = |_| io::Error::new(io::ErrorKind::InvalidData, "quick bookmarks");
    let snapshot: Snapshot = serde_json::from_slice(&bytes).map_err(invalid)?;
    if snapshot.schema != SCHEMA || snapshot.slots.len() != SLOTS {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "quick bookmarks schema"));
    }
    let mut slots: Slots = Default::default();
    for (slot, stored) in slots.iter_mut().zip(snapshot.slots) {
        *slot = stored.map(|stored| QuickBookmark {
            path: PathBuf::from(std::ffi::OsString::from_wide(&stored.path)),
            place: stored.place.into(),
        });
    }
    Ok(slots)
}

/// Writes the slots into `directory` (created if needed), replacing the file in one step.
pub(crate) fn save(directory: &Path, slots: &Slots) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let snapshot = Snapshot {
        schema: SCHEMA,
        slots: slots.iter().map(|slot| slot.as_ref().map(|mark| StoredBookmark {
            path: mark.path.as_os_str().encode_wide().collect(),
            place: mark.place.into(),
        })).collect(),
    };
    let bytes = serde_json::to_vec(&snapshot).map_err(io::Error::other)?;
    let mut stage = tempfile::NamedTempFile::new_in(directory)?;
    stage.write_all(&bytes)?;
    stage.as_file().sync_all()?;
    stage.persist(directory.join(FILE)).map_err(|error| error.error)?;
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Toggled {
    /// The slot was empty and now marks the paragraph.
    Set,
    /// The slot marked another paragraph (or document) and now marks this one.
    Moved,
    /// The slot marked this paragraph and is empty now.
    Removed,
}

/// The slots of one window, with the document revisions their paragraphs were last mapped to.
pub(crate) struct QuickBookmarks {
    directory: PathBuf,
    slots: Slots,
    /// The file's modification time and length when it was last read or written.
    stamp: Option<(SystemTime, u64)>,
    seen: Vec<DocumentVersion>,
}

impl QuickBookmarks {
    pub(crate) fn new(directory: PathBuf) -> Self {
        Self { directory, slots: Default::default(), stamp: None, seen: Vec::new() }
    }

    pub(crate) fn slots(&self) -> &Slots {
        &self.slots
    }

    /// Reads the file again when it changed since it was last read (another window marked a slot).
    pub(crate) fn refresh(&mut self) -> io::Result<()> {
        let stamp = match fs::metadata(self.directory.join(FILE)) {
            Ok(metadata) => Some((metadata.modified()?, metadata.len())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        if stamp != self.stamp {
            self.slots = load(&self.directory)?;
            self.stamp = stamp;
        }
        Ok(())
    }

    fn persist(&mut self) -> io::Result<()> {
        save(&self.directory, &self.slots)?;
        let metadata = fs::metadata(self.directory.join(FILE))?;
        self.stamp = Some((metadata.modified()?, metadata.len()));
        Ok(())
    }

    /// Remembers that the document's marks are mapped up to `version`, without changes.
    fn note_seen(&mut self, version: DocumentVersion) -> Option<DocumentVersion> {
        match self.seen.iter_mut().find(|seen| seen.document == version.document) {
            Some(seen) => Some(std::mem::replace(seen, version)),
            None => {
                self.seen.push(version);
                None
            }
        }
    }

    /// Moves the marks of the document at `path` through the text changes it received since it
    /// was last seen. `changes_since` gives them. Returns whether a mark moved or went away.
    pub(crate) fn follow(
        &mut self, path: Option<&Path>, version: DocumentVersion,
        changes_since: impl FnOnce(DocumentVersion) -> Vec<TextChange>,
    ) -> io::Result<bool> {
        let Some(before) = self.note_seen(version) else { return Ok(false) };
        if before == version {
            return Ok(false);
        }
        let Some(path) = path else { return Ok(false) };
        if !self.slots.iter().flatten().any(|mark| same_path(&mark.path, path)) {
            self.refresh()?;
            if !self.slots.iter().flatten().any(|mark| same_path(&mark.path, path)) {
                return Ok(false);
            }
        }
        let changes = changes_since(before);
        if changes.is_empty() {
            return Ok(false);
        }
        self.refresh()?;
        let mut changed = false;
        for slot in &mut self.slots {
            let Some(mark) = slot.as_mut().filter(|mark| same_path(&mark.path, path)) else { continue };
            match follow_paragraph(mark.place, &changes) {
                Some(place) if place == mark.place => {}
                Some(place) => {
                    mark.place = place;
                    changed = true;
                }
                None => {
                    *slot = None;
                    changed = true;
                }
            }
        }
        if changed {
            self.persist()?;
        }
        Ok(changed)
    }

    /// Ctrl+K,n on the caret's paragraph `place` of the document at `path`, open at `version`.
    pub(crate) fn toggle(
        &mut self, slot: usize, path: &Path, place: DocumentSourceLocation, version: DocumentVersion,
    ) -> io::Result<Toggled> {
        self.refresh()?;
        self.note_seen(version);
        let outcome = match &self.slots[slot] {
            Some(mark) if same_path(&mark.path, path) && mark.place == place => Toggled::Removed,
            Some(_) => Toggled::Moved,
            None => Toggled::Set,
        };
        self.slots[slot] = (outcome != Toggled::Removed).then(|| QuickBookmark { path: path.to_path_buf(), place });
        self.persist()?;
        Ok(outcome)
    }

    /// The marked paragraphs of the document at `path`, each with its slot.
    pub(crate) fn marks_in(&self, path: &Path) -> Vec<(DocumentSourceLocation, usize)> {
        self.slots.iter().enumerate()
            .filter_map(|(slot, mark)| mark.as_ref().filter(|mark| same_path(&mark.path, path)).map(|mark| (mark.place, slot)))
            .collect()
    }
}

/// Where a marked paragraph is after `changes`, or `None` when it was joined onto the end of a
/// non-empty paragraph before it (Hangul then removes the mark).
pub(crate) fn follow_paragraph(place: DocumentSourceLocation, changes: &[TextChange]) -> Option<DocumentSourceLocation> {
    let mut position = StoryPosition { paragraph: place, byte: 0 };
    for change in changes {
        position = change.map(position);
        if position.byte != 0 {
            return None;
        }
    }
    Some(position.paragraph)
}

/// What Ctrl+Q,n needs from the window.
pub(crate) trait QuickBookmarkHost {
    /// The path of the document being edited, if it has one.
    fn active_path(&self) -> Option<PathBuf>;
    /// Brings forward another open document (tab) at `path`. `false` when none is open.
    fn show_open_document(&mut self, path: &Path) -> bool;
    /// Opens the closed document at `path` and shows it. `false` when it cannot be opened.
    fn open_document(&mut self, path: &Path) -> bool;
    /// Puts the caret at the start of `place` in the shown document. `false` when it is not there.
    fn move_to_paragraph(&mut self, place: DocumentSourceLocation) -> bool;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Went {
    /// Nothing is remembered in the slot.
    Empty,
    /// The caret is at the start of the marked paragraph of an open document.
    Moved,
    /// The document was opened first, then the caret moved.
    Opened,
    /// The marked document could not be opened.
    NotOpened,
    /// The document is shown but no longer has the marked paragraph.
    ParagraphGone,
}

/// Ctrl+Q,n.
pub(crate) fn go_to(slots: &Slots, slot: usize, host: &mut impl QuickBookmarkHost) -> Went {
    let Some(mark) = slots.get(slot).and_then(Option::as_ref) else { return Went::Empty };
    let opened = if host.active_path().is_some_and(|active| same_path(&active, &mark.path)) || host.show_open_document(&mark.path) {
        false
    } else if host.open_document(&mark.path) {
        true
    } else {
        return Went::NotOpened;
    };
    if !host.move_to_paragraph(mark.place) {
        return Went::ParagraphGone;
    }
    if opened { Went::Opened } else { Went::Moved }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(index: usize) -> DocumentSourceLocation {
        DocumentSourceLocation::Body(Paragraph { section: 0, index })
    }

    fn at(index: usize, byte: usize) -> StoryPosition {
        StoryPosition { paragraph: body(index), byte }
    }

    fn split(index: usize, byte: usize) -> TextChange {
        TextChange { start: at(index, byte), removed_end: at(index, byte), inserted_end: at(index + 1, 0),
            removed_breaks_first: false, inserted_breaks_first: true }
    }

    fn join(index: usize, length: usize) -> TextChange {
        TextChange { start: at(index, length), removed_end: at(index + 1, 0), inserted_end: at(index, length),
            removed_breaks_first: true, inserted_breaks_first: false }
    }

    fn version(document: jueony_editor_native::DocumentId, revision: u64) -> DocumentVersion {
        DocumentVersion { document, revision }
    }

    #[test]
    fn digit_keys_name_hanguls_ten_slots() {
        assert_eq!(slot_for_key(u16::from(b'1')), Some(0));
        assert_eq!(slot_for_key(u16::from(b'9')), Some(8));
        assert_eq!(slot_for_key(u16::from(b'0')), Some(9));
        assert_eq!(slot_for_key(u16::from(b'A')), None);
        assert_eq!((0..SLOTS).map(slot_digit).collect::<String>(), "1234567890");
        assert!(same_path(Path::new(r"\\?\C:\Docs\A.hwp"), Path::new(r"c:\docs\a.HWP")));
        assert!(same_path(Path::new(r"\\?\UNC\server\share\a.hwp"), Path::new(r"\\server\share\a.hwp")));
        assert!(!same_path(Path::new(r"C:\Docs\A.hwp"), Path::new(r"C:\Docs\B.hwp")));
    }

    #[test]
    fn slot_store_round_trips_body_and_cell_marks_and_keeps_bad_files() {
        let scratch = tempfile::tempdir().unwrap();
        let directory = scratch.path().join("Jueony").join("QuickBookmarks");
        assert_eq!(load(&directory).unwrap(), Slots::default(), "nothing stored yet");
        let cell = DocumentSourceLocation::Cell(CellParagraph {
            table: TableAddress { anchor: Paragraph { section: 1, index: 4 }, control: 2 }, row: 3, column: 1, paragraph: 2,
        });
        let mut slots = Slots::default();
        slots[0] = Some(QuickBookmark { path: PathBuf::from(r"C:\문서\보고서.hwpx"), place: body(7) });
        slots[9] = Some(QuickBookmark { path: PathBuf::from(r"D:\표.hwp"), place: cell });
        save(&directory, &slots).unwrap();
        assert_eq!(load(&directory).unwrap(), slots);
        let text = fs::read_to_string(directory.join(FILE)).unwrap();
        assert!(text.starts_with(r#"{"schema":1,"slots":[{"path":["#), "{text}");

        // A damaged or foreign file is an error, not an empty list, so nothing overwrites it unseen.
        fs::write(directory.join(FILE), b"{\"schema\":2,\"slots\":[]}").unwrap();
        assert_eq!(load(&directory).unwrap_err().kind(), io::ErrorKind::InvalidData);
        fs::write(directory.join(FILE), b"not json").unwrap();
        let mut marks = QuickBookmarks::new(directory.clone());
        assert!(marks.refresh().is_err());
    }

    #[test]
    fn ctrl_k_marks_toggles_and_moves_a_slot_as_hangul_does() {
        let scratch = tempfile::tempdir().unwrap();
        let directory = scratch.path().to_path_buf();
        let document = jueony_editor_native::open().create_document().unwrap().document;
        let first = Path::new(r"C:\docs\first.hwp");
        let second = Path::new(r"C:\docs\second.hwpx");
        let mut marks = QuickBookmarks::new(directory.clone());
        assert_eq!(marks.toggle(0, first, body(3), version(document, 0)).unwrap(), Toggled::Set);
        // 중복 적용: another slot on the same paragraph.
        assert_eq!(marks.toggle(1, first, body(3), version(document, 0)).unwrap(), Toggled::Set);
        assert_eq!(marks.marks_in(first), [(body(3), 0), (body(3), 1)]);
        // 지우기: the same key in the same paragraph removes the mark.
        assert_eq!(marks.toggle(1, first, body(3), version(document, 0)).unwrap(), Toggled::Removed);
        assert_eq!(marks.marks_in(first), [(body(3), 0)]);
        // 마지막 위치만 기억: the same key elsewhere, here or in another document, moves the slot.
        assert_eq!(marks.toggle(0, first, body(5), version(document, 0)).unwrap(), Toggled::Moved);
        assert_eq!(marks.toggle(0, second, body(5), version(document, 0)).unwrap(), Toggled::Moved);
        assert!(marks.marks_in(first).is_empty());
        assert_eq!(marks.marks_in(&PathBuf::from(r"\\?\C:\DOCS\SECOND.HWPX")), [(body(5), 0)]);
        assert_eq!(marks.toggle(9, second, body(0), version(document, 0)).unwrap(), Toggled::Set);

        // Another window (a second store on the same folder) sees and changes the same slots.
        let mut other = QuickBookmarks::new(directory.clone());
        other.refresh().unwrap();
        assert_eq!(other.slots(), marks.slots());
        assert_eq!(other.toggle(9, second, body(0), version(document, 0)).unwrap(), Toggled::Removed);
        assert_eq!(marks.toggle(9, second, body(0), version(document, 0)).unwrap(), Toggled::Set,
            "the first window reads the other's removal before toggling");
        assert_eq!(load(&directory).unwrap()[9], Some(QuickBookmark { path: second.to_path_buf(), place: body(0) }));
    }

    /// A window's stand-in: the open documents (tabs), which one is shown and its paragraphs.
    struct FakeWindow {
        open: Vec<(PathBuf, usize)>,
        shown: Option<usize>,
        on_disk: Vec<(PathBuf, usize)>,
        caret: Option<DocumentSourceLocation>,
        log: Vec<&'static str>,
    }

    impl QuickBookmarkHost for FakeWindow {
        fn active_path(&self) -> Option<PathBuf> {
            self.shown.map(|index| self.open[index].0.clone())
        }

        fn show_open_document(&mut self, path: &Path) -> bool {
            let found = self.open.iter().position(|(open, _)| same_path(open, path));
            if found.is_some() {
                self.shown = found;
                self.log.push("tab");
            }
            found.is_some()
        }

        fn open_document(&mut self, path: &Path) -> bool {
            let Some(file) = self.on_disk.iter().find(|(file, _)| same_path(file, path)).cloned() else { return false };
            self.open.push(file);
            self.shown = Some(self.open.len() - 1);
            self.log.push("open");
            true
        }

        fn move_to_paragraph(&mut self, place: DocumentSourceLocation) -> bool {
            let paragraphs = self.open[self.shown.unwrap()].1;
            let DocumentSourceLocation::Body(paragraph) = place else { return false };
            if paragraph.index >= paragraphs {
                return false;
            }
            self.caret = Some(place);
            true
        }
    }

    #[test]
    fn ctrl_q_goes_to_the_mark_opening_a_closed_document_first() {
        let here = PathBuf::from(r"C:\docs\here.hwp");
        let parked = PathBuf::from(r"C:\docs\parked.hwp");
        let closed = PathBuf::from(r"C:\docs\closed.hwpx");
        let mut slots = Slots::default();
        slots[0] = Some(QuickBookmark { path: here.clone(), place: body(2) });
        slots[1] = Some(QuickBookmark { path: parked.clone(), place: body(1) });
        slots[2] = Some(QuickBookmark { path: closed.clone(), place: body(4) });
        slots[3] = Some(QuickBookmark { path: PathBuf::from(r"C:\docs\gone.hwp"), place: body(0) });
        slots[4] = Some(QuickBookmark { path: here.clone(), place: body(40) });
        let mut window = FakeWindow {
            open: vec![(here.clone(), 5), (parked.clone(), 3)], shown: Some(0),
            on_disk: vec![(closed.clone(), 6)], caret: None, log: Vec::new(),
        };
        assert_eq!(go_to(&slots, 0, &mut window), Went::Moved);
        assert_eq!((window.shown, window.caret), (Some(0), Some(body(2))));
        assert!(window.log.is_empty(), "the shown document needs no tab change");
        assert_eq!(go_to(&slots, 1, &mut window), Went::Moved);
        assert_eq!((window.shown, window.caret, window.log.as_slice()), (Some(1), Some(body(1)), &["tab"][..]));
        // 이동: a document that is not open is opened, then the caret goes to the marked paragraph.
        assert_eq!(go_to(&slots, 2, &mut window), Went::Opened);
        assert_eq!((window.shown, window.caret), (Some(2), Some(body(4))));
        assert_eq!(window.log, ["tab", "open"]);
        assert_eq!(go_to(&slots, 2, &mut window), Went::Moved, "now open, it is not opened twice");
        assert_eq!(window.open.len(), 3);
        assert_eq!(go_to(&slots, 3, &mut window), Went::NotOpened);
        assert_eq!(go_to(&slots, 5, &mut window), Went::Empty);
        assert_eq!(go_to(&slots, 4, &mut window), Went::ParagraphGone);
    }

    #[test]
    fn marks_follow_paragraphs_inserted_and_removed_before_them() {
        // Enter before the mark pushes it down; joining paragraphs above pulls it up.
        assert_eq!(follow_paragraph(body(3), &[split(1, 2)]), Some(body(4)));
        assert_eq!(follow_paragraph(body(3), &[split(1, 2), join(0, 4)]), Some(body(3)));
        // Enter at the very start of the marked paragraph moves its text, and the mark, down.
        assert_eq!(follow_paragraph(body(3), &[split(3, 0)]), Some(body(4)));
        // Enter inside or after it, and changes after it, leave it.
        assert_eq!(follow_paragraph(body(3), &[split(3, 5), split(7, 0), join(5, 2)]), Some(body(3)));
        // 문단 합치기: joined onto a non-empty paragraph the mark goes; onto an empty one it stays.
        assert_eq!(follow_paragraph(body(3), &[join(2, 6)]), None);
        assert_eq!(follow_paragraph(body(3), &[join(2, 0)]), Some(body(2)));
        // Joining the marked paragraph with the one after it keeps the mark.
        assert_eq!(follow_paragraph(body(3), &[join(3, 6)]), Some(body(3)));
        // A deleted run of paragraphs that held it: kept only when the deletion began at a paragraph start.
        let deleted = |from: usize, byte: usize, to: usize| TextChange {
            start: at(from, byte), removed_end: at(to, 2), inserted_end: at(from, byte),
            removed_breaks_first: false, inserted_breaks_first: false,
        };
        assert_eq!(follow_paragraph(body(3), &[deleted(1, 0, 5)]), Some(body(1)));
        assert_eq!(follow_paragraph(body(3), &[deleted(1, 3, 5)]), None);
    }

    #[test]
    fn the_store_follows_edits_of_the_open_document_and_saves_them() {
        let scratch = tempfile::tempdir().unwrap();
        let directory = scratch.path().to_path_buf();
        let document = jueony_editor_native::open().create_document().unwrap().document;
        let other = jueony_editor_native::open().create_document().unwrap().document;
        let path = Path::new(r"C:\docs\a.hwp");
        let journal = [(1, split(0, 1)), (2, split(0, 1)), (3, join(3, 3)), (4, join(0, 0))];
        let since = |now: u64| move |before: DocumentVersion| -> Vec<TextChange> {
            journal.iter().filter(|(revision, _)| *revision > before.revision && *revision <= now).map(|(_, change)| *change).collect()
        };
        let mut marks = QuickBookmarks::new(directory.clone());
        assert!(!marks.follow(Some(path), version(document, 0), since(0)).unwrap(), "first sight maps nothing");
        marks.toggle(0, path, body(2), version(document, 0)).unwrap();
        marks.toggle(1, path, body(5), version(document, 0)).unwrap();
        marks.toggle(2, Path::new(r"C:\docs\b.hwp"), body(2), version(other, 0)).unwrap();
        // Two paragraphs inserted above: both marks of this document move down by two.
        assert!(marks.follow(Some(path), version(document, 2), since(2)).unwrap());
        assert_eq!(marks.marks_in(path), [(body(4), 0), (body(7), 1)]);
        assert_eq!(load(&directory).unwrap()[0].as_ref().unwrap().place, body(4), "saved as it moves");
        assert!(!marks.follow(Some(path), version(document, 2), since(2)).unwrap(), "the same revision again changes nothing");
        // The first mark's paragraph (4) is joined onto the 3-byte paragraph 3: that mark goes and the
        // second moves up to 6. Then an empty first paragraph is joined by the next one: it moves up to 5.
        assert!(marks.follow(Some(path), version(document, 4), since(4)).unwrap());
        assert_eq!(marks.marks_in(path), [(body(5), 1)]);
        assert_eq!(marks.marks_in(Path::new(r"C:\docs\b.hwp")), [(body(2), 2)], "another document's mark stays");
        // A document without a path, or one no mark names, is followed without touching the file.
        let before = fs::metadata(directory.join(FILE)).unwrap().modified().unwrap();
        assert!(!marks.follow(None, version(other, 3), since(3)).unwrap());
        assert!(!marks.follow(Some(Path::new(r"C:\docs\c.hwp")), version(other, 4), since(4)).unwrap());
        assert_eq!(fs::metadata(directory.join(FILE)).unwrap().modified().unwrap(), before);
    }

    #[test]
    fn marks_follow_a_real_preview_through_typed_paragraph_breaks() {
        let scratch = tempfile::tempdir().unwrap();
        let mut preview = crate::preview::Preview::new().unwrap();
        for unit in "가나다\r라마바\r사아자".encode_utf16() {
            preview.committed_unit(unit);
        }
        let path = Path::new(r"C:\docs\typed.hwp");
        let (seen, caret, _) = preview.caret_history_mark().unwrap();
        assert_eq!(caret.paragraph, body(2));
        let mut marks = QuickBookmarks::new(scratch.path().to_path_buf());
        marks.follow(Some(path), seen, |since| preview.text_changes_since(since)).unwrap();
        marks.toggle(3, path, caret.paragraph, seen).unwrap();
        // Two Enters at the start of the first paragraph: the marked paragraph is now the fifth.
        assert!(preview.move_caret_to_story(at(0, 0)).is_some());
        preview.committed_unit(13);
        preview.committed_unit(13);
        let now = preview.document_version();
        assert!(marks.follow(Some(path), now, |since| preview.text_changes_since(since)).unwrap());
        assert_eq!(marks.marks_in(path), [(body(4), 3)]);
        assert!(preview.move_caret_to_story(at(4, 0)).is_some());
        assert_eq!(preview.caret_history_mark().unwrap().1, at(4, 0));
        // Backspace at the start of the marked paragraph joins it onto "라마바": the mark goes.
        preview.committed_unit(8);
        let now = preview.document_version();
        assert!(marks.follow(Some(path), now, |since| preview.text_changes_since(since)).unwrap());
        assert!(marks.marks_in(path).is_empty());
    }
}
