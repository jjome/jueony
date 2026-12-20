//! 개인 정보 보호: 찾아서 보호, 선택 글자 보호, 보호 해제 and 보호 암호 변경.
//!
//! The original of each detail is encrypted with a key from the protection password and kept in the
//! document as a field that shows the mask (`sealed_text.rs`, `document_security` in the engine
//! wrapper). Nothing is remembered outside the document: the password is asked for again by every
//! command, and a protected detail can be released after the document was saved and opened again.
use super::*;
use crate::preview::FoundDetail;
use crate::privacy_password::{Mode, ask};
use crate::sealed_text::{Opener, SealKey};
use jueony_editor_native::document_security::PrivateField;
use zeroize::Zeroizing;

/// The mask 선택 글자 보호 puts on the characters, as 찾아서 보호 does until another is chosen.
const MASK: char = '*';

fn ask_passwords(window: HWND, mode: Mode) -> Option<Vec<Zeroizing<String>>> {
    Some(ask(window, mode)?.into_iter().map(Zeroizing::new).collect())
}

impl WindowState {
    /// The key that protects details of the document in view: the one its earlier details use, after
    /// the same password was typed, or a new one.
    fn privacy_key(&self, window: HWND) -> std::result::Result<SealKey, &'static str> {
        let fields = self.preview.borrow().private_fields();
        let Some(earlier) = fields.into_iter().find_map(|field| field.sealed) else {
            let values = ask_passwords(window, Mode::Set).ok_or("암호를 설정해야 개인 정보를 보호할 수 있습니다.")?;
            return SealKey::new(&values[0]).ok_or("암호를 처리할 수 없어 보호하지 않았습니다.");
        };
        let values = ask_passwords(window, Mode::Confirm).ok_or("암호를 입력해야 개인 정보를 보호할 수 있습니다.")?;
        let mut opener = Opener::new(&values[0]);
        opener.open(&earlier).ok_or("이 문서의 개인 정보 보호 암호가 아닙니다.")?;
        opener.into_key().ok_or("암호를 처리할 수 없어 보호하지 않았습니다.")
    }

    /// Protects `details` as one edit. When one of them cannot be protected where it is, the others
    /// still are, each as its own edit. Returns how many were protected and how many were not.
    fn protect_found(&self, details: &[FoundDetail], mask: char, key: &SealKey) -> (usize, usize) {
        let all = self.preview.borrow_mut().protect_details(details, mask, key);
        let counts = match all {
            Ok(count) => (count, 0),
            Err(_) if details.len() > 1 => {
                // Later details first, so the earlier ones stay where they were found.
                let mut done = 0;
                for detail in details.iter().rev() {
                    let one = self.preview.borrow_mut().protect_details(std::slice::from_ref(detail), mask, key);
                    done += usize::from(one.is_ok());
                }
                (done, details.len() - done)
            }
            Err(_) => (0, details.len()),
        };
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        counts
    }

    /// 개인 정보 찾아서 보호.
    pub(super) fn open_privacy_protect(&self, hwnd: HWND) {
        use crate::privacy_dialog::{Action, Request};
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if self.preview.borrow().content_read_only() {
            return self.set_notice(hwnd, "읽기 전용 문서의 개인 정보는 보호할 수 없습니다.");
        }
        // The password is typed once while the dialog stays open.
        let key: RefCell<Option<SealKey>> = RefCell::new(None);
        let shown: RefCell<Option<FoundDetail>> = RefCell::new(None);
        let act = |request: &Request| -> String {
            let found = self.preview.borrow().privacy_details(&request.kinds, request.other.as_deref());
            if found.is_empty() {
                return "찾는 개인 정보가 문서에 없습니다.".to_owned();
            }
            let current = shown.borrow().clone().filter(|detail| found.contains(detail));
            let targets = match (request.action, current) {
                (Action::ReplaceAll, _) => found,
                (Action::Replace, Some(detail)) => vec![detail],
                (_, current) => {
                    // 찾기, and 보호하기 before anything was found: go to the next one.
                    let next = match &current {
                        Some(detail) => {
                            let after = found.iter().position(|other| other == detail).map_or(0, |index| index + 1);
                            found.get(after).or_else(|| found.first()).cloned()
                        }
                        None => self.preview.borrow().next_detail(&found),
                    };
                    if let Some(next) = next {
                        self.preview.borrow_mut().show_detail(&next);
                        *shown.borrow_mut() = Some(next);
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    invalidate(hwnd);
                    return format!("{}개 가운데 하나를 찾았습니다.", found.len());
                }
            };
            if key.borrow().is_none() {
                match self.privacy_key(request.window) {
                    Ok(new) => *key.borrow_mut() = Some(new),
                    Err(message) => return message.to_owned(),
                }
            }
            let (done, refused) = match key.borrow().as_ref() {
                Some(key) => self.protect_found(&targets, request.mask, key),
                None => return "암호를 처리할 수 없어 보호하지 않았습니다.".to_owned(),
            };
            *shown.borrow_mut() = None;
            self.refresh_file_view(hwnd);
            invalidate(hwnd);
            if done > 0 {
                // Hangul reports the result in a message box over the dialog.
                let text: Vec<u16> = format!("개인 정보 보호하기를 {done}번 했습니다.").encode_utf16().chain([0]).collect();
                unsafe { MessageBoxW(Some(request.window), PCWSTR(text.as_ptr()), w!("개인 정보 보호하기"), MB_ICONWARNING) };
            }
            let versions = !self.preview.borrow().kept_versions().is_empty();
            match (done, refused) {
                (0, _) => "보호할 수 없는 위치가 있어 보호하지 않았습니다.".to_owned(),
                (_, 0) if versions => format!("{done}개를 보호했습니다. 문서 이력의 이전 버전에는 그대로 있습니다."),
                (_, 0) => format!("{done}개를 보호했습니다."),
                _ => format!("{done}개를 보호했고 {refused}개는 보호할 수 없는 위치에 있습니다."),
            }
        };
        self.file_prompt.set(true);
        crate::privacy_dialog::run_privacy(hwnd, true, &act);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
    }

    /// 선택 글자 보호: the selected characters, whatever they are.
    pub(super) fn protect_selected_text(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if self.preview.borrow().content_read_only() {
            return self.set_notice(hwnd, "읽기 전용 문서의 글자는 보호할 수 없습니다.");
        }
        let details = self.preview.borrow().selected_details();
        if details.is_empty() {
            return self.set_notice(hwnd, "보호할 글자를 먼저 선택하세요.");
        }
        self.file_prompt.set(true);
        let key = self.privacy_key(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let key = match key {
            Ok(key) => key,
            Err(message) => return self.set_notice(hwnd, message),
        };
        // One selection is one edit: all of it is protected or nothing is.
        let result = self.preview.borrow_mut().protect_details(&details, MASK, &key);
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
        self.set_notice(hwnd, match result {
            // 문서 이력 holds the document as it was.
            Ok(_) if !self.preview.borrow().kept_versions().is_empty() =>
                "선택한 글자를 보호했습니다. 문서 이력에 남긴 이전 버전에는 원래 글자가 그대로 있습니다.",
            Ok(_) => "선택한 글자를 보호했습니다. 개인 정보 보호 해제로 되돌릴 수 있습니다.",
            Err(_) => "선택한 글자에 보호할 수 없는 내용이 있어 보호하지 않았습니다.",
        });
    }

    /// The protected details when there are any Jueony can open; the reason when there are none.
    fn released_fields(&self, hwnd: HWND) -> Option<Vec<PrivateField>> {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return None;
        }
        let fields = self.preview.borrow().private_fields();
        let problem = if fields.is_empty() {
            "보호한 개인 정보가 없습니다."
        } else if fields.iter().all(|field| field.sealed.is_none()) {
            "한글에서 보호한 개인 정보입니다. 한글에서 보호를 해제하세요."
        } else if self.preview.borrow().content_read_only() {
            "읽기 전용 문서입니다. 편집할 수 있게 연 뒤에 다시 시도하세요."
        } else {
            return Some(fields);
        };
        self.set_notice(hwnd, problem);
        None
    }

    /// 개인 정보 보호 해제: with the password, every detail it protects comes back.
    pub(super) fn release_privacy(&self, hwnd: HWND) {
        let Some(fields) = self.released_fields(hwnd) else { return };
        self.file_prompt.set(true);
        let typed = ask_passwords(hwnd, Mode::Release);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(typed) = typed else { return };
        let mut opener = Opener::new(&typed[0]);
        let originals: Vec<Option<String>> = fields.iter()
            .map(|field| opener.open(field.sealed.as_deref()?).map(|text| text.to_string())).collect();
        let released = originals.iter().flatten().count();
        if released == 0 {
            return self.set_notice(hwnd, "암호가 맞지 않습니다.");
        }
        let result = self.preview.borrow_mut().release_details(&originals);
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
        let kept = fields.len() - released;
        self.set_notice(hwnd, match result {
            Ok(()) if kept == 0 => format!("개인 정보 {released}개의 보호를 해제했습니다."),
            Ok(()) => format!("개인 정보 {released}개의 보호를 해제했습니다. 다른 암호로 보호한 {kept}개는 그대로입니다."),
            Err(_) => "개인 정보 보호를 해제하지 못했습니다. 문서는 그대로입니다.".to_owned(),
        });
    }

    /// 개인 정보 보호 암호 변경.
    pub(super) fn change_privacy_password(&self, hwnd: HWND) {
        let Some(fields) = self.released_fields(hwnd) else { return };
        self.file_prompt.set(true);
        let typed = ask_passwords(hwnd, Mode::Change);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(typed) = typed else { return };
        let mut opener = Opener::new(&typed[0]);
        let originals: Vec<Option<Zeroizing<String>>> = fields.iter()
            .map(|field| opener.open(field.sealed.as_deref()?)).collect();
        if originals.iter().all(Option::is_none) {
            return self.set_notice(hwnd, "현재 암호가 맞지 않습니다.");
        }
        let Some(key) = SealKey::new(&typed[1]) else {
            return self.set_notice(hwnd, "새 암호를 처리할 수 없습니다. 암호는 그대로입니다.");
        };
        let mut sealed = Vec::with_capacity(originals.len());
        for original in &originals {
            match original {
                None => sealed.push(None),
                Some(text) => match key.seal(text) {
                    Some(text) => sealed.push(Some(text)),
                    None => return self.set_notice(hwnd, "새 암호를 처리할 수 없습니다. 암호는 그대로입니다."),
                },
            }
        }
        let result = self.preview.borrow_mut().reseal_details(&sealed);
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
        self.set_notice(hwnd, if result.is_ok() {
            "개인 정보 보호 암호를 바꿨습니다."
        } else {
            "개인 정보 보호 암호를 바꾸지 못했습니다. 암호는 그대로입니다."
        });
    }
}
