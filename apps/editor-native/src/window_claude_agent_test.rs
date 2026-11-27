use super::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener};

#[test]
#[ignore = "requires Windows loopback and permission to create an inactive desktop"]
fn native_claude_word_reference_rejects_tool_reply_and_stale_scope() {
    on_test_desktop("ClaudeWordReferenceScope", |_| {
        super::window_gemini_agent_test::exercise_word_reference_delivery(true);
    });
}

#[test]
#[ignore = "requires Windows loopback and permission to create an inactive desktop"]
fn native_claude_rewrite_winhttp_integration() {
    on_test_desktop("ClaudeRewriteWinHttp", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let provider = ProviderId::AnthropicMessages;
        state.last_provider.set(provider);
        let model = "claude-synthetic-wire";
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-loopback-only".into()).unwrap()),
        });
        let (port, request, server) = serve_wire("POST /v1/messages HTTP/1.1", json!({
            "type": "message", "role": "assistant", "stop_reason": "end_turn",
            "content": [{"type": "text", "text": "Claude 일반 합성 응답"}]
        }));
        CLAUDE_PORT.set(Some(port));
        with_review_driver(owner, provider, Some(model), None, None, || {
            menu(owner, MenuCommand::ModelClaude);
        });
        let payload = request.recv_timeout(Duration::from_secs(3)).unwrap();
        server.join().unwrap();
        assert_eq!(payload["model"], model);
        assert_eq!(payload["messages"], json!([{"role":"user","content":"합성 질문"}]));
        assert!(payload.get("tools").is_none());
        let (id, worker) = state.model_session.take_test_worker().unwrap();
        unsafe { let _ = KillTimer(Some(owner), id); }
        let ModelOutput::Text(outcome) = worker.finish().unwrap().unwrap()
        else { panic!("expected the ordinary Claude text outcome") };
        assert_eq!(outcome.text, "Claude 일반 합성 응답");
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "ABCD",
        }).unwrap();
        let original = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let call = |id: &str, slot: usize| json!({
            "type":"tool_use", "id":id, "name":REPLACE_BODY_TOOL,
            "input":{"slot":slot,"replacement":"Claude 합성 교체"},
        });
        for (scenario, content, review) in [
            ("decline", vec![call("toolu_one", 0)], Some(false)),
            ("wrong-slot", vec![call("toolu_one", 1)], None),
            ("same-slot", vec![call("toolu_one", 0), call("toolu_two", 0)], None),
            ("duplicate", vec![call("toolu_one", 0), call("toolu_one", 0)], None),
            ("cancel", vec![call("toolu_one", 0)], Some(true)),
            ("stale", vec![call("toolu_one", 0)], Some(true)),
            ("apply", vec![call("toolu_one", 0)], Some(true)),
        ] {
            let path = scratch.path().join(format!("claude-{scenario}.hwpx"));
            std::fs::write(&path, &original).unwrap();
            state.open_document_path(owner, path.clone());
            select_fixture_body(state);
            let response = json!({"type":"message", "role":"assistant", "stop_reason":"tool_use", "content":content});
            let (port, request, server) = serve_wire("POST /v1/messages HTTP/1.1", response);
            CLAUDE_PORT.set(Some(port));
            with_review_driver(owner, provider, Some(model), None, None, || {
                menu(owner, MenuCommand::ModelRewrite);
            });
            let payload = request.recv_timeout(Duration::from_secs(3)).unwrap();
            server.join().unwrap();
            assert_eq!(payload["model"], model);
            assert!(payload["messages"][0]["content"].as_str().unwrap().ends_with("ABCD"));
            assert_eq!(payload["messages"][0]["role"], "user");
            assert_eq!(payload["stream"], false);
            let tools = payload["tools"].as_array().unwrap();
            assert_eq!(tools.len(), 1);
            assert_eq!(tools[0]["name"], REPLACE_BODY_TOOL);
            assert_eq!(tools[0]["input_schema"], json!({
                "type":"object", "properties":{"slot":{"type":"integer","enum":[0]},"replacement":{"type":"string"}},
                "required":["slot","replacement"], "additionalProperties":false,
            }));
            assert_eq!(payload["tool_choice"], json!({
                "type":"tool", "name":REPLACE_BODY_TOOL, "disable_parallel_tool_use":true,
            }));
            wait_for_worker(state);
            let cancellation = state.model_session.test_worker().unwrap().cancellation;
            let timer = review.map(|accept| {
                REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                assert_ne!(timer, 0);
                timer
            });
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(state.model_session.test_worker().unwrap().id)), None); }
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
            if !queued {
                assert_eq!(std::fs::read(path).unwrap(), original);
                continue;
            }
            if scenario == "cancel" {
                cancellation.cancel();
            }
            if scenario == "stale" {
                unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))); }
            }
            unsafe { DispatchMessageW(&message); }
            assert_eq!(text(), match scenario { "apply" => "Claude 합성 교체", "stale" => "X", _ => "ABCD" });
            if matches!(scenario, "apply" | "stale") {
                menu(owner, MenuCommand::Undo);
                assert_eq!(text(), "ABCD");
            }
            assert_eq!(std::fs::read(path).unwrap(), original);
        }
        FIXTURE.take();
    });
}

pub(super) fn serve_wire(
    request_line: &'static str, response: Value,
) -> (u16, Receiver<Value>, std::thread::JoinHandle<()>) {
    serve_wire_status(request_line, "200 OK", String::new(), response)
}

pub(super) fn serve_wire_status(
    request_line: &'static str, status: &'static str, headers: String, response: Value,
) -> (u16, Receiver<Value>, std::thread::JoinHandle<()>) {
    serve_wire_bytes(request_line, status, "application/json", headers, serde_json::to_vec(&response).unwrap())
}

pub(super) fn serve_wire_bytes(
    request_line: &'static str, status: &'static str, media: &'static str, headers: String, bytes: Vec<u8>,
) -> (u16, Receiver<Value>, std::thread::JoinHandle<()>) {
    serve_wire_after(request_line, status, media, headers, bytes, || {})
}

pub(super) fn serve_wire_after(
    request_line: &'static str, status: &'static str, media: &'static str, headers: String, bytes: Vec<u8>,
    before_reply: impl FnOnce() + Send + 'static,
) -> (u16, Receiver<Value>, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (send, receive) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let (mut stream, peer) = listener.accept().unwrap();
        assert!(peer.ip().is_loopback());
        stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        stream.set_write_timeout(Some(Duration::from_secs(10))).unwrap();
        let request = {
            let mut reader = BufReader::new(&mut stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert_eq!(line.trim_end(), request_line);
            let mut length = None;
            loop {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                let (name, value) = line.split_once(':').unwrap();
                if name.eq_ignore_ascii_case("content-length") {
                    length = Some(value.trim().parse::<usize>().unwrap());
                }
            }
            let mut bytes = vec![0; length.unwrap()];
            reader.read_exact(&mut bytes).unwrap();
            serde_json::from_slice(&bytes).unwrap()
        };
        send.send(request).unwrap();
        before_reply();
        write!(stream, "HTTP/1.1 {status}\r\n{headers}Content-Type: {media}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).unwrap();
        // A typed HTTP, media, or response-size rejection may close the connection early.
        let _ = stream.write_all(&bytes);
    });
    (port, receive, worker)
}
