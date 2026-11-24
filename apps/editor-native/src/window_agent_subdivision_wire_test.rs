use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "split_table_cell_into";
const PROMPT: &str = "로컬에서 지정한 셀 분할을 제안하세요.";

#[test]
fn native_openai_a051_subdivision_release_menu() {
    window_tabs_test::on_worker_desktop("native_openai_a051_subdivision_release_menu", || {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.last_provider.set(ProviderId::OpenAiResponses);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: MODEL.into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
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
            menu(owner, MenuCommand::ModelSubdivideGrid);
            assert!(!state.model_session.has_request());
            assert!(std::fs::read(path).unwrap() == bytes);
        }
        for (case, rows, columns) in [
            ("deny", 2u16, 2u16), ("policy", 2, 2), ("coordinates", 2, 2), ("duplicate", 2, 2),
            ("stale", 2, 2), ("decline", 2, 2), ("wide", 1, 2), ("tall", 2, 1), ("grid", 2, 2),
        ] {
            let path = scratch.path().join(format!("{case}.hwpx"));
            std::fs::write(&path, &original).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            let command = match (rows, columns) {
                (1, 2) => MenuCommand::ModelSubdivideWide,
                (2, 1) => MenuCommand::ModelSubdivideTall,
                _ => MenuCommand::ModelSubdivideGrid,
            };
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let before = stamp();
            if case == "deny" {
                decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, || menu(owner, command));
                assert!(!state.model_session.has_request());
                assert_eq!(stamp(), before);
                continue;
            }
            if case == "policy" {
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                listener.set_nonblocking(true).unwrap();
                let port = listener.local_addr().unwrap().port();
                OPENAI_WIRE.set(Some(port));
                set_institutional_policy_fixture(Some(scratch.path().join("missing.json").into_os_string()));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, || menu(owner, command));
                set_institutional_policy_fixture(None);
                assert_eq!(OPENAI_WIRE.take(), Some(port));
                assert!(listener.accept().is_err());
                assert!(!state.model_session.has_request());
                assert_eq!(state.preview.borrow().notice(), Some(jueony_editor_native::model_runtime::institutional_policy::PolicyError::Read.to_string().as_str()));
                assert_eq!(stamp(), before);
                continue;
            }
            let args = if case == "coordinates" { json!({"slot":0,"row":1,"columns":2}) } else { json!({"slot":0}) };
            let call = json!({"type":"function_call","status":"completed","call_id":"call_grid","name":TOOL,"arguments":args.to_string()});
            let output = if case == "duplicate" { vec![call.clone(), call] } else { vec![call] };
            let payload = serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap();
            let (release, gate) = mpsc::channel();
            let (port, wire, server) = openai_server_with_response_gate(payload, false, Some(gate));
            OPENAI_WIRE.set(Some(port));
            set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, || menu(owner, command));
            set_institutional_policy_fixture(None);
            assert!(state.model_session.has_request());
            let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            if case == "stale" {
                window_tabs_test::click_table_cell(&window, 0, 1, false);
            }
            release.send(()).unwrap();
            server.join().unwrap();
            wait_for_worker(state);
            let worker = state.model_session.test_worker().unwrap().id;
            assert_eq!(sent["input"], PROMPT);
            assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
            assert_eq!(sent["tool_choice"], json!({"type":"function","name":TOOL}));
            assert_eq!(sent["tools"][0]["parameters"], json!({
                "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                "required":["slot"],"additionalProperties":false
            }));
            if matches!(case, "duplicate" | "coordinates") {
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                assert_eq!(stamp(), before);
                continue;
            }
            let apply = matches!(case, "wide" | "tall" | "grid");
            REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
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
