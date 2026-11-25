use super::*;
use crate::agent_review::{AgentEditError, split_primary_fixture};
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use crate::window::window_tabs_test::click_table_cell;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::{
    CellParagraph,
    model_runtime::{OPENAI_BOOKMARK_MODEL as MODEL, institutional_policy::PolicyError},
};
use serde_json::{Value, json};

const TOOL: &str = "split_primary_merged_cell";
const PROMPT: &str = "현재 선택한 병합 주 셀의 분할을 제안하세요.";

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_openai_split_primary_release_menu() {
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
        state.last_provider.set(ProviderId::OpenAiResponses);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: MODEL.into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let (source, merged, primary) = split_primary_fixture();
        let policy = scratch.path().join("allow-prompt.json");
        let selection = ModelSelection::openai(MODEL.into()).unwrap();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":selection.destination(),"uploads":["prompt"]
        }]}).to_string()).unwrap();
        let vertical = include_bytes!("../tests/fixtures/g098-vertical-row.hwpx").to_vec();
        let mut vertical_reader = jueony_editor_native::open();
        let vertical_primary = vertical_reader.open_document(&vertical).unwrap();
        let vertical_table = vertical_reader.page_layout(vertical_primary, 0..1).unwrap().pages[0].merged_cells[0].table;
        let vertical_owner = CellParagraph { table: vertical_table, ..primary };
        for (ext, original, vertical, primary) in [
            ("hwp", source.encode_document(merged, DocumentFormat::Hwp).unwrap(), false, primary),
            ("hwpx", source.encode_document(merged, DocumentFormat::Hwpx).unwrap(), false, primary),
            ("hwpx", vertical, true, vertical_owner),
        ] {
            for scenario in ["invalid-cell", "other-provider", "deny-send", "deny-policy", "model", "address", "coordinate", "slot", "format",
                "duplicate", "decline", "delayed-edit", "apply"]
            {
                if vertical && !matches!(scenario, "coordinate" | "decline" | "delayed-edit" | "apply") {
                    continue;
                }
                let file = scratch.path().join(format!("{scenario}-{vertical}.{ext}"));
                std::fs::write(&file, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                click_table_cell(&window, 1, u16::from(vertical), false);
                assert!(state.preview.borrow().capture_agent_split_primary().is_err());
                if scenario == "invalid-cell" {
                    menu(owner, MenuCommand::ModelSplitPrimary);
                    assert_eq!(state.preview.borrow().notice(), Some("분할을 제안할 병합 셀을 선택하세요."));
                    assert!(!state.model_session.has_request());
                    continue;
                }
                click_table_cell(&window, 0, 0, true);
                let stamp = || state.preview.borrow().page_with_version().unwrap().0;
                let before = stamp();
                if matches!(scenario, "deny-send" | "deny-policy" | "model" | "other-provider") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    if scenario == "deny-send" {
                        decline_network_review(owner, ProviderId::OpenAiResponses, MODEL,
                            || menu(owner, MenuCommand::ModelSplitPrimary));
                    } else if scenario == "other-provider" {
                        state.last_provider.set(ProviderId::GeminiGenerateContent);
                        menu(owner, MenuCommand::ModelSplitPrimary);
                        assert_eq!(state.preview.borrow().notice(), Some("병합 셀 분할 제안에는 OpenAI 모델을 선택하세요."));
                        state.last_provider.set(ProviderId::OpenAiResponses);
                    } else {
                        let chosen = (scenario == "model").then_some("unsupported-model");
                        set_institutional_policy_fixture((scenario == "deny-policy")
                            .then(|| scratch.path().join("missing-policy.json").into_os_string()));
                        with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), chosen, None,
                            || menu(owner, MenuCommand::ModelSplitPrimary));
                        set_institutional_policy_fixture(None);
                        if scenario == "model" {
                            assert_eq!(state.preview.borrow().notice(), Some("병합 셀 분할 제안에는 OpenAI gpt-4.1-mini 설정이 필요합니다."));
                        } else {
                            assert_eq!(state.preview.borrow().notice(), Some(PolicyError::Read.to_string().as_str()));
                        }
                    }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(!state.model_session.has_request());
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
                set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || menu(owner, MenuCommand::ModelSplitPrimary));
                set_institutional_policy_fixture(None);
                assert!(state.model_session.has_request());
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
                    assert!(!state.model_session.test_worker().unwrap().finished);
                    menu(owner, MenuCommand::SplitTableCell);
                    assert_ne!(stamp(), before);
                    assert!(state.preview.borrow().page().unwrap().merged_cells.is_empty());
                }
                let before_review = stamp();
                release.send(()).unwrap();
                server.join().unwrap();
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if matches!(scenario, "decline" | "delayed-edit" | "apply") {
                    let visible = scenario != "delayed-edit";
                    REVIEW_ACTION.set(Some((scenario == "apply", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                    assert_ne!(timer, 0);
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert_eq!(REVIEW_ACTION.take().is_none(), visible);
                    if visible {
                        let [_, previous, after] = OBSERVED.take().unwrap();
                        assert_eq!(previous, if vertical { "1쪽 · 1행 1열\r\n세로 병합 셀" } else { "1쪽 · 1행 1열\r\n가로 병합 셀" });
                        assert_eq!(after, "1쪽 · 1행 1열\r\n기존 격자로 분할 · 주 셀에 문단 유지");
                    } else {
                        assert_eq!(state.preview.borrow().notice(), Some(AgentEditError::ChangedContext.to_string().as_str()));
                    }
                } else {
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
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
                    let output = scratch.path().join(format!("split-{vertical}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let mut reopened = jueony_editor_native::open();
                    let saved = reopened.open_file(output).unwrap();
                    if vertical {
                        assert_eq!(reopened.cell_paragraph(saved, primary), Ok("병합🙂"));
                        let lower = CellParagraph { row: 1, ..primary };
                        assert_eq!(reopened.cell_paragraph(saved, lower), Ok(""));
                        assert_eq!(reopened.cell_paragraph(saved, CellParagraph { column: 1, ..lower }), Ok("아래🗑"));
                        use jueony_editor_native::PageLength;
                        assert_eq!(reopened.table_cell_size(saved, primary).unwrap().1, PageLength(2000));
                        assert_eq!(reopened.table_cell_size(saved, lower).unwrap().1, PageLength(2800));
                    } else {
                        assert_eq!(reopened.cell_paragraph(saved, primary), Ok("주 셀"));
                        assert_eq!(reopened.cell_paragraph(saved, CellParagraph { paragraph: 1, ..primary }), Ok("둘째"));
                        assert_eq!(reopened.cell_paragraph(saved, CellParagraph { row: 1, ..primary }), Ok("이웃"));
                    }
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().page().unwrap().merged_cells.len(), 1);
                    let undone = stamp();
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(stamp(), undone);
                    menu(owner, MenuCommand::Redo);
                    assert_eq!(state.preview.borrow().page().unwrap().table_cells.len(), 4);
                }
                assert!(!state.model_session.has_review());
                assert!(!state.model_session.has_request());
                assert_eq!(std::fs::read(&file).unwrap(), original);
                println!("{ext}/{scenario}: verified");
            }
        }
        FIXTURE.take();
    });
}
