use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

#[test]
#[ignore = "requires an inactive Win32 desktop"]
fn n029_page_hide_review_shows_only_changed_flags_at_the_captured_anchor() {
    use jueony_editor_native::PageHideFlags;
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};

    on_test_desktop("PageHideComparison", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "FirstMiddleLast",
        }).unwrap();
        for (paragraph, text) in ["First", "Middle"].into_iter().enumerate() {
            seed.insert_page_break(rhwp_wrap::TextPosition {
                paragraph: BodyParagraph { paragraph, ..first }, byte: text.len(),
            }).unwrap();
        }
        for (format, ext) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode(format).unwrap();
            let path = scratch.path().join(format!("source.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            {
                let mut preview = state.preview.borrow_mut();
                preview.find_body("Middle", crate::find_dialog::FindDirection::Forward).unwrap();
                preview.move_horizontal(crate::selection::Direction::Left, false);
            }
            let capture = || {
                let preview = state.preview.borrow();
                let (version, plan) = preview.capture_page_hide()?;
                Ok::<_, jueony_editor_native::DocumentError>(crate::agent_review::PageHideTarget {
                    owner: preview.story_view_owner(), tab: state.active_document_tab().map(|tab| tab.get()),
                    version, plan, flags: PageHideFlags { header: true, fill: true, ..PageHideFlags::default() },
                })
            };
            if ext == "hwp" {
                assert!(capture().is_err());
                assert_eq!(std::fs::read(path).unwrap(), bytes);
                println!("HWP read-only boundary verified");
                continue;
            }
            let prepare = |target| state.model_session.prepare_page_hide(
                &state.preview.borrow(), state.active_document_tab().map(|tab| tab.get()), target,
            );
            let mut stale = capture().unwrap();
            stale.tab = None;
            assert!(prepare(stale).is_err());
            assert!(!state.model_session.has_review());
            let version = capture().unwrap().version;
            for accept in [false, true] {
                let staged = prepare(capture().unwrap()).unwrap();
                REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                state.confirm_staged_agent_review(owner, Ok(staged));
                let _ = unsafe { KillTimer(Some(owner), timer) };
                let [_, before, after] = OBSERVED.take().unwrap();
                assert_eq!(before.lines().collect::<Vec<_>>(), ["2쪽 · 1구역 · 본문 2문단", "머리말 표시", "채우기 표시"]);
                assert_eq!(after.lines().collect::<Vec<_>>(), ["2쪽 · 1구역 · 본문 2문단", "머리말 감춤", "채우기 감춤"]);
                let mut msg = MSG::default();
                assert_eq!(unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool(), accept);
                if accept { unsafe { DispatchMessageW(&msg); } }
                assert_eq!(capture().unwrap().version.revision, version.revision + u64::from(accept));
            }
            let output = scratch.path().join("approved.hwpx");
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let mut reopened = jueony_editor_native::open();
            let saved = reopened.open_file(output).unwrap();
            assert_eq!(reopened.preview_page_hide(saved, 1).unwrap().flags(), capture().unwrap().flags);
            let mut original = jueony_editor_native::open();
            let original_version = original.open_file(path.clone()).unwrap();
            for index in [0, 2] {
                assert_eq!(reopened.preview_page_hide(saved, index).map(|plan| plan.flags()),
                    original.preview_page_hide(original_version, index).map(|plan| plan.flags()));
            }
            menu(owner, MenuCommand::Undo);
            assert_eq!(capture().unwrap().plan.flags(), PageHideFlags::default());
            assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            println!("HWPX exact Win32 review, cancel, stale, apply, readback and single Undo verified");
        }
    });
}

unsafe extern "system" fn drive_page_hide_flags(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW;
    let Some(dialog) = owned_popup(owner) else { return };
    if unsafe { SetDlgItemTextW(dialog, 610, windows::core::w!("1, 0, 1, 0, 1, 0")) }.is_err() { return; }
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a041_release_menu() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;

    on_test_desktop("OpenAiPageHideRelease", |desktop| {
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
        use jueony_editor_native::PageHideFlags;
        use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
        let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 },
            replacement: "앞쪽가운데뒤쪽",
        }).unwrap();
        for (paragraph, text) in ["앞쪽", "가운데"].into_iter().enumerate() {
            seed.insert_page_break(rhwp_wrap::TextPosition {
                paragraph: BodyParagraph { paragraph, ..first }, byte: text.len(),
            }).unwrap();
        }
        let expected = PageHideFlags { header: true, master_page: true, fill: true, ..Default::default() };
        for (format, ext) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode(format).unwrap();
            for scenario in ["deny-policy", "deny-send", "decline", "forged", "duplicate", "stale-edit", "stale-tab", "apply"] {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                {
                    let mut preview = state.preview.borrow_mut();
                    preview.find_body("가운데", crate::find_dialog::FindDirection::Forward).unwrap();
                    preview.move_horizontal(crate::selection::Direction::Left, false);
                }
                if ext == "hwp" {
                    assert!(state.preview.borrow().capture_page_hide().is_err());
                    menu(owner, MenuCommand::ModelPageHide);
                    assert!(state.model_session.test_worker().is_none());
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    break;
                }
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                let before = version();
                let timer = unsafe { SetTimer(Some(owner), 149, 25, Some(drive_page_hide_flags)) };
                assert_ne!(timer, 0);
                let invoke = || menu(owner, MenuCommand::ModelPageHide);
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
                    "type":"function_call","status":"completed","call_id":"release_page_hide",
                    "name":"set_page_hide","arguments": if scenario == "forged" { "{\"slot\":0,\"page\":0,\"header\":false}" } else { "{\"slot\":0}" },
                });
                let calls = if scenario == "duplicate" { vec![call.clone(), call] } else { vec![call] };
                let reply = json!({"status":"completed","output":calls}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], "로컬 슬롯의 쪽 감추기 설정 적용을 제안하세요.");
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert_eq!(payload["tools"][0]["name"], "set_page_hide");
                assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
                assert!(!payload.to_string().contains("1, 0, 1, 0, 1, 0"));
                assert!(!payload.to_string().contains("가운데"));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-tab" {
                    assert!(state.create_document_tab(owner, None));
                } else if scenario == "stale-edit" { assert!(state.preview.borrow_mut().committed_unit(120));
                }
                REVIEW_ACTION.set(Some((scenario == "apply", Instant::now() + Duration::from_secs(5))));
                let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(review_timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), review_timer); }
                assert_eq!(REVIEW_ACTION.take().is_some(), matches!(scenario, "stale-tab" | "stale-edit" | "forged" | "duplicate"));
                if matches!(scenario, "decline" | "apply") {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("2쪽") && old.contains("머리말 표시"));
                    assert!(new.contains("2쪽") && new.contains("머리말 감춤"));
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
                    let output = scratch.path().join("approved.hwpx");
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let revision = reopened.open_file(output).unwrap();
                    assert_eq!(reopened.preview_page_hide(revision, 1).unwrap().flags(), expected);
                    assert_eq!(source.page_layout(original, 0..3), reopened.page_layout(revision, 0..3));
                    for page in [0, 2] {
                        assert_eq!(source.preview_page_hide(original, page).map(|p| p.flags()),
                            reopened.preview_page_hide(revision, page).map(|p| p.flags()));
                    }
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().capture_page_hide().unwrap().1.flags(), PageHideFlags::default());
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
                        Err(jueony_editor_native::DocumentError::HistoryUnavailable));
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
