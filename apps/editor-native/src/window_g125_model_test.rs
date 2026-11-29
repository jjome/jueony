use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;

mod fixture {
    use jueony_editor_native as api;
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/layout_audit_fixture.rs"));
}

thread_local! {
    static APPROVE: Cell<bool> = const { Cell::new(false) };
    static DIALOGS: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    static SHOWN_TEXT: RefCell<Option<String>> = const { RefCell::new(None) };
    static BODY_APPROVE: Cell<bool> = const { Cell::new(true) };
    static BUSY_DIALOGS: Cell<usize> = const { Cell::new(0) };
    static SWITCH_WORKSPACE_ON_CONFIRM: RefCell<Option<(PathBuf, WorkspaceId, WorkspaceId)>> = const { RefCell::new(None) };
    static WORKSPACE_ROUND_TRIP: Cell<bool> = const { Cell::new(false) };
    static LOCAL_LAYOUT_APPROVAL: Cell<Option<(bool, Instant)>> = const { Cell::new(None) };
    static LOCAL_LAYOUT_PROMPT: RefCell<Option<String>> = const { RefCell::new(None) };
    static LOCAL_LAYOUT_BEFORE_SEND: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}

fn warning_description(metadata: &Value) -> String {
    let warning = &metadata["warnings"][0];
    format!("쪽 {}의 표 {} 셀 {} 배치를 확인했습니다.",
        metadata["page_index"], warning["table"], warning["cell"])
}

unsafe extern "system" fn answer_layout_dialog(owner: HWND, _: u32, _: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 80];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    let (confirm, response) = DIALOGS.get();
    let button = match String::from_utf16_lossy(&title[..len]).as_str() {
        "배치 점검의 선택 본문 읽기 승인" => if BODY_APPROVE.get() { IDOK } else { IDCANCEL },
        "AI 요청 취소" => {
            BUSY_DIALOGS.set(BUSY_DIALOGS.get() + 1);
            IDNO
        },
        "표 넘침 제안 확인" => {
            DIALOGS.set((confirm + 1, response));
            if let Some((directory, other, original)) = SWITCH_WORKSPACE_ON_CONFIRM.take() {
                let switched = (|| {
                    let mut peer = WorkspaceStore::open(&directory).ok()?;
                    peer.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).ok()?;
                    peer.apply(WorkspaceCommand::SwitchWorkspace { workspace: original }).ok()?;
                    Some(())
                })().is_some();
                WORKSPACE_ROUND_TRIP.set(switched);
            }
            if APPROVE.get() { IDYES } else { IDNO }
        },
        "OpenAI 응답" | "OpenAI 호환 (로컬) 응답" => {
            DIALOGS.set((confirm, response + 1));
            let mut text = [0u16; 256];
            let len = unsafe { GetDlgItemTextW(dialog, 106, &mut text) } as usize;
            SHOWN_TEXT.set(Some(String::from_utf16_lossy(&text[..len])));
            IDCANCEL
        },
        _ => return,
    };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
}

const LOCAL_LAYOUT_PORT: u16 = 3210;
const LOCAL_LAYOUT_MODEL: &str = "synthetic-local-layout";

fn confirm_local_layout(
    owner: HWND, command: MenuCommand, approve: bool, before_send: Option<Box<dyn FnOnce()>>,
) -> Option<String> {
    use windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW;

    unsafe extern "system" fn answer(owner: HWND, _: u32, timer: usize, _: u32) {
        let Some((approve, deadline)) = LOCAL_LAYOUT_APPROVAL.get() else { return };
        let Some(dialog) = owned_popup(owner) else { return };
        let mut title = [0; 128];
        let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
        let command = match String::from_utf16_lossy(&title[..len]).as_str() {
            "OpenAI 호환 로컬 모델" => {
                let port: Vec<_> = LOCAL_LAYOUT_PORT.to_string().encode_utf16().chain([0]).collect();
                unsafe {
                    let _ = SetDlgItemTextW(dialog, 111, PCWSTR(port.as_ptr()));
                    let _ = SetDlgItemTextW(dialog, 100, w!("synthetic-local-layout"));
                }
                IDOK
            }
            "배치 점검의 선택 본문 읽기 승인" => if BODY_APPROVE.get() { IDOK } else { IDCANCEL },
            "표 넘침 로컬 전송 확인" | "선택 본문과 표 넘침 로컬 전송 확인" => {
                let read = |id| {
                    let mut text = [0; 2048];
                    let len = unsafe { GetDlgItemTextW(dialog, id, &mut text) } as usize;
                    String::from_utf16_lossy(&text[..len])
                };
                if read(105) != LOCAL_LAYOUT_MODEL
                    || read(107) != format!("http://127.0.0.1:{LOCAL_LAYOUT_PORT}/v1/chat/completions")
                {
                    IDCANCEL
                } else {
                    LOCAL_LAYOUT_PROMPT.replace(Some(read(106).replace("\r\n", "\n")));
                    if let Some(change) = LOCAL_LAYOUT_BEFORE_SEND.take() { change(); }
                    if approve { IDOK } else { IDCANCEL }
                }
            }
            _ if Instant::now() >= deadline => {
                unsafe { let _ = KillTimer(Some(owner), timer); }
                IDCANCEL
            }
            _ => return,
        };
        unsafe { let _ = SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None); }
    }
    LOCAL_LAYOUT_APPROVAL.set(Some((approve, Instant::now() + Duration::from_secs(5))));
    LOCAL_LAYOUT_PROMPT.take();
    LOCAL_LAYOUT_BEFORE_SEND.set(before_send);
    let timer = unsafe { SetTimer(Some(owner), 770, 20, Some(answer)) };
    assert_ne!(timer, 0);
    menu(owner, command);
    unsafe { let _ = KillTimer(Some(owner), timer); }
    LOCAL_LAYOUT_APPROVAL.take();
    assert!(LOCAL_LAYOUT_BEFORE_SEND.take().is_none());
    LOCAL_LAYOUT_PROMPT.take()
}

fn check_geometry_prompt(prompt: &str, table: jueony_editor_native::TableAddress) -> Value {
    assert!(!prompt.contains("PRIVATE_G125_PATH"));
    assert!(!prompt.contains("한"));
    let metadata: Value = serde_json::from_str(prompt.split_once("\n\n").unwrap().1).unwrap();
    assert_eq!(metadata["page_index"], 1);
    let warnings = metadata["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    let warning = &warnings[0];
    assert_eq!(warning["kind"], "table_cell_text_overflow");
    assert_eq!(warning["paragraph"], table.anchor.index);
    assert_eq!(warning["table"], table.control);
    assert_eq!(warning["rows"], json!([0, 1]));
    assert_eq!(warning["columns"], json!([0, 2]));
    assert_eq!(warning.as_object().unwrap().len(), 10);
    for name in ["cell_xywh_dip", "overflow_xywh_dip"] {
        assert!(warning[name].as_array().is_some_and(|rect| rect.len() == 4 && rect.iter().all(Value::is_number)));
    }
    metadata
}

#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn n031_combined_body_and_layout_requires_exact_dual_approval() {
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use crate::preview::agent_layout_audit::{MODEL_LAYOUT_BODY_READS, MODEL_LAYOUT_SCANS};
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentError, DocumentSourceLocation,
        ReplaceCellText, TableSpanEdit, TextPosition, view_preferences::StoredBodySelection};

    on_test_desktop("N031CombinedObservation", |_| {
        const BODY: &str = "PRIVATE_LEFT🧩PRIVATE_RIGHT";
        const RESULT: &str = "승인한 선택 본문과 셀 배치를 확인했습니다.";
        let scratch = tempfile::tempdir().unwrap();
        let (sent, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let policy = scratch.path().join("prompt-only.json");
        let selection = ModelSelection::openai(model.into()).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(other) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "별도 합성 업무" }).unwrap()
        else { panic!("workspace") };
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "본문 배치 합성 업무" }).unwrap()
        else { panic!("workspace") };
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        store.set_chat_model(workspace, thread, store.state().revision(), Some(selection.clone())).unwrap();
        drop(store);
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt"]
        }]}).to_string()).unwrap();

        let mut author = jueony_editor_native::open();
        let at = |index| TextPosition { paragraph: Paragraph { section: 0, index }, byte: 0 };
        let blank = author.create_document().unwrap();
        let version = author.paste_body(blank, at(0), at(0), &format!("\n\n{BODY}")).unwrap().version;
        let version = author.insert_table(version, at(0), 1, 2).unwrap();
        let after = author.insert_page_break(version, at(1)).unwrap();
        let mut version = author.insert_table(after.version, after.caret, 1, 2).unwrap();
        let tables: Vec<_> = (0..8).filter_map(|index| author.tables(version, at(index).paragraph).ok()?.first().copied()).collect();
        assert_eq!(tables.len(), 2);
        for table in tables {
            let paragraph = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            version = author.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement: "한",
            }).unwrap().version;
            version = author.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
        }
        let hwpx = fixture::narrow_one_table(&author.encode_document(version, DocumentFormat::Hwpx).unwrap(), 1);
        let version = author.open_document(&hwpx).unwrap();
        let hwp = author.encode_document(version, DocumentFormat::Hwp).unwrap();
        let paragraph = author.source_locations(version).unwrap().find_map(|location| match location {
            DocumentSourceLocation::Body(paragraph) if author.paragraph(version, paragraph) == Ok(BODY) => Some(paragraph),
            _ => None,
        }).unwrap();
        let prefix = "PRIVATE_LEFT".len();
        let at = |byte| TextPosition { paragraph, byte };
        assert_eq!(author.caret_rect(version, at(prefix)).unwrap().page_index, 1);
        for (format, extension, original) in [(DocumentFormat::Hwp, "hwp", &hwp), (DocumentFormat::Hwpx, "hwpx", &hwpx)] {
            let path = scratch.path().join(format!("combined.{extension}"));
            std::fs::write(&path, original).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            let fingerprint = state.preview.borrow().view_source().unwrap().1;
            let doc = state.preview.borrow().document_version();
            let select = |end| {
                let selection = StoredBodySelection::capture(fingerprint, at(prefix), at(end),
                    |paragraph| author.paragraph(version, paragraph).ok()).unwrap();
                state.preview.borrow_mut().restore_view_selection(fingerprint, selection);
            };
            for case in ["body-cancel", "send-cancel", "policy", "selection", "page", "cancel", "fake", "duplicate", "workspace-confirm", "repeat-command", "success"] {
                select(prefix + "🧩".len());
                assert!(state.preview.borrow().layout_body_selection().is_some(), "{format:?}/{case}");
                let scans = MODEL_LAYOUT_SCANS.get();
                let reads = MODEL_LAYOUT_BODY_READS.get();
                let invoke = || menu(owner, MenuCommand::ModelCombinedLayoutAudit);
                BODY_APPROVE.set(case != "body-cancel");
                APPROVE.set(true);
                DIALOGS.set((0, 0));
                BUSY_DIALOGS.set(0);
                SHOWN_TEXT.take();
                WORKSPACE_ROUND_TRIP.set(false);
                let timer = unsafe { SetTimer(Some(owner), 769, 20, Some(answer_layout_dialog)) };
                assert_ne!(timer, 0);
                set_institutional_policy_fixture((case == "policy").then(|| policy.clone().into_os_string()));
                if matches!(case, "body-cancel" | "send-cancel" | "policy") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    OPENAI_WIRE.set(Some(listener.local_addr().unwrap().port()));
                    match case {
                        "body-cancel" => invoke(),
                        "send-cancel" => decline_network_review(owner, provider, model, invoke),
                        _ => with_review_driver(owner, provider, Some(model), None, None, invoke),
                    }
                    assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                    OPENAI_WIRE.take();
                } else {
                    let part = json!({"type":"message","role":"assistant","status":"completed",
                        "content":[{"type":"output_text","text":RESULT}]});
                    let output = match case {
                        "fake" => json!([{"type":"function_call","name":"replace_body_text","arguments":"{}"}]),
                        "duplicate" => json!([part.clone(), part]),
                        _ => json!([part]),
                    };
                    let (release, gate) = mpsc::channel();
                    let response = json!({"status":"completed","output":output}).to_string().into_bytes();
                    let (port, wire, server) = openai_server_with_response_gate(response, false, Some(gate));
                    OPENAI_WIRE.set(Some(port));
                    with_review_driver(owner, provider, Some(model), None, None, invoke);
                    let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
                    assert!(payload.get("tools").is_none());
                    let prompt = payload["input"].as_str().unwrap();
                    assert!(!prompt.contains("PRIVATE_LEFT") && !prompt.contains("PRIVATE_RIGHT"));
                    let metadata: Value = serde_json::from_str(prompt.split_once("\n\n").unwrap().1).unwrap();
                    assert_eq!(metadata["selected_body"], "🧩");
                    assert_eq!(metadata["page_index"], 1);
                    assert_eq!(metadata["warnings"].as_array().unwrap().len(), 1);
                    if case == "repeat-command" {
                        let id = state.model_session.test_worker().unwrap().id;
                        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                        listener.set_nonblocking(true).unwrap();
                        let unused_port = listener.local_addr().unwrap().port();
                        OPENAI_WIRE.set(Some(unused_port));
                        invoke();
                        let worker = state.model_session.test_worker().unwrap();
                        assert_eq!(worker.id, id);
                        assert!(!worker.finished && !worker.cancellation.is_cancelled());
                        assert_eq!(OPENAI_WIRE.take(), Some(unused_port));
                        assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                    }
                    if case == "selection" { select(prefix); }
                    if case == "page" { menu(owner, MenuCommand::PreviousPage); }
                    if case == "cancel" { assert!(state.model_session.cancel_request()); }
                    release.send(()).unwrap();
                    server.join().unwrap();
                    wait_for_worker(state);
                    let id = state.model_session.test_worker().unwrap().id;
                    if case == "workspace-confirm" {
                        SWITCH_WORKSPACE_ON_CONFIRM.set(Some((scratch.path().to_owned(), other, workspace)));
                    }
                    unsafe {
                        let _ = SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
                        let _ = SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
                    }
                }
                unsafe { let _ = KillTimer(Some(owner), timer); }
                let shows_response = matches!(case, "success" | "repeat-command");
                assert_eq!(DIALOGS.get(), match case {
                    "success" | "repeat-command" => (1, 1),
                    "workspace-confirm" => (1, 0),
                    _ => (0, 0),
                });
                assert_eq!(BUSY_DIALOGS.get(), usize::from(case == "repeat-command"));
                assert_eq!(WORKSPACE_ROUND_TRIP.get(), case == "workspace-confirm");
                if case == "workspace-confirm" {
                    assert_eq!(state.preview.borrow().notice(), Some("검토 대상 탭, 업무, 원본 또는 표시 쪽이 바뀌었습니다."));
                }
                assert_eq!(SHOWN_TEXT.take().as_deref(), shows_response.then_some(RESULT));
                assert_eq!(MODEL_LAYOUT_SCANS.get(), scans + 1);
                assert_eq!(MODEL_LAYOUT_BODY_READS.get(), reads + usize::from(case != "body-cancel"));
                assert!(!state.model_session.has_request() && !state.model_session.has_review());
                assert_eq!(state.preview.borrow().document_version(), doc);
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&path).unwrap(), *original);
                eprintln!("{format:?}/{case}: exactly one layout scan, no repeat or edit");
            }

            use crate::model_job::{LOCAL_OFFLINE_ONLY, LOCAL_OFFLINE_REPLY};
            LOCAL_OFFLINE_ONLY.set(true);
            let local_policy = scratch.path().join("deny-local.json");
            std::fs::write(&local_policy, br#"{"version":1,"rules":[]}"#).unwrap();
            for case in ["body-cancel", "send-cancel", "source-changed", "policy", "selection-changed",
                "tool", "success"]
            {
                select(prefix + "🧩".len());
                BODY_APPROVE.set(case != "body-cancel");
                set_institutional_policy_fixture((case == "policy").then(|| local_policy.clone().into_os_string()));
                let scans = MODEL_LAYOUT_SCANS.get();
                let reads = MODEL_LAYOUT_BODY_READS.get();
                let workspace_before = WorkspaceStore::open(scratch.path()).unwrap().state().revision();
                let (sent, observed) = mpsc::channel();
                LOCAL_OFFLINE_REPLY.set(Some(Box::new(move |request| {
                    sent.send(request).unwrap();
                    let message = if case == "tool" {
                        json!({"role":"assistant","content":"ignored","tool_calls":[{"type":"function"}]})
                    } else {
                        json!({"role":"assistant","content":RESULT})
                    };
                    json!({"choices":[{"message":message,"finish_reason":"stop"}]}).to_string().into_bytes()
                })));
                let parked = path.with_extension("retired-combined-source");
                let before_send = (case == "source-changed").then(|| {
                    let (source, parked) = (path.clone(), parked.clone());
                    Box::new(move || {
                        std::fs::rename(&source, &parked).unwrap();
                        std::fs::copy(&parked, &source).unwrap();
                    }) as Box<dyn FnOnce()>
                });
                let reviewed = confirm_local_layout(owner, MenuCommand::ModelLocalCombinedLayoutAudit,
                    case != "send-cancel", before_send);
                assert_eq!(reviewed.is_some(), case != "body-cancel");
                if let Some(prompt) = &reviewed {
                    assert!(!prompt.contains("PRIVATE_LEFT") && !prompt.contains("PRIVATE_RIGHT"));
                    assert!(!prompt.contains("combined."));
                    let metadata: Value = serde_json::from_str(prompt.split_once("\n\n").unwrap().1).unwrap();
                    assert_eq!(metadata["selected_body"], "🧩");
                    assert_eq!(metadata["page_index"], 1);
                    assert_eq!(metadata["warnings"].as_array().unwrap().len(), 1);
                }
                if matches!(case, "body-cancel" | "send-cancel" | "source-changed" | "policy") {
                    assert!(matches!(observed.try_recv(), Err(mpsc::TryRecvError::Empty)));
                    assert!(LOCAL_OFFLINE_REPLY.take().is_some());
                    if case == "source-changed" {
                        assert_eq!(std::fs::read(&path).unwrap(), *original);
                        std::fs::remove_file(&path).unwrap();
                        std::fs::rename(parked, &path).unwrap();
                    }
                } else {
                    let payload: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
                    assert_eq!(payload, json!({"model":LOCAL_LAYOUT_MODEL, "stream":false, "max_tokens":2048,
                        "messages":[{"role":"user","content":reviewed.unwrap()}]}));
                    assert!(LOCAL_OFFLINE_REPLY.take().is_none());
                    if case == "selection-changed" { select(prefix); }
                    wait_for_worker(state);
                    APPROVE.set(true);
                    DIALOGS.set((0, 0));
                    SHOWN_TEXT.take();
                    let timer = unsafe { SetTimer(Some(owner), 769, 20, Some(answer_layout_dialog)) };
                    assert_ne!(timer, 0);
                    let worker = state.model_session.test_worker().unwrap().id;
                    unsafe {
                        let _ = SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
                        let _ = SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
                        let _ = KillTimer(Some(owner), timer);
                    }
                    assert_eq!(DIALOGS.get(), if case == "success" { (1, 1) } else { (0, 0) });
                    assert_eq!(SHOWN_TEXT.take().as_deref(), (case == "success").then_some(RESULT));
                    assert!(matches!(observed.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
                }
                set_institutional_policy_fixture(None);
                assert_eq!(MODEL_LAYOUT_SCANS.get(), scans + 1);
                assert_eq!(MODEL_LAYOUT_BODY_READS.get(), reads + usize::from(case != "body-cancel"));
                assert_eq!(WorkspaceStore::open(scratch.path()).unwrap().state().revision(), workspace_before);
                assert!(!state.model_session.has_request() && !state.model_session.has_review());
                assert_eq!(state.preview.borrow().document_version(), doc);
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&path).unwrap(), *original);
                eprintln!("{format:?}/local/{case}: exact dual review, no edit or repeat");
            }
            LOCAL_OFFLINE_ONLY.set(false);
            state.close_active_tab(owner);
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}

#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn g125_regular_menu_sends_only_current_table_geometry() {
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use crate::preview::agent_layout_audit::MODEL_LAYOUT_SCANS;
    use jueony_editor_native::DocumentError;
    on_test_desktop("G125LayoutAudit", |_| {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "표 점검 업무" }).unwrap()
        else { panic!("workspace") };
        let WorkspaceChange::WorkspaceCreated(other) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap()
        else { panic!("other") };
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let (sent, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));
        set_institutional_policy_fixture(None);
        let (seed, tables) = fixture::two_page_seed();
        let hwpx = fixture::narrow_one_table(&seed, 1);
        let mut author = jueony_editor_native::open();
        let version = author.open_document(&hwpx).unwrap();
        let hwp = author.encode_document(version, DocumentFormat::Hwp).unwrap();
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        store.set_chat_model(workspace, thread, store.state().revision(), Some(ModelSelection::openai(model.into()).unwrap())).unwrap();
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        for (format, ext, original) in [
            (DocumentFormat::Hwp, "hwp", hwp.as_slice()),
            (DocumentFormat::Hwpx, "hwpx", hwpx.as_slice()),
        ] {
            let path = scratch.path().join(format!("PRIVATE_G125_PATH.{ext}"));
            std::fs::write(&path, original).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            let snapshot = || {
                let preview = state.preview.borrow();
                (preview.page_with_version().unwrap().0, preview.serialize_for_page_approval_test(format))
            };
            let before = snapshot();
            let invoke = || menu(owner, MenuCommand::ModelLayoutAudit);
            invoke(); // The first page has no overflow and must never open a network dialog.
            assert!(!state.model_session.has_request());
            menu(owner, MenuCommand::NextPage);
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            listener.set_nonblocking(true).unwrap();
            let port = listener.local_addr().unwrap().port();
            OPENAI_WIRE.set(Some(port));
            let scans = MODEL_LAYOUT_SCANS.get();
            decline_network_review(owner, provider, model, invoke);
            assert_eq!(MODEL_LAYOUT_SCANS.get(), scans + 1);
            assert!(!state.model_session.has_request());
            assert_eq!(OPENAI_WIRE.take(), Some(port));
            assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);

            for case in ["approved", "display-cancelled", "page-changed", "tab-changed",
                "workspace-changed", "source-changed", "request-cancelled", "edit-tool-rejected",
                "tool-shaped-text", "duplicate-response", "overlong-response", "refusal"] {
                let calls = MODEL_LAYOUT_SCANS.get();
                let workspace_before = WorkspaceStore::open(scratch.path()).unwrap().state().revision();
                let (release, gate) = mpsc::channel();
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                let (port, wire, server) = synthetic_model_server_responding(listener,
                    vec![("200 OK", Vec::new())], false, Some(gate), false, String::new(), move |request, _| {
                        let payload: Value = serde_json::from_slice(request).unwrap();
                        let input = payload["input"].as_str().unwrap();
                        let metadata: Value = serde_json::from_str(input.split_once("\n\n").unwrap().1).unwrap();
                        let message = |part: Value| json!({"type":"message","role":"assistant","status":"completed","content":[part]});
                        let observation = || message(json!({"type":"output_text","text":warning_description(&metadata)}));
                        let output = match case {
                            "edit-tool-rejected" => json!([{"type":"function_call","name":"replace_body_text","arguments":"{}"}]),
                            "tool-shaped-text" => json!([message(json!({"type":"output_text","text":"{\"tool\":\"replace_body_text\"}"}))]),
                            "duplicate-response" => json!([observation(), observation()]),
                            "overlong-response" => json!([message(json!({"type":"output_text","text":"가".repeat(1025)}))]),
                            "refusal" => json!([message(json!({"type":"refusal","refusal":"합성 거절"}))]),
                            _ => json!([observation()]),
                        };
                        json!({"status":"completed","output":output}).to_string().into_bytes()
                    });
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, provider, Some(model), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert!(payload.get("tools").is_none());
                assert_eq!(payload["store"], false);
                let prompt = payload["input"].as_str().unwrap();
                let metadata = check_geometry_prompt(prompt, tables[1]);
                if case == "page-changed" { menu(owner, MenuCommand::PreviousPage); }
                if case == "tab-changed" { state.change_tab_during_test_prompt(owner); }
                if case == "workspace-changed" {
                    store.refresh().unwrap();
                    store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                }
                if case == "source-changed" { std::fs::write(&path, b"synthetic change").unwrap(); }
                if case == "request-cancelled" { assert!(state.model_session.cancel_request()); }
                release.send(()).unwrap();
                server.join().unwrap();
                wait_for_worker(state);
                APPROVE.set(case == "approved");
                DIALOGS.set((0, 0));
                SHOWN_TEXT.take();
                let timer = unsafe { SetTimer(Some(owner), 769, 20, Some(answer_layout_dialog)) };
                assert_ne!(timer, 0);
                let id = state.model_session.test_worker().unwrap().id;
                unsafe {
                    SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
                    SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
                    let _ = KillTimer(Some(owner), timer);
                }
                let expected = match case {
                    "approved" => (1, 1),
                    "display-cancelled" => (1, 0),
                    _ => (0, 0),
                };
                assert_eq!(DIALOGS.get(), expected);
                assert_eq!(SHOWN_TEXT.take(), (case == "approved").then(|| warning_description(&metadata)));
                assert_eq!(MODEL_LAYOUT_SCANS.get(), calls + 1, "{ext}/{case}");
                assert!(!state.model_session.has_request());
                assert!(!state.model_session.has_review());
                if case == "tab-changed" { state.change_tab_during_test_prompt(owner); }
                if case == "source-changed" { std::fs::write(&path, original).unwrap(); }
                if case == "workspace-changed" {
                    store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                } else {
                    assert_eq!(WorkspaceStore::open(scratch.path()).unwrap().state().revision(), workspace_before);
                }
                if case == "page-changed" { menu(owner, MenuCommand::NextPage); }
                assert_eq!(snapshot(), before);
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&path).unwrap(), original);
                println!("{ext}/{case}: 1 scan, 1 wire request, {} displayed, zero edit/Undo", expected.1);
            }

            use crate::model_job::{LOCAL_OFFLINE_ONLY, LOCAL_OFFLINE_REPLY};
            LOCAL_OFFLINE_ONLY.set(true);
            let policy = scratch.path().join("block-local-layout.json");
            std::fs::write(&policy, br#"{"version":1,"rules":[]}"#).unwrap();
            for case in ["decline", "policy-before-send", "policy-after-send", "page-changed",
                "structured-text", "tool", "display-cancelled", "approved"]
            {
                let scans = MODEL_LAYOUT_SCANS.get();
                let workspace_before = WorkspaceStore::open(scratch.path()).unwrap().state().revision();
                let (sent, observed) = mpsc::channel();
                LOCAL_OFFLINE_REPLY.set(Some(Box::new(move |body| {
                    let payload: Value = serde_json::from_slice(&body).unwrap();
                    let prompt = payload["messages"][0]["content"].as_str().unwrap();
                    let metadata: Value = serde_json::from_str(prompt.split_once("\n\n").unwrap().1).unwrap();
                    sent.send(body).unwrap();
                    let reply = match case {
                        "tool" => json!({"role":"assistant","content":"ignored","tool_calls":[{"type":"function"}]}),
                        "structured-text" => json!({"role":"assistant","content":"{\"tool\":\"replace_body_text\"}"}),
                        _ => json!({"role":"assistant","content":warning_description(&metadata)}),
                    };
                    json!({"choices":[{"message":reply,"finish_reason":"stop"}]}).to_string().into_bytes()
                })));
                let change_policy = {
                    let policy = policy.clone();
                    move || set_institutional_policy_fixture(Some(policy.into_os_string()))
                };
                let change_before_send = (case == "policy-before-send").then(|| {
                    Box::new(change_policy.clone()) as Box<dyn FnOnce()>
                });
                let reviewed = confirm_local_layout(owner, MenuCommand::ModelLocalLayoutAudit,
                    case != "decline", change_before_send).expect("the exact geometric prompt must be shown");
                let metadata = check_geometry_prompt(&reviewed, tables[1]);
                if matches!(case, "decline" | "policy-before-send") {
                    assert!(!state.model_session.has_request(), "{ext}/{case}");
                    assert!(matches!(observed.try_recv(), Err(mpsc::TryRecvError::Empty)));
                    assert!(LOCAL_OFFLINE_REPLY.take().is_some());
                } else {
                    let sent: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
                    assert_eq!(sent, json!({"model":LOCAL_LAYOUT_MODEL, "stream":false, "max_tokens":2048,
                        "messages":[{"role":"user","content":reviewed}]}));
                    assert!(LOCAL_OFFLINE_REPLY.take().is_none());
                    if case == "page-changed" { menu(owner, MenuCommand::PreviousPage); }
                    if case == "policy-after-send" { change_policy(); }
                    wait_for_worker(state);
                    APPROVE.set(case == "approved");
                    DIALOGS.set((0, 0));
                    SHOWN_TEXT.take();
                    let timer = unsafe { SetTimer(Some(owner), 769, 20, Some(answer_layout_dialog)) };
                    assert_ne!(timer, 0);
                    let id = state.model_session.test_worker().unwrap().id;
                    unsafe {
                        SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
                        SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
                        let _ = KillTimer(Some(owner), timer);
                    }
                    let expected = match case { "approved" => (1, 1), "display-cancelled" => (1, 0), _ => (0, 0) };
                    assert_eq!(DIALOGS.get(), expected, "{ext}/local/{case}");
                    assert_eq!(SHOWN_TEXT.take(), (case == "approved").then(|| warning_description(&metadata)));
                    if case == "page-changed" { menu(owner, MenuCommand::NextPage); }
                }
                set_institutional_policy_fixture(None);
                assert_eq!(MODEL_LAYOUT_SCANS.get(), scans + 1, "{ext}/local/{case}");
                assert_eq!(WorkspaceStore::open(scratch.path()).unwrap().state().revision(), workspace_before);
                assert_eq!(snapshot(), before);
                assert!(!state.model_session.has_request() && !state.model_session.has_review());
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&path).unwrap(), original);
                println!("{ext}/local/{case}: 1 geometric scan, exact reviewed prompt, zero edit/Undo");
            }
            LOCAL_OFFLINE_ONLY.set(false);
            state.close_active_tab(owner);
        }
        FIXTURE.take();
    });
}
