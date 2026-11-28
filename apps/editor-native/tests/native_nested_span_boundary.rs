use std::fs;

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, TableSpanEdit, open,
    view_preferences::{CellCoordinate, CellTablePath, CellViewResolver},
};

#[test]
fn g132_hwpx_round_trips_and_rejects_repeat_merge() {
    let mut editor = open();
    let scratch = tempfile::tempdir().unwrap();
    let merge = TableSpanEdit::Merge { start: (0, 0), end: (0, 1) };
    let split = TableSpanEdit::Split { cell: (0, 0) };
    for (case, fixture) in [
        include_bytes!("fixtures/g132-nested-span.hwpx").as_slice(),
        include_bytes!("fixtures/g132-nested-span-parent-caption.hwpx").as_slice(),
    ].into_iter().enumerate() {
        let fixture = editor.open_document(fixture).unwrap();
        let format = DocumentFormat::Hwpx;
        let extension = format!("{case}.hwpx");
        let source = scratch.path().join(format!("source.{extension}"));
        let bytes = editor.encode_document(fixture, format).unwrap();
        fs::write(&source, &bytes).unwrap();
        let base = editor.open_file(source.clone()).unwrap();
        let original = editor.page_layout(base, 0..1).unwrap();
        let control = scratch.path().join(format!("unchanged.{extension}"));
        editor.save_new_file(base, control.clone()).unwrap();
        let control = editor.open_file(control).unwrap();
        let control_layout = editor.page_layout(control, 0..1).unwrap();
        assert_eq!(control_layout, original, "{format:?}: unedited source changed across save and reopen");
        let mark = original.pages[0].text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
        let (path, _, _) = editor.cell_view_resolver(base).unwrap()
            .hit(0, mark.x + mark.width / 2.0, mark.y + mark.height / 2.0).unwrap();
        assert_eq!(path.owners().len(), 1);
        assert!(editor.can_edit_nested_table_span(base, &path, merge));
        let merged = editor.edit_nested_table_span(base, &path, merge).unwrap();
        assert_eq!(merged.revision, base.revision + 1);
        let merged_cells = cell_snapshot(&editor, merged, &path);
        let live_merged = editor.page_layout(merged, 0..1).unwrap();
        let saved = scratch.path().join(format!("merged.{extension}"));
        editor.save_new_file(merged, saved.clone()).unwrap();
        let merged_bytes = fs::read(&saved).unwrap();
        let undone = editor.undo(merged).unwrap();
        assert_eq!(editor.page_layout(undone, 0..1).unwrap(), original);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        let redo_merged = editor.page_layout(redone, 0..1).unwrap();
        assert_eq!(redo_merged, live_merged);

        let reopened = editor.open_file(saved.clone()).unwrap();
        assert_eq!(cell_snapshot(&editor, reopened, &path), merged_cells);
        let reopened_layout = editor.page_layout(reopened, 0..1).unwrap();
        assert_eq!(reopened_layout, live_merged);
        let positions = |layout: &jueony_editor_native::PageLayout| {
            ["왼쪽", "오른쪽", "다음본문", "별도이웃표"].map(|marker| {
                let run = layout.pages[0].text.iter().find(|run| run.text == marker).unwrap().bounds;
                (run.x, run.y)
            })
        };
        eprintln!("{format:?} merge live={:?} reopen={:?}", positions(&live_merged), positions(&reopened_layout));
        eprintln!("{format:?} control before={:?} reopen={:?}; merge redo={:?}",
            positions(&original), positions(&control_layout), positions(&redo_merged));
        assert!(!editor.can_edit_nested_table_span(reopened, &path, merge), "{format:?}: repeat merge must be rejected at preflight");
        assert_eq!(editor.edit_nested_table_span(reopened, &path, merge), Err(DocumentError::Unsupported));
        assert_eq!(editor.undo(reopened), Err(DocumentError::HistoryUnavailable));
        assert_eq!(cell_snapshot(&editor, reopened, &path), merged_cells);
        assert_eq!(fs::read(&saved).unwrap(), merged_bytes);

        assert!(editor.can_edit_nested_table_span(reopened, &path, split));
        let split_version = editor.edit_nested_table_span(reopened, &path, split).unwrap();
        assert_eq!(split_version.revision, reopened.revision + 1);
        assert!(editor.can_edit_nested_table_span(split_version, &path, merge));
        let split_cells = cell_snapshot(&editor, split_version, &path);
        let live_split = editor.page_layout(split_version, 0..1).unwrap();
        let copy = scratch.path().join(format!("split.{extension}"));
        editor.save_new_file(split_version, copy.clone()).unwrap();
        let undone = editor.undo(split_version).unwrap();
        assert_eq!(editor.page_layout(undone, 0..1).unwrap(), reopened_layout);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        let redo_split = editor.page_layout(redone, 0..1).unwrap();
        assert_eq!(redo_split, live_split);
        let disk = editor.open_file(copy).unwrap();
        assert_eq!(cell_snapshot(&editor, disk, &path), split_cells);
        let disk_layout = editor.page_layout(disk, 0..1).unwrap();
        assert_eq!(disk_layout, live_split);
        eprintln!("{format:?} split live={:?} reopen={:?}", positions(&live_split), positions(&disk_layout));
        eprintln!("{format:?} split redo={:?}", positions(&redo_split));
        assert_eq!(fs::read(source).unwrap(), bytes);
        eprintln!("{format:?}: merge, repeat refusal, split, reopens and Undo verified");
    }
}

#[test]
fn g132_hwp_narrow_span_round_trips_with_one_history_entry() {
    let scratch = tempfile::tempdir().unwrap();
    let merge = TableSpanEdit::Merge { start: (0, 0), end: (0, 1) };
    let split = TableSpanEdit::Split { cell: (0, 0) };
    for (captioned, fixture) in [
        (false, include_bytes!("fixtures/g132-nested-span.hwpx").as_slice()),
        (true, include_bytes!("fixtures/g132-nested-span-parent-caption.hwpx").as_slice()),
    ] {
        let mut editor = open();
        let seed = editor.open_document(fixture).unwrap();
        let page = editor.page_layout(seed, 0..1).unwrap();
        let mark = page.pages[0].text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
        let (path, _, _) = editor.cell_view_resolver(seed).unwrap()
            .hit(0, mark.x + mark.width / 2.0, mark.y + mark.height / 2.0).unwrap();
        let flat_hwp = editor.encode_document(seed, DocumentFormat::Hwp).unwrap();
        let merged = editor.edit_nested_table_span(seed, &path, merge).unwrap();
        let merged_hwp = editor.encode_document(merged, DocumentFormat::Hwp).unwrap();
        for (case, (bytes, edit)) in [(flat_hwp, merge), (merged_hwp, split)].into_iter().enumerate() {
            let file = scratch.path().join(format!("source-{captioned}-{case}.hwp"));
            fs::write(&file, &bytes).unwrap();
            let source = editor.open_file(file.clone()).unwrap();
            let layout = editor.page_layout(source, 0..1).unwrap();
            let baseline = editor.encode_document(source, DocumentFormat::Hwp).unwrap();
            let control = editor.open_document(&baseline).unwrap();
            assert_eq!(editor.page_layout(control, 0..1).unwrap(), layout);
            let original_cells = cell_snapshot(&editor, source, &path);
            let wrong_range = TableSpanEdit::Merge { start: (0, 0), end: (1, 0) };
            assert!(!editor.can_edit_nested_table_span(source, &path, wrong_range));
            assert!(editor.edit_nested_table_span(source, &path, wrong_range).is_err());
            let wrong_owner = CellTablePath::new(path.root(), &[]).unwrap();
            assert!(!editor.can_edit_nested_table_span(source, &wrong_owner, edit));
            assert!(editor.edit_nested_table_span(source, &wrong_owner, edit).is_err());
            assert_eq!(editor.undo(source), Err(DocumentError::HistoryUnavailable));
            assert_eq!(editor.redo(source), Err(DocumentError::HistoryUnavailable));
            assert!(editor.can_edit_nested_table_span(source, &path, edit));
            assert_eq!(editor.encode_document(source, DocumentFormat::Hwp).unwrap(), baseline);
            let edited = editor.edit_nested_table_span(source, &path, edit).unwrap();
            assert_eq!(edited.revision, source.revision + 1);
            let live = editor.page_layout(edited, 0..1).unwrap();
            let live_cells = cell_snapshot(&editor, edited, &path);
            assert_ne!(live_cells, original_cells);
            assert!(!editor.can_edit_nested_table_span(edited, &path, edit));
            assert!(editor.edit_nested_table_span(edited, &path, edit).is_err());
            assert_eq!(editor.page_layout(edited, 0..1).unwrap(), live);
            let output = scratch.path().join(format!("edited-{captioned}-{case}.hwp"));
            editor.save_new_file(edited, output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            assert_eq!(editor.page_layout(saved, 0..1).unwrap(), live);
            assert_eq!(cell_snapshot(&editor, saved, &path), live_cells);
            assert_eq!(editor.undo(saved), Err(DocumentError::HistoryUnavailable));
            let undone = editor.undo(edited).unwrap();
            assert_eq!(editor.page_layout(undone, 0..1).unwrap(), layout);
            assert_eq!(cell_snapshot(&editor, undone, &path), original_cells);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.page_layout(redone, 0..1).unwrap(), live);
            assert_eq!(cell_snapshot(&editor, redone, &path), live_cells);
            assert_eq!(editor.redo(redone), Err(DocumentError::HistoryUnavailable));
            assert_eq!(fs::read(file).unwrap(), bytes);
            eprintln!("HWP caption={captioned} {edit:?}: strict reopen, refusal and one Undo/Redo verified");
        }
    }
}

fn cell_snapshot(editor: &Jueony, version: DocumentVersion, path: &CellTablePath) -> Vec<(f64, Vec<String>)> {
    let resolver = editor.cell_view_resolver(version).unwrap();
    [(0, 0), (0, 1), (1, 0), (1, 1)].into_iter().filter_map(|(row, column)| {
        let cell = CellCoordinate { row, column };
        let width = resolver.block(path, cell, cell)?.1[0].width;
        let paragraphs = (0..).map_while(|index| resolver.cell_paragraph(path, cell, index).map(str::to_owned)).collect();
        Some((width, paragraphs))
    }).collect()
}
