use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::{
    OPENAI_BOOKMARK_MODEL as MODEL, institutional_policy::PolicyError,
};
use serde_json::{Value, json};
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;

const TOOL: &str = "rename_body_bookmark";
const PROMPT: &str = "현재 점 책갈피의 새 이름 하나를 제안하세요.";

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_openai_bookmark_rename_release_menu() {
    on_test_desktop("OpenAiBookmarkRenameWire", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.last_provider.set(ProviderId::OpenAiResponses);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: MODEL.into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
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
            for scenario in ["no-bookmark", "range", "other-provider", "other-model", "deny-send", "policy",
                "old-name", "address", "slot", "names", "multiple", "wrong-tool", "duplicate", "decline", "stale", "apply"]
            {
                let file = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&file, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                if scenario == "no-bookmark" {
                    menu(owner, MenuCommand::ModelBookmarkRename);
                    assert_eq!(state.preview.borrow().notice(), Some(AgentEditError::InvalidRange.to_string().as_str()));
                    assert!(!state.model_session.has_request());
                    continue;
                }
                state.preview.borrow_mut().move_horizontal(Right, false);
                let (version, original_mark) = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap();
                assert_eq!((original_mark.position, original_mark.name.as_str()), (AT, NAME));
                if matches!(scenario, "range" | "other-provider" | "other-model") {
                    let expected = match scenario {
                        "range" => {
                            state.preview.borrow_mut().move_horizontal(Right, true);
                            AgentEditError::InvalidRange.to_string()
                        }
                        "other-provider" => {
                            state.last_provider.set(ProviderId::GeminiGenerateContent);
                            "점 책갈피 이름 변경 제안에는 OpenAI 모델을 선택하세요.".into()
                        }
                        _ => {
                            state.model_preferences.borrow_mut()[0].model = "unsupported-model".into();
                            "점 책갈피 이름 변경 제안에는 OpenAI gpt-4.1-mini 설정이 필요합니다.".into()
                        }
                    };
                    menu(owner, MenuCommand::ModelBookmarkRename);
                    assert_eq!(state.preview.borrow().notice(), Some(expected.as_str()));
                    assert!(!state.model_session.has_request());
                    assert!(state.preview.borrow().is_current_version(version));
                    state.last_provider.set(ProviderId::OpenAiResponses);
                    state.model_preferences.borrow_mut()[0].model = MODEL.into();
                    continue;
                }
                if matches!(scenario, "deny-send" | "policy") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    if scenario == "deny-send" {
                        decline_network_review(owner, ProviderId::OpenAiResponses, MODEL,
                            || menu(owner, MenuCommand::ModelBookmarkRename));
                    } else {
                        let missing = scratch.path().join("missing-policy.json");
                        set_institutional_policy_fixture(Some(missing.into_os_string()));
                        with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                            || menu(owner, MenuCommand::ModelBookmarkRename));
                        assert_eq!(state.preview.borrow().notice(), Some(PolicyError::Read.to_string().as_str()));
                        set_institutional_policy_fixture(None);
                    }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(!state.model_session.has_request());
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
                set_institutional_policy_fixture((scenario == "apply").then(|| policy.clone().into_os_string()));
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || menu(owner, MenuCommand::ModelBookmarkRename));
                set_institutional_policy_fixture(None);
                assert!(state.model_session.has_request());
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], PROMPT);
                assert_eq!(payload["model"], MODEL);
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":TOOL}));
                assert_eq!(payload["tools"].as_array().unwrap().len(), 1);
                assert_eq!(payload["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]},"name":{"type":"string"}},
                    "required":["slot","name"],"additionalProperties":false,
                }));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if matches!(scenario, "old-name" | "address" | "slot" | "names" | "multiple" | "wrong-tool") {
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                } else {
                    let visible = scenario != "duplicate";
                    REVIEW_ACTION.set(Some((visible && scenario != "decline", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                    assert_ne!(timer, 0);
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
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
                assert!(!state.model_session.has_request());
                println!("{ext}/{scenario}: verified");
            }
        }
        FIXTURE.take();
    });
}
