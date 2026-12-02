//! N033·G084·G126 AI reference question menu over a synthetic OpenAI loopback.
//!
//! Each run picks one reference file, answers the transmission consent, and drives every model
//! turn through the loopback. The excerpt approval is declined once and approved once.
use super::*;
use super::window_institution_policy_test::set_institutional_policy_fixture;
use crate::file_dialog::TEMPORARY_REFERENCE_REQUEST;
use crate::window::window_tabs_test::fail_on_modal_hook_failure;
use jueony_editor_native::{
    TextPosition,
    model_runtime::{ApiKey, ModelSelection, OPENAI_BOOKMARK_MODEL, ProviderId},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::VecDeque, path::Path, sync::Arc};
use windows::Win32::UI::WindowsAndMessaging::{
    GetDlgItemTextW, GetWindowTextW, IDCANCEL, IDNO, IDYES, KillTimer, SW_SHOWNOACTIVATE, SendMessageW, SetTimer,
    ShowWindow, WM_COMMAND, WM_TIMER,
};

#[path = "../tests/support/excel_fixture.rs"]
mod excel_fixture;

const MODEL: &str = OPENAI_BOOKMARK_MODEL;
/// The title of the excerpt approval (`window_reference_question_agent.rs`).
const EVIDENCE: &str = "AI 참고 자료 발췌 전송";
/// The title of the answer the window shows (`present_model_response`).
const ANSWER: &str = "OpenAI 응답";

thread_local! {
    /// Decisions for the excerpt approvals, in order.
    static DECISIONS: RefCell<VecDeque<bool>> = const { RefCell::new(VecDeque::new()) };
    /// Title and message text of every answered dialog.
    static SHOWN: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static PICK_SECOND: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

unsafe extern "system" fn answer_reference_dialog(owner: HWND, _: u32, _: usize, _: u32) {
    if super::window_local_chat_test::inspecting_response_source() { return; }
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 128];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    let title = String::from_utf16_lossy(&title[..len]);
    let action = match title.as_str() {
        EVIDENCE => match DECISIONS.with(|decisions| decisions.borrow_mut().pop_front()) {
            Some(true) => IDYES,
            Some(false) => IDNO,
            None => return,
        },
        ANSWER => {
            if PICK_SECOND.get() == Some(false) {
                use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, LB_GETCOUNT, LB_GETCURSEL, LB_SETCURSEL};
                let checked = unsafe { GetDlgItem(Some(dialog), i32::from(crate::model_dialog::SOURCE_LIST)) }
                    .ok().is_some_and(|list| unsafe {
                        SendMessageW(list, LB_GETCOUNT, None, None).0 == 2
                            && SendMessageW(list, LB_GETCURSEL, None, None).0 == -1
                            && SendMessageW(list, LB_SETCURSEL, Some(WPARAM(1)), None).0 == 1
                    });
                PICK_SECOND.set(Some(checked && super::window_local_chat_test::inspect_response_source(
                    dialog, "승인 자료 원문", "예산.hwpx · 1구역 본문 2번째 문단", Instant::now() + Duration::from_secs(5))));
            }
            IDCANCEL
        }
        _ => return,
    };
    // A message box keeps its text in the static control 0xFFFF.
    let mut text = [0u16; 4096];
    let read = unsafe { GetDlgItemTextW(dialog, 0xFFFF, &mut text) } as usize;
    SHOWN.with(|shown| shown.borrow_mut().push((title, String::from_utf16_lossy(&text[..read.min(text.len())]))));
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(action.0 as usize)), None); }
}

/// One strict `reference_step` call in the Responses wire shape.
fn reference_step(call: &str, arguments: Value) -> (&'static str, Vec<u8>) {
    let mut full = json!({ "action": null, "mode": null, "source": null, "query": null, "answer": null, "citations": null });
    for (field, value) in arguments.as_object().unwrap() {
        full[field] = value.clone();
    }
    ("200 OK", json!({ "status": "completed", "output": [{
        "type": "function_call", "status": "completed", "call_id": call, "name": "reference_step",
        "arguments": full.to_string(),
    }]}).to_string().into_bytes())
}

/// A window over a fresh workspace profile with an OpenAI key and a policy allowing the question
/// and approved reference excerpts.
fn open_session() -> (Window, tempfile::TempDir) {
    let scratch = tempfile::tempdir().unwrap();
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    let profile = crate::profile_directory::ProfileDirectory::for_current_user(
        crate::profile_directory::ProfileArea::Workspaces).unwrap().ensure().unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(_) = store.apply(
        WorkspaceCommand::CreateWorkspace { name: "합성 참고 질문 업무" }).unwrap() else { panic!("workspace") };
    let window = Window::create().unwrap();
    unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
    window.draw_initial_frame().unwrap();
    window.state.model_preferences.borrow_mut().push(ModelPreferences {
        provider: ProviderId::OpenAiResponses, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let selection = ModelSelection::openai(MODEL.into()).unwrap();
    let policy = scratch.path().join("allow.json");
    std::fs::write(&policy, json!({ "version": 1, "rules": [{
        "provider": "open_ai", "model": MODEL, "destination": selection.destination(), "uploads": ["prompt", "reference_excerpt"],
    }]}).to_string()).unwrap();
    set_institutional_policy_fixture(Some(policy.into_os_string()));
    (window, scratch)
}

fn close_session() {
    set_institutional_policy_fixture(None);
    crate::profile_directory::MACRO_TEST_PROFILE.take();
}

fn notice(window: &Window) -> String {
    window.state.preview.borrow().notice().map(str::to_owned).unwrap_or_default()
}

fn hwpx(text: &str) -> Vec<u8> {
    let mut editor = jueony_editor_native::open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let version = editor.paste_body(blank, at, at, text).unwrap().version;
    editor.encode_document(version, DocumentFormat::Hwpx).unwrap()
}

/// Runs the menu once over `source`. Each loopback response answers one turn; `decisions`
/// answer the excerpt approvals. Returns the payload each turn sent.
fn ask(window: &Window, source: &Path, responses: Vec<(&'static str, Vec<u8>)>, decisions: &[bool]) -> Vec<String> {
    let (owner, state) = (window.hwnd, &window.state);
    DECISIONS.with(|pending| *pending.borrow_mut() = decisions.iter().copied().collect());
    SHOWN.take();
    let rounds = responses.len();
    let server = (rounds > 0).then(|| {
        let (port, wire, server) = openai_server_with_statuses(responses, false, None);
        OPENAI_WIRE.set(Some(port));
        (wire, server)
    });
    TEMPORARY_REFERENCE_REQUEST.set(Some((source.to_owned(), false)));
    let timer = unsafe { SetTimer(Some(owner), 781, 20, Some(answer_reference_dialog)) };
    assert_ne!(timer, 0);
    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, || {
        menu(owner, MenuCommand::ModelReferenceQuestion);
    });
    fail_on_modal_hook_failure();
    let mut inputs = Vec::new();
    if let Some((wire, server)) = server {
        for round in 0..rounds {
            let body: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
            assert_eq!(body["tool_choice"], json!({ "type": "function", "name": "reference_step" }), "round {round}");
            assert_eq!(body["tools"][0]["strict"], json!(true), "round {round}");
            inputs.push(body["input"].as_str().unwrap().to_owned());
            wait_for_worker(state);
            let id = state.model_session.test_worker().unwrap().id;
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
        }
        server.join().unwrap();
    }
    unsafe { let _ = KillTimer(Some(owner), timer); }
    fail_on_modal_hook_failure();
    OPENAI_WIRE.take();
    assert!(TEMPORARY_REFERENCE_REQUEST.take().is_none(), "the picker took the reference file");
    assert!(!state.model_session.has_request(), "{}", notice(window));
    assert!(DECISIONS.with(|pending| pending.borrow().is_empty()), "an approval was not asked: {}", notice(window));
    for input in &inputs {
        assert!(!input.contains(&*source.parent().unwrap().to_string_lossy()), "no path is sent");
    }
    inputs
}

fn titles(shown: &[(String, String)]) -> Vec<&str> {
    shown.iter().map(|(title, _)| title.as_str()).collect()
}

#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn g084_agent_window_reference_question_cites_an_approved_excerpt_of_the_named_file() {
    on_test_desktop("G084ReferenceQuestion", |_| {
        let (window, scratch) = open_session();
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "G084 reference question steps".to_owned());
        let source = scratch.path().join("예산.hwpx");
        std::fs::write(&source, hwpx("합성 질문 근거: 보일러 교체 예산 3,200만 원\n승인 금액 3,200만 원")).unwrap();
        let search = reference_step("ref-search", json!({ "action": "search", "mode": "literal", "source": "예산.hwpx", "query": "3,200만 원" }));
        let answer = reference_step("ref-answer", json!({ "action": "answer", "answer": "보일러 교체 예산은 3,200만 원입니다.", "citations": [1, 2] }));

        // Declined: the found excerpt is shown, never sent, and the run ends.
        let inputs = ask(&window, &source, vec![search.clone()], &[false]);
        assert_eq!(inputs.len(), 1);
        assert!(inputs[0].contains("예산.hwpx") && inputs[0].contains("합성 질문") && !inputs[0].contains("3,200만 원"), "{}", inputs[0]);
        let shown = SHOWN.take();
        assert_eq!(titles(&shown), [EVIDENCE]);
        assert!(shown[0].1.contains("예산.hwpx · 1구역 본문 1번째 문단") && shown[0].1.contains("\"3,200만 원\""), "{shown:?}");
        assert!(notice(&window).contains("발췌 전송을 거절"), "{}", notice(&window));

        // Approved: the next turn carries the excerpt, and the cited answer is shown.
        PICK_SECOND.set(Some(false));
        let inputs = ask(&window, &source, vec![search, answer], &[true]);
        assert_eq!(PICK_SECOND.take(), Some(true), "choose the second of two approved passages explicitly");
        assert!(!inputs[0].contains("3,200만 원") && inputs[1].contains("3,200만 원"), "{inputs:?}");
        assert_eq!(titles(&SHOWN.take()), [EVIDENCE, ANSWER]);
        assert!(notice(&window).contains("발췌 2개를 인용해 답했습니다"), "{}", notice(&window));
        close_session();
    });
}

#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn n033_agent_window_reference_question_ends_locally_without_evidence_and_cites_a_ranked_passage() {
    on_test_desktop("N033ReferenceQuestion", |_| {
        let (window, scratch) = open_session();
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "N033 reference question steps".to_owned());

        // The file ranks no evidence for the question: nothing is requested.
        let unrelated = scratch.path().join("무관.md");
        std::fs::write(&unrelated, "도서관 개관 시간 안내\n평일 오전 9시").unwrap();
        assert!(ask(&window, &unrelated, Vec::new(), &[]).is_empty());
        assert!(SHOWN.take().is_empty());
        assert!(notice(&window).contains("AI에 요청을 보내지 않았습니다"), "{}", notice(&window));

        let edition = scratch.path().join("현행.md");
        let line = "합성 질문 근거: 본관 승강기 교체 공사 완료 예정일은 2026-12-08이다.";
        std::fs::write(&edition, format!("발행일: 2026-11-01 | 버전: 2\n{line}")).unwrap();
        let search = reference_step("ref-rank", json!({ "action": "search", "mode": "question", "query": "합성 질문 완료 예정일" }));
        let answer = reference_step("ref-answer", json!({ "action": "answer", "answer": "12월 8일입니다.", "citations": [1] }));

        // Declined once: the ranked passage is shown with its line, not sent.
        let inputs = ask(&window, &edition, vec![search.clone()], &[false]);
        assert!(!inputs[0].contains("2026-12-08"), "{}", inputs[0]);
        let shown = SHOWN.take();
        assert_eq!(titles(&shown), [EVIDENCE]);
        assert!(shown[0].1.contains("현행.md · 1구역 본문 2번째 문단") && shown[0].1.contains(line), "{shown:?}");
        assert!(notice(&window).contains("발췌 전송을 거절"), "{}", notice(&window));

        // Approved once: the passage is cited in the answer.
        let inputs = ask(&window, &edition, vec![search, answer], &[true]);
        assert!(inputs[1].contains(line), "{inputs:?}");
        assert_eq!(titles(&SHOWN.take()), [EVIDENCE, ANSWER]);
        assert!(notice(&window).contains("발췌 1개를 인용해 답했습니다"), "{}", notice(&window));
        close_session();
    });
}

#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn g126_agent_window_reference_question_cites_word_paragraphs_and_excel_cells() {
    const BUDGET: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:r><w:t>2026 시설 예산</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>항목</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>합계 12,480원</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
</w:body></w:document>"#;
    on_test_desktop("G126ReferenceQuestion", |_| {
        let (window, scratch) = open_session();
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "G126 reference question steps".to_owned());
        let docx = scratch.path().join("예산.docx");
        std::fs::write(&docx, super::word_fixture::package(BUDGET)).unwrap();
        let xlsx = scratch.path().join("단가.xlsx");
        std::fs::write(&xlsx, excel_fixture::fixture("worksheets/current.xml", "이전", "12480")).unwrap();
        let word = reference_step("ref-word", json!({ "action": "search", "mode": "literal", "source": "예산.docx", "query": "12,480" }));
        let answer = reference_step("ref-answer", json!({ "action": "answer", "answer": "합계는 12,480원입니다.", "citations": [1] }));

        // Word, declined once: the table cell paragraph is shown by its ordinal.
        ask(&window, &docx, vec![word.clone()], &[false]);
        let shown = SHOWN.take();
        assert_eq!(titles(&shown), [EVIDENCE]);
        assert!(shown[0].1.contains("예산.docx · 3번째 문단") && shown[0].1.contains("\"12,480\""), "{shown:?}");
        assert!(notice(&window).contains("발췌 전송을 거절"), "{}", notice(&window));

        // Word, approved once: the paragraph location reaches the next turn.
        let inputs = ask(&window, &docx, vec![word, answer.clone()], &[true]);
        assert!(inputs[1].contains("word_paragraph") && inputs[1].contains("12,480"), "{inputs:?}");
        assert_eq!(titles(&SHOWN.take()), [EVIDENCE, ANSWER]);
        assert!(notice(&window).contains("발췌 1개를 인용해 답했습니다"), "{}", notice(&window));

        // Excel, approved: the sheet and cell are cited; hidden sheets are never searched.
        let cell = reference_step("ref-excel", json!({ "action": "search", "mode": "literal", "source": "단가.xlsx", "query": "12480" }));
        let inputs = ask(&window, &xlsx, vec![cell, answer], &[true]);
        assert!(inputs[1].contains("excel_cell") && inputs[1].contains("현행") && inputs[1].contains("B1"), "{inputs:?}");
        let shown = SHOWN.take();
        assert_eq!(titles(&shown), [EVIDENCE, ANSWER]);
        assert!(shown[0].1.contains("단가.xlsx · 현행 시트 B1 셀") && !shown[0].1.contains("HIDDEN"), "{shown:?}");
        assert!(notice(&window).contains("발췌 1개를 인용해 답했습니다"), "{}", notice(&window));
        close_session();
    });
}
