//! N005 임의 N×M 셀 분할 Agent: the model chooses the grid of one sealed plain body cell over a
//! strict tool (`split_table_cell_into` with integer `rows` and `columns`). The chosen grid then
//! takes the same copy dry run, review, approval and single apply as the fixed grids, in HWP and
//! HWPX. The model is a synthetic `StrictToolPort` injected through `ModelJob::spawn_openai_edit_with`.
use super::*;
use crate::agent_edit_controller::{ReviewApplication, ReviewDecision};
use crate::model_job::{ModelJob, ModelOutput, OpenAiEditRequest, REQUEST_TIMEOUT};
use crate::model_session::ModelSession;
use crate::preview::Preview;
use crate::review_structure::{StructureKind, StructureSource};
use jueony_editor_native::model_runtime::{
    ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection, NetworkConsent,
    OPENAI_BOOKMARK_MODEL, OpenAiResponses, StrictTool, StrictToolPort,
};
use jueony_editor_native::{
    CellParagraph, CellTextRange, CellVerticalAlignment, PageLength, Paragraph, ReplaceCellText, TableAddress,
    TextPosition, open,
};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[allow(dead_code)]
#[path = "../tests/support/cell_subdivision_fixture.rs"]
mod fixture;

const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwpx, DocumentFormat::Hwp];
const INSTRUCTION: &str = "세 항목을 두 줄로 나눠 주세요";

/// What the synthetic port saw of its strict tool calls.
#[derive(Default)]
struct Seen {
    calls: usize,
    prompt: String,
    tool: String,
    description: String,
    parameters: Value,
    references: bool,
}

/// Records each strict tool call and answers it with fixed arguments.
struct SyntheticGrid {
    reply: String,
    seen: Arc<Mutex<Seen>>,
}

impl StrictToolPort for SyntheticGrid {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
        assert_eq!(request.selection.name(), OPENAI_BOOKMARK_MODEL);
        assert!(!cancellation.is_cancelled());
        assert!(timeout > Duration::ZERO && timeout <= REQUEST_TIMEOUT);
        let mut seen = self.seen.lock().unwrap();
        seen.calls += 1;
        seen.prompt = request.prompt.to_owned();
        seen.tool = tool.name.to_owned();
        seen.description = tool.description.to_owned();
        seen.parameters = tool.parameters;
        seen.references = references.is_some();
        Ok(self.reply.clone())
    }
}

/// Runs the structured edit job for a sealed cell. `approved` is the request the user approved
/// and `sent` the text the job is started with; `reply` is the tool arguments the model returns.
fn ask_grid(
    selection: SubdivisionSelection, approved: &str, sent: &str, reply: &str, seen: &Arc<Mutex<Seen>>,
) -> Result<ModelOutput, ModelFailure> {
    let model = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
    let consent = NetworkConsent::from_user_approval(&model);
    let port: crate::model_job::ports::StrictPort =
        Arc::new(SyntheticGrid { reply: reply.to_owned(), seen: Arc::clone(seen) });
    let key = Arc::new(ApiKey::new("synthetic-key".into()).unwrap());
    ModelJob::spawn_openai_edit_with(
        port, OpenAiEditRequest::ChosenSubdivision(selection, approved.to_owned()), model, sent.to_owned(), consent, key, None,
    ).unwrap().finish().unwrap()
}

fn grid_scope() -> SubdivisionScope {
    SubdivisionScope { tab: 1, workspace: None }
}

fn extension(format: DocumentFormat) -> &'static str {
    match format {
        DocumentFormat::Hwp => "hwp",
        DocumentFormat::Hwpx => "hwpx",
    }
}

fn first_table(bytes: &[u8]) -> TableAddress {
    let mut reader = open();
    let version = reader.open_document(bytes).unwrap();
    reader.tables(version, fixture::BODY).unwrap()[0]
}

/// The product's one-page sources for a `rows` × `columns` split of the "한😀" cell at (0, 0):
/// the shared HWPX fixture, or the HWP body of the Win32 wire test with a second plain table.
fn grid_source(format: DocumentFormat, rows: u16, columns: u16) -> (Vec<u8>, TableAddress) {
    match format {
        DocumentFormat::Hwpx => {
            let bytes = fixture::fixture(if rows > 1 { 9001 } else { 3500 }, false);
            let table = first_table(&bytes);
            (bytes, table)
        }
        DocumentFormat::Hwp => hwp_source(if rows > 1 && columns > 1 { 18000 } else { 17001 }, (rows > 1).then_some(9000)),
    }
}

/// A one-page HWP body with a 2×2 table ("한😀", "옆", "아래", "") and a second 1×2 table ("이웃 표").
/// With `height`, the first row gets that height and the source cell is top-aligned.
fn hwp_source(width: u32, height: Option<u32>) -> (Vec<u8>, TableAddress) {
    let mut editor = open();
    let at = TextPosition { paragraph: fixture::BODY, byte: 0 };
    let blank = editor.create_document().unwrap();
    let body = editor.paste_body(blank, at, at, "\n이웃 닻\n본문 증거").unwrap().version;
    let first = editor.insert_table_with_width(body, at, 2, 2, PageLength(width)).unwrap();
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
    if let Some(height) = height {
        let (width, _) = editor.table_cell_size(version, target).unwrap();
        version = editor.set_table_cell_size(version, target, (width, PageLength(height))).unwrap();
        let centered = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
        let tall = editor.open_document(&centered).unwrap();
        version = editor.set_cell_vertical_alignment(tall, target, CellVerticalAlignment::Top).unwrap();
    }
    (editor.encode_document(version, DocumentFormat::Hwp).unwrap(), first.table)
}

/// A preview over a saved source file, with the table whose cells the test clicks.
struct Opened {
    preview: RefCell<Preview>,
    path: PathBuf,
    source: Vec<u8>,
    table: TableAddress,
    format: DocumentFormat,
    _scratch: tempfile::TempDir,
}

impl Opened {
    fn new(format: DocumentFormat, source: Vec<u8>, table: TableAddress, name: &str) -> Self {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join(format!("{name}.{}", extension(format)));
        std::fs::write(&path, &source).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(path.clone()).unwrap();
        assert_eq!(preview.preferred_format(), format);
        Self { preview: RefCell::new(preview), path, source, table, format, _scratch: scratch }
    }

    /// The grid source of `rows` × `columns` with its (0, 0) cell selected.
    fn grid(format: DocumentFormat, rows: u16, columns: u16, name: &str) -> Self {
        let (source, table) = grid_source(format, rows, columns);
        let opened = Self::new(format, source, table, name);
        assert!(opened.click(0, 0), "{format:?}: the source cell takes the caret");
        opened
    }

    /// Clicks the middle of a plain cell of the table.
    fn click(&self, row: u16, column: u16) -> bool {
        let bounds = {
            let preview = self.preview.borrow();
            let page = preview.page().unwrap();
            let region = page.table_cells.iter()
                .find(|region| (region.table, region.row, region.column) == (self.table, row, column))
                .unwrap_or_else(|| panic!("{:?}: no plain cell ({row}, {column})", self.format));
            region.bounds
        };
        self.preview.borrow_mut().begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).is_some()
    }

    /// Seals the selected cell without a grid, as the menu does before asking the model.
    fn seal(&self) -> SubdivisionSelection {
        self.preview.borrow().capture_agent_chosen_subdivision(grid_scope())
            .unwrap_or_else(|error| panic!("{:?}: the selected cell is not sealed: {error:?}", self.format))
    }

    fn version(&self) -> DocumentVersion {
        self.preview.borrow().document_version()
    }

    fn encoded(&self) -> Vec<u8> {
        let preview = self.preview.borrow();
        let bytes = preview.reference_editor().encode_document(preview.document_version(), self.format);
        bytes.unwrap()
    }

    fn source_is_untouched(&self) -> bool {
        std::fs::read(&self.path).unwrap() == self.source
    }
}

/// The request is one bounded line after the fixed prompt, sent as one strict tool whose only
/// arguments are integer `rows` and `columns` in 1..=8. Nothing of the cell or file is sent, a
/// different or unprefixed request never reaches the port, and a protected cell is refused
/// before any request is built.
#[test]
fn n005_agent_grid_request_is_one_strict_rows_and_columns_tool() {
    let long = "가".repeat(CHOSEN_GRID_INSTRUCTION_CHARS + 1);
    for refused in ["", "   ", "두 줄로\n세 칸", "탭\t포함", "줄\u{2028}구분", long.as_str()] {
        assert!(chosen_grid_prompt(refused).is_none(), "{refused:?}");
    }
    let quoted = "세 항목을 \"두 줄\"로";
    assert_eq!(chosen_grid_prompt(&format!("  {quoted}  ")),
        Some(format!("{}\n사용자 지시: {}", OpenAiResponses::SUBDIVISION_GRID_PROMPT, json!(quoted))));
    let widest = chosen_grid_prompt(&"😀".repeat(CHOSEN_GRID_INSTRUCTION_CHARS)).unwrap();
    assert!(widest.len() <= OpenAiResponses::SUBDIVISION_GRID_PROMPT_BYTES);
    let prompt = chosen_grid_prompt(INSTRUCTION).unwrap();
    assert!(prompt.starts_with(OpenAiResponses::SUBDIVISION_GRID_PROMPT) && prompt.contains(INSTRUCTION));

    for format in FORMATS {
        let case = Opened::grid(format, 2, 3, "chosen-grid");
        let version = case.version();
        let seen = Arc::new(Mutex::new(Seen::default()));
        let Ok(ModelOutput::OpenAiChosenSubdivision(selection, rows, columns)) =
            ask_grid(case.seal(), &prompt, &prompt, r#"{"rows":2,"columns":3}"#, &seen)
            else { panic!("{format:?}: expected the model's grid") };
        assert_eq!((rows, columns), (2, 3), "{format:?}");
        assert_eq!(selection.format(), format);
        assert!(selection.scope() == Some(&grid_scope()), "{format:?}: the scope stays sealed");
        {
            let seen = seen.lock().unwrap();
            assert_eq!(seen.calls, 1, "{format:?}");
            assert_eq!(seen.tool, "split_table_cell_into", "{format:?}");
            assert!(seen.description.contains("rows and columns"), "{format:?}: {}", seen.description);
            assert_eq!(seen.parameters, json!({
                "type": "object",
                "properties": {
                    "rows": {"type": "integer", "enum": [1, 2, 3, 4, 5, 6, 7, 8]},
                    "columns": {"type": "integer", "enum": [1, 2, 3, 4, 5, 6, 7, 8]}
                },
                "required": ["rows", "columns"],
                "additionalProperties": false
            }), "{format:?}");
            assert_eq!(seen.prompt, prompt, "{format:?}: only the approved request is sent");
            assert!(!seen.references, "{format:?}");
            assert!(!seen.prompt.contains("한😀") && !seen.prompt.contains("chosen-grid"), "{format:?}");
        }

        // The job sends only the approved request, and the tool only a request with the fixed start.
        let unsent = Arc::new(Mutex::new(Seen::default()));
        let reply = r#"{"rows":2,"columns":3}"#;
        assert!(matches!(ask_grid(case.seal(), &prompt, "다른 지시", reply, &unsent), Err(ModelFailure::InvalidPrompt)));
        let unprefixed = "세 칸으로 나눠 주세요";
        assert!(matches!(ask_grid(case.seal(), unprefixed, unprefixed, reply, &unsent), Err(ModelFailure::InvalidPrompt)));
        let overlong = format!("{prompt}{}", "가".repeat(400));
        assert!(matches!(ask_grid(case.seal(), &overlong, &overlong, reply, &unsent), Err(ModelFailure::InvalidPrompt)));
        assert_eq!(unsent.lock().unwrap().calls, 0, "{format:?}: refused requests never reach the port");
        assert!(case.preview.borrow().is_current_version(version), "{format:?}: asking is not an edit");
        assert!(case.source_is_untouched(), "{format:?}");

        // A protected cell is refused while sealing, before any request exists.
        let protected = fixture::protect_first_cell(&fixture::fixture(3500, false));
        let protected = match format {
            DocumentFormat::Hwpx => protected,
            DocumentFormat::Hwp => {
                let mut reader = open();
                let version = reader.open_document(&protected).unwrap();
                reader.encode_document(version, DocumentFormat::Hwp).unwrap()
            }
        };
        let table = first_table(&protected);
        let protected = Opened::new(format, protected, table, "protected");
        let _ = protected.click(0, 0);
        assert!(protected.preview.borrow().capture_agent_chosen_subdivision(grid_scope()).is_err(), "{format:?}: protected cell");
        assert!(protected.source_is_untouched(), "{format:?}");
    }
}

/// A 2×3 and a 1×3 reply bind to the sealed cell and pass the same-format copy dry run. The
/// review shows one table cell unit with the chosen grid, and declining it changes nothing.
#[test]
fn n005_agent_model_grid_reviews_as_one_table_cell_split_after_the_copy_dry_run() {
    let prompt = chosen_grid_prompt(INSTRUCTION).unwrap();
    for format in FORMATS {
        for (rows, columns) in [(2u16, 3u16), (1, 3)] {
            let tag = format!("{format:?} {rows}x{columns}");
            let case = Opened::grid(format, rows, columns, "review");
            let (version, before) = (case.version(), case.encoded());
            let seen = Arc::new(Mutex::new(Seen::default()));
            let reply = json!({"rows": rows, "columns": columns}).to_string();
            let Ok(ModelOutput::OpenAiChosenSubdivision(selection, chosen_rows, chosen_columns)) =
                ask_grid(case.seal(), &prompt, &prompt, &reply, &seen)
                else { panic!("{tag}: expected the model's grid") };
            assert_eq!((chosen_rows, chosen_columns), (rows, columns), "{tag}");

            let session = ModelSession::default();
            let target = case.preview.borrow().prepare_agent_chosen_subdivision(selection, chosen_rows, chosen_columns)
                .unwrap_or_else(|error| panic!("{tag}: {error:?}"));
            let (id, text) = session.prepare_subdivision(&case.preview.borrow(), target, Some(&[SubdivisionCall { slot: 0 }]))
                .unwrap_or_else(|error| panic!("{tag}: copy dry run: {error}"));
            assert_eq!(text.changed, 1, "{tag}");
            assert!(text.after.contains(&format!("{rows}행 × {columns}열로 나눕니다.")), "{tag}: {}", text.after);
            let StructureSource::Typed(units) = session.review_outline(id) else { panic!("{tag}: typed structure units") };
            assert_eq!(units.len(), 1, "{tag}");
            assert_eq!(units[0].kind, StructureKind::TableCell, "{tag}");
            assert_eq!(units[0].location, "1쪽 · 1행 1열의 비병합 셀", "{tag}");
            assert_eq!(units[0].before, "셀 1개", "{tag}");
            assert!(units[0].after.starts_with(&format!("{rows}행 × {columns}열")), "{tag}: {}", units[0].after);

            // The dry run ran on a copy: the live document and the source file are unchanged.
            assert!(case.preview.borrow().is_current_version(version), "{tag}: the review is not an edit");
            assert!(case.encoded() == before, "{tag}");
            assert!(case.source_is_untouched(), "{tag}");
            assert!(matches!(session.resolve_document_review(id, Ok(false)), ReviewDecision::Notice(_)), "{tag}");
            assert!(!session.has_review(), "{tag}: declining discards the review");
            assert!(case.preview.borrow().is_current_version(version), "{tag}");
        }
    }
}

/// Replies outside the shared gate, 1×1, extra or missing fields and non-integers are refused by
/// the tool. The local gate refuses the same grids and an unscoped cell takes none. A grid inside
/// the gate that the cell cannot hold is refused by the copy dry run. Nothing changes.
#[test]
fn n005_agent_out_of_range_or_single_cell_grids_are_refused_without_a_change() {
    let prompt = chosen_grid_prompt(INSTRUCTION).unwrap();
    let replies = [
        r#"{"rows":1,"columns":1}"#, r#"{"rows":9,"columns":2}"#, r#"{"rows":2,"columns":9}"#,
        r#"{"rows":0,"columns":3}"#, r#"{"rows":-1,"columns":3}"#, r#"{"rows":70000,"columns":2}"#,
        r#"{"rows":2}"#, r#"{"rows":2,"columns":3,"slot":0}"#, r#"{"rows":"2","columns":"3"}"#,
        r#"{"rows":2.5,"columns":3}"#, r#"{"rows":null,"columns":3}"#, "",
    ];
    for format in FORMATS {
        let case = Opened::grid(format, 2, 3, "refused");
        let (version, before) = (case.version(), case.encoded());
        let seen = Arc::new(Mutex::new(Seen::default()));
        for reply in replies {
            assert!(matches!(ask_grid(case.seal(), &prompt, &prompt, reply, &seen), Err(ModelFailure::InvalidResponse)),
                "{format:?}: {reply}");
            assert!(case.preview.borrow().is_current_version(version), "{format:?}: {reply}");
        }
        assert_eq!(seen.lock().unwrap().calls, replies.len(), "{format:?}: every reply came from the port");

        for (rows, columns) in [(1, 1), (0, 2), (2, 0), (9, 1), (1, 9), (u16::MAX, 2)] {
            assert!(!supports_chosen_subdivision(rows, columns), "{rows}x{columns}");
            let refused = case.preview.borrow().prepare_agent_chosen_subdivision(case.seal(), rows, columns).err();
            assert_eq!(refused, Some(AgentEditError::InvalidRange), "{format:?}: {rows}x{columns}");
        }
        let unscoped = {
            let preview = case.preview.borrow();
            let caret = case.seal().caret;
            let page = preview.page().unwrap().index;
            let sealed = SubdivisionSelection::capture_in_format(preview.reference_editor(), (version, caret), page, None, format);
            sealed.unwrap()
        };
        assert_eq!(unscoped.chosen_grid(2, 3).err(), Some(AgentEditError::InvalidRange), "{format:?}: unscoped");

        let session = ModelSession::default();
        let target = case.preview.borrow().prepare_agent_chosen_subdivision(case.seal(), 8, 8)
            .unwrap_or_else(|error| panic!("{format:?}: 8x8 is inside the shared gate: {error:?}"));
        assert!(session.prepare_subdivision(&case.preview.borrow(), target, Some(&[SubdivisionCall { slot: 0 }])).is_err(),
            "{format:?}: the copy dry run refuses a grid the cell cannot hold");
        assert!(!session.has_review(), "{format:?}");
        assert!(case.preview.borrow().is_current_version(version), "{format:?}");
        assert!(case.encoded() == before, "{format:?}");
        assert!(case.source_is_untouched(), "{format:?}");
    }
}

/// An approved review stays bound to the sealed cell: when the caret moves to another cell, or
/// the document reaches a new version with the same text, the queued apply is refused.
#[test]
fn n005_agent_approval_rechecks_the_sealed_caret_and_version() {
    let prompt = chosen_grid_prompt(INSTRUCTION).unwrap();
    for format in FORMATS {
        let case = Opened::grid(format, 2, 3, "recheck");
        let (version, before) = (case.version(), case.encoded());
        let session = ModelSession::default();
        let seen = Arc::new(Mutex::new(Seen::default()));
        let stage = || {
            let Ok(ModelOutput::OpenAiChosenSubdivision(selection, rows, columns)) =
                ask_grid(case.seal(), &prompt, &prompt, r#"{"rows":2,"columns":3}"#, &seen)
                else { panic!("{format:?}: expected the model's grid") };
            let target = case.preview.borrow().prepare_agent_chosen_subdivision(selection, rows, columns).unwrap();
            let (id, _) = session.prepare_subdivision(&case.preview.borrow(), target, Some(&[SubdivisionCall { slot: 0 }])).unwrap();
            assert!(session.confirmed_subdivision_scope(id).is_none());
            assert!(matches!(session.resolve_document_review(id, Ok(true)), ReviewDecision::Queue), "{format:?}");
            // The window compares this scope with the active tab and workspace before it applies.
            assert!(session.confirmed_subdivision_scope(id) == Some(grid_scope()), "{format:?}");
            id
        };
        let apply = |id| session.apply_document_review(id, &case.preview, Some(1), || false,
            || Err("no paragraph style scope".to_owned()), || Ok(None));

        let id = stage();
        assert!(case.click(0, 1), "{format:?}: another cell");
        assert!(matches!(apply(id), ReviewApplication::Notice(_)), "{format:?}: the caret moved");
        assert!(case.preview.borrow().is_current_version(version), "{format:?}");
        assert!(case.click(0, 0), "{format:?}");

        let id = stage();
        assert!(case.preview.borrow_mut().insert_character('가'), "{format:?}");
        case.preview.borrow_mut().restore_history(false);
        let current = case.version();
        assert!(current != version, "{format:?}: the edit and its undo moved the version");
        assert!(case.encoded() == before, "{format:?}: the undo restored the text");
        assert!(case.click(0, 0), "{format:?}: the same cell and caret");
        assert!(matches!(apply(id), ReviewApplication::Notice(_)), "{format:?}: the version changed");
        assert!(case.preview.borrow().is_current_version(current), "{format:?}");
        assert!(case.encoded() == before, "{format:?}");
        assert!(!session.has_review(), "{format:?}");
        assert!(case.source_is_untouched(), "{format:?}");
    }
}

/// The approved chosen grid applies once through `apply_agent_subdivision`: one revision, the
/// content kept in the first piece, a review of the previous version refused, the source file
/// untouched, and one Undo back to the original encoding.
#[test]
fn n005_agent_chosen_grid_applies_once_with_one_undo_and_keeps_the_source() {
    let prompt = chosen_grid_prompt(INSTRUCTION).unwrap();
    let calls = [SubdivisionCall { slot: 0 }];
    let (rows, columns) = (2u16, 3u16);
    for format in FORMATS {
        let case = Opened::grid(format, rows, columns, "apply");
        let (version, before) = (case.version(), case.encoded());
        let cell = case.seal().caret.paragraph;
        // A second review of the same cell and version, approved outside the queue.
        let stale: crate::agent_review::SubdivisionReview = {
            let preview = case.preview.borrow();
            let target = preview.prepare_agent_chosen_subdivision(case.seal(), rows, columns).unwrap();
            let (review, _) = preview.propose_agent_subdivision(target, Some(&calls[..])).unwrap();
            review
        };

        let session = ModelSession::default();
        let seen = Arc::new(Mutex::new(Seen::default()));
        let reply = json!({"rows": rows, "columns": columns}).to_string();
        let Ok(ModelOutput::OpenAiChosenSubdivision(selection, chosen_rows, chosen_columns)) =
            ask_grid(case.seal(), &prompt, &prompt, &reply, &seen)
            else { panic!("{format:?}: expected the model's grid") };
        let target = case.preview.borrow().prepare_agent_chosen_subdivision(selection, chosen_rows, chosen_columns).unwrap();
        let (id, _) = session.prepare_subdivision(&case.preview.borrow(), target, Some(&calls[..])).unwrap();
        assert!(matches!(session.resolve_document_review(id, Ok(true)), ReviewDecision::Queue), "{format:?}");
        let apply = |id| session.apply_document_review(id, &case.preview, Some(1), || false,
            || Err("no paragraph style scope".to_owned()), || Ok(None));
        assert!(matches!(apply(id), ReviewApplication::Changed), "{format:?}: {:?}", case.preview.borrow().notice());
        assert!(matches!(apply(id), ReviewApplication::Ignored), "{format:?}: one apply per approval");

        let changed = case.version();
        assert_eq!((changed.document, changed.revision), (version.document, version.revision + 1), "{format:?}: one revision");
        {
            let preview = case.preview.borrow();
            let page = preview.page().unwrap();
            let regions = page.table_cells.iter().chain(&page.merged_cells).filter(|region| region.table == case.table).count();
            assert_eq!(regions, usize::from(rows * columns) + 3, "{format:?}: pieces and spanning neighbors");
            let editor = preview.reference_editor();
            assert_eq!(editor.cell_paragraph(changed, cell), Ok("한😀"), "{format:?}: the content stays in the first piece");
            for (row, column) in [(0, 1), (1, 0), (1, 2)] {
                assert_eq!(editor.cell_paragraph(changed, CellParagraph { row, column, ..cell }), Ok(""), "{format:?}: ({row}, {column})");
            }
        }

        let _ = case.click(0, 0);
        assert!(case.preview.borrow_mut().apply_agent_subdivision(stale.approve()).is_err(), "{format:?}: a stale approval");
        assert!(case.preview.borrow().is_current_version(changed), "{format:?}");
        assert!(case.source_is_untouched(), "{format:?}: the edit stays in memory");

        case.preview.borrow_mut().restore_history(false);
        let undone = case.version();
        assert!(undone != changed, "{format:?}");
        assert!(case.encoded() == before, "{format:?}: one Undo restores the original encoding");
        case.preview.borrow_mut().restore_history(false);
        assert!(case.preview.borrow().is_current_version(undone), "{format:?}: the apply was one history entry");
        assert_eq!(case.preview.borrow().notice(), Some("이동할 편집 이력이 없습니다."), "{format:?}");
        assert!(case.source_is_untouched(), "{format:?}");
    }
}
