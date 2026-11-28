use crate::profile_directory::{ProfileDirectory, ProfileError};
use jueony_editor_native::{DocumentFormat, DraftRecovery, DraftRecoveryError, DraftRestoreClaim, DraftSnapshot};
use std::fmt;
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            GetWindowThreadProcessId, IDCANCEL, IDNO, IDYES, MB_DEFBUTTON2, MB_DEFBUTTON3,
            MB_ICONINFORMATION, MB_ICONWARNING, MB_YESNO, MB_YESNOCANCEL, MESSAGEBOX_RESULT,
            MessageBoxW,
        },
    },
    core::{Error, PCWSTR, w},
};

#[derive(Debug)]
pub(crate) enum RecoveryPromptError {
    InvalidOwner,
    InvalidCandidate,
    Profile(ProfileError),
    Windows(Error),
    Storage(DraftRecoveryError),
}

impl fmt::Display for RecoveryPromptError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidOwner | Self::Windows(_) => "자동 복구 대화상자를 열 수 없습니다.",
            Self::InvalidCandidate => "자동 복구 목록에서 이 초안을 찾을 수 없습니다.",
            Self::Profile(_) | Self::Storage(_) => {
                "자동 복구 저장 폴더를 사용할 수 없습니다."
            }
        })
    }
}

impl std::error::Error for RecoveryPromptError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Windows(error) => Some(error),
            Self::Profile(error) => Some(error),
            Self::Storage(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RecoveryChoice {
    RestoreUntitled,
    Next,
    Later,
}

#[derive(Default)]
pub(crate) struct StartupDraft {
    pub(crate) snapshot: Option<ClaimedRecoveryDraft>,
    pub(crate) skipped_unreadable: bool,
}

pub(crate) struct ClaimedRecoveryDraft {
    pub(crate) snapshot: DraftSnapshot,
    pub(crate) claim: DraftRestoreClaim,
}

impl std::ops::Deref for ClaimedRecoveryDraft {
    type Target = DraftSnapshot;

    fn deref(&self) -> &Self::Target {
        &self.snapshot
    }
}

pub(crate) fn startup_draft(owner: HWND, location: &ProfileDirectory) -> Result<StartupDraft, RecoveryPromptError> {
    let Some(directory) = location.existing().map_err(RecoveryPromptError::Profile)? else {
        return Ok(StartupDraft::default());
    };
    let store = DraftRecovery::open(&directory).map_err(RecoveryPromptError::Storage)?;
    choose_draft(&store, |format, index, count| offer_recovery(owner, format, index, count))
}

fn choose_draft(
    store: &DraftRecovery,
    mut offer: impl FnMut(DocumentFormat, usize, usize) -> Result<RecoveryChoice, RecoveryPromptError>,
) -> Result<StartupDraft, RecoveryPromptError> {
    let drafts = store.drafts().map_err(RecoveryPromptError::Storage)?;
    let mut result = StartupDraft::default();
    for (index, id) in drafts.iter().enumerate() {
        let claim = match store.try_claim_restore(id) {
            Ok(Some(claim)) => claim,
            Ok(None) => continue,
            Err(_) => {
                result.skipped_unreadable = true;
                continue;
            }
        };
        let snapshot = match store.read(id) {
            Ok(Some(snapshot)) => snapshot,
            Ok(None) => continue,
            Err(_) => {
                result.skipped_unreadable = true;
                continue;
            }
        };
        match offer(snapshot.format(), index, drafts.len())? {
            RecoveryChoice::RestoreUntitled => {
                result.snapshot = Some(ClaimedRecoveryDraft { snapshot, claim });
                break;
            }
            RecoveryChoice::Next => {}
            RecoveryChoice::Later => break,
        }
    }
    Ok(result)
}

/// Shows one verified recovery candidate from the editor's UI thread.
pub(crate) fn offer_recovery(
    owner: HWND,
    format: DocumentFormat,
    index: usize,
    count: usize,
) -> Result<RecoveryChoice, RecoveryPromptError> {
    let message = offer_text(format, index, count)?;
    verify_owner(owner)?;
    // The owning window and UTF-16 string live for this synchronous call.
    let result = unsafe {
        MessageBoxW(Some(owner), PCWSTR(message.as_ptr()), w!("Jueony 자동 복구"),
            MB_YESNOCANCEL | MB_DEFBUTTON3 | MB_ICONINFORMATION)
    };
    recovery_choice(result)
}

/// Use only after a separately selected request to discard exactly one snapshot.
pub(crate) fn confirm_discard(owner: HWND) -> Result<bool, RecoveryPromptError> {
    verify_owner(owner)?;
    let result = unsafe {
        MessageBoxW(Some(owner), w!("선택한 자동 복구 초안을 폐기할까요? 폐기하면 복구 목록에서 제거됩니다."),
            w!("자동 복구본 폐기"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING)
    };
    match result {
        IDYES => Ok(true),
        IDNO | IDCANCEL => Ok(false),
        _ => Err(RecoveryPromptError::Windows(Error::from_thread())),
    }
}

fn verify_owner(owner: HWND) -> Result<(), RecoveryPromptError> {
    let mut pid = 0;
    let tid = unsafe { GetWindowThreadProcessId(owner, Some(&mut pid)) };
    if tid == 0 || pid != std::process::id() {
        return Err(RecoveryPromptError::InvalidOwner);
    }
    Ok(())
}

fn offer_text(format: DocumentFormat, index: usize, count: usize) -> Result<Vec<u16>, RecoveryPromptError> {
    if index >= count {
        return Err(RecoveryPromptError::InvalidCandidate);
    }
    let format = match format {
        DocumentFormat::Hwp => "HWP",
        DocumentFormat::Hwpx => "HWPX",
    };
    let text = format!(
        concat!(
            "자동 복구에 저장된 {format} 초안이 있습니다. ({number}/{count})\n\n",
            "예를 누르면 제목 없는 문서로 엽니다.\n",
            "아니요를 누르면 이 초안을 건너뜁니다.\n",
            "취소를 누르면 복구 확인을 마칩니다.",
        ),
        number = index + 1,
        format = format,
        count = count,
    );
    Ok(text.encode_utf16().chain(std::iter::once(0)).collect())
}

fn recovery_choice(result: MESSAGEBOX_RESULT) -> Result<RecoveryChoice, RecoveryPromptError> {
    match result {
        IDYES => Ok(RecoveryChoice::RestoreUntitled),
        IDNO => Ok(RecoveryChoice::Next),
        IDCANCEL => Ok(RecoveryChoice::Later),
        _ => Err(RecoveryPromptError::Windows(Error::from_thread())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    #[test]
    fn every_startup_choice_leaves_discard_as_an_independent_action() {
        assert_eq!(recovery_choice(IDYES).unwrap(), RecoveryChoice::RestoreUntitled);
        assert_eq!(recovery_choice(IDNO).unwrap(), RecoveryChoice::Next);
        assert_eq!(recovery_choice(IDCANCEL).unwrap(), RecoveryChoice::Later);
        assert!(matches!(recovery_choice(MESSAGEBOX_RESULT(0)), Err(RecoveryPromptError::Windows(_))));

        let message = offer_text(DocumentFormat::Hwpx, 1, 3).unwrap();
        let text = String::from_utf16(&message[..message.len() - 1]).unwrap();
        assert!(text.contains("HWPX"));
        assert!(text.contains("(2/3)"));
        assert!(text.contains("제목 없는 문서"));
        assert_eq!(text.lines().nth(2), Some("예를 누르면 제목 없는 문서로 엽니다."));
        assert_eq!(message.last(), Some(&0));
        assert!(matches!(offer_text(DocumentFormat::Hwp, 0, 0), Err(RecoveryPromptError::InvalidCandidate)));
        assert!(matches!(
            offer_recovery(HWND::default(), DocumentFormat::Hwp, 0, 1),
            Err(RecoveryPromptError::InvalidOwner)
        ));
        assert!(matches!(confirm_discard(HWND::default()), Err(RecoveryPromptError::InvalidOwner)));
    }

    #[test]
    fn startup_offers_verified_drafts_without_removing_any_entry() {
        let scratch = tempfile::tempdir().unwrap();
        let store = DraftRecovery::open(scratch.path()).unwrap();
        let mut editor = jueony_editor_native::open();
        let version = editor.create_document().unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let snapshot = DraftSnapshot::capture(&editor, version, format).unwrap();
            store.publish(None, &snapshot).unwrap();
        }
        let original = store.drafts().unwrap();
        let mut offered = Vec::new();
        let recovered = choose_draft(&store, |format, index, count| {
            assert_eq!(count, 2);
            offered.push(format);
            Ok(if index == 0 { RecoveryChoice::Next } else { RecoveryChoice::RestoreUntitled })
        }).unwrap();
        assert!(!recovered.skipped_unreadable);
        assert_eq!(offered.len(), 2);
        assert_eq!(recovered.snapshot.unwrap().format(), offered[1]);
        assert_eq!(store.drafts().unwrap(), original);

        let deferred = choose_draft(&store, |_, index, _| {
            assert_eq!(index, 0);
            Ok(RecoveryChoice::Later)
        }).unwrap();
        assert!(deferred.snapshot.is_none());
        assert_eq!(store.drafts().unwrap(), original);
    }

    #[test]
    fn startup_skips_an_owned_draft_without_blocking_another_draft() {
        let scratch = tempfile::tempdir().unwrap();
        let first = DraftRecovery::open(scratch.path()).unwrap();
        let second = DraftRecovery::open(scratch.path()).unwrap();
        let mut editor = jueony_editor_native::open();
        let version = editor.create_document().unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let draft = DraftSnapshot::capture(&editor, version, format).unwrap();
            first.publish(None, &draft).unwrap();
        }
        let drafts = first.drafts().unwrap();
        let held = first.try_claim_restore(&drafts[0]).unwrap().unwrap();
        assert!(second.try_claim_restore(&drafts[0]).unwrap().is_none());
        let selected = choose_draft(&second, |_, index, count| {
            assert_eq!((index, count), (1, 2));
            Ok(RecoveryChoice::RestoreUntitled)
        }).unwrap().snapshot.unwrap();
        assert!(first.try_claim_restore(&drafts[1]).unwrap().is_none());
        drop(held);
        assert!(first.try_claim_restore(&drafts[0]).unwrap().is_some());
        drop(selected);
        assert!(first.try_claim_restore(&drafts[1]).unwrap().is_some());
        assert_eq!(first.drafts().unwrap(), drafts);
    }

    #[test]
    fn startup_prefers_latest_valid_draft_after_a_failed_update_and_restart() {
        use jueony_editor_native::{DraftSnapshot, FileError, Paragraph, ReplaceText, TextRange, open};
        use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt, time::{Duration, SystemTime}};

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let recovery = scratch.path().join("recovery");
            fs::create_dir(&recovery).unwrap();
            let source = scratch.path().join(format!("source.{extension}"));
            let store = DraftRecovery::open(&recovery).unwrap();
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            editor.save_new_file(blank, source.clone()).unwrap();
            let original = fs::read(&source).unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let mut version = blank;
            let mut capture = |text: &str| {
                version = editor.replace_text(ReplaceText {
                    version, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
                }).unwrap();
                DraftSnapshot::capture(&editor, version, format).unwrap()
            };
            let old = capture("old");
            let stale_id = store.publish(None, &old).unwrap();
            let entries = || fs::read_dir(&recovery).unwrap().map(|entry| entry.unwrap().path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "snapshot"))
                .collect::<Vec<_>>();
            let stale_path = entries().pop().unwrap();
            let latest = capture("latest ");
            let current_id = store.publish(None, &latest).unwrap();
            let current_path = entries().into_iter().find(|path| *path != stale_path).unwrap();
            let epoch = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
            OpenOptions::new().write(true).open(&stale_path).unwrap().set_modified(epoch).unwrap();
            OpenOptions::new().write(true).open(&current_path).unwrap()
                .set_modified(epoch + Duration::from_secs(10)).unwrap();
            let committed = fs::read(&current_path).unwrap();
            let pending = capture("pending ");
            let unreadable_id = store.publish(None, &pending).unwrap();
            let unreadable = entries().into_iter()
                .find(|path| *path != stale_path && *path != current_path).unwrap();
            let damaged = b"synthetic damaged recovery entry";
            fs::write(&unreadable, damaged).unwrap();
            OpenOptions::new().write(true).open(&unreadable).unwrap()
                .set_modified(epoch + Duration::from_secs(1_000_000_000)).unwrap();
            let source_lock = OpenOptions::new().read(true).share_mode(3).open(&source).unwrap();
            let draft_lock = OpenOptions::new().read(true).share_mode(3).open(&current_path).unwrap();
            assert!(matches!(editor.save_document(version), Err(FileError::PermissionDenied | FileError::WriteFailed)));
            assert!(store.publish(Some(&current_id), &pending).is_err());
            assert_eq!(fs::read(&source).unwrap(), original);
            assert_eq!(fs::read(&current_path).unwrap(), committed);
            drop(store);
            let reopened = DraftRecovery::open(&recovery).unwrap();
            let restore = |store: &DraftRecovery, expected| {
                let choice = choose_draft(store, |_, index, _| {
                    assert_eq!(index, 1);
                    Ok(RecoveryChoice::RestoreUntitled)
                }).unwrap();
                assert!(choice.skipped_unreadable);
                let mut verify = open();
                let draft = choice.snapshot.unwrap();
                assert_eq!(draft.format(), format);
                let restored = draft.restore(&mut verify).unwrap();
                assert_eq!(verify.paragraph(restored, paragraph).unwrap(), expected);
                assert_eq!(verify.save_document(restored), Err(FileError::NoFileBinding));
            };
            restore(&reopened, "latest old");
            drop(draft_lock);
            assert!(reopened.publish(Some(&current_id), &old).is_err());
            assert_eq!(reopened.publish(Some(&current_id), &pending).unwrap(), current_id);
            restore(&DraftRecovery::open(&recovery).unwrap(), "pending latest old");
            assert!(reopened.read(&stale_id).unwrap().is_some());
            assert!(reopened.read(&unreadable_id).is_err());
            assert_eq!(fs::read(&unreadable).unwrap(), damaged);
            assert_eq!(fs::read(&source).unwrap(), original);
            drop(source_lock);
            editor.save_document(version).unwrap();
            let mut verify = open();
            let saved = verify.open_file(source).unwrap();
            assert_eq!(verify.paragraph(saved, paragraph).unwrap(), "pending latest old");
        }
    }

    #[test]
    fn startup_does_not_offer_or_discard_a_damaged_entry() {
        let scratch = tempfile::tempdir().unwrap();
        let store = DraftRecovery::open(scratch.path()).unwrap();
        let mut editor = jueony_editor_native::open();
        let version = editor.create_document().unwrap();
        let snapshot = DraftSnapshot::capture(&editor, version, DocumentFormat::Hwp).unwrap();
        let id = store.publish(None, &snapshot).unwrap();
        let entry = fs::read_dir(scratch.path()).unwrap().next().unwrap().unwrap().path();
        fs::write(&entry, b"damaged snapshot").unwrap();
        let found = choose_draft(&store, |_, _, _| panic!("damaged entry offered")).unwrap();
        assert!(found.skipped_unreadable);
        assert!(found.snapshot.is_none());
        assert_eq!(store.drafts().unwrap(), vec![id]);
        assert_eq!(fs::read(entry).unwrap(), b"damaged snapshot");
    }
}
