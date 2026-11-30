#![cfg(windows)]
//! G099: saved header/footer and root footnote selections are bound to the
//! story's owner, host context, text and per-paragraph formats. Regenerated
//! paragraph record identities stay out of that evidence.

use std::fs;

use jueony_editor_native::note_editing::{BodyNoteKind, ReplaceBodyNoteText};
use jueony_editor_native::view_preferences::footnote_view::FootnoteView;
use jueony_editor_native::view_preferences::{
    DocumentViewState, RestoredHeaderFooterSelection, StoredHeaderFooterSelection, ViewPreferences,
    ViewPreferencesError, ViewPreferencesStore,
};
use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
use jueony_editor_native::{
    DocumentFormat, HeaderFooterKind, HeaderFooterPages, Paragraph, ReplaceHeaderFooterText, ReplaceText, TextPosition,
    TextRange, open,
};

const FORMATS: [(&str, DocumentFormat); 2] = [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)];

fn workspace(root: &std::path::Path) -> jueony_editor_native::workspaces::WorkspaceId {
    let mut workspaces = WorkspaceStore::open(root).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "이야기 증거" }).unwrap();
    workspaces.state().active_workspace().unwrap()
}

/// Drops the evidence field, as a record saved before story evidence existed.
fn without_evidence<T: serde::Serialize + serde::de::DeserializeOwned>(record: &T) -> T {
    let mut value = serde_json::to_value(record).unwrap();
    assert!(value.as_object_mut().unwrap().remove("evidence").is_some(), "record carries no evidence");
    serde_json::from_value(value).unwrap()
}

/// Replaces the evidence field with a digest no story produces.
fn with_foreign_evidence<T: serde::Serialize + serde::de::DeserializeOwned>(record: &T) -> T {
    let mut value = serde_json::to_value(record).unwrap();
    value.as_object_mut().unwrap().insert("evidence".to_owned(), serde_json::to_value([7u8; 32]).unwrap());
    serde_json::from_value(value).unwrap()
}

#[test]
fn g099_header_format_change_with_the_same_text_rejects_the_saved_selection_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    let workspace = workspace(scratch.path());
    let paragraph = Paragraph { section: 0, index: 0 };
    let mut writer = open();
    let blank = writer.create_document().unwrap();
    let body = writer.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "본문",
    }).unwrap();
    let header = writer.create_header_footer(body, 0, HeaderFooterKind::Header, HeaderFooterPages::All).unwrap();
    let plain = writer.replace_header_footer_text(ReplaceHeaderFooterText {
        version: header.version, address: header.address, bytes: 0..0, replacement: "가😀다",
    }).unwrap();
    let plain_files = FORMATS.map(|(_, format)| writer.encode_document(plain, format).unwrap());
    let bold = writer.bold_header_footer(plain, header.address).unwrap();
    let bold_files = FORMATS.map(|(_, format)| writer.encode_document(bold, format).unwrap());

    for (((extension, _), plain_bytes), bold_bytes) in FORMATS.into_iter().zip(plain_files).zip(bold_files) {
        let path = scratch.path().join(format!("story-evidence.{extension}"));
        fs::write(&path, &plain_bytes).unwrap();
        let store = ViewPreferencesStore::open_document(scratch.path(), workspace, &path).unwrap();
        let fingerprint = store.cell_document_fingerprint(&plain_bytes).unwrap();
        let mut plain_reader = open();
        let plain_version = plain_reader.open_document(&plain_bytes).unwrap();
        let mut bold_reader = open();
        let bold_version = bold_reader.open_document(&bold_bytes).unwrap();
        let owner = plain_reader.page_header_footer(plain_version, 0, HeaderFooterKind::Header).unwrap().unwrap();
        assert_eq!(bold_reader.page_header_footer(bold_version, 0, HeaderFooterKind::Header).unwrap(), Some(owner));
        assert_eq!(bold_reader.header_footer_text(bold_version, owner).unwrap(), "가😀다");

        let plain_evidence = plain_reader.header_footer_story_evidence(plain_version, owner).unwrap();
        let bold_evidence = bold_reader.header_footer_story_evidence(bold_version, owner).unwrap();
        assert_eq!(plain_evidence.paragraphs(), 1);
        assert_eq!(plain_evidence.provenance().story().len(), 1);
        assert_ne!(plain_evidence.styles(), bold_evidence.styles(), "{extension}");
        assert_ne!(plain_evidence.fingerprint("가😀다"), bold_evidence.fingerprint("가😀다"));

        let selection = RestoredHeaderFooterSelection {
            page: 0, owner, anchor: "가😀".len(), focus: 0,
            body_return: TextPosition { paragraph, byte: "본".len() },
        };
        let saved = StoredHeaderFooterSelection::capture(fingerprint, &plain_reader, plain_version, selection).unwrap();
        assert_eq!(saved.restore(fingerprint, &plain_reader, plain_version).unwrap(), selection);
        // The file digest is the same on purpose: only story evidence tells the bold header apart.
        assert!(matches!(saved.restore(fingerprint, &bold_reader, bold_version), Err(ViewPreferencesError::DocumentChanged)));
        assert!(matches!(with_foreign_evidence(&saved).restore(fingerprint, &plain_reader, plain_version),
            Err(ViewPreferencesError::DocumentChanged)));
        // A record from before story evidence keeps its previous behavior.
        let legacy = without_evidence(&saved);
        assert_eq!(legacy.restore(fingerprint, &bold_reader, bold_version).unwrap(), selection);

        store.save_document_story_selection(&store.load().unwrap(), DocumentViewState {
            view: ViewPreferences::FitPage, scroll: None, selection: None,
        }, saved).unwrap();
        let reread = ViewPreferencesStore::open_document(scratch.path(), workspace, &path).unwrap()
            .load().unwrap().story_selection().unwrap();
        assert_eq!(reread, saved);
        assert_eq!(reread.restore(fingerprint, &plain_reader, plain_version).unwrap(), selection);
        assert_eq!(fs::read(&path).unwrap(), plain_bytes);
    }
}

#[test]
fn g099_root_footnote_selection_carries_story_evidence_and_reads_earlier_records_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    let workspace = workspace(scratch.path());
    let paragraph = Paragraph { section: 0, index: 0 };
    let mut writer = open();
    let blank = writer.create_document().unwrap();
    let version = writer.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "가😀나다",
    }).unwrap();
    let note = writer.add_body_note(version, TextPosition { paragraph, byte: "가😀".len() }, BodyNoteKind::Footnote).unwrap();
    let end = writer.body_note_text(note.version, note.address).unwrap().len();
    let output = writer.replace_body_note_text(ReplaceBodyNoteText {
        version: note.version, address: note.address, bytes: end..end, replacement: "각😀끝",
    }).unwrap();

    for (extension, format) in FORMATS {
        let bytes = writer.encode_document(output.version, format).unwrap();
        let path = scratch.path().join(format!("footnote-evidence.{extension}"));
        fs::write(&path, &bytes).unwrap();
        let store = ViewPreferencesStore::open_document(scratch.path(), workspace, &path).unwrap();
        let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
        let mut reader = open();
        let opened = reader.open_document(&bytes).unwrap();
        let [address] = reader.body_notes(opened, paragraph).unwrap().try_into().unwrap();
        let text = reader.body_note_text(opened, address).unwrap().to_owned();

        let evidence = reader.root_footnote_story_evidence(opened, address).unwrap();
        assert_eq!(evidence.paragraphs(), 1);
        assert_eq!(evidence.provenance().story().len(), 1);
        let digest = evidence.fingerprint(&text).unwrap();

        let range = (text.len(), 0);
        let chosen = FootnoteView::capture(fingerprint, &reader, opened, address, range).unwrap();
        let stored = serde_json::to_value(chosen).unwrap();
        assert_eq!(stored["evidence"], serde_json::to_value(digest).unwrap());
        assert_eq!(chosen.restore(fingerprint, &reader, opened, address), Some(range));
        assert_eq!(with_foreign_evidence(&chosen).restore(fingerprint, &reader, opened, address), None);
        assert_eq!(without_evidence(&chosen).restore(fingerprint, &reader, opened, address), Some(range));

        // Saving the same document again keeps the story evidence, whatever record numbers it writes.
        let mut resaved = open();
        let rewritten = resaved.open_document(&reader.encode_document(opened, format).unwrap()).unwrap();
        let [same] = resaved.body_notes(rewritten, paragraph).unwrap().try_into().unwrap();
        let again = resaved.root_footnote_story_evidence(rewritten, same).unwrap();
        assert_eq!(again.fingerprint(&text), Some(digest), "{extension}");

        let snapshot = store.load_footnote_view().unwrap();
        store.save_footnote_view(&snapshot, chosen).unwrap();
        assert_eq!(store.load_footnote_view().unwrap().value(), Some(chosen));
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}
