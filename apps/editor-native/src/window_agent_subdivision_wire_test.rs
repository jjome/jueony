use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "split_table_cell_into";
const PROMPT: &str = "로컬에서 지정한 셀 분할을 제안하세요.";

#[test]
fn native_openai_a051_subdivision_release_menu() {
    window_tabs_test::on_worker_desktop("native_openai_a051_subdivision_release_menu", || run_subdivision_menu(None));
}

#[test]
fn native_openai_n005_horizontal_thirds_release_menu() {
    window_tabs_test::on_worker_desktop("native_openai_n005_horizontal_thirds_release_menu", || run_subdivision_menu(Some((1, 3))));
}

#[test]
fn native_openai_n005_vertical_thirds_release_menu() {
    window_tabs_test::on_worker_desktop("native_openai_n005_vertical_thirds_release_menu", || run_subdivision_menu(Some((3, 1))));
}

#[test]
fn native_openai_n005_bounded_grid_2x3() {
    window_tabs_test::on_worker_desktop("native_openai_n005_bounded_grid_2x3", || run_subdivision_menu(Some((2, 3))));
}

#[test]
fn native_openai_n005_bounded_grid_3x2() {
    window_tabs_test::on_worker_desktop("native_openai_n005_bounded_grid_3x2", || run_subdivision_menu(Some((3, 2))));
}

#[test]
fn native_openai_n005_bounded_grid_3x3() {
    window_tabs_test::on_worker_desktop("native_openai_n005_bounded_grid_3x3", || run_subdivision_menu(Some((3, 3))));
}

#[test]
fn native_openai_n005_hwpx_4x2() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwpx_4x2", || run_subdivision_menu(Some((4, 2))));
}

thread_local! {
    static GRID_INPUT: std::cell::RefCell<Option<(String, bool)>> = const { std::cell::RefCell::new(None) };
}

unsafe extern "system" fn drive_grid_dimensions(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, GetWindow, GW_ENABLEDPOPUP, GW_OWNER, IDCANCEL, IDOK, WM_CHAR};
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
    let Ok(edit) = (unsafe { GetDlgItem(Some(dialog), 610) }) else { return };
    let Some((dimensions, accept)) = GRID_INPUT.take() else { return };
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        for unit in dimensions.encode_utf16() {
            SendMessageW(edit, WM_CHAR, Some(WPARAM(unit.into())), None);
        }
        let button = if accept { IDOK } else { IDCANCEL };
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
    }
}

fn with_grid_dimensions(owner: HWND, dimensions: &str, accept: bool, invoke: impl FnOnce()) -> bool {
    GRID_INPUT.set(Some((dimensions.to_owned(), accept)));
    let timer = unsafe { SetTimer(Some(owner), 139, 25, Some(drive_grid_dimensions)) };
    assert_ne!(timer, 0);
    invoke();
    unsafe { let _ = KillTimer(Some(owner), timer); }
    GRID_INPUT.take().is_none()
}

#[test]
fn native_openai_n005_hwpx_2x4() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwpx_2x4", || run_subdivision_menu(Some((2, 4))));
}

#[test]
fn native_openai_n005_hwpx_4x4() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwpx_4x4", || run_subdivision_menu(Some((4, 4))));
}

#[test]
fn native_openai_n005_hwpx_5x5() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwpx_5x5", || run_subdivision_menu(Some((5, 5))));
}

fn run_subdivision_menu(thirds_shape: Option<(u16, u16)>) {
    let thirds = thirds_shape.is_some();
    let vertical = thirds_shape == Some((3, 1));
    let exact_tracks = matches!(thirds_shape, Some((2 | 4, 4) | (4, 2) | (5, 5)));
    let (exact_width, exact_height) = match thirds_shape {
        Some((4, 2)) => (18000, 12000),
        Some((5, 5)) => (30000, 15000),
        _ => (24000, 12000),
    };
    let bounded = matches!(thirds_shape, Some((2, 3 | 4) | (3, 2 | 3) | (4, 2 | 4) | (5, 5)));
    let thirds_menu = if bounded { MenuCommand::ModelSubdivideBoundedGrid }
        else if vertical { MenuCommand::ModelSubdivideVerticalThirds }
        else { MenuCommand::ModelSubdivideThirds };
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOW); }
    let scratch = tempfile::tempdir().unwrap();
    let (fallback, _) = mpsc::channel();
    let profile = scratch.path().join("profile");
    let work = scratch.path().join("documents");
    std::fs::create_dir(&profile).unwrap();
    std::fs::create_dir(&work).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 표 작업" }).unwrap();
    let workspace = store.state().active_workspace().unwrap();
    store.set_work_root(workspace, Some(&work)).unwrap();
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    store.set_chat_model(workspace, thread, store.state().revision(), Some(ModelSelection::openai(MODEL.into()).unwrap())).unwrap();
    let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
    let mutations = WorkspaceMutations::for_workspace(root, store.directory(), workspace).unwrap();
    FIXTURE.set(Some(Fixture { directory: if thirds { profile.clone() } else { scratch.path().to_owned() }, port: SyntheticPort(fallback), pdf_tool: None }));
    state.last_provider.set(ProviderId::OpenAiResponses);
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider: ProviderId::OpenAiResponses, model: MODEL.into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let policy = scratch.path().join("policy.json");
    let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"]
    }]}).to_string()).unwrap();
    let original = if exact_tracks { fixture::four_by_two_fixture(exact_width, exact_height) }
        else { fixture::fixture(if vertical || bounded { 9001 } else { 3500 }, false) };
    let mut editor = jueony_editor_native::open();
    let parsed = editor.open_document(&original).unwrap();
    if exact_tracks {
        let table = editor.tables(parsed, fixture::BODY).unwrap()[0];
        let cell = jueony_editor_native::CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        assert_eq!(editor.cell_vertical_alignment(parsed, cell), Ok(jueony_editor_native::CellVerticalAlignment::Top));
        assert_eq!(editor.table_cell_size(parsed, cell), Ok((jueony_editor_native::PageLength(exact_width / 2), jueony_editor_native::PageLength(exact_height))));
    }
    let mut unsupported = vec![
        ("hwpx", "nested", include_bytes!("../tests/fixtures/g132-nested-span.hwpx").to_vec()),
    ];
    if bounded && !exact_tracks {
        unsupported.push(("hwp", "unsupported-format", editor.encode_document(parsed, DocumentFormat::Hwp).unwrap()));
    }
    if exact_tracks {
        unsupported.extend([
            ("hwpx", "uneven-width", fixture::four_by_two_fixture(exact_width + 2, exact_height)),
            ("hwpx", "uneven-height", fixture::four_by_two_fixture(exact_width, exact_height + 1)),
        ]);
        if matches!(thirds_shape, Some((2 | 4, 4))) {
            unsupported.push(("hwpx", "retained-text-too-wide", fixture::four_by_two_fixture(19200, 12000)));
        }
    }
    if thirds {
        let blank = editor.create_document().unwrap();
        let at = jueony_editor_native::TextPosition { paragraph: fixture::BODY, byte: 0 };
        let body = editor.paste_body(blank, at, at, "\n다음 쪽").unwrap().version;
        let table = editor.insert_table(body, at, 2, 2).unwrap();
        let second = (1..=4).map(|index| jueony_editor_native::Paragraph { index, ..fixture::BODY })
            .find(|&position| editor.paragraph(table, position) == Ok("다음 쪽")).unwrap();
        let multi = editor.insert_page_break(table, jueony_editor_native::TextPosition { paragraph: second, byte: 0 }).unwrap().version;
        assert_eq!(editor.page_layout(multi, 0..1).unwrap().total_pages, 2);
        let multi = editor.encode_document(multi, DocumentFormat::Hwpx).unwrap();
        unsupported.extend([
            ("hwpx", "multi-page", multi),
            ("hwpx", "zone", fixture::fixture(3500, true)),
            ("hwpx", "protected", fixture::protect_first_cell(&original)),
            ("hwpx", "table-lock", fixture::set_first_grid_flag(&original, "tbl", "lock")),
        ]);
    }
    if matches!(thirds_shape, Some((3, _))) {
        unsupported.push(("hwpx", "short-cell", fixture::fixture(1900, false)));
    }
    for (extension, kind, bytes) in unsupported {
        let path = work.join(format!("{kind}.{extension}"));
        std::fs::write(&path, &bytes).unwrap();
        assert!(state.create_document_tab(owner, Some(path.clone())));
        if kind != "nested" {
            window_tabs_test::click_table_cell(&window, 0, 0, false);
        } else {
            let mut preview = state.preview.borrow_mut();
            let bounds = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
            assert!(preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).is_some());
        }
        let before = state.preview.borrow().page_with_version().unwrap().0;
        if matches!(kind, "uneven-width" | "uneven-height" | "retained-text-too-wide") {
            let (rows, columns) = thirds_shape.unwrap();
            assert!(with_grid_dimensions(owner, &format!("{rows}x{columns}"), true, || menu(owner, MenuCommand::SubdivideBodyCell)));
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
            assert!(!state.model_session.has_request());
        }
        if let Some((rows, columns)) = thirds_shape {
            let scope = state.subdivision_thirds_scope().unwrap();
            let preview = state.preview.borrow();
            let rejected = if bounded {
                preview.capture_agent_subdivision_selection(scope)
                    .and_then(|selection| preview.prepare_agent_bounded_subdivision(selection, rows, columns)).is_err()
            } else {
                preview.capture_agent_thirds(scope, rows, columns).is_err()
            };
            assert!(rejected, "{kind}");
        } else {
            assert!(state.preview.borrow().capture_agent_subdivision(2, 2).is_err());
        }
        if let Some((rows, columns)) = thirds_shape.filter(|_| bounded) {
            with_grid_dimensions(owner, &format!("{rows}x{columns}"), true, || menu(owner, thirds_menu));
        } else {
            menu(owner, if thirds { thirds_menu } else { MenuCommand::ModelSubdivideGrid });
        }
        assert!(!state.model_session.has_request());
        menu(owner, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
        if thirds { println!("{kind}: refused before transmission; original and Undo preserved"); }
        assert!(std::fs::read(path).unwrap() == bytes);
    }
    let cases: Vec<(&str, u16, u16)> = if let Some((rows, columns)) = thirds_shape {
        ["deny", "policy", "coordinates", "slot", "duplicate", "stale", "decline", "thirds",
         "queued-cell", "tab", "workspace", "work-protected", "identity", "lock", "readonly", "tsf"]
            .into_iter().map(|case| (case, rows, columns)).collect::<Vec<_>>()
    } else {
        vec![("deny", 2, 2), ("policy", 2, 2), ("coordinates", 2, 2), ("duplicate", 2, 2),
             ("stale", 2, 2), ("decline", 2, 2), ("wide", 1, 2), ("tall", 2, 1), ("grid", 2, 2)]
    };
    for (case, rows, columns) in cases {
        let name = format!("{case}.hwpx");
        let path = work.join(&name);
        std::fs::write(&path, &original).unwrap();
        assert!(state.create_document_tab(owner, Some(path.clone())));
        window_tabs_test::click_table_cell(&window, 0, 0, false);
        let command = match (rows, columns) {
            (1, 3) | (2, 3 | 4) | (3, 1..=3) | (4, 2 | 4) | (5, 5) => thirds_menu,
            (1, 2) => MenuCommand::ModelSubdivideWide,
            (2, 1) => MenuCommand::ModelSubdivideTall,
            _ => MenuCommand::ModelSubdivideGrid,
        };
        let invoke = || {
            if exact_tracks { println!("HWPX {rows}x{columns}/{case}: enter {rows}x{columns} before model review"); }
            if bounded {
                assert!(with_grid_dimensions(owner, &format!("{rows}x{columns}"), true, || menu(owner, command)));
            } else {
                menu(owner, command);
            }
            if exact_tracks {
                println!("HWPX {rows}x{columns}/{case}: menu returned, worker={}, notice={:?}",
                    state.model_session.has_request(), state.preview.borrow().notice());
            }
        };
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        let before = stamp();
        if exact_tracks && case == "thirds" {
            assert!(with_grid_dimensions(owner, &format!("{rows}x{columns}"), true, || menu(owner, MenuCommand::SubdivideBodyCell)));
            assert_eq!(stamp().revision, before.revision + 1);
            {
                let preview = state.preview.borrow();
                let manual = preview.page().unwrap();
                assert_eq!(manual.table_cells.len() + manual.merged_cells.len(), usize::from(rows * columns) + 3);
            }
            menu(owner, MenuCommand::Undo);
            assert_eq!(*state.preview.borrow().page().unwrap(), editor.page_layout(parsed, 0..1).unwrap().pages[0]);
            // Start the Agent cases with their own history and source binding.
            state.preview.borrow_mut().open_file(path.clone()).unwrap();
            window_tabs_test::click_table_cell(&window, 0, 0, false);
        }
        let before = stamp();
        if case == "deny" {
            if exact_tracks {
                let disk = WorkspaceStore::open(&profile).unwrap();
                assert_eq!(disk.state().active_workspace(), Some(workspace));
                assert_eq!(disk.state().workspace(workspace).unwrap().active_thread(), thread);
                let settings = disk.state().thread(workspace, thread).unwrap().model_settings().unwrap();
                assert_eq!(settings.selection(), &ModelSelection::openai(MODEL.into()).unwrap());
                let scope = state.subdivision_thirds_scope().expect("HWPX grid/deny: missing active tab or workspace");
                let preview = state.preview.borrow();
                let (_, focus) = preview.body_cell_subdivision_target().expect("HWPX grid/deny: missing focused cell");
                assert_eq!((focus.paragraph.row, focus.paragraph.column, focus.paragraph.paragraph), (0, 0, 0));
                let selection = preview.capture_agent_subdivision_selection(scope).expect("HWPX grid/deny: cannot seal selected cell");
                if let Err(error) = preview.prepare_agent_bounded_subdivision(selection, rows, columns) {
                    panic!("HWPX {rows}x{columns}/deny: local saved-copy preflight refused before model review: {error:?}");
                }
                println!("HWPX {rows}x{columns}/deny: active chat model {MODEL}, focused cell (0, 0), local preflight accepted");
            }
            if bounded {
                for (value, accept) in [("9x3", true), ("2x2", true), ("2x3", false)] {
                    assert!(with_grid_dimensions(owner, value, accept, || menu(owner, command)));
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                }
            }
            if thirds {
                assert!(matches!(state.preview.borrow().capture_agent_subdivision(rows, columns),
                    Err(crate::agent_review::AgentEditError::InvalidRange)));
            }
            decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke);
            assert!(!state.model_session.has_request());
            assert_eq!(stamp(), before);
            continue;
        }
        if case == "policy" {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            listener.set_nonblocking(true).unwrap();
            let port = listener.local_addr().unwrap().port();
            OPENAI_WIRE.set(Some(port));
            set_institutional_policy_fixture(Some(scratch.path().join("missing.json").into_os_string()));
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
            set_institutional_policy_fixture(None);
            assert_eq!(OPENAI_WIRE.take(), Some(port));
            assert!(listener.accept().is_err());
            assert!(!state.model_session.has_request());
            assert_eq!(state.preview.borrow().notice(), Some(jueony_editor_native::model_runtime::institutional_policy::PolicyError::Read.to_string().as_str()));
            assert_eq!(stamp(), before);
            continue;
        }
        let args = match case {
            "coordinates" => json!({"slot":0,"row":1,"columns":2}),
            "slot" => json!({"slot":1}),
            _ => json!({"slot":0}),
        };
        let call = json!({"type":"function_call","status":"completed","call_id":"call_grid","name":TOOL,"arguments":args.to_string()});
        let output = if case == "duplicate" { vec![call.clone(), call] } else { vec![call] };
        let payload = serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap();
        let (release, gate) = mpsc::channel();
        let (port, wire, server) = openai_server_with_response_gate(payload, false, Some(gate));
        OPENAI_WIRE.set(Some(port));
        set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
        with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
        set_institutional_policy_fixture(None);
        assert!(state.model_session.has_request());
        let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
        if case == "stale" {
            window_tabs_test::click_table_cell(&window, 0, 1, false);
        }
        release.send(()).unwrap();
        server.join().unwrap();
        wait_for_worker(state);
        let worker = state.model_session.test_worker().unwrap().id;
        assert_eq!(sent["input"], PROMPT);
        if thirds {
            let wire = sent.to_string();
            assert!(!wire.contains("한😀") && !wire.contains(&name));
        }
        assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
        assert_eq!(sent["tool_choice"], json!({"type":"function","name":TOOL}));
        assert_eq!(sent["tools"][0]["parameters"], json!({
            "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
            "required":["slot"],"additionalProperties":false
        }));
        if matches!(case, "duplicate" | "coordinates" | "slot") {
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
            assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
            assert_eq!(stamp(), before);
            continue;
        }
        let apply = !matches!(case, "decline" | "stale");
        REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
        assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
        unsafe { let _ = KillTimer(Some(owner), 127); }
        assert_eq!(REVIEW_ACTION.take().is_some(), case == "stale");
        if case != "stale" {
            let [_, _, summary] = OBSERVED.take().unwrap();
            assert!(summary.contains(&format!("{rows}행 × {columns}열")));
        }
        assert_eq!(stamp(), before);
        let mut message = MSG::default();
        let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
        assert_eq!(queued, apply);
        if apply {
            let permissions = std::fs::metadata(&path).unwrap().permissions();
            let relative = FolderRelativePath::parse(std::path::Path::new(&name)).unwrap();
            if case == "queued-cell" {
                window_tabs_test::click_table_cell(&window, 0, 1, false);
            }
            if case == "tab" {
                let another = work.join("another.hwpx");
                std::fs::write(&another, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(another)));
            }
            if case == "workspace" {
                WorkspaceStore::open(&profile).unwrap()
                    .apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap();
            }
            if case == "work-protected" {
                mutations.protect_file(&relative, true).unwrap();
                assert!(!state.active_document_allows_cell_edit());
            }
            if case == "identity" {
                let displaced = work.join("displaced.hwpx");
                std::fs::rename(&path, &displaced).unwrap();
                std::fs::copy(&displaced, &path).unwrap();
            }
            if case == "readonly" {
                let mut readonly = permissions.clone();
                readonly.set_readonly(true);
                std::fs::set_permissions(&path, readonly).unwrap();
            }
            if case == "tsf" {
                assert!(state.tsf.borrow().as_ref().unwrap().set_test_composition(true));
            }
            let lock = if case == "lock" {
                use std::os::windows::fs::OpenOptionsExt;
                Some(std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap())
            } else { None };
            let active = stamp();
            unsafe { DispatchMessageW(&message); }
            drop(lock);
            if case == "tsf" {
                let _ = state.tsf.borrow().as_ref().unwrap().set_test_composition(false);
            }
            if case == "readonly" { std::fs::set_permissions(&path, permissions).unwrap(); }
            if case == "work-protected" { mutations.protect_file(&relative, false).unwrap(); }
            if case == "workspace" {
                WorkspaceStore::open(&profile).unwrap().apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            }
            if matches!(case, "queued-cell" | "tab" | "workspace" | "work-protected" | "identity" | "lock" | "readonly" | "tsf") {
                assert_eq!(stamp(), active, "{case}: {:?}", state.preview.borrow().notice());
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), active);
                assert_eq!(std::fs::read(&path).unwrap(), original);
                println!("{case}: late change rejected; original and Undo preserved");
                continue;
            }
            assert_eq!(stamp().revision, before.revision + 1);
            let divided = usize::from(rows * columns) + 3;
            let phases = if thirds { vec![("changed", divided), ("undo", 4), ("redo", divided), ("restored", 4)] }
                else { vec![("changed", divided), ("undo", 4)] };
            let source = editor.page_layout(parsed, 0..1).unwrap();
            for (phase, expected) in phases {
                match phase {
                    "undo" | "restored" => menu(owner, MenuCommand::Undo),
                    "redo" => menu(owner, MenuCommand::Redo),
                    _ => {}
                }
                let output = scratch.path().join(format!("{case}-{phase}.hwpx"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let version = editor.open_file(output).unwrap();
                let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
                assert_eq!(page.table_cells.len() + page.merged_cells.len(), expected);
                let table = editor.tables(version, fixture::BODY).unwrap()[0];
                let cell = jueony_editor_native::CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                assert_eq!(editor.cell_paragraph(version, cell), Ok("한😀"));
                if thirds {
                    assert_eq!(page.tables, source.pages[0].tables);
                    if expected == divided {
                        let source_cell = source.pages[0].table_cells.iter().find(|cell| (cell.row, cell.column) == (0, 0)).unwrap();
                        let units = |length: f64| (length * 75.0).round() as i64;
                        let original_run = source.pages[0].text.iter().find(|run| run.text.contains('한')).unwrap();
                        let saved_run = page.text.iter().find(|run| run.text.contains('한')).unwrap();
                        assert_eq!((saved_run.font_weight, saved_run.font_size), (original_run.font_weight, original_run.font_size));
                        for neighbor in source.pages[0].table_cells.iter().filter(|cell| (cell.row, cell.column) != (0, 0)) {
                            let row = neighbor.row + if neighbor.row != 0 { rows - 1 } else { 0 };
                            let column = neighbor.column + if neighbor.column != 0 { columns - 1 } else { 0 };
                            let saved = page.table_cells.iter().chain(&page.merged_cells)
                                .find(|cell| (cell.row, cell.column) == (row, column)).unwrap();
                            assert_eq!(saved.bounds, neighbor.bounds);
                        }
                        if exact_tracks {
                            // The neighbor spans the new rows and is absent from the plain-cell reader.
                            assert!(page.text.iter().any(|run| run.text == "이웃"));
                        }
                        let (height, width) = (units(source_cell.bounds.height), units(source_cell.bounds.width));
                        let (row_parts, column_parts) = (i64::from(rows), i64::from(columns));
                        for row in 0..rows {
                            for column in 0..columns {
                                let segment = page.table_cells.iter().find(|cell| (cell.row, cell.column) == (row, column)).unwrap();
                                assert_eq!(units(segment.bounds.height), height / row_parts + if row == 0 { height % row_parts } else { 0 });
                                assert_eq!(units(segment.bounds.width), width / column_parts + if column == 0 { width % column_parts } else { 0 });
                                if (row, column) != (0, 0) {
                                    assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph { row, column, ..cell }), Ok(""));
                                }
                            }
                        }
                    } else {
                        assert_eq!(page, &source.pages[0]);
                    }
                }
            }
            let undone = stamp();
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), undone);
        }
        assert!(std::fs::read(path).unwrap() == original);
    }
    FIXTURE.take();
}

#[test]
fn native_openai_n005_hwp_1x2() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwp_1x2", || run_hwp_subdivision(1, 2));
}

#[test]
fn native_openai_n005_hwp_1x3() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwp_1x3", || run_hwp_subdivision(1, 3));
}

#[test]
fn native_openai_n005_hwp_2x1() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwp_2x1", || run_hwp_subdivision(2, 1));
}

#[test]
fn native_openai_n005_hwp_3x1() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwp_3x1", || run_hwp_subdivision(3, 1));
}

#[test]
fn native_openai_n005_hwp_2x2() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwp_2x2", || run_hwp_subdivision(2, 2));
}

#[test]
fn native_openai_n005_hwp_2x3() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwp_2x3", || run_hwp_subdivision(2, 3));
}

#[test]
fn native_openai_n005_hwp_3x2() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwp_3x2", || run_hwp_subdivision(3, 2));
}

#[test]
fn native_openai_n005_hwp_3x3() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwp_3x3", || run_hwp_subdivision(3, 3));
}

#[test]
fn native_openai_n005_hwp_4x2() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwp_4x2", || run_hwp_subdivision(4, 2));
}

#[test]
fn native_openai_n005_hwp_2x4() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwp_2x4", || run_hwp_subdivision(2, 4));
}

#[test]
fn native_openai_n005_hwp_4x4() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwp_4x4", || run_hwp_subdivision(4, 4));
}

#[test]
fn native_openai_n005_hwp_5x5() {
    window_tabs_test::on_worker_desktop("native_openai_n005_hwp_5x5", || run_hwp_subdivision(5, 5));
}

fn same_hwpunit_within_one_ulp(left: f64, right: f64) -> bool {
    left.is_finite() && right.is_finite()
        && (left == right || left.to_bits().abs_diff(right.to_bits()) == 1)
        && (left * 75.0).round() == (right * 75.0).round()
}

#[test]
fn hwp_subdivision_coordinate_comparison_rejects_visible_changes() {
    let before = 230.42666666666668;
    assert!(same_hwpunit_within_one_ulp(before, 230.42666666666665));
    assert!(!same_hwpunit_within_one_ulp(before, before + 1.0 / 75.0));
    assert!(!same_hwpunit_within_one_ulp(before, f64::from_bits(before.to_bits() + 2)));
    let text_y = 350.7284182942309;
    assert!(same_hwpunit_within_one_ulp(text_y, 350.72841829423083));
    assert!(!same_hwpunit_within_one_ulp(text_y, text_y - 1.0 / 75.0));
    assert!(!same_hwpunit_within_one_ulp(text_y, f64::from_bits(text_y.to_bits() - 2)));
    assert!(!same_hwpunit_within_one_ulp(f64::INFINITY, f64::INFINITY));
}

fn run_hwp_subdivision(rows: u16, columns: u16) {
    use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, Paragraph, ReplaceCellText, TextPosition};
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOW); }
    let scratch = tempfile::tempdir().unwrap();
    let (fallback, _) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
    state.last_provider.set(ProviderId::OpenAiResponses);
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider: ProviderId::OpenAiResponses, model: MODEL.into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let policy = scratch.path().join("policy.json");
    let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"]
    }]}).to_string()).unwrap();

    let mut editor = jueony_editor_native::open();
    let at = TextPosition { paragraph: fixture::BODY, byte: 0 };
    let blank = editor.create_document().unwrap();
    let body = editor.paste_body(blank, at, at, "\n이웃 닻\n본문 증거").unwrap().version;
    let rectangle = rows > 1 && columns > 1;
    let first = editor.insert_table_with_width(body, at, 2, 2, PageLength(if columns >= 4 { 6000 * u32::from(columns) } else if rectangle { 18000 } else { 17001 })).unwrap();
    let anchor = (1..=8).map(|index| Paragraph { section: 0, index })
        .find(|&p| editor.paragraph(first.version, p) == Ok("이웃 닻")).unwrap();
    let second = editor.insert_table_with_width(first.version, TextPosition { paragraph: anchor, byte: 0 }, 1, 2, PageLength(14000)).unwrap();
    let mut version = second.version;
    for (table, row, column, value) in [(first.table, 0, 0, "한😀"), (first.table, 0, 1, "옆"),
        (first.table, 1, 0, "아래"), (second.table, 0, 0, "이웃 표")]
    {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: CellParagraph { table, row, column, paragraph: 0 }, bytes: 0..0 },
            replacement: value,
        }).unwrap().version;
    }
    let target = CellParagraph { table: first.table, row: 0, column: 0, paragraph: 0 };
    let mut vertical_rejects = Vec::new();
    if rows > 1 {
        let (width, _) = editor.table_cell_size(version, target).unwrap();
        version = editor.set_table_cell_size(version, target, (width, PageLength(if columns == 2 { 1800 } else { 1801 }))).unwrap();
        let short = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
        let short = editor.open_document(&short).unwrap();
        let short = editor.set_cell_vertical_alignment(short, target, jueony_editor_native::CellVerticalAlignment::Top).unwrap();
        vertical_rejects.push(("short-rendered-row", editor.encode_document(short, DocumentFormat::Hwp).unwrap(), target, false));
        let long = "한😀 글자 잘림 확인 ".repeat(6);
        let crowded = editor.replace_cell_text(ReplaceCellText {
            version: short, range: CellTextRange { paragraph: target, bytes: 0.."한😀".len() },
            replacement: &long,
        }).unwrap().version;
        vertical_rejects.push(("would-clip", editor.encode_document(crowded, DocumentFormat::Hwp).unwrap(), target, false));

        version = editor.set_table_cell_size(version, target, (width, PageLength(if rows >= 4 { 3000 * u32::from(rows) } else { 9000 }))).unwrap();
        let centered = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
        let tall = editor.open_document(&centered).unwrap();
        vertical_rejects.push(("centered-retained-text", centered, target, false));
        version = editor.set_cell_vertical_alignment(tall, target, jueony_editor_native::CellVerticalAlignment::Top).unwrap();
    }
    if columns >= 4 {
        version = editor.set_cell_bold(version, target, true).unwrap();
    }
    let original = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
    let initial = editor.open_document(&original).unwrap();
    let old_layout = editor.page_layout(initial, 0..1).unwrap();
    assert_eq!(editor.subdivide_body_cell(initial, target, 9, 3), Err(jueony_editor_native::DocumentError::Unsupported));
    let writable = editor.open_document(&original).unwrap();
    let result = editor.subdivide_body_cell(writable, target, rows, columns);
    assert!(result.is_ok(), "HWP {rows}x{columns} source {:?}, alignment {:?}, owner {:?}: {result:?}",
        editor.table_cell_size(initial, target), editor.cell_vertical_alignment(initial, target), target.table);
    let body_end = (1..=10).map(|index| Paragraph { section: 0, index })
        .find(|&p| editor.paragraph(version, p) == Ok("본문 증거")).unwrap();
    let multi = editor.insert_page_break(version, TextPosition { paragraph: body_end, byte: 0 }).unwrap().version;
    let multi_bytes = editor.encode_document(multi, DocumentFormat::Hwp).unwrap();
    let multi_opened = editor.open_document(&multi_bytes).unwrap();
    assert_eq!(editor.page_layout(multi_opened, 0..1).unwrap().total_pages, 2);

    let protected = editor.open_document(&fixture::protect_first_cell(&fixture::fixture(3500, false))).unwrap();
    let protected_table = editor.tables(protected, fixture::BODY).unwrap()[0];
    let protected_bytes = editor.encode_document(protected, DocumentFormat::Hwp).unwrap();
    let (merged, merged_version, merged_cell) = crate::agent_review::split_primary_fixture();
    let merged_bytes = merged.encode_document(merged_version, DocumentFormat::Hwp).unwrap();
    let mut rejected = vec![
        ("multi-page", multi_bytes, target, false),
        ("protected-cell", protected_bytes, CellParagraph { table: protected_table, ..target }, false),
        ("merged-cell", merged_bytes, merged_cell, true),
    ];
    if columns == 3 {
        for (case, width) in [("narrow", 5001), ("would-clip", 9001)] {
            let seed = editor.create_document().unwrap();
            let table = editor.insert_table_with_width(seed, at, 2, 2, PageLength(width)).unwrap();
            let cell = CellParagraph { table: table.table, ..target };
            let set = editor.replace_cell_text(ReplaceCellText {
                version: table.version, range: CellTextRange { paragraph: cell, bytes: 0..0 },
                replacement: "한😀",
            }).unwrap().version;
            rejected.push((case, editor.encode_document(set, DocumentFormat::Hwp).unwrap(), cell, false));
        }
    }
    rejected.extend(vertical_rejects);
    let command = match (rows, columns) {
        (2, 1) => MenuCommand::ModelSubdivideTall,
        (2, 2) => MenuCommand::ModelSubdivideGrid,
        (2, 3 | 4) | (3, 2 | 3) | (4, 2 | 4) | (5, 5) => MenuCommand::ModelSubdivideBoundedGrid,
        (3, 1) => MenuCommand::ModelSubdivideVerticalThirds,
        (1, 3) => MenuCommand::ModelSubdivideThirds,
        _ => MenuCommand::ModelSubdivideWide,
    };
    let invoke = || {
        if matches!((rows, columns), (2, 3 | 4) | (3, 2 | 3) | (4, 2 | 4) | (5, 5)) {
            with_grid_dimensions(owner, &format!("{rows}x{columns}"), true, || menu(owner, command))
        } else {
            menu(owner, command);
            true
        }
    };
    for (case, bytes, cell, merged) in rejected {
        let path = scratch.path().join(format!("{case}.hwp"));
        std::fs::write(&path, &bytes).unwrap();
        assert!(state.create_document_tab(owner, Some(path.clone())));
        if merged {
            window_tabs_test::click_table_cell(&window, cell.row, cell.column, true);
        } else {
            window_tabs_test::click_owned_table_cell(&window, cell.table, cell.row, cell.column);
        }
        let v = state.preview.borrow().page_with_version().unwrap().0;
        let code = editor.open_document(&bytes).unwrap();
        let serialized = editor.encode_document(code, DocumentFormat::Hwp).unwrap();
        assert_eq!(editor.subdivide_body_cell(code, cell, rows, columns), Err(jueony_editor_native::DocumentError::Unsupported), "{case}");
        assert!(matches!(editor.undo(code), Err(jueony_editor_native::DocumentError::HistoryUnavailable)));
        assert_eq!(editor.encode_document(code, DocumentFormat::Hwp).unwrap(), serialized);
        let _ = invoke();
        assert!(!state.model_session.has_request());
        menu(owner, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().page_with_version().unwrap().0, v);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        println!("{case}: refused; preserved original and Undo");
    }
    for case in ["manual", "deny", "inject", "edit-cancel", "stale", "read-only", "apply"] {
        let path = scratch.path().join(format!("{case}.hwp"));
        std::fs::write(&path, &original).unwrap();
        assert!(state.create_document_tab(owner, Some(path.clone())));
        window_tabs_test::click_owned_table_cell(&window, first.table, 0, 0);
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        let before = stamp();
        let dimensions = format!("{rows}x{columns}");
        println!("HWP {dimensions}/{case}: begin");
        if case == "manual" {
            assert!(with_grid_dimensions(owner, "2x3", false, || menu(owner, MenuCommand::ModelSubdivideBoundedGrid)));
            assert!(!state.model_session.has_request());
            assert_eq!(stamp(), before);
            println!("HWP {dimensions}/manual: unsupported Agent menu checks returned");
            for (value, accept) in [("9x3", true), ("3x", true), (dimensions.as_str(), false)] {
                assert!(with_grid_dimensions(owner, value, accept, || menu(owner, MenuCommand::SubdivideBodyCell)));
                assert_eq!(stamp(), before);
            }
            println!("HWP {dimensions}/manual: unsupported shape and cancellation preserved revision");
            assert!(with_grid_dimensions(owner, &dimensions, true, || menu(owner, MenuCommand::SubdivideBodyCell)));
        } else if case == "deny" {
            decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, || assert!(invoke()));
            assert_eq!(stamp(), before);
            assert!(std::fs::read(path).unwrap() == original);
            continue;
        } else if case == "read-only" {
            let saved = std::fs::metadata(&path).unwrap().permissions();
            let mut flags = saved.clone();
            flags.set_readonly(true);
            std::fs::set_permissions(&path, flags).unwrap();
            let _ = invoke();
            assert!(!state.model_session.has_request());
            assert_eq!(stamp(), before);
            std::fs::set_permissions(&path, saved).unwrap();
            assert!(std::fs::read(path).unwrap() == original);
            continue;
        } else {
            let args = if case == "inject" { json!({"slot":0,"columns":4}) } else { json!({"slot":0}) };
            let call = json!({"type":"function_call","status":"completed","call_id":"hwp_split","name":TOOL,"arguments":args.to_string()});
            let payload = serde_json::to_vec(&json!({"status":"completed","output":[call]})).unwrap();
            let (release, gate) = mpsc::channel();
            let (port, wire, server) = openai_server_with_response_gate(payload, false, Some(gate));
            OPENAI_WIRE.set(Some(port));
            set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, || assert!(invoke()));
            set_institutional_policy_fixture(None);
            assert!(state.model_session.has_request());
            let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            assert_eq!(sent["input"], PROMPT);
            assert_eq!(sent["tools"][0]["parameters"], json!({
                "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},"required":["slot"],"additionalProperties":false
            }));
            release.send(()).unwrap();
            server.join().unwrap();
            wait_for_worker(state);
            let worker = state.model_session.test_worker().unwrap().id;
            if case == "inject" {
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
            } else {
                let accept = case != "edit-cancel";
                REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
                assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                unsafe { let _ = KillTimer(Some(owner), 127); }
                assert!(REVIEW_ACTION.take().is_none());
                let [_, _, description] = OBSERVED.take().unwrap();
                assert!(description.contains(&format!("{rows}행 × {columns}열")));
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, accept);
                if case == "stale" { window_tabs_test::click_owned_table_cell(&window, first.table, 0, 1); }
                if queued { unsafe { DispatchMessageW(&message); } }
            }
        }

        if matches!(case, "manual" | "apply") {
            assert_eq!(stamp().revision, before.revision + 1, "{case}: {:?}", state.preview.borrow().notice());
            let saved = scratch.path().join(format!("{case}-result.hwp"));
            state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
            let data = std::fs::read(&saved).unwrap();
            assert_eq!(&data[..8], &[0xd0,0xcf,0x11,0xe0,0xa1,0xb1,0x1a,0xe1]);
            let after = editor.open_file(saved).unwrap();
            let layout = editor.page_layout(after, 0..1).unwrap();
            assert_eq!(layout.total_pages, 1);
            let (actual_tables, original_tables) = (&layout.pages[0].tables, &old_layout.pages[0].tables);
            if (rows, columns) == (5, 5) {
                assert_eq!(actual_tables.len(), original_tables.len());
                for (index, (actual, original)) in actual_tables.iter().zip(original_tables).enumerate() {
                    assert_eq!((actual.x, actual.y, actual.width), (original.x, original.y, original.width));
                    // The target frame height can be summed in a different order after subdivision.
                    if index == 0 {
                        assert!(same_hwpunit_within_one_ulp(actual.height, original.height),
                            "HWP 5x5 target table heights differ: {} vs {}", actual.height, original.height);
                    } else {
                        assert_eq!(actual.height, original.height);
                    }
                }
            } else {
                assert_eq!(actual_tables, original_tables);
            }
            assert_eq!(editor.cell_paragraph(after, target), Ok("한😀"));
            let old_cell = old_layout.pages[0].table_cells.iter()
                .find(|cell| (cell.table, cell.row, cell.column) == (first.table, 0, 0)).unwrap();
            let units = |value: f64| (value * 75.0).round() as i64;
            let width = units(old_cell.bounds.width);
            if rectangle {
                let part = |row, column| layout.pages[0].table_cells.iter()
                    .find(|cell| (cell.table, cell.row, cell.column) == (first.table, row, column)).unwrap().bounds;
                let edges = |bounds: jueony_editor_native::PageRect| {
                    [bounds.x, bounds.y, bounds.x + bounds.width, bounds.y + bounds.height].map(units)
                };
                let [left, top, right, bottom] = edges(old_cell.bounds);
                let mut y = top;
                for row in 0..rows {
                    let mut x = left;
                    let end = edges(part(row, 0))[3];
                    assert!(((end - y) * i64::from(rows) - (bottom - top)).abs() <= i64::from(rows.max(3)));
                    for column in 0..columns {
                        let next = edges(part(0, column))[2];
                        assert_eq!(edges(part(row, column)), [x, y, next, end]);
                        assert!(((next - x) * i64::from(columns) - width).abs() <= i64::from(columns.max(3)));
                        if (row, column) != (0, 0) {
                            assert_eq!(editor.cell_paragraph(after, CellParagraph { row, column, ..target }), Ok(""));
                        }
                        x = next;
                    }
                    assert_eq!(x, right);
                    y = end;
                }
                assert_eq!(y, bottom);
                for text in ["한😀", "옆", "아래", "이웃 표"] {
                    let rendered = |page: &jueony_editor_native::DocumentPage| {
                        let mut matches = page.text.iter().filter(|run| run.text == text);
                        let run = matches.next().unwrap();
                        if (rows, columns) == (5, 5) {
                            assert!(matches.next().is_none(), "ambiguous HWP subdivision witness: {text}");
                        }
                        run.clone()
                    };
                    let mut actual = rendered(&layout.pages[0]);
                    let original = rendered(&old_layout.pages[0]);
                    if (rows, columns) == (5, 5) {
                        // Bounds and baseline share the vertical origin computed from the table rows.
                        assert!(same_hwpunit_within_one_ulp(actual.bounds.y, original.bounds.y),
                            "{text}: text y differs: {} vs {}", actual.bounds.y, original.bounds.y);
                        assert!(same_hwpunit_within_one_ulp(actual.baseline_y, original.baseline_y),
                            "{text}: baseline y differs: {} vs {}", actual.baseline_y, original.baseline_y);
                        actual.bounds.y = original.bounds.y;
                        actual.baseline_y = original.baseline_y;
                        assert_eq!(actual, original, "{text}: text geometry or properties changed");
                    } else {
                        let existing_projection = |run: jueony_editor_native::PageTextRun|
                            (run.bounds, run.font_weight, run.font_size, run.font_slant, run.underline);
                        assert_eq!(existing_projection(actual), existing_projection(original));
                    }
                }
            } else if rows > 1 {
                let part = |row| layout.pages[0].table_cells.iter()
                    .find(|cell| (cell.table, cell.row, cell.column) == (first.table, row, 0)).unwrap().bounds;
                let mut edge = units(old_cell.bounds.y);
                for row in 0..rows {
                    let bounds = part(row);
                    assert_eq!(units(bounds.width), width);
                    assert_eq!(units(bounds.y), edge);
                    edge = units(bounds.y + bounds.height);
                    if row > 0 {
                        assert_eq!(editor.cell_paragraph(after, CellParagraph { row, ..target }), Ok(""));
                    }
                }
                assert_eq!(edge, units(old_cell.bounds.y + old_cell.bounds.height));
                // The adjacent cell spans the new rows without moving its text.
                for value in ["한😀", "옆"] {
                    let rendered = |page: &jueony_editor_native::DocumentPage| {
                        let run = page.text.iter().find(|run| run.text == value).unwrap();
                        (run.bounds, run.font_weight, run.font_size, run.font_slant, run.underline)
                    };
                    assert_eq!(rendered(&layout.pages[0]), rendered(&old_layout.pages[0]));
                }
                assert_eq!(editor.cell_paragraph(after, CellParagraph { row: rows, ..target }), Ok("아래"));
            } else {
                for column in 0..columns {
                    let part = layout.pages[0].table_cells.iter()
                        .find(|cell| (cell.table, cell.row, cell.column) == (first.table, 0, column)).unwrap();
                    assert_eq!(units(part.bounds.width), width / i64::from(columns)
                        + if column == 0 { width % i64::from(columns) } else { 0 });
                    assert_eq!(part.bounds.height, old_cell.bounds.height);
                    if column != 0 {
                        assert_eq!(editor.cell_paragraph(after, CellParagraph { column, ..target }), Ok(""));
                    }
                }
                assert_eq!(editor.cell_paragraph(after, CellParagraph { column: columns, ..target }), Ok("옆"));
            }
            assert_eq!(editor.cell_paragraph(after, CellParagraph { table: second.table, ..target }), Ok("이웃 표"));
            menu(owner, MenuCommand::Undo);
            let output = scratch.path().join(format!("{case}-undo.hwp"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let restored = editor.open_file(output).unwrap();
            assert_eq!(editor.page_layout(restored, 0..1).unwrap(), old_layout);
            if columns >= 4 {
                menu(owner, MenuCommand::Redo);
                let output = scratch.path().join(format!("{case}-redo.hwp"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let redone = editor.open_file(output).unwrap();
                assert_eq!(editor.page_layout(redone, 0..1).unwrap(), layout);
                menu(owner, MenuCommand::Undo);
            }
        } else {
            assert_eq!(stamp(), before, "{case}: {:?}", state.preview.borrow().notice());
        }
        let before_undo = stamp();
        menu(owner, MenuCommand::Undo);
        assert_eq!(stamp(), before_undo);
        assert!(std::fs::read(path).unwrap() == original);
        println!("{case}: passed");
    }
    FIXTURE.take();
}
