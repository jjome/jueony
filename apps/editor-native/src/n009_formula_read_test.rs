use super::*;
use crate::{CellTextRange, TableFormulaFill, TablePrecision};
use std::io::{Cursor, Read, Write};

fn protect_cell(input: &[u8], index: usize) -> Vec<u8> {
    rewrite_section(input, |mut xml| {
        let tc = xml.match_indices("<hp:tc ").nth(index).unwrap().0;
        let end = tc + xml[tc..].find('>').unwrap();
        let attrs = xml[tc..end].replace("protect=\"0\"", "protect=\"1\"");
        assert_ne!(attrs, xml[tc..end]);
        xml.replace_range(tc..end, &attrs);
        xml
    })
}

fn rewrite_section(input: &[u8], rewrite: impl Fn(String) -> String) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
            .compression_method(entry.compression())).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Contents/section0.xml" {
            bytes = rewrite(String::from_utf8(bytes).unwrap()).into_bytes();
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
    let initial = editor.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 3).unwrap();
    let table = editor.tables(initial, anchor).unwrap()[0];
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    let mut version = initial;
    for (row, column, replacement) in [(0, 0, "2"), (1, 0, "3"), (0, 1, "9"), (1, 1, "5")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    let plain_bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let protected_bytes = protect_cell(&plain_bytes, 0);
    let protected = editor.open_document(&protected_bytes).unwrap();
    let version = editor.open_document(&plain_bytes).unwrap();
    let formula_source = editor.open_document(&plain_bytes).unwrap();
    let formula = editor.fill_table_formulas(formula_source, TableFormulaFill {
        first: cell(0, 1), through: (0, 1), template: "=SUM(A1:A2)",
        precision: TablePrecision::Integer, group_thousands: false,
    }).unwrap();
    let blocked_bytes = protect_cell(&editor.encode_document(formula, DocumentFormat::Hwpx).unwrap(), 2);
    let blocked = editor.open_document(&blocked_bytes).unwrap();
    let reversed_bytes = rewrite_section(&editor.encode_document(formula, DocumentFormat::Hwpx).unwrap(), |xml| {
        assert!(xml.contains("=SUM(A1:A2)"));
        xml.replace("=SUM(A1:A2)", "=SUM(A2:A1)")
    });
    let reversed = editor.open_document(&reversed_bytes).unwrap();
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
        let stored = reopen(&mut editor, formula);
        let before = editor.encode_document(stored, format).unwrap();
        assert_eq!(editor.adjacent_stored_sum(stored, cell(0, 2)).as_deref(), Some("=SUM(A1:A2)"));
        assert_eq!(editor.adjacent_stored_sum(stored, cell(0, 0)), None);
        assert_eq!(editor.adjacent_stored_sum(stored, cell(2, 2)), None);
        assert_eq!(editor.adjacent_stored_sum(stored, cell(0, 3)), None);
        assert_eq!(editor.preview_table_calculation(stored, cell(0, 2), "=SUM(A1:A2)", TablePrecision::Integer, false).unwrap(), "5");
        assert!(editor.encode_document(stored, format).unwrap() == before);
        assert_eq!(editor.undo(stored), Err(DocumentError::HistoryUnavailable));
        let refresh_target = cell(0, 1);
        if format == DocumentFormat::Hwp {
            assert!(matches!(editor.preview_stored_sum_refresh(stored, refresh_target),
                Err(DocumentError::Unsupported)));
            assert!(editor.encode_document(stored, format).unwrap() == before);
        } else {
            let stale = editor.preview_stored_sum_refresh(stored, refresh_target).unwrap();
            let edited = editor.replace_cell_text(ReplaceCellText {
                version: stored, range: CellTextRange { paragraph: cell(1, 0), bytes: 0..1 },
                replacement: "30",
            }).unwrap().version;
            assert_eq!(editor.apply_stored_sum_refresh(edited, stale), Err(DocumentError::StaleVersion));
            let approval = editor.preview_stored_sum_refresh(edited, refresh_target).unwrap();
            let field_id = approval.field_id();
            assert_eq!((approval.expression(), approval.stored(), approval.calculated()), ("=SUM(A1:A2)", "5", "32"));
            let refreshed = editor.apply_stored_sum_refresh(edited, approval).unwrap();
            assert_eq!(refreshed.revision, edited.revision + 1);
            let undone = editor.undo(refreshed).unwrap();
            assert_eq!(editor.preview_stored_sum_refresh(undone, refresh_target).unwrap().stored(), "5");
            assert_eq!(editor.cell_paragraph(undone, cell(1, 0)).unwrap(), "30");
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.redo(redone), Err(DocumentError::HistoryUnavailable));
            let saved = reopen(&mut editor, redone);
            let preview = editor.preview_stored_sum_refresh(saved, refresh_target).unwrap();
            assert_eq!((preview.field_id(), preview.expression(), preview.stored(), preview.calculated()),
                (field_id, "=SUM(A1:A2)", "32", "32"));
            assert_eq!(editor.apply_stored_sum_refresh(saved, preview), Ok(saved));
            assert_eq!(editor.undo(saved), Err(DocumentError::HistoryUnavailable));
        }
        for (name, fixture) in [("protected destination", blocked), ("reverse expression", reversed)] {
            let source = editor.encode_document(fixture, DocumentFormat::Hwpx).unwrap();
            match editor.encode_document(fixture, format) {
                Ok(bytes) => {
                    let current = editor.open_document(&bytes).unwrap();
                    let before = editor.encode_document(current, format).unwrap();
                    assert_eq!(editor.adjacent_stored_sum(current, cell(0, 2)), None);
                    assert!(editor.encode_document(current, format).unwrap() == before);
                }
                Err(DocumentError::ContentLoss) if format == DocumentFormat::Hwp => {
                    assert_eq!(editor.adjacent_stored_sum(fixture, cell(0, 2)), None);
                    assert!(editor.encode_document(fixture, DocumentFormat::Hwpx).unwrap() == source);
                    println!("{name}: lossy conversion refused before HWP readback");
                }
                other => panic!("{format:?} {name}: unexpected fixture conversion {other:?}"),
            }
        }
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
        assert_eq!(editor.adjacent_stored_sum(nested, CellParagraph { table: nested_table, ..cell(0, 2) }), None);
        assert_eq!(compare(&editor, nested, CellParagraph { table: nested_table, ..cell(0, 0) }), None);
        assert_eq!(editor.compare_table_formula_plan(nested, TableFormulaFill {
            first: CellParagraph { table: nested_table, ..cell(0, 0) }, through: (0, 0),
            template: "=1", ..request
        }), Err(DocumentError::Unsupported));
        println!("{format:?}: resolved SUM, stored values, unchanged bytes and protected/nested/reverse rejection");
    }
}
