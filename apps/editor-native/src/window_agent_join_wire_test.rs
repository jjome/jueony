use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::{CellParagraph, Paragraph, model_runtime::OPENAI_BOOKMARK_MODEL as MODEL};
use serde_json::{Value, json};

const TOOL: &str = "join_table_with_next";
const PROMPT: &str = "로컬에서 지정한 다음 표 붙이기를 제안하세요.";

#[test]
fn native_openai_a049_join_release_menu() {
    window_tabs_test::on_worker_desktop("native_openai_a049_join_release_menu", || {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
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
        let mut editor = jueony_editor_native::open();
        let parsed = editor.open_document(include_bytes!("../tests/fixtures/a048-exact-split.hwpx")).unwrap();
        let front = editor.tables(parsed, fixture::BODY).unwrap()[0];
        let (split, rear) = editor.split_table_at_row(parsed, front, 1).unwrap();
        let cell = |table, row, column| CellParagraph { table, row, column, paragraph: 0 };
        let next_paragraph = |index| Paragraph { index, ..fixture::BODY };
        let rear_cell = cell(rear, 0, 0);
        let (width, height) = editor.table_cell_size(split, rear_cell).unwrap();
        let altered_seed = editor.open_document(&editor.encode_document(split, DocumentFormat::Hwpx).unwrap()).unwrap();
        let altered = editor.set_table_cell_size(altered_seed, rear_cell, (jueony_editor_native::PageLength(width.0 - 500), height)).unwrap();
        for (format, extension) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
            let original = editor.encode_document(split, format).unwrap();
            let replacement = editor.encode_document(altered, format).unwrap();
            let baseline = editor.open_document(&original).unwrap();
            let changed_source = editor.open_document(&replacement).unwrap();
            assert_ne!(editor.table_cell_size(baseline, rear_cell), editor.table_cell_size(changed_source, rear_cell));
            assert!(!editor.can_join_table_with_next(changed_source, front, rear));
            let neighbor = editor.paragraph(baseline, next_paragraph(3)).unwrap().to_owned();
            for case in ["deny", "policy", "incompatible", "coordinates", "duplicate", "stale", "decline",
                "tab", "revision", "cell-size", "source", "join"] {
                let path = scratch.path().join(format!("{case}.{extension}"));
                let input = if case == "incompatible" { &replacement } else { &original };
                std::fs::write(&path, input).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                window_tabs_test::click_table_cell(&window, 0, 0, false);
                let command = MenuCommand::ModelJoinTables;
                let stamp = || state.preview.borrow().page_with_version().unwrap().0;
                let before = stamp();
                if case == "incompatible" {
                    menu(owner, command);
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    assert_eq!(&std::fs::read(path).unwrap(), input);
                    continue;
                }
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
                let apply = matches!(case, "join" | "tab" | "revision" | "cell-size" | "source");
                REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
                assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                unsafe { let _ = KillTimer(Some(owner), 127); }
                assert_eq!(REVIEW_ACTION.take().is_some(), case == "stale");
                if case != "stale" {
                    let [_, previous, summary] = OBSERVED.take().unwrap();
                    assert!(previous.contains("문단 1과 문단 3: 1행 × 2열 표 2개"));
                    assert!(summary.contains("문단 1: 2행 × 2열 표 1개"));
                    assert!(summary.contains("다음 표의 1행을 앞 표의 2행으로 옮기고"));
                    assert!(summary.contains("빈 구분 문단"));
                }
                assert_eq!(stamp(), before);
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, apply);
                if case == "tab" {
                    let replacement = scratch.path().join(format!("another-document.{extension}"));
                    std::fs::write(&replacement, &original).unwrap();
                    assert!(state.create_document_tab(owner, Some(replacement)));
                    let active = stamp();
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(stamp(), active);
                    assert_eq!(state.preview.borrow().page().unwrap().tables.len(), 2);
                    assert_eq!(std::fs::read(path).unwrap(), original);
                    continue;
                }
                if case == "revision" {
                    assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
                    let changed = stamp();
                    assert_ne!(changed, before);
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(stamp(), changed);
                    assert_eq!(state.preview.borrow().page().unwrap().tables.len(), 2);
                    assert_eq!(std::fs::read(path).unwrap(), original);
                    continue;
                }
                if matches!(case, "cell-size" | "source") {
                    if case == "cell-size" {
                        let mut preview = state.preview.borrow_mut();
                        let (target, (width, height)) = preview.table_cell_size_target().unwrap();
                        assert!(preview.apply_table_cell_size(target, (jueony_editor_native::PageLength(width.0 - 500), height)).unwrap());
                        assert_ne!(preview.page_with_version().unwrap().0, before);
                        assert!(preview.next_table_join_target().is_none());
                    } else {
                        std::fs::write(&path, &replacement).unwrap();
                        assert_eq!(stamp(), before);
                    }
                    let unchanged = stamp();
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(stamp(), unchanged);
                    assert_eq!(state.preview.borrow().page().unwrap().tables.len(), 2);
                    let expected = if case == "source" { &replacement } else { &original };
                    assert_eq!(&std::fs::read(path).unwrap(), expected);
                    continue;
                }
                if apply {
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(stamp().revision, before.revision + 1);
                    for (phase, expected) in [("changed", 1), ("undo", 2)] {
                        if phase == "undo" { menu(owner, MenuCommand::Undo); }
                        let output = scratch.path().join(format!("{case}-{phase}.{extension}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let version = editor.open_file(output).unwrap();
                        let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
                        assert_eq!(page.tables.len(), expected);
                        let table = editor.tables(version, fixture::BODY).unwrap()[0];
                        assert_eq!(table, front);
                        for (source_row, source_table) in [(0, front), (1, rear)] {
                            let (destination, row) = if phase == "changed" { (front, source_row) } else { (source_table, 0) };
                            for column in 0..2 {
                                let before = cell(source_table, 0, column);
                                let after = cell(destination, row, column);
                                assert_eq!(editor.cell_paragraph(version, after), editor.cell_paragraph(baseline, before));
                                assert_eq!(editor.table_cell_size(version, after), editor.table_cell_size(baseline, before));
                            }
                        }
                        let neighbor_index = if phase == "changed" { 1 } else { 3 };
                        assert_eq!(editor.paragraph(version, next_paragraph(neighbor_index)), Ok(neighbor.as_str()));
                    }
                    let undone = stamp();
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(stamp(), undone);
                }
                assert!(std::fs::read(path).unwrap() == original);
            }
        }
        FIXTURE.take();
    });
}
