use jueony_editor_native::{DocumentError, DocumentFormat, FontWeight, PageLength, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, MasterPageText, NewDocument, TextPosition, TextRange};

#[test]
fn master_position_preserves_custom_style_neighbor_and_original_bytes() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞 구역뒤 구역",
    }).unwrap();
    fixture.insert_section_break(TextPosition { paragraph, byte: "앞 구역".len() }).unwrap();
    let style = MasterPageText {
        text: "바탕쪽 서식".into(), x: rhwp_wrap::PageLength(1200), y: rhwp_wrap::PageLength(3000),
        font_size: 1400, color: [14, 75, 142], bold: true,
    };
    fixture.set_section_master_text(0, Some(&style)).unwrap();
    let moved = PageLength(2600);
    let mut editor = open();
    for (wire, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let source = editor.open_document(&fixture.encode(wire).unwrap()).unwrap();
        let before = editor.encode_document(source, format).unwrap();
        let initial = editor.section_master_position(source, 0).unwrap();
        let neighbor = editor.page_layout(source, 1..2).unwrap();
        assert_eq!(editor.set_section_master_position(source, 0, initial), Ok(source));
        assert_eq!(editor.set_section_master_position(source, 1, moved), Err(DocumentError::Unsupported));
        assert_eq!(editor.set_section_master_position(source, 0, PageLength(u32::MAX)), Err(DocumentError::InvalidPageGeometry));
        assert_eq!(editor.encode_document(source, format).unwrap(), before);

        let changed = editor.set_section_master_position(source, 0, moved).unwrap();
        assert_eq!(editor.set_section_master_position(source, 0, moved), Err(DocumentError::StaleVersion));
        let saved = editor.encode_document(changed, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        let wrap = rhwp_wrap::open_document(&saved).unwrap();
        let expected = MasterPageText {
            x: rhwp_wrap::PageLength(moved.0), ..style.clone()
        };
        assert_eq!(wrap.section_master_text(0), Ok(Some(expected)));
        assert_eq!(wrap.section_master_text(1), Ok(None));
        assert_eq!(editor.page_layout(reopened, 1..2).unwrap(), neighbor);
        let layout = editor.page_layout(reopened, 0..1).unwrap();
        let run = layout.pages[0].text.iter().find(|run| run.text == style.text).unwrap();
        assert_eq!(run.font_weight, FontWeight::Bold);
        let restored = editor.undo(changed).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), before);
        let redone = editor.redo(restored).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved);
    }
}
