use jueony_document_history_gix::{Error, Format, History, WorkspaceHistory};
use std::{fs, num::NonZeroU64, path::PathBuf, process::Command, sync::Barrier, time::{SystemTime, UNIX_EPOCH}};
use std::sync::atomic::AtomicBool;

const FORMATS: [(Format, &[u8], &[u8]); 2] = [
    (Format::Hwp, include_bytes!("../../tests/fixtures/g071-following-two.hwp"),
        include_bytes!("../../tests/fixtures/g071-following-long.hwp")),
    (Format::Hwpx, include_bytes!("../../tests/fixtures/basic-rectangle.hwpx"),
        include_bytes!("../../tests/fixtures/basic-rectangle-overlap.hwpx")),
];

struct Scratch(PathBuf);

fn copy_files(source: &std::path::Path, target: &std::path::Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let to = target.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_files(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).unwrap();
        }
    }
}

#[test]
fn workspace_approved_edit_schedules_a_pack_containing_both_snapshots() {
    use std::time::{Duration, Instant};
    for (format, before, after) in FORMATS {
        let scratch = Scratch::new();
        let history = WorkspaceHistory::open((&scratch.0, NonZeroU64::MIN)).unwrap();
        history.record_edit("doc", format, "approved", before, after).unwrap();
        let source = scratch.0.join("DocumentHistory/workspace-1.git");
        let pack = source.join("objects/pack");
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let indexed = fs::read_dir(&pack).unwrap().flatten()
                .any(|entry| entry.path().extension().is_some_and(|ext| ext == "idx"));
            if indexed { break; }
            assert!(Instant::now() < deadline, "approved edit pack was not published");
            std::thread::sleep(Duration::from_millis(20));
        }
        let copy = scratch.0.join("packs-only.git");
        drop(History::create(&copy).unwrap());
        // The pack writer removes its keep marker after publication.
        for entry in fs::read_dir(&pack).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "idx" || ext == "pack") {
                fs::copy(&path, copy.join("objects/pack").join(entry.file_name())).unwrap();
            }
        }
        copy_files(&source.join("refs/documents"), &copy.join("refs/documents"));
        let packed = History::open(&copy).unwrap();
        let versions = packed.versions("doc", format).unwrap();
        let [event] = versions.as_slice() else { panic!("expected one approved event") };
        assert_eq!(packed.read_before_version("doc", format, &event.id).unwrap().as_deref(), Some(before));
        assert_eq!(packed.read_version("doc", format, &event.id).unwrap().as_deref(), Some(after));
    }
}

#[test]
fn background_pack_reads_both_synthetic_formats_without_replacing_loose_history() {
    let scratch = Scratch::new();
    let source = scratch.0.join("original.git");
    let history = History::create(&source).unwrap();
    let copy = scratch.0.join("packs-only.git");
    drop(History::create(&copy).unwrap());
    for (format, original, edited) in FORMATS {
        // The original exists only as the AI event's before blob.
        history.record("doc", format, "first", edited).unwrap();
        history.record_edit("doc", format, "second", original, edited).unwrap();
        // The ordinary writer lock must not be needed to pack immutable committed snapshots.
        let writer = fs::OpenOptions::new().read(true).write(true)
            .open(source.join("jueony-history.lock")).unwrap();
        writer.lock().unwrap();
        assert_eq!(History::open(&source).unwrap().pack_versions("doc", format, &AtomicBool::new(false)).unwrap(), 6);
        writer.unlock().unwrap();
        assert_eq!(history.read("doc", format, "first").unwrap().as_deref(), Some(edited));
    }
    copy_files(&source.join("objects/pack"), &copy.join("objects/pack"));
    copy_files(&source.join("refs/documents"), &copy.join("refs/documents"));
    let packed = History::open(&copy).unwrap();
    for (format, original, edited) in FORMATS {
        assert_eq!(packed.read("doc", format, "first").unwrap().as_deref(), Some(edited));
        let versions = packed.versions("doc", format).unwrap();
        let first = versions.iter().find(|version| version.name == "first").unwrap();
        let second = versions.iter().find(|version| version.name == "second").unwrap();
        assert_eq!(packed.read_before_version("doc", format, &first.id).unwrap(), None);
        assert_eq!(packed.read_before_version("doc", format, &second.id).unwrap().as_deref(), Some(original));
        assert_eq!(packed.read_version("doc", format, &second.id).unwrap().as_deref(), Some(edited));
    }
    for (format, _, edited) in FORMATS {
        let start = Barrier::new(2);
        std::thread::scope(|scope| {
            let packer = scope.spawn(|| {
                let worker = History::open(&source).unwrap();
                start.wait();
                worker.pack_versions("doc", format, &AtomicBool::new(false)).unwrap();
            });
            start.wait();
            history.record("doc", format, "concurrent", edited).unwrap();
            assert_eq!(history.read("doc", format, "first").unwrap().as_deref(), Some(edited));
            packer.join().unwrap();
        });
        let reopened = History::open(&source).unwrap();
        assert_eq!(reopened.read("doc", format, "concurrent").unwrap().as_deref(), Some(edited));
    }
}

#[test]
fn pack_publication_error_preserves_loose_versions() {
    let scratch = Scratch::new();
    let repo = scratch.0.join("failure.git");
    let history = History::create(&repo).unwrap();
    for (format, original, _) in FORMATS {
        history.record("doc", format, "first", original).unwrap();
        assert_eq!(history.read("doc", format, "first").unwrap().as_deref(), Some(original));
        assert_eq!(history.versions("doc", format).unwrap().len(), 1);
    }
    let pack = repo.join("objects/pack");
    fs::remove_dir(&pack).unwrap();
    fs::write(&pack, b"blocked").unwrap();
    for (format, _, _) in FORMATS {
        let error = history.pack_versions("doc", format, &AtomicBool::new(false)).unwrap_err();
        assert!(matches!(&error, Error::Git(error) if error.is::<gix_pack::bundle::write::Error>()), "{error:?}");
    }
    assert_eq!(fs::read(&pack).unwrap(), b"blocked");
    // Restore access to the directory before asking Gitoxide to scan the object store.
    fs::remove_file(&pack).unwrap();
    fs::create_dir(&pack).unwrap();
    for (format, original, _) in FORMATS {
        let reopened = History::open(&repo).unwrap();
        assert_eq!(reopened.read("doc", format, "first").unwrap().as_deref(), Some(original));
    }
}

impl Scratch {
    fn new() -> Self {
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let directory = std::env::temp_dir().join(format!("gix-history-{timestamp}-{}", std::process::id()));
        fs::create_dir(&directory).unwrap();
        Self(directory)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[test]
fn native_versions_round_trip_without_host_git_and_reject_duplicate_names() {
    let scratch = Scratch::new();
    let repository = scratch.0.join("history.git");
    let history = History::create(&repository).unwrap();
    for (format, original, edited) in FORMATS {
        history.record("합성 문서", format, "원본/1", original).unwrap();
        history.record("합성 문서", format, "개정", edited).unwrap();
        assert!(matches!(history.record("합성 문서", format, "원본/1", original), Err(Error::VersionExists)));
        assert!(matches!(history.record("합성 문서", format, "원본/1", edited), Err(Error::VersionExists)));
        assert_eq!(history.read("합성 문서", format, "원본/1").unwrap().as_deref(), Some(original));
        assert_eq!(history.read("합성 문서", format, "개정").unwrap().as_deref(), Some(edited));
        assert_eq!(history.read("다른 문서", format, "원본/1").unwrap(), None);
    }
    drop(history);
    let reopened = History::open(&repository).unwrap();
    for (format, original, edited) in FORMATS {
        assert_eq!(reopened.read("합성 문서", format, "원본/1").unwrap().as_deref(), Some(original));
        assert_eq!(reopened.read("합성 문서", format, "개정").unwrap().as_deref(), Some(edited));
    }
}

#[test]
fn simultaneous_duplicates_have_one_winner_even_for_identical_blobs() {
    let scratch = Scratch::new();
    let repository = scratch.0.join("history.git");
    let history = History::create(&repository).unwrap();
    for (format, first, second) in FORMATS {
        for (name, other_bytes) in [("same", first), ("different", second)] {
            let start = Barrier::new(2);
            let (a, b) = std::thread::scope(|scope| {
                let write = |bytes| {
                    let worker = History::open(&repository);
                    start.wait();
                    worker.unwrap().record("doc", format, name, bytes)
                };
                let left = scope.spawn(move || write(first));
                let right = scope.spawn(move || write(other_bytes));
                (left.join().unwrap(), right.join().unwrap())
            });
            let expected = match (a, b) {
                (Ok(()), Err(Error::VersionExists)) => first,
                (Err(Error::VersionExists), Ok(())) => other_bytes,
                result => panic!("expected exactly one successful writer: {result:?}"),
            };
            assert_eq!(history.read("doc", format, name).unwrap().as_deref(), Some(expected));
        }
    }
}

#[test]
fn workspace_history_reopens_and_separates_identical_names_across_profiles_and_workspaces() {
    let profile = Scratch::new();
    let separate = Scratch::new();
    let one = NonZeroU64::new(1).unwrap();
    let two = NonZeroU64::new(2).unwrap();
    let scopes = [(&*profile.0, one), (&*profile.0, two), (&*separate.0, one)];
    for (index, scope) in scopes.iter().copied().enumerate() {
        let history = WorkspaceHistory::open(scope).unwrap();
        for (format, first, edited) in FORMATS {
            assert_eq!(history.read("같은 문서", format, "초안").unwrap(), None);
            let bytes = if index == 0 { first } else { edited };
            history.record("같은 문서", format, "초안", bytes).unwrap();
        }
    }
    for (index, scope) in scopes.iter().copied().enumerate() {
        let reopened = WorkspaceHistory::open(scope).unwrap();
        for (format, first, edited) in FORMATS {
            let expected = if index == 0 { first } else { edited };
            assert_eq!(reopened.read("같은 문서", format, "초안").unwrap().as_deref(), Some(expected));
        }
    }
    assert!(profile.0.join("DocumentHistory/workspace-1.git").is_dir());
    assert!(profile.0.join("DocumentHistory/workspace-2.git").is_dir());
    let restarted = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "workspace_readback_worker", "--ignored"])
        .env("JUEONY_GIX_TEST_PROFILE", &profile.0)
        .status().unwrap();
    assert!(restarted.success());

    let occupied = Scratch::new();
    let regular = occupied.0.join("DocumentHistory");
    fs::write(&regular, b"preserve").unwrap();
    assert!(matches!(WorkspaceHistory::open((&occupied.0, one)), Err(Error::InvalidDirectory)));
    assert_eq!(fs::read(regular).unwrap(), b"preserve");
}

#[test]
#[ignore = "launched by the workspace history regression"]
fn workspace_readback_worker() {
    let root = PathBuf::from(std::env::var_os("JUEONY_GIX_TEST_PROFILE").unwrap());
    for number in [1, 2] {
        let history = WorkspaceHistory::open((&root, NonZeroU64::new(number).unwrap())).unwrap();
        for (format, first, edited) in FORMATS {
            let expected = if number == 1 { first } else { edited };
            let versions = history.versions("같은 문서", format).unwrap();
            assert_eq!(versions.len(), 1);
            assert_eq!(versions[0].name, "초안");
            assert!(versions[0].saved_at_ms.is_some());
            assert_eq!(history.read_version("같은 문서", format, &versions[0].id).unwrap().as_deref(), Some(expected));
        }
    }
}

#[test]
fn timeline_keeps_legacy_blob_versions_and_scopes_selection_ids() {
    let profile = Scratch::new();
    let one = WorkspaceHistory::open((&profile.0, NonZeroU64::new(1).unwrap())).unwrap();
    let two = WorkspaceHistory::open((&profile.0, NonZeroU64::new(2).unwrap())).unwrap();
    let legacy = gix::open_opts(profile.0.join("DocumentHistory/workspace-1.git"), gix::open::Options::isolated()).unwrap();
    for (format, original, edited) in FORMATS {
        let key = match format { Format::Hwp => "hwp", Format::Hwpx => "hwpx" };
        let old = legacy.write_blob(original).unwrap();
        legacy.reference(
            format!("refs/documents/646f63/{key}/6f6c64").as_str(),
            old.detach(), gix::refs::transaction::PreviousValue::MustNotExist, "",
        ).unwrap();
        let lower = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
        one.record("doc", format, "새 버전", edited).unwrap();
        let upper = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
        two.record("doc", format, "새 버전", edited).unwrap();
        let versions = one.versions("doc", format).unwrap();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].name, "새 버전");
        let time = u128::from(versions[0].saved_at_ms.unwrap());
        assert!((lower..=upper).contains(&time));
        assert_eq!(versions[1].name, "old");
        assert_eq!(versions[1].saved_at_ms, None);
        assert_eq!(one.read("doc", format, "old").unwrap().as_deref(), Some(original));
        assert_eq!(one.read_version("doc", format, &versions[1].id).unwrap().as_deref(), Some(original));
        assert_eq!(one.read_version("doc", format, &versions[0].id).unwrap().as_deref(), Some(edited));
        assert_eq!(two.read_version("doc", format, &versions[0].id).unwrap(), None);
        assert_eq!(one.read_version("other", format, &versions[0].id).unwrap(), None);
        assert!(matches!(one.record("doc", format, "old", edited), Err(Error::VersionExists)));
    }
}

#[test]
#[ignore = "mixed compatibility only; requires JUEONY_HISTORY_TEST_GIT to create the pack"]
fn gix_reads_blobs_from_a_git_cli_pack() {
    let scratch = Scratch::new();
    let repository = scratch.0.join("history.git");
    let history = History::create(&repository).unwrap();
    for (format, original, edited) in FORMATS {
        history.record("doc", format, "original", original).unwrap();
        history.record("doc", format, "edited", edited).unwrap();
    }
    drop(history);
    let git = PathBuf::from(std::env::var_os("JUEONY_HISTORY_TEST_GIT").unwrap());
    assert!(git.is_absolute());
    let mut pack = Command::new(git);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            pack.env_remove(key);
        }
    }
    assert!(pack.current_dir(&repository)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
        .args(["--git-dir=.", "repack", "-adq"]).status().unwrap().success());
    let objects = repository.join("objects");
    assert!(fs::read_dir(objects.join("pack")).unwrap()
        .any(|entry| entry.unwrap().path().extension().is_some_and(|extension| extension == "pack")));
    for entry in fs::read_dir(objects).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name().len() == 2 {
            assert_eq!(fs::read_dir(entry.path()).unwrap().count(), 0, "object remained loose");
        }
    }
    let packed = History::open(&repository).unwrap();
    for (format, original, edited) in FORMATS {
        assert_eq!(packed.read("doc", format, "original").unwrap().as_deref(), Some(original));
        assert_eq!(packed.read("doc", format, "edited").unwrap().as_deref(), Some(edited));
    }
}

#[test]
fn labels_preserve_exact_events_across_concurrent_assignment_and_pack() {
    use std::sync::{Barrier, atomic::AtomicBool};

    let profile = Scratch::new();
    let scope = (&profile.0 as &std::path::Path, NonZeroU64::new(1).unwrap());
    let repository = profile.0.join("DocumentHistory/workspace-1.git");
    let history = WorkspaceHistory::open(scope).unwrap();
    let neighbor = WorkspaceHistory::open((&profile.0, NonZeroU64::new(2).unwrap())).unwrap();
    let label = "결재 제출본";

    for (format, original, edited) in FORMATS {
        history.record_edit("doc", format, "event-one", original, edited).unwrap();
        history.record("doc", format, "event-two", edited).unwrap();
        neighbor.record_edit("doc", format, "event-one", original, edited).unwrap();
        let versions = history.versions("doc", format).unwrap();
        let first = versions.iter().find(|row| row.name == "event-one").unwrap();
        let second = versions.iter().find(|row| row.name == "event-two").unwrap();
        let wrong_format = if format == Format::Hwp { Format::Hwpx } else { Format::Hwp };
        for result in [
            history.label_version("another-doc", format, &first.id, label),
            history.label_version("doc", wrong_format, &first.id, label),
            neighbor.label_version("doc", format, &first.id, label),
        ] {
            assert!(matches!(result, Err(Error::InvalidVersion)));
        }
        assert!(matches!(history.label_version("doc", format, &first.id, "나\n다"), Err(Error::InvalidLabel)));

        let start = Barrier::new(2);
        let outcomes = std::thread::scope(|threads| {
            let jobs = [&first.id, &second.id].map(|id| threads.spawn(|| {
                let handle = WorkspaceHistory::open(scope).unwrap();
                start.wait();
                handle.label_version("doc", format, id, label)
            }));
            jobs.map(|job| job.join().unwrap())
        });
        let winner = match outcomes {
            [Ok(()), Err(Error::LabelExists)] => first,
            [Err(Error::LabelExists), Ok(())] => second,
            outcomes => panic!("expected exactly one winner: {outcomes:?}"),
        };
        history.label_version("doc", format, &winner.id, label).unwrap();
        let check = |history: &WorkspaceHistory| {
            let named = history.version_by_label("doc", format, label).unwrap().unwrap();
            assert_eq!(named.id, winner.id);
            assert_eq!(named.name, winner.name);
            assert_eq!(named.saved_at_ms, winner.saved_at_ms);
            let rows = history.labeled_versions("doc", format).unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].label, label);
            assert_eq!(rows[0].version.id, winner.id);
            assert_eq!(history.versions("doc", format).unwrap().len(), 2);
            assert_eq!(history.read_version("doc", format, &first.id).unwrap().as_deref(), Some(edited));
            assert_eq!(history.read_before_version("doc", format, &first.id).unwrap().as_deref(), Some(original));
        };
        check(&history);
        assert!(neighbor.version_by_label("doc", format, label).unwrap().is_none());
        assert!(history.version_by_label("another-doc", format, label).unwrap().is_none());
        assert!(History::open(&repository).unwrap().pack_versions("doc", format, &AtomicBool::new(false)).unwrap() > 0);
        check(&WorkspaceHistory::open_existing(scope).unwrap().unwrap());
    }
}

#[test]
fn labels_do_not_follow_a_replaced_event_or_alias_an_identical_legacy_blob() {
    use gix::refs::transaction::PreviousValue;

    let scratch = Scratch::new();
    let repository = scratch.0.join("history.git");
    let history = History::create(&repository).unwrap();
    let raw = gix::open_opts(&repository, gix::open::Options::isolated()).unwrap();
    let blob = raw.write_blob(b"same bytes").unwrap().detach();
    let first_ref = "refs/documents/646f63/hwp/6f6e65";
    for reference in [first_ref, "refs/documents/646f63/hwp/74776f"] {
        raw.reference(reference, blob, PreviousValue::MustNotExist, "").unwrap();
    }
    let versions = history.versions("doc", Format::Hwp).unwrap();
    history.label_version("doc", Format::Hwp, &versions[0].id, "제출본").unwrap();
    assert!(matches!(history.label_version("doc", Format::Hwp, &versions[1].id, "제출본"), Err(Error::LabelExists)));
    let new_blob = raw.write_blob(b"new revision").unwrap().detach();
    assert!(matches!(history.remove_label("doc", Format::Hwp, &versions[1].id, "제출본"), Err(Error::InvalidVersion)));
    history.label_version("doc", Format::Hwp, &versions[0].id, "다른 이름").unwrap();
    history.remove_label("doc", Format::Hwp, &versions[0].id, "제출본").unwrap();
    assert!(history.version_by_label("doc", Format::Hwp, "제출본").unwrap().is_none());
    assert_eq!(history.version_by_label("doc", Format::Hwp, "다른 이름").unwrap().unwrap().id, versions[0].id);
    assert_eq!(history.versions("doc", Format::Hwp).unwrap(), versions);
    history.label_version("doc", Format::Hwp, &versions[0].id, "제출본").unwrap();
    raw.reference(first_ref, new_blob, PreviousValue::Any, "").unwrap();

    let reopened = History::open(&repository).unwrap();
    assert!(reopened.version_by_label("doc", Format::Hwp, "제출본").unwrap().is_none());
    assert!(reopened.labeled_versions("doc", Format::Hwp).unwrap().is_empty());
    assert!(matches!(reopened.label_version("doc", Format::Hwp, &versions[0].id, "재시도"), Err(Error::InvalidVersion)));
    assert_eq!(reopened.read_version("doc", Format::Hwp, &versions[1].id).unwrap().as_deref(), Some(&b"same bytes"[..]));
}
