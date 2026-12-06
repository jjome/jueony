use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use crate::profile_directory::MACRO_TEST_PROFILE;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "toggle_table_header_repeat";
const PROMPT: &str = "로컬에서 확인한 제목행 반복 변경을 제안하세요.";
const ASSIGN_PROMPT: &str = "로컬에서 확인한 연속 제목행 지정을 제안하세요.";

thread_local! { static ASSIGN_INPUT: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) }; }

unsafe extern "system" fn choose_assignment(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, GetDlgItem, SetDlgItemInt};
    let Some(dialog) = owned_popup(owner) else { return };
    let Ok(repeat) = (unsafe { GetDlgItem(Some(dialog), 641) }) else { return };
    let Some(rows) = ASSIGN_INPUT.take() else { return };
    let command = if rows == 0 { IDCANCEL } else {
        let _ = unsafe { SetDlgItemInt(dialog, 640, rows, false) };
        let _ = unsafe { SendMessageW(repeat, BM_CLICK, None, None) };
        IDOK
    };
    let _ = unsafe { KillTimer(Some(owner), timer) };
    let _ = unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None) };
}

#[test]
fn native_openai_a006_repeat_titles() {
    window_tabs_test::on_worker_desktop("native_openai_a006_repeat_titles", || exercise_titles(false));
}

#[test]
fn native_openai_a006_assign_titles() {
    window_tabs_test::on_worker_desktop("native_openai_a006_assign_titles", || exercise_titles(true));
}

fn exercise_titles(assign: bool) {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let root = scratch.path().join("work");
        std::fs::create_dir(&root).unwrap();
        let mut protection = None;
        if assign {
            use crate::profile_directory::{ProfileArea, ProfileDirectory};
            use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};
            let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            let mut store = WorkspaceStore::open(&profile).unwrap();
            let WorkspaceChange::WorkspaceCreated(workspace) =
                store.apply(WorkspaceCommand::CreateWorkspace { name: "제목행" }).unwrap() else { panic!() };
            store.set_work_root(workspace, Some(&root)).unwrap();
            protection = Some((store, workspace));
        }
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        if assign {
            use windows::Win32::UI::WindowsAndMessaging::{GetMenuState, MF_BYCOMMAND};
            let native = unsafe { crate::document_menu::document_menu(owner) };
            for (id, command) in [
                (1693, MenuCommand::ModelAssignTitles), (1661, MenuCommand::ModelRepeatTitles),
                (1642, MenuCommand::ModelCellWidth), (1812, MenuCommand::ModelRowHeight),
                (1659, MenuCommand::ModelSectionTabs), (1690, MenuCommand::ModelSectionColumns),
                (1691, MenuCommand::ModelSectionPaper), (1682, MenuCommand::ModelCreateBasicBullet),
                (1683, MenuCommand::ModelCreateBasicNumbering), (1684, MenuCommand::ModelChangeStoredList),
            ] {
                assert_eq!(command as u32, id);
                assert_eq!(MenuCommand::from_window_message(WPARAM(id as usize), LPARAM(0)), Some(command));
                assert_ne!(unsafe { GetMenuState(native, id, MF_BYCOMMAND) }, u32::MAX);
            }
        }
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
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
        use jueony_editor_native::{CellParagraph, Paragraph, TablePageBreak, TablePagination};
        use rhwp_wrap as wrap;

        let mut fixture = wrap::new_document(wrap::NewDocument::default()).unwrap();
        let first = wrap::BodyParagraph { section: 0, paragraph: 0 };
        let start = wrap::TextPosition { paragraph: first, byte: 0 };
        for _ in 0..35 {
            fixture.apply(wrap::DocumentEdit::SplitParagraph { at: start }).unwrap();
            fixture.apply(wrap::DocumentEdit::ReplaceText {
                range: wrap::TextRange { paragraph: first, bytes: 0..0 }, replacement: "본문",
            }).unwrap();
        }
        // Insert exactly as in the G043 row-break fixture, after the last body line.
        let bottom = wrap::BodyParagraph { section: 0, paragraph: 35 };
        fixture.apply(wrap::DocumentEdit::ReplaceText {
            range: wrap::TextRange { paragraph: bottom, bytes: 0..0 }, replacement: "본문",
        }).unwrap();
        if assign {
            fixture.apply(wrap::DocumentEdit::SplitParagraph {
                at: wrap::TextPosition { paragraph: bottom, byte: "본문".len() },
            }).unwrap();
        }
        fixture.apply(wrap::DocumentEdit::InsertTable {
            at: wrap::TextPosition { paragraph: bottom, byte: "본문".len() }, rows: 12, columns: 2,
        }).unwrap();
        let address = wrap::BodyParagraph { section: 0, paragraph: 36 };
        let table = fixture.tables_in_paragraph(address).unwrap()[0];
        for (row, word) in [(0, "첫제목"), (1, "둘째제목"), (11, "마지막자료")] {
            fixture.replace_cell_text(wrap::CellTextRange {
                paragraph: wrap::CellParagraph { table, row, column: 0, paragraph: 0 }, bytes: 0..0,
            }, word).unwrap();
        }
        if assign {
            let neighbor = wrap::BodyParagraph { section: 0, paragraph: 37 };
            fixture.apply(wrap::DocumentEdit::ReplaceText {
                range: wrap::TextRange { paragraph: neighbor, bytes: 0..0 }, replacement: "후속 본문",
            }).unwrap();
            fixture.apply(wrap::DocumentEdit::InsertTable {
                at: wrap::TextPosition { paragraph: neighbor, byte: "후속 본문".len() }, rows: 1, columns: 1,
            }).unwrap();
            let table = fixture.tables_in_paragraph(wrap::BodyParagraph { section: 0, paragraph: 38 }).unwrap()[0];
            fixture.replace_cell_text(wrap::CellTextRange {
                paragraph: wrap::CellParagraph { table, row: 0, column: 0, paragraph: 0 }, bytes: 0..0,
            }, "이웃 표").unwrap();
        }
        let fixture = fixture.encode(wrap::DocumentFormat::Hwpx).unwrap();
        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(&fixture).unwrap();
        let table = editor.tables(seed, Paragraph { section: 0, index: 36 }).unwrap()[0];
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for initially_enabled in [false, true].into_iter().filter(|&on| !assign || !on) {
                let seed = editor.open_document(&editor.encode_document(seed, format).unwrap()).unwrap();
                let before_options = TablePagination { page_break: TablePageBreak::Row,
                    header_rows: if assign { 0 } else { 2 }, repeat_header: initially_enabled };
                let seed = editor.set_table_pagination(seed, table, before_options).unwrap();
                let original = editor.encode_document(seed, format).unwrap();
                let cases: &[&str] = if assign {
                    &["local-cancel", "invalid-range", "deny", "coordinates", "decline", "tab", "late-lock", "apply"]
                } else {
                    &["deny", "policy", "coordinates", "duplicate", "stale", "source", "decline", "tab", "apply"]
                };
                for &case in cases {
                    let filename = format!("{case}-{initially_enabled}.{ext}");
                    let path = root.join(&filename);
                    std::fs::write(&path, &original).unwrap();
                    assert!(state.create_document_tab(owner, Some(path.clone())));
                    window_tabs_test::click_table_cell(&window, 0, 0, false);
                    let command = if assign { MenuCommand::ModelAssignTitles } else { MenuCommand::ModelRepeatTitles };
                    let stamp = || state.preview.borrow().page_with_version().unwrap().0;
                    let before = stamp();
                    if assign {
                        let rows = match case { "local-cancel" => 0, "invalid-range" => 12, _ => 2 };
                        ASSIGN_INPUT.set(Some(rows));
                        assert_ne!(unsafe { SetTimer(Some(owner), 792, 20, Some(choose_assignment)) }, 0);
                    }
                    if matches!(case, "local-cancel" | "invalid-range") {
                        menu(owner, command);
                        assert!(ASSIGN_INPUT.take().is_none());
                        assert!(!state.model_session.has_request());
                        assert_eq!(stamp(), before);
                        assert_eq!(std::fs::read(&path).unwrap(), original);
                        continue;
                    }
                    if case == "deny" {
                        decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, || menu(owner, command));
                        assert!(!state.model_session.has_request());
                        assert_eq!(stamp(), before);
                        assert_eq!(std::fs::read(&path).unwrap(), original);
                        continue;
                    }
                    if case == "policy" {
                        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                        listener.set_nonblocking(true).unwrap();
                        let port = listener.local_addr().unwrap().port();
                        OPENAI_WIRE.set(Some(port));
                        set_institutional_policy_fixture(Some(scratch.path().join("missing.json").into_os_string()));
                        with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, || menu(owner, command));
                        set_institutional_policy_fixture(None);
                        assert_eq!(OPENAI_WIRE.take(), Some(port));
                        assert!(listener.accept().is_err());
                        assert!(!state.model_session.has_request());
                        assert_eq!(state.preview.borrow().notice(), Some(jueony_editor_native::model_runtime::institutional_policy::PolicyError::Read.to_string().as_str()));
                        assert_eq!(stamp(), before);
                        assert_eq!(std::fs::read(&path).unwrap(), original);
                        continue;
                    }
                    let args = if case == "coordinates" { json!({"slot":0,"row":1,"headerRows":1,"repeatHeader":false}) } else { json!({"slot":0}) };
                    let tool = if assign { "set_table_header" } else { TOOL };
                    let call = json!({"type":"function_call","status":"completed","call_id":"call_grid","name":tool,"arguments":args.to_string()});
                    let output = if case == "duplicate" { vec![call.clone(), call] } else { vec![call] };
                    let payload = serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap();
                    let (release, gate) = mpsc::channel();
                    // A title assignment is dry-run on a saved and reopened copy of this two-page
                    // document before anything is sent, inside the menu. The listener is bound first
                    // so the request waits in its queue, and the loopback starts accepting only after
                    // the menu, so its five-second accept window does not include that local check.
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    OPENAI_WIRE.set(Some(listener.local_addr().unwrap().port()));
                    set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, || menu(owner, command));
                    set_institutional_policy_fixture(None);
                    assert!(state.model_session.has_request(), "{ext}/{case}: {:?}", state.preview.borrow().notice());
                    let (_, wire, server) = synthetic_model_server_on(
                        listener, vec![("200 OK", payload)], false, Some(gate), false, String::new(),
                    );
                    let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
                    if case == "stale" {
                        window_tabs_test::click_table_cell(&window, 0, 1, false);
                    }
                    if case == "source" {
                        std::fs::rename(&path, path.with_extension(format!("{ext}.original"))).unwrap();
                        std::fs::write(&path, &original).unwrap();
                    }
                    release.send(()).unwrap();
                    server.join().unwrap();
                    wait_for_worker(state);
                    let worker = state.model_session.test_worker().unwrap().id;
                    assert_eq!(sent["input"], if assign { ASSIGN_PROMPT } else { PROMPT });
                    assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
                    assert_eq!(sent["tool_choice"], json!({"type":"function","name":tool}));
                    assert_eq!(sent["tools"][0]["parameters"], json!({
                        "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                        "required":["slot"],"additionalProperties":false
                    }));
                    if matches!(case, "duplicate" | "coordinates") {
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                        assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                        assert_eq!(stamp(), before);
                        assert_eq!(std::fs::read(&path).unwrap(), original);
                        continue;
                    }
                    let apply = matches!(case, "apply" | "tab" | "late-lock");
                    REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
                    assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    unsafe { let _ = KillTimer(Some(owner), 127); }
                    assert_eq!(REVIEW_ACTION.take().is_some(), matches!(case, "stale" | "source"));
                    if !matches!(case, "stale" | "source") {
                        let [_, _, summary] = OBSERVED.take().unwrap();
                        assert!(summary.contains("제목행"));
                    }
                    assert_eq!(stamp(), before);
                    let mut message = MSG::default();
                    let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                    assert_eq!(queued, apply);
                    if case == "tab" {
                        assert!(state.create_document_tab(owner, None));
                        let other = stamp();
                        unsafe { DispatchMessageW(&message); }
                        assert_eq!(stamp(), other);
                    } else if case == "late-lock" {
                        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceMutations};
                        let (store, workspace) = protection.as_ref().unwrap();
                        let root = store.state().workspace(*workspace).unwrap().work_root().unwrap();
                        let policy = WorkspaceMutations::for_workspace(root, store.directory(), *workspace).unwrap();
                        let relative = FolderRelativePath::parse(std::path::Path::new(&filename)).unwrap();
                        policy.protect_file(&relative, true).unwrap();
                        unsafe { DispatchMessageW(&message); }
                        assert_eq!(stamp(), before);
                        policy.protect_file(&relative, false).unwrap();
                    } else if apply {
                        unsafe { DispatchMessageW(&message); }
                        assert_eq!(stamp().revision, before.revision + 1);
                        for (phase, expected) in [("changed", !initially_enabled), ("undo", initially_enabled)] {
                            if phase == "undo" { menu(owner, MenuCommand::Undo); }
                            let output = scratch.path().join(format!("{case}-{initially_enabled}-{phase}.{ext}"));
                            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                            let version = editor.open_file(output).unwrap();
                            let expected_options = TablePagination {
                                header_rows: if assign && expected { 2 } else { before_options.header_rows },
                                repeat_header: expected, ..before_options
                            };
                            assert_eq!(editor.table_pagination(version, table).unwrap(), expected_options);
                            let layout = editor.page_layout(version, 0..2).unwrap();
                            assert_eq!(layout.total_pages, 2);
                            for title in ["첫제목", "둘째제목"] {
                                assert!(layout.pages[0].text.iter().any(|run| run.text == title));
                                assert_eq!(layout.pages[1].text.iter().any(|run| run.text == title), expected);
                            }
                            assert!(layout.pages[1].text.iter().any(|run| run.text == "마지막자료"));
                            if assign {
                                assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 37 }).unwrap(), "후속 본문");
                                let neighbor = editor.tables(version, Paragraph { section: 0, index: 38 }).unwrap()[0];
                                assert_eq!(editor.table_pagination(version, neighbor).unwrap().header_rows, 0);
                                assert_eq!(editor.cell_paragraph(version, CellParagraph { table: neighbor, row: 0, column: 0, paragraph: 0 }).unwrap(), "이웃 표");
                            }
                        }
                        let undone = stamp();
                        menu(owner, MenuCommand::Undo);
                        assert_eq!(stamp(), undone);
                    }
                    assert!(std::fs::read(path).unwrap() == original);
                }
            }
        }
        FIXTURE.take();
        MACRO_TEST_PROFILE.take();
}
