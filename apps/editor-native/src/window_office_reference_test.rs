use super::*;

#[path = "../tests/support/office_ranking_corpus.rs"]
mod corpus;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Case { Pdf, Word, Excel, Cancelled, OtherChat, OtherWorkspace, ReplacedPdf, ReplacedWord, ReplacedExcel }

thread_local! {
    static READ_ANSWER: RefCell<Option<Box<dyn FnOnce(HWND)>>> = const { RefCell::new(None) };
    static ANSWER_DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
}

unsafe extern "system" fn drive_office_answer(owner: HWND, _: u32, _: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, IDYES};
    if window_local_chat_test::inspecting_response_source() { return; }
    let Some(deadline) = ANSWER_DEADLINE.get() else { return };
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 128];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    match String::from_utf16_lossy(&title[..len]).as_str() {
        "OpenAI 응답" => {
            let Some(read) = READ_ANSWER.take() else { return };
            read(dialog);
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None); }
        }
        "업무 채팅에 저장" => unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDYES.0 as usize)), None); },
        _ if Instant::now() >= deadline => unsafe { SendMessageW(dialog, WM_CLOSE, None, None); },
        _ => {}
    }
}

fn review_office_answer(owner: HWND, state: &WindowState, path: PathBuf, replacement: Vec<u8>, expected: &str) {
    use sha2::{Digest, Sha256};
    let observation = std::rc::Rc::new(RefCell::new(None));
    let seen = observation.clone();
    let deadline = Instant::now() + Duration::from_secs(8);
    READ_ANSWER.set(Some(Box::new(move |dialog| {
        let mut text = [0u16; 128];
        let len = unsafe { GetDlgItemTextW(dialog, 106, &mut text) } as usize;
        let read = || window_local_chat_test::response_source_dialog_text(dialog, deadline);
        let open = unsafe { GetDlgItem(Some(dialog), i32::from(crate::model_dialog::OPEN_RESPONSE_SOURCE)) }.is_ok();
        let navigate = unsafe { GetDlgItem(Some(dialog), i32::from(crate::model_dialog::NAVIGATE_RESPONSE_SOURCE)) }.is_ok();
        let original = read();
        let refused = std::fs::write(path, replacement).ok().and_then(|_| read());
        seen.replace(Some((String::from_utf16_lossy(&text[..len]), open, navigate, original, refused)));
    })));
    ANSWER_DEADLINE.set(Some(deadline));
    wait_for_worker(state);
    unsafe {
        let timer = SetTimer(Some(owner), 173, 25, Some(drive_office_answer));
        assert_ne!(timer, 0);
        SendMessageW(owner, WM_TIMER, Some(WPARAM(state.model_session.test_worker().unwrap().id)), None);
        let _ = KillTimer(Some(owner), timer);
    }
    ANSWER_DEADLINE.take();
    READ_ANSWER.take();
    let (answer, open, navigate, original, refused) = observation.take().expect("actual model response window");
    assert_eq!(answer, "합성 참고 응답");
    assert!(open && !navigate, "Office excerpts are read locally without opening an editor tab");
    let (title, contents) = original.expect("approved original in a nested dialog");
    assert_eq!(title, "승인 자료 원문");
    let contents = contents.trim_end_matches("\r\n");
    let expected = expected.replace('\n', "\r\n");
    assert_eq!(contents.encode_utf16().count(), expected.encode_utf16().count());
    assert!(contents.ends_with(expected.rsplit("\r\n").next().unwrap()));
    assert_eq!(Sha256::digest(contents.as_bytes()), Sha256::digest(expected.as_bytes()));
    let (title, reason) = refused.expect("source replacement rejected in the same response window");
    assert_eq!(title, "승인 자료를 열 수 없습니다");
    assert!(reason.contains("바뀌"), "{reason}");
    assert!(!reason.contains(corpus::QUERY) && !reason.contains("REPLACED") && !reason.contains("NEW-PDF"));
}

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
    let paragraph = "앞 예산 & 😀\t뒤\nCITE-48000 WORD-LAST";
    let last_line = "\n원문 마지막 🧭";
    let line = "Only shown locally. 해당 문단에서만 읽을 수 있는 자료입니다.\n";
    let source_bytes = 2 * 1024 * 1024 + 1;
    let padding = source_bytes - paragraph.len() - last_line.len();
    let mut tail = line.repeat(padding / line.len());
    tail.push_str(&" ".repeat(padding - tail.len()));
    tail.push_str(last_line);
    assert_eq!(paragraph.len() + tail.len(), source_bytes);
    let large_word = corpus::document_with_tail(&tail);
    let word_view = format!("c.docx · 3번째 문단 · UTF-8 22..32\n\n{paragraph}{tail}");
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
    state.enable_document_tabs(owner).unwrap();
    let active = state.active_document_tab();
    let version = state.preview.borrow().document_version();
    let tab_count = state.tabs.borrow().as_ref().unwrap().session.entries().len();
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
    assert!(!state.model_session.has_request());
    assert!(observed.try_recv().is_err());
    assert_eq!(std::fs::read(&path).unwrap(), replaced);

    for case in [Pdf, Word, Excel, Cancelled, OtherChat, OtherWorkspace, ReplacedPdf, ReplacedWord, ReplacedExcel] {
        store.refresh().unwrap();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        store.apply(WorkspaceCommand::SwitchThread { workspace, thread: first }).unwrap();
        store.set_chat_model(workspace, first, store.state().revision(), Some(model.clone())).unwrap();
        std::fs::write(&path, if case == Word { &large_word } else { &word }).unwrap();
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
            let (request, server) = wire.take().expect("loopback endpoint for an approved citation");
            let request: Value = serde_json::from_slice(&request.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
            server.join().unwrap();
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
            let (selected, replacement, text) = match case {
                Pdf => (&pdf_path, &updated_pdf, "b.pdf · 3쪽 · UTF-8 0..10\n\nCITE-48000 PDF-LAST"),
                Word => (&path, &replaced, word_view.as_str()),
                Excel => (&workbook_path, &updated_workbook, "a.xlsx · 현행 시트 C10 셀 · UTF-8 7..17\n\n열째 CITE-48000"),
                _ => unreachable!(),
            };
            let before = store.state().thread(workspace, first).unwrap().messages().len();
            review_office_answer(owner, state, selected.clone(), replacement.clone(), text);
            assert_eq!(state.active_document_tab(), active);
            assert_eq!(state.tabs.borrow().as_ref().unwrap().session.entries().len(), tab_count);
            assert!(state.preview.borrow().is_current_version(version));
            store.refresh().unwrap();
            let messages = store.state().thread(workspace, first).unwrap().messages();
            assert_eq!(messages[before..].iter().map(|entry| entry.text()).collect::<Vec<_>>(), ["합성 질문", "합성 참고 응답"]);
        } else {
            assert!(wire.take().is_none());
            assert!(!state.model_session.has_request(), "{case:?}");
            assert!(observed.try_recv().is_err(), "{case:?}");
        }
        assert_eq!(&std::fs::read(&path).unwrap(), if matches!(case, Word | ReplacedWord) { &replaced } else { &word });
        assert_eq!(&std::fs::read(&pdf_path).unwrap(), if matches!(case, Pdf | ReplacedPdf) { &updated_pdf } else { &pdf });
        assert_eq!(&std::fs::read(&workbook_path).unwrap(),
            if matches!(case, Excel | ReplacedExcel) { &updated_workbook } else { &workbook });
    }
    FIXTURE.take();
}
