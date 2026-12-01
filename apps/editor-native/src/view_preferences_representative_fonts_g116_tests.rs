//! G116 acceptance: lifetime of the representative font choice across a new
//! process, separation from document view stores, and damaged-state recovery.

use super::*;
use std::fs;
use std::process::Command;

const CHILD: &str = "JUEONY_G116_SECOND_PROCESS";
const KINDS: [bool; 7] = [true, false, true, false, false, false, true];

fn fonts(prefix: &str) -> RepresentativeFonts {
    RepresentativeFonts(std::array::from_fn(|slot| format!("{prefix} {slot}")))
}

/// G116: the saved seven-language choice and its verified font kinds reopen
/// unchanged in a new process, which only reads it; a document's own view
/// store in a workspace neither reads nor writes the profile choice.
#[test]
fn g116_representative_fonts_reopen_in_a_new_process_and_stay_out_of_document_stores() {
    if let Some(profile) = std::env::var_os(CHILD) {
        let store = ViewPreferencesStore::open(Path::new(&profile)).unwrap();
        let saved = store.load_representative_fonts().unwrap().unwrap();
        assert_eq!(saved.value(), &fonts("대표"));
        assert_eq!(saved.confirmed_ttf(), Some(&KINDS));
        return;
    }

    let scratch = tempfile::tempdir().unwrap();
    let store = ViewPreferencesStore::open(scratch.path()).unwrap();
    assert_eq!(store.load_representative_fonts().unwrap(), None);
    store.save_verified_representative_fonts(None, fonts("대표"), KINDS).unwrap();
    let file = scratch.path().join(FILE);
    let bytes = fs::read(&file).unwrap();

    let mut workspaces = crate::workspaces::WorkspaceStore::open(scratch.path()).unwrap();
    workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "대표 글꼴 업무" }).unwrap();
    let workspace = workspaces.state().active_workspace().unwrap();
    let source = scratch.path().join("document.hwpx");
    fs::write(&source, b"synthetic representative fonts").unwrap();
    let document = ViewPreferencesStore::open_document(scratch.path(), workspace, &source).unwrap();
    assert!(matches!(document.load_representative_fonts(), Err(ViewPreferencesError::InvalidEntry)));
    assert!(matches!(document.save_representative_fonts(None, fonts("문서")), Err(ViewPreferencesError::InvalidEntry)));
    assert!(matches!(document.set_aside_damaged_representative_fonts(), Err(ViewPreferencesError::InvalidEntry)));

    let result = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "view_preferences::representative_fonts::g116_tests::g116_representative_fonts_reopen_in_a_new_process_and_stay_out_of_document_stores",
            "--nocapture",
        ])
        .env(CHILD, scratch.path()).output().unwrap();
    assert!(result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
        "{} {}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
    assert_eq!(fs::read(&file).unwrap(), bytes);
    assert_eq!(fs::read(&source).unwrap(), b"synthetic representative fonts");
}

/// G116: a damaged choice is refused for reading and for saving over it,
/// with its bytes kept, until it is set aside for a new choice; then the new
/// choice saves and reloads. A file of a newer schema is never moved or
/// overwritten.
#[test]
fn g116_damaged_representative_fonts_are_set_aside_for_a_new_choice_and_a_newer_schema_is_kept() {
    let scratch = tempfile::tempdir().unwrap();
    let store = ViewPreferencesStore::open(scratch.path()).unwrap();
    let file = scratch.path().join(FILE);
    assert_eq!(store.set_aside_damaged_representative_fonts().unwrap(), None, "nothing saved yet");

    let damaged = br#"{"schema":1,"fonts":["","","","","","",""]}"#;
    fs::write(&file, damaged).unwrap();
    assert!(matches!(store.load_representative_fonts(), Err(ViewPreferencesError::CorruptSnapshot)));
    assert!(matches!(store.save_representative_fonts(None, fonts("새")), Err(ViewPreferencesError::CorruptSnapshot)));
    assert_eq!(fs::read(&file).unwrap(), damaged);

    let aside = store.set_aside_damaged_representative_fonts().unwrap().unwrap();
    assert_eq!(fs::read(&aside).unwrap(), damaged, "the damaged bytes are kept");
    assert!(!file.exists());
    store.save_representative_fonts(None, fonts("새")).unwrap();
    let saved = ViewPreferencesStore::open(scratch.path()).unwrap().load_representative_fonts().unwrap().unwrap();
    assert_eq!(saved.value(), &fonts("새"));
    assert_eq!(store.set_aside_damaged_representative_fonts().unwrap(), None, "a readable choice stays");

    // The same damage again keeps one copy.
    fs::write(&file, damaged).unwrap();
    assert_eq!(store.set_aside_damaged_representative_fonts().unwrap(), Some(aside.clone()));
    assert!(!file.exists());

    let newer = br#"{"schema":3,"fonts":[]}"#;
    fs::write(&file, newer).unwrap();
    assert!(matches!(store.load_representative_fonts(), Err(ViewPreferencesError::UnsupportedSchema(3))));
    assert_eq!(store.set_aside_damaged_representative_fonts().unwrap(), None);
    assert!(matches!(store.save_representative_fonts(None, fonts("덮어쓰지 않음")),
        Err(ViewPreferencesError::UnsupportedSchema(3))));
    assert_eq!(fs::read(&file).unwrap(), newer);
    assert_eq!(fs::read(&aside).unwrap(), damaged);
}
