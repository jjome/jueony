use super::*;

#[path = "../tests/support/office_ranking_corpus.rs"]
mod corpus;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Case { Pdf, Word, Excel, Cancelled, OtherChat, OtherWorkspace, ReplacedPdf, ReplacedWord, ReplacedExcel }

#[test]
#[ignore = "requires an isolated Win32 desktop and trusted local pdftotext"]
fn native_ranked_office_reference_dispatch() {
    on_test_desktop("MixedOfficeReference", |_| exercise_dispatch());
}

fn exercise_dispatch() {
    use Case::*;
    use serde_json::{Value, json};
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    let pdf = corpus::pdf();
    let updated_pdf = corpus::replaced_pdf();
    let word = corpus::document();
    let replaced = corpus::replaced_document();
    let workbook = corpus::workbook();
    let updated_workbook = corpus::replaced_workbook();
    let pdf_path = linked.join("b.pdf");
    let workbook_path = linked.join("a.xlsx");
    let path = linked.join("c.docx");
    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture {
        directory: scratch.path().to_owned(), port: SyntheticPort(sent),
        pdf_tool: Some(PathBuf::from(std::env::var_os("JUEONY_PDFTOTEXT").unwrap())),
    }));
    let provider = ProviderId::OpenAiResponses;
    let model = ModelSelection::openai("synthetic-ranked-reference".into()).unwrap();
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: "unused-session-model".into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "혼합 자료 검증" }).unwrap()
    else { panic!("workspace") };
    let first = store.state().workspace(workspace).unwrap().active_thread();
    let WorkspaceChange::ThreadCreated(second) =
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "다른 채팅" }).unwrap()
    else { panic!("thread") };
    store.attach_folder(workspace, &linked).unwrap();
    let foreign_root = scratch.path().join("foreign");
    std::fs::create_dir(&foreign_root).unwrap();
    std::fs::write(foreign_root.join("foreign.docx"), corpus::foreign_document()).unwrap();
    let WorkspaceChange::WorkspaceCreated(foreign) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "타 업무" }).unwrap()
    else { panic!("foreign workspace") };
    store.attach_folder(foreign, &foreign_root).unwrap();

    store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    std::fs::write(&path, &word).unwrap();
    std::fs::write(&pdf_path, &pdf).unwrap();
    std::fs::write(&workbook_path, &workbook).unwrap();
    let refresh = pdf_driver::Scenario {
        files: 3, hits: corpus::ROWS.len() as isize, selection: 5,
        expected_rows: corpus::ROWS, verify_stale_query: false, insufficient_status: None,
        needle: corpus::QUERY, label: "c.docx", location: "1번째 문단", excluded: &[],
    };
    let changed_path = path.clone();
    let changed_bytes = replaced.clone();
    let (_, visited) = pdf_driver::drive_refresh_and_cancel(owner, refresh,
        move || std::fs::write(changed_path, changed_bytes).is_ok(), "REPLACED",
        || menu(owner, MenuCommand::ModelWithReference));
    assert_eq!(visited, 2, "same-window refresh and cancellation");
    assert!(state.model_job.borrow().is_none());
    assert!(observed.try_recv().is_err());
    assert_eq!(std::fs::read(&path).unwrap(), replaced);

    for case in [Pdf, Word, Excel, Cancelled, OtherChat, OtherWorkspace, ReplacedPdf, ReplacedWord, ReplacedExcel] {
        store.refresh().unwrap();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        store.apply(WorkspaceCommand::SwitchThread { workspace, thread: first }).unwrap();
        store.set_chat_model(workspace, first, store.state().revision(), Some(model.clone())).unwrap();
        std::fs::write(&path, &word).unwrap();
        std::fs::write(&pdf_path, &pdf).unwrap();
        std::fs::write(&workbook_path, &workbook).unwrap();
        let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
        let replacement = match case {
            ReplacedPdf => Some((pdf_path.clone(), updated_pdf.clone())),
            ReplacedWord => Some((path.clone(), replaced.clone())),
            ReplacedExcel => Some((workbook_path.clone(), updated_workbook.clone())),
            _ => None,
        };
        let decision = std::rc::Rc::new(Cell::new(false));
        let succeeded = decision.clone();
        let wire = std::rc::Rc::new(RefCell::new(None));
        let delivered = wire.clone();
        let decide = move || {
            succeeded.set(match case {
                OtherChat => competing.apply(WorkspaceCommand::SwitchThread { workspace, thread: second }).is_ok(),
                OtherWorkspace => competing.apply(WorkspaceCommand::SwitchWorkspace { workspace: foreign }).is_ok(),
                ReplacedPdf | ReplacedWord | ReplacedExcel => replacement.as_ref()
                    .is_some_and(|(source, bytes)| std::fs::write(source, bytes).is_ok()),
                _ => true,
            });
            if matches!(case, Pdf | Word | Excel) {
                delivered.replace(Some(queue_openai_reference_response()));
            }
            case != Cancelled
        };
        let (selection, label, location): (_, _, _) = match case {
            Pdf | OtherWorkspace | ReplacedPdf => (4, "b.pdf", "3쪽"),
            Word | ReplacedWord => (6, "c.docx", "3번째 문단"),
            Excel | Cancelled | OtherChat | ReplacedExcel => (2, "a.xlsx", "현행!C10"),
        };
        let scenario = pdf_driver::Scenario {
            files: 3, hits: corpus::ROWS.len() as isize, selection,
            expected_rows: corpus::ROWS, verify_stale_query: true,
            insufficient_status: None,
            needle: corpus::QUERY, label, location,
            excluded: match selection {
                4 => &["c.docx", "a.xlsx", "PDF-FIRST", "PDF-LAST", "FOREIGN"],
                6 => &["b.pdf", "a.xlsx", "WORD-FIRST", "WORD-LAST", "FOREIGN"],
                _ => &["b.pdf", "c.docx", "EXCEL-FIRST", "열째", "FOREIGN"],
            },
        };
        let (_, visited) = with_review_driver(owner, provider, Some(model.name()), None, None, || {
            pdf_driver::drive_reference(owner, scenario, decide, || menu(owner, MenuCommand::ModelWithReference))
        });
        assert_eq!(visited, 3, "{case:?}");
        assert!(decision.get(), "{case:?}");
        if matches!(case, Pdf | Word | Excel) {
            let pending = state.model_job.borrow_mut().take().expect("approved mixed source worker");
            unsafe { let _ = KillTimer(Some(owner), MODEL_TIMER); }
            let (request, server) = wire.take().expect("loopback endpoint for an approved citation");
            let request: Value = serde_json::from_slice(&request.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
            server.join().unwrap();
            let crate::model_job::ModelOutput::Text(outcome) = pending.worker.finish().unwrap().unwrap()
            else { panic!("expected reference text response") };
            assert_eq!(outcome.text, "합성 참고 응답");
            assert_eq!(request["model"], model.name());
            assert_eq!(request["input"][0]["role"], "user");
            let content = request["input"][0]["content"].as_array().unwrap();
            assert_eq!(content.len(), 2);
            assert_eq!(content[0]["text"], "합성 질문");
            let sent: Value = serde_json::from_str(content[1]["text"].as_str().unwrap()).unwrap();
            let location = match case {
                Pdf => json!({"kind": "pdf_page", "page": 3}),
                Word => json!({"kind": "word_paragraph", "paragraph": 3}),
                Excel => json!({"kind": "excel_cell", "sheet": "현행", "cell": "C10"}),
                _ => unreachable!(),
            };
            let (start, end) = corpus::RANGES[selection];
            assert_eq!(sent, json!({
                "type": "jueony_reference_data", "citations": [{
                    "label": label, "location": location,
                    "bytes": {"start": start, "end": end}, "excerpt": corpus::QUERY
                }]
            }));
            assert!(OPENAI_WIRE.get().is_none());
            assert!(observed.try_recv().is_err());
        } else {
            assert!(wire.take().is_none());
            assert!(state.model_job.borrow().is_none(), "{case:?}");
            assert!(observed.try_recv().is_err(), "{case:?}");
        }
        assert_eq!(&std::fs::read(&path).unwrap(), if case == ReplacedWord { &replaced } else { &word });
        assert_eq!(&std::fs::read(&pdf_path).unwrap(), if case == ReplacedPdf { &updated_pdf } else { &pdf });
        assert_eq!(&std::fs::read(&workbook_path).unwrap(),
            if case == ReplacedExcel { &updated_workbook } else { &workbook });
    }
    FIXTURE.take();
}
