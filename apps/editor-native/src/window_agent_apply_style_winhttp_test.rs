use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

unsafe extern "system" fn drive_apply_style_picker(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_UP};
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        for key in [VK_UP, VK_RETURN] {
            let _ = PostMessageW(Some(owner), WM_KEYDOWN, WPARAM(key.0.into()), LPARAM(1));
        }
    }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a039_apply_style_release_menu() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{DocumentFormat, Paragraph};
    on_test_desktop("OpenAiApplyStyleRelease", |_| {
        crate::window::window_body_style::set_test_style_menu_position(windows::Win32::Foundation::POINT { x: 64, y: 64 });
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.last_provider.set(ProviderId::OpenAiResponses);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: MODEL.into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let policy = scratch.path().join("policy.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":ModelSelection::openai(MODEL.into()).unwrap().destination(),
            "uploads":["prompt"],
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let canonical = seed.encode_document(blank, DocumentFormat::Hwpx).unwrap();
        let blank = seed.open_document(&canonical).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = jueony_editor_native::TextPosition { paragraph, byte: 0 };
        let text = seed.paste_body(blank, at, at, "로컬 원문").unwrap().version;
        let (styled, id) = seed.create_paragraph_style(text, 0, "로컬 원래 이름").unwrap();
        let (styled, next) = seed.create_paragraph_style(styled, 0, "로컬 다음 스타일").unwrap();
        let source = seed.set_paragraph_style(styled, paragraph, id).unwrap();
        let source = seed.set_paragraph_alignment(source, paragraph, jueony_editor_native::ParagraphAlignment::Center).unwrap();

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(source, format).unwrap();
            let catalog = seed.paragraph_style_declarations(source).unwrap();
            for scenario in ["deny-send", "decline", "stale-tab", "stale-caret", "forged", "apply"] {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                let before = version();
                let timer = unsafe { SetTimer(Some(owner), 149, 25, Some(drive_apply_style_picker)) };
                assert_ne!(timer, 0);
                let invoke = || menu(owner, MenuCommand::ModelApplyStyle);
                if scenario == "deny-send" {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert_eq!(version(), before);
                    continue;
                }
                let reply = json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"release_apply_style",
                    "name":"apply_stored_paragraph_style","arguments": if scenario == "forged" { "{\"slot\":0,\"style\":0}" } else { "{\"slot\":0}" },
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], OpenAiResponses::APPLY_STYLE_PROMPT);
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert!(!payload.to_string().contains("로컬 다음 스타일"));
                assert!(!payload.to_string().contains("로컬 원래 이름"));
                assert!(!payload.to_string().contains("로컬 원문"));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-tab" {
                    assert!(state.create_document_tab(owner, None));
                }
                if scenario == "stale-caret" {
                    state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Right, false);
                }
                let rejected = matches!(scenario, "stale-tab" | "stale-caret" | "forged");
                REVIEW_ACTION.set(Some((scenario == "apply", Instant::now() + Duration::from_secs(5))));
                let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(review_timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), review_timer); }
                assert_eq!(REVIEW_ACTION.take().is_some(), rejected);
                if !rejected {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("로컬 원래 이름"));
                    assert!(new.contains("로컬 다음 스타일"));
                    assert!(old.contains(&format!("로컬 원래 이름 (#{id})")));
                    assert!(new.contains(&format!("문단 스타일 로컬 다음 스타일 (#{next})")));
                }
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, scenario == "apply");
                if queued {
                    unsafe { DispatchMessageW(&msg); DispatchMessageW(&msg); }
                    assert_eq!(version().revision, before.revision + 1);
                    let mut reopened = jueony_editor_native::open();
                    let output = scratch.path().join(format!("approved.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let revision = reopened.open_file(output).unwrap();
                    assert_eq!(reopened.paragraph_style(revision, paragraph), Ok(next));
                    assert_eq!(reopened.paragraph_style_declarations(revision).unwrap(), catalog);
                    assert_eq!(reopened.paragraph_alignment(revision, paragraph), Ok(jueony_editor_native::ParagraphAlignment::Center));
                    menu(owner, MenuCommand::Undo);
                    let output = scratch.path().join(format!("undone.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let revision = reopened.open_file(output).unwrap();
                    assert_eq!(reopened.paragraph_style(revision, paragraph), Ok(id));
                    assert_eq!(reopened.paragraph(revision, paragraph), Ok("로컬 원문"));
                    assert_eq!(reopened.paragraph_style_declarations(revision).unwrap(), catalog);
                    assert_eq!(reopened.paragraph_alignment(revision, paragraph), Ok(jueony_editor_native::ParagraphAlignment::Center));
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if scenario == "decline" {
                    assert_eq!(version(), before);
                }
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}
