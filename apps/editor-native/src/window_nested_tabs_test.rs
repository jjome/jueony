use super::*;
use crate::profile_directory::{MACRO_TEST_PROFILE, ProfileDirectory};
use crate::window::{Window, on_test_desktop};
use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, workspaces::{WorkspaceCommand, WorkspaceStore}};
use std::{cell::Cell, time::{Duration, Instant}};
use windows::{core::PCWSTR, Win32::{Foundation::{HANDLE, WPARAM}, UI::WindowsAndMessaging::{
    GetWindow, GetWindowTextW, GW_ENABLEDPOPUP, GW_OWNER, IDOK, KillTimer, SW_SHOWNOACTIVATE,
    SendMessageW, SetDlgItemTextW, SetTimer, ShowWindow, WM_CLOSE, WM_COMMAND,
}}};

struct Drive {
    stage: u8,
    parent_window: Option<HWND>,
    scenario: &'static str,
    child: bool,
    parent: bool,
    deadline: Instant,
}

thread_local! {
    static DRIVER: Cell<Option<Drive>> = const { Cell::new(None) };
    static PATH: std::cell::RefCell<std::path::PathBuf> = const { std::cell::RefCell::new(std::path::PathBuf::new()) };
}

fn popup(owner: HWND, expected: &str) -> Option<HWND> {
    let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok()?;
    if popup == owner || unsafe { GetWindow(popup, GW_OWNER) }.ok() != Some(owner) { return None; }
    let mut title = [0u16; 64];
    let length = unsafe { GetWindowTextW(popup, &mut title) } as usize;
    (String::from_utf16_lossy(&title[..length]) == expected).then_some(popup)
}

fn submit(dialog: HWND, input: Option<&str>) {
    if let Some(input) = input {
        let units: Vec<_> = input.encode_utf16().chain([0]).collect();
        unsafe {
            SetDlgItemTextW(dialog, 610, PCWSTR(units.as_ptr())).unwrap();
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
        }
    } else {
        unsafe { SendMessageW(dialog, WM_CLOSE, None, None); }
    }
}

unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWLP_USERDATA};
    let Some(mut driver) = DRIVER.take() else { return };
    let Some(parent) = driver.parent_window.or_else(|| popup(owner, "문단 탭 위치")) else { DRIVER.set(Some(driver)); return };
    let child = popup(parent, "구역 기본 탭 간격");
    if Instant::now() >= driver.deadline {
        let _ = unsafe { KillTimer(Some(owner), timer) };
        if let Some(child) = child { submit(child, None); }
        submit(parent, None);
        DRIVER.set(Some(driver));
        return;
    }
    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
    match (driver.stage, child) {
        (0, _) => {
            driver.stage = 1;
            driver.parent_window = Some(parent);
            DRIVER.set(Some(driver));
            unsafe { SendMessageW(parent, WM_COMMAND, Some(WPARAM(crate::story_dialog::CHILD_ACTION.into())), None); }
        }
        (1, Some(child)) => {
            if driver.scenario == "child-stale" {
                state.preview.borrow_mut().move_horizontal(crate::window::Direction::Right, false);
            }
            let apply = driver.child;
            let spacing = if driver.scenario == "no-op" {
                state.preview.borrow().current_section_tabs().unwrap().2.0.to_string()
            } else {
                "6500".to_owned()
            };
            driver.stage = 2;
            DRIVER.set(Some(driver));
            submit(child, apply.then_some(&spacing));
        }
        (2, None) => {
            let _ = unsafe { KillTimer(Some(owner), timer) };
            let input = driver.parent.then_some("자동왼쪽:0; 자동오른쪽:1; 7200:왼쪽:0");
            match driver.scenario {
                "selection" => state.preview.borrow_mut().move_horizontal(crate::window::Direction::Right, false),
                "revision" => { assert!(state.preview.borrow_mut().insert_character('X')); }
                "tab" => assert!(state.create_document_tab(owner, None)),
                "workspace" => {
                    let path = PATH.with_borrow(Clone::clone);
                    let mut store = WorkspaceStore::open(&path).unwrap();
                    let name = format!("합성 업무 {}", store.state().revision());
                    store.apply(WorkspaceCommand::CreateWorkspace { name: &name }).unwrap();
                }
                "file" => PATH.with_borrow(|path| {
                    let old = path.with_extension("displaced");
                    std::fs::rename(path, &old).unwrap();
                    std::fs::copy(old, path).unwrap();
                }),
                "tsf" => {
                    state.attach_tsf(owner);
                    let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                    assert!(service.start().unwrap());
                }
                "lock" => {
                    state.attach_tsf(owner);
                    let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                    service.begin_write_lock();
                }
                _ => {}
            }
            submit(parent, input);
        }
        _ => DRIVER.set(Some(driver)),
    }
}

#[test]
fn g120_nested_paragraph_tabs_win32_approve_only_owned_change() {
    use crate::window::MenuCommand;
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    on_test_desktop("G120NestedTabs", |desktop| {
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
        let workspace = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        state.load_view_profile(profile);
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let menu = |command: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None) };
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph, byte: 0 };
        let blank = editor.create_document().unwrap();
        let text = "앞한🙂뒤";
        let fixture = editor.paste_body(blank, at, at, &format!("{text}\n이웃")).unwrap().version;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(fixture, format).unwrap();
            for (scenario, child, parent) in [
                ("both", true, true), ("child-only", true, false), ("parent-only", false, true),
                ("cancel", false, false), ("no-op", true, true), ("child-stale", true, true), ("selection", true, true),
                ("revision", true, true), ("tab", true, true), ("workspace", true, true),
                ("file", true, true), ("tsf", true, true), ("lock", true, true),
            ] {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(hwnd, Some(path.clone())));
                let before = state.preview.borrow().current_paragraph_tabs().unwrap();
                let section = state.preview.borrow().current_section_tabs().unwrap().2;
                PATH.replace(if scenario == "workspace" { workspace.clone() } else { path.clone() });
                DRIVER.set(Some(Drive { stage: 0, parent_window: None, scenario, child, parent,
                    deadline: Instant::now() + Duration::from_secs(6) }));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 921, 20, Some(drive)) }, 0);
                menu(MenuCommand::ParagraphTabs);
                let _ = unsafe { KillTimer(Some(hwnd), 921) };
                assert!(DRIVER.take().is_none(), "{ext} {scenario}: nested dialog did not complete");
                if matches!(scenario, "tsf" | "lock") {
                    let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                    if scenario == "tsf" {
                        assert!(state.tsf_is_composing());
                        service.end().unwrap();
                    } else {
                        service.end_write_lock();
                    }
                }
                if scenario == "tab" { state.cycle_document_tab(hwnd, true); }
                let section_changed = child && !matches!(scenario, "child-stale" | "no-op");
                let paragraph_changed = matches!(scenario, "both" | "parent-only" | "no-op");
                let steps = u64::from(section_changed) + u64::from(paragraph_changed) + u64::from(scenario == "revision");
                let current = state.preview.borrow().current_paragraph_tabs().unwrap();
                assert_eq!(current.0.revision, before.0.revision + steps, "{ext} {scenario}: {:?}", state.preview.borrow().notice());
                assert_eq!(state.preview.borrow().current_section_tabs().unwrap().2, if section_changed { PageLength(6500) } else { section });
                if paragraph_changed { assert_eq!(current.2.stops[0].position, 7200); }
                else { assert_eq!(current.2, before.2); }
                if matches!(scenario, "both" | "child-only" | "parent-only" | "no-op") {
                    let output = scratch.path().join(format!("{scenario}-saved.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let saved = editor.open_file(output).unwrap();
                    assert_eq!(editor.paragraph(saved, paragraph), Ok(text));
                    assert_eq!(editor.paragraph(saved, Paragraph { index: 1, ..paragraph }), Ok("이웃"));
                    assert_eq!(editor.paragraph_tabs(saved, paragraph), Ok(current.2));
                    assert_eq!(editor.section_default_tab_spacing(saved, 0), Ok(if section_changed { PageLength(6500) } else { section }));
                }
                if steps == 2 {
                    menu(MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().current_section_tabs().unwrap().2, PageLength(6500));
                    assert_eq!(state.preview.borrow().current_paragraph_tabs().unwrap().2, before.2);
                }
                if steps > 0 { menu(MenuCommand::Undo); }
                assert_eq!(state.preview.borrow().current_paragraph_tabs().unwrap().2, before.2);
                assert_eq!(state.preview.borrow().current_section_tabs().unwrap().2, section);
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(path).unwrap(), bytes);
                println!("{ext} {scenario}: {steps} history entries");
            }
            let path = scratch.path().join(format!("standalone.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            let original = state.preview.borrow().current_section_tabs().unwrap();
            crate::window::window_tabs_test::drive_single_line_dialog(&window, MenuCommand::SectionDefaultTabs,
                "구역 기본 탭 간격", Some("6400"), None);
            let edited = state.preview.borrow().current_section_tabs().unwrap();
            assert_eq!((edited.0.revision, edited.2), (original.0.revision + 1, PageLength(6400)));
            menu(MenuCommand::Undo);
            assert_eq!(state.preview.borrow().current_section_tabs().unwrap().2, original.2);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            println!("{ext} standalone section tabs: verified");
        }
    });
}
