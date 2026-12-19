//! 매크로 (Hangul's Alt+Shift+H 정의, Alt+Shift+L 실행, Alt+Shift+X 정의 끝내기, Alt+1…0·- and
//! Alt+Shift+1…0·- to run a slot): Jueony's macros are keyboard macros. 정의 records the keys
//! pressed in the document, with Ctrl, Alt and Shift, until Alt+Shift+X; running a slot plays them
//! back to Jueony through Windows' input queue, so the input method composes Hangul as it did.
//! A macro can be shown and changed as a script (`macro_script.rs`).
//! The 22 slots are kept in Jueony's data folder as `macros.json`.

use serde::{Deserialize, Serialize};

/// Hangul's 22 slots: Alt+1…9, Alt+0, Alt+-, then the same with Shift.
pub(crate) const SLOT_COUNT: usize = 22;
/// Marks input this module sends, so a played-back key is neither recorded nor taken as a macro key.
pub(crate) const PLAYBACK_MARK: usize = 0x4A55_4D43;
const MAX_KEYS: usize = 10_000;
pub(crate) const MAX_REPEAT: u32 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MacroKey {
    pub(crate) vk: u16,
    pub(crate) scan: u16,
    pub(crate) extended: bool,
    pub(crate) ctrl: bool,
    pub(crate) alt: bool,
    pub(crate) shift: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MacroSlot {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) keys: Vec<MacroKey>,
    /// The macro's script once its code was changed (코드 편집); it then runs in place of `keys`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) script: Option<String>,
}

impl MacroSlot {
    pub(crate) fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.script.is_none()
    }
}

/// The shortcut Hangul gives slot `index`.
pub(crate) fn slot_shortcut(index: usize) -> String {
    let key = match index % 11 {
        9 => "0".to_owned(),
        10 => "-".to_owned(),
        digit => (digit + 1).to_string(),
    };
    if index < 11 { format!("Alt+{key}") } else { format!("Alt+Shift+{key}") }
}

/// The slot an Alt (+Shift) key runs: 1…9, 0 and - on the main keyboard.
pub(crate) fn slot_for_key(vk: u16, shift: bool) -> Option<usize> {
    let base = match vk {
        0x31..=0x39 => usize::from(vk - 0x31),
        0x30 => 9,
        0xBD => 10,
        _ => return None,
    };
    Some(if shift { base + 11 } else { base })
}

/// Keys that only modify others; recording keeps their state on each key instead.
pub(crate) fn is_modifier(vk: u16) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0xA0..=0xA5 | 0x5B | 0x5C)
}

#[derive(Serialize, Deserialize)]
struct Stored {
    slots: Vec<MacroSlot>,
}

pub(crate) fn parse(text: &str) -> Vec<MacroSlot> {
    let mut slots = serde_json::from_str::<Stored>(text).map(|stored| stored.slots).unwrap_or_default();
    slots.resize_with(SLOT_COUNT, MacroSlot::default);
    slots.truncate(SLOT_COUNT);
    for slot in &mut slots {
        slot.keys.truncate(MAX_KEYS);
    }
    slots
}

pub(crate) fn render(slots: &[MacroSlot]) -> String {
    serde_json::to_string_pretty(&Stored { slots: slots.to_vec() }).unwrap_or_default()
}

fn file() -> Option<std::path::PathBuf> {
    crate::phrases::named_file("macros.json")
}

pub(crate) fn load() -> Vec<MacroSlot> {
    parse(&file().and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default())
}

pub(crate) fn save(slots: &[MacroSlot]) -> std::io::Result<()> {
    let path = file().ok_or_else(|| std::io::Error::other("no data folder"))?;
    std::fs::write(path, render(slots))
}

/// A key being recorded, kept no longer than a slot holds.
pub(crate) fn record(keys: &mut Vec<MacroKey>, key: MacroKey) -> bool {
    if keys.len() >= MAX_KEYS {
        return false;
    }
    keys.push(key);
    true
}

/// One key event for Windows' input queue: (virtual key, scan code, extended, released).
pub(crate) type KeyEvent = (u16, u16, bool, bool);

/// The key events that play `keys` back `times` times. Modifiers still held from the shortcut
/// that started the playback (`held`) are released first; each key then presses and releases its
/// own Ctrl, Alt and Shift around it.
pub(crate) fn playback(keys: &[MacroKey], times: u32, held: [bool; 3]) -> Vec<KeyEvent> {
    const CTRL: u16 = 0x11;
    const ALT: u16 = 0x12;
    const SHIFT: u16 = 0x10;
    let mut events = Vec::new();
    for (vk, down) in [(CTRL, held[0]), (ALT, held[1]), (SHIFT, held[2])] {
        if down {
            events.push((vk, 0, false, true));
        }
    }
    for _ in 0..times.clamp(1, MAX_REPEAT) {
        for key in keys {
            let modifiers: Vec<u16> = [(CTRL, key.ctrl), (ALT, key.alt), (SHIFT, key.shift)]
                .into_iter().filter(|(_, on)| *on).map(|(vk, _)| vk).collect();
            events.extend(modifiers.iter().map(|vk| (*vk, 0, false, false)));
            events.push((key.vk, key.scan, key.extended, false));
            events.push((key.vk, key.scan, key.extended, true));
            events.extend(modifiers.iter().rev().map(|vk| (*vk, 0, false, true)));
        }
    }
    events
}

/// Sends key events to the window in front (Jueony, which just took the shortcut).
pub(crate) fn send(events: &[KeyEvent]) -> usize {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
    };
    let inputs: Vec<INPUT> = events.iter().map(|&(vk, scan, extended, released)| {
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if released {
            flags |= KEYEVENTF_KEYUP;
        }
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: PLAYBACK_MARK } },
        }
    }).collect();
    if inputs.is_empty() {
        return 0;
    }
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) as usize }
}

#[cfg(test)]
mod tests {
    use super::{MacroKey, MacroSlot, SLOT_COUNT, is_modifier, parse, playback, render, slot_for_key, slot_shortcut};

    #[test]
    fn slots_keys_and_playback_follow_hangul() {
        assert_eq!(slot_shortcut(0), "Alt+1");
        assert_eq!(slot_shortcut(9), "Alt+0");
        assert_eq!(slot_shortcut(10), "Alt+-");
        assert_eq!(slot_shortcut(11), "Alt+Shift+1");
        assert_eq!(slot_shortcut(21), "Alt+Shift+-");
        assert_eq!(slot_for_key(0x31, false), Some(0));
        assert_eq!(slot_for_key(0x30, true), Some(20));
        assert_eq!(slot_for_key(0xBD, false), Some(10));
        assert_eq!(slot_for_key(0x41, false), None);
        assert!(is_modifier(0x10) && is_modifier(0xA4) && !is_modifier(0x41));
        let mut slots = parse("");
        assert_eq!(slots.len(), SLOT_COUNT);
        let a = MacroKey { vk: 0x41, scan: 0x1E, ..MacroKey::default() };
        let save = MacroKey { vk: 0x53, scan: 0x1F, alt: true, ..MacroKey::default() };
        slots[0] = MacroSlot { name: "인사".to_owned(), description: "a와 저장".to_owned(), keys: vec![a, save], script: None };
        assert_eq!(parse(&render(&slots)), slots);
        // Held Alt and Shift go up first; Alt+S presses and releases its Alt around it.
        let events = playback(&slots[0].keys, 2, [false, true, true]);
        assert_eq!(&events[..2], &[(0x12, 0, false, true), (0x10, 0, false, true)]);
        assert_eq!(&events[2..8], &[
            (0x41, 0x1E, false, false), (0x41, 0x1E, false, true),
            (0x12, 0, false, false), (0x53, 0x1F, false, false), (0x53, 0x1F, false, true), (0x12, 0, false, true),
        ]);
        assert_eq!(events.len(), 2 + 6 * 2, "played twice");
    }
}
