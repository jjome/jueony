use super::*;
use super::window_claude_agent_test::{serve_wire, serve_wire_after};
use serde_json::json;
use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;

#[test]
#[ignore = "requires Windows loopback and permission to create an inactive desktop"]
fn native_gemini_word_reference_rejects_late_workspace_and_tool_reply() {
    on_test_desktop("GeminiWordReferenceScope", |_| exercise_word_reference_delivery(false));
}

pub(super) fn exercise_word_reference_delivery(claude: bool) {
    use sha2::{Digest, Sha256};
    const EXCERPT: &str = "예산 & 😀";
    const FOREIGN: &str = "다른 업무의 근거";
    const REPLY: &str = "합성 참고 응답";
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    let scratch = tempfile::tempdir().unwrap();
    let (fallback, unexpected) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
    let (model, path, port_slot) = if claude {
        (ModelSelection::anthropic("claude-word-synthetic".into()).unwrap(), "POST /v1/messages HTTP/1.1", &CLAUDE_PORT)
    } else {
        (ModelSelection::gemini("gemini-word-synthetic".into()).unwrap(),
            "POST /v1beta/models/gemini-word-synthetic:generateContent HTTP/1.1", &GEMINI_PORT)
    };
    let provider = model.provider();
    state.last_provider.set(provider);
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: model.name().into(), key: Arc::new(ApiKey::new("synthetic-loopback-only".into()).unwrap()),
    });

    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let mut make_workspace = |name: &str, xml: &str| {
        let directory = scratch.path().join(name);
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("sample.docx");
        let bytes = word_fixture::package(xml);
        std::fs::write(&path, &bytes).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: name.into() }).unwrap()
        else { panic!("workspace") };
        store.attach_folder(workspace, &directory).unwrap();
        (workspace, path, bytes)
    };
    let (other, foreign_path, foreign_bytes) =
        make_workspace("업무 B", &word_fixture::XML.replace("예산 &amp; 😀", FOREIGN));
    let (workspace, approved_path, approved_bytes) = make_workspace("업무 A", word_fixture::XML);
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    store.set_chat_model(workspace, thread, store.state().revision(), Some(model.clone())).unwrap();
    let document_path = scratch.path().join("unchanged.hwpx");
    let original_document = if claude {
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let body = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "수정하지 않을 합성 문서",
        }).unwrap();
        let bytes = editor.encode_document(body, DocumentFormat::Hwpx).unwrap();
        std::fs::write(&document_path, &bytes).unwrap();
        state.open_document_path(owner, document_path.clone());
        Some(bytes)
    } else { None };
    let version = state.preview.borrow().text_snapshot().unwrap().version;
    let scenario = pdf_driver::Scenario {
        files: 1, hits: 2, selection: 1, expected_rows: &[], verify_stale_query: false, insufficient_status: None,
        needle: EXCERPT, label: "sample.docx", location: "3번째 문단",
        excluded: &["미선택", "다음 줄", "삭제됨"],
    };

    thread_local! {
        static UNEXPECTED_POPUP: Cell<bool> = const { Cell::new(false) };
        static EXPECT_REPLY: Cell<bool> = const { Cell::new(false) };
        static SEEN_REPLY: Cell<bool> = const { Cell::new(false) };
    }
    unsafe extern "system" fn dismiss_unexpected_popup(owner: HWND, _: u32, _: usize, _: u32) {
        if let Some(popup) = owned_popup(owner) {
            if EXPECT_REPLY.get() {
                let mut title = [0; 64];
                let count = unsafe { GetWindowTextW(popup, &mut title) }.max(0) as usize;
                match String::from_utf16_lossy(&title[..count]).as_str() {
                    "Claude 응답" => {
                        let mut text = [0; 64];
                        let count = unsafe { GetDlgItem(Some(popup), 106) }
                            .map_or(0, |field| unsafe { GetWindowTextW(field, &mut text) }.max(0) as usize);
                        SEEN_REPLY.set(String::from_utf16_lossy(&text[..count]) == REPLY);
                        unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None); }
                        return;
                    }
                    "업무 채팅에 저장" if SEEN_REPLY.get() => {
                        unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(IDNO.0 as usize)), None); }
                        return;
                    }
                    _ => {}
                }
            }
            UNEXPECTED_POPUP.set(true);
            let dismiss = if unsafe { GetDlgItem(Some(popup), IDNO.0) }.is_ok() { IDNO } else { IDCANCEL };
            unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(dismiss.0 as usize)), None); }
        }
    }

    for (tool, switch, return_to_approved) in [(false, false, false), (true, false, false),
        (false, true, false), (false, true, true)]
    {
        let normal = !tool && !switch;
        if !claude && normal { continue; }
        let response = if claude {
            let mut content = vec![json!({"type":"text", "text":REPLY})];
            if tool {
                content.push(json!({"type":"tool_use","id":"synthetic","name":REPLACE_BODY_TOOL,
                    "input":{"slot":1,"replacement":"호출 금지"}}));
            }
            json!({"type":"message","role":"assistant","stop_reason":"end_turn","content":content})
        } else {
            let mut parts = vec![json!({"text":REPLY})];
            if tool {
                parts.push(json!({"functionCall":{"name":REPLACE_BODY_TOOL,"args":{"slot":0,"replacement":"호출 금지"}}}));
            }
            json!({"candidates":[{"finishReason":"STOP","content":{"role":"model","parts":parts}}]})
        };
        let (release, gate) = mpsc::channel();
        let (port, observed, server) = serve_wire_after(
            path, "200 OK", "application/json", String::new(), serde_json::to_vec(&response).unwrap(),
            move || gate.recv_timeout(Duration::from_secs(8)).expect("release synthetic reference reply"),
        );
        port_slot.set(Some(port));
        let (_, visited) = with_review_driver(owner, provider, Some(model.name()), None, None, || {
            pdf_driver::drive_reference(owner, scenario, || true, || menu(owner, MenuCommand::ModelWithReference))
        });
        assert_eq!(visited, 3);
        let payload = observed.recv_timeout(Duration::from_secs(3)).unwrap();
        assert!(port_slot.get().is_none());
        let reference = if claude { &payload["messages"][0]["content"][1]["text"] }
            else { &payload["contents"][0]["parts"][1]["text"] };
        let reference = reference.as_str().unwrap();
        let citations: serde_json::Value = serde_json::from_str(reference).unwrap();
        assert_eq!(citations, json!({
            "type":"jueony_reference_data",
            "citations":[{
                "label":"sample.docx",
                "location":{"kind":"word_paragraph","paragraph":3},
                "bytes":{"start":"앞 ".len(),"end":"앞 ".len()+EXCERPT.len()},
                "excerpt":EXCERPT,
            }],
        }));
        assert!(!reference.contains(FOREIGN));
        let expected_payload = if claude { json!({
            "model":model.name(), "messages":[{"role":"user","content":[
                {"type":"text","text":"합성 질문"},{"type":"text","text":reference}]}],
            "max_tokens":2048,"stream":false,
        }) } else { json!({
            "contents":[{"role":"user","parts":[{"text":"합성 질문"},{"text":reference}]}],
            "generationConfig":{"candidateCount":1,"maxOutputTokens":2048},
        }) };
        assert_eq!(payload, expected_payload);
        assert!(!state.model_session.test_worker().unwrap().finished);
        store.refresh().unwrap();
        assert_eq!(store.state().active_workspace(), Some(workspace));
        let approved_revision = store.state().revision();
        if switch {
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
            if return_to_approved {
                store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                assert_eq!(store.state().active_workspace(), Some(workspace));
                assert_eq!(store.state().workspace(workspace).unwrap().active_thread(), thread);
                assert_ne!(store.state().revision(), approved_revision);
            } else {
                assert_eq!(store.state().active_workspace(), Some(other));
            }
        }
        let workspace_file = scratch.path().join("workspaces.json");
        let before_completion = std::fs::read(&workspace_file).unwrap();
        release.send(()).unwrap();
        server.join().unwrap();
        wait_for_worker(state);
        UNEXPECTED_POPUP.set(false);
        EXPECT_REPLY.set(normal);
        SEEN_REPLY.set(false);
        let timer = unsafe { SetTimer(Some(owner), 133, 25, Some(dismiss_unexpected_popup)) };
        assert_ne!(timer, 0);
        let worker = state.model_session.test_worker().unwrap().id;
        unsafe {
            SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
            let _ = KillTimer(Some(owner), timer);
        }
        assert!(!UNEXPECTED_POPUP.get());
        assert_eq!(SEEN_REPLY.get(), normal);
        let expected = if tool { ModelFailure::InvalidResponse.to_string() }
            else if normal { "Claude 응답을 확인했습니다.".into() }
            else if !return_to_approved { "요청을 승인한 업무 채팅이 현재 열려 있지 않습니다.".into() }
            else { "참고 자료 요청을 승인한 업무 채팅 상태가 바뀌어 응답을 표시하지 않았습니다.".into() };
        assert_eq!(state.preview.borrow().notice(), Some(expected.as_str()));
        assert!(state.preview.borrow().is_current_version(version));
        assert!(!state.model_session.has_request() && !state.model_session.has_review());
        let mut apply = MSG::default();
        assert!(!unsafe { PeekMessageW(&mut apply, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool());
        assert!(unexpected.try_recv().is_err());
        assert_eq!(std::fs::read(workspace_file).unwrap(), before_completion);
        let source_after = std::fs::read(&approved_path).unwrap();
        assert_eq!(source_after, approved_bytes);
        assert_eq!(Sha256::digest(&source_after), Sha256::digest(&approved_bytes));
        assert_eq!(std::fs::read(&foreign_path).unwrap(), foreign_bytes);
        if let Some(original) = &original_document {
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "수정하지 않을 합성 문서");
            assert_eq!(Sha256::digest(std::fs::read(&document_path).unwrap()), Sha256::digest(original));
        }
        if switch && !return_to_approved {
            // Each subsequent request must start from the same approved source.
            store.refresh().unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        }
    }
    if claude {
        store.refresh().unwrap();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let replacement = word_fixture::package(&word_fixture::XML.replace("미선택", "갱신"));
        let archived = scratch.path().join("previous.docx");
        let workspace_file = scratch.path().join("workspaces.json");
        let chat_before = std::fs::read(&workspace_file).unwrap();
        let source = approved_path.clone();
        let backup = archived.clone();
        let new_bytes = replacement.clone();
        let (_, visited) = with_review_driver(owner, provider, Some(model.name()), None, None, || {
            pdf_driver::drive_reference(owner, scenario, move || {
                std::fs::rename(&source, &backup).unwrap();
                std::fs::write(&source, &new_bytes).unwrap();
                true
            }, || menu(owner, MenuCommand::ModelWithReference))
        });
        assert_eq!(visited, 3);
        assert!(!state.model_session.has_request() && !state.model_session.has_review());
        let mut apply = MSG::default();
        assert!(!unsafe { PeekMessageW(&mut apply, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool());
        assert!(unexpected.try_recv().is_err());
        assert!(state.preview.borrow().is_current_version(version));
        assert_eq!(Sha256::digest(std::fs::read(document_path).unwrap()), Sha256::digest(original_document.unwrap()));
        assert_eq!(std::fs::read(workspace_file).unwrap(), chat_before);
        assert_eq!(Sha256::digest(std::fs::read(&archived).unwrap()), Sha256::digest(&approved_bytes));
        assert_eq!(Sha256::digest(std::fs::read(&approved_path).unwrap()), Sha256::digest(&replacement));
    }
    FIXTURE.take();
}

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
        select_fixture_body(state);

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
        let (id, worker) = state.model_session.take_test_worker().unwrap();
        unsafe { let _ = KillTimer(Some(owner), id); }
        let ModelOutput::Text(output) = worker.finish().unwrap().unwrap() else { panic!("expected ordinary text") };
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
            select_fixture_body(state);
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
