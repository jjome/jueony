use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use jueony_editor_native::model_runtime::institutional_policy::PolicyError;
use serde_json::{Value, json};
use super::super::window_institution_policy_test::set_institutional_policy_fixture;

const PROMPT: &str = "현재 본문 캐럿의 점 책갈피 이름을 하나 제안하세요.";
const TOOL: &str = "add_body_bookmark";

fn tool_call(arguments: Value) -> Value {
    json!({
        "type":"function_call", "status":"completed", "name":TOOL,
        "id":"fc_synthetic", "call_id":"call_bookmark", "arguments":arguments.to_string(),
    })
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_openai_bookmark_release_menu() {
    on_test_desktop("OpenAiPointBookmarkWire", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.last_provider.set(ProviderId::OpenAiResponses);
        state.model_preferences.borrow_mut().push(ModelPreferences { provider: ProviderId::OpenAiResponses, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()) });
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let body = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: BODY_TEXT,
        }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(body, format).unwrap();
            let mut protected_editor = jueony_editor_native::open();
            let version = protected_editor.open_document(&original).unwrap();
            let split = protected_editor.split_paragraph(version, TextPosition { paragraph: BODY, byte: BODY_TEXT.len() }).unwrap();
            let table = protected_editor.insert_table(split.version, TextPosition {
                paragraph: Paragraph { section: 0, index: 1 }, byte: 0,
            }, 2, 2).unwrap();
            let protected = protected_editor.encode_document(table, format).unwrap();
            for scenario in ["other-provider", "other-model", "protected", "range", "no-port", "deny-send", "deny-policy", "path", "offset", "document",
                "field", "names", "slot", "multiple", "wrong-tool", "incomplete", "decline", "stale-reply", "stale", "apply"]
            {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                let source = if scenario == "protected" { &protected } else { &original };
                std::fs::write(&path, source).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let version = {
                    let mut preview = state.preview.borrow_mut();
                    preview.move_horizontal(Right, false);
                    let snapshot = preview.text_snapshot().unwrap();
                    assert_eq!((snapshot.text, snapshot.anchor, snapshot.caret), (BODY_TEXT, None, AT.byte));
                    snapshot.version
                };
                if matches!(scenario, "other-provider" | "other-model" | "protected") {
                    if scenario == "other-provider" {
                        state.last_provider.set(ProviderId::GeminiGenerateContent);
                    }
                    if scenario == "other-model" {
                        state.model_preferences.borrow_mut()[0].model = "unsupported-model".into();
                    }
                    menu(owner, MenuCommand::ModelBookmark);
                    let expected = match scenario {
                        "other-provider" => "점 책갈피 제안에는 OpenAI 모델을 선택하세요.".to_owned(),
                        "other-model" => "점 책갈피 제안에는 OpenAI gpt-4.1-mini 설정이 필요합니다.".to_owned(),
                        _ => AgentEditError::ProtectedRange.to_string(),
                    };
                    assert_eq!(state.preview.borrow().notice(), Some(expected.as_str()));
                    assert!(!state.model_session.has_request());
                    assert!(state.preview.borrow().is_current_version(version));
                    assert_eq!(std::fs::read(&path).unwrap(), *source);
                    state.last_provider.set(ProviderId::OpenAiResponses);
                    state.model_preferences.borrow_mut()[0].model = MODEL.into();
                    continue;
                }
                if scenario == "range" {
                    state.preview.borrow_mut().move_horizontal(Right, true);
                    menu(owner, MenuCommand::ModelBookmark);
                    assert_eq!(state.preview.borrow().notice(), Some(AgentEditError::InvalidRange.to_string().as_str()));
                    assert!(!state.model_session.has_request());
                    continue;
                }
                if scenario == "no-port" {
                    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                        || menu(owner, MenuCommand::ModelBookmark));
                    assert_eq!(state.preview.borrow().notice(), Some("AI 요청 작업을 시작할 수 없습니다."));
                    assert!(!state.model_session.has_request());
                    assert_eq!(std::fs::read(&path).unwrap(), original);
                    continue;
                }
                if matches!(scenario, "deny-send" | "deny-policy") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    if scenario == "deny-send" {
                        decline_network_review(owner, ProviderId::OpenAiResponses, MODEL,
                            || menu(owner, MenuCommand::ModelBookmark));
                    } else {
                        let path = scratch.path().join("missing-policy.json");
                        set_institutional_policy_fixture(Some(path.into_os_string()));
                        with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                            || menu(owner, MenuCommand::ModelBookmark));
                        assert_eq!(state.preview.borrow().notice(), Some(PolicyError::Read.to_string().as_str()));
                        set_institutional_policy_fixture(None);
                    }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(!state.model_session.has_request());
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert!(state.preview.borrow().is_current_version(version));
                    assert_eq!(std::fs::read(&path).unwrap(), original);
                    continue;
                }
                let mut args = json!({"slot":0,"name":NAME});
                match scenario {
                    "path" => args["path"] = json!("untrusted"),
                    "offset" => args["offset"] = json!(3),
                    "document" => args["document"] = json!("other"),
                    "field" => args["extra"] = json!(true),
                    "names" => args["name"] = json!([NAME, "둘째"]),
                    "slot" => args["slot"] = json!(1),
                    _ => {}
                }
                let mut call = tool_call(args);
                if scenario == "wrong-tool" {
                    call["name"] = json!(REPLACE_BODY_TOOL);
                }
                let output = if scenario == "multiple" { vec![call.clone(), call] } else { vec![call] };
                let status = if scenario == "incomplete" { "incomplete" } else { "completed" };
                let response = serde_json::to_vec(&json!({"id":"resp_synthetic","object":"response","status":status,"output":output})).unwrap();
                let (port, wire, server) = openai_server(response, false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || menu(owner, MenuCommand::ModelBookmark));
                assert!(state.model_session.has_request());
                let request: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(request["input"], PROMPT);
                assert_eq!(request["model"], MODEL);
                assert_eq!(request["tool_choice"], json!({"type":"function","name":TOOL}));
                let tools = request["tools"].as_array().unwrap();
                assert_eq!(tools.len(), 1);
                assert_eq!(tools[0]["name"], TOOL);
                assert_eq!(tools[0]["strict"], true);
                assert_eq!(tools[0]["parameters"], json!({
                    "type":"object", "properties":{"slot":{"type":"integer","enum":[0]}, "name":{"type":"string"}},
                    "required":["slot","name"], "additionalProperties":false,
                }));
                for flag in ["parallel_tool_calls", "store", "stream"] {
                    assert_eq!(request[flag], false);
                }
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if matches!(scenario, "decline" | "stale" | "apply") {
                    REVIEW_ACTION.set(Some((scenario != "decline", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                    assert_ne!(timer, 0);
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert!(REVIEW_ACTION.take().is_none());
                    let [_, before, after] = OBSERVED.take().unwrap();
                    assert_eq!(before, "본문 · 구역 1 · 문단 1 · UTF-8 위치 3");
                    assert_eq!(after, format!("{before}\r\n점 책갈피 추가: {NAME}"));
                } else if scenario == "stale-reply" {
                    state.preview.borrow_mut().move_horizontal(Left, false);
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    assert_eq!(state.preview.borrow().notice(), Some(AgentEditError::OutsideScope.to_string().as_str()));
                } else {
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    let expected = if scenario == "incomplete" { ModelFailure::Incomplete } else { ModelFailure::InvalidResponse };
                    assert_eq!(state.preview.borrow().notice(), Some(expected.to_string().as_str()), "{ext}/{scenario}");
                }
                assert!(state.preview.borrow().is_current_version(version));
                let mut msg = MSG::default();
                let queued = unsafe {
                    PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                }.as_bool();
                assert_eq!(queued, matches!(scenario, "stale" | "apply"));
                if scenario == "stale" {
                    state.preview.borrow_mut().move_horizontal(Left, false);
                }
                if queued {
                    unsafe { DispatchMessageW(&msg); }
                }
                assert!(!state.model_session.has_review());
                assert!(!state.model_session.has_request());
                assert_eq!(state.last_provider.get(), ProviderId::OpenAiResponses);
                assert_eq!(state.model_preferences.borrow().len(), 1);
                assert_eq!(std::fs::read(&path).unwrap(), original);
                if scenario == "apply" {
                    let (_, bookmark) = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap();
                    assert_eq!((bookmark.name.as_str(), bookmark.position), (NAME, AT));
                    menu(owner, MenuCommand::Save);
                    let mut saved = jueony_editor_native::open();
                    let version = saved.open_document(&std::fs::read(&path).unwrap()).unwrap();
                    assert_eq!(saved.body_bookmarks(version).unwrap(), [bookmark]);
                    assert_eq!(saved.paragraph(version, BODY).unwrap(), BODY_TEXT);
                    menu(owner, MenuCommand::Undo);
                    assert!(state.preview.borrow().body_bookmark_at_caret().unwrap().is_none());
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, BODY_TEXT);
                    let undone = state.preview.borrow().text_snapshot().unwrap().version;
                    menu(owner, MenuCommand::Undo);
                    assert!(state.preview.borrow().is_current_version(undone));
                    menu(owner, MenuCommand::Save);
                    let version = saved.open_document(&std::fs::read(&path).unwrap()).unwrap();
                    assert!(saved.body_bookmarks(version).unwrap().is_empty());
                } else {
                    assert!(state.preview.borrow().is_current_version(version));
                }
                println!("{ext}/{scenario}: verified");
            }
        }
        FIXTURE.take();
    });
}
