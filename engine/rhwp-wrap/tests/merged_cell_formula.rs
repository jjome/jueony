//! N009 table calculations over merged cells: a reference to a position a merged cell covers
//! reads that merged cell, and a range counts each merged cell once, as the engine's own formula
//! fields do. A flat table keeps its existing evaluation.

use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextRange, Document, DocumentFormat,
    NewDocument, PageLength, TableAddress, TableNumberFormat, TablePrecision, TextPosition,
};

const HOST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const WHOLE: TableNumberFormat = TableNumberFormat { precision: TablePrecision::Integer, group_thousands: false };

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

/// A 3×3 table whose first column of rows 1 and 2 is one merged cell holding 10, beside 1 and 2.
/// Made only through the product's own creation, text and merge commands, saved in both formats.
fn merged_numbers() -> [Vec<u8>; 2] {
    let mut document = new_document(NewDocument::default()).expect("new document");
    let table = document.insert_table_with_width(TextPosition { paragraph: HOST, byte: 0 }, 3, 3, PageLength(27_000))
        .expect("new 3x3 table").table;
    for (row, column, text) in [(0, 0, "구분"), (1, 0, "10"), (1, 1, "1"), (2, 1, "2")] {
        document.replace_cell_text(CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 }, text)
            .expect("cell text");
    }
    document.merge_table_cells(table, (1, 0), (2, 0)).expect("vertical merge");
    FORMATS.map(|format| document.encode(format).unwrap_or_else(|error| panic!("{format:?} save: {error:?}")))
}

fn open(format: DocumentFormat, bytes: &[u8]) -> (Document, TableAddress) {
    let document = open_document(bytes).unwrap_or_else(|error| panic!("{format:?} open: {error:?}"));
    let table = document.tables_in_paragraph(HOST).unwrap()[0];
    (document, table)
}

#[test]
fn n009_calculation_reads_a_covered_position_and_counts_a_merged_cell_once_in_both_formats() {
    for (format, bytes) in FORMATS.into_iter().zip(merged_numbers()) {
        let (mut document, table) = open(format, &bytes);
        let target = cell(table, 1, 2);
        for (formula, expected) in [
            // A3 is covered by the merged cell that starts at A2.
            ("=A3", "10"),
            ("=A3+B3", "12"),
            ("=SUM(A3:B3)", "12"),
            // The merged cell lies twice in the range but counts once.
            ("=SUM(A2:B3)", "13"),
            ("=AVERAGE(A2:A3)", "10"),
            ("=COUNT(A2:A3)", "1"),
        ] {
            assert_eq!(document.preview_table_calculation(target, formula, WHOLE).as_deref(), Ok(expected), "{format:?} {formula}");
        }
        let before = document.encode(format).unwrap();
        let undo = document.checkpoint().unwrap();
        assert_eq!(document.calculate_table_cell(cell(table, 2, 2), "=SUM(A3:B3)", WHOLE).as_deref(), Ok("12"), "{format:?}");
        let (saved, saved_table) = open(format, &document.encode(format).unwrap());
        assert_eq!(saved.cell_paragraph_text(cell(saved_table, 2, 2)).unwrap(), "12", "{format:?} reopened");
        assert_eq!(saved.cell_paragraph_text(cell(saved_table, 2, 1)).unwrap(), "2", "{format:?} reopened");
        document.restore_checkpoint(&undo).unwrap();
        assert_eq!(document.encode(format).unwrap(), before, "{format:?}");
    }
}
