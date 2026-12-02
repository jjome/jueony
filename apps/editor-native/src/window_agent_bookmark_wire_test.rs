use super::*;
use crate::model_dialog::{confirm_model_request, chat_model_win32_test::decline_network_review};
use jueony_editor_native::model_runtime::institutional_policy::{PolicyError, check_configured_request};
use serde_json::{Value, json};
use std::path::Path;

const TOOL: &str = "add_body_bookmark";
const MODEL: &str = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
const PROMPT: &str = "현재 본문 캐럿의 점 책갈피 이름을 하나 제안하세요.";

#[derive(Debug, Eq, PartialEq)]
enum RequestError {
    Policy(PolicyError),
    Model(ModelFailure),
}

fn request_bookmark(owner: HWND, port: u16, policy: Option<&Path>) -> std::result::Result<Option<AddBookmarkCall>, RequestError> {
    let Some(approved) = confirm_model_request(owner, ProviderId::OpenAiResponses, Some(MODEL), crate::model_dialog::RequestCredential::ApiKey, Some(PROMPT))
        .expect("isolated synthetic request dialog")
    else { return Ok(None) };
    assert!(approved.replacement_key.is_none());
    let request = GenerationRequest { selection: &approved.selection, prompt: &approved.prompt, consent: Some(&approved.consent) };
    check_configured_request(policy, &request, false, false).map_err(RequestError::Policy)?;
    let key = ApiKey::new("synthetic-only".into()).unwrap();
    let name = OpenAiResponses::generate_bookmark_loopback(
        port, request, &key, &Cancellation::default(), Duration::from_secs(5),
    ).map_err(RequestError::Model)?;
    Ok(Some(AddBookmarkCall { slot: 0, name }))
}

fn tool_call(arguments: Value) -> Value {
    json!({
        "type":"function_call", "status":"completed", "name":TOOL,
        "call_id":"call_bookmark", "arguments":arguments.to_string(),
    })
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_openai_bookmark_loopback_approval() {
    on_test_desktop("OpenAiPointBookmarkWire", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let body = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: BODY_TEXT,
        }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(body, format).unwrap();
            for scenario in ["deny-send", "deny-policy", "path", "offset", "document", "field", "names", "slot",
                "multiple", "wrong-tool", "incomplete", "decline", "stale", "apply"]
            {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let version = {
                    let mut preview = state.preview.borrow_mut();
                    preview.move_horizontal(Right, false);
                    let snapshot = preview.text_snapshot().unwrap();
                    assert_eq!((snapshot.text, snapshot.anchor, snapshot.caret), (BODY_TEXT, None, AT.byte));
                    snapshot.version
                };
                let target = state.preview.borrow().capture_agent_bookmark().unwrap();
                if matches!(scenario, "deny-send" | "deny-policy") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    if scenario == "deny-send" {
                        let result = decline_network_review(owner, ProviderId::OpenAiResponses, MODEL,
                            || request_bookmark(owner, port, None));
                        assert!(result.unwrap().is_none());
                    } else {
                        let path = scratch.path().join("missing-policy.json");
                        let result = with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                            || request_bookmark(owner, port, Some(&path)));
                        assert!(matches!(result, Err(RequestError::Policy(PolicyError::Read))));
                    }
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
                let response = serde_json::to_vec(&json!({"status":status,"output":output})).unwrap();
                let (port, wire, server) = openai_server(response, false);
                let result = with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || request_bookmark(owner, port, None));
                let request: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(request["input"], PROMPT);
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
                if matches!(scenario, "decline" | "stale" | "apply") {
                    REVIEW_ACTION.set(Some((scenario != "decline", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                    assert_ne!(timer, 0);
                    state.review_agent_bookmark(owner, target, vec![result.unwrap().unwrap()]);
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert!(REVIEW_ACTION.take().is_none());
                    let [_, before, after] = OBSERVED.take().unwrap();
                    assert_eq!(before, "본문 · 구역 1 · 문단 1 · UTF-8 위치 3");
                    assert_eq!(after, format!("{before}\r\n점 책갈피 추가: {NAME}"));
                } else {
                    let expected = if scenario == "incomplete" { ModelFailure::Incomplete } else { ModelFailure::InvalidResponse };
                    assert!(matches!(result, Err(RequestError::Model(error)) if error == expected), "{ext}/{scenario}");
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
