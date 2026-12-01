//! Carries model keys remembered by the previous Jueony launcher into this
//! Windows profile's key store. The user sees which connections exist and what
//! will happen to each before anything is written; key text is never shown.

use super::{HWND, ProfileArea, ProfileDirectory, WindowState};
use crate::model_job::provider_label;
use crate::credential_session::{import_legacy_keys as import, review_legacy_keys as review};
use jueony_editor_native::model_runtime::{
    ProviderId,
    legacy_connections::{
        LegacyKeyImportReceipt, LegacyKeyPreview, LegacyKeyState,
    },
};
use windows::{
    Win32::UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_OK, MB_OKCANCEL, MessageBoxW},
    core::PCWSTR,
};

pub(super) const PREVIEW_TITLE: &str = "이전 모델 키 가져오기";
const BUSY_NOTICE: &str = "진행 중인 AI 요청 또는 편집 검토가 끝난 뒤 이전 모델 키를 가져오세요.";
const CANCELLED_NOTICE: &str = "이전 모델 키 가져오기를 취소했습니다.";
const NOTHING_NOTICE: &str = "가져올 수 있는 이전 모델 키가 없습니다.";
const MAX_LISTED: usize = 12;

fn state_text(state: LegacyKeyState) -> String {
    match state {
        LegacyKeyState::Ready(provider) => format!("{} 키로 가져옴", provider_label(provider)),
        LegacyKeyState::NativeKeyExists(provider) => {
            format!("{}에 이미 저장된 키가 있어 그대로 둠", provider_label(provider))
        }
        LegacyKeyState::Ambiguous(provider) => {
            format!("{} 연결마다 키가 달라 가져오지 않음", provider_label(provider))
        }
        LegacyKeyState::CustomEndpoint => "공식 주소가 아닌 연결이라 가져오지 않음".to_owned(),
        LegacyKeyState::NeedsGoogleSignIn => "Google 로그인 연결은 다시 로그인해야 함".to_owned(),
        LegacyKeyState::NoNativeSlot => "로컬 연결은 저장하는 키가 없음".to_owned(),
        LegacyKeyState::InvalidKey => "사용할 수 없는 키 형식".to_owned(),
    }
}

fn provider_names(providers: &[ProviderId]) -> String {
    providers.iter().map(|provider| provider_label(*provider)).collect::<Vec<_>>().join(", ")
}

/// Text of the approval box: connection names and outcomes only.
fn preview_body(preview: &LegacyKeyPreview) -> String {
    let entries = preview.entries();
    let mut body = format!("이전 편집기에 저장된 모델 연결 {}개\n", entries.len());
    for entry in entries.iter().take(MAX_LISTED) {
        body.push_str(&format!("\n{} · {}", entry.label, state_text(entry.state)));
    }
    if entries.len() > MAX_LISTED {
        body.push_str(&format!("\n외 {}개 연결", entries.len() - MAX_LISTED));
    }
    let importable = preview.importable();
    if importable.is_empty() {
        body.push_str("\n\n가져올 수 있는 키가 없습니다. 필요한 키는 AI 요청에서 다시 입력하세요.");
    } else {
        body.push_str(&format!(
            "\n\n{} 키를 이 Windows 계정의 암호화 보관소에 복사합니다. 이미 저장된 키와 이전 연결 파일은 바꾸지 않습니다.",
            provider_names(&importable),
        ));
    }
    body
}

fn receipt_notice(receipt: &LegacyKeyImportReceipt) -> String {
    let mut parts = Vec::new();
    if !receipt.imported.is_empty() {
        parts.push(format!("{} 키를 가져왔습니다.", provider_names(&receipt.imported)));
    }
    if !receipt.kept_existing.is_empty() {
        parts.push(format!("{} 키는 이미 저장되어 있어 그대로 두었습니다.", provider_names(&receipt.kept_existing)));
    }
    if !receipt.failed.is_empty() {
        let failed: Vec<_> = receipt.failed.iter().map(|(provider, _)| *provider).collect();
        parts.push(format!("{} 키는 저장하지 못했습니다.", provider_names(&failed)));
    }
    parts.push("이전 연결 파일은 그대로 두었습니다.".to_owned());
    parts.join(" ")
}

impl WindowState {
    pub(super) fn import_legacy_model_keys(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let busy = || self.model_session.has_request() || self.model_session.has_review();
        if busy() {
            return self.set_notice(hwnd, BUSY_NOTICE);
        }
        let location = match ProfileDirectory::for_current_user(ProfileArea::ModelCredentials) {
            Ok(location) => location,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let source = location.legacy_connections_file();
        let preview = match review(&location, &source) {
            Ok(preview) => preview,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let nothing_to_import = preview.importable().is_empty();
        let body: Vec<u16> = preview_body(&preview).encode_utf16().chain([0]).collect();
        let title: Vec<u16> = PREVIEW_TITLE.encode_utf16().chain([0]).collect();
        let buttons = if nothing_to_import { MB_OK | MB_ICONINFORMATION } else { MB_OKCANCEL | MB_DEFBUTTON2 };
        self.file_prompt.set(true);
        let answer = unsafe { MessageBoxW(Some(hwnd), PCWSTR(body.as_ptr()), PCWSTR(title.as_ptr()), buttons) };
        self.file_prompt.set(false);
        if answer.0 == 0 {
            return self.set_notice(hwnd, "이전 모델 키 미리 보기 창을 열 수 없습니다.");
        }
        if nothing_to_import {
            return self.set_notice(hwnd, NOTHING_NOTICE);
        }
        if answer != IDOK {
            return self.set_notice(hwnd, CANCELLED_NOTICE);
        }
        if self.tsf_is_composing() {
            return;
        }
        if busy() {
            return self.set_notice(hwnd, BUSY_NOTICE);
        }
        match import(&location, &source, &preview) {
            Ok(receipt) => self.set_notice(hwnd, receipt_notice(&receipt)),
            Err(message) => self.set_notice(hwnd, message),
        }
    }
}

#[cfg(test)]
mod fixture {
    use std::{fs, path::Path, slice};

    use windows::{
        Win32::{
            Foundation::{HLOCAL, LocalFree},
            Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData},
        },
        core::PCWSTR,
    };

    pub(super) const OPENAI_KEY: &str = "synthetic-legacy-openai-key-for-r14-window";
    pub(super) const CLAUDE_KEY: &str = "synthetic-legacy-claude-key-for-r14-window";

    /// Writes a connection file exactly as the previous launcher protected it.
    pub(super) fn write_legacy_connections(target: &Path, clear: &serde_json::Value) {
        let mut clear = clear.to_string().into_bytes();
        let mut extra = b"Jueony.Connections.v1".to_vec();
        let input = CRYPT_INTEGER_BLOB { cbData: clear.len() as u32, pbData: clear.as_mut_ptr() };
        let entropy = CRYPT_INTEGER_BLOB { cbData: extra.len() as u32, pbData: extra.as_mut_ptr() };
        let mut output = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptProtectData(&input, PCWSTR::null(), Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        }.unwrap();
        let protected = unsafe { slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
        let _ = unsafe { LocalFree(Some(HLOCAL(output.pbData.cast()))) };
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, protected).unwrap();
    }

    pub(super) fn two_official_connections() -> serde_json::Value {
        serde_json::json!({
            "version": 1,
            "connections": [
                { "config": { "id": "a", "adapterId": "openai-responses", "label": "업무용 OpenAI",
                    "endpoint": "https://api.openai.com/v1", "modelId": "synthetic-model" }, "key": OPENAI_KEY },
                { "config": { "id": "b", "adapterId": "anthropic", "label": "검토용 Claude",
                    "endpoint": "https://api.anthropic.com/v1", "modelId": "synthetic-model" }, "key": CLAUDE_KEY },
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{fixture::*, *};
    use jueony_editor_native::model_runtime::{ApiKey, model_credentials::CredentialStore};

    #[test]
    fn r14_profile_review_creates_no_key_folder_until_the_import_is_approved() {
        let scratch = tempfile::tempdir().unwrap();
        let location = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ModelCredentials).unwrap();
        let source = location.legacy_connections_file();
        assert_eq!(source, scratch.path().canonicalize().unwrap().join("Jueony").join("connections.dpapi"));
        assert_eq!(review(&location, &source).unwrap_err(), "이전 편집기에서 저장한 모델 연결이 없습니다.");
        assert!(fs::read_dir(scratch.path()).unwrap().next().is_none());

        write_legacy_connections(&source, &two_official_connections());
        let original = fs::read(&source).unwrap();
        let preview = review(&location, &source).unwrap();
        assert_eq!(preview.importable(), [ProviderId::OpenAiResponses, ProviderId::AnthropicMessages]);
        assert!(location.existing().unwrap().is_none());

        let receipt = import(&location, &source, &preview).unwrap();
        assert_eq!(receipt.imported, [ProviderId::OpenAiResponses, ProviderId::AnthropicMessages]);
        let directory = location.existing().unwrap().unwrap();
        let store = CredentialStore::open(&directory).unwrap();
        assert!(store.get(ProviderId::OpenAiResponses).unwrap().is_some());
        assert!(store.get(ProviderId::AnthropicMessages).unwrap().is_some());
        assert!(store.get(ProviderId::GeminiGenerateContent).unwrap().is_none());
        assert_eq!(fs::read(&source).unwrap(), original);
        for entry in fs::read_dir(&directory).unwrap() {
            let bytes = fs::read(entry.unwrap().path()).unwrap();
            for key in [OPENAI_KEY, CLAUDE_KEY] {
                assert!(!bytes.windows(key.len()).any(|window| window == key.as_bytes()));
            }
        }

        // The stale approval cannot be replayed, and a fresh review imports nothing more.
        assert!(import(&location, &source, &preview).unwrap_err().starts_with("미리 보기 뒤에"));
        let again = review(&location, &source).unwrap();
        assert!(again.importable().is_empty());
        assert_eq!(import(&location, &source, &again).unwrap_err(), NOTHING_NOTICE);
    }

    #[test]
    fn r14_preview_and_result_text_name_outcomes_without_key_text() {
        let scratch = tempfile::tempdir().unwrap();
        let location = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ModelCredentials).unwrap();
        let source = location.legacy_connections_file();
        let mut connections = two_official_connections();
        connections["connections"].as_array_mut().unwrap().push(serde_json::json!({
            "config": { "id": "c", "adapterId": "openai-compatible", "label": "로컬 모델",
                "endpoint": "http://127.0.0.1:11434/v1", "modelId": "synthetic-model" }, "key": "synthetic-local",
        }));
        write_legacy_connections(&source, &connections);
        let directory = location.ensure().unwrap();
        let existing = ApiKey::new("synthetic-native-claude-kept".to_owned()).unwrap();
        CredentialStore::open(&directory).unwrap().set(ProviderId::AnthropicMessages, &existing).unwrap();

        let preview = review(&location, &source).unwrap();
        let body = preview_body(&preview);
        assert!(body.starts_with("이전 편집기에 저장된 모델 연결 3개\n"));
        assert!(body.contains("\n업무용 OpenAI · OpenAI 키로 가져옴"));
        assert!(body.contains("\n검토용 Claude · Claude에 이미 저장된 키가 있어 그대로 둠"));
        assert!(body.contains("\n로컬 모델 · 로컬 연결은 저장하는 키가 없음"));
        assert!(body.ends_with("OpenAI 키를 이 Windows 계정의 암호화 보관소에 복사합니다. 이미 저장된 키와 이전 연결 파일은 바꾸지 않습니다."));
        for secret in [OPENAI_KEY, CLAUDE_KEY, "synthetic-local", "synthetic-native-claude-kept"] {
            assert!(!body.contains(secret));
        }

        let receipt = import(&location, &source, &preview).unwrap();
        assert_eq!(receipt_notice(&receipt), "OpenAI 키를 가져왔습니다. 이전 연결 파일은 그대로 두었습니다.");
        let mixed = LegacyKeyImportReceipt {
            imported: vec![ProviderId::OpenAiResponses],
            kept_existing: vec![ProviderId::AnthropicMessages],
            failed: vec![(ProviderId::GeminiGenerateContent,
                jueony_editor_native::model_runtime::model_credentials::CredentialError::VerifyFailed)],
        };
        assert_eq!(receipt_notice(&mixed), "OpenAI 키를 가져왔습니다. Claude 키는 이미 저장되어 있어 그대로 두었습니다. \
            Gemini 키는 저장하지 못했습니다. 이전 연결 파일은 그대로 두었습니다.");

        let nothing = review(&location, &source).unwrap();
        assert!(preview_body(&nothing).ends_with("가져올 수 있는 키가 없습니다. 필요한 키는 AI 요청에서 다시 입력하세요."));
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod win32_tests {
    use std::{cell::Cell, fs};

    use super::{fixture::*, *};
    use crate::file_dialog::modal_test::{ModalWatchdog, contained};
    use crate::model_job::{load_saved_key, remember_key};
    use crate::profile_directory::MACRO_TEST_PROFILE;
    use crate::window::{MenuCommand, Window, window_tabs_test::{fail_on_modal_hook_failure, on_worker_desktop}};
    use jueony_editor_native::model_runtime::ApiKey;
    use windows::{
        Win32::{
            Foundation::{LPARAM, WPARAM},
            UI::WindowsAndMessaging::{
                EndDialog, FindWindowExW, GetDlgItem, GetWindowTextW, GetWindowThreadProcessId, IDCANCEL,
                IsWindowVisible, KillTimer, PostMessageW, SW_SHOWNOACTIVATE, SendMessageW, SetTimer, ShowWindow,
                WM_COMMAND,
            },
        },
        core::w,
    };

    thread_local! {
        /// Whether to approve the preview box of the current menu command.
        static ANSWER: Cell<Option<bool>> = const { Cell::new(None) };
        /// Whether the driver answered a shown preview box during that command.
        static ANSWERED: Cell<bool> = const { Cell::new(false) };
    }

    /// The preview box of `owner`'s thread, found the way the shared modal
    /// watchdog finds the dialogs it closes: a shown `#32770` window of that
    /// thread, here with the preview title.
    fn preview_box(owner: HWND) -> Option<HWND> {
        let thread = unsafe { GetWindowThreadProcessId(owner, None) };
        let mut after = None;
        while let Ok(window) = unsafe { FindWindowExW(None, after, w!("#32770"), PCWSTR::null()) } {
            after = Some(window);
            if unsafe { GetWindowThreadProcessId(window, None) } != thread || !unsafe { IsWindowVisible(window) }.as_bool() {
                continue;
            }
            let mut units = [0u16; 256];
            let count = unsafe { GetWindowTextW(window, &mut units) }.max(0) as usize;
            if String::from_utf16_lossy(&units[..count]) == PREVIEW_TITLE {
                return Some(window);
            }
        }
        None
    }

    /// Answers the preview box once it is shown, as the shared watchdog closes
    /// a box: the button's command is posted to it, or the box is ended with
    /// that result when it has no such button. A box found before it was shown
    /// did not take a command sent to it, and the driver then stopped, so the
    /// driver now answers only a shown box and answers again on every tick
    /// until the menu command returns. The shared watchdog bounds the wait.
    unsafe extern "system" fn answer_preview(owner: HWND, _: u32, _: usize, _: u32) {
        contained("R14 legacy key preview answer", (), || {
            let Some(accept) = ANSWER.get() else { return };
            let Some(popup) = preview_box(owner) else { return };
            ANSWERED.set(true);
            let button = if accept { IDOK } else { IDCANCEL };
            unsafe {
                if GetDlgItem(Some(popup), button.0).is_ok() {
                    let _ = PostMessageW(Some(popup), WM_COMMAND, WPARAM(button.0 as usize), LPARAM(0));
                } else {
                    let _ = EndDialog(popup, button.0 as isize);
                }
            }
        });
    }

    fn choose(hwnd: HWND, accept: bool) {
        ANSWER.set(Some(accept));
        ANSWERED.set(false);
        let timer = unsafe { SetTimer(Some(hwnd), 0x714, 50, Some(answer_preview)) };
        assert_ne!(timer, 0);
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ImportLegacyModelKeys as usize)), None); }
        let _ = unsafe { KillTimer(Some(hwnd), timer) };
        ANSWER.set(None);
        // A box the watchdog had to close is the reason for what follows.
        fail_on_modal_hook_failure();
        assert!(ANSWERED.take(), "the legacy key preview did not open on its owner");
    }

    #[test]
    fn r14_legacy_model_keys_menu_previews_cancels_and_imports_without_replacing() {
        on_worker_desktop("r14_legacy_model_keys_menu_previews_cancels_and_imports_without_replacing", || {
            let scratch = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let location = ProfileDirectory::for_current_user(ProfileArea::ModelCredentials).unwrap();
            let source = location.legacy_connections_file();
            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            // Any box nothing answers for 20 s is cancelled and fails the test instead of hanging it.
            let _watchdog = ModalWatchdog::start(hwnd, || "R14 legacy model key menu steps".to_owned());
            let menu = || {
                unsafe {
                    SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ImportLegacyModelKeys as usize)), None);
                }
                fail_on_modal_hook_failure();
            };
            let notice = || state.preview.borrow().notice().map(str::to_owned);
            let (openai, claude) = (ProviderId::OpenAiResponses, ProviderId::AnthropicMessages);

            // Without a previous connection file no box opens and nothing is created.
            menu();
            assert_eq!(notice().as_deref(), Some("이전 편집기에서 저장한 모델 연결이 없습니다."));
            assert!(location.existing().unwrap().is_none());

            write_legacy_connections(&source, &two_official_connections());
            let legacy = fs::read(&source).unwrap();
            remember_key(claude, &ApiKey::new("synthetic-native-claude-kept".to_owned()).unwrap()).unwrap();
            let claude_slot = location.existing().unwrap().unwrap().join("anthropic-messages.dpapi");
            let claude_bytes = fs::read(&claude_slot).unwrap();
            let (tab, version) = (state.active_document_tab(), state.preview.borrow().document_version());

            choose(hwnd, false);
            assert_eq!(notice().as_deref(), Some(CANCELLED_NOTICE));
            assert!(load_saved_key(openai).unwrap().is_none());
            assert_eq!(fs::read(&claude_slot).unwrap(), claude_bytes);

            choose(hwnd, true);
            assert_eq!(notice().as_deref(), Some("OpenAI 키를 가져왔습니다. 이전 연결 파일은 그대로 두었습니다."));
            assert!(load_saved_key(openai).unwrap().is_some());
            assert_eq!(fs::read(&claude_slot).unwrap(), claude_bytes);
            assert_eq!(fs::read(&source).unwrap(), legacy);
            let directory = location.existing().unwrap().unwrap();
            for entry in fs::read_dir(&directory).unwrap() {
                let bytes = fs::read(entry.unwrap().path()).unwrap();
                assert!(!bytes.windows(OPENAI_KEY.len()).any(|window| window == OPENAI_KEY.as_bytes()));
            }

            // Everything is already stored: the box only informs and has one button.
            choose(hwnd, true);
            assert_eq!(notice().as_deref(), Some(NOTHING_NOTICE));
            assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().document_version(), version);
            assert!(!state.file_prompt.get());
            MACRO_TEST_PROFILE.take();
        });
    }
}
