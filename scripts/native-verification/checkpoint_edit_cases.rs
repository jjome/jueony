use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentVersion, Jueony, Paragraph, ReplaceCellText,
    ReplaceText, TableSpanEdit, TextPosition, TextRange, open,
};
use std::{fs, path::Path};

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const SECOND: Paragraph = Paragraph { section: 0, index: 1 };
const PREFIX: &str = "앞쪽 Alpha";
const SUFFIX: &str = "다음쪽 Bravo";

fn position(paragraph: Paragraph, byte: usize) -> TextPosition {
    TextPosition { paragraph, byte }
}

fn page_text(editor: &Jueony, version: DocumentVersion, pages: u32) -> Vec<String> {
    let layout = editor.page_layout(version, 0..pages).unwrap();
    assert_eq!(layout.total_pages, pages);
    layout.pages.iter().map(|page| page.text.iter().map(|run| run.text.as_str()).collect()).collect()
}

fn verify_break(editor: &Jueony, version: DocumentVersion) {
    assert_eq!(page_text(editor, version, 2), [PREFIX, SUFFIX]);
    let caret = editor.caret_rect(version, position(SECOND, 0)).unwrap();
    assert_eq!(caret.page_index, 1);
    assert!(caret.height.is_finite() && caret.height > 0.0);
}

fn page_break(directory: &Path) {
    let mut editor = open();
    let empty = editor.create_document().unwrap();
    let text = format!("{PREFIX}{SUFFIX}");
    let authored = editor.replace_text(ReplaceText {
        version: empty,
        range: TextRange { paragraph: FIRST, bytes: 0..0 },
        replacement: &text,
    }).unwrap();
    for extension in ["hwp", "hwpx"] {
        let source = directory.join(format!("page-source.{extension}"));
        editor.save_new_file(authored, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        let before = editor.open_file(source.clone()).unwrap();
        assert_eq!(page_text(&editor, before, 1), [text.as_str()]);
        let at = position(FIRST, PREFIX.len());
        assert_eq!(editor.caret_rect(before, at).unwrap().page_index, 0);
        editor.export_new_pdf(before, 0..1, directory.join(format!("page-before-{extension}.pdf"))).unwrap();

        let edit = editor.insert_page_break(before, at).unwrap();
        assert_eq!(edit.caret, position(SECOND, 0));
        verify_break(&editor, edit.version);
        let undone = editor.undo(edit.version).unwrap();
        assert_eq!(page_text(&editor, undone, 1), [text.as_str()]);
        assert_eq!(editor.caret_rect(undone, at).unwrap().page_index, 0);
        let redone = editor.redo(undone).unwrap();
        verify_break(&editor, redone);
        let target = directory.join(format!("page-break.{extension}"));
        editor.save_new_file(redone, target.clone()).unwrap();
        let reopened = editor.open_file(target).unwrap();
        verify_break(&editor, reopened);
        editor.export_new_pdf(reopened, 0..2, directory.join(format!("page-after-{extension}.pdf"))).unwrap();
        assert_eq!(fs::read(&source).unwrap(), original);
        println!("{extension}: page text 1→2→1→2; caret page 1→2; saved copy reopened; source bytes preserved");
    }
}

fn table_structure(editor: &Jueony, version: DocumentVersion, merged: bool) {
    let layout = editor.page_layout(version, 0..1).unwrap();
    assert_eq!(layout.total_pages, 1);
    let page = &layout.pages[0];
    assert_eq!(page.tables.len(), 1);
    let coordinates: Vec<_> = page.table_cells.iter().map(|cell| (cell.row, cell.column)).collect();
    if merged {
        assert_eq!(coordinates, [(1, 0), (1, 1)]);
        assert_eq!(page.merged_cells.len(), 1);
        let owner = &page.merged_cells[0];
        assert_eq!((owner.row, owner.column), (0, 0));
        assert!((owner.bounds.width - page.tables[0].width).abs() < 0.05);
    } else {
        assert_eq!(coordinates, [(0, 0), (0, 1), (1, 0), (1, 1)]);
        assert!(page.merged_cells.is_empty());
    }
    let text: String = page.text.iter().map(|run| run.text.as_str()).collect();
    for marker in ["왼쪽 Charlie", "오른쪽 Delta", "아래 Echo"] {
        assert!(text.contains(marker), "missing {marker} in {text:?}");
    }
}

fn table_spans(directory: &Path) {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let host = editor.split_paragraph(blank, position(FIRST, 0)).unwrap();
    let anchor = host.caret.paragraph;
    let mut version = editor.insert_table(host.version, host.caret, 2, 2).unwrap();
    let table = editor.tables(version, anchor).unwrap()[0];
    for (row, column, replacement) in [(0, 0, "왼쪽 Charlie"), (0, 1, "오른쪽 Delta"), (1, 0, "아래 Echo")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version,
            range: CellTextRange { paragraph: CellParagraph { table, row, column, paragraph: 0 }, bytes: 0..0 },
            replacement,
        }).unwrap().version;
    }
    for extension in ["hwp", "hwpx"] {
        let source = directory.join(format!("table-source.{extension}"));
        editor.save_new_file(version, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        let before = editor.open_file(source.clone()).unwrap();
        table_structure(&editor, before, false);
        let table = editor.tables(before, anchor).unwrap()[0];
        let merge = TableSpanEdit::Merge { start: (0, 0), end: (0, 1) };
        let merged = editor.edit_table_span(before, table, merge).unwrap();
        table_structure(&editor, merged, true);
        let merged_path = directory.join(format!("table-merged.{extension}"));
        editor.save_new_file(merged, merged_path.clone()).unwrap();
        let reopened = editor.open_file(merged_path).unwrap();
        table_structure(&editor, reopened, true);

        let table = editor.tables(reopened, anchor).unwrap()[0];
        let split = editor.edit_table_span(reopened, table, TableSpanEdit::Split { cell: (0, 0) }).unwrap();
        table_structure(&editor, split, false);
        let undone = editor.undo(split).unwrap();
        table_structure(&editor, undone, true);
        let redone = editor.redo(undone).unwrap();
        let split_path = directory.join(format!("table-split.{extension}"));
        editor.save_new_file(redone, split_path.clone()).unwrap();
        let reopened = editor.open_file(split_path).unwrap();
        table_structure(&editor, reopened, false);
        assert_eq!(fs::read(&source).unwrap(), original);
        println!("{extension}: four direct cells→two direct + one span→four direct; markers and source bytes preserved");
    }
}

fn main() {
    let directory = std::env::args_os().nth(1).expect("Usage: checkpoint_edit_cases <new-directory>");
    let directory = Path::new(&directory);
    fs::create_dir(directory).unwrap();
    let directory = directory.canonicalize().unwrap();
    page_break(&directory);
    table_spans(&directory);
}
