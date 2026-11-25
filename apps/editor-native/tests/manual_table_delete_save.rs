#![cfg(windows)]
use jueony_editor_native::{
    CellParagraph, DocumentFormat, PageLength, Paragraph, TextPosition,
    macro_replay::{SimpleTableColumnRecipe, empty_table_row_recording::EmptyTableRowRecipe,
        manual_model::{ManualContext, ManualTarget, PreparedManualRequest}},
    macro_store::MacroStore,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};

#[test]
fn masked_delete_replay_can_publish_a_separate_record_in_one_undo() {
    let disk = tempfile::tempdir().unwrap();
    let store = MacroStore::open(disk.path()).unwrap();
    let mut workspaces = WorkspaceStore::open(disk.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = workspaces
        .apply(WorkspaceCommand::CreateWorkspace { name: "삭제 회귀" }).unwrap()
    else { panic!("workspace") };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        for row in [true, false] {
            let name = format!("{format:?}-{row}");
            let destination = format!("{name}-saved");
            store.save(workspace, &destination, "전", "후").unwrap();
            let mut editor = jueony_editor_native::open();
            let body = Paragraph { section: 0, index: 0 };
            let blank = editor.create_document().unwrap();
            let seed = editor.insert_table_with_width(blank, TextPosition { paragraph: body, byte: 0 }, 2, 2, PageLength(18000)).unwrap().version;
            let bytes = editor.encode_document(seed, format).unwrap();
            let version = editor.open_document(&bytes).unwrap();
            let table = editor.tables(version, body).unwrap()[0];
            let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            if row {
                EmptyTableRowRecipe::capture(&editor, version, cell, format).unwrap().approve()
                    .apply_with_publication(&mut editor, version, cell, format, |recipe| store.insert_recording(workspace, &name, recipe)).unwrap().unwrap();
            } else {
                SimpleTableColumnRecipe::capture_delete(&editor, version, cell, format).unwrap().approve()
                    .apply_with_publication(&mut editor, version, cell, format, |recipe| store.insert_recording(workspace, &name, recipe)).unwrap().unwrap();
            }
            let version = editor.open_document(&bytes).unwrap();
            let baseline = editor.encode_document(version, format).unwrap();
            let context = ManualContext { workspace, tab: 1, version, format, target: ManualTarget::Table(cell) };
            let request = PreparedManualRequest::prepare(&store, &name, &editor, context.clone()).unwrap()
                .with_table_recording_destination(&store, &destination).unwrap().approve_transmission();
            let plan = request.wire_plan(&store, &editor, &context).unwrap();
            let review = request.accept_response(&plan, &store, &editor, &context).unwrap();
            let applied = review.approve().apply_and_save_table_as(&store, &mut editor, &context, &destination).unwrap();
            assert_eq!(applied.revision, version.revision + 1);
            assert_eq!(store.load_recording(workspace, &destination).unwrap(), store.load_recording(workspace, &name).unwrap());
            let undo = editor.undo(applied).unwrap();
            assert_eq!(editor.encode_document(undo, format).unwrap(), baseline);
            assert!(editor.undo(undo).is_err());
        }
    }
}
