use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "insert_simple_table_row";
const PROMPT: &str = "로컬에서 지정한 빈 행 삽입을 제안하세요.";

#[test]
fn native_openai_a035_simple_row_menu() {
    window_tabs_test::on_worker_desktop("native_openai_a035_simple_row_menu", || {
        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let work = scratch.path().join("work");
        std::fs::create_dir(&work).unwrap();
        let protected_profile = scratch.path().join("protected-profile");
        std::fs::create_dir(&protected_profile).unwrap();
        let mut store = WorkspaceStore::open(&protected_profile).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 표 보호" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        store.set_work_root(workspace, Some(&work)).unwrap();
        let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
        let mutations = WorkspaceMutations::for_workspace(root, store.directory(), workspace).unwrap();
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
        let seed_table = editor.tables(parsed, fixture::BODY).unwrap()[0];
        let parsed = editor.replace_cell_text(jueony_editor_native::ReplaceCellText {
            version: parsed,
            range: jueony_editor_native::CellTextRange {
                paragraph: jueony_editor_native::CellParagraph { table: seed_table, row: 1, column: 1, paragraph: 0 },
                bytes: 0..0,
            },
            replacement: "아래 이웃",
        }).unwrap().version;
        for (case, format, ext) in [
            ("deny", DocumentFormat::Hwpx, "hwpx"), ("policy", DocumentFormat::Hwpx, "hwpx"),
            ("coordinates", DocumentFormat::Hwpx, "hwpx"), ("revision", DocumentFormat::Hwpx, "hwpx"),
            ("address", DocumentFormat::Hwpx, "hwpx"), ("duplicate", DocumentFormat::Hwpx, "hwpx"),
            ("stale", DocumentFormat::Hwpx, "hwpx"), ("decline", DocumentFormat::Hwpx, "hwpx"),
            ("tab", DocumentFormat::Hwpx, "hwpx"), ("apply", DocumentFormat::Hwpx, "hwpx"),
            ("deny", DocumentFormat::Hwp, "hwp"), ("coordinates", DocumentFormat::Hwp, "hwp"),
            ("decline", DocumentFormat::Hwp, "hwp"), ("apply", DocumentFormat::Hwp, "hwp"),
            ("readonly", DocumentFormat::Hwp, "hwp"), ("readonly-late", DocumentFormat::Hwp, "hwp"),
            ("workspace-late", DocumentFormat::Hwp, "hwp"), ("identity", DocumentFormat::Hwp, "hwp"),
            ("protected-cell", DocumentFormat::Hwp, "hwp"), ("locked-table", DocumentFormat::Hwp, "hwp"),
            ("readonly", DocumentFormat::Hwpx, "hwpx"), ("readonly-late", DocumentFormat::Hwpx, "hwpx"),
            ("workspace-late", DocumentFormat::Hwpx, "hwpx"), ("identity", DocumentFormat::Hwpx, "hwpx"),
            ("protected-cell", DocumentFormat::Hwpx, "hwpx"), ("locked-table", DocumentFormat::Hwpx, "hwpx"),
        ] {
            let grid_protected = matches!(case, "protected-cell" | "locked-table");
            let original = if grid_protected {
                let bytes = editor.encode_document(parsed, DocumentFormat::Hwpx).unwrap();
                let fixture = if case == "protected-cell" { fixture::protect_first_cell(&bytes) }
                    else { fixture::set_first_grid_flag(&bytes, "tbl", "lock") };
                let mut probe = jueony_editor_native::open();
                let source = probe.open_document(&fixture).unwrap();
                let encoded = if format == DocumentFormat::Hwp { probe.encode_document(source, format).unwrap() } else { fixture };
                let version = probe.open_document(&encoded).unwrap();
                let table = probe.tables(version, fixture::BODY).unwrap()[0];
                let layout = probe.page_layout(version, 0..1).unwrap();
                assert!(probe.insert_simple_table_row(version, table, 1).is_err());
                assert!(probe.undo(version).is_err());
                assert_eq!(probe.page_layout(version, 0..1).unwrap(), layout);
                encoded
            } else {
                editor.encode_document(parsed, format).unwrap()
            };
            let name = format!("{case}.{ext}");
            let path = work.join(&name);
            std::fs::write(&path, &original).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            window_tabs_test::click_table_cell(&window, 0, u16::from(grid_protected), false);
            let command = MenuCommand::ModelInsertSimpleRow;
            let invoke = || menu(owner, command);
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let before = stamp();
            let permissions = std::fs::metadata(&path).unwrap().permissions();
            let set_readonly = || {
                let mut readonly = permissions.clone();
                readonly.set_readonly(true);
                std::fs::set_permissions(&path, readonly).unwrap();
            };
            if case == "readonly" || grid_protected {
                if case == "readonly" {
                    set_readonly();
                    assert!(matches!(state.preview.borrow().prepare_agent_simple_row(state.active_document_tab()),
                        Err(crate::agent_review::AgentEditError::ProtectedRange)));
                }
                invoke();
                assert!(!state.model_session.has_request());
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), before);
                assert_eq!(std::fs::read(&path).unwrap(), original);
                if case == "readonly" { std::fs::set_permissions(&path, permissions.clone()).unwrap(); }
                println!("{ext}/{case}: rejected before transmission and preserved original and Undo");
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
            if case == "readonly-late" { set_readonly(); }
            let relative = FolderRelativePath::parse(std::path::Path::new(&name)).unwrap();
            if case == "workspace-late" {
                mutations.protect_file(&relative, true).unwrap();
                FIXTURE.with_borrow_mut(|fixture| fixture.as_mut().unwrap().directory.clone_from(&protected_profile));
                assert!(!state.active_document_allows_cell_edit());
            }
            if case == "identity" {
                let displaced = scratch.path().join(format!("displaced.{ext}"));
                std::fs::rename(&path, &displaced).unwrap();
                std::fs::copy(displaced, &path).unwrap();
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
            if matches!(case, "duplicate" | "coordinates" | "address") {
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                assert_eq!(stamp(), before);
                continue;
            }
            let apply = matches!(case, "apply" | "readonly-late" | "identity");
            let skipped_review = matches!(case, "stale" | "tab" | "revision" | "workspace-late");
            REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
            unsafe { let _ = KillTimer(Some(owner), 127); }
            assert_eq!(REVIEW_ACTION.take().is_some(), skipped_review);
            if skipped_review {
                assert_eq!(stamp(), active);
            } else {
                let [title, old, proposed] = OBSERVED.take().unwrap();
                assert_eq!(title, "AI 빈 행 추가 확인");
                assert!(old.contains(&format!("{case}.{ext}")));
                assert!(proposed.contains("바로 아래에 빈 행 하나 삽입 (2행)"));
            }
            if case == "apply" {
                assert_eq!(stamp().revision, before.revision + 1);
                let initial = editor.open_document(&original).unwrap();
                let table = editor.tables(initial, fixture::BODY).unwrap()[0];
                let cell = jueony_editor_native::CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                let baseline = editor.page_layout(initial, 0..1).unwrap();
                for (phase, cells) in [("changed", 6), ("undo", 4)] {
                    if phase == "undo" { menu(owner, MenuCommand::Undo); }
                    let output = scratch.path().join(format!("{case}-{phase}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let version = editor.open_file(output).unwrap();
                    let layout = editor.page_layout(version, 0..1).unwrap();
                    assert_eq!(layout.total_pages, 1);
                    assert_eq!(layout.pages[0].table_cells.len(), cells);
                    assert!(layout.pages[0].table_cells.iter().all(|cell| cell.table == table));
                    assert_eq!(editor.cell_paragraph(version, cell), Ok("한😀"));
                    let changed = phase == "changed";
                    let neighbor_row = if changed { 2 } else { 1 };
                    assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph {
                        row: neighbor_row, column: 1, ..cell
                    }), Ok("아래 이웃"));
                    if changed {
                        for column in 0..2 {
                            assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph {
                                row: 1, column, ..cell
                            }), Ok(""));
                        }
                    }
                    for original in &baseline.pages[0].table_cells {
                        let row = original.row + u16::from(changed && original.row > 0);
                        let actual = layout.pages[0].table_cells.iter()
                            .find(|cell| cell.row == row && cell.column == original.column).unwrap();
                        assert_eq!((actual.bounds.width * 75.0).round(), (original.bounds.width * 75.0).round());
                        assert_eq!((actual.bounds.height * 75.0).round(), (original.bounds.height * 75.0).round());
                    }
                }
                let undone = stamp();
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), undone);
            } else {
                assert_eq!(stamp(), active);
            }
            if matches!(case, "readonly-late" | "identity" | "workspace-late") {
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), before);
                assert!(!state.preview.borrow().has_unsaved_changes());
                println!("{ext}/{case}: rejected stale approval with original and Undo retained");
            }
            if case == "readonly-late" { std::fs::set_permissions(&path, permissions).unwrap(); }
            if case == "workspace-late" {
                FIXTURE.with_borrow_mut(|fixture| fixture.as_mut().unwrap().directory = scratch.path().to_owned());
                mutations.protect_file(&relative, false).unwrap();
            }
            assert!(std::fs::read(path).unwrap() == original);
        }
        FIXTURE.take();
    });
}
