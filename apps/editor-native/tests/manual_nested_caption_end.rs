#![cfg(windows)]

#[allow(dead_code)]
mod fixture {
    include!("support/nested_caption_audit_fixture.rs");
}

use jueony_editor_native::{
    DocumentFormat, NestedCaptionDirection, NestedVerticalCaption, macro_replay::NestedCaptionProposal,
    macro_store::MacroStore, workspaces::{WorkspaceCommand, WorkspaceStore},
};

#[test]
fn korean_caption_recording_hwp_hwpx() {
    let scratch = tempfile::tempdir().unwrap();
    let workspaces = scratch.path().join("workspaces");
    let macros = scratch.path().join("macros");
    std::fs::create_dir(&workspaces).unwrap();
    std::fs::create_dir(&macros).unwrap();
    let mut workspaces = WorkspaceStore::open(&workspaces).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
    let workspace = workspaces.state().active_workspace().unwrap();
    let store = MacroStore::open(&macros).unwrap();
    let mut editor = jueony_editor_native::open();
    let cases = [
        (fixture::nested_top_emoji_caption(), "Nested 🍎proof", "Nested 🍎proofx"),
        (fixture::nested_top_hangul_caption(), "과일 표 🍎 설명서", "과일 표 🍎 설명서가"),
        (fixture::nested_top_hangul_caption(), "과일 표 🍎 설명서", "과일 표 🍎 설명"),
        (fixture::nested_spaced_bottom_caption(), "Nested proof", "Nested proofx"),
        (fixture::nested_spaced_bottom_caption(), "Nested proof", "Nested proo"),
    ];
    let direction = NestedCaptionDirection::Vertical(NestedVerticalCaption::Top);

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        for (index, (fixture, before, after)) in cases.iter().enumerate() {
            let name = format!("{ext}-{index}");
            let definition = store.save(workspace, &name, "old", "new").unwrap();
            let sample = editor.open_document(fixture).unwrap();
            let bytes = editor.encode_document(sample, format).unwrap();
            let source = scratch.path().join(format!("{name}-source.{ext}"));
            let twin = scratch.path().join(format!("{name}-twin.{ext}"));
            std::fs::write(&source, &bytes).unwrap();
            std::fs::write(&twin, &bytes).unwrap();
            let version = editor.open_file(source.clone()).unwrap();
            let snapshot = editor.encode_document(version, format).unwrap();
            let cells = editor.find_nested_cell_text(version, "왼쪽").unwrap();
            let address = cells.matches[0].address().clone();
            let bottom = index >= 3;
            let preview = if bottom { NestedCaptionProposal::preview_bottom } else { NestedCaptionProposal::preview };
            let proposal = |editor: &jueony_editor_native::Jueony| preview(editor, version, 0, &address, format, (*after).into()).unwrap();
            assert_eq!(proposal(&editor).review(), (*before, *after));
            assert_eq!(proposal(&editor).approve().apply(&mut editor, version, &address,
                Some(|_: &jueony_editor_native::macro_replay::DocumentMacro| Err("publisher closed"))),
                Ok(Err("publisher closed")));
            assert_eq!(editor.encode_document(version, format).unwrap(), snapshot);
            assert!(editor.undo(version).is_err());

            proposal(&editor).approve().apply(&mut editor, version, &address,
                Some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                    store.save_reviewed_recording(&definition, None, recipe)
                })).unwrap().unwrap();
            let recipe = store.load_recording(workspace, &name).unwrap().unwrap();
            let target = editor.open_file(twin.clone()).unwrap();
            let foreign_format = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
            let top_replay = jueony_editor_native::macro_replay::DocumentMacro::preview_recorded_nested_caption;
            let bottom_replay = jueony_editor_native::macro_replay::DocumentMacro::preview_recorded_bottom_caption;
            let replay = if bottom {
                assert!(top_replay(&recipe, &editor, target, 0, &address, format).is_err());
                bottom_replay
            } else {
                assert!(bottom_replay(&recipe, &editor, target, 0, &address, format).is_err());
                top_replay
            };
            assert!(replay(&recipe, &editor, target, 0, &address, foreign_format).is_err());
            if bottom {
                let recording = macros.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
                let bytes = std::fs::read(&recording).unwrap();
                let mut forged: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                let entry = forged["definitions"].as_array_mut().unwrap().iter_mut()
                    .find(|entry| entry["name"] == name).unwrap();
                let value = &mut entry["recipe"]["commands"][0]["evidence"][0];
                *value = serde_json::json!(value.as_u64().unwrap() ^ 1);
                std::fs::write(&recording, serde_json::to_vec(&forged).unwrap()).unwrap();
                let forged = store.load_recording(workspace, &name).unwrap().unwrap();
                assert!(replay(&forged, &editor, target, 0, &address, format).is_err());
                std::fs::write(recording, bytes).unwrap();
            }
            let approval = replay(&recipe, &editor, target, 0, &address, format).unwrap().approve();
            let replayed = approval.apply::<()>(
                &mut editor, target, &address, None::<fn(&jueony_editor_native::macro_replay::DocumentMacro) -> Result<(), ()>>,
            ).unwrap().unwrap();
            let saved = scratch.path().join(format!("{name}-edited.{ext}"));
            editor.save_new_file(replayed, saved.clone()).unwrap();
            let reopened = editor.open_file(saved).unwrap();
            let read_caption = |editor: &jueony_editor_native::Jueony, version| {
                if index == 0 {
                    editor.read_nested_top_caption_for_end_edit(version, 0, &address).map(str::to_owned)
                } else {
                    editor.read_positioned_nested_caption(version, 0, &address, if bottom {
                        NestedCaptionDirection::Vertical(NestedVerticalCaption::Bottom)
                    } else { direction }).map(str::to_owned)
                }
            };
            assert_eq!(read_caption(&editor, reopened).unwrap(), *after);
            assert_eq!(editor.nested_cell_text(reopened, &address), Ok("왼쪽"));
            let undone = editor.undo(replayed).unwrap();
            assert_eq!(read_caption(&editor, undone).unwrap(), *before);
            assert!(editor.undo(undone).is_err());
            assert_eq!(std::fs::read(source).unwrap(), bytes);
            assert_eq!(std::fs::read(twin).unwrap(), bytes);
        }
    }
    let json = std::fs::read(macros.join(format!("macro-definitions-{}.recordings.json", workspace.get()))).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&json).unwrap();
    assert_eq!(json["schema"], 28);
}
