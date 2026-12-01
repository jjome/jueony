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
    on_test_desktop("OpenAiParagraphFormat", |desktop| exercise_paragraph_format(desktop, |_| true));
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a030_paragraph_background() {
    on_test_desktop("OpenAiParagraphBackground", |desktop| {
        exercise_paragraph_format(desktop, |scenario| scenario.starts_with("background"));
    });
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a030_paragraph_tabs() {
    on_test_desktop("OpenAiParagraphTabs", |desktop| {
        exercise_paragraph_format(desktop, |scenario| scenario.starts_with("tabs") && !scenario.starts_with("tabs-auto"));
    });
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a030_paragraph_auto_tabs() {
    on_test_desktop("OpenAiParagraphAutoTabs", |desktop| {
        exercise_paragraph_format(desktop, |scenario| scenario.starts_with("tabs-auto"));
    });
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a030_paragraph_border() {
    on_test_desktop("OpenAiParagraphBorder", |desktop| {
        exercise_paragraph_format(desktop, |scenario| scenario.starts_with("border"));
    });
}

fn exercise_paragraph_format(desktop: usize, includes: fn(&str) -> bool) {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    {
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
        let old_tabs = seed.paragraph_tabs(source, BODY).unwrap();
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
        let border_color = [0x12, 0x34, 0x56];
        let target_fill = [22, 48, 80];
        let neighbor_fill = [90, 110, 130];
        // Match the A016/A017 local-menu fixtures: plain body text and an HWPX
        // reopen before encoding each destination format or adding decoration.
        let mut decoration_seed = jueony_editor_native::open();
        let plain = decoration_seed.create_document().unwrap();
        let plain = decoration_seed.paste_body(plain, at(0), at(0), &format!("{text}\n이웃")).unwrap().version;
        let plain_bytes = decoration_seed.encode_document(plain, DocumentFormat::Hwpx).unwrap();
        let plain = decoration_seed.open_document(&plain_bytes).expect("A016 plain HWPX fixture reopen");
        let plain_tabs = decoration_seed.paragraph_tabs(plain, BODY).unwrap();
        let plain_neighbor_tabs = decoration_seed.paragraph_tabs(plain, neighbor).unwrap();
        let plain_body_bytes = [decoration_seed.encode_document(plain, DocumentFormat::Hwp).unwrap(), plain_bytes];
        let auto_before = jueony_editor_native::ParagraphTabs {
            auto_left: false,
            auto_right: true,
            stops: vec![
                jueony_editor_native::ParagraphTabStop { position: 6000, alignment: 0, leader: 0 },
                jueony_editor_native::ParagraphTabStop { position: 12000, alignment: 1, leader: 2 },
            ],
        };
        let auto_after = jueony_editor_native::ParagraphTabs {
            auto_left: true, auto_right: false, ..auto_before.clone()
        };
        let auto_fixtures = includes("tabs-auto").then(|| {
            let mut editor = jueony_editor_native::open();
            let plain = editor.open_document(&plain_body_bytes[1]).unwrap();
            let edited = editor.set_paragraph_tabs(plain, BODY, auto_before.clone())
                .expect("A017 plain fixture: seed existing custom tabs");
            [editor.encode_document(edited, DocumentFormat::Hwp).unwrap(),
                editor.encode_document(edited, DocumentFormat::Hwpx).unwrap()]
        });
        let border_fixtures = includes("border").then(|| {
            let border_source = decoration_seed.set_paragraph_solid_background(plain, BODY, target_fill)
                .expect("A016 plain border fixture: target background");
            let border_source = decoration_seed.set_paragraph_solid_background(border_source, neighbor, neighbor_fill)
                .expect("A016 plain border fixture: neighbor background");
            let border_bytes = [decoration_seed.encode_document(border_source, DocumentFormat::Hwp).unwrap(),
                decoration_seed.encode_document(border_source, DocumentFormat::Hwpx).unwrap()];
            let same_border = decoration_seed.set_paragraph_solid_border(border_source, BODY, border_color)
                .expect("A016 plain border fixture: pre-existing same-color border");
            let same_border_bytes = [decoration_seed.encode_document(same_border, DocumentFormat::Hwp).unwrap(),
                decoration_seed.encode_document(same_border, DocumentFormat::Hwpx).unwrap()];
            (border_bytes, same_border_bytes)
        });
        println!("A016/A017 plain fixtures encoded as HWP and HWPX");

        let home_tab = state.active_document_tab().expect("initial tab");
        let close_scenario_tabs = || {
            // Each case opens one fixture, plus at most one stale-target tab.
            for _ in 0..2 {
                let current = state.active_document_tab().expect("active scenario tab");
                if current == home_tab { break; }
                assert!(!state.preview.borrow().has_unsaved_changes(), "scenario left a dirty tab");
                state.close_active_tab(owner);
                assert_ne!(state.active_document_tab(), Some(current), "scenario tab did not close");
            }
            assert_eq!(state.active_document_tab(), Some(home_tab));
        };
        for (index, ext) in ["hwp", "hwpx"].into_iter().enumerate() {
            for scenario in ["deny-send", "input-cancel", "selection", "decline", "stale-tab", "stale-selection", "stale-source", "forged", "center", "left", "right", "spacing", "space-before", "space-after", "indent", "hanging", "margins", "left-margin-only", "complex-columns", "invalid-margin", "invalid-negative", "invalid-limit", "invalid-indent", "invalid-extra", "stale-workspace", "lock", "line-min", "line-max", "line-lock", "line-composition", "invalid-line-low", "invalid-line-high", "line-multiple",
                "background", "background-decline", "background-deny-send", "background-stale-tab", "background-stale-selection", "background-stale-source",
                "background-forged-target", "background-forged-color", "background-wrong-slot", "background-invalid-color",
                "tabs", "tabs-fractional", "tabs-deny-send", "tabs-decline", "tabs-stale-tab", "tabs-stale-selection", "tabs-stale-source",
                "tabs-forged-position", "tabs-forged-id", "tabs-invalid-position", "tabs-invalid-rule",
                "tabs-invalid-nan", "tabs-invalid-infinite", "tabs-invalid-negative", "tabs-invalid-rounded-zero",
                "tabs-mixed-hwp-protected",
                "tabs-auto", "tabs-auto-same", "tabs-auto-deny", "tabs-auto-decline", "tabs-auto-stale-source",
                "tabs-auto-forged", "tabs-auto-invalid-flag", "tabs-auto-invalid-extra",
                "border", "border-deny-send", "border-decline", "border-stale-selection",
                "border-invalid-side", "border-invalid-width", "border-same", "border-forged-target", "border-forged-width",
            ] {
                let mixed_hwp_tabs = scenario == "tabs-mixed-hwp-protected";
                if !includes(scenario) || (mixed_hwp_tabs && ext != "hwp") {
                    continue;
                }
                close_scenario_tabs();
                let background = scenario.starts_with("background");
                let border = scenario.starts_with("border");
                let tabs = scenario.starts_with("tabs");
                let auto_tabs = scenario.starts_with("tabs-auto");
                let plain_body = background || border || (tabs && !mixed_hwp_tabs);
                let tabs_before = if auto_tabs { &auto_before } else if mixed_hwp_tabs { &old_tabs } else { &plain_tabs };
                let tabs_apply = matches!(scenario, "tabs" | "tabs-fractional" | "tabs-auto");
                let tab_units = if scenario == "tabs-fractional" { 3543 } else { 34016 };
                let single_case = matches!(scenario, "line-min" | "line-max" | "line-lock" | "line-composition" | "invalid-line-low" | "invalid-line-high");
                let bytes = match scenario {
                    _ if auto_tabs => &auto_fixtures.as_ref().unwrap()[index],
                    "border-same" => &border_fixtures.as_ref().unwrap().1[index],
                    _ if border => &border_fixtures.as_ref().unwrap().0[index],
                    _ if plain_body => &plain_body_bytes[index],
                    _ if single_case => &single_bytes[index],
                    "complex-columns" => &column_bytes[index],
                    _ => &regular_bytes[index],
                };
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
                if border {
                    let mut fixture = jueony_editor_native::open();
                    let reopened = fixture.open_document(bytes).unwrap();
                    assert_eq!(fixture.paragraph_solid_background(reopened, BODY), Ok(Some(target_fill)));
                    assert_eq!(fixture.paragraph_solid_background(reopened, neighbor), Ok(Some(neighbor_fill)));
                }
                if background || border || tabs {
                    println!("{ext} {scenario}: fixture reopened, invoking menu 1686");
                }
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
                        "left-margin-only" => Some("8 12 0"),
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
                        "background-invalid-color" => Some("10 #12345G"),
                        _ if background => Some("10 #123456"),
                        "tabs-fractional" | "tabs-decline" => Some("11 12.5"),
                        "tabs-invalid-position" => Some("11 1000.004"),
                        "tabs-invalid-rule" => Some("11 120 오른쪽"),
                        "tabs-invalid-nan" => Some("11 NaN"),
                        "tabs-invalid-infinite" => Some("11 inf"),
                        "tabs-invalid-negative" => Some("11 -12.5"),
                        "tabs-invalid-rounded-zero" => Some("11 0.001"),
                        "tabs-auto-same" => Some("13 0 1"),
                        "tabs-auto-invalid-flag" => Some("13 1 2"),
                        "tabs-auto-invalid-extra" => Some("13 1 0 6000"),
                        _ if auto_tabs => Some("13 1 0"),
                        _ if tabs => Some("11 120"),
                        "border-invalid-side" => Some("12 #123456 left"),
                        "border-invalid-width" => Some("12 #123456 2"),
                        _ if border => Some("12 #123456"),
                        _ => Some("2"),
                    };
                    super::super::super::window_tabs_test::answer_single_line_dialog(
                        &window, MenuCommand::ModelBodyParagraphFormat, "본문 문단 서식", input);
                };
                if matches!(scenario, "input-cancel" | "selection" | "complex-columns" | "line-multiple" | "background-invalid-color")
                    || scenario.starts_with("invalid-") || scenario.starts_with("tabs-invalid-")
                    || scenario.starts_with("tabs-auto-invalid-") || scenario == "tabs-auto-same"
                    || scenario.starts_with("border-invalid-") || scenario == "border-same"
                {
                    invoke();
                    assert!(state.model_session.test_worker().is_none());
                    assert_eq!(version(), before);
                    assert_eq!(layout(), original_layout);
                    if tabs {
                        assert_eq!(&state.preview.borrow().current_paragraph_tabs().unwrap().2, tabs_before);
                        assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
                            Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                    }
                    if border {
                        let expected = (scenario == "border-same").then_some(border_color);
                        assert_eq!(state.preview.borrow().paragraph_decoration_target(true).unwrap(), (BODY, expected));
                        assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
                            Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                    }
                    assert_eq!(&std::fs::read(path).unwrap(), bytes);
                    println!("{ext} {scenario}: verified");
                    continue;
                }
                if matches!(scenario, "deny-send" | "background-deny-send" | "tabs-deny-send" | "border-deny-send" | "tabs-auto-deny") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert_eq!(version(), before);
                    if auto_tabs {
                        assert_eq!(&state.preview.borrow().current_paragraph_tabs().unwrap().2, tabs_before);
                        assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
                            Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                        assert_eq!(&std::fs::read(path).unwrap(), bytes);
                    }
                    continue;
                }
                let reply = json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"body_paragraph_format",
                    "name":"set_body_paragraph_format",
                    "arguments":match scenario {
                        "forged" => "{\"slot\":0,\"alignment\":\"right\"}",
                        "background-forged-target" => "{\"slot\":0,\"target\":\"paragraph-2\"}",
                        "background-forged-color" => "{\"slot\":0,\"color\":\"#BADHEX\"}",
                        "background-wrong-slot" => "{\"slot\":1}",
                        "tabs-forged-position" => "{\"slot\":0,\"position\":6000}",
                        "tabs-forged-id" => "{\"slot\":0,\"tabId\":1}",
                        "tabs-auto-forged" => "{\"slot\":0,\"autoRight\":true}",
                        "border-forged-target" => "{\"slot\":0,\"target\":\"paragraph-2\"}",
                        "border-forged-width" => "{\"slot\":0,\"widthMm\":2}",
                        _ => "{\"slot\":0}",
                    },
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                if background || border || tabs {
                    println!("{ext} {scenario}: loopback request received after consent");
                }
                assert_eq!(payload["input"], OpenAiResponses::BODY_PARAGRAPH_FORMAT_PROMPT);
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert!(!payload.to_string().contains("한🙂"));
                if background || border {
                    assert!(!payload.to_string().contains("#123456"));
                    assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
                }
                if auto_tabs {
                    let body = payload.to_string();
                    for local_field in ["autoLeft", "autoRight", "6000", "12000"] {
                        assert!(!body.contains(local_field));
                    }
                }
                if tabs {
                    let body = payload.to_string();
                    for local_value in ["120", "12.5", "34016", "3543"] {
                        assert!(!body.contains(local_value));
                    }
                    assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
                }
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if matches!(scenario, "stale-selection" | "background-stale-selection" | "tabs-stale-selection" | "border-stale-selection") {
                    state.preview.borrow_mut().move_horizontal(Left, false);
                }
                let source_changed = matches!(scenario, "stale-source" | "background-stale-source" | "tabs-stale-source" | "tabs-auto-stale-source");
                if source_changed { std::fs::write(&path, b"external change").unwrap(); }
                let rejected = source_changed || matches!(scenario, "stale-selection" | "forged" | "background-stale-selection" | "background-forged-target" | "background-forged-color" | "background-wrong-slot" | "tabs-stale-selection" | "tabs-forged-position" | "tabs-forged-id" | "tabs-auto-forged" | "border-stale-selection" | "border-forged-target" | "border-forged-width");
                let approved = mixed_hwp_tabs || tabs_apply || single_case || matches!(scenario, "center" | "left" | "right" | "spacing" | "space-before" | "space-after" | "indent" | "hanging" | "margins" | "left-margin-only" | "stale-tab" | "stale-workspace" | "lock" | "background" | "background-stale-tab" | "tabs-stale-tab" | "border");
                REVIEW_ACTION.set(Some((approved, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
                assert_eq!(REVIEW_ACTION.take().is_some(), rejected);
                if !rejected {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("구역 1 · 문단 1"));
                    if auto_tabs {
                        assert!(old.contains("자동 왼쪽 0 · 자동 오른쪽 1"));
                        assert!(new.contains("자동 왼쪽 1 · 자동 오른쪽 0"));
                        assert!(!old.contains("HWPUNIT") && !new.contains("HWPUNIT"));
                    }
                    if scenario == "left-margin-only" {
                        assert_eq!(initial_geometry.margin_right, 0);
                        assert!(!old.contains("오른쪽") && !new.contains("오른쪽"));
                    }
                    assert!(new.ends_with(match scenario {
                        "left" => "왼쪽",
                        "right" => "오른쪽",
                        "spacing" => "문단 뒤 간격 6pt",
                        "space-before" => "문단 앞 간격 8pt",
                        "space-after" | "lock" => "문단 뒤 간격 9pt",
                        "indent" => "첫 줄 위치 10pt",
                        "hanging" => "첫 줄 위치 -3pt",
                        "margins" => "왼쪽 12pt / 오른쪽 6pt",
                        "left-margin-only" => "왼쪽 12pt",
                        "line-min" => "줄 간격 100%",
                        "line-max" | "line-lock" | "line-composition" => "줄 간격 300%",
                        _ if background => "문단 배경 #123456",
                        _ if border => "문단 실선 테두리 #123456",
                        "tabs-fractional" | "tabs-decline" => "3543 HWPUNIT · 정렬 0 · 채움 0",
                        _ if auto_tabs => "자동 왼쪽 1 · 자동 오른쪽 0",
                        _ if tabs => "34016 HWPUNIT · 정렬 0 · 채움 0",
                        _ => "가운데",
                    }));
                }
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, approved);
                if matches!(scenario, "stale-tab" | "background-stale-tab" | "tabs-stale-tab") {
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
                } else if mixed_hwp_tabs {
                    assert_eq!(&state.preview.borrow().current_paragraph_tabs().unwrap().2, tabs_before);
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(state.preview.borrow().notice(), Some("이 본문 위치는 제안한 편집을 지원하지 않습니다."));
                    assert_eq!(version(), before);
                    assert_eq!(layout(), original_layout);
                    println!("{ext} {scenario}: public read succeeded, approved apply refused");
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
                        if background {
                            assert_eq!(opened.paragraph_solid_background(saved, BODY),
                                Ok(changed.then_some([0x12, 0x34, 0x56])));
                            assert_eq!(opened.paragraph_solid_background(saved, neighbor), Ok(None));
                        }
                        if tabs {
                            let mut wanted_tabs = plain_tabs.clone();
                            wanted_tabs.stops = vec![jueony_editor_native::ParagraphTabStop { position: tab_units, alignment: 0, leader: 0 }];
                            let expected = if !changed { tabs_before } else if auto_tabs { &auto_after } else { &wanted_tabs };
                            assert_eq!(opened.paragraph_tabs(saved, BODY).as_ref(), Ok(expected));
                            assert_eq!(opened.paragraph_tabs(saved, neighbor).as_ref(), Ok(&plain_neighbor_tabs));
                        }
                        if border {
                            assert_eq!(opened.paragraph_solid_border(saved, BODY), Ok(changed.then_some(border_color)));
                            assert_eq!(opened.paragraph_solid_border(saved, neighbor), Ok(None));
                            assert_eq!(opened.paragraph_solid_background(saved, BODY), Ok(Some(target_fill)));
                            assert_eq!(opened.paragraph_solid_background(saved, neighbor), Ok(Some(neighbor_fill)));
                        }
                        let mut baseline = jueony_editor_native::open();
                        let plain_source = plain_body.then(|| baseline.open_document(bytes).unwrap());
                        let mut geometry = if let Some(original) = plain_source {
                            baseline.paragraph_geometry(original, BODY).unwrap()
                        } else if single_case { single_geometry } else { initial_geometry };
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
                            let geometry = plain_source.map_or(Ok(neighbor_geometry),
                                |original| baseline.paragraph_geometry(original, neighbor));
                            let alignment = plain_source.map_or(Ok(neighbor_alignment),
                                |original| baseline.paragraph_alignment(original, neighbor));
                            assert_eq!(opened.paragraph_geometry(saved, neighbor), geometry);
                            assert_eq!(opened.paragraph_alignment(saved, neighbor), alignment);
                        }
                        match (changed, scenario) {
                            (true, "spacing") => geometry.spacing_after = 1200,
                            (true, "space-before") => geometry.spacing_before = 1600,
                            (true, "space-after") => geometry.spacing_after = 1800,
                            (true, "indent") => geometry.indent = 2000,
                            (true, "hanging") => geometry.indent = -600,
                            (true, "margins" | "left-margin-only") => {
                                geometry.margin_left = 2400;
                                if scenario == "margins" { geometry.margin_right = 1200; }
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
                            _ if plain_source.is_some() => baseline.paragraph_alignment(plain_source.unwrap(), BODY).unwrap(),
                            _ => initial_alignment,
                        };
                        assert_eq!(opened.paragraph_geometry(saved, BODY), Ok(geometry));
                        assert_eq!(opened.paragraph_alignment(saved, BODY), Ok(alignment));
                        for (byte, _) in text.char_indices() {
                            if let Some(original) = plain_source {
                                assert_eq!(opened.body_character_format_at(saved, at(byte)),
                                    baseline.body_character_format_at(original, at(byte)));
                                assert_eq!(opened.body_font_ids_at(saved, at(byte)),
                                    baseline.body_font_ids_at(original, at(byte)));
                                assert_eq!(opened.body_underline_at(saved, at(byte)),
                                    baseline.body_underline_at(original, at(byte)));
                                continue;
                            }
                            let selected = target.bytes.contains(&byte);
                            let format = opened.body_character_format_at(saved, at(byte)).unwrap();
                            assert_eq!(format.weight, jueony_editor_native::FontWeight::Regular);
                            assert_eq!(format.slant, if selected { FontSlant::Italic } else { FontSlant::Upright });
                            if selected { assert_eq!(opened.body_font_ids_at(saved, at(byte)), Ok(fonts)); }
                        }
                        if plain_source.is_none() {
                            assert_eq!(opened.body_underline_at(saved, at(0)), Ok(BodyUnderline::Single));
                        }
                    }
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if scenario != "stale-tab" {
                    assert_eq!(version(), before);
                }
                if background && scenario != "background" {
                    assert_eq!(state.preview.borrow().paragraph_decoration_target(false).unwrap(), (BODY, None));
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
                        Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                }
                if tabs && !tabs_apply {
                    assert_eq!(&state.preview.borrow().current_paragraph_tabs().unwrap().2, tabs_before);
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
                        Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                }
                if border && scenario != "border" {
                    assert_eq!(state.preview.borrow().paragraph_decoration_target(true).unwrap(), (BODY, None));
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
                        Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                }
                if source_changed {
                    assert_eq!(std::fs::read(path).unwrap(), b"external change");
                } else {
                    assert_eq!(&std::fs::read(path).unwrap(), bytes);
                }
                println!("{ext} {scenario}: verified");
            }
        }
        close_scenario_tabs();
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    }
}
