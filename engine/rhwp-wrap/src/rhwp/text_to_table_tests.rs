//! 문자열을 표로 and 표를 문자열로 against Hangul 2024. A private COM instance (12-13) converted
//! text typed in a new document with `TableStringToTable` / `TableTableToString` and saved HWP and
//! HWPX (fixtures `hangul-text-to-table-*` and `hangul-table-to-text-*`); the delimiter cases
//! below are the cells Hangul made from the same text.
use ::rhwp::model::control::Control;
use ::rhwp::model::paragraph::{CharShapeRef, Paragraph};
use ::rhwp::model::style::CharShapeMods;
use ::rhwp::model::table::Table;

use crate::{
    BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TableAddress, TableDelimiter, TextPosition,
    new_document, open_document,
};

const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn body(paragraph: usize) -> BodyParagraph {
    BodyParagraph { section: 0, paragraph }
}

/// A new document holding `lines` as paragraphs.
fn document_with(lines: &[&str]) -> crate::Document {
    let mut doc = new_document(NewDocument::default()).unwrap();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            let end = doc.inner.core.document().sections[0].paragraphs[index - 1].text.chars().count();
            doc.inner.core.split_paragraph_native(0, index - 1, end, None).unwrap();
        }
        doc.inner.core.insert_text_native(0, index, 0, line).unwrap();
    }
    doc
}

fn convert(doc: &mut crate::Document, first: usize, last: usize, delimiter: TableDelimiter, keep_delimiter: bool) -> crate::AppliedEdit {
    let end = doc.inner.core.document().sections[0].paragraphs[last].text.len();
    let start = TextPosition { paragraph: body(first), byte: 0 };
    doc.inner.apply(DocumentEdit::ConvertDelimitedText { start, end: TextPosition { paragraph: body(last), byte: end }, delimiter, keep_delimiter }).unwrap()
}

/// What a shape id is in its document: `normal` for 바탕글's, `style N` for style N's paragraph
/// shape, `bold` for a bold character shape, otherwise the id.
fn para_class(doc: &crate::Document, id: u16) -> String {
    let styles = &doc.inner.core.document().doc_info.styles;
    match styles.iter().position(|style| style.para_shape_id == id) {
        Some(0) => "normal".to_owned(),
        Some(style) => format!("style {style}"),
        None => format!("para {id}"),
    }
}

fn char_class(doc: &crate::Document, id: u32) -> String {
    let info = &doc.inner.core.document().doc_info;
    match info.char_shapes.get(id as usize) {
        Some(_) if info.styles.first().is_some_and(|style| u32::from(style.char_shape_id) == id) => "normal".to_owned(),
        Some(shape) if shape.bold => "bold".to_owned(),
        _ => format!("char {id}"),
    }
}

fn describe_paragraph(doc: &crate::Document, paragraph: &Paragraph) -> String {
    let chars: Vec<String> = paragraph.char_shapes.iter().map(|shape| char_class(doc, shape.char_shape_id)).collect();
    let mut chars = chars;
    chars.dedup();
    format!("{:?} style={} {} {chars:?}", paragraph.text, paragraph.style_id, para_class(doc, paragraph.para_shape_id))
}

/// The attributes Hangul's 문자열을 표로 table was compared on.
fn describe_table(table: &Table) -> String {
    let common = &table.common;
    format!(
        "{}x{} size {}x{} pageBreak={:?} repeat={} numbering={:?} horz={:?} vert={:?} flow={} wrap={:?} asChar={} \
         out={:?} in={:?} border={}",
        table.row_count, table.col_count, common.width, common.height, table.page_break, table.repeat_header,
        common.numbering_type, common.horz_rel_to, common.vert_rel_to, common.flow_with_text, common.text_wrap,
        common.treat_as_char, (table.outer_margin_left, table.outer_margin_right, table.outer_margin_top, table.outer_margin_bottom),
        (table.padding.left, table.padding.right, table.padding.top, table.padding.bottom),
        table.cells.iter().all(|cell| cell.border_fill_id == table.border_fill_id),
    )
}

/// Every body paragraph, and for a table its attributes and each cell (size, vertical alignment,
/// padding, paragraph).
fn describe(doc: &crate::Document) -> Vec<String> {
    let mut found = Vec::new();
    for paragraph in &doc.inner.core.document().sections[0].paragraphs {
        found.push(describe_paragraph(doc, paragraph));
        for control in &paragraph.controls {
            let Control::Table(table) = control else { continue };
            found.push(format!("  table {}", describe_table(table)));
            for cell in &table.cells {
                let lines: Vec<String> = cell.paragraphs.iter().map(|inner| describe_paragraph(doc, inner)).collect();
                found.push(format!("    ({},{}) {}x{} {:?} pad={:?} {lines:?}", cell.row, cell.col, cell.width, cell.height,
                    cell.vertical_align, (cell.padding.left, cell.padding.right, cell.padding.top, cell.padding.bottom)));
            }
        }
    }
    found
}

fn reopened(doc: &crate::Document) -> Vec<(DocumentFormat, crate::Document)> {
    FORMATS.iter().map(|&format| (format, open_document(&doc.encode(format).unwrap()).unwrap())).collect()
}

fn assert_like_hangul(doc: &crate::Document, hangul: &[(&str, &[u8])]) {
    let ours = describe(doc);
    for (name, bytes) in hangul {
        assert_eq!(describe(&open_document(bytes).unwrap()), ours, "Hangul's {name}");
    }
    for (format, again) in reopened(doc) {
        assert_eq!(describe(&again), ours, "{format:?}");
    }
}

/// Hangul made a 2 × 3 table of the whole document's "가\t나\t다" / "1\t2\t3" in the first
/// paragraph with 바탕글, no paragraph after it, and the caret after the table.
#[test]
fn text_at_the_end_becomes_hanguls_table_without_a_paragraph_after_it() {
    let mut doc = document_with(&["가\t나\t다", "1\t2\t3"]);
    let applied = convert(&mut doc, 0, 1, TableDelimiter::Tab, false);
    assert_eq!(applied.insertion_end, Some(TextPosition { paragraph: body(0), byte: 0 }));
    assert_eq!(doc.inner.core.document().sections[0].paragraphs.len(), 1);
    assert!(doc.caret_rect(TextPosition { paragraph: body(0), byte: 0 }).is_ok());
    assert_like_hangul(&doc, &[
        ("HWP", include_bytes!("../../tests/fixtures/hangul-text-to-table-end.hwp")),
        ("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-end.hwpx")),
    ]);
    let found = describe(&doc);
    assert!(found[1].contains("pageBreak=RowBreak repeat=true numbering=Table horz=Column vert=Para flow=true"), "{found:#?}");
}

/// Between "앞" and "뒤" the table takes the first converted paragraph and "뒤" follows it.
#[test]
fn text_in_the_middle_becomes_hanguls_table_before_the_next_paragraph() {
    let mut doc = document_with(&["앞", "가\t나", "라\t마", "뒤"]);
    let applied = convert(&mut doc, 1, 2, TableDelimiter::Tab, false);
    assert_eq!(applied.insertion_end, Some(TextPosition { paragraph: body(1), byte: 0 }));
    assert_like_hangul(&doc, &[
        ("HWP", include_bytes!("../../tests/fixtures/hangul-text-to-table-middle.hwp")),
        ("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-middle.hwpx")),
    ]);
    let texts: Vec<String> = doc.inner.core.document().sections[0].paragraphs.iter().map(|p| p.text.clone()).collect();
    assert_eq!(texts, ["앞", "", "뒤"]);
}

/// Gives every paragraph style 본문 (1) and its paragraph shape, and `bold` characters bold.
fn style_like_hangul(doc: &mut crate::Document, bold: impl Fn(usize, usize) -> bool) {
    let mut staged = doc.inner.core.document().clone();
    let plain = staged.doc_info.styles[1].char_shape_id;
    let strong = staged.find_or_create_char_shape(u32::from(plain), &CharShapeMods { bold: Some(true), ..CharShapeMods::default() });
    let para = staged.doc_info.styles[1].para_shape_id;
    for (index, paragraph) in staged.sections[0].paragraphs.iter_mut().enumerate() {
        paragraph.style_id = 1;
        paragraph.para_shape_id = para;
        let offsets = paragraph.char_offsets.clone();
        let mut shapes: Vec<CharShapeRef> = Vec::new();
        for (char_index, offset) in offsets.iter().enumerate() {
            let id = if bold(index, char_index) { strong } else { u32::from(plain) };
            if shapes.last().is_none_or(|last| last.char_shape_id != id) {
                shapes.push(CharShapeRef { start_pos: if shapes.is_empty() { 0 } else { *offset }, char_shape_id: id });
            }
        }
        if shapes.is_empty() {
            shapes.push(CharShapeRef { start_pos: 0, char_shape_id: u32::from(plain) });
        }
        paragraph.char_shapes = shapes;
    }
    staged.sections[0].raw_stream = None;
    doc.inner.core.set_document(staged);
}

/// Text of style 본문 in bold: the cells keep the style, its paragraph shape and the bold
/// characters; the table's paragraph is 바탕글.
#[test]
fn styled_text_keeps_its_shapes_in_the_cells_as_hanguls() {
    let mut doc = document_with(&["가\t나", "1\t2"]);
    style_like_hangul(&mut doc, |_, _| true);
    convert(&mut doc, 0, 1, TableDelimiter::Tab, false);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-styled.hwpx"))]);
    let found = describe(&doc);
    assert!(found[0].contains("style=0 normal [\"normal\"]"), "{found:#?}");
    assert!(found[2].contains("style=1 style 1") && found[2].contains("bold"), "{found:#?}");
}

/// "가나\t다라" with "다라" bold made a plain cell and a bold cell.
#[test]
fn each_cell_takes_the_character_shape_of_its_text() {
    let mut doc = document_with(&["가나\t다라"]);
    let mut staged = doc.inner.core.document().clone();
    let strong = staged.find_or_create_char_shape(0, &CharShapeMods { bold: Some(true), ..CharShapeMods::default() });
    let paragraph = &mut staged.sections[0].paragraphs[0];
    let at = paragraph.char_offsets[3];
    paragraph.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: 0 }, CharShapeRef { start_pos: at, char_shape_id: strong }];
    staged.sections[0].raw_stream = None;
    doc.inner.core.set_document(staged);
    convert(&mut doc, 0, 0, TableDelimiter::Tab, false);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-mixed.hwpx"))]);

    // A cell whose text changes shape stays text in Jueony.
    let mut mixed = document_with(&["가나\t다라"]);
    let mut staged = mixed.inner.core.document().clone();
    let strong = staged.find_or_create_char_shape(0, &CharShapeMods { bold: Some(true), ..CharShapeMods::default() });
    let paragraph = &mut staged.sections[0].paragraphs[0];
    let at = paragraph.char_offsets[1];
    paragraph.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: 0 }, CharShapeRef { start_pos: at, char_shape_id: strong }];
    staged.sections[0].raw_stream = None;
    mixed.inner.core.set_document(staged);
    let start = TextPosition { paragraph: body(0), byte: 0 };
    let end = TextPosition { paragraph: body(0), byte: "가나\t다라".len() };
    let edit = DocumentEdit::ConvertDelimitedText { start, end, delimiter: TableDelimiter::Tab, keep_delimiter: false };
    assert_eq!(mixed.inner.apply(edit).unwrap_err(), crate::EditDocumentError::UnsupportedContent);
    assert_eq!(mixed.inner.core.document().sections[0].paragraphs[0].text, "가나\t다라");
}

/// The cells Hangul made from one paragraph with each 분리 방법 (AutoOrDefine, DelimiterType,
/// DelimiterEtc / UserDefine, KeepSeperator).
#[test]
fn delimiters_split_cells_as_hanguls() {
    let text = "a,b\tc   d;e|f*gXYh i";
    let text_of = |delimiter: &TableDelimiter, source: &str, keep| -> Vec<String> {
        delimiter.split_cells(source, keep).into_iter().map(|range| source[range].to_owned()).collect()
    };
    let cases: [(TableDelimiter, &str, bool, &[&str]); 13] = [
        (TableDelimiter::Tab, text, false, &["a,b", "c   d;e|f*gXYh i"]),
        (TableDelimiter::Comma, text, false, &["a", "b\tc   d;e|f*gXYh i"]),
        (TableDelimiter::Spaces, text, false, &["a,b\tc", "d;e|f*gXYh i"]),
        (TableDelimiter::Text("XY".into()), text, false, &["a,b\tc   d;e|f*g", "h i"]),
        (TableDelimiter::Auto, "a   b\tc  d e", false, &["a", "b", "c  d e"]),
        (TableDelimiter::Tab, "a,b\tc", true, &["a,b\t", "c"]),
        (TableDelimiter::Comma, "a,b\tc", true, &["a,", "b\tc"]),
        (TableDelimiter::Text("|".into()), "a,b\tc|d*e;f", false, &["a,b\tc", "d*e;f"]),
        (TableDelimiter::Text(";".into()), "a,b\tc|d*e;f", false, &["a,b\tc|d*e", "f"]),
        (TableDelimiter::Spaces, "a  b   c     d", false, &["a  b", "c", "d"]),
        (TableDelimiter::Text("XY".into()), "aXYbXYc", true, &["aXY", "bXY", "c"]),
        (TableDelimiter::Comma, "a,\"b,c\",d", false, &["a", "\"b", "c\"", "d"]),
        (TableDelimiter::Auto, "a\tb   c", true, &["a\t", "b   ", "c"]),
    ];
    for (delimiter, source, keep, cells) in cases {
        assert_eq!(text_of(&delimiter, source, keep), cells, "{delimiter:?} {source:?} keep={keep}");
    }
    assert_eq!(text_of(&TableDelimiter::Spaces, "a    b", true), ["a    ", "b"]);

    // The same cells reach the table, saved in both formats.
    let mut doc = document_with(&["a,\"b,c\",d"]);
    convert(&mut doc, 0, 0, TableDelimiter::Comma, false);
    for (format, again) in reopened(&doc) {
        let paragraph = &again.inner.core.document().sections[0].paragraphs[0];
        let Some(Control::Table(table)) = paragraph.controls.iter().find(|control| matches!(control, Control::Table(_))) else { panic!("{format:?}") };
        let cells: Vec<&str> = table.cells.iter().map(|cell| cell.paragraphs[0].text.as_str()).collect();
        assert_eq!(cells, ["a", "\"b", "c\"", "d"], "{format:?}");
    }
}

/// Short rows get empty cells and an empty paragraph an empty row (Hangul: "가\t나\t다", "a\tb",
/// "", "x" made a 4 × 3 table, here with letters to keep Hangul's automatic numbering out).
#[test]
fn short_rows_are_padded_with_empty_cells() {
    let mut doc = document_with(&["가\t나\t다", "a\tb", "", "x"]);
    convert(&mut doc, 0, 3, TableDelimiter::Tab, false);
    for (format, again) in reopened(&doc) {
        let paragraph = &again.inner.core.document().sections[0].paragraphs[0];
        let Some(Control::Table(table)) = paragraph.controls.iter().find(|control| matches!(control, Control::Table(_))) else { panic!("{format:?}") };
        let cells: Vec<&str> = table.cells.iter().map(|cell| cell.paragraphs[0].text.as_str()).collect();
        assert_eq!((table.row_count, table.col_count), (4, 3), "{format:?}");
        assert_eq!(cells, ["가", "나", "다", "a", "b", "", "", "", "", "x", "", ""], "{format:?}");
        assert_eq!(again.inner.core.document().sections[0].paragraphs.len(), 1, "{format:?}");
    }
}

/// Hangul's 표를 문자열로 of its own 본문 bold table wrote "가\t나" / "라\t마" in the cells' style
/// and shapes, and left the caret at the end of the last row.
#[test]
fn table_to_text_takes_the_cells_shapes_as_hanguls() {
    let mut doc = open_document(include_bytes!("../../tests/fixtures/hangul-table-to-text-styled-before.hwpx")).unwrap();
    let table = TableAddress { anchor: body(0), control: 2 };
    assert!(matches!(doc.inner.core.document().sections[0].paragraphs[0].controls.get(2), Some(Control::Table(_))));
    let applied = doc.inner.apply(DocumentEdit::ConvertTableToDelimitedText { table, delimiter: TableDelimiter::Tab }).unwrap();
    assert_eq!(applied.insertion_end, Some(TextPosition { paragraph: body(1), byte: "라\t마".len() }));
    assert_like_hangul(&doc, &[
        ("HWP", include_bytes!("../../tests/fixtures/hangul-table-to-text-styled.hwp")),
        ("HWPX", include_bytes!("../../tests/fixtures/hangul-table-to-text-styled.hwpx")),
    ]);
}

/// Hangul joined the cells "가 나 다" / "라 (empty) 바" with a comma, one space and "XY", as they
/// are; a cell holding the delimiter is written as it is too.
#[test]
fn table_to_text_joins_cells_with_hanguls_delimiters() {
    for (delimiter, rows) in [
        (TableDelimiter::Comma, ["가,나,다", "라,,바"]),
        (TableDelimiter::Spaces, ["가 나 다", "라  바"]),
        (TableDelimiter::Text("XY".into()), ["가XY나XY다", "라XYXY바"]),
    ] {
        let mut doc = document_with(&["가\t나\t다", "라\t\t바"]);
        convert(&mut doc, 0, 1, TableDelimiter::Tab, false);
        let table = TableAddress { anchor: body(0), control: doc.inner.core.document().sections[0].paragraphs[0].controls.len() - 1 };
        let applied = doc.inner.apply(DocumentEdit::ConvertTableToDelimitedText { table, delimiter: delimiter.clone() }).unwrap();
        assert_eq!(applied.insertion_end, Some(TextPosition { paragraph: body(1), byte: rows[1].len() }), "{delimiter:?}");
        for (format, again) in reopened(&doc) {
            let texts: Vec<String> = again.inner.core.document().sections[0].paragraphs.iter().map(|p| p.text.clone()).collect();
            assert_eq!(texts, rows, "{delimiter:?} {format:?}");
        }
    }
    let mut doc = document_with(&["a,b\tc"]);
    convert(&mut doc, 0, 0, TableDelimiter::Tab, false);
    let table = TableAddress { anchor: body(0), control: doc.inner.core.document().sections[0].paragraphs[0].controls.len() - 1 };
    // 자동으로 넣기 belongs to 문자열을 표로 only.
    let auto = doc.inner.apply(DocumentEdit::ConvertTableToDelimitedText { table, delimiter: TableDelimiter::Auto });
    assert_eq!(auto.unwrap_err(), crate::EditDocumentError::UnsupportedContent);
    doc.inner.apply(DocumentEdit::ConvertTableToDelimitedText { table, delimiter: TableDelimiter::Comma }).unwrap();
    assert_eq!(doc.inner.core.document().sections[0].paragraphs[0].text, "a,b,c");
}
