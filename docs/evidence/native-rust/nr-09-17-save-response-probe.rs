use jueony_editor_native::{
    DocumentFormat, Jueony, SaveReceipt, open,
    document_history::WorkspaceHistory,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use std::{env, fs, path::{Path, PathBuf}, thread, time::{Duration, Instant}};

fn packs(path: &Path) -> usize {
    fs::read_dir(path).unwrap().map(Result::unwrap)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "idx")).count()
}

fn wait_for_packs(path: &Path, expected: usize) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while packs(path) < expected {
        assert!(Instant::now() < deadline, "pack did not publish");
        thread::sleep(Duration::from_millis(20));
    }
}

fn open_sample(editor: &mut Jueony, path: &Path) -> jueony_editor_native::DocumentVersion {
    let version = editor.open_file(path.to_owned()).unwrap();
    assert_eq!(editor.page_layout(version, 0..0).unwrap().total_pages, 73);
    version
}

fn measure(source: &Path, run: &Path, format: DocumentFormat, extension: &str) {
    let reference = fs::read(source).unwrap();
    assert!(run.is_absolute());
    fs::create_dir(run).unwrap();
    let work = run.join("work");
    let profile = run.join("profile");
    fs::create_dir(&work).unwrap();
    fs::create_dir(&profile).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "synthetic benchmark" }).unwrap()
        else { panic!("workspace creation failed") };
    store.set_work_root(workspace, Some(&work)).unwrap();
    let history = WorkspaceHistory::open(&mut store, workspace).unwrap();
    let repo = profile.join(format!("DocumentHistory/workspace-{}.git", workspace.get()));
    let pack = repo.join("objects/pack");

    let mut editor = open();
    let mut save = |label: &str, index: usize, with_history: bool| {
        let path = work.join(format!("{label}-{index}-{with_history}.{extension}"));
        fs::copy(source, &path).unwrap();
        let version = open_sample(&mut editor, &path);
        let start = Instant::now();
        let (receipt, event) = if with_history {
            let (receipt, history) = editor.save_document_with_automatic_history(version, None, &mut store, workspace).unwrap();
            (receipt, Some(history.unwrap()))
        } else {
            (editor.save_document(version).unwrap(), None)
        };
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(receipt, SaveReceipt { version, format, path: path.clone() });
        let output = fs::read(&path).unwrap();
        assert!(!output.is_empty());
        if let Some(event) = &event {
            let doc = editor.workspace_history_document_id(version, &mut store, workspace).unwrap().unwrap();
            assert_eq!(history.read(&doc, format, event).unwrap().unwrap(), output);
        }
        editor.close_document(version).unwrap();
        let reopened = open_sample(&mut editor, &path);
        editor.close_document(reopened).unwrap();
        println!("{extension},{label},{index},{},{elapsed:.3},{},{}", if with_history { "history" } else { "ordinary" },
            reference.len(), output.len());
    };

    for pair in 0..=5 {
        let history_first = (pair + usize::from(extension == "hwpx")) % 2 != 0;
        for mode in [history_first, !history_first] {
            let previous = packs(&pack);
            save(if pair == 0 { "first" } else { "warm" }, pair, mode);
            if mode { wait_for_packs(&pack, previous + 1); }
        }
    }

    // The worker and save recorder use different locks. Keep the pack
    // lock held across both returns; release it only after checking the output.
    let gate = fs::OpenOptions::new().read(true).write(true).open(repo.join("jueony-pack.lock")).unwrap();
    gate.lock().unwrap();
    let previous = packs(&pack);
    save("pack-gate", 0, true);
    thread::sleep(Duration::from_millis(100));
    save("pack-gate", 1, true);
    assert_eq!(packs(&pack), previous);
    gate.unlock().unwrap();
    wait_for_packs(&pack, previous + 2);
    assert_eq!(fs::read(source).unwrap(), reference);
    println!("{extension}: pack gate held through two successful returns and two packs arrived after unlock");
}

fn main() {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [hwp, hwpx, scratch] = args.as_slice() else { panic!("usage: probe INPUT.hwp INPUT.hwpx NEW_SCRATCH") };
    fs::create_dir(scratch).unwrap();
    println!("format,condition,pair,mode,ms,input_bytes,output_bytes");
    measure(hwp, &scratch.join("hwp"), DocumentFormat::Hwp, "hwp");
    measure(hwpx, &scratch.join("hwpx"), DocumentFormat::Hwpx, "hwpx");
}
