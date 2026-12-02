use super::*;
use super::window_claude_agent_test::serve_wire_bytes;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use serde_json::json;
use sha2::{Digest, Sha256};

#[test]
#[ignore = "requires Windows loopback and permission to create an inactive desktop"]
fn native_structured_errors_preserve_document_and_approved_chat() {
    on_test_desktop("StructuredErrors", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 오류 검토".into() }).unwrap()
        else { panic!("workspace") };
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "ABCD",
        }).unwrap();
        let original = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let file = scratch.path().join("provider-errors.hwpx");
        std::fs::write(&file, &original).unwrap();
        state.open_document_path(owner, file.clone());
        select_fixture_body(state);
        let snapshot = || {
            let preview = state.preview.borrow();
            let body = preview.text_snapshot().unwrap();
            (body.version, body.text.to_owned(), body.anchor, body.caret)
        };
        let initial = snapshot();
        assert_eq!((&*initial.1, initial.2, initial.3), ("ABCD", Some(0), 4));

        let args = json!({"slot":0,"replacement":"오류 응답에 섞인 교체안"});
        let providers = [
            (ProviderId::OpenAiResponses, "openai-synthetic", "POST /v1/responses HTTP/1.1",
                json!({"status":"completed","output":[{"type":"function_call","status":"completed",
                    "call_id":"synthetic","name":REPLACE_BODY_TOOL,"arguments":args.to_string()}]}), &OPENAI_WIRE),
            (ProviderId::AnthropicMessages, "claude-synthetic", "POST /v1/messages HTTP/1.1",
                json!({"type":"message","role":"assistant","stop_reason":"tool_use","content":[
                    {"type":"tool_use","id":"synthetic","name":REPLACE_BODY_TOOL,"input":args}]}), &CLAUDE_PORT),
            (ProviderId::GeminiGenerateContent, "gemini-synthetic", "POST /v1beta/models/gemini-synthetic:generateContent HTTP/1.1",
                json!({"candidates":[{"finishReason":"STOP","content":{"role":"model","parts":[
                    {"functionCall":{"name":REPLACE_BODY_TOOL,"args":args}}]}}]}), &GEMINI_PORT),
            (ProviderId::HyperClovaChatCompletions, "HCX-005", "POST /v3/chat-completions/HCX-005 HTTP/1.1",
                json!({"status":{"code":"20000"},"result":{"finishReason":"tool_calls","message":{"role":"assistant",
                    "toolCalls":[{"type":"function","id":"synthetic","function":{"name":REPLACE_BODY_TOOL,"arguments":args}}]}}}),
                &HYPERCLOVA_PORT),
        ];
        for (provider, model, path, response, fixture_port) in providers {
            let selection = crate::model_job::select_model(provider, model.into()).unwrap();
            store.refresh().unwrap();
            store.set_chat_model(workspace, thread, store.state().revision(), Some(selection.clone())).unwrap();
            state.model_preferences.borrow_mut().push(ModelPreferences {
                provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
            });
            let declined = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            declined.set_nonblocking(true).unwrap();
            let declined_port = declined.local_addr().unwrap().port();
            fixture_port.set(Some(declined_port));
            let before_review = store.state().revision();
            decline_network_review(owner, provider, model, || menu(owner, MenuCommand::ModelRewrite));
            assert!(!state.model_session.has_request());
            assert!(!state.model_session.has_review());
            assert_eq!(fixture_port.take(), Some(declined_port));
            assert!(matches!(declined.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
            store.refresh().unwrap();
            assert_eq!(store.state().revision(), before_review, "{provider:?}: declined send changed chat");
            assert_eq!(snapshot(), initial, "{provider:?}: declined send changed document");
            let completed = serde_json::to_vec(&response).unwrap();
            let mut cases = vec![
                ("valid", "200 OK", "application/json; charset=utf-8", completed.clone(), None),
                ("media", "200 OK", "text/html", completed.clone(), Some(ModelFailure::InvalidResponse)),
                ("http", "503 Unavailable", "application/json", completed.clone(), Some(ModelFailure::HttpStatus(503))),
                ("json", "200 OK", "application/json", completed[..completed.len() / 2].to_vec(), Some(ModelFailure::InvalidResponse)),
            ];
            if provider == ProviderId::HyperClovaChatCompletions {
                cases.push(("provider", "200 OK", "application/json",
                    br#"{"status":{"code":"40300","message":"synthetic-private-provider-detail"}}"#.to_vec(),
                    Some(ModelFailure::Authentication)));
            }
            // Task 10 covers the separate OpenAI response-size regression.
            if provider != ProviderId::OpenAiResponses {
                let mut oversized = completed;
                oversized.resize(2 * 1024 * 1024 + 1, b' ');
                cases.push(("size", "200 OK", "application/json", oversized, Some(ModelFailure::ResponseTooLarge)));
            }
            for (case, status, media, bytes, failure) in cases {
                let id_header = match provider {
                    ProviderId::OpenAiResponses => "x-request-id",
                    ProviderId::AnthropicMessages => "request-id",
                    ProviderId::GeminiGenerateContent => "x-goog-request-id",
                    ProviderId::HyperClovaChatCompletions => "x-ncp-clovastudio-request-id",
                    _ => unreachable!(),
                };
                let raw = format!("sk-synthetic-private-{model}-{case}");
                let headers = match case {
                    "size" => String::new(),
                    "media" => format!("{id_header}: private free text\r\n"),
                    _ => format!("{id_header}: {raw}\r\n"),
                };
                let (port, observed, server) = serve_wire_bytes(path, status, media, headers, bytes);
                fixture_port.set(Some(port));
                with_review_driver(owner, provider, Some(model), None, None, || menu(owner, MenuCommand::ModelRewrite));
                let request = observed.recv_timeout(Duration::from_secs(3)).unwrap();
                assert!(request.get("tools").and_then(serde_json::Value::as_array).is_some_and(|tools| tools.len() == 1));
                store.refresh().unwrap();
                let approved_revision = store.state().revision();
                let deadline = Instant::now() + Duration::from_secs(15);
                while !state.model_session.test_worker().unwrap().finished {
                    assert!(Instant::now() < deadline, "{provider:?}/{case}: response did not finish");
                    std::thread::sleep(Duration::from_millis(10));
                }
                server.join().unwrap();
                REVIEW_ACTION.set(Some((false, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                assert_ne!(timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(state.model_session.test_worker().unwrap().id)), None); }
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert_eq!(REVIEW_ACTION.take().is_none(), failure.is_none(), "{provider:?}/{case}: review visibility");
                let notice = match failure {
                    None => "AI 제안 적용을 취소했습니다.".to_owned(),
                    Some(error) if matches!(case, "http" | "json" | "provider") => {
                        let expected = format!("{error}\r\n요청 지문 (SHA-256) {:x}", Sha256::digest(raw.as_bytes()));
                        assert_eq!(state.current_provider_failure().as_deref(), Some(expected.as_str()));
                        format!("{error} AI 메뉴에서 요청 오류 상세 보기를 여세요.")
                    }
                    Some(error) => error.to_string(),
                };
                assert_eq!(state.preview.borrow().notice(), Some(notice.as_str()), "{provider:?}/{case}");
                assert!(!state.model_session.has_review());
                let mut message = MSG::default();
                assert!(!unsafe {
                    PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                }.as_bool());
                assert_eq!(snapshot(), initial, "{provider:?}/{case}");
                menu(owner, MenuCommand::Undo);
                assert_eq!(snapshot(), initial, "{provider:?}/{case}: unexpected Undo step");
                assert_eq!(std::fs::read(&file).unwrap(), original);
                store.refresh().unwrap();
                let current = store.state();
                assert_eq!(current.revision(), approved_revision);
                assert_eq!(current.active_workspace(), Some(workspace));
                assert_eq!(current.workspace(workspace).unwrap().active_thread(), thread);
                let chat = current.thread(workspace, thread).unwrap();
                assert_eq!(chat.model_settings().unwrap().selection(), &selection);
                assert!(chat.messages().is_empty());
            }
        }
        FIXTURE.take();
    });
}
