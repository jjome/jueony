use super::{
    ComparisonDestination, ComparisonSelection, ComparisonSide, FlatTableComparison,
    compare_documents_with_flat_table,
};
use crate::{
    CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentSourceLocation, Paragraph,
    ReplaceCellText, TableSpanEdit, TextPosition, open,
};

#[test]
fn same_merged_shape_reports_only_the_cell_start_in_both_saved_formats() {
    let folder = tempfile::tempdir().unwrap();
    let mut editor = open();
    let anchor = Paragraph { section: 0, index: 0 };
    let blank = editor.create_document().unwrap();
    let flat = editor.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 2).unwrap();
    let table = editor.tables(flat, anchor).unwrap()[0];
    let primary = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    let flat_bytes = [
        editor.encode_document(flat, DocumentFormat::Hwp).unwrap(),
        editor.encode_document(flat, DocumentFormat::Hwpx).unwrap(),
    ];
    let after_flat = editor.open_document(&flat_bytes[1]).unwrap();
    let mut merged = |flat, replacement| {
        let version = editor.replace_cell_text(ReplaceCellText {
            version: flat, range: CellTextRange { paragraph: primary, bytes: 0..0 }, replacement,
        }).unwrap().version;
        let version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: CellParagraph { column: 1, ..primary }, bytes: 0..0 },
            replacement: "유지",
        }).unwrap().version;
        editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap()
    };
    let before = merged(flat, "예산 🙂");
    let after = merged(after_flat, "예산안 🙂");
    let before_bytes = [
        editor.encode_document(before, DocumentFormat::Hwp).unwrap(),
        editor.encode_document(before, DocumentFormat::Hwpx).unwrap(),
    ];
    let after_bytes = [
        editor.encode_document(after, DocumentFormat::Hwp).unwrap(),
        editor.encode_document(after, DocumentFormat::Hwpx).unwrap(),
    ];
    let nested = include_bytes!("../tests/fixtures/g132-nested-span.hwpx");
    let nested = editor.open_document(nested).unwrap();
    for (index, (format, extension)) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")].into_iter().enumerate() {
        let current_path = folder.path().join(format!("현재.{extension}"));
        let saved_path = folder.path().join(format!("과거.{extension}"));
        std::fs::write(&current_path, &before_bytes[index]).unwrap();
        std::fs::write(&saved_path, &after_bytes[index]).unwrap();
        let current = editor.open_file(current_path.clone()).unwrap();
        let saved = editor.open_file(saved_path.clone()).unwrap();
        let current_snapshot = editor.encode_document(current, format).unwrap();
        let saved_snapshot = editor.encode_document(saved, format).unwrap();
        let comparison = compare_documents_with_flat_table(&editor, current, &editor, saved).unwrap();
        let Some(FlatTableComparison::Matched {
            table, changes, row_heights, column_widths, cell_alignments, cell_vertical_alignments,
            page_break, header_rows, repeat_header, default_padding, outer_margin,
        }) = comparison.flat_table()
            else { panic!("{extension}: merged table") };
        assert!(row_heights.is_empty() && column_widths.is_empty() && cell_alignments.is_empty() && cell_vertical_alignments.is_empty());
        assert!(page_break.is_none() && header_rows.is_none() && repeat_header.is_none()
            && default_padding.is_none() && outer_margin.is_none());
        assert_eq!(*table, primary.table);
        assert_eq!(changes.len(), 1, "{extension}: one logical cell");
        assert_eq!(changes[0].address, primary);
        assert_eq!(changes[0].before.lines().next(), Some("예산 🙂"));
        assert_eq!(changes[0].after.lines().next(), Some("예산안 🙂"));
        assert_eq!(changes[0].before.lines().nth(1), Some("유지"));
        assert_eq!(changes[0].before.split('\n').skip(1).collect::<Vec<_>>(),
            changes[0].after.split('\n').skip(1).collect::<Vec<_>>());
        for (side, version) in [(ComparisonSide::Before, current), (ComparisonSide::After, saved)] {
            assert_eq!(comparison.resolve_destination(&editor, &editor, side, ComparisonSelection::FlatTableCell { change: 0 }),
                Ok(Some(ComparisonDestination { side, version, location: DocumentSourceLocation::Cell(primary) })));
            let alias = DocumentSourceLocation::Cell(CellParagraph { column: 1, ..primary });
            assert!(editor.source_text(version, alias).is_err());
        }
        let flat = editor.open_document(&flat_bytes[index]).unwrap();
        assert!(matches!(compare_documents_with_flat_table(&editor, current, &editor, flat).unwrap().flat_table(),
            Some(FlatTableComparison::Unavailable)));
        let nested_bytes = editor.encode_document(nested, format).unwrap();
        let nested_left = editor.open_document(&nested_bytes).unwrap();
        let nested_right = editor.open_document(&nested_bytes).unwrap();
        assert!(matches!(compare_documents_with_flat_table(&editor, nested_left, &editor, nested_right).unwrap().flat_table(),
            Some(FlatTableComparison::Unavailable)));
        assert_eq!(editor.encode_document(current, format).unwrap(), current_snapshot);
        assert_eq!(editor.encode_document(saved, format).unwrap(), saved_snapshot);
        assert_eq!(std::fs::read(&current_path).unwrap(), before_bytes[index]);
        assert_eq!(std::fs::read(&saved_path).unwrap(), after_bytes[index]);
        assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable));
        assert_eq!(editor.undo(saved), Err(DocumentError::HistoryUnavailable));

        editor.close_document(saved).unwrap();
        assert!(comparison.resolve_destination(&editor, &editor, ComparisonSide::Before,
            ComparisonSelection::FlatTableCell { change: 0 }).is_err());
        assert_eq!(std::fs::read(&current_path).unwrap(), before_bytes[index]);
    }
}
