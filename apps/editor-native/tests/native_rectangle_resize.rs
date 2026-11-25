use jueony_editor_native::{DocumentError, DocumentFormat, PageLength, RectangleAxis, open};

#[test]
fn rectangle_resize_preserves_selection_and_single_history_entry() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut app = open();
        let seed = app.open_document(include_bytes!("fixtures/basic-rectangle.hwpx")).unwrap();
        let source = app.encode_document(seed, format).unwrap();
        for axis in [RectangleAxis::Width, RectangleAxis::Height] {
            let original = app.open_document(&source).unwrap();
            let before = app.encode_document(original, format).unwrap();
            let shape = app.page_layout(original, 0..1).unwrap().pages[0].basic_rectangle.unwrap();
            let selection = app.rectangle_selection(original, 0, shape.owner).unwrap();
            let extent = match axis {
                RectangleAxis::Width => selection.size().0,
                RectangleAxis::Height => selection.size().1,
            };
            let length = PageLength(extent.0 + 300);
            assert_eq!(app.resize_rectangle_axis(selection, axis, extent), Ok(original));
            assert_eq!(app.undo(original), Err(DocumentError::HistoryUnavailable));

            assert!(app.rectangle_selection(original, 1, shape.owner).is_err());
            let wrong_owner = jueony_editor_native::BodyObjectAddress {
                control: shape.owner.control + 1,
                ..shape.owner
            };
            assert!(app.rectangle_selection(original, 0, wrong_owner).is_err());
            assert!(app.resize_rectangle_axis(selection, axis, PageLength(0)).is_err());
            assert_eq!(app.undo(original), Err(DocumentError::HistoryUnavailable));
            assert_eq!(app.encode_document(original, format).unwrap(), before);

            let edited = app.resize_rectangle_axis(selection, axis, length).unwrap();
            assert_eq!(edited.revision, original.revision + 1);
            assert_eq!(app.resize_rectangle_axis(selection, axis, length), Err(DocumentError::StaleVersion));
            let after = app.encode_document(edited, format).unwrap();
            let reopened = app.open_document(&after).unwrap();
            let updated = app.rectangle_selection(reopened, 0, shape.owner).unwrap();
            let expected = match axis {
                RectangleAxis::Width => (length, selection.size().1),
                RectangleAxis::Height => (selection.size().0, length),
            };
            assert_eq!(updated.size(), expected);
            let resized = app.page_layout(reopened, 0..1).unwrap().pages[0].basic_rectangle.unwrap();
            assert_eq!((resized.bounds.x, resized.bounds.y), (shape.bounds.x, shape.bounds.y));
            assert_eq!((resized.fill, resized.stroke), (shape.fill, shape.stroke));

            let undone = app.undo(edited).unwrap();
            assert_eq!(app.encode_document(undone, format).unwrap(), before);
            assert_eq!(app.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = app.redo(undone).unwrap();
            assert_eq!(app.rectangle_selection(redone, 0, shape.owner).unwrap().size(), expected);
            assert_eq!(app.redo(redone), Err(DocumentError::HistoryUnavailable));
        }
    }
}
