use std::fs;
use jueony_editor_native::{CellParagraph, DocumentError, DocumentFormat, Paragraph, open};

#[test]
fn compatible_hwp_pair_joins_once_and_reopens() {
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("pair.hwp");
    let output = scratch.path().join("joined.hwp");
    let mut editor = open();
    let seed = editor.open_document(include_bytes!("fixtures/a048-exact-split.hwpx")).unwrap();
    let front = editor.tables(seed, Paragraph { section: 0, index: 0 }).unwrap()[0];
    let (split, rear) = editor.split_table_at_row(seed, front, 1).unwrap();
    let original = editor.encode_document(split, DocumentFormat::Hwp).unwrap();
    fs::write(&input, &original).unwrap();
    let base = editor.open_file(input.clone()).unwrap();
    let geometry = editor.page_layout(base, 0..1).unwrap();
    let before_edit = editor.encode_document(base, DocumentFormat::Hwp).unwrap();
    assert!(editor.can_join_table_with_next(base, front, rear));
    let edited = editor.join_table_with_next(base, front, rear).unwrap();
    assert_eq!(edited.revision, base.revision + 1);
    assert_eq!(editor.join_table_with_next(base, front, rear), Err(DocumentError::StaleVersion));
    editor.save_new_file(edited, output.clone()).unwrap();
    let mut reader = open();
    let saved = reader.open_file(output).unwrap();
    let page = reader.page_layout(saved, 0..1).unwrap();
    assert_eq!(page.total_pages, 1);
    assert_eq!(page.pages[0].tables.len(), 1);
    assert_eq!(reader.cell_paragraph(saved, CellParagraph { table: front, row: 1, column: 0, paragraph: 0 }), Ok("뒤🦀"));
    assert_eq!(reader.paragraph(saved, Paragraph { index: front.anchor.index + 1, ..front.anchor }), Ok("인접 본문"));
    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.page_layout(undone, 0..1).unwrap(), geometry);
    assert!(editor.encode_document(undone, DocumentFormat::Hwp).unwrap() == before_edit);
    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
    assert_eq!(fs::read(input).unwrap(), original);
    println!("HWP public join, same-format reopen, source and single Undo verified");
}
