#![cfg(windows)]

use jueony_editor_native::{DocumentError, DocumentFormat, PageLength, Paragraph, TextPosition, open};

fn png_fixture() -> Vec<u8> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 2, 1);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[255, 10, 30, 128, 0, 80, 230, 255]).unwrap();
    writer.finish().unwrap();
    png
}

#[test]
fn picture_edit_and_history_preserve_visible_png_in_both_formats() {
    let png = png_fixture();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    assert_eq!(editor.insert_inline_png(blank, at, PageLength(2400), PageLength(1200), b"bad PNG"),
        Err(DocumentError::InvalidImage));
    let inserted = editor.insert_inline_png(blank, at, PageLength(2400), PageLength(1200), &png).unwrap();
    assert_eq!(inserted.revision, blank.revision + 1);
    assert_eq!(editor.insert_inline_png(blank, at, PageLength(2400), PageLength(1200), &png),
        Err(DocumentError::StaleVersion));

    let undone = editor.undo(inserted).unwrap();
    assert!(editor.page_layout(undone, 0..1).unwrap().pages[0].pictures.is_empty());
    let redone = editor.redo(undone).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(redone, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        let page = editor.page_layout(reopened, 0..1).unwrap().pages.pop().unwrap();
        assert_eq!(page.pictures.len(), 1, "{format:?}");
        let picture = &page.pictures[0];
        assert_eq!(picture.png, png);
        assert!((picture.bounds.width - 32.0).abs() < 0.02);
        assert!((picture.bounds.height - 16.0).abs() < 0.02);
        assert!(picture.bounds.x > 0.0 && picture.bounds.y > 0.0);
    }
}

#[test]
fn stored_picture_selection_requires_the_exact_file_workspace_and_owner() {
    use jueony_editor_native::view_preferences::{
        BodyPictureAddress, StoredPictureSelection, ViewPreferences, ViewPreferencesError, ViewPreferencesStore,
    };
    use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};
    use std::fs;

    let scratch = tempfile::tempdir().unwrap();
    let mut workspace_store = WorkspaceStore::open(scratch.path()).unwrap();
    let mut workspace = |name| match workspace_store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
        WorkspaceChange::WorkspaceCreated(id) => id,
        _ => panic!("expected a workspace"),
    };
    let a = workspace("합성 A");
    let b = workspace("합성 B");
    let mut editor = open();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let blank = editor.create_document().unwrap();
    let picture = editor.insert_inline_png(blank, at, PageLength(2400), PageLength(1200), &png_fixture()).unwrap();
    for (suffix, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let file = scratch.path().join(format!("synthetic.{suffix}"));
        let bytes = editor.encode_document(picture, format).unwrap();
        fs::write(&file, &bytes).unwrap();
        let file = fs::canonicalize(file).unwrap();
        let original = editor.open_file(file.clone()).unwrap();
        let store = ViewPreferencesStore::open_document(scratch.path(), a, &file).unwrap();
        let foreign = ViewPreferencesStore::open_document(scratch.path(), b, &file).unwrap();
        let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
        let owner = (0..8).find_map(|control| {
            let owner = BodyPictureAddress { section: 0, paragraph: 0, control };
            StoredPictureSelection::capture(fingerprint, &editor, original, owner).ok().map(|selection| (owner, selection))
        }).expect("direct inline picture");
        let (address, selected) = owner;
        assert!(matches!(StoredPictureSelection::capture(fingerprint, &editor, original,
            BodyPictureAddress { control: 999, ..address }), Err(ViewPreferencesError::InvalidEntry)));
        store.save_document_picture_state(&store.load().unwrap(), ViewPreferences::ActualSize, None, selected).unwrap();
        editor.close_document(original).unwrap();
        let reopened = editor.open_file(file.clone()).unwrap();
        let saved = ViewPreferencesStore::open_document(scratch.path(), a, &file).unwrap().load().unwrap();
        let restored = saved.picture_selection().unwrap();
        assert_eq!(restored.restore(fingerprint, &editor, reopened).unwrap(), address);
        assert!(foreign.load().unwrap().picture_selection().is_none());
        assert!(matches!(restored.restore(foreign.cell_document_fingerprint(&bytes).unwrap(), &editor, reopened),
            Err(ViewPreferencesError::DocumentChanged)));
        let other_blank = editor.create_document().unwrap();
        let changed = editor.insert_inline_png(other_blank, at, PageLength(4800), PageLength(1200), &png_fixture()).unwrap();
        let changed_bytes = editor.encode_document(changed, format).unwrap();
        let changed = editor.open_document(&changed_bytes).unwrap();
        assert!(matches!(restored.restore(fingerprint, &editor, changed),
            Err(ViewPreferencesError::DocumentChanged)));
        assert!(matches!(restored.restore(store.cell_document_fingerprint(&changed_bytes).unwrap(), &editor, changed),
            Err(ViewPreferencesError::DocumentChanged)));
        assert_eq!(fs::read(&file).unwrap(), bytes);
    }
}
