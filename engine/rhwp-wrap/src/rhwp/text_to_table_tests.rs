//! 문자열을 표로 and 표를 문자열로 against Hangul 2024. A private COM instance (12-13) converted
//! text typed in a new document with `TableStringToTable` / `TableTableToString` and saved HWP and
//! HWPX (fixtures `hangul-text-to-table-*` and `hangul-table-to-text-*`); the delimiter cases
//! below are the cells Hangul made from the same text. On 12-14 it converted blocks inside
//! paragraphs, cells with several character shapes, tables whose cells differ and Hangul 97 line
//! drawing boxes (fixtures `hangul-text-to-table-inside…`, `hangul-table-to-text-mixed…`,
//! `hangul-line-drawing-*`). On 12-16 it converted boxes with other text in the block, and both
//! ways in a second section, on a second page and in two columns (`…-second-section`,
//! `…-second-page`, `…-columns`, `…-right-column`).
use ::rhwp::model::control::Control;
use ::rhwp::model::paragraph::{CharShapeRef, ColumnBreakType, Paragraph};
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
        Some(shape) if shape.italic => "italic".to_owned(),
        _ => format!("char {id}"),
    }
}

/// The paragraph's text with `◆` where an object sits, so that the place of a table in the
/// text is compared too.
fn text_with_objects(paragraph: &Paragraph) -> String {
    let mut text = String::new();
    let (mut position, mut placed) = (0, 0);
    for (ch, offset) in paragraph.text.chars().zip(&paragraph.char_offsets) {
        while position + 8 <= *offset && placed < paragraph.controls.len() {
            text.push('◆');
            position += 8;
            placed += 1;
        }
        text.push(ch);
        position = offset + ch.len_utf16() as u32;
    }
    text.extend(std::iter::repeat_n('◆', paragraph.controls.len() - placed));
    text
}

/// Each character's shape class, as runs.
fn char_runs(doc: &crate::Document, paragraph: &Paragraph) -> Vec<String> {
    let mut runs: Vec<String> = Vec::new();
    for offset in &paragraph.char_offsets {
        let id = paragraph.char_shapes.iter().take_while(|shape| shape.start_pos <= *offset).last()
            .or(paragraph.char_shapes.first()).map_or(0, |shape| shape.char_shape_id);
        let class = char_class(doc, id);
        if runs.last() != Some(&class) {
            runs.push(class);
        }
    }
    runs
}

fn describe_paragraph(doc: &crate::Document, paragraph: &Paragraph) -> String {
    let chars: Vec<String> = paragraph.char_shapes.iter().map(|shape| char_class(doc, shape.char_shape_id)).collect();
    let mut chars = chars;
    chars.dedup();
    let first = chars.first().cloned().unwrap_or_default();
    let broken = match paragraph.column_type {
        ColumnBreakType::None | ColumnBreakType::Section | ColumnBreakType::MultiColumn => String::new(),
        kind => format!(" break={kind:?}"),
    };
    format!("{:?} style={} {} first={first} runs={:?}{broken}", text_with_objects(paragraph), paragraph.style_id,
        para_class(doc, paragraph.para_shape_id), char_runs(doc, paragraph))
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
    for (index, section) in doc.inner.core.document().sections.iter().enumerate() {
        if index > 0 {
            found.push(format!("section {index}"));
        }
        found.extend(describe_section(doc, section));
    }
    found
}

fn describe_section(doc: &crate::Document, section: &::rhwp::model::document::Section) -> Vec<String> {
    let mut found = Vec::new();
    for paragraph in &section.paragraphs {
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
    assert!(found[0].contains("style=0 normal first=normal"), "{found:#?}");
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
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Plain,
    Bold,
    Italic,
}

/// Gives paragraph `index` style `styles[index]` with its paragraph shape, and each character
/// the look `look(paragraph, character)` on that style's character shape.
fn restyle(doc: &mut crate::Document, styles: &[u8], look: impl Fn(usize, usize) -> Look) {
    let mut staged = doc.inner.core.document().clone();
    let mut shapes = Vec::new();
    for &style in styles {
        let plain = u32::from(staged.doc_info.styles[usize::from(style)].char_shape_id);
        let bold = staged.find_or_create_char_shape(plain, &CharShapeMods { bold: Some(true), ..CharShapeMods::default() });
        let italic = staged.find_or_create_char_shape(plain, &CharShapeMods { italic: Some(true), ..CharShapeMods::default() });
        shapes.push((plain, bold, italic, staged.doc_info.styles[usize::from(style)].para_shape_id));
    }
    for (index, paragraph) in staged.sections[0].paragraphs.iter_mut().enumerate() {
        let (plain, bold, italic, para) = shapes[index];
        paragraph.style_id = styles[index];
        paragraph.para_shape_id = para;
        let offsets = paragraph.char_offsets.clone();
        let mut runs: Vec<CharShapeRef> = Vec::new();
        for (char_index, offset) in offsets.iter().enumerate() {
            let id = match look(index, char_index) { Look::Plain => plain, Look::Bold => bold, Look::Italic => italic };
            if runs.last().is_none_or(|last| last.char_shape_id != id) {
                runs.push(CharShapeRef { start_pos: if runs.is_empty() { 0 } else { *offset }, char_shape_id: id });
            }
        }
        if runs.is_empty() {
            runs.push(CharShapeRef { start_pos: 0, char_shape_id: plain });
        }
        paragraph.char_shapes = runs;
    }
    staged.sections[0].raw_stream = None;
    doc.inner.core.set_document(staged);
}

/// 문자열을 표로 of the block from byte `from` of paragraph `first` to byte `to` of `last`.
fn convert_block(doc: &mut crate::Document, (first, from): (usize, usize), (last, to): (usize, usize), delimiter: TableDelimiter) -> crate::AppliedEdit {
    let start = TextPosition { paragraph: body(first), byte: from };
    let end = TextPosition { paragraph: body(last), byte: to };
    doc.inner.apply(DocumentEdit::ConvertDelimitedText { start, end, delimiter, keep_delimiter: false }).unwrap()
}

fn texts(doc: &crate::Document) -> Vec<String> {
    doc.inner.core.document().sections[0].paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect()
}

/// Hangul (12-14) converted "AB\tCD" out of "xy AB\tCD zw": the table follows "xy " in the same
/// paragraph and " zw" follows the table there; the caret goes after the table. A block from the
/// middle of one paragraph to the middle of the next did the same with both rows.
#[test]
fn a_block_inside_paragraphs_leaves_the_text_around_the_table_as_hanguls() {
    let mut doc = document_with(&["xy AB\tCD zw"]);
    let applied = convert_block(&mut doc, (0, 3), (0, 8), TableDelimiter::Tab);
    assert_eq!(applied.insertion_end, Some(TextPosition { paragraph: body(0), byte: 3 }));
    assert_eq!(texts(&doc), ["xy  zw"]);
    assert_like_hangul(&doc, &[
        ("HWP", include_bytes!("../../tests/fixtures/hangul-text-to-table-inside.hwp")),
        ("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-inside.hwpx")),
    ]);
    assert!(describe(&doc)[0].starts_with("\"◆◆xy ◆ zw\""), "{:#?}", describe(&doc));

    let mut doc = document_with(&["xy AB\tCD", "EF\tGH zw"]);
    convert_block(&mut doc, (0, 3), (1, 5), TableDelimiter::Tab);
    assert_eq!(texts(&doc), ["xy  zw"]);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-across.hwpx"))]);

    // A block ending at the start of a paragraph ends with the paragraph before it.
    let mut doc = document_with(&["가\t나", "다\t라", "뒤"]);
    convert_block(&mut doc, (0, 0), (2, 0), TableDelimiter::Tab);
    assert_eq!(texts(&doc), ["", "뒤"]);
}

/// The paragraph holding text before the block keeps its style (본문) and the text its bold;
/// without text before the block the paragraph is 바탕글 and the text after the block keeps its
/// italic. Each row's cells take its paragraph's style (본문, 개요 1).
#[test]
fn text_around_the_block_keeps_its_shapes_as_hanguls() {
    let mut doc = document_with(&["xy AB\tCD", "EF\tGH zw"]);
    restyle(&mut doc, &[1, 2], |paragraph, character| if paragraph == 0 && character < 3 { Look::Bold } else { Look::Plain });
    convert_block(&mut doc, (0, 3), (1, 5), TableDelimiter::Tab);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-prefix-styled.hwpx"))]);
    assert!(describe(&doc)[0].contains("style=1 style 1 first=bold runs=[\"bold\", \"normal\"]"), "{:#?}", describe(&doc));

    let mut doc = document_with(&["AB\tCD", "EF\tGH zw"]);
    restyle(&mut doc, &[0, 1], |paragraph, character| if paragraph == 1 && character >= 5 { Look::Italic } else { Look::Plain });
    convert_block(&mut doc, (0, 0), (1, 5), TableDelimiter::Tab);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-suffix-styled.hwpx"))]);
    assert!(describe(&doc)[0].contains("style=0 normal first=normal runs=[\"italic\"]"), "{:#?}", describe(&doc));
}

/// A block starting at a tab and ending after one: the tabs make an empty first cell in the first
/// row and an empty last cell in the second.
#[test]
fn delimiters_at_the_block_edges_make_empty_cells_as_hanguls() {
    let mut doc = document_with(&["xy\tAB\tCD", "EF\tGH\tzw"]);
    convert_block(&mut doc, (0, 2), (1, 6), TableDelimiter::Tab);
    assert_eq!(texts(&doc), ["xyzw"]);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-edge-tabs.hwpx"))]);
}

/// "가나다\t라마" with "나" bold, and "가나\t다라\t마바" with "나\t다" bold and "마바" italic:
/// every run keeps its shape in its cell.
#[test]
fn cells_keep_every_character_shape_run_as_hanguls() {
    let mut doc = document_with(&["가나다\t라마"]);
    restyle(&mut doc, &[0], |_, character| if character == 1 { Look::Bold } else { Look::Plain });
    convert(&mut doc, 0, 0, TableDelimiter::Tab, false);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-runs.hwpx"))]);
    let Some(Control::Table(made)) = doc.inner.core.document().sections[0].paragraphs[0].controls.last() else { panic!() };
    assert_eq!(char_runs(&doc, &made.cells[0].paragraphs[0]), ["normal", "bold", "normal"]);

    let mut doc = document_with(&["가나\t다라\t마바"]);
    restyle(&mut doc, &[0], |_, character| match character { 1..=3 => Look::Bold, 6.. => Look::Italic, _ => Look::Plain });
    convert(&mut doc, 0, 0, TableDelimiter::Tab, false);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-runs-across.hwpx"))]);
}

/// More than 32 rows or columns convert (Hangul has no such bound) and come back as text.
#[test]
fn many_rows_and_columns_convert_both_ways() {
    let lines: Vec<String> = (0..36).map(|row| format!("a{row}\tb")).collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut doc = document_with(&refs);
    convert(&mut doc, 0, 35, TableDelimiter::Tab, false);
    let table = TableAddress { anchor: body(0), control: doc.inner.core.document().sections[0].paragraphs[0].controls.len() - 1 };
    let Some(Control::Table(made)) = doc.inner.core.document().sections[0].paragraphs[0].controls.get(table.control) else { panic!() };
    assert_eq!((made.row_count, made.col_count), (36, 2));
    doc.inner.apply(DocumentEdit::ConvertTableToDelimitedText { table, delimiter: TableDelimiter::Tab }).unwrap();
    assert_eq!(texts(&doc), lines);

    let wide: String = (0..40).map(|column| char::from(b'a' + (column % 26) as u8).to_string()).collect::<Vec<_>>().join("\t");
    let mut doc = document_with(&[&wide]);
    convert(&mut doc, 0, 0, TableDelimiter::Tab, false);
    let table = TableAddress { anchor: body(0), control: doc.inner.core.document().sections[0].paragraphs[0].controls.len() - 1 };
    let Some(Control::Table(made)) = doc.inner.core.document().sections[0].paragraphs[0].controls.get(table.control) else { panic!() };
    assert_eq!((made.row_count, made.col_count), (1, 40));
    doc.inner.apply(DocumentEdit::ConvertTableToDelimitedText { table, delimiter: TableDelimiter::Tab }).unwrap();
    assert_eq!(texts(&doc), [wide]);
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

/// Hangul (12-14) wrote "가가\t나나\t다다" and the other rows of a table whose cells differ: each
/// row paragraph took the style and paragraph shape of its first cell (centred, 본문), every
/// character kept its shape (bold "나나", a half bold "아아", italic "자자"), and each tab took
/// the shape of the end of the cell before it.
#[test]
fn table_to_text_joins_cells_of_different_shapes_as_hanguls() {
    let mut doc = open_document(include_bytes!("../../tests/fixtures/hangul-table-to-text-mixed-before.hwpx")).unwrap();
    let table = TableAddress { anchor: body(0), control: 2 };
    let applied = doc.inner.apply(DocumentEdit::ConvertTableToDelimitedText { table, delimiter: TableDelimiter::Tab }).unwrap();
    assert_eq!(applied.insertion_end, Some(TextPosition { paragraph: body(2), byte: "사사\t아아\t자자".len() }));
    assert_like_hangul(&doc, &[
        ("HWP", include_bytes!("../../tests/fixtures/hangul-table-to-text-mixed.hwp")),
        ("HWPX", include_bytes!("../../tests/fixtures/hangul-table-to-text-mixed.hwpx")),
    ]);
    let found = describe(&doc);
    assert!(found[0].contains("runs=[\"normal\", \"bold\", \"normal\"]"), "{found:#?}");
    assert!(found[2].contains("style=1 style 1") && found[2].contains("runs=[\"normal\", \"bold\", \"italic\"]"), "{found:#?}");
}

/// A cell of two paragraphs ("가가", centred "하하"): the second paragraph starts a paragraph of
/// its own that the next cell joins ("하하\t나나"), in its own shape.
#[test]
fn table_to_text_writes_a_cells_later_paragraphs_as_paragraphs_as_hanguls() {
    let mut doc = open_document(include_bytes!("../../tests/fixtures/hangul-table-to-text-paragraphs-before.hwpx")).unwrap();
    let table = TableAddress { anchor: body(0), control: 2 };
    let applied = doc.inner.apply(DocumentEdit::ConvertTableToDelimitedText { table, delimiter: TableDelimiter::Tab }).unwrap();
    assert_eq!(applied.insertion_end, Some(TextPosition { paragraph: body(2), byte: "라라\t마마".len() }));
    assert_eq!(texts(&doc), ["가가", "하하\t나나", "라라\t마마"]);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-table-to-text-paragraphs.hwpx"))]);
}

const BOX: [&str; 6] = ["┌──┬──┐", "│AB│CD│", "│EF│GH│", "├──┼──┤", "│IJ│KL│", "└──┴──┘"];

/// 선 그리기 문자: Hangul (12-14) made a 2 × 2 table of this box, the two text lines of its first
/// row as two paragraphs of each cell, in the first paragraph, and left the other five lines as
/// empty paragraphs.
#[test]
fn a_line_drawing_box_becomes_hanguls_table() {
    let mut doc = document_with(&BOX);
    let applied = convert(&mut doc, 0, 5, TableDelimiter::LineDrawing, false);
    assert_eq!(applied.insertion_end, Some(TextPosition { paragraph: body(0), byte: 0 }));
    assert_eq!(texts(&doc), ["", "", "", "", "", ""]);
    assert_like_hangul(&doc, &[
        ("HWP", include_bytes!("../../tests/fixtures/hangul-line-drawing-table.hwp")),
        ("HWPX", include_bytes!("../../tests/fixtures/hangul-line-drawing-table.hwpx")),
    ]);
    // The first row of two lines is 2882 tall, as in Hangul.
    assert!(describe(&doc)[1].contains("size 41954x4164"), "{:#?}", describe(&doc));

    // The cells take each line's style and character shapes; the empty lines keep their style.
    let mut doc = document_with(&["┌─┬─┐", "│가│나│", "└─┴─┘"]);
    restyle(&mut doc, &[0, 1, 1], |paragraph, character| if paragraph == 1 && character == 1 { Look::Bold } else { Look::Plain });
    convert(&mut doc, 0, 2, TableDelimiter::LineDrawing, false);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-line-drawing-styled.hwpx"))]);
}

/// Hangul refused a box with a merged cell and a block holding no whole box (12-16: "앞" and a
/// box without its bottom line, or "앞" and "뒤"); Jueony also keeps a box whose own lines the
/// block cuts as text.
#[test]
fn line_drawing_refuses_merged_or_partial_boxes() {
    let refused = |lines: &[&str], start: (usize, usize), end: (usize, usize)| {
        let mut doc = document_with(lines);
        let edit = DocumentEdit::ConvertDelimitedText {
            start: TextPosition { paragraph: body(start.0), byte: start.1 },
            end: TextPosition { paragraph: body(end.0), byte: end.1 },
            delimiter: TableDelimiter::LineDrawing, keep_delimiter: false,
        };
        assert_eq!(doc.inner.apply(edit).unwrap_err(), crate::EditDocumentError::UnsupportedContent, "{lines:?}");
        assert_eq!(texts(&doc), lines, "{lines:?}");
    };
    let merged = ["┌─┬─┐", "│a│b│", "├─┴─┤", "│cd │", "└───┘"];
    refused(&merged, (0, 0), (4, merged[4].len()));
    refused(&BOX, (0, 0), (4, BOX[4].len()));
    refused(&BOX, (1, 0), (5, BOX[5].len()));
    refused(&["앞", BOX[0], BOX[1]], (0, 0), (2, BOX[1].len()));
    refused(&["앞", "뒤"], (0, 0), (1, "뒤".len()));
    refused(&BOX, (0, "┌".len()), (5, BOX[5].len()));
    refused(&BOX, (0, 0), (5, "└".len()));
}

const SMALL_BOX: [&str; 3] = ["┌─┬─┐", "│가│나│", "└─┴─┘"];

/// 선 그리기 문자 with other text in the block (Hangul 12-16, the whole document chosen unless
/// said): the paragraphs before the box lose their text and the first holds the table, the
/// paragraphs after it stay as they are, and from each later line up to the box's bottom the
/// characters at or right of the block's start go.
#[test]
fn line_drawing_converts_the_first_box_of_the_block_as_hanguls() {
    // "앞1", "앞2" and the box: the table in "앞1"'s place, four empty lines.
    let mut doc = document_with(&["앞1", "앞2", SMALL_BOX[0], SMALL_BOX[1], SMALL_BOX[2]]);
    let applied = convert(&mut doc, 0, 4, TableDelimiter::LineDrawing, false);
    assert_eq!(applied.insertion_end, Some(TextPosition { paragraph: body(0), byte: 0 }));
    assert_eq!(texts(&doc), ["", "", "", "", ""]);
    assert_like_hangul(&doc, &[
        ("HWP", include_bytes!("../../tests/fixtures/hangul-line-drawing-text-before.hwp")),
        ("HWPX", include_bytes!("../../tests/fixtures/hangul-line-drawing-text-before.hwpx")),
    ]);

    // A block ending inside "뒤zw" after the box leaves that paragraph whole.
    let mut doc = document_with(&[SMALL_BOX[0], SMALL_BOX[1], SMALL_BOX[2], "뒤zw"]);
    convert_block(&mut doc, (0, 0), (3, "뒤z".len()), TableDelimiter::LineDrawing);
    assert_eq!(texts(&doc), ["", "", "", "뒤zw"]);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-line-drawing-text-after.hwpx"))]);

    // Of two boxes around "중간" only the first becomes a table.
    let mut doc = document_with(&[SMALL_BOX[0], SMALL_BOX[1], SMALL_BOX[2], "중간", SMALL_BOX[0], SMALL_BOX[1], SMALL_BOX[2]]);
    convert(&mut doc, 0, 6, TableDelimiter::LineDrawing, false);
    assert_eq!(texts(&doc), ["", "", "", "중간", SMALL_BOX[0], SMALL_BOX[1], SMALL_BOX[2]]);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-line-drawing-two-boxes.hwpx"))]);

    // A block from after "xy" in "xy앞": "xy" holds the table, and each box line keeps the
    // characters left of where the block starts: one ("┌", "│", "└"), as Hangul, box drawing
    // characters being as wide as Hangul syllables.
    let mut doc = document_with(&["xy앞", SMALL_BOX[0], SMALL_BOX[1], SMALL_BOX[2], "뒤"]);
    let applied = convert_block(&mut doc, (0, 2), (3, SMALL_BOX[2].len()), TableDelimiter::LineDrawing);
    assert_eq!(applied.insertion_end, Some(TextPosition { paragraph: body(0), byte: 2 }));
    let found = texts(&doc);
    assert_eq!((found[0].as_str(), found[4].as_str()), ("xy", "뒤"));
    assert_eq!(&found[1..4], ["┌", "│", "└"]);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-line-drawing-inside.hwpx"))]);

    // A bold "앞" in the indented 본문: the box lines keep the characters left of its start.
    // Hangul kept two ("┌─", "│가", "└─").
    let mut doc = document_with(&["앞", SMALL_BOX[0], SMALL_BOX[1], SMALL_BOX[2], "뒤"]);
    restyle(&mut doc, &[1, 0, 0, 0, 0], |paragraph, _| if paragraph == 0 { Look::Bold } else { Look::Plain });
    convert(&mut doc, 0, 4, TableDelimiter::LineDrawing, false);
    assert_eq!(texts(&doc), ["", "┌─", "│가", "└─", "뒤"]);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-line-drawing-indented.hwpx"))]);
}

/// Both ways in a second section, on a second page (after a page break) and in a body of two
/// columns, left and right (Hangul 12-16): Hangul's tables of "가\t나" / "다\t라" there are those of
/// one page, but as wide as the column less the outer margins (19560 in 2 columns, gap 2268),
/// and their text comes back in the same place.
#[test]
fn text_and_tables_convert_in_any_section_page_and_column_as_hanguls() {
    type Case = (&'static str, &'static [u8], &'static [u8], BodyParagraph);
    let cases: [Case; 4] = [
        ("second section", include_bytes!("../../tests/fixtures/hangul-table-to-text-second-section.hwpx"),
            include_bytes!("../../tests/fixtures/hangul-text-to-table-second-section.hwpx"), BodyParagraph { section: 1, paragraph: 0 }),
        ("second page", include_bytes!("../../tests/fixtures/hangul-table-to-text-second-page.hwpx"),
            include_bytes!("../../tests/fixtures/hangul-text-to-table-second-page.hwpx"), body(1)),
        ("columns", include_bytes!("../../tests/fixtures/hangul-table-to-text-columns.hwpx"),
            include_bytes!("../../tests/fixtures/hangul-text-to-table-columns.hwpx"), body(1)),
        ("right column", include_bytes!("../../tests/fixtures/hangul-table-to-text-right-column.hwpx"),
            include_bytes!("../../tests/fixtures/hangul-text-to-table-right-column.hwpx"), body(1)),
    ];
    for (name, text, table, first) in cases {
        let mut doc = open_document(text).unwrap();
        assert_eq!(doc.inner.core.page_count(), if name == "columns" || name == "right column" { 1 } else { 2 }, "{name}");
        let last = BodyParagraph { paragraph: first.paragraph + 1, ..first };
        let start = TextPosition { paragraph: first, byte: 0 };
        let end = TextPosition { paragraph: last, byte: "다\t라".len() };
        let applied = doc.inner.apply(DocumentEdit::ConvertDelimitedText { start, end, delimiter: TableDelimiter::Tab, keep_delimiter: false })
            .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        assert_eq!(applied.insertion_end, Some(start), "{name}");
        let expected = describe(&open_document(table).unwrap());
        assert_eq!(describe(&doc), expected, "{name}: Hangul's table");
        for (format, again) in reopened(&doc) {
            assert_eq!(describe(&again), expected, "{name} {format:?}");
        }
        if name == "columns" {
            let hwp = describe(&open_document(include_bytes!("../../tests/fixtures/hangul-text-to-table-columns.hwp")).unwrap());
            assert_eq!(hwp, expected, "Hangul's HWP");
        }

        let host = &doc.inner.core.document().sections[first.section].paragraphs[first.paragraph];
        let control = host.controls.iter().position(|control| matches!(control, Control::Table(_))).unwrap();
        let table = TableAddress { anchor: first, control };
        let applied = doc.inner.apply(DocumentEdit::ConvertTableToDelimitedText { table, delimiter: TableDelimiter::Tab })
            .unwrap_or_else(|error| panic!("{name} back: {error:?}"));
        assert_eq!(applied.insertion_end, Some(TextPosition { paragraph: last, byte: "다\t라".len() }), "{name}");
        let expected = describe(&open_document(text).unwrap());
        assert_eq!(describe(&doc), expected, "{name}: Hangul's text");
        for (format, again) in reopened(&doc) {
            assert_eq!(describe(&again), expected, "{name} back {format:?}");
        }
    }
}

/// Sixty rows that Hangul's text made into a table running over two pages (12-16) convert, and
/// the table comes back as the same text.
#[test]
fn a_table_over_two_pages_converts_both_ways() {
    let mut doc = open_document(include_bytes!("../../tests/fixtures/hangul-table-to-text-two-pages.hwpx")).unwrap();
    let lines = texts(&doc);
    assert_eq!((lines.len(), lines[59].as_str()), (60, "a59\tb59"));
    convert(&mut doc, 0, 59, TableDelimiter::Tab, false);
    assert_eq!(doc.inner.core.page_count(), 2);
    let paragraph = &doc.inner.core.document().sections[0].paragraphs[0];
    let control = paragraph.controls.iter().position(|control| matches!(control, Control::Table(_))).unwrap();
    let Some(Control::Table(made)) = paragraph.controls.get(control) else { panic!() };
    assert_eq!((made.row_count, made.col_count), (60, 2));
    let table = TableAddress { anchor: body(0), control };
    doc.inner.apply(DocumentEdit::ConvertTableToDelimitedText { table, delimiter: TableDelimiter::Tab }).unwrap();
    assert_eq!(texts(&doc), lines);
}

/// The height of the table's rows on its first page, as Hangul 2024 saved it (12-16): sixty rows
/// from the top of the page → 64100 (50 rows of 1282) and the 120 rows of three pages the same,
/// sixty rows after five lines → 56408 (44 rows). Each table is otherwise Hangul's.
#[test]
fn a_table_over_pages_keeps_the_height_of_its_first_page_as_hanguls() {
    fn table_height(doc: &crate::Document, paragraph: usize) -> u32 {
        let host = &doc.inner.core.document().sections[0].paragraphs[paragraph];
        host.controls.iter().find_map(|control| match control { Control::Table(table) => Some(table.common.height), _ => None }).unwrap()
    }
    let rows = |count: usize| (0..count).map(|index| format!("a{index}\tb{index}")).collect::<Vec<_>>();

    let sixty = rows(60);
    let mut doc = document_with(&sixty.iter().map(String::as_str).collect::<Vec<_>>());
    convert(&mut doc, 0, 59, TableDelimiter::Tab, false);
    assert_eq!(table_height(&doc, 0), 64100);
    assert_like_hangul(&doc, &[
        ("HWP", include_bytes!("../../tests/fixtures/hangul-text-to-table-two-pages.hwp")),
        ("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-two-pages.hwpx")),
    ]);

    let many = rows(120);
    let mut doc = document_with(&many.iter().map(String::as_str).collect::<Vec<_>>());
    convert(&mut doc, 0, 119, TableDelimiter::Tab, false);
    assert_eq!((doc.inner.core.page_count(), table_height(&doc, 0)), (3, 64100));
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-three-pages.hwpx"))]);

    let mut lines: Vec<String> = (0..5).map(|index| format!("before{index}")).collect();
    lines.extend(rows(60));
    let mut doc = document_with(&lines.iter().map(String::as_str).collect::<Vec<_>>());
    convert(&mut doc, 5, 64, TableDelimiter::Tab, false);
    assert_eq!(table_height(&doc, 5), 56408);
    assert_like_hangul(&doc, &[("HWPX", include_bytes!("../../tests/fixtures/hangul-text-to-table-after-lines.hwpx"))]);
    // Read back with that height, rows 1-44 stay on page 1 in HWP as in HWPX (engine `-zzi`).
    for (format, reopened) in reopened(&doc) {
        let layout = reopened.layout(crate::PageRange(0..reopened.inner.core.page_count())).unwrap();
        let cut: Vec<(u16, u16)> = layout.pages.iter().map(|page| {
            let rows: Vec<u16> = page.table_cells.iter().filter(|cell| cell.column == 0).map(|cell| cell.row).collect();
            (rows[0], *rows.last().unwrap())
        }).collect();
        assert_eq!(cut, [(0, 43), (44, 59)], "{format:?}");
    }

    // A table of one page keeps the height of all its rows.
    let mut doc = document_with(&["가\t나", "다\t라"]);
    convert(&mut doc, 0, 1, TableDelimiter::Tab, false);
    assert_eq!(table_height(&doc, 0), 2 * 1282);
}

/// Hangul 2024 (12-16) lays box drawing characters out as wide as Hangul syllables: a paragraph of
/// 100 "─", "│", "┌" or "┼" breaks after 43 characters like one of "가", and "┌─┬─┐" repeated too.
#[test]
fn box_drawing_characters_are_as_wide_as_hanguls() {
    let hangul = open_document(include_bytes!("../../tests/fixtures/hangul-box-drawing-widths.hwpx")).unwrap();
    let theirs: Vec<String> = hangul.inner.core.document().sections[0].paragraphs.iter().map(|p| p.text.clone()).collect();
    let doc = document_with(&theirs.iter().map(String::as_str).collect::<Vec<_>>());
    let starts = |doc: &crate::Document| -> Vec<Vec<u32>> {
        doc.inner.core.document().sections[0].paragraphs.iter()
            .map(|paragraph| paragraph.line_segs.iter().map(|line| line.text_start).collect()).collect()
    };
    let hangul_starts = starts(&hangul);
    let ours = starts(&doc);
    for (index, (ours, theirs)) in ours.iter().zip(&hangul_starts).enumerate() {
        // The Latin "a" line is left out: only the box drawing and Hangul lines were measured.
        if theirs.len() == 2 {
            continue;
        }
        assert_eq!(ours, theirs, "paragraph {index} {:?}", &doc.inner.core.document().sections[0].paragraphs[index].text[..3]);
    }
}

/// Hangul 2024 (12-16) writes the widths of columns of their own as HWPX `colSz` in the shares of
/// 32768 its HWP files hold (9248/1748/21772, columns 12000 and 28252 wide on A4; the line in the
/// narrow column is 12000 wide). Jueony reads them as shares, makes the table 문자열을 표로 makes
/// in the HWP file (11434 wide), and writes the shares back to HWPX, also for the HWP file.
#[test]
fn hwpx_column_sizes_are_shares_like_hanguls() {
    use ::rhwp::model::page::ColumnDef;
    let hwpx = include_bytes!("../../tests/fixtures/hangul-unequal-columns-text.hwpx");
    let hwp = include_bytes!("../../tests/fixtures/hangul-unequal-columns-text.hwp");
    let columns = |doc: &crate::Document| -> ColumnDef {
        doc.inner.core.document().sections[0].paragraphs[0].controls.iter().find_map(|control| match control {
            Control::ColumnDef(columns) => Some(columns.clone()),
            _ => None,
        }).unwrap()
    };
    let widths = [(crate::PageLength(12_000), crate::PageLength(2_268)), (crate::PageLength(28_252), crate::PageLength(0))];
    for (name, bytes) in [("hwpx", &hwpx[..]), ("hwp", &hwp[..])] {
        let doc = open_document(bytes).unwrap();
        assert_eq!(doc.section_column_widths(0).unwrap(), widths, "{name}");
        for (format, again) in reopened(&doc) {
            let saved = columns(&again);
            assert_eq!((saved.widths.as_slice(), saved.gaps.as_slice(), saved.proportional_widths),
                (&[9248, 21772][..], &[1748, 0][..], true), "{name} {format:?}");
            assert_eq!(again.section_column_widths(0).unwrap(), widths, "{name} {format:?}");
        }
    }
    let mut doc = open_document(hwpx).unwrap();
    let start = TextPosition { paragraph: body(0), byte: 0 };
    let end = TextPosition { paragraph: body(1), byte: "다\t라".len() };
    doc.inner.apply(DocumentEdit::ConvertDelimitedText { start, end, delimiter: TableDelimiter::Tab, keep_delimiter: false }).unwrap();
    let paragraph = &doc.inner.core.document().sections[0].paragraphs[0];
    let made = paragraph.controls.iter().find_map(|control| match control { Control::Table(table) => Some(table), _ => None }).unwrap();
    assert_eq!(made.common.width, 11_434);
    let expected = describe(&open_document(include_bytes!("../../tests/fixtures/hangul-text-to-table-unequal-narrow-first-left.hwp")).unwrap());
    assert_eq!(describe(&doc), expected);
}

/// 문자열을 표로 in two columns of their own widths (Hangul 2024, 12-16, private COM instance:
/// shares 9248/1748/21772 of 32768, columns 12000 and 28252 wide on A4): the table is as wide as
/// the column the block is in less the outer margins, its cells sharing it evenly (11434 = 2 ×
/// 5717 in the narrow column, 27684 = 2 × 13842 in the wide one), whichever side that column is.
/// Hangul writes the same shares as HWPX `colSz` (see `hwpx_column_sizes_are_shares_like_hanguls`).
#[test]
fn text_converts_in_unequal_columns_as_wide_as_its_column_as_hanguls() {
    type Case = (&'static str, &'static [u8], &'static [u8], usize, u32);
    let cases: [Case; 4] = [
        ("narrow first, left", include_bytes!("../../tests/fixtures/hangul-text-to-table-unequal-narrow-first-left-source.hwp"),
            include_bytes!("../../tests/fixtures/hangul-text-to-table-unequal-narrow-first-left.hwp"), 0, 11_434),
        ("narrow first, right", include_bytes!("../../tests/fixtures/hangul-text-to-table-unequal-narrow-first-right-source.hwp"),
            include_bytes!("../../tests/fixtures/hangul-text-to-table-unequal-narrow-first-right.hwp"), 1, 27_684),
        ("wide first, left", include_bytes!("../../tests/fixtures/hangul-text-to-table-unequal-wide-first-left-source.hwp"),
            include_bytes!("../../tests/fixtures/hangul-text-to-table-unequal-wide-first-left.hwp"), 0, 27_684),
        ("wide first, right", include_bytes!("../../tests/fixtures/hangul-text-to-table-unequal-wide-first-right-source.hwp"),
            include_bytes!("../../tests/fixtures/hangul-text-to-table-unequal-wide-first-right.hwp"), 1, 11_434),
    ];
    for (name, text, table, first, width) in cases {
        let mut doc = open_document(text).unwrap();
        let start = TextPosition { paragraph: body(first), byte: 0 };
        let end = TextPosition { paragraph: body(first + 1), byte: "다\t라".len() };
        doc.inner.apply(DocumentEdit::ConvertDelimitedText { start, end, delimiter: TableDelimiter::Tab, keep_delimiter: false })
            .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let paragraph = &doc.inner.core.document().sections[0].paragraphs[first];
        let made = paragraph.controls.iter().find_map(|control| match control { Control::Table(table) => Some(table), _ => None }).unwrap();
        assert_eq!(made.common.width, width, "{name}");
        let expected = describe(&open_document(table).unwrap());
        assert_eq!(describe(&doc), expected, "{name}: Hangul's table");
        for (format, again) in reopened(&doc) {
            assert_eq!(describe(&again), expected, "{name} {format:?}");
        }
    }
}
