use super::*;
use crate::model_dialog::{confirm_model_request, chat_model_win32_test::decline_network_review};
use jueony_editor_native::model_runtime::{
    OPENAI_BOOKMARK_MODEL as MODEL, institutional_policy::{PolicyError, check_configured_request},
};
use serde_json::{Value, json};
use std::path::Path;

const TOOL: &str = "delete_body_bookmark";
const PROMPT: &str = "현재 본문 캐럿의 점 책갈피 하나를 삭제하는 도구를 제안하세요.";

#[derive(Debug)]
enum RequestError {
    Policy(PolicyError),
    Model(ModelFailure),
}

fn send(owner: HWND, port: u16, policy: &Path) -> std::result::Result<bool, RequestError> {
    let Some(approved) = confirm_model_request(owner, ProviderId::OpenAiResponses, Some(MODEL), true, Some(PROMPT)).unwrap()
    else { return Ok(false) };
    assert!(approved.replacement_key.is_none());
    let request = GenerationRequest { selection: &approved.selection, prompt: &approved.prompt, consent: Some(&approved.consent) };
    check_configured_request(Some(policy), &request, false, false).map_err(RequestError::Policy)?;
    let key = ApiKey::new("synthetic-only".into()).unwrap();
    OpenAiResponses::generate_bookmark_delete_loopback(port, request, &key, &Cancellation::default(), Duration::from_secs(5))
        .map_err(RequestError::Model)?;
    Ok(true)
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_openai_bookmark_delete_loopback() {
    on_test_desktop("OpenAiBookmarkDeleteWire", |_| {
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
        let split = editor.split_paragraph(body, TextPosition { paragraph: BODY, byte: BODY_TEXT.len() }).unwrap();
        let body = editor.replace_text(ReplaceText {
            version: split.version, range: TextRange { paragraph: NEXT, bytes: 0..0 }, replacement: NEXT_TEXT,
        }).unwrap();
        let first = editor.add_body_bookmark(body, AT, NAME).unwrap();
        let doc = editor.add_body_bookmark(first.version, OTHER_AT, OTHER_NAME).unwrap();
        let policy = scratch.path().join("allow-prompt.json");
        let selection = ModelSelection::openai(MODEL.into()).unwrap();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":selection.destination(),"uploads":["prompt"],
        }]}).to_string()).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(doc.version, format).unwrap();
            let mut reopener = jueony_editor_native::open();
            let baseline = reopener.open_document(&original).unwrap();
            let bookmarks = reopener.body_bookmarks(baseline).unwrap();
            for scenario in ["deny-send", "policy", "name", "address", "document", "slot", "multiple", "wrong-tool",
                "decline", "stale", "apply"]
            {
                let file = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&file, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                assert!(state.preview.borrow().capture_agent_bookmark_delete().is_err());
                state.preview.borrow_mut().return_from_story(AT);
                let (version, previous) = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap();
                assert_eq!(previous, bookmarks[0]);
                let target = state.preview.borrow().capture_agent_bookmark_delete().unwrap();
                if matches!(scenario, "deny-send" | "policy") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    if scenario == "deny-send" {
                        assert!(!decline_network_review(owner, ProviderId::OpenAiResponses, MODEL,
                            || send(owner, port, &policy)).unwrap());
                    } else {
                        let missing = scratch.path().join("missing.json");
                        assert!(matches!(with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                            || send(owner, port, &missing)), Err(RequestError::Policy(PolicyError::Read))));
                    }
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert!(state.preview.borrow().is_current_version(version));
                    assert_eq!(std::fs::read(&file).unwrap(), original);
                    continue;
                }
                let mut args = json!({"slot":0});
                match scenario {
                    "name" => args["name"] = json!(OTHER_NAME),
                    "address" => args["address"] = json!({"paragraph":1,"control":0}),
                    "document" => args["document"] = json!("other"),
                    "slot" => args["slot"] = json!(1),
                    _ => {}
                }
                let call = json!({"type":"function_call","status":"completed","call_id":"call_delete",
                    "name": if scenario == "wrong-tool" { "rename_body_bookmark" } else { TOOL },
                    "arguments":args.to_string()});
                let output = if scenario == "multiple" { vec![call.clone(), call] } else { vec![call] };
                let (port, wire, server) = openai_server(serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap(), false);
                let result = with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || send(owner, port, &policy));
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], PROMPT);
                assert_eq!(payload["model"], MODEL);
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":TOOL}));
                assert_eq!(payload["tools"].as_array().unwrap().len(), 1);
                assert_eq!(payload["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false,
                }));
                if matches!(scenario, "decline" | "stale" | "apply") {
                    assert!(result.unwrap());
                    REVIEW_ACTION.set(Some((scenario != "decline", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                    assert_ne!(timer, 0);
                    state.review_agent_bookmark_delete(owner, target, vec![DeleteBookmarkCall { slot: 0 }]);
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert!(REVIEW_ACTION.take().is_none());
                    let [_, before, after] = OBSERVED.take().unwrap();
                    let position = "본문 · 구역 1 · 문단 1 · UTF-8 위치 3";
                    assert_eq!(before, format!("{position}\r\n기존 점 책갈피: {NAME}"));
                    assert_eq!(after, format!("{position}\r\n점 책갈피 삭제: {NAME}"));
                } else {
                    assert!(matches!(result, Err(RequestError::Model(ModelFailure::InvalidResponse))));
                }
                assert!(state.preview.borrow().is_current_version(version));
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, matches!(scenario, "stale" | "apply"));
                if scenario == "stale" { state.preview.borrow_mut().return_from_story(OTHER_AT); }
                if queued { unsafe { DispatchMessageW(&msg); } }
                assert!(!state.model_session.has_review());
                assert_eq!(std::fs::read(&file).unwrap(), original);
                if scenario == "apply" {
                    assert!(state.preview.borrow().body_bookmark_at_caret().unwrap().is_none());
                    menu(owner, MenuCommand::Save);
                    let saved = reopener.open_document(&std::fs::read(&file).unwrap()).unwrap();
                    assert_eq!(reopener.body_bookmarks(saved).unwrap(), bookmarks[1..]);
                    assert_eq!(reopener.paragraph(saved, BODY).unwrap(), BODY_TEXT);
                    assert_eq!(reopener.paragraph(saved, NEXT).unwrap(), NEXT_TEXT);
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1, previous);
                } else {
                    assert!(state.preview.borrow().is_current_version(version));
                }
                println!("{ext}/{scenario}: verified");
            }
        }
        FIXTURE.take();
    });
}
