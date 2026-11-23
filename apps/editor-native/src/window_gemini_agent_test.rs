use super::*;
use super::window_claude_agent_test::serve_wire;
use serde_json::json;

#[test]
#[ignore = "requires Windows loopback and permission to create an inactive desktop"]
fn native_gemini_rewrite_winhttp_integration() {
    on_test_desktop("GeminiRewriteWinHttp", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let provider = ProviderId::GeminiGenerateContent;
        let model = "gemini-synthetic-wire";
        const PATH: &str = "POST /v1beta/models/gemini-synthetic-wire:generateContent HTTP/1.1";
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
        let plain_input = scratch.path().join("gemini-plain.hwpx");
        std::fs::write(&plain_input, &original).unwrap();
        state.open_document_path(owner, plain_input);
        for _ in 0..4 {
            window_tabs_test::shortcut(state, owner, VK_RIGHT.0, false, true);
        }

        let (port, observed, server) = serve_wire(PATH, json!({
            "candidates":[{"finishReason":"STOP","content":{"role":"model","parts":[{"text":"합성 일반 응답"}]}}],
        }));
        GEMINI_PORT.set(Some(port));
        with_review_driver(owner, provider, Some(model), None, None, || menu(owner, MenuCommand::ModelPrompt));
        let payload = observed.recv_timeout(Duration::from_secs(3)).unwrap();
        server.join().unwrap();
        assert_eq!(payload, json!({
            "contents":[{"role":"user","parts":[{"text":"합성 질문"}]}],
            "generationConfig":{"candidateCount":1,"maxOutputTokens":2048},
        }));
        let pending = state.model_job.borrow_mut().take().unwrap();
        unsafe { let _ = KillTimer(Some(owner), MODEL_TIMER); }
        let ModelOutput::Text(output) = pending.worker.finish().unwrap().unwrap() else { panic!("expected ordinary text") };
        assert_eq!(output.text, "합성 일반 응답");
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "ABCD");

        for (scenario, finish, slot, review) in [
            ("decline", "STOP", 0, Some(false)),
            ("incomplete", "MAX_TOKENS", 0, None),
            ("wrong-slot", "STOP", 1, None),
            ("cancel", "STOP", 0, Some(true)),
            ("stale", "STOP", 0, Some(true)),
            ("apply", "STOP", 0, Some(true)),
        ] {
            let input = scratch.path().join(format!("gemini-{scenario}.hwpx"));
            std::fs::write(&input, &original).unwrap();
            state.open_document_path(owner, input.clone());
            for _ in 0..4 {
                window_tabs_test::shortcut(state, owner, VK_RIGHT.0, false, true);
            }
            {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!(snapshot.text, "ABCD", "{scenario}");
                assert_eq!((snapshot.anchor, snapshot.caret), (Some(0), 4), "{scenario}: selection before send");
            }
            let (port, observed, server) = serve_wire(PATH, json!({
                "candidates":[{"finishReason":finish,"content":{"role":"model","parts":[
                    {"functionCall":{"name":REPLACE_BODY_TOOL,"args":{"slot":slot,"replacement":"Gemini 합성 교체"}}}
                ]}}]
            }));
            GEMINI_PORT.set(Some(port));
            with_review_driver(owner, provider, Some(model), None, None, || menu(owner, MenuCommand::ModelRewrite));
            let payload = observed.recv_timeout(Duration::from_secs(3)).unwrap();
            server.join().unwrap();
            let prompt = payload["contents"][0]["parts"][0]["text"].as_str().unwrap();
            let normalized = prompt.replace("\r\n", "\n");
            assert_eq!(normalized.split_once("\n\n").map(|(_, selected)| selected), Some("ABCD"), "{scenario}: {prompt:?}");
            assert_eq!(payload["tools"][0]["functionDeclarations"], json!([{
                "name":REPLACE_BODY_TOOL,
                "description":"Propose replacement text for the user-selected body range. Local approval is required.",
                "parametersJsonSchema":{
                    "type":"object",
                    "properties":{"slot":{"type":"integer","minimum":0,"maximum":0},"replacement":{"type":"string"}},
                    "required":["slot","replacement"], "additionalProperties":false,
                },
            }]));
            assert_eq!(payload["toolConfig"], json!({
                "functionCallingConfig":{"mode":"ANY","allowedFunctionNames":[REPLACE_BODY_TOOL]}
            }));
            wait_for_worker(state);
            let cancellation = state.model_job.borrow().as_ref().unwrap().worker.cancellation();
            let timer = review.map(|accept| {
                REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                assert_ne!(timer, 0);
                timer
            });
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(MODEL_TIMER)), None); }
            if let Some(timer) = timer {
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(REVIEW_ACTION.take().is_none());
            }
            let text = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
            assert_eq!(text(), "ABCD");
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
                assert_eq!(text(), match scenario { "apply" => "Gemini 합성 교체", "stale" => "X", _ => "ABCD" });
                if matches!(scenario, "apply" | "stale") {
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(text(), "ABCD");
                }
            }
            assert_eq!(std::fs::read(input).unwrap(), original);
        }
        FIXTURE.take();
    });
}
