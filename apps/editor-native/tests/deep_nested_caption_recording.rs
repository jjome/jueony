#![cfg(windows)]
//! Macro recording and replay of a caption end edit on a table nested two levels deep.
//! The recorded evidence binds the whole owner chain, so the deep recording replays only on
//! the same deep table of its twin, in the same format and caption direction.

#[allow(dead_code)]
mod fixture {
    include!("support/nested_caption_audit_fixture.rs");
}

use jueony_editor_native::{
    DocumentFormat, Jueony, NestedCaptionDirection, NestedCellAddress, NestedVerticalCaption,
    macro_replay::{DocumentMacro, NestedCaptionProposal},
    macro_store::MacroStore, workspaces::{WorkspaceCommand, WorkspaceStore},
};

/// The "왼쪽" cell of the copy two tables deep.
fn deep_cell(editor: &Jueony, version: jueony_editor_native::DocumentVersion) -> NestedCellAddress {
    let found = editor.find_nested_cell_text(version, "왼쪽").unwrap().matches;
    let deep: Vec<_> = found.iter().filter(|item| item.address().path.len() == 3).collect();
    let [deep] = deep.as_slice() else { panic!("expected one cell two tables deep, got {}", deep.len()) };
    deep.address().clone()
}

#[test]
fn deep_nested_caption_end_recording_replays_on_its_twin_hwp_hwpx() {
    let scratch = tempfile::tempdir().unwrap();
    let workspaces = scratch.path().join("workspaces");
    let macros = scratch.path().join("macros");
    std::fs::create_dir(&workspaces).unwrap();
    std::fs::create_dir(&macros).unwrap();
    let mut workspaces = WorkspaceStore::open(&workspaces).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "깊은 캡션 업무" }).unwrap();
    let workspace = workspaces.state().active_workspace().unwrap();
    let store = MacroStore::open(&macros).unwrap();
    let mut editor = jueony_editor_native::open();
    // (side, stored caption, recorded caption): ASCII end with an emoji split, Hangul end, lower ASCII end.
    let cases = [
        ("TOP", "Nested 🍎proof", "Nested 🍎proofx"),
        ("TOP", "표 🍎 설명", "표 🍎 설명서"),
        ("BOTTOM", "Nested proof", "Nested proofx"),
    ];

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        for (index, (side, before, after)) in cases.iter().enumerate() {
            let bottom = *side == "BOTTOM";
            let name = format!("deep-{ext}-{index}");
            let definition = store.save(workspace, &name, "old", "new").unwrap();
            let sample = editor.open_document(&fixture::isolated_two_level_nested_caption(side, before)).unwrap();
            let bytes = editor.encode_document(sample, format).unwrap();
            let source = scratch.path().join(format!("{name}-source.{ext}"));
            let twin = scratch.path().join(format!("{name}-twin.{ext}"));
            std::fs::write(&source, &bytes).unwrap();
            std::fs::write(&twin, &bytes).unwrap();
            let version = editor.open_file(source.clone()).unwrap();
            let snapshot = editor.encode_document(version, format).unwrap();
            let address = deep_cell(&editor, version);
            let preview = if bottom { NestedCaptionProposal::preview_bottom } else { NestedCaptionProposal::preview };
            let proposal = |editor: &Jueony| preview(editor, version, 0, &address, format, (*after).into())
                .unwrap_or_else(|error| panic!("{format:?} {side} {before}: deep proposal {error:?}"));
            assert_eq!(proposal(&editor).review(), (*before, *after));

            // A publisher failure leaves no edit and no history.
            assert_eq!(proposal(&editor).approve().apply(&mut editor, version, &address,
                Some(|_: &DocumentMacro| Err("publisher closed"))), Ok(Err("publisher closed")));
            assert_eq!(editor.encode_document(version, format).unwrap(), snapshot);
            assert!(editor.undo(version).is_err());

            proposal(&editor).approve().apply(&mut editor, version, &address,
                Some(|recipe: &DocumentMacro| store.save_reviewed_recording(&definition, None, recipe)))
                .unwrap().unwrap();
            let recipe = store.load_recording(workspace, &name).unwrap().unwrap();
            let target = editor.open_file(twin.clone()).unwrap();
            let replay = if bottom { DocumentMacro::preview_recorded_bottom_caption } else { DocumentMacro::preview_recorded_nested_caption };
            let other = if bottom { DocumentMacro::preview_recorded_nested_caption } else { DocumentMacro::preview_recorded_bottom_caption };
            assert!(other(&recipe, &editor, target, 0, &address, format).is_err(), "{format:?} {side}: other direction");
            let foreign = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
            assert!(replay(&recipe, &editor, target, 0, &address, foreign).is_err(), "{format:?} {side}: other format");
            // The same word one table up names the depth-one table, which has no caption.
            let shallow = editor.find_nested_cell_text(target, "왼쪽").unwrap().matches.iter()
                .find(|item| item.address().path.len() == 2).unwrap().address().clone();
            assert!(replay(&recipe, &editor, target, 0, &shallow, format).is_err(), "{format:?} {side}: depth one");

            let approval = replay(&recipe, &editor, target, 0, &address, format)
                .unwrap_or_else(|error| panic!("{format:?} {side}: deep replay {error:?}")).approve();
            let replayed = approval.apply::<()>(&mut editor, target, &address, None::<fn(&DocumentMacro) -> Result<(), ()>>)
                .unwrap().unwrap();
            let saved = scratch.path().join(format!("{name}-edited.{ext}"));
            editor.save_new_file(replayed, saved.clone()).unwrap();
            let reopened = editor.open_file(saved).unwrap();
            let read_caption = |editor: &Jueony, version| {
                if index == 0 {
                    editor.read_nested_top_caption_for_end_edit(version, 0, &address).map(str::to_owned)
                } else {
                    let side = if bottom { NestedVerticalCaption::Bottom } else { NestedVerticalCaption::Top };
                    editor.read_positioned_nested_caption(version, 0, &address, NestedCaptionDirection::Vertical(side))
                        .map(str::to_owned)
                }
            };
            assert_eq!(read_caption(&editor, reopened).unwrap(), *after, "{format:?} {side}");
            assert_eq!(editor.nested_cell_text(reopened, &address), Ok("왼쪽"));
            let undone = editor.undo(replayed).unwrap();
            assert_eq!(read_caption(&editor, undone).unwrap(), *before);
            assert!(editor.undo(undone).is_err());
            assert_eq!(std::fs::read(source).unwrap(), bytes);
            assert_eq!(std::fs::read(twin).unwrap(), bytes);
        }
    }
}
