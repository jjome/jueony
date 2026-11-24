use super::*;
use crate::model_dialog::{confirm_agent_edit, confirm_model_request, chat_model_win32_test::decline_network_review};
use jueony_editor_native::model_runtime::{
    OPENAI_BOOKMARK_MODEL as MODEL, institutional_policy::{PolicyError, check_configured_request},
};
use serde_json::{Value, json};

const TOOL: &str = "set_section_line_numbers";
const PROMPT: &str = "로컬 슬롯의 줄 번호 설정 적용을 제안하세요.";

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a043_line_numbers_winhttp() {
    on_test_desktop("OpenAiLineNumbers", |_| exercise_single_slot(false));
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a009_style_rename_winhttp() {
    on_test_desktop("OpenAiStyleRename", |_| exercise_single_slot(true));
}

fn exercise_single_slot(rename: bool) {
        let (tool, prompt) = if rename {
            ("rename_paragraph_style", "로컬 슬롯의 문단 스타일 이름 변경을 제안하세요.")
        } else {
            (TOOL, PROMPT)
        };
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        let selection = ModelSelection::openai(MODEL.into()).unwrap();
        let policy = scratch.path().join("allow-prompt.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":selection.destination(),"uploads":["prompt"],
        }]}).to_string()).unwrap();

        let dialog = || confirm_model_request(owner, ProviderId::OpenAiResponses, Some(MODEL), true, Some(prompt)).unwrap();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        assert!(decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, dialog).is_none());
        let approved = with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, dialog).unwrap();
        assert!(approved.replacement_key.is_none());
        let request = || GenerationRequest { selection: &approved.selection, prompt: &approved.prompt, consent: Some(&approved.consent) };
        let key = ApiKey::new("synthetic-only".into()).unwrap();
        let send = |port, policy: &std::path::Path| {
            let authorized = request();
            check_configured_request(Some(policy), &authorized, false, false)?;
            let generate = if rename { OpenAiResponses::generate_style_rename_loopback }
                else { OpenAiResponses::generate_line_numbers_loopback };
            Ok::<_, PolicyError>(generate(port, authorized, &key, &Cancellation::default(), Duration::from_secs(5)))
        };
        assert_eq!(send(listener.local_addr().unwrap().port(), &scratch.path().join("missing.json")),
            Err(PolicyError::Read));
        assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);

        let exchange = |arguments: Value, duplicate: bool| {
            let call = json!({"type":"function_call","status":"completed","call_id":"local_slot","name":tool,
                "arguments":arguments.to_string()});
            let output = if duplicate { vec![call.clone(), call] } else { vec![call] };
            let response = json!({"status":"completed","output":output}).to_string();
            let (port, wire, server) = openai_server(response.into_bytes(), false);
            let result = send(port, &policy).unwrap();
            let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            server.join().unwrap();
            assert_eq!(payload["input"], prompt);
            assert_eq!(payload["tool_choice"], json!({"type":"function","name":tool}));
            assert_eq!(payload["tools"].as_array().unwrap().len(), 1);
            assert_eq!(payload["tools"][0]["parameters"], json!({
                "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                "required":["slot"],"additionalProperties":false,
            }));
            assert_eq!(payload["tools"][0]["strict"], true);
            assert_eq!(payload["parallel_tool_calls"], false);
            result
        };
        for args in [json!({"slot":1}), json!({"slot":"0"}), json!({"slot":0,"section":1}),
            json!({"slot":0,"start":99}), json!({"slot":0,"document":"other.hwpx"})]
        {
            assert_eq!(exchange(args, false), Err(ModelFailure::InvalidResponse));
        }
        assert_eq!(exchange(json!({"slot":0}), true), Err(ModelFailure::InvalidResponse));
        if rename {
            for args in [json!({"slot":0,"name":"모델 지정"}), json!({"slot":0,"style_id":2})] {
                assert_eq!(exchange(args, false), Err(ModelFailure::InvalidResponse));
            }
            crate::agent_review::exercise_style_rename(Some(owner), || exchange(json!({"slot":0}), false).unwrap());
            return;
        }
        crate::agent_review::exercise_line_number_wire_with(
            || exchange(json!({"slot":0}), false).unwrap(),
            |review, accept| {
                REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                let accepted = confirm_agent_edit(owner, &review.before, &review.after).unwrap();
                unsafe { let _ = KillTimer(Some(owner), timer); }
                let [_, before, after] = OBSERVED.take().unwrap();
                assert_eq!(before, review.before);
                assert_eq!(after, review.after);
                accepted
            },
        );
}
