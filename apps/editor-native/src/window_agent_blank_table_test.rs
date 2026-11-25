use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use crate::profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory};
use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, model_runtime::OPENAI_BOOKMARK_MODEL as MODEL};
use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
use serde_json::{Value, json};
use std::cell::Cell;

thread_local! { static LOCAL_ACCEPT: Cell<bool> = const { Cell::new(true) }; }

unsafe extern "system" fn input(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW;
    let Some(dialog) = owned_popup(owner) else { return };
    if unsafe { SetDlgItemTextW(dialog, 580, w!("2")) }.is_err()
        || unsafe { SetDlgItemTextW(dialog, 581, w!("3")) }.is_err()
        || unsafe { SetDlgItemTextW(dialog, 583, w!("80")) }.is_err()
    { return; }
    let _ = unsafe { KillTimer(Some(owner), timer) };
    let command = if LOCAL_ACCEPT.get() { IDOK } else { IDCANCEL };
    let _ = unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None) };
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a031_blank_table_menu() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    on_test_desktop("OpenAiA031BlankTable", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let root = scratch.path().join("work");
        std::fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "표 확인" }).unwrap() else { panic!() };
        store.set_work_root(workspace, Some(&root)).unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
        let provider = ProviderId::OpenAiResponses;
        state.last_provider.set(provider);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let policy = scratch.path().join("policy.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":ModelSelection::openai(MODEL.into()).unwrap().destination(),
            "uploads":["prompt"]
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let caret_fixture = seed.create_document().unwrap();
        let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let caret_fixture = seed.paste_body(caret_fixture, start, start, "\n다음 문단").unwrap().version;
        let command = MenuCommand::ModelBlankTable;
        assert_eq!(command as u32, 1681);

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for scenario in ["input-cancel", "send-cancel", "wrong-slot", "injected-settings", "apply-cancel", "stale",
                "late-tab", "late-caret", "late-source", "late-lock", "apply"] {
                let seed_version = if scenario == "late-caret" { caret_fixture } else { blank };
                let bytes = seed.encode_document(seed_version, format).unwrap();
                let filename = format!("{scenario}.{ext}");
                let source = root.join(&filename);
                std::fs::write(&source, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(source.clone())));
                if scenario == "apply" {
                    let mut preview = state.preview.borrow_mut();
                    for _ in 0..90 {
                        assert!(preview.committed_unit(13));
                        if preview.page().unwrap().index == 1 { break; }
                        for unit in "보호 본문".encode_utf16() { assert!(preview.committed_unit(unit)); }
                    }
                    assert_eq!(preview.page().unwrap().index, 1);
                }
                let version = || state.preview.borrow().document_version();
                let before = version();
                let tab = state.active_document_tab();
                LOCAL_ACCEPT.set(scenario != "input-cancel");
                let input_timer = unsafe { SetTimer(Some(owner), 149, 25, Some(input)) };
                assert_ne!(input_timer, 0);
                let invoke = || menu(owner, command);
                if matches!(scenario, "input-cancel" | "send-cancel") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    if scenario == "input-cancel" { invoke(); } else { decline_network_review(owner, provider, MODEL, invoke); }
                    let _ = unsafe { KillTimer(Some(owner), input_timer) };
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert!(!state.model_session.has_request());
                    assert_eq!(version(), before);
                    continue;
                }
                let args = match scenario {
                    "wrong-slot" => json!({"slot":1}),
                    "injected-settings" => json!({"slot":0,"rows":2,"columns":3,"page":1}),
                    _ => json!({"slot":0}),
                };
                let reply = json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"a031",
                    "name":"insert_blank_table","arguments":args.to_string(),
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, provider, Some(MODEL), None, None, invoke);
                let _ = unsafe { KillTimer(Some(owner), input_timer) };
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], OpenAiResponses::BLANK_TABLE_PROMPT);
                assert_eq!(payload["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false
                }));
                assert!(!payload.to_string().contains("보호 본문"));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                let review = matches!(scenario, "apply-cancel" | "stale" | "late-tab" | "late-caret" | "late-source" | "late-lock" | "apply");
                REVIEW_ACTION.set(Some((scenario != "apply-cancel" && review, Instant::now() + Duration::from_secs(5))));
                let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                let _ = unsafe { KillTimer(Some(owner), review_timer) };
                assert_eq!(REVIEW_ACTION.take().is_none(), review);
                if review { assert!(OBSERVED.take().unwrap()[2].contains("2행 × 3열")); }
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, review && scenario != "apply-cancel");
                if scenario == "stale" {
                    assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
                    let changed = version();
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(version(), changed);
                    assert!(state.preview.borrow().page().unwrap().tables.is_empty());
                } else if scenario == "late-tab" {
                    assert!(state.create_document_tab(owner, None));
                    let new_tab = version();
                    assert_ne!(state.active_document_tab(), tab);
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(version(), new_tab);
                    assert!(state.preview.borrow().page().unwrap().tables.is_empty());
                } else if scenario == "late-caret" {
                    let next = Paragraph { index: 1, ..start.paragraph };
                    let caret = seed.caret_rect(caret_fixture, TextPosition { paragraph: next, byte: 0 }).unwrap();
                    let _ = state.preview.borrow_mut().begin_text_drag(caret.x, caret.y + caret.height / 2.0);
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().paragraph, jueony_editor_native::DocumentSourceLocation::Body(next));
                    assert_eq!(version(), before);
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(version(), before);
                    assert!(state.preview.borrow().page().unwrap().tables.is_empty());
                } else if scenario == "late-source" {
                    let parked = root.join(format!("parked-{filename}"));
                    std::fs::rename(&source, &parked).unwrap();
                    std::fs::write(&source, &bytes).unwrap();
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(version(), before);
                    assert!(state.preview.borrow().page().unwrap().tables.is_empty());
                    assert_eq!(std::fs::read(parked).unwrap(), bytes);
                } else if scenario == "late-lock" {
                    let relative = FolderRelativePath::parse(std::path::Path::new(&filename)).unwrap();
                    let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
                    let policy = WorkspaceMutations::for_workspace(root, store.directory(), workspace).unwrap();
                    policy.protect_file(&relative, true).unwrap();
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(version(), before);
                    assert!(state.preview.borrow().page().unwrap().tables.is_empty());
                    policy.protect_file(&relative, false).unwrap();
                } else if scenario == "apply" {
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(version().revision, before.revision + 1);
                    let mut reader = jueony_editor_native::open();
                    for (phase, cells) in [("applied", 6), ("undone", 0)] {
                        if cells == 0 { menu(owner, MenuCommand::Undo); }
                        let copy = scratch.path().join(format!("{phase}.{ext}"));
                        state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                        let saved = reader.open_file(copy).unwrap();
                        let layout = reader.page_layout(saved, 0..2).unwrap();
                        assert_eq!(layout.total_pages, 2);
                        assert!(layout.pages[0].tables.is_empty());
                        assert_eq!(layout.pages[1].table_cells.len(), cells);
                    }
                } else {
                    assert_eq!(version(), before);
                }
                assert_eq!(std::fs::read(source).unwrap(), bytes);
                println!("{format:?} {scenario}: verified");
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
        MACRO_TEST_PROFILE.take();
    });
}
