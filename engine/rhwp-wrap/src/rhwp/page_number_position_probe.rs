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
        seed.inner.core.insert_text_native(0, 1, 0, "본문 뒤").unwrap();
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
        if format == DocumentFormat::Hwp {
            let mut root = open_document(&initial).unwrap();
            assert_eq!(root.set_page_number_placement(first, None, bottom), Ok(true));
            assert_eq!(open_document(&root.encode(format).unwrap()).unwrap().page_number_placement(),
                Ok(Some(PageNumberPlacement { owner: first, location: bottom })));
            assert_eq!(trial.set_page_number_placement(anchor, None, top), Ok(true));
            let inserted = trial.encode(format).unwrap();
            trial.restore_checkpoint(&undo_initial).unwrap();
            assert_eq!(trial.encode(format).unwrap(), initial);
            trial = open_document(&inserted).unwrap();
        } else {
            // The pinned reader suppresses settings-caret restoration when a
            // page-number control appears. Keep nonzero original carets safe.
            assert_eq!(trial.set_page_number_placement(anchor, None, top), Err(UNSUPPORTED));
            assert_eq!(trial.encode(format).unwrap(), initial);
            trial.inner.core.insert_page_number_position_native(0, 1, &top.props()).unwrap();
            trial = open_document(&trial.encode(format).unwrap()).unwrap();
        }
        let current = Some(PageNumberPlacement { owner: anchor, location: top });
        assert_eq!(trial.page_number_placement(), Ok(current));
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
        assert_eq!(saved.paragraph_text(anchor), Ok("본문 뒤"));
        let redone = trial.checkpoint().unwrap();
        trial.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(trial.encode(format).unwrap(), initial_numbered);
        trial.restore_checkpoint(&redone).unwrap();
        assert_eq!(trial.encode(format).unwrap(), changed);
        println!("{format:?}: same-format page-number render, unchanged body, stale target and multiple sections refused; single checkpoint rollback and redo");
    }
}
