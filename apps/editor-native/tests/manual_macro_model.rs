#![cfg(windows)]
use jueony_editor_native::{
    DocumentFormat, Paragraph, ParagraphAlignment, ReplaceText, TextRange,
    macro_replay::{BodySelectionProposal, DocumentMacro, manual_model::*},
    macro_store::MacroStore,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};

#[test]
fn masked_manual_plan_replays_local_recipe_only_after_edit_approval() {
    let scratch = tempfile::tempdir().unwrap();
    let mut workspaces = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
        WorkspaceCommand::CreateWorkspace { name: "local-workspace-only" },
    ).unwrap() else { panic!("workspace") };
    let store = MacroStore::open(scratch.path()).unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let range = TextRange { paragraph, bytes: 0..1 };
    for (format, suffix) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        for align in [false, true] {
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let seed = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "A private source",
            }).unwrap();
            let name = format!("private-definition-{align}-{suffix}");
            let source = scratch.path().join(format!("{name}.{suffix}"));
            editor.save_new_file(seed, source.clone()).unwrap();
            let original = std::fs::read(&source).unwrap();
            let recipe = if align {
                DocumentMacro::align_paragraph(&editor, seed, paragraph, ParagraphAlignment::Right).unwrap()
            } else {
                let mut recipe = DocumentMacro::default();
                let proposal = BodySelectionProposal::preview(&editor, seed, range.clone(), "A", "private replacement").unwrap();
                recipe.record_approved_body(&mut editor, seed, proposal.approve()).unwrap();
                recipe
            };
            store.save_recording(workspace, &name, &recipe).unwrap();
            let version = editor.open_file(source.clone()).unwrap();
            let context = ManualContext { workspace, tab: 41, version, format, target: if align {
                ManualTarget::Alignment(paragraph)
            } else {
                ManualTarget::Body(range.clone())
            } };
            let prepare = |editor: &_| PreparedManualRequest::prepare(&store, &name, editor, context.clone()).unwrap();
            drop(prepare(&editor));
            let transmission = prepare(&editor).approve_transmission();
            let wire = transmission.wire_plan(&store, &editor, &context).unwrap();
            let expected = if align {
                r#"{"steps":[{"command":"align","slot":1,"alignment":"right"}]}"#
            } else {
                r#"{"steps":[{"command":"replace","slot":1}]}"#
            };
            assert_eq!(wire, expected);
            let invalid_plans = [
                wire.replace("\"slot\":1", "\"slot\":2"),
                wire.replace("\"slot\":1", "\"slot\":1,\"target\":0"),
                wire.replace(if align { "\"right\"" } else { "\"replace\"" }, if align { "\"left\"" } else { "\"delete\"" }),
            ];
            for invalid in invalid_plans {
                assert!(matches!(prepare(&editor).approve_transmission().accept_response(&invalid, &store, &editor, &context),
                    Err(ManualModelError::InvalidPlan)));
            }
            let review = transmission.accept_response(&wire, &store, &editor, &context).unwrap();
            drop(review);
            let mut other_tab = context.clone();
            other_tab.tab += 1;
            let review = prepare(&editor).approve_transmission().accept_response(&wire, &store, &editor, &context).unwrap();
            assert!(matches!(review.approve().apply(&store, &mut editor, &other_tab), Err(ManualModelError::ChangedContext)));
            let review = prepare(&editor).approve_transmission().accept_response(&wire, &store, &editor, &context).unwrap();
            let applied = review.approve().apply(&store, &mut editor, &context).unwrap();
            assert_eq!(applied.revision, version.revision + 1);
            let saved = scratch.path().join(format!("{name}-saved.{suffix}"));
            editor.save_new_file(applied, saved.clone()).unwrap();
            let opened = editor.open_file(saved).unwrap();
            if align {
                assert_eq!(editor.paragraph_alignment(opened, paragraph).unwrap(), ParagraphAlignment::Right);
            } else {
                assert_eq!(editor.paragraph(opened, paragraph).unwrap(), "private replacement private source");
            }
            let undone = editor.undo(applied).unwrap();
            assert_eq!(editor.paragraph(undone, paragraph).unwrap(), "A private source");
            assert!(editor.undo(undone).is_err());
            assert_eq!(std::fs::read(&source).unwrap(), original);
        }
    }
}
