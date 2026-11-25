use super::*;
use crate::profile_directory::MACRO_TEST_PROFILE;
use crate::model_job::load_saved_key;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, IDYES, IDNO};

const PROFILE: &str = "JUEONY_NR20_CREDENTIAL_FIXTURE";
const MODELS: [(ProviderId, MenuCommand, &str, &str); 4] = [
    (ProviderId::OpenAiResponses, MenuCommand::ModelOpenAi, "openai-local", "synthetic-openai"),
    (ProviderId::AnthropicMessages, MenuCommand::ModelClaude, "claude-local", "synthetic-claude"),
    (ProviderId::GeminiGenerateContent, MenuCommand::ModelGemini, "gemini-local", "synthetic-gemini"),
    (ProviderId::HyperClovaChatCompletions, MenuCommand::ModelHyperClova, "HCX-005", "synthetic-hcx"),
];

thread_local! {
    static SAVE: Cell<Option<bool>> = const { Cell::new(None) };
}

unsafe extern "system" fn drive_storage(owner: HWND, _: u32, _: usize, _: u32) {
    let Some(save) = SAVE.get() else { return };
    let Some(popup) = owned_popup(owner) else { return };
    unsafe {
        let mut name = [0u16; 128];
        let len = GetWindowTextW(popup, &mut name).max(0) as usize;
        if String::from_utf16_lossy(&name[..len]) == "모델 키 저장" {
            SAVE.set(None);
            SendMessageW(popup, WM_COMMAND, Some(WPARAM(if save { IDYES.0 } else { IDNO.0 } as usize)), None);
        }
    }
}

#[test]
#[ignore = "requires isolated Win32 desktop and DPAPI"]
fn native_provider_credential_round_trip() {
    on_test_desktop("ProviderCredentialRoundTrip", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.with(|profile| profile.replace(Some(scratch.path().to_owned())));
        let folder = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut store = WorkspaceStore::open(&folder).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무 보존" }).unwrap()
        else { panic!("workspace") };
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        store.apply(WorkspaceCommand::AppendMessage {
            workspace, thread, role: jueony_editor_native::workspaces::MessageRole::User, text: "합성 기존 기록",
        }).unwrap();
        let (sent, observed) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: folder.clone(), port: SyntheticPort(sent), pdf_tool: None }));
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let mut prior_files = std::collections::BTreeMap::new();
        for (index, (provider, action, model, key)) in MODELS.into_iter().enumerate() {
            crate::model_dialog::chat_model_win32_test::FIXTURE_KEY.set(Some(key));
            SAVE.set(Some(true));
            let timer = unsafe { SetTimer(Some(owner), 130, 10, Some(drive_storage)) };
            assert_ne!(timer, 0);
            with_review_driver(owner, provider, None, Some(model), None, || menu(owner, action));
            unsafe { let _ = KillTimer(Some(owner), timer); }
            assert!(SAVE.take().is_none());
            assert_prompt_job(&window.state, owner, &observed, provider, model);
            let files = credential_files();
            assert_eq!(files.len(), index + 1);
            assert!(prior_files.iter().all(|(path, bytes)| files.get(path) == Some(bytes)));
            prior_files = files;
            for (prior, _, _, _) in MODELS.into_iter().take(index + 1) {
                assert!(load_saved_key(prior).unwrap().is_some());
            }
        }
        let (_, action, model, _) = MODELS[3];
        let before_decline = credential_files();
        crate::model_dialog::chat_model_win32_test::FIXTURE_KEY.set(Some("synthetic-do-not-replace"));
        SAVE.set(Some(false));
        let timer = unsafe { SetTimer(Some(owner), 130, 10, Some(drive_storage)) };
        assert_ne!(timer, 0);
        with_review_driver(owner, MODELS[3].0, Some(model), None, None, || menu(owner, action));
        unsafe { let _ = KillTimer(Some(owner), timer); }
        assert!(SAVE.take().is_none());
        assert_prompt_job(&window.state, owner, &observed, MODELS[3].0, model);
        assert_eq!(credential_files(), before_decline);
        FIXTURE.take();
        drop(window);

        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "native_provider_credential_child", "--test-threads=1"])
            .env(PROFILE, scratch.path()).output().unwrap();
        assert!(result.status.success(), "child: {}", String::from_utf8_lossy(&result.stdout));
        assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"));
        MACRO_TEST_PROFILE.with(|profile| profile.replace(None));
    });
}

#[test]
#[ignore = "child of native_provider_credential_round_trip"]
fn native_provider_credential_child() {
    let Some(profile) = std::env::var_os(PROFILE) else { return };
    MACRO_TEST_PROFILE.with(|root| root.replace(Some(profile.into())));
    for (provider, _, _, key) in MODELS {
        assert!(load_saved_key(provider).unwrap().is_some(), "{provider:?}");
        let directory = ProfileDirectory::for_current_user(ProfileArea::ModelCredentials).unwrap().existing().unwrap().unwrap();
        assert!(std::fs::read_dir(directory).unwrap().all(|entry| {
            let bytes = std::fs::read(entry.unwrap().path()).unwrap();
            !bytes.windows(key.len()).any(|part| part == key.as_bytes())
        }));
    }
    let folder = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().existing().unwrap().unwrap();
    let store = WorkspaceStore::open(&folder).unwrap();
    let workspace = store.state().workspace(store.state().active_workspace().unwrap()).unwrap();
    let chat = store.state().thread(workspace.id(), workspace.active_thread()).unwrap();
    assert_eq!(chat.messages()[0].text(), "합성 기존 기록");
    assert_eq!(chat.model_settings().unwrap().selection().name(), "HCX-005");
    let before = credential_files();
    let before_workspaces = store.state().clone();
    on_test_desktop("ProviderCredentialRestart", |_| {
        let profile = std::env::var_os(PROFILE).expect("isolated profile path");
        MACRO_TEST_PROFILE.with(|root| root.replace(Some(profile.into())));
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        crate::model_dialog::chat_model_win32_test::decline_network_review(
            owner, ProviderId::HyperClovaChatCompletions, "HCX-005",
            || menu(owner, MenuCommand::ModelHyperClova),
        );
        assert!(!window.state.model_session.has_request());
    });
    assert_eq!(credential_files(), before);
    assert_eq!(WorkspaceStore::open(&folder).unwrap().state(), &before_workspaces);
}


fn credential_files() -> std::collections::BTreeMap<std::ffi::OsString, Vec<u8>> {
    let directory = ProfileDirectory::for_current_user(ProfileArea::ModelCredentials)
        .unwrap().existing().unwrap().unwrap();
    std::fs::read_dir(directory).unwrap().map(|entry| {
        let entry = entry.unwrap();
        (entry.file_name(), std::fs::read(entry.path()).unwrap())
    }).collect()
}

mod deletion {
    use std::{sync::mpsc, time::{Duration, Instant}};

    use super::*;
    use crate::profile_directory::MACRO_TEST_PROFILE;
    use jueony_editor_native::model_runtime::{
        Cancellation, GenerationOutcome, GenerationRequest, ModelFailure, NetworkConsent, ProviderPort,
    };
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, SendMessageW};

    thread_local! {
        static CONFIRM: Cell<Option<(bool, Instant)>> = const { Cell::new(None) };
    }

    unsafe extern "system" fn answer_confirmation(owner: HWND, _: u32, timer: usize, _: u32) {
        let Some((accept, deadline)) = CONFIRM.get() else { return };
        let dialog = owned_popup(owner).filter(|&popup| {
            let mut title = [0u16; 128];
            let len = unsafe { GetWindowTextW(popup, &mut title) }.max(0) as usize;
            title[..len].iter().copied().eq("저장 모델 키 삭제".encode_utf16())
        });
        if Instant::now() >= deadline {
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                if let Some(dialog) = dialog {
                    SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDNO.0 as usize)), None);
                } else {
                    PostQuitMessage(1);
                }
            }
            return;
        }
        let Some(dialog) = dialog else { return };
        CONFIRM.set(None);
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            let button = if accept { IDYES } else { IDNO };
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
        }
    }

    struct LocalProvider(mpsc::Receiver<()>);
    impl ProviderPort for LocalProvider {
        fn generate(
            &self, _: GenerationRequest<'_>, _: &ApiKey, _: &Cancellation, _: Duration,
        ) -> std::result::Result<GenerationOutcome, ModelFailure> {
            let _ = self.0.recv_timeout(Duration::from_secs(10));
            Err(ModelFailure::Cancelled)
        }
    }

    #[test]
    #[ignore = "requires an inactive Win32 desktop and synthetic DPAPI"]
    fn saved_key_menu_keeps_other_provider_and_pending_request() {
        on_test_desktop("DeleteProviderCredential", |desktop| {
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            let desktop = HANDLE(desktop as *mut std::ffi::c_void);
            assert!(unsafe { SetThreadDesktop(desktop) }.as_bool(), "SetThreadDesktop: {}", Error::from_thread());
            let scratch = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.replace(Some(scratch.path().to_owned()));
            let window = Window::create().unwrap();
            let state = &window.state;
            let hwnd = window.hwnd;
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let openai = ProviderId::OpenAiResponses;
            let claude = ProviderId::AnthropicMessages;
            let key = Arc::new(ApiKey::new("synthetic-delete-fixture".into()).unwrap());
            let cache = |provider| state.model_preferences.borrow_mut().push(ModelPreferences {
                provider, model: "synthetic-model".into(), key: Arc::clone(&key),
            });
            let cached = |provider| state.model_preferences.borrow().iter().any(|slot| slot.provider == provider);
            let saved = |provider| load_saved_key(provider).unwrap().is_some();
            let menu = |command: MenuCommand| unsafe {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None);
            };
            let resolve = |command, accept| {
                CONFIRM.set(Some((accept, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(hwnd), 125, 15, Some(answer_confirmation)) };
                assert_ne!(timer, 0);
                menu(command);
                unsafe { let _ = KillTimer(Some(hwnd), timer); }
                assert!(CONFIRM.take().is_none(), "expected provider confirmation");
            };
            let notice = |expected| assert_eq!(state.preview.borrow().notice(), Some(expected));

            remember_key(openai, &key).unwrap();
            remember_key(claude, &key).unwrap();
            cache(openai);
            cache(claude);
            state.last_provider.set(claude);
            resolve(MenuCommand::DeleteOpenAiKey, false);
            notice("저장 키 삭제를 취소했습니다.");
            assert!(saved(openai) && cached(openai));

            let selection = ModelSelection::openai("synthetic-model".into()).unwrap();
            let consent = NetworkConsent::from_user_approval(&selection);
            let (release, held) = mpsc::channel();
            state.model_session.start(None, None, |_| {
                ModelJob::spawn_with(LocalProvider(held), selection, "합성".into(), consent, Arc::clone(&key), None)
                    .map_err(|_| "synthetic worker")
            }).unwrap();
            let worker = state.model_session.test_worker().unwrap();
            menu(MenuCommand::DeleteOpenAiKey);
            notice("진행 중인 AI 요청 또는 편집 검토가 끝난 뒤 저장 키를 삭제하세요.");
            let still_pending = state.model_session.test_worker().unwrap();
            assert_eq!(still_pending.id, worker.id);
            assert!(!still_pending.finished);
            assert!(!still_pending.cancellation.is_cancelled());
            assert!(saved(openai) && cached(openai));
            release.send(()).unwrap();
            let (_, worker) = state.model_session.take_test_worker().unwrap();
            let _ = worker.finish();

            resolve(MenuCommand::DeleteOpenAiKey, true);
            notice("OpenAI 저장 키를 삭제하고 이 창의 세션 키를 지웠습니다.");
            assert!(!saved(openai) && !cached(openai));
            cache(openai);
            resolve(MenuCommand::DeleteOpenAiKey, true);
            notice("OpenAI 저장된 키가 없어 이 창의 세션 키만 지웠습니다.");
            assert!(!saved(openai) && !cached(openai));
            remember_key(openai, &key).unwrap();
            cache(openai);
            assert!(delete_saved_key(openai).unwrap());
            resolve(MenuCommand::DeleteOpenAiKey, true);
            notice("OpenAI 저장된 키가 없어 이 창의 세션 키만 지웠습니다.");
            assert!(!cached(openai));
            resolve(MenuCommand::DeleteOpenAiKey, true);
            notice("OpenAI 저장된 키가 없습니다.");

            let directory = ProfileDirectory::for_current_user(ProfileArea::ModelCredentials).unwrap().existing().unwrap().unwrap();
            let blocked_slot = directory.join("openai-responses.dpapi");
            std::fs::create_dir(&blocked_slot).unwrap();
            cache(openai);
            resolve(MenuCommand::DeleteOpenAiKey, true);
            assert!(state.preview.borrow().notice().unwrap().starts_with("OpenAI 저장 키를 삭제하지 못했습니다."));
            assert!(blocked_slot.is_dir() && cached(openai));
            resolve(MenuCommand::DeleteClaudeKey, false);
            assert!(saved(claude) && cached(claude));
            assert_eq!(state.last_provider.get(), claude);
            MACRO_TEST_PROFILE.take();
        });
    }
}
