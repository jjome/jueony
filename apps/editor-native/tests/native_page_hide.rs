use jueony_editor_native::{DocumentError, DocumentFormat, PageHideFlags, Paragraph, ReplaceText, TextPosition, TextRange, open};

#[test]
fn page_hide_is_bound_to_the_current_page_and_revision() {
    let mut fixture = open();
    let blank = fixture.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let typed = fixture.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "onetwothree",
    }).unwrap();
    let split = fixture.insert_page_break(typed, TextPosition { paragraph, byte: 3 }).unwrap();
    let split = fixture.insert_page_break(split.version, TextPosition { paragraph: Paragraph { index: 1, ..paragraph }, byte: 3 }).unwrap();
    let original = fixture.encode_document(split.version, DocumentFormat::Hwpx).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("source.hwpx");
    std::fs::write(&source, &original).unwrap();
    let mut app = open();
    let base = app.open_file(source.clone()).unwrap();
    let baseline = app.encode_document(base, DocumentFormat::Hwpx).unwrap();
    let layout = app.page_layout(base, 0..3).unwrap();
    let setup = app.section_page_setup(base, 0).unwrap();

    let capture = |app: &jueony_editor_native::Jueony| app.preview_page_hide(base, 1).unwrap();
    let preview = capture(&app);
    let stale = capture(&app);
    let before = preview.flags();
    assert_eq!(before, PageHideFlags::default());
    assert_eq!(preview.page(), 1);
    assert_eq!(preview.paragraph(), Paragraph { section: 0, index: 1 });
    let flags = PageHideFlags { header: true, footer: true, master_page: true,
        border: true, fill: true, page_number: true };
    assert_eq!(app.set_page_hide_flags(base, 2, capture(&app), flags), Err(DocumentError::InvalidRange));
    assert!(app.preview_page_hide(base, 0).is_err());
    assert_eq!(app.set_page_hide_flags(base, 1, capture(&app), before), Ok(base));

    let mut foreign = open();
    let foreign_version = foreign.open_document(&original).unwrap();
    assert_eq!(foreign.set_page_hide_flags(foreign_version, 1, capture(&app), flags), Err(DocumentError::StaleVersion));
    let edited = app.set_page_hide_flags(base, 1, preview, flags).unwrap();
    assert_eq!(edited.revision, base.revision + 1);
    assert_eq!(app.set_page_hide_flags(edited, 1, stale, before), Err(DocumentError::StaleVersion));
    assert_eq!(app.page_layout(edited, 0..3).unwrap(), layout);
    assert_eq!(app.section_page_setup(edited, 0).unwrap(), setup);
    let undone = app.undo(edited).unwrap();
    assert_eq!(app.encode_document(undone, DocumentFormat::Hwpx).unwrap(), baseline);
    let redone = app.redo(undone).unwrap();
    assert_eq!(app.preview_page_hide(redone, 1).unwrap().flags(), flags);

    let copy = scratch.path().join("copy.hwpx");
    app.save_new_file(redone, copy.clone()).unwrap();
    let reopened = foreign.open_file(copy).unwrap();
    assert_eq!(foreign.preview_page_hide(reopened, 1).unwrap().flags(), flags);
    assert_eq!(foreign.page_layout(reopened, 0..3).unwrap(), layout);
    assert_eq!(foreign.section_page_setup(reopened, 0).unwrap(), setup);
    assert_eq!(std::fs::read(&source).unwrap(), original);

    let mut external = open();
    let version = external.open_file(source.clone()).unwrap();
    let pending = external.preview_page_hide(version, 1).unwrap();
    std::fs::write(&source, b"external change").unwrap();
    assert_eq!(external.set_page_hide_flags(version, 1, pending, flags), Err(DocumentError::StaleVersion));
    assert_eq!(std::fs::read(&source).unwrap(), b"external change");
    assert_eq!(external.encode_document(version, DocumentFormat::Hwpx).unwrap(), baseline);
}
