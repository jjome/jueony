use jueony_editor_native::{BodyObjectAddress, DocumentError, DocumentFormat, PageLength, Paragraph, open};

#[test]
fn making_floating_png_inline_preserves_both_formats_and_uses_one_undo() {
    let fixture = include_bytes!("fixtures/floating-png.hwpx");
    let mut editor = open();
    let seed = editor.open_document(fixture).unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let source = editor.encode_document(seed, format).unwrap();
        let engine = rhwp_wrap::open_document(&source).unwrap();
        let [picture] = engine.pictures_in_paragraph(rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 }).unwrap()[..]
            else { panic!("one direct picture required") };
        let png = engine.body_png_picture(picture).unwrap();
        assert!(!png.inline);

        let start = editor.open_document(&source).unwrap();
        let before = editor.encode_document(start, format).unwrap();
        let owner = BodyObjectAddress { anchor, control: picture.control };
        let wrong = BodyObjectAddress { control: usize::MAX, ..owner };
        assert_eq!(editor.make_body_png_inline(start, wrong), Err(DocumentError::InvalidRange));
        assert_eq!(editor.encode_document(start, format).unwrap(), before);
        assert_eq!(editor.undo(start), Err(DocumentError::HistoryUnavailable));

        let applied = editor.make_body_png_inline(start, owner).unwrap();
        assert_eq!(applied.revision, start.revision + 1);
        assert_eq!(editor.make_body_png_inline(start, owner), Err(DocumentError::StaleVersion));
        assert_eq!(editor.make_body_png_inline(applied, owner), Ok(applied));
        let bytes = editor.encode_document(applied, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.paragraph(reopened, anchor), Ok("앞🙂뒤"));
        assert_eq!(editor.inline_png_size(reopened, owner), Ok((PageLength(3_000), PageLength(1_500))));
        let layout = editor.page_layout(reopened, 0..1).unwrap();
        let [projected] = layout.pages[0].pictures.as_slice() else { panic!("expected one inline PNG") };
        assert_eq!(projected.owner, Some(owner));
        assert_eq!(projected.png, png.png);
        assert_eq!((projected.bounds.width, projected.bounds.height), (40.0, 20.0));

        let undone = editor.undo(applied).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), bytes);
    }
}
