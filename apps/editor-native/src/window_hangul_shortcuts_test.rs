//! N019·N021 격리 Win32 시험. 합본 빌드에서 `--features native-isolated-desktop-tests -- --ignored`로 실행한다.

use super::*;
use super::super::{
    Window, on_test_desktop,
    window_quick_menu::{choose_quick_item_in_test, quick_states_in_test},
    window_tabs_test::click_table_cell,
};
use jueony_editor_native::{DocumentFormat, PageLength, Paragraph, open};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState, VK_F5};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenu, GetMenuState, GetSubMenu, MF_BYCOMMAND, MF_GRAYED, PM_REMOVE, PeekMessageW, SW_SHOWNOACTIVATE,
    SendMessageW, ShowWindow,
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const TEXT: &str = "가나다라";
const KEY_UP: isize = (1 << 30) | ((1u32 << 31) as isize);
const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];

fn key(window: &Window, message: u32, virtual_key: u16, modifiers: (bool, bool, bool), flags: isize, time: u32) {
    let (control, alt, shift) = modifiers;
    let mut saved = [0; 256];
    unsafe { GetKeyboardState(&mut saved).unwrap() };
    let mut keys = saved;
    for (modifier, down) in [(VK_CONTROL, control), (VK_MENU, alt), (VK_SHIFT, shift), (VK_RMENU, false)] {
        keys[usize::from(modifier.0)] = if down { 0x80 } else { 0 };
    }
    unsafe { SetKeyboardState(&keys).unwrap() };
    window.dispatch_message(&MSG {
        hwnd: window.hwnd, message, wParam: WPARAM(virtual_key.into()),
        lParam: LPARAM(1 | flags | if alt { 1 << 29 } else { 0 }), time, ..MSG::default()
    });
    unsafe { SetKeyboardState(&saved).unwrap() };
}

fn press(window: &Window, virtual_key: u16, modifiers: (bool, bool, bool)) {
    let message = if modifiers.1 { WM_SYSKEYDOWN } else { WM_KEYDOWN };
    key(window, message, virtual_key, modifiers, 0, 0);
}

fn chord(window: &Window, lead: u16, second: u16, times: (u32, u32)) {
    key(window, WM_KEYDOWN, lead, (true, false, false), 0, times.0);
    key(window, WM_KEYUP, lead, (true, false, false), KEY_UP, times.0);
    key(window, WM_KEYUP, VK_CONTROL.0, (false, false, false), KEY_UP, times.0);
    key(window, WM_KEYDOWN, second, (false, false, false), 0, times.1);
    key(window, WM_KEYDOWN, second, (false, false, false), 1 << 30, times.1);
    key(window, WM_KEYUP, second, (false, false, false), KEY_UP, times.1);
}

fn take_chars(hwnd: HWND) -> usize {
    let mut count = 0;
    let mut message = MSG::default();
    while unsafe { PeekMessageW(&mut message, Some(hwnd), WM_CHAR, WM_CHAR, PM_REMOVE) }.as_bool() {
        count += 1;
    }
    count
}

fn focus(window: &Window) {
    unsafe {
        let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE);
        let _ = SetActiveWindow(window.hwnd);
        let _ = SetFocus(Some(window.hwnd));
    }
    window.draw_initial_frame().unwrap();
    assert_eq!(unsafe { GetFocus() }, window.hwnd, "the isolated editor owns keyboard focus");
}

fn saved_alignment(window: &Window, path: &Path) -> ParagraphAlignment {
    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Save as usize)), None) };
    let mut reader = open();
    let version = reader.open_document(&std::fs::read(path).unwrap()).unwrap();
    reader.paragraph_alignment(version, BODY).unwrap()
}

fn edit_menu_enabled(window: &Window, command: MenuCommand) -> bool {
    let menu = unsafe { GetSubMenu(GetMenu(window.hwnd), 1) };
    unsafe { SendMessageW(window.hwnd, WM_INITMENUPOPUP, Some(WPARAM(menu.0 as usize)), Some(LPARAM(1))) };
    let state = unsafe { GetMenuState(menu, command as u32, MF_BYCOMMAND) };
    assert_ne!(state, u32::MAX, "{command:?} is on the edit menu");
    state & MF_GRAYED.0 == 0
}

fn body_source(format: DocumentFormat) -> Vec<u8> {
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let at = TextPosition { paragraph: BODY, byte: 0 };
    let version = seed.paste_body(blank, at, at, TEXT).unwrap().version;
    seed.encode_document(version, format).unwrap()
}

fn table_source(format: DocumentFormat) -> Vec<u8> {
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let version = seed.insert_table_with_width(
        blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 2, PageLength(24003),
    ).unwrap().version;
    seed.encode_document(version, format).unwrap()
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n021_hangul_keys_reach_existing_commands_once_in_both_formats() {
    on_test_desktop("N021HangulKeys", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        for (format, ext) in FORMATS {
            let path = scratch.path().join(format!("keys.{ext}"));
            std::fs::write(&path, body_source(format)).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);
            let text = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
            let revision = || state.preview.borrow().document_version().revision;

            // Ctrl+Shift+C/L는 한글처럼 문단을 정렬한다. 자동 반복은 한 번만 적용한다.
            let before = revision();
            press(&window, VK_C.0, (true, false, true));
            key(&window, WM_KEYDOWN, VK_C.0, (true, false, true), 1 << 30, 0);
            assert_eq!(revision(), before + 1, "{ext}: Ctrl+Shift+C applies once");
            assert_eq!(saved_alignment(&window, &path), ParagraphAlignment::Center);
            press(&window, VK_L.0, (true, false, true));
            assert_eq!(saved_alignment(&window, &path), ParagraphAlignment::Left);
            assert_eq!(take_chars(hwnd), 0);

            // Ctrl+E는 선택을 지우고 Ctrl+Z가 되돌린다.
            state.preview.borrow_mut().find_body("나다", FindDirection::Forward).unwrap();
            press(&window, VK_E.0, (true, false, false));
            assert_eq!(text(), "가라");
            press(&window, VK_Z.0, (true, false, false));
            assert_eq!(text(), TEXT);

            // Ctrl+J는 Ctrl+Enter와 같은 쪽 나누기다.
            let before = revision();
            press(&window, VK_J.0, (true, false, false));
            assert_eq!(revision(), before + 1, "{ext}: Ctrl+J inserts one page break");
            press(&window, VK_Z.0, (true, false, false));

            // Ctrl+G,W와 Ctrl+G,P는 보기만 바꾸고 글자를 만들지 않는다.
            let before = state.preview.borrow().document_version();
            chord(&window, VK_G.0, VK_W.0, (1_000, 1_200));
            assert!(matches!(state.view.get().preference(), ViewPreferences::FitWidth), "{ext}: Ctrl+G,W");
            chord(&window, VK_G.0, VK_P.0, (u32::MAX - 100, 300));
            assert!(matches!(state.view.get().preference(), ViewPreferences::FitPage), "{ext}: Ctrl+G,P across the tick wrap");
            assert_eq!(state.preview.borrow().document_version(), before);
            assert_eq!(take_chars(hwnd), 0, "{ext}: chord keys never become characters");
            assert!(HANGUL_CHORD.get().is_none());

            // 만료된 둘째 키는 원래 입력으로 돌아간다.
            chord(&window, VK_G.0, VK_W.0, (2_000, 2_600));
            assert!(matches!(state.view.get().preference(), ViewPreferences::FitPage), "{ext}: late W is not a chord");
            take_chars(hwnd);

            // 기존 Ctrl+K,D 연속키는 이 라우터가 가로채지 않는다.
            key(&window, WM_KEYDOWN, VK_K.0, (true, false, false), 0, 5_000);
            key(&window, WM_KEYDOWN, windows::Win32::UI::Input::KeyboardAndMouse::VK_D.0, (false, false, false), 0, 5_100);
            assert!(HANGUL_CHORD.get().is_none(), "{ext}: Ctrl+K,D stays with the calendar prefix");
            state.cancel_calendar_prefix();
            take_chars(hwnd);

            // 한글 조합 중에는 연속키를 시작하지 않는다.
            let service = state.tsf.borrow().as_ref().and_then(|session| session.scripted_composition().ok())
                .expect("isolated window initializes TSF");
            assert!(service.start().unwrap());
            key(&window, WM_KEYDOWN, VK_G.0, (true, false, false), 0, 6_000);
            assert!(HANGUL_CHORD.get().is_none(), "{ext}: composition blocks the chord");
            service.end().unwrap();
            state.tsf_update(hwnd);
            take_chars(hwnd);

            assert_eq!(text(), TEXT);
            println!("{ext}: Ctrl+Shift+C/L, Ctrl+E, Ctrl+J and Ctrl+G chords reached the existing commands once");
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n019_quick_menu_and_edit_menu_follow_body_cell_and_block_state_in_both_formats() {
    on_test_desktop("N019QuickMenu", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let sender = WPARAM(hwnd.0 as usize);
        let scratch = tempfile::tempdir().unwrap();
        let enabled = |states: &[(MenuCommand, bool)], command| {
            states.iter().find(|(item, _)| *item == command).map(|(_, enabled)| *enabled)
        };
        for (format, ext) in FORMATS {
            let path = scratch.path().join(format!("quick-body.{ext}"));
            std::fs::write(&path, body_source(format)).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);

            // 본문 빠른 메뉴: 선택이 없으면 잘라내기와 첨자는 꺼지고 표 만들기는 켜진다.
            assert!(state.quick_context_menu(hwnd, sender, LPARAM(-1)));
            let states = quick_states_in_test();
            assert_eq!(enabled(&states, MenuCommand::InsertTable), Some(true), "{ext}");
            assert_eq!(enabled(&states, MenuCommand::Cut), Some(false), "{ext}");
            assert_eq!(enabled(&states, MenuCommand::TableCellSize), None, "{ext}: body menu has no table items");
            assert!(!state.quick_context_menu(hwnd, sender, LPARAM(0)), "{ext}: clicks off the page are ignored");

            // 빠른 메뉴로 고른 명령은 메뉴 줄과 같은 처리기를 한 번 부른다.
            choose_quick_item_in_test(MenuCommand::ParagraphCenter);
            unsafe { SendMessageW(hwnd, WM_CONTEXTMENU, Some(sender), Some(LPARAM(-1))) };
            assert_eq!(saved_alignment(&window, &path), ParagraphAlignment::Center, "{ext}");

            // 메뉴 줄의 새 항목도 같은 상태 판정을 쓴다.
            assert!(!edit_menu_enabled(&window, MenuCommand::BodySuperscript), "{ext}: no selection");
            assert!(!edit_menu_enabled(&window, MenuCommand::ToggleCellBlock), "{ext}: body caret");
            assert!(!edit_menu_enabled(&window, MenuCommand::FindNext), "{ext}: nothing searched yet");
            assert!(edit_menu_enabled(&window, MenuCommand::ExpandBlockSelection), "{ext}");
            state.preview.borrow_mut().find_body("나다", FindDirection::Forward).unwrap();
            assert!(edit_menu_enabled(&window, MenuCommand::BodySuperscript), "{ext}: body selection");

            let path = scratch.path().join(format!("quick-table.{ext}"));
            std::fs::write(&path, table_source(format)).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);
            click_table_cell(&window, 0, 0, false);
            assert!(state.preview.borrow().cell_has_focus(), "{ext}");
            assert!(state.quick_context_menu(hwnd, sender, LPARAM(-1)));
            let states = quick_states_in_test();
            assert_eq!(enabled(&states, MenuCommand::InsertRowAbove), Some(true), "{ext}");
            assert_eq!(enabled(&states, MenuCommand::ToggleCellBlock), Some(true), "{ext}");
            assert_eq!(enabled(&states, MenuCommand::MergeTableCells), Some(false), "{ext}: no merge start");
            assert_eq!(enabled(&states, MenuCommand::InsertTable), None, "{ext}: cell menu has no body items");
            assert!(edit_menu_enabled(&window, MenuCommand::ToggleCellBlock), "{ext}: table cell");

            key(&window, WM_KEYDOWN, VK_F5.0, (false, false, false), 0, 0);
            assert!(state.preview.borrow().direct_cell_block_for_size_shortcut(), "{ext}: F5 starts a cell block");
            assert!(state.quick_context_menu(hwnd, sender, LPARAM(-1)));
            let states = quick_states_in_test();
            assert_eq!(enabled(&states, MenuCommand::ToggleCellBlock), Some(true), "{ext}");
            assert_eq!(enabled(&states, MenuCommand::EditCellBlockFocus), Some(true), "{ext}");
            assert_eq!(enabled(&states, MenuCommand::EqualTableRows), Some(false), "{ext}: one-cell block");
            assert_eq!(enabled(&states, MenuCommand::Copy), Some(false), "{ext}: only a whole table copies");

            // 셀 블록 빠른 메뉴의 F5 항목으로 블록을 끝낸다. 원본은 바뀌지 않는다.
            // 한 칸 블록의 WM_CONTEXTMENU는 기존 표·셀 크기 메뉴가 먼저 받으므로 빠른 메뉴를 직접 부른다.
            choose_quick_item_in_test(MenuCommand::ToggleCellBlock);
            assert!(state.quick_context_menu(hwnd, sender, LPARAM(-1)));
            assert!(!state.preview.borrow().direct_cell_block_for_size_shortcut(), "{ext}");
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            println!("{ext}: body, cell and cell-block quick menus matched the menu-bar state and ran one command");
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n021_table_strip_keys_open_the_choice_menu_and_insert_once_in_both_formats() {
    on_test_desktop("N021TableStrip", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        for (format, ext) in FORMATS {
            let path = scratch.path().join(format!("strip.{ext}"));
            std::fs::write(&path, table_source(format)).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);
            click_table_cell(&window, 0, 0, false);
            let cells = || state.preview.borrow().page().unwrap().table_cells.len();
            assert_eq!(cells(), 4, "{ext}");

            // 고르지 않고 닫으면 아무것도 바꾸지 않는다.
            press(&window, VK_INSERT.0, (false, true, false));
            assert_eq!(cells(), 4, "{ext}: dismissed Alt+Insert menu");

            choose_listed_item_in_test(MenuCommand::InsertRowBelow);
            press(&window, VK_INSERT.0, (false, true, false));
            assert_eq!(cells(), 6, "{ext}: Alt+Insert inserted one row");
            key(&window, WM_SYSKEYDOWN, VK_INSERT.0, (false, true, false), 1 << 30, 0);
            assert_eq!(cells(), 6, "{ext}: autorepeat does not reopen the menu");

            click_table_cell(&window, 0, 0, false);
            choose_listed_item_in_test(MenuCommand::DeleteTableColumn);
            press(&window, VK_DELETE.0, (false, true, false));
            assert_eq!(cells(), 3, "{ext}: Alt+Delete removed one column");

            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
            assert_eq!(cells(), 4, "{ext}: two Undo steps restore the table");
            println!("{ext}: Alt+Insert and Alt+Delete opened the strip menu and edited the table once");
        }
    });
}
