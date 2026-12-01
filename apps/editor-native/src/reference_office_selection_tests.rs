use super::*;
use jueony_editor_native::{model_runtime::ModelSelection, workspaces::{WorkspaceChange, WorkspaceCommand}};

#[test]
fn mixed_reference_service_restart_rebuilds_only_selected_available_sources() {
    use std::{fs, fs::{FileTimes, OpenOptions}, process::Command, time::{Duration, Instant}};
    use jueony_editor_native::{Paragraph, TextPosition};

    const PROFILE: &str = "JUEONY_N035_MIXED_RESTART_PROFILE";
    const PHASE: &str = "JUEONY_N035_MIXED_RESTART_PHASE";
    const QUERY: &str = "MIXED-COLD-RESTART";
    const OLD: &str = "MIXED-COLD-RESTART OLD";
    const NEW: &str = "MIXED-COLD-RESTART NEW";

    fn wait(pending: &PendingSearch) -> Result<PreparedSearch, String> {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(result) = pending.try_finish() { return result; }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    let search = |profile: &Path, expected_native: usize, expected_cell: &str| {
        let mut store = WorkspaceStore::open(profile).unwrap();
        let state = store.state();
        let workspace = state.active_workspace().unwrap();
        let revision = state.revision();
        let scope = state.workspace(workspace).unwrap();
        assert_eq!(scope.name(), "합성 세 자료");
        let [folder] = scope.linked_folders() else { panic!("expected one authorized folder") };
        let folder = folder.id();
        let selected = ["keep.hwp", "remove.hwpx"].map(|name| FolderRelativePath::parse(Path::new(name)).unwrap());
        let workbook = FolderRelativePath::parse(Path::new("update.xlsx")).unwrap();
        // A fresh application search starts from a new set of slots and no workbook cache.
        let native = native::NativeSources::new(&store, workspace, revision, folder, selected.to_vec()).unwrap();
        assert_eq!(native.decoded_count(), 0);
        let requested = selected.clone();
        let start = PendingSearch::start_with_excel(native, 1, QUERY.into(), false, None,
            move |store, owner, root, path| {
                assert_eq!((owner, root), (workspace, folder));
                assert!(requested.contains(path), "read outside explicit selection");
                store.read_linked_original_snapshot(owner, root, path)
            }, Some(MixedSearch { paths: vec![workbook.clone()], cached: None })).unwrap();
        let mut prepared = wait(&start).unwrap();
        let mixed = prepared.mixed.take().unwrap();
        let (native, hits, holds) = prepared.confirm(&mut store, 1).unwrap();
        assert_eq!(native.decoded_count(), expected_native);
        let names = hits.citations.iter().map(|hit| native.read(hit).unwrap().0).collect::<Vec<_>>();
        assert_eq!(names.as_slice(), &["keep.hwp", "remove.hwpx"][..expected_native]);
        assert_eq!(mixed.sources.documents.len(), 1);
        let [(row, SearchCitation::Office(hit))] = mixed.rows.as_slice() else { panic!("one workbook cell") };
        assert!(row.starts_with("update.xlsx · 현행!C1"), "{row}");
        drop(holds);
        let OriginalBinding::Excel(original) = mixed.sources.bind_original(&mut store, hit).unwrap()
        else { panic!("Excel original") };
        assert_eq!(original.open(&mut store).unwrap(), expected_cell);
        assert_eq!(store.state().revision(), revision);
        println!("fresh search: {} native decodes + 1 workbook attachment; {expected_cell}", native.decoded_count());

        let pending = PendingSearch::start_with_excel(native, 2, QUERY.into(), false, None,
            WorkspaceStore::read_linked_original_snapshot,
            Some(MixedSearch { paths: vec![workbook], cached: Some(mixed.sources) })).unwrap();
        let mut repeated = wait(&pending).unwrap();
        let cached = repeated.mixed.take().unwrap();
        let (native, repeated_hits, _) = repeated.confirm(&mut store, 2).unwrap();
        assert_eq!(native.decoded_count(), expected_native);
        assert!(hits.citations == repeated_hits.citations);
        assert!(cached.rows == mixed.rows);
        println!("same-session repeat: 0 additional native decodes; workbook cache retained");
    };

    if let Some(profile) = std::env::var_os(PROFILE) {
        match std::env::var(PHASE).as_deref() {
            Ok("initial") => search(Path::new(&profile), 2, OLD),
            Ok("reopened") => search(Path::new(&profile), 1, NEW),
            _ => panic!("expected a synthetic child phase"),
        }
        return;
    }

    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    let linked = scratch.path().join("linked");
    fs::create_dir(&profile).unwrap();
    fs::create_dir(&linked).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(other) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap()
    else { panic!("other workspace") };
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 세 자료" }).unwrap()
    else { panic!("workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let doc = editor.paste_body(blank, at, at, QUERY).unwrap().version;
    let retained = editor.encode_document(doc, DocumentFormat::Hwp).unwrap();
    fs::write(linked.join("keep.hwp"), &retained).unwrap();
    fs::write(linked.join("remove.hwpx"), editor.encode_document(doc, DocumentFormat::Hwpx).unwrap()).unwrap();
    fs::write(linked.join("unselected.hwp"), &retained).unwrap();
    let workbook = linked.join("update.xlsx");
    let make = |text| date_fixture::fixture_with_text("worksheets/current.xml", "이전", "100", text);
    let mut old = make(OLD);
    let mut new = make(NEW);
    let size = old.len().max(new.len());
    old.resize(size, 0);
    new.resize(size, 0);
    fs::write(&workbook, &old).unwrap();
    let registry = fs::read(profile.join("workspaces.json")).unwrap();
    drop(store);
    let run_child = |phase, expected| {
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["mixed_reference_service_restart_rebuilds_only_selected_available_sources", "--nocapture", "--test-threads=1"])
            .env(PROFILE, &profile).env(PHASE, phase).output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{stdout}\n{}", String::from_utf8_lossy(&output.stderr));
        assert!(stdout.contains(expected), "{stdout}");
        assert!(stdout.contains("same-session repeat: 0 additional native decodes"), "{stdout}");
        println!("{stdout}");
    };
    run_child("initial", "fresh search: 2 native decodes + 1 workbook attachment; MIXED-COLD-RESTART OLD");

    let before = fs::metadata(&workbook).unwrap().modified().unwrap();
    fs::write(&workbook, &new).unwrap();
    OpenOptions::new().write(true).open(&workbook).unwrap().set_times(FileTimes::new().set_modified(before)).unwrap();
    let info = fs::metadata(&workbook).unwrap();
    assert_eq!((info.len(), info.modified().unwrap()), (size as u64, before));
    fs::remove_file(linked.join("remove.hwpx")).unwrap();
    run_child("reopened", "fresh search: 1 native decodes + 1 workbook attachment; MIXED-COLD-RESTART NEW");
    assert_eq!(fs::read(profile.join("workspaces.json")).unwrap(), registry);
    assert_eq!(fs::read(linked.join("keep.hwp")).unwrap(), retained);
    assert_eq!(fs::read(&workbook).unwrap(), new);

    let mut store = WorkspaceStore::open(&profile).unwrap();
    store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
    let selected = FolderRelativePath::parse(Path::new("keep.hwp")).unwrap();
    let inactive = native::NativeSources::new(&store, workspace, store.state().revision(), folder, vec![selected.clone()]).unwrap();
    let reads = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let reader_reads = reads.clone();
    let rejected = PendingSearch::start(inactive, 1, QUERY.into(), false, None,
        move |store, owner, root, path| {
            reader_reads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            store.read_linked_original_snapshot(owner, root, path)
        }).unwrap();
    assert!(wait(&rejected).is_err());
    assert_eq!(reads.load(std::sync::atomic::Ordering::Relaxed), 0);
    store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    store.detach_folder(workspace, folder).unwrap();
    drop(store);
    let store = WorkspaceStore::open(&profile).unwrap();
    assert!(store.read_linked_original_snapshot(workspace, folder, &selected).is_err());
    assert!(store.state().workspace(workspace).unwrap().linked_folders().is_empty());
    assert_eq!(fs::read(linked.join("keep.hwp")).unwrap(), retained);
}

#[path = "../tests/support/word_fixture.rs"]
mod word_fixture;
#[path = "../tests/support/office_ranking_corpus.rs"]
mod corpus;
#[path = "../tests/support/excel_fixture.rs"]
mod date_fixture;

#[test]
fn mixed_auto_refresh_reindexes_only_changed_workbook_and_expires_old_results() {
    use std::time::{Duration, Instant};
    use jueony_editor_native::{Paragraph, TextPosition};
    fn wait_for<T>(read: impl Fn() -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(result) = read() { return result; }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    let profile = scratch.path().join("profile");
    std::fs::create_dir(&linked).unwrap();
    std::fs::create_dir(&profile).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 혼합 자동 검색" }).unwrap()
    else { panic!("workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let revision = store.state().revision();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let document = editor.paste_body(blank, at, at, "합성 48000").unwrap().version;
    let mut native_paths = Vec::new();
    for (name, format) in [("same.hwp", DocumentFormat::Hwp), ("same.hwpx", DocumentFormat::Hwpx)] {
        std::fs::write(linked.join(name), editor.encode_document(document, format).unwrap()).unwrap();
        native_paths.push(FolderRelativePath::parse(Path::new(name)).unwrap());
    }
    let path = FolderRelativePath::parse(Path::new("same.xlsx")).unwrap();
    let workbook = linked.join(path.as_path());
    let fixture = |text| date_fixture::fixture_with_text("worksheets/current.xml", "이전", "100", text);
    let initial = fixture("이전 48000");
    let changed = fixture("갱신 48000");
    std::fs::write(&workbook, &initial).unwrap();
    let native = native::NativeSources::new(&store, workspace, revision, folder, native_paths.clone()).unwrap();
    let (entered, reading) = std::sync::mpsc::sync_channel(0);
    let (release, stalled) = std::sync::mpsc::sync_channel(0);
    let prior = PendingSearch::start_with_excel(
        native::NativeSources::new(&store, workspace, revision, folder, native_paths).unwrap(),
        0, "48000".into(), false, None, move |store, owner, folder, path| {
            entered.send(()).unwrap();
            stalled.recv_timeout(Duration::from_secs(15)).unwrap();
            store.read_linked_original_snapshot(owner, folder, path)
        }, Some(MixedSearch { paths: vec![path.clone()], cached: None }),
    ).unwrap();
    reading.recv_timeout(Duration::from_secs(15)).unwrap();
    prior.cancel();
    release.send(()).unwrap();
    assert!(wait_for(|| prior.try_finish()).is_err());
    let manual = PendingSearch::start_with_excel(native, 1, "48000".into(), false, None,
        WorkspaceStore::read_linked_original_snapshot, Some(MixedSearch { paths: vec![path.clone()], cached: None })).unwrap();
    let mut prepared = wait_for(|| manual.try_finish()).unwrap();
    let mut mixed = prepared.mixed.take().unwrap();
    let (native, old_native, holds) = prepared.confirm(&mut store, 1).unwrap();
    assert_eq!(old_native.citations.len(), 2);
    let SearchCitation::Office(old_hit) = &mixed.rows[0].1 else { panic!("Excel hit") };
    let old_hit = old_hit.clone();
    let OriginalBinding::Excel(old_original) = mixed.sources.bind_original(&mut store, &old_hit).unwrap()
    else { panic!("Excel original") };
    drop(holds);
    std::fs::write(&workbook, &changed).unwrap();
    assert!(old_original.open(&mut store).is_err());
    let previous = mixed.sources.workbook_fingerprint().unwrap();
    assert!(matches!(mixed.sources.search_stable_workbook(&mut store, "48000", &path, previous, None),
        Err(TemporaryReferenceError::SourceChanged)));
    let observe = |native: &native::NativeSources, source: &Sources| {
        let stamp = FileStamp::from_fingerprint(source.workbook_fingerprint().unwrap());
        let (probe, indexed) = PendingProbe::start_with_workbook(native, Some((&path, stamp))).unwrap();
        (indexed, wait_for(|| probe.try_finish()).unwrap())
    };
    let (indexed, observed) = observe(&native, &mixed.sources);
    assert_eq!(&indexed[..2], &observed[..2]);
    assert_ne!(indexed[2], observed[2]);
    assert_eq!(observe(&native, &mixed.sources).1, observed);
    let auto = |native, cache, generation, stamp| PendingSearch::start_with_excel(
        native, generation, "48000".into(), false, Some(stamp),
        |_, _, _, _| panic!("automatic search must use the bounded reader"),
        Some(MixedSearch { paths: vec![path.clone()], cached: Some(cache) }),
    ).unwrap();
    let pending = auto(native, mixed.sources, 2, observed);
    let mut prepared = wait_for(|| pending.try_finish()).unwrap();
    let mixed = prepared.mixed.take().unwrap();
    let (native, new_native, holds) = prepared.confirm(&mut store, 2).unwrap();
    assert!(old_native.citations == new_native.citations);
    assert!(mixed.sources.preview(&mut store, &old_hit).is_err());
    let SearchCitation::Office(hit) = &mixed.rows[0].1 else { panic!("Excel hit") };
    let OriginalBinding::Excel(original) = mixed.sources.bind_original(&mut store, hit).unwrap()
    else { panic!("Excel original") };
    assert_eq!(original.open(&mut store).unwrap(), "갱신 48000");
    assert!(std::fs::write(&workbook, &initial).is_err());
    drop(holds);
    let parked = linked.join("parked.xlsx");
    std::fs::rename(&workbook, &parked).unwrap();
    assert!(observe(&native, &mixed.sources).1[2].is_none());
    std::fs::write(&workbook, &changed).unwrap();
    let (indexed, replacement) = observe(&native, &mixed.sources);
    assert_ne!(indexed[2], replacement[2]);
    assert_eq!(observe(&native, &mixed.sources).1, replacement);
    let pending = auto(native, mixed.sources, 3, replacement);
    let mut prepared = wait_for(|| pending.try_finish()).unwrap();
    let mixed = prepared.mixed.take().unwrap();
    let (native, _, holds) = prepared.confirm(&mut store, 3).unwrap();
    drop(holds);
    assert!(original.open(&mut store).is_err());
    let SearchCitation::Office(hit) = &mixed.rows[0].1 else { panic!("Excel hit") };
    let OriginalBinding::Excel(original) = mixed.sources.bind_original(&mut store, hit).unwrap()
    else { panic!("Excel original") };
    assert_eq!(original.open(&mut store).unwrap(), "갱신 48000");
    let bounded_paths = [linked.join("same.hwp"), linked.join("same.hwpx"), workbook.clone()];
    let originals = bounded_paths.each_ref().map(|path| std::fs::read(path).unwrap());
    for path in &bounded_paths {
        std::fs::OpenOptions::new().write(true).open(path).unwrap().set_len(22 * 1024 * 1024).unwrap();
    }
    let stamp = FileStamp::from_fingerprint(mixed.sources.workbook_fingerprint().unwrap());
    let (probe, _) = PendingProbe::start_with_workbook(&native, Some((&path, stamp))).unwrap();
    assert_eq!(wait_for(|| probe.try_finish()).unwrap_err(), LinkedFolderError::AutomaticReadBudgetExceeded.to_string());
    for (path, bytes) in bounded_paths.iter().zip(originals) {
        std::fs::write(path, bytes).unwrap();
    }
    let moved = scratch.path().join("moved");
    std::fs::create_dir(&moved).unwrap();
    std::fs::write(moved.join(path.as_path()), &changed).unwrap();
    let (_, latest) = observe(&native, &mixed.sources);
    let pending = auto(native, mixed.sources, 4, latest);
    let prepared = wait_for(|| pending.try_finish()).unwrap();
    store.relink_folder(workspace, revision, folder, &moved).unwrap();
    assert!(prepared.confirm(&mut store, 4).is_err());
    assert!(original.open(&mut store).is_err());
    assert_eq!(std::fs::read(&workbook).unwrap(), changed);
    store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
    assert!(original.open(&mut store).is_err());
    let forbidden = native::NativeSources::new(&store, workspace, store.state().revision(), folder,
        vec![FolderRelativePath::parse(Path::new("same.hwp")).unwrap()]).unwrap();
    let (probe, _) = PendingProbe::start_with_workbook(&forbidden, Some((&path, stamp))).unwrap();
    assert!(wait_for(|| probe.try_finish()).unwrap_err().contains("업무"));
}

#[test]
fn mixed_excel_callback_cost_sample() {
    use std::time::{Duration, Instant};
    use jueony_editor_native::{Paragraph, TextPosition};
    use windows::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, PostThreadMessageW, WM_APP};
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    let profile = scratch.path().join("profile");
    std::fs::create_dir(&linked).unwrap();
    std::fs::create_dir(&profile).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 성능" }).unwrap()
    else { panic!("workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let revision = store.state().revision();
    let bytes = date_fixture::repeated_cells(8_000);
    let paths: Vec<_> = (0..12).map(|index| {
        let name = format!("sample-{index}.xlsx");
        std::fs::write(linked.join(&name), &bytes).unwrap();
        FolderRelativePath::parse(Path::new(&name)).unwrap()
    }).collect();
    let started = std::time::Instant::now();
    let mut sources = Sources::attach(&mut store, folder, paths.clone(), None, revision).unwrap();
    eprintln!("Excel attach: {:?}; bytes/workbook: {}", started.elapsed(), bytes.len());
    for query in ["SYNTHETIC-008000", "NO MATCH", "SYNTHETIC-000002"] {
        let started = std::time::Instant::now();
        let (rows, _) = sources.search(&mut store, query, folder, None, revision).unwrap();
        assert_eq!(rows.len(), if query == "NO MATCH" { 0 } else { 12 });
        eprintln!("Excel completion callback {query}: {:?}", started.elapsed());
    }
    let native_name = FolderRelativePath::parse(Path::new("selected.hwpx")).unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let document = editor.paste_body(blank, at, at, "SYNTHETIC-008000").unwrap().version;
    std::fs::write(linked.join(native_name.as_path()), editor.encode_document(document, DocumentFormat::Hwpx).unwrap()).unwrap();
    let launch = |store: &WorkspaceStore, generation, query: &str, cached| {
        PendingSearch::start_with_excel(
            native::NativeSources::new(store, workspace, revision, folder, vec![native_name.clone()]).unwrap(),
            generation, query.to_owned(), false, None, WorkspaceStore::read_linked_original_snapshot,
            Some(MixedSearch { paths: paths.clone(), cached }),
        ).unwrap()
    };
    let mut cached = None;
    for (generation, query) in [(1, "SYNTHETIC-008000"), (2, "NO MATCH"), (3, "SYNTHETIC-000002")] {
        let started = Instant::now();
        let pending = launch(&store, generation, query, cached.take());
        let scheduled = started.elapsed();
        let mut message = MSG::default();
        let signal = WM_APP + 22;
        let mut samples = 0;
        let mut slowest = Duration::ZERO;
        let mut completion = loop {
            if let Some(result) = pending.try_finish() { break result.unwrap(); }
            assert!(started.elapsed() < Duration::from_secs(60));
            let tick = Instant::now();
            unsafe {
                let _ = PeekMessageW(&mut message, None, signal, signal, PM_REMOVE);
                PostThreadMessageW(GetCurrentThreadId(), signal, WPARAM(71), LPARAM(0)).unwrap();
                assert!(PeekMessageW(&mut message, None, signal, signal, PM_REMOVE).as_bool());
            }
            assert_eq!(message.wParam.0, 71);
            slowest = slowest.max(tick.elapsed());
            samples += 1;
            std::thread::sleep(Duration::from_millis(1));
        };
        let excel = completion.mixed.take().unwrap();
        let before_publish = Instant::now();
        let (_, native_hits, holds) = completion.confirm(&mut store, generation).unwrap();
        let publish_scope = before_publish.elapsed();
        assert_eq!(excel.rows.len(), if generation == 2 { 0 } else { 12 });
        assert_eq!(native_hits.citations.len(), if generation == 1 { 1 } else { 0 });
        assert!(samples > 0);
        let workbook = linked.join(paths[0].as_path());
        assert!(std::fs::rename(&workbook, workbook.with_extension("parked")).is_err());
        drop(holds);
        eprintln!("mixed worker {query}: total {:?}; enqueue {scheduled:?}; scope {publish_scope:?}; {samples} messages, max {slowest:?}", started.elapsed());
        cached = Some(excel.sources);
    }
    let checks = Cell::new(0);
    let cancelled = cached.as_mut().unwrap().search_checked(&mut store, "SYNTHETIC-008000",
        folder, None, revision, &|| {
            checks.set(checks.get() + 1);
            if checks.get() == 2 { Err(TemporaryReferenceError::WrongChat) } else { Ok(()) }
        });
    assert!(matches!(cancelled, Err(TemporaryReferenceError::WrongChat)));
    assert_eq!(checks.get(), 2);
    let workbook = linked.join(paths[0].as_path());
    std::fs::rename(&workbook, workbook.with_extension("parked")).unwrap();
    std::fs::write(&workbook, &bytes).unwrap();
    assert!(cached.as_ref().unwrap().hold_workbooks(&mut store, &|| Ok(()), &mut Vec::new()).is_err());

    let pending = launch(&store, 4, "SYNTHETIC-008000", None);
    let deadline = Instant::now() + Duration::from_secs(60);
    let completion = loop {
        if let Some(result) = pending.try_finish() { break result.unwrap(); }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    };
    store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap();
    assert!(completion.confirm(&mut store, 4).is_err());
    assert!(std::fs::rename(&workbook, workbook.with_extension("released")).is_ok());
}

#[test]
fn office_batch_rejects_duplicate_sources_and_duplicate_approved_citations() {
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    std::fs::write(linked.join("sample.docx"), word_fixture::package(word_fixture::XML)).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "중복 검증" }).unwrap()
    else { panic!("workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let revision = store.state().revision();
    let path = FolderRelativePath::parse(Path::new("sample.docx")).unwrap();
    assert!(matches!(Sources::attach(&mut store, folder, vec![path.clone(), path.clone()], None, revision),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::DuplicateCitation))));
    let sources = Sources::attach(&mut store, folder, vec![path], None, revision).unwrap();
    let (results, _) = sources.find(&mut store, "예산 & 😀").unwrap();
    let (_, SearchCitation::Office(hit)) = &results[1] else { panic!("office hit") };
    store.apply(WorkspaceCommand::CreateWorkspace { name: "타 업무" }).unwrap();
    assert!(matches!(sources.preview(&mut store, hit), Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(sources.find(&mut store, "예산"), Err(TemporaryReferenceError::WrongChat)));
    store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    let SelectedReference::Word { reference, citation } = sources.selected(hit.clone()).unwrap() else { panic!("word") };
    let model = ModelSelection::gemini("gemini-synthetic".into()).unwrap();
    assert!(matches!(reference.capture_review(&mut store, &model, &[citation.clone(), citation]),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::DuplicateCitation))));
}

#[test]
#[ignore = "requires trusted local pdftotext"]
fn office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits() {
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    std::fs::write(linked.join("a.xlsx"), corpus::workbook()).unwrap();
    std::fs::write(linked.join("b.pdf"), corpus::pdf()).unwrap();
    let word = linked.join("c.docx");
    std::fs::write(&word, corpus::document()).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "순위 검증" }).unwrap()
    else { panic!("workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let revision = store.state().revision();
    let paths = ["c.docx", "a.xlsx", "b.pdf"].map(|path| FolderRelativePath::parse(Path::new(path)).unwrap());
    let tool = std::env::var_os("JUEONY_PDFTOTEXT").unwrap();
    let extractor = PopplerPdfExtractor::new(Path::new(&tool)).unwrap();
    let batch = Sources::attach(&mut store, folder, paths.to_vec(), Some(&extractor), revision).unwrap();
    let (results, more) = batch.find(&mut store, corpus::QUERY).unwrap();
    assert!(!more);
    assert_eq!(results.iter().map(|(row, _)| row.as_str()).collect::<Vec<_>>(), corpus::ROWS);
    for ((_, citation), &(start, end)) in results.iter().zip(corpus::RANGES) {
        let SearchCitation::Office(hit) = citation else { panic!("office citation") };
        let range = match &hit.hit {
            Hit::Pdf(hit) => hit.pdf().unwrap().bytes(),
            Hit::Word(hit) => hit.bytes(),
            Hit::Excel(hit) => hit.bytes(),
        };
        assert_eq!(range, start..end);
        assert_eq!(batch.preview(&mut store, hit).unwrap(), corpus::QUERY);
        let mut wrong_source = hit.clone();
        wrong_source.source = (hit.source + 1) % 3;
        assert!(matches!(batch.preview(&mut store, &wrong_source),
            Err(TemporaryReferenceError::Index(ReferenceError::StaleCitation))));
    }
    let (_, SearchCitation::Office(old)) = &results[6] else { panic!("word citation") };
    std::fs::write(&word, corpus::replaced_document()).unwrap();
    assert!(matches!(batch.preview(&mut store, old), Err(TemporaryReferenceError::SourceChanged)));
    let mut fresh = Sources::attach(&mut store, folder, paths.to_vec(), Some(&extractor), revision).unwrap();
    assert!(matches!(fresh.preview(&mut store, old), Err(TemporaryReferenceError::Index(ReferenceError::StaleCitation))));
    assert_eq!(fresh.find(&mut store, corpus::QUERY).unwrap().0.len(), corpus::ROWS.len());

    for (changed, name, bytes) in [
        (0, "a.xlsx", corpus::replaced_workbook()),
        (1, "b.pdf", corpus::replaced_pdf()),
        (2, "c.docx", corpus::document()),
    ] {
        let (before, _) = fresh.find(&mut store, corpus::QUERY).unwrap();
        std::fs::write(linked.join(name), &bytes).unwrap();
        let (after, more) = fresh.search(&mut store, corpus::QUERY, folder, Some(&extractor), revision).unwrap();
        assert!(!more);
        assert_eq!(after.iter().map(|(row, _)| row.as_str()).collect::<Vec<_>>(), corpus::ROWS);
        for ((_, prior), (_, current)) in before.iter().zip(&after) {
            let (SearchCitation::Office(prior), SearchCitation::Office(current)) = (prior, current)
                else { panic!("expected Office citations") };
            assert_eq!(prior.source, current.source);
            if prior.source == changed {
                assert!(prior.hit != current.hit);
                assert!(matches!(fresh.preview(&mut store, prior),
                    Err(TemporaryReferenceError::Index(ReferenceError::StaleCitation))));
            } else {
                assert!(prior.hit == current.hit);
                assert_eq!(fresh.preview(&mut store, prior).unwrap(), corpus::QUERY);
            }
        }
        assert_eq!(std::fs::read(linked.join(name)).unwrap(), bytes);
    }
}

#[test]
fn excel_same_values_keep_the_selected_sheet_cell_through_approval() {
    use std::io::{Cursor, Write};

    let workbook = |sheet_name: &str| {
        let ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
        let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let pkg = "http://schemas.openxmlformats.org/package/2006/relationships";
        let root = format!(r#"<Relationships xmlns="{pkg}"><Relationship Id="r" Type="{rel}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#);
        let book = format!(r#"<workbook xmlns="{ns}" xmlns:r="{rel}"><sheets><sheet name="이전" sheetId="1" r:id="r1"/><sheet name="{sheet_name}" sheetId="2" r:id="r2"/></sheets></workbook>"#);
        let links = format!(r#"<Relationships xmlns="{pkg}"><Relationship Id="r1" Type="{rel}/worksheet" Target="worksheets/old.xml"/><Relationship Id="r2" Type="{rel}/worksheet" Target="worksheets/current.xml"/></Relationships>"#);
        let row = |number| format!(r#"<row r="{number}"><c r="B{number}"><v>48760.25</v></c><c r="C{number}" t="d"><v>2026-11-25</v></c><c r="D{number}" t="inlineStr"><is><t>원/명</t></is></c></row>"#);
        let old = format!(r#"<worksheet xmlns="{ns}"><sheetData>{}</sheetData></worksheet>"#, row(12));
        let current = format!(r#"<worksheet xmlns="{ns}"><sheetData>{}{}</sheetData></worksheet>"#, row(11), row(12));
        let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
            <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
            <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
            <Override PartName="/xl/worksheets/old.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
            <Override PartName="/xl/worksheets/current.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
        </Types>"#;
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (part, contents) in [
            ("[Content_Types].xml", types), ("_rels/.rels", &root),
            ("xl/workbook.xml", &book), ("xl/_rels/workbook.xml.rels", &links),
            ("xl/worksheets/old.xml", &old), ("xl/worksheets/current.xml", &current),
        ] {
            zip.start_file(part, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(contents.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    };

    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    let file = linked.join("rates.xlsx");
    let original = workbook("현행 기준");
    std::fs::write(&file, &original).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 XLSX 근거" }).unwrap()
    else { panic!("workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let revision = store.state().revision();
    let path = FolderRelativePath::parse(Path::new("rates.xlsx")).unwrap();
    let model = ModelSelection::gemini("gemini-xlsx-synthetic".into()).unwrap();

    let mut sources = Sources::attach(&mut store, folder, vec![path.clone()], None, revision).unwrap();
    for (query, column) in [("48760.25", 'B'), ("2026-11-25", 'C'), ("원/명", 'D')] {
        let (rows, more) = sources.search(&mut store, query, folder, None, revision).unwrap();
        assert!(!more);
        assert_eq!(rows.len(), 3);
        let mut chosen = None;
        for (sheet, row) in [("이전", 12), ("현행 기준", 11), ("현행 기준", 12)] {
            let cell = format!("{column}{row}");
            let location = format!("rates.xlsx · {sheet}!{cell}");
            let (_, SearchCitation::Office(hit)) = rows.iter().find(|(label, _)| *label == location).unwrap()
            else { panic!("office hit") };
            let Hit::Excel(citation) = &hit.hit else { panic!("excel hit") };
            assert_eq!((citation.sheet(), citation.cell(), citation.bytes()), (sheet, cell.as_str(), 0..query.len()));
            assert_eq!(sources.preview(&mut store, hit).unwrap(), query);
            if sheet == "현행 기준" && row == 12 {
                chosen = Some(hit.clone());
            }
        }

        let selected = chosen.unwrap();
        let replacement = Sources::attach(&mut store, folder, vec![path.clone()], None, revision).unwrap();
        let prior = std::mem::replace(&mut sources, replacement);
        let SelectedReference::Excel { reference, citation } = prior.selected(selected.clone()).unwrap()
        else { panic!("excel selection") };
        assert_eq!((citation.sheet(), citation.cell()), ("현행 기준", format!("{column}12").as_str()));
        let original_view = reference.bind_original(&mut store, &citation).unwrap();
        assert_eq!(original_view.open(&mut store).unwrap(), query);
        let parked = file.with_extension("parked");
        std::fs::rename(&file, &parked).unwrap();
        std::fs::write(&file, &original).unwrap();
        assert!(original_view.open(&mut store).unwrap_err().contains("바뀌었습니다"));
        assert!(reference.bind_original(&mut store, &citation).err().unwrap().contains("바뀌었습니다"));
        std::fs::remove_file(&file).unwrap();
        std::fs::rename(parked, &file).unwrap();
        assert_eq!(original_view.open(&mut store).unwrap(), query);

        let review = reference.capture_review(&mut store, &model, &citation).unwrap();
        assert_eq!(review.citation(), &citation);
        assert_eq!((review.label(), review.excerpt()), ("rates.xlsx", query));
        reference.consume_approval(&mut store, &model, review.approve()).unwrap();

        let (_, Document::Excel(other_index)) = &sources.documents[0] else { panic!("excel index") };
        assert!(matches!(other_index.capture_review(&mut store, &model, &citation),
            Err(TemporaryReferenceError::Index(ReferenceError::StaleCitation))));
        assert_eq!(std::fs::read(&file).unwrap(), original);

        let approval = reference.capture_review(&mut store, &model, &citation).unwrap().approve();
        let changed = workbook("교체 기준");
        std::fs::write(&file, &changed).unwrap();
        assert!(matches!(reference.consume_approval(&mut store, &model, approval),
            Err(TemporaryReferenceError::SourceChanged)));
        assert!(original_view.open(&mut store).unwrap_err().contains("바뀌었습니다"));
        assert_eq!(std::fs::read(&file).unwrap(), changed);
        std::fs::write(&file, &original).unwrap();
    }
}

#[test]
fn excel_builtin_date_display_remains_bound_to_the_serial_cell() {
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    let file = linked.join("dates.xlsx");
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 날짜 서식" }).unwrap()
    else { panic!("workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let revision = store.state().revision();
    let path = FolderRelativePath::parse(Path::new("dates.xlsx")).unwrap();
    let model = ModelSelection::gemini("gemini-xlsx-date-synthetic".into()).unwrap();

    for (epoch, date, before, zero, previous) in [
        ("0", "1900-03-01", "60", "0", "1900-02-28"),
        ("1", "1904-03-02", "1904-03-01", "1904-01-01", "1904-02-29"),
    ] {
        let bytes = date_fixture::date_style_fixture(epoch);
        std::fs::write(&file, &bytes).unwrap();
        let mut sources = Sources::attach(&mut store, folder, vec![path.clone()], None, revision).unwrap();
        let (rows, more) = sources.search(&mut store, date, folder, None, revision).unwrap();
        assert!(!more);
        let [(label, SearchCitation::Office(hit))] = rows.as_slice() else { panic!("one date hit") };
        assert_eq!(label, "dates.xlsx · 일정!A12");
        assert_eq!(sources.preview(&mut store, hit).unwrap(), date);
        let (raw, _) = sources.search(&mut store, "61", folder, None, revision).unwrap();
        assert_eq!(raw.iter().map(|(label, _)| label.as_str()).collect::<Vec<_>>(),
            ["dates.xlsx · 일정!B12", "dates.xlsx · 일정!C12", "dates.xlsx · 일정!D12", "dates.xlsx · 일정!G12"]);

        let SelectedReference::Excel { reference, citation } = sources.selected(hit.clone()).unwrap()
        else { panic!("excel selection") };
        assert_eq!((citation.sheet(), citation.cell(), citation.bytes()), ("일정", "A12", 0..date.len()));
        for (address, expected) in [("B12", "61"), ("C12", "61"), ("D12", "61"),
            ("E12", before), ("F12", zero), ("G12", "61.5"), ("H12", previous)]
        {
            let cell = reference.cite_cell(&mut store, "일정", address).unwrap().unwrap();
            assert_eq!(reference.read_citation(&mut store, &cell).unwrap(), expected);
        }
        assert_eq!(reference.load_citation(&mut store, &citation).unwrap(), bytes);
        let original = reference.bind_original(&mut store, &citation).unwrap();
        assert_eq!(original.open(&mut store).unwrap(), date);
        let review = reference.capture_review(&mut store, &model, &citation).unwrap();
        assert_eq!((review.citation(), review.excerpt()), (&citation, date));
        reference.consume_approval(&mut store, &model, review.approve()).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), bytes);

        let parked = file.with_extension("original");
        std::fs::rename(&file, &parked).unwrap();
        std::fs::write(&file, &bytes).unwrap();
        assert!(original.open(&mut store).is_err());
        assert_eq!(std::fs::read(&parked).unwrap(), bytes);
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
        std::fs::remove_file(parked).unwrap();
    }
}

#[test]
fn excel_original_rejects_macro_and_external_packages_without_exposing_formula_results() {
    use std::io::{Cursor, Write};

    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 XLSX 검사" }).unwrap()
    else { panic!("workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let path = FolderRelativePath::parse(Path::new("sample.xlsx")).unwrap();
    for (part, diagnostic) in [("xl/vbaProject.bin", "매크로"), ("xl/externalLinks/externalLink1.xml", "외부 연결")] {
        let original = date_fixture::fixture("worksheets/current.xml", "이전", "48000");
        let mut zip = zip::ZipWriter::new_append(Cursor::new(original)).unwrap();
        zip.start_file(part, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"synthetic inert marker").unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        std::fs::write(linked.join("sample.xlsx"), &bytes).unwrap();
        let book = ExcelReference::attach_linked(&mut store, folder, &path).unwrap();
        assert!(book.find(&mut store, "144000").unwrap().0.is_empty());
        assert!(book.cite_cell(&mut store, "현행", "D1").unwrap().is_none());
        let cited = book.cite_cell(&mut store, "현행", "B1").unwrap().unwrap();
        assert!(book.bind_original(&mut store, &cited).err().unwrap().contains(diagnostic));
        assert_eq!(std::fs::read(linked.join("sample.xlsx")).unwrap(), bytes);
    }
}

#[test]
fn excel_original_button_displays_the_selected_sheet_and_cell() {
    exercise_excel_original(false);
}

#[test]
fn registered_excel_original_button_displays_cell_and_rejects_replacement_or_detach() {
    exercise_excel_original(true);
}

fn exercise_excel_original(registered: bool) {
    use windows::Win32::UI::{Input::KeyboardAndMouse::IsWindowEnabled,
        WindowsAndMessaging::{CreateDialogIndirectParamW, DestroyWindow}};

    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    let profile = scratch.path().join("profile");
    std::fs::create_dir(&linked).unwrap();
    std::fs::create_dir(&profile).unwrap();
    let file = linked.join("sample.xlsx");
    let original = date_fixture::ranked_fixture("이전");
    std::fs::write(&file, &original).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 셀 원본" }).unwrap()
    else { panic!("workspace") };
    let folder = (!registered).then(|| store.attach_folder(workspace, &linked).unwrap());
    let linked_id = registered.then(|| store.attach_reference_file(workspace, &file, "합성 예산").unwrap());
    let revision = store.state().revision();
    let path = FolderRelativePath::parse(Path::new("sample.xlsx")).unwrap();
    let sources = folder.map(|folder| RefCell::new(
        Sources::attach(&mut store, folder, vec![path], None, revision).unwrap()));
    let workbook = linked_id.map(|id| ExcelReference::attach_registered(&mut store, id).unwrap());
    let store = RefCell::new(store);
    let find = |query: &str, _| {
        if let Some(workbook) = &workbook {
            let (hits, more) = workbook.find(&mut store.borrow_mut(), query).map_err(|error| error.to_string())?;
            let rows = hits.into_iter().map(|citation| (format!("{}!{}", citation.sheet(), citation.cell()),
                SearchCitation::Office(OfficeHit { source: 0, hit: Hit::Excel(citation) }))).collect();
            return Ok((rows, more, 0));
        }
        sources.as_ref().unwrap().borrow_mut().search(&mut store.borrow_mut(), query, folder.unwrap(), None, revision)
            .map(|(rows, more)| (rows, more, 0)).map_err(|error| error.to_string())
    };
    let preview = |hit: &SearchCitation| {
        let SearchCitation::Office(hit) = hit else { panic!("office hit") };
        if let (Some(workbook), Hit::Excel(citation)) = (&workbook, &hit.hit) {
            return workbook.read_citation(&mut store.borrow_mut(), citation).map(str::to_owned).map_err(|error| error.to_string());
        }
        sources.as_ref().unwrap().borrow().preview(&mut store.borrow_mut(), hit).map_err(|error| error.to_string())
    };
    let bind = |hit: &SearchCitation| {
        let SearchCitation::Office(hit) = hit else { panic!("office hit") };
        if let (Some(workbook), Hit::Excel(citation)) = (&workbook, &hit.hit) {
            return workbook.bind_original(&mut store.borrow_mut(), citation).map(OriginalBinding::Excel);
        }
        sources.as_ref().unwrap().borrow().bind_original(&mut store.borrow_mut(), hit)
    };
    let open = |binding: &OriginalBinding| {
        let OriginalBinding::Excel(binding) = binding else { panic!("excel token") };
        binding.open(&mut store.borrow_mut()).map(str::to_owned)
    };
    let search = Search {
        background: None,
        original: Some(OriginalActions { bind: &bind, open: &open, pending_tab: None }),
        bound_original: RefCell::new(None), count: 1, questions: false, refresh: false,
        last_mode: Cell::new(None), find: Some(&find), preview: &preview, results: RefCell::new(None),
        selected: RefCell::new(None), insufficient: Cell::new(false),
    };
    let template = dialog_template("합성 XLSX", 296, &SEARCH_CONTROLS);
    let module = unsafe { GetModuleHandleW(None) }.unwrap();
    let window = unsafe {
        CreateDialogIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), None, None, LPARAM(0))
    }.unwrap();
    let outcome = (|| -> windows::core::Result<()> {
        search.initialize(window)?;
        set_text(window, QUERY, "CITE-48000")?;
        search.handle(window, SEARCH, 0)?;
        send(window, MATCHES, LB_SETCURSEL, Some(WPARAM(2)), None)?;
        let before_selection = file.with_extension("before-selection");
        std::fs::rename(&file, &before_selection).unwrap();
        std::fs::write(&file, &original).unwrap();
        search.handle(window, MATCHES, LBN_SELCHANGE)?;
        assert!(!unsafe { IsWindowEnabled(control(window, OPEN_ORIGINAL)?) }.as_bool());
        assert!(!unsafe { IsWindowEnabled(control(window, CHOOSE)?) }.as_bool());
        std::fs::remove_file(&file).unwrap();
        std::fs::rename(before_selection, &file).unwrap();
        search.handle(window, MATCHES, LBN_SELCHANGE)?;
        assert!(unsafe { IsWindowEnabled(control(window, OPEN_ORIGINAL)?) }.as_bool());
        search.handle(window, OPEN_ORIGINAL, 0)?;
        let text = |id| -> windows::core::Result<String> {
            let mut buffer = [0; 256];
            let len = unsafe { GetWindowTextW(control(window, id)?, &mut buffer) } as usize;
            Ok(String::from_utf16_lossy(&buffer[..len]))
        };
        assert_eq!(text(EXCERPT_LABEL)?, "원본 읽기 전용 · 현행!C10");
        assert_eq!(text(EXCERPT)?, "열째 CITE-48000");
        let parked = file.with_extension("parked");
        std::fs::rename(&file, &parked).unwrap();
        std::fs::write(&file, &original).unwrap();
        assert!(!search.handle(window, OPEN_ORIGINAL, 0)?);
        assert!(text(EXCERPT)?.is_empty());
        assert!(text(STATUS)?.contains("바뀌었습니다"));
        assert!(search.selected.borrow().is_none());
        if let Some(id) = linked_id {
            std::fs::remove_file(&file).unwrap();
            std::fs::rename(parked, &file).unwrap();
            search.handle(window, MATCHES, LBN_SELCHANGE)?;
            assert!(unsafe { IsWindowEnabled(control(window, OPEN_ORIGINAL)?) }.as_bool());
            store.borrow_mut().detach_reference_file(workspace, id).unwrap();
            search.handle(window, OPEN_ORIGINAL, 0)?;
            assert!(text(EXCERPT)?.is_empty());
            assert!(!unsafe { IsWindowEnabled(control(window, OPEN_ORIGINAL)?) }.as_bool());
        }
        Ok(())
    })();
    unsafe { DestroyWindow(window) }.unwrap();
    outcome.unwrap();
}
