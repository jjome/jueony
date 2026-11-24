use jueony_editor_native::{
    DocumentError, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange, open,
    document_context::{ApprovedDocumentContext, ContextError, MAX_PARAGRAPHS, MAX_READ_CHARACTERS},
};

fn paragraph(index: usize) -> Paragraph {
    Paragraph { section: 0, index }
}

fn range(index: usize, bytes: std::ops::Range<usize>) -> TextRange {
    TextRange { paragraph: paragraph(index), bytes }
}

#[test]
fn approved_document_context_is_bounded_and_revision_scoped_in_both_formats() {
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let long = format!("가🧩e\u{301}{}", "x".repeat(MAX_READ_CHARACTERS));
    let body = std::iter::once(long.as_str()).chain(std::iter::repeat_n("Q", 41))
        .collect::<Vec<_>>().join("\n");
    let cursor = TextPosition { paragraph: paragraph(0), byte: 0 };
    let filled = seed.paste_body(blank, cursor, cursor, &body).unwrap().version;

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(format!("synthetic.{ext}"));
        let bytes = seed.encode_document(filled, format).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let mut editor = open();
        let version = editor.open_file(path.clone()).unwrap();
        let head = range(0, 0.."가🧩e\u{301}".len());
        let emoji_start = "가".len();
        let insertion = range(0, emoji_start..emoji_start);
        let mut context = ApprovedDocumentContext::from_user_approval(&editor, version, vec![head.clone(), range(1, 0..1)]).unwrap();

        let list = context.list(&editor, 0, 0).unwrap();
        assert_eq!(list.paragraphs, (0..40).map(paragraph).collect::<Vec<_>>());
        assert_eq!(list.next_offset, Some(40));
        assert_eq!(context.list(&editor, 0, 40).unwrap().paragraphs, [paragraph(40), paragraph(41)]);
        assert_eq!(context.list(&editor, 0, 42).unwrap().next_offset, None);
        assert_eq!(context.check_edit(&editor, &head), Err(ContextError::UnreadRange));
        assert_eq!(context.list(&open(), 0, 0), Err(ContextError::WrongEditor));
        assert_eq!(context.read(&editor, paragraph(42), 0, 1), Err(ContextError::Document(DocumentError::InvalidRange)));
        assert_eq!(context.read(&editor, paragraph(0), 0, 4001), Err(ContextError::InvalidRange));
        assert_eq!(context.read(&editor, paragraph(0), usize::MAX, 1), Err(ContextError::InvalidRange));

        let prefix = context.read(&editor, paragraph(0), 0, 1).unwrap();
        assert_eq!((prefix.text, prefix.characters, prefix.next_offset), ("가", 0..1, Some(1)));
        assert_eq!(context.check_edit(&editor, &insertion), Err(ContextError::UnreadRange));
        assert_eq!(context.read(&editor, paragraph(0), 1, 1).unwrap().text, "🧩");
        assert_eq!(context.check_edit(&editor, &insertion), Ok(()));
        assert_eq!(context.check_edit(&editor, &range(0, 4..5)), Err(ContextError::InvalidRange));

        let overlap = context.read(&editor, paragraph(0), 1, 3999).unwrap();
        assert_eq!(overlap.characters, 1..4000);
        assert!(overlap.text.starts_with("🧩e\u{301}"));
        assert_eq!(context.read(&editor, paragraph(0), 1, 3999).unwrap(), overlap);
        assert_eq!(context.check_edit(&editor, &head), Ok(()));
        assert_eq!(context.read(&editor, paragraph(0), 3999, 2), Err(ContextError::BudgetExceeded));
        assert_eq!(context.read(&editor, paragraph(1), 0, 1), Err(ContextError::BudgetExceeded));
        assert_eq!(context.check_edit(&editor, &range(1, 0..1)), Err(ContextError::UnreadRange));

        let mut many = ApprovedDocumentContext::from_user_approval(&editor, version, vec![]).unwrap();
        for index in 1..=MAX_PARAGRAPHS {
            let read = many.read(&editor, paragraph(index), 0, 1).unwrap();
            assert_eq!((read.text, read.next_offset), ("Q", None));
        }
        assert_eq!(many.read(&editor, paragraph(41), 0, 1), Err(ContextError::BudgetExceeded));
        assert_eq!(many.read(&editor, paragraph(1), 0, 1).unwrap().text, "Q");
        assert_eq!(many.check_edit(&editor, &range(1, 0..1)), Err(ContextError::OutsideEditScope));
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

        let changed = editor.replace_text(ReplaceText { version, range: head.clone(), replacement: "changed" }).unwrap();
        assert_eq!(context.list(&editor, 0, 0), Err(ContextError::Document(DocumentError::StaleVersion)));
        assert_eq!(context.read(&editor, paragraph(0), 0, 1), Err(ContextError::Document(DocumentError::StaleVersion)));
        assert_eq!(context.check_edit(&editor, &head), Err(ContextError::Document(DocumentError::StaleVersion)));
        let mut closed = ApprovedDocumentContext::from_user_approval(&editor, changed, vec![]).unwrap();
        editor.close_document(changed).unwrap();
        assert_eq!(closed.read(&editor, paragraph(0), 0, 1), Err(ContextError::Document(DocumentError::DocumentNotFound)));
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        println!("{ext}: address-only listing, cumulative 4000 scalars / 40 paragraphs, deduplication, edit coverage, stale and closed snapshots");
    }
}
