//! G047·G048·G049 Agent window tests. Each AI menu command of the HWPX table geometry Agent is
//! driven on an isolated desktop: the selection is made with the mouse and keys, the request
//! goes to the synthetic OpenAI loopback, the staged review is declined once and approved once,
//! the applied sizes and text are read back from a saved copy, and one Undo restores every
//! size. In the HWP copy of the same table the command is refused before anything is sent.

use super::*;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use jueony_editor_native::{CellParagraph, DocumentVersion, PageLength};
use serde_json::{Value, json};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_F5, VK_LEFT, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG};

#[path = "../tests/support/table_geometry_fixture.rs"]
mod fixture;

type Sizes = Vec<Vec<(PageLength, PageLength)>>;

/// G047: from the last cell, F5 and the keys that block columns 2–4 of both rows, as in the product test.
const EQUAL_COLUMN_KEYS: [u16; 4] = [VK_F5.0, VK_LEFT.0, VK_LEFT.0, VK_UP.0];
/// G049: from the last cell, F5 and the keys that block rows 2–4 of both columns, as in the product test.
const EQUAL_ROW_KEYS: [u16; 4] = [VK_F5.0, VK_UP.0, VK_UP.0, VK_LEFT.0];

/// One AI menu command of the table geometry Agent and what it must do to its fixture.
struct Command {
    id: &'static str,
    menu: MenuCommand,
    tool: &'static str,
    prompt: &'static str,
    /// The HWPX table and its row and column count.
    fixture: fn() -> Vec<u8>,
    shape: (u16, u16),
    text: &'static [((u16, u16), &'static str)],
    /// The clicked cell, then the keys that make the selection.
    click: (u16, u16),
    keys: &'static [u16],
    /// G048: the millimetre entry of the local dialog.
    width: Option<&'static str>,
    /// The notice of the HWP refusal.
    hwp_refusal: String,
    /// Turns the original sizes into the approved ones.
    expect: fn(&mut Sizes),
}

fn stamp(state: &WindowState) -> DocumentVersion {
    state.preview.borrow().page_with_version().unwrap().0
}

fn select(window: &Window, command: &Command) {
    window_tabs_test::click_table_cell(window, command.click.0, command.click.1, false);
    for &key in command.keys {
        window_tabs_test::shortcut(&window.state, window.hwnd, key, false, false);
    }
}

/// Saves a copy of the active tab and reads back every cell size and the listed text.
fn saved(state: &WindowState, path: std::path::PathBuf, command: &Command) -> Sizes {
    state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
    let mut reader = jueony_editor_native::open();
    let version = reader.open_file(path).unwrap();
    let table = reader.tables(version, fixture::BODY).unwrap()[0];
    for &((row, column), text) in command.text {
        assert_eq!(reader.cell_paragraph(version, CellParagraph { table, row, column, paragraph: 0 }), Ok(text), "{}", command.id);
    }
    fixture::table_sizes(&reader, version, command.shape)
}

/// One menu round: the loopback answers with one call of the command's tool at slot 0 and the
/// staged review is answered with `approve`; an approved review applies its queued edit.
fn round(window: &Window, policy: &std::path::Path, command: &Command, approve: bool) {
    let (state, owner) = (&window.state, window.hwnd);
    let call = json!({"type":"function_call","status":"completed","call_id":"call_geometry","name":command.tool,
        "arguments":json!({"slot":0}).to_string()});
    let payload = serde_json::to_vec(&json!({"status":"completed","output":[call]})).unwrap();
    let (port, wire, server) = openai_server(payload, false);
    OPENAI_WIRE.set(Some(port));
    window_institution_policy_test::set_institutional_policy_fixture(Some(policy.as_os_str().to_owned()));
    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, || match command.width {
        Some(width) => window_tabs_test::drive_single_line_dialog(window, command.menu, "OpenAI 열 너비(mm) 제안", Some(width), None),
        None => menu(owner, command.menu),
    });
    window_institution_policy_test::set_institutional_policy_fixture(None);
    assert!(state.model_session.has_request(), "{}: {:?}", command.id, state.preview.borrow().notice());
    let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
    assert_eq!(sent["input"], command.prompt);
    assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
    assert_eq!(sent["tool_choice"], json!({"type":"function","name":command.tool}));
    assert_eq!(sent["tools"][0]["parameters"], json!({
        "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
        "required":["slot"],"additionalProperties":false
    }));
    server.join().unwrap();
    wait_for_worker(state);
    let worker = state.model_session.test_worker().unwrap().id;
    REVIEW_ACTION.set(Some((approve, Instant::now() + Duration::from_secs(5))));
    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
    assert_ne!(timer, 0);
    unsafe {
        SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
        let _ = KillTimer(Some(owner), timer);
    }
    window_tabs_test::fail_on_modal_hook_failure();
    assert!(REVIEW_ACTION.take().is_none(), "{}: the staged review opened and was answered", command.id);
    let mut queued = MSG::default();
    let applied = unsafe { PeekMessageW(&mut queued, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
    assert_eq!(applied, approve, "{}", command.id);
    if applied {
        unsafe { DispatchMessageW(&queued); }
    }
    assert!(!state.model_session.has_request() && !state.model_session.has_review());
}

fn exercise(command: &Command) {
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let (state, owner) = (&window.state, window.hwnd);
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "table geometry Agent window steps".to_owned());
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
    let hwpx = (command.fixture)();
    let mut editor = jueony_editor_native::open();
    let seed = editor.open_document(&hwpx).unwrap();
    let original = fixture::table_sizes(&editor, seed, command.shape);
    let hwp = editor.encode_document(seed, DocumentFormat::Hwp).unwrap();

    // HWP: the same selection and command are refused locally, before any dialog or request.
    let hwp_path = scratch.path().join(format!("{}.hwp", command.id));
    std::fs::write(&hwp_path, &hwp).unwrap();
    assert!(state.create_document_tab(owner, Some(hwp_path.clone())));
    select(&window, command);
    let before = stamp(state);
    menu(owner, command.menu);
    window_tabs_test::fail_on_modal_hook_failure();
    assert!(!state.model_session.has_request() && !state.model_session.has_review(), "{}", command.id);
    assert_eq!(state.preview.borrow().notice(), Some(command.hwp_refusal.as_str()), "{}", command.id);
    assert_eq!(stamp(state), before);
    assert_eq!(std::fs::read(&hwp_path).unwrap(), hwp);

    // HWPX: declined once, then approved once.
    let path = scratch.path().join(format!("{}.hwpx", command.id));
    std::fs::write(&path, &hwpx).unwrap();
    assert!(state.create_document_tab(owner, Some(path.clone())));
    select(&window, command);
    let before = stamp(state);
    round(&window, &policy, command, false);
    assert_eq!(stamp(state), before, "{}: a declined review changes nothing", command.id);
    assert_eq!(saved(state, scratch.path().join(format!("{}-declined.hwpx", command.id)), command), original);
    select(&window, command);
    round(&window, &policy, command, true);
    assert_eq!(stamp(state).revision, before.revision + 1, "{}: one edit", command.id);
    let mut expected = original.clone();
    (command.expect)(&mut expected);
    assert_ne!(expected, original);
    assert_eq!(saved(state, scratch.path().join(format!("{}-applied.hwpx", command.id)), command), expected);

    // One Undo restores every size.
    menu(owner, MenuCommand::Undo);
    assert_eq!(saved(state, scratch.path().join(format!("{}-undone.hwpx", command.id)), command), original);
    assert_eq!(std::fs::read(&path).unwrap(), hwpx);
    FIXTURE.take();
}

/// G047: columns 2–4 of every row become 6001, 6001 and 6000 wide, keeping their 18002 total.
fn equal_columns(sizes: &mut Sizes) {
    for row in sizes {
        for (column, width) in [(1, 6001), (2, 6001), (3, 6000)] {
            row[column].0 = PageLength(width);
        }
    }
}

fn g047_window() {
    exercise(&Command {
        id: "g047", menu: MenuCommand::ModelEqualColumns, tool: "equalize_table_columns",
        prompt: jueony_editor_native::model_runtime::OpenAiResponses::EQUAL_COLUMNS_PROMPT,
        fixture: fixture::unequal_columns, shape: (2, 4), text: &fixture::COLUMN_TEXT,
        click: (1, 3), keys: &EQUAL_COLUMN_KEYS, width: None,
        hwp_refusal: crate::agent_review::AgentEditError::ProtectedRange.to_string(),
        expect: equal_columns,
    });
}

#[test]
fn g047_agent_window_equal_columns_decline_approve_and_undo() {
    window_tabs_test::on_worker_desktop("g047_agent_window_equal_columns_decline_approve_and_undo", g047_window);
}

/// G048: column 3 of every row becomes 40.125 mm (11374 HWPUNIT) wide; the other columns and
/// every row height stay.
fn column_width(sizes: &mut Sizes) {
    for row in sizes {
        row[2].0 = PageLength(11374);
    }
}

fn g048_window() {
    exercise(&Command {
        id: "g048", menu: MenuCommand::ModelColumnWidthMm, tool: "set_table_column_width",
        prompt: jueony_editor_native::model_runtime::OpenAiResponses::CELL_WIDTH_PROMPT,
        fixture: fixture::unequal_columns, shape: (2, 4), text: &fixture::COLUMN_TEXT,
        // The single cell of the size dialog, in the third column.
        click: (1, 2), keys: &[], width: Some("40.125"),
        hwp_refusal: crate::window::window_agent_review::AGENT_COLUMN_WIDTH_HWPX_ONLY.to_owned(),
        expect: column_width,
    });
}

#[test]
fn g048_agent_window_column_width_decline_approve_and_undo() {
    window_tabs_test::on_worker_desktop("g048_agent_window_column_width_decline_approve_and_undo", g048_window);
}

/// G049: rows 2–4 of both columns become 5001, 5001 and 5000 high, keeping their 15002 total;
/// the first row and every width stay.
fn equal_rows(sizes: &mut Sizes) {
    for (row, height) in [(1, 5001), (2, 5001), (3, 5000)] {
        for cell in &mut sizes[row] {
            cell.1 = PageLength(height);
        }
    }
}

fn g049_window() {
    exercise(&Command {
        id: "g049", menu: MenuCommand::ModelEqualRows, tool: "equalize_table_rows",
        prompt: jueony_editor_native::model_runtime::OpenAiResponses::EQUAL_ROWS_PROMPT,
        fixture: fixture::unequal_rows, shape: (4, 2), text: &fixture::ROW_TEXT,
        click: (3, 1), keys: &EQUAL_ROW_KEYS, width: None,
        hwp_refusal: crate::agent_review::AgentEditError::ProtectedRange.to_string(),
        expect: equal_rows,
    });
}

#[test]
fn g049_agent_window_equal_rows_decline_approve_and_undo() {
    window_tabs_test::on_worker_desktop("g049_agent_window_equal_rows_decline_approve_and_undo", g049_window);
}
