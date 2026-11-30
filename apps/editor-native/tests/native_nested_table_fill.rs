use jueony_editor_native::{
    open, CellPathStep, DocumentError, DocumentFormat, DocumentVersion, Jueony, NestedCellAddress, NestedTableFill,
    TableValueEdit, TableValueOutcome,
    view_preferences::{CellTablePath, CellViewLocation},
};

const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn encodings(editor: &Jueony, version: DocumentVersion) -> [Vec<u8>; 2] {
    FORMATS.map(|format| editor.encode_document(version, format).unwrap())
}

/// The full path of one cell of the nested table that `path` opens.
fn nested_cell(path: &CellTablePath, row: u16, column: u16) -> NestedCellAddress {
    let root = path.root();
    let mut control = root.control;
    let mut steps = Vec::new();
    for owner in path.owners() {
        steps.push(CellPathStep { control, row: owner.cell.row, column: owner.cell.column, paragraph: owner.paragraph as usize });
        control = owner.control as usize;
    }
    steps.push(CellPathStep { control, row, column, paragraph: 0 });
    NestedCellAddress { anchor: root.anchor, path: steps }
}

#[test]
fn n010_nested_fixed_value_fill_is_one_edit_that_reopens_in_both_formats() {
    let mut editor = open();
    let fixture = editor.open_document(include_bytes!("fixtures/g132-nested-span.hwpx")).unwrap();
    for input in encodings(&editor, fixture) {
        let original = editor.open_document(&input).unwrap();
        let before = encodings(&editor, original);
        let layout = editor.page_layout(original, 0..1).unwrap();
        let mark = layout.pages[0].text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
        let (path, location, _) = editor.cell_view_resolver(original).unwrap()
            .hit(0, mark.x + mark.width / 2.0, mark.y + mark.height / 2.0).unwrap();
        let CellViewLocation::Caret { cell, .. } = location else { panic!("expected a caret") };
        assert_eq!(path.owners().len(), 1);
        let first = nested_cell(&path, cell.row, cell.column);
        let through = (cell.row, cell.column + 1);
        let right = nested_cell(&path, through.0, through.1);
        assert_eq!(editor.nested_cell_text(original, &first).unwrap(), "왼쪽");
        assert_ne!(editor.nested_cell_text(original, &right).unwrap(), "왼쪽");

        // A plain-text seed is not a date, and a top-level path is not a nested table.
        let dates = NestedTableFill::Dates(jueony_editor_native::TableDateStep::Days(1));
        assert_eq!(editor.preview_nested_table_fill(original, &first, through, dates), Err(DocumentError::InvalidTableDate));
        let top = NestedCellAddress { anchor: first.anchor, path: vec![first.path[0]] };
        assert!(editor.preview_nested_table_fill(original, &top, (0, 0), NestedTableFill::Copies).is_err());

        assert_eq!(editor.preview_nested_table_fill(original, &first, through, NestedTableFill::Copies).unwrap(), ["왼쪽"]);
        let receipt = editor.edit_table_values(original, TableValueEdit::FillNested {
            first: &first, through, fill: NestedTableFill::Copies,
        }).unwrap();
        assert_eq!(receipt.outcome, TableValueOutcome::NestedFilled(1));
        assert_eq!(receipt.version.revision, original.revision + 1);
        assert_eq!(editor.nested_cell_text(receipt.version, &right).unwrap(), "왼쪽");
        let filled = encodings(&editor, receipt.version);
        for bytes in &filled {
            let reopened = editor.open_document(bytes).unwrap();
            assert_eq!(editor.nested_cell_text(reopened, &first).unwrap(), "왼쪽");
            assert_eq!(editor.nested_cell_text(reopened, &right).unwrap(), "왼쪽");
        }
        let unchanged = editor.edit_table_values(receipt.version, TableValueEdit::FillNested {
            first: &first, through, fill: NestedTableFill::Copies,
        }).unwrap();
        assert_eq!((unchanged.version, unchanged.outcome), (receipt.version, TableValueOutcome::NestedFilled(0)));
        let undone = editor.undo(receipt.version).unwrap();
        assert_eq!(encodings(&editor, undone), before);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(encodings(&editor, redone), filled);
    }
}
