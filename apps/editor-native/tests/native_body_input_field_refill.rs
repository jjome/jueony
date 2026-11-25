use jueony_editor_native::{DocumentError, DocumentFormat, open};

#[test]
fn empty_body_input_field_refill_preserves_owner_and_has_one_undo() {
    let scratch = tempfile::tempdir().unwrap();
    for (extension, format, fixture) in [
        ("hwp", DocumentFormat::Hwp, include_bytes!("fixtures/win32-input-field.hwp").as_slice()),
        ("hwpx", DocumentFormat::Hwpx, include_bytes!("fixtures/win32-input-field.hwpx").as_slice()),
    ] {
        let mut seed = open();
        let initial = seed.open_document(fixture).unwrap();
        let [field] = seed.body_fields(initial).unwrap().try_into().unwrap();
        let empty = seed.replace_body_field_value(initial, field.address, "").unwrap();
        let bytes = seed.encode_document(empty, format).unwrap();
        let original = scratch.path().join(format!("empty.{extension}"));
        std::fs::write(&original, &bytes).unwrap();

        let mut editor = open();
        let before = editor.open_file(original.clone()).unwrap();
        let [empty] = editor.body_fields(before).unwrap().try_into().unwrap();
        assert_eq!(empty.address, field.address);
        assert_eq!(empty.name, field.name);
        assert!(empty.range.bytes.is_empty());
        let anchor = empty.range.paragraph;
        let at = empty.range.bytes.start;
        assert_eq!(anchor, empty.address.anchor);
        let body = editor.paragraph(before, anchor).unwrap().to_owned();
        assert!(body.is_char_boundary(at));
        let baseline = editor.encode_document(before, format).unwrap();
        let mut wrong = empty.address;
        wrong.control += 1;
        assert!(editor.replace_body_field_value(before, wrong, "오류").is_err());
        assert_eq!(editor.undo(before), Err(DocumentError::HistoryUnavailable));

        let value = "새🙂값";
        let after = editor.replace_body_field_value(before, empty.address, value).unwrap();
        assert_eq!(after.revision, before.revision + 1);
        assert_eq!(editor.replace_body_field_value(before, empty.address, "오래된 값"),
            Err(DocumentError::StaleVersion));
        let copy = scratch.path().join(format!("refilled.{extension}"));
        editor.save_new_file(after, copy.clone()).unwrap();
        let mut reopened = open();
        let saved = reopened.open_file(copy).unwrap();
        let [refilled] = reopened.body_fields(saved).unwrap().try_into().unwrap();
        assert_eq!(refilled.address, empty.address);
        assert_eq!(refilled.name, empty.name);
        assert_eq!(refilled.range.paragraph, anchor);
        assert_eq!(refilled.range.bytes, at..at + value.len());
        assert_eq!(refilled.value, value);
        assert_eq!(reopened.paragraph(saved, anchor).unwrap(),
            format!("{}{value}{}", &body[..at], &body[at..]));

        let undone = editor.undo(after).unwrap();
        assert_eq!(editor.body_fields(undone).unwrap(), vec![empty]);
        assert_eq!(editor.encode_document(undone, format).unwrap(), baseline);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(original).unwrap(), bytes);
        println!("{extension}: refill, same owner and range, reopened copy, one Undo");
    }
}
