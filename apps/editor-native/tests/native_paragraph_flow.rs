use jueony_editor_native::{
    DocumentError, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange, open,
};

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const SECOND: Paragraph = Paragraph { section: 0, index: 1 };

#[test]
fn document_commands_preserve_caret_text_and_edit_history() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let full = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: FIRST, bytes: 0..0 },
        replacement: "앞🙂뒤 한글",
    }).unwrap();
    let at = TextPosition { paragraph: FIRST, byte: "앞🙂".len() };

    assert_eq!(editor.split_paragraph(blank, at), Err(DocumentError::StaleVersion));
    let broken = editor.split_paragraph(full, at).unwrap();
    assert_eq!(broken.caret, TextPosition { paragraph: SECOND, byte: 0 });
    assert_eq!(editor.paragraph(broken.version, FIRST).unwrap(), "앞🙂");
    assert_eq!(editor.paragraph(broken.version, SECOND).unwrap(), "뒤 한글");
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(broken.version, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.paragraph(reopened, SECOND).unwrap(), "뒤 한글");
    }

    let joined = editor.join_paragraphs(broken.version, FIRST).unwrap();
    assert_eq!(joined.caret, at);
    assert_eq!(editor.paragraph(joined.version, FIRST).unwrap(), "앞🙂뒤 한글");
    let restored = editor.undo(joined.version).unwrap();
    assert_eq!(editor.paragraph(restored, SECOND).unwrap(), "뒤 한글");
}
