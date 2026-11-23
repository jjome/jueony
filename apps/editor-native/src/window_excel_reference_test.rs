use super::*;

#[path = "../tests/support/excel_fixture.rs"]
mod workbook_fixture;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Case { Approved, Cancelled, OtherChat, ChangedModel, ReplacedWorkbook, InvalidWorkbook }

#[test]
#[ignore = "requires an isolated Win32 desktop"]
fn native_excel_reference_dispatch() {
    on_test_desktop("ExcelReference", |_| exercise_dispatch());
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
    let path = linked.join("sample.xlsx");
    let workbook_target = "worksheets/current.xml";
    let workbook = workbook_fixture::fixture(workbook_target, "이전", "48000.00");
    let replacement = workbook_fixture::fixture(workbook_target, "갱신", "48000.00");
    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));

    let provider = ProviderId::AnthropicMessages;
    let model = ModelSelection::anthropic("claude-excel-synthetic".into()).unwrap();
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: "unused-session-model".into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "Excel 업무" }).unwrap()
    else { panic!("workspace") };
    let first = store.state().workspace(workspace).unwrap().active_thread();
    let WorkspaceChange::ThreadCreated(second) =
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "다른 채팅" }).unwrap()
    else { panic!("thread") };
    store.attach_folder(workspace, &linked).unwrap();
    let scenario = pdf_driver::Scenario {
        files: 1, hits: 1, selection: 0, expected_rows: &[], verify_stale_query: false, insufficient_status: None,
        needle: "48000", label: "sample.xlsx", location: "현행!B1",
        excluded: &["숨김", "이전", "48000.00", "미선택"],
    };

    for case in [Approved, Cancelled, OtherChat, ChangedModel, ReplacedWorkbook, InvalidWorkbook] {
        store.refresh().unwrap();
        store.apply(WorkspaceCommand::SwitchThread { workspace, thread: first }).unwrap();
        store.set_chat_model(workspace, first, store.state().revision(), Some(model.clone())).unwrap();
        if case == InvalidWorkbook {
            let invalid = workbook_fixture::fixture("worksheets/absent.xml", "이전", "48000.00");
            std::fs::write(&path, &invalid).unwrap();
            let (_, visited) = pdf_driver::drive_reference(owner, scenario, || false,
                || menu(owner, MenuCommand::ModelWithReference));
            assert_eq!(visited, 1);
            assert!(state.model_job.borrow().is_none());
            assert!(observed.try_recv().is_err());
            assert_eq!(std::fs::read(&path).unwrap(), invalid);
            continue;
        }
        std::fs::write(&path, &workbook).unwrap();
        let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
        let source = path.clone();
        let changed = replacement.clone();
        let mutation = std::rc::Rc::new(Cell::new(false));
        let observed_mutation = mutation.clone();
        let decide = move || {
            let succeeded = match case {
                OtherChat => competing.apply(WorkspaceCommand::SwitchThread {
                    workspace, thread: second,
                }).is_ok(),
                ChangedModel => competing.set_chat_model(
                    workspace, first, competing.state().revision(),
                    Some(ModelSelection::anthropic("claude-excel-later".into()).unwrap()),
                ).is_ok(),
                ReplacedWorkbook => std::fs::write(&source, &changed).is_ok(),
                _ => true,
            };
            observed_mutation.set(succeeded);
            case != Cancelled
        };
        let (_, visited) = with_review_driver(owner, provider, Some(model.name()), None, None, || {
            pdf_driver::drive_reference(owner, scenario, decide, || menu(owner, MenuCommand::ModelWithReference))
        });
        assert_eq!(visited, 3, "{case:?}");
        assert!(mutation.get(), "{case:?}");
        if case == Approved {
            let pending = state.model_job.borrow_mut().take().expect("approved Excel worker");
            unsafe { let _ = KillTimer(Some(owner), MODEL_TIMER); }
            let ModelOutput::Text(outcome) = pending.worker.finish().unwrap().unwrap()
            else { panic!("expected a text response to the approved XLSX reference") };
            assert_eq!(outcome.text, "합성 참고 응답");
            assert_eq!(observed.recv_timeout(Duration::from_secs(2)).unwrap(),
                (model.clone(), "합성 질문".to_owned()));
        } else {
            assert!(state.model_job.borrow().is_none(), "{case:?}");
            assert!(observed.try_recv().is_err(), "{case:?}");
        }
        let expected = if case == ReplacedWorkbook { &replacement } else { &workbook };
        assert_eq!(&std::fs::read(&path).unwrap(), expected);
    }
    FIXTURE.take();
}
