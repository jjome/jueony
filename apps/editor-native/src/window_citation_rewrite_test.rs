use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::window_institution_policy_test::set_institutional_policy_fixture;
use serde_json::{Value, json};

#[path = "../tests/support/excel_fixture.rs"]
mod workbook_fixture;

#[test]
#[ignore = "requires inactive Win32 desktop and localhost WinHTTP"]
fn native_openai_citation_rewrite_menu() {
    exercise_citation_rewrite::<false, false>();
}

#[test]
#[ignore = "requires inactive Win32 desktop and localhost WinHTTP"]
fn native_openai_excel_citation_rewrite_menu() {
    exercise_citation_rewrite::<true, false>();
}

#[test]
#[ignore = "requires inactive Win32 desktop and localhost WinHTTP"]
fn native_openai_excel_c2_citation_replaces_selected_budget_cell() {
    exercise_citation_rewrite::<true, true>();
}

pub(in crate::window) fn with_citation_desktop(exercise: impl FnOnce()) {
    use windows::Win32::Foundation::HANDLE;
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    windows::core::link!("user32.dll" "system" fn OpenDesktopW(name: PCWSTR, flags: u32, inherit: i32, access: u32) -> HANDLE);
    windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> windows::core::BOOL);
    struct Desktop(HANDLE);
    impl Drop for Desktop {
        fn drop(&mut self) { unsafe { let _ = CloseDesktop(self.0); } }
    }
    let name: Vec<_> = format!("Jueony-CitationRewrite-{}", std::process::id()).encode_utf16().chain([0]).collect();
    // The reference dialog's CBT hook also needs DESKTOP_HOOKCONTROL.
    let desktop = Desktop(unsafe { OpenDesktopW(PCWSTR(name.as_ptr()), 0, 0, 0x008f) });
    assert!(!desktop.0.is_invalid());
    assert!(unsafe { SetThreadDesktop(desktop.0) }.as_bool());
    exercise();
}

pub(in crate::window) fn budget_cell_workbook() -> Vec<u8> { workbook_fixture::budget_cell_fixture() }

fn exercise_citation_rewrite<const EXCEL: bool, const CELL: bool>() {
    use jueony_editor_native::{CellParagraph, CellTextPosition, CellTextRange, ReplaceCellText};
    const REFERENCE_TEXT: &str = "인용 근거: 테스트 지시문 [대상 슬롯 1]";

    on_test_desktop("CitationRewrite", |_| with_citation_desktop(|| {
        let excel = EXCEL;
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let directory = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let linked = scratch.path().join("linked");
        std::fs::create_dir(&linked).unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: directory.clone(), port: SyntheticPort(fallback), pdf_tool: None }));
        let mut store = WorkspaceStore::open(&directory).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
            else { panic!("workspace") };
        let other = if CELL {
            let WorkspaceChange::WorkspaceCreated(other) = store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap()
                else { panic!("workspace") };
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            Some(other)
        } else { None };
        let mut folder = store.attach_folder(workspace, &linked).unwrap();
        let target_root = scratch.path().join("documents");
        std::fs::create_dir(&target_root).unwrap();
        if excel { store.set_work_root(workspace, Some(&target_root)).unwrap(); }
        let policy = scratch.path().join("policy.json");
        let provider = ProviderId::OpenAiResponses;
        let model = "gpt-4.1-mini";
        let selection = ModelSelection::openai(model.into()).unwrap();
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        store.set_chat_model(workspace, thread, store.state().revision(), Some(selection.clone())).unwrap();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),
            "uploads":["prompt","selected_body","reference_excerpt"]
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let window = Window::create().unwrap();
        let (owner, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let paragraph = Paragraph { section: 0, index: 0 };
        let encode = |text, format| {
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
            }).unwrap();
            editor.encode_document(version, format).unwrap()
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let reference = linked.join(if excel { "proof.xlsx".into() } else { format!("proof.{ext}") });
            let reference_bytes = if CELL {
                workbook_fixture::budget_cell_fixture()
            } else if excel {
                workbook_fixture::fixture("worksheets/current.xml", "이전", "48000.00")
            } else { encode(REFERENCE_TEXT, format) };
            std::fs::write(&reference, &reference_bytes).unwrap();
            let label = if ext == "hwp" { "proof.hwp" } else { "proof.hwpx" };
            let scenario = if excel { pdf_driver::Scenario {
                files: 1, hits: 1, selection: 0, expected_rows: &[], verify_stale_query: false,
                insufficient_status: None, needle: if CELL { "14500000" } else { "48000" }, label: "proof.xlsx",
                location: if CELL { "현행!C2" } else { "현행!B1" },
                excluded: &["숨김", "이전", "미선택"],
            }} else { pdf_driver::Scenario {
                files: 1, hits: 1, selection: 0, expected_rows: &[], verify_stale_query: false,
                insufficient_status: None, needle: REFERENCE_TEXT, label,
                location: "1구역 본문 1번째 문단", excluded: &[],
            }};
            let mut cases = vec!["request-cancel", "transfer-cancel", "edit-cancel", "late-replace", "apply"];
            if CELL { cases.splice(4..4, ["before-transfer-roundtrip", "after-edit-roundtrip"]); }
            else if excel { cases.insert(4, "late-detach"); }
            else { cases.insert(4, "mixed-outside-tool"); }
            for case in cases {
                if !CELL && ext == "hwp" && case == "edit-cancel" {
                    store.refresh().unwrap();
                    store.set_chat_model(workspace, thread, store.state().revision(), None).unwrap();
                }
                let file = target_root.join(format!("{case}.{ext}"));
                let old = if CELL { "12,000,000원" } else { "ABCD" };
                let new = if CELL { "14,500,000원" } else { "REVIEWED" };
                let (seed, target) = if CELL {
                    let mut editor = jueony_editor_native::open();
                    let blank = editor.create_document().unwrap();
                    let version = editor.insert_table(blank, TextPosition { paragraph, byte: 0 }, 2, 2).unwrap();
                    let table = editor.tables(version, paragraph).unwrap()[0];
                    let cell = CellParagraph { table, row: 1, column: 1, paragraph: 0 };
                    let label = CellParagraph { column: 0, ..cell };
                    let mut version = version;
                    for (at, replacement) in [(label, "장비비"), (cell, old)] {
                        version = editor.replace_cell_text(ReplaceCellText {
                            version, range: CellTextRange { paragraph: at, bytes: 0..0 }, replacement,
                        }).unwrap().version;
                    }
                    (editor.encode_document(version, format).unwrap(), Some(cell))
                } else { (encode(old, format), None) };
                if excel {
                    let mut editor = jueony_editor_native::open();
                    let version = editor.open_document(&seed).unwrap();
                    store.refresh().unwrap();
                    editor.save_document_with_automatic_history(version, Some(file.clone()), &mut store, workspace)
                        .unwrap().1.unwrap();
                } else {
                    std::fs::write(&file, seed).unwrap();
                }
                let body_bytes = std::fs::read(&file).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                let history = excel.then(|| {
                    store.refresh().unwrap();
                    let id = state.preview.borrow().workspace_history_document_id(&mut store, workspace)
                        .unwrap().unwrap();
                    let history = jueony_editor_native::document_history::WorkspaceHistory::open(&mut store, workspace).unwrap();
                    let baseline = history.versions(&id, format).unwrap();
                    assert_eq!(baseline.len(), 1);
                    (history, id, baseline[0].id.clone())
                });
                if let Some(paragraph) = target {
                    let mut preview = state.preview.borrow_mut();
                    preview.select_simple_cell_text_for_test(CellTextPosition { paragraph, byte: old.len() }, 0);
                    state.sync_active_tsf(&mut preview);
                } else { select_fixture_body(state); }
                let start = state.preview.borrow().text_snapshot().unwrap().version;
                let launch = || menu(owner, if CELL { MenuCommand::ModelSimpleCellTextWithExcel } else { MenuCommand::ModelCitationRewrite });
                let allows_wire = !matches!(case, "request-cancel" | "transfer-cancel" | "before-transfer-roundtrip");
                let blocked = (CELL && !allows_wire).then(|| {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    OPENAI_WIRE.set(Some(listener.local_addr().unwrap().port()));
                    listener
                });
                let wire = allows_wire.then(|| {
                    let item = if CELL { json!({
                        "type":"function_call","status":"completed","name":"replace_simple_cell_text","call_id":"excel-c2",
                        "arguments":json!({"slot":0,"replacement":new}).to_string()
                    }) } else { json!({
                        "type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":new}]
                    }) };
                    let mut output = vec![item];
                    if case == "mixed-outside-tool" {
                        output.push(json!({
                            "type":"function_call","status":"completed","name":REPLACE_BODY_TOOL,"call_id":"synthetic-outside",
                            "arguments":json!({"slot":1,"replacement":"SYNTHETIC_OUTSIDE"}).to_string()
                        }));
                    }
                    let reply = json!({"status":"completed","output":output}).to_string().into_bytes();
                    let (port, request, server) = openai_server(reply, false);
                    OPENAI_WIRE.set(Some(port));
                    (request, server)
                });
                let switch_profile = directory.clone();
                let roundtrip = move || {
                    let mut store = WorkspaceStore::open(&switch_profile).unwrap();
                    store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other.unwrap() }).unwrap();
                    store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                };
                let roundtrip_before = roundtrip.clone();
                let (_, visited) = pdf_driver::with_background_search(|| {
                    pdf_driver::drive_reference(owner, scenario, move || {
                        if case == "before-transfer-roundtrip" { roundtrip_before(); }
                        case != "transfer-cancel"
                    }, || {
                        if case == "request-cancel" {
                            decline_network_review(owner, provider, model, launch);
                        } else {
                            // No saved chat model is expected before the first successful transmission.
                            store.refresh().unwrap();
                            let thread = store.state().workspace(workspace).unwrap().active_thread();
                            let preferred = store.state().thread(workspace, thread).unwrap().model_settings().map(|_| model);
                            with_review_driver(owner, provider, preferred, preferred.is_none().then_some(model), None, launch);
                        }
                    })
                });
                assert_eq!(visited, if case == "request-cancel" { 2 } else { 3 }, "{ext}/{case}");
                if let Some(listener) = blocked {
                    assert!(OPENAI_WIRE.take().is_some(), "{ext}/{case}: worker unexpectedly started");
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                }
                if let Some((request, server)) = wire {
                    let payload: Value = serde_json::from_slice(&request.recv_timeout(Duration::from_secs(3))
                        .unwrap_or_else(|error| panic!("{ext}/{case}: {error}, {:?}", state.preview.borrow().notice()))).unwrap();
                    let prompt = payload["input"][0]["content"][0]["text"].as_str().unwrap();
                    if CELL {
                        assert!(prompt.ends_with(&serde_json::to_string(old).unwrap()));
                        assert!(!prompt.contains("장비비"));
                        assert_eq!(payload["input"][0]["role"], "user");
                        assert_eq!(payload["tools"].as_array().unwrap().len(), 1);
                        assert_eq!(payload["tool_choice"], json!({"type":"function","name":"replace_simple_cell_text"}));
                        assert_eq!(payload["tools"][0]["parameters"]["properties"]["slot"]["enum"], json!([0]));
                    } else { assert!(prompt.ends_with(old)); }
                    let excerpt = payload["input"][0]["content"][1]["text"].as_str().unwrap();
                    if excel {
                        let data: Value = serde_json::from_str(excerpt).unwrap();
                        let citations = data["citations"].as_array().unwrap();
                        assert_eq!(citations.len(), 1);
                        assert_eq!(citations[0]["label"], "proof.xlsx");
                        assert_eq!(citations[0]["location"], json!({"kind":"excel_cell","sheet":"현행","cell":if CELL {"C2"} else {"B1"}}));
                        assert_eq!(citations[0]["excerpt"], if CELL { "14500000" } else { "48000.00" });
                        if CELL { assert!(!excerpt.contains("제목") && !excerpt.contains("11000000")); }
                    } else {
                        let data: Value = serde_json::from_str(excerpt).unwrap();
                        assert_eq!(data["citations"][0]["excerpt"], REFERENCE_TEXT);
                        assert!(!prompt.contains(REFERENCE_TEXT));
                        assert_eq!(payload["input"][0]["role"], "user");
                    }
                    if !CELL { assert!(payload.get("tools").is_none()); }
                    server.join().unwrap();
                    wait_for_worker(state);
                    let worker = state.model_session.test_worker().unwrap().id;
                    REVIEW_ACTION.set(Some((!matches!(case, "edit-cancel" | "mixed-outside-tool"), Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 6097, 20, Some(drive_tool_review)) };
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
                    let unconsumed_review = REVIEW_ACTION.take().is_some();
                    assert_eq!(unconsumed_review, case == "mixed-outside-tool");
                    if case == "mixed-outside-tool" {
                        assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                        menu(owner, MenuCommand::Undo);
                    }
                    if case == "late-replace" {
                        std::fs::rename(&reference, linked.join("parked")).unwrap();
                        std::fs::write(&reference, &reference_bytes).unwrap();
                    }
                    if case == "late-detach" {
                        store.refresh().unwrap();
                        store.detach_folder(workspace, folder).unwrap();
                    }
                    if case == "after-edit-roundtrip" { roundtrip(); }
                    let mut message = MSG::default();
                    let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                    assert_eq!(queued, !matches!(case, "edit-cancel" | "mixed-outside-tool"));
                    if queued { unsafe { DispatchMessageW(&message); } }
                    if case == "late-detach" {
                        folder = store.attach_folder(workspace, &linked).unwrap();
                    }
                    if case == "late-replace" {
                        std::fs::remove_file(&reference).unwrap();
                        std::fs::rename(linked.join("parked"), &reference).unwrap();
                    }
                }
                if case == "apply" {
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, new);
                    assert_eq!(std::fs::read(&file).unwrap(), body_bytes);
                    if let Some((history, id, baseline)) = &history {
                        let versions = history.versions(id, format).unwrap();
                        assert_eq!(versions.len(), 2);
                        let edit = versions.iter().find(|version| version.name.starts_with("ai-")).unwrap();
                        let before = history.read_before_version(id, format, &edit.id).unwrap().unwrap();
                        let after = history.read_version(id, format, &edit.id).unwrap().unwrap();
                        assert_ne!(before, after);
                        let mut editor = jueony_editor_native::open();
                        let before = editor.open_document(&before).unwrap();
                        if let Some(cell) = target { assert_eq!(editor.cell_paragraph(before, cell).unwrap(), old); }
                        else { assert_eq!(editor.paragraph(before, paragraph).unwrap(), old); }
                        let after = editor.open_document(&after).unwrap();
                        if let Some(cell) = target {
                            assert_eq!(editor.cell_paragraph(after, cell).unwrap(), new);
                            assert_eq!(editor.cell_paragraph(after, CellParagraph { column: 0, ..cell }).unwrap(), "장비비");
                        }
                        else { assert_eq!(editor.paragraph(after, paragraph).unwrap(), new); }
                        menu(owner, MenuCommand::Save);
                        let versions = history.versions(id, format).unwrap();
                        assert_eq!(versions.len(), 3);
                        let save = versions.iter().find(|version| version.name.starts_with("auto-") && version.id != *baseline).unwrap();
                        assert_ne!(save.id, edit.id);
                        assert_eq!(history.read_before_version(id, format, &save.id).unwrap(), None);
                        assert_eq!(history.read_version(id, format, &save.id).unwrap().unwrap(), std::fs::read(&file).unwrap());
                    }
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, old);
                } else {
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, start);
                    if let Some((history, id, baseline)) = &history {
                        let versions = history.versions(id, format).unwrap();
                        assert_eq!(versions.len(), 1);
                        assert_eq!(versions[0].id, *baseline);
                    }
                }
                assert!(!state.model_session.has_request() && !state.model_session.has_review());
                if !(excel && case == "apply") { assert_eq!(std::fs::read(&file).unwrap(), body_bytes); }
                assert_eq!(std::fs::read(&reference).unwrap(), reference_bytes);
                println!("{ext}/{case}: verified");
            }
            std::fs::remove_file(reference).unwrap();
        }
    }));
}
