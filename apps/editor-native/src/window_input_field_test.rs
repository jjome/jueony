use super::*;
use jueony_editor_native::Paragraph;
use windows::Win32::UI::Controls::EM_SETSEL;
use windows::Win32::UI::WindowsAndMessaging::{
    GetDlgItem, GetWindow, GetWindowTextW, GW_ENABLEDPOPUP, GW_OWNER, IDCANCEL, IDOK, SendMessageW,
};

#[path = "window_cell_input_field_test.rs"]
mod cell_input_field_test;

thread_local! {
    static DRIVER: Cell<Option<(&'static str, bool, Instant)>> = const { Cell::new(None) };
    static ORIGINAL: RefCell<Option<String>> = const { RefCell::new(None) };
}

const INPUT_RESTART_ROOT: &str = "JUEONY_N016_INPUT_SYNTHETIC_ROOT";
const INPUT_RESTART_TEST: &str = "window::window_input_field_test::input_field_restart_probe";
const FIELD_RANGES: [(&str, (usize, usize)); 4] = [
    ("full", (0, 5)), ("partial", (1, 3)), ("reverse", (3, 0)), ("caret", (3, 3)),
];

#[test]
fn native_input_field_selection_survives_restart_in_both_formats() {
    window_tabs_test::on_worker_desktop("native_input_field_selection_survives_restart_in_both_formats", || {
        use jueony_editor_native::{DocumentFormat, workspaces::WorkspaceCommand};
        let root = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
        let workspaces = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        WorkspaceStore::open(&workspaces).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "누름틀 검사 업무" }).unwrap();
        let window = Window::create().unwrap();
        window.state.load_view_profile(profile);
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        let mut editor = jueony_editor_native::open();
        let mut originals = Vec::new();
        let mut modified_on_disk = Vec::new();
        for (extension, format, bytes) in [
            ("hwp", DocumentFormat::Hwp, include_bytes!("../tests/fixtures/win32-input-field.hwp").as_slice()),
            ("hwpx", DocumentFormat::Hwpx, include_bytes!("../tests/fixtures/win32-input-field.hwpx").as_slice()),
        ] {
            let version = editor.open_document(bytes).unwrap();
            let field = editor.body_fields(version).unwrap().pop().unwrap();
            let updated = editor.replace_body_field_value(version, field.address, "가😀나다").unwrap();
            let source = editor.encode_document(updated, format).unwrap();
            for (label, range) in FIELD_RANGES {
                let path = root.path().join(format!("{label}.{extension}"));
                std::fs::write(&path, &source).unwrap();
                window.state.open_document_path(window.hwnd, path.clone());
                assert_eq!(visit_input_field(&window, Some(range)), range);
                let (version, field) = window.state.preview.borrow().input_field_at_caret().unwrap().unwrap();
                let saved = window.state.open_input_field_view(version, &field)
                    .unwrap_or_else(|| panic!("selection storage unavailable for {label}.{extension}"));
                assert_eq!(saved.range, Some((utf16_to_byte(&field.value, range.0), utf16_to_byte(&field.value, range.1))),
                    "selection storage for {label}.{extension}");
                originals.push((path, source.clone()));
            }
            std::fs::write(root.path().join(format!("copy.{extension}")), &source).unwrap();
            let stale_path = root.path().join(format!("changed.{extension}"));
            std::fs::write(&stale_path, &source).unwrap();
            window.state.open_document_path(window.hwnd, stale_path.clone());
            assert_eq!(visit_input_field(&window, Some((3, 0))), (3, 0));
            let emptied = editor.replace_body_field_value(updated, field.address, "").unwrap();
            let empty = editor.encode_document(emptied, format).unwrap();
            std::fs::write(root.path().join(format!("empty.{extension}")), &empty).unwrap();
            let changed = editor.replace_body_field_value(emptied, field.address, "나😀가다").unwrap();
            modified_on_disk.push((stale_path, editor.encode_document(changed, format).unwrap()));
        }
        unsafe { SendMessageW(window.hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(window.hwnd)).as_bool() });
        drop(window);
        for (path, bytes) in &modified_on_disk {
            std::fs::write(path, bytes).unwrap();
        }
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", INPUT_RESTART_TEST, "--nocapture"])
            .env(INPUT_RESTART_ROOT, root.path()).output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        assert!(result.status.success() && stdout.contains("1 passed"),
            "{stdout} {}", String::from_utf8_lossy(&result.stderr));
        for (path, bytes) in originals.into_iter().chain(modified_on_disk) {
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    });
}

fn utf16_to_byte(value: &str, offset: usize) -> usize {
    value.char_indices().map(|(byte, _)| byte).chain([value.len()])
        .find(|&byte| value[..byte].encode_utf16().count() == offset).unwrap()
}

fn position_input_field(window: &Window) {
    let hwnd = window.hwnd;
    unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
    window.state.preview.borrow_mut().return_from_story(TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 7 });
}

fn visit_input_field(window: &Window, range: Option<(usize, usize)>) -> (usize, usize) {
    position_input_field(window);
    let (before, field) = window.state.preview.borrow().input_field_at_caret().unwrap().unwrap();
    let read = super::window_footnote_test::exercise_story_modal_selection(window, MenuCommand::EditBodyInputField, range, false);
    assert_eq!(window.state.preview.borrow().input_field_at_caret().unwrap(), Some((before, field)));
    assert_eq!(unsafe { GetFocus() }, window.hwnd);
    read
}

#[test]
fn input_field_restart_probe() {
    if std::env::var_os(INPUT_RESTART_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(INPUT_RESTART_TEST, || {
        use jueony_editor_native::{view_preferences::ViewPreferencesStore, workspaces::WorkspaceCommand};
        let root = PathBuf::from(std::env::var_os(INPUT_RESTART_ROOT).unwrap());
        let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::ViewPreferences).unwrap();
        let workspaces = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let workspace = WorkspaceStore::open(&workspaces).unwrap().state().active_workspace().unwrap();
        let views = profile.ensure().unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        state.load_view_profile(profile);
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        for extension in ["hwp", "hwpx"] {
            for (label, expected) in FIELD_RANGES {
                let path = root.join(format!("{label}.{extension}"));
                state.open_document_path(window.hwnd, path.clone());
                assert_eq!(visit_input_field(&window, None), expected);
                if label == "reverse" {
                    let bytes = std::fs::read(&path).unwrap();
                    let store = ViewPreferencesStore::open_document(&views, workspace, &path.canonicalize().unwrap()).unwrap();
                    let saved = store.load_input_field_view().unwrap().value().unwrap();
                    let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
                    let mut editor = jueony_editor_native::open();
                    let version = editor.open_document(&bytes).unwrap();
                    let [owner] = editor.body_fields(version).unwrap().try_into().unwrap();
                    assert_eq!(saved.restore(fingerprint, &editor, version, &owner), Some((7, 0)));
                    let mut different = owner;
                    different.address.control += 1;
                    assert_eq!(saved.restore(fingerprint, &editor, version, &different), None);
                    assert_eq!(std::fs::read(path).unwrap(), bytes);
                }
                state.preview.borrow_mut().return_from_story(TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 });
                assert!(state.preview.borrow().input_field_at_caret().unwrap().is_none());
            }
            state.open_document_path(window.hwnd, root.join(format!("copy.{extension}")));
            assert_ne!(visit_input_field(&window, None), (3, 0));
            state.open_document_path(window.hwnd, root.join(format!("changed.{extension}")));
            assert_ne!(visit_input_field(&window, None), (3, 0));
            state.open_document_path(window.hwnd, root.join(format!("empty.{extension}")));
            position_input_field(&window);
            let (version, field) = state.preview.borrow().input_field_at_caret().unwrap().unwrap();
            assert!(field.value.is_empty());
            assert!(state.open_input_field_view(version, &field).is_none());
            assert_eq!(visit_input_field(&window, None), (0, 0));
        }
        WorkspaceStore::open(&workspaces).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        for extension in ["hwp", "hwpx"] {
            state.open_document_path(window.hwnd, root.join(format!("reverse.{extension}")));
            assert_ne!(visit_input_field(&window, None), (3, 0));
        }
        unsafe { SendMessageW(window.hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(window.hwnd)).as_bool() });
    });
}

#[test]
fn native_body_input_field_modal_roundtrips_both_formats() {
    window_tabs_test::on_worker_desktop("native_body_input_field_modal_roundtrips_both_formats", || {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let hwp = include_bytes!("../tests/fixtures/win32-input-field.hwp");
        let hwpx = include_bytes!("../tests/fixtures/win32-input-field.hwpx");
        let command = |menu: MenuCommand| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None)
        };
        for (extension, bytes) in [("hwp", hwp.as_slice()), ("hwpx", hwpx.as_slice())] {
            let path = scratch.path().join(format!("field.{extension}"));
            std::fs::write(&path, bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            assert!(state.preview.borrow().input_field_at_caret().unwrap().is_none());
            for _ in 0..2 {
                window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            let (before, field) = state.preview.borrow().input_field_at_caret().unwrap().unwrap();
            let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "가😀".len() };
            assert_eq!(field.range.bytes.start, at.byte);
            assert_eq!(field.name.as_deref(), Some("신청자"));
            assert_eq!(field.value, "기존");
            for (text, accept, changed) in [("취소", false, false), ("\u{fffc}", true, false), ("새🙂", true, true)] {
                DRIVER.set(Some((text, accept, Instant::now() + std::time::Duration::from_secs(4))));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x356, 25, Some(drive_modal)) }, 0);
                command(MenuCommand::EditBodyInputField);
                unsafe { let _ = KillTimer(Some(hwnd), 0x356); }
                assert!(DRIVER.take().is_none());
                assert_eq!(ORIGINAL.take().as_deref(), Some("기존"));
                assert_eq!(unsafe { GetFocus() }, hwnd);
                let preview = state.preview.borrow();
                let (version, current) = preview.input_field_at_caret().unwrap().unwrap();
                assert_eq!(preview.body_insertion().unwrap().1, at);
                assert_eq!(version.revision, before.revision + u64::from(changed));
                assert_eq!(current.address, field.address);
                assert_eq!(current.value, if changed { "새🙂" } else { "기존" });
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            }
            for (undo, value, body) in [(false, "새🙂", "가😀새🙂나다"), (true, "기존", "가😀기존나다")] {
                if undo { command(MenuCommand::Undo); }
                state.preview.borrow_mut().save_file().unwrap();
                let mut editor = jueony_editor_native::open();
                let reopened = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
                let restored = editor.body_fields(reopened).unwrap().pop().unwrap();
                assert_eq!((restored.address, restored.name), (field.address, field.name.clone()));
                assert_eq!(restored.value, value);
                assert_eq!(editor.paragraph(reopened, at.paragraph).unwrap(), body);
            }
        }
    });
}

unsafe extern "system" fn drive_modal(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((value, accept, deadline)) = DRIVER.get() else { return };
    if Instant::now() >= deadline {
        unsafe { PostQuitMessage(1); }
        return;
    }
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
        return;
    }
    let Ok(field) = (unsafe { GetDlgItem(Some(dialog), 610) }) else { return };
    let mut text = [0u16; 64];
    let length = unsafe { GetWindowTextW(field, &mut text) } as usize;
    ORIGINAL.set(Some(String::from_utf16_lossy(&text[..length])));
    DRIVER.set(None);
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(field, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        for unit in value.encode_utf16() {
            SendMessageW(field, WM_CHAR, Some(WPARAM(unit.into())), None);
        }
        let button = if accept { IDOK } else { IDCANCEL };
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
    }
}
