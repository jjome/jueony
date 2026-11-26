use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_n009_stored_sum_refresh_uses_a_local_plan() {
    use super::super::super::window_tabs_test::click_table_cell;
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText, TableFormulaFill, TablePrecision, TextPosition};
    use std::fs;

    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};

    on_test_desktop("OpenAiStoredSum", |desktop| {
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(owner)) };
        window.draw_initial_frame().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("documents");
        fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(dir.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(original_workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "월 채우기".into() }).unwrap()
        else { panic!("source workspace was not created") };
        store.set_work_root(original_workspace, Some(&root)).unwrap();
        let WorkspaceChange::WorkspaceCreated(other_workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무".into() }).unwrap()
        else { panic!("second workspace was not created") };
        let thread = store.state().workspace(original_workspace).unwrap().active_thread();
        store.set_chat_model(original_workspace, thread, store.state().revision(),
            Some(ModelSelection::openai(MODEL.into()).unwrap())).unwrap();
        let switch = |workspace| WorkspaceStore::open(dir.path()).unwrap()
            .apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: dir.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.last_provider.set(ProviderId::OpenAiResponses);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: MODEL.into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let policy = dir.path().join("policy.json");
        fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":ModelSelection::openai(MODEL.into()).unwrap().destination(),
            "uploads":["prompt"],
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let invoke = || menu(owner, MenuCommand::ModelStoredSum);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for scenario in ["apply", "apply-single-cell", "dependent", "invalid", "readonly", "deny-send", "decline", "forged", "duplicate",
                "late-selection", "late-tab", "late-source", "send-workspace", "result-workspace",
                "late-workspace", "late-revision", "late-protection", "late-lock"]
            {
                if format == DocumentFormat::Hwp && !matches!(scenario, "apply" | "apply-single-cell") { continue; }
                switch(original_workspace);
                let mut seed = jueony_editor_native::open();
                let blank = seed.create_document().unwrap();
                let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
                let mut version = seed.insert_table(blank, at, 3, 3).unwrap();
                let table = (0..3).find_map(|index| seed.tables(version, Paragraph { section: 0, index }).ok()?.first().copied()).unwrap();
                let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
                let single = matches!(scenario, "apply-single-cell" | "late-selection");
                let (formula, stored, calculated) = if single { ("=SUM(A2)", "4.00", "40.00") }
                    else { ("=SUM(A1:A2)", "6.00", "42.00") };
                for (address, replacement) in [(cell(0, 0), "2"), (cell(1, 0), "4"),
                    (cell(0, 2), "오른쪽보존"), (cell(2, 2), "이웃보존")] {
                    version = seed.replace_cell_text(ReplaceCellText {
                        version, range: CellTextRange { paragraph: address, bytes: 0..0 }, replacement,
                    }).unwrap().version;
                }
                version = seed.fill_table_formulas(version, TableFormulaFill {
                    first: cell(0, 1), through: (0, 1), template: formula, precision: TablePrecision::TwoDecimals, group_thousands: false,
                }).unwrap();
                if scenario == "dependent" {
                    version = seed.fill_table_formulas(version, TableFormulaFill {
                        first: cell(1, 1), through: (1, 1), template: "=SUM(B1:B1)", precision: TablePrecision::TwoDecimals, group_thousands: false,
                    }).unwrap();
                }
                version = seed.replace_cell_text(ReplaceCellText {
                    version, range: CellTextRange { paragraph: cell(1, 0), bytes: 0..1 }, replacement: "40",
                }).unwrap().version;
                let bytes = seed.encode_document(version, format).unwrap();
                let path = root.join(format!("{scenario}.{ext}"));
                fs::write(&path, &bytes).unwrap();
                let loaded = seed.open_file(path.clone()).unwrap();
                assert_eq!(seed.stored_formula_parts(loaded, cell(0, 1)), Some((formula, "%.2f", stored)));
                if format == DocumentFormat::Hwpx && scenario != "dependent" {
                    let plan = seed.preview_stored_sum_refresh(loaded, cell(0, 1)).expect("fixture must contain a refreshable saved SUM");
                    assert_eq!((plan.stored(), plan.calculated()), (stored, calculated));
                }
                println!("{ext}/{scenario}: fixture verified");
                assert!(state.create_document_tab(owner, Some(path.clone())));
                click_table_cell(&window, 0, if scenario == "invalid" { 0 } else { 2 }, false);
                let current = || state.preview.borrow().page_with_version().unwrap().0;
                let before = current();
                if format == DocumentFormat::Hwp || matches!(scenario, "dependent" | "invalid" | "readonly" | "deny-send" | "send-workspace") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    OPENAI_WIRE.set(Some(listener.local_addr().unwrap().port()));
                    if scenario == "readonly" {
                        let mut permissions = fs::metadata(&path).unwrap().permissions();
                        permissions.set_readonly(true);
                        fs::set_permissions(&path, permissions).unwrap();
                    }
                    if scenario == "deny-send" {
                        decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke);
                    } else if scenario == "send-workspace" {
                        let profile = dir.path().to_owned();
                        with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, Some(Box::new(move || {
                            WorkspaceStore::open(&profile).unwrap()
                                .apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
                        })), invoke);
                        assert!(state.preview.borrow().notice().unwrap().contains("전송하지 않았습니다"));
                    } else {
                        invoke();
                    }
                    assert!(OPENAI_WIRE.take().is_some());
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    if scenario == "readonly" {
                        let metadata = fs::metadata(&path).unwrap();
                        assert!(metadata.permissions().readonly());
                        let mut permissions = metadata.permissions();
                        permissions.set_readonly(false);
                        fs::set_permissions(&path, permissions).unwrap();
                    }
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(current(), before);
                    assert_eq!(fs::read(&path).unwrap(), bytes);
                    println!("{ext}/{scenario}: blocked before transmission");
                    continue;
                }
                let call = json!({
                    "type":"function_call","status":"completed","call_id":"month_fill",
                    "name":"refresh_stored_sum","arguments": if scenario == "forged" { "{\"slot\":0,\"row\":1,\"formula\":\"=999\"}" } else { "{\"slot\":0}" },
                });
                let calls = if scenario == "duplicate" { vec![call.clone(), call] } else { vec![call] };
                let reply = json!({"status":"completed","output":calls}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], jueony_editor_native::model_runtime::OpenAiResponses::STORED_SUM_PROMPT);
                assert_eq!(payload["tools"][0]["name"], "refresh_stored_sum");
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
                for local in [formula, calculated, stored, "2열", "오른쪽보존", "이웃보존"] {
                    assert!(!payload.to_string().contains(local));
                }
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "result-workspace" { switch(other_workspace); }
                let apply = matches!(scenario, "apply" | "apply-single-cell");
                let approve = apply || scenario.starts_with("late-");
                REVIEW_ACTION.set(Some((approve, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
                assert!(!state.file_prompt.get(), "{ext}/{scenario}: response must leave the window usable");
                let rejected_reply = matches!(scenario, "forged" | "duplicate" | "result-workspace");
                assert_eq!(REVIEW_ACTION.take().is_some(), rejected_reply);
                if !rejected_reply {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains(formula) && old.contains(stored) && old.contains("2열"));
                    assert!(new.contains(formula) && new.contains(calculated) && new.contains("2열"));
                }
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, approve);
                match scenario {
                    "late-source" => {
                        let displaced = path.with_extension(format!("{ext}.displaced"));
                        fs::rename(&path, &displaced).unwrap();
                        fs::copy(displaced, &path).unwrap();
                    }
                    "late-selection" => {
                        click_table_cell(&window, 1, 2, false);
                        assert!(state.preview.borrow().text_snapshot().unwrap().text.is_empty());
                    }
                    "late-tab" => assert!(state.create_document_tab(owner, None)),
                    "late-workspace" => { switch(other_workspace); }
                    "late-revision" => {
                        switch(other_workspace);
                        switch(original_workspace);
                        assert_eq!(WorkspaceStore::open(dir.path()).unwrap().state().active_workspace(), Some(original_workspace));
                    }
                    "late-protection" => {
                        let store = WorkspaceStore::open(dir.path()).unwrap();
                        let revision = store.state().revision();
                        let workspace_root = store.state().workspace(original_workspace).unwrap().work_root().unwrap();
                        let service = WorkspaceMutations::for_workspace(workspace_root, dir.path(), original_workspace).unwrap();
                        let relative = FolderRelativePath::parse(std::path::Path::new(path.file_name().unwrap())).unwrap();
                        service.protect_file(&relative, true).unwrap();
                        assert_eq!(WorkspaceStore::open(dir.path()).unwrap().state().revision(), revision);
                        assert!(!state.active_document_allows_cell_edit());
                    }
                    _ => {}
                }
                let captured = current();
                if scenario == "late-lock" {
                    let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                    service.with_write_lock(|| unsafe { DispatchMessageW(&msg); });
                    unsafe { DispatchMessageW(&msg); }
                } else if queued {
                    unsafe { DispatchMessageW(&msg); DispatchMessageW(&msg); }
                }
                if matches!(scenario, "late-workspace" | "late-revision" | "late-protection" | "late-lock" | "late-tsf-pending") {
                    assert_eq!(state.preview.borrow().notice(), Some("검토하던 업무나 표 편집 상태가 바뀌었습니다."));
                    assert!(!state.model_session.has_review());
                }
                let has = |text: &str| state.preview.borrow().page().unwrap().text.iter().any(|run| run.text == text);
                if apply {
                    assert_eq!(current().revision, before.revision + 1);
                    assert!(has(calculated) && !has(stored));
                    menu(owner, MenuCommand::Undo);
                    assert!(has(stored) && !has(calculated));
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                    menu(owner, MenuCommand::Redo);
                    let output = dir.path().join(format!("approved-{scenario}.hwpx"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let mut reopened = jueony_editor_native::open();
                    let version = reopened.open_file(output).unwrap();
                    assert_eq!(reopened.stored_formula_parts(version, cell(0, 1)), Some((formula, "%.2f", calculated)));
                    for (address, value) in [(cell(0, 0), "2"), (cell(1, 0), "40"),
                        (cell(0, 2), "오른쪽보존"), (cell(2, 2), "이웃보존")] {
                        assert_eq!(reopened.cell_paragraph(version, address), Ok(value));
                    }
                } else {
                    assert_eq!(current(), captured);
                    assert!(!has(calculated));
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(current(), captured);
                }
                assert_eq!(fs::read(&path).unwrap(), bytes);
                println!("{ext}/{scenario}: stored sum boundary verified");
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}
