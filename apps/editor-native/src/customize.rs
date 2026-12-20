//! 사용자 설정: which buttons the tool bars have, what the menus show and which keys run what. Kept in
//! `customize.txt` with Jueony's other data files, one tab-separated line per bar, menu and key.

use std::cell::RefCell;

use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, DeleteMenu, GetMenuItemCount, GetMenuItemID, GetSubMenu, HMENU, MF_BYPOSITION, MF_SEPARATOR, MF_STRING,
};
use windows::core::PCWSTR;

const FILE: &str = "customize.txt";
/// 기본 and 서식 always exist; their buttons are the built-in ones until they are changed.
pub(crate) const BASIC: usize = 0;
pub(crate) const FORMAT: usize = 1;
/// As many bars as the window makes room for.
pub(crate) const MOST_BARS: usize = 6;

/// Things on a bar that are not menu commands.
pub(crate) const SEPARATOR: u16 = 0;
pub(crate) const STYLE_BOX: u16 = 60001;
pub(crate) const LANGUAGE_BOX: u16 = 60002;
pub(crate) const FONT_BOX: u16 = 60003;
pub(crate) const SIZE_BOX: u16 = 60004;
pub(crate) const SPACING_BOX: u16 = 60005;
pub(crate) const COLOUR_BUTTON: u16 = 60006;
pub(crate) const HIGHLIGHT_BUTTON: u16 = 60007;
pub(crate) const SPECIAL: [(u16, &str); 7] = [
    (STYLE_BOX, "스타일 목록"), (LANGUAGE_BOX, "글꼴 언어 목록"), (FONT_BOX, "글꼴 목록"), (SIZE_BOX, "글자 크기 목록"),
    (SPACING_BOX, "줄 간격 목록"), (COLOUR_BUTTON, "글자 색"), (HIGHLIGHT_BUTTON, "형광펜"),
];

/// One tool bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Bar {
    pub(crate) name: String,
    pub(crate) shown: bool,
    /// Command numbers, special items or [`SEPARATOR`]; none while the bar is the built-in one.
    pub(crate) items: Option<Vec<u16>>,
}

/// What one menu hides and what it has besides its own rows. Menu 0 is 파일, then 편집 to 도구.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MenuChange {
    pub(crate) menu: usize,
    pub(crate) hidden: Vec<u16>,
    pub(crate) added: Vec<u16>,
}

/// A key with the modifiers held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Chord {
    pub(crate) ctrl: bool,
    pub(crate) alt: bool,
    pub(crate) shift: bool,
    pub(crate) key: u16,
}

/// A shortcut: a key with its modifiers, or one and then a second key pressed alone (Ctrl+K, T).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Keys {
    pub(crate) first: Chord,
    pub(crate) second: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Setup {
    pub(crate) bars: Vec<Bar>,
    pub(crate) menus: Vec<MenuChange>,
    /// Keys and the commands they run; 0 for keys that do nothing.
    pub(crate) keys: Vec<(Keys, u16)>,
}

impl Default for Setup {
    fn default() -> Self {
        let bar = |name: &str| Bar { name: name.to_owned(), shown: true, items: None };
        Self { bars: vec![bar("기본"), bar("서식")], menus: Vec::new(), keys: Vec::new() }
    }
}

/// The keys a shortcut can use besides letters and digits.
const KEYS: [(u16, &str); 37] = [
    (0x70, "F1"), (0x71, "F2"), (0x72, "F3"), (0x73, "F4"), (0x74, "F5"), (0x75, "F6"), (0x76, "F7"), (0x77, "F8"), (0x78, "F9"),
    (0x79, "F10"), (0x7A, "F11"), (0x7B, "F12"), (0x2D, "Insert"), (0x2E, "Delete"), (0x24, "Home"), (0x23, "End"),
    (0x21, "PageUp"), (0x22, "PageDown"), (0x26, "↑"), (0x28, "↓"), (0x25, "←"), (0x27, "→"), (0x0D, "Enter"), (0x09, "Tab"),
    (0x20, "Space"), (0x08, "Backspace"), (0xBD, "-"), (0xBB, "="), (0xDB, "["), (0xDD, "]"), (0xDC, "\\"), (0xBA, ";"),
    (0xDE, "'"), (0xBC, ","), (0xBE, "."), (0xBF, "/"), (0xC0, "`"),
];

/// Every key a shortcut can use, in the order the dialog lists them.
pub(crate) fn key_names() -> Vec<(u16, String)> {
    (b'A'..=b'Z').chain(b'0'..=b'9').map(|key| (u16::from(key), char::from(key).to_string()))
        .chain(KEYS.iter().map(|(key, name)| (*key, (*name).to_owned()))).collect()
}

impl Chord {
    pub(crate) fn name(self) -> String {
        let key = key_name(self.key);
        format!("{}{}{}{key}", if self.ctrl { "Ctrl+" } else { "" }, if self.alt { "Alt+" } else { "" }, if self.shift { "Shift+" } else { "" })
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        let mut chord = Self { ctrl: false, alt: false, shift: false, key: 0 };
        let mut rest = text.trim();
        loop {
            if let Some(next) = rest.strip_prefix("Ctrl+") {
                (chord.ctrl, rest) = (true, next);
            } else if let Some(next) = rest.strip_prefix("Alt+") {
                (chord.alt, rest) = (true, next);
            } else if let Some(next) = rest.strip_prefix("Shift+") {
                (chord.shift, rest) = (true, next);
            } else {
                break;
            }
        }
        chord.key = key_names().into_iter().find(|(_, name)| name == rest).map(|(key, _)| key)?;
        Some(chord)
    }

    /// Whether the key may be taken: alone, only a function key does not type or move.
    pub(crate) fn allowed(self) -> bool {
        self.ctrl || self.alt || (0x70..=0x7B).contains(&self.key)
    }

    /// Whether no modifier is held, as the second key of a shortcut is pressed.
    pub(crate) fn plain(self) -> bool {
        !self.ctrl && !self.alt && !self.shift
    }

    /// Whether built-in shortcuts of two keys start with it: Ctrl+N, K, G, M, Q and W.
    pub(crate) fn leads_built_in(self) -> bool {
        self.ctrl && !self.alt && !self.shift && u8::try_from(self.key).is_ok_and(|key| b"NKGMQW".contains(&key))
    }
}

fn key_name(key: u16) -> String {
    key_names().into_iter().find(|(listed, _)| *listed == key).map_or_else(|| format!("{key:02X}"), |(_, name)| name)
}

impl Keys {
    pub(crate) fn one(first: Chord) -> Self {
        Self { first, second: None }
    }

    pub(crate) fn name(self) -> String {
        self.second.map_or_else(|| self.first.name(), |second| format!("{}, {}", self.first.name(), key_name(second)))
    }

    /// Reads `Ctrl+K`, `Ctrl+K, T` and the `Ctrl+K,T` of the menus. A comma is also a key of its own.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        if let Some(first) = Chord::parse(text) {
            return Some(Self::one(first));
        }
        text.match_indices(',').find_map(|(at, _)| {
            let (first, second) = (Chord::parse(&text[..at])?, Chord::parse(&text[at + 1..])?);
            second.plain().then_some(Self { first, second: Some(second.key) })
        })
    }

    pub(crate) fn allowed(self) -> bool {
        self.first.allowed()
    }

    /// Whether one of the two is the first key of the other, so both cannot be reached.
    fn blocks(self, other: Self) -> bool {
        self.first == other.first && self.second.is_some() != other.second.is_some()
    }
}

impl Setup {
    /// The changed shortcuts that could no longer be pressed beside `keys`.
    pub(crate) fn blocked_by(&self, keys: Keys) -> Vec<(Keys, u16)> {
        self.keys.iter().filter(|(kept, command)| *command != 0 && keys.blocks(*kept)).copied().collect()
    }

    /// Gives `keys` to `command` (0 turns them off). The command's other keys, what the keys ran and
    /// what they block go.
    pub(crate) fn give(&mut self, keys: Keys, command: u16) {
        let blocked = if command == 0 { Vec::new() } else { self.blocked_by(keys) };
        self.keys.retain(|kept| kept.0 != keys && (command == 0 || kept.1 != command) && !blocked.contains(kept));
        self.keys.push((keys, command));
    }

    /// Whether a built-in shortcut still runs what it ran.
    fn leaves(&self, own: Keys) -> bool {
        !self.keys.iter().any(|(keys, _)| *keys == own || match (keys.second, own.second) {
            // Its first key was given to something else.
            (None, Some(_)) => keys.first == own.first,
            // Its key now waits for a second one.
            (Some(_), None) => keys.first == own.first && !own.first.leads_built_in(),
            _ => false,
        })
    }
}

fn join(ids: &[u16]) -> String {
    ids.iter().map(u16::to_string).collect::<Vec<_>>().join(",")
}

fn split(text: &str) -> Vec<u16> {
    text.split(',').filter_map(|id| id.trim().parse().ok()).collect()
}

pub(crate) fn format(setup: &Setup) -> String {
    let mut text = String::new();
    for bar in &setup.bars {
        let items = bar.items.as_ref().map_or_else(|| "-".to_owned(), |items| join(items));
        text.push_str(&format!("bar\t{}\t{}\t{items}\n", bar.name.replace(['\t', '\n', '\r'], " "), u8::from(bar.shown)));
    }
    for menu in &setup.menus {
        text.push_str(&format!("menu\t{}\t{}\t{}\n", menu.menu, join(&menu.hidden), join(&menu.added)));
    }
    for (keys, command) in &setup.keys {
        text.push_str(&format!("key\t{}\t{command}\n", keys.name()));
    }
    text
}

pub(crate) fn parse(text: &str) -> Setup {
    let mut setup = Setup::default();
    let mut bars = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        match parts.as_slice() {
            ["bar", name, shown, items] => bars.push(Bar {
                name: (*name).to_owned(), shown: shown.trim() == "1", items: (items.trim() != "-").then(|| split(items)),
            }),
            ["menu", menu, hidden, added] => {
                if let Ok(menu) = menu.trim().parse() {
                    setup.menus.push(MenuChange { menu, hidden: split(hidden), added: split(added) });
                }
            }
            ["key", keys, command] => {
                if let (Some(keys), Ok(command)) = (Keys::parse(keys), command.trim().parse()) {
                    setup.keys.push((keys, command));
                }
            }
            _ => {}
        }
    }
    // A file without the two standing bars keeps the built-in ones.
    if bars.len() >= 2 {
        bars.truncate(MOST_BARS);
        setup.bars = bars;
    }
    setup
}

thread_local! {
    static SETUP: RefCell<Option<Setup>> = const { RefCell::new(None) };
}

fn with_setup<T>(read: impl FnOnce(&mut Setup) -> T) -> T {
    SETUP.with_borrow_mut(|setup| read(setup.get_or_insert_with(|| {
        // Tests never read the user's file.
        let text = if cfg!(test) { None } else {
            crate::phrases::named_file(FILE).and_then(|path| std::fs::read_to_string(path).ok())
        };
        text.map_or_else(Setup::default, |text| parse(&text))
    })))
}

pub(crate) fn setup() -> Setup {
    with_setup(|setup| setup.clone())
}

/// Uses and keeps `setup`; false when it could not be written and holds for this run only.
pub(crate) fn save(setup: Setup) -> bool {
    let text = format(&setup);
    SETUP.set(Some(setup));
    cfg!(test) || crate::phrases::named_file(FILE).is_some_and(|path| std::fs::write(path, text).is_ok())
}

/// Whether the built-in 기본 (0) or 서식 (1) bar is on the window.
pub(crate) fn built_in_shown(bar: usize) -> bool {
    with_setup(|setup| setup.bars.get(bar).is_none_or(|bar| bar.shown && bar.items.is_none()))
}

pub(crate) fn bar_shown(bar: usize) -> bool {
    with_setup(|setup| setup.bars.get(bar).is_some_and(|bar| bar.shown))
}

/// The bars drawn as rows of buttons of their own.
pub(crate) fn rows() -> Vec<Vec<u16>> {
    with_setup(|setup| setup.bars.iter().filter(|bar| bar.shown).filter_map(|bar| bar.items.clone()).collect())
}

pub(crate) fn toggle_bar(bar: usize) {
    let mut setup = setup();
    if let Some(bar) = setup.bars.get_mut(bar) {
        bar.shown = !bar.shown;
        save(setup);
    }
}

/// What keys run: none when they were not changed, `Some(0)` when they were turned off.
pub(crate) fn command_of_key(keys: Keys) -> Option<u16> {
    with_setup(|setup| setup.keys.iter().find(|(kept, _)| *kept == keys).map(|(_, command)| *command))
}

/// Whether a changed shortcut of two keys starts with `chord`.
pub(crate) fn starts_two_keys(chord: Chord) -> bool {
    with_setup(|setup| setup.keys.iter().any(|(keys, _)| keys.first == chord && keys.second.is_some()))
}

/// The key text the menus show for `command`, whose own key is `own`.
pub(crate) fn shortcut_text(command: u16, own: Option<String>) -> Option<String> {
    with_setup(|setup| {
        if let Some((keys, _)) = setup.keys.iter().find(|(_, taken)| *taken == command) {
            return Some(keys.name());
        }
        // Its own key may have been turned off or given to another command.
        own.filter(|own| Keys::parse(own).is_none_or(|own| setup.leaves(own)))
    })
}

/// Makes a menu just built from menu `index` as it was set up: hidden rows go, added ones follow at
/// the end. The menus in `borrowed` belong to others and stay as they are.
pub(crate) fn apply_menu(menu: HMENU, index: usize, borrowed: &[HMENU]) {
    let Some(change) = with_setup(|setup| setup.menus.iter().find(|change| change.menu == index).cloned()) else { return };
    if !change.hidden.is_empty() {
        hide(menu, &change.hidden, borrowed);
        tidy_separators(menu);
    }
    if !change.added.is_empty() {
        let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
        for id in change.added {
            let Some(label) = command_label(id) else { continue };
            let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
            let _ = unsafe { AppendMenuW(menu, MF_STRING, usize::from(id), PCWSTR(wide.as_ptr())) };
        }
    }
}

fn hide(menu: HMENU, hidden: &[u16], borrowed: &[HMENU]) {
    let count = unsafe { GetMenuItemCount(Some(menu)) }.max(0);
    for position in (0..count).rev() {
        let submenu = unsafe { GetSubMenu(menu, position) };
        if !submenu.is_invalid() {
            if !borrowed.contains(&submenu) {
                hide(submenu, hidden, borrowed);
                if unsafe { GetMenuItemCount(Some(submenu)) } == 0 {
                    let _ = unsafe { DeleteMenu(menu, position as u32, MF_BYPOSITION) };
                }
            }
            continue;
        }
        let id = unsafe { GetMenuItemID(menu, position) };
        if u16::try_from(id).is_ok_and(|id| id != 0 && hidden.contains(&id)) {
            let _ = unsafe { DeleteMenu(menu, position as u32, MF_BYPOSITION) };
        }
    }
}

/// Takes away lines at the ends and doubled lines that hiding rows left.
fn tidy_separators(menu: HMENU) {
    use windows::Win32::UI::WindowsAndMessaging::GetMenuState;
    let count = unsafe { GetMenuItemCount(Some(menu)) }.max(0);
    let mut after_line = true;
    for position in (0..count).rev() {
        let state = unsafe { GetMenuState(menu, position as u32, MF_BYPOSITION) };
        let line = state != u32::MAX && state & MF_SEPARATOR.0 != 0
            && unsafe { GetSubMenu(menu, position) }.is_invalid();
        if line && (after_line || position == 0) {
            let _ = unsafe { DeleteMenu(menu, position as u32, MF_BYPOSITION) };
        } else {
            after_line = line;
        }
    }
}

/// A command's menu text with its key.
pub(crate) fn command_label(id: u16) -> Option<String> {
    let command = crate::document_menu::MenuCommand::from_window_message(
        windows::Win32::Foundation::WPARAM(usize::from(id)), windows::Win32::Foundation::LPARAM(0),
    )?;
    let title = crate::document_menu::command_title(command)?;
    Some(match crate::document_menu::command_shortcut(command) {
        Some(keys) => format!("{title}\t{keys}"),
        None => title,
    })
}

/// The buttons 사용자 설정 offers first for 기본 and 서식, after Hangul's bars.
pub(crate) fn starting_items(bar: usize) -> Vec<u16> {
    use crate::document_menu::MenuCommand as M;
    let ids = |commands: &[Option<M>]| commands.iter().map(|command| command.map_or(SEPARATOR, |command| command as u16)).collect::<Vec<u16>>();
    match bar {
        BASIC => ids(&[
            Some(M::New), Some(M::Open), Some(M::Save), Some(M::PrintPreview), Some(M::Print), None, Some(M::Undo), Some(M::Redo), None,
            Some(M::Cut), Some(M::Copy), Some(M::Paste), Some(M::CaptureBodyFormat), None, Some(M::CharacterShapeDialog), Some(M::ParagraphShapeDialog),
            Some(M::ParagraphStyle), None, Some(M::InsertTable), Some(M::InsertPng), Some(M::InsertEquation), Some(M::InsertSymbol), None,
            Some(M::Find), Some(M::Replace), Some(M::InsertPageBreak),
        ]),
        FORMAT => {
            let mut items = vec![STYLE_BOX, LANGUAGE_BOX, FONT_BOX, SIZE_BOX, SEPARATOR];
            items.extend(ids(&[Some(M::Bold), Some(M::Italic), Some(M::Underline), Some(M::BodySuperscript), Some(M::BodySubscript)]));
            items.extend([COLOUR_BUTTON, HIGHLIGHT_BUTTON, SEPARATOR]);
            items.extend(ids(&[
                Some(M::ParagraphJustify), Some(M::ParagraphLeft), Some(M::ParagraphCenter), Some(M::ParagraphRight), Some(M::ParagraphDistribute), None,
                Some(M::NumberBulletDialog), Some(M::ParagraphBullet), None,
            ]));
            items.push(SPACING_BOX);
            items
        }
        _ => Vec::new(),
    }
}

/// How the dialog lists one item of a bar.
pub(crate) fn item_name(id: u16) -> String {
    if id == SEPARATOR {
        return "──────────".to_owned();
    }
    if let Some((_, name)) = SPECIAL.iter().find(|(special, _)| *special == id) {
        return (*name).to_owned();
    }
    command_label(id).map_or_else(|| format!("({id})"), |label| {
        label.split('\t').next().unwrap_or_default().split("(&").next().unwrap_or_default().replace('&', "")
    })
}

#[cfg(test)]
mod tests {
    use super::{Chord, Keys, Setup, format, parse};

    fn keys(text: &str) -> Keys {
        Keys::parse(text).unwrap()
    }

    #[test]
    fn two_key_shortcuts_are_written_and_read_back() {
        for text in ["Ctrl+K", "Ctrl+K, T", "Ctrl+,", "Ctrl+,, T", "Ctrl+K, ,", "Alt+Shift+F3, 1"] {
            assert_eq!(keys(text).name(), text);
        }
        // The menus' own writing, and what is no shortcut.
        assert_eq!(keys("Ctrl+N,T").name(), "Ctrl+N, T");
        assert_eq!(keys("Ctrl+K").second, None);
        assert_eq!((Keys::parse("Ctrl+K, Ctrl+T"), Keys::parse("Ctrl+K,"), Keys::parse("T, 없음")), (None, None, None));
        // A file from before shortcuts had a second key reads as it did.
        let setup = parse("bar\t기본\t1\t-\nbar\t서식\t1\t-\nkey\tCtrl+Alt+P\t1005\nkey\tCtrl+B\t0\n");
        assert_eq!(setup.keys, [(keys("Ctrl+Alt+P"), 1005), (keys("Ctrl+B"), 0)]);
        let mut setup = Setup::default();
        setup.give(keys("Ctrl+K, T"), 1005);
        assert_eq!(parse(&format(&setup)), setup);
    }

    #[test]
    fn a_key_and_the_two_keys_it_starts_do_not_stay_together() {
        let mut setup = Setup::default();
        setup.give(keys("Ctrl+K, T"), 11);
        setup.give(keys("Ctrl+K, S"), 12);
        assert_eq!(setup.keys.len(), 2);
        assert_eq!(setup.blocked_by(keys("Ctrl+K")).len(), 2);
        setup.give(keys("Ctrl+K"), 13);
        assert_eq!(setup.keys, [(keys("Ctrl+K"), 13)]);
        setup.give(keys("Ctrl+K, T"), 11);
        assert_eq!(setup.keys, [(keys("Ctrl+K, T"), 11)]);
        // A command has one shortcut.
        setup.give(keys("Ctrl+Alt+P"), 11);
        assert_eq!(setup.keys, [(keys("Ctrl+Alt+P"), 11)]);
    }

    #[test]
    fn built_in_shortcuts_stay_where_they_can_still_be_pressed() {
        let mut setup = Setup::default();
        setup.give(keys("Ctrl+K, T"), 11);
        assert!(setup.leaves(keys("Ctrl+K,N")) && setup.leaves(keys("Ctrl+K")) && !setup.leaves(keys("Ctrl+K,T")));
        setup.give(keys("Ctrl+B, T"), 12);
        assert!(!setup.leaves(keys("Ctrl+B")));
        setup.give(keys("Ctrl+N"), 13);
        assert!(!setup.leaves(keys("Ctrl+N,P")));
        assert!(Chord::parse("Ctrl+W").unwrap().leads_built_in() && !Chord::parse("Ctrl+Shift+W").unwrap().leads_built_in());
    }
}
