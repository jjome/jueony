use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::{
    BodyUnderline, CharacterFormat, DocumentFormat, FontSlant, FontWeight, FormatBodyText, TextRange,
    model_runtime::OPENAI_BOOKMARK_MODEL as MODEL,
};
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

thread_local! {
    static FONT_KEY: Cell<usize> = const { Cell::new(0) };
}

fn arm_font_picker(owner: HWND) {
    unsafe extern "system" fn choose(owner: HWND, _: u32, timer: usize, _: u32) {
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            let _ = PostMessageW(Some(owner), WM_CHAR, WPARAM(FONT_KEY.get()), LPARAM(1));
        }
    }
    assert_ne!(unsafe { SetTimer(Some(owner), 149, 25, Some(choose)) }, 0);
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a029_body_weight() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    on_test_desktop("OpenAiBodyWeight", |_| {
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
        let blank = seed.open_document(&seed.encode_document(blank, DocumentFormat::Hwpx).unwrap()).unwrap();
        let at = |byte| TextPosition { paragraph: BODY, byte };
        let target_text = "한🙂선택";
        let text = format!("가{target_text}끝");
        let target = TextRange { paragraph: BODY, bytes: "가".len()..text.len() - "끝".len() };
        let source = seed.paste_body(blank, at(0), at(0), &format!("{text}\n이웃\n")).unwrap().version;
        let table_paragraph = Paragraph { index: 2, ..BODY };
        let source = seed.insert_table(source, TextPosition { paragraph: table_paragraph, byte: 0 }, 1, 1).unwrap();
        let table = seed.tables(source, table_paragraph).unwrap()[0];
        let cell = jueony_editor_native::CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let source = seed.set_body_character_format(FormatBodyText {
            version: source, range: target.clone(),
            format: CharacterFormat { weight: None, slant: Some(FontSlant::Italic) },
        }).unwrap();
        let source = seed.set_body_underline(source, TextRange { paragraph: BODY, bytes: 0.."가".len() }, true).unwrap();
        let fonts = seed.body_font_ids_at(source, at(target.bytes.start)).unwrap();
        let old_size = seed.body_font_size_at(source, at(target.bytes.start)).unwrap();
        let new_points = if old_size == 1700 { 18 } else { 17 };
        let size_input = format!("S{new_points}");
        let new_size = new_points * 100;
        let original_styles = [BODY, Paragraph { index: 1, ..BODY }].map(|paragraph| seed.paragraph_style(source, paragraph).unwrap());
        let font_catalogs: [_; 7] = std::array::from_fn(|language| seed.font_declarations(source, language).unwrap());
        let old_color = seed.body_text_color_at(source, at(target.bytes.start)).unwrap();
        let [red, green, blue] = if old_color == [0x12, 0x53, 0xA9, 0] { [0x92, 0x53, 0x2A] } else { [0x12, 0x53, 0xA9] };
        let color_input = format!("#{red:02X}{green:02X}{blue:02X}");
        let (font_index, (font_id, font_name)) = seed.font_declarations(source, 0).unwrap().into_iter()
            .take(9).enumerate().find(|(_, (id, name))| *id != fonts[0] && !name.is_empty()).unwrap();
        FONT_KEY.set(usize::from(b'1') + font_index);
        let regular_bytes = [
            seed.encode_document(source, DocumentFormat::Hwp).unwrap(),
            seed.encode_document(source, DocumentFormat::Hwpx).unwrap(),
        ];
        let bold_source = seed.set_body_character_format(FormatBodyText {
            version: source, range: target.clone(),
            format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
        }).unwrap();
        let bold_bytes = [
            seed.encode_document(bold_source, DocumentFormat::Hwp).unwrap(),
            seed.encode_document(bold_source, DocumentFormat::Hwpx).unwrap(),
        ];

        let upright_source = seed.set_body_character_format(FormatBodyText {
            version: bold_source, range: target.clone(),
            format: CharacterFormat { weight: None, slant: Some(FontSlant::Upright) },
        }).unwrap();
        let upright_bytes = [
            seed.encode_document(upright_source, DocumentFormat::Hwp).unwrap(),
            seed.encode_document(upright_source, DocumentFormat::Hwpx).unwrap(),
        ];

        let underline_source = seed.set_body_underline(upright_source, target.clone(), true).unwrap();
        let underline_bytes = [
            seed.encode_document(underline_source, DocumentFormat::Hwp).unwrap(),
            seed.encode_document(underline_source, DocumentFormat::Hwpx).unwrap(),
        ];

        let strike_source = seed.set_body_strike(underline_source, target.clone(), true).unwrap();
        let strike_bytes = [
            seed.encode_document(strike_source, DocumentFormat::Hwp).unwrap(),
            seed.encode_document(strike_source, DocumentFormat::Hwpx).unwrap(),
        ];

        for (index, ext) in ["hwp", "hwpx"].into_iter().enumerate() {
            for scenario in ["deny-send", "input-cancel", "mixed-shape", "decline", "stale-tab", "stale-selection", "stale-source", "forged", "bold", "regular", "italic", "upright", "font", "stale-cell", "late-source", "underline-on", "underline-off", "size", "invalid-size", "locked", "strike-on", "strike-off", "color", "invalid-color"] {
                let initial_bold = matches!(scenario, "regular" | "italic" | "upright" | "font" | "underline-off" | "strike-off");
                let initial_italic = !matches!(scenario, "italic" | "underline-off" | "strike-off");
                let initial_underlined = matches!(scenario, "underline-off" | "strike-off");
                let initial_struck = scenario == "strike-off";
                let strike = matches!(scenario, "strike-on" | "strike-off");
                let color = scenario == "color";
                let underline = matches!(scenario, "underline-on" | "underline-off");
                let size = matches!(scenario, "size" | "locked");
                let font = scenario == "font";
                let slant = matches!(scenario, "italic" | "upright" | "stale-cell" | "late-source");
                let body_format = font || slant || underline || size || strike || color;
                let bytes = if initial_struck { &strike_bytes[index] }
                    else if initial_underlined { &underline_bytes[index] }
                    else if !initial_italic { &upright_bytes[index] }
                    else if initial_bold { &bold_bytes[index] } else { &regular_bytes[index] };
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let before = {
                    let mut preview = state.preview.borrow_mut();
                    let selected = if scenario == "mixed-shape" { text.as_str() } else { target_text };
                    preview.find_body(selected, crate::find_dialog::FindDirection::Backward).unwrap();
                    let snapshot = preview.text_snapshot().unwrap();
                    assert_eq!(snapshot.caret, if scenario == "mixed-shape" { 0 } else { target.bytes.start });
                    assert_eq!(snapshot.anchor, Some(if scenario == "mixed-shape" { text.len() } else { target.bytes.end }));
                    snapshot.version
                };
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                let invoke = || {
                    let input = match scenario {
                        "input-cancel" => None,
                        "regular" => Some("2"),
                        "italic" => Some("3"),
                        "upright" | "stale-cell" | "late-source" => Some("4"),
                        "font" => Some("F1"),
                        "underline-on" => Some("5"),
                        "underline-off" => Some("6"),
                        "size" | "locked" => Some(size_input.as_str()),
                        "invalid-size" => Some("S201"),
                        "strike-on" => Some("7"),
                        "strike-off" => Some("8"),
                        "color" => Some(color_input.as_str()),
                        "invalid-color" => Some("#1234ZZ"),
                        _ => Some("1"),
                    };
                    super::super::super::window_tabs_test::drive_single_line_dialog(
                        &window, MenuCommand::ModelBodyWeight, "선택 본문 글자 서식", input, font.then_some(arm_font_picker as fn(HWND)));
                };
                if matches!(scenario, "input-cancel" | "mixed-shape" | "invalid-size" | "invalid-color") {
                    invoke();
                    assert!(state.model_session.test_worker().is_none());
                    assert_eq!(version(), before);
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
                    "type":"function_call","status":"completed","call_id":"body_weight",
                    "name":if body_format { "set_body_selection_format" } else { "set_body_selection_weight" },
                    "arguments":if scenario == "forged" { "{\"slot\":0,\"weight\":true}" } else { "{\"slot\":0}" },
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], if body_format { OpenAiResponses::BODY_FORMAT_PROMPT } else { OpenAiResponses::BODY_WEIGHT_PROMPT });
                assert!(!payload.to_string().contains(&font_name));
                assert!(!payload.to_string().contains(&color_input));
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert!(!payload.to_string().contains("한🙂"));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-tab" { assert!(state.create_document_tab(owner, None)); }
                if scenario == "stale-selection" {
                    state.preview.borrow_mut().move_horizontal(Left, false);
                }
                if scenario == "stale-cell" {
                    let mut preview = state.preview.borrow_mut();
                    preview.select_simple_cell_text_for_test(jueony_editor_native::CellTextPosition { paragraph: cell, byte: 0 }, 0);
                    assert!(preview.cell_has_focus());
                }
                if scenario == "stale-source" { std::fs::write(&path, b"external change").unwrap(); }
                let rejected = matches!(scenario, "stale-tab" | "stale-selection" | "stale-source" | "stale-cell" | "forged");
                let approved = matches!(scenario, "bold" | "regular" | "italic" | "upright" | "font" | "late-source" | "underline-on" | "underline-off" | "size" | "locked" | "strike-on" | "strike-off" | "color");
                REVIEW_ACTION.set(Some((approved, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
                assert_eq!(REVIEW_ACTION.take().is_some(), rejected);
                if !rejected {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    if font {
                        assert!(old.contains(&format!("ID {}", fonts[0])));
                        assert!(new.contains(&font_name));
                    } else if underline {
                        assert!(old.ends_with(if initial_underlined { "단일 밑줄" } else { "밑줄 없음" }));
                        assert!(new.ends_with(if initial_underlined { "밑줄 없음" } else { "단일 밑줄" }));
                    } else if strike {
                        assert!(old.ends_with(if initial_struck { "단일 취소선" } else { "취소선 없음" }));
                        assert!(new.ends_with(if initial_struck { "취소선 없음" } else { "단일 취소선" }));
                    } else if color {
                        assert!(new.ends_with(&color_input));
                    } else if size {
                        assert!(old.ends_with(&format!("{}.{:02} pt", old_size / 100, old_size % 100)));
                        assert!(new.ends_with(&format!("{new_points}.00 pt")));
                    } else if slant {
                        assert!(old.ends_with(if initial_italic { "기울임" } else { "일반 기울기" }));
                        assert!(new.ends_with(if initial_italic { "일반 기울기" } else { "기울임" }));
                    } else {
                        assert!(old.ends_with(if initial_bold { "굵게" } else { "일반 굵기" }));
                        assert!(new.ends_with(if initial_bold { "일반 굵기" } else { "굵게" }));
                    }
                }
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, approved);
                if scenario == "late-source" {
                    std::fs::write(&path, b"external change").unwrap();
                    unsafe { DispatchMessageW(&message); }
                    assert_eq!(version(), before);
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if scenario == "locked" {
                    state.file_prompt.set(true);
                    unsafe { DispatchMessageW(&message); }
                    state.file_prompt.set(false);
                    assert_eq!(version(), before);
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if approved {
                    unsafe { DispatchMessageW(&message); DispatchMessageW(&message); }
                    {
                        let preview = state.preview.borrow();
                        let snapshot = preview.text_snapshot().unwrap();
                        assert_eq!(snapshot.version.revision, before.revision + 1);
                        assert_eq!(snapshot.caret, target.bytes.start);
                        assert_eq!(snapshot.anchor, Some(target.bytes.end));
                    }
                    for (phase, changed) in [("edited", true), ("undone", false)] {
                        if !changed { menu(owner, MenuCommand::Undo); }
                        let output = scratch.path().join(format!("{scenario}-{phase}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let mut opened = jueony_editor_native::open();
                        let saved = opened.open_file(output).unwrap();
                        assert_eq!(opened.paragraph(saved, BODY), Ok(text.as_str()));
                        assert_eq!(opened.paragraph(saved, Paragraph { index: 1, ..BODY }), Ok("이웃"));
                        for (paragraph, style) in [BODY, Paragraph { index: 1, ..BODY }].into_iter().zip(original_styles) {
                            assert_eq!(opened.paragraph_style(saved, paragraph), Ok(style));
                        }
                        for (language, catalog) in font_catalogs.iter().enumerate() {
                            assert_eq!(opened.font_declarations(saved, language).as_ref(), Ok(catalog));
                        }
                        for (byte, _) in text.char_indices() {
                            let selected = target.bytes.contains(&byte);
                            let format = opened.body_character_format_at(saved, at(byte)).unwrap();
                            let bold = selected && (initial_bold != (changed && !body_format));
                            let italic = selected && (initial_italic != (changed && slant));
                            assert_eq!(format.weight, if bold { FontWeight::Bold } else { FontWeight::Regular });
                            assert_eq!(format.slant, if italic { FontSlant::Italic } else { FontSlant::Upright });
                            let mut expected_fonts = fonts;
                            if selected && changed && font { expected_fonts[0] = font_id; }
                            assert_eq!(opened.body_font_ids_at(saved, at(byte)), Ok(expected_fonts));
                            assert_eq!(opened.body_font_size_at(saved, at(byte)), Ok(if selected && changed && size { new_size } else { old_size }));
                            assert_eq!(opened.body_strike_at(saved, at(byte)), Ok(Some(selected && (initial_struck != (changed && strike)))));
                            assert_eq!(opened.body_text_color_at(saved, at(byte)), Ok(if selected && changed && color { [red, green, blue, 0] } else { old_color }));
                            let underlined = byte == 0 || (selected && (initial_underlined != (changed && underline)));
                            assert_eq!(opened.body_underline_at(saved, at(byte)), Ok(if underlined { BodyUnderline::Single } else { BodyUnderline::Off }));
                        }
                        assert_eq!(opened.body_underline_at(saved, at(0)), Ok(BodyUnderline::Single));
                    }
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if scenario != "stale-tab" {
                    assert_eq!(version(), before);
                }
                if matches!(scenario, "stale-source" | "late-source") {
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
