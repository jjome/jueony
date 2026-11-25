use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::{CellParagraph, CellTextRange, Paragraph, ReplaceCellText, TablePageBreak, TablePagination, TextPosition};
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, GetWindowTextW};

const TOOL: &str = "change_table_page_break";
const PROMPT: &str = "로컬에서 확인한 표 쪽 나눔 모드 변경을 제안하세요.";

thread_local! {
    static MODE: Cell<Option<i32>> = const { Cell::new(None) };
}

unsafe extern "system" fn choose_mode(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 80];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if String::from_utf16_lossy(&title[..len]) != "AI 표 쪽 나눔 모드 선택" { return; }
    let mode = MODE.take().unwrap();
    let _ = unsafe { KillTimer(Some(owner), timer) };
    let action = if mode == 0 { IDCANCEL } else {
        let radio = unsafe { GetDlgItem(Some(dialog), mode) }.unwrap();
        unsafe { SendMessageW(radio, BM_CLICK, None, None); }
        IDOK
    };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(action.0 as usize)), None); }
}

#[test]
fn native_openai_a007_table_page_break() {
    use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
    window_tabs_test::on_worker_desktop("native_openai_a007_table_page_break", || {
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        set_institutional_policy_fixture(None);
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        let provider = ProviderId::OpenAiResponses;
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let mut author = jueony_editor_native::open();
        let blank = author.create_document().unwrap();
        let seeded = author.insert_table(blank, TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 }, 2, 2).unwrap();
        let table = (0..3).find_map(|index| author.tables(seeded, Paragraph { section: 0, index }).ok()?.first().copied()).unwrap();
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let seeded = author.replace_cell_text(ReplaceCellText { version: seeded,
            range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "PRIVATE_A007 제목",
        }).unwrap().version;
        let old = TablePagination { page_break: TablePageBreak::Row, header_rows: 1, repeat_header: true };
        let seeded = author.set_table_pagination(seeded, table, old).unwrap();
        let invoke = || menu(owner, MenuCommand::ModelTablePageBreak);
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = author.encode_document(seeded, format).unwrap();
            for (case, radio) in [("mode-cancel", 0), ("network-cancel", 642), ("injected-mode", 642),
                ("edit-cancel", 642), ("stale", 642), ("apply-none", 642), ("apply-cell", 643)] {
                let path = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&path, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                window_tabs_test::click_table_cell(&window, 0, 0, false);
                let before = stamp();
                MODE.set(Some(radio));
                let mode_timer = unsafe { SetTimer(Some(owner), 781, 20, Some(choose_mode)) };
                assert_ne!(mode_timer, 0);
                if case == "mode-cancel" {
                    invoke();
                    assert!(MODE.take().is_none());
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    continue;
                }
                if case == "network-cancel" {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    decline_network_review(owner, provider, MODEL, invoke);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(listener.accept().is_err());
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    continue;
                }
                let args = if case == "injected-mode" { json!({"slot":0,"mode":"cell","row":1}) } else { json!({"slot":0}) };
                let response = json!({"status":"completed","output":[{"type":"function_call","status":"completed",
                    "call_id":"call_break","name":TOOL,"arguments":args.to_string()}]}).to_string().into_bytes();
                let (release, gate) = mpsc::channel();
                let (port, wire, server) = openai_server_with_response_gate(response, false, Some(gate));
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, provider, Some(MODEL), None, None, invoke);
                let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert_eq!(sent["input"], PROMPT);
                assert_eq!(sent["tool_choice"], json!({"type":"function","name":TOOL}));
                assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
                assert_eq!(sent["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false
                }));
                release.send(()).unwrap();
                server.join().unwrap();
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                let applied = case.starts_with("apply");
                let dialog = case != "injected-mode";
                if dialog {
                    REVIEW_ACTION.set(Some((case != "edit-cancel", Instant::now() + Duration::from_secs(5))));
                    assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                }
                unsafe {
                    SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
                    let _ = KillTimer(Some(owner), 127);
                }
                if dialog {
                    assert!(REVIEW_ACTION.take().is_none());
                    let [_, before_text, after_text] = OBSERVED.take().unwrap();
                    assert!(before_text.contains("행 단위"));
                    assert!(after_text.contains(if radio == 642 { "나누지 않음" } else { "셀 단위" }));
                } else {
                    assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                }
                assert_eq!(stamp(), before);
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, applied || case == "stale");
                if case == "stale" { window_tabs_test::click_table_cell(&window, 0, 1, false); }
                if queued { unsafe { DispatchMessageW(&message); } }
                if applied {
                    assert_eq!(stamp().revision, before.revision + 1);
                    for (phase, mode) in [("copy", if radio == 642 { TablePageBreak::None } else { TablePageBreak::Cell }), ("undo", old.page_break)] {
                        if phase == "undo" { menu(owner, MenuCommand::Undo); }
                        let output = scratch.path().join(format!("{case}-{phase}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let saved = author.open_file(output).unwrap();
                        assert_eq!(author.table_pagination(saved, table).unwrap(), TablePagination { page_break: mode, ..old });
                        assert_eq!(author.cell_paragraph(saved, cell), Ok("PRIVATE_A007 제목"));
                    }
                } else {
                    assert_eq!(stamp(), before);
                }
                let end = stamp();
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), end);
                assert_eq!(std::fs::read(path).unwrap(), original);
                println!("{ext}/{case}: verified");
            }
        }
        FIXTURE.take();
    });
}
