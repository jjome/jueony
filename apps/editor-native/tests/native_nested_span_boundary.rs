use std::fs;

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, TableSpanEdit, open,
    view_preferences::{CellCoordinate, CellTablePath, CellViewResolver},
};

#[test]
fn g132_repeat_nested_merge_is_rejected_before_edit_in_both_formats() {
    let mut editor = open();
    let fixture = editor.open_document(include_bytes!("fixtures/g132-nested-span.hwpx")).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let merge = TableSpanEdit::Merge { start: (0, 0), end: (0, 1) };
    let split = TableSpanEdit::Split { cell: (0, 0) };
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let source = scratch.path().join(format!("source.{extension}"));
        let bytes = editor.encode_document(fixture, format).unwrap();
        fs::write(&source, &bytes).unwrap();
        let base = editor.open_file(source.clone()).unwrap();
        let original = editor.page_layout(base, 0..1).unwrap();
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

        let reopened = editor.open_file(saved.clone()).unwrap();
        assert_eq!(cell_snapshot(&editor, reopened, &path), merged_cells);
        let reopened_layout = editor.page_layout(reopened, 0..1).unwrap();
        let positions = |layout: &jueony_editor_native::PageLayout| {
            ["왼쪽", "오른쪽", "다음본문", "별도이웃표"].map(|marker| {
                let run = layout.pages[0].text.iter().find(|run| run.text == marker).unwrap().bounds;
                (run.x, run.y)
            })
        };
        eprintln!("{format:?} merge live={:?} reopen={:?}", positions(&live_merged), positions(&reopened_layout));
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
        let disk = editor.open_file(copy).unwrap();
        assert_eq!(cell_snapshot(&editor, disk, &path), split_cells);
        let disk_layout = editor.page_layout(disk, 0..1).unwrap();
        eprintln!("{format:?} split live={:?} reopen={:?}", positions(&live_split), positions(&disk_layout));
        assert_eq!(fs::read(source).unwrap(), bytes);
        eprintln!("{format:?}: merge, repeat refusal, split, reopens and Undo verified");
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
