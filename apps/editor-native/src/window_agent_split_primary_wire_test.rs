use super::*;
use crate::agent_review::{AgentEditError, SplitPrimaryCall, split_primary_fixture};
use crate::model_dialog::{confirm_model_request, chat_model_win32_test::decline_network_review};
use crate::window::window_tabs_test::click_table_cell;
use jueony_editor_native::{
    CellParagraph,
    model_runtime::{OPENAI_BOOKMARK_MODEL as MODEL, institutional_policy::{PolicyError, check_configured_request}},
};
use serde_json::{Value, json};
use std::path::Path;

const TOOL: &str = "split_primary_merged_cell";
const PROMPT: &str = "현재 선택한 가로 병합 주 셀의 분할을 제안하세요.";

fn request_dialog(owner: HWND) -> Option<ApprovedModelRequest> {
    confirm_model_request(owner, ProviderId::OpenAiResponses, Some(MODEL), true, Some(PROMPT)).unwrap()
}

fn generation(approved: &ApprovedModelRequest) -> GenerationRequest<'_> {
    GenerationRequest { selection: &approved.selection, prompt: &approved.prompt, consent: Some(&approved.consent) }
}

#[derive(Debug, PartialEq)]
enum SplitRequestError {
    Policy(PolicyError),
    Model(ModelFailure),
}

fn send(port: u16, approved: &ApprovedModelRequest, policy: Option<&Path>) -> std::result::Result<(), SplitRequestError> {
    assert!(approved.replacement_key.is_none());
    let request = generation(approved);
    check_configured_request(policy, &request, false, false).map_err(SplitRequestError::Policy)?;
    let key = ApiKey::new("synthetic-only".into()).unwrap();
    OpenAiResponses::generate_split_primary_loopback(port, request, &key,
        &Cancellation::default(), Duration::from_secs(5)).map_err(SplitRequestError::Model)
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_openai_split_primary_loopback_approval() {
    on_test_desktop("OpenAiSplitPrimaryWire", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let (source, merged, primary) = split_primary_fixture();
        let policy = scratch.path().join("allow-prompt.json");
        let selection = ModelSelection::openai(MODEL.into()).unwrap();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":selection.destination(),"uploads":["prompt"]
        }]}).to_string()).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = source.encode_document(merged, format).unwrap();
            for scenario in ["deny-send", "deny-policy", "model", "address", "coordinate", "slot", "format",
                "duplicate", "decline", "delayed-edit", "apply"]
            {
                let file = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&file, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                click_table_cell(&window, 1, 0, false);
                assert!(state.preview.borrow().capture_agent_split_primary().is_err());
                click_table_cell(&window, 0, 0, true);
                let stamp = || state.preview.borrow().page_with_version().unwrap().0;
                let before = stamp();
                let target = state.preview.borrow().capture_agent_split_primary().unwrap();
                if matches!(scenario, "deny-send" | "deny-policy" | "model") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    if scenario == "deny-send" {
                        assert!(decline_network_review(owner, ProviderId::OpenAiResponses, MODEL,
                            || request_dialog(owner)).is_none());
                    } else {
                        let chosen = (scenario == "model").then_some("unsupported-model");
                        let approved = with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), chosen, None,
                            || request_dialog(owner)).unwrap();
                        if scenario == "model" {
                            assert_eq!(send(listener.local_addr().unwrap().port(), &approved, None),
                                Err(SplitRequestError::Model(ModelFailure::InvalidModel)));
                        } else {
                            let missing = scratch.path().join("missing-policy.json");
                            assert_eq!(send(listener.local_addr().unwrap().port(), &approved, Some(&missing)),
                                Err(SplitRequestError::Policy(PolicyError::Read)));
                        }
                    }
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert_eq!(stamp(), before);
                    assert_eq!(std::fs::read(&file).unwrap(), original);
                    continue;
                }
                let args = match scenario {
                    "address" => json!({"slot":0,"address":{"section":0,"table":0,"row":1}}),
                    "coordinate" => json!({"slot":0,"row":1,"column":0}),
                    "slot" => json!({"slot":1}),
                    "format" => json!({"slot":"0"}),
                    _ => json!({"slot":0}),
                };
                let call = json!({"type":"function_call","status":"completed","call_id":"call_split",
                    "name":TOOL,"arguments":args.to_string()});
                let output = if scenario == "duplicate" { vec![call.clone(), call] } else { vec![call] };
                let reply = serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap();
                let (release, gate) = mpsc::channel();
                let (port, wire, server) = openai_server_with_response_gate(reply, false, Some(gate));
                let approved = with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || request_dialog(owner)).unwrap();
                let configured = policy.clone();
                let worker = std::thread::spawn(move || send(port, &approved, Some(&configured)));
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
                assert_eq!(payload["input"], PROMPT);
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":TOOL}));
                assert_eq!(payload["tools"].as_array().unwrap().len(), 1);
                assert_eq!(payload["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false,
                }));
                for flag in ["parallel_tool_calls", "store", "stream"] { assert_eq!(payload[flag], false); }
                if scenario == "delayed-edit" {
                    assert!(!worker.is_finished());
                    state.preview.borrow_mut().edit_table_span(true);
                    assert_ne!(stamp(), before);
                }
                let before_review = stamp();
                release.send(()).unwrap();
                let result = worker.join().unwrap();
                server.join().unwrap();
                if matches!(scenario, "decline" | "delayed-edit" | "apply") {
                    result.unwrap();
                    let visible = scenario != "delayed-edit";
                    REVIEW_ACTION.set(Some((scenario == "apply", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                    assert_ne!(timer, 0);
                    state.review_agent_split_primary(owner, target, &[SplitPrimaryCall { slot: 0 }]);
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert_eq!(REVIEW_ACTION.take().is_none(), visible);
                    if visible {
                        let [_, previous, after] = OBSERVED.take().unwrap();
                        assert!(previous.contains("1행 1열"));
                        assert!(after.contains("주 셀"));
                    } else {
                        assert_eq!(state.preview.borrow().notice(), Some(AgentEditError::ChangedContext.to_string().as_str()));
                    }
                } else {
                    assert_eq!(result, Err(SplitRequestError::Model(ModelFailure::InvalidResponse)));
                }
                assert_eq!(stamp(), before_review);
                let mut msg = MSG::default();
                let queued = unsafe {
                    PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                }.as_bool();
                assert_eq!(queued, scenario == "apply");
                if queued {
                    unsafe { DispatchMessageW(&msg); }
                    assert_eq!(stamp().revision, before.revision + 1);
                    assert_eq!(state.preview.borrow().page().unwrap().table_cells.len(), 4);
                    let output = scratch.path().join(format!("split.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let mut reopened = jueony_editor_native::open();
                    let saved = reopened.open_file(output).unwrap();
                    assert_eq!(reopened.cell_paragraph(saved, primary), Ok("주 셀"));
                    assert_eq!(reopened.cell_paragraph(saved, CellParagraph { paragraph: 1, ..primary }), Ok("둘째"));
                    assert_eq!(reopened.cell_paragraph(saved, CellParagraph { row: 1, ..primary }), Ok("이웃"));
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().page().unwrap().merged_cells.len(), 1);
                    let undone = stamp();
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(stamp(), undone);
                }
                assert!(!state.model_session.has_review());
                assert_eq!(std::fs::read(&file).unwrap(), original);
                println!("{ext}/{scenario}: verified");
            }
        }
        FIXTURE.take();
    });
}
