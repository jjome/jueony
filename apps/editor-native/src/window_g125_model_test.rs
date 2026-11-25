use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;

mod fixture {
    use jueony_editor_native as api;
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/layout_audit_fixture.rs"));
}

thread_local! {
    static APPROVE: Cell<bool> = const { Cell::new(false) };
    static DIALOGS: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

unsafe extern "system" fn answer_layout_dialog(owner: HWND, _: u32, _: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 80];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    let (confirm, response) = DIALOGS.get();
    let button = match String::from_utf16_lossy(&title[..len]).as_str() {
        "표 넘침 제안 확인" => {
            DIALOGS.set((confirm + 1, response));
            if APPROVE.get() { IDYES } else { IDNO }
        },
        "OpenAI 응답" => {
            DIALOGS.set((confirm, response + 1));
            IDCANCEL
        },
        _ => return,
    };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn g125_regular_menu_sends_only_current_table_geometry() {
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::DocumentError;
    on_test_desktop("G125LayoutAudit", |_| {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        set_institutional_policy_fixture(None);
        let (seed, tables) = fixture::two_page_seed();
        let hwpx = fixture::narrow_one_table(&seed, 1);
        let mut author = jueony_editor_native::open();
        let version = author.open_document(&hwpx).unwrap();
        let hwp = author.encode_document(version, DocumentFormat::Hwp).unwrap();
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        for (format, ext, original) in [
            (DocumentFormat::Hwp, "hwp", hwp.as_slice()),
            (DocumentFormat::Hwpx, "hwpx", hwpx.as_slice()),
        ] {
            let path = scratch.path().join(format!("PRIVATE_G125_PATH.{ext}"));
            std::fs::write(&path, original).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            let snapshot = || {
                let preview = state.preview.borrow();
                (preview.page_with_version().unwrap().0, preview.serialize_for_page_approval_test(format))
            };
            let before = snapshot();
            let invoke = || menu(owner, MenuCommand::ModelLayoutAudit);
            invoke(); // The first page has no overflow and must never open a network dialog.
            assert!(!state.model_session.has_request());
            menu(owner, MenuCommand::NextPage);
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            listener.set_nonblocking(true).unwrap();
            let port = listener.local_addr().unwrap().port();
            OPENAI_WIRE.set(Some(port));
            decline_network_review(owner, provider, model, invoke);
            assert!(!state.model_session.has_request());
            assert_eq!(OPENAI_WIRE.take(), Some(port));
            assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);

            for case in ["approved", "display-cancelled", "page-changed", "edit-tool-rejected"] {
                let output = if case == "edit-tool-rejected" {
                    json!([{"type":"function_call","name":"replace_body_text","arguments":"{}"}])
                } else {
                    json!([{"type":"message","role":"assistant","status":"completed",
                        "content":[{"type":"output_text","text":"합성 표 제안"}]}])
                };
                let response = json!({"status":"completed","output":output}).to_string().into_bytes();
                let (release, gate) = mpsc::channel();
                let (port, wire, server) = openai_server_with_response_gate(response, false, Some(gate));
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, provider, Some(model), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert!(payload.get("tools").is_none());
                assert_eq!(payload["store"], false);
                let prompt = payload["input"].as_str().unwrap();
                assert!(!prompt.contains("PRIVATE_G125_PATH"));
                assert!(!prompt.contains("한"));
                let metadata: Value = serde_json::from_str(prompt.split_once("\n\n").unwrap().1).unwrap();
                assert_eq!(metadata["page_index"], 1);
                let warnings = metadata["warnings"].as_array().unwrap();
                assert_eq!(warnings.len(), 1);
                let warning = &warnings[0];
                assert_eq!(warning["kind"], "table_cell_text_overflow");
                assert_eq!(warning["paragraph"], tables[1].anchor.index);
                assert_eq!(warning["table"], tables[1].control);
                assert_eq!(warning["rows"], json!([0, 1]));
                assert_eq!(warning["columns"], json!([0, 2]));
                assert_eq!(warning.as_object().unwrap().len(), 10);
                for name in ["cell_xywh_dip", "overflow_xywh_dip"] {
                    assert!(warning[name].as_array().is_some_and(|rect| rect.len() == 4 && rect.iter().all(Value::is_number)));
                }
                if case == "page-changed" { menu(owner, MenuCommand::PreviousPage); }
                release.send(()).unwrap();
                server.join().unwrap();
                wait_for_worker(state);
                APPROVE.set(case == "approved");
                DIALOGS.set((0, 0));
                let timer = unsafe { SetTimer(Some(owner), 769, 20, Some(answer_layout_dialog)) };
                assert_ne!(timer, 0);
                let id = state.model_session.test_worker().unwrap().id;
                unsafe {
                    SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
                    let _ = KillTimer(Some(owner), timer);
                }
                let expected = match case {
                    "approved" => (1, 1),
                    "display-cancelled" => (1, 0),
                    _ => (0, 0),
                };
                assert_eq!(DIALOGS.get(), expected);
                assert!(!state.model_session.has_request());
                assert!(!state.model_session.has_review());
                assert_eq!(snapshot(), before);
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&path).unwrap(), original);
                if case == "page-changed" { menu(owner, MenuCommand::NextPage); }
                println!("{ext}/{case}: verified");
            }
        }
    });
}
