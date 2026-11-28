use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_n010_formula_fill_preserves_the_local_plan() {
    use super::super::super::window_tabs_test::{click_table_cell, shortcut};
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, PageLength, Paragraph, ReplaceCellText, TextPosition};
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_F5, VK_LEFT, VK_RIGHT, VK_UP};
    use std::{cell::Cell, fs};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, SetDlgItemTextW};

    thread_local! {
        static TEMPLATE: Cell<Option<&'static str>> = const { Cell::new(None) };
    }

    unsafe extern "system" fn enter_formula(owner: HWND, _: u32, timer: usize, _: u32) {
        let Some(dialog) = owned_popup(owner) else { return };
        let mut title = [0u16; 64];
        let count = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
        if !title[..count].iter().copied().eq("AI 표 수식 채우기".encode_utf16()) { return; }
        let Some(template) = TEMPLATE.take() else { return; };
        let wide: Vec<_> = template.encode_utf16().chain([0]).collect();
        unsafe {
            SetDlgItemTextW(dialog, 610, windows::core::PCWSTR(wide.as_ptr())).unwrap();
            let _ = KillTimer(Some(owner), timer);
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
        }
    }
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};

    on_test_desktop("OpenAiFormulaFill", |desktop| {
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
        let select = |rectangle, horizontal| {
            let (row, column) = if rectangle { (3, 3) } else { (0, 1) };
            click_table_cell(&window, row, column, false);
            shortcut(state, owner, VK_F5.0, false, false);
            let directions = if rectangle { &[VK_LEFT, VK_UP][..] }
                else if horizontal { &[VK_RIGHT] } else { &[VK_DOWN] };
            for key in directions {
                shortcut(state, owner, key.0, false, false);
            }
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for scenario in ["invalid", "overflow", "protected-grid", "protected", "readonly", "deny-send", "decline", "decline-grid", "forged", "duplicate",
                "late-selection", "late-tab", "late-source", "send-workspace", "result-workspace",
                "late-workspace", "late-revision", "late-protection", "late-lock", "late-tsf-pending", "late-grid-selection", "apply", "apply-row", "apply-grid"]
            {
                let grid = scenario.ends_with("-grid") || scenario == "late-grid-selection";
                switch(original_workspace);
                let mut seed = jueony_editor_native::open();
                let blank = seed.create_document().unwrap();
                let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
                let (mut version, table) = if grid {
                    let inserted = seed.insert_table_with_width(blank, at, 4, 4, PageLength(41_500)).unwrap();
                    (inserted.version, inserted.table)
                } else {
                    let version = seed.insert_table(blank, at, 3, 3).unwrap();
                    let table = (0..3).find_map(|index| seed.tables(version, Paragraph { section: 0, index }).ok()?.first().copied()).unwrap();
                    (version, table)
                };
                let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
                let template = match scenario {
                    "invalid" => "=A4",
                    "overflow" => "=A3",
                    "apply-row" => "=B2+$A$1",
                    _ => "=A1+$A$1",
                };
                let invoke = || {
                    TEMPLATE.set(Some(template));
                    assert_ne!(unsafe { SetTimer(Some(owner), 149, 25, Some(enter_formula)) }, 0);
                    menu(owner, MenuCommand::ModelFormulaFill);
                    unsafe { let _ = KillTimer(Some(owner), 149); }
                    TEMPLATE.take();
                };
                let values: &[(u16, u16, &str)] = if grid {
                    &[(0, 0, "2"), (0, 1, "3"), (1, 0, "5"), (1, 1, "7"), (2, 2, "before"), (3, 1, "이웃보존")]
                } else {
                    &[(0, 0, "2"), (1, 0, "4"), (0, 1, "before"), (1, 1, "2"), (1, 2, "4"), (2, 2, "이웃보존")]
                };
                for &(row, column, replacement) in values {
                    version = seed.replace_cell_text(ReplaceCellText {
                        version, range: CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, replacement,
                    }).unwrap().version;
                }
                if matches!(scenario, "protected" | "protected-grid") {
                    let xml = seed.encode_document(version, DocumentFormat::Hwpx).unwrap();
                    version = seed.open_document(&protect_last_destination(&xml, if grid { "3" } else { "1" })).unwrap();
                }
                let bytes = seed.encode_document(version, format).unwrap();
                let path = root.join(format!("{scenario}.{ext}"));
                fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                select(grid, scenario == "apply-row");
                let current = || state.preview.borrow().page_with_version().unwrap().0;
                let before = current();
                if matches!(scenario, "invalid" | "overflow" | "protected-grid" | "protected" | "readonly" | "deny-send" | "send-workspace") {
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
                    "name":"fill_table_formulas","arguments": if scenario == "forged" { "{\"slot\":0,\"row\":1,\"formula\":\"=999\"}" } else { "{\"slot\":0}" },
                });
                let calls = if scenario == "duplicate" { vec![call.clone(), call] } else { vec![call] };
                let reply = json!({"status":"completed","output":calls}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], jueony_editor_native::model_runtime::OpenAiResponses::FORMULA_FILL_PROMPT);
                assert_eq!(payload["tools"][0]["name"], "fill_table_formulas");
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
                for local in [template, "before", "이웃보존", "4.00", "5.00", "6.00", "7.00", "9.00"] {
                    assert!(!payload.to_string().contains(local));
                }
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "result-workspace" { switch(other_workspace); }
                let apply = matches!(scenario, "apply" | "apply-row" | "apply-grid");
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
                    assert!(old.contains("before") && new.contains(template));
                    if grid {
                        for (address, formula, value) in [
                            ("3행 3열", "=A1+A1", "4.00"), ("3행 4열", "=B1+A1", "5.00"),
                            ("4행 3열", "=A2+A1", "7.00"), ("4행 4열", "=B2+A1", "9.00"),
                        ] {
                            assert!(old.contains(address) && new.contains(&format!("{address} · {formula} → {value}")));
                        }
                    } else {
                        assert!(old.contains("1행 2열") && new.contains("4.00") && new.contains("6.00"));
                    }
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
                    "late-selection" | "late-grid-selection" => {
                        shortcut(state, owner, if grid { VK_RIGHT.0 } else { VK_DOWN.0 }, false, false);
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
                    "late-tsf-pending" => {
                        click_table_cell(&window, 0, 1, false);
                        let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                        assert!(service.start().unwrap());
                        service.set_text(0, 1, "X").unwrap();
                        service.end().unwrap();
                        assert!(!state.tsf.borrow().as_ref().unwrap().document_change_ready());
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
                    assert!(has("4.00") && has(if grid { "9.00" } else { "6.00" }));
                    menu(owner, MenuCommand::Undo);
                    assert!(has("before") && !has("4.00"));
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                    menu(owner, MenuCommand::Redo);
                    let output = dir.path().join(format!("approved-{scenario}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let mut reopened = jueony_editor_native::open();
                    let version = reopened.open_file(output).unwrap();
                    let expected: &[(CellParagraph, &str, &str)] = if grid {
                        &[(cell(2, 2), "=A1+A1", "4.00"), (cell(2, 3), "=B1+A1", "5.00"),
                            (cell(3, 2), "=A2+A1", "7.00"), (cell(3, 3), "=B2+A1", "9.00")]
                    } else if scenario == "apply-row" {
                        &[(cell(0, 1), "=B2+A1", "4.00"), (cell(0, 2), "=C2+A1", "6.00")]
                    } else {
                        &[(cell(0, 1), "=A1+A1", "4.00"), (cell(1, 1), "=A2+A1", "6.00")]
                    };
                    for &(address, expression, value) in expected {
                        assert_eq!(reopened.stored_formula_parts(version, address), Some((expression, "%.2f", value)));
                    }
                    assert_eq!(reopened.cell_paragraph(version, cell(0, 0)), Ok("2"));
                    assert_eq!(reopened.cell_paragraph(version, if grid { cell(3, 1) } else { cell(2, 2) }), Ok("이웃보존"));
                } else {
                    assert_eq!(current(), captured);
                    assert!(!has("4.00"));
                    if scenario == "late-tsf-pending" {
                        let mut update = MSG::default();
                        let mut dispatched = false;
                        unsafe {
                            while PeekMessageW(&mut update, Some(owner), TSF_UPDATE_MESSAGE, TSF_UPDATE_MESSAGE, PM_REMOVE).as_bool() {
                                DispatchMessageW(&update);
                                dispatched = true;
                            }
                        }
                        assert!(dispatched);
                        assert_eq!(current().revision, captured.revision + 1, "only the staged TSF commit may edit");
                        menu(owner, MenuCommand::Undo);
                        assert!(has("before"));
                    } else {
                        menu(owner, MenuCommand::Undo);
                        assert_eq!(current(), captured);
                    }
                }
                assert_eq!(fs::read(&path).unwrap(), bytes);
                println!("{ext}/{scenario}: formula fill boundary verified");
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}

fn protect_last_destination(bytes: &[u8], coordinate: &str) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};

    let mut input = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
            .compression_method(entry.compression())).unwrap();
        if entry.name() != "Contents/section0.xml" {
            std::io::copy(&mut entry, &mut output).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let target = tree.descendants().find(|node| {
            node.tag_name().name() == "cellAddr" && node.attribute("colAddr") == Some(coordinate)
                && node.attribute("rowAddr") == Some(coordinate)
        }).unwrap().parent_element().unwrap();
        let value = target.attribute_node("protect").unwrap().range_value();
        xml.replace_range(value, "1");
        output.write_all(xml.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}
