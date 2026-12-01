use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::{
    OPENAI_BOOKMARK_MODEL as MODEL, institutional_policy::PolicyError,
};
use serde_json::{Value, json};
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;

const TOOL: &str = "delete_body_bookmark";
const PROMPT: &str = "현재 본문 캐럿의 점 책갈피 하나를 삭제하는 도구를 제안하세요.";

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_openai_bookmark_delete_release_menu() {
    on_test_desktop("OpenAiBookmarkDeleteWire", |_| {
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
            for scenario in ["no-bookmark", "range", "other-provider", "other-model", "deny-send", "policy",
                "name", "address", "document", "path", "slot", "multiple", "wrong-tool",
                "decline", "stale", "stale-tab", "apply"]
            {
                let file = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&file, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                assert!(state.preview.borrow().capture_agent_bookmark_delete().is_err());
                if scenario == "no-bookmark" {
                    menu(owner, MenuCommand::ModelBookmarkDelete);
                    assert_eq!(state.preview.borrow().notice(), Some(AgentEditError::InvalidRange.to_string().as_str()));
                    assert!(!state.model_session.has_request());
                    continue;
                }
                state.preview.borrow_mut().return_from_story(AT);
                let (version, previous) = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap();
                assert_eq!(previous, bookmarks[0]);
                if matches!(scenario, "range" | "other-provider" | "other-model") {
                    let expected = match scenario {
                        "range" => {
                            state.preview.borrow_mut().move_horizontal(Right, true);
                            AgentEditError::InvalidRange.to_string()
                        }
                        "other-provider" => {
                            state.last_provider.set(ProviderId::GeminiGenerateContent);
                            "점 책갈피 삭제 제안에는 OpenAI 모델을 선택하세요.".into()
                        }
                        _ => {
                            state.model_preferences.borrow_mut()[0].model = "unsupported-model".into();
                            "점 책갈피 삭제 제안에는 OpenAI gpt-4.1-mini 설정이 필요합니다.".into()
                        }
                    };
                    menu(owner, MenuCommand::ModelBookmarkDelete);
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
                            || menu(owner, MenuCommand::ModelBookmarkDelete));
                    } else {
                        let missing = scratch.path().join("missing.json");
                        set_institutional_policy_fixture(Some(missing.into_os_string()));
                        with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                            || menu(owner, MenuCommand::ModelBookmarkDelete));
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
                let mut args = json!({"slot":0});
                match scenario {
                    "name" => args["name"] = json!(OTHER_NAME),
                    "address" => args["address"] = json!({"paragraph":1,"control":0}),
                    "document" => args["document"] = json!("other"),
                    "path" => args["path"] = json!("other-document"),
                    "slot" => args["slot"] = json!(1),
                    _ => {}
                }
                let call = json!({"type":"function_call","status":"completed","call_id":"call_delete",
                    "name": if scenario == "wrong-tool" { "rename_body_bookmark" } else { TOOL },
                    "arguments":args.to_string()});
                let output = if scenario == "multiple" { vec![call.clone(), call] } else { vec![call] };
                let (port, wire, server) = openai_server(serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap(), false);
                set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || menu(owner, MenuCommand::ModelBookmarkDelete));
                set_institutional_policy_fixture(None);
                assert!(state.model_session.has_request());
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
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if matches!(scenario, "decline" | "stale" | "stale-tab" | "apply") {
                    REVIEW_ACTION.set(Some((scenario != "decline", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                    assert_ne!(timer, 0);
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert!(REVIEW_ACTION.take().is_none());
                    let [_, before, after] = OBSERVED.take().unwrap();
                    let position = "본문 · 구역 1 · 문단 1 · UTF-8 위치 3";
                    assert_eq!(before, format!("{position}\r\n기존 점 책갈피: {NAME}"));
                    assert_eq!(after, format!("{position}\r\n점 책갈피 삭제: {NAME}"));
                } else {
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                }
                assert!(state.preview.borrow().is_current_version(version));
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, matches!(scenario, "stale" | "stale-tab" | "apply"));
                if scenario == "stale" { state.preview.borrow_mut().return_from_story(OTHER_AT); }
                if scenario == "stale-tab" {
                    let other = scratch.path().join(format!("other.{ext}"));
                    std::fs::write(&other, &original).unwrap();
                    assert!(state.create_document_tab(owner, Some(other.clone())));
                    state.preview.borrow_mut().return_from_story(AT);
                    unsafe { DispatchMessageW(&msg); }
                    assert_eq!(state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1, previous);
                    assert_eq!(std::fs::read(other).unwrap(), original);
                    state.cycle_document_tab(owner, true);
                }
                if queued && scenario != "stale-tab" { unsafe { DispatchMessageW(&msg); } }
                assert!(!state.model_session.has_review());
                assert!(!state.model_session.has_request());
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
                    menu(owner, MenuCommand::Save);
                    let undone = reopener.open_document(&std::fs::read(&file).unwrap()).unwrap();
                    assert_eq!(reopener.body_bookmarks(undone).unwrap(), bookmarks);
                } else {
                    assert!(state.preview.borrow().is_current_version(version));
                }
                println!("{ext}/{scenario}: verified");
            }
        }
        FIXTURE.take();
    });
}
