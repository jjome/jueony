use super::*;
use crate::model_dialog::{confirm_model_request, chat_model_win32_test::decline_network_review};
use jueony_editor_native::model_runtime::{
    OPENAI_BOOKMARK_MODEL as MODEL, institutional_policy::{PolicyError, check_configured_request},
};
use serde_json::{Value, json};
use std::path::Path;

const TOOL: &str = "rename_body_bookmark";
const PROMPT: &str = "현재 점 책갈피의 새 이름 하나를 제안하세요.";

#[derive(Debug)]
enum RequestError {
    Policy(PolicyError),
    Model(ModelFailure),
}

fn send(owner: HWND, port: u16, policy: Option<&Path>) -> std::result::Result<Option<String>, RequestError> {
    let Some(approved) = confirm_model_request(owner, ProviderId::OpenAiResponses, Some(MODEL), true, Some(PROMPT)).unwrap()
    else { return Ok(None) };
    assert!(approved.replacement_key.is_none());
    let request = GenerationRequest { selection: &approved.selection, prompt: &approved.prompt, consent: Some(&approved.consent) };
    check_configured_request(policy, &request, false, false).map_err(RequestError::Policy)?;
    let key = ApiKey::new("synthetic-only".into()).unwrap();
    OpenAiResponses::generate_bookmark_rename_loopback(port, request, &key, &Cancellation::default(), Duration::from_secs(5))
        .map(Some).map_err(RequestError::Model)
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_openai_bookmark_rename_loopback() {
    on_test_desktop("OpenAiBookmarkRenameWire", |_| {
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
        let next = Paragraph { section: 0, index: 1 };
        let body = editor.replace_text(ReplaceText {
            version: split.version, range: TextRange { paragraph: next, bytes: 0..0 }, replacement: "별도 문단",
        }).unwrap();
        let first = editor.add_body_bookmark(body, AT, NAME).unwrap();
        let doc = editor.add_body_bookmark(first.version, TextPosition { paragraph: next, byte: 0 }, OTHER).unwrap();
        let policy = scratch.path().join("allow-prompt.json");
        let selection = ModelSelection::openai(MODEL.into()).unwrap();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":selection.destination(),"uploads":["prompt"]
        }]}).to_string()).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(doc.version, format).unwrap();
            for scenario in ["deny-send", "policy", "old-name", "address", "slot", "names", "multiple", "wrong-tool",
                "duplicate", "decline", "stale", "apply"]
            {
                let file = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&file, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                state.preview.borrow_mut().move_horizontal(Right, false);
                let (version, original_mark) = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap();
                assert_eq!((original_mark.position, original_mark.name.as_str()), (AT, NAME));
                let target = state.preview.borrow().capture_agent_bookmark_rename().unwrap();
                if matches!(scenario, "deny-send" | "policy") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    if scenario == "deny-send" {
                        assert!(decline_network_review(owner, ProviderId::OpenAiResponses, MODEL,
                            || send(owner, port, None)).unwrap().is_none());
                    } else {
                        let missing = scratch.path().join("missing-policy.json");
                        assert!(matches!(with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                            || send(owner, port, Some(&missing))), Err(RequestError::Policy(PolicyError::Read))));
                    }
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert!(state.preview.borrow().is_current_version(version));
                    assert_eq!(std::fs::read(&file).unwrap(), original);
                    continue;
                }
                let mut args = json!({"slot":0, "name": if scenario == "duplicate" { OTHER } else { NEW }});
                match scenario {
                    "old-name" => args["oldName"] = json!(NAME),
                    "address" => args["address"] = json!({"paragraph":1,"control":0}),
                    "slot" => args["slot"] = json!(1),
                    "names" => args["name"] = json!([NEW, OTHER]),
                    _ => {}
                }
                let call = json!({"type":"function_call","status":"completed","call_id":"call_rename",
                    "name": if scenario == "wrong-tool" { "add_body_bookmark" } else { TOOL },
                    "arguments":args.to_string()});
                let output = if scenario == "multiple" { vec![call.clone(), call] } else { vec![call] };
                let (port, wire, server) = openai_server(serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap(), false);
                let configured_policy = (scenario == "apply").then_some(policy.as_path());
                let result = with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || send(owner, port, configured_policy));
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], PROMPT);
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":TOOL}));
                assert_eq!(payload["tools"].as_array().unwrap().len(), 1);
                assert_eq!(payload["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]},"name":{"type":"string"}},
                    "required":["slot","name"],"additionalProperties":false,
                }));
                if matches!(scenario, "old-name" | "address" | "slot" | "names" | "multiple" | "wrong-tool") {
                    assert!(matches!(result, Err(RequestError::Model(ModelFailure::InvalidResponse))));
                } else {
                    let visible = scenario != "duplicate";
                    REVIEW_ACTION.set(Some((visible && scenario != "decline", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                    assert_ne!(timer, 0);
                    state.review_agent_bookmark_rename(owner, target, vec![RenameBookmarkCall { slot: 0, name: result.unwrap().unwrap() }]);
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert_eq!(REVIEW_ACTION.take().is_none(), visible);
                    if visible {
                        let [_, before, after] = OBSERVED.take().unwrap();
                        assert!(before.ends_with(&format!("기존 점 책갈피: {NAME}")));
                        assert!(after.ends_with(&format!("점 책갈피 이름 변경: {NEW}")));
                    }
                }
                assert!(state.preview.borrow().is_current_version(version));
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, matches!(scenario, "stale" | "apply"));
                if scenario == "stale" { state.preview.borrow_mut().move_horizontal(Left, false); }
                if queued { unsafe { DispatchMessageW(&msg); } }
                assert_eq!(std::fs::read(&file).unwrap(), original);
                if scenario == "apply" {
                    let (_, renamed) = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap();
                    assert_eq!((renamed.address, renamed.position, renamed.name.as_str()), (original_mark.address, AT, NEW));
                    menu(owner, MenuCommand::Save);
                    let mut saved = jueony_editor_native::open();
                    let saved_version = saved.open_document(&std::fs::read(&file).unwrap()).unwrap();
                    assert_eq!(saved.body_bookmarks(saved_version).unwrap()[0], renamed);
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1, original_mark);
                } else {
                    assert!(state.preview.borrow().is_current_version(version));
                }
                assert!(!state.model_session.has_review());
                println!("{ext}/{scenario}: verified");
            }
        }
        FIXTURE.take();
    });
}
