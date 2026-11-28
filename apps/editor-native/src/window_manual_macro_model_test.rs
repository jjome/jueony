use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::TablePageBreak;
use serde_json::{Value, json};
use std::collections::VecDeque;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;

thread_local! {
    static EDIT_ACCEPT: Cell<bool> = const { Cell::new(false) };
    static BEFORE_EDIT_ACCEPT: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    static EDIT_REVIEWS: Cell<usize> = const { Cell::new(0) };
}

unsafe extern "system" fn answer_edit(owner: HWND, _: u32, _: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 80];
    let length = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if String::from_utf16_lossy(&title[..length]) != "AI 응답 기록 재생 승인" {
        return;
    }
    EDIT_REVIEWS.set(EDIT_REVIEWS.get() + 1);
    if let Some(inject) = BEFORE_EDIT_ACCEPT.take() { inject(); }
    let answer = if EDIT_ACCEPT.get() { IDOK } else { IDCANCEL };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(answer.0 as usize)), None); }
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n039_manual_macro_model_uses_masked_payload_and_separate_approval() {
    use crate::window::window_form_copy_test::run_macro_steps;
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{ParagraphAlignment, TextPosition, macro_replay::{BodySelectionProposal, DocumentMacro}};
    on_test_desktop("N039ManualModel", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspace_path = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 업무 이름" }).unwrap() else { panic!("workspace") };
        let store = MacroStore::open(&macro_path).unwrap();
        let policy = scratch.path().join("policy.json");
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let selection = ModelSelection::openai(model.into()).unwrap();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt"]
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let window = Window::create().unwrap();
        let (owner, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        unsafe { let _ = SetFocus(Some(owner)); }
        window.draw_initial_frame().unwrap();
        state.last_provider.set(provider);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let paragraph = Paragraph { section: 0, index: 0 };
        let original = "보내면 안 되는 원문";
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: original,
        }).unwrap();
        for alignment in [true, false] {
            let workspace_name = if alignment { "합성 정렬 업무" } else { "합성 치환 업무" };
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: workspace_name }).unwrap() else { panic!("workspace") };
            let name = "로컬 전용 정의 이름";
            store.save(workspace, name, "전", "후").unwrap();
            let recipe = if alignment {
                DocumentMacro::align_paragraph(&editor, version, paragraph, ParagraphAlignment::Right).unwrap()
            } else {
                let clone = editor.open_document(&editor.encode_document(version, DocumentFormat::Hwpx).unwrap()).unwrap();
                let range = TextRange { paragraph, bytes: 0.."보".len() };
                let pending = BodySelectionProposal::preview(&editor, clone, range, "보", "새").unwrap();
                let mut recipe = DocumentMacro::default();
                recipe.record_approved_body(&mut editor, clone, pending.approve()).unwrap();
                recipe
            };
            store.save_recording(workspace, name, &recipe).unwrap();
            let plan = if alignment { r#"{"steps":[{"command":"align","slot":1,"alignment":"right"}]}"# }
                else { r#"{"steps":[{"command":"replace","slot":1}]}"# };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let input = scratch.path().join(format!("private-source-{alignment}.{ext}"));
                let original_bytes = editor.encode_document(version, format).unwrap();
                std::fs::write(&input, &original_bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                let initial_tab = state.active_document_tab().unwrap();
                if !alignment {
                    let mut preview = state.preview.borrow_mut();
                    preview.return_from_story(TextPosition { paragraph, byte: 0 });
                    preview.move_horizontal(crate::selection::Direction::Right, true);
                }
                let revision = || state.preview.borrow().paragraph_snapshot().unwrap().version;
                let before = revision();
                let launch = || run_macro_steps(&window, VecDeque::from([("저장된 반복 치환", 658)]), None, true);
                for case in ["decline-send", "wrong-plan", "other-tab", "decline-edit", "composing", "apply"] {
                    EDIT_ACCEPT.set(matches!(case, "apply" | "composing"));
                    EDIT_REVIEWS.set(0);
                    let timer = unsafe { SetTimer(Some(owner), 6093, 20, Some(answer_edit)) };
                    assert_ne!(timer, 0);
                    if case == "decline-send" {
                        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                        listener.set_nonblocking(true).unwrap();
                        let port = listener.local_addr().unwrap().port();
                        OPENAI_WIRE.set(Some(port));
                        decline_network_review(owner, provider, model, launch);
                        assert_eq!(OPENAI_WIRE.take(), Some(port));
                        assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                    } else {
                        let response = if case == "wrong-plan" { plan.replace(if alignment { "right" } else { "replace" }, if alignment { "left" } else { "delete" }) } else { plan.into() };
                        let response = json!({"status":"completed","output":[{"type":"message","role":"assistant","status":"completed",
                            "content":[{"type":"output_text","text":response}]}]});
                        let (release, gate) = mpsc::channel();
                        let (port, observed, server) = openai_server_with_statuses(
                            vec![("200 OK", response.to_string().into_bytes())], false, Some(gate));
                        OPENAI_WIRE.set(Some(port));
                        with_review_driver(owner, provider, Some(model), None, None, launch);
                        let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                        assert_eq!(request["input"], plan);
                        assert_eq!(request["store"], false);
                        assert!(!request.to_string().contains(name));
                        assert!(!request.to_string().contains(original));
                        assert!(!request.to_string().contains("private-source"));
                        if case == "other-tab" {
                            assert!(state.create_document_tab(owner, None));
                        }
                        release.send(()).unwrap();
                        server.join().unwrap();
                        wait_for_worker(state);
                        let composition = (case == "composing").then(|| {
                            let service = std::rc::Rc::new(state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap());
                            let during_approval = std::rc::Rc::clone(&service);
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || assert!(during_approval.start().unwrap()))));
                            service
                        });
                        let id = state.model_session.test_worker().unwrap().id;
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                        if let Some(composition) = composition {
                            assert!(BEFORE_EDIT_ACCEPT.take().is_none());
                            assert!(state.tsf_is_composing());
                            assert!(state.preview.borrow().notice().unwrap_or_default().contains("적용을 취소"));
                            assert_eq!(revision(), before);
                            composition.end().unwrap();
                        }
                        if case == "other-tab" {
                            state.close_active_tab(owner);
                            assert_eq!(state.active_document_tab(), Some(initial_tab));
                        }
                    }
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert!(!state.model_session.has_request(), "{ext}/{case}");
                    assert_eq!(EDIT_REVIEWS.get(), usize::from(matches!(case, "decline-edit" | "composing" | "apply")), "{ext}/{case}");
                    assert_eq!(revision().revision, before.revision + u64::from(case == "apply"), "{ext}/{case}");
                    assert_eq!(std::fs::read(&input).unwrap(), original_bytes);
                }

                let saved = scratch.path().join(format!("approved-{alignment}.{ext}"));
                state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                let saved_version = editor.open_file(saved).unwrap();
                if alignment {
                    assert_eq!(editor.paragraph_alignment(saved_version, paragraph), Ok(ParagraphAlignment::Right));
                } else {
                    assert_eq!(editor.paragraph(saved_version, paragraph), Ok("새내면 안 되는 원문"));
                }
                menu(owner, MenuCommand::Undo);
                let undone = revision();
                menu(owner, MenuCommand::Undo);
                assert_eq!(revision(), undone);
            }
        }
        set_institutional_policy_fixture(None);
    });
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_table_insert_model_replays_only_the_approved_slot() {
    use crate::window::window_form_copy_test::run_macro_steps;
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{CellParagraph, PageLength, TextPosition, macro_replay::{SimpleTableColumnRecipe, SimpleTableRowRecipe}};
    on_test_desktop("N038TableModel", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspace_path = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 업무 이름" }).unwrap() else { panic!("workspace") };
        let store = MacroStore::open(&macro_path).unwrap();
        let policy = scratch.path().join("policy.json");
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let selection = ModelSelection::openai(model.into()).unwrap();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt"]
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let window = Window::create().unwrap();
        let (owner, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        unsafe { let _ = SetFocus(Some(owner)); }
        window.draw_initial_frame().unwrap();
        state.last_provider.set(provider);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let paragraph = Paragraph { section: 0, index: 0 };
        let original = "표 밖 원문";
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: original,
        }).unwrap();
        let seed = editor.insert_table_with_width(version, TextPosition { paragraph, byte: 0 }, 2, 2, PageLength(18000)).unwrap().version;
        for by_row in [true, false] {
            let plan = if by_row { r#"{"steps":[{"command":"insert_empty_row","slot":1}]}"# }
                else { r#"{"steps":[{"command":"insert_empty_column","slot":1}]}"# };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let workspace_name = format!("합성 표 {by_row}-{ext}");
                let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                    WorkspaceCommand::CreateWorkspace { name: &workspace_name }).unwrap()
                    else { panic!("workspace") };
                let input = scratch.path().join(format!("private-source-{by_row}.{ext}"));
                let original_bytes = editor.encode_document(seed, format).unwrap();
                std::fs::write(&input, &original_bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                let original_version = editor.open_file(input.clone()).unwrap();
                let table = editor.page_layout(original_version, 0..1).unwrap().pages[0].table_cells[0].table;
                let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                let name = "로컬 전용 정의 이름";
                store.save(workspace, name, "전", "후").unwrap();
                if by_row {
                    SimpleTableRowRecipe::capture(&editor, original_version, table, 1, format).unwrap().approve()
                        .apply_with_publication(&mut editor, original_version, table, format, |recipe| store.insert_recording(workspace, name, recipe)).unwrap().unwrap();
                } else {
                    SimpleTableColumnRecipe::capture(&editor, original_version, cell, format).unwrap().approve()
                        .apply_with_publication(&mut editor, original_version, cell, format, |recipe| store.insert_recording(workspace, name, recipe)).unwrap().unwrap();
                }
                crate::window::window_tabs_test::click_table_cell(&window, 0, 0, false);
                let initial_tab = state.active_document_tab().unwrap();
                let revision = || state.preview.borrow().page_with_version().unwrap().0;
                let before = revision();
                let launch = || run_macro_steps(&window, VecDeque::from([("저장된 반복 치환", 658)]), None, true);
                for case in ["decline-send", "wrong-plan", "other-tab", "decline-edit", "apply"] {
                    EDIT_ACCEPT.set(matches!(case, "apply" | "composing"));
                    EDIT_REVIEWS.set(0);
                    let timer = unsafe { SetTimer(Some(owner), 6093, 20, Some(answer_edit)) };
                    assert_ne!(timer, 0);
                    if case == "decline-send" {
                        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                        listener.set_nonblocking(true).unwrap();
                        let port = listener.local_addr().unwrap().port();
                        OPENAI_WIRE.set(Some(port));
                        decline_network_review(owner, provider, model, launch);
                        assert_eq!(OPENAI_WIRE.take(), Some(port));
                        assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                    } else {
                        let response = if case == "wrong-plan" { plan.replace("slot\":1", "slot\":2") } else { plan.into() };
                        let response = json!({"status":"completed","output":[{"type":"message","role":"assistant","status":"completed",
                            "content":[{"type":"output_text","text":response}]}]});
                        let (release, gate) = mpsc::channel();
                        let (port, observed, server) = openai_server_with_statuses(
                            vec![("200 OK", response.to_string().into_bytes())], false, Some(gate));
                        OPENAI_WIRE.set(Some(port));
                        with_review_driver(owner, provider, Some(model), None, None, launch);
                        let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                        assert_eq!(request["input"], plan);
                        assert_eq!(request["store"], false);
                        assert!(!request.to_string().contains(name));
                        assert!(!request.to_string().contains(original));
                        assert!(!request.to_string().contains("private-source"));
                        if case == "other-tab" {
                            assert!(state.create_document_tab(owner, None));
                        }
                        release.send(()).unwrap();
                        server.join().unwrap();
                        wait_for_worker(state);
                        let composition = (case == "composing").then(|| {
                            let service = std::rc::Rc::new(state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap());
                            let during_approval = std::rc::Rc::clone(&service);
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || assert!(during_approval.start().unwrap()))));
                            service
                        });
                        let id = state.model_session.test_worker().unwrap().id;
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                        if let Some(composition) = composition {
                            assert!(BEFORE_EDIT_ACCEPT.take().is_none());
                            assert!(state.tsf_is_composing());
                            assert!(state.preview.borrow().notice().unwrap_or_default().contains("적용을 취소"));
                            assert_eq!(revision(), before);
                            composition.end().unwrap();
                        }
                        if case == "other-tab" {
                            state.close_active_tab(owner);
                            assert_eq!(state.active_document_tab(), Some(initial_tab));
                        }
                    }
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert!(!state.model_session.has_request(), "{ext}/{case}");
                    assert_eq!(EDIT_REVIEWS.get(), usize::from(matches!(case, "decline-edit" | "composing" | "apply")), "{ext}/{case}");
                    assert_eq!(revision().revision, before.revision + u64::from(case == "apply"), "{ext}/{case}");
                    assert_eq!(std::fs::read(&input).unwrap(), original_bytes);
                }

                let saved = scratch.path().join(format!("approved-{by_row}.{ext}"));
                state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                let saved_version = editor.open_file(saved).unwrap();
                let reopened = editor.page_layout(saved_version, 0..1).unwrap();
                let cells = &reopened.pages[0].table_cells;
                assert_eq!(cells.len(), 6);
                assert!(cells.iter().any(|cell| if by_row { cell.row == 2 } else { cell.column == 2 }));
                menu(owner, MenuCommand::Undo);
                let undone = revision();
                menu(owner, MenuCommand::Undo);
                assert_eq!(revision(), undone);
                use jueony_editor_native::macro_replay::manual_model::{ManualContext, ManualTarget, PreparedManualRequest};
                let bound = editor.open_file(input.clone()).unwrap();
                let context = ManualContext { workspace, tab: 1, version: bound, format, target: ManualTarget::Table(cell) };
                let authorize = |editor: &_, destination: &str| PreparedManualRequest::prepare(&store, name, editor, context.clone()).unwrap()
                    .with_recording_destination(&store, destination).unwrap()
                    .approve_transmission().accept_response(plan, &store, editor, &context).unwrap().approve();
                let before_publish = editor.encode_document(bound, format).unwrap();
                assert!(authorize(&editor, name).apply_and_save_as(&store, &mut editor, &context, name).is_err());
                assert_eq!(editor.encode_document(bound, format).unwrap(), before_publish);
                assert!(editor.undo(bound).is_err());
                let saved_name = "별도 보존 정의";
                store.save(workspace, saved_name, "전", "후").unwrap();
                let published = authorize(&editor, saved_name).apply_and_save_as(&store, &mut editor, &context, saved_name).unwrap();
                assert_eq!(published.revision, bound.revision + 1);
                assert_eq!(store.load_recording(workspace, saved_name).unwrap(), store.load_recording(workspace, name).unwrap());
                let restored = editor.undo(published).unwrap();
                assert_eq!(editor.encode_document(restored, format).unwrap(), before_publish);
            }
        }
        set_institutional_policy_fixture(None);
    });
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_table_delete_model_replays_only_the_approved_slot() {
    use crate::window::window_form_copy_test::run_macro_steps;
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{CellParagraph, PageLength, TextPosition, macro_replay::{SimpleTableColumnRecipe, empty_table_row_recording::EmptyTableRowRecipe}};
    on_test_desktop("N038TableDeleteModel", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspace_path = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 업무 이름" }).unwrap() else { panic!("workspace") };
        let store = MacroStore::open(&macro_path).unwrap();
        let policy = scratch.path().join("policy.json");
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let selection = ModelSelection::openai(model.into()).unwrap();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt"]
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let window = Window::create().unwrap();
        let (owner, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        unsafe { let _ = SetFocus(Some(owner)); }
        window.draw_initial_frame().unwrap();
        state.last_provider.set(provider);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let paragraph = Paragraph { section: 0, index: 0 };
        let original = "표 밖 원문";
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: original,
        }).unwrap();
        let seed = editor.insert_table_with_width(version, TextPosition { paragraph, byte: 0 }, 2, 2, PageLength(18000)).unwrap().version;
        for by_row in [true, false] {
            let plan = if by_row { r#"{"steps":[{"command":"delete_empty_row","slot":1}]}"# }
                else { r#"{"steps":[{"command":"delete_empty_column","slot":1}]}"# };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let workspace_name = format!("합성 표 {by_row}-{ext}");
                let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                    WorkspaceCommand::CreateWorkspace { name: &workspace_name }).unwrap()
                    else { panic!("workspace") };
                let root = scratch.path().join(format!("work-{by_row}-{ext}"));
                std::fs::create_dir(&root).unwrap();
                workspaces.set_work_root(workspace, Some(&root)).unwrap();
                let input = root.join(format!("private-source-{by_row}.{ext}"));
                let original_bytes = editor.encode_document(seed, format).unwrap();
                std::fs::write(&input, &original_bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                let original_version = editor.open_file(input.clone()).unwrap();
                let table = editor.page_layout(original_version, 0..1).unwrap().pages[0].table_cells[0].table;
                let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                let name = "로컬 전용 정의 이름";
                store.save(workspace, name, "전", "후").unwrap();
                if by_row {
                    EmptyTableRowRecipe::capture(&editor, original_version, cell, format).unwrap().approve()
                        .apply_with_publication(&mut editor, original_version, cell, format, |recipe| store.insert_recording(workspace, name, recipe)).unwrap().unwrap();
                } else {
                    SimpleTableColumnRecipe::capture_delete(&editor, original_version, cell, format).unwrap().approve()
                        .apply_with_publication(&mut editor, original_version, cell, format, |recipe| store.insert_recording(workspace, name, recipe)).unwrap().unwrap();
                }
                crate::window::window_tabs_test::click_table_cell(&window, 0, 0, false);
                let initial_tab = state.active_document_tab().unwrap();
                let revision = || state.preview.borrow().page_with_version().unwrap().0;
                let before = revision();
                let launch = || run_macro_steps(&window, VecDeque::from([("저장된 반복 치환", 658)]), None, true);
                for case in ["decline-send", "wrong-plan", "other-tab", "decline-edit", "replace-source", "lock", "apply"] {
                    EDIT_ACCEPT.set(matches!(case, "apply" | "replace-source" | "lock"));
                    EDIT_REVIEWS.set(0);
                    let timer = unsafe { SetTimer(Some(owner), 6093, 20, Some(answer_edit)) };
                    assert_ne!(timer, 0);
                    if case == "decline-send" {
                        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                        listener.set_nonblocking(true).unwrap();
                        let port = listener.local_addr().unwrap().port();
                        OPENAI_WIRE.set(Some(port));
                        decline_network_review(owner, provider, model, launch);
                        assert_eq!(OPENAI_WIRE.take(), Some(port));
                        assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                    } else {
                        let response = if case == "wrong-plan" { plan.replace("slot\":1", "slot\":2") } else { plan.into() };
                        let response = json!({"status":"completed","output":[{"type":"message","role":"assistant","status":"completed",
                            "content":[{"type":"output_text","text":response}]}]});
                        let (release, gate) = mpsc::channel();
                        let (port, observed, server) = openai_server_with_statuses(
                            vec![("200 OK", response.to_string().into_bytes())], false, Some(gate));
                        OPENAI_WIRE.set(Some(port));
                        with_review_driver(owner, provider, Some(model), None, None, launch);
                        let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                        assert_eq!(request["input"], plan);
                        assert_eq!(request["store"], false);
                        assert!(!request.to_string().contains(name));
                        assert!(!request.to_string().contains(original));
                        assert!(!request.to_string().contains("private-source"));
                        if case == "other-tab" {
                            assert!(state.create_document_tab(owner, None));
                        }
                        release.send(()).unwrap();
                        server.join().unwrap();
                        wait_for_worker(state);
                        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceMutations};
                        let set_lock = move |profile: &Path, locked| {
                            let policy = WorkspaceStore::open(profile).unwrap();
                            let root = policy.state().workspace(workspace).unwrap().work_root().unwrap();
                            WorkspaceMutations::for_workspace(root, profile, workspace).unwrap()
                                .protect_directory(&FolderRelativePath::root(), locked).unwrap();
                        };
                        if case == "lock" {
                            let profile = workspace_path.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || set_lock(&profile, true))));
                        }
                        if case == "replace-source" {
                            let source = input.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                let backup = source.with_extension("original");
                                std::fs::rename(&source, &backup).unwrap();
                                std::fs::copy(backup, source).unwrap();
                            })));
                        }
                        let id = state.model_session.test_worker().unwrap().id;
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                        if case == "lock" {
                            let policy = WorkspaceStore::open(&workspace_path).unwrap();
                            let root = policy.state().workspace(workspace).unwrap().work_root().unwrap();
                            WorkspaceMutations::for_workspace(root, &workspace_path, workspace).unwrap()
                                .protect_directory(&FolderRelativePath::root(), false).unwrap();
                        }
                        if case == "replace-source" {
                            std::fs::remove_file(&input).unwrap();
                            std::fs::rename(input.with_extension("original"), &input).unwrap();
                        }
                        if case == "other-tab" {
                            state.close_active_tab(owner);
                            assert_eq!(state.active_document_tab(), Some(initial_tab));
                        }
                    }
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert!(!state.model_session.has_request(), "{ext}/{case}");
                    assert_eq!(EDIT_REVIEWS.get(), usize::from(matches!(case, "decline-edit" | "replace-source" | "lock" | "apply")), "{ext}/{case}");
                    assert_eq!(revision().revision, before.revision + u64::from(case == "apply"), "{ext}/{case}");
                    assert_eq!(std::fs::read(&input).unwrap(), original_bytes);
                }

                let saved = scratch.path().join(format!("approved-{by_row}.{ext}"));
                state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                let saved_version = editor.open_file(saved).unwrap();
                let reopened = editor.page_layout(saved_version, 0..1).unwrap();
                let cells = &reopened.pages[0].table_cells;
                assert_eq!(cells.len(), 2);
                assert!(cells.iter().all(|cell| if by_row { cell.row == 0 } else { cell.column == 0 }));
                menu(owner, MenuCommand::Undo);
                let undone = revision();
                menu(owner, MenuCommand::Undo);
                assert_eq!(revision(), undone);
            }
        }
        set_institutional_policy_fixture(None);
    });
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_table_save_ui_publishes_edit_and_recording_together() {
    exercise_model_table_save_ui::<false>();
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_left_column_ui_replays_and_preserves_original_cell() {
    exercise_model_table_save_ui::<true>();
}

fn exercise_model_table_save_ui<const LEFT_ONLY: bool>() {
    use crate::window::window_form_copy_test::{run_macro_steps, set_macro_test_input};
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, ReplaceCellText, TextPosition, macro_replay::{SimpleTableColumnRecipe, SimpleTableRowRecipe}};
    on_test_desktop("N038TableSave", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspace_path = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 업무 이름" }).unwrap() else { panic!("workspace") };
        let store = MacroStore::open(&macro_path).unwrap();
        let policy = scratch.path().join("policy.json");
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let selection = ModelSelection::openai(model.into()).unwrap();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt"]
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let window = Window::create().unwrap();
        let (owner, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        unsafe { let _ = SetFocus(Some(owner)); }
        window.draw_initial_frame().unwrap();
        state.last_provider.set(provider);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let paragraph = Paragraph { section: 0, index: 0 };
        let original = "표 밖 원문";
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: original,
        }).unwrap();
        let mut seed = editor.insert_table_with_width(version, TextPosition { paragraph, byte: 0 }, 2, 2, PageLength(18000)).unwrap().version;
        let marker = "선택 원문";
        if LEFT_ONLY {
            let table = editor.page_layout(seed, 0..1).unwrap().pages[0].table_cells[0].table;
            let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            seed = editor.replace_cell_text(ReplaceCellText {
                version: seed, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: marker,
            }).unwrap().version;
        }
        for &by_row in if LEFT_ONLY { &[false][..] } else { &[true, false][..] } {
            let plan = if by_row { r#"{"steps":[{"command":"insert_empty_row","slot":1}]}"# }
                else { r#"{"steps":[{"command":"insert_empty_column","slot":1}]}"# };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let workspace_name = format!("합성 표 {by_row}-{ext}");
                let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                    WorkspaceCommand::CreateWorkspace { name: &workspace_name }).unwrap()
                    else { panic!("workspace") };
                let input = scratch.path().join(format!("private-source-{by_row}.{ext}"));
                let original_bytes = editor.encode_document(seed, format).unwrap();
                std::fs::write(&input, &original_bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                let original_version = editor.open_file(input.clone()).unwrap();
                let table = editor.page_layout(original_version, 0..1).unwrap().pages[0].table_cells[0].table;
                let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                let name = "로컬 전용 정의 이름";
                store.save(workspace, name, "전", "후").unwrap();
                if by_row {
                    SimpleTableRowRecipe::capture(&editor, original_version, table, 1, format).unwrap().approve()
                        .apply_with_publication(&mut editor, original_version, table, format, |recipe| store.insert_recording(workspace, name, recipe)).unwrap().unwrap();
                } else {
                    let review = if LEFT_ONLY { SimpleTableColumnRecipe::capture_left(&editor, original_version, cell, format) }
                        else { SimpleTableColumnRecipe::capture(&editor, original_version, cell, format) };
                    review.unwrap().approve()
                        .apply_with_publication(&mut editor, original_version, cell, format, |recipe| store.insert_recording(workspace, name, recipe)).unwrap().unwrap();
                }
                crate::window::window_tabs_test::click_table_cell(&window, 0, 0, false);
                let initial_tab = state.active_document_tab().unwrap();
                let revision = || state.preview.borrow().page_with_version().unwrap().0;
                let before = revision();
                let saved_name = "별도 업무 기록";
                let existing = by_row;
                if existing {
                    store.save(workspace, saved_name, "전", "후").unwrap();
                }
                let publish_gate = macro_path.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
                let held = std::rc::Rc::new(RefCell::new(None));
                let mut cases = vec!["decline-send", "decline-edit", "publish-failure", "apply"];
                if LEFT_ONLY { cases.insert(1, "wrong-plan"); }
                for case in cases {
                    set_macro_test_input(Some(saved_name));
                    let launch = || {
                        let mut steps = VecDeque::from([
                            ("저장된 반복 치환", 666), ("AI 재생 기록 저장 대상", IDOK.0 as usize),
                        ]);
                        if !existing && case == "decline-send" {
                            steps.push_back(("새 업무 정의 확인", IDYES.0 as usize));
                        }
                        run_macro_steps(&window, steps, None, true);
                    };
                    EDIT_ACCEPT.set(matches!(case, "apply" | "publish-failure"));
                    EDIT_REVIEWS.set(0);
                    let timer = unsafe { SetTimer(Some(owner), 6093, 20, Some(answer_edit)) };
                    assert_ne!(timer, 0);
                    if case == "decline-send" {
                        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                        listener.set_nonblocking(true).unwrap();
                        let port = listener.local_addr().unwrap().port();
                        OPENAI_WIRE.set(Some(port));
                        decline_network_review(owner, provider, model, launch);
                        assert_eq!(OPENAI_WIRE.take(), Some(port));
                        assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                    } else {
                        let response: String = if case == "wrong-plan" {
                            r#"{"steps":[{"command":"insert_empty_column","slot":1,"direction":"right"}]}"#.into()
                        } else { plan.into() };
                        let response = json!({"status":"completed","output":[{"type":"message","role":"assistant","status":"completed",
                            "content":[{"type":"output_text","text":response}]}]});
                        let (release, gate) = mpsc::channel();
                        let (port, observed, server) = openai_server_with_statuses(
                            vec![("200 OK", response.to_string().into_bytes())], false, Some(gate));
                        OPENAI_WIRE.set(Some(port));
                        with_review_driver(owner, provider, Some(model), None, None, launch);
                        let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                        assert_eq!(request["input"], plan);
                        assert_eq!(request["store"], false);
                        assert!(!request.to_string().contains(name));
                        assert!(!request.to_string().contains(saved_name));
                        assert!(!request.to_string().contains(original));
                        if LEFT_ONLY { assert!(!request.to_string().contains(marker)); }
                        assert!(!request.to_string().contains("private-source"));
                        release.send(()).unwrap();
                        server.join().unwrap();
                        wait_for_worker(state);
                        if case == "publish-failure" {
                            let held = std::rc::Rc::clone(&held);
                            let path = publish_gate.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                use std::os::windows::fs::OpenOptionsExt;
                                *held.borrow_mut() = Some(std::fs::OpenOptions::new().write(true)
                                    .create(true).truncate(false).share_mode(0).open(path).unwrap());
                            })));
                        }
                        let id = state.model_session.test_worker().unwrap().id;
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                        if case == "publish-failure" {
                            assert!(held.borrow_mut().take().is_some());
                        }
                    }
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert!(!state.model_session.has_request(), "{ext}/{case}");
                    assert_eq!(EDIT_REVIEWS.get(), usize::from(!matches!(case, "decline-send" | "wrong-plan")), "{ext}/{case}");
                    assert_eq!(revision().revision, before.revision + u64::from(case == "apply"), "{ext}/{case}");
                    assert_eq!(std::fs::read(&input).unwrap(), original_bytes);
                    assert_eq!(store.load_recording(workspace, saved_name).unwrap().is_some(), case == "apply");
                }

                if LEFT_ONLY {
                    use jueony_editor_native::macro_replay::manual_model::ManualTarget;
                    let active = state.preview.borrow().manual_model_context(
                        workspace, initial_tab.get(), crate::preview::ManualTargetKind::Table,
                    ).unwrap();
                    assert_eq!(active.target, ManualTarget::Table(CellParagraph { column: 1, ..cell }));
                    assert_eq!(store.load_recording(workspace, saved_name).unwrap(), store.load_recording(workspace, name).unwrap());
                }
                let saved = scratch.path().join(format!("approved-{by_row}.{ext}"));
                state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                let saved_version = editor.open_file(saved).unwrap();
                let reopened = editor.page_layout(saved_version, 0..1).unwrap();
                let cells = &reopened.pages[0].table_cells;
                assert_eq!(cells.len(), 6);
                assert!(cells.iter().any(|cell| if by_row { cell.row == 2 } else { cell.column == 2 }));
                if LEFT_ONLY {
                    let cell = CellParagraph { table: cells[0].table, ..cell };
                    assert_eq!(editor.cell_paragraph(saved_version, cell), Ok(""));
                    assert_eq!(editor.cell_paragraph(saved_version, CellParagraph { column: 1, ..cell }), Ok(marker));
                }
                menu(owner, MenuCommand::Undo);
                let undone = revision();
                if LEFT_ONLY {
                    assert_eq!(state.preview.borrow().page_with_version().unwrap().1.table_cells.len(), 4);
                }
                menu(owner, MenuCommand::Undo);
                assert_eq!(revision(), undone);
                set_macro_test_input(None);
            }
        }
        set_institutional_policy_fixture(None);
    });
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_cell_save_preserves_flat_table_and_approval_boundaries() {
    exercise_model_table_recording::<false, false, false, false, false>("N038CellSave", TablePageBreak::Row);
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_row_break_replays_with_atomic_recording_and_local_repeat() {
    exercise_model_table_recording::<true, false, false, false, false>("N038RowBreak", TablePageBreak::Row);
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_table_cell_break_records_and_replays_in_both_formats() {
    exercise_model_table_recording::<true, false, false, false, false>("N038CellBreak", TablePageBreak::Cell);
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_table_no_break_records_and_replays_in_both_formats() {
    exercise_model_table_recording::<true, false, false, false, false>("N038NoBreak", TablePageBreak::None);
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_heading_repeat_replays_with_atomic_recording_and_local_repeat() {
    exercise_model_table_recording::<false, true, false, false, false>("N038HeadingRepeat", TablePageBreak::Row);
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_heading_repeat_disable_records_and_replays_in_both_formats() {
    exercise_model_table_recording::<false, true, false, false, true>("N038DisableHeadingRepeat", TablePageBreak::Row);
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_cell_bold_records_and_replays_both_formats() {
    exercise_model_table_recording::<false, false, true, false, false>("N038CellBold", TablePageBreak::Row);
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_cell_alignment_replays_the_masked_slot_in_both_formats() {
    exercise_model_table_recording::<false, false, false, true, false>("N038AIAlignCell", TablePageBreak::Row);
}

#[test]
#[ignore = "requires an isolated Win32 desktop"]
fn n038_cell_center_library_button_records_and_replays_both_formats() {
    exercise_n038_cell_alignment_library_button::<674>("N038CellCenter");
}

#[test]
#[ignore = "run this exact in a separate process for strict desktop teardown"]
fn n038_cell_left_alignment_library_button_records_and_replays_both_formats() {
    exercise_n038_cell_alignment_library_button::<675>("N038CellLeft");
}

#[test]
#[ignore = "run this exact in a separate process for strict desktop teardown"]
fn n038_cell_right_alignment_library_button_records_and_replays_both_formats() {
    exercise_n038_cell_alignment_library_button::<676>("N038CellRight");
}

fn exercise_n038_cell_alignment_library_button<const BUTTON: usize>(desktop_name: &'static str) {
    use crate::window::window_form_copy_test::run_macro_steps;
    use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, ParagraphAlignment, ReplaceCellText, TextPosition};

    on_test_desktop(desktop_name, |desktop| {
        let (alignment, title, schema) = match BUTTON {
            674 => (ParagraphAlignment::Center, "셀 가운데 정렬 기록 확인", 31),
            675 => (ParagraphAlignment::Left, "셀 왼쪽 정렬 기록 확인", 32),
            676 => (ParagraphAlignment::Right, "셀 오른쪽 정렬 기록 확인", 32),
            _ => panic!("unexpected cell alignment recording button"),
        };
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspace_path = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
        let store = MacroStore::open(&macro_path).unwrap();
        let window = Window::create().unwrap();
        let (owner, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        unsafe { let _ = SetFocus(Some(owner)); }
        window.draw_initial_frame().unwrap();
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let created = editor.insert_table_with_width(blank, TextPosition { paragraph, byte: 0 }, 2, 2, PageLength(24000)).unwrap();
        let cell = CellParagraph { table: created.table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        let mut seeded = created.version;
        for (paragraph, replacement) in [(cell, "한🙂"), (neighbor, "이웃")] {
            seeded = editor.replace_cell_text(ReplaceCellText {
                version: seeded, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        if alignment != ParagraphAlignment::Center {
            seeded = editor.set_cell_alignment(seeded, cell, ParagraphAlignment::Center).unwrap();
        }

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: &format!("합성 셀 정렬 {ext}") },
            ).unwrap() else { panic!("workspace") };
            let root = scratch.path().join(format!("work-{ext}"));
            std::fs::create_dir(&root).unwrap();
            workspaces.set_work_root(workspace, Some(&root)).unwrap();
            let source = root.join(format!("source.{ext}"));
            let replay = root.join(format!("replay.{ext}"));
            let bytes = editor.encode_document(seeded, format).unwrap();
            for path in [&source, &replay] { std::fs::write(path, &bytes).unwrap(); }
            let initial = editor.open_file(source.clone()).unwrap();
            let original_layout = editor.page_layout(initial, 0..1).unwrap();
            let table = original_layout.pages[0].table_cells[0].table;
            let cell = CellParagraph { table, ..cell };
            let neighbor = CellParagraph { table, ..neighbor };
            let neighbor_alignment = editor.cell_alignment(initial, neighbor).unwrap();
            let name = "합성 셀 정렬 기록";
            store.save(workspace, name, "전", "후").unwrap();
            let recording = macro_path.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let select = |path| {
                assert!(state.create_document_tab(owner, Some(path)));
                crate::window::window_tabs_test::click_table_cell(&window, 0, 0, false);
                assert_eq!(state.preview.borrow().current_table_row_break_macro().unwrap().1, cell);
            };
            let respond = |answer: usize| run_macro_steps(&window, VecDeque::from([
                ("저장된 반복 치환", BUTTON), (title, answer),
            ]), None, true);

            select(source.clone());
            let before = revision();
            respond(IDCANCEL.0 as usize);
            assert_eq!(revision(), before);
            assert!(store.load_recording(workspace, name).unwrap().is_none());
            assert!(!recording.exists());
            respond(IDOK.0 as usize);
            assert_eq!(revision().revision, before.revision + 1);
            let recording_bytes = std::fs::read(&recording).unwrap();
            assert_eq!(serde_json::from_slice::<Value>(&recording_bytes).unwrap()["schema"], schema);
            assert!(store.load_recording(workspace, name).unwrap().is_some());
            let recorded_page = state.preview.borrow().page().unwrap().clone();
            assert_ne!(recorded_page, original_layout.pages[0]);

            select(replay.clone());
            let before = revision();
            respond(IDCANCEL.0 as usize);
            assert_eq!(revision(), before);
            assert_eq!(std::fs::read(&recording).unwrap(), recording_bytes);
            respond(IDOK.0 as usize);
            assert_eq!(revision().revision, before.revision + 1);
            assert_eq!(state.preview.borrow().page().unwrap(), &recorded_page);
            let copy = root.join(format!("confirmed.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let reopened = editor.open_file(copy).unwrap();
            assert_eq!(editor.cell_alignment(reopened, cell), Ok(alignment));
            assert_eq!(editor.cell_alignment(reopened, neighbor), Ok(neighbor_alignment));
            assert_eq!(editor.cell_paragraph(reopened, cell), Ok("한🙂"));
            assert_eq!(editor.cell_paragraph(reopened, neighbor), Ok("이웃"));
            assert_eq!(editor.page_layout(reopened, 0..1).unwrap().pages, [recorded_page]);
            menu(owner, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &original_layout.pages[0]);
            let undone = revision();
            menu(owner, MenuCommand::Undo);
            assert_eq!(revision(), undone);
            for path in [&source, &replay] { assert_eq!(std::fs::read(path).unwrap(), bytes); }
            assert_eq!(std::fs::read(recording).unwrap(), recording_bytes);
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

fn exercise_model_table_recording<
    const ROW_BREAK: bool, const HEADING: bool, const BOLD: bool, const ALIGNMENT: bool, const DISABLE_REPEAT: bool,
>(desktop_name: &'static str, page_break: TablePageBreak) {
    use crate::window::window_form_copy_test::{run_macro_steps, set_macro_test_input};
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{CellParagraph, CellTextRange, CellTextPosition, PageLength, ParagraphAlignment, ReplaceCellText, TablePagination, TextPosition, macro_replay::{CellParagraphProposal, DocumentMacro, TableHeadingRepeatProposal, TableRowBreakProposal}};
    let exercise: fn(usize) = match page_break {
        TablePageBreak::Row => |desktop| run_model_table_recording::<ROW_BREAK, HEADING, BOLD, ALIGNMENT, DISABLE_REPEAT>(desktop, TablePageBreak::Row),
        TablePageBreak::Cell => |desktop| run_model_table_recording::<ROW_BREAK, HEADING, BOLD, ALIGNMENT, DISABLE_REPEAT>(desktop, TablePageBreak::Cell),
        TablePageBreak::None => |desktop| run_model_table_recording::<ROW_BREAK, HEADING, BOLD, ALIGNMENT, DISABLE_REPEAT>(desktop, TablePageBreak::None),
    };
    on_test_desktop(desktop_name, exercise);

    fn run_model_table_recording<
        const ROW_BREAK: bool, const HEADING: bool, const BOLD: bool, const ALIGNMENT: bool, const DISABLE_REPEAT: bool,
    >(desktop: usize, page_break: TablePageBreak) {
        let cell_break = page_break == TablePageBreak::Cell;
        let no_break = page_break == TablePageBreak::None;
        let catalog_break = ROW_BREAK && page_break != TablePageBreak::Row;
        let break_title = match page_break {
            TablePageBreak::Row => "표 행 나눔 기록 확인",
            TablePageBreak::Cell => "표 셀 나눔 기록 확인",
            TablePageBreak::None => "표 나누지 않음 기록 확인",
        };
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspace_path = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 업무 이름" }).unwrap() else { panic!("workspace") };
        let store = MacroStore::open(&macro_path).unwrap();
        let policy = scratch.path().join("policy.json");
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let selection = ModelSelection::openai(model.into()).unwrap();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt"]
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let window = Window::create().unwrap();
        let (owner, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        unsafe { let _ = SetFocus(Some(owner)); }
        window.draw_initial_frame().unwrap();
        state.last_provider.set(provider);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let paragraph = Paragraph { section: 0, index: 0 };
        let original = "표 밖 원문";
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: original,
        }).unwrap();
        let seed = editor.insert_table_with_width(version, TextPosition { paragraph, byte: 0 }, 2, 2, PageLength(18000)).unwrap().version;
        {
            let plan = if ALIGNMENT { r#"{"steps":[{"command":"set_cell_alignment","slot":1}]}"# }
                else if BOLD { r#"{"steps":[{"command":"set_cell_bold","slot":1}]}"# }
                else if DISABLE_REPEAT { r#"{"steps":[{"command":"disable_table_heading_repeat","slot":1}]}"# }
                else if HEADING { r#"{"steps":[{"command":"enable_table_heading_repeat","slot":1}]}"# }
                else if cell_break { r#"{"steps":[{"command":"set_table_cell_break","slot":1}]}"# }
                else if no_break { r#"{"steps":[{"command":"set_table_no_break","slot":1}]}"# }
                else if ROW_BREAK { r#"{"steps":[{"command":"set_table_row_break","slot":1}]}"# }
                else { r#"{"steps":[{"command":"replace_cell","slot":1}]}"# };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let (before_alignment, after_alignment, alignment_button, alignment_title) = match format {
                    DocumentFormat::Hwp => (ParagraphAlignment::Center, ParagraphAlignment::Right, 676, "셀 오른쪽 정렬 기록 확인"),
                    DocumentFormat::Hwpx => (ParagraphAlignment::Left, ParagraphAlignment::Center, 674, "셀 가운데 정렬 기록 확인"),
                };
                let workspace_name = format!("합성 표 {ext}");
                let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                    WorkspaceCommand::CreateWorkspace { name: &workspace_name }).unwrap()
                    else { panic!("workspace") };
                let root = scratch.path().join(format!("work-{ext}"));
                std::fs::create_dir(&root).unwrap();
                workspaces.set_work_root(workspace, Some(&root)).unwrap();
                let input = root.join(format!("private-source.{ext}"));
                let seed_bytes = editor.encode_document(seed, format).unwrap();
                let seeded = editor.open_document(&seed_bytes).unwrap();
                let table = editor.page_layout(seeded, 0..1).unwrap().pages[0].table_cells[0].table;
                let first = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                let seeded = editor.replace_cell_text(ReplaceCellText {
                    version: seeded, range: CellTextRange { paragraph: first, bytes: 0..0 }, replacement: "원문",
                }).unwrap().version;
                let seeded = editor.replace_cell_text(ReplaceCellText {
                    version: seeded, range: CellTextRange { paragraph: CellParagraph { column: 1, ..first }, bytes: 0..0 }, replacement: "이웃",
                }).unwrap().version;
                let seeded = if !ROW_BREAK && !HEADING && !BOLD {
                    let neighbor = CellParagraph { column: 1, ..first };
                    let seeded = editor.set_cell_bold(seeded, neighbor, true).unwrap();
                    editor.set_cell_alignment(seeded, neighbor, jueony_editor_native::ParagraphAlignment::Center).unwrap()
                } else { seeded };
                let seeded = if ALIGNMENT { editor.set_cell_alignment(seeded, first, before_alignment).unwrap() } else { seeded };
                let original_mode = if HEADING || cell_break || (no_break && format == DocumentFormat::Hwp) { TablePageBreak::Row }
                    else if format == DocumentFormat::Hwp { TablePageBreak::None } else { TablePageBreak::Cell };
                let headers = 1;
                let seeded = if ROW_BREAK || HEADING {
                    let settings = editor.table_pagination(seeded, table).unwrap();
                    let styled = editor.set_cell_alignment(seeded, first, jueony_editor_native::ParagraphAlignment::Center).unwrap();
                    editor.set_table_pagination(styled, table, TablePagination {
                        page_break: original_mode, header_rows: if HEADING || catalog_break { headers } else { settings.header_rows },
                        repeat_header: DISABLE_REPEAT || catalog_break,
                    }).unwrap()
                } else { seeded };
                let original_bytes = editor.encode_document(seeded, format).unwrap();
                std::fs::write(&input, &original_bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                let original_version = editor.open_file(input.clone()).unwrap();
                let table = editor.page_layout(original_version, 0..1).unwrap().pages[0].table_cells[0].table;
                let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                let name = "로컬 전용 정의 이름";
                store.save(workspace, name, "전", "후").unwrap();
                let original_layout = editor.page_layout(original_version, 0..1).unwrap();
                let settings = editor.table_pagination(original_version, table).unwrap();
                if HEADING && !DISABLE_REPEAT {
                    let proposal = TableHeadingRepeatProposal::preview(&editor, original_version, cell).unwrap();
                    assert_eq!(proposal.review(), [settings, TablePagination { repeat_header: true, ..settings }]);
                    assert_eq!(settings.header_rows, headers);
                    proposal.approve().record(&mut editor, original_version, |recipe| store.insert_recording(workspace, name, recipe))
                        .unwrap().unwrap();
                } else if ROW_BREAK && !catalog_break {
                    let proposal = TableRowBreakProposal::preview(&editor, original_version, cell).unwrap();
                    assert_eq!(proposal.review(), (original_mode, TablePageBreak::Row));
                    proposal.approve().record(&mut editor, original_version, |recipe| store.insert_recording(workspace, name, recipe))
                        .unwrap().unwrap();
                } else if !ROW_BREAK && !HEADING && !BOLD && !ALIGNMENT {
                    let mut recording = DocumentMacro::default();
                    let approved = CellParagraphProposal::preview(&editor, original_version, cell, "변경").unwrap().approve();
                    recording.record_cell_paragraph(&mut editor, original_version, approved).unwrap();
                    store.insert_recording(workspace, name, &recording).unwrap();
                }
                crate::window::window_tabs_test::click_table_cell(&window, 0, 0, false);
                let chosen = || state.preview.borrow().current_table_row_break_macro().unwrap().1;
                assert_eq!(chosen(), cell);
                let revision = || state.preview.borrow().page_with_version().unwrap().0;

                if catalog_break {
                    assert_eq!(settings, TablePagination { page_break: original_mode, header_rows: headers, repeat_header: true });
                    assert!(TableRowBreakProposal::preview_mode(&editor, original_version, cell, original_mode).is_err());
                    let (record_button, schema) = if cell_break { (678, 34) } else { (679, 35) };
                    let initial = revision();
                    for answer in [IDCANCEL, IDOK] {
                        run_macro_steps(&window, VecDeque::from([
                            ("저장된 반복 치환", record_button), (break_title, answer.0 as usize),
                        ]), None, true);
                        assert_eq!(revision().revision, initial.revision + u64::from(answer == IDOK));
                        assert_eq!(store.load_recording(workspace, name).unwrap().is_some(), answer == IDOK);
                        let expected_mode = if answer == IDOK { page_break } else { original_mode };
                        assert_eq!(state.preview.borrow().table_pagination_target().unwrap().1,
                            TablePagination { page_break: expected_mode, ..settings });
                    }
                    let record = std::fs::read(macro_path.join(format!("macro-definitions-{}.recordings.json", workspace.get()))).unwrap();
                    assert_eq!(serde_json::from_slice::<Value>(&record).unwrap()["schema"], schema);
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(chosen(), cell);
                    assert_eq!(state.preview.borrow().table_pagination_target().unwrap().1, settings);
                }

                if DISABLE_REPEAT {
                    assert_eq!(settings, TablePagination { page_break: TablePageBreak::Row, header_rows: headers, repeat_header: true });
                    assert!(TableHeadingRepeatProposal::preview(&editor, original_version, cell).is_err());
                    let initial = revision();
                    for answer in [IDCANCEL, IDOK] {
                        run_macro_steps(&window, VecDeque::from([
                            ("저장된 반복 치환", 645), ("제목 행 반복 기록 확인", answer.0 as usize),
                        ]), None, true);
                        assert_eq!(revision().revision, initial.revision + u64::from(answer == IDOK));
                        assert_eq!(store.load_recording(workspace, name).unwrap().is_some(), answer == IDOK);
                        let current = state.preview.borrow().table_pagination_target().unwrap().1;
                        assert_eq!(current, TablePagination { repeat_header: answer != IDOK, ..settings });
                    }
                    let record = std::fs::read(macro_path.join(format!("macro-definitions-{}.recordings.json", workspace.get()))).unwrap();
                    assert_eq!(serde_json::from_slice::<Value>(&record).unwrap()["schema"], 33);
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(chosen(), cell);
                    assert_eq!(state.preview.borrow().table_pagination_target().unwrap().1, settings);
                }

                if BOLD {
                    let initial = revision();
                    for answer in [IDCANCEL, IDOK] {
                        run_macro_steps(&window, VecDeque::from([
                            ("저장된 반복 치환", 667), ("셀 굵기 기록 확인", answer.0 as usize),
                        ]), None, true);
                        assert_eq!(revision().revision, initial.revision + u64::from(answer == IDOK));
                        assert_eq!(store.load_recording(workspace, name).unwrap().is_some(), answer == IDOK);
                    }
                    let bytes = std::fs::read(macro_path.join(format!("macro-definitions-{}.recordings.json", workspace.get()))).unwrap();
                    assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap()["schema"], 19);
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(chosen(), cell);
                }
                if ALIGNMENT {
                    let initial = revision();
                    run_macro_steps(&window, VecDeque::from([
                        ("저장된 반복 치환", alignment_button), (alignment_title, IDOK.0 as usize),
                    ]), None, true);
                    assert_eq!(revision().revision, initial.revision + 1);
                    assert!(store.load_recording(workspace, name).unwrap().is_some());
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(chosen(), cell);
                }
                let saved_name = "별도 업무 기록";
                store.save(workspace, saved_name, "전", "후").unwrap();
                let publish_gate = macro_path.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
                let held = std::rc::Rc::new(RefCell::new(None));
                for case in ["decline-send", "decline-edit", "wrong-plan", "late-selection", "late-source", "late-lock", "composing", "publish-failure", "apply-without-save", "apply"] {
                    if case == "apply-without-save" && !(HEADING || BOLD || ALIGNMENT || catalog_break) { continue; }
                    if ALIGNMENT && matches!(case, "late-lock" | "composing") { continue; }
                    if no_break && matches!(case, "decline-send" | "late-lock" | "composing") { continue; }
                    let before = revision();
                    set_macro_test_input(Some(saved_name));
                    let launch = || {
                        let steps = if case == "apply-without-save" {
                            VecDeque::from([("저장된 반복 치환", 658)])
                        } else {
                            VecDeque::from([("저장된 반복 치환", 666), ("AI 재생 기록 저장 대상", IDOK.0 as usize)])
                        };
                        run_macro_steps(&window, steps, None, true);
                    };
                    EDIT_ACCEPT.set(case != "decline-edit");
                    EDIT_REVIEWS.set(0);
                    let timer = unsafe { SetTimer(Some(owner), 6093, 20, Some(answer_edit)) };
                    assert_ne!(timer, 0);
                    if case == "decline-send" {
                        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                        listener.set_nonblocking(true).unwrap();
                        let port = listener.local_addr().unwrap().port();
                        OPENAI_WIRE.set(Some(port));
                        decline_network_review(owner, provider, model, launch);
                        assert_eq!(OPENAI_WIRE.take(), Some(port));
                        assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                    } else {
                        let response = if case == "wrong-plan" {
                            if cell_break { plan.replace("set_table_cell_break", "set_table_row_break") }
                            else if no_break { plan.replace("set_table_no_break", "set_table_row_break") }
                            else if DISABLE_REPEAT { plan.replace("disable_table_heading_repeat", "enable_table_heading_repeat") }
                            else { plan.replace("slot\":1", "slot\":2") }
                        } else { plan.into() };
                        let response = json!({"status":"completed","output":[{"type":"message","role":"assistant","status":"completed",
                            "content":[{"type":"output_text","text":response}]}]});
                        let (release, gate) = mpsc::channel();
                        let (port, observed, server) = openai_server_with_statuses(
                            vec![("200 OK", response.to_string().into_bytes())], false, Some(gate));
                        OPENAI_WIRE.set(Some(port));
                        with_review_driver(owner, provider, Some(model), None, None, launch);
                        let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                        assert_eq!(request["input"], plan);
                        assert_eq!(request["store"], false);
                        assert!(!request.to_string().contains(name));
                        assert!(!request.to_string().contains(saved_name));
                        assert!(!request.to_string().contains(original));
                        assert!(!request.to_string().contains("변경"));
                        assert!(!request.to_string().contains("private-source"));
                        release.send(()).unwrap();
                        server.join().unwrap();
                        wait_for_worker(state);
                        if case == "publish-failure" {
                            let held = std::rc::Rc::clone(&held);
                            let path = publish_gate.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                use std::os::windows::fs::OpenOptionsExt;
                                *held.borrow_mut() = Some(std::fs::OpenOptions::new().write(true)
                                    .create(true).truncate(false).share_mode(0).open(path).unwrap());
                            })));
                        }
                        let composition = (case == "composing").then(|| {
                            let service = std::rc::Rc::new(state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap());
                            let during_approval = service.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || assert!(during_approval.start().unwrap()))));
                            service
                        });
                        if case == "late-selection" {
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                                state.preview.borrow_mut().select_simple_cell_text_for_test(
                                    CellTextPosition { paragraph: CellParagraph { column: 1, ..cell }, byte: 0 }, 0,
                                );
                            })));
                        }
                        if case == "late-source" {
                            let source = input.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                let moved = source.with_extension("original");
                                std::fs::rename(&source, &moved).unwrap();
                                std::fs::copy(moved, source).unwrap();
                            })));
                        }
                        let set_protection = move |profile: &Path, locked| {
                            use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceMutations};
                            let policies = WorkspaceStore::open(profile).unwrap();
                            let root = policies.state().workspace(workspace).unwrap().work_root().unwrap();
                            WorkspaceMutations::for_workspace(root, profile, workspace).unwrap()
                                .protect_directory(&FolderRelativePath::root(), locked).unwrap();
                        };
                        if case == "late-lock" {
                            let profile = workspace_path.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || set_protection(&profile, true))));
                        }
                        let id = state.model_session.test_worker().unwrap().id;
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                        if case == "late-lock" {
                            set_protection(&workspace_path, false);
                        }
                        if let Some(composition) = composition {
                            assert!(state.tsf_is_composing());
                            composition.end().unwrap();
                        }
                        if case == "late-source" {
                            std::fs::remove_file(&input).unwrap();
                            std::fs::rename(input.with_extension("original"), &input).unwrap();
                        }
                        if case == "publish-failure" {
                            assert!(held.borrow_mut().take().is_some());
                        }
                    }
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert!(!state.model_session.has_request(), "{ext}/{case}");
                    assert_eq!(EDIT_REVIEWS.get(), usize::from(!matches!(case, "decline-send" | "wrong-plan")), "{ext}/{case}");
                    assert_eq!(revision().revision, before.revision + u64::from(matches!(case, "apply" | "apply-without-save")), "{ext}/{case}");
                    assert_eq!(std::fs::read(&input).unwrap(), original_bytes);
                    if case == "late-selection" { crate::window::window_tabs_test::click_table_cell(&window, 0, 0, false); }
                    assert_eq!(chosen(), cell);
                    if case == "apply-without-save" { menu(owner, MenuCommand::Undo); }
                    assert_eq!(store.load_recording(workspace, saved_name).unwrap().is_some(), case == "apply");
                }

                let saved = scratch.path().join(format!("approved.{ext}"));
                state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                let saved_version = editor.open_file(saved).unwrap();
                let reopened = editor.page_layout(saved_version, 0..1).unwrap();
                let cells = &reopened.pages[0].table_cells;
                assert_eq!(cells.len(), 4);
                assert_eq!(editor.cell_paragraph(saved_version, cell), Ok(if ROW_BREAK || HEADING || BOLD || ALIGNMENT { "원문" } else { "변경" }));
                if ROW_BREAK || HEADING {
                    assert_eq!(editor.paragraph(saved_version, paragraph), Ok(original));
                    let repeat_header = if HEADING { !DISABLE_REPEAT } else { settings.repeat_header };
                    assert_eq!(editor.table_pagination(saved_version, table), Ok(TablePagination { page_break, repeat_header, ..settings }));
                    assert_eq!(editor.cell_alignment(saved_version, cell), Ok(jueony_editor_native::ParagraphAlignment::Center));
                    let old = &original_layout.pages[0].table_cells;
                    assert_eq!(cells.len(), old.len());
                    for (before, after) in old.iter().zip(cells) {
                        assert_eq!((after.table, after.row, after.column), (before.table, before.row, before.column));
                        assert_eq!((after.bounds.x, after.bounds.width, after.bounds.height),
                            (before.bounds.x, before.bounds.width, before.bounds.height));
                        let old_offset = before.bounds.y - old[0].bounds.y;
                        let new_offset = after.bounds.y - cells[0].bounds.y;
                        assert!((old_offset - new_offset).abs() < 0.000_001);
                    }
                    assert_eq!(reopened.total_pages, original_layout.total_pages);
                    assert_eq!(store.load_recording(workspace, name).unwrap(), store.load_recording(workspace, saved_name).unwrap());
                }
                if BOLD {
                    let neighbor = CellParagraph { column: 1, ..cell };
                    let mut source_editor = jueony_editor_native::open();
                    let source_version = source_editor.open_document(&original_bytes).unwrap();
                    assert_eq!(editor.cell_bold(saved_version, cell), Ok(!source_editor.cell_bold(source_version, cell).unwrap()));
                    for property in [jueony_editor_native::CellCharacterFormat::TextColor([0; 3]),
                        jueony_editor_native::CellCharacterFormat::FontSize(0)]
                    {
                        assert_eq!(editor.cell_character_format(saved_version, cell, property),
                            source_editor.cell_character_format(source_version, cell, property));
                    }
                    assert_eq!(editor.cell_bold(saved_version, neighbor), source_editor.cell_bold(source_version, neighbor));
                    assert_eq!(editor.paragraph(saved_version, paragraph), Ok(original));
                    assert_eq!(editor.table_pagination(saved_version, table), Ok(settings));
                    assert_eq!(reopened.total_pages, original_layout.total_pages);
                    assert_eq!(cells, &original_layout.pages[0].table_cells);
                    assert_eq!(store.load_recording(workspace, name).unwrap(), store.load_recording(workspace, saved_name).unwrap());
                }
                if ALIGNMENT {
                    assert_eq!(editor.cell_alignment(saved_version, cell), Ok(after_alignment));
                    assert_eq!(editor.paragraph(saved_version, paragraph), Ok(original));
                    assert_eq!(editor.table_pagination(saved_version, table), Ok(settings));
                    assert_eq!(cells, &original_layout.pages[0].table_cells);
                    assert_eq!(reopened.total_pages, original_layout.total_pages);
                    assert_eq!(store.load_recording(workspace, name).unwrap(), store.load_recording(workspace, saved_name).unwrap());
                }
                let neighbor = CellParagraph { column: 1, ..cell };
                assert_eq!(editor.cell_paragraph(saved_version, neighbor), Ok("이웃"));
                if !ROW_BREAK && !HEADING && !BOLD {
                    assert_eq!(editor.cell_bold(saved_version, neighbor), Ok(true));
                    assert_eq!(editor.cell_alignment(saved_version, neighbor),
                        Ok(jueony_editor_native::ParagraphAlignment::Center));
                }
                menu(owner, MenuCommand::Undo);
                let undone = revision();
                menu(owner, MenuCommand::Undo);
                assert_eq!(revision(), undone);
                if ROW_BREAK || HEADING || BOLD || ALIGNMENT {
                    assert_eq!(chosen(), cell);
                    if ALIGNMENT {
                        assert_eq!(state.preview.borrow().page().unwrap(), &original_layout.pages[0]);
                    }
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    let index = store.list(workspace).unwrap().iter().position(|entry| entry.name() == saved_name).unwrap();
                    crate::window::window_form_copy_test::set_macro_test_index(index);
                    run_macro_steps(&window, VecDeque::from([
                        ("저장된 반복 치환", if ALIGNMENT { alignment_button } else if BOLD { 667 } else if HEADING { 646 } else { 640 }),
                        (if ALIGNMENT { alignment_title } else if BOLD { "셀 굵기 기록 확인" } else if HEADING { "제목 행 반복 기록 확인" }
                            else { break_title }, IDOK.0 as usize),
                    ]), None, true);
                    crate::window::window_form_copy_test::set_macro_test_index(0);
                    assert_eq!(revision().revision, undone.revision + 1);
                    assert_eq!(chosen(), cell);
                    if DISABLE_REPEAT {
                        assert_eq!(state.preview.borrow().table_pagination_target().unwrap().1,
                            TablePagination { repeat_header: false, ..settings });
                    }
                    if catalog_break {
                        assert_eq!(state.preview.borrow().table_pagination_target().unwrap().1,
                            TablePagination { page_break, ..settings });
                    }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                }
                set_macro_test_input(None);
            }
        }
        set_institutional_policy_fixture(None);
    }
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_png_save_preserves_picture_and_approval_boundaries() {
    on_test_desktop("N038PngSave", |desktop| exercise_model_object_save(desktop, ModelObjectSave::InlinePng));
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_rectangle_axis_save_preserves_shape_and_approval_boundaries() {
    on_test_desktop("N038RectangleSave", |desktop| exercise_model_object_save(desktop, ModelObjectSave::RectangleAxis));
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn n038_model_rectangle_size_save_preserves_both_axes_and_approval_boundaries() {
    on_test_desktop("N038RectangleSizeSave", |desktop| exercise_model_object_save(desktop, ModelObjectSave::RectangleSize));
}

#[derive(Clone, Copy)]
enum ModelObjectSave {
    InlinePng,
    RectangleAxis,
    RectangleSize,
}

fn exercise_model_object_save(desktop: usize, object: ModelObjectSave) {
    use crate::window::window_form_copy_test::{run_macro_steps, set_macro_test_input};
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{PageLength, RectangleAxis, TextPosition, macro_replay::{
        InlinePngResizeProposal, RectangleResizeProposal, RectangleSizeProposal,
    }};
    let rectangle = matches!(object, ModelObjectSave::RectangleAxis | ModelObjectSave::RectangleSize);
    let both_axes = matches!(object, ModelObjectSave::RectangleSize);
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
    let scratch = tempfile::tempdir().unwrap();
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    let workspace_path = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
    let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
    let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
        WorkspaceCommand::CreateWorkspace { name: "합성 업무 이름" }).unwrap() else { panic!("workspace") };
    let store = MacroStore::open(&macro_path).unwrap();
    let policy = scratch.path().join("policy.json");
    let provider = ProviderId::OpenAiResponses;
    let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
    let selection = ModelSelection::openai(model.into()).unwrap();
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt"]
    }]}).to_string()).unwrap();
    set_institutional_policy_fixture(Some(policy.into_os_string()));
    let window = Window::create().unwrap();
    let (owner, state) = (window.hwnd, &window.state);
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    unsafe { let _ = SetFocus(Some(owner)); }
    window.draw_initial_frame().unwrap();
    state.last_provider.set(provider);
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let paragraph = Paragraph { section: 0, index: 0 };
    let original = "합성 그림 기준 원문";
    let before_size = (PageLength(3000), PageLength(2200));
    let after_size = (PageLength(3800), PageLength(2600));
    let mut editor = jueony_editor_native::open();
    let fixture = editor.open_document(include_bytes!("../tests/fixtures/picture-caption.hwpx")).unwrap();
    let png = editor.page_layout(fixture, 0..1).unwrap().pages[0].pictures[0].png.clone();
    let blank = editor.create_document().unwrap();
    let version = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: original,
    }).unwrap();
    let seed = if rectangle {
        editor.open_document(include_bytes!("../tests/fixtures/basic-rectangle.hwpx")).unwrap()
    } else {
        editor.insert_inline_png(version, TextPosition { paragraph, byte: 0 }, before_size.0, before_size.1, &png).unwrap()
    };
    {
        let plan = match object {
            ModelObjectSave::InlinePng => r#"{"steps":[{"command":"resize_inline_png","slot":1}]}"#,
            ModelObjectSave::RectangleAxis => r#"{"steps":[{"command":"resize_rectangle_axis","slot":1}]}"#,
            ModelObjectSave::RectangleSize => r#"{"steps":[{"command":"resize_rectangle_size","slot":1}]}"#,
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let workspace_name = format!("합성 그림 {ext}");
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: &workspace_name }).unwrap()
                else { panic!("workspace") };
            let root = scratch.path().join(format!("work-{ext}"));
            std::fs::create_dir(&root).unwrap();
            workspaces.set_work_root(workspace, Some(&root)).unwrap();
            let input = root.join(format!("private-source.{ext}"));
            let original_bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&input, &original_bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(input.clone())));
            let original_version = editor.open_file(input.clone()).unwrap();
            let layout = editor.page_layout(original_version, 0..1).unwrap();
            let page = &layout.pages[0];
            let name = "로컬 전용 정의 이름";
            store.save(workspace, name, "전", "후").unwrap();
            let publish = |recipe: &_| store.insert_recording(workspace, name, recipe);
            let (shape_owner, before_size, after_size) = if rectangle {
                let shape = page.basic_rectangle.unwrap();
                let selection = editor.rectangle_selection(original_version, 0, shape.owner).unwrap();
                let before = selection.size();
                let after = if both_axes {
                    let after = (PageLength(before.0.0 + 300), PageLength(before.1.0 + 500));
                    RectangleSizeProposal::preview(&editor, selection, format, after).unwrap().approve()
                        .record(&mut editor, selection, publish).unwrap().unwrap();
                    after
                } else {
                    let (axis, extent, after) = if format == DocumentFormat::Hwp {
                        let extent = PageLength(before.0.0 + 300);
                        (RectangleAxis::Width, extent, (extent, before.1))
                    } else {
                        let extent = PageLength(before.1.0 + 300);
                        (RectangleAxis::Height, extent, (before.0, extent))
                    };
                    RectangleResizeProposal::preview(&editor, selection, format, axis, extent).unwrap().approve()
                        .record(&mut editor, selection, publish).unwrap().unwrap();
                    after
                };
                (shape.owner, before, after)
            } else {
                let picture = page.pictures[0].owner.unwrap();
                InlinePngResizeProposal::preview(&editor, original_version, picture, after_size).unwrap().approve()
                    .record(&mut editor, original_version, publish).unwrap().unwrap();
                (picture, before_size, after_size)
            };
            let select = || {
                let mut preview = state.preview.borrow_mut();
                let page = preview.page().unwrap();
                let bounds = if rectangle { page.basic_rectangle.unwrap().bounds } else { page.pictures[0].bounds };
                let _ = preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
                if rectangle {
                    assert_eq!(preview.selected_rectangle().unwrap().0.owner, shape_owner);
                } else {
                    assert!(preview.picture_resize_for_edit().is_ok());
                }
            };
            select();
            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let saved_name = "별도 업무 기록";
            store.save(workspace, saved_name, "전", "후").unwrap();
            let publish_gate = macro_path.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
            let held = std::rc::Rc::new(RefCell::new(None));
            for case in ["decline-send", "decline-edit", "wrong-plan", "late-selection", "late-source", "late-lock", "composing", "publish-failure", "apply-without-save", "apply"] {
                if both_axes && matches!(case, "decline-send" | "late-lock" | "composing") { continue; }
                let before = revision();
                set_macro_test_input(Some(saved_name));
                let launch = || {
                    let steps = if case == "apply-without-save" {
                        VecDeque::from([("저장된 반복 치환", 658)])
                    } else {
                        VecDeque::from([("저장된 반복 치환", 666), ("AI 재생 기록 저장 대상", IDOK.0 as usize)])
                    };
                    run_macro_steps(&window, steps, None, true);
                };
                EDIT_ACCEPT.set(case != "decline-edit");
                EDIT_REVIEWS.set(0);
                let timer = unsafe { SetTimer(Some(owner), 6093, 20, Some(answer_edit)) };
                assert_ne!(timer, 0);
                if case == "decline-send" {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    decline_network_review(owner, provider, model, launch);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                } else {
                    let response = match case {
                        "wrong-plan" if both_axes => plan.replace("resize_rectangle_size", "resize_rectangle_axis"),
                        "wrong-plan" => plan.replace("slot\":1", "slot\":2"),
                        _ => plan.into(),
                    };
                    let response = json!({"status":"completed","output":[{"type":"message","role":"assistant","status":"completed",
                        "content":[{"type":"output_text","text":response}]}]});
                    let (release, gate) = mpsc::channel();
                    let (port, observed, server) = openai_server_with_statuses(
                        vec![("200 OK", response.to_string().into_bytes())], false, Some(gate));
                    OPENAI_WIRE.set(Some(port));
                    with_review_driver(owner, provider, Some(model), None, None, launch);
                    let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                    assert_eq!(request["input"], plan);
                    assert_eq!(request["store"], false);
                    assert!(!request.to_string().contains(name));
                    assert!(!request.to_string().contains(saved_name));
                    assert!(!request.to_string().contains(original));

                    assert!(!request.to_string().contains("private-source"));
                    release.send(()).unwrap();
                    server.join().unwrap();
                    wait_for_worker(state);
                    if case == "publish-failure" {
                        let held = std::rc::Rc::clone(&held);
                        let path = publish_gate.clone();
                        BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                            use std::os::windows::fs::OpenOptionsExt;
                            *held.borrow_mut() = Some(std::fs::OpenOptions::new().write(true)
                                .create(true).truncate(false).share_mode(0).open(path).unwrap());
                        })));
                    }
                    let composition = (case == "composing").then(|| {
                        let service = std::rc::Rc::new(state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap());
                        let during_approval = service.clone();
                        BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || assert!(during_approval.start().unwrap()))));
                        service
                    });
                    if case == "late-source" {
                        let source = input.clone();
                        BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                            let moved = source.with_extension("original");
                            std::fs::rename(&source, &moved).unwrap();
                            std::fs::copy(moved, source).unwrap();
                        })));
                    }
                    let set_protection = move |profile: &Path, locked| {
                        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceMutations};
                        let policies = WorkspaceStore::open(profile).unwrap();
                        let root = policies.state().workspace(workspace).unwrap().work_root().unwrap();
                        WorkspaceMutations::for_workspace(root, profile, workspace).unwrap()
                            .protect_directory(&FolderRelativePath::root(), locked).unwrap();
                    };
                    if case == "late-selection" {
                        BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                            let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                            let mut preview = state.preview.borrow_mut();
                            let _ = preview.begin_text_drag(-1.0, -1.0);
                            assert!(preview.picture_resize_for_edit().is_err());
                            assert!(preview.selected_rectangle().is_none());
                        })));
                    }
                    if case == "late-lock" {
                        let profile = workspace_path.clone();
                        BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || set_protection(&profile, true))));
                    }
                    let id = state.model_session.test_worker().unwrap().id;
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                    if case == "late-lock" {
                        set_protection(&workspace_path, false);
                    }
                    if let Some(composition) = composition {
                        assert!(state.tsf_is_composing());
                        composition.end().unwrap();
                    }
                    if case == "late-source" {
                        std::fs::remove_file(&input).unwrap();
                        std::fs::rename(input.with_extension("original"), &input).unwrap();
                    }
                    if case == "publish-failure" {
                        assert!(held.borrow_mut().take().is_some());
                    }
                }
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(!state.model_session.has_request(), "{ext}/{case}");
                assert_eq!(EDIT_REVIEWS.get(), usize::from(!matches!(case, "decline-send" | "wrong-plan")), "{ext}/{case}");
                assert_eq!(revision().revision, before.revision + u64::from(matches!(case, "apply" | "apply-without-save")), "{ext}/{case}");
                assert_eq!(std::fs::read(&input).unwrap(), original_bytes);
                if case == "apply-without-save" { menu(owner, MenuCommand::Undo); }
                if matches!(case, "late-selection" | "apply-without-save") { select(); }
                assert_eq!(store.load_recording(workspace, saved_name).unwrap().is_some(), case == "apply");
            }

            assert_eq!(store.load_recording(workspace, saved_name).unwrap(), store.load_recording(workspace, name).unwrap());
            let saved = scratch.path().join(format!("approved.{ext}"));
            state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
            eprintln!("{ext}: synthetic source {} bytes, saved copy {} bytes", original_bytes.len(), std::fs::metadata(&saved).unwrap().len());
            let saved_version = editor.open_file(saved).unwrap();
            let reopened = editor.page_layout(saved_version, 0..1).unwrap();
            assert_eq!(reopened.total_pages, layout.total_pages);
            if rectangle {
                let original_shape = page.basic_rectangle.unwrap();
                let updated = reopened.pages[0].basic_rectangle.unwrap();
                assert_eq!(editor.rectangle_selection(saved_version, 0, shape_owner).unwrap().size(), after_size);
                assert_eq!((updated.owner, updated.bounds.x, updated.bounds.y, updated.fill, updated.stroke),
                    (original_shape.owner, original_shape.bounds.x, original_shape.bounds.y, original_shape.fill, original_shape.stroke));
                assert_eq!(page.text, reopened.pages[0].text);
            } else {
                let [reopened_picture] = reopened.pages[0].pictures.as_slice() else { panic!("one inline picture") };
                assert_eq!(reopened_picture.png, png);
                assert_eq!(editor.inline_png_size(saved_version, shape_owner), Ok(after_size));
                assert_eq!(editor.paragraph(saved_version, paragraph), Ok(original));
            }
            menu(owner, MenuCommand::Undo);
            let undone = revision();
            select();
            let preview = state.preview.borrow();
            let size = if rectangle {
                let original_shape = page.basic_rectangle.unwrap();
                assert_eq!(preview.selected_rectangle().unwrap().0, original_shape);
                preview.rectangle_selection(original_shape).unwrap().size()
            } else {
                preview.picture_resize_for_edit().unwrap().size
            };
            assert_eq!(size, before_size);
            drop(preview);
            menu(owner, MenuCommand::Undo);
            assert_eq!(revision(), undone);
            set_macro_test_input(None);
        }
    }
    set_institutional_policy_fixture(None);
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn g088_model_section_paper_replays_and_publishes_atomically() {
    exercise_model_section_recording::<false, false, false, false, false, false, false, false>("G088PaperAi");
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn g088_model_section_background_replays_and_publishes_atomically() {
    exercise_model_section_recording::<true, false, false, false, false, false, false, false>("G088BackgroundAi");
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn g088_model_master_position_replays_and_publishes_atomically() {
    exercise_model_section_recording::<false, true, false, false, false, false, false, false>("G088MasterAi");
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn g088_model_section_tabs_replays_and_publishes_atomically() {
    exercise_model_section_recording::<false, false, true, false, false, false, false, false>("G088SectionTabsAi");
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn g088_model_line_numbers_replays_and_publishes_atomically() {
    exercise_model_section_recording::<false, false, false, true, false, false, false, false>("G088LineNumbersAi");
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn g088_model_fixed_columns_replays_and_publishes_atomically() {
    exercise_model_section_recording::<false, false, false, false, true, false, false, false>("G088FixedColumnsAi");
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn g088_model_master_line_replays_and_publishes_atomically() {
    exercise_model_section_recording::<false, false, false, false, false, true, false, false>("G088MasterLineAi");
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn g088_model_master_delete_replays_and_publishes_atomically() {
    exercise_model_section_recording::<false, false, false, false, false, true, true, false>("G088MasterDeleteAi");
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn g088_model_columns_remap_requires_explicit_local_approval() {
    exercise_model_section_recording::<false, false, false, false, true, false, false, true>("G088ColumnsRemapAi");
}

fn exercise_model_section_recording<const BACKGROUND: bool, const MASTER: bool, const TABS: bool, const LINES: bool, const COLUMNS: bool, const MASTER_LINE: bool, const DELETE_MASTER: bool, const REMAP: bool>(desktop_name: &'static str) {
    use crate::window::window_form_copy_test::{run_macro_steps, set_macro_test_input};
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{LineNumberRestart, PageLength, ParagraphAlignment, SectionLineNumbers, TextPosition, macro_replay::{DocumentMacro, MasterLineProposal, MasterPositionProposal, SectionBackgroundProposal, SectionColumnsProposal, SectionLineNumbersProposal, SectionPageSetupProposal, SectionTabsProposal}};
    on_test_desktop(desktop_name, |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspace_path = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
        let WorkspaceChange::WorkspaceCreated(other_workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 별도 업무" }).unwrap() else { panic!("workspace") };
        let store = MacroStore::open(&macro_path).unwrap();
        let policy = scratch.path().join("policy.json");
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let selection = ModelSelection::openai(model.into()).unwrap();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt"]
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let window = Window::create().unwrap();
        let (owner, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        unsafe { let _ = SetFocus(Some(owner)); }
        window.draw_initial_frame().unwrap();
        state.last_provider.set(provider);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let paragraph = Paragraph { section: 0, index: 0 };
        let columns_text = "비공개 합성 원문 ".repeat(30);
        let original = if TABS { "가\t탭" } else if COLUMNS { columns_text.as_str() } else { "비공개 합성 원문" };
        let other = if TABS { "나\t다음" } else if REMAP { columns_text.as_str() } else { "둘째 구역 원문" };
        let mut editor = jueony_editor_native::open();
        let seed = if TABS {
            editor.open_document(include_bytes!("../tests/fixtures/section-default-tabs.hwpx")).unwrap()
        } else {
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: &format!("{original}{other}"),
            }).unwrap();
            let version = editor.set_paragraph_alignment(version, paragraph, ParagraphAlignment::Center).unwrap();
            editor.insert_section_break(version, TextPosition { paragraph, byte: original.len() }).unwrap().version
        };
        let neighbor_lines = SectionLineNumbers { enabled: true, start: 11, distance: 450, ..Default::default() };
        let goal_lines = SectionLineNumbers { enabled: true, restart: LineNumberRestart::Page, start: 5, interval: 1, distance: 350 };
        let seed = if LINES {
            let bytes = editor.encode_document(seed, DocumentFormat::Hwpx).unwrap();
            let version = editor.open_document(&bytes).unwrap();
            editor.set_section_line_numbers(version, 1, neighbor_lines).unwrap()
        } else { seed };
        let master_line = "로컬 바탕쪽 문구";
        let replacement = "새 로컬 바탕쪽";
        let seed = if MASTER || MASTER_LINE {
            let first = editor.set_section_master_line(seed, 0, Some(master_line)).unwrap();
            editor.set_section_master_line(first, 1, Some(master_line)).unwrap()
        } else { seed };
        {
            let plan = if DELETE_MASTER { r#"{"steps":[{"command":"delete_master_line","slot":1}]}"# }
                else if MASTER_LINE { r#"{"steps":[{"command":"replace_master_line","slot":1}]}"# }
                else if COLUMNS { r#"{"steps":[{"command":"set_section_columns","slot":1}]}"# }
                else if LINES { r#"{"steps":[{"command":"set_section_line_numbers","slot":1}]}"# }
                else if TABS { r#"{"steps":[{"command":"set_section_tabs","slot":1}]}"# }
                else if MASTER { r#"{"steps":[{"command":"set_master_position","slot":1}]}"# }
                else if BACKGROUND { r#"{"steps":[{"command":"set_section_background","slot":1}]}"# }
                else { r#"{"steps":[{"command":"set_section_page_setup","slot":1}]}"# };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                if LINES && format == DocumentFormat::Hwp { continue; }
                let workspace_name = format!("합성 구역 {ext}");
                let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                    WorkspaceCommand::CreateWorkspace { name: &workspace_name }).unwrap()
                    else { panic!("workspace") };
                let root = scratch.path().join(format!("work-{ext}"));
                std::fs::create_dir(&root).unwrap();
                workspaces.set_work_root(workspace, Some(&root)).unwrap();
                let input = root.join(format!("private-source.{ext}"));
                let from_two = COLUMNS && format == DocumentFormat::Hwpx;
                let before_columns = if from_two { (2, PageLength(1200)) } else { (1, PageLength(0)) };
                let after_columns = if from_two { (1, PageLength(0)) } else { (2, PageLength(1200)) };
                let original_bytes = editor.encode_document(seed, format).unwrap();
                let original_bytes = if from_two {
                    let mut source = jueony_editor_native::open();
                    let version = source.open_document(&original_bytes).unwrap();
                    let version = source.set_section_columns(version, 0, 2, PageLength(1200)).unwrap();
                    let version = if REMAP { source.set_section_columns(version, 1, 2, PageLength(1200)).unwrap() } else { version };
                    source.encode_document(version, format).unwrap()
                } else { original_bytes };
                std::fs::write(&input, &original_bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                let original_version = editor.open_file(input.clone()).unwrap();
                let before_setup = editor.section_page_setup(original_version, 0).unwrap();
                let other_setup = editor.section_page_setup(original_version, 1).unwrap();
                let original_layout = editor.page_layout(original_version, 0..2).unwrap();
                let before_color = editor.section_solid_background(original_version, 0).unwrap();
                let other_color = editor.section_solid_background(original_version, 1).unwrap();
                let after_color = Some([207, 229, 250]);
                let mut after_setup = before_setup;
                after_setup.margins.left = PageLength(before_setup.margins.left.0 + 700);
                after_setup.margins.bottom = PageLength(before_setup.margins.bottom.0 + 300);
                let (fingerprint, first_selection) = {
                    let preview = state.preview.borrow();
                    let fingerprint = preview.view_source().unwrap().1;
                    (fingerprint, preview.capture_view_selection(fingerprint).unwrap())
                };
                let second = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
                let second_selection = jueony_editor_native::view_preferences::StoredBodySelection::capture(
                    fingerprint, second, second, |paragraph| editor.paragraph(original_version, paragraph).ok(),
                ).unwrap();
                let (first_selection, second_selection) = if REMAP {
                    state.preview.borrow_mut().restore_view_selection(fingerprint, second_selection);
                    (second_selection, first_selection)
                } else {
                    (first_selection, second_selection)
                };
                let selected_section = usize::from(REMAP);
                let name = "로컬 전용 정의 이름";
                store.save(workspace, name, "전", "후").unwrap();
                let before_position = MASTER.then(|| editor.section_master_position(original_version, 0).unwrap());
                let other_position = MASTER.then(|| editor.section_master_position(original_version, 1).unwrap());
                let after_position = PageLength(2600);
                let goal_tabs = PageLength(6500);
                let prior_tabs = TABS.then(|| editor.section_default_tab_spacing(original_version, 0).unwrap());
                let neighbor_tabs = TABS.then(|| editor.section_default_tab_spacing(original_version, 1).unwrap());
                let tabs_at = TextPosition { paragraph, byte: "가\t".len() };
                let prior_x = TABS.then(|| editor.caret_rect(original_version, tabs_at).unwrap().x);
                let mut legacy = DocumentMacro::default();
                let prior_lines = LINES.then(|| editor.section_line_numbers(original_version, 0).unwrap());
                if MASTER_LINE {
                    MasterLineProposal::preview_edit(&editor, original_version, 0, format, (!DELETE_MASTER).then(|| replacement.into())).unwrap().approve()
                        .apply(&mut editor, original_version, Some(|recipe: &DocumentMacro| store.insert_recording(workspace, name, recipe)))
                        .unwrap().unwrap();
                } else if COLUMNS {
                    SectionColumnsProposal::preview(&editor, original_version, 0, format).unwrap().approve()
                        .record(&mut editor, original_version, |recipe| store.insert_recording(workspace, name, recipe))
                        .unwrap().unwrap();
                } else if LINES {
                    SectionLineNumbersProposal::preview(&editor, original_version, 0, goal_lines).unwrap().approve()
                        .record(&mut editor, original_version, |recipe| store.insert_recording(workspace, name, recipe))
                        .unwrap().unwrap();
                    use jueony_editor_native::macro_replay::manual_model::{ManualContext, ManualTarget, PreparedManualRequest};
                    let mut scratch_editor = jueony_editor_native::open();
                    let version = scratch_editor.open_document(&original_bytes).unwrap();
                    assert!(PreparedManualRequest::prepare(&store, name, &scratch_editor, ManualContext {
                        workspace, tab: 1, version, format: DocumentFormat::Hwp, target: ManualTarget::SectionLineNumbers(0),
                    }).is_err());
                } else if TABS {
                    legacy.add_replacement("old", "new").unwrap();
                    store.save_recording(workspace, "legacy", &legacy).unwrap();
                    SectionTabsProposal::preview(&editor, original_version, 0, goal_tabs).unwrap().approve()
                        .record(&mut editor, original_version, |recipe| store.insert_recording(workspace, name, recipe))
                        .unwrap().unwrap();
                    assert_eq!(store.load_recording(workspace, "legacy").unwrap(), Some(legacy.clone()));
                } else if MASTER {
                    MasterPositionProposal::preview(&editor, original_version, 0, after_position).unwrap().approve()
                        .apply_with_recording(&mut editor, original_version, |recipe| store.insert_recording(workspace, name, recipe))
                        .unwrap().unwrap();

                    use jueony_editor_native::macro_replay::manual_model::{ManualContext, ManualTarget, PreparedManualRequest};
                    let mut source = jueony_editor_native::open();
                    let version = source.open_document(&original_bytes).unwrap();
                    let target = ManualTarget::MasterPosition(TextPosition { paragraph, byte: 0 });
                    let context = ManualContext { workspace, tab: 1, version, format, target };
                    let approval = PreparedManualRequest::prepare(&store, name, &source, context.clone()).unwrap().approve_transmission();
                    let wrong = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
                    assert!(approval.wire_plan(&store, &source, &ManualContext { format: wrong, ..context }).is_err());
                } else if BACKGROUND {
                    SectionBackgroundProposal::preview(&editor, original_version, 0, after_color).unwrap().approve()
                        .record(&mut editor, original_version, |recipe| store.insert_recording(workspace, name, recipe))
                        .unwrap().unwrap();

                    use jueony_editor_native::macro_replay::manual_model::{ManualContext, ManualTarget, PreparedManualRequest};
                    let mut complex = jueony_editor_native::open();
                    let version = complex.open_document(&original_bytes).unwrap();
                    let gradient = jueony_editor_native::PageGradient { start: [10, 20, 30], end: [80, 90, 100], angle: 45 };
                    let version = complex.set_section_page_gradient(version, 0, None, gradient).unwrap();
                    assert!(complex.section_solid_background(version, 0).is_err());
                    assert!(PreparedManualRequest::prepare(&store, name, &complex, ManualContext {
                        workspace, tab: 1, version, format, target: ManualTarget::SectionBackground(0),
                    }).is_err());
                } else {
                    SectionPageSetupProposal::preview(&editor, original_version, 0, after_setup).unwrap().approve()
                        .record(&mut editor, original_version, |recipe| store.insert_recording(workspace, name, recipe))
                        .unwrap().unwrap();
                }
                let revision = || state.preview.borrow().current_page_setup().unwrap().0;
                let active_tab = state.active_document_tab();
                let records = macro_path.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
                let initial_records = std::fs::read(&records).unwrap();
                assert_eq!(state.preview.borrow().current_page_setup().unwrap().1, selected_section);
                let saved_name = "별도 업무 기록";
                store.save(workspace, saved_name, "전", "후").unwrap();
                let publish_gate = macro_path.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
                let held = std::rc::Rc::new(RefCell::new(None));
                if REMAP {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    let before = revision();
                    for steps in [
                        VecDeque::from([("저장된 반복 치환", 658)]),
                        VecDeque::from([("저장된 반복 치환", 1690), ("다른 구역에 단 기록 적용 확인", IDCANCEL.0 as usize)]),
                    ] {
                        OPENAI_WIRE.set(Some(port));
                        run_macro_steps(&window, steps, None, true);
                        assert_eq!(OPENAI_WIRE.take(), Some(port));
                        assert!(!state.model_session.has_request());
                        assert_eq!(revision(), before);
                    }
                    state.preview.borrow_mut().restore_view_selection(fingerprint, second_selection);
                    let same_section = revision();
                    OPENAI_WIRE.set(Some(port));
                    run_macro_steps(&window, VecDeque::from([("저장된 반복 치환", 1690)]), None, true);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(!state.model_session.has_request());
                    assert_eq!(revision(), same_section);
                    state.preview.borrow_mut().restore_view_selection(fingerprint, first_selection);
                    assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                }
                for case in ["decline-send", "decline-edit", "wrong-plan", "late-selection", "late-revision", "late-section", "late-tab", "late-workspace", "late-recipe", "late-source", "late-lock", "composing", "publish-failure", "apply-without-save", "apply"] {
                    if REMAP && case == "publish-failure" { continue; }
                    if case == "late-selection" && !(MASTER || COLUMNS || MASTER_LINE)
                        || case == "late-revision" && !(TABS || LINES || COLUMNS || MASTER_LINE)
                    {
                        continue;
                    }
                    let before = revision();
                    set_macro_test_input(Some(saved_name));
                    let launch = || {
                        let steps = if REMAP {
                            VecDeque::from([("저장된 반복 치환", 1690), ("다른 구역에 단 기록 적용 확인", IDOK.0 as usize)])
                        } else if case == "apply-without-save" {
                            VecDeque::from([("저장된 반복 치환", 658)])
                        } else {
                            VecDeque::from([("저장된 반복 치환", 666), ("AI 재생 기록 저장 대상", IDOK.0 as usize)])
                        };
                        run_macro_steps(&window, steps, None, true);
                    };
                    EDIT_ACCEPT.set(case != "decline-edit");
                    EDIT_REVIEWS.set(0);
                    let timer = unsafe { SetTimer(Some(owner), 6093, 20, Some(answer_edit)) };
                    assert_ne!(timer, 0);
                    if case == "decline-send" {
                        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                        listener.set_nonblocking(true).unwrap();
                        let port = listener.local_addr().unwrap().port();
                        OPENAI_WIRE.set(Some(port));
                        decline_network_review(owner, provider, model, launch);
                        assert_eq!(OPENAI_WIRE.take(), Some(port));
                        assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                    } else {
                        let response = if case == "wrong-plan" && DELETE_MASTER {
                            plan.replace("delete_master_line", "replace_master_line")
                        } else if case == "wrong-plan" && MASTER_LINE {
                            plan.replace("\"slot\":1", "\"slot\":1,\"text\":\"model injected\"")
                        } else if case == "wrong-plan" && COLUMNS {
                            plan.replace("\"slot\":1", "\"slot\":1,\"count\":2")
                        } else if case == "wrong-plan" {
                            plan.replace("\"slot\":1", "\"slot\":2")
                        } else {
                            plan.into()
                        };
                        let response = json!({"status":"completed","output":[{"type":"message","role":"assistant","status":"completed",
                            "content":[{"type":"output_text","text":response}]}]});
                        let (release, gate) = mpsc::channel();
                        let (port, observed, server) = openai_server_with_statuses(
                            vec![("200 OK", response.to_string().into_bytes())], false, Some(gate));
                        OPENAI_WIRE.set(Some(port));
                        with_review_driver(owner, provider, Some(model), None, None, launch);
                        let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                        assert_eq!(request["input"], plan);
                        assert_eq!(request["store"], false);
                        assert!(!request.to_string().contains(name));
                        assert!(!request.to_string().contains(saved_name));
                        assert!(!request.to_string().contains(original));
                        assert!(!request.to_string().contains(master_line));
                        assert!(!request.to_string().contains(replacement));

                        assert!(!request.to_string().contains("private-source"));
                        release.send(()).unwrap();
                        server.join().unwrap();
                        wait_for_worker(state);
                        if case == "publish-failure" {
                            let held = std::rc::Rc::clone(&held);
                            let path = publish_gate.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                use std::os::windows::fs::OpenOptionsExt;
                                *held.borrow_mut() = Some(std::fs::OpenOptions::new().write(true)
                                    .create(true).truncate(false).share_mode(0).open(path).unwrap());
                            })));
                        }
                        if MASTER_LINE && case == "decline-edit" {
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                use windows::Win32::UI::WindowsAndMessaging::GetDlgItemTextW;
                                let dialog = owned_popup(owner).unwrap();
                                let result = if DELETE_MASTER { "직접 설정한 바탕쪽 삭제" } else { replacement };
                                for (id, expected) in [(108, master_line), (109, result)] {
                                    let mut text = [0; 1024];
                                    let len = unsafe { GetDlgItemTextW(dialog, id, &mut text) } as usize;
                                    let text = String::from_utf16_lossy(&text[..len]);
                                    assert!(text.contains(expected));
                                    assert!(text.contains("구역 1") && text.contains("1200, 3000")
                                        && text.contains("10.00 pt") && text.contains("#000000"));
                                    assert!(text.contains(if format == DocumentFormat::Hwp { "HWP ·" } else { "HWPX ·" }));
                                    if id == 108 { assert!(text.contains("private-source")); }
                                }
                            })));
                        }
                        if REMAP && case == "decline-edit" {
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                use windows::Win32::UI::WindowsAndMessaging::GetDlgItemTextW;
                                let popup = owned_popup(owner).unwrap();
                                let mut text = [0; 1024];
                                let length = unsafe { GetDlgItemTextW(popup, 108, &mut text) } as usize;
                                let before = String::from_utf16_lossy(&text[..length]);
                                assert!(before.contains("기록된 구역 1") && before.contains("현재 선택한 구역 2"));
                                assert!(before.contains("private-source"));
                            })));
                        }
                        let composition = (case == "composing").then(|| {
                            let service = std::rc::Rc::new(state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap());
                            let during_approval = service.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || assert!(during_approval.start().unwrap()))));
                            service
                        });
                        if case == "late-source" {
                            let source = input.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                let moved = source.with_extension("original");
                                std::fs::rename(&source, &moved).unwrap();
                                std::fs::copy(moved, source).unwrap();
                            })));
                        }
                        let set_protection = move |profile: &Path, locked| {
                            use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceMutations};
                            let policies = WorkspaceStore::open(profile).unwrap();
                            let root = policies.state().workspace(workspace).unwrap().work_root().unwrap();
                            WorkspaceMutations::for_workspace(root, profile, workspace).unwrap()
                                .protect_directory(&FolderRelativePath::root(), locked).unwrap();
                        };
                        if case == "late-selection" {
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                                let mut preview = state.preview.borrow_mut();
                                preview.move_horizontal(Direction::Right, false);
                                assert!(preview.text_snapshot().unwrap().caret > 0);
                            })));
                        }
                        if case == "late-section" {
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                                let mut preview = state.preview.borrow_mut();
                                preview.restore_view_selection(fingerprint, second_selection);
                                assert_eq!(preview.current_page_setup().unwrap().1, 1 - selected_section);
                            })));
                        }
                        if case == "late-revision" {
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                                let mut preview = state.preview.borrow_mut();
                                if MASTER_LINE {
                                    let (at, _) = preview.current_master_line().unwrap();
                                    preview.apply_master_line(at, Some("별도 늦은 바탕쪽")).unwrap();
                                } else if COLUMNS {
                                    preview.apply_section_columns(after_columns.0, after_columns.1);
                                } else if LINES {
                                    let captured = preview.current_section_line_numbers().unwrap();
                                    let settings = SectionLineNumbers { start: 7, ..goal_lines };
                                    assert!(preview.apply_section_line_numbers(captured, settings).unwrap());
                                } else {
                                    let captured = preview.current_section_tabs().unwrap();
                                    preview.apply_section_tabs(captured, PageLength(5500)).unwrap();
                                }
                            })));
                        }
                        if case == "late-tab" {
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                                state.change_tab_during_test_prompt(owner);
                            })));
                        }
                        if case == "late-workspace" {
                            let profile = workspace_path.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || {
                                WorkspaceStore::open(&profile).unwrap().apply(
                                    WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
                            })));
                        }
                        if case == "late-recipe" {
                            let mut other = DocumentMacro::default();
                            other.add_replacement("전", "교체").unwrap();
                            let mut snapshot: Value = serde_json::from_slice(&initial_records).unwrap();
                            snapshot["definitions"].as_array_mut().unwrap().iter_mut()
                                .find(|entry| entry["name"] == name).unwrap()["recipe"] = serde_json::to_value(other).unwrap();
                            let records = records.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || std::fs::write(records, snapshot.to_string()).unwrap())));
                        }
                        if case == "late-lock" {
                            let profile = workspace_path.clone();
                            BEFORE_EDIT_ACCEPT.set(Some(Box::new(move || set_protection(&profile, true))));
                        }
                        let id = state.model_session.test_worker().unwrap().id;
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                        if case == "late-lock" {
                            set_protection(&workspace_path, false);
                        }
                        if matches!(case, "late-section" | "late-selection") {
                            let mut preview = state.preview.borrow_mut();
                            preview.restore_view_selection(fingerprint, first_selection);
                            assert_eq!(preview.current_page_setup().unwrap().1, selected_section);
                        }
                        if case == "late-tab" {
                            assert_ne!(state.active_document_tab(), active_tab);
                            state.cycle_document_tab(owner, true);
                            assert_eq!(state.active_document_tab(), active_tab);
                        }
                        if case == "late-workspace" {
                            workspaces = WorkspaceStore::open(&workspace_path).unwrap();
                            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                        }
                        if case == "late-recipe" {
                            assert_ne!(std::fs::read(&records).unwrap(), initial_records);
                            std::fs::write(&records, &initial_records).unwrap();
                        }
                        if let Some(composition) = composition {
                            assert!(state.tsf_is_composing());
                            composition.end().unwrap();
                        }
                        if case == "late-source" {
                            std::fs::remove_file(&input).unwrap();
                            std::fs::rename(input.with_extension("original"), &input).unwrap();
                        }
                        if case == "publish-failure" {
                            assert!(held.borrow_mut().take().is_some());
                        }
                    }
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert!(!state.model_session.has_request(), "{ext}/{case}");
                    assert_eq!(EDIT_REVIEWS.get(), usize::from(!matches!(case, "decline-send" | "wrong-plan")), "{ext}/{case}");
                    assert_eq!(revision().revision, before.revision + u64::from(matches!(case, "apply" | "apply-without-save" | "late-revision")), "{ext}/{case}");
                    assert_eq!(std::fs::read(&input).unwrap(), original_bytes);
                    if case == "late-revision" {
                        let preview = state.preview.borrow();
                        if MASTER_LINE {
                            assert_eq!(preview.current_master_line().unwrap().1.as_deref(), Some("별도 늦은 바탕쪽"));
                        } else if COLUMNS {
                            assert_eq!(preview.section_columns_at(preview.body_insertion().unwrap()), Ok(after_columns));
                        } else if LINES {
                            assert_eq!(preview.current_section_line_numbers().unwrap().2.start, 7);
                        } else {
                            assert_eq!(preview.current_section_tabs().unwrap().2, PageLength(5500));
                        }
                    }
                    if matches!(case, "apply-without-save" | "late-revision") { menu(owner, MenuCommand::Undo); }
                    assert_eq!(state.preview.borrow().current_page_setup().unwrap().1, selected_section);
                    assert_eq!(store.load_recording(workspace, saved_name).unwrap().is_some(), !REMAP && case == "apply");
                    if (COLUMNS || MASTER_LINE) && case != "apply" {
                        assert_eq!(std::fs::read(&records).unwrap(), initial_records);
                    }
                }

                if REMAP {
                    assert_eq!(std::fs::read(&records).unwrap(), initial_records);
                } else {
                    assert_eq!(store.load_recording(workspace, saved_name).unwrap(), store.load_recording(workspace, name).unwrap());
                }
                let saved = scratch.path().join(format!("approved.{ext}"));
                state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                eprintln!("{ext}: synthetic source {} bytes, saved copy {} bytes", original_bytes.len(), std::fs::metadata(&saved).unwrap().len());
                let saved_version = editor.open_file(saved).unwrap();
                if BACKGROUND {
                    assert_eq!(editor.section_solid_background(saved_version, 0), Ok(after_color));
                    assert_eq!(editor.section_solid_background(saved_version, 1), Ok(other_color));
                }
                assert_eq!(editor.section_page_setup(saved_version, 0), Ok(if BACKGROUND || MASTER || TABS || LINES || COLUMNS || MASTER_LINE { before_setup } else { after_setup }));
                let reopened = editor.page_layout(saved_version, 0..2).unwrap();
                assert_eq!(reopened.total_pages, original_layout.total_pages);
                assert_eq!(reopened.pages[1 - selected_section], original_layout.pages[1 - selected_section]);
                if MASTER_LINE {
                    assert_eq!(editor.section_master_line(saved_version, 0).unwrap().as_deref(), (!DELETE_MASTER).then_some(replacement));
                    assert_eq!(editor.section_master_line(saved_version, 1).unwrap().as_deref(), Some(master_line));
                    let old = original_layout.pages[0].text.iter().find(|run| run.text == master_line).unwrap();
                    if DELETE_MASTER {
                        let mut expected = original_layout.pages[0].clone();
                        expected.text.retain(|run| run != old);
                        assert_eq!(reopened.pages[0], expected);
                    } else {
                        let new = reopened.pages[0].text.iter().find(|run| run.text == replacement).unwrap();
                        assert_eq!((old.bounds.x, old.baseline_y, old.font_size, old.font_weight),
                            (new.bounds.x, new.baseline_y, new.font_size, new.font_weight));
                    }
                }
                if COLUMNS {
                    assert_eq!(editor.section_columns(saved_version, selected_section), Ok(after_columns));
                    assert_eq!(editor.section_columns(saved_version, 1 - selected_section), Ok(if REMAP { before_columns } else { (1, PageLength(0)) }));
                    assert_ne!(reopened.pages[selected_section].text, original_layout.pages[selected_section].text);
                }
                if LINES {
                    assert_eq!(editor.section_line_numbers(saved_version, 0), Ok(goal_lines));
                    assert_eq!(editor.section_line_numbers(saved_version, 1), Ok(neighbor_lines));
                    assert!(reopened.pages[0].text.iter().any(|run| run.text == "5"));
                    let body: Vec<_> = reopened.pages[0].text.iter().filter(|run| run.text != "5").collect();
                    assert_eq!(body, original_layout.pages[0].text.iter().collect::<Vec<_>>());
                }
                if MASTER {
                    assert_eq!(editor.section_master_position(saved_version, 0), Ok(after_position));
                    assert_eq!(editor.section_master_position(saved_version, 1), Ok(other_position.unwrap()));
                    assert_eq!(editor.section_master_line(saved_version, 0).unwrap().as_deref(), Some(master_line));
                    assert_eq!(editor.section_master_line(saved_version, 1).unwrap().as_deref(), Some(master_line));
                    let original_runs = &original_layout.pages[0].text;
                    let saved_runs = &reopened.pages[0].text;
                    for (old, new) in original_runs.iter().zip(saved_runs) {
                        let mut expected = old.clone();
                        if old.text == master_line {
                            assert_ne!(old.bounds.x, new.bounds.x);
                            expected.bounds.x = new.bounds.x;
                        }
                        assert_eq!(&expected, new);
                    }
                    assert_eq!(original_runs.len(), saved_runs.len());
                    assert!(original_runs.iter().any(|run| run.text == master_line));
                }
                assert_eq!(editor.section_page_setup(saved_version, 1), Ok(other_setup));
                assert_eq!(editor.paragraph(saved_version, paragraph), Ok(original));
                assert_eq!(editor.paragraph(saved_version, Paragraph { section: 1, index: 0 }), Ok(other));
                if TABS {
                    let delta = (f64::from(goal_tabs.0) - f64::from(prior_tabs.unwrap().0)) * 96.0 / 7200.0;
                    let tab_end = |layout: &jueony_editor_native::PageLayout| {
                        let run = layout.pages[0].text.iter().find(|run| run.text.ends_with('탭')).unwrap();
                        run.bounds.x + run.bounds.width
                    };
                    assert!((editor.caret_rect(saved_version, tabs_at).unwrap().x - prior_x.unwrap() - delta).abs() < 0.2);
                    assert!((tab_end(&reopened) - tab_end(&original_layout) - delta).abs() < 0.2);
                    assert_eq!(editor.section_default_tab_spacing(saved_version, 0), Ok(goal_tabs));
                    assert_eq!(editor.section_default_tab_spacing(saved_version, 1), Ok(neighbor_tabs.unwrap()));
                    assert_eq!(store.load_recording(workspace, "legacy").unwrap(), Some(legacy.clone()));
                } else {
                    assert_eq!(editor.paragraph_alignment(saved_version, paragraph), Ok(ParagraphAlignment::Center));
                }
                menu(owner, MenuCommand::Undo);
                let undone = revision();
                assert_eq!(state.preview.borrow().current_page_setup().unwrap().2, before_setup);
                if MASTER_LINE {
                    assert_eq!(state.preview.borrow().current_master_line().unwrap().1.as_deref(), Some(master_line));
                }
                if COLUMNS {
                    let preview = state.preview.borrow();
                    assert_eq!(preview.section_columns_at(preview.body_insertion().unwrap()), Ok(before_columns));
                }
                if LINES {
                    assert_eq!(state.preview.borrow().current_section_line_numbers().unwrap().2, prior_lines.unwrap());
                }
                if TABS {
                    assert_eq!(state.preview.borrow().current_section_tabs().unwrap().2, prior_tabs.unwrap());
                }
                if MASTER {
                    assert_eq!(state.preview.borrow().current_master_position().unwrap().1, before_position.unwrap());
                }
                if BACKGROUND {
                    assert_eq!(state.preview.borrow().current_solid_background(None).unwrap().1, before_color);
                }
                menu(owner, MenuCommand::Undo);
                assert_eq!(revision(), undone);
                if DELETE_MASTER && format == DocumentFormat::Hwpx {
                    let inherited = crate::window::window_form_copy_test::inherited_even_master_fixture(&original_bytes, master_line);
                    let version = editor.open_document(&inherited).unwrap();
                    let page = editor.page_layout(version, 1..2).unwrap().pages.remove(0);
                    assert!(page.text.iter().any(|run| run.text == master_line));
                    assert!(!page.text.iter().any(|run| run.text == "홀수 전용"));
                    let path = root.join("inherited-even.hwpx");
                    std::fs::write(&path, &inherited).unwrap();
                    assert!(state.create_document_tab(owner, Some(path.clone())));
                    let before = revision();
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    run_macro_steps(&window, VecDeque::from([("저장된 반복 치환", 658)]), None, true);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                    assert!(!state.model_session.has_request());
                    assert_eq!(revision(), before);
                    assert_eq!(std::fs::read(path).unwrap(), inherited);
                }
                set_macro_test_input(None);
            }
        }
        set_institutional_policy_fixture(None);
    });
}
