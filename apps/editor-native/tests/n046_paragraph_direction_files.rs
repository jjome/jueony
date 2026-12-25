//! N046 (NR-17): HWPX paragraph `textDir` through the editor's file, recovery and restart paths.
//!
//! The wrapper's `paragraph_direction_tests` check the HWP5 `attr2` bits in memory. These tests
//! take the same directions through the product: verified disk saves in both formats, a fresh
//! editor and a new process reopening them, the refusal of unknown values in HWP before any byte
//! is written, AUTO and a missing value saved to HWP as LTR the way Hangul 2024 saves them, a recovery draft that outlives its editor, and a locked source.
//!
//! An input is a document the editor authored and encoded as HWPX, with `textDir` added to every
//! paragraph shape, as `native_r10_context_boundary` builds its RTL input. A direction is read
//! back from the HWPX the editor encodes: an HWP file is observed by encoding it as HWPX, which the
//! wrapper test shows carries the HWP direction bits back as LTR or RTL.
#![cfg(windows)]

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, DraftRecovery, DraftSnapshot, FileError, Jueony,
    Paragraph, ReplaceText, SaveStage, TextRange, open,
};
use sha2::{Digest, Sha256};
use std::{env, fs, io::Write, path::Path, process::Command, thread, time::{Duration, Instant}};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const TEXT: &str = "Latin abc | \u{05e9}\u{05dc}\u{05d5}\u{05dd} | 123";
const EDITED: &str = "Roman abc | \u{05e9}\u{05dc}\u{05d5}\u{05dd} | 123";

/// The HWPX bytes of a one-paragraph document whose paragraph shapes carry `direction`.
fn directed_hwpx(direction: Option<&str>) -> Vec<u8> {
    use std::io::{Cursor, Read};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let authored = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
    }).unwrap();
    let bytes = editor.encode_document(authored, DocumentFormat::Hwpx).unwrap();
    let Some(direction) = direction else { return bytes };
    let mut source = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if entry.name() == "Contents/header.xml" {
            let text = String::from_utf8(data).unwrap();
            assert!(text.contains("<hh:paraPr "));
            assert!(!text.contains("textDir="));
            data = text.replace("<hh:paraPr ", &format!("<hh:paraPr textDir=\"{direction}\" ")).into_bytes();
        }
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// The `textDir` of the shape the first body paragraph of an HWPX package refers to.
fn hwpx_direction(bytes: &[u8]) -> Option<String> {
    use std::io::{Cursor, Read};
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut read = |name: &str| {
        let mut xml = String::new();
        zip.by_name(name).unwrap().read_to_string(&mut xml).unwrap();
        xml
    };
    let section = read("Contents/section0.xml");
    let header = read("Contents/header.xml");
    let section = roxmltree::Document::parse(&section).unwrap();
    let header = roxmltree::Document::parse(&header).unwrap();
    let paragraph = section.descendants().find(|node| node.has_tag_name("p")).unwrap();
    let id = paragraph.attribute("paraPrIDRef").unwrap();
    let shape = header.descendants()
        .find(|node| node.has_tag_name("paraPr") && node.attribute("id") == Some(id)).unwrap();
    shape.attribute("textDir").map(str::to_owned)
}

/// The direction of an open version, observed through the HWPX the editor encodes for it.
fn direction_of(editor: &Jueony, version: DocumentVersion) -> Option<String> {
    hwpx_direction(&editor.encode_document(version, DocumentFormat::Hwpx).unwrap())
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn n046_explicit_directions_survive_verified_saves_and_a_fresh_editor_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    for direction in [None, Some("AUTO"), Some("LTR"), Some("RTL")] {
        let name = direction.unwrap_or("omitted");
        let input = directed_hwpx(direction);
        assert_eq!(hwpx_direction(&input).as_deref(), direction);
        let source = scratch.path().join(format!("{name}.hwpx"));
        fs::write(&source, &input).unwrap();
        let mut editor = open();
        let opened = editor.open_file(source.clone()).unwrap();
        assert_eq!(editor.paragraph(opened, BODY), Ok(TEXT));
        assert_eq!(direction_of(&editor, opened).as_deref(), direction);
        let layout = editor.page_layout(opened, 0..1).unwrap();
        assert_eq!(layout.total_pages, 1);

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let copy = scratch.path().join(format!("{name}-copy.{extension}"));
            // Hangul 2024 writes the LTR bits to HWP for AUTO and for a missing textDir.
            let direction = match (format, direction) {
                (DocumentFormat::Hwp, None | Some("AUTO")) => Some("LTR"),
                _ => direction,
            };
            let encoded = editor.encode_document(opened, format).unwrap();
            // The same revision encodes to the same bytes, and the save publishes exactly them.
            assert_eq!(editor.encode_document(opened, format).unwrap(), encoded);
            let receipt = editor.save_new_file(opened, copy.clone()).unwrap();
            assert_eq!((receipt.format, receipt.path.clone()), (format, copy.clone()));
            assert_eq!(digest(&fs::read(&copy).unwrap()), digest(&encoded));

            let mut fresh = open();
            let reopened = fresh.open_file(copy.clone()).unwrap();
            assert_eq!(fresh.paragraph(reopened, BODY), Ok(TEXT));
            assert_eq!(direction_of(&fresh, reopened).as_deref(), direction, "{name}.{extension}");
            assert_eq!(fresh.page_layout(reopened, 0..1).unwrap().pages, layout.pages, "{name}.{extension}");
            // A second generation keeps the direction too.
            let again = fresh.encode_document(reopened, format).unwrap();
            let mut third = open();
            let second = third.open_document(&again).unwrap();
            assert_eq!(direction_of(&third, second).as_deref(), direction, "{name}.{extension} again");
            assert_eq!(fs::read(&copy).unwrap(), encoded);
        }
        assert_eq!(fs::read(&source).unwrap(), input);
        println!("{name}: HWP and HWPX copies reopened with the same direction and first page");
    }
}

#[test]
fn n046_unknown_directions_refuse_hwp_before_writing_and_keep_hwpx() {
    let scratch = tempfile::tempdir().unwrap();
    for direction in ["FutureDirection"] {
        let input = directed_hwpx(Some(direction));
        let source = scratch.path().join(format!("{direction}.hwpx"));
        let existing = scratch.path().join(format!("{direction}-existing.hwp"));
        let fresh = scratch.path().join(format!("{direction}-fresh.hwp"));
        fs::write(&source, &input).unwrap();
        fs::write(&existing, b"existing target").unwrap();
        let mut editor = open();
        let opened = editor.open_file(source.clone()).unwrap();
        assert_eq!(direction_of(&editor, opened).as_deref(), Some(direction));
        let layout = editor.page_layout(opened, 0..1).unwrap();

        // An existing target is refused before encoding; a new HWP target is refused at encoding.
        assert_eq!(editor.save_new_file(opened, existing.clone()), Err(FileError::TargetExists));
        assert_eq!(fs::read(&existing).unwrap(), b"existing target");
        let refused = editor.save_new_file(opened, fresh.clone()).unwrap_err();
        assert_eq!(refused, FileError::Document(DocumentError::ContentLoss));
        assert_eq!(refused.save_stage(), SaveStage::Encode);
        assert!(!fresh.exists());
        assert_eq!(editor.encode_document(opened, DocumentFormat::Hwp), Err(DocumentError::ContentLoss));
        assert!(matches!(DraftSnapshot::capture(&editor, opened, DocumentFormat::Hwp), Err(DocumentError::ContentLoss)));

        // The open document and its source are as they were, and HWPX keeps the exact spelling.
        assert_eq!(editor.page_layout(opened, 0..1).unwrap().pages, layout.pages);
        assert_eq!(fs::read(&source).unwrap(), input);
        let copy = scratch.path().join(format!("{direction}-copy.hwpx"));
        editor.save_new_file(opened, copy.clone()).unwrap();
        let mut reopened = open();
        let version = reopened.open_file(copy).unwrap();
        assert_eq!(direction_of(&reopened, version).as_deref(), Some(direction));
        assert_eq!(reopened.page_layout(version, 0..1).unwrap().pages, layout.pages);
        assert_eq!(reopened.encode_document(version, DocumentFormat::Hwp), Err(DocumentError::ContentLoss));
        println!("{direction}: HWP refused at the encode stage, HWPX copy kept the value");
    }
}

#[test]
fn n046_directed_draft_outlives_a_locked_source_and_its_editor() {
    use std::os::windows::fs::OpenOptionsExt;
    let scratch = tempfile::tempdir().unwrap();
    let recovery = scratch.path().join("recovery");
    fs::create_dir(&recovery).unwrap();
    for (direction, format, extension) in [
        ("RTL", DocumentFormat::Hwp, "hwp"), ("LTR", DocumentFormat::Hwpx, "hwpx"),
        ("RTL", DocumentFormat::Hwpx, "hwpx"), ("LTR", DocumentFormat::Hwp, "hwp"),
    ] {
        let source = scratch.path().join(format!("{direction}-source.{extension}"));
        let mut author = open();
        let authored = author.open_document(&directed_hwpx(Some(direction))).unwrap();
        author.save_new_file(authored, source.clone()).unwrap();
        let input = fs::read(&source).unwrap();

        let mut editor = open();
        let opened = editor.open_file(source.clone()).unwrap();
        let original = editor.encode_document(opened, format).unwrap();
        let edited = editor.replace_text(ReplaceText {
            version: opened, range: TextRange { paragraph: BODY, bytes: 0.."Latin".len() }, replacement: "Roman",
        }).unwrap();
        let store = DraftRecovery::open(&recovery).unwrap();
        let id = store.publish(None, &DraftSnapshot::capture(&editor, edited, format).unwrap()).unwrap();

        // A reader that denies deletion blocks the atomic replacement; the file and draft stay.
        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&source).unwrap();
        let locked = editor.save_document(edited).unwrap_err();
        assert!(matches!(locked, FileError::PermissionDenied | FileError::WriteFailed), "{locked:?}");
        assert!(locked.save_stage().current_file_unchanged());
        assert_eq!(fs::read(&source).unwrap(), input);
        drop(lock);

        // A new store and a new editor restore the draft with its direction, unbound.
        let restarted = DraftRecovery::open(&recovery).unwrap();
        assert!(restarted.drafts().unwrap().contains(&id));
        let mut recovered = open();
        let restored = restarted.read(&id).unwrap().unwrap().restore(&mut recovered).unwrap();
        assert_eq!(recovered.paragraph(restored, BODY), Ok(EDITED));
        assert_eq!(direction_of(&recovered, restored).as_deref(), Some(direction));
        assert_eq!(recovered.save_document(restored), Err(FileError::NoFileBinding));
        assert_eq!(fs::read(&source).unwrap(), input);

        // Once released, the original editor saves; one Undo saves the opened revision again.
        editor.save_document(edited).unwrap();
        let mut reopened = open();
        let saved = reopened.open_file(source.clone()).unwrap();
        assert_eq!(reopened.paragraph(saved, BODY), Ok(EDITED));
        assert_eq!(direction_of(&reopened, saved).as_deref(), Some(direction));
        let undone = editor.undo(edited).unwrap();
        editor.save_document(undone).unwrap();
        assert_eq!(fs::read(&source).unwrap(), original);
        assert!(restarted.discard(&id).unwrap());
        println!("{direction} {extension}: lock refused, draft restored after restart, Undo saved the opened bytes");
    }
}

const RESTART_CASE: &str = "n046_directions_reopen_in_a_new_process";
const RESTART_PHASE: &str = "JUEONY_N046_RESTART_PHASE";
const RESTART_DIRECTORY: &str = "JUEONY_N046_RESTART_DIRECTORY";
const RESTART_PREFIX: &str = "jueony-n046-restart-";
const RESTART_FILES: [(Option<&str>, &str); 6] = [
    (None, "omitted.hwp"), (None, "omitted.hwpx"), (Some("LTR"), "ltr.hwp"),
    (Some("LTR"), "ltr.hwpx"), (Some("RTL"), "rtl.hwp"), (Some("RTL"), "rtl.hwpx"),
];

#[test]
fn n046_directions_reopen_in_a_new_process() {
    if let Ok(phase) = env::var(RESTART_PHASE) {
        let directory = env::var_os(RESTART_DIRECTORY).unwrap();
        let directory = Path::new(&directory);
        assert!(directory.file_name().unwrap().to_str().unwrap().starts_with(RESTART_PREFIX));
        match phase.as_str() {
            "write" => for (direction, name) in RESTART_FILES {
                let mut editor = open();
                let version = editor.open_document(&directed_hwpx(direction)).unwrap();
                editor.save_new_file(version, directory.join(name)).unwrap();
            },
            "read" => for (direction, name) in RESTART_FILES {
                let path = directory.join(name);
                let bytes = fs::read(&path).unwrap();
                let mut editor = open();
                let version = editor.open_file(path.clone()).unwrap();
                assert_eq!(version.revision, 0);
                assert_eq!(editor.paragraph(version, BODY), Ok(TEXT));
                // A missing textDir is saved to HWP with the LTR bits, as Hangul 2024 saves it.
                let direction = if name == "omitted.hwp" { Some("LTR") } else { direction };
                assert_eq!(direction_of(&editor, version).as_deref(), direction, "{name}");
                assert_eq!(editor.save_new_file(version, path.clone()), Err(FileError::TargetExists));
                assert_eq!(fs::read(path).unwrap(), bytes);
            },
            _ => panic!("unexpected N046 restart phase {phase}"),
        }
        fs::OpenOptions::new().write(true).create_new(true).open(directory.join(format!("{phase}.ok")))
            .unwrap().write_all(&std::process::id().to_le_bytes()).unwrap();
        return;
    }
    let scratch = tempfile::Builder::new().prefix(RESTART_PREFIX).tempdir().unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    for phase in ["write", "read"] {
        let mut child = Command::new(env::current_exe().unwrap())
            .args(["--exact", RESTART_CASE])
            .env(RESTART_PHASE, phase)
            .env(RESTART_DIRECTORY, scratch.path())
            .spawn()
            .unwrap();
        let pid = child.id();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "N046 {phase} child failed: {status}");
                assert_eq!(fs::read(scratch.path().join(format!("{phase}.ok"))).unwrap(), pid.to_le_bytes());
                break;
            }
            if Instant::now() >= deadline {
                child.kill().expect("could not stop the test-owned child");
                panic!("N046 {phase} child timed out");
            }
            thread::sleep(Duration::from_millis(25));
        }
    }
}
