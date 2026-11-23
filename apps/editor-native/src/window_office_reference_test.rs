use super::*;

#[path = "../tests/support/word_fixture.rs"]
mod word_fixture;
#[path = "../tests/support/excel_fixture.rs"]
mod excel_fixture;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Case { Pdf, Word, Excel, Cancelled, OtherChat, ReplacedWord }

#[test]
#[ignore = "requires an isolated Win32 desktop and the synthetic Poppler PDF fixture"]
fn native_mixed_office_reference_dispatch() {
    on_test_desktop("MixedOfficeReference", |_| exercise_dispatch());
}

fn exercise_dispatch() {
    use Case::*;
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    let pdf = std::fs::read(std::env::var_os("JUEONY_PDF_UI_FIXTURE").unwrap()).unwrap();
    let word_xml = word_fixture::XML.replace("다음 줄", "Alpha One WORD-TAIL");
    let word = word_fixture::package(&word_xml);
    let replaced = word_fixture::package(&word_xml.replace("미선택", "갱신"));
    let workbook = excel_fixture::fixture_with_text("worksheets/current.xml", "이전", "48000", "Alpha One EXCEL-TAIL");
    std::fs::write(linked.join("a.pdf"), &pdf).unwrap();
    std::fs::write(linked.join("c.xlsx"), &workbook).unwrap();
    let path = linked.join("b.docx");
    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture {
        directory: scratch.path().to_owned(), port: SyntheticPort(sent),
        pdf_tool: Some(PathBuf::from(std::env::var_os("JUEONY_PDFTOTEXT").unwrap())),
    }));
    let provider = ProviderId::AnthropicMessages;
    let model = ModelSelection::anthropic("claude-mixed-synthetic".into()).unwrap();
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

    for case in [Pdf, Word, Excel, Cancelled, OtherChat, ReplacedWord] {
        store.refresh().unwrap();
        store.apply(WorkspaceCommand::SwitchThread { workspace, thread: first }).unwrap();
        store.set_chat_model(workspace, first, store.state().revision(), Some(model.clone())).unwrap();
        std::fs::write(&path, &word).unwrap();
        let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
        let source = path.clone();
        let replacement = replaced.clone();
        let decision = std::rc::Rc::new(Cell::new(false));
        let succeeded = decision.clone();
        let decide = move || {
            succeeded.set(match case {
                OtherChat => competing.apply(WorkspaceCommand::SwitchThread { workspace, thread: second }).is_ok(),
                ReplacedWord => std::fs::write(&source, &replacement).is_ok(),
                _ => true,
            });
            case != Cancelled
        };
        let (selection, label, location): (_, _, _) = match case {
            Pdf => (0, "a.pdf", "1쪽"),
            Word | ReplacedWord => (1, "b.docx", "3번째 문단"),
            Excel | Cancelled | OtherChat => (2, "c.xlsx", "현행!C1"),
        };
        let scenario = pdf_driver::Scenario {
            files: 3, hits: 3, selection,
            expected_rows: &["a.pdf · 1쪽", "b.docx · 3번째 문단", "c.xlsx · 현행!C1"],
            needle: "Alpha One", label, location,
            excluded: match selection {
                0 => &["b.docx", "c.xlsx", "첫째 쪽 한글", "Beta Two"],
                1 => &["a.pdf", "c.xlsx", "WORD-TAIL", "미선택"],
                _ => &["a.pdf", "b.docx", "EXCEL-TAIL", "48000"],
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
            assert_eq!(pending.worker.finish().unwrap().unwrap().text, "합성 참고 응답");
            assert_eq!(observed.recv_timeout(Duration::from_secs(2)).unwrap(),
                (model.clone(), "합성 질문".to_owned()));
        } else {
            assert!(state.model_job.borrow().is_none(), "{case:?}");
            assert!(observed.try_recv().is_err(), "{case:?}");
        }
        assert_eq!(&std::fs::read(&path).unwrap(), if case == ReplacedWord { &replaced } else { &word });
    }
    assert_eq!(std::fs::read(linked.join("a.pdf")).unwrap(), pdf);
    assert_eq!(std::fs::read(linked.join("c.xlsx")).unwrap(), workbook);
    FIXTURE.take();
}
