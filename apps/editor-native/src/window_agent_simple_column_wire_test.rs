use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "insert_simple_table_column";
const PROMPT: &str = "로컬에서 지정한 빈 열 삽입을 제안하세요.";

#[test]
fn native_openai_a036_simple_column_menu() {
    window_tabs_test::on_worker_desktop("native_openai_a036_simple_column_menu", || {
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
        for (ext, bytes) in [
            ("hwp", include_bytes!("../tests/fixtures/object-stories.hwp").as_slice()),
            ("hwpx", include_bytes!("../tests/fixtures/object-stories.hwpx").as_slice()),
        ] {
            let path = scratch.path().join(format!("caption.{ext}"));
            std::fs::write(&path, bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            let version = state.preview.borrow().page_with_version().unwrap().0;
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            menu(owner, MenuCommand::ModelInsertSimpleColumn);
            assert!(!state.model_session.has_request());
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, version);
            menu(owner, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, version);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
        use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, ReplaceCellText, TextPosition};
        let parsed = editor.open_document(include_bytes!("../tests/fixtures/narrow-table.hwpx")).unwrap();
        let blank = editor.create_document().unwrap();
        let body = jueony_editor_native::Paragraph { section: 0, index: 0 };
        let mut hwp_seed = editor.insert_table_with_width(blank, TextPosition { paragraph: body, byte: 0 },
            2, 2, PageLength(18000)).unwrap().version;
        let hwp_table = editor.tables(hwp_seed, body).unwrap()[0];
        for (column, replacement) in [(0, "ㄱ🙂 왼쪽"), (1, "오른쪽")] {
            hwp_seed = editor.replace_cell_text(ReplaceCellText {
                version: hwp_seed,
                range: CellTextRange { paragraph: CellParagraph { table: hwp_table, row: 0, column, paragraph: 0 }, bytes: 0..0 },
                replacement,
            }).unwrap().version;
        }
        for (case, format, ext) in [
            ("deny", DocumentFormat::Hwpx, "hwpx"), ("policy", DocumentFormat::Hwpx, "hwpx"),
            ("coordinates", DocumentFormat::Hwpx, "hwpx"), ("revision", DocumentFormat::Hwpx, "hwpx"),
            ("address", DocumentFormat::Hwpx, "hwpx"), ("duplicate", DocumentFormat::Hwpx, "hwpx"),
            ("stale", DocumentFormat::Hwpx, "hwpx"), ("decline", DocumentFormat::Hwpx, "hwpx"),
            ("tab", DocumentFormat::Hwpx, "hwpx"), ("apply", DocumentFormat::Hwpx, "hwpx"),
            ("deny", DocumentFormat::Hwp, "hwp"), ("coordinates", DocumentFormat::Hwp, "hwp"),
            ("decline", DocumentFormat::Hwp, "hwp"), ("apply", DocumentFormat::Hwp, "hwp"),
            ("readonly", DocumentFormat::Hwp, "hwp"), ("readonly", DocumentFormat::Hwpx, "hwpx"),
            ("readonly-late", DocumentFormat::Hwp, "hwp"), ("readonly-late", DocumentFormat::Hwpx, "hwpx"),
            ("identity", DocumentFormat::Hwp, "hwp"), ("identity", DocumentFormat::Hwpx, "hwpx"),
            ("workspace-late", DocumentFormat::Hwp, "hwp"), ("workspace-late", DocumentFormat::Hwpx, "hwpx"),
        ] {
            let original = editor.encode_document(if ext == "hwp" { hwp_seed } else { parsed }, format).unwrap();
            let grid_protection = matches!(case, "readonly-late" | "identity" | "workspace-late");
            let directory = if grid_protection { scratch.path().join("grid-protection") } else { scratch.path().to_owned() };
            std::fs::create_dir_all(&directory).unwrap();
            let path = directory.join(format!("{case}.{ext}"));
            std::fs::write(&path, &original).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            let command = MenuCommand::ModelInsertSimpleColumn;
            if let Err(error) = state.preview.borrow().prepare_agent_simple_column(state.active_document_tab()) {
                panic!("column preflight for {case}.{ext}: {error:?}");
            }
            let invoke = || menu(owner, command);
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let before = stamp();
            if case == "readonly" {
                let permissions = protect_grid_case(case, scratch.path(), &path).unwrap();
                invoke();
                assert!(!state.model_session.has_request());
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), before);
                assert_eq!(std::fs::read(&path).unwrap(), original);
                std::fs::set_permissions(&path, permissions).unwrap();
                println!("{ext}/{case}: request rejected, original and Undo preserved");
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
            let args = match case { "coordinates" => json!({"slot":0,"row":1}), "address" => json!({"slot":0,"address":{"section":0,"control":0}}), _ => json!({"slot":0}) };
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
            if case == "revision" {
                assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
            }
            let active = stamp();
            let permissions = protect_grid_case(case, scratch.path(), &path);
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
            if matches!(case, "duplicate" | "coordinates" | "address") {
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                assert_eq!(stamp(), before);
                continue;
            }
            let apply = matches!(case, "apply" | "readonly-late" | "identity");
            REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
            unsafe { let _ = KillTimer(Some(owner), 127); }
            let skipped_review = matches!(case, "stale" | "tab" | "revision" | "workspace-late");
            assert_eq!(REVIEW_ACTION.take().is_some(), skipped_review);
            if skipped_review {
                assert_eq!(stamp(), active);
            } else {
                let [title, old, proposed] = OBSERVED.take().unwrap();
                assert_eq!(title, "AI 빈 열 추가 확인");
                assert!(old.contains(&format!("{case}.{ext}")));
                assert!(proposed.contains("바로 오른쪽에 빈 열 하나 삽입 (2열)"));
            }
            if case == "apply" {
                assert_eq!(stamp().revision, before.revision + 1);
                let initial = editor.open_document(&original).unwrap();
                let anchor = jueony_editor_native::Paragraph { section: 0, index: usize::from(ext == "hwpx") };
                let table = editor.tables(initial, anchor).unwrap()[0];
                let cell = jueony_editor_native::CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                for (phase, cells) in [("changed", 6), ("undo", 4)] {
                    if phase == "undo" { menu(owner, MenuCommand::Undo); }
                    let output = scratch.path().join(format!("{case}-{phase}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let version = editor.open_file(output).unwrap();
                    let layout = editor.page_layout(version, 0..1).unwrap();
                    assert_eq!(layout.total_pages, 1);
                    assert_eq!(layout.pages[0].table_cells.len(), cells);
                    let first_row_widths = layout.pages[0].table_cells.iter()
                        .filter(|cell| cell.row == 0).map(|cell| (cell.bounds.width * 75.0).round() as u32).collect::<Vec<_>>();
                    let other_width = if ext == "hwp" { 9000 } else { 12500 };
                    let expected_widths = if phase == "changed" { vec![9000, 9000, other_width] } else { vec![9000, other_width] };
                    assert_eq!(first_row_widths, expected_widths);
                    assert!(layout.pages[0].table_cells.iter().all(|cell| cell.table == table));
                    assert_eq!(editor.cell_paragraph(version, cell), Ok("ㄱ🙂 왼쪽"));
                    let changed = phase == "changed";
                    assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph {
                        column: if changed { 2 } else { 1 }, ..cell
                    }), Ok("오른쪽"));
                    if changed {
                        for row in 0..2 {
                            assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph {
                                row, column: 1, ..cell
                            }), Ok(""));
                        }
                    }
                }
                let undone = stamp();
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), undone);
            } else {
                assert_eq!(stamp(), active);
            }
            if grid_protection {
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), before);
                assert!(!state.preview.borrow().has_unsaved_changes());
                if let Some(permissions) = permissions { std::fs::set_permissions(&path, permissions).unwrap(); }
                if case == "workspace-late" {
                    FIXTURE.with_borrow_mut(|fixture| fixture.as_mut().unwrap().directory = scratch.path().to_owned());
                }
                println!("{ext}/{case}: original and Undo preserved");
            }
            assert!(std::fs::read(path).unwrap() == original);
        }
        FIXTURE.take();
    });
}
