use jueony_editor_native::{BackgroundParity, DocumentError, DocumentFormat, PageBorderInclusion, PageBorderPages, SectionLineNumbers, open};

#[test]
fn page_border_policy_round_trips_without_changing_background_or_line_numbers() {
    let mut editor = open();
    let fixture = editor.open_document(include_bytes!("fixtures/section-default-tabs.hwpx")).unwrap();
    let odd_fill = Some([225, 195, 175]);
    let even_fill = Some([135, 188, 226]);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let source = editor.encode_document(fixture, format).unwrap();
        let loaded = editor.open_document(&source).unwrap();
        let colored = editor.set_section_solid_background(loaded, 0, even_fill).unwrap();
        let colored = editor.set_section_parity_background(colored, 0, BackgroundParity::Odd, odd_fill).unwrap();
        let line = SectionLineNumbers { enabled: true, start: 5, distance: 400, ..Default::default() };
        let prepared = if format == DocumentFormat::Hwpx {
            editor.set_section_line_numbers(colored, 0, line).unwrap()
        } else {
            colored
        };
        let before = editor.encode_document(prepared, format).unwrap();
        let started = editor.open_document(&before).unwrap();
        let geometry = editor.page_layout(started, 0..2).unwrap();
        let original = editor.section_page_border_policy(started, 0).unwrap();
        let neighbor = editor.section_page_border_policy(started, 1).unwrap();
        let mut policy = original;
        policy.pages = PageBorderPages::FirstOnly;
        policy.both = PageBorderInclusion { header: true, footer: true };
        policy.odd = PageBorderInclusion { header: true, footer: false };
        policy.even = PageBorderInclusion { header: false, footer: true };
        let applied = editor.set_section_page_border_policy(started, 0, policy).unwrap_or_else(|e| panic!("{format:?}: {e:?}"));
        assert_eq!(applied.revision, started.revision + 1);
        assert_eq!(editor.set_section_page_border_policy(applied, 0, policy), Ok(applied));
        assert_eq!(editor.set_section_page_border_policy(started, 0, policy), Err(DocumentError::StaleVersion));
        let saved = editor.encode_document(applied, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        assert_eq!(editor.section_page_border_policy(reopened, 0), Ok(policy));
        assert_eq!(editor.section_page_border_policy(reopened, 1), Ok(neighbor));
        assert_eq!(editor.page_layout(reopened, 0..2).unwrap(), geometry);
        assert_eq!(editor.section_parity_background(reopened, 0, BackgroundParity::Odd), Ok(odd_fill));
        assert_eq!(editor.section_parity_background(reopened, 0, BackgroundParity::Even), Ok(even_fill));
        if format == DocumentFormat::Hwpx {
            assert_eq!(editor.section_line_numbers(reopened, 0), Ok(line));
        }
        let alternate = editor.set_section_page_border_policy(reopened, 0,
            jueony_editor_native::SectionPageBorderPolicy { pages: PageBorderPages::ExceptFirst, ..policy }
        ).unwrap();
        let reopened = editor.open_document(&editor.encode_document(alternate, format).unwrap()).unwrap();
        assert_eq!(editor.section_page_border_policy(reopened, 0).unwrap().pages, PageBorderPages::ExceptFirst);
        let undone = editor.undo(applied).unwrap();
        assert_eq!(editor.section_page_border_policy(undone, 0), Ok(original));
        assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved);
    }
}
