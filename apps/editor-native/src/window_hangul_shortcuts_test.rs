//! N019·N021 격리 Win32 시험. 합본 빌드에서 `--features native-isolated-desktop-tests -- --ignored`로 실행한다.

use super::*;
use super::super::{
    Window, on_test_desktop,
    window_quick_menu::{choose_quick_item_in_test, quick_states_in_test},
    window_tabs_test::click_table_cell,
};
use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, PageLength, Paragraph, ReplaceCellText, open};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState, VK_F5, VK_OEM_PLUS};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenuState, GetSubMenu, MF_BYCOMMAND, MF_GRAYED, PM_REMOVE, PeekMessageW, SW_SHOWNOACTIVATE,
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
    let menu = unsafe { GetSubMenu(crate::document_menu::document_menu(window.hwnd), 1) };
    unsafe { SendMessageW(window.hwnd, WM_INITMENUPOPUP, Some(WPARAM(menu.0 as usize)), Some(LPARAM(1))) };
    let state = unsafe { GetMenuState(menu, command as u32, MF_BYCOMMAND) };
    assert_ne!(state, u32::MAX, "{command:?} is on the edit menu");
    state & MF_GRAYED.0 == 0
}

thread_local! {
    /// 입력 창에 넣을 답. `None`이면 취소한다.
    static PROMPT_ANSWER: std::cell::Cell<Option<PCWSTR>> = const { std::cell::Cell::new(None) };
    /// [창의 소유자가 편집 창, 편집 창이 꺼짐, 포커스가 입력 창 안, 입력 창 표시가 켜짐]
    static PROMPT_SEEN: std::cell::Cell<Option<[bool; 4]>> = const { std::cell::Cell::new(None) };
    static PROMPT_ATTEMPTS: std::cell::Cell<u16> = const { std::cell::Cell::new(0) };
}

/// 다단 설정 나누기 입력 창이 떠 있는 동안 소유·포커스·입력 막음을 기록하고 정한 답으로 닫는다.
unsafe extern "system" fn answer_multi_column_prompt(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows::Win32::UI::WindowsAndMessaging::{
        BM_CLICK, GW_ENABLEDPOPUP, GW_OWNER, GWLP_USERDATA, GetDlgItem, GetWindow, GetWindowLongPtrW, IDCANCEL, IDOK,
        IsChild, KillTimer, PostQuitMessage, SetWindowTextW,
    };
    let Some(dialog) = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|dialog| *dialog != owner) else {
        if PROMPT_ATTEMPTS.replace(PROMPT_ATTEMPTS.get() + 1) >= 200 {
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                PostQuitMessage(1);
            }
        }
        return;
    };
    unsafe { let _ = KillTimer(Some(owner), timer); }
    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
    let focus = unsafe { GetFocus() };
    PROMPT_SEEN.set(Some([
        unsafe { GetWindow(dialog, GW_OWNER) }.ok() == Some(owner),
        !unsafe { IsWindowEnabled(owner) }.as_bool(),
        focus == dialog || unsafe { IsChild(dialog, focus) }.as_bool(),
        state.is_some_and(|state| state.file_prompt.get()),
    ]));
    let button = match PROMPT_ANSWER.get() {
        Some(text) => {
            if let Ok(edit) = unsafe { GetDlgItem(Some(dialog), crate::story_dialog::EDIT.into()) } {
                unsafe { let _ = SetWindowTextW(edit, text); }
            }
            IDOK
        }
        None => IDCANCEL,
    };
    if let Ok(button) = unsafe { GetDlgItem(Some(dialog), button.0) } {
        unsafe { SendMessageW(button, BM_CLICK, None, None) };
    }
}

/// `trigger`로 다단 설정 나누기를 부르고 입력 창을 `answer`로 닫는다. 창이 떠 있던 동안 본 값을
/// 돌려준다. 창이 뜨지 않았으면 `None`이다.
fn run_multi_column_prompt(window: &Window, answer: Option<PCWSTR>, trigger: impl FnOnce()) -> Option<[bool; 4]> {
    use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
    const TIMER: usize = 20_185;
    PROMPT_ANSWER.set(answer);
    PROMPT_SEEN.set(None);
    PROMPT_ATTEMPTS.set(0);
    assert_ne!(unsafe { SetTimer(Some(window.hwnd), TIMER, 20, Some(answer_multi_column_prompt)) }, 0);
    trigger();
    unsafe { let _ = KillTimer(Some(window.hwnd), TIMER); }
    PROMPT_SEEN.take()
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n020_multi_column_prompt_is_owned_modal_and_returns_focus_in_both_formats() {
    on_test_desktop("N020MultiColumnPrompt", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        let revision = || state.preview.borrow().document_version().revision;
        for (format, ext) in FORMATS {
            let path = scratch.path().join(format!("prompt.{ext}"));
            std::fs::write(&path, paragraphs_source(format)).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);
            state.preview.borrow_mut().return_from_story(TextPosition { paragraph: BODY, byte: "가나다라".len() });
            let before = revision();

            // 다단 설정 나누기 창은 메뉴에서 연다. Ctrl+Alt+Enter는 묻지 않고 바로 나눈다(아래 시험).
            let open_dialog = || state.run_hangul_menu_command(hwnd, MenuCommand::MultiColumnBreakDialog);
            // 취소: 창은 편집 창이 소유한 모달이고, 닫히면 문서는 그대로이며 포커스와 입력이 돌아온다.
            let seen = run_multi_column_prompt(&window, None, open_dialog);
            assert_eq!(seen, Some([true; 4]), "{ext}: owner, disabled owner, focus inside, prompt guard");
            assert_eq!(revision(), before, "{ext}: cancel keeps the document");
            assert_eq!(unsafe { GetFocus() }, hwnd, "{ext}: focus returns to the editor");
            assert!(!state.file_prompt.get(), "{ext}: the prompt guard is released");
            assert_eq!(take_chars(hwnd), 0, "{ext}: the dialog types nothing");

            // 다른 입력 창이 열린 것으로 표시된 동안에는 명령이 와도 두 번째 창을 띄우지 않는다.
            state.file_prompt.set(true);
            let nested = run_multi_column_prompt(&window, None, || {
                state.run_hangul_menu_command(hwnd, MenuCommand::MultiColumnBreakDialog);
            });
            state.file_prompt.set(false);
            assert_eq!(nested, None, "{ext}: no nested prompt");
            assert_eq!(revision(), before);

            // 확인: 입력한 단 수·간격으로 한 번 나누고 포커스가 돌아온다.
            let seen = run_multi_column_prompt(&window, Some(w!("2, 1200")), open_dialog);
            assert_eq!(seen, Some([true; 4]), "{ext}");
            assert_eq!(revision(), before + 1, "{ext}: one multi-column break");
            assert_eq!(unsafe { GetFocus() }, hwnd, "{ext}: focus returns after applying");
            assert!(!state.file_prompt.get(), "{ext}");
            save(&window);
            let (reader, saved) = reopen(&path);
            assert_eq!(reader.region_columns_at(saved, BODY), Ok((1, PageLength(0))), "{ext}");
            assert_eq!(reader.region_columns_at(saved, Paragraph { index: 1, ..BODY }), Ok((2, PageLength(1200))), "{ext}");
            println!("{ext}: the multi-column prompt was an owned modal, refused nesting and returned focus");
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn ctrl_alt_enter_breaks_column_settings_at_once_keeping_the_current_columns_in_both_formats() {
    on_test_desktop("ColumnSettingsBreak", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        let revision = || state.preview.borrow().document_version().revision;
        for (format, ext) in FORMATS {
            let path = scratch.path().join(format!("column-settings.{ext}"));
            std::fs::write(&path, paragraphs_source(format)).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);
            state.preview.borrow_mut().return_from_story(TextPosition { paragraph: BODY, byte: "가나다라".len() });
            let before = revision();
            // Hangul asks nothing: no dialog opens and one break goes in.
            let seen = run_multi_column_prompt(&window, None, || press(&window, VK_RETURN.0, (true, true, false)));
            assert_eq!(seen, None, "{ext}: Ctrl+Alt+Enter opens no dialog");
            assert_eq!(revision(), before + 1, "{ext}: one column settings break");
            assert_eq!(take_chars(hwnd), 0, "{ext}: Ctrl+Alt+Enter types nothing");
            save(&window);
            let (reader, saved) = reopen(&path);
            assert_eq!(reader.paragraph(saved, BODY), Ok("가나다라"), "{ext}");
            // The new region keeps the one-column settings the caret had.
            assert_eq!(reader.region_columns_at(saved, Paragraph { index: 1, ..BODY }), Ok((1, PageLength(0))), "{ext}");
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n023_keyboard_quick_menu_anchors_at_the_caret_with_one_device_scale_in_a_narrow_hwnd() {
    use super::super::{TEST_WINDOW_DPI, window_quick_menu::quick_anchor_in_test};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, WM_DPICHANGED};

    on_test_desktop("N023QuickMenuAnchor", |_| {
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        let scratch = tempfile::tempdir().unwrap();
        for (format, ext) in FORMATS {
            let path = scratch.path().join(format!("anchor.{ext}"));
            let bytes = body_source(format);
            std::fs::write(&path, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);
            if state.tsf.borrow().is_none() {
                state.attach_tsf(hwnd);
            }
            state.preview.borrow_mut().return_from_story(TextPosition { paragraph: BODY, byte: "가나".len() });
            state.view.set(crate::page::View::fit());
            let before = state.preview.borrow().document_version();
            for (dpi, width) in [(96, 1100), (144, 690), (192, 600), (96, 1100)] {
                let frame = RECT { left: 24, top: 36, right: 24 + width, bottom: 836 };
                TEST_WINDOW_DPI.set(Some((hwnd, dpi)));
                unsafe {
                    SendMessageW(hwnd, WM_DPICHANGED, Some(WPARAM((dpi | dpi << 16) as usize)),
                        Some(LPARAM(&frame as *const RECT as isize)));
                }
                let mut measured = RECT::default();
                unsafe { GetWindowRect(hwnd, &mut measured).unwrap() };
                assert_eq!(measured.right - measured.left, width, "{ext} {dpi} DPI");
                window.draw_initial_frame().unwrap();
                let (viewport, carets) = state.tsf.borrow().as_ref().unwrap().geometry_snapshot();
                let viewport = viewport.expect("the TSF viewport is published");
                let [caret] = carets.as_slice() else { panic!("{ext}: expected one caret at {dpi} DPI, got {}", carets.len()) };
                assert!(!caret.clipped, "{ext} {dpi} DPI {width}px");

                // Shift+F10·메뉴 키와 같은 키보드 문맥 메뉴. 시험 빌드는 메뉴를 띄우지 않고 기준점만 남긴다.
                assert!(state.quick_context_menu(hwnd, WPARAM(hwnd.0 as usize), LPARAM(-1)), "{ext} {dpi} DPI");
                let (owner, anchor) = quick_anchor_in_test().expect("the keyboard quick menu was not anchored");
                assert_eq!(owner, hwnd);
                // 메뉴는 캐럿 아래 끝에 붙는다. 배율을 두 번 곱하면 좁은 창에서 크게 어긋난다.
                assert!((anchor.x - caret.screen.left).abs() <= 1 && (anchor.y - caret.screen.bottom).abs() <= 2,
                    "{ext} {dpi} DPI {width}px: anchor {anchor:?}, caret {:?}", caret.screen);
                assert!(anchor.x >= viewport.left && anchor.x < viewport.right
                    && anchor.y >= viewport.top && anchor.y <= viewport.bottom,
                    "{ext} {dpi} DPI: anchor {anchor:?} outside the document viewport {viewport:?}");
                println!("{ext}: DPI {dpi}, width {width}px, quick menu anchor {anchor:?}, caret {:?}", caret.screen);
            }
            TEST_WINDOW_DPI.take();
            assert_eq!(state.preview.borrow().document_version(), before, "{ext}: opening the menu changes nothing");
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
    });
}

/// 2×2 표의 첫 칸에 글자가 있는 문서. 정렬 대상 셀 문단을 함께 돌려준다.
fn cell_alignment_source(format: DocumentFormat) -> (Vec<u8>, CellParagraph) {
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let created = seed.insert_table_with_width(
        blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 2, PageLength(24003),
    ).unwrap();
    let cell = CellParagraph { table: created.table, row: 0, column: 0, paragraph: 0 };
    let version = seed.replace_cell_text(ReplaceCellText {
        version: created.version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: CELL_TEXT,
    }).unwrap().version;
    (seed.encode_document(version, format).unwrap(), cell)
}

const CELL_TEXT: &str = "셀🙂글";

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n021_alignment_keys_align_the_focused_cell_paragraph_in_both_formats() {
    on_test_desktop("N021CellAlign", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        for (format, ext) in FORMATS {
            let (bytes, cell) = cell_alignment_source(format);
            let neighbor = CellParagraph { column: 1, ..cell };
            let path = scratch.path().join(format!("cell-align.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            let (reader, original) = reopen(&path);
            let initial = reader.cell_alignment(original, cell).unwrap();
            let neighbor_initial = reader.cell_alignment(original, neighbor).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);
            click_table_cell(&window, 0, 0, false);
            assert!(state.preview.borrow().cell_has_focus(), "{ext}: the caret is in the first cell");
            let version = || state.preview.borrow().document_version();
            let start = version();

            // N019: 같은 셀 상태에서 빠른 메뉴와 도구 상자는 셀에서 되는 정렬만 켠다.
            let sender = WPARAM(hwnd.0 as usize);
            assert!(state.quick_context_menu(hwnd, sender, LPARAM(-1)), "{ext}");
            let quick = quick_states_in_test();
            let enabled = |command| quick.iter().find(|(item, _)| *item == command).map(|(_, enabled)| *enabled);
            for command in [MenuCommand::ParagraphLeft, MenuCommand::ParagraphCenter, MenuCommand::ParagraphRight] {
                assert_eq!(enabled(command), Some(true), "{ext}: {command:?} in the cell quick menu");
            }
            assert_eq!(enabled(MenuCommand::ParagraphJustify), None, "{ext}: the cell quick menu has no justify item");
            assert_eq!(
                state.command_states(&[MenuCommand::ParagraphCenter, MenuCommand::ParagraphJustify]),
                Some(vec![true, false]), "{ext}: toolbar buttons follow the same cell state",
            );
            assert_eq!(version(), start, "{ext}: reading the states changes nothing");

            // 가운데 정렬은 셀 편집 한 번이다. 이미 가운데면 바꾸지 않는다.
            let center = u64::from(initial != ParagraphAlignment::Center);
            press(&window, VK_C.0, (true, false, true));
            assert_eq!(version().revision, start.revision + center, "{ext}: Ctrl+Shift+C");
            press(&window, VK_C.0, (true, false, true));
            assert_eq!(version().revision, start.revision + center, "{ext}: the same alignment is unchanged");
            press(&window, VK_L.0, (true, false, true));
            let left = version();
            assert_eq!(left.revision, start.revision + center + 1, "{ext}: Ctrl+Shift+L");
            // 셀에서는 배분 정렬을 받지 않는다.
            press(&window, VK_T.0, (true, false, true));
            assert_eq!(version(), left, "{ext}: distributed alignment is refused in a cell");
            assert!(state.preview.borrow().cell_has_focus(), "{ext}: the caret stays in the cell");
            // 빠른 메뉴로 고른 오른쪽 정렬도 같은 처리기로 한 번 적용한다.
            choose_quick_item_in_test(MenuCommand::ParagraphRight);
            assert!(state.quick_context_menu(hwnd, sender, LPARAM(-1)), "{ext}");
            assert_eq!(version().revision, left.revision + 1, "{ext}: quick menu right alignment");

            save(&window);
            let (reader, saved) = reopen(&path);
            assert_eq!(reader.cell_alignment(saved, cell), Ok(ParagraphAlignment::Right), "{ext}");
            assert_eq!(reader.cell_alignment(saved, neighbor), Ok(neighbor_initial), "{ext}: the neighbor keeps its alignment");
            assert_eq!(reader.cell_paragraph(saved, cell), Ok(CELL_TEXT), "{ext}");

            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
            save(&window);
            let (reader, undone) = reopen(&path);
            assert_eq!(reader.cell_alignment(undone, cell), Ok(ParagraphAlignment::Left), "{ext}: one Undo per edit");
            println!("{ext}: Ctrl+Shift+C/L and the quick menu aligned the focused cell paragraph once each; Ctrl+Shift+T was refused");
        }
    });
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

            // 셀 블록 빠른 메뉴의 F5 항목은 블록을 넓히는 상태로 바꾼다. 원본은 바뀌지 않는다.
            // 한 칸 블록의 WM_CONTEXTMENU는 기존 표·셀 크기 메뉴가 먼저 받으므로 빠른 메뉴를 직접 부른다.
            choose_quick_item_in_test(MenuCommand::ToggleCellBlock);
            assert!(state.quick_context_menu(hwnd, sender, LPARAM(-1)));
            assert!(state.preview.borrow().direct_cell_block_for_size_shortcut(), "{ext}");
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

            crate::table_strip_dialog::TEST_ANSWER.set(Some(crate::table_strip_dialog::TestAnswer::Insert(
                crate::table_strip_dialog::Strips { rows: true, after: true, count: 1 },
            )));
            press(&window, VK_INSERT.0, (false, true, false));
            assert_eq!(cells(), 6, "{ext}: Alt+Insert inserted one row");
            key(&window, WM_SYSKEYDOWN, VK_INSERT.0, (false, true, false), 1 << 30, 0);
            assert_eq!(cells(), 6, "{ext}: autorepeat does not reopen the menu");

            click_table_cell(&window, 0, 0, false);
            crate::table_strip_dialog::TEST_ANSWER.set(Some(crate::table_strip_dialog::TestAnswer::Delete(false)));
            press(&window, VK_DELETE.0, (false, true, false));
            assert_eq!(cells(), 3, "{ext}: Alt+Delete removed one column");

            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
            assert_eq!(cells(), 4, "{ext}: two Undo steps restore the table");
            println!("{ext}: Alt+Insert and Alt+Delete opened the strip menu and edited the table once");
        }
    });
}

const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1,
    0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
    120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0,
    0, 73, 69, 78, 68, 174, 66, 96, 130,
];

fn click_page_point(window: &Window, (x, y): (f64, f64)) {
    let state = &window.state;
    let hwnd = window.hwnd;
    let size = state.document_client_size(hwnd).unwrap();
    let tabs = state.tab_height.get();
    let point = {
        let preview = state.preview.borrow();
        ClientPoint::visible_page_point((size.width, size.height - tabs), dpi(hwnd), state.view.get(), preview.sheet(), (x, y))
            .expect("the picture is visible")
    };
    let client_x = point.x + state.document_client_left(hwnd);
    let client_y = point.y + tabs as i32;
    let position = LPARAM(((client_y as u16 as isize) << 16) | client_x as u16 as isize);
    unsafe {
        SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(position));
        SendMessageW(hwnd, WM_LBUTTONUP, None, Some(position));
    }
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n021_shift_arrows_resize_the_selected_inline_png_once_per_press_in_both_formats() {
    on_test_desktop("N021PictureNudge", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let at = TextPosition { paragraph: BODY, byte: 0 };
        let seeded = seed.insert_inline_png(blank, at, PageLength(7200), PageLength(7200), PNG).unwrap();
        for (format, ext) in FORMATS {
            let path = scratch.path().join(format!("picture.{ext}"));
            std::fs::write(&path, seed.encode_document(seeded, format).unwrap()).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);
            let bounds = state.preview.borrow().page().unwrap().pictures[0].bounds;
            click_page_point(&window, (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0));
            let size = || state.preview.borrow().picture_resize_for_edit().map(|capture| capture.size);
            assert_eq!(size(), Ok((PageLength(7200), PageLength(7200))), "{ext}: the picture is selected");

            press(&window, VK_RIGHT.0, (false, false, true));
            assert_eq!(size(), Ok((PageLength(7483), PageLength(7200))), "{ext}: Shift+Right widened by 1mm");
            press(&window, VK_UP.0, (false, false, true));
            assert_eq!(size(), Ok((PageLength(7483), PageLength(6917))), "{ext}: Shift+Up lowered by 1mm");
            for _ in 0..2 {
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
            }
            let bounds = state.preview.borrow().page().unwrap().pictures[0].bounds;
            click_page_point(&window, (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0));
            assert_eq!(size(), Ok((PageLength(7200), PageLength(7200))), "{ext}: two Undo steps restore the size");
            println!("{ext}: Shift+Right and Shift+Up resized the selected PNG by one step each");
        }
    });
}

fn paragraphs_source(format: DocumentFormat) -> Vec<u8> {
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let at = TextPosition { paragraph: BODY, byte: 0 };
    let mut version = seed.paste_body(blank, at, at, "가나다라첫째둘째셋째넷째").unwrap().version;
    // 네 문단: "가나다라첫째" "둘째" "셋째" "넷째"
    for (index, byte) in [(0, "가나다라첫째".len()), (1, "둘째".len()), (2, "셋째".len())] {
        let split = TextPosition { paragraph: Paragraph { index, ..BODY }, byte };
        version = seed.split_paragraph(version, split).unwrap().version;
    }
    seed.encode_document(version, format).unwrap()
}

fn reopen(path: &Path) -> (jueony_editor_native::Jueony, jueony_editor_native::DocumentVersion) {
    let mut reader = open();
    let version = reader.open_document(&std::fs::read(path).unwrap()).unwrap();
    (reader, version)
}

fn save(window: &Window) {
    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Save as usize)), None) };
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n021_second_round_body_keys_in_both_formats() {
    on_test_desktop("N021SecondRoundBody", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        let place = |paragraph: usize, byte: usize| {
            state.preview.borrow_mut().return_from_story(TextPosition { paragraph: Paragraph { index: paragraph, ..BODY }, byte });
        };
        let caret_paragraph = || match state.preview.borrow().text_snapshot().unwrap().paragraph {
            jueony_editor_native::DocumentSourceLocation::Body(paragraph) => paragraph.index,
            other => panic!("caret left the body: {other:?}"),
        };
        let revision = || state.preview.borrow().document_version().revision;
        for (format, ext) in FORMATS {
            let path = scratch.path().join(format!("second.{ext}"));
            std::fs::write(&path, paragraphs_source(format)).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);

            // Ctrl+= / Ctrl+Shift+=: 멀리 옮긴 캐럿만 기록하고 앞뒤로 오간다.
            place(0, 0);
            key(&window, WM_KEYDOWN, VK_SHIFT.0, (false, false, true), 0, 0);
            place(3, 0);
            key(&window, WM_KEYDOWN, VK_SHIFT.0, (false, false, true), 0, 0);
            press(&window, VK_OEM_PLUS.0, (true, false, false));
            assert_eq!(caret_paragraph(), 0, "{ext}: Ctrl+= returns to the previous position");
            press(&window, VK_OEM_PLUS.0, (true, false, true));
            assert_eq!(caret_paragraph(), 3, "{ext}: Ctrl+Shift+= goes forward again");
            press(&window, VK_OEM_PLUS.0, (true, false, true));
            assert_eq!(caret_paragraph(), 3, "{ext}: nothing further forward");
            assert_eq!(take_chars(hwnd), 0);

            // Shift+Tab: 첫 줄 캐럿 위치에서 둘째 줄부터 내어 쓴다.
            place(0, "가나".len());
            let before = revision();
            press(&window, VK_TAB.0, (false, false, true));
            assert_eq!(revision(), before + 1, "{ext}: one hanging-indent edit");
            assert_eq!(take_chars(hwnd), 0, "{ext}: Shift+Tab is not a tab character");
            save(&window);
            let (reader, saved) = reopen(&path);
            let geometry = reader.paragraph_geometry(saved, BODY).unwrap();
            assert!(geometry.indent < 0 && geometry.margin_left >= 0, "{ext}: {geometry:?}");

            // Alt+Shift+C: 선택의 진하게를 끈다.
            state.preview.borrow_mut().find_body("나다", FindDirection::Forward).unwrap();
            press(&window, VK_B.0, (true, false, false));
            press(&window, VK_C.0, (false, true, true));
            save(&window);
            let (reader, saved) = reopen(&path);
            let inside = TextPosition { paragraph: BODY, byte: "가".len() };
            assert_eq!(reader.body_character_format_at(saved, inside).unwrap().weight,
                jueony_editor_native::FontWeight::Regular, "{ext}: Alt+Shift+C cleared bold");

            // Ctrl+Shift+Enter: 한글 2024처럼 한 단 구역에서도 단을 나눈다(다음 단은 다음 쪽).
            place(1, "둘".len());
            let before = revision();
            press(&window, VK_RETURN.0, (true, false, true));
            assert_eq!(revision(), before + 1, "{ext}: column break applied once in a one-column section");
            assert_eq!(take_chars(hwnd), 0);
            save(&window);
            let (reader, saved) = reopen(&path);
            assert_eq!(reader.paragraph(saved, Paragraph { index: 1, ..BODY }), Ok("둘"));
            assert_eq!(reader.paragraph(saved, Paragraph { index: 2, ..BODY }), Ok("째"));
            println!("{ext}: caret history, quick hanging indent, plain shape and column break ran once each");
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n021_third_round_multi_column_break_applies_only_to_the_captured_caret_in_both_formats() {
    on_test_desktop("N021MultiColumnBreak", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        let place = |paragraph: usize, byte: usize| {
            state.preview.borrow_mut().return_from_story(TextPosition { paragraph: Paragraph { index: paragraph, ..BODY }, byte });
        };
        let revision = || state.preview.borrow().document_version().revision;
        for (format, ext) in FORMATS {
            let path = scratch.path().join(format!("multi-column.{ext}"));
            std::fs::write(&path, paragraphs_source(format)).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);

            place(0, "가나다라".len());
            assert!(edit_menu_enabled(&window, MenuCommand::InsertMultiColumnBreak), "{ext}");
            let (target, columns) = state.preview.borrow().multi_column_break_target().unwrap();
            assert_eq!(columns, (1, PageLength(0)), "{ext}: a fresh document has one column");
            // 단 수를 묻는 동안 캐럿이 옮겨지면 나누지 않는다.
            place(1, 0);
            let before = revision();
            assert!(!state.preview.borrow_mut().insert_captured_multi_column_break(target, 2, PageLength(1200)));
            assert_eq!(revision(), before, "{ext}: a moved caret keeps the document");
            place(0, "가나다라".len());
            let (target, _) = state.preview.borrow().multi_column_break_target().unwrap();
            assert!(state.preview.borrow_mut().insert_captured_multi_column_break(target, 2, PageLength(1200)), "{ext}");
            assert_eq!(revision(), before + 1, "{ext}: one multi-column break edit");
            assert_eq!(take_chars(hwnd), 0);
            save(&window);
            let (reader, saved) = reopen(&path);
            assert_eq!(reader.paragraph(saved, BODY), Ok("가나다라"));
            assert_eq!(reader.paragraph(saved, Paragraph { index: 1, ..BODY }), Ok("첫째"));
            assert_eq!(reader.region_columns_at(saved, BODY), Ok((1, PageLength(0))), "{ext}");
            assert_eq!(reader.region_columns_at(saved, Paragraph { index: 1, ..BODY }), Ok((2, PageLength(1200))), "{ext}");
            assert_eq!(reader.region_columns_at(saved, Paragraph { index: 4, ..BODY }), Ok((2, PageLength(1200))), "{ext}");
            println!("{ext}: multi-column break kept the earlier region and started a two-column region");
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n021_third_round_object_keys_move_reorder_and_place_the_selected_floating_png_in_both_formats() {
    use jueony_editor_native::floating_picture_editing::FloatingPicturePlacement;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_END, VK_HOME, VK_PRIOR};
    on_test_desktop("N021FloatingObjectKeys", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        let mut seed = open();
        let fixture = seed.open_document(include_bytes!("../tests/fixtures/floating-behind-text-png.hwpx")).unwrap();
        let revision = || state.preview.borrow().document_version().revision;
        for (format, ext) in FORMATS {
            let path = scratch.path().join(format!("floating.{ext}"));
            std::fs::write(&path, seed.encode_document(fixture, format).unwrap()).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);
            let (owner, point) = {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                let picture = page.pictures.iter().find(|picture| !picture.inline).expect("a floating picture");
                let bounds = picture.bounds;
                let inside = |rect: jueony_editor_native::PageRect, (x, y): (f64, f64)| {
                    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
                };
                // 글자가 겹치지 않은 그림 위 한 점을 눌러야 그림이 골라진다.
                let point = (1..10).flat_map(|i| (1..10).map(move |j| (i, j)))
                    .map(|(i, j)| (bounds.x + bounds.width * f64::from(i) / 10.0, bounds.y + bounds.height * f64::from(j) / 10.0))
                    .find(|&point| !page.text.iter().any(|run| inside(run.bounds, point)))
                    .expect("part of the floating picture is clear of text");
                (picture.owner.unwrap(), point)
            };
            let placement = || state.preview.borrow().floating_png_placement(owner).unwrap();
            let start = placement();
            assert_eq!(start.over_text, Some(false), "{ext}: the fixture sits behind the text");

            // 그림을 고르지 않았으면 화살표는 그림을 옮기지 않는다.
            let before = revision();
            press(&window, VK_RIGHT.0, (false, false, false));
            assert_eq!(revision(), before, "{ext}: an arrow without a selected picture keeps the document");

            click_page_point(&window, point);
            assert!(state.preview.borrow().can_edit_selected_floating_picture(), "{ext}: the floating picture is selected");
            press(&window, VK_RIGHT.0, (false, false, false));
            press(&window, VK_UP.0, (false, false, false));
            assert_eq!(revision(), before + 2, "{ext}: two moves");
            // Shift+Home은 맨 앞으로 보낸다(이미 맨 앞이면 그대로). 그 뒤 Shift+PageUp은 바꿀 것이 없다.
            press(&window, VK_HOME.0, (false, false, true));
            let fronted = revision();
            assert!(fronted == before + 2 || fronted == before + 3, "{ext}: at most one order edit");
            press(&window, VK_PRIOR.0, (false, false, true));
            assert_eq!(revision(), fronted, "{ext}: the front object cannot come further forward");
            press(&window, VK_HOME.0, (true, false, true));
            assert_eq!(revision(), fronted + 1, "{ext}: Ctrl+Shift+Home puts it in front of the text");
            assert!(state.preview.borrow().can_edit_selected_floating_picture(), "{ext}: the picture stays selected");
            assert_eq!(take_chars(hwnd), 0);
            let expected = FloatingPicturePlacement {
                horizontal_offset: start.horizontal_offset + 283,
                vertical_offset: start.vertical_offset - 283,
                over_text: Some(true),
                ..placement()
            };
            assert_eq!(placement(), expected, "{ext}");
            assert!(placement().z_order >= start.z_order, "{ext}");
            save(&window);
            let (reader, saved) = reopen(&path);
            assert_eq!(reader.floating_png_placement(saved, owner), Ok(expected), "{ext}: saved and reopened");

            press(&window, VK_END.0, (true, false, true));
            assert_eq!(placement().over_text, Some(false), "{ext}: Ctrl+Shift+End puts it behind the text again");
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
            assert_eq!(placement().over_text, Some(true), "{ext}: one Undo per key");
            println!("{ext}: arrows moved, Shift+Home kept the order and Ctrl+Shift+Home/End switched the text side");
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n021_top_level_cell_block_lines_merge_and_split_in_both_formats() {
    on_test_desktop("N021CellBlockLines", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        let merged = || state.preview.borrow().page().unwrap().merged_cells.len();
        for (format, ext) in FORMATS {
            let path = scratch.path().join(format!("lines.{ext}"));
            std::fs::write(&path, table_source(format)).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(&window);
            click_table_cell(&window, 0, 0, false);
            key(&window, WM_KEYDOWN, VK_F5.0, (false, false, false), 0, 0);
            assert!(state.preview.borrow().direct_cell_block_for_size_shortcut(), "{ext}");

            // F7은 칸 전체, M은 최상위 표 블록 병합이다. 용지 설정 창은 열리지 않는다.
            press(&window, VK_F7.0, (false, false, false));
            press(&window, VK_M.0, (false, false, false));
            assert_eq!(merged(), 1, "{ext}: F7 then M merged the first column");
            assert_eq!(take_chars(hwnd), 0, "{ext}: M is not typed in a cell block");
            assert!(state.preview.borrow().direct_cell_block_for_size_shortcut(), "{ext}: the merged cell stays selected");

            // 한 칸 블록의 S는 병합 셀을 나눈다.
            crate::table_strip_dialog::TEST_ANSWER.set(Some(crate::table_strip_dialog::TestAnswer::Split(
                crate::table_strip_dialog::Split { rows: 2, columns: 1, equal: true, merge: false },
            )));
            press(&window, VK_S.0, (false, false, false));
            assert_eq!(merged(), 0, "{ext}: S split the merged cell");

            // F8은 줄 전체를 잡는다.
            click_table_cell(&window, 0, 0, false);
            key(&window, WM_KEYDOWN, VK_F5.0, (false, false, false), 0, 0);
            press(&window, VK_F8.0, (false, false, false));
            press(&window, VK_M.0, (false, false, false));
            assert_eq!(merged(), 1, "{ext}: F8 then M merged the first row");

            for _ in 0..3 {
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
            }
            assert_eq!(merged(), 0, "{ext}: three Undo steps restore the grid");
            assert_eq!(std::fs::read(&path).unwrap(), bytes, "{ext}: the source file is untouched");
            println!("{ext}: F7/F8 block lines, M merge and S split edited the top-level table once each");
        }
    });
}
