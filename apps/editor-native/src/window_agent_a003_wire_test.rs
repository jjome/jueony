use super::*;
use crate::{model_dialog::chat_model_win32_test::decline_network_review, selection::Direction};
use jueony_editor_native::{CharacterFormat, FontSlant, FontWeight, FormatBodyText, TextPosition};
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{GetMenu, GetMenuState, MF_BYCOMMAND};

#[test]
fn native_openai_a003_variable_length_menu() {
    on_test_desktop("OpenAiA003Wire", |_| {
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        const MODEL: &str = "synthetic-openai";
        let provider = ProviderId::OpenAiResponses;
        state.last_provider.set(provider);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: "synthetic-openai".into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "ABC한🧩DE",
        }).unwrap();
        const BODY: Paragraph = Paragraph { section: 0, index: 0 };
        const ORIGINAL: &str = "ABC한🧩DE";
        let version = editor.set_body_character_format(FormatBodyText {
            version,
            range: TextRange { paragraph: BODY, bytes: 1..ORIGINAL.len() - 1 },
            format: CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) },
        }).unwrap();
        let at = |byte| TextPosition { paragraph: BODY, byte };
        let plain = editor.body_character_format_at(version, at(0)).unwrap();
        let bold = editor.body_character_format_at(version, at(1)).unwrap();
        assert_ne!(plain, bold);
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(version, format).unwrap();
            for (scenario, prefix, selected, replacement, review) in [
                ("send-cancel", "ABC", "한🧩", "나", None),
                ("decline", "ABC", "한🧩", "나", Some(false)),
                ("boundary", "A", "BC한🧩", "나", None),
                ("shrink", "ABC", "한🧩", "나", Some(true)),
                ("grow", "ABC", "한🧩", "나🧪라", Some(true)),
            ] {
                let input = scratch.path().join(format!("{scenario}.{extension}"));
                std::fs::write(&input, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                let original_version = {
                    let mut preview = state.preview.borrow_mut();
                    for _ in ORIGINAL.chars() { preview.move_horizontal(Direction::Left, false); }
                    for _ in prefix.chars() { preview.move_horizontal(Direction::Right, false); }
                    for _ in selected.chars() { preview.move_horizontal(Direction::Right, true); }
                    let snapshot = preview.text_snapshot().unwrap();
                    assert_eq!(snapshot.text, ORIGINAL);
                    assert_eq!((snapshot.anchor, snapshot.caret), (Some(prefix.len()), prefix.len() + selected.len()));
                    snapshot.version
                };
                let command = MenuCommand::ModelRewrite;
                let main_menu = unsafe { GetMenu(owner) };
                let menu_state = unsafe {
                    GetMenuState(main_menu, command as u32, MF_BYCOMMAND)
                };
                assert_ne!(menu_state, u32::MAX, "missing regular AI rewrite menu");
                let invoke = || menu(owner, command);
                let mut message = MSG::default();
                if scenario == "send-cancel" {
                    let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    server.set_nonblocking(true).unwrap();
                    let port = server.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    decline_network_review(owner, provider, MODEL, invoke);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(server.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                } else {
                    let output = [json!({
                        "type":"function_call","call_id":"call_a003","name":REPLACE_BODY_TOOL,"status":"completed",
                        "arguments":json!({"slot":0,"replacement":replacement}).to_string()
                    })];
                    let response = serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap();
                    let (port, observed, server) = openai_server(response, false);
                    OPENAI_WIRE.set(Some(port));
                    with_review_driver(owner, provider, Some(MODEL), None, None, invoke);
                    assert!(state.model_session.has_request());
                    assert_eq!(state.preview.borrow().notice(),
                        Some("OpenAI 응답을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다."));
                    let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
                    assert_eq!(request["model"], "synthetic-openai");
                    let sent_prompt = request["input"].as_str().unwrap();
                    assert!(sent_prompt.ends_with(selected), "{scenario}: transmitted prompt {sent_prompt:?}");
                    assert_eq!(request["tools"].as_array().unwrap().len(), 1);
                    assert_eq!(request["tool_choice"], json!({"type":"function","name":REPLACE_BODY_TOOL}));
                    wait_for_worker(state);
                    server.join().unwrap();
                    let current_request = state.model_session.test_worker().unwrap().id;
                    // Close an unexpected review at the protected boundary, then fail below.
                    let timer = {
                        REVIEW_ACTION.set(Some((review.unwrap_or(false), Instant::now() + Duration::from_secs(5))));
                        let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                        assert_ne!(timer, 0);
                        timer
                    };
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(current_request)), None); }
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert_eq!(REVIEW_ACTION.take().is_none(), review.is_some());
                    let expected_notice = match scenario {
                        "boundary" => Some("이 본문 위치는 제안한 편집을 지원하지 않습니다."),
                        "decline" => Some("AI 제안 적용을 취소했습니다."),
                        _ => None,
                    };
                    if let Some(notice) = expected_notice {
                        assert_eq!(state.preview.borrow().notice(), Some(notice), "{format:?} {scenario}");
                    }
                }
                assert!(!state.model_session.has_request());
                let current = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
                assert_eq!(current(), ORIGINAL);
                {
                    let preview = state.preview.borrow();
                    let snapshot = preview.text_snapshot().unwrap();
                    assert_eq!(snapshot.version, original_version);
                    assert_eq!((snapshot.anchor, snapshot.caret), (Some(prefix.len()), prefix.len() + selected.len()));
                }
                let queued = unsafe {
                    PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                }.as_bool();
                assert_eq!(queued, review == Some(true), "{scenario}");
                if queued {
                    unsafe { DispatchMessageW(&message); }
                    let expected = format!("{prefix}{replacement}DE");
                    assert_eq!(current(), expected);
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().version.revision, original_version.revision + 1);
                    let copy = scratch.path().join(format!("{scenario}-copy.{extension}"));
                    state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                    let mut reopened = jueony_editor_native::open();
                    let saved = reopened.open_file(copy).unwrap();
                    assert_eq!(reopened.paragraph(saved, BODY).unwrap(), expected);
                    for (byte, _) in expected.char_indices() {
                        let shape = if byte == 0 || byte == expected.len() - 1 { plain } else { bold };
                        assert_eq!(reopened.body_character_format_at(saved, at(byte)).unwrap(), shape);
                    }
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(current(), ORIGINAL);
                }
                let last_version = state.preview.borrow().text_snapshot().unwrap().version;
                menu(owner, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(last_version), "{scenario}: unexpected Undo entry");
                assert_eq!(std::fs::read(input).unwrap(), original);
                println!("{format:?} {scenario}: verified");
            }
        }
        FIXTURE.take();
    });
}
