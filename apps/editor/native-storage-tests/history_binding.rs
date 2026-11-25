use crate::{
    contracts::DocumentFormat,
    file_storage::{FileBinding, FileError, HistoryCopyError, restore_history_copy},
    model::{DocumentId, DocumentVersion},
};
use jueony_document_history_gix::{Error as HistoryError, Format, WorkspaceHistory};
use std::{fs, num::NonZeroU64};

const FIXTURES: [(&str, DocumentFormat, Format, &[u8], &[u8]); 2] = [
    ("hwp", DocumentFormat::Hwp, Format::Hwp,
        include_bytes!("../../editor-native/tests/fixtures/g071-following-two.hwp"),
        include_bytes!("../../editor-native/tests/fixtures/g071-following-long.hwp")),
    ("hwpx", DocumentFormat::Hwpx, Format::Hwpx,
        include_bytes!("../../editor-native/tests/fixtures/basic-rectangle.hwpx"),
        include_bytes!("../../editor-native/tests/fixtures/basic-rectangle-overlap.hwpx")),
];

#[test]
fn verified_save_records_exact_native_bytes_and_history_failure_keeps_file_receipt() {
    let scratch = tempfile::tempdir().unwrap();
    let history = WorkspaceHistory::open((scratch.path(), NonZeroU64::new(1).unwrap())).unwrap();
    let other = WorkspaceHistory::open((scratch.path(), NonZeroU64::new(2).unwrap())).unwrap();
    for (extension, file_format, history_format, original, edited) in FIXTURES {
        let path = scratch.path().join(format!("document.{extension}"));
        let mut binding = FileBinding::new_target(path.clone()).unwrap();
        let version = DocumentVersion { document: DocumentId(1), revision: 1 };
        let (receipt, history_result) = binding.save_with_history(version, original, |receipt, verified| {
            assert_eq!(receipt.format, file_format);
            assert!(std::ptr::eq(original, verified));
            history.record("문서", history_format, "v1", verified)
        }).unwrap();
        assert_eq!(receipt.path, path);
        assert_eq!(receipt.version, version);
        history_result.unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(history.read("문서", history_format, "v1").unwrap().as_deref(), Some(original));
        assert_eq!(other.read("문서", history_format, "v1").unwrap(), None);

        let next = DocumentVersion { revision: 2, ..version };
        let (receipt, history_result) = binding.save_with_history(next, edited, |_, verified| {
            history.record("문서", history_format, "v1", verified)
        }).unwrap();
        assert_eq!(receipt.version, next);
        assert!(matches!(history_result, Err(HistoryError::VersionExists)));
        assert_eq!(fs::read(&path).unwrap(), edited);
        assert_eq!(history.read("문서", history_format, "v1").unwrap().as_deref(), Some(original));

        fs::write(&path, original).unwrap();
        let conflict = binding.save_with_history(next, edited, |_, verified| {
            history.record("문서", history_format, "external", verified)
        });
        assert!(matches!(conflict, Err(FileError::ExternalChange)));
        assert_eq!(history.read("문서", history_format, "external").unwrap(), None);
        assert_eq!(fs::read(path).unwrap(), original);
    }
}

#[test]
fn history_restore_publishes_exact_named_versions_only_to_new_destinations() {
    let scratch = tempfile::tempdir().unwrap();
    let scope = (scratch.path(), NonZeroU64::new(1).unwrap());
    let writer = WorkspaceHistory::open(scope).unwrap();
    for (_, _, format, original, edited) in FIXTURES {
        writer.record("문서", format, "원본", original).unwrap();
        writer.record("문서", format, "개정", edited).unwrap();
    }
    drop(writer);
    let history = WorkspaceHistory::open(scope).unwrap();
    for (extension, format, stored_format, original, edited) in FIXTURES {
        let source = scratch.path().join(format!("current.{extension}"));
        fs::write(&source, edited).unwrap();
        for (name, expected) in [("원본", original), ("개정", edited)] {
            let copy = scratch.path().join(format!("{name}.{extension}"));
            assert_eq!(restore_history_copy(copy.clone(), format, || history.read("문서", stored_format, name)).unwrap(), copy);
            let (_, reopened) = FileBinding::open_existing(copy.clone()).unwrap();
            assert_eq!(reopened, expected);
            assert_eq!(fs::read(&copy).unwrap(), expected);
        }

        let occupied = restore_history_copy(source.clone(), format, || history.read("문서", stored_format, "원본"));
        assert!(matches!(occupied, Err(HistoryCopyError::File(FileError::TargetExists))));
        assert_eq!(fs::read(&source).unwrap(), edited);

        let contested = scratch.path().join(format!("contested.{extension}"));
        let raced = restore_history_copy(contested.clone(), format, || {
            fs::write(&contested, edited).unwrap();
            history.read("문서", stored_format, "원본")
        });
        assert!(matches!(raced, Err(HistoryCopyError::File(FileError::ExternalChange))));
        assert_eq!(fs::read(&contested).unwrap(), edited);

        let (other_extension, _, _, other_bytes, _) = FIXTURES[usize::from(format == DocumentFormat::Hwp)];
        let wrong_target = scratch.path().join(format!("wrong-{extension}.{other_extension}"));
        assert!(matches!(restore_history_copy(wrong_target.clone(), format, || history.read("문서", stored_format, "원본")),
            Err(HistoryCopyError::File(FileError::FormatMismatch))));
        assert!(!wrong_target.exists());
        let wrong_bytes = scratch.path().join(format!("wrong-bytes.{extension}"));
        assert_eq!(restore_history_copy(wrong_bytes.clone(), format, || Ok::<_, ()>(Some(other_bytes.to_vec()))),
            Err(HistoryCopyError::File(FileError::FormatMismatch)));
        assert!(!wrong_bytes.exists());
        let missing = scratch.path().join(format!("missing.{extension}"));
        assert!(matches!(restore_history_copy(missing.clone(), format, || history.read("문서", stored_format, "없는 버전")),
            Err(HistoryCopyError::MissingVersion)));
        assert!(!missing.exists());
        assert_eq!(fs::read(source).unwrap(), edited);
    }
}

#[test]
fn verified_save_callback_returns_before_worker_publishes_and_survives_pack_failure() {
    let scratch = tempfile::tempdir().unwrap();
    let blocked = NonZeroU64::new(1).unwrap();
    let healthy = NonZeroU64::new(2).unwrap();
    let failed = WorkspaceHistory::open((scratch.path(), blocked)).unwrap();
    let success = WorkspaceHistory::open((scratch.path(), healthy)).unwrap();
    let root = scratch.path().join("DocumentHistory");
    let obstructed = root.join("workspace-1.git/objects/pack");
    let published = root.join("workspace-2.git/objects/pack");
    let lock = |workspace| {
        let file = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false)
            .open(root.join(format!("workspace-{workspace}.git/jueony-pack.lock"))).unwrap();
        file.lock().unwrap();
        file
    };
    let hold_failed = lock(blocked);
    let hold_success = lock(healthy);
    let count_packs = || fs::read_dir(&published).unwrap().filter(|entry| {
        entry.as_ref().unwrap().path().extension().is_some_and(|extension| extension == "idx")
    }).count();
    for (workspace, history) in [(blocked, &failed), (healthy, &success)] {
        for (extension, file_format, format, original, _) in FIXTURES {
            let path = scratch.path().join(format!("doc-{workspace}.{extension}"));
            let mut binding = FileBinding::new_target(path.clone()).unwrap();
            let version = DocumentVersion { document: DocumentId(1), revision: 1 };
            let (receipt, recorded) = binding.save_with_history(version, original, |receipt, verified| {
                assert_eq!(receipt.format, file_format);
                history.record_and_schedule_pack("doc", format, "first", verified)
            }).unwrap();
            recorded.unwrap();
            assert_eq!(receipt.path, path);
            assert_eq!(fs::read(path).unwrap(), original);
        }
    }
    assert_eq!(count_packs(), 0);
    fs::remove_dir(&obstructed).unwrap();
    fs::write(&obstructed, b"blocked").unwrap();
    drop(hold_failed);
    drop(hold_success);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while count_packs() < 2 {
        assert!(std::time::Instant::now() < deadline, "pack worker did not publish both formats");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(fs::read(&obstructed).unwrap(), b"blocked");
    fs::remove_file(&obstructed).unwrap();
    fs::create_dir(&obstructed).unwrap();
    for workspace in [blocked, healthy] {
        let readback = WorkspaceHistory::open_existing((scratch.path(), workspace)).unwrap().unwrap();
        for (_, _, format, original, _) in FIXTURES {
            assert_eq!(readback.read("doc", format, "first").unwrap().as_deref(), Some(original));
        }
    }
}
