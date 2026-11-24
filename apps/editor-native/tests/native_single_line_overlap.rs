use jueony_editor_native::{open, DocumentFormat, FileError, Paragraph, ReplaceText, TextRange};
use std::fs;

#[test]
fn one_line_overlap_save_save_as_and_history() {
    let scratch = tempfile::tempdir().unwrap();
    let first = Paragraph { section:0,index:0 };
    for (name, bytes) in [
        ("superscript", include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g096-superscript.hwp").as_slice()),
        ("unicode", include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g096-unicode.hwp").as_slice()),
        ("cell", include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g096-cell-address.hwp").as_slice()),
    ] {
        let source = scratch.path().join(format!("{name}.hwp"));
        let copy = scratch.path().join(format!("{name}-copy.hwp"));
        fs::write(&source, bytes).unwrap();
        let mut app = open();
        let opened = app.open_file(source.clone()).unwrap();
        let original = app.encode_document(opened, DocumentFormat::Hwp).unwrap();
        let edit = app.replace_text(ReplaceText {
            version:opened,range:TextRange { paragraph:first,bytes:0..3 },replacement:"가",
        }).unwrap();
        let expected = app.page_layout(edit,0..1).unwrap().pages;
        assert_eq!(app.save_new_file(edit,source.clone()), Err(FileError::TargetExists));
        assert_eq!(fs::read(&source).unwrap(), bytes);
        app.save_document(edit).unwrap();
        let edited = fs::read(&source).unwrap();
        app.save_new_file(edit,copy.clone()).unwrap();
        assert_eq!(fs::read(&copy).unwrap(), edited);
        let mut reopened = open();
        for path in [&source, &copy] {
            let version = reopened.open_file(path.clone()).unwrap();
            assert_eq!(reopened.page_layout(version,0..1).unwrap().pages, expected);
            assert_eq!(reopened.encode_document(version, DocumentFormat::Hwp).unwrap(), edited);
            assert_eq!(fs::read(path).unwrap(), edited);
        }
        let undone = app.undo(edit).unwrap();
        app.save_document(undone).unwrap();
        assert_eq!(fs::read(&copy).unwrap(), original);
        let redone = app.redo(undone).unwrap();
        app.save_document(redone).unwrap();
        assert_eq!(fs::read(&copy).unwrap(), edited);
    }
}
