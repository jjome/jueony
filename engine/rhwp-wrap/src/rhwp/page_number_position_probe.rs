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
