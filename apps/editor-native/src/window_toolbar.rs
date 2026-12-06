//! 기본·서식 도구 상자와 도구 상자 사용자 설정 (N019 2차, 한글 B054·B055·B056).
//!
//! 도구 상자는 편집 창이 소유한 떠 있는 창이다. 활성화하지 않는 창의 표준 도구 모음이라
//! 단추를 눌러도 문서 캐럿과 키보드 포커스는 편집 창에 남는다. 단추는 메뉴 줄과 같은
//! `WM_COMMAND`를 편집 창에 보내므로 대상·보호·조합 검사는 메뉴 명령이 그대로 맡는다.
//! 처음에는 숨겨 두어 기존 화면 배치와 좌표를 바꾸지 않는다.

use super::*;
use std::collections::BTreeSet;
use windows::Win32::Foundation::SIZE;
use windows::Win32::UI::Controls::{ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, TBBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CheckMenuItem, CreatePopupMenu, DestroyMenu, GW_OWNER, GetCursorPos, GetWindow,
    GetWindowRect, MF_BYCOMMAND, MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, PostMessageW, SW_HIDE,
    SW_SHOWNOACTIVATE, SendMessageW, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_WORKAREA,
    TrackPopupMenu, WINDOW_STYLE, WS_CAPTION, WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_SYSMENU,
    WS_VISIBLE,
};

/// 한글의 두 기본 도구 상자.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Toolbar {
    Basic,
    Format,
}

pub(super) const TOOLBARS: [Toolbar; 2] = [Toolbar::Basic, Toolbar::Format];

const BASIC_BUTTONS: &[(MenuCommand, &str)] = &[
    (MenuCommand::New, "새 문서"),
    (MenuCommand::Open, "열기"),
    (MenuCommand::Save, "저장"),
    (MenuCommand::PrintPreview, "미리 보기"),
    (MenuCommand::Print, "인쇄"),
    (MenuCommand::Undo, "되돌리기"),
    (MenuCommand::Redo, "다시 실행"),
    (MenuCommand::Cut, "오려 두기"),
    (MenuCommand::Copy, "복사"),
    (MenuCommand::Paste, "붙이기"),
    (MenuCommand::Find, "찾기"),
    (MenuCommand::Replace, "바꾸기"),
    (MenuCommand::InsertTable, "표"),
    (MenuCommand::InsertPng, "그림"),
    (MenuCommand::InsertEquation, "수식"),
    (MenuCommand::InsertSymbol, "문자표"),
    (MenuCommand::InsertPageBreak, "쪽 나누기"),
];

const FORMAT_BUTTONS: &[(MenuCommand, &str)] = &[
    (MenuCommand::ParagraphStyle, "문단 스타일"),
    (MenuCommand::CharacterStyle, "글자 스타일"),
    (MenuCommand::Bold, "진하게"),
    (MenuCommand::Italic, "기울임"),
    (MenuCommand::Underline, "밑줄"),
    (MenuCommand::BodySuperscript, "위 첨자"),
    (MenuCommand::BodySubscript, "아래 첨자"),
    (MenuCommand::NormalCharacterShape, "보통 모양"),
    (MenuCommand::BodySizeLarger, "크게"),
    (MenuCommand::BodySizeSmaller, "작게"),
    (MenuCommand::ParagraphLeft, "왼쪽"),
    (MenuCommand::ParagraphCenter, "가운데"),
    (MenuCommand::ParagraphRight, "오른쪽"),
    (MenuCommand::ParagraphJustify, "양쪽"),
    (MenuCommand::ParagraphNumbering, "문단 번호"),
    (MenuCommand::ParagraphBullet, "글머리표"),
    (MenuCommand::QuickHangingIndent, "내어쓰기"),
];

impl Toolbar {
    pub(super) const fn buttons(self) -> &'static [(MenuCommand, &'static str)] {
        match self {
            Self::Basic => BASIC_BUTTONS,
            Self::Format => FORMAT_BUTTONS,
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Basic => "기본 도구 상자",
            Self::Format => "서식 도구 상자",
        }
    }

    pub(super) const fn toggle_command(self) -> MenuCommand {
        match self {
            Self::Basic => MenuCommand::ToggleBasicToolbar,
            Self::Format => MenuCommand::ToggleFormatToolbar,
        }
    }

    const fn index(self) -> i32 {
        match self {
            Self::Basic => 0,
            Self::Format => 1,
        }
    }
}

/// 사용자가 숨긴 단추의 명령 ID. 저장 파일은 한 줄에 ID 하나다.
pub(super) fn parse_hidden_buttons(text: &str) -> BTreeSet<u16> {
    let known: BTreeSet<u16> = TOOLBARS.iter().flat_map(|toolbar| toolbar.buttons()).map(|(command, _)| *command as u16).collect();
    text.lines().filter_map(|line| line.trim().parse::<u16>().ok()).filter(|id| known.contains(id)).collect()
}

pub(super) fn format_hidden_buttons(hidden: &BTreeSet<u16>) -> String {
    hidden.iter().map(|id| format!("{id}\n")).collect()
}

const LAYOUT_FILE: &str = "toolbar-layout.txt";
const PALETTE_CLASS: PCWSTR = w!("JueonyToolPalette");
const TOOLBAR_ID: usize = 0x7b0;
const REFRESH_TIMER: usize = 0x7b1;
const REFRESH_MS: u32 = 400;
/// 사용자 설정 메뉴 항목. 명령 ID와 겹치지 않게 0x7000부터 쓴다.
const CUSTOMIZE_FIRST: usize = 0x7000;

// comctl32 도구 모음 메시지와 스타일(Win32 문서의 값).
const TB_ENABLEBUTTON: u32 = 0x0401;
const TB_BUTTONSTRUCTSIZE: u32 = 0x041E;
const TB_AUTOSIZE: u32 = 0x0421;
const TB_ADDBUTTONSW: u32 = 0x0444;
const TB_ADDSTRINGW: u32 = 0x044D;
const TB_GETMAXSIZE: u32 = 0x0453;
const TB_SETEXTENDEDSTYLE: u32 = 0x0454;
const TBSTYLE_FLAT: u32 = 0x0800;
const TBSTYLE_LIST: u32 = 0x1000;
const CCS_NORESIZE: u32 = 0x0004;
const CCS_NOPARENTALIGN: u32 = 0x0008;
const CCS_NODIVIDER: u32 = 0x0040;
const TBSTYLE_EX_MIXEDBUTTONS: isize = 0x08;
const BTNS_AUTOSIZE: u8 = 0x10;
const BTNS_SHOWTEXT: u8 = 0x40;
const TBSTATE_ENABLED: u8 = 0x04;
const I_IMAGENONE: i32 = -2;

thread_local! {
    // (소유 창, 도구 상자, 떠 있는 창). 한 UI 스레드의 창들만 기록한다.
    static PALETTES: RefCell<Vec<(isize, Toolbar, isize)>> = const { RefCell::new(Vec::new()) };
}

fn palette_of(owner: HWND, toolbar: Toolbar) -> Option<HWND> {
    PALETTES.with_borrow_mut(|palettes| {
        palettes.retain(|(_, _, palette)| unsafe { IsWindow(Some(HWND(*palette as *mut c_void))) }.as_bool());
        palettes.iter().find(|(window, kind, _)| *window == owner.0 as isize && *kind == toolbar)
            .map(|(_, _, palette)| HWND(*palette as *mut c_void))
    })
}

fn visible(window: HWND) -> bool {
    unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(window) }.as_bool()
}

impl WindowState {
    /// 보기 › 기본/서식 도구 상자: 보이면 숨기고, 숨겨져 있으면 연다.
    pub(super) fn toggle_toolbar(&self, hwnd: HWND, toolbar: Toolbar) {
        let shown = match palette_of(hwnd, toolbar) {
            Some(palette) if visible(palette) => {
                let _ = unsafe { ShowWindow(palette, SW_HIDE) };
                false
            }
            Some(palette) => {
                let _ = unsafe { ShowWindow(palette, SW_SHOWNOACTIVATE) };
                true
            }
            None => match self.create_toolbar_palette(hwnd, toolbar) {
                Ok(_) => true,
                Err(_) => {
                    self.set_notice(hwnd, "도구 상자를 열 수 없습니다.");
                    false
                }
            },
        };
        let checked = if shown { MF_CHECKED } else { MF_UNCHECKED };
        unsafe { CheckMenuItem(crate::document_menu::document_menu(hwnd), toolbar.toggle_command() as u32, (MF_BYCOMMAND | checked).0); }
        let _ = unsafe { SetFocus(Some(hwnd)) };
    }

    /// 보기 › 도구 상자 사용자 설정: 단추마다 보이기를 켜고 끈다. 고른 항목 하나를 바꾸고 저장한다.
    pub(super) fn customize_toolbars(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        let mut hidden = self.hidden_toolbar_buttons();
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
            return self.set_notice(hwnd, "도구 상자 사용자 설정을 열 수 없습니다.");
        };
        let mut entries = Vec::new();
        for (group, toolbar) in TOOLBARS.into_iter().enumerate() {
            if group != 0 {
                let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
            }
            for (command, label) in toolbar.buttons() {
                let id = CUSTOMIZE_FIRST + entries.len();
                let text: Vec<u16> = format!("{} · {label}", toolbar.title()).encode_utf16().chain([0]).collect();
                let checked = if hidden.contains(&(*command as u16)) { MF_UNCHECKED } else { MF_CHECKED };
                let _ = unsafe { AppendMenuW(menu, MF_STRING | checked, id, PCWSTR(text.as_ptr())) };
                entries.push(*command);
            }
        }
        let mut point = POINT::default();
        let anchor = self.document_anchor_point(hwnd).or_else(|| unsafe { GetCursorPos(&mut point) }.ok().map(|()| point));
        let chosen = anchor.map(|anchor| {
            self.file_prompt.set(true);
            let selected = unsafe {
                TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_WORKAREA,
                    anchor.x, anchor.y, None, hwnd, None)
            };
            self.end_file_prompt(hwnd);
            selected.0 as usize
        });
        let _ = unsafe { DestroyMenu(menu) };
        let Some(command) = chosen.and_then(|id| id.checked_sub(CUSTOMIZE_FIRST)).and_then(|index| entries.get(index)) else {
            return;
        };
        let id = *command as u16;
        if !hidden.remove(&id) {
            hidden.insert(id);
        }
        if self.store_hidden_toolbar_buttons(&hidden).is_err() {
            self.set_notice(hwnd, "도구 상자 설정을 저장하지 못했습니다. 이번 실행에만 적용합니다.");
        }
        HIDDEN_OVERRIDE.set(Some(hidden));
        // 열려 있는 도구 상자를 새 단추 목록으로 다시 만든다.
        for toolbar in TOOLBARS {
            if let Some(palette) = palette_of(hwnd, toolbar) {
                let was_visible = visible(palette);
                let _ = unsafe { DestroyWindow(palette) };
                if was_visible && self.create_toolbar_palette(hwnd, toolbar).is_err() {
                    self.set_notice(hwnd, "도구 상자를 다시 만들 수 없습니다.");
                }
            }
        }
        let _ = unsafe { SetFocus(Some(hwnd)) };
    }

    fn toolbar_layout_path(&self) -> Option<PathBuf> {
        let profile = self.view_profile.borrow().clone()
            .map(Ok).unwrap_or_else(|| ProfileDirectory::for_current_user(ProfileArea::ViewPreferences)).ok()?;
        Some(profile.ensure().ok()?.join(LAYOUT_FILE))
    }

    pub(super) fn hidden_toolbar_buttons(&self) -> BTreeSet<u16> {
        if let Some(hidden) = HIDDEN_OVERRIDE.with_borrow(Clone::clone) {
            return hidden;
        }
        self.toolbar_layout_path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|text| parse_hidden_buttons(&text))
            .unwrap_or_default()
    }

    fn store_hidden_toolbar_buttons(&self, hidden: &BTreeSet<u16>) -> std::io::Result<()> {
        let path = self.toolbar_layout_path().ok_or_else(|| std::io::Error::other("no profile directory"))?;
        let staged = path.with_extension("txt.tmp");
        std::fs::write(&staged, format_hidden_buttons(hidden))?;
        std::fs::rename(staged, path)
    }

    fn create_toolbar_palette(&self, owner: HWND, toolbar: Toolbar) -> Result<HWND> {
        let instance = HINSTANCE(unsafe { GetModuleHandleW(None)? }.0);
        register_palette_class(instance)?;
        let classes = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES };
        if !unsafe { InitCommonControlsEx(&classes) }.as_bool() {
            return Err(Error::from_hresult(E_FAIL));
        }
        let title: Vec<u16> = toolbar.title().encode_utf16().chain([0]).collect();
        let palette = unsafe {
            CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, PALETTE_CLASS, PCWSTR(title.as_ptr()),
                WS_POPUP | WS_CAPTION | WS_SYSMENU, 0, 0, 240, 60, Some(owner), None, Some(instance), None)?
        };
        let bar = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("ToolbarWindow32"), PCWSTR::null(),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(TBSTYLE_FLAT | TBSTYLE_LIST | CCS_NODIVIDER | CCS_NOPARENTALIGN | CCS_NORESIZE),
                0, 0, 0, 0, Some(palette), Some(HMENU(TOOLBAR_ID as *mut c_void)), Some(instance), None)
        };
        let bar = match bar {
            Ok(bar) => bar,
            Err(error) => {
                let _ = unsafe { DestroyWindow(palette) };
                return Err(error);
            }
        };
        let hidden = self.hidden_toolbar_buttons();
        let send = |message: u32, wparam: usize, lparam: isize| unsafe {
            SendMessageW(bar, message, Some(WPARAM(wparam)), Some(LPARAM(lparam))).0
        };
        send(TB_BUTTONSTRUCTSIZE, size_of::<TBBUTTON>(), 0);
        send(TB_SETEXTENDEDSTYLE, 0, TBSTYLE_EX_MIXEDBUTTONS);
        let mut buttons = Vec::new();
        for (command, label) in toolbar.buttons().iter().filter(|(command, _)| !hidden.contains(&(*command as u16))) {
            // 도구 모음은 TB_ADDSTRING의 문자열을 복사해 둔다. 끝에 빈 문자열 하나를 더 둔다.
            let text: Vec<u16> = label.encode_utf16().chain([0, 0]).collect();
            let index = send(TB_ADDSTRINGW, 0, text.as_ptr() as isize);
            if index < 0 {
                continue;
            }
            buttons.push(TBBUTTON {
                iBitmap: I_IMAGENONE, idCommand: *command as i32, fsState: TBSTATE_ENABLED,
                fsStyle: BTNS_AUTOSIZE | BTNS_SHOWTEXT, iString: index, ..Default::default()
            });
        }
        if !buttons.is_empty() {
            send(TB_ADDBUTTONSW, buttons.len(), buttons.as_ptr() as isize);
        }
        send(TB_AUTOSIZE, 0, 0);
        let mut size = SIZE::default();
        send(TB_GETMAXSIZE, 0, &mut size as *mut SIZE as isize);
        let width = size.cx.max(120);
        let height = size.cy.max(24);
        unsafe {
            let _ = SetWindowPos(bar, None, 0, 0, width, height, SWP_NOACTIVATE | SWP_NOZORDER);
            // 테두리와 제목 줄 크기를 더해 도구 모음이 꼭 맞게 한다.
            let (mut outer, mut inner) = (RECT::default(), RECT::default());
            let _ = GetWindowRect(palette, &mut outer);
            let _ = GetClientRect(palette, &mut inner);
            let frame_x = (outer.right - outer.left) - (inner.right - inner.left);
            let frame_y = (outer.bottom - outer.top) - (inner.bottom - inner.top);
            let origin = self.toolbar_origin(owner, toolbar, frame_y + height);
            let _ = SetWindowPos(palette, None, origin.x, origin.y, width + frame_x, height + frame_y,
                SWP_NOACTIVATE | SWP_NOZORDER);
            let _ = SetTimer(Some(palette), REFRESH_TIMER, REFRESH_MS, None);
            let _ = ShowWindow(palette, SW_SHOWNOACTIVATE);
        }
        PALETTES.with_borrow_mut(|palettes| palettes.push((owner.0 as isize, toolbar, palette.0 as isize)));
        refresh_palette(palette);
        Ok(palette)
    }

    /// 문서 영역의 왼쪽 위에서 도구 상자를 차례로 아래로 놓는다.
    fn toolbar_origin(&self, owner: HWND, toolbar: Toolbar, height: i32) -> POINT {
        let base = self.document_anchor_point(owner).unwrap_or_default();
        POINT { x: base.x, y: base.y + toolbar.index() * (height + 4) }
    }

    /// 도구 상자 단추의 켜짐 상태. 메뉴 줄·빠른 메뉴와 같은 판정을 쓴다.
    fn toolbar_button_states(&self, toolbar: Toolbar) -> Vec<(MenuCommand, bool)> {
        let commands: Vec<MenuCommand> = toolbar.buttons().iter().map(|(command, _)| *command).collect();
        let states = self.command_states(&commands).unwrap_or_else(|| vec![false; commands.len()]);
        commands.into_iter().zip(states).collect()
    }
}

thread_local! {
    // 저장에 실패해도 이번 실행에서는 고른 설정을 쓴다.
    static HIDDEN_OVERRIDE: RefCell<Option<BTreeSet<u16>>> = const { RefCell::new(None) };
}

fn register_palette_class(instance: HINSTANCE) -> Result<()> {
    thread_local! {
        static REGISTERED: Cell<bool> = const { Cell::new(false) };
    }
    if REGISTERED.get() {
        return Ok(());
    }
    let class = WNDCLASSW {
        lpfnWndProc: Some(palette_proc), hInstance: instance, lpszClassName: PALETTE_CLASS,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        ..Default::default()
    };
    if unsafe { RegisterClassW(&class) } == 0 {
        return Err(Error::from_thread());
    }
    REGISTERED.set(true);
    Ok(())
}

fn owner_state<'a>(palette: HWND) -> Option<(HWND, &'a WindowState)> {
    let owner = unsafe { GetWindow(palette, GW_OWNER) }.ok()?;
    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() }?;
    Some((owner, state))
}

fn refresh_palette(palette: HWND) {
    let Some((owner, state)) = owner_state(palette) else { return };
    let Ok(bar) = (unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(palette), TOOLBAR_ID as i32) }) else {
        return;
    };
    let Some(toolbar) = PALETTES.with_borrow(|palettes| {
        palettes.iter().find(|(window, _, kind)| *window == owner.0 as isize && *kind == palette.0 as isize)
            .map(|(_, toolbar, _)| *toolbar)
    }) else { return };
    for (command, enabled) in state.toolbar_button_states(toolbar) {
        unsafe { SendMessageW(bar, TB_ENABLEBUTTON, Some(WPARAM(command as usize)), Some(LPARAM(isize::from(enabled)))) };
    }
}

unsafe extern "system" fn palette_proc(palette: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_COMMAND if lparam.0 != 0 => {
            // 도구 모음 단추: 메뉴 줄과 같은 명령으로 편집 창에 넘긴다.
            if let Ok(owner) = unsafe { GetWindow(palette, GW_OWNER) } {
                let command = wparam.0 & 0xffff;
                if MenuCommand::from_window_message(WPARAM(command), LPARAM(0)).is_some() {
                    let _ = unsafe { PostMessageW(Some(owner), WM_COMMAND, WPARAM(command), LPARAM(0)) };
                }
                let _ = unsafe { SetFocus(Some(owner)) };
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == REFRESH_TIMER => {
            if visible(palette) {
                refresh_palette(palette);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            // 닫기 단추는 숨기기만 하고 보기 메뉴의 확인 표시를 지운다.
            let _ = unsafe { ShowWindow(palette, SW_HIDE) };
            if let Some((owner, _)) = owner_state(palette) {
                let toolbar = PALETTES.with_borrow(|palettes| {
                    palettes.iter().find(|(_, _, window)| *window == palette.0 as isize).map(|(_, toolbar, _)| *toolbar)
                });
                if let Some(toolbar) = toolbar {
                    unsafe { CheckMenuItem(crate::document_menu::document_menu(owner), toolbar.toggle_command() as u32, (MF_BYCOMMAND | MF_UNCHECKED).0); }
                }
                let _ = unsafe { SetFocus(Some(owner)) };
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let _ = unsafe { KillTimer(Some(palette), REFRESH_TIMER) };
            PALETTES.with_borrow_mut(|palettes| palettes.retain(|(_, _, window)| *window != palette.0 as isize));
            unsafe { DefWindowProcW(palette, message, wparam, lparam) }
        }
        _ => unsafe { DefWindowProcW(palette, message, wparam, lparam) },
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod desktop_tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW};

    const TB_BUTTONCOUNT: u32 = 0x0418;

    #[test]
    #[ignore = "requires permission to create an inactive Win32 desktop"]
    fn n019_toolbars_toggle_without_focus_forward_menu_commands_and_keep_customization() {
        on_test_desktop("N019Toolbars", |_| {
            let window = Window::create().unwrap();
            let state = &window.state;
            let hwnd = window.hwnd;
            let scratch = tempfile::tempdir().unwrap();
            state.load_view_profile(ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap());
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            window.draw_initial_frame().unwrap();
            let menu = |command: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None) };
            let checked = |command: MenuCommand| {
                let flags = unsafe { windows::Win32::UI::WindowsAndMessaging::GetMenuState(crate::document_menu::document_menu(hwnd), command as u32, MF_BYCOMMAND) };
                flags & MF_CHECKED.0 != 0
            };

            for toolbar in TOOLBARS {
                menu(toolbar.toggle_command());
                let palette = palette_of(hwnd, toolbar).expect("toolbar window");
                assert!(visible(palette) && checked(toolbar.toggle_command()), "{toolbar:?}");
                assert_eq!(unsafe { GetFocus() }, hwnd, "{toolbar:?}: the document keeps keyboard focus");
                let bar = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(palette), TOOLBAR_ID as i32) }.unwrap();
                let count = unsafe { SendMessageW(bar, TB_BUTTONCOUNT, None, None) }.0 as usize;
                assert_eq!(count, toolbar.buttons().len(), "{toolbar:?}");
            }

            // 단추는 메뉴 줄과 같은 WM_COMMAND를 편집 창에 남긴다.
            let palette = palette_of(hwnd, Toolbar::Basic).unwrap();
            let bar = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(palette), TOOLBAR_ID as i32) }.unwrap();
            unsafe { SendMessageW(palette, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), Some(LPARAM(bar.0 as isize))) };
            let mut posted = MSG::default();
            assert!(unsafe { PeekMessageW(&mut posted, Some(hwnd), WM_COMMAND, WM_COMMAND, PM_REMOVE) }.as_bool());
            assert_eq!((posted.wParam.0, posted.lParam.0), (MenuCommand::Undo as usize, 0));

            // 닫기 단추와 메뉴 다시 누르기는 숨기기만 한다.
            unsafe { SendMessageW(palette, WM_CLOSE, None, None) };
            assert!(!visible(palette) && !checked(MenuCommand::ToggleBasicToolbar));
            menu(MenuCommand::ToggleBasicToolbar);
            assert!(visible(palette) && checked(MenuCommand::ToggleBasicToolbar));
            menu(MenuCommand::ToggleFormatToolbar);
            assert!(!visible(palette_of(hwnd, Toolbar::Format).unwrap()));

            // 사용자 설정은 프로필 파일에 남고 다시 읽힌다.
            let hidden: BTreeSet<u16> = [MenuCommand::Find as u16, MenuCommand::Bold as u16].into();
            state.store_hidden_toolbar_buttons(&hidden).unwrap();
            HIDDEN_OVERRIDE.set(None);
            assert_eq!(state.hidden_toolbar_buttons(), hidden);
            let _ = unsafe { DestroyWindow(palette) };
            menu(MenuCommand::ToggleBasicToolbar);
            let rebuilt = palette_of(hwnd, Toolbar::Basic).unwrap();
            let bar = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(rebuilt), TOOLBAR_ID as i32) }.unwrap();
            let count = unsafe { SendMessageW(bar, TB_BUTTONCOUNT, None, None) }.0 as usize;
            assert_eq!(count, BASIC_BUTTONS.len() - 1, "Find is hidden from the basic toolbar");
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn n019_toolbar_buttons_are_installed_menu_commands_once_per_toolbar() {
        for toolbar in TOOLBARS {
            let mut seen = HashSet::new();
            assert!(!toolbar.buttons().is_empty());
            for (command, label) in toolbar.buttons() {
                assert!(!label.is_empty());
                assert!(seen.insert(*command as u16), "{toolbar:?} lists {command:?} twice");
                assert_eq!(MenuCommand::from_window_message(WPARAM(*command as usize), LPARAM(0)), Some(*command));
                assert!((*command as usize) < CUSTOMIZE_FIRST, "{command:?} collides with the customize menu");
            }
        }
    }

    #[test]
    fn n019_toolbar_layout_round_trips_and_ignores_unknown_lines() {
        let hidden: BTreeSet<u16> = [MenuCommand::Find as u16, MenuCommand::Bold as u16].into();
        assert_eq!(parse_hidden_buttons(&format_hidden_buttons(&hidden)), hidden);
        assert_eq!(parse_hidden_buttons("abc\n\n65535\n 1016 \r\n"), [MenuCommand::Find as u16].into());
        assert!(parse_hidden_buttons("").is_empty());
    }
}
