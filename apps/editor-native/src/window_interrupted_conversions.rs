//! R05: 파일 메뉴의 "중단된 암호 전환 기록 정리…".
//!
//! A conversion to a protected original that a crash interrupted is settled at start-up from the
//! original on disk. When the original cannot be identified (deleted, moved, or on a volume that
//! is not available), the record stays in progress: the start-up notice repeats and writers of
//! that file stay refused. This command first settles what can be settled now, as a restart would,
//! then lists the records of this window's recovery store that are still unresolved and lets the
//! user discard or keep each one, after a confirmation.
//!
//! Discarding never touches the original or any draft. The plain drafts stay in the recovery
//! manager, and writers of that file stay refused. A record whose original can be identified again
//! is settled instead of discarded.
use super::*;
use jueony_editor_native::{
    ConversionResume, RecoveryScopeError, UnresolvedConversion, discard_unresolved_conversion,
    resume_protected_conversions, unresolved_conversions,
};
use windows::Win32::UI::WindowsAndMessaging::{MESSAGEBOX_RESULT, MESSAGEBOX_STYLE};

const TITLE: PCWSTR = w!("중단된 암호 전환 기록 정리");
/// Records named in the summary; the rest are counted.
const SHOWN: usize = 10;

fn reason_text(reason: RecoveryScopeError) -> String {
    match reason {
        RecoveryScopeError::File(std::io::ErrorKind::NotFound) => "원본을 찾을 수 없음".to_owned(),
        RecoveryScopeError::File(_) => "원본을 열 수 없음".to_owned(),
        RecoveryScopeError::Moved => "기록한 경로에 다른 파일이 있음".to_owned(),
        RecoveryScopeError::Corrupt => "기록에 원본 경로가 없음".to_owned(),
        other => other.to_string(),
    }
}

fn describe(item: &UnresolvedConversion) -> String {
    let path = item.original.as_deref()
        .map_or_else(|| "(원본 경로를 알 수 없음)".to_owned(), |path| path.display().to_string());
    format!("{path}\n    {}, 보관 중인 평문 자동 복구본 {}개", reason_text(item.reason), item.drafts)
}

fn ask(hwnd: HWND, message: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let wide: Vec<_> = message.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(hwnd), PCWSTR(wide.as_ptr()), TITLE, style) }
}

impl WindowState {
    pub(crate) fn resolve_interrupted_conversions(&self, hwnd: HWND) {
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        self.resolve_interrupted_conversions_in_prompt(hwnd);
        self.end_file_prompt(hwnd);
    }

    fn resolve_interrupted_conversions_in_prompt(&self, hwnd: HWND) {
        let location = self.recovery.borrow().as_ref().map(|recovery| recovery.location().clone())
            .or_else(|| self.recovery_catalog.borrow().clone());
        let Some(location) = location else {
            return self.set_notice(hwnd, "자동 복구 폴더를 사용할 수 없습니다.");
        };
        let (root, store) = match (location.recovery_root().existing(), location.existing()) {
            (Ok(Some(root)), Ok(Some(store))) => (root, store),
            (Ok(_), Ok(_)) => return self.set_notice(hwnd, "정리할 중단된 암호 전환 기록이 없습니다."),
            _ => return show_file_error(hwnd, "자동 복구 폴더를 확인할 수 없습니다."),
        };
        // Settle what can be settled now, as a restart would.
        let settled = match resume_protected_conversions(&root) {
            Ok(outcomes) => outcomes.iter().filter(|outcome| {
                matches!(outcome, ConversionResume::Finished { .. } | ConversionResume::Reverted { .. })
            }).count(),
            Err(error) => return show_file_error(hwnd, &format!("{error} 중단된 암호 전환 기록을 확인하지 못했습니다.")),
        };
        let settled_note = if settled == 0 {
            String::new()
        } else {
            format!(" 원본을 확인할 수 있는 기록 {settled}건은 시작할 때처럼 정리했습니다.")
        };
        let unresolved = match unresolved_conversions(&root, &store) {
            Ok(unresolved) => unresolved,
            Err(error) => return show_file_error(hwnd, &format!("{error} 중단된 암호 전환 기록을 확인하지 못했습니다.")),
        };
        if unresolved.is_empty() {
            return self.set_notice(hwnd, format!("이 창의 자동 복구 저장소에 정리할 중단된 암호 전환 기록이 없습니다.{settled_note}"));
        }

        let mut summary = format!(
            "이 창의 자동 복구 저장소에 원본을 확인할 수 없어 멈춘 암호 전환 기록이 {}건 있습니다.{settled_note}\n\n",
            unresolved.len(),
        );
        for (index, item) in unresolved.iter().take(SHOWN).enumerate() {
            summary.push_str(&format!("{}. {}\n", index + 1, describe(item)));
        }
        if unresolved.len() > SHOWN {
            summary.push_str(&format!("…외 {}건\n", unresolved.len() - SHOWN));
        }
        summary.push_str("\n이 기록은 원본을 확인할 수 있을 때까지 남습니다. 그동안 시작할 때마다 안내가 뜨고, \
            그 원본의 평문 자동 복구본은 저장하지 않습니다.\n\n기록마다 버릴지 그대로 둘지 정하시겠습니까?");
        if ask(hwnd, &summary, MB_YESNO | MB_ICONINFORMATION) != IDYES {
            return;
        }

        let (mut discarded, mut kept, mut settled_now, mut left) = (0, 0, 0, 0);
        for (index, item) in unresolved.iter().enumerate() {
            let question = format!(
                "{}/{} 이 중단된 암호 전환 기록을 버리시겠습니까?\n\n{}\n\n\
                 버리면 시작할 때 이 기록을 다시 확인하지 않고 안내도 띄우지 않습니다. 원본 파일과 자동 복구본은 \
                 바뀌지 않고, 이 원본의 평문 자동 복구본은 계속 저장하지 않습니다. 남은 복구본은 자동 복구본 관리에서 \
                 열거나 지울 수 있습니다.\n\n예: 기록 버리기    아니요: 그대로 두기    취소: 그만두기",
                index + 1, unresolved.len(), describe(item),
            );
            let answer = ask(hwnd, &question, MB_YESNOCANCEL | MB_DEFBUTTON2 | MB_ICONWARNING);
            if answer == IDNO {
                kept += 1;
                continue;
            }
            if answer != IDYES {
                left = unresolved.len() - index;
                break;
            }
            match discard_unresolved_conversion(&root, &store, item.key) {
                Ok(ConversionResume::Discarded { .. }) => discarded += 1,
                // The original could be identified by now, so it was settled as a restart would.
                Ok(ConversionResume::Finished { .. } | ConversionResume::Reverted { .. })
                | Err(RecoveryScopeError::NotConverting) => settled_now += 1,
                Ok(ConversionResume::Unresolved { .. }) => {
                    kept += 1;
                    show_file_error(hwnd, "원본은 확인했지만 평문 자동 복구본을 정리하지 못해 기록을 남겼습니다. \
                        다시 시작하면 다시 정리합니다.");
                }
                Err(RecoveryScopeError::Converting) => {
                    kept += 1;
                    show_file_error(hwnd, "다른 창이나 프로그램이 이 기록을 처리하는 중이라 그대로 두었습니다. 나중에 다시 시도하세요.");
                }
                Err(error) => {
                    kept += 1;
                    show_file_error(hwnd, &format!("{error} 이 기록을 버리지 못하고 그대로 두었습니다."));
                }
            }
        }
        let mut notice = format!("중단된 암호 전환 기록 {discarded}건을 버리고 {kept}건을 그대로 두었습니다.");
        if settled_now != 0 {
            notice.push_str(&format!(" {settled_now}건은 원본을 다시 확인해 정리했습니다."));
        }
        if left != 0 {
            notice.push_str(&format!(" 묻지 않은 {left}건도 그대로입니다."));
        }
        self.set_notice(hwnd, notice);
    }
}
