use super::*;

#[path = "../tests/support/excel_fixture.rs"]
mod excel;
#[path = "../tests/support/pdf_fixture.rs"]
mod pdf;
#[path = "../tests/support/word_fixture.rs"]
mod word;

#[test]
#[ignore = "requires an isolated Win32 desktop and loopback sockets"]
fn native_openai_reference_uses_only_the_approved_open_tab_excerpt() {
    on_test_desktop("OpenAiOpenedReference", |_| {
        use serde_json::{Value, json};

        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked");
        std::fs::create_dir(&linked).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store
            .apply(WorkspaceCommand::CreateWorkspace { name: "합성 열린 문서" }).unwrap()
        else { panic!("workspace") };
        store.attach_folder(workspace, &linked).unwrap();
        let provider = ProviderId::OpenAiResponses;
        let model = ModelSelection::openai("synthetic-open-reference".into()).unwrap();
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        store.set_chat_model(workspace, thread, store.state().revision(), Some(model.clone())).unwrap();

        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let at = jueony_editor_native::TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let saved = editor.paste_body(blank, at, at, "SAVED-101 PRIVATE-NEIGHBOR").unwrap().version;
        let bytes = editor.encode_document(saved, DocumentFormat::Hwpx).unwrap();
        let path = linked.join("active.hwpx");
        std::fs::write(&path, &bytes).unwrap();
        let (sent, observed) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        state.enable_document_tabs(owner).unwrap();
        assert!(state.create_document_tab(owner, Some(path.clone())));
        state.preview.borrow_mut().replace_all_search_matches("SAVED-101", "LIVE-303");
        let live = state.preview.borrow().dirty_version().unwrap();
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.name().into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let review = pdf_driver::Scenario {
            files: 1, hits: 1, selection: 0, expected_rows: &[], verify_stale_query: false,
            insufficient_status: None, needle: "LIVE-303", label: "active.hwpx",
            location: "1구역 본문 1번째 문단", excluded: &["SAVED-101", "PRIVATE-NEIGHBOR"],
        };
        let search = pdf_driver::Scenario { label: "열린 문서", ..review };
        let wire = std::rc::Rc::new(RefCell::new(None));
        let delivered = wire.clone();
        let (_, visited) = with_review_driver(owner, provider, Some(model.name()), None, None, || {
            pdf_driver::with_refreshed_selection(|_| true, Some(review), || {
                pdf_driver::drive_reference(owner, search, move || {
                    delivered.replace(Some(queue_openai_reference_response()));
                    true
                }, || menu(owner, MenuCommand::ModelWithReference))
            })
        });
        assert_eq!(visited, 3);
        let (id, worker) = state.model_session.take_test_worker().unwrap();
        unsafe { let _ = KillTimer(Some(owner), id); }
        let (received, server) = wire.take().unwrap();
        let request: Value = serde_json::from_slice(&received.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
        server.join().unwrap();
        assert!(matches!(worker.finish().unwrap().unwrap(), ModelOutput::Text(_)));
        assert!(request.get("tools").is_none());
        assert_eq!(request["input"][0]["role"], "user");
        let content = request["input"][0]["content"].as_array().unwrap();
        assert_eq!(content.len(), 2);
        assert_eq!(content[0]["text"], "합성 질문");
        assert_eq!(serde_json::from_str::<Value>(content[1]["text"].as_str().unwrap()).unwrap(), json!({
            "type": "jueony_reference_data", "citations": [{
                "label": "active.hwpx", "location": {"kind":"body","section":0,"paragraph":0},
                "bytes": {"start":0,"end":8}, "excerpt": "LIVE-303"
            }]
        }));
        assert!(observed.try_recv().is_err());
        assert!(state.preview.borrow().is_current_version(live));
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        FIXTURE.take();
    });
}

#[test]
#[ignore = "requires isolated Win32 desktop and trusted local pdftotext"]
fn native_version_conflict_and_insufficient_evidence() {
    on_test_desktop("ReferenceEvidence", |_| exercise_evidence());
}

fn exercise_evidence() {
    use serde_json::{Value, json};

    let evaluation: Value = serde_json::from_str(include_str!("../../../fixtures/rag-evaluation/evaluation-cases.json")).unwrap();
    for (id, date) in [("old-end", "2026-11-30"), ("current-end", "2026-12-18")] {
        let case = evaluation["cases"].as_array().unwrap().iter().find(|case| case["id"] == id).unwrap();
        assert_eq!(case["expectedEvidence"][0], date);
    }

    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    let sources = [
        ("a-구본.pdf", pdf::document("COMPLETION 2026-11-30", "FY2026 POLICY DETAIL NOT PROVIDED")),
        ("b-확정.docx", word::package(&word::XML.replace("미선택 예산 &amp; 😀", "COMPLETION 2026-12-18"))),
        ("c-재공고.xlsx", excel::fixture_with_text("worksheets/current.xml", "이전", "51000", "COMPLETION 2026-12-22")),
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
        ("COMPLETION", conflict_rows, "판본과 근거 위치를 확인"),
        ("2026-12-24", &[][..], "자료 부족"),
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
        assert!(!state.model_session.has_request(), "{query}");
        assert!(observed.try_recv().is_err(), "{query}");
        assert!(OPENAI_WIRE.get().is_none(), "{query}");
    }

    for (query, label, location, address, excluded) in [
        ("COMPLETION 2026-11-30", "a-구본.pdf", "1쪽", json!({"kind":"pdf_page","page":1}),
            &["확정", "재공고", "2026-12-18", "2026-12-22"][..]),
        ("COMPLETION 2026-12-18", "b-확정.docx", "1번째 문단", json!({"kind":"word_paragraph","paragraph":1}),
            &["구본", "재공고", "2026-11-30", "2026-12-22"][..]),
        ("COMPLETION 2026-12-22", "c-재공고.xlsx", "현행!C1", json!({"kind":"excel_cell","sheet":"현행","cell":"C1"}),
            &["구본", "확정", "2026-11-30", "2026-12-18"][..]),
    ] {
        let scenario = pdf_driver::Scenario {
            files: 3, hits: 1, selection: 0, expected_rows: &[],
            verify_stale_query: true, insufficient_status: None, needle: query, label, location, excluded,
        };
        if label.ends_with(".docx") {
            use jueony_editor_native::temporary_references::TemporaryReferenceError;
            let hold = || {
                let ((store, reference, approved), visited) = pdf_driver::drive_reference(owner, scenario, || true, || {
                    let (mut store, source) = open_reference_source(owner).unwrap().unwrap();
                    let SelectedReference::Word { reference, citation } = source else { panic!("Word source") };
                    let review = reference.capture_review(&mut store, &model, &[citation]).unwrap();
                    let approved = crate::reference_review_dialog::confirm_word_reference_transfer(owner, review)
                        .unwrap().unwrap();
                    (store, reference, approved)
                });
                assert_eq!(visited, 3);
                (store, reference, approved)
            };
            let (mut old_store, old_reference, changed_token) = hold();
            let (_, _, retained_token) = hold();
            let path = linked.join(label);
            let original = std::fs::read(&path).unwrap();
            let updated = word::package(&word::XML
                .replace("미선택 예산 &amp; 😀", query)
                .replace("다음 줄", "갱신한 본문"));
            std::fs::write(&path, updated).unwrap();
            assert!(matches!(old_reference.consume_approval(&mut old_store, &model, changed_token),
                Err(TemporaryReferenceError::SourceChanged)));
            let (mut fresh_store, fresh_reference, fresh_token) = hold();
            assert!(matches!(fresh_reference.consume_approval(&mut fresh_store, &model, retained_token),
                Err(TemporaryReferenceError::Index(jueony_editor_native::reference_index::ReferenceError::StaleCitation))));
            assert!(fresh_reference.consume_approval(&mut fresh_store, &model, fresh_token).is_ok());
            assert!(!state.model_session.has_request());
            assert!(observed.try_recv().is_err());
            std::fs::write(path, original).unwrap();
        }
        let wire = std::rc::Rc::new(RefCell::new(None));
        let delivered = wire.clone();
        let (_, visited) = with_review_driver(owner, provider, Some(model.name()), None, None, || {
            pdf_driver::drive_reference(owner, scenario, move || {
                delivered.replace(Some(queue_openai_reference_response()));
                true
            }, || menu(owner, MenuCommand::ModelWithReference))
        });
        assert_eq!(visited, 3, "{query}");
        let (id, worker) = state.model_session.take_test_worker().expect("explicitly selected version worker");
        unsafe { let _ = KillTimer(Some(owner), id); }
        let (received, server) = wire.take().unwrap();
        let request: Value = serde_json::from_slice(&received.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
        server.join().unwrap();
        let crate::model_job::ModelOutput::Text(outcome) = worker.finish().unwrap().unwrap()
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


#[test]
#[ignore = "requires an isolated Win32 desktop"]
fn native_linked_reference_refresh_dispatch() {
    on_test_desktop("LinkedReferenceRefresh", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked");
        std::fs::create_dir(&linked).unwrap();
        let path = linked.join("sample.hwpx");
        let encode = |text| {
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: text,
            }).unwrap();
            editor.encode_document(version, DocumentFormat::Hwpx).unwrap()
        };
        std::fs::write(&path, encode("ORIGINAL")).unwrap();
        let replacement = encode("REPLACED");
        let (sent, observed) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "연결 폴더 증분" }).unwrap()
        else { panic!("workspace") };
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        store.attach_folder(workspace, &linked).unwrap();
        let model = ModelSelection::openai("synthetic-linked-refresh".into()).unwrap();
        store.set_chat_model(workspace, thread, store.state().revision(), Some(model.clone())).unwrap();
        window.state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: model.name().into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });

        let scenario = pdf_driver::Scenario {
            files: 1, hits: 1, selection: 0, expected_rows: &[], verify_stale_query: false,
            insufficient_status: None, needle: "ORIGINAL", label: "sample.hwpx",
            location: "1구역 본문 1번째 문단", excluded: &[],
        };
        let (source_path, expected_bytes) = (path.clone(), replacement.clone());
        let (_, visited) = pdf_driver::with_background_search(|| {
            pdf_driver::drive_refresh_and_cancel(owner, scenario,
                move || std::fs::write(path, replacement).is_ok(), "REPLACED",
                || menu(owner, MenuCommand::ModelWithReference))
        });
        assert_eq!(visited, 2);
        assert!(!window.state.model_session.has_request());
        assert!(!window.state.model_session.has_review());
        assert_eq!(std::fs::read(source_path).unwrap(), expected_bytes);
        assert!(observed.try_recv().is_err());
        FIXTURE.take();
        println!("Win32 linked source: stale selection refused, new excerpt displayed, cancellation dispatched nothing");
    });
}

#[test]
#[ignore = "requires an isolated Win32 desktop"]
fn native_three_source_auto_refresh_keeps_order_and_recovers_from_budget_stop() {
    on_test_desktop("ThreeSourceRefresh", |_| {
        use std::{fs::{self, FileTimes, OpenOptions}, io::Write, rc::Rc};
        use windows::Win32::UI::{
            Input::KeyboardAndMouse::IsWindowEnabled,
            WindowsAndMessaging::{GetWindowTextLengthW, LBN_SELCHANGE, LB_GETCOUNT, LB_GETTEXT},
        };
        const QUERY: &str = "N035-TOKEN";
        const BEFORE: &str = "N035-TOKEN BEFORE";
        const AFTER: &str = "N035-TOKEN AFTER!";
        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked");
        fs::create_dir(&linked).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "세 자료 자동 갱신" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &linked).unwrap();
        let paths = ["a.hwp", "b.hwpx", "c.xlsx"].map(|name| linked.join(name));
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let at = jueony_editor_native::TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let doc = editor.paste_body(blank, at, at, QUERY).unwrap().version;
        let mut old = excel::fixture_with_text("worksheets/current.xml", "이전", "100", BEFORE);
        let mut new = excel::fixture_with_text("worksheets/current.xml", "이전", "100", AFTER);
        let size = old.len().max(new.len());
        old.resize(size, 0);
        new.resize(size, 0);
        let mut bytes = [
            editor.encode_document(doc, DocumentFormat::Hwp).unwrap(),
            editor.encode_document(doc, DocumentFormat::Hwpx).unwrap(), old,
        ];
        for (path, data) in paths.iter().zip(&bytes) { fs::write(path, data).unwrap(); }
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let (sent, received) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));
        let scenario = pdf_driver::Scenario {
            files: 3, hits: 3, selection: 2, expected_rows: &[], verify_stale_query: false,
            insufficient_status: None, needle: QUERY, label: "c.xlsx", location: "현행!C1", excluded: &[],
        };
        let report = Rc::new(RefCell::new(None));
        let result = report.clone();
        let (_, visited) = pdf_driver::with_background_search(|| {
            pdf_driver::with_selected_search(move |dialog| {
                *result.borrow_mut() = Some(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let item = |id| unsafe { GetDlgItem(Some(dialog), id) }.unwrap();
                    let text = |id| {
                        let control = item(id);
                        let mut buffer = vec![0; unsafe { GetWindowTextLengthW(control) } as usize + 1];
                        let n = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(control, &mut buffer) };
                        String::from_utf16_lossy(&buffer[..n as usize])
                    };
                    let command = |id: u16, notification: u32| unsafe {
                        SendMessageW(dialog, WM_COMMAND,
                            Some(WPARAM(usize::from(id) | ((notification as usize) << 16))),
                            Some(LPARAM(item(i32::from(id)).0 as isize)))
                    };
                    let tick = |id| unsafe { SendMessageW(dialog, WM_TIMER, Some(WPARAM(id)), None) };
                    let rows = || {
                        let list = item(109);
                        let n = unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0 as usize;
                        (0..n).map(|index| {
                            let mut buffer = [0u16; 512];
                            let n = unsafe { SendMessageW(list, LB_GETTEXT, Some(WPARAM(index)), Some(LPARAM(buffer.as_mut_ptr() as isize))) }.0;
                            String::from_utf16_lossy(&buffer[..n as usize])
                        }).collect::<Vec<_>>()
                    };
                    let select = |index| {
                        unsafe { SendMessageW(item(109), LB_SETCURSEL, Some(WPARAM(index)), None) };
                        command(109, LBN_SELCHANGE);
                    };
                    let original = |index| { select(index); command(117, 0); text(110) };
                    let wait_until = |condition: &dyn Fn() -> bool| {
                        let deadline = Instant::now() + Duration::from_secs(8);
                        while !condition() {
                            tick(1);
                            assert!(Instant::now() < deadline, "search status: {}", text(100));
                            std::thread::sleep(Duration::from_millis(5));
                        }
                    };
                    let assert_withdrawn = || {
                        assert!(rows().is_empty());
                        assert!(text(110).is_empty());
                        assert!(!unsafe { IsWindowEnabled(item(IDOK.0)) }.as_bool());
                    };
                    let start = rows();
                    assert_eq!(start.len(), 3);
                    assert!(start[0].starts_with("a.hwp") && start[1].starts_with("b.hwpx") && start[2].starts_with("c.xlsx"), "{start:?}");
                    assert_eq!(original(2), BEFORE);
                    let modified = fs::metadata(&paths[2]).unwrap().modified().unwrap();
                    // Drive the real HWND hint and completion timers, leaving the 5 s fallback idle.
                    let deadline = Instant::now() + Duration::from_secs(8);
                    while !rows().is_empty() {
                        if let Ok(mut file) = OpenOptions::new().write(true).truncate(true).open(&paths[2]) {
                            file.write_all(&new).unwrap();
                            file.set_times(FileTimes::new().set_modified(modified)).unwrap();
                        }
                        tick(3);
                        tick(1);
                        assert!(Instant::now() < deadline, "observer did not schedule a probe: {}", text(100));
                        std::thread::sleep(Duration::from_millis(30));
                    }
                    assert_eq!(fs::metadata(&paths[2]).unwrap().modified().unwrap(), modified);
                    assert_eq!(fs::metadata(&paths[2]).unwrap().len(), size as u64);
                    bytes[2] = new;
                    assert_withdrawn();
                    wait_until(&|| rows().len() == 3);
                    assert_eq!(rows(), start);
                    assert_eq!(original(2), AFTER);
                    assert_eq!(fs::read(&paths[0]).unwrap(), bytes[0]);
                    assert_eq!(fs::read(&paths[1]).unwrap(), bytes[1]);

                    let unselected = paths[0].with_file_name("outside-selection.hwp");
                    fs::write(&unselected, &bytes[0]).unwrap();
                    for _ in 0..10 {
                        let started = Instant::now();
                        tick(3);
                        assert!(started.elapsed() < Duration::from_secs(1));
                        tick(1);
                        assert_eq!(rows(), start);
                        std::thread::sleep(Duration::from_millis(25));
                    }
                    fs::remove_file(unselected).unwrap();

                    // A relocated watched directory may still emit events. Those events
                    // cannot refresh the replacement root. Force the fallback tick explicitly.
                    let root = paths[0].parent().unwrap();
                    let retired = root.with_file_name("retired-linked-directory");
                    let deadline = Instant::now() + Duration::from_secs(8);
                    while fs::rename(root, &retired).is_err() {
                        tick(1);
                        assert!(Instant::now() < deadline);
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    fs::create_dir(root).unwrap();
                    bytes[2] = excel::fixture_with_text("worksheets/current.xml", "이전", "100", BEFORE);
                    for (path, data) in paths.iter().zip(&bytes) { fs::write(path, data).unwrap(); }
                    fs::write(retired.join("c.xlsx"), b"retired-directory-event").unwrap();
                    for _ in 0..12 {
                        tick(3);
                        tick(1);
                        assert_eq!(rows(), start);
                        std::thread::sleep(Duration::from_millis(25));
                    }
                    tick(2);
                    wait_until(&|| rows().is_empty());
                    tick(2);
                    wait_until(&|| rows().len() == 3);
                    assert_eq!(rows(), start);
                    assert_eq!(original(2), BEFORE);

                    fs::remove_file(&paths[0]).unwrap();
                    tick(2);
                    wait_until(&|| rows().is_empty());
                    tick(2);
                    wait_until(&|| rows().len() == 2);
                    assert_eq!(rows(), start[1..]);
                    fs::write(&paths[0], &bytes[0]).unwrap();
                    for path in &paths {
                        OpenOptions::new().write(true).open(path).unwrap().set_len(22 * 1024 * 1024).unwrap();
                    }
                    tick(2);
                    wait_until(&|| text(100).contains("자동 갱신 읽기 한도"));
                    assert_withdrawn();
                    assert!(unsafe { IsWindowEnabled(item(116)) }.as_bool());
                    for (path, data) in paths.iter().zip(&bytes) { fs::write(path, data).unwrap(); }
                    command(116, 0);
                    wait_until(&|| rows().len() == 3);
                    assert_eq!(rows(), start);
                    assert_eq!(original(2), BEFORE);

                    store.detach_folder(workspace, folder).unwrap();
                    let deadline = Instant::now() + Duration::from_secs(5);
                    while !rows().is_empty() {
                        tick(3);
                        assert!(Instant::now() < deadline, "idle observer did not notice revocation");
                        std::thread::sleep(Duration::from_millis(25));
                    }
                    assert_withdrawn();
                    tick(2);
                    tick(1);
                    assert_withdrawn();
                    for (path, data) in paths.iter().zip(&bytes) { assert_eq!(&fs::read(path).unwrap(), data); }
                })));
            }, || pdf_driver::drive_reference(owner, scenario, || false,
                || menu(owner, MenuCommand::ModelWithReference)))
        });
        assert_eq!(visited, 2);
        if let Err(error) = report.borrow_mut().take().unwrap() { std::panic::resume_unwind(error); }
        let mut reopened = WorkspaceStore::open(scratch.path()).unwrap();
        reopened.attach_folder(workspace, &linked).unwrap();
        let close_started = Rc::new(Cell::new(None));
        let before_close = close_started.clone();
        let (_, visited) = pdf_driver::with_background_search(|| {
            pdf_driver::with_selected_search(move |_| {
                // Leave the new watcher waiting for a change while the HWND is closed.
                std::thread::sleep(Duration::from_millis(150));
                before_close.set(Some(Instant::now()));
            }, || pdf_driver::drive_reference(owner, scenario, || false,
                || menu(owner, MenuCommand::ModelWithReference)))
        });
        assert_eq!(visited, 2);
        assert!(close_started.get().unwrap().elapsed() < Duration::from_secs(1));
        assert!(!window.state.model_session.has_request());
        assert!(received.try_recv().is_err());
        FIXTURE.take();
    });
}
