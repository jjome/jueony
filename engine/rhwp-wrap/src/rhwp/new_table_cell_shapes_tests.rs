//! The shapes of a new table's cells. Hangul 2024 (measured 12-13 through a private COM
//! instance) made 2 × 2 tables with 표 만들기 in a paragraph with a left margin of 2000, an indent
//! of 1000, centre alignment, 160% line spacing and a bold 15pt character shape: in the body, in
//! that table's first cell (shaped the same) and after a paragraph of style 본문. Every new cell
//! paragraph was stored with 바탕글 (`styleIDRef="0"`) and its shapes (`paraPrIDRef="0"`,
//! `charPrIDRef="0"`) and the line width of the cell less its inner margins rounded down to 4;
//! only the paragraph holding the table took the caret paragraph's shapes. 문자열을 표로, by
//! contrast, kept the text's own shapes in the cells.
use ::rhwp::document_core::{TableColumnWidths, TableCreationOptions};
use ::rhwp::model::control::Control;
use ::rhwp::model::paragraph::{CharShapeRef, Paragraph};
use ::rhwp::model::style::{Alignment, CharShapeMods, LineSpacingType, ParaShapeMods};

use crate::{
    BodyParagraph, CellParagraph, CellTextPosition, CellTextRange, DocumentEdit, DocumentFormat, NewDocument,
    TableAddress, TextPosition, new_document, open_document,
};

/// One line for a paragraph and each paragraph of the tables it holds: its text, style, shapes
/// (`caret` for those of the document's first paragraph, `normal` for 바탕글's) and line widths.
fn describe(doc: &crate::Document, paragraphs: usize) -> Vec<String> {
    let document = doc.inner.core.document();
    let normal = document.doc_info.styles.first().map_or((0, 0), |style| (style.para_shape_id, u32::from(style.char_shape_id)));
    let first = &document.sections[0].paragraphs[0];
    let caret = (first.para_shape_id, first.char_shapes.last().map_or(0, |shape| shape.char_shape_id));
    let class = |paragraph: &Paragraph| {
        let ids = (paragraph.para_shape_id, paragraph.char_shapes.iter().map(|shape| shape.char_shape_id).collect::<Vec<_>>());
        if ids.0 == caret.0 && ids.1.iter().all(|&id| id == caret.1) {
            "caret".to_owned()
        } else if ids.0 == normal.0 && ids.1 == [normal.1] {
            "normal".to_owned()
        } else {
            format!("{ids:?}")
        }
    };
    fn walk(paragraph: &Paragraph, depth: usize, class: &dyn Fn(&Paragraph) -> String, found: &mut Vec<String>) {
        let widths: Vec<i32> = paragraph.line_segs.iter().map(|line| line.segment_width).collect();
        found.push(format!("{}{:?} style={} {} {widths:?}", "  ".repeat(depth), paragraph.text, paragraph.style_id, class(paragraph)));
        for control in &paragraph.controls {
            let Control::Table(table) = control else { continue };
            for cell in &table.cells {
                found.push(format!("{}cell ({},{}) {}", "  ".repeat(depth + 1), cell.row, cell.col, cell.width));
                for inner in &cell.paragraphs {
                    walk(inner, depth + 2, class, found);
                }
            }
        }
    }
    let mut found = Vec::new();
    for paragraph in document.sections[0].paragraphs.iter().take(paragraphs) {
        walk(paragraph, 0, &class, &mut found);
    }
    found
}

/// Gives `paragraph` the paragraph and character shapes Hangul was given, added to the document.
fn shape_like_hangul(document: &mut ::rhwp::model::document::Document, at: impl FnOnce(&mut ::rhwp::model::document::Document) -> &mut Paragraph) {
    let para = document.find_or_create_para_shape(0, &ParaShapeMods {
        alignment: Some(Alignment::Center),
        line_spacing: Some(160),
        line_spacing_type: Some(LineSpacingType::Percent),
        indent: Some(1000),
        margin_left: Some(2000),
        ..ParaShapeMods::default()
    });
    let character = document.find_or_create_char_shape(0, &CharShapeMods { bold: Some(true), base_size: Some(1500), ..CharShapeMods::default() });
    let paragraph = at(document);
    paragraph.para_shape_id = para;
    paragraph.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: character }];
}

/// Hangul's document of the measurement: "AB" in the shaped paragraph, the table made at its end,
/// "CD" typed in its shaped first cell and a table made at the end of that.
fn hanguls() -> [(&'static str, &'static [u8]); 2] {
    [
        ("HWP", include_bytes!("../../tests/fixtures/hangul-new-table-shaped.hwp")),
        ("HWPX", include_bytes!("../../tests/fixtures/hangul-new-table-shaped.hwpx")),
    ]
}

/// Makes a 2 × 2 table of 41954 at `at` of body paragraph `paragraph` with the engine's 표 만들기,
/// as [`crate::Document::insert_table_with_width`] does after its checks. Those checks refuse a
/// paragraph with a left margin: the engine places its new table from the paragraph, moved right
/// by the margin and past the body (Hangul places it from the column), so the shaped paragraphs
/// of Hangul's measurement go to the engine directly.
fn make_body_table(doc: &mut crate::Document, paragraph: usize, at: usize) -> TableAddress {
    let options = TableCreationOptions { column_widths: Some(TableColumnWidths::Absolute(vec![20977; 2])), ..TableCreationOptions::default() };
    let reply = doc.inner.core.create_table_with_options_native(0, paragraph, at, 2, 2, &options).unwrap();
    let reply: serde_json::Value = serde_json::from_str(&reply).unwrap();
    let anchor = BodyParagraph { section: 0, paragraph: reply["paraIdx"].as_u64().unwrap() as usize };
    TableAddress { anchor, control: reply["controlIdx"].as_u64().unwrap() as usize }
}

#[test]
fn new_tables_give_their_cells_normal_shapes_as_hanguls() {
    let mut doc = new_document(NewDocument::default()).unwrap();
    doc.inner.core.insert_text_native(0, 0, 0, "AB").unwrap();
    let mut staged = doc.inner.core.document().clone();
    shape_like_hangul(&mut staged, |document| &mut document.sections[0].paragraphs[0]);
    staged.sections[0].raw_stream = None;
    doc.inner.core.set_document(staged);

    let table = make_body_table(&mut doc, 0, 2);
    let first = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    let mut staged = doc.inner.core.document().clone();
    shape_like_hangul(&mut staged, |document| {
        let Control::Table(made) = &mut document.sections[0].paragraphs[1].controls[0] else { unreachable!() };
        &mut made.cells[0].paragraphs[0]
    });
    staged.sections[0].raw_stream = None;
    doc.inner.core.set_document(staged);
    doc.replace_cell_text(CellTextRange { paragraph: first, bytes: 0..0 }, "CD").unwrap();
    doc.insert_table_in_cell(CellTextPosition { paragraph: first, byte: 2 }, 2, 2).unwrap();

    let ours = describe(&doc, 2);
    for (name, bytes) in hanguls() {
        assert_eq!(describe(&open_document(bytes).unwrap(), 2), ours, "Hangul's {name}");
    }
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        assert_eq!(describe(&open_document(&doc.encode(format).unwrap()).unwrap(), 2), ours, "{format:?}");
    }
}

/// The third table of Hangul's document was made after "EF" in a paragraph of style 본문 (1):
/// its cells still have style 0. Jueony's do too.
#[test]
fn a_table_made_in_another_style_gives_its_cells_normal() {
    for (name, bytes) in hanguls() {
        let found = describe(&open_document(bytes).unwrap(), 4);
        assert_eq!(found.iter().filter(|line| line.contains("style=0 normal [19956]")).count(), 3 + 4, "{name}: {found:#?}");
        assert!(found[found.len() - 9].starts_with("\"\" style=1 caret"), "{name}: {found:#?}");
    }
    let mut doc = new_document(NewDocument::default()).unwrap();
    doc.inner.core.insert_text_native(0, 0, 0, "EF").unwrap();
    let mut staged = doc.inner.core.document().clone();
    staged.sections[0].paragraphs[0].style_id = 1;
    staged.sections[0].paragraphs[0].para_shape_id = staged.doc_info.styles[1].para_shape_id;
    staged.sections[0].raw_stream = None;
    doc.inner.core.set_document(staged);
    make_body_table(&mut doc, 0, 2);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let found = describe(&open_document(&doc.encode(format).unwrap()).unwrap(), 2);
        assert_eq!(found.iter().filter(|line| line.contains("style=0 normal [19956]")).count(), 4, "{format:?}: {found:#?}");
        assert!(found[1].starts_with("\"\" style=1 "), "{format:?}: {found:#?}");
    }
}

/// 문자열을 표로 keeps the text's shapes in the cells (Hangul: the cells "A" and "B" kept the
/// shaped paragraph's paraPrIDRef and charPrIDRef). Jueony converts only text of character shape
/// 0, and keeps the paragraph shape.
#[test]
fn text_made_into_a_table_keeps_its_paragraph_shape() {
    let hangul = open_document(include_bytes!("../../tests/fixtures/hangul-text-to-table-shaped.hwpx")).unwrap();
    let section = &hangul.inner.core.document().sections[0];
    let Control::Table(table) = section.paragraphs.iter().flat_map(|p| &p.controls).find(|c| matches!(c, Control::Table(_))).unwrap() else { unreachable!() };
    let shaped: Vec<(u16, Vec<u32>, &str)> = table.cells.iter().map(|cell| {
        let p = &cell.paragraphs[0];
        (p.para_shape_id, p.char_shapes.iter().map(|shape| shape.char_shape_id).collect(), p.text.as_str())
    }).collect();
    assert!(shaped.iter().all(|(para, chars, _)| *para != 0 && chars.iter().all(|&id| id != 0)), "{shaped:?}");

    let mut doc = new_document(NewDocument::default()).unwrap();
    doc.inner.core.insert_text_native(0, 0, 0, "A\tB").unwrap();
    let mut staged = doc.inner.core.document().clone();
    shape_like_hangul(&mut staged, |document| &mut document.sections[0].paragraphs[0]);
    let paragraph = &mut staged.sections[0].paragraphs[0];
    let para = paragraph.para_shape_id;
    paragraph.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: 0 }];
    staged.sections[0].raw_stream = None;
    doc.inner.core.set_document(staged);
    let start = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
    doc.inner.apply(DocumentEdit::ConvertTabularText { start, end: TextPosition { byte: 3, ..start } }).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
        let section = &reopened.inner.core.document().sections[0];
        let Control::Table(table) = section.paragraphs.iter().flat_map(|p| &p.controls).find(|c| matches!(c, Control::Table(_))).unwrap() else { unreachable!() };
        let cells: Vec<(u16, u8, &str)> = table.cells.iter().map(|cell| (cell.paragraphs[0].para_shape_id, cell.paragraphs[0].style_id, cell.paragraphs[0].text.as_str())).collect();
        assert_eq!(cells, [(para, 0, "A"), (para, 0, "B")], "{format:?}");
    }
}
