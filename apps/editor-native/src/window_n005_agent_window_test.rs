//! N005 agent window: menu 1967 asks for a one-line instruction, sends only the fixed prompt and
//! that instruction over the OpenAI loopback, and the model's 2×3 grid for the selected plain
//! cell goes through the subdivision review. One decline and one approval, the split checked on a
//! saved copy, and one Undo, in HWP and HWPX.

use super::*;
use jueony_editor_native::model_runtime::{OPENAI_BOOKMARK_MODEL as MODEL, OpenAiResponses};
use jueony_editor_native::{CellParagraph, CellTextRange, CellVerticalAlignment, DocumentFormat, PageLength, Paragraph,
    ReplaceCellText, TableAddress, TextPosition};
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowTextW, IDOK, SetWindowTextW};

const INSTRUCTION: &str = "세 항목을 두 줄로 나눠 주세요";
const TOOL: &str = "split_table_cell_into";
const ROWS: u16 = 2;
const COLUMNS: u16 = 3;

thread_local! {
    static INSTRUCTION_SHOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Types the instruction into the chosen-grid dialog and confirms it.
unsafe extern "system" fn enter_instruction(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 80];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if String::from_utf16_lossy(&title[..len]) != "OpenAI 셀 격자 분할 제안" { return; }
    let Ok(input) = (unsafe { FindWindowExW(Some(dialog), None, w!("Edit"), PCWSTR::null()) }) else { return };
    INSTRUCTION_SHOWN.set(true);
    let text: Vec<_> = INSTRUCTION.encode_utf16().chain([0]).collect();
    unsafe {
        SetWindowTextW(input, PCWSTR(text.as_ptr())).unwrap();
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

/// The one-page sources of the existing N005 agent tests, with the "한😀" cell at (0, 0).
fn grid_source(format: DocumentFormat) -> (Vec<u8>, TableAddress) {
    if format == DocumentFormat::Hwpx {
        let bytes = super::fixture::fixture(9001, false);
        let mut reader = jueony_editor_native::open();
        let version = reader.open_document(&bytes).unwrap();
        let table = reader.tables(version, super::fixture::BODY).unwrap()[0];
        return (bytes, table);
    }
    // The HWP body of the Win32 subdivision wire test: a top-aligned 9000 tall first row.
    let mut editor = jueony_editor_native::open();
    let at = TextPosition { paragraph: super::fixture::BODY, byte: 0 };
    let blank = editor.create_document().unwrap();
    let body = editor.paste_body(blank, at, at, "\n이웃 닻\n본문 증거").unwrap().version;
    let first = editor.insert_table_with_width(body, at, 2, 2, PageLength(18000)).unwrap();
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
    let (width, _) = editor.table_cell_size(version, target).unwrap();
    version = editor.set_table_cell_size(version, target, (width, PageLength(9000))).unwrap();
    let centered = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
    let tall = editor.open_document(&centered).unwrap();
    version = editor.set_cell_vertical_alignment(tall, target, CellVerticalAlignment::Top).unwrap();
    (editor.encode_document(version, DocumentFormat::Hwp).unwrap(), first.table)
}

#[test]
fn n005_agent_window_chosen_grid_menu_reviews_declines_applies_and_undoes_in_both_formats() {
    window_tabs_test::on_worker_desktop(
        "n005_agent_window_chosen_grid_menu_reviews_declines_applies_and_undoes_in_both_formats", || run_chosen_grid());
}

fn run_chosen_grid() {
    use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "N005 agent window steps".to_owned());
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOW); }
    let scratch = tempfile::tempdir().unwrap();
    let (fallback, _) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
    set_institutional_policy_fixture(None);
    state.last_provider.set(ProviderId::OpenAiResponses);
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider: ProviderId::OpenAiResponses, model: MODEL.into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    assert_eq!(MenuCommand::ModelSubdivideChosenGrid as u32, 1967);
    let stamp = || state.preview.borrow().page_with_version().unwrap().0;
    let encoded = |format| {
        let preview = state.preview.borrow();
        preview.reference_editor().encode_document(preview.document_version(), format).unwrap()
    };
    let mut reader = jueony_editor_native::open();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let (input, table) = grid_source(format);
        for case in ["decline", "apply"] {
            let label = format!("{extension}/{case}");
            let name = format!("n005-grid-{case}.{extension}");
            let path = scratch.path().join(&name);
            std::fs::write(&path, &input).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            window_tabs_test::click_owned_table_cell(&window, table, 0, 0);
            let before = stamp();
            let before_bytes = encoded(format);

            // The menu takes the instruction, and the approved request reaches the loopback.
            let reply = json!({"status":"completed","output":[{"type":"function_call","status":"completed",
                "call_id":"call_grid","name":TOOL,"arguments":json!({"rows":ROWS,"columns":COLUMNS}).to_string()}]});
            let (port, wire, server) = openai_server(reply.to_string().into_bytes(), false);
            OPENAI_WIRE.set(Some(port));
            INSTRUCTION_SHOWN.set(false);
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, || {
                assert_ne!(unsafe { SetTimer(Some(owner), 1967, 20, Some(enter_instruction)) }, 0);
                menu(owner, MenuCommand::ModelSubdivideChosenGrid);
                let _ = unsafe { KillTimer(Some(owner), 1967) };
            });
            window_tabs_test::fail_on_modal_hook_failure();
            assert!(INSTRUCTION_SHOWN.get(), "{label}: the instruction dialog");
            assert!(state.model_session.has_request(), "{label}: {:?}", state.preview.borrow().notice());
            let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            let input_text = sent["input"].as_str().unwrap();
            assert!(input_text.starts_with(OpenAiResponses::SUBDIVISION_GRID_PROMPT) && input_text.contains(INSTRUCTION), "{label}");
            assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
            assert_eq!(sent["tools"][0]["name"], TOOL);
            assert_eq!(sent["tools"][0]["parameters"], json!({
                "type":"object",
                "properties":{
                    "rows":{"type":"integer","enum":[1,2,3,4,5,6,7,8]},
                    "columns":{"type":"integer","enum":[1,2,3,4,5,6,7,8]}
                },
                "required":["rows","columns"],"additionalProperties":false
            }));
            let wire_text = sent.to_string();
            for local in ["한😀", "옆", "이웃 표", name.as_str()] {
                assert!(!wire_text.contains(local), "{label}: {local} was sent");
            }
            server.join().unwrap();
            wait_for_worker(state);
            let worker = state.model_session.test_worker().unwrap().id;

            // The review shows the model's grid; nothing changes before the approval is applied.
            let approve = case == "apply";
            REVIEW_ACTION.set(Some((approve, Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), 127); }
            window_tabs_test::fail_on_modal_hook_failure();
            assert!(REVIEW_ACTION.take().is_none(), "{label}: the review opened: {:?}", state.preview.borrow().notice());
            let [_, _, summary] = OBSERVED.take().unwrap();
            assert!(summary.contains(&format!("{ROWS}행 × {COLUMNS}열")), "{label}: {summary}");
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

            // One revision: the first piece keeps the text, the other pieces are empty.
            assert_eq!(stamp().revision, before.revision + 1, "{label}: {:?}", state.preview.borrow().notice());
            {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                let regions = page.table_cells.iter().chain(&page.merged_cells).filter(|region| region.table == table).count();
                assert_eq!(regions, usize::from(ROWS * COLUMNS) + 3, "{label}: pieces and spanning neighbors");
            }
            let output = scratch.path().join(format!("n005-applied.{extension}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = reader.open_file(output).unwrap();
            let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
            assert_eq!(reader.cell_paragraph(saved, cell(0, 0)), Ok("한😀"), "{label}: the first piece keeps the text");
            for (row, column) in [(0, 1), (1, 0), (1, 2)] {
                assert_eq!(reader.cell_paragraph(saved, cell(row, column)), Ok(""), "{label}: ({row}, {column})");
            }
            assert_eq!(reader.page_layout(saved, 0..1).unwrap().total_pages, 1, "{label}");

            // One Undo restores the original encoding.
            menu(owner, MenuCommand::Undo);
            assert!(encoded(format) == before_bytes, "{label}: one Undo");
            assert_eq!(std::fs::read(&path).unwrap(), input, "{label}: the source file");
            println!("{label}: verified");
        }
    }
    FIXTURE.take();
}
