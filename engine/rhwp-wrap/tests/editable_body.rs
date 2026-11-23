use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextRange, Document,
    DocumentEdit, DocumentFormat, EditableBodyParagraph, NewDocument, TextPosition, TextRange,
};

fn body(paragraph: usize) -> BodyParagraph {
    BodyParagraph { section: 0, paragraph }
}

fn insert(document: &mut Document, paragraph: BodyParagraph, text: &str) {
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 },
        replacement: text,
    }).unwrap();
}

#[test]
fn editable_body_round_trip_keeps_document_order_and_the_table_address_gap() {
    let mut document = new_document(NewDocument::default()).unwrap();
    insert(&mut document, body(0), "첫🙂문단");
    for (paragraph, byte) in [(body(0), "첫🙂문단".len()), (body(1), 0), (body(2), 0)] {
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph, byte } }).unwrap();
    }
    insert(&mut document, body(3), "끝😀문단");
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: body(2), byte: 0 },
        rows: 1,
        columns: 1,
    }).unwrap();
    let table = document.tables_in_paragraph(body(2)).unwrap()[0];
    let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "표🙂셀").unwrap();

    let expected = [
        EditableBodyParagraph { paragraph: body(0), text: "첫🙂문단" },
        EditableBodyParagraph { paragraph: body(1), text: "" },
        EditableBodyParagraph { paragraph: body(3), text: "" },
        EditableBodyParagraph { paragraph: body(4), text: "끝😀문단" },
    ];
    assert_eq!(document.editable_body_paragraphs().collect::<Vec<_>>(), expected);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.editable_body_paragraphs().collect::<Vec<_>>(), expected, "{format:?}");
        let table = reopened.tables_in_paragraph(body(2)).unwrap()[0];
        assert_eq!(reopened.cell_paragraph_text(CellParagraph { table, ..cell }).unwrap(), "표🙂셀");

        let tail = reopened.editable_body_paragraphs().last().unwrap();
        let start = tail.text.find('😀').unwrap();
        let selected = TextRange { paragraph: tail.paragraph, bytes: start..start + '😀'.len_utf8() };
        assert_eq!(reopened.read_text(selected.clone()).unwrap(), "😀");
        reopened.apply(DocumentEdit::ReplaceText { range: selected, replacement: "한글" }).unwrap();
        assert_eq!(reopened.paragraph_text(body(4)).unwrap(), "끝한글문단");
    }
}
