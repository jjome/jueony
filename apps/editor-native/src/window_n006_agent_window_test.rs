//! N006 agent window: menu 1968 takes the replacement of the clicked nested cell line on this
//! device, proves it on a copy, and the model confirms slot 0 over the OpenAI loopback. One
//! decline and one approval, the line checked on a saved copy, and one Undo, in HWP and HWPX.

use super::*;
use jueony_editor_native::model_runtime::{OPENAI_BOOKMARK_MODEL as MODEL, OpenAiResponses};
use jueony_editor_native::{DocumentFormat, workspaces::{WorkspaceChange, WorkspaceCommand}};
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowTextW, IDOK, SetWindowTextW, WM_LBUTTONDOWN, WM_LBUTTONUP};

/// The nested table of the G132 and N006 word tests; "왼쪽" is one cell one table deep.
const SOURCE: &[u8] = include_bytes!("../tests/fixtures/g132-nested-span.hwpx");
const REPLACEMENT: &str = "가쪽";

thread_local! {
    static LINE_SHOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Types the replacement into the nested cell line dialog and confirms it.
unsafe extern "system" fn enter_line(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 80];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if String::from_utf16_lossy(&title[..len]) != "AI 중첩 셀 한 줄 바꾸기" { return; }
    let Ok(input) = (unsafe { FindWindowExW(Some(dialog), None, w!("Edit"), PCWSTR::null()) }) else { return };
    LINE_SHOWN.set(true);
    let text: Vec<_> = REPLACEMENT.encode_utf16().chain([0]).collect();
    unsafe {
        SetWindowTextW(input, PCWSTR(text.as_ptr())).unwrap();
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

#[test]
fn n006_agent_window_nested_cell_line_menu_reviews_declines_applies_and_undoes_in_both_formats() {
    window_tabs_test::on_worker_desktop(
        "n006_agent_window_nested_cell_line_menu_reviews_declines_applies_and_undoes_in_both_formats", || run_nested_cell_line());
}

fn run_nested_cell_line() {
    use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
    let scratch = tempfile::tempdir().unwrap();
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
    let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
        WorkspaceCommand::CreateWorkspace { name: "중첩 셀 업무".into() }).unwrap() else { panic!("synthetic workspace") };
    workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    let (fallback, _) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
    set_institutional_policy_fixture(None);
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "N006 agent window steps".to_owned());
    state.load_view_profile(profile);
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOW); }
    window.draw_initial_frame().unwrap();
    let provider = ProviderId::OpenAiResponses;
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    assert_eq!(MenuCommand::ModelNestedCellText as u32, 1968);
    let stamp = || state.preview.borrow().page_with_version().unwrap().0;
    let encoded = |format| {
        let preview = state.preview.borrow();
        preview.reference_editor().encode_document(preview.document_version(), format).unwrap()
    };
    // Clicks the middle of the painted "왼쪽" run, as a user selects the nested cell.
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
    let address = {
        let found = reader.find_nested_cell_text(seed, "왼쪽").unwrap().matches;
        let [found] = found.as_slice() else { panic!("expected one nested \"왼쪽\" cell, got {}", found.len()) };
        found.address().clone()
    };
    assert_eq!(address.path.len(), 2, "the cell is one table deep");
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let input = reader.encode_document(seed, format).unwrap();
        for case in ["decline", "apply"] {
            let label = format!("{extension}/{case}");
            let name = format!("n006-cell-{case}.{extension}");
            let path = scratch.path().join(&name);
            std::fs::write(&path, &input).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            click();
            let before = stamp();
            let before_bytes = encoded(format);

            // The replacement is typed locally; only the fixed prompt and slot tool are sent.
            let reply = json!({"status":"completed","output":[{"type":"function_call","status":"completed",
                "call_id":"call_cell","name":"replace_nested_cell_text","arguments":json!({"slot":0}).to_string()}]});
            let (port, wire, server) = openai_server(reply.to_string().into_bytes(), false);
            OPENAI_WIRE.set(Some(port));
            LINE_SHOWN.set(false);
            with_review_driver(owner, provider, Some(MODEL), None, None, || {
                assert_ne!(unsafe { SetTimer(Some(owner), 1968, 20, Some(enter_line)) }, 0);
                menu(owner, MenuCommand::ModelNestedCellText);
                let _ = unsafe { KillTimer(Some(owner), 1968) };
            });
            window_tabs_test::fail_on_modal_hook_failure();
            assert!(LINE_SHOWN.get(), "{label}: the replacement dialog");
            assert!(state.model_session.has_request(), "{label}: {:?}", state.preview.borrow().notice());
            let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            assert_eq!(sent["input"], OpenAiResponses::NESTED_CELL_TEXT_PROMPT, "{label}");
            assert_eq!(sent["parallel_tool_calls"], false);
            assert_eq!(sent["tools"][0]["name"], "replace_nested_cell_text");
            assert_eq!(sent["tools"][0]["parameters"], json!({
                "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                "required":["slot"],"additionalProperties":false,
            }));
            let wire_text = sent.to_string();
            for local in ["왼쪽", REPLACEMENT, "오른쪽", "중첩 셀 업무", name.as_str()] {
                assert!(!wire_text.contains(local), "{label}: {local} was sent");
            }
            server.join().unwrap();
            wait_for_worker(state);
            let worker = state.model_session.test_worker().unwrap().id;

            // The review names the nested cell and both lines; nothing changes before the apply.
            let approve = case == "apply";
            REVIEW_ACTION.set(Some((approve, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), 127); }
            window_tabs_test::fail_on_modal_hook_failure();
            assert!(REVIEW_ACTION.take().is_none(), "{label}: the review opened: {:?}", state.preview.borrow().notice());
            let [_, old, new] = OBSERVED.take().unwrap();
            assert!(old.contains("중첩 깊이 1") && old.contains("왼쪽"), "{label}: {old}");
            assert!(new.contains(REPLACEMENT), "{label}: {new}");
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
                assert_eq!(std::fs::read(&path).unwrap(), input, "{label}: the source file");
                println!("{label}: verified");
                continue;
            }

            // One revision: only the selected nested cell changes.
            assert_eq!(stamp().revision, before.revision + 1, "{label}: {:?}", state.preview.borrow().notice());
            let output = scratch.path().join(format!("n006-applied.{extension}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = reader.open_file(output).unwrap();
            assert_eq!(reader.nested_cell_text(saved, &address), Ok(REPLACEMENT), "{label}");
            let page = &reader.page_layout(saved, 0..1).unwrap().pages[0];
            for kept in ["오른쪽", "다음본문", "별도이웃표"] {
                assert_eq!(page.text.iter().filter(|run| run.text == kept).count(), 1, "{label}: {kept}");
            }
            assert!(!page.text.iter().any(|run| run.text == "왼쪽"), "{label}");

            // One Undo restores the original encoding.
            menu(owner, MenuCommand::Undo);
            assert!(encoded(format) == before_bytes, "{label}: one Undo");
            assert_eq!(std::fs::read(&path).unwrap(), input, "{label}: the source file");
            println!("{label}: verified");
        }
    }
    FIXTURE.take();
}
