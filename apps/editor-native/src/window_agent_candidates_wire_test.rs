use super::*;
use crate::model_dialog::{confirm_model_request, chat_model_win32_test::decline_network_review};
use jueony_editor_native::model_runtime::institutional_policy::{PolicyError, check_configured_request};
use serde_json::{Value, json};

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_agent_candidate_winhttp_roundtrip() {
    on_test_desktop("AgentCandidateWinHttp", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let model = "synthetic-candidates";
        let provider = ProviderId::OpenAiResponses;
        let selection = ModelSelection::openai(model.into()).unwrap();
        let policy = scratch.path().join("policy.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt"],
        }]}).to_string()).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let mut source = jueony_editor_native::open();
        let blank = source.create_document().unwrap();
        let original = source.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "ABCD",
        }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = source.encode_document(original, format).unwrap();
            for case in ["no-consent", "duplicate", "cancel-wire", "stale-wire", "decline", "apply"] {
                let file = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&file, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                select_fixture_body(state);
                let context = state.preview.borrow().capture_agent_tool_review(None).unwrap();
                let dialog = || confirm_model_request(owner, provider, Some(model), true, Some("합성 후보를 제안하세요.")).unwrap();
                if case == "no-consent" {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    assert!(decline_network_review(owner, provider, model, dialog).is_none());
                    let denied = GenerationRequest {
                        selection: &selection, prompt: "합성 후보를 제안하세요.", consent: None,
                    };
                    assert_eq!(check_configured_request(Some(&policy), &denied, false, false), Err(PolicyError::ApprovalRequired));
                    let result = OpenAiResponses::loopback(listener.local_addr().unwrap().port()).generate(
                        denied,
                        &ApiKey::new("synthetic-only".into()).unwrap(),
                        &Cancellation::default(),
                        Duration::from_secs(3),
                    );
                    assert!(matches!(result, Err(ModelFailure::ConsentRequired)));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert!(!state.model_session.has_review());
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "ABCD");
                    assert_eq!(std::fs::read(file).unwrap(), bytes);
                    println!("{ext}/{case}: verified");
                    continue;
                }
                let approved = with_review_driver(owner, provider, Some(model), None, None, dialog).unwrap();
                let request = GenerationRequest { selection: &approved.selection, prompt: &approved.prompt, consent: Some(&approved.consent) };
                check_configured_request(Some(&policy), &request, false, false).unwrap();
                let candidates: &[&str] = match case {
                    "duplicate" => &["첫 후보", "첫 후보", "셋째 후보"],
                    "decline" => &["첫 후보", "둘째 후보"],
                    _ => &["첫 후보", "둘째 후보", "셋째 후보"],
                };
                let reply = json!({"status":"completed","output":[{
                    "type":"message","role":"assistant","status":"completed","content":[{
                        "type":"output_text","text":serde_json::to_string(&candidates).unwrap()
                    }]
                }]}).to_string();
                let (release, gate) = mpsc::channel();
                let (port, wire, server) = openai_server_with_response_gate(reply.into_bytes(), false, Some(gate));
                let cancellation = Cancellation::default();
                let token = cancellation.clone();
                let worker = std::thread::spawn(move || {
                    let request = GenerationRequest { selection: &approved.selection, prompt: &approved.prompt, consent: Some(&approved.consent) };
                    OpenAiResponses::loopback(port).generate(request, &ApiKey::new("synthetic-only".into()).unwrap(), &token, Duration::from_secs(5))
                });
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert_eq!(payload["input"], "합성 후보를 제안하세요.");
                if case == "stale-wire" {
                    unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))); }
                }
                if case == "cancel-wire" { cancellation.cancel(); }
                release.send(()).unwrap();
                let received = worker.join().unwrap();
                server.join().unwrap();
                if case == "cancel-wire" {
                    assert!(matches!(received, Err(ModelFailure::Cancelled)));
                } else {
                    let received: Vec<String> = serde_json::from_str(&received.unwrap().text).unwrap();
                    let current = {
                        let preview = state.preview.borrow();
                        preview.is_current_version(context.version()) && preview.matches_agent_review_selection(&context)
                    };
                    assert_eq!(current, case != "stale-wire");
                    if current {
                        CASE.set(case);
                        STEPS.set(0);
                        DISPLAYED.with_borrow_mut(Vec::clear);
                        let timer = unsafe { SetTimer(Some(owner), 139, 25, Some(drive_candidates)) };
                        assert_ne!(timer, 0);
                        state.review_local_body_candidates(owner, &received);
                        unsafe { let _ = KillTimer(Some(owner), timer); }
                        assert_eq!(STEPS.get(), if case == "duplicate" { 0 } else { candidates.len() + 10 });
                        let displayed = DISPLAYED.take();
                        if case == "duplicate" {
                            assert!(displayed.is_empty());
                            assert_eq!(state.preview.borrow().notice(), Some("같은 문구의 후보가 둘 이상 있습니다."));
                        } else {
                            assert_eq!(displayed.len(), candidates.len() + 1);
                            for (index, ((title, text), candidate)) in displayed.iter().zip(candidates).enumerate() {
                                assert_eq!(title, &format!("AI 본문 후보 검토 {}/{}", index + 1, candidates.len()));
                                assert!(text.ends_with(&format!("\r\n{candidate}")));
                            }
                            assert!(displayed.last().unwrap().1.ends_with("\r\n둘째 후보"));
                        }
                    }
                }
                let text = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
                assert_eq!(text(), if case == "stale-wire" { "X" } else { "ABCD" });
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, case == "apply");
                if queued {
                    unsafe { DispatchMessageW(&msg); DispatchMessageW(&msg); }
                    assert_eq!(text(), "둘째 후보");
                    let output = scratch.path().join(format!("approved.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let mut saved = jueony_editor_native::open();
                    let version = saved.open_file(output).unwrap();
                    assert_eq!(saved.paragraph(version, paragraph), Ok("둘째 후보"));
                }
                if queued || case == "stale-wire" { menu(owner, MenuCommand::Undo); }
                assert_eq!(text(), "ABCD");
                let restored = state.preview.borrow().text_snapshot().unwrap().version;
                menu(owner, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(restored));
                assert!(!state.model_session.has_review());
                assert_eq!(std::fs::read(file).unwrap(), bytes);
                println!("{ext}/{case}: verified");
            }
        }
    });
}
