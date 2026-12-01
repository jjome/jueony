//! NR-17 overlap storage lifecycle for G090, G096, G097 and G105.
//!
//! Every HWP case opens an in-repo overlap fixture from disk, edits it and checks one storage
//! contract on it:
//!
//! - a reader that denies delete sharing (a real Windows lock) refuses the save at the disk stage
//!   and leaves the file, the folder and the live document as they were;
//! - the bound original is never accepted as a new target;
//! - a verified save does not move the live layout and repeats byte for byte;
//! - a recovery draft restores the same layout and bytes, unbound;
//! - a fresh editor reopens the saved bytes with the same layout and saves them again unchanged;
//! - a same-byte replacement of the original is an external change;
//! - one Undo chain restores the input encoding and Redo the saved one;
//! - a new process reopens the saved file and the draft with the same layout and bytes.
//!
//! The pages, the leading paragraph and every paragraph after the two table hosts, with the caret
//! at their first and last byte, are compared as a whole instead of hard-coded coordinates.
#![cfg(windows)]

use jueony_editor_native::{
    BodyObjectAddress, BodyObjectStory, CellParagraph, DocumentError, DocumentFormat, DocumentPage,
    DocumentVersion, DraftRecovery, DraftSnapshot, FileError, Jueony, PageCaretRect, Paragraph,
    ReplaceText, SaveStage, TextPosition, TextRange, open,
};
use sha2::{Digest, Sha256};
use std::{
    env,
    ffi::OsString,
    fs,
    io::Write,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

const RESTART: &str = "JUEONY_NR17_OVERLAP_RESTART_DIRECTORY";
const LEADING: Paragraph = Paragraph { section: 0, index: 0 };
const TAIL: Paragraph = Paragraph { section: 0, index: 3 };
const SECOND_HOST: Paragraph = Paragraph { section: 0, index: 2 };
const OVERLAP_AUTO: &[u8] = include_bytes!("fixtures/nr17-page-overlap-auto.hwpx");

struct Case {
    name: &'static str,
    input: &'static [u8],
    /// Edits the opened document and returns the edited version and how many edits it made.
    edit: fn(&mut Jueony, DocumentVersion) -> (DocumentVersion, usize),
}

const G096: [Case; 3] = [
    Case {
        name: "g096-superscript",
        input: include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g096-superscript.hwp"),
        edit: replace_first_character,
    },
    Case {
        name: "g096-unicode",
        input: include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g096-unicode.hwp"),
        edit: replace_first_character,
    },
    Case {
        name: "g096-cell-address",
        input: include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g096-cell-address.hwp"),
        edit: replace_first_character,
    },
];

const G105: [Case; 2] = [
    Case {
        name: "g105-caption-positive",
        input: include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g105-g106-caption-positive.hwp"),
        edit: replace_first_character,
    },
    Case {
        name: "g105-caption-negative",
        input: include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g105-g106-caption-negative.hwp"),
        edit: replace_first_character,
    },
];

/// The G096 Unicode fixture with its following line cleared and split, so two blank paragraphs
/// follow the two object-only table hosts as in the G090 sample.
const G090: Case = Case {
    name: "g090-blank-tail",
    input: include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g096-unicode.hwp"),
    edit: blank_tail_after_tables,
};

/// Replaces the first character of the leading paragraph, as the wrapper fixture tests do.
fn replace_first_character(editor: &mut Jueony, version: DocumentVersion) -> (DocumentVersion, usize) {
    let first = editor.paragraph(version, LEADING).unwrap().chars().next().unwrap().len_utf8();
    let edited = editor.replace_text(ReplaceText {
        version,
        range: TextRange { paragraph: LEADING, bytes: 0..first },
        replacement: "가",
    }).unwrap();
    (edited, 1)
}

fn blank_tail_after_tables(editor: &mut Jueony, version: DocumentVersion) -> (DocumentVersion, usize) {
    let tail = editor.paragraph(version, TAIL).unwrap().len();
    assert!(tail > 0, "the fixture has a following line to clear");
    let cleared = editor.replace_text(ReplaceText {
        version,
        range: TextRange { paragraph: TAIL, bytes: 0..tail },
        replacement: "",
    }).unwrap();
    let split = editor.split_paragraph(cleared, TextPosition { paragraph: TAIL, byte: 0 }).unwrap();
    assert_eq!(split.caret.paragraph, Paragraph { section: 0, index: 4 });
    let (edited, _) = replace_first_character(editor, split.version);
    (edited, 3)
}

#[derive(Debug, PartialEq)]
struct Observed {
    pages: Vec<DocumentPage>,
    /// The leading paragraph and every paragraph after the two table hosts: index, text and the
    /// caret at its first and at its last byte.
    paragraphs: Vec<(usize, String, PageCaretRect, PageCaretRect)>,
}

impl Observed {
    fn tail(&self) -> Vec<&(usize, String, PageCaretRect, PageCaretRect)> {
        self.paragraphs.iter().filter(|paragraph| paragraph.0 >= TAIL.index).collect()
    }
}

fn observe(editor: &Jueony, version: DocumentVersion) -> Observed {
    let total = editor.page_layout(version, 0..1).unwrap().total_pages;
    let pages = editor.page_layout(version, 0..total).unwrap().pages;
    let mut paragraphs = Vec::new();
    for index in std::iter::once(LEADING.index).chain(TAIL.index..) {
        let paragraph = Paragraph { section: 0, index };
        let Ok(text) = editor.paragraph(version, paragraph) else { break };
        let text = text.to_owned();
        let caret = |byte| editor.caret_rect(version, TextPosition { paragraph, byte }).unwrap();
        let (first, last) = (caret(0), caret(text.len()));
        paragraphs.push((index, text, first, last));
    }
    Observed { pages, paragraphs }
}

/// Page index, text and table frames in sixteenths of a DIP, for the multi-page HWPX fixture.
fn structure(editor: &Jueony, version: DocumentVersion) -> Vec<(u32, String, Vec<[i64; 4]>)> {
    let total = editor.page_layout(version, 0..1).unwrap().total_pages;
    editor.page_layout(version, 0..total).unwrap().pages.into_iter().map(|page| {
        let text: String = page.text.iter().map(|run| run.text.as_str()).collect();
        let tables: Vec<[i64; 4]> = page.tables.iter()
            .map(|table| [table.x, table.y, table.width, table.height].map(|dip| (dip * 16.0).round() as i64))
            .collect();
        (page.index, text, tables)
    }).collect()
}

fn listing(directory: &Path) -> Vec<OsString> {
    let mut names: Vec<_> = fs::read_dir(directory).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    names.sort();
    names
}

fn same(actual: &[u8], expected: &[u8], what: &str) {
    assert!(actual == expected, "{what}: SHA-256 {:x} instead of {:x}", Sha256::digest(actual), Sha256::digest(expected));
}

fn lock_without_delete_sharing(path: &Path) -> fs::File {
    // Read and write sharing only: readback still opens the file, replacement cannot delete it.
    fs::OpenOptions::new().read(true).share_mode(3).open(path).unwrap()
}

fn assert_refused_on_disk(result: Result<jueony_editor_native::SaveReceipt, FileError>) {
    assert!(matches!(result, Err(FileError::PermissionDenied | FileError::WriteFailed)), "{result:?}");
    assert_eq!(result.unwrap_err().save_stage(), SaveStage::Disk);
}

/// Runs the storage contract of the module comment on one HWP case. The saved file and a
/// recovery draft are staged under `staged` for the new process.
fn lifecycle(case: &Case, files: &Path, staged: &Path) -> (Vec<u8>, Observed) {
    let files = files.join(case.name);
    fs::create_dir_all(&files).unwrap();
    let store_directory = staged.join("recovery");
    fs::create_dir_all(&store_directory).unwrap();
    let source = files.join("원본.hwp");
    let copy = files.join("재열기 사본.hwp");
    let archived = files.join("이전 원본.hwp");
    let history = files.join("되돌리기.hwp");
    fs::write(&source, case.input).unwrap();

    let mut editor = open();
    let opened = editor.open_file(source.clone()).unwrap();
    let original = editor.encode_document(opened, DocumentFormat::Hwp).unwrap();
    let before = observe(&editor, opened);
    let (edited, edits) = (case.edit)(&mut editor, opened);
    let live = observe(&editor, edited);
    assert_eq!(editor.history_availability(edited), (true, false));
    let unchanged = |editor: &Jueony, what: &str| {
        assert!(observe(editor, edited) == live, "{}: {what} moved the live layout", case.name);
        assert_eq!(editor.history_availability(edited), (true, false), "{}: {what}", case.name);
    };

    // A real lock: the replacement cannot take delete access, so nothing is published.
    let clean = listing(&files);
    let lock = lock_without_delete_sharing(&source);
    assert_refused_on_disk(editor.save_document(edited));
    same(&fs::read(&source).unwrap(), case.input, "locked original");
    assert_eq!(listing(&files), clean, "{}: a refused save left a file behind", case.name);
    unchanged(&editor, "the locked save");
    drop(lock);

    // The bound original is not a new target.
    assert_eq!(editor.save_new_file(edited, source.clone()), Err(FileError::TargetExists));
    same(&fs::read(&source).unwrap(), case.input, "existing target");
    unchanged(&editor, "the refused save as");

    // A verified save keeps the live layout and repeats byte for byte.
    assert_eq!(editor.save_document(edited).unwrap().path, source);
    let saved = fs::read(&source).unwrap();
    assert!(saved != case.input, "{}: the edit reached the file", case.name);
    unchanged(&editor, "the verified save");
    editor.save_document(edited).unwrap();
    same(&fs::read(&source).unwrap(), &saved, "repeated save");

    // A recovery draft restores the same layout and bytes without a binding.
    {
        let store = DraftRecovery::open(&store_directory).unwrap();
        store.publish(None, &DraftSnapshot::capture(&editor, edited, DocumentFormat::Hwp).unwrap()).unwrap();
    }
    {
        let store = DraftRecovery::open(&store_directory).unwrap();
        let drafts = store.drafts().unwrap();
        assert_eq!(drafts.len(), 1);
        let mut recovered = open();
        let restored = store.read(&drafts[0]).unwrap().unwrap().restore(&mut recovered).unwrap();
        same(&recovered.encode_document(restored, DocumentFormat::Hwp).unwrap(), &saved, "recovered draft");
        assert!(observe(&recovered, restored) == live, "{}: the draft restored another layout", case.name);
        assert_eq!(recovered.save_document(restored), Err(FileError::NoFileBinding));
    }

    // A fresh editor reopens the saved bytes and saves them again unchanged.
    {
        let mut reopened_editor = open();
        let reopened = reopened_editor.open_file(source.clone()).unwrap();
        assert!(observe(&reopened_editor, reopened) == live, "{}: the reopened layout differs", case.name);
        same(&reopened_editor.encode_document(reopened, DocumentFormat::Hwp).unwrap(), &saved, "reopened encoding");
        assert_eq!(reopened_editor.save_new_file(reopened, copy.clone()).unwrap().path, copy);
        same(&fs::read(&copy).unwrap(), &saved, "save of the reopened output");
    }

    // A replacement with the same bytes is not the bound file.
    fs::rename(&source, &archived).unwrap();
    fs::copy(&archived, &source).unwrap();
    let replaced = editor.save_document(edited);
    assert_eq!(replaced, Err(FileError::ExternalChange));
    assert_eq!(replaced.unwrap_err().save_stage(), SaveStage::Disk);
    same(&fs::read(&source).unwrap(), &saved, "replacement");
    same(&fs::read(&archived).unwrap(), &saved, "moved original");
    unchanged(&editor, "the conflicting save");

    // One Undo chain restores the input encoding and Redo the saved one.
    let mut version = edited;
    for _ in 0..edits {
        version = editor.undo(version).unwrap();
    }
    assert_eq!(editor.history_availability(version), (false, true));
    assert!(observe(&editor, version) == before, "{}: Undo did not restore the layout", case.name);
    assert_eq!(editor.save_new_file(version, history.clone()).unwrap().path, history);
    same(&fs::read(&history).unwrap(), &original, "saved Undo");
    for _ in 0..edits {
        version = editor.redo(version).unwrap();
    }
    assert!(observe(&editor, version) == live, "{}: Redo did not restore the layout", case.name);
    assert_eq!(editor.save_document(version).unwrap().path, history);
    same(&fs::read(&history).unwrap(), &saved, "saved Redo");

    fs::write(staged.join("saved.hwp"), &saved).unwrap();
    fs::write(staged.join("live.txt"), format!("{live:?}")).unwrap();
    println!("{}: saved SHA-256 {:x}, Undo SHA-256 {:x}", case.name, Sha256::digest(&saved), Sha256::digest(&original));
    (saved, live)
}

/// In the new process: reopens every staged file and draft and leaves a witness with its ID.
fn restarted() -> bool {
    let Some(directory) = env::var_os(RESTART) else { return false };
    let directory = PathBuf::from(directory);
    let mut verified = 0;
    for entry in fs::read_dir(&directory).unwrap() {
        let staged = entry.unwrap().path();
        if !staged.is_dir() {
            continue;
        }
        let saved = fs::read(staged.join("saved.hwp")).unwrap();
        let live = fs::read_to_string(staged.join("live.txt")).unwrap();
        let mut editor = open();
        let reopened = editor.open_file(staged.join("saved.hwp")).unwrap();
        assert_eq!(format!("{:?}", observe(&editor, reopened)), live, "{} after restart", staged.display());
        same(&editor.encode_document(reopened, DocumentFormat::Hwp).unwrap(), &saved, "reopened after restart");
        let store = DraftRecovery::open(&staged.join("recovery")).unwrap();
        let drafts = store.drafts().unwrap();
        assert_eq!(drafts.len(), 1);
        let restored = store.read(&drafts[0]).unwrap().unwrap().restore(&mut editor).unwrap();
        same(&editor.encode_document(restored, DocumentFormat::Hwp).unwrap(), &saved, "draft after restart");
        assert_eq!(format!("{:?}", observe(&editor, restored)), live, "{} draft after restart", staged.display());
        assert_eq!(editor.save_document(restored), Err(FileError::NoFileBinding));
        verified += 1;
    }
    assert!(verified > 0, "nothing was staged for the restart");
    fs::OpenOptions::new().write(true).create_new(true).open(directory.join("restart.ok")).unwrap()
        .write_all(&std::process::id().to_le_bytes()).unwrap();
    true
}

/// Runs `test` again in a new process that verifies what was staged under `directory`.
fn verify_in_new_process(test: &str, directory: &Path) {
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env(RESTART, directory)
        .spawn()
        .unwrap();
    let pid = child.id();
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "{test}: the restarted process failed: {status}");
            assert_eq!(fs::read(directory.join("restart.ok")).unwrap(), pid.to_le_bytes());
            return;
        }
        if Instant::now() >= deadline {
            child.kill().expect("could not stop the test-owned child");
            panic!("{test}: the restarted process timed out");
        }
        thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn g096_single_line_overlap_survives_lock_conflict_recovery_and_restart() {
    if restarted() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let restart = scratch.path().join("restart");
    for (case, text) in G096.iter().zip(["뒤 본문 간격 보존", "Latin 한글 😀 café", "뒤 본문 간격 보존"]) {
        let (saved, live) = lifecycle(case, &scratch.path().join("files"), &restart.join(case.name));
        assert_eq!(live.pages.len(), 1);
        assert_eq!(live.pages[0].tables.len(), 2);
        let tail = live.tail();
        let (_, tail_text, first, last) = tail[0];
        assert_eq!(tail_text, text, "{}", case.name);
        // One line: the caret at both ends stays on the same page and line.
        assert_eq!(first.page_index, last.page_index);
        assert!((last.y - first.y).abs() < first.height, "{}: {first:?} {last:?}", case.name);
        assert!(last.x > first.x);
        assert!(first.y > live.paragraphs[0].2.y, "{}: the line follows the leading paragraph", case.name);

        if case.name == "g096-cell-address" {
            // The first cell's paragraph 3 of the second table is a different owner than body paragraph 3.
            let mut editor = open();
            let version = editor.open_document(&saved).unwrap();
            let tables = editor.tables(version, SECOND_HOST).unwrap();
            assert_eq!(tables.len(), 1);
            let cell = CellParagraph { table: tables[0], row: 0, column: 0, paragraph: 3 };
            assert_eq!(editor.cell_paragraph(version, cell), Ok("cell para3 is not root para3"));
            assert_eq!(editor.paragraph(version, TAIL), Ok(text));
        }
    }
    verify_in_new_process("g096_single_line_overlap_survives_lock_conflict_recovery_and_restart", &restart);
}

#[test]
fn g105_caption_overlap_tail_survives_lock_conflict_recovery_and_restart() {
    if restarted() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let restart = scratch.path().join("restart");
    let owner = BodyObjectAddress { anchor: SECOND_HOST, control: 0 };
    let mut second_frames = Vec::new();
    for case in &G105 {
        let (saved, live) = lifecycle(case, &scratch.path().join("files"), &restart.join(case.name));
        assert_eq!(live.paragraphs[0].1, "가 본문");
        assert_eq!(live.pages.len(), 1);
        assert_eq!(live.pages[0].tables.len(), 2);
        second_frames.push(live.pages[0].tables[1].y);
        let tail = live.tail();
        let (_, _, first, last) = tail[0];
        assert!(last.y > first.y, "{}: the following body keeps several lines", case.name);

        // The caption stays owned by the second table in the saved bytes.
        let mut editor = open();
        let version = editor.open_document(&saved).unwrap();
        assert_eq!(editor.body_object_text(version, owner, BodyObjectStory::Caption, 0), Ok("표  "));
        assert!(observe(&editor, version) == live, "{}: the saved bytes open with another layout", case.name);
    }
    assert!(second_frames[0] > second_frames[1], "the signed offsets keep the second frames apart: {second_frames:?}");
    verify_in_new_process("g105_caption_overlap_tail_survives_lock_conflict_recovery_and_restart", &restart);
}

#[test]
fn g090_blank_tail_after_object_only_tables_keeps_live_snapshot_and_repeated_saves() {
    if restarted() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let restart = scratch.path().join("restart");
    let input_tail = {
        // Each host before the tail carries one whole table.
        let mut editor = open();
        let version = editor.open_document(G090.input).unwrap();
        for index in [1, 2] {
            assert_eq!(editor.tables(version, Paragraph { section: 0, index }).unwrap().len(), 1);
        }
        observe(&editor, version).tail().len()
    };
    let (_, live) = lifecycle(&G090, &scratch.path().join("files"), &restart.join(G090.name));
    assert_eq!(live.pages.len(), 1);
    assert_eq!(live.pages[0].tables.len(), 2);
    let tail = live.tail();
    // The cleared line and the paragraph split from it directly follow the second table host.
    assert_eq!(tail.len(), input_tail + 1, "{tail:?}");
    let blank = &tail[..2];
    for (index, text, first, last) in blank {
        assert_eq!(text, "", "paragraph {index}");
        assert_eq!(first, last, "a blank paragraph has one caret origin");
    }
    assert_eq!((blank[0].0, blank[1].0), (TAIL.index, TAIL.index + 1));
    assert_eq!(blank[0].2.page_index, blank[1].2.page_index);
    assert_eq!(blank[0].2.x, blank[1].2.x);
    assert!(blank[1].2.y > blank[0].2.y);
    verify_in_new_process("g090_blank_tail_after_object_only_tables_keeps_live_snapshot_and_repeated_saves", &restart);
}

#[test]
fn g097_overlap_hwp_refusals_keep_files_draft_and_live_history() {
    if restarted() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let restart = scratch.path().join("restart");
    let staged = restart.join("g097-caption-positive");
    let files = scratch.path().join("files");
    fs::create_dir_all(staged.join("recovery")).unwrap();
    fs::create_dir_all(&files).unwrap();
    let input = G105[0].input;
    let source = files.join("원본.hwp");
    let occupied = files.join("기존.hwp");
    let archived = files.join("이전 원본.hwp");
    let copy = files.join("새 사본.hwp");
    fs::write(&source, input).unwrap();
    fs::write(&occupied, input).unwrap();

    let mut editor = open();
    let opened = editor.open_file(source.clone()).unwrap();
    let original = editor.encode_document(opened, DocumentFormat::Hwp).unwrap();
    same(&original, input, "opened encoding");
    let before = observe(&editor, opened);
    assert_eq!(before.pages.len(), 1);
    assert_eq!(before.pages[0].tables.len(), 2);
    let (edited, _) = replace_first_character(&mut editor, opened);
    let live = observe(&editor, edited);
    assert_eq!(live.pages[0].tables, before.pages[0].tables, "the edit keeps both overlap frames");
    let draft = DraftRecovery::open(&staged.join("recovery")).unwrap()
        .publish(None, &DraftSnapshot::capture(&editor, edited, DocumentFormat::Hwp).unwrap()).unwrap();
    let unchanged = |editor: &Jueony, what: &str| {
        assert!(observe(editor, edited) == live, "{what} moved the live layout");
        assert_eq!(editor.history_availability(edited), (true, false), "{what}");
    };

    // A real lock refuses the regular save without a leftover file.
    let clean = listing(&files);
    let lock = lock_without_delete_sharing(&source);
    assert_refused_on_disk(editor.save_document(edited));
    same(&fs::read(&source).unwrap(), input, "locked original");
    assert_eq!(listing(&files), clean);
    unchanged(&editor, "the locked save");
    drop(lock);

    // Existing targets and a missing folder are refused before writing.
    assert_eq!(editor.save_new_file(edited, source.clone()), Err(FileError::TargetExists));
    assert_eq!(editor.save_new_file(edited, occupied.clone()), Err(FileError::TargetExists));
    let absent = files.join("없는 폴더").join("실패.hwp");
    assert_eq!(editor.save_new_file(edited, absent.clone()), Err(FileError::NotFound));
    assert!(!absent.exists());
    same(&fs::read(&source).unwrap(), input, "original after refused targets");
    same(&fs::read(&occupied).unwrap(), input, "occupied target");
    assert_eq!(listing(&files), clean);
    unchanged(&editor, "the refused targets");

    // A same-byte replacement is an external change and is not a new target either.
    fs::rename(&source, &archived).unwrap();
    fs::copy(&archived, &source).unwrap();
    let conflicting = listing(&files);
    assert_eq!(editor.save_document(edited), Err(FileError::ExternalChange));
    assert_eq!(editor.save_new_file(edited, source.clone()), Err(FileError::TargetExists));
    assert_eq!(listing(&files), conflicting);
    same(&fs::read(&archived).unwrap(), input, "moved original");
    same(&fs::read(&source).unwrap(), input, "replacement");
    unchanged(&editor, "the conflicting save");

    // The draft written before the failures is still the only one and restores the live layout.
    {
        let store = DraftRecovery::open(&staged.join("recovery")).unwrap();
        assert_eq!(store.drafts().unwrap(), vec![draft.clone()]);
        let mut recovered = open();
        let restored = store.read(&draft).unwrap().unwrap().restore(&mut recovered).unwrap();
        assert!(observe(&recovered, restored) == live, "the draft restored another layout");
    }

    // Undo and Redo still act on the one edit, and a new copy keeps the live layout.
    let undone = editor.undo(edited).unwrap();
    assert!(observe(&editor, undone) == before);
    let redone = editor.redo(undone).unwrap();
    assert!(observe(&editor, redone) == live);
    assert_eq!(editor.save_new_file(redone, copy.clone()).unwrap().path, copy);
    let saved = fs::read(&copy).unwrap();
    {
        let mut readback = open();
        let reopened = readback.open_file(copy.clone()).unwrap();
        assert!(observe(&readback, reopened) == live, "the copy reopened with another layout");
        same(&readback.encode_document(reopened, DocumentFormat::Hwp).unwrap(), &saved, "reopened copy");
    }
    let undone = editor.undo(redone).unwrap();
    assert_eq!(editor.save_document(undone).unwrap().path, copy);
    same(&fs::read(&copy).unwrap(), input, "saved Undo");
    let redone = editor.redo(undone).unwrap();
    editor.save_document(redone).unwrap();
    same(&fs::read(&copy).unwrap(), &saved, "saved Redo");
    for (path, what) in [(&archived, "moved original"), (&source, "replacement"), (&occupied, "occupied target")] {
        same(&fs::read(path).unwrap(), input, what);
    }
    assert_eq!(listing(&files).len(), conflicting.len() + 1);
    drop(editor);

    fs::write(staged.join("saved.hwp"), &saved).unwrap();
    fs::write(staged.join("live.txt"), format!("{live:?}")).unwrap();
    println!("G097: copy SHA-256 {:x}, Undo restored {:x}", Sha256::digest(&saved), Sha256::digest(input));
    verify_in_new_process("g097_overlap_hwp_refusals_keep_files_draft_and_live_history", &restart);
}

#[test]
fn g097_hwpx_overlap_conversion_loss_refuses_before_writing_and_keeps_the_draft() {
    let scratch = tempfile::tempdir().unwrap();
    let files = scratch.path().join("files");
    let drafts = scratch.path().join("recovery");
    fs::create_dir_all(&files).unwrap();
    fs::create_dir_all(&drafts).unwrap();
    let source = files.join("겹침.hwpx");
    let target = files.join("겹침.hwp");
    fs::write(&source, OVERLAP_AUTO).unwrap();

    let mut editor = open();
    let opened = editor.open_file(source.clone()).unwrap();
    let expected = structure(&editor, opened);
    assert_eq!(expected.len(), 2, "the overlap crosses the first page");
    let store = DraftRecovery::open(&drafts).unwrap();
    let draft = store.publish(None, &DraftSnapshot::capture(&editor, opened, DocumentFormat::Hwpx).unwrap()).unwrap();

    // The HWP conversion would lose metadata, so it is refused at the encode stage before a write.
    let refused = editor.save_new_file(opened, target.clone());
    assert_eq!(refused, Err(FileError::Document(DocumentError::ContentLoss)));
    assert_eq!(refused.unwrap_err().save_stage(), SaveStage::Encode);
    assert!(!target.exists());
    assert!(matches!(DraftSnapshot::capture(&editor, opened, DocumentFormat::Hwp), Err(DocumentError::ContentLoss)));
    assert_eq!(store.drafts().unwrap(), vec![draft.clone()]);
    let existing = b"existing target bytes";
    fs::write(&target, existing).unwrap();
    assert_eq!(editor.save_new_file(opened, target.clone()), Err(FileError::TargetExists));
    same(&fs::read(&target).unwrap(), existing, "existing target");

    // A real lock refuses the bound HWPX save and keeps the source.
    let lock = lock_without_delete_sharing(&source);
    assert_refused_on_disk(editor.save_document(opened));
    same(&fs::read(&source).unwrap(), OVERLAP_AUTO, "locked HWPX source");
    drop(lock);
    assert_eq!(structure(&editor, opened), expected);

    // The bound HWPX save repeats byte for byte and reopens with the same pages and frames.
    assert_eq!(editor.save_document(opened).unwrap().format, DocumentFormat::Hwpx);
    let saved = fs::read(&source).unwrap();
    editor.save_document(opened).unwrap();
    same(&fs::read(&source).unwrap(), &saved, "repeated HWPX save");
    assert_eq!(structure(&editor, opened), expected);
    let mut readback = open();
    let reopened = readback.open_file(source.clone()).unwrap();
    assert_eq!(structure(&readback, reopened), expected);
    assert!(matches!(DraftSnapshot::capture(&readback, reopened, DocumentFormat::Hwp), Err(DocumentError::ContentLoss)));

    // The draft restores the same pages from a reopened store.
    drop(store);
    let restored = DraftRecovery::open(&drafts).unwrap().read(&draft).unwrap().unwrap()
        .restore(&mut readback).unwrap();
    assert_eq!(structure(&readback, restored), expected);
    same(&fs::read(&target).unwrap(), existing, "existing target at the end");
    println!("G097 HWPX: saved SHA-256 {:x}", Sha256::digest(&saved));
}
