use super::*;
use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, view_preferences::StoredBodySelection};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled, SetActiveWindow, SetFocus, VK_ESCAPE, VK_RETURN, VK_TAB},
    WindowsAndMessaging::{
        FindWindowExW, GW_ENABLEDPOPUP, GW_OWNER, GetDlgItem, GetNextDlgTabItem, GetWindow,
        GetWindowTextW, IDOK, IsChild, IsDialogMessageW, KillTimer, SetTimer, WM_CLOSE,
    },
};

const CASE: &str = "n020_selection_read_modal_keeps_keyboard_and_tab_ownership";
const SELECTED: &str = "🧩";

struct Observation {
    title: String,
    text: String,
    owned_keyboard: bool,
}

thread_local! {
    static ACCEPT: Cell<bool> = const { Cell::new(false) };
    static STEPS: RefCell<Vec<Observation>> = const { RefCell::new(Vec::new()) };
}

#[test]
#[ignore = "requires an isolated Windows desktop"]
fn n020_selection_read_modal_keeps_keyboard_and_tab_ownership() {
    on_ignored_worker_desktop(CASE, exercise);
}

fn exercise() {
    let scratch = tempfile::tempdir().unwrap();
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    let directory = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
    WorkspaceStore::open(&directory).unwrap()
        .apply(jueony_editor_native::workspaces::WorkspaceCommand::CreateWorkspace { name: "합성 읽기 업무" }).unwrap();
    let window = Window::create().unwrap();
    let (hwnd, state) = (window.hwnd, &window.state);
    state.load_view_profile(ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap());
    state.enable_document_tabs(hwnd).unwrap();
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    window.draw_initial_frame().unwrap();
    let mut editor = jueony_editor_native::open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let seed = editor.paste_body(blank, at, at, "앞🧩뒤\n비선택 원문").unwrap().version;
    let paths = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")].map(|(format, ext)| {
        let path = scratch.path().join(format!("동명.{ext}"));
        let bytes = editor.encode_document(seed, format).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        (format, path, bytes)
    });
    let [(_, first, _), (_, second, _)] = &paths;
    state.open_document_path(hwnd, first.clone());
    let first_tab = state.active_document_tab().unwrap();
    assert_eq!(state.preview.borrow().file_path(), Some(first.as_path()));
    assert!(state.create_document_tab(hwnd, Some(second.clone())));
    let second_tab = state.active_document_tab().unwrap();
    assert_ne!(first_tab, second_tab);
    for (index, ((format, path, _), expected_tab)) in paths.iter().rev().zip([second_tab, first_tab]).enumerate() {
        if index != 0 {
            state.cycle_document_tab(hwnd, true);
        }
        let tab = state.active_document_tab();
        assert_eq!(tab, Some(expected_tab));
        let source = {
            let preview = state.preview.borrow();
            assert_eq!(preview.file_path(), Some(path.as_path()));
            assert_eq!(preview.preferred_format(), *format);
            preview.view_source().expect("the reviewed tab must have a live file binding")
        };
        let selection = StoredBodySelection::capture(
            source.1, TextPosition { byte: "앞".len(), ..at },
            TextPosition { byte: "앞🧩".len(), ..at },
            |paragraph| editor.paragraph(seed, paragraph).ok(),
        ).unwrap();
        state.preview.borrow_mut().restore_view_selection(source.1, selection);
        let snapshot = || {
            let preview = state.preview.borrow();
            let text = preview.text_snapshot().unwrap();
            (text.version, text.anchor, text.caret, text.text.to_owned(), preview.has_unsaved_changes())
        };
        let before = snapshot();
        for accept in [false, true] {
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            ACCEPT.set(accept);
            STEPS.with_borrow_mut(Vec::clear);
            assert_ne!(unsafe { SetTimer(Some(hwnd), 0x620, 25, Some(drive)) }, 0);
            command(hwnd, MenuCommand::ReadSelection);
            let _ = unsafe { KillTimer(Some(hwnd), 0x620) };
            let steps = STEPS.take();
            assert_eq!(steps.len(), if accept { 2 } else { 1 });
            assert!(steps.iter().all(|step| step.owned_keyboard));
            assert_eq!(steps[0].title, "문서 읽기 승인");
            if accept {
                assert_eq!(steps[1].title, "문서 읽기 결과");
                assert_eq!(steps[1].text, SELECTED);
            }
            assert!(unsafe { IsWindowEnabled(hwnd) }.as_bool());
            assert_eq!(unsafe { GetFocus() }, hwnd);
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().view_source().unwrap(), source);
            assert_eq!(snapshot(), before);
        }
        command(hwnd, MenuCommand::Undo);
        assert_eq!(snapshot(), before);
    }
    for (_, path, original) in paths {
        assert_eq!(std::fs::read(path).unwrap(), original);
    }
}

unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if dialog == owner || unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
    let title = window_text(dialog);
    let approval = title == "문서 읽기 승인";
    let accept = approval && ACCEPT.get();
    let focus = unsafe { GetFocus() };
    let focused_control = unsafe { IsChild(dialog, focus) }.as_bool() && !window_text(focus).is_empty();
    let owner_disabled = !unsafe { IsWindowEnabled(owner) }.as_bool();
    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
    let tab = state.and_then(WindowState::active_document_tab);
    command(owner, MenuCommand::NewTab);
    let remained = tab.is_some() && state.and_then(WindowState::active_document_tab) == tab
        && unsafe { GetFocus() } == focus;
    let next = unsafe { GetNextDlgTabItem(dialog, Some(focus), false) }.ok();
    let tabbed = dialog_key(dialog, focus, VK_TAB.0) && next == Some(unsafe { GetFocus() });
    let mut child = None;
    let mut text = String::new();
    while let Ok(next) = unsafe { FindWindowExW(Some(dialog), child, w!("Static"), PCWSTR::null()) } {
        text.push_str(&window_text(next));
        child = Some(next);
    }
    // Record before Enter/Escape closes this modal and allows another one to start.
    STEPS.with_borrow_mut(|steps| steps.push(Observation {
        title, text, owned_keyboard: owner_disabled && focused_control && remained && tabbed,
    }));
    if !accept { let _ = unsafe { KillTimer(Some(owner), timer) }; }
    let key = if accept {
        if let Ok(ok) = unsafe { GetDlgItem(Some(dialog), IDOK.0) } {
            let _ = unsafe { SetFocus(Some(ok)) };
        }
        VK_RETURN
    } else { VK_ESCAPE };
    if !dialog_key(dialog, unsafe { GetFocus() }, key.0) {
        let _ = unsafe { KillTimer(Some(owner), timer) };
        unsafe { SendMessageW(dialog, WM_CLOSE, None, None); }
        STEPS.with_borrow_mut(|steps| steps.last_mut().unwrap().owned_keyboard = false);
    }
}

fn window_text(hwnd: HWND) -> String {
    let mut data = [0; 256];
    let len = unsafe { GetWindowTextW(hwnd, &mut data) }.max(0) as usize;
    String::from_utf16_lossy(&data[..len])
}

fn dialog_key(dialog: HWND, control: HWND, key: u16) -> bool {
    let message = MSG { hwnd: control, message: WM_KEYDOWN, wParam: WPARAM(key.into()), lParam: LPARAM(1), ..Default::default() };
    unsafe { IsDialogMessageW(dialog, &message) }.as_bool()
}
