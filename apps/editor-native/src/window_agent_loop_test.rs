//! N031 regular-menu agent loop over a synthetic OpenAI loopback in both native formats.
use super::*;
use jueony_editor_native::agent_run_record::{RunEdit, RunEnd, ToolKind};
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetWindowTextW, MSG};

thread_local! {
    /// Read approval, replan approval, edit review, final answer.
    /// Read approval, replan approval, edit review, final answer, run record.
    static LOOP_DIALOGS: Cell<[usize; 5]> = const { Cell::new([0; 5]) };
    static DECLINE_EDIT: Cell<bool> = const { Cell::new(false) };
    static KEEP_RECORD: Cell<bool> = const { Cell::new(false) };
}

const BODY: &str = "뷁ABCD꿻";
const EDITED: &str = "뷁WXYZ꿻";

unsafe extern "system" fn answer_agent_loop_dialog(owner: HWND, _: u32, _: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 128];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    let mut seen = LOOP_DIALOGS.get();
    let action = match String::from_utf16_lossy(&title[..len]).as_str() {
        "문서 읽기 승인" => { seen[0] += 1; IDOK }
        "본문 읽기 제안 재계획" => { seen[1] += 1; IDOK }
        "AI 본문 변경 확인" => { seen[2] += 1; if DECLINE_EDIT.get() { IDCANCEL } else { IDOK } }
        "OpenAI 응답" => { seen[3] += 1; IDCANCEL }
        "AI 실행 기록 저장" => { seen[4] += 1; if KEEP_RECORD.get() { IDYES } else { IDNO } }
        _ => return,
    };
    LOOP_DIALOGS.set(seen);
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(action.0 as usize)), None); }
}

/// One strict `agent_step` call in the Responses wire shape.
fn step(call: &str, arguments: Value) -> (&'static str, Vec<u8>) {
    let mut full = json!({
        "action": null, "section": null, "offset": null, "paragraph": null,
        "start": null, "count": null, "replacement": null, "answer": null,
    });
    for (field, value) in arguments.as_object().unwrap() {
        full[field] = value.clone();
    }
    ("200 OK", json!({"status":"completed","output":[{
        "type":"function_call","status":"completed","call_id":call,"name":"agent_step",
        "arguments":full.to_string(),
    }]}).to_string().into_bytes())
}

#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn n031_agent_loop_menu_reads_edits_once_and_verifies_in_both_formats() {
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};
    on_test_desktop("N031AgentLoop", |_| {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = crate::profile_directory::ProfileDirectory::for_current_user(
            crate::profile_directory::ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 AI 실행 업무" }).unwrap() else { panic!("workspace") };
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        // A dialog the timers do not answer is cancelled after 20 s instead of hanging the binary.
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "N031 agent loop window steps".to_owned());
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let selection = ModelSelection::openai(model.into()).unwrap();
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        store.set_chat_model(workspace, thread, store.state().revision(), Some(selection.clone())).unwrap();
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let policy = scratch.path().join("allow.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt","selected_body"]
        }]}).to_string()).unwrap();
        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let filled = seed.replace_text(ReplaceText { version: blank, range: TextRange { paragraph, bytes: 0..0 },
            replacement: BODY }).unwrap();

        let read = step("step-read", json!({"action":"read","paragraph":{"section":0,"index":0},"start":1,"count":4}));
        let propose = step("step-edit", json!({"action":"propose_edit","replacement":"WXYZ"}));
        let complete = step("step-done", json!({"action":"complete","answer":"선택 범위를 한 번 고쳤습니다."}));
        let unavailable = ("503 Service Unavailable", Vec::new());
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = seed.encode_document(filled, format).unwrap();
            for case in ["applied", "replan", "declined", "cancelled", "stale-selection"] {
                let file = scratch.path().join(format!("agent-loop-{case}.{ext}"));
                std::fs::write(&file, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                {
                    use crate::selection::Direction::{Left, Right};
                    let mut preview = state.preview.borrow_mut();
                    for _ in 0..8 { preview.move_horizontal(Left, false); }
                    preview.move_horizontal(Right, false);
                    for _ in 0..4 { preview.move_horizontal(Right, true); }
                }
                let original_version = state.preview.borrow().document_version();
                let responses = match case {
                    "applied" => vec![read.clone(), propose.clone(), complete.clone()],
                    "replan" => vec![unavailable.clone(), read.clone(), propose.clone(), complete.clone()],
                    "declined" => vec![read.clone(), propose.clone()],
                    _ => vec![read.clone()],
                };
                let rounds = responses.len();
                LOOP_DIALOGS.set([0; 5]);
                DECLINE_EDIT.set(case == "declined");
                KEEP_RECORD.set(matches!(case, "applied" | "replan"));
                let stored_before = WorkspaceStore::open(&profile).unwrap().state().thread(workspace, thread).unwrap().agent_runs().len();
                let timer = unsafe { SetTimer(Some(owner), 773, 20, Some(answer_agent_loop_dialog)) };
                assert_ne!(timer, 0);
                set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                let (port, wire, server) = openai_server_with_statuses(responses, false, None);
                OPENAI_WIRE.set(Some(port));
                println!("{ext}/{case}: read approval and one transmission consent");
                with_review_driver(owner, provider, Some(model), None, None, || menu(owner, MenuCommand::ModelAgentLoop));
                assert!(state.has_active_agent_run(), "{ext}/{case}: {:?}", state.preview.borrow().notice());
                let poll = || {
                    wait_for_worker(state);
                    let id = state.model_session.test_worker().unwrap().id;
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                };
                let mut payloads = Vec::new();
                for round in 0..rounds {
                    let body: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
                    assert_eq!(body["tool_choice"], json!({"type":"function","name":"agent_step"}), "{ext}/{case}/{round}");
                    assert_eq!(body["tools"][0]["strict"], json!(true));
                    payloads.push(body["input"].as_str().unwrap().to_owned());
                    if round == 0 && case == "cancelled" {
                        assert!(state.model_session.cancel_request());
                    }
                    if round == 0 && case == "stale-selection" {
                        state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Left, false);
                    }
                    poll();
                    let edit_round = if case == "replan" { 2 } else { 1 };
                    if round == edit_round {
                        let mut msg = MSG::default();
                        let queued = unsafe {
                            PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                        }.as_bool();
                        assert_eq!(queued, case != "declined", "{ext}/{case}: apply queue");
                        if queued { unsafe { DispatchMessageW(&msg); } }
                    }
                }
                server.join().unwrap();
                unsafe { let _ = KillTimer(Some(owner), timer); }
                set_institutional_policy_fixture(None);

                // Only approved text left the editor, and never the neighbours or the file name.
                for payload in &payloads {
                    assert!(!payload.contains('뷁') && !payload.contains('꿻') && !payload.contains("agent-loop-"), "{payload}");
                }
                assert!(payloads[0].contains(r#""kind":"start""#) && !payloads[0].contains("ABCD"));
                let record = state.last_agent_run_record().unwrap();
                assert!(record.is_consistent(), "{record:?}");
                assert!(!state.has_active_agent_run());
                assert!(!state.model_session.has_request() && !state.model_session.has_review());
                let text = state.preview.borrow().text_snapshot().unwrap().text.to_owned();
                match case {
                    "applied" | "replan" => {
                        let read_round = usize::from(case == "replan");
                        assert!(payloads[read_round + 1].contains(r#""kind":"read""#) && payloads[read_round + 1].contains("ABCD"));
                        let last = payloads.last().unwrap();
                        assert!(last.contains(r#""kind":"applied""#) && last.contains(r#""verified":true"#));
                        assert!(!last.contains("ABCD") && !last.contains("WXYZ"));
                        assert_eq!((record.end, record.edit, record.model_turns), (RunEnd::Completed, RunEdit::AppliedVerified, rounds));
                        assert_eq!(record.tools, [ToolKind::Read, ToolKind::ProposeEdit]);
                        assert_eq!(record.replanned, case == "replan");
                        assert_eq!(LOOP_DIALOGS.get(), [1, usize::from(case == "replan"), 1, 1, 1]);
                        // R10: the approved record is stored in the run's chat, counts and outcomes only.
                        let stored = WorkspaceStore::open(&profile).unwrap();
                        let runs = stored.state().thread(workspace, thread).unwrap().agent_runs();
                        assert_eq!(runs.len(), stored_before + 1);
                        assert_eq!(runs.last().unwrap().record, record);
                        let wire = serde_json::to_string(runs.last().unwrap()).unwrap();
                        assert!(!wire.contains("ABCD") && !wire.contains("WXYZ") && !wire.contains(model) && !wire.contains(ext));
                        assert_eq!(text, EDITED);
                        // The existing read-range receipt and its one-step undo apply to the run's edit.
                        assert!(state.model_session.read_range_receipt.borrow().is_some());
                        // The run's own receipt needs no file and re-reads the live revision.
                        assert!(state.last_agent_run_receipt().unwrap().contains("승인한 문구 그대로 확인됨"));
                        menu(owner, MenuCommand::Undo);
                        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, BODY);
                        assert!(state.last_agent_run_receipt().unwrap().contains("확인하지 않음"));
                    }
                    "declined" => {
                        assert_eq!((record.end, record.edit), (RunEnd::EditDeclined, RunEdit::Declined));
                        assert_eq!(LOOP_DIALOGS.get(), [1, 0, 1, 0, 1]);
                        assert_eq!(text, BODY);
                    }
                    "cancelled" => {
                        assert_eq!((record.end, record.edit, record.read_characters), (RunEnd::Cancelled, RunEdit::None, 0));
                        assert_eq!(text, BODY);
                    }
                    _ => {
                        assert_eq!((record.end, record.edit, record.read_characters), (RunEnd::Stale, RunEdit::None, 0));
                        assert_eq!(text, BODY);
                    }
                }
                if !matches!(case, "applied" | "replan") {
                    assert!(state.preview.borrow().is_current_version(original_version));
                }
                assert_eq!(std::fs::read(&file).unwrap(), original);
                println!("{ext}/{case}: verified {record:?}");
            }
        }
    });
}

const SPAN_FIRST: &str = "뷁ABCD";
const SPAN_SECOND: &str = "EFGH꿻";

#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn n031_agent_loop_menu_edits_a_selection_across_paragraphs_once_in_both_formats() {
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};
    use crate::selection::Direction::{Left, Right};
    on_test_desktop("N031AgentLoopSpan", |_| {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = crate::profile_directory::ProfileDirectory::for_current_user(
            crate::profile_directory::ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 여러 문단 AI 실행 업무" }).unwrap() else { panic!("workspace") };
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        // A dialog the timers do not answer is cancelled after 20 s instead of hanging the binary.
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "N031 agent loop window steps".to_owned());
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let selection = ModelSelection::openai(model.into()).unwrap();
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        store.set_chat_model(workspace, thread, store.state().revision(), Some(selection.clone())).unwrap();
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let policy = scratch.path().join("allow.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt","selected_body"]
        }]}).to_string()).unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let second = Paragraph { section: 0, index: 1 };
        let at = TextPosition { paragraph: first, byte: 0 };
        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let filled = seed.paste_body(blank, at, at, &format!("{SPAN_FIRST}\n{SPAN_SECOND}")).unwrap().version;
        let blank_nine = seed.create_document().unwrap();
        let nine = seed.paste_body(blank_nine, at, at, "가\n나\n다\n라\n마\n바\n사\n아\n자").unwrap().version;

        let read_first = step("span-read-0", json!({"action":"read","paragraph":{"section":0,"index":0},"start":1,"count":4}));
        let read_second = step("span-read-1", json!({"action":"read","paragraph":{"section":0,"index":1},"start":0,"count":4}));
        let propose = step("span-edit", json!({"action":"propose_edit","edits":[
            {"slot":0,"replacement":"WXYZ"}, {"slot":1,"replacement":"QRST"},
        ]}));
        let complete = step("span-done", json!({"action":"complete","answer":"두 문단을 한 번에 고쳤습니다."}));
        let edited_pair = ("뷁WXYZ".to_owned(), "QRST꿻".to_owned());
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = seed.encode_document(filled, format).unwrap();
            let file = scratch.path().join(format!("agent-loop-span.{ext}"));
            std::fs::write(&file, &original).unwrap();
            assert!(state.create_document_tab(owner, Some(file.clone())));
            {
                // From after '뷁' in the first paragraph to before '꿻' in the second.
                let mut preview = state.preview.borrow_mut();
                for _ in 0..12 { preview.move_horizontal(Left, false); }
                preview.move_horizontal(Right, false);
                for _ in 0..9 { preview.move_horizontal(Right, true); }
                assert_eq!(preview.agent_selection_ranges().unwrap(), [
                    TextRange { paragraph: first, bytes: "뷁".len()..SPAN_FIRST.len() },
                    TextRange { paragraph: second, bytes: 0..4 },
                ]);
            }
            let responses = vec![read_first.clone(), read_second.clone(), propose.clone(), complete.clone()];
            let rounds = responses.len();
            LOOP_DIALOGS.set([0; 5]);
            DECLINE_EDIT.set(false);
            KEEP_RECORD.set(false);
            let timer = unsafe { SetTimer(Some(owner), 774, 20, Some(answer_agent_loop_dialog)) };
            assert_ne!(timer, 0);
            set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
            let (port, wire, server) = openai_server_with_statuses(responses, false, None);
            OPENAI_WIRE.set(Some(port));
            with_review_driver(owner, provider, Some(model), None, None, || menu(owner, MenuCommand::ModelAgentLoop));
            assert!(state.has_active_agent_run(), "{ext}: {:?}", state.preview.borrow().notice());
            let mut payloads = Vec::new();
            for round in 0..rounds {
                let body: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
                assert_eq!(body["tool_choice"], json!({"type":"function","name":"agent_step"}), "{ext}/{round}");
                payloads.push(body["input"].as_str().unwrap().to_owned());
                wait_for_worker(state);
                let id = state.model_session.test_worker().unwrap().id;
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                if round == 2 {
                    // One review window for both ranges, then one queued apply.
                    let mut msg = MSG::default();
                    assert!(unsafe {
                        PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                    }.as_bool(), "{ext}: apply queue");
                    unsafe { DispatchMessageW(&msg); }
                }
            }
            server.join().unwrap();
            unsafe { let _ = KillTimer(Some(owner), timer); }
            set_institutional_policy_fixture(None);

            // Both ranges are disclosed by address first, then only their read text is sent.
            assert!(payloads[0].contains(r#""scopes""#) && !payloads[0].contains("ABCD") && !payloads[0].contains("EFGH"));
            assert!(payloads[1].contains("ABCD") && payloads[2].contains("EFGH"));
            for payload in &payloads {
                assert!(!payload.contains('뷁') && !payload.contains('꿻') && !payload.contains("agent-loop-"), "{payload}");
            }
            let last = payloads.last().unwrap();
            assert!(last.contains(r#""kind":"applied""#) && last.contains(r#""verified":true"#));
            let record = state.last_agent_run_record().unwrap();
            assert!(record.is_consistent(), "{record:?}");
            assert_eq!((record.end, record.edit, record.model_turns), (RunEnd::Completed, RunEdit::AppliedVerified, rounds));
            assert_eq!(record.tools, [ToolKind::Read, ToolKind::Read, ToolKind::ProposeEdit]);
            assert_eq!(LOOP_DIALOGS.get(), [1, 0, 1, 1, 1]);
            assert!(!state.has_active_agent_run());
            assert!(!state.model_session.has_request() && !state.model_session.has_review());

            let applied = state.preview.borrow().document_version();
            let pair = |editor: &jueony_editor_native::Jueony, version| (
                editor.paragraph(version, first).unwrap().to_owned(), editor.paragraph(version, second).unwrap().to_owned(),
            );
            assert_eq!(pair(state.preview.borrow().reference_editor(), applied), edited_pair);
            // Both ranges' receipts re-read the live revision.
            assert_eq!(state.last_agent_run_receipt().unwrap().matches("승인한 문구 그대로 확인됨").count(), 2);
            // The committed revision saves and reopens in the same format with both edits.
            let saved = state.preview.borrow().reference_editor().encode_document(applied, format).unwrap();
            let reopened_file = scratch.path().join(format!("agent-loop-span-reopened.{ext}"));
            std::fs::write(&reopened_file, &saved).unwrap();
            let mut reopened = jueony_editor_native::open();
            let reopened_version = reopened.open_file(reopened_file).unwrap();
            assert_eq!(pair(&reopened, reopened_version), edited_pair);
            // One Undo restores both paragraphs.
            menu(owner, MenuCommand::Undo);
            let undone = state.preview.borrow().document_version();
            assert_eq!(pair(state.preview.borrow().reference_editor(), undone), (SPAN_FIRST.to_owned(), SPAN_SECOND.to_owned()));
            assert_eq!(std::fs::read(&file).unwrap(), original);
            println!("{ext}: two paragraphs, one review window, one commit, reopened, one undo: {record:?}");
        }

        // More than eight paragraphs with selected text never start a run or a request.
        let nine_file = scratch.path().join("agent-loop-nine.hwpx");
        std::fs::write(&nine_file, seed.encode_document(nine, DocumentFormat::Hwpx).unwrap()).unwrap();
        assert!(state.create_document_tab(owner, Some(nine_file)));
        {
            let mut preview = state.preview.borrow_mut();
            for _ in 0..20 { preview.move_horizontal(Left, false); }
            for _ in 0..17 { preview.move_horizontal(Right, true); }
            assert_eq!(preview.agent_selection_ranges(), Err(jueony_editor_native::agent_scope::SpanError::TooManyRanges));
        }
        LOOP_DIALOGS.set([0; 5]);
        // The dialog driver only counts here: a dialog opening at all is the failure.
        let timer = unsafe { SetTimer(Some(owner), 775, 20, Some(answer_agent_loop_dialog)) };
        menu(owner, MenuCommand::ModelAgentLoop);
        unsafe { let _ = KillTimer(Some(owner), timer); }
        assert!(!state.has_active_agent_run() && !state.model_session.has_request());
        assert_eq!(LOOP_DIALOGS.get(), [0; 5]);
        assert!(state.preview.borrow().notice().is_some_and(|notice| notice.contains("최대 8개")));
    });
}

/// N031 5차: a story run over a direct table cell and over a header, each through its own
/// existing review shown in the same approval window, with one Undo and a same-format reopen.
#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn n031_agent_loop_menu_edits_a_table_cell_and_a_header_through_their_reviews_in_both_formats() {
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};
    use jueony_editor_native::{
        CellParagraph, CellTextPosition, CellTextRange, HeaderFooterPages, PageLength, ReplaceCellText,
        ReplaceHeaderFooterText,
    };
    on_test_desktop("N031AgentLoopStory", |_| {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = crate::profile_directory::ProfileDirectory::for_current_user(
            crate::profile_directory::ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 표 셀·머리말 AI 실행 업무" }).unwrap() else { panic!("workspace") };
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        // A dialog the timers do not answer is cancelled after 20 s instead of hanging the binary.
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "N031 agent loop window steps".to_owned());
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let selection = ModelSelection::openai(model.into()).unwrap();
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        store.set_chat_model(workspace, thread, store.state().revision(), Some(selection.clone())).unwrap();
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let policy = scratch.path().join("allow.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt","selected_body"]
        }]}).to_string()).unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };

        // A 2×2 table whose first cell holds the selected text and whose neighbour stays local.
        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let table = seed.insert_table_with_width(blank, at, 2, 2, PageLength(24000)).unwrap();
        let cell = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
        let mut celled = table.version;
        for (paragraph, replacement) in [(cell, "셀ABCD값"), (CellParagraph { column: 1, ..cell }, "PRIVATE_NEIGHBOR")] {
            celled = seed.replace_cell_text(ReplaceCellText {
                version: celled, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        // A document whose only direct header is one plain line; the body caret stays collapsed.
        let blank = seed.create_document().unwrap();
        let header = seed.create_header_footer(blank, 0, HeaderFooterKind::Header, HeaderFooterPages::All).unwrap();
        let headed = seed.replace_header_footer_text(ReplaceHeaderFooterText {
            version: header.version, address: header.address, bytes: 0..0, replacement: "HEAD_ABCD",
        }).unwrap();

        let complete = step("story-done", json!({"action":"complete","answer":"한 곳을 고쳤습니다."}));
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for story in ["cell", "header"] {
                let original = seed.encode_document(if story == "cell" { celled } else { headed }, format).unwrap();
                let file = scratch.path().join(format!("agent-loop-{story}.{ext}"));
                std::fs::write(&file, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                let (read, propose, before, after) = if story == "cell" {
                    state.preview.borrow_mut().select_simple_cell_text_for_test(
                        CellTextPosition { paragraph: cell, byte: "셀ABCD".len() }, "셀".len());
                    (json!({"action":"read","paragraph":{"section":0,"index":0},"start":1,"count":4}),
                        json!({"action":"propose_edit","replacement":"WXYZ"}), "셀ABCD값", "셀WXYZ값")
                } else {
                    (json!({"action":"read","paragraph":{"section":0,"index":0},"start":0,"count":9}),
                        json!({"action":"propose_edit","replacement":"HEAD_WXYZ"}), "HEAD_ABCD", "HEAD_WXYZ")
                };
                // The live story text of this case: the cell paragraph or the page's header.
                let story_text = |editor: &jueony_editor_native::Jueony, version| if story == "cell" {
                    editor.cell_paragraph(version, cell).unwrap().to_owned()
                } else {
                    let address = editor.page_header_footer(version, 0, HeaderFooterKind::Header).unwrap().unwrap();
                    editor.header_footer_text(version, address).unwrap().to_owned()
                };
                let responses = vec![step("story-read", read), step("story-edit", propose), complete.clone()];
                let rounds = responses.len();
                LOOP_DIALOGS.set([0; 5]);
                DECLINE_EDIT.set(false);
                KEEP_RECORD.set(false);
                let timer = unsafe { SetTimer(Some(owner), 776, 20, Some(answer_agent_loop_dialog)) };
                assert_ne!(timer, 0);
                set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                let (port, wire, server) = openai_server_with_statuses(responses, false, None);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, provider, Some(model), None, None, || menu(owner, MenuCommand::ModelAgentLoop));
                assert!(state.has_active_agent_run(), "{ext}/{story}: {:?}", state.preview.borrow().notice());
                let mut payloads = Vec::new();
                for round in 0..rounds {
                    let body: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
                    payloads.push(body["input"].as_str().unwrap().to_owned());
                    wait_for_worker(state);
                    let id = state.model_session.test_worker().unwrap().id;
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                    if round == 1 {
                        // The story's own review, in the same approval window, then one queued apply.
                        let mut msg = MSG::default();
                        assert!(unsafe {
                            PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                        }.as_bool(), "{ext}/{story}: apply queue");
                        unsafe { DispatchMessageW(&msg); }
                    }
                }
                server.join().unwrap();
                unsafe { let _ = KillTimer(Some(owner), timer); }
                set_institutional_policy_fixture(None);

                // The payload names the story; only the approved range's text is ever sent.
                let kind = if story == "cell" { r#""table_cell""# } else { r#""header""# };
                assert!(payloads[0].contains(r#""story""#) && payloads[0].contains(kind), "{}", payloads[0]);
                assert!(!payloads[0].contains("ABCD"));
                assert!(payloads[1].contains("ABCD"));
                for payload in &payloads {
                    assert!(!payload.contains("PRIVATE") && !payload.contains("agent-loop-") && !payload.contains('값'), "{payload}");
                }
                assert!(payloads[2].contains(r#""kind":"applied""#) && payloads[2].contains(r#""verified":true"#));
                let record = state.last_agent_run_record().unwrap();
                assert!(record.is_consistent(), "{record:?}");
                assert_eq!((record.end, record.edit, record.model_turns), (RunEnd::Completed, RunEdit::AppliedVerified, rounds));
                assert_eq!(record.tools, [ToolKind::Read, ToolKind::ProposeEdit]);
                assert_eq!(LOOP_DIALOGS.get(), [1, 0, 1, 1, 1]);
                assert!(!state.has_active_agent_run() && !state.model_session.has_request() && !state.model_session.has_review());

                let applied = state.preview.borrow().document_version();
                assert_eq!(story_text(state.preview.borrow().reference_editor(), applied), after);
                // The run's own receipt re-reads the live cell or header/footer of this revision.
                let story_name = if story == "cell" { "표 셀" } else { "머리말" };
                let receipt = state.last_agent_run_receipt().unwrap();
                assert!(receipt.contains(story_name) && receipt.contains("승인한 문구 그대로 확인됨"), "{receipt}");
                let saved = state.preview.borrow().reference_editor().encode_document(applied, format).unwrap();
                let reopened_file = scratch.path().join(format!("agent-loop-{story}-reopened.{ext}"));
                std::fs::write(&reopened_file, &saved).unwrap();
                let mut reopened = jueony_editor_native::open();
                let reopened_version = reopened.open_file(reopened_file).unwrap();
                assert_eq!(story_text(&reopened, reopened_version), after);
                menu(owner, MenuCommand::Undo);
                let undone = state.preview.borrow().document_version();
                assert_eq!(story_text(state.preview.borrow().reference_editor(), undone), before);
                assert!(state.last_agent_run_receipt().unwrap().contains("확인하지 않음"));
                assert_eq!(std::fs::read(&file).unwrap(), original);
                println!("{ext}/{story}: story run read, reviewed, applied once, reopened and undone: {record:?}");
            }
        }
    });
}

/// One `agent_step` answer as plain Responses text, for a model without strict tool support.
fn text_step(arguments: Value) -> (&'static str, Vec<u8>) {
    ("200 OK", json!({"status":"completed","output":[{
        "type":"message","role":"assistant","status":"completed",
        "content":[{"type":"output_text","text":arguments.to_string()}],
    }]}).to_string().into_bytes())
}

/// A menu run's case: the model, the body, the selection and the scripted turns.
struct WindowRunCase {
    label: &'static str,
    model: &'static str,
    /// Paragraphs of the body, and of the body after the approved edit.
    original: &'static [&'static str],
    edited: &'static [&'static str],
    select: fn(&mut crate::preview::Preview),
    /// The read turns and the proposal; the approved run adds a closing turn.
    turns: fn() -> Vec<(&'static str, Vec<u8>)>,
    complete: fn() -> (&'static str, Vec<u8>),
    /// Whether each request must carry the strict `agent_step` tool.
    strict: bool,
}

/// Drives the agent menu twice on one document: the reviewer declines the first proposal, then
/// approves the same proposal once. One Undo restores the body; the source file never changes.
fn decline_once_then_apply_once(case: &WindowRunCase) {
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};
    let scratch = tempfile::tempdir().unwrap();
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    let profile = crate::profile_directory::ProfileDirectory::for_current_user(
        crate::profile_directory::ProfileArea::Workspaces).unwrap().ensure().unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(
        WorkspaceCommand::CreateWorkspace { name: "합성 AI 실행 창 시험 업무" }).unwrap() else { panic!("workspace") };
    let window = Window::create().unwrap();
    let state = &window.state;
    let owner = window.hwnd;
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    window.draw_initial_frame().unwrap();
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "agent window decline and apply steps".to_owned());
    let provider = ProviderId::OpenAiResponses;
    let selection = ModelSelection::openai(case.model.into()).unwrap();
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    store.set_chat_model(workspace, thread, store.state().revision(), Some(selection.clone())).unwrap();
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: case.model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let policy = scratch.path().join("allow.json");
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":case.model,"destination":selection.destination(),"uploads":["prompt","selected_body"]
    }]}).to_string()).unwrap();
    let mut seed = jueony_editor_native::open();
    let blank = seed.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let filled = seed.paste_body(blank, at, at, &case.original.join("\n")).unwrap().version;
    let body = |state: &WindowState| {
        let preview = state.preview.borrow();
        let version = preview.document_version();
        (0..case.original.len()).map(|index| preview.reference_editor()
            .paragraph(version, Paragraph { section: 0, index }).unwrap().to_owned()).collect::<Vec<_>>()
    };

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let original = seed.encode_document(filled, format).unwrap();
        let file = scratch.path().join(format!("agent-window-{}.{ext}", case.label));
        std::fs::write(&file, &original).unwrap();
        assert!(state.create_document_tab(owner, Some(file.clone())));
        (case.select)(&mut state.preview.borrow_mut());
        let opened = state.preview.borrow().document_version();
        for approve in [false, true] {
            let mut responses = (case.turns)();
            if approve {
                responses.push((case.complete)());
            }
            let rounds = responses.len();
            let edit_round = rounds - usize::from(approve) - 1;
            LOOP_DIALOGS.set([0; 5]);
            DECLINE_EDIT.set(!approve);
            KEEP_RECORD.set(false);
            let timer = unsafe { SetTimer(Some(owner), 777, 20, Some(answer_agent_loop_dialog)) };
            assert_ne!(timer, 0);
            set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
            let (port, wire, server) = openai_server_with_statuses(responses, false, None);
            OPENAI_WIRE.set(Some(port));
            with_review_driver(owner, provider, Some(case.model), None, None, || menu(owner, MenuCommand::ModelAgentLoop));
            assert!(state.has_active_agent_run(), "{ext}/{}: {:?}", case.label, state.preview.borrow().notice());
            let mut requests = Vec::new();
            for round in 0..rounds {
                requests.push(String::from_utf8(wire.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap());
                wait_for_worker(state);
                let id = state.model_session.test_worker().unwrap().id;
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                if round == edit_round {
                    let mut msg = MSG::default();
                    let queued = unsafe {
                        PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                    }.as_bool();
                    assert_eq!(queued, approve, "{ext}/{}: apply queued only after approval", case.label);
                    if queued { unsafe { DispatchMessageW(&msg); } }
                }
            }
            server.join().unwrap();
            unsafe { let _ = KillTimer(Some(owner), timer); }
            set_institutional_policy_fixture(None);

            // The router picked the port this model needs; nothing outside the selection was sent.
            for request in &requests {
                assert_eq!(request.contains(r#""tool_choice""#), case.strict, "{ext}/{}", case.label);
                assert!(!request.contains('뷁') && !request.contains('꿻') && !request.contains("agent-window-"), "{request}");
            }
            let record = state.last_agent_run_record().unwrap();
            assert!(record.is_consistent(), "{record:?}");
            assert!(!state.has_active_agent_run() && !state.model_session.has_request() && !state.model_session.has_review());
            if approve {
                assert_eq!((record.end, record.edit), (RunEnd::Completed, RunEdit::AppliedVerified));
                assert_eq!(LOOP_DIALOGS.get(), [1, 0, 1, 1, 1]);
                assert_eq!(body(state), case.edited);
                assert!(state.last_agent_run_receipt().unwrap().contains("승인한 문구 그대로 확인됨"));
            } else {
                assert_eq!((record.end, record.edit), (RunEnd::EditDeclined, RunEdit::Declined));
                assert_eq!(LOOP_DIALOGS.get(), [1, 0, 1, 0, 1]);
                assert_eq!(body(state), case.original);
                assert!(state.preview.borrow().is_current_version(opened), "a declined proposal adds no revision");
            }
        }
        // One Undo takes back the one approved edit; the declined one left nothing to undo.
        menu(owner, MenuCommand::Undo);
        assert_eq!(body(state), case.original);
        let version = state.preview.borrow().document_version();
        assert_eq!(state.preview.borrow().reference_editor().history_availability(version), (false, true));
        assert_eq!(std::fs::read(&file).unwrap(), original);
        println!("{ext}/{}: declined once, applied once, undone once", case.label);
    }
}

fn select_inside_first_paragraph(preview: &mut crate::preview::Preview) {
    use crate::selection::Direction::{Left, Right};
    for _ in 0..8 { preview.move_horizontal(Left, false); }
    preview.move_horizontal(Right, false);
    for _ in 0..4 { preview.move_horizontal(Right, true); }
}

fn select_across_two_paragraphs(preview: &mut crate::preview::Preview) {
    use crate::selection::Direction::{Left, Right};
    for _ in 0..12 { preview.move_horizontal(Left, false); }
    preview.move_horizontal(Right, false);
    for _ in 0..9 { preview.move_horizontal(Right, true); }
}

/// G083: on a model without strict tool support, the window's agent run takes the router's
/// OpenAI text port and reads through the approved read facade; the edit goes through review.
#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn g083_agent_window_text_port_run_declines_once_then_applies_once_and_undoes_in_both_formats() {
    on_test_desktop("G083AgentWindow", |_| decline_once_then_apply_once(&WindowRunCase {
        label: "g083-text", model: "gpt-4o", strict: false,
        original: &[BODY], edited: &[EDITED],
        select: select_inside_first_paragraph,
        turns: || vec![
            text_step(json!({"action":"read","paragraph":{"section":0,"index":0},"start":1,"count":4})),
            text_step(json!({"action":"propose_edit","replacement":"WXYZ"})),
        ],
        complete: || text_step(json!({"action":"complete","answer":"선택 범위를 고쳤습니다."})),
    }));
}

/// N031: a strict-tool run over a selection across two paragraphs reads both ranges, proposes
/// one batch, is declined once, then approved once as one commit and one Undo.
#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn n031_agent_window_span_run_declines_once_then_applies_once_and_undoes_in_both_formats() {
    on_test_desktop("N031AgentWindow", |_| decline_once_then_apply_once(&WindowRunCase {
        label: "n031-span", model: jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL, strict: true,
        original: &[SPAN_FIRST, SPAN_SECOND], edited: &["뷁WXYZ", "QRST꿻"],
        select: select_across_two_paragraphs,
        turns: || vec![
            step("window-read-0", json!({"action":"read","paragraph":{"section":0,"index":0},"start":1,"count":4})),
            step("window-read-1", json!({"action":"read","paragraph":{"section":0,"index":1},"start":0,"count":4})),
            step("window-edit", json!({"action":"propose_edit","edits":[
                {"slot":0,"replacement":"WXYZ"}, {"slot":1,"replacement":"QRST"},
            ]})),
        ],
        complete: || step("window-done", json!({"action":"complete","answer":"두 문단을 고쳤습니다."})),
    }));
}
