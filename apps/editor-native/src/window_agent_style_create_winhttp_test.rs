use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

unsafe extern "system" fn drive_style_create_name(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW;
    let Some(dialog) = owned_popup(owner) else { return };
    if unsafe { SetDlgItemTextW(dialog, 610, windows::core::w!("로컬 새 이름")) }.is_err() { return; }
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a010_style_create_release_menu() {
    exercise_style_create::<false>();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a010_style_create_rejects_moved_selection() {
    exercise_style_create::<true>();
}

fn exercise_style_create<const SELECTION_ONLY: bool>() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{DocumentFormat, Paragraph};
    on_test_desktop("OpenAiStyleCreateRelease", |desktop| {
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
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
        let source = seed.set_paragraph_style(styled, paragraph, id).unwrap();

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(source, format).unwrap();
            let scenarios: &[_] = if SELECTION_ONLY {
                &["stale-selection", "stale-queued"]
            } else {
                &["deny-send", "decline", "stale-tab", "apply"]
            };
            for &scenario in scenarios {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                let before = version();
                let timer = unsafe { SetTimer(Some(owner), 149, 25, Some(drive_style_create_name)) };
                assert_ne!(timer, 0);
                let invoke = || menu(owner, MenuCommand::ModelStyleCreate);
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
                    "type":"function_call","status":"completed","call_id":"release_style_create",
                    "name":"create_paragraph_style","arguments":"{\"slot\":0}",
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], OpenAiResponses::STYLE_CREATE_PROMPT);
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert!(!payload.to_string().contains("로컬 새 이름"));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-tab" {
                    assert!(state.create_document_tab(owner, None));
                }
                let move_selection = || {
                    state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Right, true);
                    let preview = state.preview.borrow();
                    let snapshot = preview.text_snapshot().unwrap();
                    assert_eq!(snapshot.version, before);
                    assert!(snapshot.anchor.is_some());
                };
                if scenario == "stale-selection" { move_selection(); }
                REVIEW_ACTION.set(Some((matches!(scenario, "apply" | "stale-queued"), Instant::now() + Duration::from_secs(5))));
                let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(review_timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), review_timer); }
                let skip_review = matches!(scenario, "stale-tab" | "stale-selection");
                assert_eq!(REVIEW_ACTION.take().is_some(), skip_review, "{ext}/{scenario}");
                if !skip_review {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("로컬 원래 이름"));
                    assert!(new.contains("로컬 새 이름"));
                    assert!(old.contains(&format!("(#{id})")));
                    assert!(new.contains("저장 문단·글자 모양"));
                }
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, matches!(scenario, "apply" | "stale-queued"));
                if scenario == "stale-queued" {
                    move_selection();
                    unsafe { DispatchMessageW(&msg); }
                    assert_eq!(version(), before);
                    assert!(!state.model_session.has_review());
                } else if queued {
                    unsafe { DispatchMessageW(&msg); DispatchMessageW(&msg); }
                    assert_eq!(version().revision, before.revision + 1);
                    let mut reopened = jueony_editor_native::open();
                    for (label, created) in [("approved", true), ("undone", false)] {
                        let output = scratch.path().join(format!("{label}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let revision = reopened.open_file(output).unwrap();
                        let styles = reopened.paragraph_style_declarations(revision).unwrap();
                        assert!(styles.contains(&(id, "로컬 원래 이름".into())));
                        let added = styles.iter().find(|(_, name)| name == "로컬 새 이름");
                        assert_eq!(added.is_some(), created);
                        if let Some((new, _)) = added {
                            assert_eq!(reopened.paragraph_style_shape_ids(revision, *new),
                                reopened.paragraph_style_shape_ids(revision, id));
                        }
                        assert_eq!(reopened.paragraph_style(revision, paragraph), Ok(id));
                        assert_eq!(reopened.paragraph(revision, paragraph), Ok("로컬 원문"));
                        if label == "approved" { menu(owner, MenuCommand::Undo); }
                    }
                } else if matches!(scenario, "decline" | "stale-selection") {
                    assert_eq!(version(), before);
                }
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                println!("a010/{ext}/{scenario}: verified");
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}
