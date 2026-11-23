#![cfg(windows)]

use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentFormat, DocumentVersion, DraftRecovery, DraftSnapshot,
    Jueony, PageLength, PageRect, Paragraph, ReplaceCellText, ReplaceText, TextPosition,
    TextRange, open,
};
use sha2::{Digest, Sha256};
use std::fs;

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const STRUCTURE_SHA256: &str = "09462f3323aa3c6651916240577f927fefcbc33b38697399dc30a7bf49893b7c";

#[derive(Debug, PartialEq, serde::Serialize)]
struct PageStructure {
    index: u32,
    size: [i64; 4],
    text: String,
    tables: Vec<[i64; 4]>,
    cells: Vec<([usize; 3], u16, u16, [i64; 4], String)>,
    pictures: Vec<([i64; 4], [u8; 32])>,
}

fn document_structure(editor: &Jueony, version: DocumentVersion) -> Vec<PageStructure> {
    fn bounds(rect: PageRect) -> [i64; 4] {
        // Normalize sub-layout-unit floating-point differences across serializers.
        [rect.x, rect.y, rect.width, rect.height].map(|dip| (dip * 16.0).round() as i64)
    }

    let count = editor.page_layout(version, 0..1).unwrap().total_pages;
    editor.page_layout(version, 0..count).unwrap().pages.into_iter().map(|page| PageStructure {
        index: page.index,
        size: bounds(page.size),
        text: page.text.iter().map(|run| run.text.as_str()).collect(),
        tables: page.tables.into_iter().map(bounds).collect(),
        cells: page.table_cells.into_iter().map(|cell| {
            let address = CellParagraph { table: cell.table, row: cell.row, column: cell.column, paragraph: 0 };
            let text = editor.cell_paragraph(version, address).unwrap().to_owned();
            let table = [cell.table.anchor.section, cell.table.anchor.index, cell.table.control];
            (table, cell.row, cell.column, bounds(cell.bounds), text)
        }).collect(),
        pictures: page.pictures.into_iter().map(|picture| {
            (bounds(picture.bounds), Sha256::digest(&picture.png).into())
        }).collect(),
    }).collect()
}

fn picture(color: [u8; 4]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&color).unwrap();
    writer.finish().unwrap();
    bytes
}

fn author(editor: &mut Jueony) -> (DocumentVersion, [Vec<u8>; 2]) {
    let mut version = editor.create_document().unwrap();
    let mut at = TextPosition { paragraph: FIRST, byte: 0 };
    let mut second_table = FIRST;
    // Lay out real lines between two sets of anchored objects so they own different pages.
    for line in 0..58 {
        let text = format!("본문 구조 검사용 줄 {line:02}");
        if (2..56).contains(&line) {
            version = editor.replace_text(ReplaceText {
                version,
                range: TextRange { paragraph: at.paragraph, bytes: 0..0 },
                replacement: &text,
            }).unwrap();
            at.byte = text.len();
        }
        let split = editor.split_paragraph(version, at).unwrap();
        version = split.version;
        at = split.caret;
        if line == 55 {
            second_table = at.paragraph;
        }
    }

    let png = [picture([255, 0, 0, 255]), picture([0, 128, 255, 255])];
    for (table, label, image) in [(second_table, "둘째 표🙂", &png[1]), (FIRST, "첫째 표😀", &png[0])] {
        let picture_paragraph = Paragraph { index: table.index + 1, ..table };
        version = editor.insert_inline_png(
            version, TextPosition { paragraph: picture_paragraph, byte: 0 },
            PageLength(2400), PageLength(1200), image,
        ).unwrap();
        version = editor.insert_table(version, TextPosition { paragraph: table, byte: 0 }, 2, 2).unwrap();
        let address = editor.tables(version, table).unwrap()[0];
        version = editor.replace_cell_text(ReplaceCellText {
            version,
            range: CellTextRange {
                paragraph: CellParagraph { table: address, row: 0, column: 0, paragraph: 0 },
                bytes: 0..0,
            },
            replacement: label,
        }).unwrap().version;
    }
    (version, png)
}

#[test]
fn page_structure_survives_recovery_and_disk_save_for_both_formats() {
    let dir = tempfile::tempdir().unwrap();
    let store = DraftRecovery::open(dir.path()).unwrap();
    let mut authoring = open();
    let (authored, png) = author(&mut authoring);
    let expected = document_structure(&authoring, authored);
    let fingerprint = Sha256::digest(serde_json::to_vec(&expected).unwrap());
    assert_eq!(expected.len(), 2);
    assert_eq!(format!("{fingerprint:x}"), STRUCTURE_SHA256);
    eprintln!("Two pages, structure SHA-256 {fingerprint:x}");
    let object_pages: Vec<_> = expected.iter().filter(|page| !page.pictures.is_empty()).collect();
    assert_eq!(object_pages.len(), 2);
    for (index, page) in object_pages.into_iter().enumerate() {
        assert_eq!(page.tables.len(), 1);
        assert_eq!(page.cells.len(), 4);
        assert_eq!(page.pictures.len(), 1);
        assert_eq!(page.pictures[0].1, <[u8; 32]>::from(Sha256::digest(&png[index])));
    }
    assert_eq!(expected.iter().map(|page| page.tables.len()).sum::<usize>(), 2);

    for (format, ext, alternate_ext) in [
        (DocumentFormat::Hwp, "hwp", "hwpx"),
        (DocumentFormat::Hwpx, "hwpx", "hwp"),
    ] {
        let source = dir.path().join(format!("source.{ext}"));
        authoring.save_new_file(authored, source.clone()).unwrap();
        let source_bytes = fs::read(&source).unwrap();
        let mut editing = open();
        let opened = editing.open_file(source.clone()).unwrap();
        assert_eq!(document_structure(&editing, opened), expected, "{format:?} source");
        let snapshot = DraftSnapshot::capture(&editing, opened, format).unwrap();
        let id = store.publish(None, &snapshot).unwrap();
        let mut recovery = open();
        let restored = store.read(&id).unwrap().unwrap().restore(&mut recovery).unwrap();
        assert_eq!(document_structure(&recovery, restored), expected, "{format:?} recovery");
        for output in [format!("{ext}-native.{ext}"), format!("{ext}-converted.{alternate_ext}")] {
            let target = dir.path().join(output);
            recovery.save_new_file(restored, target.clone()).unwrap();
            assert_eq!(recovery.save_document(restored).unwrap().path, target);
            let mut verify = open();
            let reopened = verify.open_file(target.clone()).unwrap();
            assert_eq!(document_structure(&verify, reopened), expected, "{}", target.display());
        }
        assert_eq!(fs::read(source).unwrap(), source_bytes);
    }
}
