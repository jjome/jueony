use jueony_editor_native::{
    DocumentError, DocumentFormat, DraftRecovery, DraftRecoveryMetadata, DraftSnapshot, FileError, Paragraph,
    ReplaceText, TextRange, open,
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
        let metadata = DraftRecoveryMetadata {
            workspace_id: Some(31), display_name: format!("업무 초안.{extension}"),
            dirty: true, captured_at_ms: 1_700_000_000_123,
        };
        let snapshot = DraftSnapshot::capture(&editor, authored, format).unwrap().with_metadata(metadata.clone());
        let id = store.publish(None, &snapshot).unwrap();
        let restarted_store = DraftRecovery::open(directory.path()).unwrap();
        assert_eq!(restarted_store.drafts().unwrap(), vec![id.clone()]);
        let recovered = restarted_store.read(&id).unwrap().unwrap();
        assert_eq!(recovered.format(), format);
        assert_eq!(recovered.metadata(), Some(&metadata));
        let restored = recovered.restore(&mut editor).unwrap();
        assert_ne!(restored.document, authored.document);
        assert_eq!(restored.revision, 0);
        assert_eq!(editor.paragraph(restored, BODY).unwrap(), "복구 초안 😀");
        assert_eq!(editor.save_document(restored), Err(FileError::NoFileBinding));

        let saved = directory.path().join(format!("restored.{extension}"));
        editor.save_new_file(restored, saved.clone()).unwrap();
        assert!(saved.exists());
        assert!(store.read(&id).unwrap().is_some());
        let record = std::fs::read_dir(directory.path()).unwrap().map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|extension| extension == "snapshot")).unwrap();
        let clean = std::fs::read(&record).unwrap();
        for unknown_version in [false, true] {
            let mut damaged = clean.clone();
            if unknown_version {
                damaged[8] = 99;
            } else {
                *damaged.last_mut().unwrap() ^= 1;
            }
            std::fs::write(&record, &damaged).unwrap();
            let error = restarted_store.read(&id).err().expect("damaged recovery cannot be restored");
            assert_eq!(error.is_corrupt(), !unknown_version);
            assert_eq!(error.is_unsupported_schema(), unknown_version);
            assert!(restarted_store.publish(Some(&id), &snapshot).is_err());
            assert_eq!(std::fs::read(&record).unwrap(), damaged);
            assert_eq!(std::fs::read(&source).unwrap(), original_bytes);
        }
        assert!(store.discard(&id).unwrap());
        assert!(store.publish(Some(&id), &snapshot).err().unwrap().is_missing_entry());
        assert!(saved.exists());
        assert_eq!(std::fs::read(source).unwrap(), original_bytes);
    }
}

#[cfg(windows)]
#[test]
fn a_locked_then_changed_source_keeps_the_committed_recovery_draft() {
    use std::{fs, os::windows::fs::OpenOptionsExt};

    let scratch = tempfile::tempdir().unwrap();
    let store = DraftRecovery::open(scratch.path()).unwrap();
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let source = scratch.path().join(format!("contested.{extension}"));
        let mut editing = open();
        let blank = editing.create_document().unwrap();
        editing.save_new_file(blank, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        let mut external = open();
        let external_opened = external.open_file(source.clone()).unwrap();
        let typed = editing.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: "미저장 편집",
        }).unwrap();
        let snapshot = DraftSnapshot::capture(&editing, typed, format).unwrap();
        let id = store.publish(None, &snapshot).unwrap();

        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&source).unwrap();
        assert!(matches!(editing.save_document(typed), Err(FileError::PermissionDenied | FileError::WriteFailed)));
        assert_eq!(fs::read(&source).unwrap(), original);
        drop(lock);

        let changed = external.replace_text(ReplaceText {
            version: external_opened,
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: "외부 저장",
        }).unwrap();
        external.save_document(changed).unwrap();
        let external_bytes = fs::read(&source).unwrap();
        assert_ne!(external_bytes, original);
        assert_eq!(editing.save_document(typed), Err(FileError::ExternalChange));

        let restarted = DraftRecovery::open(scratch.path()).unwrap();
        let mut recovered = open();
        let restored = restarted.read(&id).unwrap().unwrap().restore(&mut recovered).unwrap();
        assert_eq!(recovered.paragraph(restored, BODY).unwrap(), "미저장 편집");
        assert_eq!(recovered.save_document(restored), Err(FileError::NoFileBinding));
        assert_eq!(fs::read(source).unwrap(), external_bytes);
        assert!(restarted.discard(&id).unwrap());
    }
}

#[cfg(windows)]
#[test]
fn table_and_picture_survive_recovery_disk_save_and_conversion_in_both_directions() {
    use jueony_editor_native::{
        CellParagraph, CellTextRange, DocumentVersion, Jueony, PageLength, ReplaceCellText,
        TextPosition,
    };

    fn verify(editor: &Jueony, version: DocumentVersion, png: &[u8], expected_cell: &str) {
        let layout = editor.page_layout(version, 0..1).unwrap();
        let page = &layout.pages[0];
        assert_eq!(page.tables.len(), 1);
        assert_eq!(page.table_cells.len(), 4);
        let first = page.table_cells.iter().find(|cell| cell.row == 0 && cell.column == 0).unwrap();
        let address = CellParagraph { table: first.table, row: 0, column: 0, paragraph: 0 };
        assert_eq!(editor.cell_paragraph(version, address).unwrap(), expected_cell);
        assert_eq!(editor.cell_paragraph(version, CellParagraph { column: 1, ..address }).unwrap(), "");
        assert_eq!(page.pictures.len(), 1);
        assert_eq!(page.pictures[0].png, png);
        assert!((page.pictures[0].bounds.width - 32.0).abs() < 0.02);
        assert!((page.pictures[0].bounds.height - 16.0).abs() < 0.02);
    }

    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 2, 1);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[255, 10, 30, 128, 0, 80, 230, 255]).unwrap();
    writer.finish().unwrap();

    let scratch = tempfile::tempdir().unwrap();
    let recovery = scratch.path().join("recovery");
    std::fs::create_dir(&recovery).unwrap();
    let store = DraftRecovery::open(&recovery).unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: BODY, byte: 0 };
    let split = editor.split_paragraph(blank, at).unwrap();
    let version = editor.insert_inline_png(split.version, split.caret, PageLength(2400), PageLength(1200), &png).unwrap();
    let version = editor.insert_table(version, at, 2, 2).unwrap();
    verify(&editor, version, &png, "");

    for (format, source_ext, copy_format, copy_ext) in [
        (DocumentFormat::Hwp, "hwp", DocumentFormat::Hwpx, "hwpx"),
        (DocumentFormat::Hwpx, "hwpx", DocumentFormat::Hwp, "hwp"),
    ] {
        let source = scratch.path().join(format!("source.{source_ext}"));
        editor.save_new_file(version, source.clone()).unwrap();
        let original_bytes = std::fs::read(&source).unwrap();
        let mut editing = open();
        let opened = editing.open_file(source.clone()).unwrap();
        verify(&editing, opened, &png, "");

        let layout = editing.page_layout(opened, 0..1).unwrap();
        let table = layout.pages[0].table_cells[0].table;
        let address = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let edited = editing.replace_cell_text(ReplaceCellText {
            version: opened,
            range: CellTextRange { paragraph: address, bytes: 0..0 },
            replacement: "복합 문서 셀🙂",
        }).unwrap().version;
        let draft = DraftSnapshot::capture(&editing, edited, format).unwrap();
        let id = store.publish(None, &draft).unwrap();
        let mut recovered = open();
        let restored = store.read(&id).unwrap().unwrap().restore(&mut recovered).unwrap();
        verify(&recovered, restored, &png, "복합 문서 셀🙂");
        assert_eq!(recovered.save_document(restored), Err(FileError::NoFileBinding));

        let native_copy = scratch.path().join(format!("{source_ext}-recovered.{source_ext}"));
        let converted = scratch.path().join(format!("{source_ext}-converted.{copy_ext}"));
        assert_eq!(recovered.save_new_file(restored, native_copy.clone()).unwrap().format, format);
        assert_eq!(recovered.save_new_file(restored, converted.clone()).unwrap().format, copy_format);
        let receipt = recovered.save_document(restored).unwrap();
        assert_eq!((receipt.path, receipt.format), (converted.clone(), copy_format));
        for output in [native_copy, converted] {
            let mut reopened = open();
            let saved = reopened.open_file(output).unwrap();
            verify(&reopened, saved, &png, "복합 문서 셀🙂");
        }
        assert_eq!(std::fs::read(&source).unwrap(), original_bytes);
    }
}
