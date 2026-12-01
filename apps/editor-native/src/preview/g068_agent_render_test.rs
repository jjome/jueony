//! G068 (NR-17): the render that follows an approved agent edit is separate from the check of a
//! new change. A section tab proposal goes through the model job over an injected port, the
//! local review, the approval with its rechecks and one undoable apply. When the page of the
//! changed document cannot be rendered, the change is not recorded and the page kept on screen is
//! the one rendered before it; an approval never outlives a recovery restore.

use std::{cell::{Cell, RefCell}, fs};

use super::agent_port_harness_test::{ScriptedPort, TAB, approve_section_tabs, propose_section_tabs};
use super::*;
use crate::agent_edit_controller::ReviewApplication;
use crate::model_session::ModelSession;
use jueony_editor_native::{DraftRecovery, model_runtime::{ModelFailure, OpenAiResponses}};

const SLOT: &str = r#"{"slot":0}"#;
const TOOL: &str = "set_section_default_tabs";

fn typed(text: &str) -> Preview {
    let mut preview = Preview::new().unwrap();
    for unit in text.encode_utf16() {
        preview.committed_unit(unit);
    }
    preview
}

/// A spacing other than the current one, inside the reviewed range.
fn other_spacing(current: PageLength) -> PageLength {
    PageLength(if current.0 == 4000 { 6000 } else { 4000 })
}

#[test]
fn g068_agent_render_failure_keeps_the_shown_page_and_both_history_stacks_in_both_formats() {
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("source.{extension}"));
        let mut preview = typed("탭 간격 본문");
        preview.save_new_file(source.clone()).unwrap();
        preview.open_file(source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        // One step to undo and one to redo, so both history stacks hold something.
        preview.caret = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "탭 간격 본문".len() };
        assert!(preview.insert_character('!'));
        assert!(preview.insert_character('?'));
        preview.restore_history(false);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "탭 간격 본문!");
        let (version, section, before) = preview.current_section_tabs().unwrap();
        let goal = other_spacing(before);

        // A failed model call stages nothing.
        let refused = ScriptedPort::failing(ModelFailure::HttpStatus(503));
        let target = preview.capture_agent_section_tabs(TAB, goal).unwrap();
        assert!(matches!(propose_section_tabs(&refused, target), Err(ModelFailure::HttpStatus(503))));

        let port = ScriptedPort::replying(&[SLOT, SLOT]);
        let target = propose_section_tabs(&port, preview.capture_agent_section_tabs(TAB, goal).unwrap()).unwrap();
        assert_eq!(port.calls(), [(OpenAiResponses::SECTION_TABS_PROMPT.to_owned(), TOOL.to_owned())]);
        let page = preview.page().unwrap().clone();
        let caret = preview.caret;
        let selection = preview.selected_bytes().unwrap();
        let dirty = preview.dirty_version();
        let encoded = preview.editor.encode_document(version, format).unwrap();
        let rendered = Cell::new(0);
        assert_eq!(preview.apply_agent_section_tabs_with(TAB, target, |layout, index| {
            validate_page(layout, index)?;
            rendered.set(rendered.get() + 1);
            Err(DocumentError::EngineFailure)
        }), Err(AgentEditError::Engine(DocumentError::EngineFailure)));
        assert_eq!(rendered.get(), 2, "the caret page and the first-page fallback were both rendered and refused");

        // The refused change left no trace: the page shown is the one from before, unchecked.
        assert_eq!(preview.page_with_version(), Some((version, &page)));
        assert_eq!(preview.caret, caret);
        assert_eq!(preview.selected_bytes().unwrap(), selection);
        assert_eq!(preview.dirty_version(), dirty);
        assert_eq!(preview.editor.section_default_tab_spacing(version, section), Ok(before));
        assert_eq!(preview.editor.encode_document(version, format).unwrap(), encoded);
        assert_eq!(preview.editor.history_availability(version), (true, true));
        assert_eq!(fs::read(&source).unwrap(), original);
        preview.restore_history(false);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "탭 간격 본문");
        preview.restore_history(true);
        preview.restore_history(true);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "탭 간격 본문!?");
        preview.restore_history(false);

        // A new proposal for the current revision is reviewed, approved and applied once. Each
        // Undo and Redo above made a new revision, so the change follows the proposal's revision.
        let proposed = preview.version;
        let target = propose_section_tabs(&port, preview.capture_agent_section_tabs(TAB, goal).unwrap()).unwrap();
        let preview = RefCell::new(preview);
        let session = ModelSession::default();
        assert!(matches!(approve_section_tabs(&session, &preview, target), ReviewApplication::Changed));
        let mut preview = preview.into_inner();
        let applied = preview.version;
        assert_eq!(applied.revision, proposed.revision + 1);
        assert_eq!(preview.editor.section_default_tab_spacing(applied, section), Ok(goal));
        let shown = preview.page().unwrap().clone();
        preview.restore_history(false);
        assert_eq!(preview.editor.section_default_tab_spacing(preview.version, section), Ok(before));
        assert_eq!(preview.page(), Some(&page));
        preview.restore_history(true);
        assert_eq!(preview.page(), Some(&shown));
        let copy = scratch.path().join(format!("approved.{extension}"));
        preview.save_new_file(copy.clone()).unwrap();
        let mut reopened = jueony_editor_native::open();
        let version = reopened.open_file(copy).unwrap();
        assert_eq!(reopened.section_default_tab_spacing(version, section), Ok(goal));
        assert_eq!(fs::read(&source).unwrap(), original);
    }
}

#[test]
fn g068_agent_approval_from_before_a_recovery_restore_is_stale_and_a_draft_needs_a_saved_source() {
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("source.{extension}"));
        let recovery = scratch.path().join("drafts");
        fs::create_dir(&recovery).unwrap();
        let mut preview = typed("복구 탭 본문");
        preview.save_new_file(source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        let (_, section, before) = preview.current_section_tabs().unwrap();
        let goal = other_spacing(before);
        let port = ScriptedPort::replying(&[SLOT, SLOT]);
        let from_original = propose_section_tabs(&port, preview.capture_agent_section_tabs(TAB, goal).unwrap()).unwrap();

        let store = DraftRecovery::open(&recovery).unwrap();
        let id = store.publish(None, &preview.recovery_snapshot(preview.version).unwrap()).unwrap();
        let draft = fs::read_dir(&recovery).unwrap().map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|extension| extension == "snapshot")).unwrap();
        let draft_bytes = fs::read(&draft).unwrap();
        preview.restore_untitled(&DraftRecovery::open(&recovery).unwrap().read(&id).unwrap().unwrap()).unwrap();
        let restored = preview.version;
        let page = preview.page().unwrap().clone();
        assert_eq!(preview.preferred_format(), format);

        // The approval made for the original never applies to the restored draft.
        assert_eq!(preview.apply_agent_section_tabs(TAB, from_original), Err(AgentEditError::StaleDocument));
        assert_eq!(preview.page_with_version(), Some((restored, &page)));
        assert_eq!(preview.editor.section_default_tab_spacing(restored, section), Ok(before));
        assert_eq!(preview.editor.history_availability(restored), (false, false));
        // An unsaved draft has no bound source to recheck, so no proposal is captured for it.
        assert!(matches!(preview.capture_agent_section_tabs(TAB, goal), Err(AgentEditError::SourceUnavailable)));

        // Once saved, the restored document takes a new proposal through the whole chain.
        let copy = scratch.path().join(format!("recovered.{extension}"));
        preview.save_new_file(copy.clone()).unwrap();
        let target = propose_section_tabs(&port, preview.capture_agent_section_tabs(TAB, goal).unwrap()).unwrap();
        assert_eq!(port.calls().len(), 2);
        let preview = RefCell::new(preview);
        let session = ModelSession::default();
        assert!(matches!(approve_section_tabs(&session, &preview, target), ReviewApplication::Changed));
        let preview = preview.into_inner();
        assert_eq!(preview.editor.section_default_tab_spacing(preview.version, section), Ok(goal));
        assert_eq!(preview.editor.history_availability(preview.version), (true, false));
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(fs::read(&draft).unwrap(), draft_bytes, "applying never rewrites the recovery draft");
    }
}
