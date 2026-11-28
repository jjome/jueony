use super::*;
use crate::{
    file_dialog::modal_test::{
        AFTER_PASSWORD_COPY_SELECTION, DOCUMENT_OPEN_REQUEST, DOCUMENT_OPEN_STAGE,
        FORM_SAVE_REQUEST, PASSWORD_FILTER_EXPECTED,
    },
    model_dialog::{
        COPY_PASSWORD, PASSWORD_CONFIRMATION, KEY as AI_KEY_CONTROL, OPEN_PASSWORD,
        PROTECTED_CHANGE_PASSWORD, PROTECTED_UNPROTECTED_COPY, PROTECTED_EDIT_COPY, PROTECTED_EDIT_EXPECTED,
        PROTECTED_EDIT_REPLACEMENT, PROTECTED_SAVE_ORIGINAL, PROTECTED_PAGE_PAINTED, PROTECTED_PAGE_FONTS,
        PROTECTED_PREVIEW_CHOICE, PROTECTED_PREVIEW_NUMBER, PROTECTED_PREVIEW_SURFACE,
    },
};
use jueony_editor_native::{DocumentFormat, DraftRecovery};
use std::{collections::VecDeque, fs};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_SETCHECK, ES_PASSWORD, EnumChildWindows, EnumThreadWindows, GetClassNameW, GetDlgCtrlID, GetDlgItem,
    GetWindow, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    GW_OWNER, GWL_STYLE, IDCANCEL, IDOK, IsWindowVisible, SetDlgItemTextW,
};
use windows::Win32::Graphics::Gdi::{InvalidateRect, UpdateWindow};
use zeroize::Zeroizing;

#[derive(Clone, Copy)]
enum PasswordAction { Cancel, Wrong, Correct, Replace, Preview(u32), EditCopy { wrong: bool } }

enum OpenDestinationChange {
    Append,
    NewTab(PathBuf),
}

enum Step {
    Password(PasswordAction),
    Preview { number: u32, replace: bool },
    CopyReplacement { expected: Option<&'static str>, original: bool },
    OriginalApproval { path: String, accept: bool, change_password: bool },
    Reauthenticate(PasswordAction),
    ChangePassword,
    UnprotectedCopy,
    UnprotectedCopyApproval { expected: String, accept: bool },
    CurrentPassword(PasswordAction),
    NewPassword { cancel: bool },
    PlainOpenConfirmation,
    ChangePlainOpenDestination { change: OpenDestinationChange, button: i32 },
    Message { title: &'static str, expected: &'static str, button: i32 },
}

impl Step {
    fn label(&self) -> &'static str {
        match self {
            Self::Password(PasswordAction::Cancel) => "password-cancel",
            Self::Password(PasswordAction::Wrong) => "password-wrong",
            Self::Password(PasswordAction::Correct) => "password-correct",
            Self::Password(PasswordAction::Replace) => "password-replace",
            Self::Password(PasswordAction::Preview(_)) => "password-preview",
            Self::Password(PasswordAction::EditCopy { wrong: true }) => "copy-password-wrong",
            Self::Password(PasswordAction::EditCopy { wrong: false }) => "copy-password-correct",
            Self::Preview { .. } => "preview-window",
            Self::CopyReplacement { expected: None, .. } => "copy-edit-cancel",
            Self::CopyReplacement { expected: Some(_), original: true } => "original-edit-confirm",
            Self::CopyReplacement { expected: Some(_), original: false } => "copy-edit-confirm",
            Self::OriginalApproval { .. } => "original-path-approval",
            Self::Reauthenticate(_) => "original-password-reentry",
            Self::ChangePassword => "password-change-entry",
            Self::UnprotectedCopy => "unprotected-copy-entry",
            Self::UnprotectedCopyApproval { .. } => "unprotected-copy-paths-approval",
            Self::CurrentPassword(_) => "password-change-current",
            Self::NewPassword { .. } => "password-change-new",
            Self::PlainOpenConfirmation => "plain-open-dirty-confirmation",
            Self::ChangePlainOpenDestination { .. } => "plain-open-destination-change",
            Self::Message { button, .. } if *button == IDYES.0 => "dirty-confirmation",
            Self::Message { title: "보호 문서 정보", .. } => "metadata",
            Self::Message { .. } => "error-message",
        }
    }

    fn message_response(&self) -> Option<(&str, i32)> {
        match self {
            Self::PlainOpenConfirmation => Some(("저장하지 않은 변경 사항이 있습니다.", IDNO.0)),
            Self::ChangePlainOpenDestination { button, .. } => Some(("저장하지 않은 변경 사항이 있습니다.", *button)),
            Self::Message { expected, button, .. } => Some((expected, *button)),
            Self::OriginalApproval { path, accept, .. } => Some((path, if *accept { IDYES.0 } else { IDNO.0 })),
            Self::UnprotectedCopyApproval { expected, accept } => Some((expected, if *accept { IDYES.0 } else { IDNO.0 })),
            _ => None,
        }
    }
}

#[derive(Default, Debug)]
struct ModalObservation {
    owned: bool,
    class: bool,
    title: bool,
    password_id_present: bool,
    password_edit: bool,
    direct_response_id: bool,
    buttons: usize,
    expected_button: bool,
    static_controls: usize,
    expected_content: bool,
}

struct ModalProbe<'a> {
    owner: HWND,
    step: &'a Step,
    dialog: Option<HWND>,
    response_control: Option<HWND>,
    observation: ModalObservation,
}

struct Driver {
    steps: VecDeque<Step>,
    deadline: Instant,
    replacement: Option<(PathBuf, PathBuf)>,
    valid: bool,
    last: ModalObservation,
}

thread_local! {
    static DRIVER: RefCell<Option<Driver>> = const { RefCell::new(None) };
    static BEFORE_ORIGINAL_PASSWORD_RESPONSE: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
}

fn control_text(hwnd: HWND) -> String {
    let mut text = vec![0u16; unsafe { GetWindowTextLengthW(hwnd) }.max(0) as usize + 1];
    let length = unsafe { GetWindowTextW(hwnd, &mut text) }.max(0) as usize;
    String::from_utf16_lossy(&text[..length])
}

fn has_class(hwnd: HWND, expected: &str) -> bool {
    let mut class = [0u16; 32];
    let length = unsafe { GetClassNameW(hwnd, &mut class) }.max(0) as usize;
    class[..length].iter().copied().eq(expected.encode_utf16())
}

struct MessageControls<'a> {
    expected: &'a str,
    button_id: i32,
    button: Option<HWND>,
    only_button: Option<HWND>,
    buttons: usize,
    static_controls: usize,
    content_matches: bool,
}

unsafe extern "system" fn probe_message_child(control: HWND, context: LPARAM) -> windows::core::BOOL {
    let probe = unsafe { &mut *(context.0 as *mut MessageControls<'_>) };
    if has_class(control, "Button") {
        probe.buttons += 1;
        probe.only_button = (probe.buttons == 1).then_some(control);
        if unsafe { GetDlgCtrlID(control) } == probe.button_id {
            probe.button = Some(control);
        }
    } else if has_class(control, "Static") {
        probe.static_controls += 1;
        probe.content_matches |= control_text(control).replace('\r', "").contains(probe.expected);
    }
    true.into()
}

unsafe extern "system" fn probe_modal(dialog: HWND, context: LPARAM) -> windows::core::BOOL {
    let probe = unsafe { &mut *(context.0 as *mut ModalProbe<'_>) };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(probe.owner) {
        return true.into();
    }
    probe.observation.owned = true;
    if !has_class(dialog, "#32770") || !unsafe { IsWindowVisible(dialog) }.as_bool() {
        return true.into();
    }
    probe.observation.class = true;
    let title = match probe.step {
        Step::Password(_) | Step::ChangePassword | Step::UnprotectedCopy => "보호 문서 정보".to_owned(),
        Step::Preview { number, .. } => format!("{number}쪽 텍스트 미리보기"),
        Step::CopyReplacement { .. } => "보호 문서의 사본 편집".to_owned(),
        Step::OriginalApproval { change_password: false, .. } => "보호 원본 저장 확인".to_owned(),
        Step::OriginalApproval { change_password: true, .. } => "보호 원본 암호 변경 확인".to_owned(),
        Step::Reauthenticate(_) => "보호 원본 암호 재입력".to_owned(),
        Step::CurrentPassword(_) => "보호 원본 현재 암호 확인".to_owned(),
        Step::UnprotectedCopyApproval { .. } => "암호 없는 별도 사본 확인".to_owned(),
        Step::NewPassword { .. } => "보호 원본 새 암호".to_owned(),
        Step::PlainOpenConfirmation | Step::ChangePlainOpenDestination { .. } => "Jueony".to_owned(),
        Step::Message { title, .. } => (*title).to_owned(),
    };
    if control_text(dialog) != title { return true.into(); }
    probe.observation.title = true;
    let password = unsafe { GetDlgItem(Some(dialog), i32::from(OPEN_PASSWORD)) }.ok();
    probe.observation.password_id_present = password.is_some();
    probe.observation.password_edit = password.is_some_and(|field| has_class(field, "Edit"));
    match probe.step {
        Step::Password(_) | Step::Reauthenticate(_) | Step::CurrentPassword(_)
        | Step::ChangePassword | Step::UnprotectedCopy => {
            if !probe.observation.password_edit { return true.into(); }
            probe.observation.expected_content = true;
        }
        Step::NewPassword { .. } => {
            probe.observation.expected_content = [COPY_PASSWORD, PASSWORD_CONFIRMATION].into_iter().all(|id| {
                unsafe { GetDlgItem(Some(dialog), i32::from(id)) }.ok().is_some_and(|field| {
                    has_class(field, "Edit") && unsafe {
                        GetWindowLongPtrW(field, GWL_STYLE) & ES_PASSWORD as isize != 0
                            && GetWindowTextLengthW(field) == 0
                    }
                })
            }) && !probe.observation.password_edit;
            if !probe.observation.expected_content { return true.into(); }
        }
        Step::Preview { .. } => {
            let Ok(surface) = (unsafe { GetDlgItem(Some(dialog), i32::from(PROTECTED_PREVIEW_SURFACE)) }) else {
                return true.into();
            };
            if !has_class(surface, "Static") || PROTECTED_PAGE_PAINTED.get() == 0 {
                return true.into();
            }
            probe.response_control = Some(surface);
            probe.observation.expected_content = true;
        }
        Step::CopyReplacement { .. } => {
            let replacement_fields = [PROTECTED_EDIT_EXPECTED, PROTECTED_EDIT_REPLACEMENT].into_iter()
                .all(|id| unsafe { GetDlgItem(Some(dialog), i32::from(id)) }.ok()
                    .is_some_and(|field| has_class(field, "Edit") && unsafe { GetWindowTextLengthW(field) } == 0));
            probe.observation.expected_content = replacement_fields && !probe.observation.password_edit;
            if !probe.observation.expected_content { return true.into(); }
        }
        Step::PlainOpenConfirmation | Step::ChangePlainOpenDestination { .. } | Step::Message { .. }
        | Step::OriginalApproval { .. } | Step::UnprotectedCopyApproval { .. } => {
            let (expected, button) = probe.step.message_response().unwrap();
            // A MessageBox can legitimately reuse a numeric ID from a different template.
            // Exclude the password dialog only when that ID actually belongs to its edit control.
            if probe.observation.password_edit { return true.into(); }
            probe.observation.direct_response_id = unsafe { GetDlgItem(Some(dialog), button) }.is_ok();
            let mut controls = MessageControls {
                expected, button_id: button, button: None, only_button: None, buttons: 0,
                static_controls: 0, content_matches: false,
            };
            unsafe {
                let _ = EnumChildWindows(Some(dialog), Some(probe_message_child), LPARAM((&raw mut controls) as isize));
            }
            probe.observation.buttons = controls.buttons;
            probe.observation.expected_button = controls.button.is_some();
            probe.observation.static_controls = controls.static_controls;
            probe.observation.expected_content = controls.content_matches;
            probe.response_control = controls.button.or_else(|| {
                (button == IDOK.0).then_some(controls.only_button).flatten()
            });
        }
    }
    probe.dialog = Some(dialog);
    false.into()
}

unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
    let response = DRIVER.with_borrow_mut(|slot| {
        let driver = slot.as_mut()?;
        if Instant::now() >= driver.deadline {
            let step = driver.steps.front().map_or("modal-dismissal", Step::label);
            eprintln!("protected-open timeout shell={} step={} observations={:?}",
                DOCUMENT_OPEN_STAGE.get(), step, driver.last);
            std::process::exit(1);
        }
        let step = driver.steps.front()?;
        let mut probe = ModalProbe { owner, step, dialog: None, response_control: None, observation: ModalObservation::default() };
        unsafe {
            let thread = GetWindowThreadProcessId(owner, None);
            let _ = EnumThreadWindows(thread, Some(probe_modal), LPARAM((&raw mut probe) as isize));
        }
        driver.last = probe.observation;
        let dialog = probe.dialog?;
        if step.message_response().is_some()
            && !driver.last.expected_content
        {
            eprintln!("protected-open message-mismatch shell={} step={} observations={:?}",
                DOCUMENT_OPEN_STAGE.get(), step.label(), driver.last);
            std::process::exit(1);
        }
        eprintln!("protected-open modal-matched shell={} step={} observations={:?}",
            DOCUMENT_OPEN_STAGE.get(), step.label(), driver.last);
        if let Step::Preview { number, .. } = step {
            let (bold_italic, mismatches) = PROTECTED_PAGE_FONTS.get();
            driver.valid &= mismatches == 0 && (*number != 2 || bold_italic > 0);
        }
        let button = match step {
            Step::Password(action) | Step::Reauthenticate(action) | Step::CurrentPassword(action) => {
                let field = unsafe { GetDlgItem(Some(dialog), i32::from(OPEN_PASSWORD)) }.ok()?;
                driver.valid &= unsafe {
                    GetWindowLongPtrW(field, GWL_STYLE) & ES_PASSWORD as isize != 0
                        && GetWindowTextLengthW(field) == 0
                        && GetDlgItem(Some(dialog), i32::from(AI_KEY_CONTROL)).is_err()
                };
                if matches!(step, Step::Reauthenticate(_) | Step::CurrentPassword(_)) {
                    if let Some(before_response) = BEFORE_ORIGINAL_PASSWORD_RESPONSE.take() {
                        before_response();
                    }
                }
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
                    let byte = if matches!(action, PasswordAction::Wrong | PasswordAction::EditCopy { wrong: true }) {
                        b'b'
                    } else {
                        b'a'
                    };
                    let mut input = Zeroizing::new([u16::from(byte); 17]);
                    input[16] = 0;
                    driver.valid &= unsafe {
                        SetDlgItemTextW(dialog, i32::from(OPEN_PASSWORD), PCWSTR(input.as_ptr())).is_ok()
                    };
                    if let PasswordAction::Preview(number) = *action {
                        if let Ok(choice) = unsafe { GetDlgItem(Some(dialog), i32::from(PROTECTED_PREVIEW_CHOICE)) } {
                            unsafe { SendMessageW(choice, BM_SETCHECK, Some(WPARAM(1)), None); }
                            let text: Vec<_> = number.to_string().encode_utf16().chain([0]).collect();
                            driver.valid &= unsafe { SetDlgItemTextW(dialog, i32::from(PROTECTED_PREVIEW_NUMBER), PCWSTR(text.as_ptr())).is_ok() };
                        } else {
                            driver.valid = false;
                        }
                    }
                    if matches!(action, PasswordAction::EditCopy { .. }) {
                        let choice = unsafe { GetDlgItem(Some(dialog), i32::from(PROTECTED_EDIT_COPY)) }.ok()?;
                        driver.valid &= has_class(choice, "Button");
                        unsafe { SendMessageW(choice, BM_SETCHECK, Some(WPARAM(1)), None); }
                    }
                    IDOK.0
                }
            }
            Step::ChangePassword | Step::UnprotectedCopy => {
                let id = if matches!(step, Step::ChangePassword) { PROTECTED_CHANGE_PASSWORD } else { PROTECTED_UNPROTECTED_COPY };
                let control = unsafe { GetDlgItem(Some(dialog), i32::from(id)) }.ok()?;
                driver.valid &= has_class(control, "Button");
                i32::from(id)
            }
            Step::NewPassword { cancel: true } => IDCANCEL.0,
            Step::NewPassword { cancel: false } => {
                if let Some(before_response) = BEFORE_ORIGINAL_PASSWORD_RESPONSE.take() {
                    before_response();
                }
                if let Some((path, moved)) = driver.replacement.take() {
                    driver.valid &= fs::rename(&path, &moved).and_then(|()| fs::copy(moved, path)).is_ok();
                }
                let mut text = Zeroizing::new([u16::from(b'b'); 17]);
                text[16] = 0;
                for id in [COPY_PASSWORD, PASSWORD_CONFIRMATION] {
                    driver.valid &= unsafe { SetDlgItemTextW(dialog, i32::from(id), PCWSTR(text.as_ptr())).is_ok() };
                }
                IDOK.0
            }
            Step::Preview { replace: false, .. } => IDCANCEL.0,
            Step::Preview { replace: true, .. } => {
                driver.valid &= driver.replacement.take().is_some_and(|(path, moved)| {
                    fs::rename(&path, &moved).and_then(|()| fs::copy(moved, path)).is_ok()
                });
                0
            }
            Step::CopyReplacement { expected: None, .. } => IDCANCEL.0,
            Step::CopyReplacement { expected: Some(expected), original } => {
                let choice = unsafe { GetDlgItem(Some(dialog), i32::from(PROTECTED_SAVE_ORIGINAL)) }.ok()?;
                driver.valid &= has_class(choice, "Button")
                    && unsafe { SendMessageW(choice, windows::Win32::UI::WindowsAndMessaging::BM_GETCHECK, None, None) }.0 == 0;
                if *original {
                    unsafe { SendMessageW(choice, BM_SETCHECK, Some(WPARAM(1)), None); }
                }
                for (id, value) in [(PROTECTED_EDIT_EXPECTED, *expected), (PROTECTED_EDIT_REPLACEMENT, "편집 𐐷")] {
                    let text = Zeroizing::new(value.encode_utf16().chain([0]).collect::<Vec<_>>());
                    driver.valid &= unsafe { SetDlgItemTextW(dialog, i32::from(id), PCWSTR(text.as_ptr())).is_ok() };
                }
                IDOK.0
            }
            Step::PlainOpenConfirmation => {
                driver.valid &= DOCUMENT_OPEN_STAGE.get() == "shell-returned"
                    && driver.replacement.take().is_some_and(|(path, moved)| {
                        fs::rename(&path, &moved).and_then(|()| fs::copy(moved, path)).is_ok()
                    });
                IDNO.0
            }
            Step::ChangePlainOpenDestination { button, .. } => {
                driver.valid &= DOCUMENT_OPEN_STAGE.get() == "shell-returned";
                *button
            }
            Step::Message { button, .. } => *button,
            Step::OriginalApproval { accept, .. } | Step::UnprotectedCopyApproval { accept, .. } =>
                if *accept { IDYES.0 } else { IDNO.0 },
        };
        let response_control = probe.response_control;
        let standard_message = step.message_response().is_some();
        let target_change = match driver.steps.pop_front() {
            Some(Step::ChangePlainOpenDestination { change, .. }) => Some(change),
            _ => None,
        };
        Some((dialog, button, response_control, standard_message, target_change))
    });
    if let Some((dialog, button, response_control, standard_message, target_change)) = response {
        if let Some(change) = target_change {
            let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
            let changed = state.is_some_and(|state| match change {
                OpenDestinationChange::Append => state.preview.borrow_mut().insert_character('B'),
                OpenDestinationChange::NewTab(path) => state.create_document_tab(owner, Some(path)),
            });
            DRIVER.with_borrow_mut(|driver| {
                if let Some(driver) = driver {
                    driver.valid &= changed;
                }
            });
        }
        if button == 0 {
            if let Some(surface) = response_control {
                unsafe {
                    let _ = InvalidateRect(Some(surface), None, true);
                    let _ = UpdateWindow(surface);
                }
            }
            return;
        }
        let control = response_control.filter(|_| standard_message)
            .or_else(|| unsafe { GetDlgItem(Some(dialog), button) }.ok());
        unsafe {
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button as usize)),
                control.map(|control| LPARAM(control.0 as isize)));
            if standard_message && button == IDOK.0 && IsWindow(Some(dialog)).as_bool() {
                if let Some(control) = response_control {
                    let actual_id = GetDlgCtrlID(control);
                    if actual_id > 0 && actual_id != button {
                        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(actual_id as usize)), Some(LPARAM(control.0 as isize)));
                    }
                }
            }
        }
    }
}

fn open_menu(owner: HWND, path: PathBuf, steps: Vec<Step>, replacement: Option<(PathBuf, PathBuf)>) {
    DOCUMENT_OPEN_STAGE.set("requested");
    DOCUMENT_OPEN_REQUEST.set(Some(path));
    with_file_modals(owner, steps, replacement, || command(owner, MenuCommand::Open));
    assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
    assert_eq!(DOCUMENT_OPEN_STAGE.replace("idle"), "shell-returned");
}

fn with_file_modals(owner: HWND, steps: Vec<Step>, replacement: Option<(PathBuf, PathBuf)>, invoke: impl FnOnce()) {
    DRIVER.replace(Some(Driver {
        steps: steps.into(), deadline: Instant::now() + Duration::from_secs(20),
        replacement, valid: true, last: ModalObservation::default(),
    }));
    let timer = unsafe { SetTimer(Some(owner), 131, 25, Some(drive)) };
    assert_ne!(timer, 0);
    invoke();
    let _ = unsafe { KillTimer(Some(owner), timer) };
    let completed = DRIVER.take().unwrap();
    assert!(completed.steps.is_empty() && completed.valid && completed.replacement.is_none());
}

#[test]
fn n032_bound_save_retry_reports_unknown_in_native_hwnd() {
    on_worker_desktop("n032_bound_save_retry_reports_unknown_in_native_hwnd", || {
        use std::{cell::RefCell, os::windows::fs::OpenOptionsExt, rc::Rc};
        use jueony_editor_native::{FileError, Paragraph, observe_next_save_readback, open};

        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        for ext in ["hwp", "hwpx"] {
            let path = scratch.path().join(format!("source.{ext}"));
            let copy = scratch.path().join(format!("safe-copy.{ext}"));
            let mut editor = open();
            let initial = editor.create_document().unwrap();
            editor.save_new_file(initial, path.clone()).unwrap();
            let original = fs::read(&path).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(usize::from(b'A'))), None); }
            let dirty = state.preview.borrow().dirty_version().unwrap();
            let lock = Rc::new(RefCell::new(None));
            let retained = lock.clone();
            let expected = path.clone();
            observe_next_save_readback(move |path| {
                assert_eq!(path.canonicalize().unwrap(), expected.canonicalize().unwrap());
                *retained.borrow_mut() = Some(fs::OpenOptions::new().write(true).share_mode(7).open(path).unwrap());
            });
            let save_with_notice = || {
                let steps = vec![Step::Message { title: "Jueony", expected: "저장 결과를 확인할 수 없습니다.", button: IDOK.0 }];
                with_file_modals(hwnd, steps, None, || assert!(!state.save_file(hwnd, false)));
            };
            save_with_notice();
            assert!(lock.borrow_mut().take().is_some());
            let bytes = fs::read(&path).unwrap();
            assert_ne!(original, bytes);
            let backup = fs::read_dir(scratch.path()).unwrap().map(|entry| entry.unwrap().path())
                .filter(|folder| folder.file_name().unwrap().to_string_lossy().starts_with(".jueony-save-"))
                .map(|folder| folder.join(path.file_name().unwrap()))
                .find(|entry| entry.is_file()).expect("original retained after unavailable readback");
            assert_eq!(fs::read(backup).unwrap(), original);
            save_with_notice();
            assert_eq!(state.preview.borrow().dirty_version(), Some(dirty));
            assert_eq!(state.document_file_session().save(None).err(), Some(FileError::OutcomeUnknown));
            assert!(state.document_file_session().save(Some(copy.clone())).is_ok());
            assert_eq!(fs::read(&path).unwrap(), bytes);
            let reopened = editor.open_file(path).unwrap();
            assert_eq!(editor.paragraph(reopened, paragraph), Ok("A"));
            editor.save_document(reopened).unwrap();
            let copied = editor.open_file(copy).unwrap();
            assert_eq!(editor.paragraph(copied, paragraph), Ok("A"));
        }
    });
}

#[test]
fn n043_bound_save_rejects_same_bytes_at_final_source_probe() {
    on_worker_desktop("n043_bound_save_rejects_same_bytes_at_final_source_probe", || {
        use jueony_editor_native::{Paragraph, observe_next_save_final_probe, observe_next_save_publish, open};
        use std::os::windows::io::AsRawHandle;

        fn file_id(path: &Path) -> (u64, [u8; 16]) {
            #[repr(C)]
            #[derive(Default)]
            struct Identity { volume: u64, id: [u8; 16] }
            windows::core::link!("kernel32.dll" "system" fn GetFileInformationByHandleEx(
                file: *mut std::ffi::c_void, class: i32, info: *mut Identity, size: u32,
            ) -> windows::core::BOOL);
            let file = fs::File::open(path).unwrap();
            let mut identity = Identity::default();
            assert!(unsafe {
                GetFileInformationByHandleEx(file.as_raw_handle(), 18, &mut identity, size_of::<Identity>() as u32)
            }.as_bool());
            (identity.volume, identity.id)
        }

        let scratch = tempfile::tempdir().unwrap();
        let recovery_root = scratch.path().join("recovery");
        fs::create_dir(&recovery_root).unwrap();
        let recovery = DraftRecovery::open(&recovery_root).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        for ext in ["hwp", "hwpx"] {
            let parent = scratch.path().join(ext);
            fs::create_dir(&parent).unwrap();
            let source = parent.join(format!("original.{ext}"));
            let displaced = parent.join(format!("displaced.{ext}"));
            let mut editor = open();
            let initial = editor.create_document().unwrap();
            editor.save_new_file(initial, source.clone()).unwrap();
            let original = fs::read(&source).unwrap();
            let original_id = file_id(&source);
            assert!(state.create_document_tab(hwnd, Some(source.clone())));
            write_text(hwnd, "한📝끝");
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let dirty = state.preview.borrow().dirty_version().unwrap();
            let tab = state.active_document_tab();
            let selection = || {
                let preview = state.preview.borrow();
                let selected = preview.text_snapshot().unwrap();
                (selected.caret, selected.anchor, selected.text.to_owned())
            };
            let before = selection();
            assert!(before.1.is_some());
            let checkpoint = recovery.publish(None, &state.preview.borrow().recovery_snapshot(dirty).unwrap()).unwrap();
            let (_, recovery_proof) = recovery.inspect_for_discard(&checkpoint).unwrap().unwrap();
            let expected = source.clone();
            let moved = displaced.clone();
            let initial_bytes = original.clone();
            observe_next_save_final_probe(move |path| {
                assert_eq!(path.canonicalize().unwrap(), expected.canonicalize().unwrap());
                assert_eq!(fs::read(path).unwrap(), initial_bytes);
                assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 2, "source and verified staging file");
                fs::rename(path, &moved).unwrap();
                fs::copy(&moved, path).unwrap();
            });
            let steps = vec![Step::Message {
                title: "Jueony", expected: "다른 프로그램에서 파일을 변경했습니다.", button: IDOK.0,
            }];
            with_file_modals(hwnd, steps, None, || assert!(!state.save_file(hwnd, false)));
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
            assert_eq!(state.preview.borrow().dirty_version(), Some(dirty));
            assert_eq!(selection(), before);
            assert_eq!(fs::read_dir(&parent).unwrap().count(), 2, "only the external entry and the original survive");
            let paragraph = Paragraph { section: 0, index: 0 };
            for path in [&source, &displaced] {
                assert_eq!(fs::read(&path).unwrap(), original, "publication must not overwrite either entry");
                let reopened = editor.open_file(path.to_owned()).unwrap();
                assert_eq!(editor.paragraph(reopened, paragraph), Ok(""));
            }
            let incoming = parent.join(format!("incoming.{ext}"));
            let incoming_id = file_id(&source);
            assert_ne!(incoming_id, original_id);
            fs::rename(&source, &incoming).unwrap();
            fs::rename(&displaced, &source).unwrap();
            let expected = source.clone();
            observe_next_save_publish(move |path| {
                assert_eq!(path.file_name(), expected.file_name());
                assert_eq!(path.parent().unwrap().canonicalize().unwrap(), expected.parent().unwrap().canonicalize().unwrap());
                assert!(!path.exists(), "the approved original is already parked");
                fs::rename(incoming, path).unwrap();
                assert_eq!(file_id(path), incoming_id);
            });
            let steps = vec![Step::Message { title: "Jueony", expected: "문서 폴더의 .jueony-save-", button: IDOK.0 }];
            with_file_modals(hwnd, steps, None, || assert!(!state.save_file(hwnd, false)));
            assert_eq!(file_id(&source), incoming_id);
            assert_eq!(fs::read(&source).unwrap(), original);
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
            assert_eq!(state.preview.borrow().dirty_version(), Some(dirty));
            assert_eq!(selection(), before);
            assert!(recovery.check_discard(&recovery_proof).unwrap());
            let restored = recovery.read(&checkpoint).unwrap().unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.paragraph(restored, paragraph), Ok("한📝끝"));

            let backup_directory = fs::read_dir(&parent).unwrap().map(|entry| entry.unwrap().path())
                .find(|path| path.file_name().unwrap().to_string_lossy().starts_with(".jueony-save-")).unwrap();
            let backup = backup_directory.join(source.file_name().unwrap());
            assert_eq!(file_id(&backup), original_id);
            assert_eq!(fs::read(&backup).unwrap(), original);
            assert_eq!(fs::read_dir(&parent).unwrap().count(), 2, "external file and backup folder only");

            let copy = parent.join(format!("edit.{ext}"));
            let result = state.document_file_session().save(Some(copy.clone())).unwrap();
            assert!(matches!(result, FileSaveOutcome::Written));
            assert_eq!(file_id(&source), incoming_id);
            assert_eq!(fs::read(&source).unwrap(), original);
            assert_eq!(file_id(&backup), original_id);
            let reopened = editor.open_file(copy).unwrap();
            assert_eq!(editor.paragraph(reopened, paragraph), Ok("한📝끝"));
            println!("{ext}: late external ID, parked source, selection, recovery and Save As verified");
        }
    });
}

#[test]
fn n043_save_as_rejects_same_bytes_when_published_target_identity_changes() {
    on_worker_desktop("n043_save_as_rejects_same_bytes_when_published_target_identity_changes", || {
        use jueony_editor_native::{FileError, Paragraph, observe_next_save_readback, open};

        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        for ext in ["hwp", "hwpx"] {
            let parent = scratch.path().join(ext);
            fs::create_dir(&parent).unwrap();
            let original = parent.join(format!("original.{ext}"));
            let target = parent.join(format!("target.{ext}"));
            let parked = parent.join(format!("displaced.{ext}"));
            let mut editor = open();
            let baseline = editor.create_document().unwrap();
            editor.save_new_file(baseline, original.clone()).unwrap();
            let original_bytes = fs::read(&original).unwrap();
            assert!(state.create_document_tab(hwnd, Some(original.clone())));
            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(usize::from(b'A'))), Some(LPARAM(1))); }
            let dirty = state.preview.borrow().dirty_version().unwrap();
            let tab = state.active_document_tab();

            let expected = target.clone();
            let displaced = parked.clone();
            observe_next_save_readback(move |path| {
                assert_eq!(path.canonicalize().unwrap(), expected.canonicalize().unwrap());
                fs::rename(path, &displaced).unwrap();
                fs::copy(&displaced, path).unwrap();
            });
            FORM_SAVE_REQUEST.set(Some((target.clone(), false)));
            let steps = vec![Step::Message {
                title: "Jueony", expected: "저장 결과를 확인할 수 없습니다.", button: IDOK.0,
            }];
            with_file_modals(hwnd, steps, None, || assert!(!state.save_file(hwnd, true)));
            assert!(FORM_SAVE_REQUEST.take().is_none());
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().file_path(), Some(original.as_path()));
            assert_eq!(state.preview.borrow().dirty_version(), Some(dirty));
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, "A");
            assert_eq!(fs::read(&original).unwrap(), original_bytes);
            let published = fs::read(&parked).unwrap();
            assert_eq!(fs::read(&target).unwrap(), published);
            assert_eq!(state.document_file_session().save(Some(target.clone())).err(), Some(FileError::TargetExists));
            assert_eq!(fs::read(&target).unwrap(), published);
            let reopened = editor.open_file(target).unwrap();
            assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index: 0 }), Ok("A"));
            assert_eq!(fs::read_dir(&parent).unwrap().count(), 3, "staged file leaked");
        }
    });
}

#[test]
fn plain_open_picker_rejects_same_bytes_replacement_during_dirty_confirmation() {
    on_worker_desktop("plain_open_picker_rejects_same_bytes_replacement_during_dirty_confirmation", || {
        use crate::profile_directory::MACRO_TEST_PROFILE;
        use jueony_editor_native::{Paragraph, open};

        let scratch = tempfile::tempdir().unwrap();
        let previous_profile = MACRO_TEST_PROFILE.replace(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();

        for extension in ["hwp", "hwpx"] {
            let source = scratch.path().join(format!("source.{extension}"));
            let selected = scratch.path().join(format!("selected.{extension}"));
            let moved = scratch.path().join(format!("moved.{extension}"));
            let mut editor = open();
            let baseline = editor.create_document().unwrap();
            editor.save_new_file(baseline, source.clone()).unwrap();
            let original = fs::read(&source).unwrap();
            fs::copy(&source, &selected).unwrap();

            assert!(state.create_document_tab(hwnd, Some(source.clone())));
            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(usize::from(b'A'))), Some(LPARAM(1))); }
            let dirty = state.preview.borrow().dirty_version().unwrap();
            let tab = state.active_document_tab().unwrap();
            let steps = vec![
                Step::PlainOpenConfirmation,
                Step::Message {
                    title: "Jueony",
                    expected: "열기 확인 중 선택한 파일이 변경되었습니다. 파일을 다시 선택하세요.",
                    button: IDOK.0,
                },
            ];
            open_menu(hwnd, selected.clone(), steps, Some((selected.clone(), moved.clone())));

            assert_eq!(state.active_document_tab(), Some(tab));
            assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
            assert_eq!(state.preview.borrow().dirty_version(), Some(dirty));
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, "A");
            for path in [source, selected, moved] {
                assert_eq!(fs::read(&path).unwrap(), original);
                let reopened = editor.open_file(path).unwrap();
                assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index: 0 }), Ok(""));
            }
        }
        drop(window);
        MACRO_TEST_PROFILE.set(previous_profile);
    });
}

#[test]
fn n043_plain_open_revalidates_the_destination_after_dirty_confirmation() {
    on_worker_desktop("n043_plain_open_revalidates_the_destination_after_dirty_confirmation", || {
        use crate::profile_directory::MACRO_TEST_PROFILE;
        use jueony_editor_native::Paragraph;

        let scratch = tempfile::tempdir().unwrap();
        let previous_profile = MACRO_TEST_PROFILE.replace(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let (state, hwnd) = (&window.state, window.hwnd);
        state.enable_document_tabs(hwnd).unwrap();
        const NOTICE: &str = "저장 확인 중 문서가 바뀌었습니다. 다시 시도하세요.";
        for extension in ["hwp", "hwpx"] {
            let source = scratch.path().join(format!("original.{extension}"));
            let selected = scratch.path().join(format!("selected.{extension}"));
            let neighbor = scratch.path().join(format!("neighbor.{extension}"));
            let next = scratch.path().join(format!("next.{extension}"));
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            editor.save_new_file(blank, source.clone()).unwrap();
            let original = fs::read(&source).unwrap();
            for path in [&selected, &neighbor, &next] {
                fs::write(path, &original).unwrap();
            }

            assert!(state.create_document_tab(hwnd, Some(source.clone())));
            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(usize::from(b'A'))), Some(LPARAM(1))); }
            let tab = state.active_document_tab().unwrap();
            let before = state.preview.borrow().dirty_version().unwrap();
            open_menu(hwnd, selected.clone(), vec![Step::ChangePlainOpenDestination {
                change: OpenDestinationChange::Append, button: IDYES.0,
            }], None);
            let after = {
                let preview = state.preview.borrow();
                let dirty = preview.dirty_version().unwrap();
                assert_eq!(dirty.document, before.document);
                assert_eq!(dirty.revision, before.revision + 1);
                assert_eq!(preview.file_path(), Some(source.as_path()));
                assert_eq!(preview.paragraph_snapshot().unwrap().text, "AB");
                assert_eq!(preview.notice(), Some(NOTICE));
                dirty
            };
            assert_eq!(state.active_document_tab(), Some(tab));
            assert_eq!(fs::read(&source).unwrap(), original, "a stale Yes must not save the revised document");

            open_menu(hwnd, selected.clone(), vec![Step::ChangePlainOpenDestination {
                change: OpenDestinationChange::NewTab(neighbor.clone()), button: IDNO.0,
            }], None);
            assert_ne!(state.active_document_tab(), Some(tab));
            {
                let preview = state.preview.borrow();
                assert_eq!(preview.file_path(), Some(neighbor.as_path()));
                assert_eq!(preview.paragraph_snapshot().unwrap().text, "");
                assert!(!preview.has_unsaved_changes());
                assert_eq!(preview.notice(), Some(NOTICE));
            }
            state.cycle_document_tab(hwnd, true);
            assert_eq!(state.active_document_tab(), Some(tab));
            {
                let preview = state.preview.borrow();
                assert_eq!(preview.file_path(), Some(source.as_path()));
                assert_eq!(preview.dirty_version(), Some(after));
                assert_eq!(preview.paragraph_snapshot().unwrap().text, "AB");
            }
            for path in [&source, &neighbor, &selected, &next] {
                assert_eq!(fs::read(path).unwrap(), original);
            }

            let respond = |path, button| open_menu(hwnd, path, vec![Step::Message {
                title: "Jueony", expected: "저장하지 않은 변경 사항이 있습니다.", button,
            }], None);
            let assert_attached = |path: &std::path::Path| {
                let preview = state.preview.borrow();
                assert_eq!(state.active_document_tab(), Some(tab));
                assert_eq!(preview.file_path(), Some(path));
                assert_eq!(preview.paragraph_snapshot().unwrap().text, "");
                assert!(!preview.has_unsaved_changes());
            };

            respond(selected.clone(), IDYES.0);
            assert_attached(&selected);
            assert_ne!(state.preview.borrow().document_version().document, after.document);
            let saved = fs::read(&source).unwrap();
            assert_ne!(saved, original);
            let read_back = editor.open_file(source.clone()).unwrap();
            assert_eq!(editor.paragraph(read_back, Paragraph { section: 0, index: 0 }), Ok("AB"));
            assert_eq!(fs::read(&selected).unwrap(), original);

            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(usize::from(b'C'))), Some(LPARAM(1))); }
            let discarded = state.preview.borrow().dirty_version().unwrap();
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, "C");
            respond(next.clone(), IDNO.0);
            assert_attached(&next);
            assert_ne!(state.preview.borrow().document_version().document, discarded.document);
            assert_eq!(fs::read(&source).unwrap(), saved);
            for path in [&selected, &neighbor, &next] {
                assert_eq!(fs::read(path).unwrap(), original);
            }
            println!("{extension}: owned Shell picker rejects stale Yes/No and accepts unchanged Yes/No");
        }
        drop(window);
        MACRO_TEST_PROFILE.set(previous_profile);
    });
}

#[test]
fn native_protected_open_menu_hwp() {
    on_worker_desktop("native_protected_open_menu_hwp", || exercise(DocumentFormat::Hwp, "hwp", "형식 HWP
페이지 1쪽", None));
}

#[test]
fn native_protected_open_menu_hwpx() {
    on_worker_desktop("native_protected_open_menu_hwpx", || exercise(DocumentFormat::Hwpx, "hwpx", "형식 HWPX
페이지 1쪽", None));
}

#[test]
fn native_protected_first_page_hwp() {
    on_worker_desktop("native_protected_first_page_hwp", || exercise(DocumentFormat::Hwp, "hwp", "", Some(1)));
}

#[test]
fn native_protected_first_page_hwpx() {
    on_worker_desktop("native_protected_first_page_hwpx", || exercise(DocumentFormat::Hwpx, "hwpx", "", Some(1)));
}

#[test]
fn native_protected_selected_page_hwp() {
    on_worker_desktop("native_protected_selected_page_hwp", || exercise(DocumentFormat::Hwp, "hwp", "", Some(2)));
}

#[test]
fn native_protected_selected_page_hwpx() {
    on_worker_desktop("native_protected_selected_page_hwpx", || exercise(DocumentFormat::Hwpx, "hwpx", "", Some(2)));
}

#[test]
fn native_protected_edit_copy_hwp() {
    on_worker_desktop("native_protected_edit_copy_hwp", || exercise_case(DocumentFormat::Hwp, "hwp", "", None, ExerciseAction::Copy));
}

#[test]
fn native_protected_edit_copy_hwpx() {
    on_worker_desktop("native_protected_edit_copy_hwpx", || exercise_case(DocumentFormat::Hwpx, "hwpx", "", None, ExerciseAction::Copy));
}

#[test]
fn native_protected_save_original_hwp() {
    on_worker_desktop("native_protected_save_original_hwp", || exercise_case(DocumentFormat::Hwp, "hwp", "", None, ExerciseAction::SaveOriginal));
}

#[test]
fn native_protected_save_original_hwpx() {
    on_worker_desktop("native_protected_save_original_hwpx", || exercise_case(DocumentFormat::Hwpx, "hwpx", "", None, ExerciseAction::SaveOriginal));
}

#[test]
fn native_protected_change_password_hwp() {
    on_worker_desktop("native_protected_change_password_hwp", || exercise_case(DocumentFormat::Hwp, "hwp", "형식 HWP\n페이지 1쪽", None, ExerciseAction::ChangePassword));
}

#[test]
fn native_protected_change_password_hwpx() {
    on_worker_desktop("native_protected_change_password_hwpx", || exercise_case(DocumentFormat::Hwpx, "hwpx", "형식 HWPX\n페이지 1쪽", None, ExerciseAction::ChangePassword));
}

#[test]
fn native_protected_unprotected_copy_hwp() {
    on_worker_desktop("native_protected_unprotected_copy_hwp", || exercise_case(DocumentFormat::Hwp, "hwp", "", None, ExerciseAction::UnprotectedCopy));
}

#[test]
fn native_protected_unprotected_copy_hwpx() {
    on_worker_desktop("native_protected_unprotected_copy_hwpx", || exercise_case(DocumentFormat::Hwpx, "hwpx", "", None, ExerciseAction::UnprotectedCopy));
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExerciseAction { Inspect, Copy, SaveOriginal, ChangePassword, UnprotectedCopy }

fn exercise(format: DocumentFormat, extension: &str, expected_summary: &'static str, preview_page: Option<u32>) {
    exercise_case(format, extension, expected_summary, preview_page, ExerciseAction::Inspect);
}

fn exercise_case(format: DocumentFormat, extension: &str, expected_summary: &'static str, preview_page: Option<u32>, action: ExerciseAction) {
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join(format!("source.{extension}"));
    let protected_root = if matches!(action, ExerciseAction::SaveOriginal | ExerciseAction::ChangePassword) {
        let root = scratch.path().join("protected-workspace");
        fs::create_dir(&root).unwrap();
        root
    } else {
        scratch.path().to_owned()
    };
    let protected = protected_root.join(format!("protected.{extension}"));
    let displaced = protected_root.join(format!("displaced.{extension}"));
    let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::Recovery).unwrap();
    let mut editor = jueony_editor_native::open();
    let document = editor.create_document().unwrap();
    editor.save_new_file(document, source.clone()).unwrap();
    let password = Zeroizing::new([b'a'; 16]);
    let with_text = editor.replace_text(jueony_editor_native::ReplaceText {
        version: document,
        range: jueony_editor_native::TextRange {
            paragraph: jueony_editor_native::Paragraph { section: 0, index: 0 },
            bytes: 0..0,
        },
        replacement: if matches!(action, ExerciseAction::Copy | ExerciseAction::SaveOriginal) { "보호 미리보기 보호" }
            else if preview_page == Some(2) { "첫째본문둘째본문" } else { "보호 미리보기" },
    }).unwrap();
    let with_text = if preview_page == Some(2) {
        let split = editor.insert_page_break(with_text, jueony_editor_native::TextPosition {
            paragraph: jueony_editor_native::Paragraph { section: 0, index: 0 },
            byte: "첫째본문".len(),
        }).unwrap();
        editor.set_body_character_format(jueony_editor_native::FormatBodyText {
            version: split.version,
            range: jueony_editor_native::TextRange {
                paragraph: jueony_editor_native::Paragraph { section: 0, index: 1 },
                bytes: 0.."둘째본문".len(),
            },
            format: jueony_editor_native::CharacterFormat {
                weight: Some(jueony_editor_native::FontWeight::Bold),
                slant: Some(jueony_editor_native::FontSlant::Italic),
            },
        }).unwrap()
    } else { with_text };
    editor.export_password_protected_copy(with_text, protected.clone(), format, &*password, &*password).unwrap();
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
    let assert_state = |protected_bytes: &[u8]| {
        assert_eq!(state.active_document_tab(), tab);
        let preview = state.preview.borrow();
        assert_eq!(preview.file_path(), Some(source.as_path()));
        assert_eq!(preview.dirty_version(), Some(dirty));
        assert_eq!(preview.text_snapshot().unwrap().text, "한");
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(fs::read(&protected).unwrap(), protected_bytes);
        assert_eq!(store.drafts().unwrap(), vec![draft_id.clone()]);
        let mut restored_editor = jueony_editor_native::open();
        let restored = store.read(&draft_id).unwrap().unwrap().restore(&mut restored_editor).unwrap();
        assert_eq!(restored_editor.paragraph(restored, jueony_editor_native::Paragraph { section: 0, index: 0 }).unwrap(), "한");
    };
    let assert_preserved = || assert_state(&cipher);

    if action == ExerciseAction::UnprotectedCopy {
        use jueony_editor_native::workspaces::WorkspaceCommand;
        let root = scratch.path().join("output");
        fs::create_dir(&root).unwrap();
        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut workspace = WorkspaceStore::open(&directory).unwrap();
        workspace.apply(WorkspaceCommand::CreateWorkspace { name: "사본을 저장할 합성 업무" }).unwrap();
        let owner = workspace.state().active_workspace().unwrap();
        workspace.set_work_root(owner, Some(&root)).unwrap();
        workspace.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap();
        let other = workspace.state().active_workspace().unwrap();
        workspace.apply(WorkspaceCommand::SwitchWorkspace { workspace: owner }).unwrap();
        let target = root.join(format!("plain.{extension}"));
        let rejected = root.join(format!("rejected.{extension}"));
        let taken = root.join(format!("taken.{extension}"));
        let error = |expected| Step::Message { title: "Jueony", expected, button: IDOK.0 };
        let approval = |path: &std::path::Path, accept| {
            let canonical = root.canonicalize().unwrap().join(path.file_name().unwrap());
            Step::UnprotectedCopyApproval { accept, expected: format!(
                "새 사본에 암호가 설정되지 않습니다. 이 경로에 저장하시겠습니까?\n\n원본: {}\n사본: {}",
                protected.display(), canonical.display(),
            ) }
        };
        let run = |path: &std::path::Path, cancel_picker, steps, replacement| {
            PASSWORD_FILTER_EXPECTED.set(Some(format));
            FORM_SAVE_REQUEST.set(Some((path.to_owned(), cancel_picker)));
            open_menu(hwnd, protected.clone(), steps, replacement);
            assert!(FORM_SAVE_REQUEST.take().is_none());
            assert!(PASSWORD_FILTER_EXPECTED.take().is_none());
        };
        run(&rejected, true, vec![Step::UnprotectedCopy], None);
        for steps in [
            vec![Step::UnprotectedCopy, approval(&rejected, false)],
            vec![Step::UnprotectedCopy, approval(&rejected, true), Step::CurrentPassword(PasswordAction::Cancel)],
            vec![Step::UnprotectedCopy, approval(&rejected, true), Step::CurrentPassword(PasswordAction::Wrong),
                error("현재 암호를 확인할 수 없습니다")],
        ] {
            run(&rejected, false, steps, None);
            assert!(!rejected.exists());
            assert_preserved();
        }
        let taken_path = taken.clone();
        BEFORE_ORIGINAL_PASSWORD_RESPONSE.set(Some(Box::new(move || fs::write(taken_path, b"late target").unwrap())));
        run(&taken, false, vec![Step::UnprotectedCopy, approval(&taken, true), Step::CurrentPassword(PasswordAction::Correct),
            error("같은 이름의 파일이 있습니다")], None);
        assert_eq!(fs::read(&taken).unwrap(), b"late target");
        assert_preserved();

        run(&rejected, false, vec![Step::UnprotectedCopy, approval(&rejected, true),
            Step::CurrentPassword(PasswordAction::Replace), error("선택한 보호 문서가 변경되었습니다")],
            Some((protected.clone(), displaced.clone())));
        assert_eq!(fs::read(&displaced).unwrap(), cipher);
        assert!(!rejected.exists());
        assert_preserved();

        let workspace_path = directory.clone();
        BEFORE_ORIGINAL_PASSWORD_RESPONSE.set(Some(Box::new(move || {
            WorkspaceStore::open(&workspace_path).unwrap()
                .apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        })));
        run(&rejected, false, vec![Step::UnprotectedCopy, approval(&rejected, true),
            Step::CurrentPassword(PasswordAction::Correct), error("사본 승인 중 업무 상태가 변경되었습니다")], None);
        assert!(!rejected.exists());
        assert_preserved();
        WorkspaceStore::open(&directory).unwrap().apply(WorkspaceCommand::SwitchWorkspace { workspace: owner }).unwrap();

        run(&target, false, vec![Step::UnprotectedCopy, approval(&target, true),
            Step::CurrentPassword(PasswordAction::Correct)], None);
        let plain = editor.open_file(target).unwrap();
        assert_eq!(editor.paragraph(plain, jueony_editor_native::Paragraph { section: 0, index: 0 }).unwrap(), "보호 미리보기");
        assert!(BEFORE_ORIGINAL_PASSWORD_RESPONSE.take().is_none());
        assert_preserved();
        command(hwnd, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
        return;
    }

    if action == ExerciseAction::ChangePassword {
        use jueony_editor_native::workspaces::WorkspaceCommand;
        use std::{os::windows::fs::OpenOptionsExt, rc::Rc};
        let approval = |accept| Step::OriginalApproval {
            path: protected.to_str().unwrap().to_owned(), accept, change_password: true,
        };
        let error = |expected| Step::Message { title: "Jueony", expected, button: IDOK.0 };
        let run = |steps, exchange| open_menu(hwnd, protected.clone(), steps, exchange);
        let change = || vec![Step::ChangePassword, approval(true), Step::CurrentPassword(PasswordAction::Correct),
            Step::NewPassword { cancel: false }];
        for steps in [
            vec![Step::ChangePassword, approval(false)],
            vec![Step::ChangePassword, approval(true), Step::CurrentPassword(PasswordAction::Cancel)],
            vec![Step::ChangePassword, approval(true), Step::CurrentPassword(PasswordAction::Wrong), error("현재 암호를 확인할 수 없습니다")],
            vec![Step::ChangePassword, approval(true), Step::CurrentPassword(PasswordAction::Correct), Step::NewPassword { cancel: true }],
        ] {
            run(steps, None);
            assert_preserved();
        }
        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&protected).unwrap();
        let mut steps = change();
        steps.push(error("파일 잠금과 쓰기 권한을 확인하세요."));
        run(steps, None);
        assert_preserved();
        drop(lock);

        let mut steps = change();
        steps.push(error("선택한 보호 문서가 변경되었습니다"));
        run(steps, Some((protected.clone(), displaced.clone())));
        assert_preserved();
        assert_eq!(fs::read(&displaced).unwrap(), cipher);

        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&directory).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 원본 업무" }).unwrap();
        let owner = store.state().active_workspace().unwrap();
        store.set_work_root(owner, Some(&protected_root)).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 인수 업무" }).unwrap();
        let other = store.state().active_workspace().unwrap();
        let profile_path = directory.clone();
        let root_path = protected_root.clone();
        BEFORE_ORIGINAL_PASSWORD_RESPONSE.set(Some(Box::new(move || {
            let mut store = WorkspaceStore::open(&profile_path).unwrap();
            store.set_work_root(owner, None).unwrap();
            store.set_work_root(other, Some(&root_path)).unwrap();
            eprintln!("protected-open stage=password-change-owner-transferred");
        })));
        let mut steps = change();
        steps.push(error("원본과 업무 소유를 다시 확인하세요."));
        run(steps, None);
        assert!(BEFORE_ORIGINAL_PASSWORD_RESPONSE.take().is_none());
        assert_preserved();

        let run_verified_reopen = || {
            run(vec![Step::Password(PasswordAction::Correct), error("암호를 확인할 수 없거나")], None);
            run(vec![Step::Password(PasswordAction::Wrong),
                Step::Message { title: "보호 문서 정보", expected: expected_summary, button: IDOK.0 }], None);
        };
        run(change(), None);
        let saved = fs::read(&protected).unwrap();
        assert_ne!(saved, cipher);
        run_verified_reopen();
        assert_state(&saved);

        // Start a new transaction with the original synthetic credentials.
        fs::write(&protected, &cipher).unwrap();
        let readback_lock = Rc::new(RefCell::new(None));
        let locked = readback_lock.clone();
        jueony_editor_native::observe_next_save_readback(move |path| {
            *locked.borrow_mut() = Some(fs::OpenOptions::new().write(true).share_mode(7).open(path).unwrap());
            eprintln!("protected-open stage=password-change-readback-blocked");
        });
        let mut steps = change();
        steps.push(error("원본을 다시 열어 변경 내용을 확인하세요."));
        run(steps, None);
        assert!(readback_lock.borrow_mut().take().is_some());
        let observed = fs::read(&protected).unwrap();
        run_verified_reopen();
        assert_state(&observed);
        assert_eq!(fs::read(displaced).unwrap(), cipher);
        command(hwnd, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
        return;
    }

    if action == ExerciseAction::SaveOriginal {
        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations};
        use std::os::windows::fs::OpenOptionsExt;
        use super::super::window_document_view::PROTECTED_ORIGINAL_UNVERIFIED_RESPONSE;

        let selection = || Step::Password(PasswordAction::EditCopy { wrong: false });
        let replacement = |expected| Step::CopyReplacement { expected: Some(expected), original: true };
        let approval = |accept| Step::OriginalApproval { path: protected.to_str().unwrap().to_owned(), accept, change_password: false };
        let error = |expected| Step::Message { title: "Jueony", expected, button: IDOK.0 };
        let run = |steps, exchange| open_menu(hwnd, protected.clone(), steps, exchange);
        let format = match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        let assert_encrypted_body = |expected: &str| {
            let bytes = fs::read(&protected).unwrap();
            assert!(matches!(rhwp_wrap::open_document(&bytes), Err(rhwp_wrap::OpenDocumentError::ProtectedDocument)));
            let page = rhwp_wrap::password_protected_first_page(&bytes, format, &*password).unwrap();
            assert_eq!(page.text.iter().map(|run| run.text.as_str()).collect::<String>(), expected);
            assert_state(&bytes);
        };
        run(vec![selection(), replacement("미리보기"), approval(false)], None);
        assert_preserved();
        for (action, message) in [
            (PasswordAction::Cancel, None),
            (PasswordAction::Wrong, Some("보호 원본의 현재 암호를 확인할 수 없습니다.")),
        ] {
            let mut steps = vec![selection(), replacement("미리보기"), approval(true), Step::Reauthenticate(action)];
            steps.extend(message.map(error));
            run(steps, None);
            assert_preserved();
        }
        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&protected).unwrap();
        run(vec![selection(), replacement("미리보기"), approval(true), Step::Reauthenticate(PasswordAction::Correct),
            error("파일 잠금과 쓰기 권한을 확인하세요.")], None);
        assert_preserved();
        drop(lock);

        run(vec![selection(), replacement("미리보기"), approval(true), Step::Reauthenticate(PasswordAction::Replace),
            error("선택한 보호 문서가 변경되었습니다")], Some((protected.clone(), displaced.clone())));
        assert_preserved();
        assert_eq!(fs::read(&displaced).unwrap(), cipher);

        run(vec![selection(), replacement("미리보기"), approval(true), Step::Reauthenticate(PasswordAction::Correct)], None);
        assert_encrypted_body("보호 편집 𐐷 보호");
        PROTECTED_ORIGINAL_UNVERIFIED_RESPONSE.set(true);
        run(vec![selection(), replacement(" 보호"), approval(true), Step::Reauthenticate(PasswordAction::Correct),
            error("원본을 다시 열어 변경 내용을 확인하세요.")], None);
        assert!(!PROTECTED_ORIGINAL_UNVERIFIED_RESPONSE.replace(false));
        assert_encrypted_body("보호 편집 𐐷편집 𐐷");
        assert_eq!(fs::read(&displaced).unwrap(), cipher);

        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&directory).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "합성 보호 원본 업무" }).unwrap();
        let owner = workspaces.state().active_workspace().unwrap();
        workspaces.set_work_root(owner, Some(&protected_root)).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "합성 인수 업무" }).unwrap();
        let other = workspaces.state().active_workspace().unwrap();
        let root = workspaces.state().workspace(owner).unwrap().work_root().unwrap();
        let policy = WorkspaceMutations::for_workspace(root, &directory, owner).unwrap();
        assert!(!policy.directory_is_protected(&FolderRelativePath::root()).unwrap());
        let before_policy_denial = fs::read(&protected).unwrap();
        let profile_path = directory.clone();
        BEFORE_ORIGINAL_PASSWORD_RESPONSE.set(Some(Box::new(move || {
            let workspaces = WorkspaceStore::open(&profile_path).unwrap();
            let root = workspaces.state().workspace(owner).unwrap().work_root().unwrap();
            WorkspaceMutations::for_workspace(root, &profile_path, owner).unwrap()
                .protect_directory(&FolderRelativePath::root(), true).unwrap();
            eprintln!("protected-open stage=synthetic-workspace-write-denied-after-approval");
        })));
        run(vec![selection(), replacement("보호"), approval(true), Step::Reauthenticate(PasswordAction::Correct),
            error("파일 잠금과 쓰기 권한을 확인하세요.")], None);
        assert!(BEFORE_ORIGINAL_PASSWORD_RESPONSE.take().is_none());
        assert!(policy.directory_is_protected(&FolderRelativePath::root()).unwrap());
        assert_state(&before_policy_denial);
        run(vec![selection(), replacement("보호"), error("파일 잠금과 쓰기 권한을 확인하세요.")], None);
        assert_state(&before_policy_denial);
        policy.protect_directory(&FolderRelativePath::root(), false).unwrap();

        for new_owner in [None, Some(other)] {
            let profile_path = directory.clone();
            let root_path = protected_root.clone();
            BEFORE_ORIGINAL_PASSWORD_RESPONSE.set(Some(Box::new(move || {
                let mut workspaces = WorkspaceStore::open(&profile_path).unwrap();
                workspaces.set_work_root(owner, None).unwrap();
                if let Some(new_owner) = new_owner {
                    workspaces.set_work_root(new_owner, Some(&root_path)).unwrap();
                }
                eprintln!("protected-open stage=synthetic-owner-changed-after-approval");
            })));
            run(vec![selection(), replacement("보호"), approval(true), Step::Reauthenticate(PasswordAction::Correct),
                error("원본과 업무 소유를 다시 확인하세요.")], None);
            assert!(BEFORE_ORIGINAL_PASSWORD_RESPONSE.take().is_none());
            assert_state(&before_policy_denial);
            let mut workspaces = WorkspaceStore::open(&directory).unwrap();
            if let Some(new_owner) = new_owner {
                workspaces.set_work_root(new_owner, None).unwrap();
            }
            workspaces.set_work_root(owner, Some(&protected_root)).unwrap();
        }

        let profile_path = directory.clone();
        let root_path = protected_root.clone();
        BEFORE_ORIGINAL_PASSWORD_RESPONSE.set(Some(Box::new(move || {
            let mut workspaces = WorkspaceStore::open(&profile_path).unwrap();
            workspaces.set_work_root(owner, None).unwrap();
            workspaces.set_work_root(owner, Some(&root_path)).unwrap();
            workspaces.apply(WorkspaceCommand::CreateThread { workspace: other, title: "무관한 합성 채팅" }).unwrap();
            eprintln!("protected-open stage=synthetic-same-owner-restored-after-approval");
        })));
        run(vec![selection(), replacement("보호"), approval(true), Step::Reauthenticate(PasswordAction::Correct)], None);
        assert!(BEFORE_ORIGINAL_PASSWORD_RESPONSE.take().is_none());
        assert_ne!(fs::read(&protected).unwrap(), before_policy_denial);
        assert_encrypted_body("편집 𐐷 편집 𐐷편집 𐐷");
        assert_eq!(fs::read(displaced).unwrap(), cipher);
        command(hwnd, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
        return;
    }

    if action == ExerciseAction::Copy {
        let run = |steps| open_menu(hwnd, protected.clone(), steps, None);
        let copy_password = || Step::Password(PasswordAction::EditCopy { wrong: false });
        let replace = || Step::CopyReplacement { expected: Some("미리보기"), original: false };
        let error = |expected| Step::Message { title: "Jueony", expected, button: IDOK.0 };
        let pick = |path: &std::path::Path, cancel| {
            PASSWORD_FILTER_EXPECTED.set(Some(format));
            FORM_SAVE_REQUEST.set(Some((path.to_owned(), cancel)));
        };
        let assert_picker_finished = || {
            assert!(FORM_SAVE_REQUEST.take().is_none());
            assert!(PASSWORD_FILTER_EXPECTED.take().is_none());
            assert!(AFTER_PASSWORD_COPY_SELECTION.take().is_none());
        };
        let rejected = scratch.path().join(format!("rejected.{extension}"));
        for steps in [
            vec![Step::Password(PasswordAction::EditCopy { wrong: true }), error("암호를 확인할 수 없거나")],
            vec![copy_password(), Step::CopyReplacement { expected: None, original: false }],
            vec![copy_password(), Step::CopyReplacement { expected: Some("보호"), original: false }, error("정확히 한 번")],
        ] {
            // Leave the actual Shell request queued so an unexpected picker cannot wait on input.
            pick(&rejected, true);
            run(steps);
            assert_eq!(FORM_SAVE_REQUEST.take(), Some((rejected.clone(), true)));
            assert_eq!(PASSWORD_FILTER_EXPECTED.take(), Some(format));
            assert!(!rejected.exists());
            assert_preserved();
        }
        pick(&rejected, true);
        run(vec![copy_password(), replace()]);
        assert_picker_finished();
        assert!(!rejected.exists());
        assert_preserved();

        let saved = scratch.path().join(format!("edited.{extension}"));
        pick(&saved, false);
        run(vec![copy_password(), replace()]);
        assert_picker_finished();
        let bytes = fs::read(&saved).unwrap();
        let wire = match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        assert!(matches!(rhwp_wrap::open_document(&bytes), Err(rhwp_wrap::OpenDocumentError::ProtectedDocument)));
        let page = rhwp_wrap::password_protected_first_page(&bytes, wire, &*password).unwrap();
        let text: String = page.text.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(text, "보호 편집 𐐷 보호");
        assert_preserved();

        pick(&rejected, false);
        let (original_path, moved_path) = (protected.clone(), displaced.clone());
        AFTER_PASSWORD_COPY_SELECTION.set(Some(Box::new(move || {
            eprintln!("protected-open stage=copy-save-returned");
            fs::rename(&original_path, &moved_path)
                .and_then(|()| fs::copy(&moved_path, &original_path)).unwrap();
        })));
        run(vec![copy_password(), replace(), error("선택한 보호 문서가 변경되었습니다")]);
        assert_picker_finished();
        assert!(!rejected.exists());
        assert_eq!(fs::read(displaced).unwrap(), cipher);
        assert_eq!(fs::read(saved).unwrap(), bytes);
        assert_preserved();
        command(hwnd, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
        return;
    }

    if let Some(number) = preview_page {
        if number == 2 {
            open_menu(hwnd, protected.clone(), vec![
                Step::Password(PasswordAction::Preview(3)),
                Step::Message { title: "Jueony", expected: "요청한 쪽이 문서 범위를 벗어났습니다", button: IDOK.0 },
            ], None);
            assert_preserved();
        }
        open_menu(hwnd, protected.clone(), vec![
            Step::Password(PasswordAction::Preview(number)), Step::Preview { number, replace: false },
        ], None);
        assert!(PROTECTED_PAGE_PAINTED.get() > 0);
        assert_preserved();
        open_menu(hwnd, protected.clone(), vec![
            Step::Password(PasswordAction::Preview(number)), Step::Preview { number, replace: true },
            Step::Message { title: "Jueony", expected: "다른 프로그램에서 파일을 변경했습니다", button: IDOK.0 },
        ], Some((protected.clone(), displaced.clone())));
        assert_eq!(PROTECTED_PAGE_PAINTED.get(), 0);
        assert_eq!(PROTECTED_PAGE_FONTS.get(), (0, 0));
        assert_eq!(fs::read(displaced).unwrap(), cipher);
        assert_preserved();
        command(hwnd, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
        return;
    }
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
