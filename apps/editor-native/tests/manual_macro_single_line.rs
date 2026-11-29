#![cfg(windows)]
use jueony_editor_native::{
    CharacterFormat, DocumentFormat, FontSlant, FontWeight, FormatBodyText, Paragraph,
    ReplaceText, TextPosition, TextRange,
    macro_replay::{BodySelectionProposal, DocumentMacro, manual_model::*},
    macro_store::{MacroStore, MacroStoreError},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};

#[test]
fn plain_line_at_three_carets_replays_through_json_and_masked_ai() {
    let scratch = tempfile::tempdir().unwrap();
    let receiver = scratch.path().join("receiver");
    std::fs::create_dir(&receiver).unwrap();
    let sender = MacroStore::open(scratch.path()).unwrap();
    let receiver = MacroStore::open(&receiver).unwrap();
    let mut workspaces = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
        WorkspaceCommand::CreateWorkspace { name: "합성 한 줄" },
    ).unwrap() else { panic!("workspace") };
    let paragraph = Paragraph { section: 0, index: 0 };
    let neighbor = Paragraph { index: 1, ..paragraph };
    let body = "가🧩나";
    let inserted = "새🙂 줄";

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        for byte in [0, "가🧩".len(), body.len()] {
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let seed = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: body,
            }).unwrap();
            let seed = editor.set_body_character_format(FormatBodyText {
                version: seed, range: TextRange { paragraph, bytes: 0..body.len() },
                format: CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) },
            }).unwrap();
            let seed = editor.split_paragraph(seed, TextPosition { paragraph, byte: body.len() }).unwrap().version;
            let seed = editor.replace_text(ReplaceText {
                version: seed, range: TextRange { paragraph: neighbor, bytes: 0..0 }, replacement: "이웃 문단",
            }).unwrap();
            let name = format!("{ext}-{byte}");
            let file = scratch.path().join(format!("{name}.{ext}"));
            editor.save_new_file(seed, file.clone()).unwrap();
            let original = std::fs::read(&file).unwrap();
            let version = editor.open_file(file.clone()).unwrap();
            let range = TextRange { paragraph, bytes: byte..byte };
            let original_layout = editor.page_layout(version, 0..1).unwrap();
            let original_neighbor = original_layout.pages[0].text.iter().find(|run| run.text.contains("이웃")).unwrap();
            let original_run = original_layout.pages[0].text.iter().find(|run| run.text.contains('가')).unwrap();
            let normal = editor.open_document(&original).unwrap();
            let normal = editor.replace_text(ReplaceText { version: normal, range: range.clone(), replacement: inserted }).unwrap();
            let normal_bytes = editor.encode_document(normal, format).unwrap();
            let normal_saved = editor.open_document(&normal_bytes).unwrap();
            let normal_layout = editor.page_layout(normal_saved, 0..1).unwrap();
            for invalid in ["", "두\n줄", "탭\t", "구분\u{2028}"] {
                assert!(BodySelectionProposal::preview(&editor, version, range.clone(), "", invalid).is_err());
            }
            drop(BodySelectionProposal::preview(&editor, version, range.clone(), "", inserted).unwrap());
            assert_eq!(editor.paragraph(version, paragraph), Ok(body));
            let candidate = BodySelectionProposal::preview(&editor, version, range.clone(), "", inserted).unwrap();
            let mut recording = DocumentMacro::default();
            recording.record_approved_body(&mut editor, version, candidate.approve()).unwrap();
            sender.save_recording(workspace, &name, &recording).unwrap();
            let definition = receiver.save(workspace, &name, "원문", "후").unwrap();
            let json = scratch.path().join(format!("{name}.json"));
            sender.export_manual_recording(workspace, &name, &recording, &json).unwrap();
            let input = std::fs::read(&json).unwrap();
            let import = MacroStore::preview_manual_import(&json, workspace).unwrap();

            assert!(receiver.remove(workspace, &definition).unwrap());
            let replacement = receiver.save(workspace, &name, "새 원문", "새 결과").unwrap();
            assert!(matches!(receiver.import_manual_recording_for_reviewed_definition(&json, workspace, &import, &definition),
                Err(MacroStoreError::ChangedDefinition)));
            assert!(receiver.load_recording(workspace, &name).unwrap().is_none());
            assert_eq!(std::fs::read(&json).unwrap(), input);

            let current_import = MacroStore::preview_manual_import(&json, workspace).unwrap();
            receiver.import_manual_recording_for_reviewed_definition(&json, workspace, &current_import, &replacement).unwrap();
            let reopened = editor.open_file(file.clone()).unwrap();
            let altered = editor.replace_text(ReplaceText {
                version: reopened, range: TextRange { paragraph, bytes: body.len()..body.len() }, replacement: "끝",
            }).unwrap();
            assert!(recording.preview_recorded_body(&editor, altered, range.clone()).is_err());
            let reopened = editor.open_file(file.clone()).unwrap();
            let context = ManualContext { workspace, tab: 1, version: reopened, format, target: ManualTarget::Body(range.clone()) };
            let request = PreparedManualRequest::prepare(&receiver, &name, &editor, context.clone()).unwrap().approve_transmission();
            let plan = request.wire_plan(&receiver, &editor, &context).unwrap();
            assert_eq!(plan, r#"{"steps":[{"command":"insert","slot":1}]}"#);
            let review = request.accept_response(&plan, &receiver, &editor, &context).unwrap();
            let edited = review.approve().apply(&receiver, &mut editor, &context).unwrap();
            assert_eq!(edited.revision, reopened.revision + 1);
            let output = scratch.path().join(format!("{name}-result.{ext}"));
            editor.save_new_file(edited, output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            let (start, end) = body.split_at(byte);
            assert_eq!(editor.paragraph(saved, paragraph).unwrap(), format!("{start}{inserted}{end}"));
            assert_eq!(editor.paragraph(saved, neighbor), Ok("이웃 문단"));
            let layout = editor.page_layout(saved, 0..1).unwrap();
            let inserted_run = layout.pages[0].text.iter().find(|run| run.text.contains('새')).unwrap();
            let typed_run = normal_layout.pages[0].text.iter().find(|run| run.text.contains('새')).unwrap();
            assert_eq!(inserted_run, typed_run);
            let retained = layout.pages[0].text.iter().find(|run| run.text.contains('가')).unwrap();
            assert_eq!((retained.font_weight, retained.font_slant, retained.bounds.height),
                (original_run.font_weight, original_run.font_slant, original_run.bounds.height));
            let neighbor_run = layout.pages[0].text.iter().find(|run| run.text.contains("이웃")).unwrap();
            assert_eq!(neighbor_run, original_neighbor);
            let undone = editor.undo(edited).unwrap();
            assert_eq!(editor.paragraph(undone, paragraph), Ok(body));
            assert!(editor.undo(undone).is_err());
            assert_eq!(std::fs::read(file).unwrap(), original);
        }
    }
}
