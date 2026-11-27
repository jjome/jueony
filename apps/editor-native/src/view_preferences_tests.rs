use super::*;
use std::{env, fs, process::Command, thread, time::{Duration, Instant}};

#[test]
fn second_direct_equation_payload_mismatch_rejects_its_stored_owner_proof() {
    use crate::{DocumentFormat, open, workspaces::{WorkspaceCommand, WorkspaceStore}};

    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    let mut workspaces = WorkspaceStore::open(root).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "수식 소유 검증" }).unwrap();
    let workspace = workspaces.state().active_workspace().unwrap();
    let mut editor = open();
    let seed = editor.open_document(include_bytes!("../tests/fixtures/equation-inspector.hwpx")).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let path = root.join(format!("equations.{ext}"));
        let bytes = editor.encode_document(seed, format).unwrap();
        fs::write(&path, &bytes).unwrap();
        let store = ViewPreferencesStore::open_document(root, workspace, &path).unwrap();
        let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
        let version = editor.open_file(path).unwrap();
        let mut page = editor.page_layout(version, 0..1).unwrap().pages.pop().unwrap();
        let [first, second] = page.equations.as_slice() else { panic!("{ext}: expected two direct equations") };
        let owners = [first.owner, second.owner];
        assert_ne!(first.script, second.script);
        let proofs = owners.map(|owner| StoredEquationSelection::capture(fingerprint, &page, owner).unwrap());
        assert_eq!(proofs.map(|proof| proof.restore(fingerprint, &page)), owners.map(Some));

        // Isolate the object proof from the file fingerprint and layout checks.
        page.equations[1].svg_content.as_mut().unwrap().push(' ');
        assert_eq!(proofs.map(|proof| proof.restore(fingerprint, &page)), [Some(owners[0]), None], "{ext}");
    }
}

#[test]
fn ordered_equation_pair_rejects_a_stale_second_payload_in_both_formats() {
    use crate::{DocumentFormat, open, workspaces::{WorkspaceCommand, WorkspaceStore}};

    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    let mut workspaces = WorkspaceStore::open(root).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "수식 소유 검증" }).unwrap();
    let workspace = workspaces.state().active_workspace().unwrap();
    let mut editor = open();
    let seed = editor.open_document(include_bytes!("../tests/fixtures/equation-inspector.hwpx")).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let path = root.join(format!("equations.{ext}"));
        let bytes = editor.encode_document(seed, format).unwrap();
        fs::write(&path, &bytes).unwrap();
        let store = ViewPreferencesStore::open_document(root, workspace, &path).unwrap();
        let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
        let generation = ViewSourceGeneration([1; 32]);
        let version = editor.open_file(path).unwrap();
        let mut page = editor.page_layout(version, 0..1).unwrap().pages.pop().unwrap();
        let [first, second] = page.equations.as_slice() else { panic!("{ext}: expected two direct equations") };
        let owners = [first.owner, second.owner];
        let proof = StoredEquationPair::capture(fingerprint, &page, owners, generation).unwrap();
        assert_eq!(proof.restore(fingerprint, &page, generation), Some(owners));
        assert_eq!(proof.restore(fingerprint, &page, ViewSourceGeneration([2; 32])), None);
        // Keep file identity, owner, script and bounds fixed to isolate the digest check.
        page.equations[1].svg_content.as_mut().unwrap().push(' ');
        assert_eq!(proof.order[0].restore(fingerprint, &page), Some(owners[0]));
        assert_eq!(proof.restore(fingerprint, &page, generation), None, "{ext}");
    }
}

#[test]
fn ordered_inline_picture_pair_reopens_only_exact_document_and_owners() {
    use crate::{DocumentFormat, Jueony, PageLength, open, workspaces::{WorkspaceCommand, WorkspaceStore}};

    fn png(asset_version: u8) -> Vec<u8> {
        let mut data = Vec::new();
        let mut encoder = png::Encoder::new(&mut data, 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.add_text_chunk("Comment".into(), format!("synthetic-{asset_version}")).unwrap();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[40, 90, 200, 255]).unwrap();
        writer.finish().unwrap();
        data
    }

    fn projected_pair(editor: &Jueony, version: crate::DocumentVersion) -> ([BodyPictureAddress; 2], [crate::PageRect; 2]) {
        let page = editor.page_layout(version, 0..1).unwrap().pages.pop().unwrap();
        let [first, last] = page.pictures.as_slice() else { panic!("expected exactly two pictures") };
        let addresses = [first, last].map(|picture| {
            assert!(picture.inline);
            let owner = picture.owner.unwrap();
            BodyPictureAddress {
                section: owner.anchor.section.try_into().unwrap(),
                paragraph: owner.anchor.index.try_into().unwrap(),
                control: owner.control.try_into().unwrap(),
            }
        });
        (addresses, [first.bounds, last.bounds])
    }

    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    let mut workspaces = WorkspaceStore::open(root).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "원래 업무" }).unwrap();
    let owner = workspaces.state().active_workspace().unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
    let other = workspaces.state().active_workspace().unwrap();
    let seed = |editor: &mut Jueony, last_asset| {
        let at = |index| TextPosition { paragraph: Paragraph { section: 0, index }, byte: 0 };
        let blank = editor.create_document().unwrap();
        let body = editor.paste_body(blank, at(0), at(0), "첫 문단\n둘째 문단").unwrap().version;
        let first = editor.insert_inline_png(body, at(0), PageLength(2400), PageLength(1200), &png(1)).unwrap();
        editor.insert_inline_png(first, at(1), PageLength(2400), PageLength(1200), &png(last_asset)).unwrap()
    };
    let mut author = open();
    let saved = seed(&mut author, 1);
    let changed = seed(&mut author, 2);
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let path = root.join(format!("pictures.{ext}"));
        let copy = root.join(format!("different-tab.{ext}"));
        let original = author.encode_document(saved, format).unwrap();
        let replacement = author.encode_document(changed, format).unwrap();
        assert_ne!(original, replacement);
        fs::write(&path, &original).unwrap();
        fs::write(&copy, &original).unwrap();
        let store = ViewPreferencesStore::open_document(root, owner, &path).unwrap();
        let fingerprint = store.cell_document_fingerprint(&original).unwrap();
        let mut editor = open();
        let version = editor.open_file(path.clone()).unwrap();
        let ([first, last], bounds) = projected_pair(&editor, version);
        let single = StoredPictureSelection::capture(fingerprint, &editor, version, first).unwrap();
        let empty = store.load().unwrap();
        let prior = store.save_document_picture_state(&empty, ViewPreferences::FitWidth, None, single).unwrap();
        let prior_bytes = fs::read(&store.target).unwrap();
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&prior_bytes).unwrap()["schema"], 4);
        assert_eq!(store.load().unwrap().picture_selection(), Some(single));

        let pair = StoredPicturePair::capture(fingerprint, &editor, version, 0, [last, first]).unwrap();
        assert!(StoredPicturePair::capture(fingerprint, &editor, version, 0, [first, first]).is_err());
        assert!(matches!(store.save_document_picture_pair(&empty, ViewPreferences::ActualSize, None, pair),
            Err(ViewPreferencesError::Conflict)));
        let held = OpenOptions::new().read(true).share_mode(1).open(&store.target).unwrap();
        assert!(matches!(store.save_document_picture_pair(&prior, ViewPreferences::ActualSize, None, pair),
            Err(ViewPreferencesError::Publish(error)) if matches!(error.raw_os_error(), Some(5 | 32))));
        assert_eq!(fs::read(&store.target).unwrap(), prior_bytes);
        drop(held);
        store.save_document_picture_pair(&prior, ViewPreferences::ActualSize, None, pair).unwrap();
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&fs::read(&store.target).unwrap()).unwrap()["schema"], 9);
        drop(editor);

        let reopened = ViewPreferencesStore::open_document(root, owner, &path).unwrap().load().unwrap();
        assert_eq!(reopened.picture_selection(), None);
        let pair = reopened.picture_pair().unwrap();
        let mut editor = open();
        let version = editor.open_file(path.clone()).unwrap();
        let (current, _) = projected_pair(&editor, version);
        assert_eq!(pair.restore(fingerprint, &editor, version, 0, current).unwrap(), [last, first]);
        assert!(pair.restore(fingerprint, &editor, version, 1, current).is_err());
        assert!(pair.restore(fingerprint, &editor, version, 0,
            [first, BodyPictureAddress { control: u32::MAX, ..last }]).is_err());
        for (workspace, file) in [(other, &path), (owner, &copy)] {
            let foreign = ViewPreferencesStore::open_document(root, workspace, file).unwrap();
            let snapshot = foreign.load().unwrap();
            assert_eq!(snapshot.picture_pair(), None);
            assert!(pair.restore(foreign.cell_document_fingerprint(&original).unwrap(), &editor, version, 0, current).is_err());
            assert!(matches!(foreign.save_document_picture_pair(&snapshot, ViewPreferences::FitWidth, None, pair),
                Err(ViewPreferencesError::Conflict)));
        }
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read(&copy).unwrap(), original);
        fs::write(&path, &replacement).unwrap();
        let changed = editor.open_document(&replacement).unwrap();
        let (replacement_owners, replacement_bounds) = projected_pair(&editor, changed);
        assert_eq!(replacement_bounds, bounds);
        let current_fingerprint = store.cell_document_fingerprint(&replacement).unwrap();
        assert!(pair.restore(current_fingerprint, &editor, changed, 0, replacement_owners).is_err());
        assert!(pair.restore(fingerprint, &editor, changed, 0, replacement_owners).is_err());
        assert_eq!(fs::read(&path).unwrap(), replacement);
    }
}

fn percent(value: u16) -> ViewPreferences {
    ViewPreferences::Percent(ZoomPercent::new(value).unwrap())
}

#[test]
fn startup_backup_round_trip_preserves_workspace_document_and_failed_imports() {
    use crate::workspaces::{WorkspaceCommand, WorkspaceStore};

    let source = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    let origin = ViewPreferencesStore::open(source.path()).unwrap();
    origin.save(&origin.load().unwrap(), percent(175)).unwrap();
    let portable = origin.export_startup_view().unwrap();
    let backup = source.path().join("startup-view.json");
    fs::write(&backup, &portable).unwrap();
    let mut workspaces = WorkspaceStore::open(target.path()).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
    let workspace = workspaces.state().active_workspace().unwrap();
    let document = target.path().join("합성.hwp");
    let document = ViewPreferencesStore::open_document(target.path(), workspace, &document).unwrap();
    document.save(&document.load().unwrap(), percent(250)).unwrap();
    let view = ViewPreferencesStore::open(target.path()).unwrap();
    let stale = view.load().unwrap();
    let current = view.save(&stale, percent(115)).unwrap();
    let opening = fs::read(&view.target).unwrap();
    assert!(matches!(view.import_startup_view(&stale, &portable), Err(ViewPreferencesError::Conflict)));
    assert!(matches!(view.import_startup_view(&current, b"{"), Err(ViewPreferencesError::CorruptSnapshot)));
    let future = br#"{"format":"jueony-startup-view","version":2,"panes":["navigator"],"view":{"mode":"spread"}}"#;
    assert!(matches!(view.import_startup_view(&current, future), Err(ViewPreferencesError::UnsupportedSchema(2))));
    let invalid_v1 = br#"{"format":"jueony-startup-view","version":1,"view":{"mode":"fit_page"},"panes":[]}"#;
    assert!(matches!(view.import_startup_view(&current, invalid_v1), Err(ViewPreferencesError::CorruptSnapshot)));
    assert_eq!(fs::read(&view.target).unwrap(), opening);
    let mut oversized = portable.clone();
    oversized.resize(MAX_BYTES as usize + 1, b' ');
    assert!(matches!(view.import_startup_view(&current, &oversized), Err(ViewPreferencesError::TooLarge)));
    for invalid in [
        br#"{"format":"jueony-startup-view","version":1,"version":1,"view":{"mode":"fit_page"}}"#.as_slice(),
        br#"{"format":"jueony-startup-view","version":1,"view":{"mode":"percent","percent":175,"percent":100}}"#,
        br#"{"format":"another-backup","version":1,"view":{"mode":"fit_page"}}"#,
        br#"{"format":"jueony-startup-view","version":1,"view":{"mode":"fit_page"},"credential":"synthetic"}"#,
        opening.as_slice(),
    ] {
        assert!(matches!(view.import_startup_view(&current, invalid), Err(ViewPreferencesError::CorruptSnapshot)));
        assert_eq!(fs::read(&view.target).unwrap(), opening);
    }
    let writer = lock_writers(&view.lock).unwrap();
    assert!(matches!(view.import_startup_view(&current, &portable), Err(ViewPreferencesError::Busy)));
    assert_eq!(fs::read(&view.target).unwrap(), opening);
    drop(writer);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&portable).unwrap(),
        serde_json::json!({"format":"jueony-startup-view","version":1,"view":{"mode":"percent","percent":175}})
    );

    let workspace_file = target.path().join("workspaces.json");
    let workspace_bytes = fs::read(&workspace_file).unwrap();
    let document_bytes = fs::read(&document.target).unwrap();
    let updated = view.import_startup_view(&current, &fs::read(&backup).unwrap()).unwrap();
    assert_eq!(ViewPreferencesStore::open(target.path()).unwrap().load().unwrap().value(), Some(percent(175)));
    assert_eq!(fs::read(&backup).unwrap(), portable);
    assert_eq!(fs::read(&workspace_file).unwrap(), workspace_bytes);
    assert_eq!(fs::read(&document.target).unwrap(), document_bytes);
    assert!(matches!(document.export_startup_view(), Err(ViewPreferencesError::InvalidEntry)));

    fs::write(&view.target, b"damaged target").unwrap();
    assert!(matches!(view.import_startup_view(&updated, &portable), Err(ViewPreferencesError::CorruptSnapshot)));
    assert_eq!(fs::read(&view.target).unwrap(), b"damaged target");
}

#[test]
fn a_missing_preference_is_read_only_and_every_mode_survives_reopening() {
    let scratch = tempfile::tempdir().unwrap();
    assert!(matches!(ViewPreferencesStore::open(&scratch.path().join("missing")), Err(ViewPreferencesError::InvalidDirectory)));
    assert!(matches!(ViewPreferencesStore::open(Path::new("relative")), Err(ViewPreferencesError::InvalidDirectory)));
    let store = ViewPreferencesStore::open(scratch.path()).unwrap();
    let before = store.load().unwrap();
    assert_eq!(before.value(), None);
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);
    assert!(ZoomPercent::new(14).is_none());
    assert!(ZoomPercent::new(301).is_none());
    assert_eq!(ZoomPercent::new(237).unwrap().get(), 237);

    let target = scratch.path().join(SNAPSHOT_FILE);
    let mut revision = before;
    for (index, value) in [ViewPreferences::FitPage, ViewPreferences::ActualSize, percent(15), percent(100), percent(237), percent(300)].into_iter().enumerate() {
        revision = store.save(&revision, value).unwrap();
        assert_eq!(revision.value(), Some(value));
        let reopened = ViewPreferencesStore::open(scratch.path()).unwrap().load().unwrap();
        assert_eq!(reopened.value(), Some(value));
        let bytes = fs::read(&target).unwrap();
        assert!(bytes.len() < MAX_BYTES as usize);
        let snapshot: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(snapshot["schema"], 1);
        assert_eq!(snapshot["generation"], index + 1);
        if let ViewPreferences::Percent(value) = value {
            assert_eq!(snapshot["view"]["percent"], value.get());
        }
        assert_eq!(store.save(&reopened, value).unwrap().value(), Some(value));
        assert_eq!(fs::read(&target).unwrap(), bytes);
    }
}

#[test]
fn invalid_snapshots_are_preserved_and_never_create_a_writer_gate() {
    use ViewPreferencesError as Error;

    let scratch = tempfile::tempdir().unwrap();
    let store = ViewPreferencesStore::open(scratch.path()).unwrap();
    let missing = store.load().unwrap();
    let target = scratch.path().join(SNAPSHOT_FILE);
    let oversized = vec![b' '; MAX_BYTES as usize + 1];
    let case = [
        (r#"{"schema":99,"view":{"anything":true}}"#.as_bytes(), "schema"),
        (r#"{"schema":1,"generation":1,"view":{}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":0,"view":{"mode":"actual_size"}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"percent","percent":14}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"percent","percent":301}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"percent","percent":37.0}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"percent","percent":"37"}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"actual_size","unexpected":2}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"actual_size","percent":null}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"desktop"}}"#.as_bytes(), "corrupt"),
        (oversized.as_slice(), "size"),
    ];
    for (bytes, kind) in case {
        fs::write(&target, bytes).unwrap();
        for error in [store.load().unwrap_err(), store.save(&missing, percent(75)).unwrap_err()] {
            assert!(matches!((kind, &error), ("schema", Error::UnsupportedSchema(99))
                | ("corrupt", Error::CorruptSnapshot) | ("size", Error::TooLarge)), "unexpected error for {bytes:?}: {error:?}");
        }
        assert_eq!(fs::read(&target).unwrap(), bytes);
        assert!(!scratch.path().join(LOCK_FILE).exists());
    }

    let exhausted = br#"{"schema":1,"generation":18446744073709551615,"view":{"mode":"actual_size"}}"#;
    fs::write(&target, exhausted).unwrap();
    let revision = store.load().unwrap();
    assert!(matches!(store.save(&revision, percent(100)), Err(Error::GenerationExhausted)));
    assert_eq!(fs::read(&target).unwrap(), exhausted);
    assert!(!scratch.path().join(LOCK_FILE).exists());
}

#[test]
fn a_busy_gate_and_denied_replace_preserve_the_active_snapshot() {
    let scratch = tempfile::tempdir().unwrap();
    let store = ViewPreferencesStore::open(scratch.path()).unwrap();
    let first = store.save(&store.load().unwrap(), ViewPreferences::FitPage).unwrap();
    let target = scratch.path().join(SNAPSHOT_FILE);
    let original = fs::read(&target).unwrap();
    let writer = lock_writers(&scratch.path().join(LOCK_FILE)).unwrap();
    assert!(matches!(store.save(&first, percent(125)), Err(ViewPreferencesError::Busy)));
    assert_eq!(fs::read(&target).unwrap(), original);
    drop(writer);

    let deny_delete = OpenOptions::new().read(true).share_mode(SHARE_READ | SHARE_WRITE).open(&target).unwrap();
    assert!(store.save(&first, percent(125)).is_err());
    assert_eq!(fs::read(&target).unwrap(), original);
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 2);
    drop(deny_delete);
    assert_eq!(store.save(&first, percent(125)).unwrap().value(), Some(percent(125)));

    let another = tempfile::tempdir().unwrap();
    let wrong_store = ViewPreferencesStore::open(another.path()).unwrap();
    assert!(matches!(wrong_store.save(&first, percent(200)), Err(ViewPreferencesError::Conflict)));
    assert_eq!(fs::read_dir(another.path()).unwrap().count(), 0);
}

const CHILD_ROOT: &str = "JUEONY_NATIVE_VIEW_PREFERENCES_TEST_DIRECTORY";
const CHILD_MARKER: &str = "synthetic-test-profile.txt";
const CHILD_MARKER_BYTES: &[u8] = b"temporary view preferences subprocess fixture";

#[test]
fn document_views_follow_workspace_and_document_after_restart() {
    use crate::workspaces::{MessageRole, WorkspaceChange, WorkspaceCommand, WorkspaceStore};

    const PROFILE: &str = "JUEONY_DOCUMENT_VIEW_RESTART_TEST_PROFILE";
    const TEXT: &str = "문서…";
    let first = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let last = TextPosition { byte: TEXT.len(), ..first };
    let document_state = |value, scroll| DocumentViewState {
        view: value,
        scroll: Some(DocumentScroll::new(0.0, scroll).unwrap()),
        selection: Some(StoredBodySelection::capture(
            DocumentContentFingerprint::of(TEXT.as_bytes()), last, first, |_| Some(TEXT),
        ).unwrap()),
    };
    let check = |directory: &Path| {
        let workspaces = WorkspaceStore::open(directory).unwrap();
        let workspaces = workspaces.state().workspaces();
        assert_eq!(workspaces.len(), 2);
        let document = fs::canonicalize(directory.join("공유 문서.hwp")).unwrap();
        let other_document = fs::canonicalize(directory.join("다른 문서.hwp")).unwrap();
        for (workspace, state) in workspaces.iter().zip([
            document_state(percent(125), 125.5), document_state(ViewPreferences::ActualSize, 900.0),
        ]) {
            let chat = workspace.threads().iter().find(|thread| thread.id() == workspace.active_thread()).unwrap();
            assert_eq!(chat.title(), workspace.name());
            assert_eq!(chat.messages()[0].text(), workspace.name());
            assert!(workspace.threads()[0].messages().is_empty());
            let store = ViewPreferencesStore::open_document(directory, workspace.id(), &document).unwrap();
            let restored = store.load().unwrap().document_state().unwrap();
            assert_eq!(restored, state);
            let fingerprint = DocumentContentFingerprint::of(&fs::read(&document).unwrap());
            assert_eq!(restored.selection.unwrap().restore(fingerprint, |_| Some(TEXT)).unwrap(), (last, first));
            let other = ViewPreferencesStore::open_document(directory, workspace.id(), &other_document).unwrap();
            assert_eq!(other.load().unwrap().value(), None);
        }
        assert_eq!(ViewPreferencesStore::open(directory).unwrap().load().unwrap().value(), Some(ViewPreferences::FitPage));
    };
    if let Some(directory) = env::var_os(PROFILE) {
        let directory = Path::new(&directory);
        assert_eq!(fs::read(directory.join(CHILD_MARKER)).unwrap(), CHILD_MARKER_BYTES);
        check(directory);
        return;
    }

    let profile = tempfile::tempdir().unwrap();
    let directory = fs::canonicalize(profile.path()).unwrap();
    fs::write(directory.join(CHILD_MARKER), CHILD_MARKER_BYTES).unwrap();
    let startup = ViewPreferencesStore::open(&directory).unwrap();
    let startup_revision = startup.save(&startup.load().unwrap(), ViewPreferences::FitPage).unwrap();
    let mut workspaces = WorkspaceStore::open(&directory).unwrap();
    fs::write(directory.join("공유 문서.hwp"), TEXT.as_bytes()).unwrap();
    fs::write(directory.join("다른 문서.hwp"), b"other document identity fixture").unwrap();
    let document = fs::canonicalize(directory.join("공유 문서.hwp")).unwrap();
    for (name, state) in [
        ("회계", document_state(percent(125), 125.5)),
        ("총무", document_state(ViewPreferences::ActualSize, 900.0)),
    ] {
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() else {
            panic!("workspace must be created");
        };
        let WorkspaceChange::ThreadCreated(thread) = workspaces.apply(WorkspaceCommand::CreateThread { workspace, title: name }).unwrap() else {
            panic!("chat must be created");
        };
        workspaces.apply(WorkspaceCommand::AppendMessage { workspace, thread, role: MessageRole::User, text: name }).unwrap();
        let store = ViewPreferencesStore::open_document(&directory, workspace, &document).unwrap();
        let initial = store.load().unwrap();
        assert!(matches!(store.save_document_state(&startup_revision, state), Err(ViewPreferencesError::Conflict)));
        store.save_document_state(&initial, state).unwrap();
        assert!(matches!(store.save(&initial, percent(200)), Err(ViewPreferencesError::Conflict)));
    }
    drop(workspaces);
    drop(startup);
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", "view_preferences::tests::document_views_follow_workspace_and_document_after_restart"])
        .env(PROFILE, &directory).output().unwrap();
    assert!(output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
}

#[test]
fn document_state_round_trips_scroll_and_directed_body_selection() {
    use crate::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};

    let profile = tempfile::tempdir().unwrap();
    let other_profile = tempfile::tempdir().unwrap();
    let mut workspaces = WorkspaceStore::open(profile.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
        WorkspaceCommand::CreateWorkspace { name: "원본" },
    ).unwrap() else {
        panic!("workspace must be created");
    };
    let path = profile.path().join("문서.hwp");
    let first = Paragraph { section: 0, index: 0 };
    let last = Paragraph { section: 0, index: 2 };
    let text = format!("첫 줄…{}끝", "한글".repeat(1024));
    fs::write(&path, text.as_bytes()).unwrap();
    let path = fs::canonicalize(path).unwrap();
    let fingerprint = DocumentContentFingerprint::of(&fs::read(&path).unwrap());
    let paragraphs = |paragraph| match paragraph {
        p if p == first => Some("첫째"),
        p if p == last => Some(text.as_str()),
        _ => None,
    };
    let anchor = TextPosition { paragraph: last, byte: text.len() };
    let focus = TextPosition { paragraph: first, byte: "첫".len() };
    let selection = StoredBodySelection::capture(fingerprint, anchor, focus, paragraphs).unwrap();
    let caret = StoredBodySelection::capture(fingerprint, focus, focus, paragraphs).unwrap();
    assert_eq!(caret.restore(fingerprint, paragraphs).unwrap(), (focus, focus));
    let leading = TextPosition { byte: "첫".len(), ..anchor };
    let leading_caret = StoredBodySelection::capture(fingerprint, leading, leading, paragraphs).unwrap();
    assert!(matches!(leading_caret.restore(fingerprint, |_| Some("첫 줄…")), Err(ViewPreferencesError::InvalidBodyPosition)));
    for endpoint in [TextPosition { byte: 1, ..anchor }, TextPosition { byte: text.len() + 1, ..anchor }] {
        assert!(matches!(StoredBodySelection::capture(fingerprint, endpoint, focus, paragraphs),
            Err(ViewPreferencesError::InvalidBodyPosition)));
    }
    assert!(matches!(selection.restore(fingerprint, |_| Some("첫 줄…")), Err(ViewPreferencesError::InvalidBodyPosition)));
    assert!(matches!(StoredBodySelection::capture(
        fingerprint, TextPosition { byte: usize::MAX, ..anchor }, focus, paragraphs,
    ), Err(ViewPreferencesError::InvalidBodyPosition)));
    for value in [-1.0, f32::INFINITY, f32::NAN] {
        assert!(matches!(DocumentScroll::new(value, 0.0), Err(ViewPreferencesError::InvalidScroll)));
    }

    let store = ViewPreferencesStore::open_document(profile.path(), workspace, &path).unwrap();
    let old = store.save(&store.load().unwrap(), percent(150)).unwrap();
    assert_eq!(old.document_state().unwrap().selection, None);
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&fs::read(&store.target).unwrap()).unwrap()["schema"], 1);
    let state = DocumentViewState {
        view: percent(150),
        scroll: Some(DocumentScroll::new(81.25, 1400.5).unwrap()),
        selection: Some(selection),
    };
    let startup = ViewPreferencesStore::open(profile.path()).unwrap();
    assert!(matches!(startup.save_document_state(&startup.load().unwrap(), state), Err(ViewPreferencesError::InvalidEntry)));
    store.save_document_state(&old, state).unwrap();
    assert!(matches!(store.save(&old, percent(100)), Err(ViewPreferencesError::Conflict)));
    let foreign = ViewPreferencesStore::open_document(other_profile.path(), workspace, &path).unwrap();
    assert!(matches!(foreign.save_document_state(&store.load().unwrap(), state), Err(ViewPreferencesError::Conflict)));
    assert_eq!(foreign.load().unwrap().document_state(), None);
    let target = store.target.clone();
    drop(store);

    let store = ViewPreferencesStore::open_document(profile.path(), workspace, &path).unwrap();
    let restored = store.load().unwrap();
    assert_eq!(restored.document_state(), Some(state));
    assert_eq!(state.scroll.unwrap().clamped(DocumentScroll::new(100.0, 900.0).unwrap()), (81.25, 900.0));
    assert_eq!(restored.document_state().unwrap().selection.unwrap().restore(fingerprint, paragraphs).unwrap(), (anchor, focus));
    fs::write(&path, format!("{text}\n")).unwrap();
    let changed = DocumentContentFingerprint::of(&fs::read(&path).unwrap());
    assert!(matches!(selection.restore(changed, |_| panic!("changed selection must never read a position")),
        Err(ViewPreferencesError::DocumentChanged)));
    let updated = store.save(&restored, percent(200)).unwrap();
    assert_eq!(updated.document_state(), Some(DocumentViewState { view: percent(200), ..state }));

    let bytes = fs::read(&target).unwrap();
    assert!(bytes.len() < MAX_DOCUMENT_BYTES as usize);
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()["schema"], 2);
    assert!(!String::from_utf8(bytes.clone()).unwrap().contains("첫 줄…"));
    let mut corrupt: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    corrupt["state"]["scroll"] = serde_json::json!([10.0, -1.0]);
    let corrupt = serde_json::to_vec(&corrupt).unwrap();
    fs::write(&target, &corrupt).unwrap();
    assert!(matches!(store.load(), Err(ViewPreferencesError::CorruptSnapshot)));
    assert!(matches!(store.save_document_state(&updated, state), Err(ViewPreferencesError::CorruptSnapshot)));
    assert_eq!(fs::read(&target).unwrap(), corrupt);
    let mut corrupt: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    corrupt["state"]["selection"]["anchor"]["paragraph_bytes"] = serde_json::json!(1);
    let corrupt = serde_json::to_vec(&corrupt).unwrap();
    fs::write(&target, &corrupt).unwrap();
    assert!(matches!(store.load(), Err(ViewPreferencesError::CorruptSnapshot)));
    assert!(matches!(store.save_document_state(&updated, state), Err(ViewPreferencesError::CorruptSnapshot)));
    assert_eq!(fs::read(&target).unwrap(), corrupt);
    let mut oversized = bytes;
    oversized.resize(MAX_DOCUMENT_BYTES as usize + 1, b' ');
    fs::write(&target, &oversized).unwrap();
    assert!(matches!(store.load(), Err(ViewPreferencesError::TooLarge)));
    assert!(matches!(store.save_document_state(&updated, state), Err(ViewPreferencesError::TooLarge)));
    assert_eq!(fs::read(&target).unwrap(), oversized);
    assert_eq!(startup.load().unwrap().value(), None);
    assert_eq!(foreign.load().unwrap().document_state(), None);
}

#[test]
fn cell_state_checks_owner_path_bytes_and_profile_before_restoring() {
    use crate::TableAddress;
    use crate::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};

    struct FixtureTable {
        path: CellTablePath,
        text: &'static str,
    }
    impl CellViewResolver for FixtureTable {
        fn contains_cell(&self, table: &CellTablePath, cell: CellCoordinate) -> bool {
            *table == self.path && cell.row < 2 && cell.column < 3
        }
        fn cell_paragraph(&self, table: &CellTablePath, cell: CellCoordinate, paragraph: u32) -> Option<&str> {
            (self.contains_cell(table, cell) && paragraph == 0).then_some(self.text)
        }
    }

    let profile = tempfile::tempdir().unwrap();
    let other_profile = tempfile::tempdir().unwrap();
    let mut workspaces = WorkspaceStore::open(profile.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
        WorkspaceCommand::CreateWorkspace { name: "표 검토" },
    ).unwrap() else { panic!("workspace must be created"); };
    let original = "합성 파일: 표 안에 중첩된 셀…".as_bytes();
    let first = profile.path().join("표.hwp");
    let second = profile.path().join("복사본.hwp");
    fs::write(&first, original).unwrap();
    fs::write(&second, original).unwrap();
    let first = fs::canonicalize(first).unwrap();
    let second = fs::canonicalize(second).unwrap();
    let store = ViewPreferencesStore::open_document(profile.path(), workspace, &first).unwrap();
    let other = ViewPreferencesStore::open_document(profile.path(), workspace, &second).unwrap();
    let foreign = ViewPreferencesStore::open_document(other_profile.path(), workspace, &first).unwrap();
    let fingerprint = store.cell_document_fingerprint(&fs::read(&first).unwrap()).unwrap();
    let root = TableAddress { anchor: Paragraph { section: 1, index: 2 }, control: 3 };
    let first_cell = CellCoordinate { row: 0, column: 0 };
    let last_cell = CellCoordinate { row: 1, column: 2 };
    let owner = NestedTableOwner { cell: last_cell, paragraph: 1, control: 2 };
    let path = CellTablePath::new(root, &[owner, NestedTableOwner { cell: first_cell, ..owner }]).unwrap();
    let resolver = FixtureTable { path: path.clone(), text: "한글…" };
    let caret = CellViewLocation::Caret { cell: last_cell, paragraph: 0, byte: 3 };
    let selected = StoredCellSelection::capture(fingerprint, path.clone(), caret, &resolver).unwrap();
    assert_eq!(selected.restore(fingerprint, &resolver).unwrap(), (&path, caret));
    assert!(matches!(CellTablePath::new(root, &[owner; 9]), Err(ViewPreferencesError::InvalidCellPath)));
    let wrong_owner = CellTablePath::new(root, &[NestedTableOwner { control: 99, ..owner }]).unwrap();
    let wrong_model = FixtureTable { path: wrong_owner, text: resolver.text };
    assert!(matches!(selected.restore(fingerprint, &wrong_model), Err(ViewPreferencesError::InvalidCellPath)));
    for invalid in [
        CellViewLocation::Caret { cell: last_cell, paragraph: 0, byte: 1 },
        CellViewLocation::Caret { cell: last_cell, paragraph: 99, byte: 3 },
        CellViewLocation::Block { anchor: first_cell, focus: CellCoordinate { row: 2, column: 2 } },
    ] {
        assert!(matches!(StoredCellSelection::capture(fingerprint, path.clone(), invalid, &resolver),
            Err(ViewPreferencesError::InvalidCellPath)));
    }
    let root_resolver = FixtureTable { path: CellTablePath::new(root, &[]).unwrap(), text: resolver.text };
    let root_caret = crate::CellTextPosition {
        paragraph: crate::CellParagraph { table: root, row: 1, column: 2, paragraph: 0 },
        byte: 3,
    };
    let root_selection = StoredCellSelection::capture_root_caret(fingerprint, root_caret, &root_resolver).unwrap();
    assert_eq!(root_selection.restore(fingerprint, &root_resolver).unwrap(), (&root_resolver.path, caret));

    let initial = store.load().unwrap();
    let revision = store.save_document_cell_state(&initial, percent(150), None, selected.clone()).unwrap();
    let block = CellViewLocation::Block { anchor: last_cell, focus: first_cell };
    let stored_block = StoredCellSelection::capture(fingerprint, path.clone(), block, &resolver).unwrap();
    assert!(matches!(store.save_document_cell_state(&initial, percent(150), None, stored_block.clone()),
        Err(ViewPreferencesError::Conflict)));
    store.save_document_cell_state(&revision, percent(150), None, stored_block.clone()).unwrap();
    let reopened = ViewPreferencesStore::open_document(profile.path(), workspace, &first).unwrap();
    let loaded = reopened.load().unwrap();
    assert_eq!(loaded.cell_selection().unwrap().restore(fingerprint, &resolver).unwrap(), (&path, block));
    assert_eq!(loaded.document_state().unwrap().selection, None);
    let saved = fs::read(&store.target).unwrap();
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&saved).unwrap()["schema"], CELL_STATE_SCHEMA);

    for isolated in [&other, &foreign] {
        let blank = isolated.load().unwrap();
        assert_eq!(blank.cell_selection(), None);
        assert!(matches!(stored_block.restore(isolated.cell_document_fingerprint(original).unwrap(), &resolver),
            Err(ViewPreferencesError::DocumentChanged)));
        assert!(matches!(isolated.save_document_cell_state(&blank, percent(150), None, stored_block.clone()),
            Err(ViewPreferencesError::Conflict)));
        assert!(!isolated.target.exists());
    }
    let stale = store.cell_document_fingerprint(b"previous version").unwrap();
    assert!(matches!(stored_block.restore(stale, &resolver), Err(ViewPreferencesError::DocumentChanged)));
    assert_eq!(fs::read(&first).unwrap(), original);
    assert_eq!(fs::read(&second).unwrap(), original);
    assert_eq!(fs::read(&store.target).unwrap(), saved);
    fs::write(&other.target, &saved).unwrap();
    assert!(matches!(other.load(), Err(ViewPreferencesError::Conflict)));
    assert_eq!(fs::read(&other.target).unwrap(), saved);
    let zoomed = reopened.save(&loaded, percent(100)).unwrap();
    assert_eq!(zoomed.cell_selection(), Some(&stored_block));
    let cleared = reopened.save_document_state(&zoomed, zoomed.document_state().unwrap()).unwrap();
    assert_eq!(cleared.cell_selection(), None);

    let mut corrupt: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    corrupt["cell_selection"]["table"]["owners"] = serde_json::to_value([owner; 9]).unwrap();
    let corrupt = serde_json::to_vec(&corrupt).unwrap();
    fs::write(&store.target, &corrupt).unwrap();
    assert!(matches!(store.load(), Err(ViewPreferencesError::CorruptSnapshot)));
    assert!(matches!(store.save(&loaded, percent(100)), Err(ViewPreferencesError::CorruptSnapshot)));
    assert_eq!(fs::read(&store.target).unwrap(), corrupt);
    assert_eq!(fs::read(&first).unwrap(), original);
}

#[test]
fn real_nested_cell_paths_restore_in_hwp_and_hwpx() {
    use crate::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};
    use crate::{CellParagraph, CellTextRange, DocumentError, DocumentFormat, ReplaceCellText};

    const HWPX: &[u8] = include_bytes!("../tests/fixtures/nested-cell-state.hwpx");
    let mut editor = crate::open();
    let source = editor.open_document(HWPX).unwrap();
    let hwp = editor.encode_document(source, DocumentFormat::Hwp).unwrap();
    editor.close_document(source).unwrap();

    let profile = tempfile::tempdir().unwrap();
    let mut workspaces = WorkspaceStore::open(profile.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
        WorkspaceCommand::CreateWorkspace { name: "중첩 표 실제 문서" },
    ).unwrap() else { panic!("workspace must be created"); };
    for (name, bytes, format) in [
        ("중첩.hwp", hwp.as_slice(), DocumentFormat::Hwp),
        ("중첩.hwpx", HWPX, DocumentFormat::Hwpx),
    ] {
        let path = profile.path().join(name);
        fs::write(&path, bytes).unwrap();
        let path = fs::canonicalize(path).unwrap();
        let version = editor.open_file(path.clone()).unwrap();
        let root = (0..8).find_map(|index| {
            editor.tables(version, Paragraph { section: 0, index }).ok()?.into_iter().next()
        }).expect("outer table");
        let owners = [
            NestedTableOwner { cell: CellCoordinate { row: 0, column: 1 }, paragraph: 0, control: 0 },
            NestedTableOwner { cell: CellCoordinate { row: 1, column: 0 }, paragraph: 0, control: 0 },
        ];
        let table = CellTablePath::new(root, &owners).unwrap();
        let anchor = CellCoordinate { row: 1, column: 1 };
        let focus = CellCoordinate { row: 0, column: 0 };
        let store = ViewPreferencesStore::open_document(profile.path(), workspace, &path).unwrap();
        let fingerprint = store.cell_document_fingerprint(bytes).unwrap();
        let original = editor.encode_document(version, format).unwrap();
        {
            let resolver = editor.cell_view_resolver(version).unwrap();
            assert_eq!(resolver.cell_paragraph(&table, focus, 0), Some("중첩 셀🙂"), "{name}");
            let caret = CellViewLocation::Caret { cell: focus, paragraph: 0, byte: "중첩 셀🙂".len() as u32 };
            let block = CellViewLocation::Block { anchor, focus };
            for location in [caret, block] {
                let selection = StoredCellSelection::capture(fingerprint, table.clone(), location, &resolver).unwrap();
                store.save_document_cell_state(&store.load().unwrap(), percent(125), None, selection).unwrap();
                let reopened = ViewPreferencesStore::open_document(profile.path(), workspace, &path).unwrap();
                assert_eq!(reopened.load().unwrap().cell_selection().unwrap().restore(fingerprint, &resolver).unwrap(),
                    (&table, location));
            }
            for owner in [
                NestedTableOwner { control: 99, ..owners[1] },
                NestedTableOwner { paragraph: 99, ..owners[1] },
                NestedTableOwner { cell: CellCoordinate { row: 0, column: 2 }, ..owners[1] },
                NestedTableOwner { cell: focus, ..owners[1] },
            ] {
                let fake = CellTablePath::new(root, &[owners[0], owner]).unwrap();
                assert!(matches!(StoredCellSelection::capture(fingerprint, fake, caret, &resolver),
                    Err(ViewPreferencesError::InvalidCellPath)), "{name}: {owner:?}");
            }
        }
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(editor.encode_document(version, format).unwrap(), original);
        let saved = fs::read(&store.target).unwrap();
        let selected = store.load().unwrap();
        let edit = editor.replace_cell_text(ReplaceCellText {
            version,
            range: CellTextRange { paragraph: CellParagraph { table: root, row: 0, column: 0, paragraph: 0 }, bytes: 0..0 },
            replacement: "수정 ",
        }).unwrap();
        assert!(matches!(editor.cell_view_resolver(version), Err(DocumentError::StaleVersion)));
        let changed_path = profile.path().join(format!("changed-{name}"));
        fs::write(&changed_path, editor.encode_document(edit.version, format).unwrap()).unwrap();
        let changed = fs::read(changed_path).unwrap();
        assert_ne!(bytes, changed);
        let changed_version = editor.open_document(&changed).unwrap();
        let changed_resolver = editor.cell_view_resolver(changed_version).unwrap();
        assert_eq!(changed_resolver.cell_paragraph(&table, focus, 0), Some("중첩 셀🙂"));
        assert!(matches!(selected.cell_selection().unwrap().restore(
            store.cell_document_fingerprint(&changed).unwrap(), &changed_resolver,
        ), Err(ViewPreferencesError::DocumentChanged)));
        assert_eq!(fs::read(&store.target).unwrap(), saved);
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn a_separate_process_saves_and_an_older_generation_cannot_overwrite_it() {
    let scratch = tempfile::tempdir().unwrap();
    fs::write(scratch.path().join(CHILD_MARKER), CHILD_MARKER_BYTES).unwrap();
    let store = ViewPreferencesStore::open(scratch.path()).unwrap();
    let stale = store.save(&store.load().unwrap(), ViewPreferences::FitPage).unwrap();
    use crate::workspaces::{WorkspaceCommand, WorkspaceStore};
    let mut workspaces = WorkspaceStore::open(scratch.path()).unwrap();
    for name in ["업무 A", "업무 B"] {
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap();
    }
    let [workspace_a, workspace_b] = workspaces.state().workspaces() else { panic!("expected two workspaces") };
    let source = scratch.path().join("synthetic.hwp");
    fs::write(&source, b"synthetic original").unwrap();
    let source = fs::canonicalize(source).unwrap();
    let primary = ViewPreferencesStore::open_document(scratch.path(), workspace_a.id(), &source).unwrap();
    let neighbor = ViewPreferencesStore::open_document(scratch.path(), workspace_b.id(), &source).unwrap();
    let stale_document = primary.save(&primary.load().unwrap(), percent(125)).unwrap();
    neighbor.save(&neighbor.load().unwrap(), percent(175)).unwrap();
    let neighbor_bytes = fs::read(&neighbor.target).unwrap();
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--exact", "view_preferences::tests::write_from_fixture_process", "--ignored"])
        .env(CHILD_ROOT, scratch.path()).spawn().unwrap();
    let end = Instant::now() + Duration::from_secs(40);
    let status = loop {
        if let Ok(Some(status)) = child.try_wait() {
            break status;
        }
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            panic!("view preference fixture process did not exit");
        }
        thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success());
    let reopened = ViewPreferencesStore::open(scratch.path()).unwrap().load().unwrap();
    assert_eq!(reopened.value(), Some(ViewPreferences::FitPage));
    assert_ne!(reopened.bytes, stale.bytes);
    let target = scratch.path().join(SNAPSHOT_FILE);
    let original = fs::read(&target).unwrap();
    assert!(matches!(store.save(&stale, ViewPreferences::ActualSize), Err(ViewPreferencesError::Conflict)));
    assert_eq!(fs::read(&target).unwrap(), original);
    assert!(matches!(store.import_startup_view(&stale, &store.export_startup_view().unwrap()), Err(ViewPreferencesError::Conflict)));
    assert_eq!(fs::read(&target).unwrap(), original);
    let latest = primary.load().unwrap();
    assert_eq!(latest.value(), Some(percent(200)));
    let current_document = fs::read(&primary.target).unwrap();
    assert!(matches!(primary.save(&stale_document, percent(225)), Err(ViewPreferencesError::Conflict)));
    let denied = OpenOptions::new().read(true).share_mode(SHARE_READ | SHARE_WRITE).open(&primary.target).unwrap();
    assert!(matches!(primary.save(&latest, percent(225)), Err(ViewPreferencesError::Io(_))));
    assert_eq!(fs::read(&primary.target).unwrap(), current_document);
    drop(denied);
    let mut future: serde_json::Value = serde_json::from_slice(&current_document).unwrap();
    future["schema"] = 1000.into();
    let future = serde_json::to_vec(&future).unwrap();
    fs::write(&primary.target, &future).unwrap();
    assert!(matches!(primary.save(&latest, percent(225)), Err(ViewPreferencesError::UnsupportedSchema(1000))));
    assert_eq!(fs::read(&primary.target).unwrap(), future);
    assert_eq!(fs::read(&neighbor.target).unwrap(), neighbor_bytes);
    assert_eq!(fs::read(&source).unwrap(), b"synthetic original");
    assert_eq!(store.save(&reopened, ViewPreferences::ActualSize).unwrap().value(), Some(ViewPreferences::ActualSize));
}

#[test]
#[ignore = "launched by the owning synthetic subprocess test"]
fn write_from_fixture_process() {
    let Some(directory) = env::var_os(CHILD_ROOT).map(PathBuf::from) else { return };
    assert_eq!(fs::read(directory.join(CHILD_MARKER)).unwrap(), CHILD_MARKER_BYTES);
    let store = ViewPreferencesStore::open(&directory).unwrap();
    let first = store.load().unwrap();
    assert_eq!(first.value(), Some(ViewPreferences::FitPage));
    let second = store.save(&first, percent(200)).unwrap();
    store.save(&second, ViewPreferences::FitPage).unwrap();
    let workspaces = crate::workspaces::WorkspaceStore::open(&directory).unwrap();
    let owner = workspaces.state().workspaces()[0].id();
    let source = fs::canonicalize(directory.join("synthetic.hwp")).unwrap();
    let view = ViewPreferencesStore::open_document(&directory, owner, &source).unwrap();
    view.save(&view.load().unwrap(), percent(200)).unwrap();
}

#[cfg(feature = "workspace-reparse-tests")]
#[test]
#[ignore = "creates Windows junctions only in the temporary profile fixture"]
fn reparse_directory_snapshot_and_gate_keep_external_bytes_unchanged() {
    use ViewPreferencesError as Error;

    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    let moved = scratch.path().join("moved");
    let outside = scratch.path().join("outside");
    fs::create_dir(&profile).unwrap();
    fs::create_dir(&outside).unwrap();
    let marker = outside.join("leave-intact.txt");
    fs::write(&marker, b"untouched fixture").unwrap();
    let store = ViewPreferencesStore::open(&profile).unwrap();
    let missing = store.load().unwrap();
    let saved = store.save(&missing, percent(170)).unwrap();
    let original = fs::read(profile.join(SNAPSHOT_FILE)).unwrap();

    fs::rename(&profile, &moved).unwrap();
    junction(&profile, &outside);
    assert!(matches!(ViewPreferencesStore::open(&profile), Err(Error::InvalidDirectory)));
    assert!(matches!(store.load(), Err(Error::InvalidDirectory)));
    assert!(matches!(store.save(&saved, percent(125)), Err(Error::InvalidDirectory)));
    assert_eq!(fs::read(moved.join(SNAPSHOT_FILE)).unwrap(), original);
    fs::remove_dir(&profile).unwrap();
    fs::rename(&moved, &profile).unwrap();
    assert_eq!(store.load().unwrap().value(), Some(percent(170)));

    let target = profile.join(SNAPSHOT_FILE);
    fs::remove_file(&target).unwrap();
    junction(&target, &outside);
    assert!(matches!(store.load(), Err(Error::InvalidEntry)));
    assert!(matches!(store.save(&missing, percent(250)), Err(Error::InvalidEntry)));
    assert_ne!(fs::symlink_metadata(&target).unwrap().file_attributes() & REPARSE_POINT, 0);
    fs::remove_dir(&target).unwrap();

    let gate = profile.join(LOCK_FILE);
    fs::remove_file(&gate).unwrap();
    junction(&gate, &outside);
    assert!(store.save(&missing, percent(250)).is_err());
    assert_ne!(fs::symlink_metadata(&gate).unwrap().file_attributes() & REPARSE_POINT, 0);
    assert!(!target.exists());
    fs::remove_dir(&gate).unwrap();
    assert_eq!(fs::read(&marker).unwrap(), b"untouched fixture");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
}

#[cfg(feature = "workspace-reparse-tests")]
fn junction(link: &Path, target: &Path) {
    let result = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference = 'Stop'; New-Item -ItemType Junction -Path $env:JUEONY_TEST_VIEW_LINK -Target $env:JUEONY_TEST_VIEW_TARGET | Out-Null"])
        .env("JUEONY_TEST_VIEW_LINK", link)
        .env("JUEONY_TEST_VIEW_TARGET", target)
        .output().unwrap();
    assert!(result.status.success(), "junction fixture: {}", String::from_utf8_lossy(&result.stderr));
}
