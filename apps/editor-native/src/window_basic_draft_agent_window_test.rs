//! G089 Agent window: menu 2310 fills a basic official letter through the OpenAI loopback, the
//! structured review is declined once and approved once, and one Undo removes the inserted draft,
//! in HWP and HWPX. The facts, the reply and the documents are synthetic.

use super::*;
use crate::profile_directory::MACRO_TEST_PROFILE;
use crate::window::window_tabs_test::{drive_single_line_dialog_with, fail_on_modal_hook_failure};
use jueony_editor_native::{
    DocumentFormat, Paragraph, TextPosition,
    business_template::{draft_agent::{self, DRAFT_TOOL, DraftBrief}, drafts::BasicDraft},
    model_runtime::OPENAI_BOOKMARK_MODEL as MODEL,
};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::LPARAM;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, LB_GETCOUNT, LB_GETTEXT, LB_GETTEXTLEN};

/// The facts the consent dialog opens with for an official letter (`start_basic_draft_request`).
const LETTER_FACTS: &str = "수신: \r\n제목: \r\n요청: \r\n붙임: ";
const AFTER: &str = "뒤 문단 유지";
const LETTER_BODY: &str =
    "공문 · 제목: 연습 자료 협조 / 수신: 합성 협력과 / 요청: 합성 자료를 12월 5일까지 보내 주십시오. / 붙임: 자료 목록 1부";
/// The change outline list of the structured review (`CHANGE_OUTLINE` in `model_dialog_change_outline.rs`).
const CHANGE_OUTLINE: i32 = 127;

/// The refusal notices of `start_basic_draft_request` before anything is sent.
const NOT_EMPTY_NOTICE: &str = "표가 없는 빈 본문 문단의 처음에 캐럿을 놓고, 편집 잠금을 확인하세요.";
const NO_CARET_NOTICE: &str = "초안을 넣을 빈 본문 문단의 처음에 캐럿을 놓으세요.";
const BEFORE: &str = "앞 문단 기준";

thread_local! {
    /// The review window's title and change outline rows, read just before the review is answered.
    pub(super) static SEEN_REVIEW: RefCell<Option<(String, Vec<String>)>> = const { RefCell::new(None) };
    /// Dialogs a refused menu opened, each closed at once.
    pub(super) static OPENED: Cell<usize> = const { Cell::new(0) };
}

/// Closes and counts any dialog the menu opens: a refusal before sending opens none.
pub(super) unsafe extern "system" fn close_any_dialog(owner: HWND, _: u32, _: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    OPENED.set(OPENED.get() + 1);
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None); }
}

pub(super) unsafe extern "system" fn review_draft(owner: HWND, message: u32, timer: usize, time: u32) {
    if REVIEW_ACTION.get().is_some() {
        if let Some(dialog) = owned_popup(owner) {
            let mut title = [0u16; 128];
            let length = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
            SEEN_REVIEW.set(Some((String::from_utf16_lossy(&title[..length]), outline_rows(dialog))));
        }
    }
    unsafe { drive_tool_review(owner, message, timer, time); }
}

fn outline_rows(dialog: HWND) -> Vec<String> {
    let Ok(list) = (unsafe { GetDlgItem(Some(dialog), CHANGE_OUTLINE) }) else { return Vec::new() };
    let count = unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0.max(0) as usize;
    (0..count).map(|row| {
        let length = unsafe { SendMessageW(list, LB_GETTEXTLEN, Some(WPARAM(row)), None) }.0.max(0) as usize;
        let mut units = vec![0u16; length + 1];
        let copied = unsafe {
            SendMessageW(list, LB_GETTEXT, Some(WPARAM(row)), Some(LPARAM(units.as_mut_ptr() as isize)))
        }.0.max(0) as usize;
        String::from_utf16_lossy(&units[..copied.min(length)])
    }).collect()
}

/// The first body paragraphs of the active tab.
pub(super) fn paragraphs(state: &WindowState) -> Vec<String> {
    let preview = state.preview.borrow();
    let version = preview.document_version();
    let editor = preview.reference_editor();
    (0..6).map_while(|index| editor.paragraph(version, Paragraph { section: 0, index }).ok().map(str::to_owned)).collect()
}

/// Runs menu 2310 once: the kind dialog, the consent review, one loopback reply and the
/// structured review, which `approve` answers. Returns the review title and outline rows.
fn run_letter_draft(window: &Window, approve: bool) -> (String, Vec<String>) {
    let (state, owner) = (&window.state, window.hwnd);
    let kind = BasicDraft::OfficialLetter;
    let arguments = json!({
        "title": "연습 자료 협조", "recipient": "합성 협력과", "request": "합성 자료를 12월 5일까지 보내 주십시오.",
        "enclosure": "자료 목록 1부", "enclosure2": "",
    });
    let reply = json!({"status":"completed","output":[{
        "type":"function_call","status":"completed","call_id":"g089",
        "name":DRAFT_TOOL,"arguments":arguments.to_string(),
    }]}).to_string();
    let (port, wire, server) = openai_server(reply.into_bytes(), false);
    OPENAI_WIRE.set(Some(port));
    drive_single_line_dialog_with(window, "AI 기본 초안", Some("공문"), None, || {
        with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, || {
            menu(owner, MenuCommand::ModelBasicDraftAgent)
        });
    });
    fail_on_modal_hook_failure();
    assert_eq!(OPENAI_WIRE.take(), None, "the strict tool port took the loopback");

    // Only the instruction, the kind, the field names and the reviewed facts go out.
    let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
    server.join().unwrap();
    let brief = DraftBrief::new(LETTER_FACTS).unwrap();
    assert_eq!(payload["input"], draft_agent::payload(kind, &brief));
    assert_eq!(payload["tools"][0]["name"], DRAFT_TOOL);
    assert_eq!(payload["tools"][0]["parameters"], draft_agent::draft_tool(kind).parameters);
    assert_eq!(payload["tool_choice"], json!({"type":"function","name":DRAFT_TOOL}));
    let sent = payload.to_string();
    assert!(!sent.contains(AFTER) && !sent.contains("g089-letter"), "no body text or file name is sent");

    wait_for_worker(state);
    let worker = state.model_session.test_worker().unwrap().id;
    REVIEW_ACTION.set(Some((approve, Instant::now() + Duration::from_secs(5))));
    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(review_draft)) };
    assert_ne!(timer, 0);
    unsafe {
        SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
        let _ = KillTimer(Some(owner), timer);
    }
    fail_on_modal_hook_failure();
    assert!(REVIEW_ACTION.take().is_none(), "the structured review opened and was answered");
    assert!(!state.model_session.has_request() && !state.model_session.has_review());
    assert!(!state.agent_loop_busy(), "the G089 turn left the agent slot");
    SEEN_REVIEW.take().expect("the structured review was read")
}

fn assert_review(seen: &(String, Vec<String>), ext: &str) {
    let (title, rows) = seen;
    assert_eq!(title, "AI 본문 변경 확인", "{ext}");
    assert_eq!(rows.len(), 2, "{ext}: one unit per inserted paragraph: {rows:?}");
    assert!(rows[0].contains("[본문 문단] 구역 1 · 문단 1 — 추가"), "{ext}: {rows:?}");
    assert!(rows[1].contains("[본문 문단] 구역 1 · 문단 2 — 추가"), "{ext}: {rows:?}");
}

/// G089 Agent window: menu 2310 sends only the letter kind, its field names and the reviewed
/// facts through the strict tool loopback; a declined review changes nothing, an approved one
/// inserts the notice and the filled letter as one edit, and one Undo restores the empty paragraph.
#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn g089_agent_window_fills_declines_approves_and_undoes_a_basic_letter_in_both_formats() {
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    on_test_desktop("G089AgentWindow", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let window = Window::create().unwrap();
        let (state, owner) = (&window.state, window.hwnd);
        let watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "G089 agent window steps".to_owned());
        state.enable_document_tabs(owner).unwrap();
        let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
        let provider = ProviderId::OpenAiResponses;
        state.last_provider.set(provider);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let policy = scratch.path().join("policy.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":ModelSelection::openai(MODEL.into()).unwrap().destination(),
            "uploads":["prompt"]
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        assert_eq!(MenuCommand::ModelBasicDraftAgent as u32, 2310);

        // An empty first paragraph for the caret, then a paragraph the draft must leave alone.
        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let target = seed.paste_body(blank, start, start, &format!("\n{AFTER}")).unwrap().version;
        let mut reader = jueony_editor_native::open();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(target, format).unwrap();
            let source = scratch.path().join(format!("g089-letter.{ext}"));
            std::fs::write(&source, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(source.clone())));
            assert_eq!(paragraphs(state), ["", AFTER], "{ext}");
            assert_eq!(state.preview.borrow().agent_body_insert_position().unwrap().1, start, "{ext}: caret in the empty paragraph");
            let before = state.preview.borrow().document_version();

            // Declined once: the reviewed draft is dropped and the document is unchanged.
            assert_review(&run_letter_draft(&window, false), ext);
            assert!(state.preview.borrow().is_current_version(before), "{ext}: the declined draft changed nothing");
            assert_eq!(paragraphs(state), ["", AFTER], "{ext}");

            // Approved once: one edit puts the practice notice and the filled letter at the caret.
            assert_review(&run_letter_draft(&window, true), ext);
            assert_eq!(state.preview.borrow().document_version().revision, before.revision + 1, "{ext}: one edit");
            assert_eq!(paragraphs(state), [BasicDraft::NOTICE, LETTER_BODY, AFTER], "{ext}");

            // The saved copies keep the draft, then one Undo removes all of it.
            for (phase, expected) in [("applied", vec![BasicDraft::NOTICE, LETTER_BODY, AFTER]), ("undone", vec!["", AFTER])] {
                if phase == "undone" {
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(paragraphs(state), expected, "{ext}: one Undo removes the whole draft");
                }
                let copy = scratch.path().join(format!("{phase}.{ext}"));
                state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                let saved = reader.open_file(copy).unwrap();
                let read: Vec<_> = (0..6)
                    .map_while(|index| reader.paragraph(saved, Paragraph { section: 0, index }).ok().map(str::to_owned))
                    .collect();
                assert_eq!(read, expected, "{ext} {phase}");
            }
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{ext}: the opened file is untouched");
            println!("{format:?} G089 agent window: verified");
        }
        drop(watchdog);
        set_institutional_policy_fixture(None);
        FIXTURE.take();
        MACRO_TEST_PROFILE.take();
    });
}

/// G089 Agent window: the refusals before anything is sent show their own notice, because each
/// check ends its preview borrow before `set_notice` (which shows nothing while one is held). A
/// caret at the start of a paragraph with text, then a text selection: no dialog opens, nothing
/// is sent and the document keeps its revision. The refusal after the reply (a failed staging) has
/// no window trigger: it repeats the target checks the reply handler has just passed at the same
/// revision and caret.
#[test]
#[ignore = "requires an inactive Win32 desktop"]
fn g089_agent_window_refusals_before_sending_show_their_notices_in_both_formats() {
    on_test_desktop("G089AgentWindowRefusals", |_| {
        use crate::selection::Direction::Right;
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let (state, owner) = (&window.state, window.hwnd);
        let watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "G089 agent window refusal steps".to_owned());
        state.enable_document_tabs(owner).unwrap();
        let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };

        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let filled = seed.paste_body(blank, start, start, &format!("{BEFORE}\n\n{AFTER}")).unwrap().version;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(filled, format).unwrap();
            let source = scratch.path().join(format!("g089-refusal.{ext}"));
            std::fs::write(&source, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(source.clone())));
            assert_eq!(paragraphs(state), [BEFORE, "", AFTER], "{ext}");
            assert_eq!(state.preview.borrow().agent_body_insert_position().unwrap().1, start, "{ext}: caret before the text");
            let before = state.preview.borrow().document_version();
            OPENED.set(0);
            let timer = unsafe { SetTimer(Some(owner), 128, 25, Some(close_any_dialog)) };
            assert_ne!(timer, 0);
            // The two notices differ, so each assertion sees the notice of its own step.
            for (step, expected) in [("text", NOT_EMPTY_NOTICE), ("selection", NO_CARET_NOTICE)] {
                if step == "selection" {
                    let mut preview = state.preview.borrow_mut();
                    preview.move_horizontal(Right, true);
                    state.sync_active_tsf(&mut preview);
                    assert!(preview.agent_body_insert_position().is_err(), "{ext}: a selection is no insertion point");
                }
                menu(owner, MenuCommand::ModelBasicDraftAgent);
                fail_on_modal_hook_failure();
                assert_eq!(state.preview.borrow().notice(), Some(expected), "{ext} {step}");
                assert_eq!(OPENED.get(), 0, "{ext} {step}: a refusal opens no dialog");
                assert!(!state.model_session.has_request() && !state.agent_loop_busy(), "{ext} {step}: nothing was sent");
                assert!(state.preview.borrow().is_current_version(before), "{ext} {step}: the document changed");
            }
            let _ = unsafe { KillTimer(Some(owner), timer) };
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{ext}: the opened file is untouched");
            println!("{format:?} G089 agent window refusals: verified");
        }
        drop(watchdog);
        MACRO_TEST_PROFILE.take();
    });
}
