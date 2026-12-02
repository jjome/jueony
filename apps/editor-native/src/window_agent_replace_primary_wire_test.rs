use super::*;
use crate::model_dialog::{confirm_model_request, chat_model_win32_test::decline_network_review};
use crate::profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory};
use jueony_editor_native::model_runtime::{OPENAI_BOOKMARK_MODEL as MODEL, institutional_policy::check_configured_request};
use serde_json::{Value, json};

const TOOL: &str = "replace_primary_cell_range";
const PROMPT: &str = "병합 주 셀에서 선택한 문구를 바꿀 문자열 하나를 제안하세요.";

unsafe extern "system" fn drive_release_request(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::{Win32::UI::WindowsAndMessaging::SetDlgItemTextW, core::w};
    let Some(dialog) = owned_popup(owner) else { return };
    let field = if unsafe { GetDlgItem(Some(dialog), 610) }.is_ok() {
        Some((610, match timer {
            138 => w!("2:둘째"),
            140 => w!("2:"),
            141 => w!("2:상단"),
            142 => w!("1:다"),
            143 => w!("1:기존"),
            144 => w!("1:다가"),
            145 => w!("1:다가😀"),
            146 => w!("1:겨"),
            147 => w!("1:겨😀"),
            _ => w!("2:둘"),
        }))
    } else if unsafe { GetDlgItem(Some(dialog), 102) }.is_ok() {
        (timer != 139).then_some((102, w!("교체 문자열로 첫을 제안하세요.")))
    } else if unsafe { GetDlgItem(Some(dialog), 105) }.is_ok() {
        None
    } else {
        return;
    };
    unsafe {
        if let Some((id, text)) = field {
            if SetDlgItemTextW(dialog, id, text).is_err() { return; }
        }
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_replace_primary_release_menu() {
    run_replace_primary_wire::<false>();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_replace_primary_between_fields() {
    run_replace_primary_wire::<true>();
}

fn run_replace_primary_wire<const ONLY_TWO_FIELDS: bool>() {
    on_test_desktop("OpenAiReplacePrimaryRelease", |_| {
        use super::super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let work = scratch.path().join("work");
        std::fs::create_dir(&work).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(
            WorkspaceCommand::CreateWorkspace { name: "병합 셀".into() },
        ).unwrap() else { panic!() };
        store.set_work_root(workspace, Some(&work)).unwrap();
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.last_provider.set(ProviderId::OpenAiResponses);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: MODEL.into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
        let policy = scratch.path().join("policy.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"],
        }]}).to_string()).unwrap();
        let (mut source, merged, primary) = split_primary_fixture();
        let tabs = source.open_document(include_bytes!("../tests/fixtures/n004-merged-sibling-tab.hwpx")).unwrap();
        let tab_owner = source.page_layout(tabs, 0..1).unwrap().pages[0].merged_cells[0].table;
        let tab_owner = CellParagraph { table: tab_owner, ..primary };
        let numbers = source.open_document(include_bytes!("../tests/fixtures/n004-merged-sibling-number.hwpx")).unwrap();
        let number_owner = source.page_layout(numbers, 0..1).unwrap().pages[0].merged_cells[0].table;
        let number_owner = CellParagraph { table: number_owner, ..primary };
        let fields = source.open_document(include_bytes!("../tests/fixtures/n004-merged-sibling-field.hwpx")).unwrap();
        let field_owner = source.page_layout(fields, 0..1).unwrap().pages[0].merged_cells[0].table;
        let field_owner = CellParagraph { table: field_owner, ..primary };
        let same = source.open_document(include_bytes!("../tests/fixtures/n004-between-fields-same.hwpx")).unwrap();
        let different_bytes = include_bytes!("../tests/fixtures/n004-between-fields-different.hwpx");
        let different = source.open_document(different_bytes).unwrap();
        let front_fields = if ONLY_TWO_FIELDS {
            let bytes = crate::window::window_table_cell_size::tests::rewrite_table_fixture(different_bytes, |xml| {
                const MARKER: &str = "<hp:t>가😀</hp:t>";
                assert_eq!(xml.matches(MARKER).count(), 1);
                xml.replace(MARKER, "<hp:t>겨😀</hp:t>")
            });
            source.open_document(&bytes).unwrap()
        } else {
            different
        };
        for (format, ext, sibling, merged, primary) in [
            (DocumentFormat::Hwp, "hwp", "plain", merged, primary),
            (DocumentFormat::Hwpx, "hwpx", "plain", merged, primary),
            (DocumentFormat::Hwp, "hwp", "tab", tabs, tab_owner),
            (DocumentFormat::Hwpx, "hwpx", "tab", tabs, tab_owner),
            (DocumentFormat::Hwp, "hwp", "number", numbers, number_owner),
            (DocumentFormat::Hwpx, "hwpx", "number", numbers, number_owner),
            (DocumentFormat::Hwp, "hwp", "field", fields, field_owner),
            (DocumentFormat::Hwpx, "hwpx", "field", fields, field_owner),
            (DocumentFormat::Hwp, "hwp", "tail", fields, field_owner),
            (DocumentFormat::Hwpx, "hwpx", "tail", fields, field_owner),
            (DocumentFormat::Hwp, "hwp", "between-same", same, field_owner),
            (DocumentFormat::Hwpx, "hwpx", "between-same", same, field_owner),
            (DocumentFormat::Hwp, "hwp", "between-different", different, field_owner),
            (DocumentFormat::Hwpx, "hwpx", "between-different", different, field_owner),
            (DocumentFormat::Hwp, "hwp", "before-fields", front_fields, field_owner),
            (DocumentFormat::Hwpx, "hwpx", "before-fields", front_fields, field_owner),
        ] {
            let between = sibling.starts_with("between-");
            let front = sibling == "before-fields";
            let two_fields = between || front;
            if two_fields != ONLY_TWO_FIELDS {
                continue;
            }
            let field_tail = sibling == "tail" || two_fields;
            let protected_sibling = sibling != "plain";
            let original_text = if between { "다가" } else if front { "겨" } else if field_tail { "다" }
                else if protected_sibling { "상단" } else { "둘째" };
            let protected_prefix = if front { "" } else { "가😀기존나" };
            let protected_suffix = match sibling {
                "between-same" => "😀기존나다",
                "between-different" => "😀가상나다",
                "before-fields" => "😀기존나다가😀가상나다",
                _ => "",
            };
            let original = source.encode_document(merged, format).unwrap();
            let readback = source.open_document(&original).unwrap();
            let original_layout = source.page_layout(readback, 0..1).unwrap();
            let target = CellParagraph { paragraph: 1, ..primary };
            let original_shapes = if two_fields { None } else {
                Some(source.merged_primary_paragraph_shape_ids(readback, target).unwrap())
            };
            let blank = source.open_document(&original).unwrap();
            let blank_bytes = if protected_sibling { Vec::new() } else {
                let blank = source.replace_merged_primary_paragraph(blank, target, original_text, "").unwrap();
                source.encode_document(blank, format).unwrap()
            };
            let scenarios: &[&str] = if between {
                &["field-range", "right-boundary", "address", "slot", "length", "utf16", "decline",
                    "stale-selection", "late-tsf", "late-lock", "stale-source", "apply"]
            } else if front {
                &["field-range", "right-boundary", "address", "length", "utf16", "decline", "stale-source", "apply"]
            } else if field_tail {
                &["field-range", "address", "slot", "length", "utf16", "decline", "late-tab", "late-tsf",
                    "late-lock", "stale-source", "apply"]
            } else if matches!(sibling, "number" | "field") {
                &["slot", "decline", "late-revision", "late-lock", "stale-source", "apply"]
            } else if protected_sibling {
                &["slot", "decline", "stale-selection", "late-lock", "stale-source", "apply"]
            } else {
                &["policy", "address", "decline", "stale-selection", "late-lock", "apply", "short", "expand", "empty",
                    "blank-nonempty", "reentry-address", "reentry-decline", "reentry-decline-again", "reentry-stale", "reentry"]
            };
            for &scenario in scenarios {
                let reentry = scenario.starts_with("reentry");
                let input_bytes = if reentry { &blank_bytes } else { &original };
                let case = if scenario == "reentry-decline-again" { "reentry-decline" } else { scenario };
                let filename = format!("{case}-{sibling}.{ext}");
                let path = work.join(&filename);
                if scenario != "reentry-decline-again" {
                    std::fs::write(&path, input_bytes).unwrap();
                    assert!(state.create_document_tab(owner, Some(path.clone())));
                }
                click_table_cell(&window, 0, 0, true);
                if sibling == "field" {
                    assert!(state.preview.borrow().capture_agent_replace_primary(0, 0.."가😀".len()).is_err());
                }
                let before = state.preview.borrow().document_version();
                let timer_id = if scenario == "field-range" { 143 }
                    else if scenario == "right-boundary" { if front { 147 } else { 145 } }
                    else if front { 146 } else if between { 144 } else if field_tail { 142 }
                    else if protected_sibling { 141 } else if reentry || scenario == "blank-nonempty" { 140 } else { 138 };
                let timer = unsafe { SetTimer(Some(owner), timer_id, 25, Some(drive_release_request)) };
                assert_ne!(timer, 0);
                if matches!(scenario, "policy" | "blank-nonempty" | "field-range" | "right-boundary") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    let rules = if scenario == "policy" { scratch.path().join("missing.json") } else { policy.clone() };
                    set_institutional_policy_fixture(Some(rules.into_os_string()));
                    menu(owner, MenuCommand::ModelReplacePrimary);
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(listener.accept().is_err());
                    assert!(!state.model_session.has_request());
                    assert_eq!(state.preview.borrow().document_version(), before);
                    assert_eq!(&std::fs::read(&path).unwrap(), input_bytes);
                    if scenario == "blank-nonempty" {
                        assert_eq!(state.preview.borrow().notice(), Some("문구를 생략한 입력은 빈 문단에만 사용할 수 있습니다."));
                    }
                    continue;
                }
                set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                let replacement = match scenario {
                    "length" if between => "한",
                    "utf16" if between => "😀가",
                    "length" => "두자",
                    "utf16" => "😀",
                    _ if between => "마바",
                    _ if field_tail => "마",
                    "decline" => "첫\u{202E}ABC🙂",
                    "short" => "새",
                    "expand" => "새로운말",
                    "empty" => "",
                    _ => "새말",
                };
                let mut arguments = json!({"slot":0,"replacement":replacement});
                if matches!(scenario, "address" | "reentry-address") { arguments["paragraph"] = json!(0); }
                if scenario == "slot" { arguments["slot"] = json!(1); }
                let reply = json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"call_replace_release","name":TOOL,
                    "arguments":arguments.to_string()
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                menu(owner, MenuCommand::ModelReplacePrimary);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(state.model_session.has_request());
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert_eq!(payload["input"], "교체 문자열로 첫을 제안하세요.");
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":TOOL}));
                if sibling == "number" {
                    let wire = payload.to_string();
                    for private in ["앞🙂", "상단", "numbering_id", "cellContext"] {
                        assert!(!wire.contains(private));
                    }
                }
                if sibling == "field" || field_tail {
                    let wire = payload.to_string();
                    for private in ["신청자", "기존", "합성둘째", "가상", "가😀", "겨😀", "상단", "Clickhere", "field_id"] {
                        assert!(!wire.contains(private));
                    }
                }
                server.join().unwrap();
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if matches!(scenario, "length" | "utf16") {
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    assert!(!state.model_session.has_review());
                    assert_eq!(state.preview.borrow().document_version(), before);
                    assert_eq!(&std::fs::read(&path).unwrap(), input_bytes);
                    continue;
                }
                if matches!(scenario, "address" | "reentry-address" | "slot") {
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                    assert!(!state.model_session.has_review());
                    assert_eq!(state.preview.borrow().document_version(), before);
                    assert_eq!(&std::fs::read(&path).unwrap(), input_bytes);
                    continue;
                }
                let apply = !matches!(scenario, "decline" | "reentry-decline" | "reentry-decline-again");
                REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
                let review = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(review, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), review); }
                assert!(REVIEW_ACTION.take().is_none());
                let [_, old, new] = OBSERVED.take().unwrap();
                let end = if reentry { 0 } else { 6 };
                let location = if field_tail {
                    let start = protected_prefix.len();
                    format!("1쪽 · 1행 1열 · 병합 주 셀 1번째 문단 · UTF-8 {start}–{}", start + original_text.len())
                } else {
                    format!("1쪽 · 1행 1열 · 병합 주 셀 2번째 문단 · UTF-8 0–{end}")
                };
                let before_text = if reentry { "(빈 문자열)" } else { original_text };
                assert_eq!(old, format!("{location}\r\n{before_text}"));
                let expected = match scenario {
                    "decline" if !field_tail => "첫\\u{202E}ABC🙂",
                    "empty" => "(빈 문자열)",
                    _ => replacement,
                };
                assert_eq!(new, format!("{location}\r\n{expected}"));
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, apply);
                if matches!(scenario, "stale-selection" | "reentry-stale") {
                    click_table_cell(&window, 1, 0, false);
                    unsafe { DispatchMessageW(&msg); }
                    assert_eq!(state.preview.borrow().document_version(), before);
                } else if scenario == "late-tab" {
                    assert!(state.create_document_tab(owner, None));
                    let active = state.preview.borrow().document_version();
                    unsafe { DispatchMessageW(&msg); }
                    assert_eq!(state.preview.borrow().document_version(), active);
                } else if scenario == "late-tsf" {
                    state.attach_tsf(owner);
                    let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                    service.with_write_lock(|| unsafe { DispatchMessageW(&msg); });
                    assert_eq!(state.preview.borrow().document_version(), before);
                } else if scenario == "late-lock" {
                    let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
                    let mutations = WorkspaceMutations::for_workspace(root, store.directory(), workspace).unwrap();
                    let relative = FolderRelativePath::parse(std::path::Path::new(&filename)).unwrap();
                    mutations.protect_file(&relative, true).unwrap();
                    unsafe { DispatchMessageW(&msg); }
                    assert_eq!(state.preview.borrow().document_version(), before);
                    mutations.protect_file(&relative, false).unwrap();
                } else if scenario == "late-revision" {
                    let edited = {
                        let mut preview = state.preview.borrow_mut();
                        let target = preview.merged_paragraph_target().unwrap();
                        assert_eq!(preview.apply_merged_paragraph(&target, 1, original_text, "직접"), Ok(true));
                        preview.document_version()
                    };
                    assert_eq!(edited.revision, before.revision + 1);
                    unsafe { DispatchMessageW(&msg); }
                    assert_eq!(state.preview.borrow().document_version(), edited);
                } else if scenario == "stale-source" {
                    let parked = path.with_extension("parked");
                    std::fs::rename(&path, &parked).unwrap();
                    std::fs::copy(&parked, &path).unwrap();
                    unsafe { DispatchMessageW(&msg); }
                    assert_eq!(state.preview.borrow().document_version(), before);
                } else if queued {
                    unsafe { DispatchMessageW(&msg); }
                    assert_eq!(state.preview.borrow().document_version().revision, before.revision + 1);
                    let mut reopened = jueony_editor_native::open();
                    let undone = if reentry { "" } else { original_text };
                    for (phase, expected) in [("changed", replacement), ("undo", undone)] {
                        if phase == "undo" { menu(owner, MenuCommand::Undo); }
                        let output = scratch.path().join(format!("{scenario}-{phase}-{sibling}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let version = reopened.open_file(output).unwrap();
                        if let Some(original_shapes) = original_shapes {
                            assert_eq!(reopened.merged_primary_paragraph(version, target), Ok(if field_tail { "상단" } else { expected }));
                            assert_eq!(reopened.merged_primary_paragraph_shape_ids(version, target), Ok(original_shapes));
                        }
                        if protected_sibling {
                            assert!(reopened.merged_primary_paragraph(version, primary).is_err());
                            assert_eq!(reopened.cell_paragraph(version, CellParagraph { row: 1, ..primary }), Ok("뒤🦀"));
                        } else {
                            assert_eq!(reopened.merged_primary_paragraph(version, primary), Ok("주 셀"));
                            assert_eq!(reopened.cell_paragraph(version, CellParagraph { row: 1, ..primary }), Ok("이웃"));
                        }
                        let mut layout = reopened.page_layout(version, 0..1).unwrap();
                        let mut baseline = original_layout.clone();
                        let original_runs = &mut baseline.pages[0].text;
                        let original_run_text = if field_tail { format!("{protected_prefix}{original_text}{protected_suffix}") }
                            else { original_text.to_owned() };
                        let run_index = original_runs.iter().position(|run| run.text == original_run_text).unwrap();
                        if expected.is_empty() {
                            original_runs.remove(run_index);
                        } else {
                            let original_run = &original_runs[run_index];
                            let edited_text = if field_tail { format!("{protected_prefix}{expected}{protected_suffix}") } else { expected.to_owned() };
                            let edited = layout.pages[0].text.iter_mut().find(|run| run.text == edited_text).unwrap();
                            edited.text.clone_from(&original_run.text);
                            edited.bounds.width = original_run.bounds.width;
                        }
                        assert_eq!(layout, baseline, "{ext}/{scenario}/{phase}");
                    }
                    let undone = state.preview.borrow().page_with_version().unwrap().0;
                    menu(owner, MenuCommand::Undo);
                    assert!(state.preview.borrow().is_current_version(undone));
                    if two_fields {
                        menu(owner, MenuCommand::Redo);
                        let output = scratch.path().join(format!("{sibling}-redo.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let version = reopened.open_file(output).unwrap();
                        assert!(reopened.find_merged_primary_field_tail(version, primary, replacement).is_ok());
                    } else if protected_sibling && !field_tail {
                        menu(owner, MenuCommand::Redo);
                        let output = scratch.path().join(format!("{sibling}-redo.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let version = reopened.open_file(output).unwrap();
                        assert_eq!(reopened.merged_primary_paragraph(version, target), Ok(replacement));
                    }
                } else {
                    assert_eq!(state.preview.borrow().document_version(), before);
                }
                assert_eq!(&std::fs::read(path).unwrap(), input_bytes);
                println!("{ext}/{sibling}/{scenario}: verified");
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
        MACRO_TEST_PROFILE.take();
    });
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a050_single_character_menu() {
    on_test_desktop("OpenAiA050Char", |_| {
        use super::super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.last_provider.set(ProviderId::OpenAiResponses);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: MODEL.into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
        let policy = scratch.path().join("policy.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"],
        }]}).to_string()).unwrap();
        let (source, merged, primary) = split_primary_fixture();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = source.encode_document(merged, format).unwrap();
            for scenario in ["policy", "extra", "long", "decline", "stale", "apply"] {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                click_table_cell(&window, 0, 0, true);
                let timer = unsafe { SetTimer(Some(owner), 139, 25, Some(drive_release_request)) };
                assert_ne!(timer, 0);
                if scenario == "policy" {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    set_institutional_policy_fixture(Some(scratch.path().join("missing.json").into_os_string()));
                    menu(owner, MenuCommand::ModelReplacePrimaryChar);
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(listener.accept().is_err());
                    assert!(!state.model_session.has_request());
                    continue;
                }
                set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                let arguments = match scenario {
                    "extra" => json!({"slot":0,"replacement":"첫","paragraph":1}),
                    "long" => json!({"slot":0,"replacement":"첫째"}),
                    _ => json!({"slot":0,"replacement":"첫"}),
                };
                let reply = json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"call_replace_release","name":TOOL,
                    "arguments":arguments.to_string()
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                menu(owner, MenuCommand::ModelReplacePrimaryChar);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(state.model_session.has_request());
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert_eq!(payload["input"], "다음 글자를 자연스러운 다른 한 글자로 바꾸어 제안하세요.\n선택 글자: 둘");
                assert_eq!(payload["tools"][0]["parameters"]["properties"]["replacement"], json!({"type":"string","minLength":1,"maxLength":1}));
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":TOOL}));
                server.join().unwrap();
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if matches!(scenario, "long" | "extra") {
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                    assert!(!state.model_session.has_review());
                    assert_eq!(std::fs::read(&path).unwrap(), original);
                    continue;
                }
                REVIEW_ACTION.set(Some((scenario != "decline", Instant::now() + Duration::from_secs(5))));
                let review = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(review, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), review); }
                assert!(REVIEW_ACTION.take().is_none());
                let [_, old, new] = OBSERVED.take().unwrap();
                let location = "1쪽 · 1행 1열 · 병합 주 셀 2번째 문단 · UTF-8 0–3";
                assert_eq!(old, format!("{location}\r\n둘"));
                let expected = "첫";
                assert_eq!(new, format!("{location}\r\n{expected}"));
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, matches!(scenario, "stale" | "apply"));
                if scenario == "stale" {
                    click_table_cell(&window, 1, 0, false);
                    let version = state.preview.borrow().page_with_version().unwrap().0;
                    unsafe { DispatchMessageW(&msg); }
                    assert!(state.preview.borrow().is_current_version(version));
                    assert_eq!(std::fs::read(&path).unwrap(), original);
                    continue;
                }
                if queued {
                    unsafe { DispatchMessageW(&msg); }
                    let mut reopened = jueony_editor_native::open();
                    for (phase, expected) in [("changed", "첫째"), ("undo", "둘째")] {
                        if phase == "undo" { menu(owner, MenuCommand::Undo); }
                        let output = scratch.path().join(format!("{phase}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let version = reopened.open_file(output).unwrap();
                        assert_eq!(reopened.merged_primary_paragraph(version, CellParagraph { paragraph: 1, ..primary }), Ok(expected));
                    }
                    let undone = state.preview.borrow().page_with_version().unwrap().0;
                    menu(owner, MenuCommand::Undo);
                    assert!(state.preview.borrow().is_current_version(undone));
                }
                assert_eq!(std::fs::read(path).unwrap(), original);
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}

fn assert_local_cell_summary(
    state: &WindowState, owner: HWND, directory: &std::path::Path, ext: &str, original: &[u8], cell: CellParagraph,
) {
    use super::super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use crate::model_job::{LOCAL_OFFLINE_ONLY, LOCAL_OFFLINE_REPLY};
    use jueony_editor_native::{CellTextPosition, DocumentError};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, SetDlgItemTextW};

    const MODEL: &str = "synthetic-cell-summary";
    const RESULT: &str = "선택한 셀 문구의 요약입니다.";
    thread_local! {
        static SEND: Cell<bool> = const { Cell::new(false) };
        static READ_PROMPT: RefCell<Option<String>> = const { RefCell::new(None) };
        static RESULT_DIALOGS: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
        static RESPONSE: RefCell<Option<String>> = const { RefCell::new(None) };
    }
    unsafe extern "system" fn answer(owner: HWND, _: u32, _: usize, _: u32) {
        let Some(dialog) = owned_popup(owner) else { return };
        let mut buffer = [0; 2048];
        let len = unsafe { GetWindowTextW(dialog, &mut buffer) }.max(0) as usize;
        let command = match String::from_utf16_lossy(&buffer[..len]).as_str() {
            "OpenAI 호환 로컬 모델" => {
                unsafe {
                    let _ = SetDlgItemTextW(dialog, 111, w!("3210"));
                    let _ = SetDlgItemTextW(dialog, 100, w!("synthetic-cell-summary"));
                }
                IDOK
            }
            "선택 셀 문구 로컬 전송 확인" => {
                let mut read = |id| {
                    let len = unsafe { GetDlgItemTextW(dialog, id, &mut buffer) } as usize;
                    String::from_utf16_lossy(&buffer[..len])
                };
                let exact = read(105) == MODEL && read(107) == "http://127.0.0.1:3210/v1/chat/completions";
                if exact { READ_PROMPT.replace(Some(read(106).replace("\r\n", "\n"))); }
                if exact && SEND.get() { IDOK } else { IDCANCEL }
            }
            "선택 셀 요약 표시 확인" => {
                let (confirmed, shown) = RESULT_DIALOGS.get();
                RESULT_DIALOGS.set((confirmed + 1, shown));
                IDYES
            }
            "AI 요청 취소" => IDYES,
            "OpenAI 호환 (로컬) 응답" => {
                let (confirmed, shown) = RESULT_DIALOGS.get();
                RESULT_DIALOGS.set((confirmed, shown + 1));
                let length = unsafe { GetDlgItemTextW(dialog, 106, &mut buffer) } as usize;
                RESPONSE.replace(Some(String::from_utf16_lossy(&buffer[..length])));
                IDCANCEL
            }
            _ => IDCANCEL,
        };
        unsafe { let _ = SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None); }
    }

    let policy = directory.join("local-cell-policy.json");
    std::fs::write(&policy, br#"{"version":1,"rules":[]}"#).unwrap();
    LOCAL_OFFLINE_ONLY.set(true);
    for case in ["decline", "policy", "cancel-after-reply", "reverse-after-send", "external-identical-source", "approved", "clear-approved"] {
        let approved = matches!(case, "approved" | "clear-approved");
        let path = directory.join(format!("local-cell-{case}.{ext}"));
        std::fs::write(&path, original).unwrap();
        assert!(state.create_document_tab(owner, Some(path.clone())));
        let tab = state.active_document_tab();
        let version = state.preview.borrow().document_version();
        let select = |reverse| {
            let (at, anchor) = if reverse { ("앞".len(), "앞🙂".len()) } else { ("앞🙂".len(), "앞".len()) };
            state.preview.borrow_mut().select_simple_cell_text_for_test(CellTextPosition { paragraph: cell, byte: at }, anchor);
        };
        select(true);
        set_institutional_policy_fixture((case == "policy").then(|| policy.clone().into_os_string()));
        let before_workspace = WorkspaceStore::open(directory).unwrap().state().revision();
        let (sent, observed) = mpsc::channel();
        LOCAL_OFFLINE_REPLY.set(Some(Box::new(move |body| {
            sent.send(body).unwrap();
            json!({"choices":[{"message":{"role":"assistant","content":RESULT},"finish_reason":"stop"}]}).to_string().into_bytes()
        })));
        SEND.set(case != "decline");
        READ_PROMPT.take();
        RESULT_DIALOGS.set((0, 0));
        RESPONSE.take();
        let timer = unsafe { SetTimer(Some(owner), 772, 20, Some(answer)) };
        assert_ne!(timer, 0);
        menu(owner, MenuCommand::ModelLocalCellRead);
        let prompt = READ_PROMPT.take().expect("owned consent must show the model, endpoint and exact selection");
        let selected: Value = serde_json::from_str(prompt.split_once("\n\n").unwrap().1).unwrap();
        assert_eq!(selected, json!({"selected_cell":"🙂"}));
        for outside in ["앞", "뒤", "별도 이웃", "local-cell-"] { assert!(!prompt.contains(outside)); }
        if matches!(case, "decline" | "policy") {
            assert!(matches!(observed.try_recv(), Err(mpsc::TryRecvError::Empty)));
            assert!(LOCAL_OFFLINE_REPLY.take().is_some());
        } else {
            let sent: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
            assert_eq!(sent, json!({"model":MODEL,"stream":false,"max_tokens":2048,
                "messages":[{"role":"user","content":prompt}]}));
            assert!(LOCAL_OFFLINE_REPLY.take().is_none());
            if case == "reverse-after-send" { select(false); }
            let moved = path.with_extension(format!("{ext}.original"));
            let substitute = path.with_extension(format!("{ext}.substitute"));
            if case == "external-identical-source" {
                std::fs::rename(&path, &moved).unwrap();
                std::fs::write(&path, original).unwrap();
            }
            wait_for_worker(state);
            let id = state.model_session.test_worker().unwrap().id;
            if case == "cancel-after-reply" {
                // The reply is already waiting on the worker, but the UI has
                // not consumed its completion timer yet.
                let worker = state.model_session.test_worker().unwrap();
                assert!(!worker.cancellation.is_cancelled());
                menu(owner, MenuCommand::ModelLocalCellRead);
                assert!(worker.cancellation.is_cancelled());
                assert_eq!(state.model_session.test_worker().unwrap().id, id);
                assert!(LOCAL_OFFLINE_REPLY.take().is_none());
            }
            unsafe {
                SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
                SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
            }
            if case == "external-identical-source" {
                std::fs::rename(&path, substitute).unwrap();
                std::fs::rename(moved, &path).unwrap();
            }
        }
        assert_eq!(RESULT_DIALOGS.get(), if approved { (1, 1) } else { (0, 0) }, "{ext}/{case}");
        assert_eq!(RESPONSE.take().as_deref(), approved.then_some(RESULT));
        if approved {
            menu(owner, MenuCommand::ModelReopenLocalSummary);
            assert_eq!(RESULT_DIALOGS.get(), (1, 2));
            assert_eq!(RESPONSE.take().as_deref(), Some(RESULT));
            assert!(matches!(observed.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
            if case == "clear-approved" {
                menu(owner, MenuCommand::ModelClearLocalSummary);
                assert_eq!(state.preview.borrow().notice(), Some("최근 승인한 로컬 요약을 지웠습니다."));
                assert!(state.approved_local_summary.borrow().is_none());
            } else {
                select(false);
            }
            menu(owner, MenuCommand::ModelReopenLocalSummary);
            assert_eq!(RESULT_DIALOGS.get(), (1, 2));
            assert!(state.approved_local_summary.borrow().is_none());
        }
        unsafe { let _ = KillTimer(Some(owner), timer); }
        if case == "cancel-after-reply" {
            assert_eq!(state.preview.borrow().notice(), Some("AI 요청을 취소했습니다."));
        }
        assert!(!state.model_session.has_request() && !state.model_session.has_review());
        assert_eq!(state.active_document_tab(), tab);
        assert_eq!(state.preview.borrow().document_version(), version);
        assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
        assert_eq!(WorkspaceStore::open(directory).unwrap().state().revision(), before_workspace);
        assert_eq!(std::fs::read(&path).unwrap(), original);
        println!("{ext}/local-cell/{case}: exact selection and separate display confirmation, no document changes");
        state.close_active_tab(owner);
    }
    LOCAL_OFFLINE_ONLY.set(false);
    set_institutional_policy_fixture(None);
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_replace_primary_loopback() {
    on_test_desktop("OpenAiReplacePrimaryWire", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let (source, merged, primary) = split_primary_fixture();
        let policy = scratch.path().join("policy.json");
        let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"]
        }]}).to_string()).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut nested = jueony_editor_native::open();
            let nested_version = nested.open_document(include_bytes!("../tests/fixtures/g132-nested-span.hwpx")).unwrap();
            let nested_bytes = nested.encode_document(nested_version, format).unwrap();
            let nested_path = scratch.path().join(format!("nested.{ext}"));
            std::fs::write(&nested_path, &nested_bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(nested_path.clone())));
            let mut preview = state.preview.borrow_mut();
            let bounds = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
            assert!(preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).is_some());
            assert!(preview.capture_agent_replace_primary(0, 0..3).is_err());
            drop(preview);
            assert_eq!(std::fs::read(nested_path).unwrap(), nested_bytes);
            let original = source.encode_document(merged, format).unwrap();
            for scenario in ["deny-send", "policy", "malformed", "address", "duplicate", "control", "limit",
                "cancel", "decline", "stale", "apply"]
            {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                click_table_cell(&window, 0, 0, true);
                let target = state.preview.borrow().capture_agent_replace_primary(1, 0..3).unwrap();
                let version = || state.preview.borrow().page_with_version().unwrap().0;
                let before = version();
                let dialog = || confirm_model_request(owner, ProviderId::OpenAiResponses, Some(MODEL), crate::model_dialog::RequestCredential::ApiKey, Some(PROMPT)).unwrap();
                let approved = if scenario == "deny-send" {
                    decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, dialog)
                } else {
                    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, dialog)
                };
                if scenario == "deny-send" {
                    assert!(approved.is_none());
                    assert_eq!(version(), before);
                    continue;
                }
                let approved = approved.unwrap();
                assert!(approved.replacement_key.is_none());
                let request = GenerationRequest { selection: &approved.selection, prompt: &approved.prompt, consent: Some(&approved.consent) };
                let configured = if scenario == "policy" { scratch.path().join("missing.json") } else { policy.clone() };
                let verdict = check_configured_request(Some(&configured), &request, false, false);
                if scenario == "policy" {
                    assert!(matches!(verdict, Err(jueony_editor_native::model_runtime::institutional_policy::PolicyError::Read)));
                    assert_eq!(version(), before);
                    continue;
                }
                verdict.unwrap();
                let args = match scenario {
                    "malformed" => "{".into(),
                    "address" => json!({"slot":0,"replacement":"첫","row":1,"paragraph":0}).to_string(),
                    "control" => json!({"slot":0,"replacement":"첫\n째"}).to_string(),
                    "limit" => json!({"slot":0,"replacement":"a".repeat(4001)}).to_string(),
                    _ => json!({"slot":0,"replacement":"첫"}).to_string(),
                };
                let call = json!({"type":"function_call","status":"completed","call_id":"call_replace","name":TOOL,"arguments":args});
                let output = if scenario == "duplicate" { vec![call.clone(), call] } else { vec![call] };
                let bytes = serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap();
                let (release, gate) = mpsc::channel();
                let (port, wire, server) = openai_server_with_response_gate(bytes, false, Some(gate));
                let cancellation = Cancellation::default();
                let token = cancellation.clone();
                let worker = std::thread::spawn(move || {
                    let request = GenerationRequest { selection: &approved.selection, prompt: &approved.prompt, consent: Some(&approved.consent) };
                    OpenAiResponses::generate_replace_primary_loopback(port, request,
                        &ApiKey::new("synthetic-only".into()).unwrap(), &token, Duration::from_secs(5))
                });
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert_eq!(payload["input"], PROMPT);
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":TOOL}));
                assert_eq!(payload["tools"].as_array().unwrap().len(), 1);
                assert_eq!(payload["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]},"replacement":{"type":"string","maxLength":4000}},
                    "required":["slot","replacement"],"additionalProperties":false,
                }));
                if scenario == "stale" {
                    menu(owner, MenuCommand::SplitTableCell);
                    assert_ne!(version(), before);
                }
                if scenario == "cancel" { cancellation.cancel(); }
                release.send(()).unwrap();
                let response = worker.join().unwrap();
                server.join().unwrap();
                let before_review = version();
                if matches!(scenario, "apply" | "decline" | "stale") {
                    let replacement = response.unwrap();
                    REVIEW_ACTION.set(Some((scenario == "apply", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                    assert_ne!(timer, 0);
                    state.review_agent_replace_primary(owner, target, &[ReplacePrimaryCall { slot: 0, replacement }]);
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert_eq!(REVIEW_ACTION.take().is_none(), scenario != "stale");
                    if scenario != "stale" {
                        let [_, old, new] = OBSERVED.take().unwrap();
                        assert!(old.ends_with("\r\n둘") && new.ends_with("\r\n첫"));
                    }
                } else {
                    assert_eq!(response, Err(if scenario == "cancel" { ModelFailure::Cancelled } else { ModelFailure::InvalidResponse }));
                }
                assert_eq!(version(), before_review);
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, scenario == "apply");
                if queued {
                    unsafe { DispatchMessageW(&msg); }
                    let paragraph = CellParagraph { paragraph: 1, ..primary };
                    let mut reopened = jueony_editor_native::open();
                    for (phase, text) in [("changed", "첫째"), ("undo", "둘째")] {
                        if phase == "undo" { menu(owner, MenuCommand::Undo); }
                        let output = scratch.path().join(format!("{phase}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let saved = reopened.open_file(output).unwrap();
                        assert_eq!(reopened.merged_primary_paragraph(saved, paragraph), Ok(text));
                        assert_eq!(reopened.cell_paragraph(saved, CellParagraph { row: 1, ..primary }), Ok("이웃"));
                    }
                    let undone = version();
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(version(), undone);
                }
                assert!(!state.model_session.has_review());
                assert_eq!(std::fs::read(path).unwrap(), original);
                println!("{ext}/{scenario}: verified");
            }
        }
        FIXTURE.take();
    });
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a032_simple_cell_menu() {
    on_test_desktop("OpenAiA032", |_| {
        use super::super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
        use jueony_editor_native::{CellTextPosition, CellTextRange, PageLength, ReplaceCellText};
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.last_provider.set(ProviderId::OpenAiResponses);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: MODEL.into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
        let policy = scratch.path().join("policy.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"],
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.clone().into_os_string()));

        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let table = seed.insert_table_with_width(blank, at, 2, 2, PageLength(24000)).unwrap();
        let cell = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        let mut version = table.version;
        for (paragraph, replacement) in [(cell, "앞🙂뒤"), (neighbor, "별도 이웃")] {
            version = seed.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = seed.encode_document(version, format).unwrap();
            for scenario in ["readonly", "deny-send", "extra", "decline", "readonly-late", "apply"] {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                state.preview.borrow_mut().select_simple_cell_text_for_test(
                    CellTextPosition { paragraph: cell, byte: "앞🙂".len() }, "앞".len(),
                );
                let permissions = std::fs::metadata(&path).unwrap().permissions();
                let set_readonly = || {
                    let mut readonly = permissions.clone();
                    readonly.set_readonly(true);
                    std::fs::set_permissions(&path, readonly).unwrap();
                };
                let tab = state.active_document_tab().unwrap().get();
                let blocked = matches!(scenario, "readonly" | "readonly-late");
                let snapshot = blocked.then(|| {
                    let preview = state.preview.borrow();
                    let (target, excerpt) = preview.capture_simple_cell_text(tab).unwrap();
                    assert_eq!(excerpt, "🙂");
                    (preview.document_version(), target, preview.serialize_for_page_approval_test(format))
                });
                let verify_blocked = || {
                    let (before, target, bytes) = snapshot.as_ref().unwrap();
                    {
                        let preview = state.preview.borrow();
                        assert_eq!(preview.document_version(), *before);
                        assert!(preview.check_simple_cell_text(tab, target).is_ok());
                    }
                    menu(owner, MenuCommand::Undo);
                    let preview = state.preview.borrow();
                    assert_eq!(preview.document_version(), *before);
                    let saved = preview.serialize_for_page_approval_test(format);
                    assert_eq!(&saved, bytes);
                    let mut reopened = jueony_editor_native::open();
                    let saved = reopened.open_document(&saved).unwrap();
                    assert_eq!(reopened.cell_paragraph(saved, cell), Ok("앞🙂뒤"));
                    assert_eq!(reopened.cell_paragraph(saved, neighbor), Ok("별도 이웃"));
                    assert_eq!(std::fs::read(&path).unwrap(), original);
                };
                if matches!(scenario, "deny-send" | "readonly") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    if scenario == "readonly" {
                        let timer = unsafe { SetTimer(Some(owner), 139, 25, Some(drive_release_request)) };
                        assert_ne!(timer, 0);
                        set_readonly();
                        menu(owner, MenuCommand::ModelSimpleCellText);
                        std::fs::set_permissions(&path, permissions.clone()).unwrap();
                        unsafe { let _ = KillTimer(Some(owner), timer); }
                        assert!(!state.model_session.has_request());
                        verify_blocked();
                    } else {
                        decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, || menu(owner, MenuCommand::ModelSimpleCellText));
                    }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(listener.accept().is_err());
                    continue;
                }
                let args = if scenario == "extra" {
                    json!({"slot":0,"replacement":"새","row":1})
                } else {
                    json!({"slot":0,"replacement":"새"})
                };
                let tool = "replace_simple_cell_text";
                let reply = json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"a032","name":tool,
                    "arguments":args.to_string()
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                let timer = unsafe { SetTimer(Some(owner), 139, 25, Some(drive_release_request)) };
                assert_ne!(timer, 0);
                menu(owner, MenuCommand::ModelSimpleCellText);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(state.model_session.has_request());
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                let input = payload["input"].as_str().unwrap();
                assert!(input.ends_with("\"🙂\""));
                assert!(!input.contains('앞') && !input.contains('뒤') && !input.contains("별도 이웃"));
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":tool}));
                server.join().unwrap();
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "extra" {
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    assert!(!state.model_session.has_review());
                    continue;
                }
                let apply = matches!(scenario, "apply" | "readonly-late");
                REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
                let review = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), review); }
                assert!(REVIEW_ACTION.take().is_none());
                assert!(OBSERVED.take().unwrap()[1].ends_with("🙂"));
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, apply);
                if scenario == "readonly-late" {
                    set_readonly();
                    unsafe { DispatchMessageW(&msg); }
                    std::fs::set_permissions(&path, permissions.clone()).unwrap();
                    assert!(!state.model_session.has_review());
                    verify_blocked();
                    continue;
                }
                if queued {
                    unsafe { DispatchMessageW(&msg); }
                    let mut reopened = jueony_editor_native::open();
                    for (phase, expected) in [("changed", "앞새뒤"), ("undo", "앞🙂뒤")] {
                        if phase == "undo" { menu(owner, MenuCommand::Undo); }
                        let output = scratch.path().join(format!("{phase}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let version = reopened.open_file(output).unwrap();
                        assert_eq!(reopened.cell_paragraph(version, cell), Ok(expected));
                        assert_eq!(reopened.cell_paragraph(version, neighbor), Ok("별도 이웃"));
                    }
                    let undone = state.preview.borrow().page_with_version().unwrap().0;
                    menu(owner, MenuCommand::Undo);
                    assert!(state.preview.borrow().is_current_version(undone));
                }
                assert_eq!(std::fs::read(path).unwrap(), original);
            }
            assert_local_cell_summary(state, owner, scratch.path(), ext, &original, cell);
            set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}
