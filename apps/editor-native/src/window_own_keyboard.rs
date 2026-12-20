//! Typing with Jueony's own 글자판 (글자판 바꾸기 › Jueony 글자판): keys pressed on the document are taken
//! before the Windows input method sees them. The syllable being typed is drawn at the caret as an
//! input method's is, and goes into the document, through the way typed characters go, once it is
//! finished. 한/영 and the left Shift+Space switch between the Hangul and the Latin layout.

use super::*;
use crate::own_keyboard::{self as keys, Composer, HANGUL_LAYOUTS, LATIN_LAYOUTS, Phonetic};
use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VSC_TO_VK, MapVirtualKeyW, VK_CAPITAL, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RWIN, VK_SPACE};
use windows::Win32::UI::WindowsAndMessaging::{WM_NCLBUTTONDOWN, WM_SYSKEYDOWN};

const VK_HANGUL_KEY: u16 = 0x15;
/// The key code an input method leaves on keys it wants.
const VK_PROCESSED: u16 = 0xE5;

#[derive(Default)]
pub(super) struct OwnKeyboard {
    composer: Cell<Composer>,
    /// Keys of a Japanese spelling, or a mark waiting for its letter.
    phonetic: Cell<Phonetic>,
}

/// How long the second key of a shortcut may take: as the built-in ones where the first key also
/// starts those, and longer where nothing else waits.
const SECOND_KEY_MS: u128 = 500;
const OWN_SECOND_KEY_MS: u128 = 3000;

/// The first key of a two-key shortcut made in 사용자 설정, waiting for the second.
#[derive(Clone, Copy)]
struct FirstKey {
    owner: isize,
    chord: crate::customize::Chord,
    pressed: Instant,
    /// Whether the key was kept from the built-in shortcuts.
    taken: bool,
}

thread_local! {
    static FIRST_KEY: Cell<Option<FirstKey>> = const { Cell::new(None) };
}

impl WindowState {
    /// Takes a key for the chosen layout. Keys that type nothing end the syllable and go on.
    pub(super) fn route_own_keyboard(&self, hwnd: HWND, message: &MSG) -> bool {
        if !keys::choice().on {
            return false;
        }
        if matches!(message.message, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_NCLBUTTONDOWN | WM_SYSKEYDOWN) {
            self.finish_own_keyboard(hwnd);
            return false;
        }
        if message.message != WM_KEYDOWN || message.hwnd != hwnd || unsafe { GetFocus() } != hwnd {
            return false;
        }
        let mut key = message.wParam.0 as u16;
        if key == VK_PROCESSED {
            key = unsafe { MapVirtualKeyW(((message.lParam.0 >> 16) & 0xFF) as u32, MAPVK_VSC_TO_VK) } as u16;
        }
        let shift = pressed(VK_SHIFT.0);
        if key == VK_SHIFT.0 || key == VK_CONTROL.0 || key == VK_MENU.0 || key == VK_CAPITAL.0 {
            return false;
        }
        let switch = key == VK_HANGUL_KEY || (key == VK_SPACE.0 && pressed(VK_LSHIFT.0) && !pressed(VK_CONTROL.0));
        if switch {
            self.finish_own_keyboard(hwnd);
            keys::set_hangul_mode(!keys::hangul_mode());
            self.set_notice(hwnd, format!("글자판: {}", keys::layout_name()));
            self.refresh_chrome();
            return true;
        }
        if pressed(VK_CONTROL.0) || pressed(VK_MENU.0) || pressed(VK_LWIN.0) || pressed(VK_RWIN.0) || !self.takes_typed_text() {
            self.finish_own_keyboard(hwnd);
            return false;
        }
        let mut composer = self.own_keyboard.composer.get();
        let mut phonetic = self.own_keyboard.phonetic.get();
        if key == VK_BACK.0 && phonetic.back() {
            self.own_keyboard.phonetic.set(phonetic);
            invalidate(hwnd);
            return true;
        }
        if key == VK_BACK.0 && composer.back() {
            self.own_keyboard.composer.set(composer);
            invalidate(hwnd);
            return true;
        }
        let choice = keys::choice();
        let done = if keys::hangul_mode() {
            let Some(stroke) = keys::hangul(HANGUL_LAYOUTS[choice.hangul].0, key, shift) else {
                self.finish_own_keyboard(hwnd);
                return false;
            };
            composer.press(stroke)
        } else {
            let caps = unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) } & 1 != 0;
            let layout = LATIN_LAYOUTS[choice.latin].0;
            let Some(typed) = keys::latin(layout, key, shift, caps) else {
                self.finish_own_keyboard(hwnd);
                return false;
            };
            match layout.sound() {
                Some(sound) => phonetic.press(sound, typed),
                None => typed.to_string(),
            }
        };
        // Finished text is typed before the rest of the syllable is shown after it.
        self.own_keyboard.composer.set(Composer::default());
        self.own_keyboard.phonetic.set(Phonetic::default());
        self.type_own_text(hwnd, &done);
        self.own_keyboard.composer.set(composer);
        self.own_keyboard.phonetic.set(phonetic);
        invalidate(hwnd);
        true
    }

    /// Whether the document takes letters as text now, and not as keys of a chosen object or block.
    fn takes_typed_text(&self) -> bool {
        !self.file_prompt.get() && !self.tsf_is_composing() && !self.cell_view_active() && self.rectangle_caret.get().is_none()
            && self.preview.try_borrow().is_ok_and(|preview| {
                preview.boxed_table().is_none() && !preview.has_box_selection() && !preview.block_selection_active()
                    && !preview.content_read_only() && preview.tsf_text_snapshot().is_ok()
            })
    }

    fn type_own_text(&self, hwnd: HWND, text: &str) {
        for unit in text.encode_utf16() {
            self.character(hwnd, WPARAM(usize::from(unit)));
        }
    }

    /// Puts the syllable being typed in the document, before anything else happens there.
    pub(super) fn finish_own_keyboard(&self, hwnd: HWND) {
        let text = self.own_keyboard.composer.take().finish() + &self.own_keyboard.phonetic.take().finish();
        if !text.is_empty() {
            self.type_own_text(hwnd, &text);
            invalidate(hwnd);
        }
    }

    /// The syllable being typed, for the page to draw at the caret.
    pub(super) fn own_preedit(&self, snapshot: &crate::text_store::TextSnapshot<'_>) -> Option<crate::text_store::LocatedPreedit> {
        let composer = self.own_keyboard.composer.get();
        let phonetic = self.own_keyboard.phonetic.get();
        if composer.is_empty() && phonetic.is_empty() {
            return None;
        }
        let text = composer.text() + &phonetic.text();
        let acp_start = i32::try_from(snapshot.text.get(..snapshot.caret)?.encode_utf16().count()).ok()?;
        Some(crate::text_store::LocatedPreedit {
            expected: snapshot.version, paragraph: snapshot.paragraph, anchor: snapshot.caret, acp_start,
            caret: acp_start + text.encode_utf16().count() as i32, text,
        })
    }

    /// A key, or two keys one after the other, given to a command or turned off in 사용자 설정. Comes
    /// before every other key handler.
    pub(super) fn route_customized_key(&self, hwnd: HWND, message: &MSG) -> bool {
        use crate::customize::{self, Chord, Keys};
        if matches!(message.message, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_NCLBUTTONDOWN) {
            FIRST_KEY.set(None);
        }
        if message.hwnd != hwnd || !matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN) || unsafe { GetFocus() } != hwnd || self.file_prompt.get() {
            return false;
        }
        let mut key = message.wParam.0 as u16;
        if key == VK_PROCESSED {
            key = unsafe { MapVirtualKeyW(((message.lParam.0 >> 16) & 0xFF) as u32, MAPVK_VSC_TO_VK) } as u16;
        }
        // Letting go of Ctrl and pressing it again does not end the wait.
        if [VK_CONTROL.0, VK_SHIFT.0, VK_MENU.0].contains(&key) {
            return false;
        }
        let chord = Chord { ctrl: pressed(VK_CONTROL.0), alt: pressed(VK_MENU.0), shift: pressed(VK_SHIFT.0), key };
        let repeated = message.lParam.0 & PREVIOUS_KEY_STATE != 0;
        if let Some(first) = FIRST_KEY.take().filter(|first| first.owner == hwnd.0 as isize) {
            if repeated && chord == first.chord {
                FIRST_KEY.set(Some(first));
                return first.taken;
            }
            let wait = if first.taken { OWN_SECOND_KEY_MS } else { SECOND_KEY_MS };
            if !repeated && chord.plain() && first.pressed.elapsed().as_millis() < wait
                && let Some(command) = customize::command_of_key(Keys { first: first.chord, second: Some(key) })
            {
                self.cancel_waiting_shortcuts(hwnd);
                if command != 0 {
                    self.menu_command(hwnd, WPARAM(usize::from(command)), LPARAM(0));
                }
                return true;
            }
        }
        if !chord.allowed() {
            return false;
        }
        if customize::starts_two_keys(chord) {
            // The built-in shortcuts that start with this key go on working beside the new ones.
            let shared = chord.leads_built_in() && customize::command_of_key(Keys::one(chord)).is_none();
            if !repeated {
                FIRST_KEY.set(Some(FirstKey { owner: hwnd.0 as isize, chord, pressed: Instant::now(), taken: !shared }));
                if !shared {
                    self.cancel_waiting_shortcuts(hwnd);
                    self.set_notice(hwnd, format!("{}, … 다음 키를 누르세요.", chord.name()));
                }
            }
            return !shared;
        }
        let Some(command) = customize::command_of_key(Keys::one(chord)) else { return false };
        if command != 0 && !repeated {
            self.menu_command(hwnd, WPARAM(usize::from(command)), LPARAM(0));
        }
        true
    }

    /// 글자판 자동 변경: the word just ended by a space or a mark, when it was typed the wrong way round.
    pub(super) fn correct_keyboard_mistype(&self, hwnd: HWND) {
        if !crate::keyboard_mistype::enabled() {
            return;
        }
        let Some((caret, before)) = self.preview.borrow().text_before_caret() else { return };
        let Some(end) = before.char_indices().next_back().map(|(end, _)| end) else { return };
        let start = before[..end].char_indices().rev().take_while(|(_, ch)| ch.is_alphabetic()).last().map_or(end, |(start, _)| start);
        let Some(word) = before.get(start..end).filter(|word| !word.is_empty()) else { return };
        // A word that goes on from a digit or a sign (an address, a code) is left alone.
        if before[..start].chars().next_back().is_some_and(|ch| !ch.is_whitespace() && !matches!(ch, '(' | '"' | '\'' | '“' | '‘' | '「')) {
            return;
        }
        let Some(right) = crate::keyboard_mistype::corrected(word) else { return };
        let range = jueony_editor_native::TextRange { paragraph: caret.paragraph, bytes: start..end };
        if self.preview.borrow_mut().replace_before_caret(range, &right).is_ok() {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.set_notice(hwnd, format!("글자판 자동 변경: {word} → {right} (되돌리기로 돌아갑니다)"));
        }
    }
}
