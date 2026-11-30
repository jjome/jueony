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
        let invoke_edit = || menu(owner, MenuCommand::ModelStoredFormulaEdit);
        switch(original_workspace);
        exercise_verified_hwp_copy(&window, &root);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for scenario in ["apply", "apply-single-cell", "apply-selected", "apply-average", "edit", "dependent", "invalid", "readonly", "deny-send", "decline", "forged", "duplicate",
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
                    else if scenario == "apply-average" { ("=AVERAGE(A1:A2)", "3.00", "21.00") }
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
                    let plan = seed.preview_stored_direct_formula_refresh(loaded, cell(0, 1)).expect("fixture must contain a refreshable saved formula");
                    assert_eq!((plan.stored(), plan.calculated()), (stored, calculated));
                }
                println!("{ext}/{scenario}: fixture verified");
                assert!(state.create_document_tab(owner, Some(path.clone())));
                click_table_cell(&window, 0, match scenario { "invalid" => 0, "apply-selected" => 1, _ => 2 }, false);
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
                // The edit scenario lets the model propose a direct AVERAGE with one decimal.
                let editing = scenario == "edit";
                let (tool, arguments) = if editing {
                    ("edit_stored_table_formula", "{\"slot\":0,\"expression\":\"=AVERAGE(A1:A2)\",\"format\":\"%.1f\"}")
                } else if scenario == "forged" {
                    ("refresh_stored_sum", "{\"slot\":0,\"row\":1,\"formula\":\"=999\"}")
                } else {
                    ("refresh_stored_sum", "{\"slot\":0}")
                };
                let (final_formula, final_format, shown) = if editing { ("=AVERAGE(A1:A2)", "%.1f", "21.0") }
                    else { (formula, "%.2f", calculated) };
                let call = json!({
                    "type":"function_call","status":"completed","call_id":"month_fill",
                    "name":tool,"arguments":arguments,
                });
                let calls = if scenario == "duplicate" { vec![call.clone(), call] } else { vec![call] };
                let reply = json!({"status":"completed","output":calls}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                if editing {
                    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke_edit);
                } else {
                    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                }
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["tools"][0]["name"], tool);
                assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
                if editing {
                    // Only the current expression and its format leave the computer, never cell values.
                    let input = payload["input"].as_str().unwrap();
                    assert!(input.starts_with(jueony_editor_native::model_runtime::OpenAiResponses::STORED_FORMULA_EDIT_PROMPT));
                    assert!(input.contains(formula) && input.contains("%.2f"));
                    assert_eq!(payload["tools"][0]["parameters"]["required"], json!(["slot", "expression", "format"]));
                } else {
                    assert_eq!(payload["input"], jueony_editor_native::model_runtime::OpenAiResponses::STORED_SUM_PROMPT);
                    assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                    assert!(!payload.to_string().contains(formula));
                }
                for local in [calculated, stored, "2열", "오른쪽보존", "이웃보존"] {
                    assert!(!payload.to_string().contains(local));
                }
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "result-workspace" { switch(other_workspace); }
                let apply = matches!(scenario, "apply" | "apply-single-cell" | "apply-selected" | "apply-average" | "edit");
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
                    assert!(new.contains(final_formula) && new.contains(shown) && new.contains("2열"));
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
                    assert!(has(shown) && !has(stored));
                    menu(owner, MenuCommand::Undo);
                    assert!(has(stored) && !has(shown));
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                    menu(owner, MenuCommand::Redo);
                    let output = dir.path().join(format!("approved-{scenario}.hwpx"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let mut reopened = jueony_editor_native::open();
                    let version = reopened.open_file(output).unwrap();
                    assert_eq!(reopened.stored_formula_parts(version, cell(0, 1)), Some((final_formula, final_format, shown)));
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

fn exercise_verified_hwp_copy(window: &Window, directory: &std::path::Path) {
    use crate::file_dialog::modal_test::FORM_SAVE_REQUEST;
    use crate::window::window_tabs_test::click_table_cell;
    use jueony_editor_native::{CellParagraph, Paragraph};
    use sha2::{Digest, Sha256};

    let state = &window.state;
    let hwnd = window.hwnd;
    let bytes = include_bytes!("../tests/fixtures/n009-verified-sum-copy.hwp");
    assert_eq!(format!("{:x}", Sha256::digest(bytes)), "6edce8c3ee2498f02a934d41cd474dc39aace1baeb21d9a0e236da7d270c31a6");
    let source = directory.join("agent-sum-source.hwp");
    std::fs::write(&source, bytes).unwrap();
    let mut editor = jueony_editor_native::open();
    let original = editor.open_file(source.clone()).unwrap();
    let source_evidence = editor.verified_streaming_view_source(original).unwrap();
    assert!(state.create_document_tab(hwnd, Some(source.clone())));
    window.draw_initial_frame().unwrap();
    click_table_cell(window, 0, 2, false);
    let version = state.preview.borrow().document_version();
    let tab = state.active_document_tab();
    let invoke = || menu(hwnd, MenuCommand::ModelStoredSum);

    let no_send = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    no_send.set_nonblocking(true).unwrap();
    OPENAI_WIRE.set(Some(no_send.local_addr().unwrap().port()));
    decline_network_review(hwnd, ProviderId::OpenAiResponses, MODEL, invoke);
    assert!(OPENAI_WIRE.take().is_some());
    assert_eq!(no_send.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);

    for scenario in ["decline-review", "cancel-destination", "save", "stale-source"] {
        let result = directory.join(format!("agent-sum-{scenario}.hwp"));
        let reply = json!({"status":"completed","output":[{
            "type":"function_call","status":"completed","call_id":"sum_copy",
            "name":"refresh_stored_sum","arguments":"{\"slot\":0}"
        }]}).to_string();
        let (port, wire, server) = openai_server(reply.into_bytes(), false);
        OPENAI_WIRE.set(Some(port));
        with_review_driver(hwnd, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
        let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
        server.join().unwrap();
        assert_eq!(payload["input"], jueony_editor_native::model_runtime::OpenAiResponses::STORED_SUM_PROMPT);
        assert_eq!(payload["tools"][0]["name"], "refresh_stored_sum");
        assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
        assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
        assert!(!payload.to_string().contains("=SUM(A1:A2)") && !payload.to_string().contains("agent-sum-source.hwp"));
        wait_for_worker(state);
        let worker = state.model_session.test_worker().unwrap().id;
        let approved = scenario != "decline-review";
        REVIEW_ACTION.set(Some((approved, Instant::now() + Duration::from_secs(5))));
        let timer = unsafe { SetTimer(Some(hwnd), 127, 25, Some(drive_bookmark_dialog)) };
        assert_ne!(timer, 0);
        unsafe { SendMessageW(hwnd, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(hwnd), timer); }
        assert!(REVIEW_ACTION.take().is_none() && !state.file_prompt.get(), "{scenario}");
        let [_, old, new] = OBSERVED.take().unwrap();
        assert!(old.contains("=SUM(A1:A2)") && old.lines().any(|line| line == "3"));
        assert!(new.contains("=SUM(A1:A2)") && new.lines().any(|line| line == "9") && new.contains("새 HWP"));
        let mut message = MSG::default();
        let queued = unsafe { PeekMessageW(&mut message, Some(hwnd), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
        assert_eq!(queued, approved);
        if scenario == "stale-source" {
            let displaced = directory.join("agent-sum-source-displaced.hwp");
            std::fs::rename(&source, &displaced).unwrap();
            std::fs::copy(&displaced, &source).unwrap();
            let replacement = editor.open_file(source.clone()).unwrap();
            let evidence = editor.verified_streaming_view_source(replacement).unwrap();
            assert_eq!(evidence.content, source_evidence.content);
            assert_ne!(evidence.generation, source_evidence.generation);
        }
        if queued {
            FORM_SAVE_REQUEST.set(Some((result.clone(), scenario != "save")));
            unsafe { DispatchMessageW(&message) };
            assert_eq!(FORM_SAVE_REQUEST.take().is_some(), scenario == "stale-source", "{scenario}: {:?}", state.preview.borrow().notice());
            FORM_SAVE_REQUEST.set(Some((result.clone(), true)));
            unsafe { DispatchMessageW(&message) };
            assert!(FORM_SAVE_REQUEST.take().is_some(), "{scenario}: duplicate delivery prompted for another file");
        }
        assert_eq!(result.exists(), scenario == "save", "{scenario}: {:?}", state.preview.borrow().notice());
        assert_eq!(state.preview.borrow().document_version(), version);
        assert_eq!(state.active_document_tab(), tab);
        assert!(!state.model_session.has_review() && !state.file_prompt.get());
        assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&source).unwrap(), bytes);
        if scenario != "stale-source" {
            assert_eq!(editor.verified_streaming_view_source(original).unwrap(), source_evidence);
        }
        if scenario == "save" {
            let output = std::fs::read(&result).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(output)), "9cfc59ded8611f26434a63cbd130ae6f35fafedd0bbbd96648534ddc8463851b");
            let reopened = editor.open_file(result).unwrap();
            let anchor = Paragraph { section: 0, index: 0 };
            let table = editor.tables(reopened, anchor).unwrap()[0];
            let cell = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
            assert_eq!(editor.stored_formula_parts(reopened, cell), Some(("=SUM(A1:A2)", "%.0f", "9")));
        }
    }
    state.close_active_tab(hwnd);
}
