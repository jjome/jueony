use super::*;

#[test]
#[ignore = "requires an isolated Win32 desktop for native file dialogs"]
fn native_folderless_reference_dispatch() {
    on_test_desktop("TemporaryReference", |_| exercise());
}

fn exercise() {
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
    use serde_json::{Value, json};
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 임시 첨부" }).unwrap()
    else { panic!("workspace") };
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    let model = ModelSelection::openai("synthetic-temporary-reference".into()).unwrap();
    store.set_chat_model(workspace, thread, store.state().revision(), Some(model.clone())).unwrap();
    let provider = ProviderId::OpenAiResponses;
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: model.name().into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));

    let mut editor = jueony_editor_native::open();
    let blank = editor.create_document().unwrap();
    let document = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
        replacement: "근거 😀 미선택",
    }).unwrap();
    let sources = [
        ("proof.hwp", editor.encode_document(document, DocumentFormat::Hwp).unwrap(), 0),
        ("proof.hwpx", editor.encode_document(document, DocumentFormat::Hwpx).unwrap(), 0),
        ("proof.txt", "\u{feff}다른 줄\r\n\r\n근거 😀 미선택".as_bytes().to_vec(), 2),
        ("proof.md", "다른 줄\n근거 😀 미선택".as_bytes().to_vec(), 1),
    ];
    for (label, bytes, paragraph) in sources {
        let path = scratch.path().join(label);
        std::fs::write(&path, &bytes).unwrap();
        let location = match paragraph {
            0 => "1구역 본문 1번째 문단",
            1 => "1구역 본문 2번째 문단",
            _ => "1구역 본문 3번째 문단",
        };
        let scenario = pdf_driver::Scenario {
            files: 0, hits: 1, selection: 0, expected_rows: &[], verify_stale_query: false,
            insufficient_status: None, needle: "근거 😀", label, location, excluded: &["미선택", "다른 줄"],
        };
        for action in ["approve", "cancel_picker", "close_search", "cancel_review", "replace", "switch_chat", "switch_workspace"] {
            if action != "approve" && label != "proof.md" {
                continue;
            }
            std::fs::write(&path, &bytes).unwrap();
            store.refresh().unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            store.apply(WorkspaceCommand::SwitchThread { workspace, thread }).unwrap();
            crate::file_dialog::TEMPORARY_REFERENCE_REQUEST.set(Some((path.clone(), action == "cancel_picker")));
            let wire = std::rc::Rc::new(RefCell::new(None));
            let delivered = wire.clone();
            let changed_path = path.clone();
            let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
            let decide = move || match action {
                "approve" => { delivered.replace(Some(queue_openai_reference_response())); true }
                "cancel_review" => false,
                "replace" => std::fs::write(&changed_path, "교체\n근거 😀").is_ok(),
                "switch_chat" => competing.apply(WorkspaceCommand::CreateThread { workspace, title: "타 채팅" }).is_ok(),
                "switch_workspace" => competing.apply(WorkspaceCommand::CreateWorkspace { name: "타 업무" }).is_ok(),
                _ => false,
            };
            let invoke = || pdf_driver::drive_reference(owner, scenario, decide,
                || menu(owner, MenuCommand::ModelWithReference));
            let (_, visited) = match action {
                "cancel_picker" => invoke(),
                "close_search" => pdf_driver::drive_close_search(owner, scenario, || menu(owner, MenuCommand::ModelWithReference)),
                _ => with_review_driver(owner, provider, Some(model.name()), None, None, invoke),
            };
            assert!(crate::file_dialog::TEMPORARY_REFERENCE_REQUEST.take().is_none());
            assert_eq!(visited, match action { "cancel_picker" => 1, "close_search" => 2, _ => 3 }, "{label} {action}");
            if action == "approve" {
                let (request, server) = wire.take().unwrap();
                let request: Value = serde_json::from_slice(&request.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
                server.join().unwrap();
                let pending = state.model_job.borrow_mut().take().unwrap();
                unsafe { let _ = KillTimer(Some(owner), MODEL_TIMER); }
                assert!(pending.worker.finish().unwrap().is_ok());
                let content = request["input"][0]["content"].as_array().unwrap();
                assert_eq!(content.len(), 2);
                let citation: Value = serde_json::from_str(content[1]["text"].as_str().unwrap()).unwrap();
                assert_eq!(citation, json!({
                    "type": "jueony_reference_data", "citations": [{
                        "label": label, "location": {"kind":"body", "section":0, "paragraph": paragraph},
                        "bytes": {"start":0, "end":"근거 😀".len()}, "excerpt": "근거 😀"
                    }]
                }));
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            } else {
                assert!(state.model_job.borrow().is_none(), "{action}");
                assert!(wire.take().is_none(), "{action}");
            }
            assert!(observed.try_recv().is_err(), "{action}");
        }
    }
    FIXTURE.take();
}
