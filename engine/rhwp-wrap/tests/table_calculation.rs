use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextRange, DocumentEdit,
    DocumentFormat, NewDocument, TableCalculationError, TableNumberFormat, TablePrecision,
    TextPosition,
};

#[test]
fn calculation_uses_logical_cells_and_formats_the_written_result() {
    let mut document = new_document(NewDocument::default()).unwrap();
    let anchor = BodyParagraph { section: 0, paragraph: 0 };
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: anchor, byte: 0 },
        rows: 2,
        columns: 2,
    }).unwrap();
    let table = document.tables_in_paragraph(anchor).unwrap()[0];
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    for (paragraph, value) in [(cell(0, 0), "1,230.50"), (cell(1, 0), "4.06")] {
        document.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, value).unwrap();
    }
    document.merge_table_cells(table, (0, 0), (0, 1)).unwrap();

    let target = cell(1, 1);
    for (precision, group_thousands, expected) in [
        (TablePrecision::Integer, true, "1,235"),
        (TablePrecision::OneDecimal, true, "1,234.6"),
        (TablePrecision::TwoDecimals, false, "1234.56"),
        (TablePrecision::TwoDecimals, true, "1,234.50"),
    ] {
        let formula = if expected.ends_with(".50") { "=A1+A2-0.06" } else { "=A1+A2" };
        let format = TableNumberFormat { precision, group_thousands };
        assert_eq!(document.calculate_table_cell(target, formula, format).unwrap(), expected);
        assert_eq!(document.cell_paragraph_text(target).unwrap(), expected);
    }
    let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    let before = formats.map(|format| document.encode(format).unwrap());
    let format = TableNumberFormat { precision: TablePrecision::Integer, group_thousands: false };
    for formula in ["=1/0", "=SUM(A1,A2", "=A1)+A2"] {
        assert_eq!(document.preview_table_calculation(target, formula, format), Err(TableCalculationError::InvalidFormula));
        assert_eq!(document.calculate_table_cell(target, formula, format), Err(TableCalculationError::InvalidFormula));
        assert_eq!(formats.map(|format| document.encode(format).unwrap()), before);
    }
    for bytes in before {
        let reopened = open_document(&bytes).unwrap();
        let table = reopened.tables_in_paragraph(anchor).unwrap()[0];
        assert_eq!(reopened.cell_paragraph_text(CellParagraph { table, ..target }).unwrap(), "1,234.50");
        assert_eq!(reopened.cell_paragraph_text(CellParagraph { table, ..cell(1, 0) }).unwrap(), "4.06");
    }
}
