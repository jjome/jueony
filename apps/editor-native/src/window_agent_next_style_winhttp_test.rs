use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a011_outline_release_menu() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, workspaces::{WorkspaceCommand, WorkspaceStore}};
    on_test_desktop("OpenAiOutlineRelease", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut store = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "로컬 업무 비공개" }).unwrap();
        state.load_view_profile(profile);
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
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph, byte: 0 };
        let text = seed.paste_body(blank, at, at, "로컬 원문이웃 구역").unwrap().version;
        let split = seed.insert_section_break(text, TextPosition { paragraph, byte: "로컬 원문".len() }).unwrap();
        let remote = split.caret.paragraph;
        let (plain, remote_style) = seed.create_paragraph_style(split.version, 0, "로컬 이웃 스타일").unwrap();
        let plain = seed.set_paragraph_style(plain, remote, remote_style).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for (scenario, source_level, requested, goal) in [
                ("deny-send", None, "2", Some(1)), ("decline", None, "2", Some(1)),
                ("apply", None, "2", Some(1)), ("clear", Some(1), "0", None),
            ] {
                let native = seed.open_document(&seed.encode_document(plain, format).unwrap()).unwrap();
                let native = seed.set_paragraph_outline(native, paragraph, source_level).unwrap();
                let definition = seed.paragraph_outline(native, paragraph).unwrap().definition_id;
                let remote_outline = seed.paragraph_outline(native, remote).unwrap();
                let definitions = seed.paragraph_numbering_definition_count(native).unwrap();
                let bytes = seed.encode_document(native, format).unwrap();
                let input = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&input, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                let before = version();
                let invoke = || super::super::super::window_tabs_test::answer_single_line_dialog(
                    &window, MenuCommand::ModelParagraphOutline, "AI 문단 개요 수준", Some(requested));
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
                    "type":"function_call","status":"completed","call_id":"local_outline",
                    "name":"set_paragraph_outline","arguments":"{\"slot\":0}",
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], OpenAiResponses::OUTLINE_PROMPT);
                assert_eq!(payload["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false
                }));
                for private in ["로컬 원문", "로컬 업무 비공개", "로컬 이웃 스타일"] {
                    assert!(!payload.to_string().contains(private));
                }
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                let accept = scenario != "decline";
                REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
                let [_, old, new] = OBSERVED.take().unwrap();
                assert!(new.contains(&format!("개요 정의 {definition}")));
                assert_ne!(old, new);
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, accept);
                if queued {
                    unsafe { DispatchMessageW(&message); DispatchMessageW(&message); }
                    assert_eq!(version().revision, before.revision + 1);
                    let check = |label: &str, level| {
                        let output = scratch.path().join(format!("{scenario}-{label}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let mut reopened = jueony_editor_native::open();
                        let saved = reopened.open_file(output).unwrap();
                        let outline = reopened.paragraph_outline(saved, paragraph).unwrap();
                        assert_eq!((outline.definition_id, outline.level), (definition, level));
                        assert_eq!(reopened.paragraph(saved, paragraph), Ok("로컬 원문"));
                        assert_eq!(reopened.paragraph(saved, remote), Ok("이웃 구역"));
                        assert_eq!(reopened.paragraph_style(saved, remote), Ok(remote_style));
                        assert_eq!(reopened.paragraph_outline(saved, remote), Ok(remote_outline));
                        assert_eq!(reopened.paragraph_numbering_definition_count(saved), Ok(definitions));
                    };
                    check("applied", goal);
                    menu(owner, MenuCommand::Undo);
                    check("undo", source_level);
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else {
                    assert_eq!(version(), before);
                }
                assert_eq!(std::fs::read(input).unwrap(), bytes);
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a013_numbering_clone_release_menu() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use jueony_editor_native::{BasicNumbering, BasicNumberingPattern, DocumentFormat, Paragraph, ParagraphNumbering, TextPosition, workspaces::{WorkspaceCommand, WorkspaceStore}};
    on_test_desktop("OpenAiNumberingCloneRelease", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut store = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "로컬 업무 비공개" }).unwrap();
        state.load_view_profile(profile);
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
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph, byte: 0 };
        let neighbor = Paragraph { index: 1, ..paragraph };
        let text = seed.paste_body(blank, at, at, "로컬 원문🙂\n로컬 원본 번호").unwrap().version;
        let (text, style) = seed.create_paragraph_style(text, 0, "로컬 문단 스타일").unwrap();
        let text = seed.set_paragraph_style(text, paragraph, style).unwrap();
        let (plain, source) = seed.create_basic_numbering(text, neighbor, BasicNumbering {
            pattern: BasicNumberingPattern::Parenthesized, level: 0, start: 23,
        }).unwrap();
        let count = seed.paragraph_numbering_definition_count(plain).unwrap();
        let requested = format!("{source}:1");
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for scenario in ["cancel-local", "deny-send", "invalid-slot", "decline", "stale-tab", "apply"] {
                let bytes = seed.encode_document(plain, format).unwrap();
                let input = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&input, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                let before = version();
                let invoke = || super::super::super::window_tabs_test::drive_single_line_dialog(
                    &window, MenuCommand::ModelNumberingClone, "AI 문단 번호 모양 복제",
                    (scenario != "cancel-local").then_some(requested.as_str()), None);
                if matches!(scenario, "cancel-local" | "deny-send") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    if scenario == "cancel-local" { invoke(); }
                    else { decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke); }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert_eq!(version(), before);
                    continue;
                }
                let reply = json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"local_numbering",
                    "name":"clone_paragraph_numbering",
                    "arguments":json!({"slot": if scenario == "invalid-slot" { 1 } else { 0 }}).to_string(),
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], OpenAiResponses::NUMBERING_CLONE_PROMPT);
                assert_eq!(payload["model"], MODEL);
                assert_eq!(payload["store"], false);
                assert_eq!(payload["stream"], false);
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":"clone_paragraph_numbering"}));
                assert_eq!(payload["tools"].as_array().unwrap().len(), 1);
                assert_eq!(payload["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false
                }));
                for private in ["로컬 원문", "로컬 업무 비공개", "로컬 문단 스타일", "로컬 원본 번호", &requested] {
                    assert!(!payload.to_string().contains(private));
                }
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-tab" {
                    assert!(state.create_document_tab(owner, None));
                }
                let accept = scenario == "apply";
                let dispatch_version = version();
                REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
                let rejected = matches!(scenario, "invalid-slot" | "stale-tab");
                assert_eq!(REVIEW_ACTION.take().is_some(), rejected);
                if !rejected {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("목록 없음"));
                    assert!(new.contains(&format!("번호 정의 {source}")));
                    assert!(new.contains("1 수준"));
                }
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, accept);
                if queued {
                    unsafe { DispatchMessageW(&message); DispatchMessageW(&message); }
                    assert_eq!(version().revision, before.revision + 1);
                    let check = |label: &str, numbering, definitions| {
                        let output = scratch.path().join(format!("{scenario}-{label}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let mut reopened = jueony_editor_native::open();
                        let saved = reopened.open_file(output).unwrap();
                        assert_eq!(reopened.paragraph_numbering(saved, paragraph), Ok(numbering));
                        assert_eq!(reopened.paragraph_numbering(saved, neighbor),
                            Ok(Some(ParagraphNumbering { definition_id: source, level: 0 })));
                        assert_eq!(reopened.paragraph_numbering_definition_count(saved), Ok(definitions));
                        assert_eq!(reopened.paragraph(saved, paragraph), Ok("로컬 원문🙂"));
                        assert_eq!(reopened.paragraph(saved, neighbor), Ok("로컬 원본 번호"));
                        assert_eq!(reopened.paragraph_style(saved, paragraph), Ok(style));
                    };
                    check("applied", Some(ParagraphNumbering { definition_id: count + 1, level: 0 }), count + 1);
                    menu(owner, MenuCommand::Undo);
                    check("undo", None, count);
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if scenario != "stale-tab" {
                    assert_eq!(version(), before);
                } else {
                    assert_ne!(version().document, before.document);
                    assert_eq!(version(), dispatch_version);
                }
                assert_eq!(std::fs::read(input).unwrap(), bytes);
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}

unsafe extern "system" fn drive_next_style_picker(owner: HWND, _: u32, timer: usize, _: u32) {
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
fn native_openai_a008_next_style_release_menu() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{DocumentFormat, Paragraph};
    on_test_desktop("OpenAiNextStyleRelease", |_| {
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

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(source, format).unwrap();
            for scenario in ["deny-send", "decline", "stale-tab", "apply"] {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                let before = version();
                let timer = unsafe { SetTimer(Some(owner), 149, 25, Some(drive_next_style_picker)) };
                assert_ne!(timer, 0);
                let invoke = || menu(owner, MenuCommand::ModelNextStyle);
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
                    "type":"function_call","status":"completed","call_id":"release_next_style",
                    "name":"set_next_paragraph_style","arguments":"{\"slot\":0}",
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], OpenAiResponses::NEXT_STYLE_PROMPT);
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert!(!payload.to_string().contains("로컬 다음 스타일"));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-tab" {
                    assert!(state.create_document_tab(owner, None));
                }
                REVIEW_ACTION.set(Some((scenario == "apply", Instant::now() + Duration::from_secs(5))));
                let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(review_timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), review_timer); }
                assert_eq!(REVIEW_ACTION.take().is_some(), scenario == "stale-tab");
                if scenario != "stale-tab" {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("로컬 원래 이름"));
                    assert!(new.contains("로컬 다음 스타일"));
                    assert!(new.contains(&format!("로컬 원래 이름 (#{id})")));
                    assert!(new.contains(&format!("다음 스타일: 로컬 다음 스타일 (#{next})")));
                    let usage = "현재 이 스타일을 사용하는 본문 문단: 1개";
                    assert!(old.contains(usage) && new.contains(usage));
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
                    assert_eq!(reopened.next_paragraph_style(revision, id), Ok(Some(next)));
                    menu(owner, MenuCommand::Undo);
                    let output = scratch.path().join(format!("undone.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let revision = reopened.open_file(output).unwrap();
                    assert_eq!(reopened.next_paragraph_style(revision, id), Ok(Some(id)));
                    menu(owner, MenuCommand::Redo);
                    for _ in 0.."로컬 원문".chars().count() {
                        super::super::super::window_tabs_test::shortcut(state, owner,
                            windows::Win32::UI::Input::KeyboardAndMouse::VK_RIGHT.0, false, false);
                    }
                    unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM(13)), Some(LPARAM(1))); }
                    let output = scratch.path().join(format!("enter.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let revision = reopened.open_file(output).unwrap();
                    assert_eq!(reopened.paragraph(revision, paragraph), Ok("로컬 원문"));
                    assert_eq!(reopened.paragraph_style(revision, Paragraph { index: 1, ..paragraph }), Ok(next));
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
