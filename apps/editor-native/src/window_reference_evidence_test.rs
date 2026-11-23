use super::*;

#[path = "../tests/support/excel_fixture.rs"]
mod excel;
#[path = "../tests/support/pdf_fixture.rs"]
mod pdf;
#[path = "../tests/support/word_fixture.rs"]
mod word;

#[test]
#[ignore = "requires isolated Win32 desktop and trusted local pdftotext"]
fn native_version_conflict_and_insufficient_evidence() {
    on_test_desktop("ReferenceEvidence", |_| exercise_evidence());
}

fn exercise_evidence() {
    use serde_json::{Value, json};

    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    let sources = [
        ("a-구본.pdf", pdf::document("FY2026 LIMIT 36000", "FY2026 POLICY DETAIL NOT PROVIDED")),
        ("b-확정.docx", word::package(&word::XML.replace("미선택 예산 &amp; 😀", "FY2026 LIMIT 48000"))),
        ("c-재공고.xlsx", excel::fixture_with_text("worksheets/current.xml", "이전", "51000", "FY2026 LIMIT 51000")),
    ];
    for (name, bytes) in &sources {
        std::fs::write(linked.join(name), bytes).unwrap();
    }
    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture {
        directory: scratch.path().to_owned(), port: SyntheticPort(sent),
        pdf_tool: Some(PathBuf::from(std::env::var_os("JUEONY_PDFTOTEXT").unwrap())),
    }));
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "판본 검증 업무" }).unwrap()
    else { panic!("workspace") };
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    store.attach_folder(workspace, &linked).unwrap();
    let provider = ProviderId::OpenAiResponses;
    let model = ModelSelection::openai("synthetic-version-evidence".into()).unwrap();
    store.set_chat_model(workspace, thread, store.state().revision(), Some(model.clone())).unwrap();
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: model.name().into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });

    let conflict_rows: &[&str] = &["a-구본.pdf · 1쪽", "b-확정.docx · 1번째 문단", "c-재공고.xlsx · 현행!C1"];
    for (query, rows, status) in [
        ("FY2026 LIMIT", conflict_rows, "판본과 근거 위치를 확인"),
        ("FY2026 EFFECTIVE 2026-11-25", &[][..], "자료 부족"),
        ("FY2026 POLICY", &["a-구본.pdf · 3쪽"][..], "검색 결과 1개"),
    ] {
        let scenario = pdf_driver::Scenario {
            files: 3, hits: rows.len() as isize, selection: 0, expected_rows: rows, verify_stale_query: false,
            insufficient_status: Some(status), needle: query, label: "", location: "", excluded: &[],
        };
        let (_, visited) = pdf_driver::drive_reference(owner, scenario, || false,
            || menu(owner, MenuCommand::ModelWithReference));
        assert_eq!(visited, 2, "{query}");
        assert!(state.preview.borrow().notice().is_some_and(|notice| {
            notice.contains("자료 부족") && notice.contains("AI 요청을 보내지 않았습니다")
        }), "{query}");
        assert!(state.model_job.borrow().is_none(), "{query}");
        assert!(observed.try_recv().is_err(), "{query}");
        assert!(OPENAI_WIRE.get().is_none(), "{query}");
    }

    for (query, label, location, address, excluded) in [
        ("FY2026 LIMIT 36000", "a-구본.pdf", "1쪽", json!({"kind":"pdf_page","page":1}),
            &["확정", "재공고", "48000", "51000"][..]),
        ("FY2026 LIMIT 48000", "b-확정.docx", "1번째 문단", json!({"kind":"word_paragraph","paragraph":1}),
            &["구본", "재공고", "36000", "51000"][..]),
        ("FY2026 LIMIT 51000", "c-재공고.xlsx", "현행!C1", json!({"kind":"excel_cell","sheet":"현행","cell":"C1"}),
            &["구본", "확정", "36000", "48000"][..]),
    ] {
        let scenario = pdf_driver::Scenario {
            files: 3, hits: 1, selection: 0, expected_rows: &[],
            verify_stale_query: true, insufficient_status: None, needle: query, label, location, excluded,
        };
        let wire = std::rc::Rc::new(RefCell::new(None));
        let delivered = wire.clone();
        let (_, visited) = with_review_driver(owner, provider, Some(model.name()), None, None, || {
            pdf_driver::drive_reference(owner, scenario, move || {
                delivered.replace(Some(queue_openai_reference_response()));
                true
            }, || menu(owner, MenuCommand::ModelWithReference))
        });
        assert_eq!(visited, 3, "{query}");
        let pending = state.model_job.borrow_mut().take().expect("explicitly selected version worker");
        unsafe { let _ = KillTimer(Some(owner), MODEL_TIMER); }
        let (received, server) = wire.take().unwrap();
        let request: Value = serde_json::from_slice(&received.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
        server.join().unwrap();
        let crate::model_job::ModelOutput::Text(outcome) = pending.worker.finish().unwrap().unwrap()
        else { panic!("expected reference text response") };
        assert_eq!(outcome.text, "합성 참고 응답");
        assert_eq!(request["model"], model.name());
        let content = request["input"][0]["content"].as_array().unwrap();
        assert_eq!(content.len(), 2);
        assert_eq!(content[0]["text"], "합성 질문");
        let citation: Value = serde_json::from_str(content[1]["text"].as_str().unwrap()).unwrap();
        assert_eq!(citation, json!({
            "type": "jueony_reference_data", "citations": [{
                "label": label, "location": address,
                "bytes": {"start": 0, "end": query.len()}, "excerpt": query
            }]
        }));
        assert!(observed.try_recv().is_err(), "{query}");
    }
    for (name, expected) in &sources {
        assert_eq!(&std::fs::read(linked.join(name)).unwrap(), expected);
    }
    FIXTURE.take();
}
