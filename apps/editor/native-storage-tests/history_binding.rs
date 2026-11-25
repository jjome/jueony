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
