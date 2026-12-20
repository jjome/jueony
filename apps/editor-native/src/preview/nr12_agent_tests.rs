//! NR-12 Agent connections of the table items, driven the way the connected items run:
//! 1. the strict tool request goes through an injected `StrictToolPort`, the port the model port
//!    router hands to a model job, and a reply outside the tool contract is refused;
//! 2. the edit is captured locally and dry-run on a same-format copy while the live document
//!    stays as it was, and its review carries the structure units the review queue lists;
//! 3. approval rechecks the capture, so a document changed after it is refused and kept;
//! 4. the approved edit applies as one revision that one undo removes.
//!
//! No window and no network: the documents are made with the product's own commands, saved
//! and opened from a file in a preview as a user opens them.

use super::*;
use crate::agent_review::agent_empty_row_delete::RowDeletion;
use crate::agent_review::agent_simple_row::RowInsertion;
use crate::document_tabs::DocumentTabId;
use crate::window::window_agent_review::RepeatedRowWorkspace;
use jueony_editor_native::model_runtime::{
    ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection, NetworkConsent,
    OPENAI_BOOKMARK_MODEL, OpenAiResponses, StrictTool, StrictToolPort,
};
use jueony_editor_native::{TablePageBreak, TablePagination};
use std::sync::Mutex;
use std::time::Duration;

const HOST: Paragraph = Paragraph { section: 0, index: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const TAB: u64 = 1;

/// A strict tool port that answers one fixed argument object and records each request it receives.
struct InjectedPort {
    arguments: String,
    calls: Mutex<Vec<(String, String)>>,
}

impl StrictToolPort for InjectedPort {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, _references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _key: &ApiKey, _cancellation: &Cancellation, _timeout: Duration,
    ) -> Result<String, ModelFailure> {
        self.calls.lock().unwrap().push((tool.name.to_owned(), request.prompt.to_owned()));
        Ok(self.arguments.clone())
    }
}

/// Runs one strict tool request over an injected port, as `ModelJob::spawn_openai_edit_with` does
/// with the port of the model port router. Returns the generator's result and the tool and prompt
/// of each request the port received.
fn strict_request<T>(
    arguments: &str, prompt: &str,
    generate: impl FnOnce(&OpenAiResponses, GenerationRequest<'_>, &ApiKey, &Cancellation, Duration) -> Result<T, ModelFailure>,
) -> (Result<T, ModelFailure>, Vec<(String, String)>) {
    let port = Arc::new(InjectedPort { arguments: arguments.to_owned(), calls: Mutex::new(Vec::new()) });
    let provider = OpenAiResponses::over_strict_port(port.clone());
    let selection = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.to_owned()).unwrap();
    let consent = NetworkConsent::from_user_approval(&selection);
    let key = ApiKey::new("synthetic-only".to_owned()).unwrap();
    let request = GenerationRequest { selection: &selection, prompt, consent: Some(&consent) };
    let result = generate(&provider, request, &key, &Cancellation::default(), Duration::from_secs(5));
    let calls = port.calls.lock().unwrap().clone();
    (result, calls)
}

/// The slot-0 tool contract of a table menu: slot 0 is accepted, another slot is refused, and a
/// request with another prompt never reaches the port.
fn check_slot_tool(
    prompt: &str, tool: &str,
    generate: impl Fn(&OpenAiResponses, GenerationRequest<'_>, &ApiKey, &Cancellation, Duration) -> Result<(), ModelFailure>,
) {
    let (accepted, calls) = strict_request(r#"{"slot":0}"#, prompt, &generate);
    assert_eq!(accepted, Ok(()), "{tool}");
    assert_eq!(calls, [(tool.to_owned(), prompt.to_owned())], "{tool}");
    let (refused, _) = strict_request(r#"{"slot":1}"#, prompt, &generate);
    assert_eq!(refused, Err(ModelFailure::InvalidResponse), "{tool}: another slot");
    let (refused, calls) = strict_request(r#"{"slot":0}"#, "다른 요청", &generate);
    assert_eq!(refused, Err(ModelFailure::InvalidPrompt), "{tool}: another prompt");
    assert!(calls.is_empty(), "{tool}: nothing is sent for another prompt");
}

fn extension(format: DocumentFormat) -> &'static str {
    match format {
        DocumentFormat::Hwp => "hwp",
        DocumentFormat::Hwpx => "hwpx",
    }
}

/// Writes `texts` into the first paragraphs of cells of `table`, one recorded edit each.
fn write_cells(
    author: &mut Jueony, mut version: DocumentVersion, table: TableAddress, texts: &[(u16, u16, &str)],
) -> DocumentVersion {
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
    (rows, columns): (u16, u16), width: PageLength, texts: &[(u16, u16, &str)],
    merge: Option<((u16, u16), (u16, u16))>,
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

/// Saves `version` in `format`, opens that file in a preview as a user does, and finds the table
/// of `table`'s paragraph again. The directory holds the file while the preview uses it.
fn open_saved(
    author: &Jueony, version: DocumentVersion, format: DocumentFormat, table: TableAddress,
) -> (Preview, tempfile::TempDir, TableAddress) {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join(format!("nr12-agent.{}", extension(format)));
    let bytes = author.encode_document(version, format).unwrap_or_else(|error| panic!("{format:?} save: {error:?}"));
    std::fs::write(&path, bytes).unwrap();
    let mut preview = Preview::new().unwrap();
    preview.open_file(path).unwrap_or_else(|error| panic!("{format:?} open: {error:?}"));
    let reopened = preview.editor.tables(preview.version, table.anchor).unwrap()[0];
    (preview, scratch, reopened)
}

/// Clicks the middle of an unmerged cell on the shown page, as the window does.
fn click(preview: &mut Preview, table: TableAddress, row: u16, column: u16) {
    let bounds = preview.page().and_then(|page| page.table_cells.iter()
        .find(|cell| (cell.table, cell.row, cell.column) == (table, row, column)).map(|cell| cell.bounds))
        .unwrap_or_else(|| panic!("no unmerged cell at {row},{column} on the shown page"));
    assert!(preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).is_some(),
        "click {row},{column}");
}

fn text(preview: &Preview, table: TableAddress, row: u16, column: u16) -> String {
    preview.editor.cell_paragraph(preview.version, CellParagraph { table, row, column, paragraph: 0 })
        .unwrap_or_else(|error| panic!("cell {row},{column}: {error:?}")).to_owned()
}

/// The origins of the merged cells of `table` on the first page.
fn merged_origins(preview: &Preview, table: TableAddress) -> Vec<(u16, u16)> {
    let page = document_page(&preview.editor, preview.version, 0).unwrap();
    page.merged_cells.iter().filter(|cell| cell.table == table).map(|cell| (cell.row, cell.column)).collect()
}

/// Writes into `cell` through the editor, as a user edit does, so the document moves to a later revision.
fn change_document(preview: &mut Preview, cell: CellParagraph) -> DocumentVersion {
    let receipt = preview.editor.replace_cell_text(ReplaceCellText {
        version: preview.version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "변경",
    }).unwrap_or_else(|error| panic!("change after the capture: {error:?}"));
    preview.apply_edit(Ok(EditReceipt { version: receipt.version, caret: TextPosition { paragraph: cell.table.anchor, byte: 0 } }));
    assert_eq!(preview.version, receipt.version);
    receipt.version
}

#[test]
fn g045_agent_cell_padding_sets_four_sides_and_returns_to_the_table_default() {
    check_slot_tool(OpenAiResponses::CELL_PADDING_PROMPT, "set_table_cell_padding",
        |provider, request, key, cancellation, timeout| provider.generate_cell_padding(request, key, cancellation, timeout));
    let texts = [(0, 0, "가"), (0, 1, "나"), (1, 0, "다"), (1, 1, "라")];
    let units = [283, 567, 850, 1134];
    let (author, seed, table) = authored_table((2, 2), PageLength(24_000), &texts, None);
    for format in FORMATS {
        let (mut preview, _scratch, table) = open_saved(&author, seed, format, table);
        let original = preview.version;
        let cell = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
        click(&mut preview, table, 0, 1);
        if format == DocumentFormat::Hwp {
            // HWP cell margins stay outside this connection, and nothing changes.
            assert!(matches!(preview.prepare_agent_cell_padding(units), Err(AgentEditError::ProtectedRange)));
            assert!(matches!(preview.prepare_agent_cell_padding_reset(), Err(AgentEditError::ProtectedRange)));
            assert_eq!(preview.version, original);
            continue;
        }
        // A cell that follows the table already has nothing to return to.
        assert!(matches!(preview.prepare_agent_cell_padding_reset(), Err(AgentEditError::InvalidRange)));

        // Four explicit sides.
        let (target, review, _) = preview.prepare_agent_cell_padding(units)
            .unwrap_or_else(|error| panic!("four sides capture: {error}"));
        assert!(!review.structure_units().is_empty(), "four sides structure units");
        assert_eq!(preview.version, original, "the dry run is on a copy");
        assert_eq!(preview.apply_agent_cell_padding(target, review.approve()), Ok(true), "four sides");
        let explicit = preview.version;
        assert_eq!(explicit.revision, original.revision + 1);
        let padding = preview.editor.table_cell_padding(explicit, cell).unwrap();
        assert!(padding.custom && padding.stored == units, "four sides applied");

        // Back to the table default.
        click(&mut preview, table, 0, 1);
        let (target, review, comparison) = preview.prepare_agent_cell_padding_reset()
            .unwrap_or_else(|error| panic!("reset capture: {error}"));
        assert!(!review.structure_units().is_empty(), "reset structure units");
        assert!(comparison.before.contains("셀 지정") && comparison.after.contains("표 기본값 상속"));
        assert_eq!(preview.version, explicit, "the dry run is on a copy");
        assert_eq!(preview.apply_agent_cell_padding(target, review.approve()), Ok(true), "reset");
        assert_eq!(preview.version.revision, explicit.revision + 1);
        let reset = preview.editor.table_cell_padding(preview.version, cell).unwrap();
        assert!(!reset.custom && reset.table_default == padding.table_default, "the table default again");
        // The saved file keeps the cell on the table default.
        let mut reader = jueony_editor_native::open();
        let saved = reader.open_document(&preview.editor.encode_document(preview.version, DocumentFormat::Hwpx).unwrap()).unwrap();
        let saved_table = reader.tables(saved, table.anchor).unwrap()[0];
        assert!(!reader.table_cell_padding(saved, CellParagraph { table: saved_table, ..cell }).unwrap().custom);
        // Undo restores the four sides as a new revision of the same document.
        let reset_version = preview.version;
        preview.restore_history(false);
        assert_eq!(preview.version.revision, reset_version.revision + 1, "one undo");
        let restored = preview.editor.table_cell_padding(preview.version, cell).unwrap();
        assert!(restored.custom && restored.stored == units, "one undo returns the four sides");

        // A change after the capture is refused and the document keeps it.
        click(&mut preview, table, 0, 1);
        let (target, review, _) = preview.prepare_agent_cell_padding_reset().unwrap();
        let changed = change_document(&mut preview, CellParagraph { row: 1, column: 1, ..cell });
        assert_eq!(preview.apply_agent_cell_padding(target, review.approve()), Err(DocumentError::StaleVersion));
        assert_eq!(preview.version, changed);
        assert!(preview.editor.table_cell_padding(changed, cell).unwrap().custom);
    }
}

#[test]
fn n007_agent_rows_and_columns_beside_a_merged_title_are_reviewed_on_a_copy_and_applied_once_in_both_formats() {
    check_slot_tool(OpenAiResponses::SIMPLE_ROW_PROMPT, "insert_simple_table_row",
        |provider, request, key, cancellation, timeout| provider.generate_simple_row(request, key, cancellation, timeout));
    check_slot_tool(OpenAiResponses::SIMPLE_COLUMN_PROMPT, "insert_simple_table_column",
        |provider, request, key, cancellation, timeout| provider.generate_simple_column(request, key, cancellation, timeout));
    check_slot_tool(OpenAiResponses::EMPTY_ROW_DELETE_PROMPT, "delete_empty_table_row",
        |provider, request, key, cancellation, timeout| provider.generate_empty_row_delete(request, key, cancellation, timeout));
    check_slot_tool(OpenAiResponses::EMPTY_COLUMN_DELETE_PROMPT, "delete_empty_table_column",
        |provider, request, key, cancellation, timeout| provider.generate_empty_column_delete(request, key, cancellation, timeout));

    let tab = DocumentTabId::new(TAB);
    // Row 0 is one title cell across the three columns of a new document's table.
    let texts = [(0, 0, "일정표"), (1, 0, "가"), (1, 1, "나"), (2, 0, "다"), (2, 1, "라")];
    let (author, seed, table) = authored_table((3, 3), PageLength(27_000), &texts, Some(((0, 0), (0, 2))));
    for format in FORMATS {
        let (mut preview, _scratch, table) = open_saved(&author, seed, format, table);
        let original = preview.version;
        let at = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        assert_eq!(merged_origins(&preview, table), [(0, 0)], "{format:?}");

        // A row below the selected body cell, captured and dry-run on a copy, then a change
        // after the capture: the approval is refused and the change stays.
        click(&mut preview, table, 1, 1);
        let prepared = preview.prepare_agent_simple_row(tab, RowInsertion::BelowSelection)
            .unwrap_or_else(|error| panic!("{format:?} row capture: {error}"));
        assert!(!prepared.review.structure_units().is_empty(), "{format:?}: row structure units");
        assert_eq!(preview.version, original, "{format:?}: the dry run is on a copy");
        let changed = change_document(&mut preview, at(2, 2));
        assert_eq!(preview.apply_agent_simple_row(prepared), Err(DocumentError::StaleVersion), "{format:?}: stale row");
        assert_eq!(preview.version, changed, "{format:?}");
        // Undo takes the change back as a new revision.
        preview.restore_history(false);
        assert_eq!(preview.version.revision, changed.revision + 1, "{format:?}");
        assert_eq!(text(&preview, table, 2, 2), "", "{format:?}");

        click(&mut preview, table, 1, 1);
        let prepared = preview.prepare_agent_simple_row(tab, RowInsertion::BelowSelection)
            .unwrap_or_else(|error| panic!("{format:?} row capture: {error}"));
        preview.verify_agent_simple_row_target(&prepared).unwrap();
        let before = preview.version;
        assert_eq!(preview.apply_agent_simple_row(prepared), Ok(true), "{format:?}: row");
        assert_eq!(preview.version.revision, before.revision + 1, "{format:?}: one revision");
        assert_eq!(text(&preview, table, 2, 1), "", "{format:?}");
        assert_eq!(text(&preview, table, 3, 1), "라", "{format:?}");
        assert_eq!(merged_origins(&preview, table), [(0, 0)], "{format:?}: the title stays merged");

        // The blank row comes out again through the empty-row proposal.
        click(&mut preview, table, 2, 1);
        let prepared = preview.prepare_agent_empty_row_delete(tab, None, RowDeletion::Empty)
            .unwrap_or_else(|error| panic!("{format:?} empty row capture: {error}"));
        assert!(!prepared.review.structure_units().is_empty(), "{format:?}: empty row structure units");
        let before = preview.version;
        assert_eq!(preview.apply_agent_empty_row_delete(prepared), Ok(true), "{format:?}: empty row");
        assert_eq!(preview.version.revision, before.revision + 1, "{format:?}");
        assert_eq!(text(&preview, table, 2, 1), "라", "{format:?}");

        // A column right of the selected body cell widens the title over it.
        click(&mut preview, table, 1, 1);
        let prepared = preview.prepare_agent_simple_column(tab)
            .unwrap_or_else(|error| panic!("{format:?} column capture: {error}"));
        assert!(!prepared.review.structure_units().is_empty(), "{format:?}: column structure units");
        preview.verify_agent_simple_column(&prepared).unwrap();
        let before = preview.version;
        assert_eq!(preview.apply_agent_simple_column(prepared), Ok(true), "{format:?}: column");
        assert_eq!(preview.version.revision, before.revision + 1, "{format:?}");
        assert_eq!(text(&preview, table, 1, 1), "나", "{format:?}");
        assert_eq!(text(&preview, table, 1, 2), "", "{format:?}");
        assert_eq!(merged_origins(&preview, table), [(0, 0)], "{format:?}: the title stays merged");

        // The blank column comes out again through the empty-column proposal.
        click(&mut preview, table, 1, 2);
        let prepared = preview.prepare_agent_empty_column_delete(tab)
            .unwrap_or_else(|error| panic!("{format:?} empty column capture: {error}"));
        assert!(!prepared.review.structure_units().is_empty(), "{format:?}: empty column structure units");
        preview.verify_agent_empty_column_delete(&prepared).unwrap();
        let before = preview.version;
        assert_eq!(preview.apply_agent_empty_column_delete(prepared), Ok(true), "{format:?}: empty column");
        assert_eq!(preview.version.revision, before.revision + 1, "{format:?}");

        // Each apply was one history entry: four undos return to the opened content, each as a
        // new revision.
        let applied = preview.version;
        for _ in 0..4 {
            preview.restore_history(false);
        }
        assert_eq!(preview.version.revision, applied.revision + 4, "{format:?}: four undos");
        assert_eq!(text(&preview, table, 1, 1), "나", "{format:?}");
        assert_eq!(text(&preview, table, 2, 1), "라", "{format:?}");
        assert_eq!(text(&preview, table, 2, 2), "", "{format:?}");
        assert_eq!(merged_origins(&preview, table), [(0, 0)], "{format:?}");
    }
}

#[test]
fn n009_agent_stored_formula_refresh_and_edit_are_reviewed_on_a_copy_and_applied_once() {
    check_slot_tool(OpenAiResponses::STORED_SUM_PROMPT, "refresh_stored_sum",
        |provider, request, key, cancellation, timeout| provider.generate_stored_sum(request, key, cancellation, timeout));

    // A stored SUM in B1 over A1:A2, built as the stored formula refresh test builds it.
    let mut author = jueony_editor_native::open();
    let blank = author.create_document().unwrap();
    let inserted = author.insert_table(blank, TextPosition { paragraph: HOST, byte: 0 }, 3, 3).unwrap();
    let table = (0..3).find_map(|index| {
        author.tables(inserted, Paragraph { section: 0, index }).ok()?.first().copied()
    }).unwrap();
    let mut version = write_cells(&mut author, inserted, table, &[(0, 0, "2"), (1, 0, "4"), (2, 2, "이웃")]);
    version = author.fill_table_formulas(version, jueony_editor_native::TableFormulaFill {
        first: CellParagraph { table, row: 0, column: 1, paragraph: 0 }, through: (0, 1), template: "=SUM(A1:A2)",
        precision: jueony_editor_native::TablePrecision::TwoDecimals, group_thousands: false,
    }).unwrap();
    // Stored formulas are refreshed in place in HWPX. A2 changes after the file is opened, so the
    // stored value is out of date.
    let (mut preview, _scratch, table) = open_saved(&author, version, DocumentFormat::Hwpx, table);
    let formula = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
    let parts = |preview: &Preview| preview.editor.stored_formula_parts(preview.version, formula)
        .map(|(expression, format, value)| (expression.to_owned(), format.to_owned(), value.to_owned()));
    let expect = |expression: &str, format: &str, value: &str| Some((expression.to_owned(), format.to_owned(), value.to_owned()));
    assert_eq!(parts(&preview), expect("=SUM(A1:A2)", "%.2f", "6.00"));
    let receipt = preview.editor.replace_cell_text(ReplaceCellText {
        version: preview.version,
        range: CellTextRange { paragraph: CellParagraph { row: 1, column: 0, ..formula }, bytes: 0..1 }, replacement: "40",
    }).unwrap();
    preview.apply_edit(Ok(EditReceipt { version: receipt.version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
    let original = preview.version;
    assert_eq!(original, receipt.version);

    // The refresh is captured from the cell right of the stored formula, which names the formula on
    // its left; selecting the formula cell itself is n009_agent_stored_formula_cell_selected_directly_….
    click(&mut preview, table, 0, 2);
    let review = preview.capture_agent_stored_sum(Some(TAB), RepeatedRowWorkspace::unbound())
        .unwrap_or_else(|error| panic!("refresh capture: {error}"));
    assert!(!review.structure_units().is_empty(), "refresh structure units");
    preview.check_agent_stored_sum(Some(TAB), &review).unwrap();
    assert_eq!(preview.apply_agent_stored_sum(Some(TAB), review), Ok(true), "refresh");
    assert_eq!(preview.version.revision, original.revision + 1);
    assert_eq!(parts(&preview), expect("=SUM(A1:A2)", "%.2f", "42.00"));
    // Undo restores the stored value as a new revision; the edit below starts from there.
    let refreshed = preview.version;
    preview.restore_history(false);
    assert_eq!(preview.version.revision, refreshed.revision + 1, "one undo");
    assert_eq!(parts(&preview), expect("=SUM(A1:A2)", "%.2f", "6.00"));
    let original = preview.version;

    // The model proposes a new expression and number format for the same stored formula.
    click(&mut preview, table, 0, 2);
    let review = preview.capture_agent_stored_formula_edit(Some(TAB), RepeatedRowWorkspace::unbound())
        .unwrap_or_else(|error| panic!("edit capture: {error}"));
    let prompt = review.edit_prompt().unwrap().to_owned();
    assert!(prompt.starts_with(OpenAiResponses::STORED_FORMULA_EDIT_PROMPT) && prompt.contains("=SUM(A1:A2)"));
    let (proposal, calls) = strict_request(r#"{"slot":0,"expression":"=AVERAGE(A1:A2)","format":"%.1f"}"#, &prompt,
        |provider, request, key, cancellation, timeout| provider.generate_stored_formula_edit(request, key, cancellation, timeout));
    assert_eq!(calls, [("edit_stored_table_formula".to_owned(), prompt.clone())]);
    let (expression, number_format) = proposal.unwrap();
    // Only a direct SUM or AVERAGE comes back from the model.
    let (refused, _) = strict_request(r#"{"slot":0,"expression":"=A1+A2","format":"%.1f"}"#, &prompt,
        |provider, request, key, cancellation, timeout| provider.generate_stored_formula_edit(request, key, cancellation, timeout));
    assert_eq!(refused, Err(ModelFailure::InvalidResponse));
    let review = preview.bind_agent_formula_proposal(review.with_model_proposal(expression, number_format))
        .unwrap_or_else(|error| panic!("bind the proposal: {error}"));
    assert!(!review.structure_units().is_empty(), "edit structure units");
    assert_eq!(preview.version, original, "binding checks the proposal on the document only");
    assert_eq!(preview.apply_agent_stored_sum(Some(TAB), review), Ok(true), "edit");
    assert_eq!(preview.version.revision, original.revision + 1);
    assert_eq!(parts(&preview), expect("=AVERAGE(A1:A2)", "%.1f", "21.0"));
    let edited = preview.version;
    preview.restore_history(false);
    assert_eq!(preview.version.revision, edited.revision + 1, "one undo");
    assert_eq!(parts(&preview), expect("=SUM(A1:A2)", "%.2f", "6.00"));

    // A change after the capture refuses the approval and keeps the document.
    click(&mut preview, table, 0, 2);
    let review = preview.capture_agent_stored_sum(Some(TAB), RepeatedRowWorkspace::unbound()).unwrap();
    let changed = change_document(&mut preview, CellParagraph { row: 2, column: 1, ..formula });
    assert_eq!(preview.apply_agent_stored_sum(Some(TAB), review), Err(AgentEditError::ChangedContext), "stale refresh");
    assert_eq!(preview.version, changed);
    assert_eq!(parts(&preview), expect("=SUM(A1:A2)", "%.2f", "6.00"));
}

#[test]
fn n010_agent_copy_and_month_fills_beside_a_merged_title_are_reviewed_on_a_copy_and_applied_once_in_both_formats() {
    check_slot_tool(OpenAiResponses::COPY_FILL_PROMPT, "fill_table_copies",
        |provider, request, key, cancellation, timeout| provider.generate_copy_fill(request, key, cancellation, timeout));
    check_slot_tool(OpenAiResponses::MONTH_FILL_PROMPT, "fill_month_dates",
        |provider, request, key, cancellation, timeout| provider.generate_month_fill(request, key, cancellation, timeout));
    // Row 0 is one title cell across the three columns; rows 1 and 2 start with their seeds.
    let texts = [(0, 0, "일정표"), (1, 0, "보류"), (2, 0, "2024.01.31")];
    let (author, seed, table) = authored_table((3, 3), PageLength(27_000), &texts, Some(((0, 0), (0, 2))));
    for format in FORMATS {
        let (mut preview, _scratch, table) = open_saved(&author, seed, format, table);
        let original = preview.version;
        // Selects one body row from its seed to its last cell, as F5 and the arrow keys do.
        let select_row = |preview: &mut Preview, row: u16| {
            click(preview, table, row, 0);
            assert!((preview.toggle_cell_block() && preview.press_cell_block()), "{format:?}: block at row {row}");
            preview.move_cell_view(2, 0);
        };

        // The same value along row 1.
        select_row(&mut preview, 1);
        let target = preview.capture_agent_copy_fill(Some(TAB), RepeatedRowWorkspace::unbound())
            .unwrap_or_else(|error| panic!("{format:?} copy capture: {error}"));
        assert!(!target.structure_units().is_empty(), "{format:?}: copy structure units");
        preview.check_agent_month_fill(Some(TAB), &target).unwrap();
        assert_eq!(preview.version, original, "{format:?}: the capture keeps the document");
        assert_eq!(preview.apply_agent_month_fill(Some(TAB), target), Ok(true), "{format:?}: copy fill");
        assert_eq!(preview.version.revision, original.revision + 1, "{format:?}");
        for column in 1..3 {
            assert_eq!(text(&preview, table, 1, column), "보류", "{format:?} column {column}");
        }
        assert_eq!(merged_origins(&preview, table), [(0, 0)], "{format:?}: the title stays merged");
        let copied = preview.version;

        // One month apart along row 2, from its own seed.
        select_row(&mut preview, 2);
        let target = preview.capture_agent_month_fill(Some(TAB), RepeatedRowWorkspace::unbound(), TableDateStep::Months(1), false)
            .unwrap_or_else(|error| panic!("{format:?} month capture: {error}"));
        assert!(!target.structure_units().is_empty(), "{format:?}: month structure units");
        assert_eq!(preview.apply_agent_month_fill(Some(TAB), target), Ok(true), "{format:?}: month fill");
        assert_eq!(preview.version.revision, copied.revision + 1, "{format:?}");
        assert_eq!(text(&preview, table, 2, 1), "2024.02.29", "{format:?}");
        assert_eq!(text(&preview, table, 2, 2), "2024.03.31", "{format:?}");
        assert_eq!(merged_origins(&preview, table), [(0, 0)], "{format:?}");
        // Each undo restores the content before one fill, as a new revision.
        let dated = preview.version;
        preview.restore_history(false);
        assert_eq!(preview.version.revision, dated.revision + 1, "{format:?}: one undo");
        assert_eq!(text(&preview, table, 2, 1), "", "{format:?}: the month fill is undone");
        assert_eq!(text(&preview, table, 1, 1), "보류", "{format:?}: the copy fill stays");
        preview.restore_history(false);
        assert_eq!(preview.version.revision, dated.revision + 2, "{format:?}: one undo");
        assert_eq!(text(&preview, table, 1, 1), "", "{format:?}: the copy fill is undone");

        // A change after the capture is refused and kept.
        select_row(&mut preview, 1);
        let target = preview.capture_agent_copy_fill(Some(TAB), RepeatedRowWorkspace::unbound()).unwrap();
        let changed = change_document(&mut preview, CellParagraph { table, row: 2, column: 2, paragraph: 0 });
        assert_eq!(preview.apply_agent_month_fill(Some(TAB), target), Err(AgentEditError::StaleRevision), "{format:?}: stale fill");
        assert_eq!(preview.version, changed, "{format:?}");
        assert_eq!(text(&preview, table, 1, 1), "", "{format:?}");
    }
}

#[test]
fn g043_agent_consecutive_title_rows_are_assigned_with_repeat_on_a_copy_and_applied_once_in_both_formats() {
    check_slot_tool(OpenAiResponses::ASSIGN_TITLES_PROMPT, "set_table_header",
        |provider, request, key, cancellation, timeout| provider.generate_assign_titles(request, key, cancellation, timeout));
    let titles = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
    let texts = [(0, 0, "제목 하나"), (1, 0, "제목 둘"), (2, 0, "본문"), (3, 0, "본문 둘")];
    let (author, seed, table) = authored_table((4, 2), PageLength(27_000), &texts, None);
    for format in FORMATS {
        let (mut preview, _scratch, table) = open_saved(&author, seed, format, table);
        let original = preview.version;
        let untitled = preview.editor.table_pagination(original, table).unwrap();
        assert!(untitled != titles, "{format:?}: a new table has no repeated titles");

        // Two title rows that repeat on each page, checked on a copy.
        click(&mut preview, table, 0, 0);
        let context = preview.repeat_titles_context(TAB).unwrap_or_else(|error| panic!("{format:?} context: {error}"));
        let target = preview.capture_agent_assign_titles(context, titles)
            .unwrap_or_else(|error| panic!("{format:?} title capture: {error}"));
        assert_eq!(preview.version, original, "{format:?}: the capture keeps the document");
        let (review, comparison) = preview.propose_agent_repeat_titles(TAB, target)
            .unwrap_or_else(|error| panic!("{format:?} title review: {error}"));
        assert!(!review.structure_units().is_empty(), "{format:?}: title structure units");
        assert!(comparison.after.contains("연속 제목행 2개"), "{format:?}");
        preview.apply_agent_repeat_titles(TAB, review.approve())
            .unwrap_or_else(|error| panic!("{format:?} title apply: {error}"));
        assert_eq!(preview.version.revision, original.revision + 1, "{format:?}");
        assert!(preview.editor.table_pagination(preview.version, table).unwrap() == titles, "{format:?}");
        // Undo restores the untitled table as a new revision; the old version is no longer readable.
        let titled = preview.version;
        preview.restore_history(false);
        assert_eq!(preview.version.revision, titled.revision + 1, "{format:?}: one undo");
        assert!(preview.editor.table_pagination(preview.version, table).unwrap() == untitled, "{format:?}");

        // A change after the capture is refused before anything is written.
        click(&mut preview, table, 0, 0);
        let context = preview.repeat_titles_context(TAB).unwrap();
        let target = preview.capture_agent_assign_titles(context, titles).unwrap();
        let changed = change_document(&mut preview, CellParagraph { table, row: 3, column: 1, paragraph: 0 });
        assert!(preview.propose_agent_repeat_titles(TAB, target).is_err(), "{format:?}: stale titles");
        assert_eq!(preview.version, changed, "{format:?}");
        assert!(preview.editor.table_pagination(changed, table).unwrap() == untitled, "{format:?}");
    }
}

/// Adds a 2×2 table with `words` at the empty paragraph `at`. Its rows are 5000 HWPUNIT high,
/// as in the rectangle merge review test, so the merged cell keeps the rectangle drawn before.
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

/// Marks the first cell as the merge start and selects the opposite corner, as the window does.
fn select_rectangle(preview: &mut Preview, table: TableAddress) {
    click(preview, table, 0, 0);
    preview.mark_table_merge_start();
    click(preview, table, 1, 1);
}

#[test]
fn g051_agent_rectangle_merge_is_reviewed_on_a_copy_and_applied_once_in_both_formats() {
    check_slot_tool(OpenAiResponses::RECTANGLE_MERGE_PROMPT, "merge_table_cells",
        |provider, request, key, cancellation, timeout| provider.generate_rectangle_merge(request, key, cancellation, timeout));
    let mut author = jueony_editor_native::open();
    let blank = author.create_document().unwrap();
    let at = TextPosition { paragraph: HOST, byte: 0 };
    let body = author.paste_body(blank, at, at, "\n후속 본문").unwrap().version;
    let (seed, table) = word_table(&mut author, body, HOST, ["AA", "AB", "BA", "BB"]);
    for format in FORMATS {
        let (mut preview, _scratch, table) = open_saved(&author, seed, format, table);
        let original = preview.version;
        select_rectangle(&mut preview, table);
        let target = preview.capture_agent_rectangle_merge(TAB)
            .unwrap_or_else(|error| panic!("{format:?} merge capture: {error}"));
        let (review, comparison) = preview.propose_agent_rectangle_merge(TAB, target)
            .unwrap_or_else(|error| panic!("{format:?} merge dry run: {error}"));
        assert!(!review.structure_units().is_empty(), "{format:?}: merge structure units");
        assert!(comparison.before.ends_with("AA\nAB\nBA\nBB"), "{format:?}: the four paragraphs in row order");
        assert_eq!(preview.version, original, "{format:?}: the dry run is on a copy");
        preview.apply_agent_rectangle_merge(TAB, review.approve())
            .unwrap_or_else(|error| panic!("{format:?} merge apply: {error}"));
        assert_eq!(preview.version.revision, original.revision + 1, "{format:?}");
        assert_eq!(merged_origins(&preview, table), [(0, 0)], "{format:?}: one merged cell");
        assert!(preview.page().unwrap().text.iter().any(|run| run.text == "후속 본문"), "{format:?}: the body stays");
        let merged = preview.version;
        preview.restore_history(false);
        assert_eq!(preview.version.revision, merged.revision + 1, "{format:?}: one undo");
        assert!(merged_origins(&preview, table).is_empty(), "{format:?}");

        // A change after the capture is refused.
        select_rectangle(&mut preview, table);
        let target = preview.capture_agent_rectangle_merge(TAB).unwrap();
        let changed = change_document(&mut preview, CellParagraph { table, row: 1, column: 1, paragraph: 0 });
        assert_eq!(preview.propose_agent_rectangle_merge(TAB, target).err(), Some(AgentEditError::ChangedContext),
            "{format:?}: stale merge");
        assert_eq!(preview.version, changed, "{format:?}");
        assert!(merged_origins(&preview, table).is_empty(), "{format:?}");
    }
}

#[test]
fn g052_agent_merge_keeps_another_table_with_words_of_the_same_length_in_both_formats() {
    check_slot_tool(OpenAiResponses::RECTANGLE_MERGE_PROMPT, "merge_table_cells",
        |provider, request, key, cancellation, timeout| provider.generate_rectangle_merge(request, key, cancellation, timeout));
    // Two 2×2 tables in consecutive paragraphs hold the same words, so a merge that wrote into
    // the wrong table would keep every text length on the page.
    let words = ["가나", "다라", "마바", "사아"];
    let mut author = jueony_editor_native::open();
    let blank = author.create_document().unwrap();
    let at = TextPosition { paragraph: HOST, byte: 0 };
    let body = author.paste_body(blank, at, at, "\n\n후속 본문").unwrap().version;
    let (version, first) = word_table(&mut author, body, HOST, words);
    let (seed, second) = word_table(&mut author, version, Paragraph { section: 0, index: 1 }, words);
    assert!(first != second);
    for format in FORMATS {
        let (mut preview, _scratch, table) = open_saved(&author, seed, format, first);
        let other = preview.editor.tables(preview.version, second.anchor).unwrap()[0];
        let other_cells = |preview: &Preview| -> Vec<String> {
            (0..4).map(|index| text(preview, other, index / 2, index % 2)).collect()
        };
        let other_regions = |preview: &Preview| -> Vec<(u16, u16, PageRect)> {
            document_page(&preview.editor, preview.version, 0).unwrap().table_cells.iter()
                .filter(|cell| cell.table == other).map(|cell| (cell.row, cell.column, cell.bounds)).collect()
        };
        let (cells, regions) = (other_cells(&preview), other_regions(&preview));
        assert_eq!(cells, words, "{format:?}");
        assert_eq!(regions.len(), 4, "{format:?}");

        // The merge of the first table, checked on a copy against the whole page.
        select_rectangle(&mut preview, table);
        let target = preview.capture_agent_rectangle_merge(TAB)
            .unwrap_or_else(|error| panic!("{format:?} merge capture: {error}"));
        let (review, _) = preview.propose_agent_rectangle_merge(TAB, target)
            .unwrap_or_else(|error| panic!("{format:?} merge dry run: {error}"));
        assert!(!review.structure_units().is_empty(), "{format:?}");
        let original = preview.version;
        preview.apply_agent_rectangle_merge(TAB, review.approve())
            .unwrap_or_else(|error| panic!("{format:?} merge apply: {error}"));
        assert_eq!(preview.version.revision, original.revision + 1, "{format:?}");
        assert_eq!(merged_origins(&preview, table), [(0, 0)], "{format:?}");
        assert_eq!(other_cells(&preview), cells, "{format:?}: the other table keeps its words");
        assert_eq!(other_regions(&preview), regions, "{format:?}: the other table keeps its cells");
        assert!(merged_origins(&preview, other).is_empty(), "{format:?}: the other table stays unmerged");
        let merged = preview.version;
        preview.restore_history(false);
        assert_eq!(preview.version.revision, merged.revision + 1, "{format:?}: one undo");
        assert!(merged_origins(&preview, table).is_empty(), "{format:?}: one undo unmerges");

        // The other table takes a word of the same length after the capture: refused.
        select_rectangle(&mut preview, table);
        let target = preview.capture_agent_rectangle_merge(TAB).unwrap();
        let replaced = preview.editor.replace_cell_text(ReplaceCellText {
            version: preview.version,
            range: CellTextRange { paragraph: CellParagraph { table: other, row: 0, column: 0, paragraph: 0 }, bytes: 0.."가나".len() },
            replacement: "하하",
        }).unwrap();
        preview.apply_edit(Ok(EditReceipt { version: replaced.version, caret: TextPosition { paragraph: other.anchor, byte: 0 } }));
        assert_eq!(preview.propose_agent_rectangle_merge(TAB, target).err(), Some(AgentEditError::ChangedContext),
            "{format:?}: a same-length change in the other table");
        assert_eq!(preview.version, replaced.version, "{format:?}");
        assert_eq!(text(&preview, other, 0, 0), "하하", "{format:?}");
        assert!(merged_origins(&preview, table).is_empty(), "{format:?}: nothing merged");
    }
}

/// A stored SUM in B1 over A1:A2 saved after A2 changed from 4 to 40, so its stored 6.00 is out
/// of date, opened from a file in `format`.
fn stale_stored_sum(format: DocumentFormat) -> (Preview, tempfile::TempDir, TableAddress) {
    let mut author = jueony_editor_native::open();
    let blank = author.create_document().unwrap();
    let inserted = author.insert_table(blank, TextPosition { paragraph: HOST, byte: 0 }, 3, 3).unwrap();
    let table = (0..3).find_map(|index| {
        author.tables(inserted, Paragraph { section: 0, index }).ok()?.first().copied()
    }).unwrap();
    let mut version = write_cells(&mut author, inserted, table, &[(0, 0, "2"), (1, 0, "4"), (2, 2, "이웃")]);
    version = author.fill_table_formulas(version, jueony_editor_native::TableFormulaFill {
        first: CellParagraph { table, row: 0, column: 1, paragraph: 0 }, through: (0, 1), template: "=SUM(A1:A2)",
        precision: jueony_editor_native::TablePrecision::TwoDecimals, group_thousands: false,
    }).unwrap();
    version = author.replace_cell_text(ReplaceCellText {
        version, range: CellTextRange { paragraph: CellParagraph { table, row: 1, column: 0, paragraph: 0 }, bytes: 0..1 },
        replacement: "40",
    }).unwrap().version;
    open_saved(&author, version, format, table)
}

/// N009: the stored formula cell itself, clicked, is the selection the Agent refresh and edit
/// start from; its field takes no caret. HWPX refreshes and edits once each and undoes once,
/// another click drops the selection and refuses an earlier capture, and the HWP table, which
/// has no verified copy shape, is refused unchanged.
#[test]
fn n009_agent_stored_formula_cell_selected_directly_refreshes_and_edits_once() {
    for format in FORMATS {
        let (mut preview, _scratch, table) = stale_stored_sum(format);
        let formula = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
        let value = |preview: &Preview| preview.editor.stored_formula_parts(preview.version, formula)
            .map(|(expression, number_format, value)| format!("{expression} {number_format} {value}"));
        assert_eq!(value(&preview).as_deref(), Some("=SUM(A1:A2) %.2f 6.00"), "{format:?}");

        click(&mut preview, table, 0, 1);
        assert_eq!(preview.selected_stored_formula_cell(), Some(formula), "{format:?}: the cell is selected");
        assert!(preview.cell_focus.is_none(), "{format:?}: no caret in the field");
        let original = preview.version;
        if format == DocumentFormat::Hwp {
            assert_eq!(preview.capture_agent_stored_sum(Some(TAB), RepeatedRowWorkspace::unbound()).err(),
                Some(AgentEditError::ProtectedRange), "HWP");
            assert!(preview.capture_agent_stored_formula_edit(Some(TAB), RepeatedRowWorkspace::unbound()).is_err(), "HWP");
            assert_eq!(preview.version, original, "HWP");
            continue;
        }

        let review = preview.capture_agent_stored_sum(Some(TAB), RepeatedRowWorkspace::unbound())
            .unwrap_or_else(|error| panic!("refresh capture from the formula cell: {error}"));
        assert!(!review.structure_units().is_empty(), "refresh structure units");
        assert_eq!(preview.version, original, "the dry run is on a copy");
        assert_eq!(preview.apply_agent_stored_sum(Some(TAB), review), Ok(true), "refresh");
        assert_eq!(preview.version.revision, original.revision + 1);
        assert_eq!(value(&preview).as_deref(), Some("=SUM(A1:A2) %.2f 42.00"));
        preview.restore_history(false);
        assert_eq!(value(&preview).as_deref(), Some("=SUM(A1:A2) %.2f 6.00"), "one undo");

        click(&mut preview, table, 0, 1);
        let review = preview.capture_agent_stored_formula_edit(Some(TAB), RepeatedRowWorkspace::unbound())
            .unwrap_or_else(|error| panic!("edit capture from the formula cell: {error}"));
        let prompt = review.edit_prompt().unwrap().to_owned();
        let (proposal, calls) = strict_request(r#"{"slot":0,"expression":"=AVERAGE(A1:A2)","format":"%.1f"}"#, &prompt,
            |provider, request, key, cancellation, timeout| provider.generate_stored_formula_edit(request, key, cancellation, timeout));
        assert_eq!(calls, [("edit_stored_table_formula".to_owned(), prompt.clone())]);
        let (expression, number_format) = proposal.unwrap();
        let review = preview.bind_agent_formula_proposal(review.with_model_proposal(expression, number_format))
            .unwrap_or_else(|error| panic!("bind the proposal: {error}"));
        let before = preview.version;
        assert_eq!(preview.apply_agent_stored_sum(Some(TAB), review), Ok(true), "edit");
        assert_eq!(preview.version.revision, before.revision + 1);
        assert_eq!(value(&preview).as_deref(), Some("=AVERAGE(A1:A2) %.1f 21.0"));
        preview.restore_history(false);
        assert_eq!(value(&preview).as_deref(), Some("=SUM(A1:A2) %.2f 6.00"), "one undo");

        // Selecting another cell drops the formula cell, so the earlier capture is refused.
        click(&mut preview, table, 0, 1);
        let review = preview.capture_agent_stored_sum(Some(TAB), RepeatedRowWorkspace::unbound()).unwrap();
        click(&mut preview, table, 2, 2);
        assert!(preview.selected_stored_formula_cell().is_none());
        let unchanged = preview.version;
        assert_eq!(preview.apply_agent_stored_sum(Some(TAB), review), Err(AgentEditError::ChangedContext));
        assert_eq!(preview.version, unchanged);
        assert_eq!(value(&preview).as_deref(), Some("=SUM(A1:A2) %.2f 6.00"));
    }
}
