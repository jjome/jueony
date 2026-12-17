use crate::{
    new_document, open_document, BodyParagraph, CellField, CellParagraph, CellTextPosition, CellTextRange, Document,
    DocumentFormat, EditDocumentError, NewDocument, StoryParagraph, TableAddress,
};

const KA: usize = "가".len();
const CELL_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-cell.hwp");
const CELL_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-cell.hwpx");

/// A 1×2 table whose first cell holds 가[12]나: a 상호 참조 to the table's number put in with
/// the caret after 가, showing 12 (a refresh would make it 1).
fn referenced_cell() -> (Document, CellParagraph) {
    let mut document = new_document(NewDocument::default()).unwrap();
    let anchor = BodyParagraph { section: 0, paragraph: 0 };
    document.inner.core.create_table_native(0, 0, 0, 1, 2).unwrap();
    let table = document.tables_in_paragraph(anchor).unwrap()[0];
    let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "가나").unwrap();
    let target = document.cross_reference_targets().into_iter().find(|item| item.kind == 0).expect("the table").target;
    assert_eq!(document.insert_story_cross_reference(StoryParagraph::Cell(cell), KA, 0, 1, &target, "12", false, 0), Ok(KA + 2));
    (document, cell)
}

fn text(document: &Document, cell: CellParagraph) -> String {
    document.cell_paragraph_text(cell).unwrap().to_owned()
}

fn texts(document: &Document, cell: CellParagraph) -> Vec<String> {
    (0..8).map_while(|paragraph| document.cell_paragraph_text(CellParagraph { paragraph, ..cell }).ok().map(str::to_owned)).collect()
}

fn reference(bytes: std::ops::Range<usize>) -> CellField {
    CellField { bytes, whole: true, label: "상호 참조" }
}

fn type_at(document: &mut Document, cell: CellParagraph, bytes: std::ops::Range<usize>, typed: &str) -> Result<usize, EditDocumentError> {
    document.replace_cell_text(CellTextRange { paragraph: cell, bytes }, typed).map(|edit| edit.caret.byte)
}

/// Hangul 2024 (12-17): after a 상호 참조 goes into a cell the cell still takes the caret and
/// typing; text typed on either edge of the reference goes outside it, and its own text cannot
/// be typed into or deleted a character at a time.
#[test]
fn a_cell_with_a_reference_takes_the_caret_and_typing_around_it() {
    let (mut document, cell) = referenced_cell();
    assert_eq!(text(&document, cell), "가12나");
    assert_eq!(document.cell_fields(cell), Ok(vec![reference(KA..KA + 2)]));
    for byte in [0, KA, KA + 2, KA + 2 + KA] {
        assert!(document.cell_caret_rect(CellTextPosition { paragraph: cell, byte }).is_ok(), "{byte}");
    }
    // In front of it, behind it, at the cell's start and end.
    assert_eq!(type_at(&mut document, cell, KA..KA, "X"), Ok(KA + 1));
    assert_eq!(type_at(&mut document, cell, KA + 3..KA + 3, "Y"), Ok(KA + 4));
    assert_eq!(type_at(&mut document, cell, 0..0, "앞"), Ok(KA));
    let end = text(&document, cell).len();
    assert_eq!(type_at(&mut document, cell, end..end, "끝"), Ok(end + KA));
    assert_eq!(text(&document, cell), "앞가X12Y나끝");
    let at = 2 * KA + 1;
    assert_eq!(document.cell_fields(cell), Ok(vec![reference(at..at + 2)]));
    // Not inside it, nor over one of its edges; BackSpace on the character before it is fine.
    assert_eq!(type_at(&mut document, cell, at + 1..at + 1, "Z"), Err(EditDocumentError::UnsupportedContent));
    assert_eq!(type_at(&mut document, cell, at + 1..at + 2, ""), Err(EditDocumentError::UnsupportedContent));
    assert_eq!(type_at(&mut document, cell, at - 1..at + 1, ""), Err(EditDocumentError::UnsupportedContent));
    assert_eq!(type_at(&mut document, cell, at - 1..at, ""), Ok(at - 1));
    assert_eq!(text(&document, cell), "앞가12Y나끝");
    assert_eq!(document.cell_fields(cell), Ok(vec![reference(2 * KA..2 * KA + 2)]));
    // A click inside it puts the caret at its nearer edge.
    let inside = document.cell_caret_rect(CellTextPosition { paragraph: cell, byte: 2 * KA + 1 }).unwrap();
    let hit = document.hit_test_cell(inside.page_index, inside.x, inside.y + inside.height / 2.0).unwrap().unwrap();
    assert!([2 * KA, 2 * KA + 2].contains(&hit.byte), "{hit:?}");
    // It comes back from both formats, still a reference, and still takes typing.
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut opened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(text(&opened, cell), "앞가12Y나끝", "{format:?}");
        assert_eq!(opened.cell_fields(cell), Ok(vec![reference(2 * KA..2 * KA + 2)]), "{format:?}");
        assert_eq!(type_at(&mut opened, cell, 2 * KA + 2..2 * KA + 2, "Q"), Ok(2 * KA + 3), "{format:?}");
        assert_eq!(text(&opened, cell), "앞가12QY나끝", "{format:?}");
        assert_eq!(opened.cell_fields(cell), Ok(vec![reference(2 * KA..2 * KA + 2)]), "{format:?}");
    }
}

/// Hangul 2024 (12-17): Delete in front of a 상호 참조 and BackSpace behind it ask "[상호 참조]
/// 를 지울까요?"; 지움 takes the reference and its text away, and the caret stays there.
#[test]
fn delete_and_backspace_take_a_reference_away_whole() {
    let (mut document, cell) = referenced_cell();
    let caret = |byte| CellTextPosition { paragraph: cell, byte };
    assert_eq!(document.delete_cell_field(caret(KA + 2), true), Ok(caret(KA)));
    assert_eq!(text(&document, cell), "가나");
    assert_eq!(document.cell_fields(cell), Ok(Vec::new()));
    assert_eq!(type_at(&mut document, cell, KA..KA, "다"), Ok(2 * KA), "plain again");
    let (mut document, cell) = referenced_cell();
    // Only on its edge, from the side the key goes toward.
    assert_eq!(document.delete_cell_field(caret(KA), true), Err(EditDocumentError::UnsupportedContent));
    assert_eq!(document.delete_cell_field(caret(KA + 2), false), Err(EditDocumentError::UnsupportedContent));
    assert_eq!(document.delete_cell_field(caret(KA), false), Ok(caret(KA)));
    assert_eq!(text(&document, cell), "가나");
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let opened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(text(&opened, cell), "가나", "{format:?}");
        assert_eq!(opened.cell_fields(cell), Ok(Vec::new()), "{format:?}");
    }
}

/// Hangul 2024 (12-17): Enter in front of a 상호 참조 takes it into the new paragraph, behind it
/// leaves it; BackSpace and Delete at the paragraphs' edges join them again with it.
#[test]
fn enter_splits_a_cell_paragraph_on_either_side_of_a_reference() {
    let (mut document, cell) = referenced_cell();
    let caret = |paragraph, byte| CellTextPosition { paragraph: CellParagraph { paragraph, ..cell }, byte };
    assert_eq!(document.split_cell_paragraph(caret(0, KA), false), Ok(caret(1, 0)));
    assert_eq!(texts(&document, cell), ["가", "12나"]);
    assert_eq!(document.cell_fields(CellParagraph { paragraph: 1, ..cell }), Ok(vec![reference(0..2)]));
    assert_eq!(document.split_cell_paragraph(caret(1, 2), false), Ok(caret(2, 0)));
    assert_eq!(texts(&document, cell), ["가", "12", "나"]);
    assert_eq!(document.cell_fields(CellParagraph { paragraph: 1, ..cell }), Ok(vec![reference(0..2)]));
    assert_eq!(document.cell_fields(CellParagraph { paragraph: 2, ..cell }), Ok(Vec::new()));
    for paragraph in 0..3 {
        assert!(document.cell_caret_rect(caret(paragraph, 0)).is_ok(), "{paragraph}");
    }
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let opened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(texts(&opened, cell), ["가", "12", "나"], "{format:?}");
        assert_eq!(opened.cell_fields(CellParagraph { paragraph: 1, ..cell }), Ok(vec![reference(0..2)]), "{format:?}");
    }
    // BackSpace at 나's start, then at 12's start.
    assert_eq!(document.replace_cell_span(caret(1, 2), caret(2, 0), "").map(|edit| edit.caret), Ok(caret(1, 2)));
    assert_eq!(document.replace_cell_span(caret(0, KA), caret(1, 0), "").map(|edit| edit.caret), Ok(caret(0, KA)));
    assert_eq!(texts(&document, cell), ["가12나"]);
    assert_eq!(document.cell_fields(cell), Ok(vec![reference(KA..KA + 2)]));
    // A block that would take part of it is refused.
    assert_eq!(document.split_cell_paragraph(caret(0, KA + 1), false), Err(EditDocumentError::UnsupportedContent));
}

/// Hangul 2024's own file (12-16): a cell holding `칸 [갈피0] [갈피1] [칸갈피]` and a second
/// paragraph with more references takes typing next to them (12-17).
#[test]
fn hangul_s_references_in_a_cell_take_typing() {
    for (bytes, label, format) in [(CELL_HWP, "hwp", DocumentFormat::Hwp), (CELL_HWPX, "hwpx", DocumentFormat::Hwpx)] {
        let mut document = open_document(bytes).unwrap();
        let table = (0..).map(|paragraph| BodyParagraph { section: 0, paragraph })
            .take_while(|anchor| document.paragraph_text(*anchor).is_ok())
            .find_map(|anchor| document.tables_in_paragraph(anchor).ok()?.first().copied())
            .expect("the table");
        let cell = CellParagraph { table: TableAddress { ..table }, row: 0, column: 0, paragraph: 0 };
        let fields = document.cell_fields(cell).unwrap_or_else(|error| panic!("{label}: {error:?}"));
        assert_eq!(fields.len(), 3, "{label}");
        assert!(fields.iter().all(|field| field.whole && field.label == "상호 참조"), "{label}");
        let before = text(&document, cell);
        let end = before.len();
        // Its second paragraph ends with a 책갈피, which is not a field: the cell keeps no caret geometry, typing works.
        assert_eq!(type_at(&mut document, cell, end..end, "끝"), Ok(end + KA), "{label}");
        assert_eq!(text(&document, cell), format!("{before}끝"), "{label}");
        assert_eq!(document.cell_fields(cell).unwrap().len(), 3, "{label}");
        let start = fields[0].bytes.start;
        assert_eq!(type_at(&mut document, cell, start..start, "["), Ok(start + 1), "{label}");
        {
            let opened = open_document(&document.encode(format).unwrap_or_else(|error| panic!("{label} {format:?}: {error:?}"))).unwrap();
            assert_eq!(opened.cell_fields(cell).unwrap().len(), 3, "{label} {format:?}");
            assert!(text(&opened, cell).ends_with('끝'), "{label} {format:?}");
        }
    }
}

const BOXES_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-boxes.hwpx");

/// A 상호 참조 put in at the end of a 글상자's paragraph leaves it taking typing after it and in
/// front of it, the reference staying whole (as in a table cell, Hangul 2024 12-17).
#[test]
fn a_text_box_with_a_reference_takes_typing_around_it() {
    use crate::BodyObjectAddress;
    use ::rhwp::model::control::Control;
    // As a file Jueony wrote, which it can write again.
    let mut document = open_document(&open_document(BOXES_HWPX).unwrap().encode(DocumentFormat::Hwpx).unwrap()).unwrap();
    let (owner, last) = document.inner.core.document().sections[0].paragraphs.iter().enumerate().find_map(|(index, paragraph)| {
        paragraph.controls.iter().enumerate().find_map(|(control, item)| match item {
            Control::Shape(shape) => shape.drawing().and_then(|drawing| drawing.text_box.as_ref()).map(|text_box| {
                (BodyObjectAddress { anchor: BodyParagraph { section: 0, paragraph: index }, control }, 1)
            }),
            _ => None,
        })
    }).expect("a 글상자");
    let before = document.body_text_box_text(owner, last).unwrap().to_owned();
    let end = before.len();
    let target = document.cross_reference_targets().into_iter().find(|item| item.label == "1.첫 제목").expect("the heading").target;
    assert_eq!(document.insert_story_cross_reference(StoryParagraph::TextBox { owner, paragraph: last }, end, 5, 2, &target, "첫 제목", false, 0),
        Ok(end + "첫 제목".len()));
    let after = end + "첫 제목".len();
    assert_eq!(document.replace_body_text_box_text(owner, last, after..after, "끝"), Ok(true));
    assert_eq!(document.replace_body_text_box_text(owner, last, end..end, "["), Ok(true));
    assert_eq!(document.body_text_box_text(owner, last).unwrap(), format!("{before}[첫 제목끝"));
    // Not inside the reference.
    assert_eq!(document.replace_body_text_box_text(owner, last, end + 4..end + 4, "X"), Err(EditDocumentError::UnsupportedContent));
    let opened = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
    assert_eq!(opened.body_text_box_text(owner, last).unwrap(), format!("{before}[첫 제목끝"));
}

/// The cell of [`referenced_cell`] with its field made a `kind` (Jueony cannot put a 누름틀 or a
/// 하이퍼링크 in a cell yet; Hangul's files bring them).
fn cell_with_field(kind: ::rhwp::model::control::FieldType) -> (Document, CellParagraph) {
    use ::rhwp::model::control::Control;
    let (mut document, cell) = referenced_cell();
    let host = &mut document.inner.core.document_mut().sections[0].paragraphs[0];
    let Control::Table(table) = &mut host.controls[cell.table.control] else { panic!("the table") };
    for item in &mut table.cells[0].paragraphs[0].controls {
        if let Control::Field(field) = item {
            field.field_type = kind;
        }
    }
    (document, cell)
}

/// Hangul 2024 (12-17): a 누름틀's or a link's edges each have a caret place outside and one
/// inside (GetPos 0, 1, 9, 10, 11, 19, 20 over 가[링크]나); text typed at an inside place goes
/// into the field, at an outside place outside it.
#[test]
fn typing_inside_the_edge_of_a_click_here_field_goes_into_it() {
    use ::rhwp::model::control::FieldType;
    for (kind, label) in [(FieldType::ClickHere, "누름틀"), (FieldType::Hyperlink, "하이퍼링크")] {
        let (mut document, cell) = cell_with_field(kind);
        let caret = |byte| CellTextPosition { paragraph: cell, byte };
        let field = |bytes: std::ops::Range<usize>| CellField { bytes, whole: false, label };
        assert_eq!(document.cell_fields(cell), Ok(vec![field(KA..KA + 2)]), "{label}");
        assert_eq!(document.type_into_cell_field(caret(KA), true, "X"), Ok(caret(KA + 1)), "{label}");
        assert_eq!(text(&document, cell), "가X12나", "{label}");
        assert_eq!(document.cell_fields(cell), Ok(vec![field(KA..KA + 3)]), "{label}");
        assert_eq!(document.type_into_cell_field(caret(KA + 3), false, "Y"), Ok(caret(KA + 4)), "{label}");
        assert_eq!(document.cell_fields(cell), Ok(vec![field(KA..KA + 4)]), "{label}");
        // The outside places, as before.
        assert_eq!(type_at(&mut document, cell, KA..KA, "앞"), Ok(2 * KA), "{label}");
        assert_eq!(type_at(&mut document, cell, 2 * KA + 4..2 * KA + 4, "뒤"), Ok(3 * KA + 4), "{label}");
        assert_eq!(text(&document, cell), "가앞X12Y뒤나", "{label}");
        assert_eq!(document.cell_fields(cell), Ok(vec![field(2 * KA..2 * KA + 4)]), "{label}");
        // Only on an edge of such a field.
        assert_eq!(document.type_into_cell_field(caret(2 * KA + 1), true, "Z"), Err(EditDocumentError::UnsupportedContent), "{label}");
        assert_eq!(document.type_into_cell_field(caret(2 * KA), false, "Z"), Err(EditDocumentError::UnsupportedContent), "{label}");
        assert_eq!(text(&document, cell), "가앞X12Y뒤나", "{label}");
    }
    // A 상호 참조 has no inside place.
    let (mut document, cell) = referenced_cell();
    let caret = |byte| CellTextPosition { paragraph: cell, byte };
    assert_eq!(document.type_into_cell_field(caret(KA), true, "X"), Err(EditDocumentError::UnsupportedContent));
    assert_eq!(document.type_into_cell_field(caret(KA + 2), false, "X"), Err(EditDocumentError::UnsupportedContent));
    assert_eq!(text(&document, cell), "가12나");
}

/// A field in a cell of a table inside a table cell takes typing around it as in a direct cell
/// (12-17): text on its edges goes outside, its inside is refused.
#[test]
fn a_nested_cell_with_a_reference_takes_typing_around_it() {
    use crate::{CellPathStep, NestedCellAddress};
    use ::rhwp::model::control::Control;
    let (mut document, cell) = referenced_cell();
    {
        let host = &mut document.inner.core.document_mut().sections[0].paragraphs[0];
        let Control::Table(table) = &mut host.controls[cell.table.control] else { panic!("the table") };
        let inner = table.clone();
        let index = table.cell_index_at(0, 1).unwrap();
        let paragraph = &mut table.cells[index].paragraphs[0];
        paragraph.controls.push(Control::Table(inner));
        paragraph.align_ctrl_data_records();
        paragraph.char_count += 8;
    }
    let address = NestedCellAddress {
        anchor: cell.table.anchor,
        path: vec![
            CellPathStep { control: cell.table.control, row: 0, column: 1, paragraph: 0 },
            CellPathStep { control: 0, row: 0, column: 0, paragraph: 0 },
        ],
    };
    assert_eq!(document.nested_cell_text(&address), Ok("가12나"));
    assert_eq!(document.type_nested_cell_text(&address, KA..KA, "X"), Ok(KA + 1));
    assert_eq!(document.type_nested_cell_text(&address, KA + 3..KA + 3, "Y"), Ok(KA + 4));
    assert_eq!(document.nested_cell_text(&address), Ok("가X12Y나"));
    assert_eq!(document.type_nested_cell_text(&address, KA + 2..KA + 2, "Z"), Err(EditDocumentError::UnsupportedContent));
    assert_eq!(document.type_nested_cell_text(&address, KA + 1..KA + 3, ""), Err(EditDocumentError::UnsupportedContent));
    assert_eq!(document.type_nested_cell_text(&address, KA + 3..KA + 4, ""), Ok(KA + 3));
    assert_eq!(document.nested_cell_text(&address), Ok("가X12나"));
    // The direct cell is as it was.
    assert_eq!(text(&document, cell), "가12나");
}

const CLICK_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-click-here-cell.hwp");
const CLICK_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-click-here-cell.hwpx");

/// Hangul 2024's own file (12-17, a private COM instance: `CreateField` after 가 in a 1×2 table,
/// 링크 typed into it, 나 after it). Typing at its inside places goes into it (Hangul: X at 9 made
/// the field X링크 and the caret 10; Y at its inside end X링크Y and the caret 13, still inside),
/// and the field keeps its text through both formats.
#[test]
fn hangul_s_click_here_field_in_a_cell_takes_typing_inside_its_edges() {
    for (bytes, label, own) in [(CLICK_HWP, "hwp", DocumentFormat::Hwp), (CLICK_HWPX, "hwpx", DocumentFormat::Hwpx)] {
        let mut document = open_document(bytes).unwrap();
        let table = (0..).map(|paragraph| BodyParagraph { section: 0, paragraph }).take_while(|anchor| document.paragraph_text(*anchor).is_ok())
            .find_map(|anchor| document.tables_in_paragraph(anchor).ok()?.first().copied()).expect("the table");
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let caret = |byte| CellTextPosition { paragraph: cell, byte };
        let field = |bytes: std::ops::Range<usize>| CellField { bytes, whole: false, label: "누름틀" };
        assert_eq!(text(&document, cell), "가링크나", "{label}");
        assert_eq!(document.cell_fields(cell), Ok(vec![field(KA..3 * KA)]), "{label}");
        assert_eq!(document.type_into_cell_field(caret(KA), true, "X"), Ok(caret(KA + 1)), "{label}");
        assert_eq!(document.type_into_cell_field(caret(3 * KA + 1), false, "Y"), Ok(caret(3 * KA + 2)), "{label}");
        assert_eq!(text(&document, cell), "가X링크Y나", "{label}");
        assert_eq!(document.cell_fields(cell), Ok(vec![field(KA..3 * KA + 2)]), "{label}");
        // BackSpace at its inside end takes its last character (Hangul: X링크, caret 12).
        assert_eq!(type_at(&mut document, cell, 3 * KA + 1..3 * KA + 2, ""), Ok(3 * KA + 1), "{label}");
        assert_eq!(document.cell_fields(cell), Ok(vec![field(KA..3 * KA + 1)]), "{label}");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            // A file Hangul saved need not save in the other format (the engine refuses what it
            // would lose); in its own it must.
            let saved = match document.encode(format) {
                Ok(saved) => saved,
                Err(_) if format != own => continue,
                Err(error) => panic!("{label} {format:?}: {error:?}"),
            };
            let opened = open_document(&saved).unwrap();
            assert_eq!(text(&opened, cell), "가X링크나", "{label} {format:?}");
            assert_eq!(opened.cell_fields(cell), Ok(vec![field(KA..3 * KA + 1)]), "{label} {format:?}");
        }
    }
}
