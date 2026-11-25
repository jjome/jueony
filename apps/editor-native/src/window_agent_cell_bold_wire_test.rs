use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "set_simple_cell_bold";
const PROMPT: &str = "로컬에서 확정한 셀 굵기 변경을 제안하세요.";

#[test]
fn native_openai_a033_cell_bold_release_menu() {
    window_tabs_test::on_worker_desktop("native_openai_a033_cell_bold_release_menu", || {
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
        use jueony_editor_native::{CellCharacterFormat, CellParagraph, CellTextRange, PageLength, Paragraph, ReplaceCellText, TextPosition};
        let anchor = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let table = editor.insert_table_with_width(blank, TextPosition { paragraph: anchor, byte: 0 },
            2, 2, PageLength(24000)).unwrap();
        let first = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
        let mut parsed = table.version;
        for (paragraph, replacement) in [(first, "한🙂"), (CellParagraph { column: 1, ..first }, "이웃")] {
            parsed = editor.replace_cell_text(ReplaceCellText {
                version: parsed, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        for (case, format, ext) in [
            ("deny", DocumentFormat::Hwpx, "hwpx"), ("policy", DocumentFormat::Hwpx, "hwpx"),
            ("coordinates", DocumentFormat::Hwpx, "hwpx"), ("color", DocumentFormat::Hwpx, "hwpx"),
            ("bold", DocumentFormat::Hwpx, "hwpx"), ("missing", DocumentFormat::Hwpx, "hwpx"), ("duplicate", DocumentFormat::Hwpx, "hwpx"),
            ("stale", DocumentFormat::Hwpx, "hwpx"), ("decline", DocumentFormat::Hwpx, "hwpx"),
            ("tab", DocumentFormat::Hwpx, "hwpx"), ("apply", DocumentFormat::Hwpx, "hwpx"),
            ("decline", DocumentFormat::Hwp, "hwp"), ("apply", DocumentFormat::Hwp, "hwp"),
            ("apply-size", DocumentFormat::Hwpx, "hwpx"), ("apply-size", DocumentFormat::Hwp, "hwp"),
            ("apply-color", DocumentFormat::Hwpx, "hwpx"), ("apply-color", DocumentFormat::Hwp, "hwp"),
            ("reject-size", DocumentFormat::Hwpx, "hwpx"), ("reject-color", DocumentFormat::Hwp, "hwp"),
            ("invalid-size", DocumentFormat::Hwpx, "hwpx"), ("invalid-color", DocumentFormat::Hwp, "hwp"),
            ("decline-size", DocumentFormat::Hwpx, "hwpx"), ("decline-size", DocumentFormat::Hwp, "hwp"),
            ("decline-color", DocumentFormat::Hwpx, "hwpx"), ("decline-color", DocumentFormat::Hwp, "hwp"),
        ] {
            let original = editor.encode_document(parsed, format).unwrap();
            let path = scratch.path().join(format!("{case}.{ext}"));
            std::fs::write(&path, &original).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            let command = MenuCommand::ModelCellBold;
            let (input, property, suffix) = match case {
                "apply-size" | "reject-size" | "decline-size" | "stale" => ("9", CellCharacterFormat::FontSize(900), "9.00 pt"),
                "apply-color" | "reject-color" | "decline-color" | "tab" => ("#1274B1", CellCharacterFormat::TextColor([18, 116, 177]), "#1274B1"),
                "invalid-size" => ("201", CellCharacterFormat::FontSize(20100), ""),
                "invalid-color" => ("#12345G", CellCharacterFormat::TextColor([0; 3]), ""),
                _ => ("굵게", CellCharacterFormat::Bold(true), "굵게"),
            };
            let (tool, prompt) = if matches!(property, CellCharacterFormat::Bold(_)) { (TOOL, PROMPT) }
                else { ("set_simple_cell_font", "로컬에서 확정한 셀 글자 서식 변경을 제안하세요.") };
            let invoke = || window_tabs_test::drive_single_line_dialog(&window, command, "OpenAI 셀 글자 서식 제안", Some(input), None);
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let before = stamp();
            if case.starts_with("invalid-") {
                invoke();
                assert!(!state.model_session.has_request());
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
            let args = match case { "reject-size" => json!({"slot":0,"fontSize":1200}), "reject-color" => json!({"slot":0,"textColor":"#000000"}), "coordinates" => json!({"slot":0,"row":1}), "color" => json!({"slot":0,"color":"red"}), "bold" => json!({"slot":0,"bold":false}), "missing" => json!({}), _ => json!({"slot":0}) };
            let call = json!({"type":"function_call","status":"completed","call_id":"call_grid","name":tool,"arguments":args.to_string()});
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
            let active = stamp();
            release.send(()).unwrap();
            server.join().unwrap();
            wait_for_worker(state);
            let worker = state.model_session.test_worker().unwrap().id;
            assert_eq!(sent["input"], prompt);
            assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
            assert_eq!(sent["tool_choice"], json!({"type":"function","name":tool}));
            assert_eq!(sent["tools"][0]["parameters"], json!({
                "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                "required":["slot"],"additionalProperties":false
            }));
            if matches!(case, "duplicate" | "coordinates" | "color" | "bold" | "missing" | "reject-size" | "reject-color") {
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                assert_eq!(stamp(), before);
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), before);
                assert_eq!(std::fs::read(path).unwrap(), original);
                continue;
            }
            let apply = case.starts_with("apply");
            REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
            unsafe { let _ = KillTimer(Some(owner), 127); }
            assert_eq!(REVIEW_ACTION.take().is_some(), matches!(case, "stale" | "tab"));
            if matches!(case, "stale" | "tab") {
                assert_eq!(stamp(), active);
            } else {
                let [_, old, proposed] = OBSERVED.take().unwrap();

                assert!(old.contains(&format!("{case}.{ext}")));
                assert!(proposed.ends_with(suffix));
            }
            if apply {
                assert_eq!(stamp().revision, before.revision + 1);
                let initial = editor.open_document(&original).unwrap();
                let table = editor.tables(initial, anchor).unwrap()[0];
                let cell = jueony_editor_native::CellParagraph { table, row: 0, column: 0, paragraph: 0 };

                for phase in ["changed", "undo"] {
                    if phase == "undo" { menu(owner, MenuCommand::Undo); }
                    let output = scratch.path().join(format!("{case}-{phase}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let version = editor.open_file(output).unwrap();
                    for row in 0..2 {
                        for column in 0..2 {
                            let target = jueony_editor_native::CellParagraph { row, column, ..cell };
                            for probe in [CellCharacterFormat::Bold(false), CellCharacterFormat::FontSize(0), CellCharacterFormat::TextColor([0; 3])] {
                                let edited = row == 0 && column == 0 && phase == "changed"
                                    && std::mem::discriminant(&probe) == std::mem::discriminant(&property);
                                let expected = if edited { Ok(property) } else { editor.cell_character_format(initial, target, probe) };
                                assert_eq!(editor.cell_character_format(version, target, probe), expected);
                            }
                            assert_eq!(editor.table_cell_padding(version, target), editor.table_cell_padding(initial, target));
                            assert_eq!(editor.table_cell_size(version, target), editor.table_cell_size(initial, target));
                            assert_eq!(editor.cell_paragraph(version, target), editor.cell_paragraph(initial, target));
                        }
                    }
                }
                let undone = stamp();
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), undone);
            } else {
                assert_eq!(stamp(), active);
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), active);
            }
            assert!(std::fs::read(path).unwrap() == original);
        }
        FIXTURE.take();
    });
}
