use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use crate::find_dialog::FindDirection;
use jueony_editor_native::{Paragraph, TextPosition};
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, IDYES, IDNO};

const TOOL: &str = "split_body_section";
const PROMPT: &str = "로컬에서 확인한 본문 구역 나누기를 제안하세요.";
const PRIVATE: &str = "PRIVATE_A028앞";

thread_local! {
    static LOCAL: Cell<Option<bool>> = const { Cell::new(None) };
}

unsafe extern "system" fn choose_local(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 80];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if String::from_utf16_lossy(&title[..len]) != "구역 나누기 대상 확인" { return; }
    let yes = LOCAL.take().unwrap();
    let action = if yes { IDYES } else { IDNO };
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(action.0 as usize)), None);
    }
}

#[test]
fn native_openai_a028_section_break() {
    use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
    window_tabs_test::on_worker_desktop("native_openai_a028_section_break", || {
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
        let at = |section, byte| TextPosition { paragraph: Paragraph { section, index: 0 }, byte };
        let start = at(0, 0);
        let blank = author.create_document().unwrap();
        let seeded = author.paste_body(blank, start, start, &format!("{PRIVATE}뒤이웃원문")).unwrap().version;
        let seeded = author.insert_section_break(seeded, at(0, format!("{PRIVATE}뒤").len())).unwrap().version;
        let left = author.section_page_setup(seeded, 0).unwrap();
        let mut neighbor = author.section_page_setup(seeded, 1).unwrap();
        neighbor.paper_width.0 += 100;
        let seeded = author.set_section_page_setup(seeded, 1, neighbor).unwrap();
        let protected = author.open_document(&author.encode_document(seeded, DocumentFormat::Hwpx).unwrap()).unwrap();
        let protected = author.add_body_bookmark(protected, start, "보호").unwrap().version;
        let invoke = || menu(owner, MenuCommand::ModelSectionBreak);
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        assert_eq!(MenuCommand::ModelSectionBreak as u32, 1666);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for case in ["unsupported", "local-cancel", "network-cancel", "injected", "edit-cancel", "stale", "apply"] {
                let original = author.encode_document(if case == "unsupported" { protected } else { seeded }, format).unwrap();
                let path = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&path, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                {
                    let mut preview = state.preview.borrow_mut();
                    if preview.find_body("뒤", FindDirection::Forward).is_some() {
                        preview.move_horizontal(crate::selection::Direction::Left, false);
                    } else {
                        assert_eq!(case, "unsupported");
                    }
                }
                let before = stamp();
                if case == "unsupported" {
                    invoke();
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    continue;
                }
                LOCAL.set(Some(case != "local-cancel"));
                assert_ne!(unsafe { SetTimer(Some(owner), 781, 20, Some(choose_local)) }, 0);
                if case == "local-cancel" {
                    invoke();
                    assert!(LOCAL.take().is_none());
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
                let args = if case == "injected" { json!({"slot":0,"paragraph":1}) } else { json!({"slot":0}) };
                let response = json!({"status":"completed","output":[{"type":"function_call","status":"completed",
                    "call_id":"call_break","name":TOOL,"arguments":args.to_string()}]}).to_string().into_bytes();
                let (release, gate) = mpsc::channel();
                let (port, wire, server) = openai_server_with_response_gate(response, false, Some(gate));
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, provider, Some(MODEL), None, None, invoke);
                let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert_eq!(sent["model"], MODEL);
                assert_eq!(sent["input"], PROMPT);
                assert_eq!(sent["tool_choice"], json!({"type":"function","name":TOOL}));
                assert!(!sent.to_string().contains(PRIVATE));
                assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
                assert_eq!(sent["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false
                }));
                release.send(()).unwrap();
                server.join().unwrap();
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if case != "injected" {
                    REVIEW_ACTION.set(Some((case != "edit-cancel", Instant::now() + Duration::from_secs(5))));
                    assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                }
                unsafe {
                    SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
                    let _ = KillTimer(Some(owner), 127);
                }
                if case != "injected" {
                    assert!(REVIEW_ACTION.take().is_none());
                    let [_, before_text, after_text] = OBSERVED.take().unwrap();
                    assert!(before_text.contains(PRIVATE));
                    assert!(after_text.contains("[새 구역]"));
                } else {
                    assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                }
                assert_eq!(stamp(), before);
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, matches!(case, "apply" | "stale"));
                if case == "stale" { state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Left, false); }
                if queued { unsafe { DispatchMessageW(&message); } }
                if case == "apply" {
                    assert_eq!(stamp().revision, before.revision + 1);
                    let output = scratch.path().join(format!("accepted.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let saved = author.open_file(output).unwrap();
                    assert_eq!(author.paragraph(saved, at(0, 0).paragraph), Ok(PRIVATE));
                    assert_eq!(author.paragraph(saved, at(1, 0).paragraph), Ok("뒤"));
                    assert_eq!(author.paragraph(saved, at(2, 0).paragraph), Ok("이웃원문"));
                    assert_eq!(author.section_page_setup(saved, 0), Ok(left));
                    assert_eq!(author.section_page_setup(saved, 1), Ok(left));
                    assert_eq!(author.section_page_setup(saved, 2), Ok(neighbor));
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().page_count().unwrap(), 2);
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
