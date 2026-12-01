use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "delete_empty_table_column";
const PROMPT: &str = "로컬에서 지정한 빈 열 삭제를 제안하세요.";

thread_local! {
    static REPLAY: Cell<Option<usize>> = const { Cell::new(None) };
    static CONFIRM_SURVIVED: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn replay_then_cancel(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let Some(old_worker) = REPLAY.take() else { return };
    let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
    let before = state.preview.borrow().page_with_version().map(|(version, _)| version);
    let confirming = state.file_prompt.get();
    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(old_worker)), None); }
    let after = state.preview.borrow().page_with_version().map(|(version, _)| version);
    CONFIRM_SURVIVED.set(confirming && state.file_prompt.get() && owned_popup(owner) == Some(dialog) && before == after);
    unsafe { drive_bookmark_dialog(owner, WM_TIMER, timer, 0); }
}

fn verify_cross_request_cancellation(window: &Window, scratch: &std::path::Path, policy: &std::path::Path) {
    use jueony_editor_native::{PageLength, TextPosition};
    let owner = window.hwnd;
    let state = &window.state;
    let mut editor = jueony_editor_native::open();
    let blank = editor.create_document().unwrap();
    let table = editor.insert_table_with_width(blank, TextPosition { paragraph: fixture::BODY, byte: 0 },
        3, 3, PageLength(18000)).unwrap();
    let stamp = || state.preview.borrow().page_with_version().unwrap().0;
    for (format, ext, row_first) in [(DocumentFormat::Hwp, "hwp", true), (DocumentFormat::Hwpx, "hwpx", false)] {
        let bytes = editor.encode_document(table.version, format).unwrap();
        let pairs = [
            (MenuCommand::ModelDeleteEmptyRow, "delete_empty_table_row", "AI 빈 행 삭제 확인"),
            (MenuCommand::ModelDeleteEmptyColumn, TOOL, "AI 빈 열 삭제 확인"),
        ];
        let mut old_worker = None;
        for index in [usize::from(!row_first), usize::from(row_first)] {
            let (command, tool, title) = pairs[index];
            let path = scratch.join(format!("cross-{index}.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            window_tabs_test::click_table_cell(window, 1, 1, false);
            let before = stamp();
            let call = json!({"type":"function_call","status":"completed","call_id":"replay_guard","name":tool,"arguments":"{\"slot\":0}"});
            let payload = serde_json::to_vec(&json!({"status":"completed","output":[call]})).unwrap();
            let (release, gate) = mpsc::channel();
            let (port, wire, server) = openai_server_with_response_gate(payload, false, Some(gate));
            OPENAI_WIRE.set(Some(port));
            set_institutional_policy_fixture(Some(policy.as_os_str().to_owned()));
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, || menu(owner, command));
            set_institutional_policy_fixture(None);
            let _ = wire.recv_timeout(Duration::from_secs(3)).unwrap();
            let worker = state.model_session.test_worker().unwrap().id;
            if let Some(old) = old_worker {
                assert_ne!(worker, old);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(old)), None); }
                assert_eq!(state.model_session.test_worker().unwrap().id, worker);
                assert_eq!(stamp(), before);
            }
            release.send(()).unwrap();
            server.join().unwrap();
            wait_for_worker(state);
            REPLAY.set(old_worker);
            CONFIRM_SURVIVED.set(false);
            REVIEW_ACTION.set(Some((false, Instant::now() + Duration::from_secs(5))));
            let callback = if old_worker.is_some() { replay_then_cancel } else { drive_bookmark_dialog };
            assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(callback)) }, 0);
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
            unsafe { let _ = KillTimer(Some(owner), 127); }
            assert!(REVIEW_ACTION.take().is_none());
            let [observed, file, _] = OBSERVED.take().unwrap();
            assert_eq!(observed, title);
            assert!(file.contains(&format!("cross-{index}.{ext}")));
            if let Some(old) = old_worker {
                assert!(REPLAY.take().is_none() && CONFIRM_SURVIVED.get());
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(old)), None); }
            }
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
            assert!(owned_popup(owner).is_none());
            assert!(!state.model_session.has_request() && !state.model_session.has_review());
            assert_eq!(stamp(), before);
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), before);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            old_worker = Some(worker);
        }
    }
}

#[test]
fn native_openai_a038_empty_column_delete_menu() {
    window_tabs_test::on_worker_desktop("native_openai_a038_empty_column_delete_menu", || run_empty_column_delete_menu(false));
}

#[test]
fn native_openai_a038_hwp_reverse_consent_and_replay() {
    window_tabs_test::on_worker_desktop("native_openai_a038_hwp_reverse_consent_and_replay", || run_empty_column_delete_menu(true));
}

fn run_empty_column_delete_menu(reverse: bool) {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(
            owner, || "A038 empty column delete menu: consent, review and apply steps".to_owned());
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
        use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, ReplaceCellText, TextPosition};
        let at = TextPosition { paragraph: fixture::BODY, byte: 0 };
        let blank = editor.create_document().unwrap();
        let created = editor.insert_table_with_width(blank, at, 2, 3, PageLength(18000)).unwrap();
        let mut parsed = created.version;
        for (column, replacement) in [(0, "한😀"), (2, "남은 셀")] {
            parsed = editor.replace_cell_text(ReplaceCellText {
                version: parsed,
                range: CellTextRange { paragraph: CellParagraph { table: created.table, row: 0, column, paragraph: 0 }, bytes: 0..0 },
                replacement,
            }).unwrap().version;
        }
        let reverse_seed = if reverse {
            use jueony_editor_native::{TableColumnSide, TableSpanEdit};
            let blank = editor.create_document().unwrap();
            let made = editor.insert_table_with_width(blank, at, 2, 2, PageLength(18_000)).unwrap();
            let mut version = made.version;
            for (row, column, replacement) in [(0, 0, "병합🙂"), (0, 1, "위"), (1, 1, "아래")] {
                let paragraph = CellParagraph { table: made.table, row, column, paragraph: 0 };
                version = editor.replace_cell_text(ReplaceCellText {
                    version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            let merged = editor.edit_table_span(version, made.table, TableSpanEdit::Merge { start: (0, 0), end: (1, 0) }).unwrap();
            let merged_bytes = editor.encode_document(merged, DocumentFormat::Hwp).unwrap();
            let baseline = editor.open_document(&merged_bytes).unwrap();
            let baseline_layout = editor.page_layout(baseline, 0..1).unwrap();
            let added = editor.insert_table_column(baseline, made.table, 0, TableColumnSide::Right).unwrap();
            let xml = editor.encode_document(added.version, DocumentFormat::Hwpx).unwrap();
            let xml_source = scratch.path().join("merged-central-empty.hwpx");
            std::fs::write(&xml_source, &xml).unwrap();
            let xml_version = editor.open_file(xml_source.clone()).unwrap();
            let xml_table = editor.tables(xml_version, fixture::BODY).unwrap()[0];
            let layout = editor.page_layout(xml_version, 0..1).unwrap();
            assert_eq!(layout.total_pages, 1);
            assert_eq!(layout.pages[0].merged_cells.iter().map(|region| (region.table, region.row, region.column))
                .collect::<Vec<_>>(), [(xml_table, 0, 0)]);
            for (row, column, text) in [(0, 1, ""), (1, 1, ""), (0, 2, "위"), (1, 2, "아래")] {
                assert_eq!(editor.cell_paragraph(xml_version, CellParagraph {
                    table: xml_table, row, column, paragraph: 0,
                }), Ok(text));
            }
            assert!(state.create_document_tab(owner, Some(xml_source.clone())));
            window_tabs_test::click_table_cell(&window, 0, 1, false);
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let before = stamp();
            // N007: the converted HWPX has no recorded insert to reverse. Its blank middle column
            // beside the vertical merge comes out through the merged grid edit, which a same-format
            // save proves before the review: consent, apply, a replayed worker timer and one undo.
            let call = json!({"type":"function_call","status":"completed","call_id":"call_grid","name":TOOL,"arguments":"{\"slot\":0}"});
            let payload = serde_json::to_vec(&json!({"status":"completed","output":[call]})).unwrap();
            let (release, gate) = mpsc::channel();
            let (port, wire, server) = openai_server_with_response_gate(payload, false, Some(gate));
            OPENAI_WIRE.set(Some(port));
            set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                || menu(owner, MenuCommand::ModelDeleteEmptyColumn));
            set_institutional_policy_fixture(None);
            assert!(state.model_session.has_request(), "converted HWPX: {:?}", state.preview.borrow().notice());
            let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            assert_eq!(sent["input"], PROMPT);
            assert_eq!(sent["tool_choice"], json!({"type":"function","name":TOOL}));
            release.send(()).unwrap();
            server.join().unwrap();
            wait_for_worker(state);
            let worker = state.model_session.test_worker().unwrap().id;
            REVIEW_ACTION.set(Some((true, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
            unsafe { let _ = KillTimer(Some(owner), 127); }
            assert!(REVIEW_ACTION.take().is_none(), "converted HWPX: the review opened and was approved");
            let [title, old, proposed] = OBSERVED.take().unwrap();
            assert_eq!(title, "AI 빈 열 삭제 확인");
            assert!(old.contains("merged-central-empty.hwpx"), "{old}");
            assert!(proposed.contains("선택한 빈 열 삭제 (2열)") && proposed.contains("병합 셀 구조 유지"), "{proposed}");
            let mut queued = MSG::default();
            if unsafe { PeekMessageW(&mut queued, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&queued); }
            }
            let applied = stamp();
            assert_eq!(applied.revision, before.revision + 1, "converted HWPX: one applied revision");
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
            assert_eq!(stamp(), applied, "converted HWPX: the replayed worker timer changes nothing");
            assert!(!state.model_session.has_request() && !state.model_session.has_review());
            {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                assert_eq!(page.merged_cells.iter().map(|region| (region.table, region.row, region.column))
                    .collect::<Vec<_>>(), [(xml_table, 0, 0)], "converted HWPX: the vertical merge stays");
                assert!(page.table_cells.iter().all(|region| region.table == xml_table));
                let mut cells: Vec<_> = page.table_cells.iter().map(|region| (region.row, region.column)).collect();
                cells.sort();
                assert_eq!(cells, [(0, 1), (1, 1)], "converted HWPX: the blank column is gone");
                let words = |row: u16| -> String {
                    let bounds = page.table_cells.iter().find(|region| (region.row, region.column) == (row, 1)).unwrap().bounds;
                    page.text.iter().filter(|run| {
                        let (x, y) = (run.bounds.x + run.bounds.width / 2.0, run.bounds.y + run.bounds.height / 2.0);
                        x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
                    }).map(|run| run.text.as_str()).collect()
                };
                assert_eq!((words(0), words(1)), ("위".to_owned(), "아래".to_owned()), "converted HWPX: the last column moved left");
            }
            // Undo moves forward to a new revision of the same document; a second Undo finds no history.
            menu(owner, MenuCommand::Undo);
            let undone = stamp();
            assert_eq!((undone.document, undone.revision), (before.document, applied.revision + 1), "converted HWPX: one undo");
            assert_eq!(state.preview.borrow().page().unwrap(), &layout.pages[0]);
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), undone, "converted HWPX: the delete was the only history entry");
            assert_eq!(std::fs::read(xml_source).unwrap(), xml);
            Some((editor.encode_document(added.version, DocumentFormat::Hwp).unwrap(), baseline_layout))
        } else {
            None
        };
        let plain = editor.encode_document(parsed, DocumentFormat::Hwpx).unwrap();
        let protected = editor.open_document(&fixture::protect_first_cell(&plain)).unwrap();
        for (format, ext, caption) in [
            (DocumentFormat::Hwp, "hwp", include_bytes!("../tests/fixtures/object-stories.hwp").as_slice()),
            (DocumentFormat::Hwpx, "hwpx", include_bytes!("../tests/fixtures/object-stories.hwpx").as_slice()),
        ].into_iter().filter(|_| !reverse) {
            let plain = editor.encode_document(parsed, format).unwrap();
            let protected = editor.encode_document(protected, format).unwrap();
            for (case, bytes, row, column) in [
                ("nonempty", plain.as_slice(), 0, 0), ("nonempty-neighbor", plain.as_slice(), 1, 0),
                ("last", plain.as_slice(), 0, 2), ("protected", protected.as_slice(), 0, 1), ("caption", caption, 0, 0),
            ] {
                let path = scratch.path().join(format!("rejected-{case}.{ext}"));
                std::fs::write(&path, bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                window_tabs_test::click_table_cell(&window, row, column, false);
                let before = state.preview.borrow().page_with_version().unwrap().0;
                menu(owner, MenuCommand::ModelDeleteEmptyColumn);
                assert!(!state.model_session.has_request());
                menu(owner, MenuCommand::Undo);
                assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
        }
        for (case, format, ext) in [
            ("deny", DocumentFormat::Hwpx, "hwpx"), ("policy", DocumentFormat::Hwpx, "hwpx"),
            ("stale-before-send", DocumentFormat::Hwpx, "hwpx"),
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
        ].into_iter().filter(|(case, format, _)| !reverse
            || (*format == DocumentFormat::Hwp && matches!(*case, "apply" | "identity" | "readonly-late")))
            .chain(reverse.then_some(("decline", DocumentFormat::Hwp, "hwp")))
        {
            let original = match &reverse_seed {
                Some((bytes, _)) => bytes.clone(),
                None => editor.encode_document(parsed, format).unwrap(),
            };
            let grid_protection = matches!(case, "readonly-late" | "identity" | "workspace-late");
            let directory = if grid_protection { scratch.path().join("grid-protection") } else { scratch.path().to_owned() };
            std::fs::create_dir_all(&directory).unwrap();
            let path = directory.join(format!("{case}.{ext}"));
            std::fs::write(&path, &original).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            window_tabs_test::click_table_cell(&window, 0, 1, false);
            let command = MenuCommand::ModelDeleteEmptyColumn;
            let invoke = || menu(owner, command);
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let before = stamp();
            let original_page = state.preview.borrow().page().unwrap().clone();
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
            if case == "stale-before-send" {
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                listener.set_nonblocking(true).unwrap();
                let port = listener.local_addr().unwrap().port();
                OPENAI_WIRE.set(Some(port));
                set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                let edit = Box::new(move || {
                    let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                    assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
                });
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, Some(edit), invoke);
                set_institutional_policy_fixture(None);
                assert_eq!(OPENAI_WIRE.take(), Some(port));
                assert!(listener.accept().is_err());
                assert!(!state.model_session.has_request());
                assert_eq!(stamp().revision, before.revision + 1);
                assert_eq!(state.preview.borrow().notice(), Some("확인한 셀이나 문서가 바뀌어 전송하지 않았습니다."));
                continue;
            }
            let args = match case { "coordinates" => json!({"slot":0,"column":1}), "address" => json!({"slot":0,"address":{"section":0,"control":0}}), _ => json!({"slot":0}) };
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
                super::row_delete_wire::approve_after_target_changes(state, owner, worker, case, format);
                assert_eq!(std::fs::read(path).unwrap(), original);
                continue;
            }
            let apply = matches!(case, "apply" | "readonly-late" | "identity");
            REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
            unsafe { let _ = KillTimer(Some(owner), 127); }
            let skipped_review = matches!(case, "stale" | "tab" | "revision" | "workspace-late")
                || (reverse && matches!(case, "readonly-late" | "identity"));
            assert_eq!(REVIEW_ACTION.take().is_some(), skipped_review);
            if skipped_review {
                assert_eq!(stamp(), active);
            } else {
                let [title, old, proposed] = OBSERVED.take().unwrap();
                assert_eq!(title, "AI 빈 열 삭제 확인");
                assert!(old.contains(&format!("{case}.{ext}")));
                assert!(proposed.contains("선택한 빈 열 삭제 (2열)"));
            }
            if case == "apply" && reverse {
                assert_eq!(stamp().revision, before.revision + 1);
                let applied = stamp();
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                assert_eq!(stamp(), applied);
                let output = scratch.path().join("reversed.hwp");
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let saved = editor.open_file(output).unwrap();
                assert_eq!(&editor.page_layout(saved, 0..1).unwrap(), &reverse_seed.as_ref().unwrap().1);
                menu(owner, MenuCommand::Undo);
                assert_eq!(state.preview.borrow().page().unwrap(), &original_page);
                let undone = stamp();
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), undone);
            } else if case == "apply" {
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
                    assert!(layout.pages[0].table_cells.iter()
                        .all(|cell| (cell.bounds.width * 75.0).round() == 6000.0));
                    for row in 0..2 {
                        for column in 0..(cells / 2) as u16 {
                            let address = CellParagraph { row, column, ..cell };
                            let source = CellParagraph {
                                column: column + u16::from(phase == "changed" && column >= 1), ..address
                            };
                            assert_eq!(editor.table_cell_size(version, address).unwrap(), editor.table_cell_size(initial, source).unwrap());
                            assert_eq!(editor.cell_paragraph(version, address).unwrap(), editor.cell_paragraph(initial, source).unwrap());
                        }
                    }
                    assert_eq!(editor.cell_paragraph(version, cell), Ok("한😀"));
                    assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph { column: 1, ..cell }), Ok(if phase == "changed" { "남은 셀" } else { "" }));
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
        verify_cross_request_cancellation(&window, scratch.path(), &policy);
        FIXTURE.take();
}
