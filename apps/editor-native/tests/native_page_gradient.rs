use jueony_editor_native::{BackgroundParity, DocumentError, DocumentFormat, PageGradient, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextPosition, TextRange};

#[test]
fn two_color_page_background_round_trips_in_each_format() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫째둘째셋째",
    }).unwrap();
    fixture.insert_section_break(TextPosition { paragraph, byte: "첫째둘째".len() }).unwrap();
    fixture.insert_page_break(TextPosition { paragraph, byte: "첫째".len() }).unwrap();
    let common = PageGradient { start: [11, 45, 177], end: [240, 214, 81], angle: 90 };
    let odd = PageGradient { start: [195, 57, 108], end: [48, 217, 150], angle: 0 };
    let base_color = Some([230, 232, 237]);
    let mut editor = open();
    for (wire, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let source = editor.open_document(&fixture.encode(wire).unwrap()).unwrap();
        let source = editor.set_section_solid_background(source, 0, base_color).unwrap();
        let before = editor.encode_document(source, format).unwrap();
        let normal = editor.open_document(&before).unwrap();
        let original = editor.page_layout(normal, 0..3).unwrap();
        let policy = editor.section_page_border_policy(normal, 0).unwrap();
        for invalid in [PageGradient { angle: 361, ..common }, PageGradient { end: common.start, ..common }] {
            assert_eq!(editor.set_section_page_gradient(normal, 0, None, invalid), Err(DocumentError::InvalidPageGeometry));
        }
        assert_eq!(editor.encode_document(normal, format).unwrap(), before);
        let applied = editor.set_section_page_gradient(normal, 0, None, common).unwrap();
        assert_eq!(editor.set_section_page_gradient(applied, 0, None, common), Ok(applied));
        assert_eq!(editor.set_section_page_gradient(normal, 0, None, common), Err(DocumentError::StaleVersion));
        let modified = editor.set_section_page_gradient(applied, 0, Some(BackgroundParity::Odd), odd).unwrap();
        let saved = editor.encode_document(modified, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        assert_eq!(editor.section_page_gradient(reopened, 0, None), Ok(Some(common)));
        assert_eq!(editor.section_page_gradient(reopened, 0, Some(BackgroundParity::Odd)), Ok(Some(odd)));
        assert_eq!(editor.section_page_gradient(reopened, 0, Some(BackgroundParity::Even)), Ok(Some(common)));
        assert_eq!(editor.section_page_gradient(reopened, 1, None), Ok(None));
        assert_eq!(editor.set_section_solid_background(reopened, 0, base_color), Err(DocumentError::Unsupported));
        let pages = editor.page_layout(reopened, 0..3).unwrap();
        assert_eq!(pages.pages[2], original.pages[2]);
        for (index, expected) in [odd, common].into_iter().enumerate() {
            let page = &pages.pages[index];
            assert_eq!(page.text, original.pages[index].text);
            assert!(page.solid_background.is_none());
            let paint = page.gradient_background.as_ref().unwrap();
            assert_eq!(paint.stops.first().unwrap(), &(0.0, expected.start));
            assert_eq!(paint.stops.last().unwrap(), &(1.0, expected.end));
            if expected.angle == 0 {
                assert!(paint.end.1 < paint.start.1);
            } else {
                assert!(paint.end.0 > paint.start.0);
            }
        }
        let undone = editor.undo(modified).unwrap();
        assert_eq!(editor.section_page_gradient(undone, 0, Some(BackgroundParity::Odd)), Ok(Some(common)));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved);
        let undone = editor.undo(redone).unwrap();
        let original_version = editor.undo(undone).unwrap();
        assert_eq!(editor.encode_document(original_version, format).unwrap(), before);
        assert_eq!(editor.section_page_border_policy(original_version, 0), Ok(policy));
    }
}
