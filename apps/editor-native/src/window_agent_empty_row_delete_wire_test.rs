use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "delete_empty_table_row";
const PROMPT: &str = "로컬에서 지정한 빈 행 삭제를 제안하세요.";

thread_local! {
    static LATE_TAB: Cell<Option<bool>> = const { Cell::new(None) };
    static LATE_VERSION: Cell<Option<jueony_editor_native::DocumentVersion>> = const { Cell::new(None) };
}

unsafe extern "system" fn change_then_approve(owner: HWND, _: u32, timer: usize, _: u32) {
    if owned_popup(owner).is_some() && let Some(tab) = LATE_TAB.take() {
        let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
        if state.file_prompt.get() && tab {
            state.change_tab_during_test_prompt(owner);
            LATE_VERSION.set(Some(state.preview.borrow().document_version()));
        } else if state.file_prompt.get() && state.preview.borrow_mut().committed_unit(u16::from(b'X')) {
            LATE_VERSION.set(Some(state.preview.borrow().document_version()));
        }
    }
    unsafe { drive_bookmark_dialog(owner, WM_TIMER, timer, 0); }
}

pub(super) fn approve_after_target_changes(
    state: &WindowState, owner: HWND, worker: usize, case: &str, format: DocumentFormat,
) {
    let old_tab = state.active_document_tab();
    let changed_tab = case == "late-tab";
    let original = state.preview.borrow().serialize_for_page_approval_test(format);
    LATE_TAB.set(Some(changed_tab));
    LATE_VERSION.set(None);
    REVIEW_ACTION.set(Some((true, Instant::now() + Duration::from_secs(5))));
    assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(change_then_approve)) }, 0);
    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
    unsafe { let _ = KillTimer(Some(owner), 127); }
    assert!(REVIEW_ACTION.take().is_none() && LATE_TAB.take().is_none());
    assert_eq!(LATE_VERSION.take(), Some(state.preview.borrow().document_version()));
    assert_eq!(state.preview.borrow().notice(), Some("검토하던 셀 또는 문서가 바뀌었습니다."));
    if changed_tab {
        assert_ne!(state.active_document_tab(), old_tab);
        state.cycle_document_tab(owner, true);
        assert_eq!(state.active_document_tab(), old_tab);
    } else {
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "X");
        menu(owner, MenuCommand::Undo);
    }
    assert_eq!(state.preview.borrow().serialize_for_page_approval_test(format), original);
    let version = state.preview.borrow().document_version();
    menu(owner, MenuCommand::Undo);
    assert_eq!(state.preview.borrow().document_version(), version);
    assert!(!state.file_prompt.get());
}

#[test]
fn native_openai_a037_empty_row_delete_menu() {
    window_tabs_test::on_worker_desktop("native_openai_a037_empty_row_delete_menu", || {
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
        use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, ReplaceCellText, TablePageBreak, TablePagination, TextPosition};
        let at = TextPosition { paragraph: fixture::BODY, byte: 0 };
        let blank = editor.create_document().unwrap();
        let created = editor.insert_table_with_width(blank, at, 3, 2, PageLength(18000)).unwrap();
        let mut parsed = created.version;
        for (row, replacement) in [(0, "한😀"), (2, "남은 셀")] {
            parsed = editor.replace_cell_text(ReplaceCellText {
                version: parsed,
                range: CellTextRange { paragraph: CellParagraph { table: created.table, row, column: 0, paragraph: 0 }, bytes: 0..0 },
                replacement,
            }).unwrap().version;
        }
        let blank = editor.create_document().unwrap();
        let header = editor.insert_table_with_width(blank, at, 3, 2, PageLength(18000)).unwrap();
        let header = editor.set_table_pagination(header.version, header.table, TablePagination {
            page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true,
        }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for (source, row, column) in [(parsed, 0, 0), (parsed, 0, 1), (parsed, 2, 0), (header, 1, 0)] {
                let bytes = editor.encode_document(source, format).unwrap();
                let path = scratch.path().join(format!("rejected-{}-{row}-{column}.{ext}", source.revision));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                window_tabs_test::click_table_cell(&window, row, column, false);
                let before = state.preview.borrow().page_with_version().unwrap().0;
                menu(owner, MenuCommand::ModelDeleteEmptyRow);
                assert!(!state.model_session.has_request());
                menu(owner, MenuCommand::Undo);
                assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
        }
        for (case, format, ext) in [
            ("deny", DocumentFormat::Hwpx, "hwpx"), ("policy", DocumentFormat::Hwpx, "hwpx"),
            ("coordinates", DocumentFormat::Hwpx, "hwpx"), ("revision", DocumentFormat::Hwpx, "hwpx"),
            ("address", DocumentFormat::Hwpx, "hwpx"), ("duplicate", DocumentFormat::Hwpx, "hwpx"),
            ("stale", DocumentFormat::Hwpx, "hwpx"), ("decline", DocumentFormat::Hwpx, "hwpx"),
            ("tab", DocumentFormat::Hwpx, "hwpx"), ("apply", DocumentFormat::Hwpx, "hwpx"),
            ("late-tab", DocumentFormat::Hwpx, "hwpx"), ("late-edit", DocumentFormat::Hwpx, "hwpx"),
            ("tab", DocumentFormat::Hwp, "hwp"), ("stale", DocumentFormat::Hwp, "hwp"),
            ("revision", DocumentFormat::Hwp, "hwp"), ("late-tab", DocumentFormat::Hwp, "hwp"),
            ("late-edit", DocumentFormat::Hwp, "hwp"),
            ("apply", DocumentFormat::Hwp, "hwp"),
            ("readonly", DocumentFormat::Hwp, "hwp"), ("readonly", DocumentFormat::Hwpx, "hwpx"),
            ("readonly-late", DocumentFormat::Hwp, "hwp"), ("readonly-late", DocumentFormat::Hwpx, "hwpx"),
            ("identity", DocumentFormat::Hwp, "hwp"), ("identity", DocumentFormat::Hwpx, "hwpx"),
            ("workspace-late", DocumentFormat::Hwp, "hwp"), ("workspace-late", DocumentFormat::Hwpx, "hwpx"),
            ("coordinates", DocumentFormat::Hwp, "hwp"),
        ] {
            let original = editor.encode_document(parsed, format).unwrap();
            let grid_protection = matches!(case, "readonly-late" | "identity" | "workspace-late");
            let directory = if grid_protection { scratch.path().join("grid-protection") } else { scratch.path().to_owned() };
            std::fs::create_dir_all(&directory).unwrap();
            let path = directory.join(format!("{case}.{ext}"));
            std::fs::write(&path, &original).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            window_tabs_test::click_table_cell(&window, 1, 0, false);
            let command = MenuCommand::ModelDeleteEmptyRow;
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
                window_tabs_test::click_table_cell(&window, 1, 1, false);
            }
            if case == "tab" {
                let replacement = scratch.path().join(format!("alternative.{ext}"));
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
            if matches!(case, "late-tab" | "late-edit") {
                approve_after_target_changes(state, owner, worker, case, format);
                assert_eq!(std::fs::read(path).unwrap(), original);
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
                assert_eq!(title, "AI 빈 행 삭제 확인");
                assert!(old.contains(&format!("{case}.{ext}")));
                assert!(proposed.contains("선택한 빈 행 삭제 (2행)"));
            }
            if case == "apply" {
                assert_eq!(stamp().revision, before.revision + 1);
                let initial = editor.open_document(&original).unwrap();
                let table = editor.tables(initial, fixture::BODY).unwrap()[0];
                let cell = jueony_editor_native::CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                for (phase, cells) in [("changed", 4), ("undo", 6)] {
                    if phase == "undo" { menu(owner, MenuCommand::Undo); }
                    let output = scratch.path().join(format!("{case}-{phase}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let version = editor.open_file(output).unwrap();
                    let layout = editor.page_layout(version, 0..1).unwrap();
                    assert_eq!(layout.total_pages, 1);
                    assert_eq!(layout.pages[0].table_cells.len(), cells);
                    assert!(layout.pages[0].table_cells.iter().all(|cell| cell.table == table));
                    for row in 0..(cells / 2) as u16 {
                        for column in 0..2 {
                            let address = CellParagraph { row, column, ..cell };
                            let source = CellParagraph {
                                row: row + u16::from(phase == "changed" && row >= 1), ..address
                            };
                            assert_eq!(editor.table_cell_size(version, address).unwrap(), editor.table_cell_size(initial, source).unwrap());
                            assert_eq!(editor.cell_paragraph(version, address).unwrap(), editor.cell_paragraph(initial, source).unwrap());
                        }
                    }
                    assert_eq!(editor.cell_paragraph(version, cell), Ok("한😀"));
                    assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph { row: 1, ..cell }), Ok(if phase == "changed" { "남은 셀" } else { "" }));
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
