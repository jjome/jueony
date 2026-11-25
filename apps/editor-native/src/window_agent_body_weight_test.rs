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

        for (index, ext) in ["hwp", "hwpx"].into_iter().enumerate() {
            for scenario in ["deny-send", "input-cancel", "mixed-shape", "decline", "stale-tab", "stale-selection", "stale-source", "forged", "bold", "regular", "italic", "upright", "font", "stale-cell", "late-source"] {
                let initial_bold = matches!(scenario, "regular" | "italic" | "upright" | "font");
                let initial_italic = scenario != "italic";
                let font = scenario == "font";
                let slant = matches!(scenario, "italic" | "upright" | "stale-cell" | "late-source");
                let bytes = if !initial_italic { &upright_bytes[index] }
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
                        _ => Some("1"),
                    };
                    super::super::super::window_tabs_test::drive_single_line_dialog(
                        &window, MenuCommand::ModelBodyWeight, "선택 본문 글자 서식", input, font.then_some(arm_font_picker as fn(HWND)));
                };
                if matches!(scenario, "input-cancel" | "mixed-shape") {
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
                    "name":if font || slant { "set_body_selection_format" } else { "set_body_selection_weight" },
                    "arguments":if scenario == "forged" { "{\"slot\":0,\"weight\":true}" } else { "{\"slot\":0}" },
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], if font || slant { OpenAiResponses::BODY_FORMAT_PROMPT } else { OpenAiResponses::BODY_WEIGHT_PROMPT });
                assert!(!payload.to_string().contains(&font_name));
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
                let approved = matches!(scenario, "bold" | "regular" | "italic" | "upright" | "font" | "late-source");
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
                        for (byte, _) in text.char_indices() {
                            let selected = target.bytes.contains(&byte);
                            let format = opened.body_character_format_at(saved, at(byte)).unwrap();
                            let bold = selected && (initial_bold != (changed && !slant && !font));
                            let italic = selected && (initial_italic != (changed && slant));
                            assert_eq!(format.weight, if bold { FontWeight::Bold } else { FontWeight::Regular });
                            assert_eq!(format.slant, if italic { FontSlant::Italic } else { FontSlant::Upright });
                            let mut expected_fonts = fonts;
                            if selected && changed && font { expected_fonts[0] = font_id; }
                            assert_eq!(opened.body_font_ids_at(saved, at(byte)), Ok(expected_fonts));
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
