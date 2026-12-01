use super::*;
use super::window_claude_agent_test::{serve_wire, serve_wire_status};
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::HyperClovaChatCompletions;
use serde_json::json;
use std::net::{Ipv4Addr, TcpListener};

#[test]
#[ignore = "requires Windows loopback and permission to create an inactive desktop"]
fn native_hyperclova_rewrite_winhttp_integration() {
    on_test_desktop("HyperClovaRewriteWinHttp", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let provider = ProviderId::HyperClovaChatCompletions;
        let model = "HCX-005";
        for other in ["HCX-007", "HCX-DASH-002"] {
            let selection = ModelSelection::hyperclova(other.into()).unwrap();
            assert!(!HyperClovaChatCompletions::supports_body_tools(&selection));
        }
        const PATH: &str = "POST /v3/chat-completions/HCX-005 HTTP/1.1";
        state.last_provider.set(provider);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-loopback-only".into()).unwrap()),
        });
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "ABCD",
        }).unwrap();
        let original = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let plain_input = scratch.path().join("hyperclova-plain.hwpx");
        std::fs::write(&plain_input, &original).unwrap();
        state.open_document_path(owner, plain_input);
        select_fixture_body(state);

        for (plain_model, path, options) in [
            ("HCX-007", "POST /v3/chat-completions/HCX-007 HTTP/1.1",
                json!({"maxCompletionTokens":2048,"thinking":{"effort":"none"}})),
            ("HCX-DASH-002", "POST /v3/chat-completions/HCX-DASH-002 HTTP/1.1", json!({"maxTokens":2048})),
            (model, PATH, json!({"maxTokens":2048})),
        ] {
            state.model_preferences.borrow_mut()[0].model = plain_model.to_owned();
            let (port, observed, server) = serve_wire(path, json!({
                "status":{"code":"20000"},"result":{"finishReason":"stop","message":{"role":"assistant","content":"합성 일반 응답"}},
            }));
            HYPERCLOVA_PORT.set(Some(port));
            with_review_driver(owner, provider, Some(plain_model), None, None, || menu(owner, MenuCommand::ModelPrompt));
            let payload = observed.recv_timeout(Duration::from_secs(3)).unwrap();
            server.join().unwrap();
            let mut expected = json!({
                "messages":[{"role":"user","content":"합성 질문"}],"includeAiFilters":true,
            });
            expected.as_object_mut().unwrap().extend(options.as_object().unwrap().clone());
            assert_eq!(payload, expected, "{plain_model}");
            let (id, worker) = state.model_session.take_test_worker().unwrap();
            unsafe { let _ = KillTimer(Some(owner), id); }
            let ModelOutput::Text(output) = worker.finish().unwrap().unwrap() else { panic!("expected ordinary text") };
            assert_eq!(output.selection.name(), plain_model);
            assert_eq!(output.text, "합성 일반 응답");
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "ABCD");
        }

        let unapproved = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        unapproved.set_nonblocking(true).unwrap();
        HYPERCLOVA_PORT.set(Some(unapproved.local_addr().unwrap().port()));
        decline_network_review(owner, provider, model, || menu(owner, MenuCommand::ModelRewrite));
        assert!(!state.model_session.has_request());
        assert!(HYPERCLOVA_PORT.take().is_some());
        assert!(matches!(unapproved.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "ABCD");

        let redirected = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        redirected.set_nonblocking(true).unwrap();
        let redirect_port = redirected.local_addr().unwrap().port();
        let tool = |id, name, slot| json!({
            "id":id,"type":"function","function":{"name":name,
                "arguments":{"slot":slot,"replacement":"HyperClova 합성 교체"}}
        });

        for (scenario, finish, slot, review) in [
            ("decline", "tool_calls", 0, Some(false)),
            ("redirect", "tool_calls", 0, None),
            ("multiple", "tool_calls", 0, None),
            ("mixed", "tool_calls", 0, None),
            ("incomplete", "length", 0, None),
            ("wrong-slot", "tool_calls", 1, None),
            ("filtered", "tool_calls", 0, None),
            ("cancel", "tool_calls", 0, Some(true)),
            ("stale", "tool_calls", 0, Some(true)),
            ("apply", "tool_calls", 0, Some(true)),
        ] {
            let input = scratch.path().join(format!("hyperclova-{scenario}.hwpx"));
            std::fs::write(&input, &original).unwrap();
            state.open_document_path(owner, input.clone());
            select_fixture_body(state);
            let original_version = {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!(snapshot.text, "ABCD", "{scenario}");
                assert_eq!((snapshot.anchor, snapshot.caret), (Some(0), 4), "{scenario}: selection before send");
                snapshot.version
            };
            let mut calls = vec![tool("call_local", REPLACE_BODY_TOOL, slot)];
            match scenario {
                "multiple" => calls.push(tool("call_second", REPLACE_BODY_TOOL, 0)),
                "mixed" => calls.push(tool("call_second", "delete_document", 0)),
                _ => {}
            }
            let response = json!({
                "status":{"code":"20000"},"result":{"finishReason":finish,"aiFilter":[{"result":"OK","score":if scenario == "filtered" { "0" } else { "1" }}],
                    "message":{"role":"assistant","toolCalls":calls}}
            });
            let (port, observed, server) = if scenario == "redirect" {
                serve_wire_status(PATH, "302 Found",
                    format!("Location: http://127.0.0.1:{redirect_port}/unapproved\r\n"), response)
            } else {
                serve_wire(PATH, response)
            };
            HYPERCLOVA_PORT.set(Some(port));
            let reviewed = std::rc::Rc::new(RefCell::new(None));
            let capture = std::rc::Rc::clone(&reviewed);
            with_review_driver(owner, provider, Some(model), None, Some(Box::new(move || {
                let popup = owned_popup(owner).unwrap();
                let mut text = [0u16; 512];
                let len = unsafe { GetDlgItemTextW(popup, 106, &mut text) } as usize;
                let prompt = String::from_utf16(&text[..len]).unwrap().replace("\r\n", "\n");
                assert!(prompt.contains("replace_body_text 도구가 제공되면 슬롯 0에 제안"));
                assert!(prompt.contains("도구가 없으면 일반 텍스트로 답해 주세요."));
                capture.replace(Some(prompt));
            })), || menu(owner, MenuCommand::ModelRewrite));
            let payload = observed.recv_timeout(Duration::from_secs(3)).unwrap();
            server.join().unwrap();
            let prompt = payload["messages"][0]["content"].as_str().unwrap();
            let normalized = prompt.replace("\r\n", "\n");
            assert_eq!(reviewed.borrow().as_deref(), Some(normalized.as_str()), "{scenario}");
            assert_eq!(normalized.split_once("\n\n").map(|(_, selected)| selected), Some("ABCD"), "{scenario}: {prompt:?}");
            assert_eq!(payload["maxTokens"], 2048);
            assert!(payload.get("includeAiFilters").is_none());
            assert!(payload.get("thinking").is_none());
            assert_eq!(payload["tools"][0]["type"], "function");
            assert_eq!(payload["tools"][0]["function"]["parameters"], json!({
                "type":"object","properties":{"slot":{"type":"integer","enum":[0]},"replacement":{"type":"string"}},
                "required":["slot","replacement"],"additionalProperties":false,
            }));
            assert_eq!(payload["toolChoice"], json!({"type":"function","function":{"name":REPLACE_BODY_TOOL}}));
            wait_for_worker(state);
            let cancellation = state.model_session.test_worker().unwrap().cancellation;
            let timer = review.map(|accept| {
                REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                assert_ne!(timer, 0);
                timer
            });
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(state.model_session.test_worker().unwrap().id)), None); }
            if scenario == "redirect" {
                assert!(matches!(redirected.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                assert!(state.preview.borrow().notice().is_some_and(|notice| notice.contains("HTTP 302")));
            }
            if let Some(timer) = timer {
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(REVIEW_ACTION.take().is_none());
            }
            let text = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
            assert_eq!(text(), "ABCD");
            assert!(state.preview.borrow().is_current_version(original_version));
            let mut message = MSG::default();
            let queued = unsafe {
                PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
            }.as_bool();
            assert_eq!(queued, review == Some(true), "{scenario}");
            if queued {
                if scenario == "cancel" {
                    cancellation.cancel();
                }
                if scenario == "stale" {
                    unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))); }
                }
                unsafe { DispatchMessageW(&message); }
                assert_eq!(text(), match scenario { "apply" => "HyperClova 합성 교체", "stale" => "X", _ => "ABCD" });
                if matches!(scenario, "apply" | "stale") {
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(text(), "ABCD");
                }
            } else {
                menu(owner, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(original_version), "{scenario}: unexpected Undo step");
            }
            assert_eq!(std::fs::read(input).unwrap(), original);
        }
        FIXTURE.take();
    });
}
