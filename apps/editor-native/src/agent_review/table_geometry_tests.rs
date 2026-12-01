//! G047·G048·G049 Agent tests. Each change is captured locally, sent as one strict tool
//! request through the model port router over an injected port, dry run on a saved and
//! reopened copy, shown as table structure units, rechecked on approval and applied as one
//! undoable edit that refuses stale versions. The HWPX fixtures follow the product tests.
use super::*;
use std::{collections::VecDeque, path::Path, sync::{Arc, Mutex}, time::Duration};

use jueony_editor_native::{
    CellTextRange, DocumentError, Paragraph, ReplaceCellText, TableSpanEdit, TextPosition, open,
};
use jueony_editor_native::model_runtime::{
    ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection, NetworkConsent,
    OPENAI_BOOKMARK_MODEL, OpenAiResponses, StrictTool, StrictToolPort,
};

use crate::model_job::{ModelJob, ModelOutput, OpenAiEditRequest};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };

/// Records every strict tool call and answers from a script.
#[derive(Default)]
struct ScriptedPort {
    calls: Mutex<Vec<(String, String, serde_json::Value)>>,
    replies: Mutex<VecDeque<String>>,
}

impl ScriptedPort {
    fn script(&self, replies: &[&str]) {
        *self.replies.lock().unwrap() = replies.iter().map(|reply| (*reply).to_owned()).collect();
    }

    fn take_calls(&self) -> Vec<(String, String, serde_json::Value)> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }
}

impl StrictToolPort for ScriptedPort {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        assert!(references.is_none());
        assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
        assert!(!cancellation.is_cancelled() && timeout > Duration::ZERO);
        self.calls.lock().unwrap().push((request.prompt.to_owned(), tool.name.to_owned(), tool.parameters));
        Ok(self.replies.lock().unwrap().pop_front().expect("unscripted strict tool call"))
    }
}

/// Sends `target` through the model port router over `port`, as the window does, with the
/// request's own fixed prompt unless `prompt` replaces it, and returns what the job hands back.
fn route(port: &Arc<ScriptedPort>, tab: u64, target: TableGeometryTarget, prompt: Option<&str>)
    -> Result<TableGeometryTarget, ModelFailure>
{
    let request = OpenAiEditRequest::TableGeometry(tab, target);
    let prompt = prompt.unwrap_or(request.prompt()).to_owned();
    let selection = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
    let consent = NetworkConsent::from_user_approval(&selection);
    let key = Arc::new(ApiKey::new("synthetic-only".into()).unwrap());
    let job = ModelJob::spawn_openai_edit_with(port.clone(), request, selection, prompt, consent, key, None).unwrap();
    match job.finish().unwrap() {
        Ok(ModelOutput::OpenAiTableGeometry(returned, target)) if returned == tab => Ok(target),
        Ok(_) => panic!("the router returned another output"),
        Err(failure) => Err(failure),
    }
}

/// The contract of one geometry tool: a single strict call of `tool` whose only argument is
/// slot 0. Another slot, an extra or missing field, another prompt or another model is refused,
/// and the last two before the port is entered.
fn check_contract(
    tool: &str, prompt: &str,
    generate: impl Fn(&OpenAiResponses, GenerationRequest<'_>, &ApiKey, &Cancellation, Duration) -> Result<(), ModelFailure>,
) {
    let port = Arc::new(ScriptedPort::default());
    let contracts = OpenAiResponses::over_strict_port(port.clone());
    let model = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
    let other = ModelSelection::openai("synthetic-other".into()).unwrap();
    let (consent, other_consent) = (NetworkConsent::from_user_approval(&model), NetworkConsent::from_user_approval(&other));
    let key = ApiKey::new("synthetic-only".into()).unwrap();
    let cancel = Cancellation::default();
    let call = |selection: &ModelSelection, consent: &NetworkConsent, prompt: &str| generate(
        &contracts, GenerationRequest { selection, prompt, consent: Some(consent) }, &key, &cancel, Duration::from_secs(7),
    );
    port.script(&[r#"{"slot":0}"#, r#"{"slot":1}"#, r#"{"slot":0,"extra":true}"#, "{}"]);
    assert_eq!(call(&model, &consent, prompt), Ok(()));
    for _ in 0..3 {
        assert_eq!(call(&model, &consent, prompt), Err(ModelFailure::InvalidResponse));
    }
    assert_eq!(call(&model, &consent, "다른 요청"), Err(ModelFailure::InvalidPrompt));
    assert_eq!(call(&other, &other_consent, prompt), Err(ModelFailure::InvalidModel));
    let calls = port.take_calls();
    assert_eq!(calls.len(), 4);
    for (sent, name, parameters) in &calls {
        assert_eq!((sent.as_str(), name.as_str()), (prompt, tool));
        assert_eq!(parameters["properties"]["slot"]["enum"], serde_json::json!([0]));
        assert_eq!(parameters["required"], serde_json::json!(["slot"]));
        assert_eq!(parameters["additionalProperties"], serde_json::json!(false));
    }
}

/// Sets the common height of the first HWPX table, as the product fixtures do.
fn set_table_height(bytes: &[u8], height: u32) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
    let mut source = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().to_owned();
        output.start_file(&name, SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name == "Contents/section0.xml" {
            let mut xml = String::from_utf8(data).unwrap();
            let table = xml.find("<hp:tbl ").unwrap();
            let size = table + xml[table..].find("<hp:sz ").unwrap();
            let start = size + xml[size..].find(" height=\"").unwrap() + " height=\"".len();
            let end = start + xml[start..].find('"').unwrap();
            xml.replace_range(start..end, &height.to_string());
            data = xml.into_bytes();
        }
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// Writes `text` into the first paragraph of each listed cell of the table of `base`.
fn fill(editor: &mut Jueony, mut version: DocumentVersion, base: CellParagraph, text: &[((u16, u16), &str)]) -> DocumentVersion {
    for &((row, column), replacement) in text {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: CellParagraph { row, column, ..base }, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    version
}

const COLUMN_TEXT: [((u16, u16), &str); 3] = [((0, 0), "이웃"), ((0, 1), "첫째"), ((1, 3), "마지막")];

/// The G047 product fixture: a 2×4 table 24002 wide whose columns 2–4 are 5000, 6200 and
/// 6802 wide, with a common height equal to its rows.
fn unequal_columns() -> Vec<u8> {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let created = editor.insert_table_with_width(blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 4, PageLength(24002)).unwrap();
    let base = CellParagraph { table: created.table, row: 0, column: 0, paragraph: 0 };
    let mut seed = created.version;
    for (column, width) in [(1, 5000), (2, 6200), (3, 6802)] {
        let cell = CellParagraph { column, ..base };
        let (_, height) = editor.table_cell_size(seed, cell).unwrap();
        seed = editor.set_table_cell_size(seed, cell, (PageLength(width), height)).unwrap();
    }
    seed = fill(&mut editor, seed, base, &COLUMN_TEXT);
    let height = (0..2).map(|row| editor.table_cell_size(seed, CellParagraph { row, ..base }).unwrap().1.0).sum();
    set_table_height(&editor.encode_document(seed, DocumentFormat::Hwpx).unwrap(), height)
}

/// One Agent case on a source file the caller opened in `editor`.
struct Case<'a> {
    id: &'a str,
    source: &'a Path,
    bytes: &'a [u8],
    context: TableGeometryContext,
    change: TableGeometryChange,
    tool: &'a str,
    /// Cells whose width or height the change alters, one review unit each.
    units: usize,
    text: &'a [((u16, u16), &'a str)],
}

/// Runs one change from local capture through the router, review and approval to a saved
/// copy and undo, with the refusals each step owns. `applied` checks the edited sizes.
fn check_agent_flow(editor: &mut Jueony, case: Case<'_>, applied: impl Fn(&Jueony, DocumentVersion)) {
    let Case { id, source, bytes, context, change, tool, units, text } = case;
    let version = context.version;
    let scratch = source.parent().unwrap();
    let original = editor.page_layout(version, 0..1).unwrap();
    let capture = |editor: &Jueony| TableGeometryTarget::capture(editor, context, change);
    let regions = |editor: &Jueony, version| editor.page_layout(version, 0..1).unwrap().pages[0].table_cells.iter()
        .map(|region| (region.row, region.column, region.bounds)).collect::<Vec<_>>();

    // Capture refuses another page, an HWP source and a merged table.
    assert!(TableGeometryTarget::capture(editor, TableGeometryContext { page: 1, ..context }, change).is_err());
    let mut other = open();
    let hwp = scratch.join(format!("{id}.hwp"));
    std::fs::write(&hwp, editor.encode_document(version, DocumentFormat::Hwp).unwrap()).unwrap();
    let hwp_version = other.open_file(hwp).unwrap();
    let hwp_cell = CellParagraph { table: other.tables(hwp_version, BODY).unwrap()[0], ..context.cell };
    assert_eq!(TableGeometryTarget::capture(&other, TableGeometryContext {
        version: hwp_version, cell: hwp_cell, format: DocumentFormat::Hwp, ..context
    }, change).err(), Some(AgentEditError::ProtectedRange));
    let merged = other.open_document(bytes).unwrap();
    let merged_table = other.tables(merged, BODY).unwrap()[0];
    let merged = other.edit_table_span(merged, merged_table, TableSpanEdit::Merge { start: (0, 0), end: (1, 0) }).unwrap();
    assert_eq!(TableGeometryTarget::capture(&other, TableGeometryContext {
        version: merged, cell: CellParagraph { table: merged_table, ..context.cell }, ..context
    }, change).err(), Some(AgentEditError::ProtectedRange));

    // One strict tool request through the model port router; a bad reply or prompt returns nothing.
    let port = Arc::new(ScriptedPort::default());
    port.script(&[r#"{"slot":1}"#, r#"{"slot":0}"#]);
    assert_eq!(route(&port, context.tab, capture(editor).unwrap(), None).err(), Some(ModelFailure::InvalidResponse));
    assert_eq!(route(&port, context.tab, capture(editor).unwrap(), Some("다른 요청")).err(), Some(ModelFailure::InvalidPrompt));
    let routed = route(&port, context.tab, capture(editor).unwrap(), None).unwrap_or_else(|failure| panic!("{failure:?}"));
    let calls = port.take_calls();
    assert_eq!(calls.len(), 2);
    assert!(calls.iter().all(|(_, name, _)| name == tool));
    assert_eq!(routed.change(), change);

    // The pre-send check and the review recheck the tab as well as the document.
    assert_eq!(routed.verify(editor, context), Ok(()));
    assert_eq!(routed.verify(editor, TableGeometryContext { tab: context.tab + 1, ..context }), Err(AgentEditError::ChangedContext));
    let (review, comparison) = routed.propose(editor, context).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(comparison.changed, units);
    assert_eq!(review.structure_units().len(), units);
    // Dropping the review is cancellation: the dry run left no history and no file change.
    drop(review);
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
    assert_eq!(std::fs::read(source).unwrap(), bytes);

    let propose = |editor: &Jueony| capture(editor).and_then(|target| target.propose(editor, context))
        .unwrap_or_else(|error| panic!("{error:?}")).0;
    assert_eq!(propose(editor).approve().apply(editor, TableGeometryContext { tab: context.tab + 1, ..context }),
        Err(AgentEditError::ChangedContext));
    let other_version = other.open_file(source.to_path_buf()).unwrap();
    assert_eq!(propose(editor).approve().apply(&mut other, TableGeometryContext { version: other_version, ..context }),
        Err(AgentEditError::ChangedContext));

    // A protected workspace file is refused at capture and on approval.
    use jueony_editor_native::workspaces::{
        FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore,
    };
    let profile = scratch.join(format!("profile-{id}"));
    std::fs::create_dir(&profile).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: id }).unwrap() else { panic!() };
    store.set_work_root(workspace, Some(scratch)).unwrap();
    let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
    let policy = WorkspaceMutations::for_workspace(root, &profile, workspace).unwrap();
    let relative = FolderRelativePath::parse(Path::new(source.file_name().unwrap())).unwrap();
    editor.bind_workspace_edit_policy(version, Some(profile.clone()), source.to_path_buf());
    let locked = propose(editor).approve();
    policy.protect_file(&relative, true).unwrap();
    assert!(capture(editor).is_err());
    assert!(locked.apply(editor, context).is_err());
    policy.protect_file(&relative, false).unwrap();
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

    // One undoable apply; a review of the earlier revision is refused afterwards.
    let stale = propose(editor).approve();
    let changed = propose(editor).approve().apply(editor, context).unwrap();
    assert_eq!(changed.revision, version.revision + 1);
    assert_eq!(stale.apply(editor, TableGeometryContext { version: changed, ..context }), Err(AgentEditError::ChangedContext));
    applied(editor, changed);
    assert_eq!(TableGeometryTarget::capture(editor, TableGeometryContext { version: changed, ..context }, change).err(),
        Some(AgentEditError::InvalidRange));

    let output = scratch.join(format!("{id}-edited.hwpx"));
    editor.save_new_file(changed, output.clone()).unwrap();
    let mut reader = open();
    let saved = reader.open_file(output).unwrap();
    applied(&reader, saved);
    assert_eq!(regions(&reader, saved), regions(editor, changed));
    for &((row, column), expected) in text {
        assert_eq!(reader.cell_paragraph(saved, CellParagraph { row, column, ..context.cell }), Ok(expected));
    }
    let undone = editor.undo(changed).unwrap();
    assert_eq!(editor.page_layout(undone, 0..1).unwrap(), original);
    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
    assert_eq!(std::fs::read(source).unwrap(), bytes);
}

#[test]
fn g047_agent_equal_columns_tool_is_one_strict_slot() {
    check_contract("equalize_table_columns", OpenAiResponses::EQUAL_COLUMNS_PROMPT,
        |contracts, request, key, cancel, timeout| contracts.generate_equal_columns(request, key, cancel, timeout));
}

#[test]
fn g047_agent_equal_columns_from_router_to_one_undoable_apply() {
    let scratch = tempfile::tempdir().unwrap();
    let bytes = unequal_columns();
    let source = scratch.path().join("columns.hwpx");
    std::fs::write(&source, &bytes).unwrap();
    let mut editor = open();
    let version = editor.open_file(source.clone()).unwrap();
    let base = CellParagraph { table: editor.tables(version, BODY).unwrap()[0], row: 0, column: 0, paragraph: 0 };
    // The block of the product test: every row, columns 2–4, anchored at its first cell.
    let context = TableGeometryContext {
        tab: 1, version, page: 0, cell: CellParagraph { column: 1, ..base }, format: DocumentFormat::Hwpx,
    };
    let widths = |editor: &Jueony, version, row| {
        [0, 1, 2, 3].map(|column| editor.table_cell_size(version, CellParagraph { row, column, ..base }).unwrap().0.0)
    };
    let heights = [0, 1].map(|row| editor.table_cell_size(version, CellParagraph { row, ..base }).unwrap().1);
    assert_eq!(widths(&editor, version, 0)[1..], [5000, 6200, 6802]);
    let case = Case {
        id: "g047", source: &source, bytes: &bytes, context,
        change: TableGeometryChange::EqualColumns { rows: 2, columns: (1, 3) },
        tool: "equalize_table_columns", units: 6, text: &COLUMN_TEXT,
    };
    check_agent_flow(&mut editor, case, |editor, version| {
        for row in 0..2 {
            // The band keeps its 18002 total and the first column is untouched.
            assert_eq!(widths(editor, version, row), [6001, 6001, 6001, 6000]);
            assert_eq!(editor.table_cell_size(version, CellParagraph { row, ..base }).unwrap().1, heights[usize::from(row)]);
        }
    });
}

#[test]
fn g048_agent_column_width_tool_is_one_strict_slot() {
    check_contract("set_table_column_width", OpenAiResponses::CELL_WIDTH_PROMPT,
        |contracts, request, key, cancel, timeout| contracts.generate_cell_width(request, key, cancel, timeout));
}

#[test]
fn g048_agent_column_width_from_router_to_one_undoable_apply() {
    // The local entry is parsed as the size dialog parses it: 40.125 mm is 11374 HWPUNIT.
    let width = crate::page_setup_dialog::parse_mm("40.125").unwrap();
    assert_eq!(width, PageLength(11374));
    let scratch = tempfile::tempdir().unwrap();
    let bytes = unequal_columns();
    let source = scratch.path().join("width.hwpx");
    std::fs::write(&source, &bytes).unwrap();
    let mut editor = open();
    let version = editor.open_file(source.clone()).unwrap();
    let base = CellParagraph { table: editor.tables(version, BODY).unwrap()[0], row: 0, column: 0, paragraph: 0 };
    // The single cell of the size dialog, in the third column.
    let context = TableGeometryContext {
        tab: 1, version, page: 0, cell: CellParagraph { row: 1, column: 2, ..base }, format: DocumentFormat::Hwpx,
    };
    let sizes = |editor: &Jueony, version| {
        [0, 1].map(|row| [0, 1, 2, 3].map(|column| editor.table_cell_size(version, CellParagraph { row, column, ..base }).unwrap()))
    };
    let before = sizes(&editor, version);
    let mut expected = before;
    for row in &mut expected {
        row[2].0 = width;
    }
    // The current width changes nothing; a width past the body fails the dry run before any review.
    let current = TableGeometryChange::ColumnWidth { width: before[1][2].0 };
    assert_eq!(TableGeometryTarget::capture(&editor, context, current).err(), Some(AgentEditError::InvalidRange));
    let too_wide = TableGeometryChange::ColumnWidth { width: crate::page_setup_dialog::parse_mm("200").unwrap() };
    let target = TableGeometryTarget::capture(&editor, context, too_wide).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(target.propose(&editor, context).err(), Some(AgentEditError::InvalidRange));
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
    let case = Case {
        id: "g048", source: &source, bytes: &bytes, context, change: TableGeometryChange::ColumnWidth { width },
        tool: "set_table_column_width", units: 2, text: &COLUMN_TEXT,
    };
    // Only the selected column changes, in every row; the other columns and the row heights stay.
    check_agent_flow(&mut editor, case, |editor, version| assert_eq!(sizes(editor, version), expected));
}

const ROW_TEXT: [((u16, u16), &str); 3] = [((0, 0), "이웃"), ((1, 0), "첫 행"), ((3, 1), "마지막")];
const ROW_SLACK: u32 = 3000;

/// The G049 product fixture: a 4×2 table whose rows are 2900, 3200, 5000 and 6802 high, with a
/// common height 3000 above their sum.
fn unequal_rows() -> Vec<u8> {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let created = editor.insert_table_with_width(blank, TextPosition { paragraph: BODY, byte: 0 }, 4, 2, PageLength(24002)).unwrap();
    let base = CellParagraph { table: created.table, row: 0, column: 0, paragraph: 0 };
    let mut seed = created.version;
    for (row, height) in [(0, 2900), (1, 3200), (2, 5000), (3, 6802)] {
        let cell = CellParagraph { row, ..base };
        let (width, _) = editor.table_cell_size(seed, cell).unwrap();
        seed = editor.set_table_cell_size(seed, cell, (width, PageLength(height))).unwrap();
    }
    seed = fill(&mut editor, seed, base, &ROW_TEXT);
    set_table_height(&editor.encode_document(seed, DocumentFormat::Hwpx).unwrap(), 2900 + 3200 + 5000 + 6802 + ROW_SLACK)
}

/// The stored common height of the first HWPX table.
fn table_height(bytes: &[u8]) -> u32 {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let xml = std::io::read_to_string(archive.by_name("Contents/section0.xml").unwrap()).unwrap();
    let section = roxmltree::Document::parse(&xml).unwrap();
    let table = section.descendants().find(|node| node.has_tag_name("tbl")).unwrap();
    let size = table.children().find(|node| node.has_tag_name("sz")).unwrap();
    size.attribute("height").unwrap().parse().unwrap()
}

#[test]
fn g049_agent_equal_rows_tool_is_one_strict_slot() {
    check_contract("equalize_table_rows", OpenAiResponses::EQUAL_ROWS_PROMPT,
        |contracts, request, key, cancel, timeout| contracts.generate_equal_rows(request, key, cancel, timeout));
}

#[test]
fn g049_agent_equal_rows_from_router_to_one_undoable_apply() {
    let scratch = tempfile::tempdir().unwrap();
    let bytes = unequal_rows();
    let source = scratch.path().join("rows.hwpx");
    std::fs::write(&source, &bytes).unwrap();
    let mut editor = open();
    let version = editor.open_file(source.clone()).unwrap();
    let base = CellParagraph { table: editor.tables(version, BODY).unwrap()[0], row: 0, column: 0, paragraph: 0 };
    let change = TableGeometryChange::EqualRows { columns: 2, rows: (1, 3) };
    // The block of the product test: rows 2–4, every column, anchored at its first cell.
    let context = TableGeometryContext {
        tab: 1, version, page: 0, cell: CellParagraph { row: 1, ..base }, format: DocumentFormat::Hwpx,
    };
    let heights = |editor: &Jueony, version, column| {
        [0, 1, 2, 3].map(|row| editor.table_cell_size(version, CellParagraph { row, column, ..base }).unwrap().1.0)
    };
    let widths = [0, 1].map(|column| editor.table_cell_size(version, CellParagraph { column, ..base }).unwrap().0);
    assert_eq!(heights(&editor, version, 0), [2900, 3200, 5000, 6802]);

    // Padding that keeps the last row's content taller than the equal height fails the dry run.
    let mut probe = open();
    let opened = probe.open_document(&bytes).unwrap();
    let last = CellParagraph { table: probe.tables(opened, BODY).unwrap()[0], row: 3, column: 1, paragraph: 0 };
    let padding = probe.table_cell_padding(opened, last).unwrap().table_default;
    let tall = probe.set_table_cell_padding(opened, last, Some([padding[0], padding[1], 2300, 2300])).unwrap();
    let tall_bytes = probe.encode_document(tall, DocumentFormat::Hwpx).unwrap();
    let tall = probe.open_document(&tall_bytes).unwrap();
    let tall_context = TableGeometryContext { version: tall, cell: CellParagraph { row: 1, column: 0, ..last }, ..context };
    let target = TableGeometryTarget::capture(&probe, tall_context, change).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(target.propose(&probe, tall_context).err(), Some(AgentEditError::InvalidRange));
    assert_eq!(probe.undo(tall), Err(DocumentError::HistoryUnavailable));

    let case = Case {
        id: "g049", source: &source, bytes: &bytes, context, change,
        tool: "equalize_table_rows", units: 6, text: &ROW_TEXT,
    };
    check_agent_flow(&mut editor, case, |editor, version| {
        for column in 0..2 {
            // The band keeps its 15002 total, the first row is untouched and the widths stay.
            assert_eq!(heights(editor, version, column), [2900, 5001, 5001, 5000]);
            assert_eq!(editor.table_cell_size(version, CellParagraph { column, ..base }).unwrap().0, widths[usize::from(column)]);
        }
    });
    // The saved copy keeps the common height slack.
    let saved = std::fs::read(scratch.path().join("g049-edited.hwpx")).unwrap();
    assert_eq!(table_height(&saved), 2900 + 3200 + 5000 + 6802 + ROW_SLACK);
}
