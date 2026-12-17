use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::{CellParagraph, DocumentFormat, Paragraph, TextPosition, workspaces::{WorkspaceChange, WorkspaceCommand}};
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, IDNO, IDYES};

unsafe extern "system" fn confirm_boundary(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 60];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if String::from_utf16_lossy(&title[..len]) != "표 나누기 행 경계 확인" { return; }
    let answer = if timer == 4801 { IDNO } else { IDYES };
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(answer.0 as usize)), None);
    }
}

#[test]
fn native_openai_a048_table_row_split() {
    window_tabs_test::on_worker_desktop("native_openai_a048_table_row_split", || run_table_row_split(false));
}

#[test]
fn native_openai_a048_upper_span_split() {
    window_tabs_test::on_worker_desktop("native_openai_a048_upper_span_split", || run_table_row_split(true));
}

fn run_table_row_split(upper_span: bool) {
    use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use window_tabs_test::click_table_cell;
    {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "표 원본 업무" }).unwrap()
            else { panic!("synthetic workspace") };
        let WorkspaceChange::WorkspaceCreated(other) = workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "별도 업무" }).unwrap()
            else { panic!("second synthetic workspace") };
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        set_institutional_policy_fixture(None);
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.load_view_profile(profile);
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        window.draw_initial_frame().unwrap();
        let provider = ProviderId::OpenAiResponses;
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        assert_eq!(MenuCommand::ModelTableRowSplit as u32, 1692);
        let invoke = || menu(owner, MenuCommand::ModelTableRowSplit);
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        let table_count = || state.preview.borrow().page().unwrap().tables.len();
        let fixture = include_bytes!("../tests/fixtures/a048-exact-split.hwpx");
        let mut reader = jueony_editor_native::open();
        let mut seed = reader.open_document(fixture).unwrap();
        if upper_span {
            let table = reader.tables(seed, Paragraph { section: 0, index: 0 }).unwrap()[0];
            seed = reader.edit_table_span(seed, table, jueony_editor_native::TableSpanEdit::Merge {
                start: (0, 0), end: (0, 1),
            }).unwrap();
        }
        let seed_hwpx = reader.encode_document(seed, DocumentFormat::Hwpx).unwrap();
        let anchor = |index| Paragraph { section: 0, index };
        let position = |table, row, column| CellParagraph { table, row, column, paragraph: 0 };

        for (format, extension, merged) in [
            (DocumentFormat::Hwp, "hwp", include_bytes!("../tests/fixtures/g098-vertical-row.hwp").as_slice()),
            (DocumentFormat::Hwpx, "hwpx", include_bytes!("../tests/fixtures/g098-vertical-row.hwpx").as_slice()),
        ] {
            let seed = reader.open_document(&seed_hwpx).unwrap();
            let input = reader.encode_document(seed, format).unwrap();
            let baseline = reader.open_document(&input).unwrap();
            let front = reader.tables(baseline, anchor(0)).unwrap()[0];
            let paged = reader.open_document(&input).unwrap();
            let at = TextPosition { paragraph: anchor(1), byte: 0 };
            let paged = reader.insert_page_break(paged, at).unwrap().version;
            assert_eq!(reader.page_layout(paged, 0..2).unwrap().total_pages, 2);
            let pages = reader.encode_document(paged, format).unwrap();
            for case in ["merged", "page-boundary", "first-row", "cancel", "deny-send", "injected", "decline",
                "boundary-changed", "tab-changed", "workspace-changed", "source-changed", "locked", "tsf-busy", "apply"] {
                let bytes = match case {
                    "merged" => merged,
                    "page-boundary" => &pages,
                    _ => &input,
                };
                let path = scratch.path().join(format!("{case}.{extension}"));
                std::fs::write(&path, bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                println!("{extension}/{case}: selecting source boundary");
                if case == "first-row" {
                    click_table_cell(&window, 0, u16::from(!upper_span), upper_span);
                } else {
                    click_table_cell(&window, 1, 1, false);
                }
                let before = stamp();
                if matches!(case, "merged" | "page-boundary" | "first-row" | "cancel") {
                    if case == "cancel" {
                        assert_ne!(unsafe { SetTimer(Some(owner), 4801, 20, Some(confirm_boundary)) }, 0);
                    }
                    invoke();
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    println!("{extension}/{case}: verified");
                    continue;
                }
                if case == "deny-send" {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    assert_ne!(unsafe { SetTimer(Some(owner), 4802, 20, Some(confirm_boundary)) }, 0);
                    decline_network_review(owner, provider, MODEL, invoke);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    println!("{extension}/{case}: verified");
                    continue;
                }

                let args = if case == "injected" { json!({"slot":0,"atRow":0}) } else { json!({"slot":0}) };
                let reply = json!({"status":"completed","output":[{"type":"function_call","status":"completed",
                    "call_id":"call_split","name":"split_table","arguments":args.to_string()}]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                assert_ne!(unsafe { SetTimer(Some(owner), 4802, 20, Some(confirm_boundary)) }, 0);
                with_review_driver(owner, provider, Some(MODEL), None, None, invoke);
                let request: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert_eq!(request["input"], "로컬에서 확인한 행 경계에서 표를 나누도록 제안하세요.");
                assert_eq!(request["tools"][0]["name"], "split_table");
                assert_eq!(request["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false
                }));
                assert!(!request.to_string().contains("뒤🦀"));
                server.join().unwrap();
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if case != "injected" {
                    REVIEW_ACTION.set(Some((case != "decline", Instant::now() + Duration::from_secs(5))));
                    assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                }
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), 127); }
                if case != "injected" {
                    assert!(REVIEW_ACTION.take().is_none());
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("1쪽 · 1구역 · 본문 1문단의 표"));
                    assert!(new.contains("2행 위에서 나누어 1행 × 2열 표 2개"));
                    assert!(new.contains("원래 2행을 본문 3문단의 뒤 표 1행으로 옮김"));
                    assert_eq!(new.contains("앞 표의 가로 병합 유지"), upper_span);
                } else {
                    assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                }
                assert_eq!(stamp(), before);
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, !matches!(case, "decline" | "injected"));
                match case {
                    "boundary-changed" => click_table_cell(&window, 0, u16::from(!upper_span), upper_span),
                    "tab-changed" => state.change_tab_during_test_prompt(owner),
                    "source-changed" => std::fs::write(&path, b"external synthetic replacement").unwrap(),
                    "locked" => state.file_prompt.set(true),
                    "workspace-changed" => {
                        workspaces.refresh().unwrap();
                        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                    }
                    _ => (),
                }
                let dispatch_from = stamp();
                if queued {
                    let tsf_busy = (case == "tsf-busy").then(|| state.tsf.borrow_mut());
                    unsafe { DispatchMessageW(&message); }
                    drop(tsf_busy);
                }
                if case == "locked" { state.file_prompt.set(false); }
                if case == "workspace-changed" {
                    workspaces.refresh().unwrap();
                    workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                }
                if case == "apply" {
                    assert_eq!(stamp().revision, before.revision + 1);
                    assert_eq!(table_count(), 2);
                    let output = scratch.path().join(format!("approved.{extension}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let saved = reader.open_file(output).unwrap();
                    assert_eq!(reader.tables(saved, anchor(0)), Ok(vec![front]));
                    // Hangul 2024 puts the second table in the very next paragraph (12-17); a table that does
                    // not split at a page edge may keep the empty paragraph before it.
                    let second = if reader.tables(saved, anchor(1)).unwrap().is_empty() { 2 } else { 1 };
                    let [rear] = reader.tables(saved, anchor(second)).unwrap().try_into().unwrap();
                    assert_ne!(front, rear);
                    let before_layout = reader.page_layout(baseline, 0..1).unwrap();
                    let saved_layout = reader.page_layout(saved, 0..1).unwrap();
                    let bounds = |page: &jueony_editor_native::DocumentPage, cell: CellParagraph| {
                        let mut matches = page.table_cells.iter().filter(|region| {
                            (region.table, region.row, region.column) == (cell.table, cell.row, cell.column)
                        });
                        let rect = matches.next().expect("direct flat cell owner").bounds;
                        assert!(matches.next().is_none());
                        rect
                    };
                    if upper_span {
                        let [before_span] = before_layout.pages[0].merged_cells.as_slice() else { panic!("source span"); };
                        let [saved_span] = saved_layout.pages[0].merged_cells.as_slice() else { panic!("saved span"); };
                        assert_eq!((saved_span.table, saved_span.row, saved_span.column), (front, 0, 0));
                        assert!((saved_span.bounds.width - before_span.bounds.width).abs() < 0.02);
                        assert!((saved_span.bounds.height - before_span.bounds.height).abs() < 0.02);
                        let span_text = |page: &jueony_editor_native::DocumentPage, bounds: jueony_editor_native::PageRect| {
                            page.text.iter().filter(|run| run.baseline_y >= bounds.y
                                && run.baseline_y < bounds.y + bounds.height
                                && run.bounds.x >= bounds.x - 0.02
                                && run.bounds.x + run.bounds.width <= bounds.x + bounds.width + 0.02)
                                .map(|run| run.text.as_str()).collect::<String>()
                        };
                        let original = span_text(&before_layout.pages[0], before_span.bounds);
                        assert!(!original.is_empty());
                        assert_eq!(span_text(&saved_layout.pages[0], saved_span.bounds), original);
                    }
                    for (row, table) in [(0, front), (1, rear)] {
                        if upper_span && row == 0 { continue; }
                        for column in 0..2 {
                            let source = position(front, row, column);
                            let result = position(table, 0, column);
                            assert_eq!(reader.cell_paragraph(saved, result), reader.cell_paragraph(baseline, source));
                            let old = bounds(&before_layout.pages[0], source);
                            let new = bounds(&saved_layout.pages[0], result);
                            assert!((old.width - new.width).abs() < 0.02 && (old.height - new.height).abs() < 0.02,
                                "{extension}: {source:?} -> {result:?}: {old:?} -> {new:?}");
                        }
                        assert!(reader.cell_paragraph(saved, position(table, 1, 0)).is_err());
                        assert!(reader.cell_paragraph(saved, position(table, 0, 2)).is_err());
                    }
                    assert_eq!(reader.paragraph(saved, anchor(second + 1)), reader.paragraph(baseline, anchor(1)));
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(table_count(), 1);
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                    if upper_span {
                        menu(owner, MenuCommand::Redo);
                        assert_eq!(table_count(), 2);
                        assert_eq!(state.preview.borrow().page().unwrap(),
                            &reader.page_layout(saved, 0..1).unwrap().pages[0]);
                    }
                } else {
                    assert_eq!(stamp(), dispatch_from);
                }
                let expected = if case == "source-changed" { b"external synthetic replacement".as_slice() } else { bytes };
                assert_eq!(std::fs::read(path).unwrap(), expected);
                println!("{extension}/{case}: verified");
            }
        }
        FIXTURE.take();
    }
}
