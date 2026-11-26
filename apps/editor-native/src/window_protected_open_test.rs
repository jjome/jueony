use super::*;
use crate::{file_dialog::modal_test::DOCUMENT_OPEN_REQUEST, model_dialog::{KEY as AI_KEY_CONTROL, OPEN_PASSWORD}};
use jueony_editor_native::{DocumentFormat, DraftRecovery};
use std::{collections::VecDeque, fs};
use windows::Win32::UI::WindowsAndMessaging::{
    ES_PASSWORD, GetDlgItem, GetWindow, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    GW_CHILD, GW_ENABLEDPOPUP, GW_HWNDNEXT, GW_OWNER, GWL_STYLE, IDCANCEL, IDOK, SetDlgItemTextW,
};
use zeroize::Zeroizing;

#[derive(Clone, Copy)]
enum PasswordAction { Cancel, Wrong, Correct, Replace }

enum Step {
    Password(PasswordAction),
    Message { title: &'static str, expected: &'static str, button: i32 },
}

struct Driver {
    steps: VecDeque<Step>,
    deadline: Instant,
    replacement: Option<(PathBuf, PathBuf)>,
    valid: bool,
}

thread_local! {
    static DRIVER: RefCell<Option<Driver>> = const { RefCell::new(None) };
}

fn control_text(hwnd: HWND) -> String {
    let mut text = [0u16; 256];
    let length = unsafe { GetWindowTextW(hwnd, &mut text) }.max(0) as usize;
    String::from_utf16_lossy(&text[..length])
}

unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
    let response = DRIVER.with_borrow_mut(|slot| {
        let driver = slot.as_mut()?;
        if Instant::now() >= driver.deadline {
            eprintln!("protected Open test timed out waiting for its owned modal");
            std::process::exit(1);
        }
        let step = driver.steps.front()?;
        let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok()?;
        if dialog == owner || unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
            return None;
        }
        let button = match step {
            Step::Password(action) => {
                if control_text(dialog) != "보호 문서 정보" { return None; }
                let field = unsafe { GetDlgItem(Some(dialog), i32::from(OPEN_PASSWORD)) }.ok()?;
                driver.valid &= unsafe {
                    GetWindowLongPtrW(field, GWL_STYLE) & ES_PASSWORD as isize != 0
                        && GetWindowTextLengthW(field) == 0
                        && GetDlgItem(Some(dialog), i32::from(AI_KEY_CONTROL)).is_err()
                };
                if matches!(action, PasswordAction::Replace) {
                    if let Some((path, moved)) = driver.replacement.take() {
                        driver.valid &= fs::rename(&path, &moved).and_then(|()| fs::copy(moved, path)).is_ok();
                    } else {
                        driver.valid = false;
                    }
                }
                if matches!(action, PasswordAction::Cancel) {
                    IDCANCEL.0
                } else {
                    let byte = if matches!(action, PasswordAction::Wrong) { b'b' } else { b'a' };
                    let mut input = Zeroizing::new([u16::from(byte); 17]);
                    input[16] = 0;
                    driver.valid &= unsafe {
                        SetDlgItemTextW(dialog, i32::from(OPEN_PASSWORD), PCWSTR(input.as_ptr())).is_ok()
                    };
                    IDOK.0
                }
            }
            Step::Message { title, expected, button } => {
                if control_text(dialog) != *title
                    || unsafe { GetDlgItem(Some(dialog), i32::from(OPEN_PASSWORD)) }.is_ok()
                {
                    return None;
                }
                let mut child = unsafe { GetWindow(dialog, GW_CHILD) };
                let mut matched = false;
                while let Ok(control) = child {
                    matched |= control_text(control).replace('\r', "").contains(*expected);
                    child = unsafe { GetWindow(control, GW_HWNDNEXT) };
                }
                if !matched { return None; }
                *button
            }
        };
        driver.steps.pop_front();
        Some((dialog, button))
    });
    if let Some((dialog, button)) = response {
        let control = unsafe { GetDlgItem(Some(dialog), button) }.ok();
        unsafe {
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button as usize)),
                control.map(|control| LPARAM(control.0 as isize)));
        }
    }
}

fn open_menu(owner: HWND, path: PathBuf, steps: Vec<Step>, replacement: Option<(PathBuf, PathBuf)>) {
    DOCUMENT_OPEN_REQUEST.set(Some(path));
    DRIVER.replace(Some(Driver {
        steps: steps.into(), deadline: Instant::now() + Duration::from_secs(20),
        replacement, valid: true,
    }));
    let timer = unsafe { SetTimer(Some(owner), 131, 25, Some(drive)) };
    assert_ne!(timer, 0);
    command(owner, MenuCommand::Open);
    let _ = unsafe { KillTimer(Some(owner), timer) };
    let completed = DRIVER.take().unwrap();
    assert!(completed.steps.is_empty() && completed.valid && completed.replacement.is_none());
    assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
}

#[test]
fn native_protected_open_menu_hwp() {
    on_worker_desktop("native_protected_open_menu_hwp", || exercise(DocumentFormat::Hwp, "hwp", "형식 HWP
페이지 1쪽"));
}

#[test]
fn native_protected_open_menu_hwpx() {
    on_worker_desktop("native_protected_open_menu_hwpx", || exercise(DocumentFormat::Hwpx, "hwpx", "형식 HWPX
페이지 1쪽"));
}

fn exercise(format: DocumentFormat, extension: &str, expected_summary: &'static str) {
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join(format!("source.{extension}"));
    let protected = scratch.path().join(format!("protected.{extension}"));
    let displaced = scratch.path().join(format!("displaced.{extension}"));
    let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::Recovery).unwrap();
    let mut editor = jueony_editor_native::open();
    let document = editor.create_document().unwrap();
    editor.save_new_file(document, source.clone()).unwrap();
    let password = Zeroizing::new([b'a'; 16]);
    editor.export_password_protected_copy(document, protected.clone(), format, &*password, &*password).unwrap();
    let original = fs::read(&source).unwrap();
    let cipher = fs::read(&protected).unwrap();

    let window = Window::create().unwrap();
    let state = &window.state;
    let hwnd = window.hwnd;
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile.with_area(ProfileArea::ViewPreferences));
    state.recovery.replace(Some(AutoRecovery::new(profile.clone())));
    state.open_document_path(hwnd, source.clone());
    write_text(hwnd, "한");
    let dirty = state.preview.borrow().dirty_version().unwrap();
    let tab = state.active_document_tab();
    let store = DraftRecovery::open(&profile.ensure().unwrap()).unwrap();
    let draft = state.preview.borrow().recovery_snapshot(dirty).unwrap();
    let draft_id = store.publish(None, &draft).unwrap();
    let assert_preserved = || {
        assert_eq!(state.active_document_tab(), tab);
        let preview = state.preview.borrow();
        assert_eq!(preview.file_path(), Some(source.as_path()));
        assert_eq!(preview.dirty_version(), Some(dirty));
        assert_eq!(preview.text_snapshot().unwrap().text, "한");
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(fs::read(&protected).unwrap(), cipher);
        assert_eq!(store.drafts().unwrap(), vec![draft_id.clone()]);
        let mut restored_editor = jueony_editor_native::open();
        let restored = store.read(&draft_id).unwrap().unwrap().restore(&mut restored_editor).unwrap();
        assert_eq!(restored_editor.paragraph(restored, jueony_editor_native::Paragraph { section: 0, index: 0 }).unwrap(), "한");
    };

    open_menu(hwnd, protected.clone(), vec![Step::Password(PasswordAction::Cancel)], None);
    assert_preserved();
    open_menu(hwnd, protected.clone(), vec![
        Step::Password(PasswordAction::Wrong),
        Step::Message { title: "Jueony", expected: "암호를 확인할 수 없거나", button: IDOK.0 },
    ], None);
    assert_preserved();
    open_menu(hwnd, protected.clone(), vec![
        Step::Password(PasswordAction::Correct),
        Step::Message { title: "보호 문서 정보", expected: expected_summary, button: IDOK.0 },
    ], None);
    assert_preserved();
    open_menu(hwnd, protected.clone(), vec![
        Step::Password(PasswordAction::Replace),
        Step::Message { title: "Jueony", expected: "다른 프로그램에서 파일을 변경했습니다", button: IDOK.0 },
    ], Some((protected.clone(), displaced.clone())));
    assert_preserved();
    assert_eq!(fs::read(displaced).unwrap(), cipher);

    command(hwnd, MenuCommand::Undo);
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
    write_text(hwnd, "새");
    open_menu(hwnd, source.clone(), vec![
        Step::Message { title: "Jueony", expected: "현재 문서를 저장하시겠습니까", button: IDYES.0 },
        Step::Message { title: "Jueony", expected: "열기 확인 중 선택한 파일이 변경되었습니다", button: IDOK.0 },
    ], None);
    assert_eq!(state.active_document_tab(), tab);
    assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "새");
    assert!(!state.preview.borrow().has_unsaved_changes());
    let saved = editor.open_file(source).unwrap();
    assert_eq!(editor.paragraph(saved, jueony_editor_native::Paragraph { section: 0, index: 0 }).unwrap(), "새");
    assert_eq!(store.drafts().unwrap(), vec![draft_id]);
}
