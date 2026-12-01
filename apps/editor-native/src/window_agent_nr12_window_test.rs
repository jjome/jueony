//! NR-12 AI table menus in a real window on an isolated desktop. Each command is chosen from the
//! menu, answered by the OpenAI loopback with one strict tool call, reviewed in the window,
//! declined once, approved once and checked on the shown page, then undone once, in HWP and HWPX.
//! The shared watchdog closes any dialog left unanswered and fails the test with its step.

use super::*;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use crate::profile_directory::MACRO_TEST_PROFILE;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentPage, DocumentVersion, Jueony, PageLength, PageRect, Paragraph, ReplaceCellText,
    TableAddress, TableFormulaFill, TablePageBreak, TablePagination, TablePrecision, TableSpanEdit, TextPosition,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const HOST: Paragraph = Paragraph { section: 0, index: 0 };
const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];

/// Sends OpenAI requests to the loopback and writes the institutional policy that allows the
/// prompt upload. Returns the policy file.
fn connect_loopback(window: &Window, scratch: &Path) -> PathBuf {
    MACRO_TEST_PROFILE.set(Some(scratch.to_owned()));
    let (owner, state) = (window.hwnd, &window.state);
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOW); }
    let (fallback, _) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
    state.last_provider.set(ProviderId::OpenAiResponses);
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider: ProviderId::OpenAiResponses, model: MODEL.into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let policy = scratch.join("policy.json");
    let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"]
    }]}).to_string()).unwrap();
    policy
}

/// Writes `texts` into the first paragraphs of cells of `table`, one recorded edit each.
fn write_cells(author: &mut Jueony, mut version: DocumentVersion, table: TableAddress, texts: &[(u16, u16, &str)]) -> DocumentVersion {
    for &(row, column, replacement) in texts {
        version = author.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: CellParagraph { table, row, column, paragraph: 0 }, bytes: 0..0 },
            replacement,
        }).unwrap_or_else(|error| panic!("fixture text at {row},{column}: {error:?}")).version;
    }
    version
}

/// A new document with one table of `width` in its first paragraph, the cell texts and an optional merge.
fn authored_table(
    (rows, columns): (u16, u16), width: PageLength, texts: &[(u16, u16, &str)], merge: Option<((u16, u16), (u16, u16))>,
) -> (Jueony, DocumentVersion, TableAddress) {
    let mut author = jueony_editor_native::open();
    let blank = author.create_document().unwrap();
    let created = author.insert_table_with_width(blank, TextPosition { paragraph: HOST, byte: 0 }, rows, columns, width)
        .unwrap_or_else(|error| panic!("fixture table: {error:?}"));
    let mut version = write_cells(&mut author, created.version, created.table, texts);
    if let Some((start, end)) = merge {
        version = author.edit_table_span(version, created.table, TableSpanEdit::Merge { start, end })
            .unwrap_or_else(|error| panic!("fixture merge: {error:?}"));
    }
    (author, version, created.table)
}

/// Saves `version` in `format` at `path` and opens that file in a new document tab.
fn open_tab(window: &Window, author: &Jueony, version: DocumentVersion, format: DocumentFormat, path: &Path) -> Vec<u8> {
    let bytes = author.encode_document(version, format).unwrap_or_else(|error| panic!("{format:?} save: {error:?}"));
    std::fs::write(path, &bytes).unwrap();
    assert!(window.state.create_document_tab(window.hwnd, Some(path.to_owned())), "open {}", path.display());
    bytes
}

fn stamp(window: &Window) -> DocumentVersion {
    window.state.preview.borrow().page_with_version().unwrap().0
}

fn shown(window: &Window) -> DocumentPage {
    window.state.preview.borrow().page().unwrap().clone()
}

/// The text drawn inside `bounds`, in page order.
fn words_in(page: &DocumentPage, bounds: PageRect) -> String {
    page.text.iter().filter(|run| {
        let (x, y) = (run.bounds.x + run.bounds.width / 2.0, run.bounds.y + run.bounds.height / 2.0);
        x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
    }).map(|run| run.text.as_str()).collect()
}

/// The text drawn in an unmerged cell of `table` on the shown page.
fn cell_words(window: &Window, table: TableAddress, row: u16, column: u16) -> String {
    let page = shown(window);
    let bounds = page.table_cells.iter().find(|cell| (cell.table, cell.row, cell.column) == (table, row, column))
        .unwrap_or_else(|| panic!("no unmerged cell at {row},{column} on the shown page")).bounds;
    words_in(&page, bounds)
}

/// The origins of the merged cells of `table` on the shown page.
fn merged_origins(window: &Window, table: TableAddress) -> Vec<(u16, u16)> {
    shown(window).merged_cells.iter().filter(|cell| cell.table == table).map(|cell| (cell.row, cell.column)).collect()
}

/// Chooses an AI menu command through `invoke`, approves sending the prompt, answers from the
/// OpenAI loopback with one call of `tool`, and answers the document review: approved or declined.
/// An apply the approval queued is dispatched. Returns what the review dialog showed.
fn ask(window: &Window, policy: &Path, tool: &str, prompt: &str, arguments: &Value, approve: bool, invoke: impl FnOnce())
    -> Option<[String; 3]>
{
    let (owner, state) = (window.hwnd, &window.state);
    let call = json!({"type":"function_call","status":"completed","call_id":"call_nr12","name":tool,"arguments":arguments.to_string()});
    let payload = serde_json::to_vec(&json!({"status":"completed","output":[call]})).unwrap();
    let (release, gate) = mpsc::channel();
    // The menu dry-runs the edit on a saved and reopened copy before anything is sent. The
    // listener is bound first so the request waits in its queue, and the loopback starts
    // accepting after the menu, so its accept window does not include that local check.
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    OPENAI_WIRE.set(Some(listener.local_addr().unwrap().port()));
    set_institutional_policy_fixture(Some(policy.to_owned().into_os_string()));
    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
    set_institutional_policy_fixture(None);
    window_tabs_test::fail_on_modal_hook_failure();
    assert!(state.model_session.has_request(), "{tool}: no request was sent: {:?}", state.preview.borrow().notice());
    let (_, wire, server) = synthetic_model_server_on(listener, vec![("200 OK", payload)], false, Some(gate), false, String::new());
    let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
    release.send(()).unwrap();
    server.join().unwrap();
    wait_for_worker(state);
    let worker = state.model_session.test_worker().unwrap().id;
    assert!(sent["input"].as_str().is_some_and(|input| input.starts_with(prompt)), "{tool}: {}", sent["input"]);
    assert_eq!(sent["tools"].as_array().unwrap().len(), 1, "{tool}");
    assert_eq!(sent["tool_choice"], json!({"type":"function","name":tool}));
    REVIEW_ACTION.set(Some((approve, Instant::now() + Duration::from_secs(5))));
    assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
    unsafe { let _ = KillTimer(Some(owner), 127); }
    window_tabs_test::fail_on_modal_hook_failure();
    assert!(REVIEW_ACTION.take().is_none(), "{tool}: the review did not open: {:?}", state.preview.borrow().notice());
    let observed = OBSERVED.take();
    let mut queued = MSG::default();
    if unsafe { PeekMessageW(&mut queued, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool() {
        assert!(approve, "{tool}: a declined review queues no apply");
        unsafe { DispatchMessageW(&queued); }
    }
    assert!(!state.model_session.has_request() && !state.model_session.has_review(), "{tool}");
    observed
}

/// One AI menu command on the open tab: declined once, then approved once and checked, then
/// undone once. The source file is never written.
#[allow(clippy::too_many_arguments)]
fn step(
    window: &Window, policy: &Path, source: (&Path, &[u8]), tool: &str, prompt: &str, arguments: Value,
    select: impl Fn(), invoke: impl Fn(), check: impl FnOnce(Option<[String; 3]>),
) {
    select();
    let before = stamp(window);
    ask(window, policy, tool, prompt, &arguments, false, &invoke);
    assert_eq!(stamp(window), before, "{tool}: the declined review changes nothing");
    select();
    let observed = ask(window, policy, tool, prompt, &arguments, true, &invoke);
    assert_eq!(stamp(window).revision, before.revision + 1, "{tool}: one applied revision: {:?}",
        window.state.preview.borrow().notice());
    check(observed);
    menu(window.hwnd, MenuCommand::Undo);
    // Undo restores the content as a new revision of the same document (`restore_history`).
    assert_eq!(stamp(window), DocumentVersion { revision: before.revision + 2, ..before }, "{tool}: one undo is one more revision");
    assert!(std::fs::read(source.0).unwrap() == source.1, "{tool}: the source file is kept");
}

#[test]
fn n007_agent_window_rows_and_columns_beside_a_merged_title_in_both_formats() {
    window_tabs_test::on_worker_desktop("n007_agent_window_rows_and_columns_beside_a_merged_title_in_both_formats", exercise_n007);
}

fn exercise_n007() {
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "N007 agent window steps".to_owned());
    let policy = connect_loopback(&window, scratch.path());
    // Row 0 is one title over four columns. Row 2 and column 2 are blank, so each can come out.
    let texts = [(0, 0, "일정표"), (1, 0, "가"), (1, 1, "나"), (1, 3, "끝"), (3, 0, "다"), (3, 1, "라"), (3, 3, "끝")];
    let (author, seed, table) = authored_table((4, 4), PageLength(27_000), &texts, Some(((0, 0), (0, 3))));
    let owner = window.hwnd;
    for (format, ext) in FORMATS {
        let path = scratch.path().join(format!("n007.{ext}"));
        let original = open_tab(&window, &author, seed, format, &path);
        let source = (path.as_path(), original.as_slice());
        let click = |row, column| window_tabs_test::click_table_cell(&window, row, column, false);
        let words = |row, column| cell_words(&window, table, row, column);
        assert_eq!(merged_origins(&window, table), [(0, 0)], "{ext}");

        // A row below a body cell: the rows under it move down and the title stays one cell.
        step(&window, &policy, source, "insert_simple_table_row", OpenAiResponses::SIMPLE_ROW_PROMPT, json!({"slot":0}),
            || click(1, 1), || menu(owner, MenuCommand::ModelInsertSimpleRow), |_| {
                assert_eq!(words(2, 1), "", "{ext}: the new row");
                assert_eq!(words(4, 1), "라", "{ext}: the last row moved down");
                assert_eq!(merged_origins(&window, table), [(0, 0)], "{ext}");
            });
        // The blank row between the body rows.
        step(&window, &policy, source, "delete_empty_table_row", OpenAiResponses::EMPTY_ROW_DELETE_PROMPT, json!({"slot":0}),
            || click(2, 1), || menu(owner, MenuCommand::ModelDeleteEmptyRow), |_| {
                assert_eq!(words(2, 1), "라", "{ext}: the last row moved up");
                assert_eq!(merged_origins(&window, table), [(0, 0)], "{ext}");
            });
        // A column right of a body cell: the title widens over it.
        step(&window, &policy, source, "insert_simple_table_column", OpenAiResponses::SIMPLE_COLUMN_PROMPT, json!({"slot":0}),
            || click(1, 1), || menu(owner, MenuCommand::ModelInsertSimpleColumn), |_| {
                assert_eq!(words(1, 2), "", "{ext}: the new column");
                assert_eq!(words(1, 4), "끝", "{ext}: the last column moved right");
                assert_eq!(merged_origins(&window, table), [(0, 0)], "{ext}");
            });
        // The blank column under the title.
        step(&window, &policy, source, "delete_empty_table_column", OpenAiResponses::EMPTY_COLUMN_DELETE_PROMPT, json!({"slot":0}),
            || click(1, 2), || menu(owner, MenuCommand::ModelDeleteEmptyColumn), |_| {
                assert_eq!(words(1, 2), "끝", "{ext}: the last column moved left");
                assert_eq!(merged_origins(&window, table), [(0, 0)], "{ext}");
            });
    }
    FIXTURE.take();
}

#[test]
fn n009_agent_window_stored_formula_refresh_and_edit_in_hwpx_and_refused_in_hwp() {
    window_tabs_test::on_worker_desktop("n009_agent_window_stored_formula_refresh_and_edit_in_hwpx_and_refused_in_hwp", exercise_n009);
}

fn exercise_n009() {
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "N009 agent window steps".to_owned());
    let policy = connect_loopback(&window, scratch.path());
    // A stored SUM in B1 over A1:A2, built as the stored sum window test builds it. A2 changes
    // after the sum was stored, so the stored value is out of date.
    let mut author = jueony_editor_native::open();
    let blank = author.create_document().unwrap();
    let inserted = author.insert_table(blank, TextPosition { paragraph: HOST, byte: 0 }, 3, 3).unwrap();
    let table = (0..3).find_map(|index| {
        author.tables(inserted, Paragraph { section: 0, index }).ok()?.first().copied()
    }).unwrap();
    let mut seed = write_cells(&mut author, inserted, table, &[(0, 0, "2"), (1, 0, "4"), (2, 2, "이웃")]);
    seed = author.fill_table_formulas(seed, TableFormulaFill {
        first: CellParagraph { table, row: 0, column: 1, paragraph: 0 }, through: (0, 1), template: "=SUM(A1:A2)",
        precision: TablePrecision::TwoDecimals, group_thousands: false,
    }).unwrap();
    seed = author.replace_cell_text(ReplaceCellText {
        version: seed, range: CellTextRange { paragraph: CellParagraph { table, row: 1, column: 0, paragraph: 0 }, bytes: 0..1 },
        replacement: "40",
    }).unwrap().version;
    let (owner, state) = (window.hwnd, &window.state);
    for (format, ext) in FORMATS {
        let path = scratch.path().join(format!("n009.{ext}"));
        let original = open_tab(&window, &author, seed, format, &path);
        let source = (path.as_path(), original.as_slice());
        // The cell right of the stored formula, as the menu asks.
        let select = || window_tabs_test::click_table_cell(&window, 0, 2, false);
        if format == DocumentFormat::Hwp {
            // HWP stored formulas are not changed in place: the edit is refused before anything is sent.
            select();
            let before = stamp(&window);
            menu(owner, MenuCommand::ModelStoredFormulaEdit);
            assert!(!state.model_session.has_request(), "{ext}");
            assert_eq!(state.preview.borrow().notice(), Some("HWPX 표에서 바꿀 저장 수식 셀이나 그 바로 오른쪽 셀을 선택하세요."));
            assert_eq!(stamp(&window), before, "{ext}");
            assert!(std::fs::read(&path).unwrap() == original, "{ext}");
            continue;
        }
        assert_eq!(cell_words(&window, table, 0, 1), "6.00", "{ext}: the stored value before");
        step(&window, &policy, source, "refresh_stored_sum", OpenAiResponses::STORED_SUM_PROMPT, json!({"slot":0}),
            select, || menu(owner, MenuCommand::ModelStoredSum), |observed| {
                let [_, before, after] = observed.expect("the refresh review");
                assert!(before.contains("6.00") && after.contains("42.00"), "{before} → {after}");
                assert_eq!(cell_words(&window, table, 0, 1), "42.00", "{ext}: refreshed");
            });
        step(&window, &policy, source, "edit_stored_table_formula", OpenAiResponses::STORED_FORMULA_EDIT_PROMPT,
            json!({"slot":0,"expression":"=AVERAGE(A1:A2)","format":"%.1f"}),
            select, || menu(owner, MenuCommand::ModelStoredFormulaEdit), |observed| {
                let [_, before, after] = observed.expect("the formula edit review");
                assert!(before.contains("=SUM(A1:A2)") && after.contains("=AVERAGE(A1:A2)") && after.contains("21.0"),
                    "{before} → {after}");
                assert_eq!(cell_words(&window, table, 0, 1), "21.0", "{ext}: the new formula and format");
            });
        assert_eq!(cell_words(&window, table, 0, 1), "6.00", "{ext}: both undone");
    }
    FIXTURE.take();
}

#[test]
fn n010_agent_window_copy_and_month_fills_beside_a_merged_title_in_both_formats() {
    window_tabs_test::on_worker_desktop("n010_agent_window_copy_and_month_fills_beside_a_merged_title_in_both_formats", exercise_n010);
}

fn exercise_n010() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_F5, VK_RIGHT};
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "N010 agent window steps".to_owned());
    let policy = connect_loopback(&window, scratch.path());
    // Row 0 is one title over three columns; rows 1 and 2 start with their seeds.
    let texts = [(0, 0, "일정표"), (1, 0, "보류"), (2, 0, "2024.01.31")];
    let (author, seed, table) = authored_table((3, 3), PageLength(27_000), &texts, Some(((0, 0), (0, 2))));
    let owner = window.hwnd;
    for (format, ext) in FORMATS {
        let path = scratch.path().join(format!("n010.{ext}"));
        let original = open_tab(&window, &author, seed, format, &path);
        let source = (path.as_path(), original.as_slice());
        // A body row from its seed to its last cell, chosen with F5 and the arrow keys.
        let select_row = |row| {
            window_tabs_test::click_table_cell(&window, row, 0, false);
            for key in [VK_F5, VK_RIGHT, VK_RIGHT] {
                window_tabs_test::shortcut(&window.state, owner, key.0, false, false);
            }
        };
        let words = |row, column| cell_words(&window, table, row, column);

        step(&window, &policy, source, "fill_table_copies", OpenAiResponses::COPY_FILL_PROMPT, json!({"slot":0}),
            || select_row(1), || menu(owner, MenuCommand::ModelCopyFill), |_| {
                assert_eq!((words(1, 1), words(1, 2)), ("보류".to_owned(), "보류".to_owned()), "{ext}: the same value");
                assert_eq!(words(2, 1), "", "{ext}: the next row stays");
                assert_eq!(merged_origins(&window, table), [(0, 0)], "{ext}: the title stays one cell");
            });
        step(&window, &policy, source, "fill_month_dates", OpenAiResponses::MONTH_FILL_PROMPT, json!({"slot":0}),
            || select_row(2), || menu(owner, MenuCommand::ModelMonthFill), |_| {
                assert_eq!((words(2, 1), words(2, 2)), ("2024.02.29".to_owned(), "2024.03.31".to_owned()), "{ext}: one month apart");
                assert_eq!(words(1, 1), "", "{ext}: the row above stays");
                assert_eq!(merged_origins(&window, table), [(0, 0)], "{ext}: the title stays one cell");
            });
        assert_eq!((words(1, 1), words(2, 1)), (String::new(), String::new()), "{ext}: both undone");
    }
    FIXTURE.take();
}

thread_local! {
    /// The title row count the local title row dialog is answered with.
    static TITLE_ROWS: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

/// Answers the local title row dialog with `TITLE_ROWS` rows and turns repeating on.
unsafe extern "system" fn choose_title_rows(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, GetDlgItem, SetDlgItemInt};
    let Some(dialog) = owned_popup(owner) else { return };
    let Ok(repeat) = (unsafe { GetDlgItem(Some(dialog), 641) }) else { return };
    let Some(rows) = TITLE_ROWS.take() else { return };
    unsafe {
        let _ = SetDlgItemInt(dialog, 640, rows, false);
        let _ = SendMessageW(repeat, BM_CLICK, None, None);
        let _ = KillTimer(Some(owner), timer);
        let _ = SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

#[test]
fn g043_agent_window_consecutive_title_rows_with_repeat_in_both_formats() {
    window_tabs_test::on_worker_desktop("g043_agent_window_consecutive_title_rows_with_repeat_in_both_formats", exercise_g043);
}

fn exercise_g043() {
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "G043 agent window steps".to_owned());
    let policy = connect_loopback(&window, scratch.path());
    let texts = [(0, 0, "제목 하나"), (1, 0, "제목 둘"), (2, 0, "본문"), (3, 0, "본문 둘")];
    let (mut author, seed, table) = authored_table((4, 2), PageLength(27_000), &texts, None);
    // Row page breaks without title rows, as the title row assignment window test starts.
    let untitled = TablePagination { page_break: TablePageBreak::Row, header_rows: 0, repeat_header: false };
    let titled = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
    let owner = window.hwnd;
    for (format, ext) in FORMATS {
        let reopened = author.open_document(&author.encode_document(seed, format).unwrap()).unwrap();
        let version = author.set_table_pagination(reopened, table, untitled)
            .unwrap_or_else(|error| panic!("{format:?} fixture pagination: {error:?}"));
        let path = scratch.path().join(format!("g043.{ext}"));
        let original = open_tab(&window, &author, version, format, &path);
        let source = (path.as_path(), original.as_slice());
        let select = || window_tabs_test::click_table_cell(&window, 0, 0, false);
        let pagination = || {
            select();
            window.state.preview.borrow().table_pagination_target().map(|(_, options)| options)
        };
        assert!(pagination() == Some(untitled), "{ext}");
        let invoke = || {
            TITLE_ROWS.set(Some(2));
            assert_ne!(unsafe { SetTimer(Some(owner), 793, 20, Some(choose_title_rows)) }, 0);
            menu(owner, MenuCommand::ModelAssignTitles);
            let _ = unsafe { KillTimer(Some(owner), 793) };
            assert!(TITLE_ROWS.take().is_none(), "{ext}: the local title row dialog opened");
        };
        step(&window, &policy, source, "set_table_header", OpenAiResponses::ASSIGN_TITLES_PROMPT, json!({"slot":0}),
            select, invoke, |observed| {
                let [_, _, after] = observed.expect("the title row review");
                assert!(after.contains("연속 제목행 2개"), "{after}");
                assert!(pagination() == Some(titled), "{ext}: two repeated title rows");
            });
        assert!(pagination() == Some(untitled), "{ext}: undone");
    }
    FIXTURE.take();
}

#[test]
fn g045_agent_window_cell_padding_returns_to_the_table_default_in_hwpx_and_refused_in_hwp() {
    window_tabs_test::on_worker_desktop("g045_agent_window_cell_padding_returns_to_the_table_default_in_hwpx_and_refused_in_hwp", exercise_g045);
}

fn exercise_g045() {
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "G045 agent window steps".to_owned());
    let policy = connect_loopback(&window, scratch.path());
    let texts = [(0, 0, "가"), (0, 1, "나"), (1, 0, "다"), (1, 1, "라")];
    let (mut author, seed, table) = authored_table((2, 2), PageLength(24_000), &texts, None);
    let units = [567, 425, 283, 141];
    let (owner, state) = (window.hwnd, &window.state);
    for (format, ext) in FORMATS {
        let path = scratch.path().join(format!("g045.{ext}"));
        let select = || window_tabs_test::click_table_cell(&window, 0, 0, false);
        if format == DocumentFormat::Hwp {
            // HWP cell margins stay outside the Agent: refused before anything is asked or sent.
            let original = open_tab(&window, &author, seed, format, &path);
            select();
            let before = stamp(&window);
            menu(owner, MenuCommand::ModelCellPadding);
            assert_eq!(state.preview.borrow().notice(), Some("HWPX 일반 본문 표의 셀 하나를 선택하세요."), "{ext}");
            assert!(!state.model_session.has_request(), "{ext}");
            assert_eq!(stamp(&window), before, "{ext}");
            assert!(std::fs::read(&path).unwrap() == original, "{ext}");
            continue;
        }
        // The first cell has its own margins in the opened HWPX file.
        let reopened = author.open_document(&author.encode_document(seed, format).unwrap()).unwrap();
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let explicit = author.set_table_cell_padding(reopened, cell, Some(units))
            .unwrap_or_else(|error| panic!("fixture padding: {error:?}"));
        let original = open_tab(&window, &author, explicit, format, &path);
        let source = (path.as_path(), original.as_slice());
        let padding = || {
            select();
            state.preview.borrow().table_cell_padding_target().map(|(_, padding)| padding).unwrap()
        };
        let own = padding();
        assert!(own.custom && own.stored == units, "{ext}: the fixture margins");
        // An empty value in the padding request returns the cell to the table default.
        let invoke = || window_tabs_test::drive_single_line_dialog(&window, MenuCommand::ModelCellPadding, "OpenAI 셀 안 여백 제안", Some(""), None);
        step(&window, &policy, source, "set_table_cell_padding", OpenAiResponses::CELL_PADDING_PROMPT, json!({"slot":0}),
            select, invoke, |observed| {
                let [title, before, after] = observed.expect("the padding review");
                assert_eq!(title, "AI 셀 안 여백 변경 확인");
                assert!(before.contains("셀 지정") && after.contains("표 기본값 상속"), "{before} → {after}");
                let reset = padding();
                assert!(!reset.custom && reset.table_default == own.table_default, "{ext}: the table default again");
            });
        assert!(padding() == own, "{ext}: undone");
    }
    FIXTURE.take();
}

/// Adds a 2×2 table with `words` at the empty paragraph `at`. Its rows are 5000 HWPUNIT high, as
/// in the rectangle merge window test, so the merged cell keeps the rectangle drawn before.
fn word_table(author: &mut Jueony, version: DocumentVersion, at: Paragraph, words: [&str; 4]) -> (DocumentVersion, TableAddress) {
    let created = author.insert_table_with_width(version, TextPosition { paragraph: at, byte: 0 }, 2, 2, PageLength(24_000))
        .unwrap_or_else(|error| panic!("fixture table: {error:?}"));
    let table = created.table;
    let texts = [(0, 0, words[0]), (0, 1, words[1]), (1, 0, words[2]), (1, 1, words[3])];
    let mut version = write_cells(author, created.version, table, &texts);
    for row in 0..2 {
        let cell = CellParagraph { table, row, column: 0, paragraph: 0 };
        let (width, _) = author.table_cell_size(version, cell).unwrap();
        version = author.set_table_cell_size(version, cell, (width, PageLength(5000)))
            .unwrap_or_else(|error| panic!("fixture row height: {error:?}"));
    }
    (version, table)
}

/// Marks the first cell of `table` as the merge start and selects the opposite corner.
fn select_rectangle(window: &Window, table: TableAddress) {
    window_tabs_test::click_owned_table_cell(window, table, 0, 0);
    menu(window.hwnd, MenuCommand::MarkMergeStart);
    window_tabs_test::click_owned_table_cell(window, table, 1, 1);
}

#[test]
fn g051_agent_window_rectangle_merge_in_both_formats() {
    window_tabs_test::on_worker_desktop("g051_agent_window_rectangle_merge_in_both_formats", exercise_g051);
}

fn exercise_g051() {
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "G051 agent window steps".to_owned());
    let policy = connect_loopback(&window, scratch.path());
    let mut author = jueony_editor_native::open();
    let blank = author.create_document().unwrap();
    let at = TextPosition { paragraph: HOST, byte: 0 };
    let body = author.paste_body(blank, at, at, "\n후속 본문").unwrap().version;
    let (seed, table) = word_table(&mut author, body, HOST, ["AA", "AB", "BA", "BB"]);
    let owner = window.hwnd;
    for (format, ext) in FORMATS {
        let path = scratch.path().join(format!("g051.{ext}"));
        let original = open_tab(&window, &author, seed, format, &path);
        let source = (path.as_path(), original.as_slice());
        step(&window, &policy, source, "merge_table_cells", OpenAiResponses::RECTANGLE_MERGE_PROMPT, json!({"slot":0}),
            || select_rectangle(&window, table), || menu(owner, MenuCommand::ModelRectangleMerge), |observed| {
                let [_, before, after] = observed.expect("the merge review");
                assert!(["AA", "AB", "BA", "BB"].iter().all(|word| before.contains(word)) && after.contains("병합 셀 1개"),
                    "{before} → {after}");
                assert_eq!(merged_origins(&window, table), [(0, 0)], "{ext}: one merged cell");
                let page = shown(&window);
                assert!(!page.table_cells.iter().any(|cell| cell.table == table), "{ext}: no separate cells left");
                assert!(page.text.iter().any(|run| run.text == "후속 본문"), "{ext}: the body after the table stays");
            });
        assert!(merged_origins(&window, table).is_empty(), "{ext}: undone");
    }
    FIXTURE.take();
}

#[test]
fn g052_agent_window_merge_keeps_another_table_with_the_same_words_in_both_formats() {
    window_tabs_test::on_worker_desktop("g052_agent_window_merge_keeps_another_table_with_the_same_words_in_both_formats", exercise_g052);
}

fn exercise_g052() {
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "G052 agent window steps".to_owned());
    let policy = connect_loopback(&window, scratch.path());
    // Two 2×2 tables in consecutive paragraphs hold the same words, so a merge written into the
    // wrong table would keep every text length on the page.
    let words = ["가나", "다라", "마바", "사아"];
    let mut author = jueony_editor_native::open();
    let blank = author.create_document().unwrap();
    let at = TextPosition { paragraph: HOST, byte: 0 };
    let body = author.paste_body(blank, at, at, "\n\n후속 본문").unwrap().version;
    let (version, first) = word_table(&mut author, body, HOST, words);
    let (seed, second) = word_table(&mut author, version, Paragraph { section: 0, index: 1 }, words);
    assert!(first != second);
    let owner = window.hwnd;
    // The other table's cells and the words drawn in them.
    let other_table = |window: &Window| -> Vec<(u16, u16, PageRect, String)> {
        let page = shown(window);
        page.table_cells.iter().filter(|cell| cell.table == second)
            .map(|cell| (cell.row, cell.column, cell.bounds, words_in(&page, cell.bounds))).collect()
    };
    for (format, ext) in FORMATS {
        let path = scratch.path().join(format!("g052.{ext}"));
        let original = open_tab(&window, &author, seed, format, &path);
        let source = (path.as_path(), original.as_slice());
        let kept = other_table(&window);
        assert_eq!(kept.iter().map(|(.., text)| text.as_str()).collect::<Vec<_>>(), words, "{ext}: the other table");
        step(&window, &policy, source, "merge_table_cells", OpenAiResponses::RECTANGLE_MERGE_PROMPT, json!({"slot":0}),
            || select_rectangle(&window, first), || menu(owner, MenuCommand::ModelRectangleMerge), |_| {
                assert_eq!(merged_origins(&window, first), [(0, 0)], "{ext}: the first table is one cell");
                assert_eq!(other_table(&window), kept, "{ext}: the other table keeps its cells and words");
                assert!(merged_origins(&window, second).is_empty(), "{ext}: the other table stays unmerged");
            });
        assert!(merged_origins(&window, first).is_empty(), "{ext}: undone");
        assert_eq!(other_table(&window), kept, "{ext}");
    }
    FIXTURE.take();
}

/// A stored SUM in B1 over A1:A2 saved after A2 changed from 4 to 40, so its stored 6.00 is out of date.
fn stale_sum_seed() -> (Jueony, DocumentVersion, TableAddress) {
    let mut author = jueony_editor_native::open();
    let blank = author.create_document().unwrap();
    let inserted = author.insert_table(blank, TextPosition { paragraph: HOST, byte: 0 }, 3, 3).unwrap();
    let table = (0..3).find_map(|index| {
        author.tables(inserted, Paragraph { section: 0, index }).ok()?.first().copied()
    }).unwrap();
    let mut seed = write_cells(&mut author, inserted, table, &[(0, 0, "2"), (1, 0, "4"), (2, 2, "이웃")]);
    seed = author.fill_table_formulas(seed, TableFormulaFill {
        first: CellParagraph { table, row: 0, column: 1, paragraph: 0 }, through: (0, 1), template: "=SUM(A1:A2)",
        precision: TablePrecision::TwoDecimals, group_thousands: false,
    }).unwrap();
    seed = author.replace_cell_text(ReplaceCellText {
        version: seed, range: CellTextRange { paragraph: CellParagraph { table, row: 1, column: 0, paragraph: 0 }, bytes: 0..1 },
        replacement: "40",
    }).unwrap().version;
    (author, seed, table)
}

#[test]
fn n009_agent_window_stored_formula_cell_selected_directly_in_hwpx_and_refused_in_hwp() {
    window_tabs_test::on_worker_desktop(
        "n009_agent_window_stored_formula_cell_selected_directly_in_hwpx_and_refused_in_hwp", exercise_n009_formula_cell,
    );
}

/// N009: clicking the stored formula cell itself selects it (its field takes no caret), and the
/// AI stored sum and formula edit menus start from that selection.
fn exercise_n009_formula_cell() {
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "N009 formula cell window steps".to_owned());
    let policy = connect_loopback(&window, scratch.path());
    let (author, seed, table) = stale_sum_seed();
    let formula = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
    let (owner, state) = (window.hwnd, &window.state);
    for (format, ext) in FORMATS {
        let path = scratch.path().join(format!("n009-formula-cell.{ext}"));
        let original = open_tab(&window, &author, seed, format, &path);
        let source = (path.as_path(), original.as_slice());
        let select = || window_tabs_test::click_table_cell(&window, 0, 1, false);
        select();
        assert_eq!(state.preview.borrow().selected_stored_formula_cell(), Some(formula), "{ext}: the formula cell is selected");
        if format == DocumentFormat::Hwp {
            // This HWP table has no verified copy shape: refused before anything is sent.
            let before = stamp(&window);
            menu(owner, MenuCommand::ModelStoredSum);
            assert!(!state.model_session.has_request(), "{ext}");
            assert_eq!(state.preview.borrow().notice(),
                Some("지원되는 HWP·HWPX 표에서 갱신할 저장 합계 셀이나 그 바로 오른쪽 셀을 선택하세요."), "{ext}");
            assert_eq!(stamp(&window), before, "{ext}");
            assert!(std::fs::read(&path).unwrap() == original, "{ext}");
            continue;
        }
        step(&window, &policy, source, "refresh_stored_sum", OpenAiResponses::STORED_SUM_PROMPT, json!({"slot":0}),
            select, || menu(owner, MenuCommand::ModelStoredSum), |observed| {
                let [_, before, after] = observed.expect("the refresh review");
                assert!(before.contains("6.00") && after.contains("42.00"), "{before} → {after}");
                assert_eq!(cell_words(&window, table, 0, 1), "42.00", "{ext}: refreshed");
            });
        step(&window, &policy, source, "edit_stored_table_formula", OpenAiResponses::STORED_FORMULA_EDIT_PROMPT,
            json!({"slot":0,"expression":"=AVERAGE(A1:A2)","format":"%.1f"}),
            select, || menu(owner, MenuCommand::ModelStoredFormulaEdit), |observed| {
                let [_, _, after] = observed.expect("the formula edit review");
                assert!(after.contains("=AVERAGE(A1:A2)") && after.contains("21.0"), "{after}");
                assert_eq!(cell_words(&window, table, 0, 1), "21.0", "{ext}: the new formula and format");
            });
        assert_eq!(cell_words(&window, table, 0, 1), "6.00", "{ext}: both undone");
    }
    FIXTURE.take();
}
