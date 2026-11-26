use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, TextRange, ReplaceText, open};
fn main() {
    let mut editor = open();
    let first = Paragraph { section: 0, index: 0 };
    let second = Paragraph { index: 1, ..first };
    let blank = editor.create_document().unwrap();
    let one = editor.replace_text(ReplaceText { version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "한😀" }).unwrap();
    let two = editor.split_paragraph(one, TextPosition { paragraph: first, byte: "한😀".len() }).unwrap().version;
    let two = editor.replace_text(ReplaceText { version: two, range: TextRange { paragraph: second, bytes: 0..0 }, replacement: "둘" }).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let encoded = editor.encode_document(two, format).unwrap();
        let base = editor.open_document(&encoded).unwrap();
        let original = [editor.paragraph_geometry(base, first).unwrap(), editor.paragraph_geometry(base, second).unwrap()];
        let desired = original.map(|mut geometry| { geometry.margin_left += 200; geometry.margin_right += 200; geometry });
        let applied = editor.set_adjacent_paragraph_geometries(base, first, desired).unwrap();
        assert_eq!(applied.revision, base.revision + 1);
        let saved = editor.encode_document(applied, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        assert_eq!([editor.paragraph_geometry(reopened, first).unwrap(), editor.paragraph_geometry(reopened, second).unwrap()], desired);
        let undone = editor.undo(applied).unwrap();
        assert_eq!([editor.paragraph_geometry(undone, first).unwrap(), editor.paragraph_geometry(undone, second).unwrap()], original);
        assert!(editor.undo(undone).is_err());
        let blank = editor.create_document().unwrap();
        let encoded = editor.encode_document(blank, format).unwrap();
        let single = editor.open_document(&encoded).unwrap();
        let before = editor.paragraph_geometry(single, first).unwrap();
        let mut changed = before;
        changed.margin_left += 200;
        assert!(editor.paragraph_geometry(single, second).is_err());
        assert!(editor.set_adjacent_paragraph_geometries(single, first, [changed, before]).is_err());
        assert_eq!(editor.paragraph_geometry(single, first).unwrap(), before);
        assert!(editor.undo(single).is_err());
        println!("{format:?}: saved pair, one Undo, missing second paragraph rolls back first");
    }
}
