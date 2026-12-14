//! G132 agent window: menu 1969 merges the two selected cells of one nested row and menu 1980
//! splits the nested merged cell back. Each edit is confirmed locally, proven on a copy, and
//! confirmed by the model at slot 0 over the OpenAI loopback. One decline and one approval per
//! menu, the edit checked on a saved copy, and one Undo, in HWP and HWPX.

use super::*;
use jueony_editor_native::model_runtime::{OPENAI_BOOKMARK_MODEL as MODEL, OpenAiResponses};
use jueony_editor_native::{DocumentFormat, TableSpanEdit, workspaces::{WorkspaceChange, WorkspaceCommand}};
use serde_json::{Value, json};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_F5, VK_RIGHT};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, IDYES, WM_LBUTTONDOWN, WM_LBUTTONUP};

const SOURCE: &[u8] = include_bytes!("../tests/fixtures/g132-nested-span.hwpx");
const MERGE: TableSpanEdit = TableSpanEdit::Merge { start: (0, 0), end: (0, 1) };
const SPLIT: TableSpanEdit = TableSpanEdit::Split { cell: (0, 0) };

thread_local! {
    static CONFIRM_SHOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Accepts the local confirmation of the selected nested cells.
unsafe extern "system" fn confirm_nested_span(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 60];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if String::from_utf16_lossy(&title[..len]) != "중첩 표 셀 병합·나누기 확인" { return; }
    CONFIRM_SHOWN.set(true);
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDYES.0 as usize)), None);
    }
}

#[test]
fn g132_agent_window_nested_merge_and_split_menus_review_decline_apply_and_undo_in_both_formats() {
    window_tabs_test::on_worker_desktop(
        "g132_agent_window_nested_merge_and_split_menus_review_decline_apply_and_undo_in_both_formats", || run_nested_span());
}

fn run_nested_span() {
    use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
    let scratch = tempfile::tempdir().unwrap();
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
    let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
        WorkspaceCommand::CreateWorkspace { name: "중첩 표 업무".into() }).unwrap() else { panic!("synthetic workspace") };
    workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    let (fallback, _) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
    set_institutional_policy_fixture(None);
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "G132 agent window steps".to_owned());
    state.load_view_profile(profile);
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOW); }
    window.draw_initial_frame().unwrap();
    let provider = ProviderId::OpenAiResponses;
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    assert_eq!(MenuCommand::ModelNestedSpanMerge as u32, 1969);
    assert_eq!(MenuCommand::ModelNestedSpanSplit as u32, 1980);
    let stamp = || state.preview.borrow().page_with_version().unwrap().0;
    let encoded = |format| {
        let preview = state.preview.borrow();
        preview.reference_editor().encode_document(preview.document_version(), format).unwrap()
    };
    // Clicks the middle of the painted "왼쪽" run, which lies in the nested cell (0, 0).
    let click = || {
        let (width, height) = state.document_viewport(owner).unwrap();
        let point = {
            let preview = state.preview.borrow();
            let rect = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
            let view = state.view.get().page(width, height, preview.sheet());
            let pixels = f64::from(dpi(owner)) / 96.0;
            let x = (f64::from(view.left) + (rect.x + rect.width / 2.0) * f64::from(view.zoom)) * pixels
                + f64::from(state.document_client_left(owner));
            let y = (f64::from(view.top) + (rect.y + rect.height / 2.0) * f64::from(view.zoom)) * pixels;
            LPARAM(((y.round() as isize + state.tab_height.get() as isize) << 16) | x.round() as isize)
        };
        unsafe {
            SendMessageW(owner, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
            SendMessageW(owner, WM_LBUTTONUP, None, Some(point));
        }
    };
    let mut reader = jueony_editor_native::open();
    let seed = reader.open_document(SOURCE).unwrap();
    // The nested table path, as the boundary tests hit it.
    let path = {
        let page = reader.page_layout(seed, 0..1).unwrap();
        let mark = page.pages[0].text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
        let (path, _, _) = reader.cell_view_resolver(seed).unwrap()
            .hit(0, mark.x + mark.width / 2.0, mark.y + mark.height / 2.0).unwrap();
        assert_eq!(path.owners().len(), 1);
        path
    };
    // Both sources are encoded before the reader opens anything else: the flat table for the
    // merge and the same table with its first row merged for the split.
    let formats = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
    let flat = formats.map(|(format, _)| reader.encode_document(seed, format).unwrap());
    let merged_seed = reader.edit_nested_table_span(seed, &path, MERGE).unwrap();
    let merged = formats.map(|(format, _)| reader.encode_document(merged_seed, format).unwrap());
    for (index, (format, extension)) in formats.into_iter().enumerate() {
        for (split, edit, command) in [
            (false, MERGE, MenuCommand::ModelNestedSpanMerge),
            (true, SPLIT, MenuCommand::ModelNestedSpanSplit),
        ] {
            let input = if split { merged[index].clone() } else { flat[index].clone() };
            let (prompt, tool, _) = OpenAiResponses::nested_span_wire(split);
            for case in ["decline", "apply"] {
                let label = format!("{extension}/{}/{case}", if split { "split" } else { "merge" });
                let name = format!("g132-{}-{case}.{extension}", if split { "split" } else { "merge" });
                let file = scratch.path().join(&name);
                std::fs::write(&file, &input).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                click();
                if !split {
                    // F5 starts a cell block and Right extends it over the two cells of the row.
                    for key in [VK_F5, VK_RIGHT] {
                        window_tabs_test::shortcut(state, owner, key.0, false, false);
                    }
                    assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 2, "{label}: two selected cells");
                }
                let before = stamp();
                let before_bytes = encoded(format);

                let reply = json!({"status":"completed","output":[{"type":"function_call","status":"completed",
                    "call_id":"call_span","name":tool,"arguments":json!({"slot":0}).to_string()}]});
                let (port, wire, server) = openai_server(reply.to_string().into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                CONFIRM_SHOWN.set(false);
                assert_ne!(unsafe { SetTimer(Some(owner), 1969, 20, Some(confirm_nested_span)) }, 0);
                with_review_driver(owner, provider, Some(MODEL), None, None, || menu(owner, command));
                let _ = unsafe { KillTimer(Some(owner), 1969) };
                window_tabs_test::fail_on_modal_hook_failure();
                assert!(CONFIRM_SHOWN.get(), "{label}: the local confirmation");
                assert!(state.model_session.has_request(), "{label}: {:?}", state.preview.borrow().notice());
                let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert_eq!(sent["input"], prompt, "{label}");
                assert_eq!(sent["tools"][0]["name"], tool);
                assert_eq!(sent["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false,
                }));
                let wire_text = sent.to_string();
                for local in ["왼쪽", "오른쪽", "중첩 표 업무", name.as_str()] {
                    assert!(!wire_text.contains(local), "{label}: {local} was sent");
                }
                server.join().unwrap();
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;

                // The review names the nested cells; nothing changes before the apply.
                let approve = case == "apply";
                REVIEW_ACTION.set(Some((approve, Instant::now() + Duration::from_secs(5))));
                assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), 127); }
                window_tabs_test::fail_on_modal_hook_failure();
                assert!(REVIEW_ACTION.take().is_none(), "{label}: the review opened: {:?}", state.preview.borrow().notice());
                let [_, old, new] = OBSERVED.take().unwrap();
                assert!(old.contains("부모 셀"), "{label}: {old}");
                assert!(new.contains(if split { "기존 격자로 분할" } else { "병합 셀 1개" }), "{label}: {new}");
                assert_eq!(stamp(), before, "{label}: approval is separate from the model response");
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, approve, "{label}");
                if queued {
                    unsafe { DispatchMessageW(&message); }
                }
                if !approve {
                    assert_eq!(stamp(), before, "{label}: the declined review changes nothing");
                    assert!(encoded(format) == before_bytes, "{label}");
                    assert_eq!(std::fs::read(&file).unwrap(), input, "{label}: the source file");
                    println!("{label}: verified");
                    continue;
                }

                // One revision; the saved copy keeps the edit, which cannot be made twice.
                assert_eq!(stamp().revision, before.revision + 1, "{label}: {:?}", state.preview.borrow().notice());
                let live_layout = state.preview.borrow().page().unwrap().clone();
                // One output per edit: a new file save refuses an existing target.
                let output = scratch.path().join(format!("g132-{}-applied.{extension}", if split { "split" } else { "merge" }));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let saved = reader.open_file(output).unwrap();
                let saved_layout = reader.page_layout(saved, 0..1).unwrap();
                assert_eq!(saved_layout.total_pages, 1, "{label}");
                assert_eq!(saved_layout.pages[0], live_layout, "{label}: the reopened page");
                assert!(!reader.can_edit_nested_table_span(saved, &path, edit), "{label}: the same edit again");
                let reverse = if split { MERGE } else { SPLIT };
                assert!(reader.can_edit_nested_table_span(saved, &path, reverse), "{label}: the reverse edit");
                for kept in ["왼쪽", "오른쪽", "다음본문", "별도이웃표"] {
                    assert_eq!(saved_layout.pages[0].text.iter().filter(|run| run.text == kept).count(), 1, "{label}: {kept}");
                }

                // One Undo restores the original encoding.
                menu(owner, MenuCommand::Undo);
                assert!(encoded(format) == before_bytes, "{label}: one Undo");
                assert_eq!(std::fs::read(&file).unwrap(), input, "{label}: the source file");
                println!("{label}: verified");
            }
        }
    }
    FIXTURE.take();
}
