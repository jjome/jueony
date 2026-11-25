#![cfg(windows)]

use std::{fs, io::Write};

use jueony_editor_native::{CellParagraph, FileError, Paragraph, docx_copy, open};

const CELL_VALUES: [&str; 4] = ["가😀", "", "third", "fourth"];

fn fixture(path: &std::path::Path, merged: bool) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("[Content_Types].xml", options).unwrap();
    zip.write_all(br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#).unwrap();
    zip.start_file("word/document.xml", options).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:tbl><w:tblPr/><w:tblGrid><w:gridCol/><w:gridCol/></w:tblGrid>"#).unwrap();
    for (row, cells) in CELL_VALUES.chunks_exact(2).enumerate() {
        write!(zip, "<w:tr>").unwrap();
        for (column, text) in cells.iter().enumerate() {
            if merged && row == 0 && column == 0 {
                write!(zip, r#"<w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>"#).unwrap();
                break;
            }
            write!(zip, "<w:tc><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>").unwrap();
        }
        write!(zip, "</w:tr>").unwrap();
    }
    write!(zip, "</w:tbl><w:sectPr/></w:body></w:document>").unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    fs::write(path, &bytes).unwrap();
    bytes
}

#[test]
fn simple_table_copy_reopens_with_cells_and_keeps_both_files_on_rejected_saves() {
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("source.docx");
    let target = scratch.path().join("copy.hwpx");
    let original = fixture(&source, false);
    let reviewed = docx_copy::Reviewed::load(&source).unwrap();
    assert!(reviewed.losses().iter().any(|loss| loss.contains("keeps its rows")));

    let changed = fixture(&source, true);
    assert_eq!(docx_copy::save(&source, &target, reviewed.source_hash()), Err(docx_copy::DocxCopyError::SourceChanged));
    assert!(!target.exists());
    assert_eq!(fs::read(&source).unwrap(), changed);
    fs::write(&source, &original).unwrap();

    docx_copy::save(&source, &target, reviewed.source_hash()).unwrap();
    let copy = fs::read(&target).unwrap();
    assert_eq!(docx_copy::save(&source, &target, reviewed.source_hash()), Err(docx_copy::DocxCopyError::SaveCopy(FileError::TargetExists)));
    assert_eq!(fs::read(&target).unwrap(), copy);
    assert_eq!(fs::read(&source).unwrap(), original);

    let mut editor = open();
    let version = editor.open_file(target).unwrap();
    let layout = editor.page_layout(version, 0..1).unwrap();
    let page = &layout.pages[0];
    assert_eq!(page.tables.len(), 1);
    assert_eq!(page.table_cells.len(), 4);
    for (index, text) in CELL_VALUES.iter().enumerate() {
        let row = (index / 2) as u16;
        let column = (index % 2) as u16;
        let cell = page.table_cells.iter().find(|cell| cell.row == row && cell.column == column).unwrap();
        assert_eq!(editor.cell_paragraph(version, CellParagraph { table: cell.table, row, column, paragraph: 0 }).unwrap(), *text);
    }
}

#[test]
fn merged_table_retains_flattening_notice_and_body_text() {
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("merged.docx");
    let target = scratch.path().join("copy.hwpx");
    let original = fixture(&source, true);
    let reviewed = docx_copy::Reviewed::load(&source).unwrap();
    assert!(reviewed.losses().iter().any(|loss| loss.contains("flattened")));
    docx_copy::save(&source, &target, reviewed.source_hash()).unwrap();
    let mut editor = open();
    let version = editor.open_file(target).unwrap();
    let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
    assert!(page.tables.is_empty());
    for (index, text) in ["가😀", "third", "fourth"].into_iter().enumerate() {
        assert_eq!(editor.paragraph(version, Paragraph { section: 0, index }).unwrap(), text);
    }
    assert_eq!(fs::read(source).unwrap(), original);
}
