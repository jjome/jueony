//! A047 Agent connection: the AI split of one merged cell of a one-page flat table back into the
//! grid its single cells witness, driven the way the `ModelSplitPrimary` menu drives it, without a
//! window.
//!
//! The path is `Preview::capture_agent_split_primary`, the strict `split_primary_merged_cell` tool
//! sent by `ModelJob::spawn_openai_edit_with` over an injected `StrictToolPort`, the returned
//! `ModelOutput::OpenAiSplitPrimary` target reviewed by `ModelSession::prepare_split_primary` (the
//! call the completion makes, with one slot-0 call), approval by `resolve_document_review`, and
//! `apply_document_review`, which runs `Preview::apply_agent_split_primary`.
//!
//! Each case runs on the HWP and the HWPX encoding of the same merged seed, opened from a file
//! that must stay as it was.

use super::*;
use crate::agent_edit_controller::{ReviewApplication, ReviewDecision};
use crate::model_job::{ModelJob, ModelOutput, OpenAiEditRequest, REQUEST_TIMEOUT, ports::StrictPort};
use crate::model_session::ModelSession;
use crate::preview::Preview;
use crate::review_structure::{StructureKind, StructureOperation, StructureSource};
use jueony_editor_native::model_runtime::{
    ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection, NetworkConsent,
    OPENAI_BOOKMARK_MODEL, StrictTool, StrictToolPort,
};
use jueony_editor_native::{
    CellTextPosition, DocumentError, DocumentSourceLocation, FontWeight, PageRect, Paragraph, TableAddress, open,
};
use serde_json::json;
use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
const TOOL: &str = "split_primary_merged_cell";
const PROMPT: &str = "현재 선택한 병합 주 셀의 분할을 제안하세요.";
const GRID: [(u16, u16); 4] = [(0, 0), (0, 1), (1, 0), (1, 1)];
/// 2x2 table with unequal columns (9000 and 12500) and a bold italic cell at (1, 1).
const NARROW: &[u8] = include_bytes!("../tests/fixtures/narrow-table.hwpx");
const NARROW_HOST: Paragraph = Paragraph { section: 0, index: 1 };
/// 2x2 table whose left column is one merged cell over unequal rows (2000 and 2800).
const VERTICAL: &[u8] = include_bytes!("../tests/fixtures/g098-vertical-row.hwpx");

/// One A047 fixture: the merged seed in both formats and what its split must give.
struct Case {
    name: &'static str,
    /// The merged document as each format saves it.
    seeds: Vec<(DocumentFormat, &'static str, Vec<u8>)>,
    /// The merged primary, the grid position the split adds, and an unmerged neighbor.
    owner: (u16, u16),
    added: (u16, u16),
    neighbor: (u16, u16),
    /// The merge direction the review names, where the capture tells it.
    label: fn(DocumentFormat) -> Option<&'static str>,
    /// Checks the split table: every grid cell, the witnessed sizes, and where text and format stay.
    split: fn(&Jueony, DocumentVersion, TableAddress, DocumentFormat),
}

#[test]
fn a047_agent_split_of_merged_lower_row_restores_unequal_columns_in_both_formats() {
    exercise(&narrow_case());
}

#[test]
fn a047_agent_split_of_vertical_merge_restores_unequal_rows_in_both_formats() {
    exercise(&vertical_case());
}

fn exercise(case: &Case) {
    for (format, extension, seed) in &case.seeds {
        let (format, extension) = (*format, *extension);
        let label = format!("{} {format:?}", case.name);
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("a047-{}.{extension}", case.name));
        std::fs::write(&source, seed).unwrap();

        // 1. The strict tool request through the injected port.
        let (mut preview, owner) = open_selected(&source, format, case);
        let table = owner.table;
        let neighbor = cell(table, case.neighbor, 0);
        let opened = preview.document_version();
        let original = encoded(&preview, format);
        let session = ModelSession::default();
        for (arguments, reply) in [
            (r#"{"slot":1}"#, "another slot"),
            (r#"{"slot":0,"row":1,"column":0}"#, "an injected cell address"),
            (r#"{"slot":"0"}"#, "a string slot"),
            ("{", "malformed arguments"),
        ] {
            let target = preview.capture_agent_split_primary().unwrap();
            let (result, sent) = request_split(target, arguments, OPENAI_BOOKMARK_MODEL, OPENAI_BOOKMARK_MODEL);
            assert_eq!(result.err(), Some(ModelFailure::InvalidResponse), "{label}: {reply}");
            assert_eq!(sent, 1, "{label}: {reply}");
            assert!(!session.has_review(), "{label}: {reply}");
            assert_eq!(preview.selected_merged_cell(), Some(owner), "{label}: {reply}");
            assert_unchanged(&preview, opened, &original, format, &format!("{label}: {reply}"));
        }
        // Consent for another model, or another model, never reaches the port.
        for (model, consented, failure) in [
            (OPENAI_BOOKMARK_MODEL, "other-model", ModelFailure::ConsentRequired),
            ("synthetic-model", "synthetic-model", ModelFailure::InvalidModel),
        ] {
            let target = preview.capture_agent_split_primary().unwrap();
            let (result, sent) = request_split(target, r#"{"slot":0}"#, model, consented);
            assert_eq!((result.err(), sent), (Some(failure), 0), "{label}: {model} approved for {consented}");
        }
        assert_unchanged(&preview, opened, &original, format, &format!("{label}: refused requests"));
        let target = agent_target(&preview);

        // 2. Local capture and the checks before review.
        for (at, why) in [(case.added, "the covered position"), (case.neighbor, "an unmerged cell")] {
            let refused = SplitPrimaryTarget::capture(preview.reference_editor(), opened, 0, cell(table, at, 0), format);
            assert_eq!(refused.err(), Some(AgentEditError::ProtectedRange), "{label}: {why}");
        }
        let second = CellParagraph { paragraph: 1, ..owner };
        assert_eq!(SplitPrimaryTarget::capture(preview.reference_editor(), opened, 0, second, format).err(),
            Some(AgentEditError::ProtectedRange), "{label}: a later paragraph");
        // Only one slot-0 call is reviewed.
        let wrong_slot = [SplitPrimaryCall { slot: 1 }];
        let batch = [SplitPrimaryCall { slot: 0 }, SplitPrimaryCall { slot: 0 }];
        let none: [SplitPrimaryCall; 0] = [];
        for (calls, why) in [(&wrong_slot[..], "slot 1"), (&batch[..], "two calls"), (&none[..], "no call")] {
            let staged = session.prepare_split_primary(&preview, preview.capture_agent_split_primary().unwrap(), calls);
            assert!(staged.is_err(), "{label}: {why}");
            assert!(!session.has_review(), "{label}: {why}");
        }
        // A target whose cell is no longer selected is not reviewed.
        let early = preview.capture_agent_split_primary().unwrap();
        click_cell(&mut preview, neighbor);
        assert!(session.prepare_split_primary(&preview, early, &[SplitPrimaryCall { slot: 0 }]).is_err(), "{label}");
        click_merged(&mut preview, owner);
        // The approval splits a same-format copy, saves and reopens it before the live edit.
        check_copy_dry_run(&source, owner, format, case, &label);
        // The review the completion stages for the returned target, with its structure units.
        let (id, text) = session.prepare_split_primary(&preview, target, &[SplitPrimaryCall { slot: 0 }])
            .unwrap_or_else(|error| panic!("{label}: {error}"));
        let location = format!("1쪽 · {}행 {}열", owner.row + 1, owner.column + 1);
        assert_eq!(text.changed, 1, "{label}");
        assert!(text.before.starts_with(&location) && text.before.contains("병합 셀"), "{label}: {}", text.before);
        assert!(text.after.starts_with(&location) && text.after.contains("기존 격자로 분할"), "{label}: {}", text.after);
        let StructureSource::Typed(units) = session.review_outline(id) else {
            panic!("{label}: the split review types its structure units")
        };
        let [unit] = units.as_slice() else { panic!("{label}: expected one structure unit, found {units:?}") };
        assert_eq!((unit.kind, unit.operation), (StructureKind::TableCell, StructureOperation::Replace), "{label}");
        assert_eq!(unit.location, location, "{label}");
        assert!(unit.after.starts_with("기존 격자로 분할"), "{label}: {}", unit.after);
        if let Some(merge) = (case.label)(format) {
            assert_eq!(unit.before, merge, "{label}");
        }
        assert_unchanged(&preview, opened, &original, format, &format!("{label}: review"));

        // 3. Rechecks at approval, each on a fresh view of the same file: after the review, a
        // changed selection or document version refuses the approved split and changes nothing.
        for change in ["selection", "version"] {
            let context = format!("{label}: {change} changed after review");
            let (mut view, merged) = open_selected(&source, format, case);
            let checks = ModelSession::default();
            let target = agent_target(&view);
            let (review, _) = checks.prepare_split_primary(&view, target, &[SplitPrimaryCall { slot: 0 }])
                .unwrap_or_else(|error| panic!("{context}: {error}"));
            assert!(matches!(checks.resolve_document_review(review, Ok(true)), ReviewDecision::Queue), "{context}");
            let before = encoded(&view, format);
            let (version, history) = if change == "selection" {
                click_cell(&mut view, cell(merged.table, case.neighbor, 0));
                (view.document_version(), (false, false))
            } else {
                // A manual split and its Undo give back the same bytes at a later revision, and the
                // merged cell is selected again.
                let reviewed = view.document_version();
                view.edit_table_span(true);
                assert!(view.page().unwrap().merged_cells.is_empty(), "{context}: manual split");
                view.restore_history(false);
                let restored = view.document_version();
                assert_eq!(restored.revision, reviewed.revision + 2, "{context}");
                assert_eq!(encoded(&view, format), before, "{context}");
                click_merged(&mut view, merged);
                (restored, (false, true))
            };
            let (result, view) = apply_review(&checks, review, view);
            let ReviewApplication::Notice(message) = result else { panic!("{context}: the approved split must be refused") };
            assert_eq!(message, AgentEditError::ChangedContext.to_string(), "{context}");
            assert!(!checks.has_review(), "{context}");
            assert_eq!(view.document_version(), version, "{context}");
            assert_eq!(encoded(&view, format), before, "{context}");
            assert_eq!(view.history_menu_availability(), history, "{context}");
        }

        // 4. One undoable apply of the review staged above. A review approved for the merged
        // revision is kept to show that it is refused once the revision changed, even on the
        // same bytes and selection.
        let stale = {
            let target = preview.capture_agent_split_primary().unwrap();
            preview.propose_agent_split_primary(target, &[SplitPrimaryCall { slot: 0 }]).unwrap().0
        };
        assert!(matches!(session.resolve_document_review(id, Ok(true)), ReviewDecision::Queue), "{label}");
        let (applied, mut preview) = apply_review(&session, id, preview);
        assert!(matches!(applied, ReviewApplication::Changed), "{label}: the approved split applies");
        assert!(!session.has_review(), "{label}");
        let split = preview.document_version();
        assert_eq!((split.document, split.revision), (opened.document, opened.revision + 1), "{label}: one revision");
        assert!(preview.selected_merged_cell().is_none(), "{label}");
        assert_eq!(preview.history_menu_availability(), (true, false), "{label}");
        (case.split)(preview.reference_editor(), split, table, format);
        // The new empty cell takes the caret.
        let added = cell(table, case.added, 0);
        click_cell(&mut preview, added);
        let snapshot = preview.text_snapshot().unwrap();
        assert_eq!(snapshot.paragraph, DocumentSourceLocation::Cell(added), "{label}: caret");
        assert_eq!((snapshot.text, snapshot.caret), ("", 0), "{label}: caret");
        assert_eq!(preview.document_version(), split, "{label}");
        // Saved in the same format and reopened, the split stays.
        let split_bytes = encoded(&preview, format);
        let mut reader = open();
        let saved = reader.open_document(&split_bytes).unwrap();
        (case.split)(&reader, saved, table, format);
        // One Undo restores the merged encoding.
        preview.restore_history(false);
        let undone = preview.document_version();
        assert_eq!(encoded(&preview, format), original, "{label}: undo");
        assert_eq!(preview.history_menu_availability(), (false, true), "{label}: undo");
        click_merged(&mut preview, owner);
        assert_eq!(preview.apply_agent_split_primary(stale.approve()).err(), Some(AgentEditError::ChangedContext),
            "{label}: stale revision");
        assert_eq!(preview.document_version(), undone, "{label}: stale revision");
        assert_eq!(encoded(&preview, format), original, "{label}: stale revision");
        // Redo restores the split.
        preview.restore_history(true);
        assert_eq!(encoded(&preview, format), split_bytes, "{label}: redo");
        assert_eq!(preview.history_menu_availability(), (true, false), "{label}: redo");
        drop(preview);

        assert_eq!(std::fs::read(&source).unwrap(), *seed, "{label}: the source file");
    }
}

/// Answers the strict tool with one call's arguments, after checking the request it was sent.
struct SyntheticSplitPort {
    arguments: String,
    calls: Arc<AtomicUsize>,
    caller: std::thread::ThreadId,
}

impl StrictToolPort for SyntheticSplitPort {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        assert_ne!(std::thread::current().id(), self.caller, "the request runs on the model worker");
        assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
        assert_eq!((request.selection.name(), request.prompt), (OPENAI_BOOKMARK_MODEL, PROMPT));
        assert!(references.is_none(), "the split request sends no reference data");
        assert!(!cancellation.is_cancelled());
        assert!(timeout > Duration::ZERO && timeout <= REQUEST_TIMEOUT);
        // One strict function whose only argument is slot 0; no address or document text is sent.
        assert_eq!(tool.name, TOOL);
        assert!(!tool.description.is_empty());
        assert_eq!(tool.parameters, json!({
            "type": "object", "properties": {"slot": {"type": "integer", "enum": [0]}},
            "required": ["slot"], "additionalProperties": false
        }));
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.arguments.clone())
    }
}

/// Runs the split request for `target` as the menu does, with `model` approved as `consented`,
/// over a port that replies `arguments`. Returns the job result and how often the port was called.
fn request_split(
    target: SplitPrimaryTarget, arguments: &str, model: &str, consented: &str,
) -> (Result<ModelOutput, ModelFailure>, usize) {
    let selection = ModelSelection::openai(model.into()).unwrap();
    let consent = NetworkConsent::from_user_approval(&ModelSelection::openai(consented.into()).unwrap());
    let calls = Arc::new(AtomicUsize::new(0));
    let port: StrictPort = Arc::new(SyntheticSplitPort {
        arguments: arguments.into(), calls: Arc::clone(&calls), caller: std::thread::current().id(),
    });
    let request = OpenAiEditRequest::SplitPrimary(target);
    let prompt = request.prompt().to_owned();
    assert_eq!(prompt, PROMPT);
    let key = Arc::new(ApiKey::new("synthetic-key".into()).unwrap());
    let job = ModelJob::spawn_openai_edit_with(port, request, selection, prompt, consent, key, None).unwrap();
    let result = job.finish().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    (result, calls.load(Ordering::SeqCst))
}

/// Captures the selected merged cell and gets it back from one accepted slot-0 call.
fn agent_target(preview: &Preview) -> SplitPrimaryTarget {
    let target = preview.capture_agent_split_primary().unwrap_or_else(|error| panic!("capture: {error:?}"));
    let (result, sent) = request_split(target, r#"{"slot":0}"#, OPENAI_BOOKMARK_MODEL, OPENAI_BOOKMARK_MODEL);
    assert_eq!(sent, 1);
    let Ok(ModelOutput::OpenAiSplitPrimary(target)) = result else {
        panic!("one slot-0 call must return the locally captured target")
    };
    target
}

/// Applies the staged, approved review as the window's apply message does.
fn apply_review(session: &ModelSession, id: usize, preview: Preview) -> (ReviewApplication, Preview) {
    let live = RefCell::new(preview);
    let result = session.apply_document_review(id, &live, Some(1), || false, || unreachable!(), || Ok(None));
    (result, live.into_inner())
}

/// The approval first runs the split on a same-format copy and saves it. A failing copy leaves
/// the live document and its history as they were.
fn check_copy_dry_run(source: &Path, owner: CellParagraph, format: DocumentFormat, case: &Case, label: &str) {
    let mut editor = open();
    let version = editor.open_file(source.to_owned()).unwrap();
    let before = editor.encode_document(version, format).unwrap();
    let target = SplitPrimaryTarget::capture(&editor, version, 0, owner, format)
        .unwrap_or_else(|error| panic!("{label}: copy capture {error:?}"));
    let (review, _) = target.propose(&editor, version, 0, Some(owner), format, &[SplitPrimaryCall { slot: 0 }]).unwrap();
    let mut split_copy = false;
    let refused = review.approve().apply_with_save(&mut editor, version, 0, Some(owner), format, |copy, edited, _| {
        (case.split)(copy, edited, owner.table, format);
        split_copy = true;
        Err(AgentEditError::PreflightSave)
    });
    assert!(split_copy, "{label}: the copy was split before saving");
    assert_eq!(refused.err(), Some(AgentEditError::PreflightSave), "{label}");
    assert_eq!(editor.encode_document(version, format).unwrap(), before, "{label}: failed copy");
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{label}: failed copy");
}

/// Opens `source` in a new editor view and selects its merged primary by clicking it.
fn open_selected(source: &Path, format: DocumentFormat, case: &Case) -> (Preview, CellParagraph) {
    let mut preview = Preview::new().unwrap();
    preview.open_file(source.to_owned()).unwrap();
    assert_eq!(preview.preferred_format(), format);
    // Nothing is captured before a merged cell is selected.
    assert_eq!(preview.capture_agent_split_primary().err(), Some(AgentEditError::InvalidRange));
    let regions = preview.page().unwrap().merged_cells.clone();
    let [region] = regions.as_slice() else { panic!("expected one merged cell, found {regions:?}") };
    assert_eq!((region.row, region.column), case.owner);
    let owner = CellParagraph { table: region.table, row: region.row, column: region.column, paragraph: 0 };
    click_merged(&mut preview, owner);
    (preview, owner)
}

fn click_merged(preview: &mut Preview, owner: CellParagraph) {
    let bounds = preview.page().unwrap().merged_cells.iter()
        .find(|region| (region.table, region.row, region.column) == (owner.table, owner.row, owner.column))
        .expect("the merged cell is drawn").bounds;
    assert!(preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).is_some());
    assert_eq!(preview.selected_merged_cell(), Some(owner));
}

/// Clicks the first caret position of a plain cell, which leaves no merged cell selected.
fn click_cell(preview: &mut Preview, at: CellParagraph) {
    let caret = CellTextPosition { paragraph: at, byte: 0 };
    let rect = preview.reference_editor().cell_caret_rect(preview.document_version(), caret).unwrap();
    assert!(preview.begin_text_drag(rect.x, rect.y + rect.height / 2.0).is_some());
    assert!(preview.selected_merged_cell().is_none());
}

fn encoded(preview: &Preview, format: DocumentFormat) -> Vec<u8> {
    preview.reference_editor().encode_document(preview.document_version(), format).unwrap()
}

fn assert_unchanged(preview: &Preview, version: DocumentVersion, original: &[u8], format: DocumentFormat, context: &str) {
    assert_eq!(preview.document_version(), version, "{context}");
    assert_eq!(encoded(preview, format), original, "{context}");
    assert_eq!(preview.history_menu_availability(), (false, false), "{context}");
}

fn reopen(editor: &mut Jueony, version: DocumentVersion, format: DocumentFormat) -> DocumentVersion {
    let bytes = editor.encode_document(version, format).unwrap();
    editor.open_document(&bytes).unwrap()
}

/// The narrow table with its lower row merged by the public span edit, saved and reopened in each format.
fn narrow_case() -> Case {
    let mut editor = open();
    let fixture = editor.open_document(NARROW).unwrap();
    let seeds = FORMATS.into_iter().map(|(format, extension)| {
        let original = reopen(&mut editor, fixture, format);
        let table = editor.tables(original, NARROW_HOST).unwrap()[0];
        let merged = editor.edit_table_span(original, table, TableSpanEdit::Merge { start: (1, 0), end: (1, 1) }).unwrap();
        let merged = reopen(&mut editor, merged, format);
        (format, extension, editor.encode_document(merged, format).unwrap())
    }).collect();
    Case {
        name: "narrow", seeds, owner: (1, 0), added: (1, 1), neighbor: (0, 1),
        label: |_| Some("가로 병합 셀"), split: check_narrow_split,
    }
}

/// The vertical-row fixture saved and reopened in each format.
fn vertical_case() -> Case {
    let mut editor = open();
    let fixture = editor.open_document(VERTICAL).unwrap();
    let seeds = FORMATS.into_iter().map(|(format, extension)| {
        let merged = reopen(&mut editor, fixture, format);
        (format, extension, editor.encode_document(merged, format).unwrap())
    }).collect();
    Case {
        name: "vertical", seeds, owner: (0, 0), added: (1, 0), neighbor: (0, 1),
        // The review names the vertical merge in both formats.
        label: |_| Some("세로 병합 셀"),
        split: check_vertical_split,
    }
}

fn cell(table: TableAddress, (row, column): (u16, u16), paragraph: usize) -> CellParagraph {
    CellParagraph { table, row, column, paragraph }
}

/// Declared (width, height) of each grid cell in HWP units.
fn sizes(editor: &Jueony, version: DocumentVersion, table: TableAddress) -> [(u32, u32); 4] {
    GRID.map(|at| {
        let (width, height) = editor.table_cell_size(version, cell(table, at, 0)).unwrap();
        (width.0, height.0)
    })
}

/// The one page of the split table: its grid is complete and no merged cell remains.
fn split_page(editor: &Jueony, version: DocumentVersion, table: TableAddress, format: DocumentFormat) -> DocumentPage {
    let mut layout = editor.page_layout(version, 0..1).unwrap();
    assert_eq!(layout.total_pages, 1, "{format:?}");
    let page = layout.pages.remove(0);
    assert!(page.merged_cells.iter().all(|region| region.table != table), "{format:?}: a merged cell remains");
    let mut grid: Vec<_> = page.table_cells.iter().filter(|region| region.table == table)
        .map(|region| (region.row, region.column)).collect();
    grid.sort_unstable();
    assert_eq!(grid, GRID, "{format:?}");
    page
}

fn bounds(page: &DocumentPage, table: TableAddress, (row, column): (u16, u16)) -> PageRect {
    page.table_cells.iter().find(|region| (region.table, region.row, region.column) == (table, row, column))
        .unwrap_or_else(|| panic!("cell ({row}, {column}) is not drawn")).bounds
}

fn holds_center(outer: PageRect, inner: PageRect) -> bool {
    let (x, y) = (inner.x + inner.width / 2.0, inner.y + inner.height / 2.0);
    x >= outer.x && x <= outer.x + outer.width && y >= outer.y && y <= outer.y + outer.height
}

/// Text drawn inside `bounds`, in reading order.
fn text_inside(page: &DocumentPage, bounds: PageRect) -> String {
    let mut runs: Vec<_> = page.text.iter().filter(|run| holds_center(bounds, run.bounds)).collect();
    runs.sort_by(|a, b| a.baseline_y.total_cmp(&b.baseline_y).then(a.bounds.x.total_cmp(&b.bounds.x)));
    runs.into_iter().map(|run| run.text.as_str()).collect()
}

fn check_narrow_split(editor: &Jueony, version: DocumentVersion, table: TableAddress, format: DocumentFormat) {
    // Every grid position is one cell; both paragraphs stay in the first cell and the new cell is empty.
    let texts: [&[&str]; 4] = [&["ㄱ🙂 왼쪽"], &["오른쪽"], &["둘째 왼쪽", "표😀서식"], &[""]];
    for (at, paragraphs) in GRID.into_iter().zip(texts) {
        for (index, text) in paragraphs.iter().enumerate() {
            assert_eq!(editor.cell_paragraph(version, cell(table, at, index)), Ok(*text), "{format:?} {at:?} paragraph {index}");
        }
        assert!(editor.cell_paragraph(version, cell(table, at, paragraphs.len())).is_err(), "{format:?} {at:?}");
    }
    let page = split_page(editor, version, table, format);
    // The unequal widths are the ones the unmerged upper cells witness.
    let sizes = sizes(editor, version, table);
    assert_ne!(sizes[0].0, sizes[1].0, "{format:?}");
    assert_eq!([sizes[2].0, sizes[3].0], [sizes[0].0, sizes[1].0], "{format:?}");
    assert_eq!(sizes[2].1, sizes[3].1, "{format:?}");
    if format == DocumentFormat::Hwpx {
        assert_eq!(sizes, [(9000, 282), (12500, 282), (9000, 282), (12500, 282)]);
    }
    // The bold format stays on the first cell's second paragraph; the new cell draws nothing.
    let first = bounds(&page, table, (1, 0));
    let bold: Vec<_> = page.text.iter().filter(|run| run.font_weight == FontWeight::Bold).collect();
    assert_eq!(bold.iter().map(|run| run.text.as_str()).collect::<String>(), "표😀서식", "{format:?}");
    assert!(bold.iter().all(|run| holds_center(first, run.bounds)), "{format:?}");
    assert!(text_inside(&page, bounds(&page, table, (1, 1))).is_empty(), "{format:?}");
}

fn check_vertical_split(editor: &Jueony, version: DocumentVersion, table: TableAddress, format: DocumentFormat) {
    // Every grid position is one cell with one paragraph; the text stays in the first cell.
    for (at, text) in GRID.into_iter().zip(["병합🙂", "위🦀", "", "아래🗑"]) {
        assert_eq!(editor.cell_paragraph(version, cell(table, at, 0)), Ok(text), "{format:?} {at:?}");
        assert!(editor.cell_paragraph(version, cell(table, at, 1)).is_err(), "{format:?} {at:?}");
    }
    let page = split_page(editor, version, table, format);
    // Each restored row takes the unequal height its unmerged right cell witnesses.
    let sizes = sizes(editor, version, table);
    assert_eq!((sizes[0].1, sizes[2].1), (sizes[1].1, sizes[3].1), "{format:?}");
    assert_ne!(sizes[0].1, sizes[2].1, "{format:?}");
    assert_eq!(sizes[0].0, sizes[2].0, "{format:?}");
    if format == DocumentFormat::Hwpx {
        assert_eq!(sizes, [(20977, 2000), (20977, 2000), (20977, 2800), (20977, 2800)]);
    }
    assert!(text_inside(&page, bounds(&page, table, (0, 0))).contains("병합"), "{format:?}");
    assert!(text_inside(&page, bounds(&page, table, (1, 0))).is_empty(), "{format:?}");
}
