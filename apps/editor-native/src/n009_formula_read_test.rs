use super::*;
use crate::{CellTextRange, TableFormulaFill, TablePrecision};
use std::io::{Cursor, Read, Write};

fn protect_cells(input: &[u8]) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
            .compression_method(entry.compression())).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let xml = String::from_utf8(bytes).unwrap();
            let tc = xml.find("<hp:tc ").unwrap();
            let end = tc + xml[tc..].find('>').unwrap();
            let mut xml = xml;
            let attrs = xml[tc..end].replace("protect=\"0\"", "protect=\"1\"");
            assert_ne!(attrs, xml[tc..end]);
            xml.replace_range(tc..end, &attrs);
            bytes = xml.into_bytes();
        }
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn n009_formula_read_compares_cells_and_rejects_unsupported_targets() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    let initial = editor.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 2).unwrap();
    let table = editor.tables(initial, anchor).unwrap()[0];
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    let mut version = initial;
    for (row, column, replacement) in [(0, 0, "2"), (1, 0, "3"), (0, 1, "9"), (1, 1, "5")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    let protected_bytes = protect_cells(&editor.encode_document(version, DocumentFormat::Hwpx).unwrap());
    let protected = editor.open_document(&protected_bytes).unwrap();
    let nested = editor.open_document(include_bytes!("../tests/fixtures/g132-nested-span.hwpx")).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let reopen = |editor: &mut Jueony, version| {
            let bytes = editor.encode_document(version, format).unwrap();
            editor.open_document(&bytes).unwrap()
        };
        let current = reopen(&mut editor, version);
        let before = editor.encode_document(current, format).unwrap();
        let request = TableFormulaFill {
            first: cell(0, 1), through: (1, 1), template: "=SUM($A$1:$A$2)",
            precision: TablePrecision::Integer, group_thousands: false,
        };
        assert_eq!(editor.compare_table_formula_plan(current, request).unwrap(), vec![
            TableFormulaComparison { target: cell(0, 1), expression: "=SUM(A1:A2)".into(), stored: "9".into(), calculated: "5".into() },
            TableFormulaComparison { target: cell(1, 1), expression: "=SUM(A1:A2)".into(), stored: "5".into(), calculated: "5".into() },
        ]);
        let compare = |editor: &Jueony, version, target| editor.sum_preview_matches_stored(
            version, target, "=SUM(A1:A2)", TablePrecision::Integer, false, "5",
        );
        assert_eq!(compare(&editor, current, cell(0, 1)), Some(false));
        assert_eq!(compare(&editor, current, cell(1, 1)), Some(true));
        assert_eq!(editor.compare_table_formula_plan(current, TableFormulaFill {
            first: cell(1, 1), through: (0, 1), ..request
        }), Err(DocumentError::InvalidRange));
        assert!(editor.compare_table_formula_plan(current, TableFormulaFill { through: (2, 1), ..request }).is_err());
        assert!(editor.compare_table_formula_plan(current, TableFormulaFill { template: "=SUM(A1:A3)", ..request }).is_err());
        assert!(editor.encode_document(current, format).unwrap() == before);
        assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable));
        let locked = reopen(&mut editor, protected);
        assert_eq!(editor.sum_preview_matches_stored(
            locked, cell(0, 0), "=SUM(B1:B2)", TablePrecision::Integer, false, "14",
        ), None);
        assert_eq!(editor.compare_table_formula_plan(locked, TableFormulaFill {
            first: cell(0, 0), through: (0, 0), template: "=B1", ..request
        }), Err(DocumentError::Unsupported));
        let nested = reopen(&mut editor, nested);
        let nested_table = (0..8).find_map(|index| editor.tables(nested, Paragraph { section: 0, index })
            .ok()?.first().copied()).unwrap();
        assert_eq!(compare(&editor, nested, CellParagraph { table: nested_table, ..cell(0, 0) }), None);
        assert_eq!(editor.compare_table_formula_plan(nested, TableFormulaFill {
            first: CellParagraph { table: nested_table, ..cell(0, 0) }, through: (0, 0),
            template: "=1", ..request
        }), Err(DocumentError::Unsupported));
        println!("{format:?}: resolved SUM, stored values, unchanged bytes and protected/nested/reverse rejection");
    }
}
