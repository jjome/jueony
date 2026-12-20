//! 사용자 설정 (도구 > 사용자 설정): the tool bars' buttons, the menus' rows and the shortcut keys, each
//! with 처음 값으로. Nothing changes until 설정.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_CHILD, GW_HWNDNEXT, GetDlgCtrlID, GetWindow, IDYES, MB_ICONQUESTION, MB_YESNO, MessageBoxW, SW_HIDE, SW_SHOW, SendMessageW, ShowWindow,
};
use windows::core::{PCWSTR, w};

use crate::customize::{self as data, Bar, Chord, Keys, MOST_BARS, MenuChange, SEPARATOR, Setup};
use crate::document_menu::{MENU_COUNT, MenuCommand, menu_heading, menu_items};
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field};
use crate::simple_dialog::{self as sd, Answer, CANCEL, Dialog, SET};

/// Tab `n` holds ids `FIRST + 100 * n ..`.
const FIRST: u16 = 4200;
const BARS: u16 = 4200;
const NEW_NAME: u16 = 4201;
const NEW_BAR: u16 = 4202;
const DELETE_BAR: u16 = 4203;
const BAR_SHOWN: u16 = 4204;
const BAR_ITEMS: u16 = 4205;
const BAR_ADD: u16 = 4206;
const BAR_REMOVE: u16 = 4207;
const BAR_UP: u16 = 4208;
const BAR_DOWN: u16 = 4209;
const BAR_LINE: u16 = 4210;
const BAR_KIND: u16 = 4211;
const BAR_COMMANDS: u16 = 4212;
const BAR_RESET: u16 = 4213;
const MENUS: u16 = 4300;
const MENU_ITEMS: u16 = 4301;
const MENU_TOGGLE: u16 = 4302;
const MENU_ADD: u16 = 4303;
const MENU_REMOVE: u16 = 4304;
const MENU_KIND: u16 = 4305;
const MENU_COMMANDS: u16 = 4306;
const MENU_RESET: u16 = 4307;
const KEY_KIND: u16 = 4400;
const KEY_COMMANDS: u16 = 4401;
const KEY_NOW: u16 = 4402;
const KEY_CTRL: u16 = 4403;
const KEY_ALT: u16 = 4404;
const KEY_SHIFT: u16 = 4405;
const KEY_NAME: u16 = 4406;
const KEY_SET: u16 = 4407;
const KEY_OFF: u16 = 4408;
const KEY_RESET: u16 = 4409;
const KEY_STATUS: u16 = 4410;
const KEY_CHANGED: u16 = 4411;
const KEY_UNDO: u16 = 4412;
/// The second key, pressed after the first one is let go; its first row is none.
const KEY_THEN: u16 = 4413;
/// The field that takes a shortcut as it is pressed.
const KEY_PRESS: u16 = 4414;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;
/// What [`KEY_PRESS`] sends when a key was pressed in it, beside an edit field's own codes.
const KEY_PRESSED: u16 = 0x0900;
const PRESS_HERE: &str = "여기서 누르기";

const CONTROLS: &[Control] = &[
    c(SET, Kind::DefaultButton, [600, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [600, 45, 80, 28], "취소"),
    // 도구 상자.
    c(0x4F00, Kind::Label, [30, 54, 68, 23], "도구 상자"),
    c(BARS, Kind::Combo, [100, 54, 170, 23], ""),
    c(BAR_SHOWN, Kind::Check, [282, 55, 70, 20], "보이기"),
    c(DELETE_BAR, Kind::Button, [360, 53, 60, 25], "지우기"),
    field(NEW_NAME, [444, 57, 70, 18], ""),
    c(NEW_BAR, Kind::Button, [524, 53, 60, 25], "만들기"),
    c(0x4F01, Kind::Label, [30, 86, 200, 20], "도구 상자의 단추"),
    c(BAR_ITEMS, Kind::List, [30, 108, 220, 300], ""),
    c(BAR_ADD, Kind::Button, [262, 130, 76, 26], "◀ 넣기"),
    c(BAR_REMOVE, Kind::Button, [262, 162, 76, 26], "빼기 ▶"),
    c(BAR_LINE, Kind::Button, [262, 194, 76, 26], "구분선"),
    c(BAR_UP, Kind::Button, [262, 240, 76, 26], "위로"),
    c(BAR_DOWN, Kind::Button, [262, 272, 76, 26], "아래로"),
    c(BAR_RESET, Kind::Button, [262, 380, 76, 26], "처음 값으로"),
    c(0x4F02, Kind::Label, [350, 86, 40, 20], "기능"),
    c(BAR_KIND, Kind::Combo, [392, 84, 192, 23], ""),
    c(BAR_COMMANDS, Kind::List, [350, 112, 234, 296], ""),
    // 메뉴.
    c(0x4F10, Kind::Label, [30, 54, 40, 23], "메뉴"),
    c(MENUS, Kind::Combo, [72, 54, 178, 23], ""),
    c(0x4F11, Kind::Label, [30, 86, 220, 20], "메뉴 항목 (✕는 감춘 항목)"),
    c(MENU_ITEMS, Kind::List, [30, 108, 220, 300], ""),
    c(MENU_TOGGLE, Kind::Button, [262, 130, 76, 26], "보기/감추기"),
    c(MENU_ADD, Kind::Button, [262, 170, 76, 26], "◀ 넣기"),
    c(MENU_REMOVE, Kind::Button, [262, 202, 76, 26], "빼기 ▶"),
    c(MENU_RESET, Kind::Button, [262, 380, 76, 26], "처음 값으로"),
    c(0x4F12, Kind::Label, [350, 86, 40, 20], "기능"),
    c(MENU_KIND, Kind::Combo, [392, 84, 192, 23], ""),
    c(MENU_COMMANDS, Kind::List, [350, 112, 234, 296], ""),
    // 단축키.
    c(0x4F20, Kind::Label, [30, 54, 40, 23], "기능"),
    c(KEY_KIND, Kind::Combo, [72, 54, 208, 23], ""),
    c(KEY_COMMANDS, Kind::List, [30, 84, 250, 324], ""),
    c(0x4F21, Kind::Section, [300, 54, 284, 16], "지금 단축키"),
    c(KEY_NOW, Kind::Label, [310, 76, 274, 20], ""),
    c(0x4F22, Kind::Section, [300, 108, 284, 16], "새 단축키"),
    c(KEY_CTRL, Kind::Check, [310, 132, 54, 20], "Ctrl"),
    c(KEY_ALT, Kind::Check, [368, 132, 46, 20], "Alt"),
    c(KEY_SHIFT, Kind::Check, [418, 132, 56, 20], "Shift"),
    c(KEY_NAME, Kind::Combo, [478, 130, 106, 23], ""),
    c(0x4F24, Kind::Label, [310, 160, 50, 23], "다음 키"),
    c(KEY_THEN, Kind::Combo, [362, 160, 96, 23], ""),
    field(KEY_PRESS, [478, 163, 100, 18], ""),
    c(KEY_STATUS, Kind::Status, [310, 190, 274, 36], ""),
    c(KEY_SET, Kind::Button, [310, 228, 86, 26], "지정"),
    c(KEY_OFF, Kind::Button, [404, 228, 86, 26], "이 키 끄기"),
    c(0x4F23, Kind::Section, [300, 264, 284, 16], "바꾼 단축키"),
    c(KEY_CHANGED, Kind::List, [302, 284, 282, 92], ""),
    c(KEY_UNDO, Kind::Button, [310, 382, 86, 26], "되돌리기"),
    c(KEY_RESET, Kind::Button, [498, 382, 86, 26], "처음 값으로"),
];

static LAYOUT: Layout = Layout {
    width: 692, height: 432, controls: CONTROLS,
    decor: &[Decor::Tabs { x: 26, y: 11, labels: &["도구 상자", "메뉴", "단축키"] }, Decor::Frame([16, 40, 576, 380])],
};

/// Which tab a label without a command belongs to, by its id.
fn tab_of(id: u16) -> Option<usize> {
    match id {
        FIRST..=4499 => Some(usize::from((id - FIRST) / 100)),
        0x4F00..=0x4F2F => Some(usize::from((id - 0x4F00) / 0x10)),
        _ => None,
    }
}

/// One row of a menu, as the dialog lists it.
#[derive(Clone, Debug)]
pub(crate) struct MenuRow {
    pub(crate) id: u16,
    pub(crate) label: String,
}

struct CustomizeDialog {
    setup: RefCell<Setup>,
    /// Each menu's name and its own rows.
    menus: Vec<(String, Vec<MenuRow>)>,
    bar: Cell<usize>,
    menu: Cell<usize>,
    /// The commands the right-hand lists show, by tab.
    offered: RefCell<[Vec<u16>; 3]>,
    /// What a shortcut of the program itself does.
    built_in: fn(Keys) -> Option<String>,
    /// Whether the key pressed next in [`KEY_PRESS`] is a second one.
    second_next: Cell<bool>,
}

thread_local! {
    /// The key last pressed in [`KEY_PRESS`], until the dialog takes it.
    static PRESSED: Cell<Option<Chord>> = const { Cell::new(None) };
}

/// Takes every key pressed in [`KEY_PRESS`] as a shortcut. Tab, Esc and Enter alone stay the dialog's.
unsafe extern "system" fn press_proc(control: HWND, message: u32, word: WPARAM, parameter: LPARAM, _id: usize, dialog: usize) -> LRESULT {
    const WM_GETDLGCODE: u32 = 0x0087;
    const WM_NCDESTROY: u32 = 0x0082;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_CHAR: u32 = 0x0102;
    const WM_SYSKEYDOWN: u32 = 0x0104;
    const WM_SYSCHAR: u32 = 0x0106;
    const WM_COMMAND: u32 = 0x0111;
    const WM_PASTE: u32 = 0x0302;
    let held = |key: i32| unsafe { GetKeyState(key) } < 0;
    let (shift, ctrl, alt) = (held(0x10), held(0x11), held(0x12));
    let dialogs_own = !ctrl && !alt && matches!(word.0, 0x09 | 0x0D | 0x1B);
    match message {
        // DLGC_WANTALLKEYS
        WM_GETDLGCODE if !dialogs_own => return LRESULT(4),
        WM_KEYDOWN | WM_SYSKEYDOWN if !dialogs_own => {
            // Shift, Ctrl, Alt and the Windows keys only go with another key.
            if !matches!(word.0, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5) && parameter.0 & (1 << 30) == 0 {
                PRESSED.set(u16::try_from(word.0).ok().map(|key| Chord { ctrl, alt, shift, key }));
                let code = usize::from(KEY_PRESS) | usize::from(KEY_PRESSED) << 16;
                unsafe { SendMessageW(HWND(dialog as *mut _), WM_COMMAND, Some(WPARAM(code)), Some(LPARAM(control.0 as isize))) };
            }
            return LRESULT(0);
        }
        WM_CHAR | WM_SYSCHAR | WM_PASTE => return LRESULT(0),
        WM_NCDESTROY => {
            let _ = unsafe { RemoveWindowSubclass(control, Some(press_proc), 1) };
        }
        _ => {}
    }
    unsafe { DefSubclassProc(control, message, word, parameter) }
}

fn ask(window: HWND, question: &str) -> bool {
    let wide: Vec<u16> = question.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("사용자 설정"), MB_YESNO | MB_ICONQUESTION) == IDYES }
}

fn select(window: HWND, id: u16, at: usize) {
    if let Some(combo) = sd::control(window, id) {
        unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(at)), None) };
    }
}

/// The kinds of 기능: the classic menus, and for tool bars the lists and colour buttons.
fn kinds(with_special: bool) -> Vec<String> {
    let mut names: Vec<String> = (0..MENU_COUNT).map(|menu| menu_heading(menu).unwrap_or_default()).collect();
    if with_special {
        names.push("서식 목록".to_owned());
    }
    names
}

fn commands_of(kind: usize) -> Vec<u16> {
    if kind >= MENU_COUNT {
        return data::SPECIAL.iter().map(|(id, _)| *id).collect();
    }
    menu_items(kind).iter().map(|(command, _): &(MenuCommand, _)| *command as u16).collect()
}

fn refill_combo(window: HWND, id: u16, names: &[String], selected: usize) {
    if let Some(combo) = sd::control(window, id) {
        unsafe { SendMessageW(combo, CB_RESETCONTENT, None, None) };
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    hd::fill_combo(window, id, &names, selected);
}

impl CustomizeDialog {
    /// The items of the chosen bar; a bar that was never changed starts from the built-in ones.
    fn bar_items(&self) -> Vec<u16> {
        let bar = self.bar.get();
        self.setup.borrow().bars.get(bar).and_then(|bar| bar.items.clone()).unwrap_or_else(|| data::starting_items(bar))
    }

    fn set_bar_items(&self, window: HWND, items: Vec<u16>, selected: usize) {
        if let Some(bar) = self.setup.borrow_mut().bars.get_mut(self.bar.get()) {
            bar.items = Some(items);
        }
        self.show_bar(window, Some(selected));
    }

    fn show_bar(&self, window: HWND, selected: Option<usize>) {
        let rows: Vec<String> = self.bar_items().into_iter().map(data::item_name).collect();
        sd::fill_list(window, BAR_ITEMS, &rows, selected);
        let shown = self.setup.borrow().bars.get(self.bar.get()).is_some_and(|bar| bar.shown);
        sd::check(window, BAR_SHOWN, shown);
        sd::enable(window, DELETE_BAR, self.bar.get() > data::FORMAT);
    }

    fn show_bars(&self, window: HWND) {
        let names: Vec<String> = self.setup.borrow().bars.iter().map(|bar| bar.name.clone()).collect();
        refill_combo(window, BARS, &names, self.bar.get());
        self.show_bar(window, None);
    }

    fn show_commands(&self, window: HWND, tab: usize, kind_box: u16, list: u16) {
        let kind = hd::combo_selection(window, kind_box).unwrap_or(0);
        let commands = commands_of(kind);
        let rows: Vec<String> = commands.iter().map(|id| data::item_name(*id)).collect();
        self.offered.borrow_mut()[tab] = commands;
        sd::fill_list(window, list, &rows, Some(0));
    }

    fn offered_command(&self, window: HWND, tab: usize, list: u16) -> Option<u16> {
        self.offered.borrow()[tab].get(sd::list_selection(window, list)?).copied()
    }

    fn change_menu(&self, change: impl FnOnce(&mut MenuChange)) {
        let menu = self.menu.get();
        let mut setup = self.setup.borrow_mut();
        let place = setup.menus.iter().position(|kept| kept.menu == menu).unwrap_or_else(|| {
            setup.menus.push(MenuChange { menu, ..MenuChange::default() });
            setup.menus.len() - 1
        });
        change(&mut setup.menus[place]);
        if setup.menus[place].hidden.is_empty() && setup.menus[place].added.is_empty() {
            setup.menus.remove(place);
        }
    }

    fn menu_change(&self) -> MenuChange {
        self.setup.borrow().menus.iter().find(|kept| kept.menu == self.menu.get()).cloned().unwrap_or_default()
    }

    fn show_menu(&self, window: HWND, selected: Option<usize>) {
        let change = self.menu_change();
        let own = self.menus.get(self.menu.get()).map(|(_, rows)| rows.as_slice()).unwrap_or_default();
        let rows: Vec<String> = own.iter()
            .map(|row| if change.hidden.contains(&row.id) { format!("✕ {}", row.label) } else { row.label.clone() })
            .chain(change.added.iter().map(|id| format!("+ {}", data::item_name(*id)))).collect();
        sd::fill_list(window, MENU_ITEMS, &rows, selected);
    }

    fn typed_keys(&self, window: HWND) -> Option<Keys> {
        let names = data::key_names();
        let key = names.get(hd::combo_selection(window, KEY_NAME)?)?.0;
        let first = Chord { ctrl: sd::checked(window, KEY_CTRL), alt: sd::checked(window, KEY_ALT), shift: sd::checked(window, KEY_SHIFT), key };
        let second = hd::combo_selection(window, KEY_THEN).and_then(|at| at.checked_sub(1)).and_then(|at| names.get(at)).map(|(key, _)| *key);
        Some(Keys { first, second })
    }

    /// What the keys run before any change: a menu command's own key, or one only the program knows.
    fn own_holder(&self, keys: Keys) -> Option<String> {
        (0..MENU_COUNT).flat_map(|menu| menu_items(menu).iter()).find_map(|(command, title)| {
            let title = unsafe { title.to_string() }.ok()?;
            title.split_once('\t')?.1.split(" / ").any(|own| Keys::parse(own) == Some(keys)).then(|| data::item_name(*command as u16))
        }).or_else(|| (self.built_in)(keys))
    }

    /// The command that has `keys` now, from the changes or as its own key.
    fn holder(&self, keys: Keys) -> Option<String> {
        if let Some((_, command)) = self.setup.borrow().keys.iter().find(|(kept, _)| *kept == keys) {
            return Some(if *command == 0 { "꺼 둔 키입니다.".to_owned() } else { format!("지금: {}", data::item_name(*command)) });
        }
        self.own_holder(keys).map(|name| format!("지금: {name}"))
    }

    /// What can no longer be pressed once `keys` run something, because one key is the start of the other.
    fn blocked(&self, keys: Keys) -> Option<String> {
        let changed = self.setup.borrow().blocked_by(keys);
        if let Some((kept, command)) = changed.first() {
            let more = if changed.len() > 1 { format!(" 외 {}개", changed.len() - 1) } else { String::new() };
            return Some(format!("{}({}){more}", kept.name(), data::item_name(*command)));
        }
        if keys.second.is_none() {
            return keys.first.leads_built_in().then(|| format!("{}로 시작하는 기본 단축키", keys.first.name()));
        }
        // The program's own two-key shortcuts and a new one can start with the same key.
        let alone = Keys::one(keys.first);
        if keys.first.leads_built_in() || self.setup.borrow().keys.iter().any(|(kept, _)| *kept == alone || (kept.first == keys.first && kept.second.is_some())) {
            return None;
        }
        self.own_holder(alone).map(|name| format!("{}({name})", keys.first.name()))
    }

    /// A key pressed in [`KEY_PRESS`]: the first one, or after it the second.
    fn take_pressed(&self, window: HWND, pressed: Chord) {
        let names = data::key_names();
        let Some(at) = names.iter().position(|(key, _)| *key == pressed.key) else { return };
        if self.second_next.get() && !pressed.ctrl && !pressed.alt {
            select(window, KEY_THEN, at + 1);
            self.second_next.set(false);
        } else {
            sd::check(window, KEY_CTRL, pressed.ctrl);
            sd::check(window, KEY_ALT, pressed.alt);
            sd::check(window, KEY_SHIFT, pressed.shift);
            select(window, KEY_NAME, at);
            select(window, KEY_THEN, 0);
            self.second_next.set(pressed.allowed());
        }
        let name = self.typed_keys(window).map(Keys::name).unwrap_or_default();
        sd::set_text(window, KEY_PRESS, &name);
        self.show_key(window);
    }

    fn show_key(&self, window: HWND) {
        let command = self.offered_command(window, 2, KEY_COMMANDS);
        let now = command.and_then(|command| {
            let changed = self.setup.borrow().keys.iter().find(|(_, taken)| *taken == command).map(|(keys, _)| keys.name());
            changed.or_else(|| {
                (0..MENU_COUNT).flat_map(|menu| menu_items(menu).iter()).find(|(listed, _)| *listed as u16 == command)
                    .and_then(|(_, title)| unsafe { title.to_string() }.ok())
                    .and_then(|title| title.split_once('\t').map(|(_, keys)| Keys::parse(keys).map_or_else(|| keys.to_owned(), Keys::name)))
            })
        });
        sd::set_text(window, KEY_NOW, now.as_deref().unwrap_or("없음"));
        let status = self.typed_keys(window).map_or_else(String::new, |keys| {
            if !keys.allowed() {
                return "Ctrl이나 Alt와 함께 누르는 키, 또는 F1~F12를 고르세요.".to_owned();
            }
            let now = self.holder(keys).unwrap_or_else(|| "쓰는 기능이 없는 키입니다.".to_owned());
            match self.blocked(keys) {
                Some(blocked) => format!("{now} 지정하면 {blocked}을(를) 못 씁니다."),
                None => now,
            }
        });
        sd::set_text(window, KEY_STATUS, &status);
    }

    fn show_changed_keys(&self, window: HWND) {
        let rows: Vec<String> = self.setup.borrow().keys.iter().map(|(keys, command)| {
            format!("{}  →  {}", keys.name(), if *command == 0 { "끔".to_owned() } else { data::item_name(*command) })
        }).collect();
        sd::fill_list(window, KEY_CHANGED, &rows, Some(0));
    }

    fn give_key(&self, window: HWND, command: u16) {
        let Some(keys) = self.typed_keys(window) else { return sd::warn(window, "키를 고르세요.") };
        if !keys.allowed() {
            return sd::warn(window, "글자나 이동 키는 Ctrl이나 Alt와 함께 지정하세요.");
        }
        if command != 0 && let Some(blocked) = self.blocked(keys)
            && !ask(window, &format!("{}을(를) 지정하면 {blocked}을(를) 쓸 수 없습니다.\n지정할까요?", keys.name()))
        {
            return;
        }
        self.setup.borrow_mut().give(keys, command);
        self.second_next.set(false);
        self.show_changed_keys(window);
        self.show_key(window);
    }

    fn show_tab(&self, window: HWND, tab: usize) {
        let mut child = unsafe { GetWindow(window, GW_CHILD) };
        while let Ok(control) = child {
            if let Some(page) = tab_of(unsafe { GetDlgCtrlID(control) } as u16) {
                let _ = unsafe { ShowWindow(control, if page == tab { SW_SHOW } else { SW_HIDE }) };
            }
            child = unsafe { GetWindow(control, GW_HWNDNEXT) };
        }
        hd::set_active_tab(window, tab);
    }
}

impl Dialog for CustomizeDialog {
    fn start(&self, window: HWND) {
        self.show_bars(window);
        refill_combo(window, BAR_KIND, &kinds(true), 0);
        self.show_commands(window, 0, BAR_KIND, BAR_COMMANDS);
        let names: Vec<String> = self.menus.iter().map(|(name, _)| name.clone()).collect();
        refill_combo(window, MENUS, &names, 0);
        self.show_menu(window, None);
        refill_combo(window, MENU_KIND, &kinds(false), 0);
        self.show_commands(window, 1, MENU_KIND, MENU_COMMANDS);
        refill_combo(window, KEY_KIND, &kinds(false), 0);
        self.show_commands(window, 2, KEY_KIND, KEY_COMMANDS);
        let keys: Vec<String> = data::key_names().into_iter().map(|(_, name)| name).collect();
        refill_combo(window, KEY_NAME, &keys, 0);
        let keys: Vec<String> = std::iter::once("(없음)".to_owned()).chain(keys).collect();
        refill_combo(window, KEY_THEN, &keys, 0);
        sd::check(window, KEY_CTRL, true);
        if let Some(control) = sd::control(window, KEY_PRESS) {
            sd::set_text(window, KEY_PRESS, PRESS_HERE);
            let _ = unsafe { SetWindowSubclass(control, Some(press_proc), 1, window.0 as usize) };
            // The input method would take the keys pressed here.
            windows::core::link!("imm32.dll" "system" fn ImmAssociateContext(hwnd: HWND, context: isize) -> isize);
            unsafe { ImmAssociateContext(control, 0) };
        }
        self.show_changed_keys(window);
        self.show_key(window);
        self.show_tab(window, 0);
    }

    fn tab(&self, window: HWND, index: usize) {
        self.show_tab(window, index);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> Answer {
        // CBN_SELCHANGE and LBN_SELCHANGE are both 1; LBN_DBLCLK is 2.
        match (id, code) {
            (SET, 0) => return Answer::Close(true),
            (BARS, 1) => {
                self.bar.set(hd::combo_selection(window, BARS).unwrap_or(0));
                self.show_bar(window, None);
            }
            (BAR_SHOWN, 0) => {
                let shown = sd::checked(window, BAR_SHOWN);
                if let Some(bar) = self.setup.borrow_mut().bars.get_mut(self.bar.get()) {
                    bar.shown = shown;
                }
            }
            (NEW_BAR, 0) => {
                let name = sd::text(window, NEW_NAME).trim().to_owned();
                if name.is_empty() {
                    sd::warn(window, "새 도구 상자의 이름을 입력하세요.");
                } else if self.setup.borrow().bars.len() >= MOST_BARS {
                    sd::warn(window, "도구 상자는 여섯 개까지 만들 수 있습니다.");
                } else if self.setup.borrow().bars.iter().any(|bar| bar.name == name) {
                    sd::warn(window, "같은 이름의 도구 상자가 있습니다.");
                } else {
                    self.setup.borrow_mut().bars.push(Bar { name, shown: true, items: Some(Vec::new()) });
                    self.bar.set(self.setup.borrow().bars.len() - 1);
                    sd::set_text(window, NEW_NAME, "");
                    self.show_bars(window);
                }
            }
            (DELETE_BAR, 0) if self.bar.get() > data::FORMAT => {
                self.setup.borrow_mut().bars.remove(self.bar.get());
                self.bar.set(self.bar.get() - 1);
                self.show_bars(window);
            }
            (BAR_KIND, 1) => self.show_commands(window, 0, BAR_KIND, BAR_COMMANDS),
            (BAR_ADD, 0) | (BAR_COMMANDS, 2) | (BAR_LINE, 0) => {
                let added = if id == BAR_LINE { Some(SEPARATOR) } else { self.offered_command(window, 0, BAR_COMMANDS) };
                if let Some(added) = added {
                    let mut items = self.bar_items();
                    let at = sd::list_selection(window, BAR_ITEMS).map_or(items.len(), |at| (at + 1).min(items.len()));
                    items.insert(at, added);
                    self.set_bar_items(window, items, at);
                }
            }
            (BAR_REMOVE, 0) | (BAR_ITEMS, 2) => {
                if let Some(at) = sd::list_selection(window, BAR_ITEMS) {
                    let mut items = self.bar_items();
                    if at < items.len() {
                        items.remove(at);
                        let next = at.min(items.len().saturating_sub(1));
                        self.set_bar_items(window, items, next);
                    }
                }
            }
            (BAR_UP | BAR_DOWN, 0) => {
                if let Some(at) = sd::list_selection(window, BAR_ITEMS) {
                    let mut items = self.bar_items();
                    let to = if id == BAR_UP { at.checked_sub(1) } else { Some(at + 1).filter(|to| *to < items.len()) };
                    if let Some(to) = to {
                        items.swap(at, to);
                        self.set_bar_items(window, items, to);
                    }
                }
            }
            (BAR_RESET, 0) => {
                let bar = self.bar.get();
                if let Some(kept) = self.setup.borrow_mut().bars.get_mut(bar) {
                    kept.items = if bar <= data::FORMAT { None } else { Some(Vec::new()) };
                    kept.shown = true;
                }
                self.show_bar(window, None);
            }
            (MENUS, 1) => {
                self.menu.set(hd::combo_selection(window, MENUS).unwrap_or(0));
                self.show_menu(window, None);
            }
            (MENU_KIND, 1) => self.show_commands(window, 1, MENU_KIND, MENU_COMMANDS),
            (MENU_TOGGLE, 0) | (MENU_ITEMS, 2) => {
                let own = self.menus.get(self.menu.get()).map_or(0, |(_, rows)| rows.len());
                if let Some(at) = sd::list_selection(window, MENU_ITEMS).filter(|at| *at < own) {
                    let id = self.menus[self.menu.get()].1[at].id;
                    self.change_menu(|change| match change.hidden.iter().position(|hidden| *hidden == id) {
                        Some(place) => { change.hidden.remove(place); }
                        None => change.hidden.push(id),
                    });
                    self.show_menu(window, Some(at));
                }
            }
            (MENU_ADD, 0) | (MENU_COMMANDS, 2) => {
                if let Some(command) = self.offered_command(window, 1, MENU_COMMANDS) {
                    self.change_menu(|change| {
                        if !change.added.contains(&command) {
                            change.added.push(command);
                        }
                    });
                    let last = self.menus.get(self.menu.get()).map_or(0, |(_, rows)| rows.len()) + self.menu_change().added.len();
                    self.show_menu(window, last.checked_sub(1));
                }
            }
            (MENU_REMOVE, 0) => {
                let own = self.menus.get(self.menu.get()).map_or(0, |(_, rows)| rows.len());
                match sd::list_selection(window, MENU_ITEMS) {
                    Some(at) if at >= own => {
                        self.change_menu(|change| {
                            if at - own < change.added.len() {
                                change.added.remove(at - own);
                            }
                        });
                        self.show_menu(window, at.checked_sub(1));
                    }
                    Some(_) => sd::warn(window, "메뉴에 원래 있던 항목은 뺄 수 없습니다. 감추기를 쓰세요."),
                    None => {}
                }
            }
            (MENU_RESET, 0) => {
                let menu = self.menu.get();
                self.setup.borrow_mut().menus.retain(|kept| kept.menu != menu);
                self.show_menu(window, None);
            }
            (KEY_KIND, 1) => {
                self.show_commands(window, 2, KEY_KIND, KEY_COMMANDS);
                self.show_key(window);
            }
            (KEY_COMMANDS | KEY_NAME | KEY_THEN, 1) | (KEY_CTRL | KEY_ALT | KEY_SHIFT, 0) => self.show_key(window),
            // EN_SETFOCUS: coming back to the field starts a shortcut again.
            (KEY_PRESS, 0x0100) => self.second_next.set(false),
            (KEY_PRESS, KEY_PRESSED) => {
                if let Some(pressed) = PRESSED.take() {
                    self.take_pressed(window, pressed);
                }
            }
            (KEY_SET, 0) => match self.offered_command(window, 2, KEY_COMMANDS) {
                Some(command) => self.give_key(window, command),
                None => sd::warn(window, "단축키를 줄 기능을 고르세요."),
            },
            (KEY_OFF, 0) => self.give_key(window, 0),
            (KEY_UNDO, 0) => {
                if let Some(at) = sd::list_selection(window, KEY_CHANGED) {
                    let mut setup = self.setup.borrow_mut();
                    if at < setup.keys.len() {
                        setup.keys.remove(at);
                    }
                }
                self.show_changed_keys(window);
                self.show_key(window);
            }
            (KEY_RESET, 0) => {
                self.setup.borrow_mut().keys.clear();
                self.show_changed_keys(window);
                self.show_key(window);
            }
            _ => {}
        }
        Answer::Stay
    }
}

/// Shows 사용자 설정 on `setup`; what 설정 keeps. `menus` names each menu and its own rows, and
/// `built_in` says what a shortcut does that no menu shows.
pub(crate) fn show(
    owner: HWND, setup: Setup, menus: Vec<(String, Vec<MenuRow>)>, built_in: fn(Keys) -> Option<String>,
) -> Option<Setup> {
    let dialog = CustomizeDialog {
        setup: RefCell::new(setup), menus, bar: Cell::new(0), menu: Cell::new(0),
        offered: RefCell::new([Vec::new(), Vec::new(), Vec::new()]),
        built_in, second_next: Cell::new(false),
    };
    sd::run(owner, "사용자 설정", &LAYOUT, &dialog).then(|| dialog.setup.into_inner())
}
