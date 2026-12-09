use super::*;
use crate::EditDocumentError;

#[test]
fn n021_native_page_number_position_roundtrip_probe() {
    let top = PageNumberLocation::TopCenter;
    let bottom = PageNumberLocation::BottomCenter;
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.inner.core.insert_text_native(0, 0, 0, "본문 앞").unwrap();
        seed.inner.core.split_paragraph_native(0, 0, 4, None).unwrap();
        let second = if format == DocumentFormat::Hwpx { "본문😀 뒤" } else { "본문 뒤" };
        seed.inner.core.insert_text_native(0, 1, 0, second).unwrap();
        if format == DocumentFormat::Hwpx {
            let properties = &mut seed.inner.core.document_mut().doc_properties;
            properties.caret_list_id = 0;
            properties.caret_para_id = 1;
            properties.caret_char_pos = 4;
        }
        let mut trial = open_document(&seed.encode(format).unwrap()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 1 };
        let first = BodyParagraph { paragraph: 0, ..anchor };
        let initial = trial.encode(format).unwrap();
        assert_eq!(trial.page_number_placement(), Ok(None));
        let mut multiple = open_document(&initial).unwrap();
        multiple.inner.core.insert_section_break_native(0, 1, 0).unwrap();
        assert_eq!(multiple.page_number_placement(), Err(UNSUPPORTED));
        assert_eq!(trial.set_page_number_placement(BodyParagraph { section: 1, ..anchor }, None, top),
            Err(EditDocumentError::InvalidRange));
        assert_eq!(trial.encode(format).unwrap(), initial);
        let undo_initial = trial.checkpoint().unwrap();
        let initial_body = body_page(&trial, None).unwrap();
        let settings = trial.inner.core.document().hwpx_aux_entry("settings.xml").map(<[u8]>::to_vec);
        if format == DocumentFormat::Hwp {
            let mut root = open_document(&initial).unwrap();
            assert_eq!(root.set_page_number_placement(first, None, bottom), Ok(true));
            assert_eq!(open_document(&root.encode(format).unwrap()).unwrap().page_number_placement(),
                Ok(Some(PageNumberPlacement { owner: first, location: bottom })));
        } else {
            assert_eq!(saved_body_caret(trial.inner.core.document()), Some((1, 4)));
            assert!(trial.inner.core.document().sections[0].paragraphs[anchor.paragraph].ctrl_data_records.is_empty());
            assert_eq!(trial.check_first_hwpx_page_number(anchor), Ok(()));
            assert_eq!(trial.check_first_hwpx_page_number(first), Err(UNSUPPORTED));
            assert_eq!(trial.set_page_number_placement(first, None, top), Err(UNSUPPORTED));
            assert_eq!(trial.encode(format).unwrap(), initial);

            let mut malformed = open_document(&initial).unwrap();
            let model = malformed.inner.core.document_mut();
            let (_, settings) = model.hwpx_aux_entries.iter_mut().find(|(path, _)| path == "settings.xml").unwrap();
            let xml = String::from_utf8(settings.clone()).unwrap();
            let invalid = xml.replacen("pos=\"4\"", "pos=\"3\"", 1).into_bytes();
            assert_ne!(*settings, invalid);
            *settings = invalid;
            model.doc_properties.caret_char_pos = 3;
            let malformed_bytes = malformed.encode(format).unwrap();
            let mut malformed = open_document(&malformed_bytes).unwrap();
            assert_eq!(saved_body_caret(malformed.inner.core.document()), None);
            assert_eq!(malformed.check_first_hwpx_page_number(anchor), Err(UNSUPPORTED));
            assert_eq!(malformed.set_page_number_placement(anchor, None, top), Err(UNSUPPORTED));
            assert_eq!(malformed.page_number_placement(), Ok(None));
        }
        assert_eq!(trial.set_page_number_placement(anchor, None, top), Ok(true), "{format:?}");
        let inserted = trial.encode(format).unwrap();
        trial.restore_checkpoint(&undo_initial).unwrap();
        assert_eq!(trial.encode(format).unwrap(), initial);
        trial = open_document(&inserted).unwrap();
        let current = Some(PageNumberPlacement { owner: anchor, location: top });
        assert_eq!(trial.page_number_placement(), Ok(current));
        assert_eq!(body_page(&trial, current).unwrap(), initial_body);
        if format == DocumentFormat::Hwpx {
            let model = trial.inner.core.document();
            assert_eq!(saved_body_caret(model), Some((1, 4)));
            assert_eq!(model.hwpx_aux_entry("settings.xml"), settings.as_deref());
            assert_eq!((model.doc_properties.caret_list_id, model.doc_properties.caret_para_id,
                model.doc_properties.caret_char_pos), (0, 1, 4));
            let numbered = &model.sections[0].paragraphs[anchor.paragraph];
            assert!(matches!(numbered.controls.as_slice(), [Control::PageNumberPos(_)]));
            assert!(numbered.ctrl_data_records.is_empty());
        }
        let initial_numbered = trial.encode(format).unwrap();
        let checkpoint = trial.checkpoint().unwrap();
        assert_eq!(trial.set_page_number_placement(first, None, bottom), Err(EditDocumentError::InvalidRange));
        assert_eq!(trial.set_page_number_placement(first, current, top), Ok(false));
        assert_eq!(trial.encode(format).unwrap(), initial_numbered);
        let original_body = body_page(&trial, current).unwrap();
        assert_eq!(trial.set_page_number_placement(first, current, bottom), Ok(true));
        let changed = trial.encode(format).unwrap();
        let saved = open_document(&changed).unwrap();
        let moved = Some(PageNumberPlacement { owner: anchor, location: bottom });
        assert_eq!(saved.page_number_placement(), Ok(moved));
        assert_eq!(body_page(&saved, moved).unwrap(), original_body);
        assert_eq!(saved.paragraph_text(first), Ok("본문 앞"));
        assert_eq!(saved.paragraph_text(anchor), Ok(second));
        let redone = trial.checkpoint().unwrap();
        trial.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(trial.encode(format).unwrap(), initial_numbered);
        trial.restore_checkpoint(&redone).unwrap();
        assert_eq!(trial.encode(format).unwrap(), changed);
        println!("{format:?}: same-format page-number render, unchanged body, stale target and multiple sections refused; single checkpoint rollback and redo");
    }
}


#[test]
fn n021_native_blank_hwpx_page_number_roundtrip() {
    let format = DocumentFormat::Hwpx;
    let first = BodyParagraph { section: 0, paragraph: 0 };
    let seed = new_document(NewDocument::default()).unwrap();
    let bytes = ::rhwp::serializer::hwpx::serialize_hwpx(seed.inner.core.document()).unwrap();
    let mut document = open_document(&bytes).unwrap();
    assert_eq!(document.check_first_hwpx_page_number(first), Ok(()));
    assert_eq!(document.page_number_placement(), Ok(None));
    let initial = document.encode(format).unwrap();
    let baseline = document.checkpoint().unwrap();
    let before_page = body_page(&document, None).unwrap();
    let before_model = document.inner.core.document();
    let settings = before_model.hwpx_aux_entry("settings.xml").unwrap().to_vec();
    assert_eq!(saved_body_caret(before_model), Some((0, BLANK_ROOT_CARET)));

    for location in [PageNumberLocation::TopCenter, PageNumberLocation::BottomCenter] {
        assert_eq!(document.set_page_number_placement(first, None, location), Ok(true));
        let expected = Some(PageNumberPlacement { owner: first, location });
        let saved = document.encode(format).unwrap();
        let reopened = open_document(&saved).unwrap();
        let reopened_model = reopened.inner.core.document();
        assert_eq!(reopened.page_number_placement(), Ok(expected));
        assert_eq!(reopened.paragraph_text(first), Ok(""));
        assert_eq!(body_page(&reopened, expected).unwrap(), before_page);
        assert_eq!(reopened_model.hwpx_aux_entry("settings.xml"), Some(settings.as_slice()));
        assert_eq!(saved_body_caret(reopened_model), Some((0, BLANK_ROOT_CARET)));
        assert!(reopened_model.hwpx_aux_entry(HWP5_ORIGIN_HWPX_MARKER_PATH).is_none());

        assert_eq!(document.set_page_number_placement(first, expected, location), Ok(false));
        assert_eq!(document.encode(format).unwrap(), saved);
        let alternate = if location == PageNumberLocation::TopCenter {
            PageNumberLocation::BottomCenter
        } else {
            PageNumberLocation::TopCenter
        };
        assert_eq!(document.set_page_number_placement(first, expected, alternate), Ok(true));
        let updated = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(updated.page_number_placement(), Ok(Some(PageNumberPlacement { owner: first, location: alternate })));
        assert_eq!(updated.inner.core.document().hwpx_aux_entry("settings.xml"), Some(settings.as_slice()));
        document.restore_checkpoint(&baseline).unwrap();
        assert_eq!(document.encode(format).unwrap(), initial);
    }

    let mut marked = open_document(&seed.encode(format).unwrap()).unwrap();
    let marked_before = marked.encode(format).unwrap();
    assert!(marked.inner.core.document().hwpx_aux_entry(HWP5_ORIGIN_HWPX_MARKER_PATH).is_some());
    assert_eq!(marked.check_first_hwpx_page_number(first), Err(UNSUPPORTED));
    assert_eq!(marked.set_page_number_placement(first, None, PageNumberLocation::TopCenter), Err(UNSUPPORTED));
    assert_eq!(marked.encode(format).unwrap(), marked_before);

    let mut wrong_caret = open_document(&initial).unwrap();
    let model = wrong_caret.inner.core.document_mut();
    let (_, settings) = model.hwpx_aux_entries.iter_mut().find(|(path, _)| path == "settings.xml").unwrap();
    let xml = String::from_utf8(settings.clone()).unwrap();
    let changed = xml.replacen("pos=\"16\"", "pos=\"24\"", 1);
    assert_ne!(changed, xml);
    *settings = changed.into_bytes();
    model.doc_properties.caret_char_pos = 24;
    let mut wrong_caret = open_document(&wrong_caret.encode(format).unwrap()).unwrap();
    assert_eq!(wrong_caret.check_first_hwpx_page_number(first), Err(UNSUPPORTED));
    assert_eq!(wrong_caret.set_page_number_placement(first, None, PageNumberLocation::TopCenter), Err(UNSUPPORTED));
}


#[test]
fn n021_plain_two_page_hwp_page_number_roundtrip() {
    let format = DocumentFormat::Hwp;
    let first = BodyParagraph { section: 0, paragraph: 0 };
    let second = BodyParagraph { section: 0, paragraph: 1 };
    let first_text = "첫째 쪽";
    let second_text = "둘째 쪽";
    let mut seed = new_document(NewDocument::default()).unwrap();
    seed.inner.core.insert_text_native(0, 0, 0, &format!("{first_text}{second_text}")).unwrap();
    seed.inner.core.insert_page_break_native(0, 0, first_text.chars().count()).unwrap();
    let source_bytes = seed.encode(format).unwrap();
    let mut document = open_document(&source_bytes).unwrap();
    let before_layout = body_pages(&document, None).unwrap();
    assert_eq!(before_layout.len(), 2);
    assert_eq!(document.page_number_placement(), Ok(None));
    let before_bytes = document.encode(format).unwrap();
    let checkpoint = document.checkpoint().unwrap();

    let top = PageNumberLocation::TopCenter;
    let bottom = PageNumberLocation::BottomCenter;
    assert_eq!(document.set_page_number_placement(second, None, top), Ok(true));
    let top_placement = Some(PageNumberPlacement { owner: second, location: top });
    let after_insert = open_document(&document.encode(format).unwrap()).unwrap();
    assert_eq!(after_insert.page_number_placement(), Ok(top_placement));
    assert_eq!(body_pages(&after_insert, top_placement), Ok(before_layout.clone()));

    assert_eq!(document.set_page_number_placement(first, top_placement, bottom), Ok(true));
    let bottom_placement = Some(PageNumberPlacement { owner: second, location: bottom });
    let saved_bytes = document.encode(format).unwrap();
    let after_move = open_document(&saved_bytes).unwrap();
    assert_eq!(after_move.page_number_placement(), Ok(bottom_placement));
    assert_eq!(body_pages(&after_move, bottom_placement), Ok(before_layout));
    assert_eq!(after_move.paragraph_text(first), Ok(first_text));
    assert_eq!(after_move.paragraph_text(second), Ok(second_text));
    document.restore_checkpoint(&checkpoint).unwrap();
    assert_eq!(document.encode(format).unwrap(), before_bytes);

    // The left, right, outer and inner corners are placed, read back and laid out like the centre positions.
    for corner in [PageNumberLocation::TopLeft, PageNumberLocation::TopRight, PageNumberLocation::BottomLeft, PageNumberLocation::BottomRight,
        PageNumberLocation::OutsideTop, PageNumberLocation::OutsideBottom, PageNumberLocation::InsideTop, PageNumberLocation::InsideBottom] {
        assert_eq!(document.set_page_number_placement(second, None, corner), Ok(true), "{corner:?}");
        let placement = Some(PageNumberPlacement { owner: second, location: corner });
        let reopened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.page_number_placement(), Ok(placement), "{corner:?}");
        assert_eq!(body_pages(&reopened, placement).map(|pages| pages.len()), Ok(2), "{corner:?}");
        document.restore_checkpoint(&checkpoint).unwrap();
    }

    // 번호 모양과 줄표: every shape with and without dashes reads back, and a number without
    // dashes still moves.
    assert_eq!(document.set_page_number_placement(second, None, bottom), Ok(true));
    assert_eq!(document.page_number_style(), Ok(Some((0, true))));
    for shape in 0..6_u8 {
        for dashes in [false, true] {
            if (shape, dashes) == (0, true) { continue; }
            assert_eq!(document.set_page_number_style(shape, dashes), Ok(true), "{shape} {dashes}");
            assert_eq!(document.set_page_number_style(shape, dashes), Ok(false));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.page_number_style(), Ok(Some((shape, dashes))), "{shape} {dashes}");
        }
    }
    assert_eq!(document.set_page_number_style(6, true), Err(EditDocumentError::InvalidRange));
    assert_eq!(document.set_page_number_style(2, false), Ok(true));
    let plain = Some(PageNumberPlacement { owner: second, location: bottom });
    assert_eq!(document.set_page_number_placement(first, plain, PageNumberLocation::OutsideTop), Ok(true));
    let moved = open_document(&document.encode(format).unwrap()).unwrap();
    assert_eq!(moved.page_number_style(), Ok(Some((2, false))));
    assert_eq!(moved.page_number_placement().map(|placement| placement.map(|placement| placement.location)), Ok(Some(PageNumberLocation::OutsideTop)));
    document.restore_checkpoint(&checkpoint).unwrap();

    seed.inner.core.insert_page_break_native(0, 1, 2).unwrap();
    let unsupported_bytes = seed.encode(format).unwrap();
    let mut unsupported = open_document(&unsupported_bytes).unwrap();
    assert_eq!(unsupported.layout(PageRange(0..3)).unwrap().total_pages, 3);
    let unchanged = unsupported.encode(format).unwrap();
    assert_eq!(unsupported.page_number_placement(), Err(UNSUPPORTED));
    assert_eq!(unsupported.set_page_number_placement(first, None, top), Err(UNSUPPORTED));
    assert_eq!(unsupported.encode(format).unwrap(), unchanged);
}
