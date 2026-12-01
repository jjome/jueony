//! N036 over real WinHTTP to 127.0.0.1: an agent reference run asks for a BM25 search through the
//! strict `reference_step` tool of the OpenAI Responses port, the user approves the ranked excerpt,
//! and the answer cites it. Only synthetic Markdown sources and a synthetic key are used.
use super::*;
use crate::{
    agent_ports::{ApprovedModel, OwnedStrictTool, StrictTurnPort},
    model_runtime::OPENAI_BOOKMARK_MODEL,
    reference_agent::{
        AttachedReferences, AttachedSource, Evidence, EvidenceLocation, REFERENCE_STEP_TOOL,
        REFERENCE_STEP_TOOL_DESCRIPTION, ReferenceRunEnd, ReferenceRunLimits, reference_tool_parameters,
        run_reference_question,
    },
    temporary_references::TemporaryReferences,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use std::sync::Arc;

const CURRENT: &str = "본관 승강기 교체 공사 완료 예정일은 2026-12-08이다.";
const OLD: &str = "본관 승강기 교체 공사 완료 예정일은 2026-12-01이다.";

/// One strict `reference_step` call in the Responses wire shape, with every field present.
fn step(call: &str, fields: Value) -> Value {
    let mut arguments = json!({ "action": null, "mode": null, "source": null, "query": null, "answer": null, "citations": null });
    for (field, value) in fields.as_object().unwrap() {
        arguments[field] = value.clone();
    }
    json!({ "status": "completed", "output": [{
        "type": "function_call", "status": "completed", "name": REFERENCE_STEP_TOOL, "call_id": call,
        "arguments": arguments.to_string(),
    }]})
}

/// Reads one Responses request and returns its JSON body. Reference turns carry the protocol and
/// the approved excerpts, so the body may be larger than the single-request mock allows.
fn read_body(stream: &mut TcpStream) -> Value {
    let mut incoming = BufReader::new(stream);
    let mut line = String::new();
    assert_ne!(incoming.read_line(&mut line).unwrap(), 0);
    assert_eq!(line.trim_end(), "POST /v1/responses HTTP/1.1");
    let mut length = 0_usize;
    loop {
        let mut header = String::new();
        assert_ne!(incoming.read_line(&mut header).unwrap(), 0);
        if header == "\r\n" {
            break;
        }
        let (name, value) = header.split_once(':').unwrap();
        if name.eq_ignore_ascii_case("content-length") {
            length = value.trim().parse().unwrap();
        }
    }
    assert!((1..64 * 1024).contains(&length));
    let mut body = vec![0; length];
    incoming.read_exact(&mut body).unwrap();
    serde_json::from_slice(&body).unwrap()
}

/// Serves one reply per connection, in order, and hands each request body to the test.
fn responses(replies: Vec<Value>) -> (u16, mpsc::Receiver<Value>, JoinHandle<()>) {
    let server = listener();
    server.set_nonblocking(true).unwrap();
    let port = server.local_addr().unwrap().port();
    let (sent, received) = mpsc::channel();
    let thread = thread::spawn(move || {
        for body in replies {
            let deadline = Instant::now() + TIMEOUT;
            let mut stream = loop {
                match server.accept() {
                    Ok((stream, peer)) => {
                        assert!(peer.ip().is_loopback());
                        break stream;
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("the reference turn never connected: {error}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream.set_read_timeout(Some(TIMEOUT)).unwrap();
            stream.set_write_timeout(Some(TIMEOUT)).unwrap();
            sent.send(read_body(&mut stream)).unwrap();
            reply(&mut stream, "200 OK", "", body.to_string().as_bytes()).unwrap();
        }
    });
    (port, received, thread)
}

#[test]
#[ignore = "requires Windows loopback access"]
fn n036_agent_bm25_reference_steps_cross_the_openai_loopback_and_cite_the_approved_passage() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    std::fs::create_dir(&profile).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(_) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 순위 전송" }).unwrap()
    else { panic!("workspace") };
    let mut references = TemporaryReferences::new(&mut store).unwrap();
    let mut ids = Vec::new();
    for (name, metadata, body) in [
        ("현행.md", "발행일: 2026-11-01 | 버전: 2", CURRENT),
        ("구본.md", "발행일: 2026-11-01 | 버전: 1 | 상태: 구본", OLD),
    ] {
        let path = scratch.path().join(name);
        std::fs::write(&path, format!("{metadata}\n{body}")).unwrap();
        ids.push(references.attach(&mut store, &path).unwrap());
    }

    let (port, requests, server) = responses(vec![
        step("call_n036_search", json!({ "action": "search", "mode": "bm25", "query": "승강기 교체 완료 예정일" })),
        step("call_n036_answer", json!({ "action": "answer", "answer": "12월 8일입니다.", "citations": [1] })),
    ]);
    let selection = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.to_owned()).unwrap();
    let approved = Arc::new(ApprovedModel::new(
        selection.clone(), NetworkConsent::from_user_approval(&selection), Some(Arc::new(key())),
    ).unwrap());
    let tool = OwnedStrictTool {
        name: REFERENCE_STEP_TOOL.to_owned(), description: REFERENCE_STEP_TOOL_DESCRIPTION.to_owned(),
        parameters: reference_tool_parameters(),
    };
    let model = StrictTurnPort::new(OpenAiResponses::loopback(port), approved, tool);
    let mut shown = Vec::new();
    let outcome = {
        let mut attached = AttachedReferences::new(&mut store, Some(&references));
        attached.attach("현행.md", AttachedSource::Native(ids[0])).unwrap();
        attached.attach("구본.md", AttachedSource::Native(ids[1])).unwrap();
        run_reference_question(&mut attached, &model, "본관 승강기 교체 공사 완료 예정일", ReferenceRunLimits::DEFAULT,
            |evidence| {
                shown.push(evidence.to_vec());
                true
            }, &Cancellation::default(), TIMEOUT)
    };
    server.join().unwrap();

    // The BM25 passage of the current edition was shown, approved and cited.
    let evidence = Evidence {
        source: 0, location: EvidenceLocation::Body { section: 0, paragraph: 1 }, bytes: 0..CURRENT.len(),
        excerpt: CURRENT.to_owned(),
    };
    assert_eq!(outcome.end, ReferenceRunEnd::Answered { answer: "12월 8일입니다.".into(), citations: vec![evidence.clone()] });
    assert_eq!((outcome.model_turns, outcome.searches), (2, 1));
    assert_eq!(shown, [vec![evidence]]);

    // Each turn was one strict reference_step call that names the BM25 mode and no hybrid mode.
    let turns = [requests.recv_timeout(TIMEOUT).unwrap(), requests.recv_timeout(TIMEOUT).unwrap()];
    let folder = scratch.path().file_name().unwrap().to_string_lossy().into_owned();
    for request in &turns {
        assert_eq!(request["model"], OPENAI_BOOKMARK_MODEL);
        assert_eq!(request["tools"].as_array().map(Vec::len), Some(1));
        assert_eq!((request["tools"][0]["name"].as_str(), request["tools"][0]["strict"].as_bool()),
            (Some(REFERENCE_STEP_TOOL), Some(true)));
        assert_eq!(request["tool_choice"]["name"], REFERENCE_STEP_TOOL);
        let text = request.to_string();
        assert!(text.contains(r#"\"mode\":\"bm25\""#) && !text.contains(r#"\"mode\":\"hybrid\""#), "{text}");
        // Neither the old edition nor the scratch folder reaches the model.
        assert!(!text.contains("2026-12-01") && !text.contains(&folder), "{text}");
    }
    // The excerpt is sent only after the user approved it.
    assert!(!turns[0].to_string().contains("2026-12-08") && turns[1].to_string().contains("2026-12-08"));
    assert_released();
}
