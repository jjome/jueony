use jueony_editor_native::{DocumentError, DocumentFormat, LineNumberRestart, PageLength, SectionLineNumbers, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextPosition, TextRange};

#[test]
fn line_numbers_render_and_reopen_with_page_and_section_restarts() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 },
        replacement: "첫째둘째셋째",
    }).unwrap();
    fixture.insert_section_break(TextPosition { paragraph: first, byte: "첫째둘째".len() }).unwrap();
    fixture.insert_page_break(TextPosition { paragraph: first, byte: "첫째".len() }).unwrap();

    let mut editor = open();
    let hwp = editor.open_document(&fixture.encode(rhwp_wrap::DocumentFormat::Hwp).unwrap()).unwrap();
    let defaults = SectionLineNumbers::default();
    assert_eq!(editor.set_section_line_numbers(hwp, 0, defaults), Err(DocumentError::Unsupported));
    let bytes = fixture.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
    let base = editor.open_document(&bytes).unwrap();
    let stable = editor.encode_document(base, DocumentFormat::Hwpx).unwrap();
    let original0 = editor.section_page_setup(base, 0).unwrap();
    let original1 = editor.section_page_setup(base, 1).unwrap();
    let section = SectionLineNumbers { enabled: true, start: 7, distance: 450, ..defaults };
    for invalid in [
        SectionLineNumbers { interval: 0, ..section },
        SectionLineNumbers { distance: 14174, ..section },
        SectionLineNumbers { distance: original0.margins.left.0.try_into().unwrap(), ..section },
    ] {
        assert!(editor.set_section_line_numbers(base, 0, invalid).is_err());
        assert_eq!(editor.encode_document(base, DocumentFormat::Hwpx).unwrap(), stable);
    }
    let rendered = |editor: &jueony_editor_native::Jueony, version| {
        editor.page_layout(version, 0..3).unwrap().pages.into_iter().map(|page|
            page.text.into_iter().map(|run| run.text).collect::<Vec<_>>()
        ).collect::<Vec<_>>()
    };
    let edit = editor.set_section_line_numbers(base, 0, section).unwrap();
    assert_eq!(edit.revision, base.revision + 1);
    assert_eq!(editor.set_section_line_numbers(edit, 0, section), Ok(edit));
    assert_eq!(editor.set_section_line_numbers(base, 0, section), Err(DocumentError::StaleVersion));
    assert_eq!(rendered(&editor, edit), [vec!["첫째", "7"], vec!["둘째", "8"], vec!["셋째"]]);
    let page = SectionLineNumbers { restart: LineNumberRestart::Page, ..section };
    let edited = editor.set_section_line_numbers(edit, 0, page).unwrap();
    assert_eq!(rendered(&editor, edited), [vec!["첫째", "7"], vec!["둘째", "7"], vec!["셋째"]]);
    let saved = editor.encode_document(edited, DocumentFormat::Hwpx).unwrap();
    assert_eq!(editor.encode_document(edited, DocumentFormat::Hwp), Err(DocumentError::ContentLoss));
    let reopened = editor.open_document(&saved).unwrap();
    assert_eq!(editor.section_line_numbers(reopened, 0), Ok(page));
    assert_eq!(editor.section_line_numbers(reopened, 1), Ok(defaults));
    assert_eq!(rendered(&editor, reopened), rendered(&editor, edited));
    assert_eq!(editor.section_page_setup(reopened, 0), Ok(original0));
    assert_eq!(editor.section_page_setup(reopened, 1), Ok(original1));
    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.section_line_numbers(undone, 0), Ok(section));
    let undone = editor.undo(undone).unwrap();
    assert_eq!(editor.encode_document(undone, DocumentFormat::Hwpx).unwrap(), stable);
    let box_layout = editor.page_layout(reopened, 0..1).unwrap();
    let runs = &box_layout.pages[0].text;
    assert_eq!(runs[1].baseline_y, runs[0].baseline_y);
    assert!(runs[1].bounds.x + runs[1].bounds.width < runs[0].bounds.x);
    let copy = editor.open_document(&saved).unwrap();
    let next_section = SectionLineNumbers { start: 3, ..section };
    let both = editor.set_section_line_numbers(copy, 1, next_section).unwrap();
    assert_eq!(rendered(&editor, both), [vec!["첫째", "7"], vec!["둘째", "7"], vec!["셋째", "3"]]);
    let sparse = SectionLineNumbers { interval: 2, ..page };
    let changed = editor.set_section_line_numbers(reopened, 0, sparse).unwrap();
    assert_eq!(rendered(&editor, changed), [vec!["첫째"], vec!["둘째"], vec!["셋째"]]);
    let disabled = editor.set_section_line_numbers(changed, 0, SectionLineNumbers { enabled: false, ..sparse }).unwrap();
    assert_eq!(editor.encode_document(disabled, DocumentFormat::Hwp), Err(DocumentError::ContentLoss));
    let special = editor.open_document(include_bytes!("fixtures/narrow-table.hwpx")).unwrap();
    let special_bytes = editor.encode_document(special, DocumentFormat::Hwpx).unwrap();
    assert_eq!(editor.set_section_line_numbers(special, 0, section), Err(DocumentError::Unsupported));
    assert_eq!(editor.encode_document(special, DocumentFormat::Hwpx).unwrap(), special_bytes);
    let two = editor.set_section_columns(disabled, 1, 2, PageLength(1200)).unwrap();
    let before = editor.encode_document(two, DocumentFormat::Hwpx).unwrap();
    assert_eq!(editor.set_section_line_numbers(two, 1, section), Err(DocumentError::Unsupported));
    assert_eq!(editor.encode_document(two, DocumentFormat::Hwpx).unwrap(), before);
}
