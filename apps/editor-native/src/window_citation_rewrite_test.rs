use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::window_institution_policy_test::set_institutional_policy_fixture;
use serde_json::{Value, json};

#[test]
#[ignore = "requires inactive Win32 desktop and localhost WinHTTP"]
fn native_openai_citation_rewrite_menu() {
    on_test_desktop("CitationRewrite", |_| {
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        windows::core::link!("user32.dll" "system" fn OpenDesktopW(name: PCWSTR, flags: u32, inherit: i32, access: u32) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> windows::core::BOOL);
        struct Desktop(HANDLE);
        impl Drop for Desktop {
            fn drop(&mut self) { unsafe { let _ = CloseDesktop(self.0); } }
        }
        let name: Vec<_> = format!("Jueony-CitationRewrite-{}", std::process::id()).encode_utf16().chain([0]).collect();
        // The reference dialog's CBT hook also needs DESKTOP_HOOKCONTROL.
        let desktop = Desktop(unsafe { OpenDesktopW(PCWSTR(name.as_ptr()), 0, 0, 0x008f) });
        assert!(!desktop.0.is_invalid());
        assert!(unsafe { SetThreadDesktop(desktop.0) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let directory = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let linked = scratch.path().join("linked");
        std::fs::create_dir(&linked).unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: directory.clone(), port: SyntheticPort(fallback), pdf_tool: None }));
        let mut store = WorkspaceStore::open(&directory).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
            else { panic!("workspace") };
        store.attach_folder(workspace, &linked).unwrap();
        let policy = scratch.path().join("policy.json");
        let provider = ProviderId::OpenAiResponses;
        let model = "gpt-4.1-mini";
        let selection = ModelSelection::openai(model.into()).unwrap();
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        store.set_chat_model(workspace, thread, store.state().revision(), Some(selection.clone())).unwrap();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),
            "uploads":["prompt","selected_body","reference_excerpt"]
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let window = Window::create().unwrap();
        let (owner, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let paragraph = Paragraph { section: 0, index: 0 };
        let encode = |text, format| {
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
            }).unwrap();
            editor.encode_document(version, format).unwrap()
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let reference = linked.join(format!("proof.{ext}"));
            let reference_bytes = encode("인용 근거", format);
            std::fs::write(&reference, &reference_bytes).unwrap();
            let label = if ext == "hwp" { "proof.hwp" } else { "proof.hwpx" };
            let scenario = pdf_driver::Scenario {
                files: 1, hits: 1, selection: 0, expected_rows: &[], verify_stale_query: false,
                insufficient_status: None, needle: "인용 근거", label,
                location: "1구역 본문 1번째 문단", excluded: &[],
            };
            for case in ["request-cancel", "transfer-cancel", "edit-cancel", "late-replace", "apply"] {
                if ext == "hwp" && case == "edit-cancel" {
                    store.refresh().unwrap();
                    store.set_chat_model(workspace, thread, store.state().revision(), None).unwrap();
                }
                let file = scratch.path().join(format!("{case}.{ext}"));
                let body_bytes = encode("ABCD", format);
                std::fs::write(&file, &body_bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                select_fixture_body(state);
                let start = state.preview.borrow().text_snapshot().unwrap().version;
                let launch = || menu(owner, MenuCommand::ModelCitationRewrite);
                let allows_wire = !matches!(case, "request-cancel" | "transfer-cancel");
                let wire = allows_wire.then(|| {
                    let reply = json!({"status":"completed","output":[{
                        "type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":"REVIEWED"}]
                    }]}).to_string().into_bytes();
                    let (port, request, server) = openai_server(reply, false);
                    OPENAI_WIRE.set(Some(port));
                    (request, server)
                });
                let (_, visited) = pdf_driver::with_background_search(|| {
                    pdf_driver::drive_reference(owner, scenario, move || case != "transfer-cancel", || {
                        if case == "request-cancel" {
                            decline_network_review(owner, provider, model, launch);
                        } else {
                            // No saved chat model is expected before the first successful transmission.
                            store.refresh().unwrap();
                            let thread = store.state().workspace(workspace).unwrap().active_thread();
                            let preferred = store.state().thread(workspace, thread).unwrap().model_settings().map(|_| model);
                            with_review_driver(owner, provider, preferred, preferred.is_none().then_some(model), None, launch);
                        }
                    })
                });
                assert_eq!(visited, if case == "request-cancel" { 2 } else { 3 }, "{ext}/{case}");
                if let Some((request, server)) = wire {
                    let payload: Value = serde_json::from_slice(&request.recv_timeout(Duration::from_secs(3))
                        .unwrap_or_else(|error| panic!("{ext}/{case}: {error}, {:?}", state.preview.borrow().notice()))).unwrap();
                    assert!(payload["input"][0]["content"][0]["text"].as_str().unwrap().ends_with("ABCD"));
                    assert!(payload["input"][0]["content"][1]["text"].as_str().unwrap().contains("인용 근거"));
                    assert!(payload.get("tools").is_none());
                    server.join().unwrap();
                    wait_for_worker(state);
                    let worker = state.model_session.test_worker().unwrap().id;
                    REVIEW_ACTION.set(Some((case != "edit-cancel", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 6097, 20, Some(drive_tool_review)) };
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
                    assert!(REVIEW_ACTION.take().is_none());
                    if case == "late-replace" {
                        std::fs::rename(&reference, linked.join("parked")).unwrap();
                        std::fs::write(&reference, &reference_bytes).unwrap();
                    }
                    let mut message = MSG::default();
                    let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                    assert_eq!(queued, case != "edit-cancel");
                    if queued { unsafe { DispatchMessageW(&message); } }
                    if case == "late-replace" {
                        std::fs::remove_file(&reference).unwrap();
                        std::fs::rename(linked.join("parked"), &reference).unwrap();
                    }
                }
                if case == "apply" {
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "REVIEWED");
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "ABCD");
                } else {
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, start);
                }
                assert!(!state.model_session.has_request() && !state.model_session.has_review());
                assert_eq!(std::fs::read(&file).unwrap(), body_bytes);
                assert_eq!(std::fs::read(&reference).unwrap(), reference_bytes);
                println!("{ext}/{case}: verified");
            }
            std::fs::remove_file(reference).unwrap();
        }
    });
}
