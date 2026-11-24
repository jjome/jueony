use super::*;
use crate::{
    file_dialog::modal_test::FORM_SAVE_REQUEST,
    profile_directory::MACRO_TEST_PROFILE,
};
use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange, workspaces::{WorkspaceChange, WorkspaceCommand}};
use sha2::{Digest, Sha256};
use std::{collections::VecDeque, time::{Duration, Instant}};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GW_OWNER, GetDlgItem, GetWindow, IDCANCEL, IDOK, KillTimer, LB_SETCURSEL,
    LBN_SELCHANGE, PostQuitMessage, SendDlgItemMessageW, SendMessageW, SetDlgItemTextW, SetTimer,
};

struct ModalSteps {
    steps: VecDeque<(Vec<u16>, usize)>,
    deadline: Instant,
}

thread_local! {
    static STEPS: RefCell<Option<ModalSteps>> = const { RefCell::new(None) };
}

unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
    let item = STEPS.with_borrow_mut(|state| {
        let state = state.as_mut()?;
        let (title, command) = state.steps.front()?;
        let popup = unsafe {
            FindWindowExW(None, None, w!("#32770"), PCWSTR(title.as_ptr())).ok()
                .filter(|popup| GetWindow(*popup, GW_OWNER).ok() == Some(owner))
        };
        if let Some(popup) = popup {
            let command = *command;
            state.steps.pop_front();
            Some((popup, command))
        } else {
            if Instant::now() > state.deadline {
                unsafe { PostQuitMessage(1); }
            }
            None
        }
    });
    if let Some((popup, command)) = item {
        unsafe {
            if command == 622 {
                let _ = SendDlgItemMessageW(popup, 611, LB_SETCURSEL, WPARAM(0), LPARAM(0));
                let _ = SendMessageW(popup, WM_COMMAND, Some(WPARAM(611 | (LBN_SELCHANGE as usize) << 16)), Some(LPARAM(0)));
            } else if GetDlgItem(Some(popup), 592).is_ok() {
                SetDlgItemTextW(popup, 592, w!("term=검토 완료")).unwrap();
            }
            let _ = SendMessageW(popup, WM_COMMAND, Some(WPARAM(command)), Some(LPARAM(0)));
        }
    }
}

fn run_menu(window: &Window, approval: Option<bool>, output: Option<(PathBuf, bool)>) {
    let mut steps = VecDeque::from([("저장된 반복 치환", 622)]);
    if let Some(approved) = approval {
        steps.push_back(("본문 반복 치환", IDOK.0 as usize));
        steps.push_back(("업무 양식 사본 확인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize));
    }
    STEPS.set(Some(ModalSteps {
        steps: steps.into_iter().map(|(title, command)| (title.encode_utf16().chain([0]).collect(), command)).collect(),
        deadline: Instant::now() + Duration::from_secs(10),
    }));
    let pick_expected = approval == Some(true);
    FORM_SAVE_REQUEST.set(output);
    let timer = unsafe { SetTimer(Some(window.hwnd), 1, 20, Some(drive)) };
    assert_ne!(timer, 0);
    unsafe {
        SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::MacroLibrary as usize)), Some(LPARAM(0)));
        let _ = KillTimer(Some(window.hwnd), timer);
    }
    assert!(STEPS.take().unwrap().steps.is_empty());
    assert_eq!(FORM_SAVE_REQUEST.take().is_none(), pick_expected, "save dialog invocation");
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_business_form_menu_saves_only_approved_new_paths() {
    const REOPEN: &str = "JUEONY_NR23_REOPEN_COPY";
    if std::env::var_os(REOPEN).is_some() {
        on_test_desktop("BusinessFormReopen", |_| {
            let window = Window::create().unwrap();
            let path = PathBuf::from(std::env::var_os(REOPEN).unwrap());
            let profile = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(profile.path().to_owned()));
            window.state.open_document_path(window.hwnd, path.clone());
            let view = window.state.preview.borrow();
            assert_eq!(view.file_path(), Some(path.as_path()));
            assert_eq!(view.paragraph_snapshot().unwrap().text, "상태: 검토 완료");
        });
        return;
    }
    on_test_desktop("BusinessFormCopy", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspaces = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macros = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut store = WorkspaceStore::open(&workspaces).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 업무" }
        ).unwrap() else { panic!("workspace creation") };
        MacroStore::open(&macros).unwrap().save(workspace, "합성 양식", "PLACEHOLDER", "${term}").unwrap();

        let window = Window::create().unwrap();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        run_menu(&window, None, Some((scratch.path().join("unexpected.hwp"), true)));
        assert!(!scratch.path().join("unexpected.hwp").exists());
        assert_eq!(window.state.preview.borrow().notice(), Some("양식 원본을 먼저 파일로 저장하세요."));

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let template = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "상태: PLACEHOLDER",
            }).unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            editor.save_new_file(template, source.clone()).unwrap();
            let baseline = Sha256::digest(std::fs::read(&source).unwrap());
            window.state.open_document_path(window.hwnd, source.clone());
            let original_version = window.state.preview.borrow().paragraph_snapshot().unwrap().version;
            let target = scratch.path().join(format!("output.{ext}"));
            let occupied = scratch.path().join(format!("occupied.{ext}"));
            std::fs::write(&occupied, b"existing target").unwrap();

            run_menu(&window, Some(false), Some((target.clone(), true)));
            assert!(!target.exists());
            run_menu(&window, Some(true), Some((target.clone(), true)));
            assert!(!target.exists());
            run_menu(&window, Some(true), Some((occupied.clone(), false)));
            assert_eq!(window.state.preview.borrow().notice(), Some("같은 이름의 파일이 있습니다. 새 파일 이름을 선택하세요."));
            assert_eq!(std::fs::read(occupied).unwrap(), b"existing target");
            assert!(!target.exists());
            run_menu(&window, Some(true), Some((target.clone(), false)));
            assert_eq!(window.state.preview.borrow().file_path(), Some(target.as_path()));
            window.state.close_active_tab(window.hwnd);
            let again = scratch.path().join(format!("repeat.{ext}"));
            run_menu(&window, Some(true), Some((again.clone(), false)));
            assert_eq!(window.state.preview.borrow().file_path(), Some(again.as_path()));
            window.state.close_active_tab(window.hwnd);
            if format == DocumentFormat::Hwpx {
                let result = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "window::window_form_copy_test::native_business_form_menu_saves_only_approved_new_paths", "--ignored"])
                    .env(REOPEN, &again)
                    .status().unwrap();
                assert!(result.success());
            }
            let saved = editor.open_file(target).unwrap();
            assert!(editor.encode_document(saved, format).is_ok());
            assert_eq!(editor.paragraph(saved, paragraph).unwrap(), "상태: 검토 완료");
            unsafe {
                SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), Some(LPARAM(0)));
            }
            let view = window.state.preview.borrow();
            assert_eq!(view.file_path(), Some(source.as_path()));
            assert_eq!(view.paragraph_snapshot().unwrap().version, original_version);
            assert_eq!(view.paragraph_snapshot().unwrap().text, "상태: PLACEHOLDER");
            assert_eq!(Sha256::digest(std::fs::read(source).unwrap()), baseline);
        }
        let WorkspaceChange::WorkspaceCreated(other) = store.apply(
            WorkspaceCommand::CreateWorkspace { name: "별도 업무" }
        ).unwrap() else { panic!("workspace creation") };
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        assert!(MacroStore::open(&macros).unwrap().list(other).unwrap().is_empty());
        assert_eq!(MacroStore::open(&macros).unwrap().list(workspace).unwrap().len(), 1);
        MACRO_TEST_PROFILE.set(None);
    });
}
