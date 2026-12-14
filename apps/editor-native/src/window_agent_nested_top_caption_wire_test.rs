use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::{DocumentFormat, workspaces::{WorkspaceChange, WorkspaceCommand}};
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowTextW, IDOK, SetWindowTextW, WM_LBUTTONDOWN, WM_LBUTTONUP};

#[path = "../tests/support/nested_caption_audit_fixture.rs"]
mod fixture;

thread_local! {
    static INPUT_SHOWN: Cell<bool> = const { Cell::new(false) };
    static CAPTION_INPUT: Cell<&'static str> = const { Cell::new("") };
}

unsafe extern "system" fn enter_caption(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 80];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if !matches!(String::from_utf16_lossy(&title[..len]).as_str(), "AI 중첩 표 위쪽 캡션" | "AI 중첩 표 아래쪽 캡션"
        | "AI 중첩 표 왼쪽 캡션" | "AI 중첩 표 오른쪽 캡션") { return; }
    let Ok(input) = (unsafe { FindWindowExW(Some(dialog), None, w!("Edit"), PCWSTR::null()) }) else { return; };
    INPUT_SHOWN.set(true);
    let replacement: Vec<_> = CAPTION_INPUT.get().encode_utf16().chain([0]).collect();
    unsafe {
        SetWindowTextW(input, PCWSTR(replacement.as_ptr())).unwrap();
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

#[test]
fn native_openai_n006_nested_top_caption() {
    use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
    window_tabs_test::on_worker_desktop("native_openai_n006_nested_top_caption", || {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        let mut make_workspace = |name: &str| {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: name.into() }).unwrap() else { panic!() };
            workspace
        };
        let workspace = make_workspace("캡션 업무");
        let other = make_workspace("별도 업무");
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
        assert_eq!(MenuCommand::ModelNestedTopCaption as u32, 1832);
        assert_eq!(MenuCommand::ModelNestedBottomCaption as u32, 1835);
        assert_eq!(MenuCommand::ModelNestedSideCaption as u32, 1840);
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
        let directions = [
            ("TOP", "위쪽", MenuCommand::ModelNestedTopCaption, MenuCommand::ModelNestedBottomCaption,
                "replace_nested_top_caption", "로컬에서 선택한 중첩 표의 위쪽 캡션 변경을 제안하세요."),
            ("BOTTOM", "아래쪽", MenuCommand::ModelNestedBottomCaption, MenuCommand::ModelNestedTopCaption,
                "replace_nested_bottom_caption", "로컬에서 선택한 중첩 표의 아래쪽 캡션 변경을 제안하세요."),
            ("LEFT", "왼쪽", MenuCommand::ModelNestedSideCaption, MenuCommand::ModelNestedTopCaption,
                "replace_nested_left_caption", "로컬에서 선택한 중첩 표의 왼쪽 캡션 변경을 제안하세요."),
            ("RIGHT", "오른쪽", MenuCommand::ModelNestedSideCaption, MenuCommand::ModelNestedBottomCaption,
                "replace_nested_right_caption", "로컬에서 선택한 중첩 표의 오른쪽 캡션 변경을 제안하세요."),
        ];
        for ((side, label, command, wrong, tool_name, prompt), (variant, original_caption, replacement)) in
            directions.into_iter().flat_map(|direction| {
                let edits: &[(&str, &str, &str)] = match direction.0 {
                    "TOP" => &[
                        ("equal", "Nested proof", "Nested porof"),
                        ("hangul-append", "과일 표 🍎 설명서", "과일 표 🍎 설명서용"),
                        ("hangul-delete", "과일 표 🍎 설명서", "과일 표 🍎 설명"),
                    ],
                    "BOTTOM" => &[
                        ("equal", "Nested proof", "Nested porof"),
                        ("ascii-append", "Nested proof", "Nested proofx"),
                        ("ascii-delete", "Nested proof", "Nested proo"),
                    ],
                    _ => &[("equal", "Nested proof", "Nested porof")],
                };
                edits.iter().copied().map(move |edit| (direction, edit))
            })
        {
            let invoke = || menu(owner, command);
            let synthetic = match variant {
                "hangul-append" | "hangul-delete" => fixture::nested_top_hangul_caption(),
                "ascii-append" | "ascii-delete" => fixture::nested_spaced_bottom_caption(),
                _ if matches!(side, "TOP" | "BOTTOM") => fixture::nested_centered_vertical_caption(side),
                _ => fixture::nested_side_caption(side, 0, false),
            };
            let seed = reader.open_document(&synthetic).unwrap();
            let cases: &[&str] = if variant == "equal" {
                &["wrong-direction", "deny-send", "wrong-tool", "injected", "duplicate", "decline", "range", "font", "tab", "workspace", "source", "policy", "locked", "tsf", "apply"]
            } else {
                &["invalid-local-length", "decline", "source", "apply"]
            };
            for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let input = reader.encode_document(seed, format).unwrap();
                for &case in cases {
                    if matches!(side, "TOP" | "BOTTOM")
                        && matches!(case, "font" | "tab" | "workspace" | "policy" | "locked" | "tsf")
                    {
                        continue;
                    }
                    let twins = variant == "equal" && side != "TOP" && case == "apply";
                    let twin_input;
                    let input = if twins {
                        let version = reader.open_document(&fixture::nested_caption_twins(side)).unwrap();
                        twin_input = reader.encode_document(version, format).unwrap();
                        twin_input.as_slice()
                    } else { input.as_slice() };
                    let filename = format!("private-caption-{side}-{variant}-{case}.{extension}");
                    let path = scratch.path().join(&filename);
                    std::fs::write(&path, input).unwrap();
                    assert!(state.create_document_tab(owner, Some(path.clone())));
                    let case_tab = state.active_document_tab();
                    click(0.2);
                    let before = stamp();
                    INPUT_SHOWN.set(false);
                    CAPTION_INPUT.set(if case == "invalid-local-length" { "잘못" } else { replacement });
                    assert_ne!(unsafe { SetTimer(Some(owner), 1832, 20, Some(enter_caption)) }, 0);
                    if matches!(case, "wrong-direction" | "invalid-local-length") {
                        menu(owner, if case == "wrong-direction" { wrong } else { command });
                        let _ = unsafe { KillTimer(Some(owner), 1832) };
                        assert!(!state.model_session.has_request());
                        assert!(!state.model_session.has_review());
                        assert_eq!(INPUT_SHOWN.get(), case == "invalid-local-length");
                        assert_eq!(stamp(), before);
                        assert_eq!(std::fs::read(&path).unwrap(), input);
                        close_clean_case_tab(case_tab);
                        println!("{side}/{variant}/{extension}/{case}: verified");
                        continue;
                    }
                    if case == "deny-send" {
                        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                        listener.set_nonblocking(true).unwrap();
                        let port = listener.local_addr().unwrap().port();
                        OPENAI_WIRE.set(Some(port));
                        decline_network_review(owner, provider, MODEL, || {
                            invoke();
                            println!("{extension}/{case} notice: {:?}", state.preview.borrow().notice());
                        });
                        assert_eq!(OPENAI_WIRE.take(), Some(port));
                        assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                        assert!(INPUT_SHOWN.get());
                        assert_eq!(stamp(), before);
                        close_clean_case_tab(case_tab);
                        continue;
                    }
                    let args = if case == "injected" { json!({"slot":0,"replacement":"forged"}) } else { json!({"slot":0}) };
                    let reply_tool = if case == "wrong-tool" {
                        match side {
                            "TOP" => "replace_nested_bottom_caption",
                            "BOTTOM" => "replace_nested_top_caption",
                            "LEFT" => "replace_nested_right_caption",
                            _ => "replace_nested_left_caption",
                        }
                    } else { tool_name };
                    let tool = json!({"type":"function_call","status":"completed","call_id":"call_caption",
                        "name":reply_tool,"arguments":args.to_string()});
                    let output = if case == "duplicate" { vec![tool.clone(), tool] } else { vec![tool] };
                    let (port, wire, server) = openai_server(json!({"status":"completed","output":output}).to_string().into_bytes(), false);
                    OPENAI_WIRE.set(Some(port));
                    with_review_driver(owner, provider, Some(MODEL), None, None, invoke);
                    assert!(INPUT_SHOWN.get());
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
                    for local in [original_caption, replacement, &filename, "부모 셀", "캡션 업무"] {
                        assert!(!wire.contains(local), "{local} was sent");
                    }
                    // The fixed left prompt itself uses the same word as the synthetic cell.
                    assert_eq!(wire.matches("왼쪽").count(), usize::from(side == "LEFT"));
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
                        assert!(REVIEW_ACTION.take().is_none(), "{extension}/{case}: {:?}", state.preview.borrow().notice());
                        let [_, old, new] = OBSERVED.take().unwrap();
                        assert!(old.contains(original_caption) && new.contains(replacement));
                        assert!(old.contains(&format!("캡션 문구: 1줄 · {}자", original_caption.chars().count())));
                        assert!(new.contains(&format!("캡션 문구: 1줄 · {}자", replacement.chars().count())));
                        assert!(old.contains(label) && new.contains(label));
                    }
                    assert_eq!(stamp(), before, "approval is separate from the model response");
                    let mut message = MSG::default();
                    let pending = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                    assert_eq!(pending, !invalid && case != "decline");
                    match case {
                        "range" => click(0.8),
                        "font" => state.preview.borrow_mut().change_agent_caption_test_font().unwrap(),
                        "tab" => state.change_tab_during_test_prompt(owner),
                        "source" => std::fs::write(&path, b"external replacement").unwrap(),
                        "locked" => state.file_prompt.set(true),
                        "policy" => state.preview.borrow_mut().deny_agent_caption_test_edit(path.clone()),
                        "workspace" => {
                            workspaces.refresh().unwrap();
                            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                        }
                        _ => (),
                    }
                    let dispatch_from = stamp();
                    if pending {
                        let tsf = (case == "tsf").then(|| state.tsf.borrow_mut());
                        unsafe { DispatchMessageW(&message); }
                        drop(tsf);
                    }
                    if case == "locked" { state.file_prompt.set(false); }
                    if case == "workspace" {
                        workspaces.refresh().unwrap();
                        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                    }
                    if case == "apply" {
                        assert_eq!(stamp().revision, before.revision + 1);
                        unsafe { DispatchMessageW(&message); }
                        assert_eq!(stamp().revision, before.revision + 1, "approval was already consumed");
                        for (step, command, expected) in [
                            ("edit", None, replacement),
                            ("undo", Some(MenuCommand::Undo), original_caption),
                            ("redo", Some(MenuCommand::Redo), replacement),
                        ] {
                            if let Some(command) = command { menu(owner, command); }
                            let output = scratch.path().join(format!("{side}-{variant}-{step}.{extension}"));
                            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                            let reopened = reader.open_file(output).unwrap();
                            let layout = reader.page_layout(reopened, 0..1).unwrap();
                            let text = &layout.pages[0].text;
                            assert!(text.iter().any(|run| run.text == expected));
                            if twins {
                                let old = text.iter().filter(|run| run.text == original_caption).count();
                                let new = text.iter().filter(|run| run.text == replacement).count();
                                assert_eq!((old, new), if step == "undo" { (2, 0) } else { (1, 1) });
                            }
                        }
                    } else {
                        assert_eq!(stamp(), dispatch_from, "{extension}/{case}");
                    }
                    let original = if case == "source" { b"external replacement".as_slice() } else { input };
                    assert_eq!(std::fs::read(path).unwrap(), original);
                    close_clean_case_tab(case_tab);
                    println!("{side}/{variant}/{extension}/{case}: verified");
                }
            }
        }
        FIXTURE.take();
    });
}

#[path = "window_agent_nested_caption_lifecycle_wire_test.rs"]
mod lifecycle;
