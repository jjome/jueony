use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::{
    BodyUnderline, CharacterFormat, DocumentFormat, FontSlant, FormatBodyText, ParagraphAlignment, TextRange,
    model_runtime::OPENAI_BOOKMARK_MODEL as MODEL,
};
use serde_json::{Value, json};

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a030_body_paragraph_format() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    on_test_desktop("OpenAiParagraphFormat", |desktop| {
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
        let workspace_path = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&workspace_path).unwrap();
        let WorkspaceChange::WorkspaceCreated(other_workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 이웃 업무" }).unwrap()
        else { panic!("workspace") };
        let WorkspaceChange::WorkspaceCreated(current_workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 현재 업무" }).unwrap()
        else { panic!("workspace") };
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.load_view_profile(profile);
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
        let blank = seed.open_document(&seed.encode_document(blank, DocumentFormat::Hwpx).unwrap()).unwrap();
        let at = |byte| TextPosition { paragraph: BODY, byte };
        let target_text = "한🙂선택";
        let text = format!("가{target_text}끝");
        let target = TextRange { paragraph: BODY, bytes: "가".len()..text.len() - "끝".len() };
        let source = seed.paste_body(blank, at(0), at(0), &format!("{text}\n이웃")).unwrap().version;
        let source = seed.set_body_character_format(FormatBodyText {
            version: source, range: target.clone(),
            format: CharacterFormat { weight: None, slant: Some(FontSlant::Italic) },
        }).unwrap();
        let source = seed.set_body_underline(source, TextRange { paragraph: BODY, bytes: 0.."가".len() }, true).unwrap();
        let source = seed.set_paragraph_alignment(source, BODY, ParagraphAlignment::Justify).unwrap();
        let fonts = seed.body_font_ids_at(source, at(target.bytes.start)).unwrap();
        let regular_bytes = [
            seed.encode_document(source, DocumentFormat::Hwp).unwrap(),
            seed.encode_document(source, DocumentFormat::Hwpx).unwrap(),
        ];
        let initial_alignment = seed.paragraph_alignment(source, BODY).unwrap();
        let initial_geometry = seed.paragraph_geometry(source, BODY).unwrap();
        let neighbor = Paragraph { index: 1, ..BODY };
        let neighbor_alignment = seed.paragraph_alignment(source, neighbor).unwrap();
        let neighbor_geometry = seed.paragraph_geometry(source, neighbor).unwrap();
        let columns = seed.set_section_columns(source, 0, 2, jueony_editor_native::PageLength(800)).unwrap();
        let column_bytes = [seed.encode_document(columns, DocumentFormat::Hwp).unwrap(),
            seed.encode_document(columns, DocumentFormat::Hwpx).unwrap()];
        let long_text = format!("{text}{}", " 줄 간격 합성 글 ".repeat(25));
        let blank = seed.create_document().unwrap();
        let blank = seed.open_document(&seed.encode_document(blank, DocumentFormat::Hwpx).unwrap()).unwrap();
        let single = seed.paste_body(blank, at(0), at(0), &long_text).unwrap().version;
        let single = seed.set_body_character_format(FormatBodyText {
            version: single, range: target.clone(),
            format: CharacterFormat { weight: None, slant: Some(FontSlant::Italic) },
        }).unwrap();
        let single = seed.set_body_underline(single, TextRange { paragraph: BODY, bytes: 0.."가".len() }, true).unwrap();
        let single_bytes = [seed.encode_document(single, DocumentFormat::Hwp).unwrap(),
            seed.encode_document(single, DocumentFormat::Hwpx).unwrap()];
        let single_geometry = seed.paragraph_geometry(single, BODY).unwrap();
        let single_alignment = seed.paragraph_alignment(single, BODY).unwrap();
        let single_spacing = seed.body_percent_line_spacing(single, BODY).unwrap();

        for (index, ext) in ["hwp", "hwpx"].into_iter().enumerate() {
            for scenario in ["deny-send", "input-cancel", "selection", "decline", "stale-tab", "stale-selection", "stale-source", "forged", "center", "left", "right", "spacing", "space-before", "space-after", "indent", "hanging", "margins", "complex-columns", "invalid-margin", "invalid-negative", "invalid-limit", "invalid-indent", "invalid-extra", "stale-workspace", "lock", "line-min", "line-max", "line-lock", "line-composition", "invalid-line-low", "invalid-line-high", "line-multiple"] {
                let single_case = matches!(scenario, "line-min" | "line-max" | "line-lock" | "line-composition" | "invalid-line-low" | "invalid-line-high");
                let bytes = if single_case { &single_bytes[index] } else if scenario == "complex-columns" { &column_bytes[index] } else { &regular_bytes[index] };
                let text = if single_case { &long_text } else { &text };
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let before = {
                    let mut preview = state.preview.borrow_mut();
                    preview.find_body(target_text, crate::find_dialog::FindDirection::Backward).unwrap();
                    if scenario != "selection" {
                        preview.move_horizontal(Left, false);
                        assert_eq!(&preview.text_snapshot().unwrap().text, text);
                    }
                    preview.text_snapshot().unwrap().version
                };
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                let layout = || state.preview.borrow().page().unwrap().text.to_vec();
                let original_layout = layout();
                let invoke = || {
                    let input = match scenario {
                        "input-cancel" => None,
                        "left" => Some("1"),
                        "right" => Some("3"),
                        "spacing" => Some("4"),
                        "space-before" => Some("5 8"),
                        "space-after" => Some("6 9"),
                        "indent" => Some("7 10"),
                        "hanging" => Some("7 -3"),
                        "margins" | "complex-columns" => Some("8 12 6"),
                        "invalid-margin" => Some("8 12 1000"),
                        "invalid-negative" => Some("6 -1"),
                        "invalid-limit" => Some("5 1000"),
                        "invalid-indent" => Some("7 -1000"),
                        "invalid-extra" => Some("5 8 9"),
                        "lock" => Some("6 9"),
                        "line-min" => Some("9 100"),
                        "line-max" | "line-lock" | "line-composition" | "line-multiple" => Some("9 300"),
                        "invalid-line-low" => Some("9 99"),
                        "invalid-line-high" => Some("9 301"),
                        _ => Some("2"),
                    };
                    super::super::super::window_tabs_test::answer_single_line_dialog(
                        &window, MenuCommand::ModelBodyParagraphFormat, "본문 문단 서식", input);
                };
                if matches!(scenario, "input-cancel" | "selection" | "complex-columns" | "line-multiple") || scenario.starts_with("invalid-") {
                    invoke();
                    assert!(state.model_session.test_worker().is_none());
                    assert_eq!(version(), before);
                    assert_eq!(layout(), original_layout);
                    assert_eq!(&std::fs::read(path).unwrap(), bytes);
                    println!("{ext} {scenario}: verified");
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
                let reply = json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"body_paragraph_format",
                    "name":"set_body_paragraph_format",
                    "arguments":if scenario == "forged" { "{\"slot\":0,\"alignment\":\"right\"}" } else { "{\"slot\":0}" },
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], OpenAiResponses::BODY_PARAGRAPH_FORMAT_PROMPT);
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert!(!payload.to_string().contains("한🙂"));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-selection" {
                    state.preview.borrow_mut().move_horizontal(Left, false);
                }
                if scenario == "stale-source" { std::fs::write(&path, b"external change").unwrap(); }
                let rejected = matches!(scenario, "stale-selection" | "stale-source" | "forged");
                let approved = single_case || matches!(scenario, "center" | "left" | "right" | "spacing" | "space-before" | "space-after" | "indent" | "hanging" | "margins" | "stale-tab" | "stale-workspace" | "lock");
                REVIEW_ACTION.set(Some((approved, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
                assert_eq!(REVIEW_ACTION.take().is_some(), rejected);
                if !rejected {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("구역 1 · 문단 1"));
                    assert!(new.ends_with(match scenario {
                        "left" => "왼쪽",
                        "right" => "오른쪽",
                        "spacing" => "문단 뒤 간격 6pt",
                        "space-before" => "문단 앞 간격 8pt",
                        "space-after" | "lock" => "문단 뒤 간격 9pt",
                        "indent" => "첫 줄 위치 10pt",
                        "hanging" => "첫 줄 위치 -3pt",
                        "margins" => "왼쪽 12pt / 오른쪽 6pt",
                        "line-min" => "줄 간격 100%",
                        "line-max" | "line-lock" | "line-composition" => "줄 간격 300%",
                        _ => "가운데",
                    }));
                }
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, approved);
                if scenario == "stale-tab" {
                    assert!(state.create_document_tab(owner, None));
                    let other = version();
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(version(), other);
                    state.cycle_document_tab(owner, true);
                    assert_eq!(version(), before);
                } else if scenario == "stale-workspace" {
                    let mut store = WorkspaceStore::open(&workspace_path).unwrap();
                    store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(version(), before);
                    store.apply(WorkspaceCommand::SwitchWorkspace { workspace: current_workspace }).unwrap();
                } else if matches!(scenario, "lock" | "line-lock" | "line-composition") {
                    state.attach_tsf(owner);
                    let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                    if scenario == "line-composition" {
                        assert!(service.start().unwrap());
                        unsafe { DispatchMessageW(&message); }
                        assert!(state.tsf_is_composing());
                        service.end().unwrap();
                    } else {
                        service.with_write_lock(|| unsafe { DispatchMessageW(&message); });
                    }
                    assert_eq!(version(), before);
                    assert_eq!(layout(), original_layout);
                } else if approved {
                    unsafe { DispatchMessageW(&message); DispatchMessageW(&message); }
                    {
                        let preview = state.preview.borrow();
                        let snapshot = preview.text_snapshot().unwrap();
                        assert_eq!(snapshot.version.revision, before.revision + 1, "{ext} {scenario}: {:?}", preview.notice());
                        assert_eq!(snapshot.anchor, None);
                    }
                    for (phase, changed) in [("edited", true), ("undone", false)] {
                        if !changed {
                            menu(owner, MenuCommand::Undo);
                            assert_eq!(layout(), original_layout);
                        }
                        let output = scratch.path().join(format!("{scenario}-{phase}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let mut opened = jueony_editor_native::open();
                        let saved = opened.open_file(output).unwrap();
                        assert_eq!(opened.paragraph(saved, BODY), Ok(text.as_str()));
                        let mut geometry = if single_case { single_geometry } else { initial_geometry };
                        if single_case {
                            let percent = if !changed { single_spacing } else if scenario == "line-min" { 100 } else { 300 };
                            assert_eq!(opened.body_percent_line_spacing(saved, BODY), Ok(percent));
                            let mut baseline = jueony_editor_native::open();
                            let original = baseline.open_document(bytes).unwrap();
                            let original_y = baseline.caret_rect(original, at(text.len())).unwrap().y;
                            let saved_y = opened.caret_rect(saved, at(text.len())).unwrap().y;
                            if !changed { assert_eq!(saved_y, original_y); }
                            else if scenario == "line-min" { assert!(saved_y < original_y); }
                            else { assert!(saved_y > original_y); }
                            println!("{ext} {phase} {percent}%: last caret Y {original_y:.2} -> {saved_y:.2} DIP");
                        } else {
                            assert_eq!(opened.paragraph(saved, neighbor), Ok("이웃"));
                            assert_eq!(opened.paragraph_geometry(saved, neighbor), Ok(neighbor_geometry));
                            assert_eq!(opened.paragraph_alignment(saved, neighbor), Ok(neighbor_alignment));
                        }
                        match (changed, scenario) {
                            (true, "spacing") => geometry.spacing_after = 1200,
                            (true, "space-before") => geometry.spacing_before = 1600,
                            (true, "space-after") => geometry.spacing_after = 1800,
                            (true, "indent") => geometry.indent = 2000,
                            (true, "hanging") => geometry.indent = -600,
                            (true, "margins") => {
                                geometry.margin_left = 2400;
                                geometry.margin_right = 1200;
                                let mut baseline = jueony_editor_native::open();
                                let original = baseline.open_document(bytes).unwrap();
                                let (old, new) = (baseline.caret_rect(original, at(0)).unwrap(), opened.caret_rect(saved, at(0)).unwrap());
                                assert!((new.x - old.x - 16.0).abs() < 1.0, "{ext}: {old:?} -> {new:?}");
                            }
                            _ => {}
                        }
                        assert_eq!(opened.page_layout(saved, 0..1).unwrap().pages[0].text, layout());
                        let alignment = match (changed, scenario) {
                            (true, "center") => ParagraphAlignment::Center,
                            (true, "left") => ParagraphAlignment::Left,
                            (true, "right") => ParagraphAlignment::Right,
                            _ if single_case => single_alignment,
                            _ => initial_alignment,
                        };
                        assert_eq!(opened.paragraph_geometry(saved, BODY), Ok(geometry));
                        assert_eq!(opened.paragraph_alignment(saved, BODY), Ok(alignment));
                        for (byte, _) in text.char_indices() {
                            let selected = target.bytes.contains(&byte);
                            let format = opened.body_character_format_at(saved, at(byte)).unwrap();
                            assert_eq!(format.weight, jueony_editor_native::FontWeight::Regular);
                            assert_eq!(format.slant, if selected { FontSlant::Italic } else { FontSlant::Upright });
                            if selected { assert_eq!(opened.body_font_ids_at(saved, at(byte)), Ok(fonts)); }
                        }
                        assert_eq!(opened.body_underline_at(saved, at(0)), Ok(BodyUnderline::Single));
                    }
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if scenario != "stale-tab" {
                    assert_eq!(version(), before);
                }
                if scenario == "stale-source" {
                    assert_eq!(std::fs::read(path).unwrap(), b"external change");
                } else {
                    assert_eq!(&std::fs::read(path).unwrap(), bytes);
                }
                println!("{ext} {scenario}: verified");
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}
