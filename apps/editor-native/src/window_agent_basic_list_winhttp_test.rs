use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

unsafe extern "system" fn drive_basic_bullet_picker(owner: HWND, _: u32, timer: usize, _: u32) {
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        let _ = PostMessageW(Some(owner), WM_CHAR, WPARAM(usize::from(b'1')), LPARAM(1));
    }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a012_a014_basic_list_create() {
    exercise::<false, false>();
    exercise::<true, false>();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a015_change_stored_list() {
    exercise::<false, true>();
    exercise::<true, true>();
}

fn exercise<const BULLET: bool, const STORED: bool>() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{BasicNumbering, BasicNumberingPattern, DocumentFormat, Paragraph, ParagraphNumbering};
    on_test_desktop("OpenAiBasicListCreate", |_| {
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
        let neighbor = Paragraph { index: 1, ..paragraph };
        let command = if STORED { MenuCommand::ModelChangeStoredList } else if BULLET { MenuCommand::ModelCreateBasicBullet } else { MenuCommand::ModelCreateBasicNumbering };
        let number = BasicNumbering { pattern: BasicNumberingPattern::Parenthesized, start: 23, level: 1 };
        let text = seed.paste_body(blank, at, at, "로컬 원문🙂\n이웃 문단").unwrap().version;
        let (source, original_id) = if BULLET {
            let available = seed.new_basic_bullet_characters(text, neighbor).unwrap();
            seed.create_basic_bullet(text, neighbor, available[0]).unwrap()
        } else {
            seed.create_basic_numbering(text, neighbor, number).unwrap()
        };

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(source, format).unwrap();
            let definitions = seed.paragraph_numbering_definition_count(source).unwrap();
            let bullets = seed.paragraph_bullet_declarations(source).unwrap();
            let selected_bullet = BULLET.then(|| seed.new_basic_bullet_characters(source, paragraph).unwrap()[0]);
            let mut scenarios = vec!["deny-send", "decline", "stale-tab", "stale-paragraph", "forged", "apply"];
            if STORED { scenarios.extend(["stale-source", "input-cancel", "clear"]); }
            for scenario in scenarios {
                let clear = scenario == "clear";
                let bytes = if clear {
                    let mut listed = jueony_editor_native::open();
                    let version = listed.open_document(&bytes).unwrap();
                    let version = if BULLET {
                        listed.set_paragraph_bullet(version, paragraph, Some(original_id)).unwrap()
                    } else {
                        listed.set_paragraph_numbering(version, paragraph, Some(ParagraphNumbering { definition_id: original_id, level: number.level })).unwrap()
                    };
                    listed.encode_document(version, format).unwrap()
                } else { bytes.clone() };
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                let before = version();
                let invoke = || {
                    if STORED {
                        let value = if clear { "0".into() } else if BULLET { format!("*{original_id}") }
                            else { format!("{original_id}:2") };
                        super::super::super::window_tabs_test::drive_single_line_dialog(
                            &window, command, "저장된 문단 목록 설정",
                            (scenario != "input-cancel").then_some(value.as_str()), None);
                    } else if BULLET {
                        let timer = unsafe { SetTimer(Some(owner), 149, 25, Some(drive_basic_bullet_picker)) };
                        assert_ne!(timer, 0);
                        menu(owner, command);
                        unsafe { let _ = KillTimer(Some(owner), timer); }
                    } else {
                        super::super::super::window_tabs_test::answer_single_line_dialog(
                            &window, command, "새 기본 문단 번호", Some("2:2:23"));
                    }
                };
                if scenario == "input-cancel" {
                    invoke();
                    assert_eq!(version(), before);
                    assert!(state.model_session.test_worker().is_none());
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    continue;
                }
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
                let tool = if STORED { "change_stored_paragraph_list" } else { "create_basic_paragraph_list" };
                let reply = json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"release_basic_list_create",
                    "name":tool,"arguments": if scenario == "forged" { "{\"slot\":0,\"style\":0}" } else { "{\"slot\":0}" },
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], if STORED { OpenAiResponses::STORED_LIST_PROMPT } else { OpenAiResponses::BASIC_LIST_CREATE_PROMPT });
                assert_eq!(payload["tools"][0]["name"], tool);
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert!(!payload.to_string().contains("2:2:23"));
                if let Some(mark) = selected_bullet { assert!(!payload.to_string().contains(mark)); }
                assert!(!payload.to_string().contains("로컬 원문"));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-tab" {
                    assert!(state.create_document_tab(owner, None));
                }
                if scenario == "stale-paragraph" {
                    let mut preview = state.preview.borrow_mut();
                    preview.find_body("이웃", crate::find_dialog::FindDirection::Forward).unwrap();
                    preview.move_horizontal(crate::selection::Direction::Left, false);
                }
                if scenario == "stale-source" { std::fs::write(&path, b"external change").unwrap(); }
                let rejected = matches!(scenario, "stale-tab" | "stale-paragraph" | "stale-source" | "forged");
                let approved = scenario == "apply" || clear;
                REVIEW_ACTION.set(Some((approved, Instant::now() + Duration::from_secs(5))));
                let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(review_timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), review_timer); }
                assert_eq!(REVIEW_ACTION.take().is_some(), rejected);
                if !rejected {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    if STORED {
                        let (before_label, after_label) = if clear { (&new, &old) } else { (&old, &new) };
                        assert!(before_label.contains("목록 없음"));
                        assert!(after_label.contains(&format!("정의 ID {original_id}")));
                    } else {
                        assert!(old.contains("목록 없음"));
                        assert!(new.contains(&selected_bullet.map_or_else(|| "(23)".into(), |value| value.to_string())));
                    }
                }
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, approved);
                if queued {
                    unsafe { DispatchMessageW(&msg); DispatchMessageW(&msg); }
                    assert_eq!(version().revision, before.revision + 1);
                    for (label, applied) in [("applied", true), ("undone", false)] {
                        if !applied { menu(owner, MenuCommand::Undo); }
                        let output = scratch.path().join(format!("{scenario}-{label}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let mut reopened = jueony_editor_native::open();
                        let saved = reopened.open_file(output).unwrap();
                        if BULLET {
                            assert_eq!(reopened.paragraph_bullet(saved, neighbor), Ok(Some(original_id)));
                            let mut expected = bullets.clone();
                            let new_id = reopened.paragraph_bullet(saved, paragraph).unwrap();
                            assert_eq!(new_id.is_some(), applied != clear);
                            if STORED {
                                assert_eq!(new_id, (applied != clear).then_some(original_id));
                            } else if let Some(id) = new_id {
                                expected.push((id, selected_bullet.unwrap()));
                            }
                            assert_eq!(reopened.paragraph_bullet_declarations(saved), Ok(expected));
                        } else {
                            let expected_id = if STORED { original_id } else { definitions + 1 };
                            let added = (applied != clear).then_some(ParagraphNumbering { definition_id: expected_id, level: number.level });
                            assert_eq!(reopened.paragraph_numbering(saved, paragraph), Ok(added));
                            assert_eq!(reopened.paragraph_numbering(saved, neighbor), Ok(Some(ParagraphNumbering { definition_id: original_id, level: number.level })));
                            assert_eq!(reopened.paragraph_numbering_definition_count(saved), Ok(definitions + u16::from(applied && !STORED)));
                        }
                        assert_eq!(reopened.paragraph(saved, paragraph), Ok("로컬 원문🙂"));
                        assert_eq!(reopened.paragraph(saved, neighbor), Ok("이웃 문단"));
                    }
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if scenario == "decline" {
                    assert_eq!(version(), before);
                }
                if scenario == "stale-source" {
                    assert_eq!(std::fs::read(&path).unwrap(), b"external change");
                    assert_eq!(version(), before);
                } else {
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                }
                println!("{ext} {BULLET:?} {scenario}: verified");
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}
