use jueony_editor_native::{
    DocumentError, DocumentFormat, HeaderFooterKind, HeaderFooterPages, Paragraph, ReplaceHeaderFooterText, open,
};

#[test]
fn edits_one_direct_header_in_a_single_revision_and_preserves_neighbor_text() {
    for (format, fixture) in [
        (DocumentFormat::Hwp, include_bytes!("fixtures/story.hwp").as_slice()),
        (DocumentFormat::Hwpx, include_bytes!("fixtures/story.hwpx").as_slice()),
    ] {
        let mut editor = open();
        let original = editor.open_document(fixture).unwrap();
        let addresses = editor.header_footers(original, 0).unwrap();
        assert_eq!(addresses.len(), 2);
        let header = addresses.iter().copied().find(|address| address.kind == HeaderFooterKind::Header).unwrap();
        let footer = addresses.iter().copied().find(|address| address.kind == HeaderFooterKind::Footer).unwrap();
        assert_eq!(header.pages, HeaderFooterPages::All);
        assert_eq!(footer.pages, HeaderFooterPages::Odd);
        assert_eq!(editor.header_footer_text(original, header).unwrap(), "가😀다");
        assert_eq!(editor.replace_header_footer_text(ReplaceHeaderFooterText {
            version: original, address: header, bytes: 4.."가😀".len(), replacement: "잘못된 범위",
        }), Err(DocumentError::InvalidRange));
        let edited = editor.replace_header_footer_text(ReplaceHeaderFooterText {
            version: original, address: header, bytes: "가".len().."가😀".len(), replacement: "한글📝",
        }).unwrap();
        assert_eq!(edited.revision, original.revision + 1);
        assert_eq!(editor.header_footer_text(original, header), Err(DocumentError::StaleVersion));
        assert_eq!(editor.header_footer_text(edited, header).unwrap(), "가한글📝다");
        assert_eq!(editor.header_footer_text(edited, footer).unwrap(), "꼬리 그대로");
        assert_eq!(editor.paragraph(edited, Paragraph { section: 0, index: 0 }).unwrap(), "본문 유지");
        let noop = editor.replace_header_footer_text(ReplaceHeaderFooterText {
            version: edited, address: header, bytes: 0..0, replacement: "",
        }).unwrap();
        assert_eq!(noop, edited);
        let undo = editor.undo(edited).unwrap();
        assert_eq!(editor.header_footer_text(undo, header).unwrap(), "가😀다");
        let redo = editor.redo(undo).unwrap();
        let output = editor.encode_document(redo, format).unwrap();
        let reopened = editor.open_document(&output).unwrap();
        let addresses = editor.header_footers(reopened, 0).unwrap();
        let actual = addresses.into_iter().find(|address| address.kind == HeaderFooterKind::Header).unwrap();
        assert_eq!(editor.header_footer_text(reopened, actual).unwrap(), "가한글📝다");
    }
}

#[test]
fn creates_one_versioned_empty_story_and_rejects_an_already_declared_kind() {
    let mut editor = open();
    let base = editor.create_document().unwrap();
    let header = editor.create_header_footer(base, 0, HeaderFooterKind::Header, HeaderFooterPages::All).unwrap();
    assert_eq!(header.version.revision, base.revision + 1);
    assert_eq!(editor.header_footer_text(header.version, header.address).unwrap(), "");
    assert_eq!(editor.create_header_footer(base, 0, HeaderFooterKind::Footer, HeaderFooterPages::Odd), Err(DocumentError::StaleVersion));
    assert_eq!(editor.create_header_footer(header.version, 0, HeaderFooterKind::Header, HeaderFooterPages::Even),
        Err(DocumentError::HeaderFooterAlreadyDeclared));
    let removed = editor.undo(header.version).unwrap();
    assert!(editor.header_footers(removed, 0).unwrap().is_empty());
    let redone = editor.redo(removed).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(redone, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        let stories = editor.header_footers(reopened, 0).unwrap();
        assert_eq!(stories.len(), 1);
        assert_eq!(stories[0].pages, HeaderFooterPages::All);
        assert_eq!(editor.header_footer_text(reopened, stories[0]).unwrap(), "");
    }
}

#[cfg(windows)]
#[test]
fn story_selection_rechecks_the_active_owner_and_restores_original_body_caret() {
    use jueony_editor_native::TextPosition;
    use jueony_editor_native::view_preferences::{
        RestoredHeaderFooterSelection, StoredHeaderFooterSelection, ViewPreferencesError, ViewPreferencesStore,
    };
    use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
    use std::fs;

    let trial = tempfile::tempdir().unwrap();
    let mut workspaces = WorkspaceStore::open(trial.path()).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "합성 서식" }).unwrap();
    let workspace = workspaces.state().active_workspace().unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
    let other_workspace = workspaces.state().active_workspace().unwrap();
    for (ext, fixture) in [
        ("hwp", include_bytes!("fixtures/story.hwp").as_slice()),
        ("hwpx", include_bytes!("fixtures/story.hwpx").as_slice()),
    ] {
        let path = trial.path().join(format!("story.{ext}"));
        fs::write(&path, fixture).unwrap();
        let path = fs::canonicalize(path).unwrap();
        let store = ViewPreferencesStore::open_document(trial.path(), workspace, &path).unwrap();
        let fingerprint = store.cell_document_fingerprint(fixture).unwrap();
        let mut editor = open();
        let version = editor.open_file(path.clone()).unwrap();
        for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
            let owner = editor.page_header_footer(version, 0, kind).unwrap().unwrap();
            let text = editor.header_footer_text(version, owner).unwrap();
            let expected = RestoredHeaderFooterSelection {
                page: 0, owner, anchor: text.len(), focus: 0,
                body_return: TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "본문".len() },
            };
            let saved = StoredHeaderFooterSelection::capture(fingerprint, &editor, version, expected).unwrap();
            let altered = RestoredHeaderFooterSelection { owner: jueony_editor_native::HeaderFooterAddress {
                control: owner.control + 1, ..owner
            }, ..expected };
            assert!(matches!(StoredHeaderFooterSelection::capture(fingerprint, &editor, version, altered),
                Err(ViewPreferencesError::InvalidEntry)));
            assert!(matches!(StoredHeaderFooterSelection::capture(fingerprint, &editor, version,
                RestoredHeaderFooterSelection { page: 999, ..expected }), Err(ViewPreferencesError::InvalidEntry)));
            use jueony_editor_native::view_preferences::{DocumentViewState, ViewPreferences};
            store.save_document_story_selection(&store.load().unwrap(), DocumentViewState {
                view: ViewPreferences::ActualSize, scroll: None, selection: None,
            }, saved).unwrap();
            let saved = ViewPreferencesStore::open_document(trial.path(), workspace, &path).unwrap()
                .load().unwrap().story_selection().unwrap();
            let reopened = editor.open_file(path.clone()).unwrap();
            assert_eq!(saved.restore(fingerprint, &editor, reopened).unwrap(), expected);
            let changed = store.cell_document_fingerprint(b"changed document").unwrap();
            assert!(matches!(saved.restore(changed, &editor, reopened), Err(ViewPreferencesError::DocumentChanged)));
            let foreign = ViewPreferencesStore::open_document(trial.path(), other_workspace, &path).unwrap();
            assert!(foreign.load().unwrap().story_selection().is_none());
            assert!(matches!(saved.restore(foreign.cell_document_fingerprint(fixture).unwrap(), &editor, reopened),
                Err(ViewPreferencesError::DocumentChanged)));
        }
        assert_eq!(fs::read(path).unwrap(), fixture);
    }
}

#[cfg(windows)]
#[test]
fn story_selection_resolves_inherited_parity_to_the_original_declaration() {
    use jueony_editor_native::{ReplaceText, TextPosition, TextRange};
    use jueony_editor_native::view_preferences::{RestoredHeaderFooterSelection, StoredHeaderFooterSelection, ViewPreferencesStore};
    use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};

    let scratch = tempfile::tempdir().unwrap();
    let mut workspaces = WorkspaceStore::open(scratch.path()).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "상속 머리말 검사" }).unwrap();
    let workspace = workspaces.state().active_workspace().unwrap();
    let mut editor = open();
    let paragraph = Paragraph { section: 0, index: 0 };
    let blank = editor.create_document().unwrap();
    let body = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫 구역둘째 구역",
    }).unwrap();
    let body = editor.insert_section_break(body, TextPosition { paragraph, byte: "첫 구역".len() }).unwrap().version;
    let odd = editor.create_header_footer(body, 0, HeaderFooterKind::Header, HeaderFooterPages::Odd).unwrap();
    let even = editor.create_header_footer(odd.version, 0, HeaderFooterKind::Header, HeaderFooterPages::Even).unwrap();
    let version = editor.replace_header_footer_text(ReplaceHeaderFooterText {
        version: even.version, address: even.address, bytes: 0..0, replacement: "가😀다",
    }).unwrap();
    for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let bytes = editor.encode_document(version, format).unwrap();
        let path = scratch.path().join(format!("inherited.{ext}"));
        std::fs::write(&path, &bytes).unwrap();
        let reopened = editor.open_file(path.clone()).unwrap();
        let store = ViewPreferencesStore::open_document(scratch.path(), workspace, &path).unwrap();
        let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
        let owner = editor.page_header_footer(reopened, 1, HeaderFooterKind::Header).unwrap().unwrap();
        assert_eq!(owner.anchor.section, 0);
        assert_eq!(owner.pages, HeaderFooterPages::Even);
        let body_return = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
        let selection = RestoredHeaderFooterSelection { page: 1, owner, anchor: "가😀".len(), focus: 0, body_return };
        let saved = StoredHeaderFooterSelection::capture(fingerprint, &editor, reopened, selection).unwrap();
        assert_eq!(saved.restore(fingerprint, &editor, reopened).unwrap(), selection);
        let wrong_page = RestoredHeaderFooterSelection { page: 0, ..selection };
        assert!(StoredHeaderFooterSelection::capture(fingerprint, &editor, reopened, wrong_page).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}
