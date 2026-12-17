use super::*;
use crate::{CellTextRange, FontWeight, TableSpanEdit};
use std::io::{Cursor, Read, Write};

fn mixed_sibling_runs(hwpx: &[u8]) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(hwpx)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
            .compression_method(entry.compression())).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::from_utf8(bytes).unwrap();
            let plain = xml.find("<hp:t>앞 셀</hp:t>").unwrap();
            let plain_tag = xml[xml[..plain].rfind("<hp:run ").unwrap()..plain].to_owned();
            let sibling = xml.find("<hp:t>뒤 셀</hp:t>").unwrap();
            let start = xml[..sibling].rfind("<hp:run ").unwrap();
            let bold_tag = xml[start..sibling].to_owned();
            assert_ne!(plain_tag, bold_tag);
            let end = sibling + "<hp:t>뒤 셀</hp:t></hp:run>".len();
            assert_eq!(&xml[sibling..end], "<hp:t>뒤 셀</hp:t></hp:run>");
            xml.replace_range(start..end, &format!(
                "{plain_tag}<hp:t>뒤 </hp:t></hp:run>{bold_tag}<hp:t>셀</hp:t></hp:run>"
            ));
            bytes = xml.into_bytes();
        }
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn n004_bound_hwp_merged_primary_keeps_mixed_sibling_and_one_revision() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    let mut version = editor.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 2).unwrap();
    let table = editor.tables(version, anchor).unwrap()[0];
    let cell = |row, column, paragraph| CellParagraph { table, row, column, paragraph };
    for (target, replacement) in [(cell(0, 0, 0), "앞 셀"), (cell(0, 1, 0), "뒤 셀"), (cell(1, 0, 0), "이웃")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: target, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    version = editor.set_cell_bold(version, cell(0, 1, 0), true).unwrap();
    let merged = editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
    let xml = editor.encode_document(merged, DocumentFormat::Hwpx).unwrap();
    let seed = editor.open_document(&mixed_sibling_runs(&xml)).unwrap();
    let format = DocumentFormat::Hwp;
    let original = editor.encode_document(seed, format).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("source.hwp");
    std::fs::write(&source, &original).unwrap();

    let opened = editor.open_file(source.clone()).unwrap();
    let binding = editor.view_source(opened).unwrap();
    let before = editor.page_layout(opened, 0..1).unwrap();
    assert_eq!(before.total_pages, 1);
    let sibling_runs = |layout: &PageLayout| {
        let page = &layout.pages[0];
        let mut owners = page.merged_cells.iter().filter(|region| region.table == table);
        let owner = owners.next().unwrap();
        assert_eq!((owner.row, owner.column), (0, 0));
        assert!(owners.next().is_none());
        let bounds = owner.bounds;
        page.text.iter().filter(|run| {
            let x = run.bounds.x + run.bounds.width / 2.0;
            let y = run.bounds.y + run.bounds.height / 2.0;
            x >= bounds.x && x < bounds.x + bounds.width
                && y >= bounds.y && y < bounds.y + bounds.height
                && matches!(run.text.as_str(), "뒤 " | "셀")
        })
            .cloned().collect::<Vec<_>>()
    };
    let sibling = sibling_runs(&before);
    assert_eq!(sibling.iter().map(|run| (run.text.as_str(), run.font_weight)).collect::<Vec<_>>(),
        [("뒤 ", FontWeight::Regular), ("셀", FontWeight::Bold)]);
    let target = cell(0, 0, 0);
    assert!(editor.replace_merged_primary_paragraph(opened, target, "틀린 값", "앞 칸").is_err());
    assert_eq!(editor.undo(opened), Err(DocumentError::HistoryUnavailable));
    let edited = editor.replace_merged_primary_paragraph(opened, target, "앞 셀", "앞 칸").unwrap();
    assert_eq!(edited.revision, opened.revision + 1);
    assert_eq!(editor.view_source(edited).unwrap(), binding);
    assert_eq!(editor.replace_merged_primary_paragraph(opened, target, "앞 칸", "앞 줄"),
        Err(DocumentError::StaleVersion));
    let changed = editor.page_layout(edited, 0..1).unwrap();
    assert_eq!(sibling_runs(&changed), sibling);
    assert_eq!(changed.pages[0].merged_cells, before.pages[0].merged_cells);

    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.page_layout(undone, 0..1).unwrap(), before);
    assert_eq!(editor.view_source(undone).unwrap(), binding);
    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.page_layout(redone, 0..1).unwrap(), changed);

    let output = folder.path().join("copy.hwp");
    editor.save_new_file(redone, output.clone()).unwrap();
    let mut fresh = open();
    let saved = fresh.open_file(output).unwrap();
    let reopened = fresh.page_layout(saved, 0..1).unwrap();
    assert_eq!(sibling_runs(&reopened), sibling);
    assert_eq!(reopened, changed);
    assert_eq!(fresh.merged_primary_paragraph(saved, target), Ok("앞 칸"));
    // The merged cell is read as any cell since 12-17 (Hangul 2024 gives it the caret).
    assert_eq!(fresh.cell_paragraph(saved, cell(0, 0, 1)), Ok("뒤 셀"));
    assert_eq!(fresh.cell_paragraph(saved, cell(1, 0, 0)), Ok("이웃"));
    assert_eq!(std::fs::read(source).unwrap(), original);
}
