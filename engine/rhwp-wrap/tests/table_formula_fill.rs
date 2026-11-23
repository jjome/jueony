use rhwp::{model::control::{Control, FieldType}, DocumentCore};
use rhwp_wrap::{
    new_document, BodyParagraph, CellParagraph, CellTextRange, DocumentEdit, DocumentFormat,
    NewDocument, TableNumberFormat, TablePrecision, TextPosition,
};

#[test]
fn both_serializations_store_the_resolved_references_as_formula_fields() {
    let mut document = new_document(NewDocument::default()).unwrap();
    let anchor = BodyParagraph { section: 0, paragraph: 0 };
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: anchor, byte: 0 }, rows: 2, columns: 3,
    }).unwrap();
    let table = document.tables_in_paragraph(anchor).unwrap()[0];
    for (row, text) in [(0, "3"), (1, "4")] {
        let paragraph = CellParagraph { table, row, column: 0, paragraph: 0 };
        document.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, text).unwrap();
    }
    let first = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
    let format = TableNumberFormat { precision: TablePrecision::OneDecimal, group_thousands: false };
    assert_eq!(document.fill_table_formulas(first, (1, 2), "=A1+$A$1", format).unwrap(), 2);

    for file_format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = document.encode(file_format).unwrap();
        let parsed = DocumentCore::from_bytes(&bytes).unwrap();
        let Control::Table(table_model) = &parsed.document().sections[anchor.section]
            .paragraphs[anchor.paragraph].controls[table.control] else { panic!("missing stored table") };
        let mut ids = Vec::new();
        for (row, expression, value) in [(0, "=A1+A1", "6.0"), (1, "=A2+A1", "7.0")] {
            let index = table_model.cell_index_at(row, 2).unwrap();
            let cell = &table_model.cells[index];
            assert_eq!((cell.row, cell.col), (row, 2));
            let paragraph = &cell.paragraphs[0];
            let [Control::Field(field)] = paragraph.controls.as_slice() else { panic!("missing stored field") };
            assert_eq!(field.field_type, FieldType::Formula);
            assert_eq!(field.command, format!("{expression}??%.1f;;{value}"));
            assert_eq!(paragraph.text, value);
            assert_eq!(paragraph.field_ranges.len(), 1);
            let html = parsed.export_selection_in_cell_html_native(
                anchor.section, anchor.paragraph, table.control, index, 0, 0, 0, value.len(),
            ).unwrap();
            assert!(html.contains(&format!(">{value}<")), "{file_format:?} row {row}: {html}");
            assert!(!html.contains(expression));
            ids.push(field.field_id);
        }
        assert_ne!(ids[0], ids[1]);
    }
}
