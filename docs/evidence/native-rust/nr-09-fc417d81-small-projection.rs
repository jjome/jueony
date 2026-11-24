use jueony_editor_native::{DocumentFormat, Jueony, Paragraph, ReplaceText, TextPosition, TextRange, open};

fn main() {
    for (format, label) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let start = Paragraph { section: 0, index: 0 };
        let title = "첫 쪽";
        let written = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: start, bytes: 0..0 }, replacement: title,
        }).unwrap();
        let split = editor.insert_page_break(written, TextPosition { paragraph: start, byte: title.len() }).unwrap();
        let target = split.caret.paragraph;
        let text = "둘째 쪽 한글 Latin";
        let filled = editor.replace_text(ReplaceText {
            version: split.version, range: TextRange { paragraph: target, bytes: 0..0 }, replacement: text,
        }).unwrap();
        let source = editor.encode_document(filled, format).unwrap();
        let mut editor = open();
        let loaded = editor.open_document(&source).unwrap();
        let changed = editor.replace_text(ReplaceText {
            version: loaded, range: TextRange { paragraph: target, bytes: 0.."둘째".len() }, replacement: "검",
        }).unwrap();
        let check = |editor: &Jueony, version, expected, stage| {
            assert_eq!(editor.paragraph(version, target), Ok(expected));
            let position = TextPosition { paragraph: target, byte: "검".len() };
            let before = editor.encode_document(version, format).unwrap();
            let (normal, projection) = editor.page_after_caret(version, position, 0).unwrap();
            let normal = normal.unwrap();
            assert_eq!((normal.page_index, projection.total_pages), (1, 2));
            let (cached, reuse_projection) = editor.page_after_caret(version, position, 1).unwrap();
            let cached = cached.unwrap();
            assert_eq!((normal.page_index, normal.x, normal.y, normal.height),
                (cached.page_index, cached.x, cached.y, cached.height));
            assert_eq!(projection, reuse_projection);
            assert_eq!(before, editor.encode_document(version, format).unwrap());
            println!("{label} {stage} page={} xyh={},{},{} bytes={}", normal.page_index + 1,
                normal.x, normal.y, normal.height, before.len());
            before
        };
        let edited_bytes = check(&editor, changed, "검 쪽 한글 Latin", "edit");
        let undone = editor.undo(changed).unwrap();
        check(&editor, undone, text, "undo");
        let redone = editor.redo(undone).unwrap();
        assert_eq!(check(&editor, redone, "검 쪽 한글 Latin", "redo"), edited_bytes);
    }
}
