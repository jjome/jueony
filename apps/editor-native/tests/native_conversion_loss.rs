use jueony_editor_native::{
    CellParagraph, DocumentError, DocumentFormat, DocumentVersion, DraftRecovery, DraftSnapshot,
    FileError, Jueony, open,
};
use rhwp_wrap::{DocumentFormat as EngineFormat, EncodeDocumentError};
use std::fs;

const LTR: &[u8] = include_bytes!("fixtures/nr17-merged-ltr.hwpx");
const AUTO: &[u8] = include_bytes!("fixtures/nr17-merged-auto.hwpx");
const NUMBERING: &[u8] = include_bytes!("fixtures/nr17-merged-numbering.hwpx");

fn verify_table(editor: &Jueony, version: DocumentVersion) {
    let layout = editor.page_layout(version, 0..1).unwrap();
    assert_eq!(layout.total_pages, 1);
    let page = &layout.pages[0];
    assert_eq!(page.tables.len(), 1);
    // The editor projects hit regions for editable, unmerged cells only.
    assert_eq!(page.table_cells.len(), 2);
    let left = page.table_cells.iter().find(|cell| (cell.row, cell.column) == (1, 0)).unwrap();
    assert!(!page.table_cells.iter().any(|cell| cell.row == 0));
    let rendered: String = page.text.iter().map(|run| run.text.as_str()).collect();
    assert!(rendered.contains("ㄱ🙂 왼쪽"), "{rendered:?}");
    let lower_left = CellParagraph { table: left.table, row: 1, column: 0, paragraph: 0 };
    assert_eq!(editor.cell_paragraph(version, lower_left).unwrap(), "둘째 왼쪽");
    let second_cell = CellParagraph { column: 1, ..lower_left };
    assert_eq!(editor.cell_paragraph(version, second_cell).unwrap(), "표😀서식");
}

#[test]
fn merged_floating_table_survives_recovery_and_format_specific_loss_protects_the_source() {
    let dir = tempfile::tempdir().unwrap();
    let store = DraftRecovery::open(dir.path()).unwrap();
    for (name, input, supported) in [("ltr", LTR, true), ("auto", AUTO, false), ("numbering", NUMBERING, false)] {
        let engine = rhwp_wrap::open_document(input).unwrap();
        assert!(engine.encode(EngineFormat::Hwpx).is_ok());
        let hwp = engine.encode(EngineFormat::Hwp);
        if supported {
            assert!(hwp.is_ok(), "{hwp:?}");
        } else {
            assert!(matches!(hwp, Err(EncodeDocumentError::ContentLoss)), "{hwp:?}");
        }

        let source = dir.path().join(format!("{name}-source.hwpx"));
        fs::write(&source, input).unwrap();
        let mut opened = open();
        let version = opened.open_file(source.clone()).unwrap();
        verify_table(&opened, version);
        if !supported {
            assert_eq!(opened.encode_document(version, DocumentFormat::Hwp), Err(DocumentError::ContentLoss));
            assert!(matches!(
                DraftSnapshot::capture(&opened, version, DocumentFormat::Hwp),
                Err(DocumentError::ContentLoss)
            ));
        }
        let draft = DraftSnapshot::capture(&opened, version, DocumentFormat::Hwpx).unwrap();
        let id = store.publish(None, &draft).unwrap();
        let restarted = DraftRecovery::open(dir.path()).unwrap();
        let mut restored = open();
        let version = restarted.read(&id).unwrap().unwrap().restore(&mut restored).unwrap();
        verify_table(&restored, version);
        assert_eq!(restored.save_document(version), Err(FileError::NoFileBinding));

        let native_path = dir.path().join(format!("{name}-restored.hwpx"));
        restored.save_new_file(version, native_path.clone()).unwrap();
        let native_bytes = fs::read(&native_path).unwrap();
        let converted = dir.path().join(format!("{name}-converted.hwp"));
        let converted_result = restored.save_new_file(version, converted.clone());
        let mut verify = open();
        if supported {
            assert_eq!(converted_result.unwrap().format, DocumentFormat::Hwp);
            let converted_version = verify.open_file(converted).unwrap();
            verify_table(&verify, converted_version);
        } else {
            assert_eq!(converted_result, Err(FileError::Document(DocumentError::ContentLoss)));
            assert!(!converted.exists());
            assert_eq!(fs::read(&native_path).unwrap(), native_bytes);
            let occupied = dir.path().join(format!("{name}-occupied.hwp"));
            fs::write(&occupied, b"existing target").unwrap();
            assert_eq!(restored.save_new_file(version, occupied.clone()), Err(FileError::TargetExists));
            assert_eq!(fs::read(occupied).unwrap(), b"existing target");
            assert_eq!(restored.save_document(version).unwrap().path, native_path);
            let reopened = rhwp_wrap::open_document(&fs::read(&native_path).unwrap()).unwrap();
            assert!(matches!(reopened.encode(EngineFormat::Hwp), Err(EncodeDocumentError::ContentLoss)));
        }
        let saved = verify.open_file(native_path).unwrap();
        verify_table(&verify, saved);
        assert_eq!(fs::read(source).unwrap(), input);
    }
}
