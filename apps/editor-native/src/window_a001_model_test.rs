use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use serde_json::{Value, json};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;

const DRAFT: &str = "  새 문서 합성 본문 🧩  ";

thread_local! {
    static EDIT_REVIEW: Cell<Option<bool>> = const { Cell::new(None) };
    static EDIT_REVIEWS: Cell<usize> = const { Cell::new(0) };
}

unsafe extern "system" fn answer_draft(owner: HWND, _: u32, _: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 64];
    let count = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if String::from_utf16_lossy(&title[..count]) != "새 본문 초안 승인" {
        return;
    }
    EDIT_REVIEWS.set(EDIT_REVIEWS.get() + 1);
    let answer = if EDIT_REVIEW.get() == Some(true) { IDOK } else { IDCANCEL };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(answer.0 as usize)), None); }
}

fn draft_wire(text: &str) -> Value {
    json!({"status":"completed","output":[{"type":"message","role":"assistant","status":"completed",
        "content":[{"type":"output_text","text":text}]}]})
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn a001_openai_menu_sends_only_approved_prompt_and_opens_an_approved_new_tab() {
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    on_test_desktop("A001Menu", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspace_path = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let selection = ModelSelection::openai(model.into()).unwrap();
        let window = Window::create().unwrap();
        let (owner, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let allowed = scratch.path().join("prompt-only.json");
        let denied = scratch.path().join("policy-denied.json");
        std::fs::write(&allowed, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt"]
        }]}).to_string()).unwrap();
        std::fs::write(&denied, b"invalid local policy").unwrap();

        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let original = "전송 제외 원본 본문";
        let version = seed.replace_text(ReplaceText { version: blank,
            range: TextRange { paragraph, bytes: 0..0 }, replacement: original }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut store = WorkspaceStore::open(&workspace_path).unwrap();
            let workspace_name = format!("전송 제외 {ext} 업무");
            let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(
                WorkspaceCommand::CreateWorkspace { name: &workspace_name }).unwrap() else { panic!("create workspace") };
            let thread = store.state().workspace(workspace).unwrap().active_thread();
            store.set_chat_model(workspace, thread, store.state().revision(), Some(selection.clone())).unwrap();

            let input = scratch.path().join(format!("original.{ext}"));
            let bytes = seed.encode_document(version, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(input.clone())));
            let old_tab = state.active_document_tab();
            let launch = || menu(owner, MenuCommand::ModelBodyDraft);
            for case in ["deny-consent", "deny-policy", "line", "schema", "cancel-worker", "stale",
                "stale-tab", "stale-revision", "composition", "decline-edit", "apply"] {
                let mut completion = None;
                let before_scope = state.body_draft_generation().unwrap();
                let old_version = state.preview.borrow().document_version();
                set_institutional_policy_fixture(Some(if case == "deny-policy" { &denied } else { &allowed }
                    .clone().into_os_string()));
                EDIT_REVIEW.set(Some(case == "apply"));
                EDIT_REVIEWS.set(0);
                let timer = unsafe { SetTimer(Some(owner), 6092, 20, Some(answer_draft)) };
                assert_ne!(timer, 0);
                if matches!(case, "deny-consent" | "deny-policy") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    if case == "deny-consent" {
                        decline_network_review(owner, provider, model, launch);
                    } else {
                        with_review_driver(owner, provider, Some(model), None, None, launch);
                    }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                } else {
                    let mut response = draft_wire(if case == "line" { "첫 줄\n둘째 줄" } else { DRAFT });
                    if case == "schema" {
                        response["output"].as_array_mut().unwrap().push(json!({"type":"function_call","name":"unexpected"}));
                    }
                    let (release, gate) = mpsc::channel();
                    let (port, observed, server) = openai_server_with_statuses(
                        vec![("200 OK", response.to_string().into_bytes())], false, Some(gate));
                    OPENAI_WIRE.set(Some(port));
                    with_review_driver(owner, provider, Some(model), None, None, launch);
                    let payload: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                    assert_eq!(payload["input"], "합성 질문");
                    assert_eq!(payload["instructions"],
                        "Return only one short plain-text body paragraph, at most 1024 characters. No headings, markup, or line breaks.");
                    assert_eq!(payload["model"], model);
                    assert_eq!(payload["store"], false);
                    assert!(payload.get("tools").is_none());
                    assert!(!payload.to_string().contains(original));
                    assert!(!payload.to_string().contains(&workspace_name));
                    if case == "cancel-worker" {
                        assert!(state.model_session.cancel_request());
                    }
                    if case == "stale" {
                        let mut store = WorkspaceStore::open(&workspace_path).unwrap();
                        store.apply(WorkspaceCommand::RenameWorkspace { workspace, name: &format!("새 업무 {ext}") }).unwrap();
                    }
                    release.send(()).unwrap();
                    server.join().unwrap();
                    wait_for_worker(state);
                    if case == "stale-tab" {
                        assert!(state.create_document_tab(owner, None));
                    } else if case == "stale-revision" {
                        assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
                    }
                    let composition = (case == "composition").then(|| {
                        state.attach_tsf(owner);
                        let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                        assert!(service.start().unwrap());
                        service
                    });
                    let id = state.model_session.test_worker().unwrap().id;
                    completion = Some(id);
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                    if let Some(service) = composition {
                        assert!(state.tsf_is_composing());
                        assert!(state.model_session.has_request());
                        assert_eq!(EDIT_REVIEWS.get(), 0);
                        service.set_text(0, 0, "합성 입력").unwrap();
                        service.end().unwrap();
                        assert!(state.drain_tsf(owner, false));
                        assert_ne!(state.preview.borrow().document_version(), old_version);
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                    }
                    if case == "stale-tab" {
                        state.cycle_document_tab(owner, true);
                    } else if matches!(case, "stale-revision" | "composition") {
                        menu(owner, MenuCommand::Undo);
                    }
                }
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(!state.model_session.has_request(), "{ext}/{case}");
                assert_eq!(EDIT_REVIEWS.get(), usize::from(matches!(case, "decline-edit" | "apply")), "{ext}/{case}");
                if case != "stale" { assert_eq!(state.body_draft_generation(), Some(before_scope)); }
                assert_eq!(std::fs::read(&input).unwrap(), bytes);
                if case == "apply" {
                    assert_ne!(state.active_document_tab(), old_tab);
                    let draft_tab = state.active_document_tab();
                    let tab_count = || state.tabs.borrow().as_ref().unwrap().session.entries().len();
                    let published_tabs = tab_count();
                    let published = state.preview.borrow().document_version();
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, DRAFT);
                    let replay_listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    replay_listener.set_nonblocking(true).unwrap();
                    let replay_port = replay_listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(replay_port));
                    let occupied = scratch.path().join(format!("occupied.{ext}"));
                    std::fs::write(&occupied, b"synthetic occupied destination").unwrap();
                    assert_eq!(
                        state.preview.borrow_mut().save_new_file(occupied.clone()),
                        Err(jueony_editor_native::FileError::TargetExists),
                    );
                    let id = completion.unwrap();
                    unsafe {
                        let _ = SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
                        let _ = SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
                    }
                    assert_eq!(state.active_document_tab(), draft_tab);
                    assert_eq!(tab_count(), published_tabs);
                    assert_eq!(state.preview.borrow().document_version(), published);
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, DRAFT);
                    assert!(state.preview.borrow().has_unsaved_changes());
                    assert!(state.preview.borrow().file_path().is_none());
                    assert!(!state.model_session.has_request() && !state.model_session.has_review());
                    assert_eq!(EDIT_REVIEWS.get(), 1);
                    assert_eq!(std::fs::read(&occupied).unwrap(), b"synthetic occupied destination");
                    assert_eq!(std::fs::read(&input).unwrap(), bytes);
                    println!("a001/{ext}/published-then-target-conflict: same draft tab and revision, no replay or second edit");

                    // An existing file with the approved text does not prove this tab saved it.
                    let mut foreign_editor = jueony_editor_native::open();
                    let foreign_blank = foreign_editor.create_document().unwrap();
                    let foreign = foreign_editor.replace_text(ReplaceText { version: foreign_blank,
                        range: TextRange { paragraph, bytes: 0..0 }, replacement: DRAFT }).unwrap();
                    let foreign_bytes = foreign_editor.encode_document(foreign, format).unwrap();
                    let unverified = scratch.path().join(format!("unverified.{ext}"));
                    std::fs::write(&unverified, &foreign_bytes).unwrap();
                    let mut store = WorkspaceStore::open(&workspace_path).unwrap();
                    let WorkspaceChange::WorkspaceCreated(other) = store.apply(
                        WorkspaceCommand::CreateWorkspace { name: &format!("합성 복구 업무 {ext}") },
                    ).unwrap() else { panic!("create recovery workspace") };
                    for active in [workspace, other, workspace] {
                        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: active }).unwrap();
                        assert_eq!(store.state().active_workspace(), Some(active));
                        assert_eq!(
                            state.preview.borrow_mut().save_new_file(unverified.clone()),
                            Err(jueony_editor_native::FileError::TargetExists),
                        );
                        unsafe { let _ = SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                        assert_eq!(state.active_document_tab(), draft_tab);
                        assert_eq!(tab_count(), published_tabs);
                        let preview = state.preview.borrow();
                        assert_eq!(preview.document_version(), published);
                        assert_eq!(preview.text_snapshot().unwrap().text, DRAFT);
                        assert!(preview.has_unsaved_changes());
                        assert!(preview.file_path().is_none());
                        assert!(!state.model_session.has_request() && !state.model_session.has_review());
                        assert_eq!(EDIT_REVIEWS.get(), 1);
                        assert_eq!(std::fs::read(&unverified).unwrap(), foreign_bytes);
                    }
                    println!("a001/{ext}/unverified-target-retry: same draft after workspace round trip");

                    let output = scratch.path().join(format!("draft.{ext}"));
                    let mut preview = state.preview.borrow_mut();
                    assert!(preview.file_path().is_none());
                    assert_eq!(preview.text_snapshot().unwrap().text, DRAFT);
                    preview.save_new_file(output.clone()).unwrap();
                    let mut opened = jueony_editor_native::open();
                    let saved = opened.open_file(output.clone()).unwrap();
                    assert_eq!(opened.paragraph(saved, paragraph), Ok(DRAFT));
                    drop(preview);
                    let saved_bytes = std::fs::read(&output).unwrap();
                    let saved_version = state.preview.borrow().document_version();
                    unsafe { let _ = SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                    assert_eq!(state.active_document_tab(), draft_tab);
                    assert_eq!(tab_count(), published_tabs);
                    assert_eq!(state.preview.borrow().document_version(), saved_version);
                    assert!(!state.preview.borrow().has_unsaved_changes());
                    assert!(!state.model_session.has_request() && !state.model_session.has_review());
                    assert_eq!(EDIT_REVIEWS.get(), 1);
                    assert_eq!(std::fs::read(&output).unwrap(), saved_bytes);
                    assert_eq!(std::fs::read(&unverified).unwrap(), foreign_bytes);
                    assert_eq!(OPENAI_WIRE.take(), Some(replay_port));
                    assert!(matches!(replay_listener.accept(),
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                    menu(owner, MenuCommand::Undo);
                    let blank = state.preview.borrow().document_version();
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().document_version(), blank);
                } else {
                    assert_eq!(state.active_document_tab(), old_tab);
                    let preview = state.preview.borrow();
                    if !matches!(case, "stale-revision" | "composition") { assert!(preview.is_current_version(old_version)); }
                    assert_eq!(preview.text_snapshot().unwrap().text, original);
                }
                println!("a001/{ext}/{case}: verified");
            }
        }
    });
}
