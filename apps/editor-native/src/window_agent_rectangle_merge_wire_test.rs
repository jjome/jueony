use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use crate::profile_directory::MACRO_TEST_PROFILE;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "merge_table_cells";
const PROMPT: &str = "로컬에서 확인한 사각 셀 병합을 제안하세요.";

#[test]
fn native_openai_a005_rectangle_merge() {
    window_tabs_test::on_worker_desktop("native_openai_a005_rectangle_merge", || run_rectangle_merge(false));
}

#[test]
fn native_openai_a005_partial_hwpx_merge() {
    window_tabs_test::on_worker_desktop("native_openai_a005_partial_hwpx_merge", || run_rectangle_merge(true));
}

fn run_rectangle_merge(partial: bool) {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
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
        use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, Paragraph, ReplaceCellText, TextPosition};
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let text = if partial { "\n후속 본문\n" } else { "\n후속 본문" };
        let body = editor.paste_body(blank, at, at, text).unwrap().version;
        let axes = if partial { 3 } else { 2 };
        let table = editor.insert_table_with_width(body, at, axes, axes, PageLength(if partial { 27000 } else { 24000 })).unwrap();
        let mut seed = table.version;
        let front = table.table;
        let mut entries = vec![(front, 0, 0, "AA"), (front, 0, 1, "AB"), (front, 1, 0, "BA"), (front, 1, 1, "BB")];
        if partial {
            let separator = (1..=3).map(|index| Paragraph { section: 0, index })
                .find(|&p| editor.paragraph(seed, p) == Ok("후속 본문")).unwrap();
            let after = TextPosition { paragraph: Paragraph { index: separator.index + 1, ..separator }, byte: 0 };
            let sibling = editor.insert_table_with_width(seed, after, 1, 2, PageLength(18000)).unwrap();
            seed = sibling.version;
            entries.extend([(front, 0, 2, "AC"), (front, 1, 2, "BC"), (front, 2, 0, "CA"),
                (front, 2, 1, "CB"), (front, 2, 2, "CC"), (sibling.table, 0, 0, "XY"), (sibling.table, 0, 1, "XZ")]);
        }
        for &(table, row, column, text) in &entries {
            let cell = CellParagraph { table, row, column, paragraph: 0 };
            seed = editor.replace_cell_text(ReplaceCellText {
                version: seed, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: text,
            }).unwrap().version;
        }
        for row in 0..axes {
            let cell = CellParagraph { table: front, row, column: 0, paragraph: 0 };
            let (width, _) = editor.table_cell_size(seed, cell).unwrap();
            seed = editor.set_table_cell_size(seed, cell, (width, PageLength(5000))).unwrap();
        }
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(seed, format).unwrap();
            let cases: &[&str] = if partial && format == DocumentFormat::Hwp { &["unsupported"] }
                else if partial { &["coordinates", "stale", "decline", "join"] }
                else { &["deny", "policy", "coordinates", "duplicate", "stale", "decline", "join"] };
            for &case in cases {
                let path = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&path, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                window_tabs_test::click_table_cell(&window, 0, 0, false);
                menu(owner, MenuCommand::MarkMergeStart);
                window_tabs_test::click_table_cell(&window, 1, 1, false);
                let command = MenuCommand::ModelRectangleMerge;
                let stamp = || state.preview.borrow().page_with_version().unwrap().0;
                let before = stamp();
                let before_page = state.preview.borrow().page().unwrap().clone();
                if case == "unsupported" {
                    menu(owner, command);
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    assert_eq!(state.preview.borrow().page(), Some(&before_page));
                    assert_eq!(std::fs::read(&path).unwrap(), original);
                    continue;
                }
                if case == "deny" {
                    decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, || menu(owner, command));
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    assert_eq!(std::fs::read(&path).unwrap(), original);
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
                    assert_eq!(std::fs::read(&path).unwrap(), original);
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
                    assert_eq!(std::fs::read(&path).unwrap(), original);
                    continue;
                }
                let apply = case == "join";
                REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
                assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                unsafe { let _ = KillTimer(Some(owner), 127); }
                assert_eq!(REVIEW_ACTION.take().is_some(), case == "stale");
                if case != "stale" {
                    let [_, _, summary] = OBSERVED.take().unwrap();
                    assert!(summary.contains("네 문단"));
                }
                assert_eq!(stamp(), before);
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, apply);
                if apply {
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(stamp().revision, before.revision + 1);
                    for (phase, expected) in [("changed", 1), ("undo", 0)] {
                        if phase == "undo" { menu(owner, MenuCommand::Undo); }
                        let output = scratch.path().join(format!("{case}-{phase}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let version = editor.open_file(output).unwrap();
                        let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
                        assert_eq!(page.merged_cells.len(), expected);
                        assert!(page.text.iter().any(|run| run.text == "후속 본문"));
                        assert!(["AA", "AB", "BA", "BB"].iter().all(|text| page.text.iter().any(|run| run.text == *text)));
                        if phase == "changed" {
                            assert_eq!((page.merged_cells[0].table, page.merged_cells[0].row, page.merged_cells[0].column), (front, 0, 0));
                        } else if partial {
                            assert_eq!(page, &before_page);
                        }
                        if partial {
                            assert_eq!(page.tables, before_page.tables);
                            for &(table, row, column, text) in &entries[4..] {
                                let find = |page: &jueony_editor_native::DocumentPage| {
                                    page.table_cells.iter().find(|cell| (cell.table, cell.row, cell.column) == (table, row, column))
                                        .map(|cell| cell.bounds).unwrap()
                                };
                                assert_eq!(find(page), find(&before_page));
                                assert_eq!(editor.cell_paragraph(version, CellParagraph { table, row, column, paragraph: 0 }), Ok(text));
                            }
                        }
                    }
                    let undone = stamp();
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(stamp(), undone);
                }
                assert!(std::fs::read(path).unwrap() == original);
            }
        }
        FIXTURE.take();
        MACRO_TEST_PROFILE.take();
}
