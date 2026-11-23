use jueony_editor_native::{
    CellParagraph, DocumentError, DocumentFormat, DocumentVersion, Jueony, PageLength, Paragraph,
    ReplaceText, TableAddress, TableColumnSide, TableDimensions, TextPosition, TextRange, open,
};

const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const START: TextPosition = TextPosition { paragraph: FIRST, byte: 0 };
const EXACT: PageLength = PageLength(21_501);

fn encodings(editor: &Jueony, version: DocumentVersion) -> [Vec<u8>; 2] {
    FORMATS.map(|format| editor.encode_document(version, format).unwrap())
}

fn insert_text(editor: &mut Jueony, version: DocumentVersion, text: &str) -> DocumentVersion {
    editor.replace_text(ReplaceText {
        version,
        range: TextRange { paragraph: FIRST, bytes: 0..0 },
        replacement: text,
    }).unwrap()
}

fn assert_table_width(editor: &Jueony, version: DocumentVersion, table: TableAddress, lengths: &[u32]) {
    assert_eq!(editor.tables(version, table.anchor).unwrap(), [table]);
    let layout = editor.page_layout(version, 0..1).unwrap();
    let page = &layout.pages[0];
    let physical_width = f64::from(lengths.iter().sum::<u32>()) / 75.0;
    assert_eq!(page.tables.len(), 1);
    assert!((page.tables[0].width - physical_width).abs() < 0.02);
    assert_eq!(page.table_cells.len(), lengths.len() * 2);
    for cell in &page.table_cells {
        assert_eq!(cell.table, table);
        assert!((cell.bounds.width - f64::from(lengths[usize::from(cell.column)]) / 75.0).abs() < 0.02);
    }
}

#[test]
fn exact_table_width_returns_the_created_table_and_is_one_reversible_edit_in_both_formats() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let written = insert_text(&mut editor, blank, "앞🙂뒤😀");
    let at = TextPosition { paragraph: FIRST, byte: "앞🙂".len() };
    for bytes in encodings(&editor, written) {
        let original = editor.open_document(&bytes).unwrap();
        let before = encodings(&editor, original);
        let receipt = editor.insert_table_with_width(original, at, 2, 2, EXACT).unwrap();
        assert_eq!(receipt.version.document, original.document);
        assert_eq!(receipt.version.revision, original.revision + 1);
        assert_eq!(receipt.width, EXACT);
        assert_eq!(receipt.dimensions, TableDimensions { rows: 2, columns: 2 });
        assert_eq!(receipt.table.anchor, Paragraph { index: 1, ..FIRST });
        let cell = CellParagraph { table: receipt.table, row: 0, column: 0, paragraph: 0 };
        assert_eq!(editor.cell_paragraph(receipt.version, cell).unwrap(), "");
        let following = Paragraph { index: 3, ..FIRST };
        assert_eq!(editor.paragraph(receipt.version, FIRST).unwrap(), "앞🙂");
        assert_eq!(editor.paragraph(receipt.version, following).unwrap(), "뒤😀");
        assert_table_width(&editor, receipt.version, receipt.table, &[10_751, 10_750]);
        assert_eq!(editor.insert_table_with_width(original, at, 2, 2, EXACT), Err(DocumentError::StaleVersion));

        let custom = encodings(&editor, receipt.version);
        let undone = editor.undo(receipt.version).unwrap();
        assert_eq!(undone.revision, receipt.version.revision + 1);
        assert_eq!(encodings(&editor, undone), before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(redone.revision, undone.revision + 1);
        assert_eq!(encodings(&editor, redone), custom);
        for serialized in custom {
            let reopened = editor.open_document(&serialized).unwrap();
            assert_table_width(&editor, reopened, receipt.table, &[10_751, 10_750]);
            assert_eq!(editor.paragraph(reopened, following).unwrap(), "뒤😀");
            let enlarged = editor.insert_table_column(reopened, receipt.table, 0, TableColumnSide::Right).unwrap();
            assert_table_width(&editor, enlarged.version, receipt.table, &[10_751, 10_751, 10_750]);
        }

        let standard = editor.open_document(&bytes).unwrap();
        let standard = editor.insert_table(standard, at, 2, 2).unwrap();
        assert!(editor.page_layout(standard, 0..1).unwrap().pages[0].tables[0].width > f64::from(EXACT.0) / 75.0);
    }
}

#[test]
fn width_and_fit_failures_are_distinct_and_leave_a_preexisting_redo_intact() {
    let mut editor = open();
    let base = editor.create_document().unwrap();
    let mut compact = editor.section_page_setup(base, 0).unwrap();
    compact.margins.bottom = PageLength(compact.paper_height.0 - compact.margins.top.0
        - compact.margins.header.0 - compact.margins.footer.0 - 3_400);
    let configured = editor.set_section_page_setup(base, 0, compact).unwrap();
    for bytes in encodings(&editor, configured) {
        let original = editor.open_document(&bytes).unwrap();
        let written = insert_text(&mut editor, original, "복원🙂");
        let current = editor.undo(written).unwrap();
        let before = encodings(&editor, current);
        let layout = editor.page_layout(current, 0..1).unwrap();

        assert_eq!(editor.insert_table_with_width(written, START, 0, 2, PageLength(1)), Err(DocumentError::StaleVersion));
        assert_eq!(editor.insert_table_with_width(current, START, 2, 2, PageLength(2_040)), Err(DocumentError::InvalidTableWidth));
        assert_eq!(editor.insert_table_with_width(current, START, 4, 2, EXACT), Err(DocumentError::TableCreationWouldChangeLayout));
        assert_eq!(encodings(&editor, current), before);
        assert_eq!(editor.page_layout(current, 0..1).unwrap(), layout);
        assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(current).unwrap();
        assert_eq!(redone.revision, current.revision + 1);
        assert_eq!(editor.paragraph(redone, FIRST).unwrap(), "복원🙂");
        assert!(editor.tables(redone, FIRST).unwrap().is_empty());
    }
}
