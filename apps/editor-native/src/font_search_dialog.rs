//! 환경 설정 › 글꼴 › 글꼴 검색: finds installed fonts by part of their name and says which ones
//! draw Hangul.

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowTextLengthW, GetWindowTextW, IDCANCEL, IDOK,
    SetWindowTextW, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const FIND: u16 = IDOK.0 as u16;
const CLOSE: u16 = IDCANCEL.0 as u16;
const NAME: u16 = 2950;
const RESULT: u16 = 2951;
/// How many names the result lists before saying how many more there are.
const SHOWN: usize = 14;

static LAYOUT: Layout = Layout { width: 420, height: 330, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 5] = [
    c(FIND, Kind::DefaultButton, [322, 14, 86, 26], "찾기(&F)"),
    c(CLOSE, Kind::Button, [322, 46, 86, 26], "닫기"),
    c(0, Kind::Label, [16, 16, 200, 20], "찾을 글꼴 이름"),
    field(NAME, [20, 40, 288, 22], ""),
    c(RESULT, Kind::Status, [16, 82, 392, 236], "글꼴 이름의 일부를 넣고 찾기를 누르세요."),
];

/// The installed fonts whose name holds `query` (case ignored), with whether each draws Hangul.
pub(crate) fn font_matches(families: &[(String, bool)], query: &str) -> Vec<(String, bool)> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    families.iter().filter(|(name, _)| name.to_lowercase().contains(&query)).cloned().collect()
}

/// What the result area says for `matches`.
pub(crate) fn describe(matches: &[(String, bool)], query: &str) -> String {
    if matches.is_empty() {
        return format!("'{}'(이)가 들어간 설치 글꼴이 없습니다.", query.trim());
    }
    let mut lines = vec![format!("설치 글꼴 {}개를 찾았습니다.", matches.len())];
    lines.extend(matches.iter().take(SHOWN).map(|(name, hangul)| if *hangul { format!("{name}  (한글)") } else { name.clone() }));
    if matches.len() > SHOWN {
        lines.push(format!("… 그 밖에 {}개", matches.len() - SHOWN));
    }
    lines.join("\r\n")
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

/// Shows 글꼴 검색 until 닫기.
pub(crate) fn show(owner: HWND) {
    let template = hd::template("글꼴 검색", &LAYOUT);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc), LPARAM(0),
        )
    };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        return 1;
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CLOSE as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CLOSE, 0) => {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
        }
        (FIND, 0) => {
            let query = text(window, NAME);
            let message = if query.trim().is_empty() {
                "글꼴 이름의 일부를 넣고 찾기를 누르세요.".to_owned()
            } else {
                describe(&font_matches(&crate::font_check::installed_family_scripts(), &query), &query)
            };
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(RESULT)) } {
                let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn matches_ignore_case_and_the_result_counts_the_rest() {
        let families: Vec<(String, bool)> = ["Arial", "Arial Black", "맑은 고딕", "Batang"].iter()
            .map(|name| (name.to_string(), name.contains('고'))).collect();
        let found = super::font_matches(&families, " ARIAL ");
        assert_eq!(found.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["Arial", "Arial Black"]);
        assert!(super::font_matches(&families, "  ").is_empty());
        assert_eq!(super::font_matches(&families, "고딕"), vec![("맑은 고딕".to_owned(), true)]);
        assert!(super::describe(&super::font_matches(&families, "고딕"), "고딕").contains("맑은 고딕  (한글)"));
        assert!(super::describe(&[], "없음").contains("'없음'"));
        let many: Vec<(String, bool)> = (0..20).map(|index| (format!("Font {index}"), false)).collect();
        assert!(super::describe(&many, "Font").ends_with("… 그 밖에 6개"));
    }
}
