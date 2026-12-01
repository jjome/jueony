use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_n010_month_fill_menu_uses_a_local_plan() {
    verify_native_date_fill::<false, false>();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_n010_date_interval_fill_uses_a_local_plan() {
    verify_native_date_fill::<true, false>();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_n010_date_grid_preserves_atomic_approval_in_both_formats() {
    verify_native_date_fill::<false, true>();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_n010_date_interval_grid_preserves_atomic_approval_in_both_formats() {
    verify_native_date_fill::<true, true>();
}

fn verify_native_date_fill<const INTERVAL: bool, const TWO_ROWS: bool>() {
    use super::super::super::window_tabs_test::{click_table_cell, shortcut};
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, PageLength, Paragraph, ReplaceCellText, TextPosition};
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_F5, VK_LEFT, VK_RIGHT, VK_UP};
    use std::{cell::Cell, fs};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, SetDlgItemTextW};

    thread_local! {
        static INTERVAL_INPUT: Cell<Option<i32>> = const { Cell::new(None) };
    }

    unsafe extern "system" fn enter_interval(owner: HWND, _: u32, timer: usize, _: u32) {
        let Some(dialog) = owned_popup(owner) else { return };
        let mut title = [0u16; 64];
        let count = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
        if !title[..count].iter().copied().eq("AI 표 날짜 채우기 간격".encode_utf16()) { return; }
        let Some(choice) = INTERVAL_INPUT.take() else { return };
        let command = if choice < 0 { IDCANCEL } else {
            let input: Vec<_> = if choice == 4 { "월 -2".encode_utf16().chain([0]).collect() }
                else { vec![b'0' as u16 + choice as u16, 0] };
            unsafe { SetDlgItemTextW(dialog, 610, windows::core::PCWSTR(input.as_ptr())).unwrap(); }
            IDOK
        };
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None);
        }
    }
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};

    on_test_desktop(if INTERVAL { "OpenAiDateIntervalFill" } else { "OpenAiMonthFill" }, |desktop| {
        let interval = INTERVAL;
        let two_rows = TWO_ROWS;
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
        let select_block = |reverse| {
            let (row, column, horizontal, vertical) = if reverse {
                (1, 2, VK_LEFT, VK_UP)
            } else {
                (0, 0, VK_RIGHT, VK_DOWN)
            };
            click_table_cell(&window, row, column, false);
            for key in [VK_F5, horizontal, horizontal, vertical] {
                shortcut(state, owner, key.0, false, false);
            }
        };
        let select = |rectangle, reverse| {
            if two_rows {
                select_block(true);
                return;
            }
            click_table_cell(&window, 0, if reverse { 2 } else { 0 }, false);
            let horizontal = if reverse { VK_LEFT } else { VK_RIGHT };
            for key in [VK_F5, horizontal, if rectangle { VK_DOWN } else { horizontal }] {
                shortcut(state, owner, key.0, false, false);
            }
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scenarios: &[&str] = if two_rows && interval {
                &["protected", "decline", "late-selection", "late-document-revision", "late-source",
                    "apply", "apply-day", "apply-year"]
            } else if two_rows {
                &["protected", "decline", "late-selection", "late-document-revision", "late-source", "apply"]
            } else {
                &["invalid", "overflow", "rectangle", "protected", "readonly", "deny-send", "decline", "forged", "duplicate",
                "late-selection", "late-tab", "late-source", "send-workspace", "result-workspace",
                "late-workspace", "late-revision", "late-protection", "late-lock", "late-tsf-pending", "apply",
                "day-reverse", "year", "year-reverse", "week-reverse", "week-overflow", "week-protected", "cancel-input", "invalid-input", "apply-custom-month",
                "dotted-month-reverse", "dotted-invalid-leap", "korean-month-reverse", "weekday-month-reverse"]
            };
            for &scenario in scenarios {
                let extra = matches!(scenario, "day-reverse" | "year" | "year-reverse" | "week-reverse" | "week-overflow" | "week-protected" | "cancel-input" | "invalid-input" | "apply-custom-month");
                if extra && !interval { continue; }
                if interval && matches!(scenario, "dotted-month-reverse" | "dotted-invalid-leap" | "korean-month-reverse" | "weekday-month-reverse") { continue; }
                let reverse = matches!(scenario, "day-reverse" | "year-reverse" | "week-reverse" | "dotted-month-reverse" | "korean-month-reverse" | "weekday-month-reverse");
                let anchor = if reverse { 2 } else { 0 };
                let end = if reverse { 0 } else { 2 };
                let apply = reverse || scenario.starts_with("apply") || scenario == "year";
                let second_seed = "2023.01.30";
                let second_before = "bottom original";
                let (top_tail, bottom_tail) = match (interval, scenario) {
                    (true, "apply-day") => ("2024.03.01", "2023.02.01"),
                    (true, "apply-year") => ("2026.02.28", "2025.01.30"),
                    (true, _) => ("2024년 03월 07일 (목)", "2023.02.13"),
                    (false, _) => ("2024년 03월 31일 (일)", "2023.03.30"),
                };
                let neighbor_column = if two_rows { 3 } else { 2 };
                let (choice, start, first, last, label) = match (interval, scenario) {
                    (false, _) if two_rows => (0, "2024년 01월 31일 (수)", "2024년 02월 29일 (목)", "2023.02.28", "한 달"),
                    (true, "apply-day") => (1, "2024.02.28", "2024.02.29", "2023.01.31", "하루"),
                    (true, "apply-year") => (2, "2024.02.29", "2025.02.28", "2024.01.30", "1년"),
                    (true, _) if two_rows => (3, "2024년 02월 22일 (목)", "2024년 02월 29일 (목)", "2023.02.06", "한 주"),
                    (true, "invalid") => (1, "2024.02.30", "", "", "하루"),
                    (true, "overflow") => (2, "9998.12.31", "", "", "1년"),
                    (true, "day-reverse") => (1, "2024-02-28", "2024-02-29", "2024-03-01", "하루"),
                    (true, "year") => (2, "2024.02.29", "2025.02.28", "2026.02.28", "1년"),
                    (true, "year-reverse") => (2, "2024-02-29", "2025-02-28", "2026-02-28", "1년"),
                    (true, "week-reverse") => (3, "2024년 02월 22일 (목)", "2024년 02월 29일 (목)", "2024년 03월 07일 (목)", "한 주"),
                    (true, "week-overflow") => (3, "9999-12-25", "", "", "한 주"),
                    (true, "week-protected") => (3, "2024-02-22", "", "", "한 주"),
                    (true, "cancel-input") => (-1, "2024.02.28", "", "", "하루"),
                    (true, "invalid-input") => (0, "2024.02.28", "", "", "하루"),
                    (true, "apply-custom-month") => (4, "2024.05.31", "2024.03.31", "2024.01.31", "-2개월"),
                    (true, _) => (1, "2024.02.28", "2024.02.29", "2024.03.01", "하루"),
                    (false, "invalid") => (0, "2024-02-30", "", "", "한 달"),
                    (false, "dotted-invalid-leap") => (0, "2023.02.29", "", "", "한 달"),
                    (false, "dotted-month-reverse") => (0, "2024.01.31", "2024.02.29", "2024.03.31", "한 달"),
                    (false, "korean-month-reverse" | "protected") => (0, "2024년 01월 31일", "2024년 02월 29일", "2024년 03월 31일", "한 달"),
                    (false, "weekday-month-reverse") => (0, "2024년 01월 31일 (수)", "2024년 02월 29일 (목)", "2024년 03월 31일 (일)", "한 달"),
                    (false, "overflow") => (0, "9999-12-31", "", "", "한 달"),
                    (false, _) => (0, "2024-01-31", "2024-02-29", "2024-03-31", "한 달"),
                };
                let invoke = || {
                    if !interval {
                        menu(owner, MenuCommand::ModelMonthFill);
                        return;
                    }
                    INTERVAL_INPUT.set(Some(choice));
                    assert_ne!(unsafe { SetTimer(Some(owner), 149, 25, Some(enter_interval)) }, 0);
                    menu(owner, MenuCommand::ModelDateIntervalFill);
                    unsafe { let _ = KillTimer(Some(owner), 149); }
                    INTERVAL_INPUT.take();
                };
                switch(original_workspace);
                let mut seed = jueony_editor_native::open();
                let blank = seed.create_document().unwrap();
                let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
                let mut version = if two_rows {
                    seed.insert_table_with_width(blank, at, 2, 4, PageLength(41_500)).unwrap().version
                } else {
                    seed.insert_table(blank, at, 2, 3).unwrap()
                };
                let table = (0..3).find_map(|index| seed.tables(version, Paragraph { section: 0, index }).ok()?.first().copied()).unwrap();
                let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
                let mut inputs = vec![(cell(0, anchor), start), (cell(0, 1), "before"), (cell(1, neighbor_column), "이웃보존")];
                if two_rows {
                    inputs.extend([(cell(1, 0), second_seed), (cell(1, 1), second_before)]);
                }
                for (address, replacement) in inputs {
                    version = seed.replace_cell_text(ReplaceCellText {
                        version, range: CellTextRange { paragraph: address, bytes: 0..0 }, replacement,
                    }).unwrap().version;
                }
                let protected = matches!(scenario, "protected" | "week-protected");
                if protected {
                    let xml = seed.encode_document(version, DocumentFormat::Hwpx).unwrap();
                    let row = if two_rows { "1" } else { "0" };
                    let column = "2";
                    version = seed.open_document(&protect_destination(&xml, row, column)).unwrap();
                }
                let bytes = seed.encode_document(version, format).unwrap();
                let path = root.join(format!("{scenario}.{ext}"));
                fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                if two_rows && protected {
                    select_block(false);
                    let preview = state.preview.borrow();
                    let (_, block) = preview.cell_view_overlay();
                    let page = preview.page().unwrap();
                    let expected: Vec<_> = page.table_cells.iter()
                        .filter(|region| region.table == table && region.row <= 1 && region.column <= 2)
                        .map(|region| region.bounds)
                        .collect();
                    assert_eq!(expected.len(), 6, "{ext}: protected 2×3 fixture");
                    assert_eq!(block.len(), expected.len(), "{ext}: protected 2×3 selection");
                    assert!(expected.iter().all(|bounds| block.contains(bounds)),
                        "{ext}: selection must include the protected destination");
                    assert!(preview.agent_date_fill_selection().is_some_and(|(_, rectangle)| rectangle),
                        "{ext}: the selected rectangle must qualify for the date fill");
                } else {
                    select(scenario == "rectangle", reverse);
                }
                let current = || state.preview.borrow().page_with_version().unwrap().0;
                let before = current();
                let assert_two_row_cells = |top_result: &str, bottom_result: &str| {
                    let preview = state.preview.borrow();
                    let page = preview.page().unwrap();
                    let (top_end, bottom_end) = if top_result == first { (top_tail, bottom_tail) } else { ("", "") };
                    for (row, column, expected) in [
                        (0, 0, start), (0, 1, top_result), (0, 2, top_end),
                        (1, 0, second_seed), (1, 1, bottom_result), (1, 2, bottom_end),
                        (1, neighbor_column, "이웃보존"),
                    ] {
                        let bounds = page.table_cells.iter().find(|region| {
                            region.table == table && (region.row, region.column) == (row, column)
                        }).unwrap().bounds;
                        let actual = page.text.iter().filter(|run| {
                            let center_y = run.bounds.y + run.bounds.height / 2.0;
                            (bounds.x..bounds.x + bounds.width).contains(&run.bounds.x)
                                && (bounds.y..bounds.y + bounds.height).contains(&center_y)
                        }).map(|run| run.text.as_str()).collect::<String>();
                        assert_eq!(actual, expected, "{ext}/{scenario}: cell ({row}, {column})");
                    }
                };
                if two_rows {
                    assert_two_row_cells("before", second_before);
                }
                if protected || matches!(scenario, "invalid" | "dotted-invalid-leap" | "overflow" | "week-overflow" | "rectangle" | "readonly" | "deny-send" | "send-workspace" | "cancel-input" | "invalid-input") {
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
                    if two_rows {
                        assert_two_row_cells("before", second_before);
                        let reopened_path = dir.path().join(format!("rejected-{scenario}.{ext}"));
                        state.preview.borrow_mut().save_new_file(reopened_path.clone()).unwrap();
                        let mut reopened = jueony_editor_native::open();
                        let saved = reopened.open_file(reopened_path).unwrap();
                        assert_eq!(reopened.cell_paragraph(saved, cell(0, 1)), Ok("before"));
                        assert_eq!(reopened.cell_paragraph(saved, cell(1, 1)), Ok(second_before));
                        assert_eq!(reopened.cell_paragraph(saved, cell(0, 2)), Ok(""));
                        assert_eq!(reopened.cell_paragraph(saved, cell(1, 2)), Ok(""));
                    }
                    assert_eq!(fs::read(&path).unwrap(), bytes);
                    println!("{ext}/{scenario}: blocked before transmission");
                    continue;
                }
                let tool = if interval { "fill_interval_dates" } else { "fill_month_dates" };
                let call = json!({
                    "type":"function_call","status":"completed","call_id":"date_fill",
                    "name":tool,"arguments": if scenario == "forged" { "{\"slot\":0,\"row\":1,\"date\":\"2050-01-01\",\"interval\":\"years\"}" } else { "{\"slot\":0}" },
                });
                let calls = if scenario == "duplicate" { vec![call.clone(), call] } else { vec![call] };
                let reply = json!({"status":"completed","output":calls}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                use jueony_editor_native::model_runtime::OpenAiResponses;
                let prompt = if interval { OpenAiResponses::DATE_INTERVAL_FILL_PROMPT } else { OpenAiResponses::MONTH_FILL_PROMPT };
                assert_eq!(payload["input"], prompt);
                assert_eq!(payload["tools"][0]["name"], tool);
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
                let body = payload.to_string();
                for local in [start, "before", "이웃보존", first, last, "1행"] {
                    assert!(!body.contains(local), "request leaked {local}");
                }
                if two_rows {
                    assert!(!body.contains(second_seed) && !body.contains(second_before));
                    assert!(!body.contains(top_tail) && !body.contains(bottom_tail));
                }
                if interval {
                    assert!(!body.contains(label), "request leaked the selected interval");
                }
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "result-workspace" { switch(other_workspace); }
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
                    assert!(old.contains(start) && old.contains("before"));
                    assert!(new.contains(first) && new.contains(last) && new.contains(label));
                    if two_rows {
                        assert!(old.contains(second_seed) && old.contains(second_before));
                        assert!(new.contains(second_seed) && new.contains(top_tail) && new.contains(bottom_tail));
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
                    "late-selection" if two_rows => select_block(false),
                    "late-document-revision" => {
                        click_table_cell(&window, 1, neighbor_column, false);
                        assert!(state.preview.borrow_mut().insert_character('X'));
                        assert_eq!(current().revision, before.revision + 1);
                        menu(owner, MenuCommand::Undo);
                        assert_ne!(current(), before);
                        select_block(true);
                    }
                    "late-selection" => {
                        shortcut(state, owner, VK_LEFT.0, false, false);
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
                let has = |text: &str| {
                    let preview = state.preview.borrow();
                    let runs = &preview.page().unwrap().text;
                    if matches!(scenario, "korean-month-reverse" | "weekday-month-reverse" | "week-reverse")
                        && text.contains("년 ")
                    {
                        return runs.iter().map(|run| run.text.as_str()).collect::<String>().contains(text);
                    }
                    runs.iter().any(|run| run.text == text)
                };
                if apply {
                    assert_eq!(current().revision, before.revision + 1);
                    if two_rows {
                        assert_two_row_cells(first, last);
                    } else {
                        assert!(has(first) && has(last));
                    }
                    menu(owner, MenuCommand::Undo);
                    if two_rows {
                        assert_two_row_cells("before", second_before);
                    } else {
                        assert!(has("before") && !has(first));
                    }
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                    menu(owner, MenuCommand::Redo);
                    if two_rows {
                        assert_two_row_cells(first, last);
                    }
                    let output = dir.path().join(format!("approved-{scenario}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let mut reopened = jueony_editor_native::open();
                    let version = reopened.open_file(output).unwrap();
                    let mut expected_cells = vec![(cell(0, anchor), start), (cell(0, 1), first), (cell(1, neighbor_column), "이웃보존")];
                    if two_rows {
                        expected_cells.extend([(cell(1, 0), second_seed), (cell(1, 1), last),
                            (cell(0, 2), top_tail), (cell(1, 2), bottom_tail)]);
                    } else {
                        expected_cells.push((cell(0, end), last));
                    }
                    for (address, expected) in expected_cells {
                        assert_eq!(reopened.cell_paragraph(version, address), Ok(expected));
                    }
                } else {
                    assert_eq!(current(), captured);
                    if two_rows {
                        assert_two_row_cells("before", second_before);
                    } else {
                        assert!(!has(first));
                    }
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
                println!("{ext}/{scenario}: date fill boundary verified");
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}

fn protect_destination(bytes: &[u8], row: &str, column: &str) -> Vec<u8> {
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
            node.tag_name().name() == "cellAddr" && node.attribute("colAddr") == Some(column)
                && node.attribute("rowAddr") == Some(row)
        }).unwrap().parent_element().unwrap();
        let value = target.attribute_node("protect").unwrap().range_value();
        xml.replace_range(value, "1");
        output.write_all(xml.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}
