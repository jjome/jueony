use super::*;
use crate::find_dialog::FindDirection;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "merge_adjacent_body_sections";
const PROMPT: &str = "로컬에서 확인한 인접 본문 구역 합치기를 제안하세요.";

#[test]
fn native_openai_a026_section_merge() {
    window_tabs_test::on_worker_desktop("native_openai_a026_section_merge", || {
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        window_institution_policy_test::set_institutional_policy_fixture(None);
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let provider = ProviderId::OpenAiResponses;
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let mut author = jueony_editor_native::open();
        let seed = author.open_document(include_bytes!("../tests/fixtures/section-merge-page-break.hwpx")).unwrap();
        let invoke = || menu(owner, MenuCommand::ModelSectionMerge);
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = author.encode_document(seed, format).unwrap();
            for case in ["first-section", "network-cancel", "edit-cancel", "inject", "stale", "apply"] {
                let path = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&path, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let before = stamp();
                if case == "first-section" {
                    invoke();
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    continue;
                }
                {
                    let mut preview = state.preview.borrow_mut();
                    preview.find_body("오른쪽", FindDirection::Forward).unwrap();
                    preview.move_horizontal(Direction::Right, false);
                    assert_eq!(preview.body_insertion().unwrap().1.paragraph.section, 1);
                    state.sync_active_tsf(&mut preview);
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
                let arguments = if case == "inject" { json!({"slot":0,"right":2}) } else { json!({"slot":0}) };
                let response = json!({"status":"completed","output":[{"type":"function_call","status":"completed",
                    "call_id":"call_merge","name":TOOL,"arguments":arguments.to_string()}]}).to_string().into_bytes();
                let (port, wire, server) = openai_server(response, false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, provider, Some(MODEL), None, None, invoke);
                let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(sent["input"], PROMPT);
                assert_eq!(sent["tool_choice"], json!({"type":"function","name":TOOL}));
                assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
                assert_eq!(sent["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false
                }));
                wait_for_worker(state);
                let id = state.model_session.test_worker().unwrap().id;
                if case != "inject" {
                    REVIEW_ACTION.set(Some((case != "edit-cancel", Instant::now() + Duration::from_secs(5))));
                    assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) }, 0);
                }
                unsafe {
                    SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
                    let _ = KillTimer(Some(owner), 127);
                }
                assert!(REVIEW_ACTION.take().is_none());
                if case == "inject" {
                    assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                }
                assert_eq!(stamp(), before);
                let mut queued = MSG::default();
                let has_apply = unsafe { PeekMessageW(&mut queued, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(has_apply, matches!(case, "stale" | "apply"));
                if case == "stale" {
                    state.preview.borrow_mut().move_horizontal(Direction::Left, false);
                }
                if has_apply { unsafe { DispatchMessageW(&queued); } }
                if case == "apply" {
                    assert_eq!(stamp().revision, before.revision + 1);
                    for (phase, pages) in [("merged", 3), ("undo", 4)] {
                        if phase == "undo" { menu(owner, MenuCommand::Undo); }
                        let copy = scratch.path().join(format!("{phase}.{ext}"));
                        state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                        let saved = author.open_file(copy).unwrap();
                        let layout = author.page_layout(saved, 0..pages).unwrap();
                        assert_eq!(layout.total_pages, pages);
                        assert!(layout.pages.iter().flat_map(|page| &page.text).any(|run| run.text == "오른쪽"));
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
