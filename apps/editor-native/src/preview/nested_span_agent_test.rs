//! G132 agent: the merge of one row range and the split of one merged cell in a nested table,
//! through an injected strict tool port, the copy proof, the review queue and one undoable apply.

use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
use std::time::Duration;

use jueony_editor_native::{DocumentError, Jueony,
    model_runtime::{ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection,
        NetworkConsent, OPENAI_BOOKMARK_MODEL, OpenAiResponses, StrictTool, StrictToolPort}};

use crate::agent_edit_controller::ReviewApplication;
use crate::model_job::{ModelJob, ModelOutput, OpenAiEditRequest};
use crate::model_session::ModelSession;
use crate::review_structure::{StructureKind, StructureSource};

use super::*;

const FIXTURE: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/g132-nested-span.hwpx"));
const MERGE: TableSpanEdit = TableSpanEdit::Merge { start: (0, 0), end: (0, 1) };
const SPLIT: TableSpanEdit = TableSpanEdit::Split { cell: (0, 0) };

fn scope() -> NextStyleScope {
    (crate::document_tabs::DocumentTabId::new(1), Some((Some(serde_json::from_str("1").unwrap()), 1)))
}

fn other_scope() -> NextStyleScope {
    (crate::document_tabs::DocumentTabId::new(2), Some((Some(serde_json::from_str("1").unwrap()), 1)))
}

/// The nested table path of the "왼쪽" cell, as the boundary tests hit it.
fn nested_path(editor: &Jueony, version: DocumentVersion) -> CellTablePath {
    let page = editor.page_layout(version, 0..1).unwrap();
    let mark = page.pages[0].text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
    let (path, _, _) = editor.cell_view_resolver(version).unwrap()
        .hit(0, mark.x + mark.width / 2.0, mark.y + mark.height / 2.0).unwrap();
    assert_eq!(path.owners().len(), 1);
    path
}

/// Writes the flat source for a merge and the merged source for a split, in `format`.
fn source(folder: &std::path::Path, format: DocumentFormat, split: bool) -> (PathBuf, Vec<u8>) {
    let mut author = jueony_editor_native::open();
    let seed = author.open_document(FIXTURE).unwrap();
    let version = if split {
        let path = nested_path(&author, seed);
        author.edit_nested_table_span(seed, &path, MERGE).unwrap()
    } else {
        seed
    };
    let bytes = author.encode_document(version, format).unwrap();
    let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
    let path = folder.join(format!("{}.{extension}", if split { "merged" } else { "flat" }));
    std::fs::write(&path, &bytes).unwrap();
    (path, bytes)
}

/// Clicks "왼쪽", then selects the two cells of the first row for a merge or keeps the caret for a split.
fn select(preview: &mut Preview, split: bool) {
    let rect = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
    assert!(preview.begin_text_drag(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0).is_some());
    if !split {
        let (path, _) = preview.cell_view_location().expect("a nested cell view");
        let (anchor, focus) = (CellCoordinate { row: 0, column: 0 }, CellCoordinate { row: 0, column: 1 });
        assert!(preview.set_cell_view(path, CellViewLocation::Block { anchor, focus }).is_some());
    }
}

fn open_selected(path: &std::path::Path, split: bool) -> Preview {
    let mut preview = Preview::new().unwrap();
    preview.open_file(path.to_owned()).unwrap();
    select(&mut preview, split);
    preview
}

/// A synthetic OpenAI strict tool port. It checks the fixed wire and answers with `reply`.
struct SlotPort {
    calls: Arc<AtomicUsize>,
    split: bool,
    reply: &'static str,
}

impl StrictToolPort for SlotPort {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        let (prompt, name, description) = OpenAiResponses::nested_span_wire(self.split);
        assert_eq!((request.prompt, tool.name, tool.description), (prompt, name, description));
        assert_eq!(request.selection.name(), OPENAI_BOOKMARK_MODEL);
        assert!(references.is_none(), "the nested cells must not travel as reference data");
        assert_eq!(tool.parameters, serde_json::json!({
            "type": "object", "properties": {"slot": {"type": "integer", "enum": [0]}},
            "required": ["slot"], "additionalProperties": false
        }));
        assert!(!cancellation.is_cancelled() && timeout > Duration::ZERO);
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(self.reply.to_owned())
    }
}

/// Sends the sealed review through the model job over the injected port.
fn confirm(review: NestedSpanReview, reply: &'static str, calls: &Arc<AtomicUsize>) -> Result<NestedSpanReview, ModelFailure> {
    let selection = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
    let split = review.splits();
    let request = OpenAiEditRequest::NestedSpan(review);
    let prompt = request.prompt().to_owned();
    let port: crate::model_job::ports::StrictPort = Arc::new(SlotPort { calls: Arc::clone(calls), split, reply });
    let job = ModelJob::spawn_openai_edit_with(port, request, selection.clone(), prompt,
        NetworkConsent::from_user_approval(&selection), Arc::new(ApiKey::new("synthetic-key".into()).unwrap()), None,
    ).unwrap();
    match job.finish().unwrap() {
        Ok(ModelOutput::OpenAiNestedSpan(review)) => Ok(review),
        Ok(_) => panic!("the nested span job returned another output"),
        Err(failure) => Err(failure),
    }
}

fn prepare(preview: &Preview, split: bool) -> NestedSpanReview {
    preview.prepare_agent_nested_span(scope(), split)
        .unwrap_or_else(|error| panic!("copy proof of the nested span edit (split {split}): {error:?}"))
}

#[test]
fn g132_agent_nested_merge_and_split_run_over_an_injected_port_in_both_formats() {
    let folder = tempfile::tempdir().unwrap();
    let mut reader = jueony_editor_native::open();
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        for (split, edit) in [(false, MERGE), (true, SPLIT)] {
            let (path, bytes) = source(folder.path(), format, split);
            let preview = open_selected(&path, split);
            let original = preview.version;
            let original_bytes = preview.editor.encode_document(original, format).unwrap();
            let table = nested_path(&preview.editor, original);
            // The other edit of the same selection is not offered.
            assert!(preview.capture_agent_nested_span(scope(), !split).is_err(), "{format:?} split {split}");
            assert!(preview.capture_agent_nested_span((None, None), split).is_err());
            let review = prepare(&preview, split);
            assert_eq!((review.splits(), review.edit()), (split, edit));

            // A reply with another slot or a malformed call is refused and changes nothing.
            let calls = Arc::new(AtomicUsize::new(0));
            for reply in [r#"{"slot":1}"#, r#"{"slot":0,"edit":"merge"}"#, "not json"] {
                assert!(matches!(confirm(prepare(&preview, split), reply, &calls), Err(ModelFailure::InvalidResponse)),
                    "{format:?} split {split}: {reply}");
            }
            drop(review);
            assert_eq!(calls.load(Ordering::Relaxed), 3);
            assert_eq!(preview.version, original);
            assert_eq!(preview.editor.encode_document(original, format).unwrap(), original_bytes);

            // The confirmed review reaches the review queue with one table cell unit.
            let review = confirm(prepare(&preview, split), r#"{"slot":0}"#, &calls).unwrap();
            let session = ModelSession::default();
            let (id, comparison) = session.prepare_nested_span(&preview, scope(), review)
                .unwrap_or_else(|error| panic!("{format:?} split {split}: staging: {error}"));
            assert!(comparison.after.contains("부모 셀"), "{}", comparison.after);
            assert!(comparison.after.contains(if split { "기존 격자로 분할" } else { "병합 셀 1개" }));
            let StructureSource::Typed(units) = session.review_outline(id) else { panic!("typed structure units") };
            let [unit] = units.as_slice() else { panic!("one structure unit, got {}", units.len()) };
            assert_eq!(unit.kind, StructureKind::TableCell);
            session.confirm_review(id).unwrap().unwrap();

            // One undoable apply.
            let live = std::cell::RefCell::new(preview);
            let applied = session.apply_document_review(id, &live, Some(1), || false, || Ok(scope()), || Ok(None));
            assert!(matches!(applied, ReviewApplication::Changed), "{format:?} split {split}: apply");
            let mut preview = live.into_inner();
            assert_eq!(preview.version.revision, original.revision + 1);
            assert!(!preview.editor.can_edit_nested_table_span(preview.version, &table, edit));
            let live_layout = preview.editor.page_layout(preview.version, 0..1).unwrap();
            let output = folder.path().join(format!("applied-{split}.{}", path.extension().unwrap().to_string_lossy()));
            preview.save_new_file(output.clone()).unwrap();
            let saved = reader.open_file(output).unwrap();
            assert_eq!(reader.page_layout(saved, 0..1).unwrap(), live_layout, "{format:?} split {split}: reopen");
            assert!(!reader.can_edit_nested_table_span(saved, &table, edit));
            preview.restore_history(false);
            assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);
            assert_eq!(std::fs::read(&path).unwrap(), bytes, "{format:?} split {split}: the source file");
        }
    }
}

#[test]
fn g132_agent_nested_span_rechecks_approval_and_keeps_the_source_in_both_formats() {
    let folder = tempfile::tempdir().unwrap();
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        for split in [false, true] {
            let (path, bytes) = source(folder.path(), format, split);
            let mut preview = open_selected(&path, split);
            let original = preview.version;
            let original_bytes = preview.editor.encode_document(original, format).unwrap();
            let unchanged = |preview: &Preview| {
                assert_eq!(preview.version, original, "{format:?} split {split}");
                assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);
                assert_eq!(std::fs::read(&path).unwrap(), bytes, "{format:?} split {split}: the source file");
            };

            // Another scope or another selection must not consume the approval.
            let review = prepare(&preview, split);
            assert_eq!(preview.apply_agent_nested_span(other_scope(), review), Err(AgentEditError::ChangedContext));
            let review = prepare(&preview, split);
            let (table, _) = preview.cell_view_location().unwrap();
            let other = CellCoordinate { row: 1, column: 1 };
            assert!(preview.set_cell_view(table, CellViewLocation::Block { anchor: other, focus: other }).is_some());
            assert!(preview.check_agent_nested_span(scope(), &review).is_err(), "{format:?} split {split}: selection");
            assert!(preview.apply_agent_nested_span(scope(), review).is_err());
            unchanged(&preview);
            select(&mut preview, split);

            // Another editor of the same file must not consume the approval.
            let review = prepare(&preview, split);
            let mut second = open_selected(&path, split);
            let second_version = second.version;
            assert_eq!(second.apply_agent_nested_span(scope(), review), Err(AgentEditError::ChangedContext));
            assert_eq!(second.version, second_version);

            // A source that turns read-only refuses the apply.
            let review = prepare(&preview, split);
            let writable = std::fs::metadata(&path).unwrap().permissions();
            let mut readonly = writable.clone();
            readonly.set_readonly(true);
            std::fs::set_permissions(&path, readonly).unwrap();
            let result = preview.apply_agent_nested_span(scope(), review);
            std::fs::set_permissions(&path, writable).unwrap();
            assert_eq!(result, Err(AgentEditError::ProtectedRange));
            unchanged(&preview);

            // A failed copy proof leaves the document, its history and the source unchanged.
            let review = prepare(&preview, split);
            let saved = std::cell::Cell::new(false);
            let result = preview.apply_agent_nested_span_with_save(scope(), review, |_copy, _version, _path| {
                saved.set(true);
                Err(AgentEditError::PreflightSave)
            });
            assert!(saved.get(), "{format:?} split {split}: the copy proof must reach the save");
            assert_eq!(result, Err(AgentEditError::PreflightSave));
            unchanged(&preview);
            assert_eq!(preview.editor.undo(preview.version), Err(DocumentError::HistoryUnavailable));

            // The first approval applies once, and an approval of the old revision is stale.
            let first = prepare(&preview, split);
            let stale = prepare(&preview, split);
            assert_eq!(preview.apply_agent_nested_span(scope(), first), Ok(true));
            assert_eq!(preview.version.revision, original.revision + 1);
            let applied = preview.version;
            assert_eq!(preview.apply_agent_nested_span(scope(), stale), Err(AgentEditError::ChangedContext));
            assert_eq!(preview.version, applied);
            preview.restore_history(false);
            assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);
            assert_eq!(std::fs::read(&path).unwrap(), bytes, "{format:?} split {split}: the source file");
        }
    }
}
