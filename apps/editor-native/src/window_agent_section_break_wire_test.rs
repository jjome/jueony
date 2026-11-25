use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use crate::find_dialog::FindDirection;
use jueony_editor_native::{Paragraph, TextPosition};
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, IDCANCEL, IDNO, IDOK, IDYES, SetDlgItemTextW};

const TOOL: &str = "split_body_section";
const PROMPT: &str = "로컬에서 확인한 본문 구역 나누기를 제안하세요.";
const PRIVATE: &str = "PRIVATE_A028앞";

thread_local! {
    static LOCAL: Cell<Option<&'static str>> = const { Cell::new(None) };
}

unsafe extern "system" fn choose_local(owner: HWND, message: u32, timer: usize, tick: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 80];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    let Some(case) = LOCAL.get() else { return };
    let (action, finished) = match String::from_utf16_lossy(&title[..len]).as_str() {
        "구역 나누기 대상 확인" if case == "local-cancel" => (IDNO, true),
        "구역 나누기 대상 확인" => (IDYES, false),
        "새 구역 설정 방식" if case == "setup-cancel" => (IDCANCEL, true),
        "새 구역 설정 방식" if configured(case) => (IDYES, false),
        "새 구역 설정 방식" => (IDNO, true),
        "새 구역 용지 설정" => {
            unsafe { crate::page_setup_dialog::apply_landscape_in_test(owner, message, 0, tick) };
            return;
        }
        "새 구역 쪽 테두리 포함" => {
            unsafe { SetDlgItemTextW(dialog, 610, w!("1")).unwrap() };
            (IDOK, true)
        }
        _ => return,
    };
    unsafe {
        if finished {
            LOCAL.take();
            let _ = KillTimer(Some(owner), timer);
        }
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(action.0 as usize)), None);
    }
}

fn configured(case: &str) -> bool {
    matches!(case, "edit-cancel" | "stale" | "locked" | "tab-changed" | "apply-settings" | "invalid")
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
            for case in ["unsupported", "local-cancel", "setup-cancel", "network-cancel", "injected", "invalid",
                "edit-cancel", "stale", "locked", "tab-changed", "apply", "apply-settings"] {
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
                    println!("{ext}/{case}: verified");
                    continue;
                }
                LOCAL.set(Some(case));
                assert_ne!(unsafe { SetTimer(Some(owner), 781, 20, Some(choose_local)) }, 0);
                if matches!(case, "local-cancel" | "setup-cancel") {
                    invoke();
                    assert!(LOCAL.take().is_none());
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    println!("{ext}/{case}: verified");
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
                    println!("{ext}/{case}: verified");
                    continue;
                }
                let configured = configured(case);
                let args = match case {
                    "injected" => json!({"slot":0,"paragraph":1}),
                    "invalid" => json!({"slot":0,"newPageSetup":{"landscape":true}}),
                    _ => json!({"slot":0}),
                };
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
                let schema = &sent["tools"][0]["parameters"];
                assert_eq!(*schema, json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false
                }));
                release.send(()).unwrap();
                server.join().unwrap();
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                let invalid = matches!(case, "injected" | "invalid");
                if !invalid {
                    REVIEW_ACTION.set(Some((case != "edit-cancel", Instant::now() + Duration::from_secs(5))));
                    assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                }
                unsafe {
                    SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
                    let _ = KillTimer(Some(owner), 127);
                }
                if !invalid {
                    assert!(REVIEW_ACTION.take().is_none());
                    let [_, before_text, after_text] = OBSERVED.take().unwrap();
                    assert!(before_text.contains(PRIVATE));
                    assert!(after_text.contains("[새 구역]"));
                    if configured {
                        assert!(after_text.contains("가로"));
                        assert!(after_text.contains("왼쪽 25.400"));
                        assert!(after_text.contains("머리말 포함 · 꼬리말 제외"));
                    }
                } else {
                    assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                }
                assert_eq!(stamp(), before);
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, matches!(case, "apply" | "apply-settings" | "stale" | "locked" | "tab-changed"));
                if case == "stale" { state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Left, false); }
                if case == "locked" { state.file_prompt.set(true); }
                if case == "tab-changed" {
                    let source_tab = state.active_document_tab();
                    state.change_tab_during_test_prompt(owner);
                    assert_ne!(state.active_document_tab(), source_tab);
                    let other = stamp();
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(stamp(), other);
                    assert_eq!(std::fs::read(path).unwrap(), original);
                    println!("{ext}/{case}: verified");
                    continue;
                }
                if queued { unsafe { DispatchMessageW(&message); } }
                if case == "locked" { state.file_prompt.set(false); }
                if matches!(case, "apply" | "apply-settings") {
                    assert_eq!(stamp().revision, before.revision + 1);
                    let output = scratch.path().join(format!("accepted-{case}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let saved = author.open_file(output).unwrap();
                    assert_eq!(author.paragraph(saved, at(0, 0).paragraph), Ok(PRIVATE));
                    assert_eq!(author.paragraph(saved, at(1, 0).paragraph), Ok("뒤"));
                    assert_eq!(author.paragraph(saved, at(2, 0).paragraph), Ok("이웃원문"));
                    assert_eq!(author.section_page_setup(saved, 0), Ok(left));
                    let mut expected = left;
                    if configured {
                        expected.orientation = jueony_editor_native::PageOrientation::Landscape;
                        expected.margins.left = crate::page_setup_dialog::parse_mm("25.4").unwrap();
                        let policy = author.section_page_border_policy(saved, 1).unwrap();
                        for inclusion in [policy.both, policy.odd, policy.even] {
                            assert!(inclusion.header);
                            assert!(!inclusion.footer);
                        }
                    }
                    assert_eq!(author.section_page_setup(saved, 1), Ok(expected));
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
