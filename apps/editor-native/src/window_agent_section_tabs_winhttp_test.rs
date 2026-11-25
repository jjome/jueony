use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

unsafe extern "system" fn drive_section_tabs(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW;
    let Some(dialog) = owned_popup(owner) else { return };
    if unsafe { SetDlgItemTextW(dialog, 610, windows::core::w!("6500")) }.is_err() { return; }
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a042_section_tabs_menu() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;

    on_test_desktop("OpenAiSectionTabsRelease", |desktop| {
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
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
        set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
        use jueony_editor_native::{DocumentFormat, PageLength, Paragraph, ParagraphTabs, ParagraphTabStop, ReplaceText, TextPosition, TextRange};
        let mut seed = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = seed.create_document().unwrap();
        let body = seed.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫째이웃",
        }).unwrap();
        let split = seed.insert_section_break(body, TextPosition { paragraph, byte: "첫째".len() }).unwrap().version;
        let explicit = ParagraphTabs { stops: vec![ParagraphTabStop { position: 18000, alignment: 0, leader: 0 }], ..Default::default() };
        let fixture = seed.set_paragraph_tabs(split, paragraph, explicit.clone()).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(fixture, format).unwrap();
            for scenario in ["deny-policy", "deny-send", "decline", "forged", "duplicate", "stale-edit", "stale-tab", "stale-section", "stale-source", "apply"] {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                assert_eq!(state.preview.borrow().current_section_tabs().unwrap().1, 0);
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                let before = version();
                let timer = unsafe { SetTimer(Some(owner), 149, 25, Some(drive_section_tabs)) };
                assert_ne!(timer, 0);
                let invoke = || menu(owner, MenuCommand::ModelSectionTabs);
                if matches!(scenario, "deny-send" | "deny-policy") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    if scenario == "deny-policy" {
                        let denied = scratch.path().join("deny.json");
                        std::fs::write(&denied, r#"{"version":1,"rules":[]}"#).unwrap();
                        set_institutional_policy_fixture(Some(denied.into_os_string()));
                        with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                        set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                    } else {
                        decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke);
                    }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert_eq!(version(), before);
                    continue;
                }
                let call = json!({
                    "type":"function_call","status":"completed","call_id":"release_section_tabs",
                    "name":"set_section_default_tabs","arguments": if scenario == "forged" { "{\"slot\":0,\"section\":1,\"spacing\":1}" } else { "{\"slot\":0}" },
                });
                let calls = if scenario == "duplicate" { vec![call.clone(), call] } else { vec![call] };
                let reply = json!({"status":"completed","output":calls}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], "로컬 슬롯의 구역 기본 탭 간격 적용을 제안하세요.");
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert_eq!(payload["tools"][0]["name"], "set_section_default_tabs");
                assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
                assert!(!payload.to_string().contains("6500"));
                assert!(!payload.to_string().contains("첫째"));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-tab" {
                    assert!(state.create_document_tab(owner, None));
                } else if scenario == "stale-edit" {
                    assert!(state.preview.borrow_mut().committed_unit(120));
                } else if scenario == "stale-section" {
                    let mut preview = state.preview.borrow_mut();
                    preview.find_body("이웃", crate::find_dialog::FindDirection::Forward).unwrap();
                    preview.move_horizontal(crate::selection::Direction::Left, false);
                    assert_eq!(preview.current_section_tabs().unwrap().1, 1);
                }
                if scenario == "stale-source" {
                    std::fs::write(&path, b"external synthetic replacement").unwrap();
                }
                REVIEW_ACTION.set(Some((scenario == "apply", Instant::now() + Duration::from_secs(5))));
                let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(review_timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), review_timer); }
                assert_eq!(REVIEW_ACTION.take().is_some(), matches!(scenario, "stale-tab" | "stale-edit" | "stale-section" | "stale-source" | "forged" | "duplicate"));
                if matches!(scenario, "decline" | "apply") {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("1구역") && old.contains("4000 HWPUNIT"));
                    assert!(new.contains("1구역") && new.contains("6500 HWPUNIT"));
                }
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, scenario == "apply");
                if queued {
                    unsafe { DispatchMessageW(&msg); DispatchMessageW(&msg); }
                    assert_eq!(version().revision, before.revision + 1);
                    let mut reopened = jueony_editor_native::open();
                    let mut source = jueony_editor_native::open();
                    let original = source.open_file(path.clone()).unwrap();
                    let output = scratch.path().join(format!("approved.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let revision = reopened.open_file(output).unwrap();
                    assert_eq!(reopened.section_default_tab_spacing(revision, 0), Ok(PageLength(6500)));
                    assert_eq!(reopened.section_default_tab_spacing(revision, 1), source.section_default_tab_spacing(original, 1));
                    assert_eq!(reopened.paragraph_tabs(revision, paragraph), Ok(explicit.clone()));
                    assert_eq!(reopened.page_layout(revision, 1..2), source.page_layout(original, 1..2));
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().current_section_tabs().unwrap().2, PageLength(4000));
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
                        Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if scenario == "decline" {
                    assert_eq!(version(), before);
                }
                if scenario == "stale-source" {
                    assert_eq!(std::fs::read(&path).unwrap(), b"external synthetic replacement");
                } else {
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                }
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}


unsafe extern "system" fn drive_section_paper(owner: HWND, message: u32, timer: usize, tick: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, SetDlgItemTextW};
    if let Some(dialog) = owned_popup(owner) {
        let mut title = [0u16; 64];
        let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
        if title[..len].iter().copied().eq("1구역 용지 설정 제안".encode_utf16()) {
            let _ = unsafe { SetDlgItemTextW(dialog, 562, windows::core::w!("200")) };
        }
    }
    unsafe { crate::page_setup_dialog::apply_landscape_in_test(owner, message, timer, tick) };
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a034_section_paper_menu() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;

    on_test_desktop("OpenAiSectionPaperRelease", |desktop| {
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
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
        set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
        use jueony_editor_native::{DocumentFormat, PageLength, PageOrientation, Paragraph, ReplaceText, TextPosition, TextRange};
        let mut seed = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = seed.create_document().unwrap();
        let body = seed.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫째이웃",
        }).unwrap();
        let split = seed.insert_section_break(body, TextPosition { paragraph, byte: "첫째".len() }).unwrap().version;
        let fixture = split;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(fixture, format).unwrap();
            for scenario in ["deny-policy", "deny-send", "decline", "forged", "duplicate", "stale-edit", "stale-tab", "stale-section", "stale-source", "apply"] {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                assert_eq!(state.preview.borrow().current_page_setup().unwrap().1, 0);
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                let before = version();
                let timer = unsafe { SetTimer(Some(owner), 149, 25, Some(drive_section_paper)) };
                assert_ne!(timer, 0);
                let invoke = || menu(owner, MenuCommand::ModelSectionPaper);
                if matches!(scenario, "deny-send" | "deny-policy") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    if scenario == "deny-policy" {
                        let denied = scratch.path().join("deny.json");
                        std::fs::write(&denied, r#"{"version":1,"rules":[]}"#).unwrap();
                        set_institutional_policy_fixture(Some(denied.into_os_string()));
                        with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                        set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                    } else {
                        decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke);
                    }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert_eq!(version(), before);
                    continue;
                }
                let call = json!({
                    "type":"function_call","status":"completed","call_id":"release_section_paper",
                    "name":"set_section_paper","arguments": if scenario == "forged" { "{\"slot\":0,\"section\":1,\"orientation\":1}" } else { "{\"slot\":0}" },
                });
                let calls = if scenario == "duplicate" { vec![call.clone(), call] } else { vec![call] };
                let reply = json!({"status":"completed","output":calls}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], OpenAiResponses::SECTION_PAPER_PROMPT);
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert_eq!(payload["tools"][0]["name"], "set_section_paper");
                assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
                assert!(!payload.to_string().contains("56693"));
                assert!(!payload.to_string().contains("첫째"));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-tab" {
                    assert!(state.create_document_tab(owner, None));
                } else if scenario == "stale-edit" {
                    assert!(state.preview.borrow_mut().committed_unit(120));
                } else if scenario == "stale-section" {
                    let mut preview = state.preview.borrow_mut();
                    preview.find_body("이웃", crate::find_dialog::FindDirection::Forward).unwrap();
                    preview.move_horizontal(crate::selection::Direction::Left, false);
                    assert_eq!(preview.current_page_setup().unwrap().1, 1);
                }
                if scenario == "stale-source" {
                    std::fs::write(&path, b"external synthetic replacement").unwrap();
                }
                REVIEW_ACTION.set(Some((scenario == "apply", Instant::now() + Duration::from_secs(5))));
                let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(review_timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), review_timer); }
                assert_eq!(REVIEW_ACTION.take().is_some(), matches!(scenario, "stale-tab" | "stale-edit" | "stale-section" | "stale-source" | "forged" | "duplicate"));
                if matches!(scenario, "decline" | "apply") {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("1구역") && old.contains("세로"));
                    assert!(new.contains("1구역") && new.contains("가로") && new.contains("왼쪽 7200"));
                }
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, scenario == "apply");
                if queued {
                    unsafe { DispatchMessageW(&msg); DispatchMessageW(&msg); }
                    assert_eq!(version().revision, before.revision + 1);
                    let mut reopened = jueony_editor_native::open();
                    let mut source = jueony_editor_native::open();
                    let original = source.open_file(path.clone()).unwrap();
                    let output = scratch.path().join(format!("approved.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let revision = reopened.open_file(output).unwrap();
                    let initial = source.section_page_setup(original, 0).unwrap();
                    let mut expected = initial;
                    expected.orientation = PageOrientation::Landscape;
                    expected.paper_width = PageLength(56693);
                    expected.margins.left = PageLength(7200);
                    assert_eq!(reopened.section_page_setup(revision, 0), Ok(expected));
                    assert_eq!(reopened.section_page_setup(revision, 1), source.section_page_setup(original, 1));
                    assert_eq!(reopened.paragraph(revision, paragraph), Ok("첫째"));
                    let pages = reopened.page_layout(revision, 0..2).unwrap();
                    assert_eq!(pages.total_pages, 2);
                    assert!(pages.pages[0].size.width > pages.pages[0].size.height);
                    assert_eq!(reopened.page_layout(revision, 1..2), source.page_layout(original, 1..2));
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().current_page_setup().unwrap().2, initial);
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
                        Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if scenario == "decline" {
                    assert_eq!(version(), before);
                }
                if scenario == "stale-source" {
                    assert_eq!(std::fs::read(&path).unwrap(), b"external synthetic replacement");
                } else {
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                }
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}
