#![cfg(windows)]
use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentError, DocumentFormat, PageLength, Paragraph, ReplaceCellText, TextPosition,
    macro_replay::{SimpleTableColumnRecipe, manual_model::{ManualContext, ManualTarget, PreparedManualRequest}},
    macro_store::MacroStore,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};

#[test]
fn column_publication_rollback_preserves_grid_text_and_undo() {
    exercise_column_publication(false, false);
}

#[test]
fn left_column_recording_replays_and_preserves_legacy_shape() {
    exercise_column_publication(true, false);
}

#[test]
fn masked_left_column_replay_keeps_direction_and_publication_local() {
    exercise_column_publication(true, true);
}

fn exercise_column_publication(left: bool, masked: bool) {
    let scratch = tempfile::tempdir().unwrap();
    let store = MacroStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = WorkspaceStore::open(scratch.path()).unwrap()
        .apply(WorkspaceCommand::CreateWorkspace { name: "합성 빈 열" }).unwrap()
    else { panic!("workspace") };

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let body = Paragraph { section: 0, index: 0 };
        let built = editor.insert_table_with_width(blank, TextPosition { paragraph: body, byte: 0 }, 2, 2, PageLength(18000)).unwrap().version;
        let table = editor.tables(built, body).unwrap()[0];
        let source = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let right = CellParagraph { column: 1, ..source };
        let built = editor.replace_cell_text(ReplaceCellText {
            version: built, range: CellTextRange { paragraph: right, bytes: 0..0 }, replacement: "원문🙂",
        }).unwrap().version;
        let built = editor.replace_cell_text(ReplaceCellText {
            version: built, range: CellTextRange { paragraph: source, bytes: 0..0 }, replacement: "선택 셀",
        }).unwrap().version;
        let path = scratch.path().join(format!("source.{ext}"));
        editor.save_new_file(built, path.clone()).unwrap();
        let original = std::fs::read(&path).unwrap();
        let open = editor.open_file(path.clone()).unwrap();
        let bytes = editor.encode_document(open, format).unwrap();
        let review = |editor: &jueony_editor_native::Jueony| {
            if left { SimpleTableColumnRecipe::capture_left(editor, open, source, format) }
            else { SimpleTableColumnRecipe::capture(editor, open, source, format) }.unwrap()
        };
        let moved = review(&editor).approve().result_caret_column();
        assert_eq!(moved, if left { 1 } else { 0 });
        let wrong = review(&editor).approve();
        assert!(wrong.apply(&mut editor, open, right, format).is_err());
        let denied = review(&editor).approve().apply_with_publication(&mut editor, open, source, format,
            |_| Err::<(), _>("synthetic publication error")).unwrap();
        assert_eq!(denied, Err("synthetic publication error"));
        assert_eq!(editor.encode_document(open, format).unwrap(), bytes);
        assert_eq!(editor.undo(open), Err(DocumentError::HistoryUnavailable));
        assert!(store.load_recording(workspace, ext).unwrap().is_none());

        let recorded = review(&editor).approve().apply_with_publication(&mut editor, open, source, format,
            |recording| store.insert_recording(workspace, ext, recording)).unwrap().unwrap();
        let undone = editor.undo(recorded).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), bytes);
        let saved_recipe = store.load_recording(workspace, ext).unwrap().unwrap();
        let record_path = scratch.path().join(format!("macro-definitions-{}.recordings.json", workspace.get()));
        let record_bytes = std::fs::read(&record_path).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&record_bytes).unwrap();
        assert_eq!(saved["schema"], if left { 30 } else { 16 });
        let twin = scratch.path().join(format!("twin.{ext}"));
        std::fs::write(&twin, &original).unwrap();
        let target = editor.open_file(twin.clone()).unwrap();
        let review = if left {
            assert!(saved_recipe.preview_simple_table_column(&editor, target, source, format).is_err());
            saved_recipe.preview_insert_left_table_column(&editor, target, source, format)
        } else {
            assert!(saved_recipe.preview_insert_left_table_column(&editor, target, source, format).is_err());
            saved_recipe.preview_simple_table_column(&editor, target, source, format)
        }.unwrap();
        assert_eq!(review.review().1, if left { 0 } else { 1 });
        let expected_dimensions = review.review().2;
        let applied = if masked {
            let context = ManualContext { workspace, tab: 1, version: target, format, target: ManualTarget::Table(source) };
            let prepare = |editor: &_| PreparedManualRequest::prepare(&store, ext, editor, context.clone())
                .unwrap().approve_transmission();
            let wire = prepare(&editor).wire_plan(&store, &editor, &context).unwrap();
            assert_eq!(wire, r#"{"steps":[{"command":"insert_empty_column","slot":1}]}"#);
            assert!(prepare(&editor).accept_response(
                r#"{"steps":[{"command":"insert_empty_column","slot":1,"direction":"right"}]}"#,
                &store, &editor, &context,
            ).is_err());
            let wrong = ManualContext { target: ManualTarget::Table(right), ..context.clone() };
            assert!(prepare(&editor).accept_response(&wire, &store, &editor, &wrong).is_err());
            let review = prepare(&editor).accept_response(&wire, &store, &editor, &context).unwrap();
            assert!(review.local_review(&editor).unwrap().1.contains("왼쪽 삽입"));
            assert_eq!(editor.encode_document(target, format).unwrap(), bytes);
            let approved = review.approve();
            assert!(approved.inserts_left_table_column());
            assert!(approved.apply_and_save_as(&store, &mut editor, &context, "unapproved").is_err());
            assert_eq!(editor.undo(target), Err(DocumentError::HistoryUnavailable));
            prepare(&editor).accept_response(&wire, &store, &editor, &context).unwrap()
                .approve().apply(&store, &mut editor, &context).unwrap()
        } else {
            let replay = review.approve().apply(&mut editor, target, source, format).unwrap();
            assert_eq!(replay.dimensions, expected_dimensions);
            replay.version
        };
        assert_eq!(applied.revision, target.revision + 1);
        assert_eq!((expected_dimensions.rows, expected_dimensions.columns), (2, 3));
        let output = scratch.path().join(format!("approved.{ext}"));
        editor.save_new_file(applied, output.clone()).unwrap();
        let saved = editor.open_file(output).unwrap();
        let (original_cell, blank_cell) = if left { (right, source) } else { (source, right) };
        assert_eq!(editor.cell_paragraph(saved, original_cell), Ok("선택 셀"));
        assert_eq!(editor.cell_paragraph(saved, blank_cell), Ok(""));
        assert_eq!(editor.cell_paragraph(saved, CellParagraph { column: 2, ..right }), Ok("원문🙂"));
        let restored = editor.undo(applied).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), bytes);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(twin).unwrap(), original);
        assert_eq!(std::fs::read(record_path).unwrap(), record_bytes);
        assert_eq!(std::fs::read(path).unwrap(), original);
    }
}

#[test]
fn delete_empty_column_rejects_nonempty_and_preserves_grid_text_and_undo() {
    let scratch = tempfile::tempdir().unwrap();
    let store = MacroStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = WorkspaceStore::open(scratch.path()).unwrap()
        .apply(WorkspaceCommand::CreateWorkspace { name: "합성 빈 열" }).unwrap()
    else { panic!("workspace") };

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let body = Paragraph { section: 0, index: 0 };
        let built = editor.insert_table_with_width(blank, TextPosition { paragraph: body, byte: 0 }, 2, 2, PageLength(18000)).unwrap().version;
        let table = editor.tables(built, body).unwrap()[0];
        let source = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let right = CellParagraph { column: 1, ..source };
        let built = editor.replace_cell_text(ReplaceCellText {
            version: built, range: CellTextRange { paragraph: right, bytes: 0..0 }, replacement: "원문🙂",
        }).unwrap().version;
        let path = scratch.path().join(format!("source.{ext}"));
        editor.save_new_file(built, path.clone()).unwrap();
        let original = std::fs::read(&path).unwrap();
        let open = editor.open_file(path.clone()).unwrap();
        let bytes = editor.encode_document(open, format).unwrap();
        let review = |editor: &_| SimpleTableColumnRecipe::capture_delete(editor, open, source, format).unwrap();
        assert!(SimpleTableColumnRecipe::capture_delete(&editor, open, right, format).is_err());
        let wrong = review(&editor).approve();
        assert!(wrong.apply_delete(&mut editor, open, right, format).is_err());
        let denied = review(&editor).approve().apply_with_publication(&mut editor, open, source, format,
            |_| Err::<(), _>("synthetic publication error")).unwrap();
        assert_eq!(denied, Err("synthetic publication error"));
        assert_eq!(editor.encode_document(open, format).unwrap(), bytes);
        assert_eq!(editor.undo(open), Err(DocumentError::HistoryUnavailable));
        assert!(store.load_recording(workspace, ext).unwrap().is_none());

        let recorded = review(&editor).approve().apply_with_publication(&mut editor, open, source, format,
            |recording| store.insert_recording(workspace, ext, recording)).unwrap().unwrap();
        let undone = editor.undo(recorded).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), bytes);
        let saved_recipe = store.load_recording(workspace, ext).unwrap().unwrap();
        let replay = saved_recipe.preview_delete_empty_table_column_macro(&editor, undone, source, format).unwrap()
            .approve().apply_delete(&mut editor, undone, source, format).unwrap();
        assert_eq!(replay.revision, undone.revision + 1);

        let output = scratch.path().join(format!("approved.{ext}"));
        editor.save_new_file(replay, output.clone()).unwrap();
        let saved = editor.open_file(output).unwrap();
        assert!(editor.cell_paragraph(saved, right).is_err());
        assert_eq!(editor.cell_paragraph(saved, source), Ok("원문🙂"));
        assert_eq!(std::fs::read(path).unwrap(), original);
    }
}

#[test]
fn delete_empty_row_rejects_nonempty_and_preserves_grid_text_and_undo() {
    let scratch = tempfile::tempdir().unwrap();
    let store = MacroStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = WorkspaceStore::open(scratch.path()).unwrap()
        .apply(WorkspaceCommand::CreateWorkspace { name: "합성 빈 열" }).unwrap()
    else { panic!("workspace") };

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let body = Paragraph { section: 0, index: 0 };
        let built = editor.insert_table_with_width(blank, TextPosition { paragraph: body, byte: 0 }, 2, 2, PageLength(18000)).unwrap().version;
        let table = editor.tables(built, body).unwrap()[0];
        let source = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let right = CellParagraph { row: 1, ..source };
        let built = editor.replace_cell_text(ReplaceCellText {
            version: built, range: CellTextRange { paragraph: right, bytes: 0..0 }, replacement: "원문🙂",
        }).unwrap().version;
        let path = scratch.path().join(format!("source.{ext}"));
        editor.save_new_file(built, path.clone()).unwrap();
        let original = std::fs::read(&path).unwrap();
        let open = editor.open_file(path.clone()).unwrap();
        let bytes = editor.encode_document(open, format).unwrap();
        let review = |editor: &_| jueony_editor_native::macro_replay::empty_table_row_recording::EmptyTableRowRecipe::capture(editor, open, source, format).unwrap();
        assert!(jueony_editor_native::macro_replay::empty_table_row_recording::EmptyTableRowRecipe::capture(&editor, open, right, format).is_err());
        let wrong = review(&editor).approve();
        assert!(wrong.apply(&mut editor, open, right, format).is_err());
        let denied = review(&editor).approve().apply_with_publication(&mut editor, open, source, format,
            |_| Err::<(), _>("synthetic publication error")).unwrap();
        assert_eq!(denied, Err("synthetic publication error"));
        assert_eq!(editor.encode_document(open, format).unwrap(), bytes);
        assert_eq!(editor.undo(open), Err(DocumentError::HistoryUnavailable));
        assert!(store.load_recording(workspace, ext).unwrap().is_none());

        let recorded = review(&editor).approve().apply_with_publication(&mut editor, open, source, format,
            |recording| store.insert_recording(workspace, ext, recording)).unwrap().unwrap();
        let undone = editor.undo(recorded).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), bytes);
        let wrong_format = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
        let saved_recipe = store.load_recording(workspace, ext).unwrap().unwrap();
        assert!(saved_recipe.preview_empty_table_row_delete(&editor, undone, source, wrong_format).is_err());
        let replay = saved_recipe.preview_empty_table_row_delete(&editor, undone, source, format).unwrap()
            .approve().apply(&mut editor, undone, source, format).unwrap();
        assert_eq!(replay.revision, undone.revision + 1);

        let output = scratch.path().join(format!("approved.{ext}"));
        editor.save_new_file(replay, output.clone()).unwrap();
        let saved = editor.open_file(output).unwrap();
        assert!(editor.cell_paragraph(saved, right).is_err());
        assert_eq!(editor.cell_paragraph(saved, source), Ok("원문🙂"));
        assert_eq!(std::fs::read(path).unwrap(), original);
    }
}
