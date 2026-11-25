use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "set_table_row_height";
const PROMPT: &str = "로컬에서 지정한 행 높이 변경을 제안하세요.";

#[test]
fn native_openai_a033_row_height_release_menu() {
    window_tabs_test::on_worker_desktop("native_openai_a033_row_height_release_menu", || {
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
        let mut editor = jueony_editor_native::open();
        let parsed = editor.open_document(&fixture::fixture(3500, false)).unwrap();
        for (case, format, ext) in [
            ("deny", DocumentFormat::Hwpx, "hwpx"), ("policy", DocumentFormat::Hwpx, "hwpx"),
            ("coordinates", DocumentFormat::Hwpx, "hwpx"), ("color", DocumentFormat::Hwpx, "hwpx"),
            ("height", DocumentFormat::Hwpx, "hwpx"), ("date", DocumentFormat::Hwpx, "hwpx"), ("date-input", DocumentFormat::Hwpx, "hwpx"), ("slack", DocumentFormat::Hwpx, "hwpx"), ("missing", DocumentFormat::Hwpx, "hwpx"), ("duplicate", DocumentFormat::Hwpx, "hwpx"),
            ("stale", DocumentFormat::Hwpx, "hwpx"), ("file", DocumentFormat::Hwpx, "hwpx"), ("decline", DocumentFormat::Hwpx, "hwpx"),
            ("tab", DocumentFormat::Hwpx, "hwpx"), ("apply", DocumentFormat::Hwpx, "hwpx"),
            ("decline", DocumentFormat::Hwp, "hwp"), ("apply", DocumentFormat::Hwp, "hwp"),
            ("tsf", DocumentFormat::Hwpx, "hwpx"),
        ] {
            println!("1812 {ext}/{case}");
            let original = if case == "slack" { fixture::fixture_with_common_height(3500, 9700, false) }
                else { editor.encode_document(parsed, format).unwrap() };
            let path = scratch.path().join(format!("{case}.{ext}"));
            std::fs::write(&path, &original).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            window_tabs_test::click_table_cell(&window, u16::from(case == "slack"), 0, false);
            let command = MenuCommand::ModelRowHeight;
            let invoke = || window_tabs_test::drive_single_line_dialog(&window, command, "OpenAI 행 높이 제안", Some(if case == "date-input" { "2026-11-26" } else { "31.125" }), None);
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let before = stamp();
            if matches!(case, "slack" | "date-input") {
                invoke();
                assert!(!state.model_session.has_request());
                assert_eq!(stamp(), before);
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), before);
                assert_eq!(std::fs::read(path).unwrap(), original);
                continue;
            }
            if case == "deny" {
                decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke);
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
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                set_institutional_policy_fixture(None);
                assert_eq!(OPENAI_WIRE.take(), Some(port));
                assert!(listener.accept().is_err());
                assert!(!state.model_session.has_request());
                assert_eq!(state.preview.borrow().notice(), Some(jueony_editor_native::model_runtime::institutional_policy::PolicyError::Read.to_string().as_str()));
                assert_eq!(stamp(), before);
                continue;
            }
            let args = match case { "date" => json!({"slot":0,"height":"2026-11-26"}), "coordinates" => json!({"slot":0,"row":1}), "color" => json!({"slot":0,"color":"red"}), "height" => json!({"slot":0,"height":100}), "missing" => json!({}), _ => json!({"slot":0}) };
            let call = json!({"type":"function_call","status":"completed","call_id":"call_grid","name":TOOL,"arguments":args.to_string()});
            let output = if case == "duplicate" { vec![call.clone(), call] } else { vec![call] };
            let payload = serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap();
            let (release, gate) = mpsc::channel();
            let (port, wire, server) = openai_server_with_response_gate(payload, false, Some(gate));
            OPENAI_WIRE.set(Some(port));
            set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
            set_institutional_policy_fixture(None);
            assert!(state.model_session.has_request());
            let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            if case == "stale" {
                window_tabs_test::click_table_cell(&window, 0, 1, false);
            }
            if case == "tab" {
                let replacement = scratch.path().join("another-document.hwpx");
                std::fs::write(&replacement, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(replacement)));
            }
            if case == "file" {
                std::fs::rename(&path, scratch.path().join("original-file.hwp")).unwrap();
                std::fs::write(&path, &original).unwrap();
            }
            let active = stamp();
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
            if matches!(case, "duplicate" | "coordinates" | "color" | "height" | "date" | "missing") {
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                assert_eq!(stamp(), before);
                continue;
            }
            if case == "tsf" {
                assert!(state.tsf.borrow().as_ref().unwrap().set_test_composition(true));
                assert!(state.tsf_is_composing());
            }
            let apply = case == "apply";
            REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
            unsafe { let _ = KillTimer(Some(owner), 127); }
            assert_eq!(REVIEW_ACTION.take().is_some(), matches!(case, "stale" | "tab" | "file" | "tsf"));
            if case == "tsf" {
                let _ = state.tsf.borrow().as_ref().unwrap().set_test_composition(false);
                assert!(!state.tsf_is_composing());
            }
            if matches!(case, "stale" | "tab" | "file" | "tsf") {
                assert_eq!(stamp(), active);
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), active);
            } else {
                let [title, old, proposed] = OBSERVED.take().unwrap();
                assert_eq!(title, "AI 행 높이 변경 확인");
                assert!(old.contains(&format!("{case}.{ext}")));
                assert!(proposed.contains("31.126 mm"));
            }
            if apply {
                assert_eq!(stamp().revision, before.revision + 1);
                let initial = editor.open_document(&original).unwrap();
                let table = editor.tables(initial, fixture::BODY).unwrap()[0];
                let cell = jueony_editor_native::CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                let old = editor.table_cell_size(initial, cell).unwrap();
                for (phase, height) in [("changed", jueony_editor_native::PageLength(8823)), ("undo", old.1)] {
                    if phase == "undo" { menu(owner, MenuCommand::Undo); }
                    let output = scratch.path().join(format!("{case}-{phase}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let version = editor.open_file(output).unwrap();
                    if format == DocumentFormat::Hwpx && phase == "changed" {
                        let reopened = editor.page_layout(version, 0..1).unwrap().pages.remove(0);
                        assert_eq!(&reopened, state.preview.borrow().page().unwrap());
                        for region in reopened.table_cells.iter().filter(|region| region.row == 0) {
                            assert!((region.bounds.height - 117.64).abs() < 0.05);
                        }
                    }
                    for row in 0..2 {
                        for column in 0..2 {
                            let target = jueony_editor_native::CellParagraph { row, column, ..cell };
                            let (width, original_height) = editor.table_cell_size(initial, target).unwrap();
                            let expected = if row == 0 { height } else { original_height };
                            assert_eq!(editor.table_cell_size(version, target).unwrap(), (width, expected));
                            assert_eq!(editor.cell_paragraph(version, target), editor.cell_paragraph(initial, target));
                        }
                    }
                }
                let undone = stamp();
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), undone);
            } else {
                assert_eq!(stamp(), active);
            }
            assert!(std::fs::read(path).unwrap() == original);
        }
        FIXTURE.take();
    });
}
