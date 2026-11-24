use super::*;
use crate::{
    model_runtime::{ChatModelApproval, OpenAiUsage},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore, WorkspaceStoreError},
};

const PROMPT: &str = "합성 문장 \"검토\"\n둘째 줄";

#[test]
#[ignore = "requires Windows loopback access"]
fn openai_text_usage_distinguishes_reported_missing_and_malformed() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let selection = selected("synthetic-current");
    let consent = NetworkConsent::from_user_approval(&selection);
    for (usage, expected) in [
        (Some(json!({"input_tokens": 12, "output_tokens": 3, "total_tokens": 15})),
            OpenAiUsage::Reported { input_tokens: 12, output_tokens: 3 }),
        (None, OpenAiUsage::Missing),
        (Some(json!({"input_tokens": 12, "output_tokens": "bad"})), OpenAiUsage::Malformed),
    ] {
        let (port, server) = mock(move |request, mut stream| {
            assert_openai_request(request);
            let mut body = json!({"status": "completed", "output": [{
                "type": "message", "role": "assistant", "status": "completed",
                "content": [{"type": "output_text", "text": "합성 답변"}]
            }]});
            if let Some(usage) = usage { body["usage"] = usage; }
            reply(&mut stream, "200 OK", "", body.to_string().as_bytes()).unwrap();
        });
        let request = GenerationRequest { selection: &selection, prompt: PROMPT, consent: Some(&consent) };
        let (outcome, observed) = OpenAiResponses::loopback(port)
            .generate_with_usage(request, &key(), &Cancellation::default(), TIMEOUT).unwrap();
        server.join().unwrap();
        assert_eq!(outcome.selection, selection);
        assert_eq!(outcome.text, "합성 답변");
        assert_eq!(observed, expected);
    }
    assert_released();
}

#[test]
#[ignore = "requires Windows loopback access"]
fn openai_chat_approval_controls_real_wire_dispatch_and_cancellation() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
    else { panic!("expected a workspace") };
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    store.set_chat_model(workspace, thread, store.state().revision(), Some(selected("synthetic-old"))).unwrap();
    let reviewed_revision = store.state().revision();
    let old_settings = store.state().thread(workspace, thread).unwrap().model_settings().unwrap().clone();
    let approval = ChatModelApproval::from_user_approval(&old_settings);

    let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
    competing.set_chat_model(workspace, thread, reviewed_revision, Some(selected("synthetic-current"))).unwrap();
    let unused_server = listener();
    unused_server.set_nonblocking(true).unwrap();
    let unused_port = unused_server.local_addr().unwrap().port();
    let stale_dispatch = store.confirm_chat_model(reviewed_revision, approval).map(|(selection, consent)| {
        send(unused_port, &selection, &consent, &Cancellation::default())
    });
    assert!(matches!(stale_dispatch, Err(WorkspaceStoreError::StaleState)));
    assert!(matches!(unused_server.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));

    let current = store.state().thread(workspace, thread).unwrap().model_settings().unwrap();
    assert_eq!(current.selection().destination(), "https://api.openai.com/v1/responses");
    let revision = store.state().revision();
    let approval = ChatModelApproval::from_user_approval(current);
    let cancel_approval = ChatModelApproval::from_user_approval(current);
    let (selection, consent) = store.confirm_chat_model(revision, approval).unwrap();
    let (port, server) = mock(|request, mut stream| {
        assert_openai_request(request);
        let body = completion(json!([{
            "type": "message", "role": "assistant", "status": "completed",
            "content": [{"type": "output_text", "text": "합성 답변"}]
        }]));
        reply(&mut stream, "200 OK", "", body.as_bytes()).unwrap();
    });
    let result = send(port, &selection, &consent, &Cancellation::default()).unwrap();
    server.join().unwrap();
    assert_eq!(result.selection, selection);
    assert_eq!(result.text, "합성 답변");

    let (selection, consent) = store.confirm_chat_model(revision, cancel_approval).unwrap();
    let (started, observed) = mpsc::channel();
    let (port, server) = mock(move |request, mut stream| {
        assert_openai_request(request);
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 500\r\n\r\n{").unwrap();
        started.send(()).unwrap();
        assert_disconnected(&mut stream);
    });
    let cancellation = Cancellation::default();
    let worker_cancel = cancellation.clone();
    let worker = thread::spawn(move || send(port, &selection, &consent, &worker_cancel));
    observed.recv_timeout(TIMEOUT).unwrap();
    cancellation.cancel();
    assert_eq!(worker.join().unwrap().unwrap_err(), ModelFailure::Cancelled);
    server.join().unwrap();
    assert_released();
}

fn send(
    port: u16, selection: &ModelSelection, consent: &NetworkConsent, cancellation: &Cancellation,
) -> Result<super::super::GenerationOutcome, ModelFailure> {
    OpenAiResponses::loopback(port).generate(
        GenerationRequest { selection, prompt: PROMPT, consent: Some(consent) },
        &key(), cancellation, TIMEOUT,
    )
}

fn assert_openai_request(request: ObservedRequest) {
    assert_eq!(request.line, "POST /v1/responses HTTP/1.1");
    assert_eq!(request.authorization.as_deref(), Some("Bearer synthetic-local-test-secret"));
    assert_eq!(request.content_type.as_deref(), Some("application/json"));
    assert_eq!(request.body, json!({
        "model": "synthetic-current", "input": PROMPT,
        "stream": false, "store": false, "max_output_tokens": 2048,
    }));
}
