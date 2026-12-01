use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "insert_simple_table_column";
const PROMPT: &str = "로컬에서 지정한 빈 열 삽입을 제안하세요.";

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
fn native_openai_a036_hwp_merged_column_consent_and_replay() {
    use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, Paragraph, ReplaceCellText, TableSpanEdit, TextPosition};
    window_tabs_test::on_worker_desktop("native_openai_a036_hwp_merged_column_consent_and_replay", || {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        window.draw_initial_frame().unwrap();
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
        let blank = editor.create_document().unwrap();
        let made = editor.insert_table_with_width(blank, TextPosition {
            paragraph: Paragraph { section: 0, index: 0 }, byte: 0,
        }, 2, 2, PageLength(18_000)).unwrap();
        let table = made.table;
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        let mut version = made.version;
        for (address, replacement) in [(cell(0, 0), "병합🙂"), (cell(0, 1), "위"), (cell(1, 1), "아래")] {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph: address, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        let merged = editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end: (1, 0) }).unwrap();
        let original = editor.encode_document(merged, DocumentFormat::Hwp).unwrap();
        let source = scratch.path().join("merged.hwp");
        std::fs::write(&source, &original).unwrap();
        assert!(state.create_document_tab(hwnd, Some(source.clone())));
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        let before = stamp();
        let baseline = state.preview.borrow().page().unwrap().clone();
        for apply in [false, true] {
            window_tabs_test::click_table_cell(&window, 0, 0, true);
            assert_eq!(state.preview.borrow().selected_merged_cell(), Some(cell(0, 0)));
            let payload = serde_json::to_vec(&json!({"status":"completed","output":[{
                "type":"function_call","status":"completed","call_id":"merged_grid","name":TOOL,
                "arguments":json!({"slot":0}).to_string()
            }]})).unwrap();
            let (port, wire, server) = openai_server_with_response_gate(payload, false, None);
            OPENAI_WIRE.set(Some(port));
            set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
            with_review_driver(hwnd, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                || menu(hwnd, MenuCommand::ModelInsertSimpleColumn));
            set_institutional_policy_fixture(None);
            let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            assert_eq!(sent["input"], PROMPT);
            assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
            assert_eq!(sent["tools"][0]["parameters"], json!({
                "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                "required":["slot"],"additionalProperties":false
            }));
            server.join().unwrap();
            wait_for_worker(state);
            let worker = state.model_session.test_worker().unwrap().id;
            REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(hwnd), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            unsafe { SendMessageW(hwnd, WM_TIMER, Some(WPARAM(worker)), None); }
            unsafe { let _ = KillTimer(Some(hwnd), 127); }
            assert!(REVIEW_ACTION.take().is_none());
            assert_eq!(OBSERVED.take().unwrap()[0], "AI 빈 열 추가 확인");
            assert_eq!(stamp().revision, before.revision + u64::from(apply));
            let current = stamp();
            unsafe { SendMessageW(hwnd, WM_TIMER, Some(WPARAM(worker)), None); }
            assert_eq!(stamp(), current);
        }
        let edited = state.preview.borrow().page().unwrap().clone();
        assert_eq!(edited.merged_cells, baseline.merged_cells);
        let copy = scratch.path().join("merged-copy.hwp");
        state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
        let saved = editor.open_file(copy).unwrap();
        assert_eq!(editor.page_layout(saved, 0..1).unwrap().pages[0], edited);
        for (address, value) in [(cell(0, 1), ""), (cell(1, 1), ""), (cell(0, 2), "위"), (cell(1, 2), "아래")] {
            assert_eq!(editor.cell_paragraph(saved, address), Ok(value));
        }
        menu(hwnd, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().page().unwrap(), &baseline);
        let undone = stamp();
        menu(hwnd, MenuCommand::Undo);
        assert_eq!(stamp(), undone);
        assert_eq!(std::fs::read(source).unwrap(), original);
        FIXTURE.take();
    });
}

#[test]
fn native_n007_hwp_disjoint_column_manual_menu() {
    use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, ReplaceCellText, TableSpanEdit, TextPosition};
    use std::fs;

    fn column_paragraph_ids(bytes: &[u8]) -> std::collections::BTreeMap<(u16, u16), u32> {
        use std::io::{Cursor, Read};
        let mut input = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut section = String::new();
        input.by_name("Contents/section0.xml").unwrap().read_to_string(&mut section).unwrap();
        let xml = roxmltree::Document::parse(&section).unwrap();
        xml.descendants().filter(|node| node.has_tag_name("tc")).map(|cell| {
            let address = cell.children().find(|node| node.has_tag_name("cellAddr")).unwrap();
            let row = address.attribute("rowAddr").unwrap().parse().unwrap();
            let col = address.attribute("colAddr").unwrap().parse().unwrap();
            let mut paragraphs = cell.descendants().filter(|node| node.has_tag_name("p"));
            let id = paragraphs.next().unwrap().attribute("id").unwrap().parse().unwrap();
            assert!(paragraphs.next().is_none());
            ((row, col), id)
        }).collect()
    }

    window_tabs_test::on_worker_desktop("native_n007_hwp_disjoint_column_manual_menu", || {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        let folder = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: folder.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        window.draw_initial_frame().unwrap();

        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let created = editor.insert_table_with_width(blank, TextPosition {
            paragraph: fixture::BODY, byte: 0,
        }, 2, 2, PageLength(18_000)).unwrap();
        let table = created.table;
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        let mut version = created.version;
        for (address, replacement) in [(cell(0, 0), "병합🙂"), (cell(0, 1), "위"), (cell(1, 1), "아래")] {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph: address, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        let merged = editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end: (1, 0) }).unwrap();
        let xml = editor.encode_document(merged, DocumentFormat::Hwpx).unwrap();
        let protected = editor.open_document(&fixture::protect_first_cell(&xml)).unwrap();
        let protected = editor.encode_document(protected, DocumentFormat::Hwp).unwrap();
        let binary = editor.encode_document(merged, DocumentFormat::Hwp).unwrap();
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        let click = |column, merged| window_tabs_test::click_table_cell(&window, 0, column, merged);
        for (name, bytes) in [("protected.hwp", &protected)] {
            let path = folder.path().join(name);
            fs::write(&path, bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            click(1, false);
            let before = stamp();
            menu(owner, MenuCommand::InsertColumnLeft);
            assert_eq!(stamp(), before, "{name}");
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), before, "{name}");
            assert_eq!(&fs::read(path).unwrap(), bytes);
        }
        // A converted HWPX package numbers its paragraphs again on every save. Its merged column
        // insertion falls back to the verified grid edit, proved by its own HWPX save.
        {
            let path = folder.path().join("hwp5-origin.hwpx");
            fs::write(&path, &xml).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            let original_page = state.preview.borrow().page().unwrap().clone();
            click(1, false);
            let before = stamp();
            menu(owner, MenuCommand::InsertColumnLeft);
            assert_eq!(stamp().revision, before.revision + 1, "hwp5-origin.hwpx: {:?}", state.preview.borrow().notice());
            assert_eq!(state.preview.borrow().page().unwrap().merged_cells.len(), original_page.merged_cells.len());
            menu(owner, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &original_page);
            assert_eq!(fs::read(path).unwrap(), xml);
        }

        let ordinary = {
            let mut input = zip::ZipArchive::new(std::io::Cursor::new(&xml)).unwrap();
            let marker = "META-INF/rhwp-hwp5-origin";
            assert!(input.by_name(marker).is_ok());
            let mut output = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for index in 0..input.len() {
                let entry = input.by_index(index).unwrap();
                if entry.name() != marker { output.raw_copy_file(entry).unwrap(); }
            }
            output.finish().unwrap().into_inner()
        };
        for (ext, bytes) in [("hwp", &binary), ("hwpx", &ordinary)] {
            let source = folder.path().join(format!("original.{ext}"));
            fs::write(&source, bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(source.clone())));
            let original = stamp();
            let original_page = state.preview.borrow().page().unwrap().clone();
            click(1, false);
            menu(owner, MenuCommand::InsertColumnLeft);
            assert_eq!(stamp().revision, original.revision + 1, "{ext}: {:?}; direct insertion: {:?}; source cell IDs: {:?}",
                state.preview.borrow().notice(), {
                    let probe = editor.open_document(bytes).unwrap();
                    editor.insert_table_column(probe, table, 1, jueony_editor_native::TableColumnSide::Left).err()
                }, (ext == "hwpx").then(|| column_paragraph_ids(bytes)));
            let added_page = state.preview.borrow().page().unwrap().clone();
            assert_eq!(added_page.merged_cells, original_page.merged_cells);
            assert_eq!(added_page.table_cells.len(), 4);
            let added_file = folder.path().join(format!("added.{ext}"));
            state.preview.borrow_mut().save_new_file(added_file.clone()).unwrap();
            let added_bytes = fs::read(&added_file).unwrap();
            let saved = editor.open_file(added_file.clone()).unwrap();
            assert_eq!(editor.cell_paragraph(saved, cell(0, 1)), Ok(""));
            assert_eq!(editor.cell_paragraph(saved, cell(1, 1)), Ok(""));
            assert_eq!(editor.cell_paragraph(saved, cell(0, 2)), Ok("위"));
            assert_eq!(editor.cell_paragraph(saved, cell(1, 2)), Ok("아래"));
            assert_eq!(editor.page_layout(saved, 0..1).unwrap().pages[0], added_page);
            menu(owner, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &original_page);
            let undone = stamp();
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), undone);

            // Open the actual saved bytes in a separate tab before reverse deletion.
            let reopened_path = folder.path().join(format!("reopened.{ext}"));
            fs::write(&reopened_path, &added_bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(reopened_path.clone())));
            assert_eq!(state.preview.borrow().page().unwrap(), &added_page);
            let reopened = stamp();
            for (column, merged) in [(0, true), (2, false)] {
                click(column, merged);
                menu(owner, MenuCommand::DeleteTableColumn);
                assert_eq!(stamp(), reopened);
            }
            click(1, false);
            menu(owner, MenuCommand::DeleteTableColumn);
            assert_eq!(stamp().revision, reopened.revision + 1);
            assert_eq!(state.preview.borrow().page().unwrap(), &original_page);
            menu(owner, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &added_page);
            let undone = stamp();
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), undone);
            menu(owner, MenuCommand::Redo);
            assert_eq!(state.preview.borrow().page().unwrap(), &original_page);
            let restored_file = folder.path().join(format!("restored.{ext}"));
            state.preview.borrow_mut().save_new_file(restored_file.clone()).unwrap();
            let restored = editor.open_file(restored_file.clone()).unwrap();
            assert_eq!(editor.page_layout(restored, 0..1).unwrap().pages[0], original_page);
            assert_eq!(editor.cell_paragraph(restored, cell(0, 1)), Ok("위"));
            assert_eq!(editor.cell_paragraph(restored, cell(1, 1)), Ok("아래"));
            if ext == "hwpx" {
                let source_ids = column_paragraph_ids(bytes);
                let added_ids = column_paragraph_ids(&added_bytes);
                assert_eq!(source_ids.len(), 3);
                assert_eq!(added_ids.len(), 5);
                for ((row, column), id) in &source_ids {
                    let moved = if *column == 1 { 2 } else { 0 };
                    assert_eq!(added_ids[&(*row, moved)], *id);
                }
                let old_ids: std::collections::HashSet<_> = source_ids.values().collect();
                let new = [added_ids[&(0, 1)], added_ids[&(1, 1)]];
                assert_ne!(new[0], new[1]);
                assert!(new.iter().all(|id| !old_ids.contains(id)));
                assert_eq!(column_paragraph_ids(&fs::read(restored_file).unwrap()), source_ids);
            }
            assert_eq!(fs::read(reopened_path).unwrap(), added_bytes);
            assert_eq!(fs::read(added_file).unwrap(), added_bytes);
            assert_eq!(&fs::read(source).unwrap(), bytes);
        }
        FIXTURE.take();
    });
}

#[test]
fn native_n007_a036_merged_owner_evidence_rejects_changed_selection() {
    use jueony_editor_native::{Paragraph, TableSpanEdit};

    window_tabs_test::on_worker_desktop("native_n007_a036_merged_owner_evidence_rejects_changed_selection", || {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        window.draw_initial_frame().unwrap();

        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/narrow-table.hwpx")).unwrap();
        let table = (0..3).find_map(|index| editor.tables(seed, Paragraph { section: 0, index }).ok()?.first().copied()).unwrap();
        let merged = editor.edit_table_span(seed, table, TableSpanEdit::Merge { start: (0, 0), end: (1, 0) }).unwrap();
        let open = |name, format| {
            let bytes = editor.encode_document(merged, format).unwrap();
            let file = scratch.path().join(name);
            std::fs::write(&file, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(file.clone())));
            (file, bytes)
        };
        let click = |column, merged| window_tabs_test::click_table_cell(&window, 0, column, merged);
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        let (source, original) = open("owner.hwp", DocumentFormat::Hwp);
        let version = stamp();
        click(0, true);
        let captured = state.preview.borrow().capture_a036_merged_column_owner_for_test().unwrap();
        assert_eq!((captured.cell.table, captured.cell.row, captured.cell.column), (table, 0, 0));
        assert!(state.preview.borrow().verify_a036_merged_column_owner_for_test(&captured).is_ok());
        assert!(state.preview.borrow().prepare_agent_simple_column(state.active_document_tab()).is_err());
        click(1, false);
        assert!(state.preview.borrow().single_table_cell_target().is_some());
        assert!(state.preview.borrow().capture_a036_merged_column_owner_for_test().is_none());
        assert_eq!(state.preview.borrow().verify_a036_merged_column_owner_for_test(&captured),
            Err(crate::agent_review::AgentEditError::ChangedContext));
        assert!(state.preview.borrow().prepare_agent_simple_column(state.active_document_tab()).is_err());
        assert_eq!(stamp(), version);
        menu(owner, MenuCommand::Undo);
        assert_eq!(stamp(), version);
        assert_eq!(std::fs::read(&source).unwrap(), original);

        let (same_path, same_bytes) = open("other.hwp", DocumentFormat::Hwp);
        click(0, true);
        assert!(state.preview.borrow().capture_a036_merged_column_owner_for_test().is_some());
        assert_eq!(state.preview.borrow().verify_a036_merged_column_owner_for_test(&captured),
            Err(crate::agent_review::AgentEditError::ChangedContext));
        assert_eq!(same_bytes, original);
        assert_eq!(std::fs::read(same_path).unwrap(), original);
        let (xml_path, xml) = open("owner.hwpx", DocumentFormat::Hwpx);
        click(0, true);
        assert!(state.preview.borrow().capture_a036_merged_column_owner_for_test().is_none());
        assert_eq!(std::fs::read(xml_path).unwrap(), xml);
        FIXTURE.take();
    });
}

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

/// N007: AI column insertion and blank-column deletion beside a merged title, in both formats.
#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
fn native_openai_n007_merged_title_column_insert_and_delete() {
    use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, Paragraph, ReplaceCellText, TableSpanEdit, TextPosition};
    window_tabs_test::on_worker_desktop("native_openai_n007_merged_title_column_insert_and_delete", || {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        window.draw_initial_frame().unwrap();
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
        let blank = editor.create_document().unwrap();
        let made = editor.insert_table_with_width(blank, TextPosition {
            paragraph: Paragraph { section: 0, index: 0 }, byte: 0,
        }, 3, 3, PageLength(27_000)).unwrap();
        let table = made.table;
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        let mut version = made.version;
        for (row, height) in [(0, 2400), (1, 2600), (2, 2800)] {
            let (width, _) = editor.table_cell_size(version, cell(row, 0)).unwrap();
            version = editor.set_table_cell_size(version, cell(row, 0), (width, PageLength(height))).unwrap();
        }
        for (address, replacement) in [(cell(0, 0), "제목🙂"), (cell(1, 0), "가"), (cell(1, 1), "나"), (cell(1, 2), "다"),
            (cell(2, 0), "라"), (cell(2, 1), "마"), (cell(2, 2), "바")] {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph: address, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        let merged = editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 2) }).unwrap();
        let run = |command: MenuCommand, tool: &str, prompt: &str, title: &str| {
            let payload = serde_json::to_vec(&json!({"status":"completed","output":[{
                "type":"function_call","status":"completed","call_id":"merged_title","name":tool,
                "arguments":json!({"slot":0}).to_string()
            }]})).unwrap();
            let (port, wire, server) = openai_server_with_response_gate(payload, false, None);
            OPENAI_WIRE.set(Some(port));
            set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
            with_review_driver(hwnd, ProviderId::OpenAiResponses, Some(MODEL), None, None, || menu(hwnd, command));
            set_institutional_policy_fixture(None);
            let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            assert_eq!(sent["input"], prompt);
            server.join().unwrap();
            wait_for_worker(state);
            let worker = state.model_session.test_worker().unwrap().id;
            REVIEW_ACTION.set(Some((true, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(hwnd), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            unsafe { SendMessageW(hwnd, WM_TIMER, Some(WPARAM(worker)), None); }
            unsafe { let _ = KillTimer(Some(hwnd), 127); }
            assert!(REVIEW_ACTION.take().is_none());
            assert_eq!(OBSERVED.take().unwrap()[0], title);
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(merged, format).unwrap();
            let source = scratch.path().join(format!("merged-title.{ext}"));
            std::fs::write(&source, &original).unwrap();
            assert!(state.create_document_tab(hwnd, Some(source.clone())));
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let before = stamp();
            let baseline = state.preview.borrow().page().unwrap().clone();

            window_tabs_test::click_table_cell(&window, 1, 1, false);
            run(MenuCommand::ModelInsertSimpleColumn, TOOL, PROMPT, "AI 빈 열 추가 확인");
            assert_eq!(stamp().revision, before.revision + 1, "{ext}");
            let widened = state.preview.borrow().page().unwrap().clone();
            let title = |page: &jueony_editor_native::DocumentPage| {
                let [owner] = page.merged_cells.as_slice() else { panic!("{ext}: one merged title") };
                (owner.row, owner.column, owner.bounds.width)
            };
            let (row, column, width) = title(&widened);
            assert_eq!((row, column), (0, 0), "{ext}");
            assert!(width > title(&baseline).2 + 1.0, "{ext}: the title widened");
            let copy = scratch.path().join(format!("widened.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let saved = editor.open_file(copy).unwrap();
            let saved_table = editor.tables(saved, Paragraph { section: 0, index: 0 }).unwrap()[0];
            for (row, column, value) in [(1, 1, "나"), (1, 2, ""), (1, 3, "다"), (2, 1, "마"), (2, 2, ""), (2, 3, "바")] {
                let address = CellParagraph { table: saved_table, row, column, paragraph: 0 };
                assert_eq!(editor.cell_paragraph(saved, address), Ok(value), "{ext} {row},{column}");
            }

            window_tabs_test::click_table_cell(&window, 1, 2, false);
            run(MenuCommand::ModelDeleteEmptyColumn, "delete_empty_table_column",
                "로컬에서 지정한 빈 열 삭제를 제안하세요.", "AI 빈 열 삭제 확인");
            assert_eq!(stamp().revision, before.revision + 2, "{ext}");
            assert_eq!(state.preview.borrow().page().unwrap(), &baseline, "{ext}");
            menu(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &widened, "{ext}");
            menu(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &baseline, "{ext}");
            assert_eq!(std::fs::read(source).unwrap(), original, "{ext}");
        }
        FIXTURE.take();
    });
}

/// N010: the Agent proposes the locally prepared fixed-value fill of a selected row, in both formats.
#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
fn native_openai_n010_copy_fill_applies_the_reviewed_values_in_both_formats() {
    use jueony_editor_native::{CellParagraph, CellTextRange, Paragraph, ReplaceCellText, TextPosition};
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_F5, VK_RIGHT};
    window_tabs_test::on_worker_desktop("native_openai_n010_copy_fill_applies_the_reviewed_values_in_both_formats", || {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        window.draw_initial_frame().unwrap();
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
        let blank = editor.create_document().unwrap();
        let anchor = Paragraph { section: 0, index: 0 };
        let mut version = editor.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 3).unwrap();
        let table = editor.tables(version, anchor).unwrap()[0];
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        for (address, replacement) in [(cell(0, 0), "결재"), (cell(1, 2), "보존")] {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph: address, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(version, format).unwrap();
            let source = scratch.path().join(format!("copy-fill.{ext}"));
            std::fs::write(&source, &original).unwrap();
            assert!(state.create_document_tab(hwnd, Some(source.clone())));
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let count = || state.preview.borrow().page().unwrap().text.iter().filter(|run| run.text == "결재").count();
            let before = stamp();
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            for key in [VK_F5, VK_RIGHT, VK_RIGHT] {
                window_tabs_test::shortcut(state, hwnd, key.0, false, false);
            }
            for apply in [false, true] {
                let payload = serde_json::to_vec(&json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"copy_fill","name":"fill_table_copies",
                    "arguments":json!({"slot":0}).to_string()
                }]})).unwrap();
                let (port, wire, server) = openai_server_with_response_gate(payload, false, None);
                OPENAI_WIRE.set(Some(port));
                set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                with_review_driver(hwnd, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || menu(hwnd, MenuCommand::ModelCopyFill));
                set_institutional_policy_fixture(None);
                let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert_eq!(sent["input"], jueony_editor_native::model_runtime::OpenAiResponses::COPY_FILL_PROMPT);
                assert_eq!(sent["tools"][0]["name"], "fill_table_copies");
                // The seed text stays on the computer.
                assert!(!sent.to_string().contains("결재"));
                server.join().unwrap();
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                unsafe { SendMessageW(hwnd, WM_TIMER, Some(WPARAM(worker)), None); }
                unsafe { let _ = KillTimer(Some(hwnd), 127); }
                assert!(REVIEW_ACTION.take().is_none());
                let [_, old, new] = OBSERVED.take().unwrap();
                assert!(old.contains("같은 값 복사") && old.contains("(빈 셀)"), "{ext}: {old}");
                assert!(new.contains("1행 3열 · 결재"), "{ext}: {new}");
                let mut msg = MSG::default();
                if unsafe { PeekMessageW(&mut msg, Some(hwnd), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool() {
                    unsafe { DispatchMessageW(&msg); }
                }
                assert_eq!(stamp().revision, before.revision + u64::from(apply), "{ext}");
                assert_eq!(count(), if apply { 3 } else { 1 }, "{ext}");
            }
            let copy = scratch.path().join(format!("copied.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let saved = editor.open_file(copy).unwrap();
            let saved_table = editor.tables(saved, anchor).unwrap()[0];
            for (row, column, value) in [(0, 1, "결재"), (0, 2, "결재"), (1, 2, "보존")] {
                let address = CellParagraph { table: saved_table, row, column, paragraph: 0 };
                assert_eq!(editor.cell_paragraph(saved, address), Ok(value), "{ext} {row},{column}");
            }
            menu(hwnd, MenuCommand::Undo);
            assert_eq!(count(), 1, "{ext}");
            assert_eq!(std::fs::read(source).unwrap(), original, "{ext}");
        }
        FIXTURE.take();
    });
}

/// N010: the monthly Agent date fill below a merged title, in both formats.
#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
fn native_openai_n010_month_fill_beside_a_merged_title_in_both_formats() {
    use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, Paragraph, ReplaceCellText, TableSpanEdit, TextPosition};
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_F5, VK_RIGHT};
    window_tabs_test::on_worker_desktop("native_openai_n010_month_fill_beside_a_merged_title_in_both_formats", || {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        window.draw_initial_frame().unwrap();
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
        let blank = editor.create_document().unwrap();
        let anchor = Paragraph { section: 0, index: 0 };
        let made = editor.insert_table_with_width(blank, TextPosition { paragraph: anchor, byte: 0 }, 3, 3, PageLength(30_000)).unwrap();
        let table = made.table;
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        let mut version = made.version;
        for (row, height) in [(0, 2400), (1, 2600), (2, 2800)] {
            let (width, _) = editor.table_cell_size(version, cell(row, 0)).unwrap();
            version = editor.set_table_cell_size(version, cell(row, 0), (width, PageLength(height))).unwrap();
        }
        for (address, replacement) in [(cell(0, 0), "일정표"), (cell(1, 0), "2024.01.31"), (cell(2, 0), "2024.02.29")] {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph: address, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        let merged = editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 2) }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(merged, format).unwrap();
            let source = scratch.path().join(format!("merged-dates.{ext}"));
            std::fs::write(&source, &original).unwrap();
            assert!(state.create_document_tab(hwnd, Some(source.clone())));
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let before = stamp();
            let baseline = state.preview.borrow().page().unwrap().clone();
            window_tabs_test::click_table_cell(&window, 1, 0, false);
            for key in [VK_F5, VK_RIGHT, VK_RIGHT, VK_DOWN] {
                window_tabs_test::shortcut(state, hwnd, key.0, false, false);
            }
            let payload = serde_json::to_vec(&json!({"status":"completed","output":[{
                "type":"function_call","status":"completed","call_id":"merged_dates","name":"fill_month_dates",
                "arguments":json!({"slot":0}).to_string()
            }]})).unwrap();
            let (port, wire, server) = openai_server_with_response_gate(payload, false, None);
            OPENAI_WIRE.set(Some(port));
            set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
            with_review_driver(hwnd, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                || menu(hwnd, MenuCommand::ModelMonthFill));
            set_institutional_policy_fixture(None);
            let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            assert_eq!(sent["input"], jueony_editor_native::model_runtime::OpenAiResponses::MONTH_FILL_PROMPT);
            assert!(!sent.to_string().contains("2024"));
            server.join().unwrap();
            wait_for_worker(state);
            let worker = state.model_session.test_worker().unwrap().id;
            REVIEW_ACTION.set(Some((true, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(hwnd), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            unsafe { SendMessageW(hwnd, WM_TIMER, Some(WPARAM(worker)), None); }
            unsafe { let _ = KillTimer(Some(hwnd), 127); }
            assert!(REVIEW_ACTION.take().is_none());
            let [_, _, new] = OBSERVED.take().unwrap();
            assert!(new.contains("2024.03.31") && new.contains("2024.04.29"), "{ext}: {new}");
            let mut msg = MSG::default();
            if unsafe { PeekMessageW(&mut msg, Some(hwnd), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&msg); }
            }
            assert_eq!(stamp().revision, before.revision + 1, "{ext}");
            let filled = state.preview.borrow().page().unwrap().clone();
            assert_eq!(filled.merged_cells, baseline.merged_cells, "{ext}: the merged title keeps its place");
            let copy = scratch.path().join(format!("merged-dates-filled.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let saved = editor.open_file(copy).unwrap();
            let saved_table = editor.tables(saved, anchor).unwrap()[0];
            for (row, column, value) in [(1, 1, "2024.02.29"), (1, 2, "2024.03.31"), (2, 1, "2024.03.29"), (2, 2, "2024.04.29")] {
                let address = CellParagraph { table: saved_table, row, column, paragraph: 0 };
                assert_eq!(editor.cell_paragraph(saved, address), Ok(value), "{ext} {row},{column}");
            }
            menu(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &baseline, "{ext}");
            assert_eq!(std::fs::read(source).unwrap(), original, "{ext}");
        }
        FIXTURE.take();
    });
}
