use jueony_editor_native::{
    DocumentError, DocumentFormat, DraftRecovery, DraftSnapshot, FileError, Paragraph, ReplaceText, TextRange, open,
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };

#[test]
fn verified_recovery_drafts_reopen_unbound_and_ignore_the_stored_revision() {
    let directory = tempfile::tempdir().unwrap();
    let store = DraftRecovery::open(directory.path()).unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let authored = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: BODY, bytes: 0..0 },
        replacement: "복구 초안 😀",
    }).unwrap();
    assert!(matches!(DraftSnapshot::capture(&editor, blank, DocumentFormat::Hwp), Err(DocumentError::StaleVersion)));

    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let source = directory.path().join(format!("source.{extension}"));
        editor.save_new_file(authored, source.clone()).unwrap();
        let original_bytes = std::fs::read(&source).unwrap();
        let snapshot = DraftSnapshot::capture(&editor, authored, format).unwrap();
        let id = store.publish(None, &snapshot).unwrap();
        let restarted_store = DraftRecovery::open(directory.path()).unwrap();
        assert_eq!(restarted_store.drafts().unwrap(), vec![id.clone()]);
        let recovered = restarted_store.read(&id).unwrap().unwrap();
        assert_eq!(recovered.format(), format);
        let restored = recovered.restore(&mut editor).unwrap();
        assert_ne!(restored.document, authored.document);
        assert_eq!(restored.revision, 0);
        assert_eq!(editor.paragraph(restored, BODY).unwrap(), "복구 초안 😀");
        assert_eq!(editor.save_document(restored), Err(FileError::NoFileBinding));

        let saved = directory.path().join(format!("restored.{extension}"));
        editor.save_new_file(restored, saved.clone()).unwrap();
        assert!(saved.exists());
        assert!(store.read(&id).unwrap().is_some());
        assert!(store.discard(&id).unwrap());
        assert!(saved.exists());
        assert_eq!(std::fs::read(source).unwrap(), original_bytes);
    }
}
