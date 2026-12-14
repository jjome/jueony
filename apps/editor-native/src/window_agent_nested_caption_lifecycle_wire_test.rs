use super::*;
use jueony_editor_native::NestedVerticalCaption;

thread_local! {
    static NEW_CAPTION_SHOWN: Cell<bool> = const { Cell::new(false) };
    static NEW_CAPTION: Cell<&'static str> = const { Cell::new("") };
}

// One plain run, as in the existing nested caption fixtures.
const CAPTION: &str = "Nested note";

unsafe extern "system" fn enter_new_caption(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 80];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if !matches!(String::from_utf16_lossy(&title[..len]).as_str(),
        "AI 중첩 표 위쪽 캡션 추가" | "AI 중첩 표 아래쪽 캡션 추가") { return; }
    let Ok(input) = (unsafe { FindWindowExW(Some(dialog), None, w!("Edit"), PCWSTR::null()) }) else { return; };
    NEW_CAPTION_SHOWN.set(true);
    let text: Vec<_> = NEW_CAPTION.get().encode_utf16().chain([0]).collect();
    unsafe {
        SetWindowTextW(input, PCWSTR(text.as_ptr())).unwrap();
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

/// N006: the AI menu adds or deletes one vertical caption of the selected depth-one nested table.
/// The model receives only the fixed prompt and the one-slot tool.
#[test]
fn native_openai_n006_nested_caption_creation_and_removal() {
    use super::super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
    window_tabs_test::on_worker_desktop("native_openai_n006_nested_caption_creation_and_removal", || {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "캡션 업무".into() }).unwrap() else { panic!() };
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        set_institutional_policy_fixture(None);
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.load_view_profile(profile);
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        window.draw_initial_frame().unwrap();
        let provider = ProviderId::OpenAiResponses;
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        assert_eq!(MenuCommand::ModelCreateNestedTopCaption as u32, 1961);
        assert_eq!(MenuCommand::ModelCreateNestedBottomCaption as u32, 1962);
        assert_eq!(MenuCommand::ModelDeleteNestedTopCaption as u32, 1963);
        assert_eq!(MenuCommand::ModelDeleteNestedBottomCaption as u32, 1964);
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        let close_clean_case_tab = |tab| {
            if state.active_document_tab() == tab && !state.preview.borrow().has_unsaved_changes() {
                state.close_active_tab(owner);
                assert_ne!(state.active_document_tab(), tab);
            }
        };
        let click = |fraction: f64| {
            let (width, height) = state.document_viewport(owner).unwrap();
            let point = {
                let preview = state.preview.borrow();
                let rect = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
                let view = state.view.get().page(width, height, preview.sheet());
                let pixels = f64::from(dpi(owner)) / 96.0;
                let x = (f64::from(view.left) + (rect.x + rect.width * fraction) * f64::from(view.zoom)) * pixels
                    + f64::from(state.document_client_left(owner));
                let y = (f64::from(view.top) + (rect.y + rect.height / 2.0) * f64::from(view.zoom)) * pixels;
                LPARAM(((y.round() as isize + state.tab_height.get() as isize) << 16) | x.round() as isize)
            };
            unsafe {
                SendMessageW(owner, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                SendMessageW(owner, WM_LBUTTONUP, None, Some(point));
            }
        };
        let mut reader = jueony_editor_native::open();
        let empty_bytes = super::fixture::isolated_captionless_nested_table();
        let empty = reader.open_document(&empty_bytes).unwrap();
        let address = {
            let found = reader.find_nested_cell_text(empty, "왼쪽").unwrap().matches;
            let [found] = found.as_slice() else { panic!("expected one first nested cell") };
            found.address().clone()
        };
        let operations = [
            ("CREATE-BOTTOM", NestedVerticalCaption::Bottom, true, "아래쪽", MenuCommand::ModelCreateNestedBottomCaption,
                MenuCommand::ModelDeleteNestedBottomCaption, "create_nested_bottom_caption", "delete_nested_bottom_caption",
                "로컬에서 선택한 중첩 표의 아래쪽 캡션 추가를 제안하세요."),
            ("CREATE-TOP", NestedVerticalCaption::Top, true, "위쪽", MenuCommand::ModelCreateNestedTopCaption,
                MenuCommand::ModelDeleteNestedTopCaption, "create_nested_top_caption", "create_nested_bottom_caption",
                "로컬에서 선택한 중첩 표의 위쪽 캡션 추가를 제안하세요."),
            ("DELETE-BOTTOM", NestedVerticalCaption::Bottom, false, "아래쪽", MenuCommand::ModelDeleteNestedBottomCaption,
                MenuCommand::ModelCreateNestedBottomCaption, "delete_nested_bottom_caption", "delete_nested_top_caption",
                "로컬에서 선택한 중첩 표의 아래쪽 캡션 삭제를 제안하세요."),
            ("DELETE-TOP", NestedVerticalCaption::Top, false, "위쪽", MenuCommand::ModelDeleteNestedTopCaption,
                MenuCommand::ModelCreateNestedTopCaption, "delete_nested_top_caption", "replace_nested_top_caption",
                "로컬에서 선택한 중첩 표의 위쪽 캡션 삭제를 제안하세요."),
        ];
        for (name, direction, create, label, command, opposite, tool_name, wrong_tool, prompt) in operations {
            assert_eq!(jueony_editor_native::model_runtime::OpenAiResponses::nested_caption_lifecycle_wire(direction, create).0, prompt);
            // A removal starts from the caption that the same product path creates on a fresh copy.
            // The host creates captions only in a writable bound source file.
            let seed_path = scratch.path().join(format!("seed-{name}.hwpx"));
            std::fs::write(&seed_path, &empty_bytes).unwrap();
            let opened = reader.open_file(seed_path).unwrap();
            let seed = if create { opened } else {
                reader.create_nested_vertical_caption(opened, 0, &address, direction, CAPTION).unwrap()
            };
            for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let input = reader.encode_document(seed, format).unwrap();
                for case in ["opposite", "invalid-local-text", "deny-send", "wrong-tool", "injected", "duplicate",
                    "decline", "range", "source", "apply"]
                {
                    if case == "invalid-local-text" && !create { continue; }
                    let filename = format!("private-caption-{name}-{case}.{extension}");
                    let path = scratch.path().join(&filename);
                    std::fs::write(&path, &input).unwrap();
                    assert!(state.create_document_tab(owner, Some(path.clone())));
                    let case_tab = state.active_document_tab();
                    click(0.2);
                    let before = stamp();
                    NEW_CAPTION_SHOWN.set(false);
                    NEW_CAPTION.set(if case == "invalid-local-text" { " 앞 공백" } else { CAPTION });
                    let invoke = || {
                        assert_ne!(unsafe { SetTimer(Some(owner), 1962, 20, Some(enter_new_caption)) }, 0);
                        menu(owner, command);
                        let _ = unsafe { KillTimer(Some(owner), 1962) };
                    };
                    if matches!(case, "opposite" | "invalid-local-text") {
                        // Adding over an existing caption and deleting a missing one stop before any request.
                        assert_ne!(unsafe { SetTimer(Some(owner), 1962, 20, Some(enter_new_caption)) }, 0);
                        menu(owner, if case == "opposite" { opposite } else { command });
                        let _ = unsafe { KillTimer(Some(owner), 1962) };
                        assert!(!state.model_session.has_request());
                        assert!(!state.model_session.has_review());
                        assert_eq!(NEW_CAPTION_SHOWN.get(), case == "invalid-local-text");
                        assert_eq!(stamp(), before);
                        assert_eq!(std::fs::read(&path).unwrap(), input);
                        close_clean_case_tab(case_tab);
                        println!("{name}/{extension}/{case}: verified");
                        continue;
                    }
                    if case == "deny-send" {
                        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                        listener.set_nonblocking(true).unwrap();
                        let port = listener.local_addr().unwrap().port();
                        OPENAI_WIRE.set(Some(port));
                        decline_network_review(owner, provider, MODEL, || invoke());
                        assert_eq!(OPENAI_WIRE.take(), Some(port));
                        assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                        assert_eq!(NEW_CAPTION_SHOWN.get(), create);
                        assert_eq!(stamp(), before);
                        close_clean_case_tab(case_tab);
                        continue;
                    }
                    let args = if case == "injected" { json!({"slot":0,"text":"forged"}) } else { json!({"slot":0}) };
                    let reply_tool = if case == "wrong-tool" { wrong_tool } else { tool_name };
                    let tool = json!({"type":"function_call","status":"completed","call_id":"call_caption",
                        "name":reply_tool,"arguments":args.to_string()});
                    let output = if case == "duplicate" { vec![tool.clone(), tool] } else { vec![tool] };
                    let (port, wire, server) = openai_server(json!({"status":"completed","output":output}).to_string().into_bytes(), false);
                    OPENAI_WIRE.set(Some(port));
                    with_review_driver(owner, provider, Some(MODEL), None, None, invoke);
                    assert_eq!(NEW_CAPTION_SHOWN.get(), create);
                    let payload = wire.recv_timeout(Duration::from_secs(3)).unwrap();
                    let request: Value = serde_json::from_slice(&payload).unwrap();
                    assert_eq!(request["input"], prompt);
                    assert_eq!(request["parallel_tool_calls"], false);
                    assert_eq!(request["tools"][0]["name"], tool_name);
                    assert_eq!(request["tools"][0]["parameters"], json!({
                        "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                        "required":["slot"],"additionalProperties":false,
                    }));
                    let wire = request.to_string();
                    for local in [CAPTION, filename.as_str(), "부모 셀", "캡션 업무", "왼쪽", "오른쪽"] {
                        assert!(!wire.contains(local), "{local} was sent");
                    }
                    server.join().unwrap();
                    wait_for_worker(state);
                    let worker = state.model_session.test_worker().unwrap().id;
                    let invalid = matches!(case, "wrong-tool" | "injected" | "duplicate");
                    if !invalid {
                        REVIEW_ACTION.set(Some((case != "decline", Instant::now() + Duration::from_secs(5))));
                        assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                    }
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), 127); }
                    if invalid {
                        assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                    } else {
                        assert!(REVIEW_ACTION.take().is_none(), "{name}/{extension}/{case}: {:?}", state.preview.borrow().notice());
                        let [_, old, new] = OBSERVED.take().unwrap();
                        let (with_caption, without_caption) = if create { (&new, &old) } else { (&old, &new) };
                        assert!(with_caption.contains(CAPTION) && with_caption.contains("캡션 문구: 1줄"));
                        assert!(without_caption.contains("캡션 없음") && !without_caption.contains(CAPTION));
                        assert!(old.contains(label) && new.contains(label) && old.contains("부모 셀"));
                    }
                    assert_eq!(stamp(), before, "approval is separate from the model response");
                    let mut message = MSG::default();
                    let pending = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                    assert_eq!(pending, !invalid && case != "decline");
                    match case {
                        "range" => click(0.8),
                        "source" => std::fs::write(&path, b"external replacement").unwrap(),
                        _ => (),
                    }
                    let dispatch_from = stamp();
                    if pending { unsafe { DispatchMessageW(&message); } }
                    if case == "apply" {
                        assert_eq!(stamp().revision, before.revision + 1);
                        unsafe { DispatchMessageW(&message); }
                        assert_eq!(stamp().revision, before.revision + 1, "approval was already consumed");
                        for (step, undo_or_redo, edited) in [
                            ("edit", None, true),
                            ("undo", Some(MenuCommand::Undo), false),
                            ("redo", Some(MenuCommand::Redo), true),
                        ] {
                            if let Some(command) = undo_or_redo { menu(owner, command); }
                            let output = scratch.path().join(format!("{name}-{step}.{extension}"));
                            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                            let reopened = reader.open_file(output).unwrap();
                            let layout = reader.page_layout(reopened, 0..1).unwrap();
                            assert_eq!(layout.total_pages, 1);
                            let text = &layout.pages[0].text;
                            let present = create == edited;
                            assert_eq!(text.iter().any(|run| run.text == CAPTION), present, "{name}/{extension}/{step}");
                            assert_eq!(reader.inspect_nested_vertical_caption_removal(reopened, 0, &address, direction).is_ok(), present);
                            assert_eq!(reader.inspect_nested_vertical_caption_creation(reopened, 0, &address, direction).is_ok(), !present);
                            // The selected cell, its neighbor and the parent's other cell keep their text.
                            assert_eq!(reader.nested_cell_text(reopened, &address), Ok("왼쪽"));
                            for neighbor in ["오른쪽", "이웃셀"] {
                                assert_eq!(text.iter().filter(|run| run.text == neighbor).count(), 1, "{name}/{extension}/{step}/{neighbor}");
                            }
                        }
                    } else {
                        assert_eq!(stamp(), dispatch_from, "{name}/{extension}/{case}");
                    }
                    let original = if case == "source" { b"external replacement".as_slice() } else { input.as_slice() };
                    assert_eq!(std::fs::read(path).unwrap(), original);
                    close_clean_case_tab(case_tab);
                    println!("{name}/{extension}/{case}: verified");
                }
            }
        }
        FIXTURE.take();
    });
}
