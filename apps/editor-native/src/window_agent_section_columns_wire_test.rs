use super::*;
use crate::find_dialog::FindDirection;
use jueony_editor_native::{PageLength, Paragraph, TextPosition};
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, IDCANCEL, IDOK, SetDlgItemTextW};

const TOOL: &str = "set_columns";
const PRIVATE: &str = "PRIVATE_A040본문";

thread_local! {
    static LOCAL: Cell<Option<&'static str>> = const { Cell::new(None) };
}

unsafe extern "system" fn choose_columns(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 80];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if String::from_utf16_lossy(&title[..len]) != "AI 구역 단 설정 대상" { return; }
    let case = LOCAL.take().unwrap();
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        let action = if case == "local-cancel" {
            IDCANCEL
        } else {
            let value = match case {
                "apply-one" => w!("1, 0"),
                "invalid-local" => w!("1, 900"),
                _ => w!("2, 900"),
            };
            SetDlgItemTextW(dialog, 610, value).unwrap();
            IDOK
        };
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(action.0 as usize)), None);
    }
}

#[test]
fn native_openai_a040_section_columns() {
    use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
    window_tabs_test::on_worker_desktop("native_openai_a040_section_columns", || {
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
        let blank = author.create_document().unwrap();
        let one = author.paste_body(blank, at(0, 0), at(0, 0), &format!("{PRIVATE}이웃 원문")).unwrap().version;
        let one = author.insert_section_break(one, at(0, PRIVATE.len())).unwrap().version;
        let mut paper = author.section_page_setup(one, 1).unwrap();
        paper.paper_width.0 += 100;
        let one = author.set_section_page_setup(one, 1, paper).unwrap();
        let hwp_one = author.encode_document(one, DocumentFormat::Hwp).unwrap();
        let hwpx_one = author.encode_document(one, DocumentFormat::Hwpx).unwrap();
        let two = author.set_section_columns(one, 0, 2, PageLength(1200)).unwrap();
        let invoke = || menu(owner, MenuCommand::ModelSectionColumns);
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        assert_eq!(MenuCommand::ModelSectionColumns as u32, 1690);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let one_bytes = if format == DocumentFormat::Hwp { &hwp_one } else { &hwpx_one };
            let two_bytes = author.encode_document(two, format).unwrap();
            for case in ["local-cancel", "invalid-local", "injected", "edit-cancel", "stale",
                "locked", "source", "apply-two", "apply-one"] {
                let original = if case == "apply-one" { &two_bytes } else { one_bytes };
                let path = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&path, original).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                {
                    let mut preview = state.preview.borrow_mut();
                    assert!(preview.find_body("A040", FindDirection::Forward).is_some());
                    preview.move_horizontal(crate::selection::Direction::Left, false);
                }
                let before = stamp();
                LOCAL.set(Some(case));
                assert_ne!(unsafe { SetTimer(Some(owner), 790, 20, Some(choose_columns)) }, 0);
                if matches!(case, "local-cancel" | "invalid-local") {
                    invoke();
                    assert!(LOCAL.take().is_none());
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    println!("{ext}/{case}: verified");
                    continue;
                }
                let args = if case == "injected" { json!({"slot":0,"count":2}) } else { json!({"slot":0}) };
                let response = json!({"status":"completed","output":[{"type":"function_call","status":"completed",
                    "call_id":"call_columns","name":TOOL,"arguments":args.to_string()}]}).to_string().into_bytes();
                let (release, gate) = mpsc::channel();
                let (port, wire, server) = openai_server_with_response_gate(response, false, Some(gate));
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, provider, Some(MODEL), None, None, invoke);
                let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert_eq!(sent["input"], "로컬에서 선택한 구역 단 설정을 제안하세요.");
                assert_eq!(sent["tool_choice"], json!({"type":"function","name":TOOL}));
                assert_eq!(sent["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false
                }));
                assert!(!sent.to_string().contains(PRIVATE));
                assert!(!sent.to_string().contains("900"));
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
                let next = if case == "apply-one" { (1, PageLength(0)) } else { (2, PageLength(900)) };
                if case != "injected" {
                    assert!(REVIEW_ACTION.take().is_none());
                    let [_, before_text, after_text] = OBSERVED.take().unwrap();
                    assert!(before_text.contains("1구역"));
                    assert!(after_text.contains(&format!("동일 너비 {}단 · 간격 {} HWPUNIT", next.0, next.1.0)));
                } else {
                    assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                }
                assert_eq!(stamp(), before);
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, !matches!(case, "edit-cancel" | "injected"));
                if case == "stale" { state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Left, false); }
                if case == "locked" { state.file_prompt.set(true); }
                if case == "source" { std::fs::write(&path, &two_bytes).unwrap(); }
                if queued { unsafe { DispatchMessageW(&message); } }
                if case == "locked" { state.file_prompt.set(false); }
                if matches!(case, "apply-one" | "apply-two") {
                    assert_eq!(stamp().revision, before.revision + 1);
                    let output = scratch.path().join(format!("accepted-{case}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let saved = author.open_file(output).unwrap();
                    assert_eq!(author.section_columns(saved, 0), Ok(next));
                    assert_eq!(author.section_columns(saved, 1), Ok((1, PageLength(0))));
                    assert_eq!(author.section_page_setup(saved, 1), Ok(paper));
                    assert_eq!(author.paragraph(saved, at(0, 0).paragraph), Ok(PRIVATE));
                    assert_eq!(author.paragraph(saved, at(1, 0).paragraph), Ok("이웃 원문"));
                    menu(owner, MenuCommand::Undo);
                    let view = state.preview.borrow();
                    let target = view.body_insertion().unwrap();
                    let initial = if case == "apply-one" { (2, PageLength(1200)) } else { (1, PageLength(0)) };
                    assert_eq!(view.section_columns_at(target), Ok(initial));
                } else {
                    assert_eq!(stamp(), before);
                }
                let expected = if case == "source" { &two_bytes } else { original };
                assert_eq!(&std::fs::read(&path).unwrap(), expected);
                let end = stamp();
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), end);
                println!("{ext}/{case}: verified");
            }
        }
        FIXTURE.take();
    });
}
