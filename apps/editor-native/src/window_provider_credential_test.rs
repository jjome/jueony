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
