use super::*;
use crate::model_dialog::{confirm_model_request, chat_model_win32_test::decline_network_review};
use jueony_editor_native::model_runtime::{OPENAI_BOOKMARK_MODEL as MODEL, institutional_policy::check_configured_request};
use serde_json::{Value, json};

const TOOL: &str = "split_table_cell_into";
const PROMPT: &str = "로컬에서 지정한 셀 분할을 제안하세요.";

#[test]
fn native_openai_a051_subdivision_loopback() {
    window_tabs_test::on_worker_desktop("native_openai_a051_subdivision_loopback", || {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let policy = scratch.path().join("policy.json");
        let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"]
        }]}).to_string()).unwrap();
        let original = fixture::fixture(3500, false);
        let mut editor = jueony_editor_native::open();
        let parsed = editor.open_document(&original).unwrap();
        for (extension, bytes) in [
            ("hwp", editor.encode_document(parsed, DocumentFormat::Hwp).unwrap()),
            ("hwpx", include_bytes!("../tests/fixtures/g132-nested-span.hwpx").to_vec()),
        ] {
            let path = scratch.path().join(format!("protected.{extension}"));
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            if extension == "hwp" {
                window_tabs_test::click_table_cell(&window, 0, 0, false);
            } else {
                let mut preview = state.preview.borrow_mut();
                let bounds = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
                assert!(preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).is_some());
            }
            assert!(state.preview.borrow().capture_agent_subdivision(2, 2).is_err());
            assert!(std::fs::read(path).unwrap() == bytes);
        }
        for (case, rows, columns) in [
            ("deny", 2, 2), ("policy", 2, 2), ("coordinates", 2, 2), ("duplicate", 2, 2),
            ("stale", 2, 2), ("decline", 2, 2), ("wide", 1, 2), ("tall", 2, 1), ("grid", 2, 2),
        ] {
            let path = scratch.path().join(format!("{case}.hwpx"));
            std::fs::write(&path, &original).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            let target = state.preview.borrow().capture_agent_subdivision(rows, columns).unwrap();
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let before = stamp();
            let dialog = || confirm_model_request(owner, ProviderId::OpenAiResponses, Some(MODEL), true, Some(PROMPT)).unwrap();
            let approval = if case == "deny" {
                decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, dialog)
            } else {
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, dialog)
            };
            if case == "deny" {
                assert!(approval.is_none());
                assert_eq!(stamp(), before);
                continue;
            }
            let approval = approval.unwrap();
            assert!(approval.replacement_key.is_none());
            let configured = if case == "policy" { scratch.path().join("missing.json") } else { policy.clone() };
            let request = GenerationRequest { selection: &approval.selection, prompt: &approval.prompt, consent: Some(&approval.consent) };
            let verdict = check_configured_request(Some(&configured), &request, false, false);
            if case == "policy" {
                assert!(verdict.is_err());
                assert_eq!(stamp(), before);
                continue;
            }
            verdict.unwrap();
            let args = if case == "coordinates" { json!({"slot":0,"row":1,"columns":2}) } else { json!({"slot":0}) };
            let call = json!({"type":"function_call","status":"completed","call_id":"call_grid","name":TOOL,"arguments":args.to_string()});
            let output = if case == "duplicate" { vec![call.clone(), call] } else { vec![call] };
            let payload = serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap();
            let (port, wire, server) = openai_server_with_response_gate(payload, false, None);
            let result = OpenAiResponses::generate_subdivision_loopback(port, request,
                &ApiKey::new("synthetic-only".into()).unwrap(), &Cancellation::default(), Duration::from_secs(5));
            let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            server.join().unwrap();
            assert_eq!(sent["input"], PROMPT);
            assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
            assert_eq!(sent["tool_choice"], json!({"type":"function","name":TOOL}));
            assert_eq!(sent["tools"][0]["parameters"], json!({
                "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                "required":["slot"],"additionalProperties":false
            }));
            if matches!(case, "duplicate" | "coordinates") {
                assert_eq!(result, Err(ModelFailure::InvalidResponse));
                assert_eq!(stamp(), before);
                continue;
            }
            result.unwrap();
            if case == "stale" {
                window_tabs_test::click_table_cell(&window, 0, 1, false);
            }
            let apply = matches!(case, "wide" | "tall" | "grid");
            REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            state.review_agent_subdivision(owner, target, Some(&[SubdivisionCall { slot: 0 }]));
            unsafe { let _ = KillTimer(Some(owner), 127); }
            assert_eq!(REVIEW_ACTION.take().is_some(), case == "stale");
            if case != "stale" {
                let [_, _, summary] = OBSERVED.take().unwrap();
                assert!(summary.contains(&format!("{rows}행 × {columns}열")));
            }
            assert_eq!(stamp(), before);
            let mut message = MSG::default();
            let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
            assert_eq!(queued, apply);
            if apply {
                unsafe { DispatchMessageW(&message); }
                assert_eq!(stamp().revision, before.revision + 1);
                for (phase, expected) in [("changed", usize::from(rows * columns) + 3), ("undo", 4)] {
                    if phase == "undo" { menu(owner, MenuCommand::Undo); }
                    let output = scratch.path().join(format!("{case}-{phase}.hwpx"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let version = editor.open_file(output).unwrap();
                    let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
                    assert_eq!(page.table_cells.len() + page.merged_cells.len(), expected);
                    let table = editor.tables(version, fixture::BODY).unwrap()[0];
                    assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph {
                        table, row: 0, column: 0, paragraph: 0,
                    }), Ok("한😀"));
                }
                let undone = stamp();
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), undone);
            }
            assert!(std::fs::read(path).unwrap() == original);
        }
        FIXTURE.take();
    });
}
