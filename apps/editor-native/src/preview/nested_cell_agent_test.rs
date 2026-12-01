//! N006 agent: the one-line replacement of a nested cell, one and two tables deep, through an
//! injected strict tool port, the copy proof, the review queue and one undoable apply.

use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
use std::time::Duration;

use jueony_editor_native::{DocumentError, Paragraph,
    model_runtime::{ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection,
        NetworkConsent, OPENAI_BOOKMARK_MODEL, OpenAiResponses, StrictTool, StrictToolPort},
    view_preferences::{CellCoordinate, CellTablePath, CellViewLocation, NestedTableOwner}};

use crate::agent_edit_controller::ReviewApplication;
use crate::model_job::{ModelJob, ModelOutput, OpenAiEditRequest};
use crate::model_session::ModelSession;
use crate::review_structure::{StructureKind, StructureSource};

use super::*;

const FIXTURE: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/nested-cell-state.hwpx"));

/// Owners of the depth-one table and of the depth-two table inside it.
const OWNERS: [NestedTableOwner; 2] = [
    NestedTableOwner { cell: CellCoordinate { row: 0, column: 1 }, paragraph: 0, control: 0 },
    NestedTableOwner { cell: CellCoordinate { row: 1, column: 0 }, paragraph: 0, control: 0 },
];

fn scope() -> NextStyleScope {
    (crate::document_tabs::DocumentTabId::new(1), Some((Some(serde_json::from_str("1").unwrap()), 1)))
}

fn other_scope() -> NextStyleScope {
    (crate::document_tabs::DocumentTabId::new(2), Some((Some(serde_json::from_str("1").unwrap()), 1)))
}

/// Places the caret through the painted position of a model cell, as a click does.
fn point(preview: &mut Preview, owners: &[NestedTableOwner], row: u16, column: u16) {
    let root = (0..8).find_map(|index| {
        preview.editor.tables(preview.version, Paragraph { section: 0, index }).ok()?.into_iter().next()
    }).expect("outer table");
    let table = CellTablePath::new(root, owners).unwrap();
    let location = CellViewLocation::Caret { cell: CellCoordinate { row, column }, paragraph: 0, byte: 0 };
    let caret = preview.editor.cell_view_resolver(preview.version).unwrap().caret(&table, location)
        .expect("the cell must be painted");
    assert!(preview.begin_text_drag(caret.x + 1.0, caret.y + caret.height / 2.0).is_some(),
        "row {row} column {column} at depth {} must be selectable", owners.len());
}

fn sources(folder: &std::path::Path) -> Vec<(DocumentFormat, PathBuf, Vec<u8>)> {
    let mut author = jueony_editor_native::open();
    let seed = author.open_document(FIXTURE).unwrap();
    [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")].into_iter().map(|(format, extension)| {
        let bytes = author.encode_document(seed, format).unwrap();
        let path = folder.join(format!("nested-agent.{extension}"));
        std::fs::write(&path, &bytes).unwrap();
        (format, path, bytes)
    }).collect()
}

fn open_at(path: &std::path::Path, owners: &[NestedTableOwner]) -> Preview {
    let mut preview = Preview::new().unwrap();
    preview.open_file(path.to_owned()).unwrap();
    point(&mut preview, owners, 0, 1);
    preview
}

/// A synthetic OpenAI strict tool port. It checks the fixed wire and answers with `reply`.
struct SlotPort {
    calls: Arc<AtomicUsize>,
    reply: &'static str,
}

impl StrictToolPort for SlotPort {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        assert_eq!(request.prompt, OpenAiResponses::NESTED_CELL_TEXT_PROMPT);
        assert_eq!(request.selection.name(), OPENAI_BOOKMARK_MODEL);
        assert!(references.is_none(), "the nested cell text must not travel as reference data");
        assert_eq!((tool.name, tool.description), OpenAiResponses::nested_cell_text_wire());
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
fn confirm(review: NestedCellTextReview, reply: &'static str, calls: &Arc<AtomicUsize>)
    -> Result<NestedCellTextReview, ModelFailure>
{
    let selection = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
    let request = OpenAiEditRequest::NestedCellText(review);
    let prompt = request.prompt().to_owned();
    let port: crate::model_job::ports::StrictPort = Arc::new(SlotPort { calls: Arc::clone(calls), reply });
    let job = ModelJob::spawn_openai_edit_with(port, request, selection.clone(), prompt,
        NetworkConsent::from_user_approval(&selection), Arc::new(ApiKey::new("synthetic-key".into()).unwrap()), None,
    ).unwrap();
    match job.finish().unwrap() {
        Ok(ModelOutput::OpenAiNestedCellText(review)) => Ok(review),
        Ok(_) => panic!("the nested cell text job returned another output"),
        Err(failure) => Err(failure),
    }
}

fn prepare(preview: &Preview, replacement: &str) -> NestedCellTextReview {
    let target = preview.capture_agent_nested_cell_text(scope()).unwrap();
    preview.prepare_agent_nested_cell_text(scope(), target, replacement.to_owned())
        .unwrap_or_else(|error| panic!("copy proof of {replacement:?}: {error:?}"))
}

#[test]
fn n006_agent_nested_cell_text_runs_over_an_injected_port_at_depth_one_and_two_in_both_formats() {
    let folder = tempfile::tempdir().unwrap();
    let mut reader = jueony_editor_native::open();
    for (format, path, bytes) in sources(folder.path()) {
        for owners in [&OWNERS[..1], &OWNERS[..]] {
            let depth = owners.len();
            let preview = open_at(&path, owners);
            let original = preview.version;
            let original_bytes = preview.editor.encode_document(original, format).unwrap();
            let target = preview.capture_agent_nested_cell_text(scope())
                .unwrap_or_else(|error| panic!("{format:?} depth {depth}: capture: {error:?}"));
            assert_eq!(target.source(), "오른쪽");
            let address = target.address().clone();
            assert_eq!(address.path.len(), depth + 1);
            // Only a selected workspace and document tab may seal the cell.
            assert!(preview.capture_agent_nested_cell_text((None, None)).is_err());

            // Replacements outside the manual bound never reach the model.
            let long = "가".repeat(65);
            for refused in ["오른쪽", "", "두  칸", " 앞", "깊은 🙂", "줄\n바꿈", long.as_str()] {
                let target = preview.capture_agent_nested_cell_text(scope()).unwrap();
                assert_eq!(preview.prepare_agent_nested_cell_text(scope(), target, refused.to_owned()).err(),
                    Some(AgentEditError::InvalidReplacement), "{format:?} depth {depth}: {refused:?}");
            }

            // A reply with another slot or a malformed call is refused and changes nothing.
            let calls = Arc::new(AtomicUsize::new(0));
            for reply in [r#"{"slot":1}"#, r#"{"slot":0,"text":"깊은쪽"}"#, "not json"] {
                assert!(matches!(confirm(prepare(&preview, "깊은쪽"), reply, &calls), Err(ModelFailure::InvalidResponse)),
                    "{format:?} depth {depth}: {reply}");
            }
            assert_eq!(calls.load(Ordering::Relaxed), 3);
            assert_eq!(preview.version, original);
            assert_eq!(preview.editor.encode_document(original, format).unwrap(), original_bytes);

            // The confirmed review reaches the review queue with one table cell unit.
            let review = confirm(prepare(&preview, "깊은쪽"), r#"{"slot":0}"#, &calls).unwrap();
            assert_eq!(calls.load(Ordering::Relaxed), 4);
            let session = ModelSession::default();
            let (id, comparison) = session.prepare_nested_cell_text(&preview, scope(), review)
                .unwrap_or_else(|error| panic!("{format:?} depth {depth}: staging: {error}"));
            assert!(comparison.before.contains("오른쪽") && comparison.after.contains("깊은쪽"));
            assert!(comparison.after.contains(&format!("중첩 깊이 {depth}")), "{}", comparison.after);
            let StructureSource::Typed(units) = session.review_outline(id) else { panic!("typed structure units") };
            let [unit] = units.as_slice() else { panic!("one structure unit, got {}", units.len()) };
            assert_eq!(unit.kind, StructureKind::TableCell);
            assert!(unit.before.contains("오른쪽") && unit.after.contains("깊은쪽"));
            session.confirm_review(id).unwrap().unwrap();

            // One undoable apply.
            let live = std::cell::RefCell::new(preview);
            let applied = session.apply_document_review(id, &live, Some(1), || false, || Ok(scope()), || Ok(None));
            assert!(matches!(applied, ReviewApplication::Changed), "{format:?} depth {depth}: apply");
            let mut preview = live.into_inner();
            assert_eq!(preview.version.revision, original.revision + 1);
            assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("깊은쪽"));
            let output = folder.path().join(format!("applied-{depth}.{}", path.extension().unwrap().to_string_lossy()));
            preview.save_new_file(output.clone()).unwrap();
            let saved = reader.open_file(output).unwrap();
            assert_eq!(reader.nested_cell_text(saved, &address), Ok("깊은쪽"));
            let words = |page: &jueony_editor_native::DocumentPage, word: &str| {
                page.text.iter().filter(|run| run.text == word).count()
            };
            let page = &reader.page_layout(saved, 0..1).unwrap().pages[0];
            assert_eq!((words(page, "오른쪽"), words(page, "깊은쪽")), (2, 1), "{format:?} depth {depth}");
            preview.restore_history(false);
            assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);
            assert_eq!(std::fs::read(&path).unwrap(), bytes, "{format:?} depth {depth}: the source file");
        }
    }
}

#[test]
fn n006_agent_nested_cell_text_rechecks_approval_and_keeps_the_source_in_both_formats() {
    let folder = tempfile::tempdir().unwrap();
    for (format, path, bytes) in sources(folder.path()) {
        let mut preview = open_at(&path, &OWNERS);
        let original = preview.version;
        let original_bytes = preview.editor.encode_document(original, format).unwrap();
        let unchanged = |preview: &Preview| {
            assert_eq!(preview.version, original, "{format:?}");
            assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);
            assert_eq!(std::fs::read(&path).unwrap(), bytes, "{format:?}: the source file");
        };

        let address = preview.capture_agent_nested_cell_text(scope()).unwrap().address().clone();

        // Another scope or another selected cell must not consume the approval.
        let review = prepare(&preview, "깊은쪽");
        assert_eq!(preview.apply_agent_nested_cell_text(other_scope(), review), Err(AgentEditError::ChangedContext));
        let review = prepare(&preview, "깊은쪽");
        point(&mut preview, &OWNERS, 1, 0);
        assert!(preview.check_agent_nested_cell_text(scope(), &review).is_err(), "{format:?}: another cell");
        assert!(preview.apply_agent_nested_cell_text(scope(), review).is_err(), "{format:?}: another cell");
        unchanged(&preview);
        point(&mut preview, &OWNERS, 0, 1);

        // Another editor of the same file must not consume the approval.
        let review = prepare(&preview, "깊은쪽");
        let mut other = open_at(&path, &OWNERS);
        let other_version = other.version;
        assert_eq!(other.apply_agent_nested_cell_text(scope(), review), Err(AgentEditError::ChangedContext));
        assert_eq!(other.version, other_version);

        // A source that turns read-only refuses the apply.
        let review = prepare(&preview, "깊은쪽");
        let writable = std::fs::metadata(&path).unwrap().permissions();
        let mut readonly = writable.clone();
        readonly.set_readonly(true);
        std::fs::set_permissions(&path, readonly).unwrap();
        let result = preview.apply_agent_nested_cell_text(scope(), review);
        std::fs::set_permissions(&path, writable).unwrap();
        assert_eq!(result, Err(AgentEditError::ProtectedRange));
        unchanged(&preview);

        // A failed copy proof leaves the document, its history and the source unchanged.
        let review = prepare(&preview, "깊은쪽");
        let saved = std::cell::Cell::new(false);
        let result = preview.apply_agent_nested_cell_text_with_save(scope(), review, |copy, version, _path| {
            assert_eq!(copy.nested_cell_text(version, &address), Ok("깊은쪽"));
            saved.set(true);
            Err(AgentEditError::PreflightSave)
        });
        assert!(saved.get(), "{format:?}: the copy proof must reach the save");
        assert_eq!(result, Err(AgentEditError::PreflightSave));
        unchanged(&preview);
        assert_eq!(preview.editor.undo(preview.version), Err(DocumentError::HistoryUnavailable));

        // The first approval applies once, and an approval of the old revision is stale.
        let first = prepare(&preview, "깊은쪽");
        let stale = prepare(&preview, "깊은쪽");
        assert_eq!(preview.apply_agent_nested_cell_text(scope(), first), Ok(true));
        assert_eq!(preview.version.revision, original.revision + 1);
        let applied = preview.version;
        assert_eq!(preview.apply_agent_nested_cell_text(scope(), stale), Err(AgentEditError::ChangedContext));
        assert_eq!(preview.version, applied);
        preview.restore_history(false);
        assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "{format:?}: the source file");
    }
}
