use super::{CellWarningKind, Preview};
use crate::page::PageDirection;
use jueony_editor_native::{DocumentError, DocumentFormat, Paragraph, TextPosition, open};

mod fixture {
    use jueony_editor_native as api;
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/layout_audit_fixture.rs"));
}

#[test]
fn g125_agent_current_page_lookup_does_not_edit() {
    let (seed, tables) = fixture::two_page_seed();
    let hwpx = fixture::narrow_one_table(&seed, 1);
    let mut encoder = open();
    let current = encoder.open_document(&hwpx).unwrap();
    let hwp = encoder.encode_document(current, DocumentFormat::Hwp).unwrap();
    let blank = encoder.create_document().unwrap();
    let dir = tempfile::tempdir().unwrap();
    for (name, format, input) in [
        ("sample.hwp", DocumentFormat::Hwp, hwp.as_slice()),
        ("sample.hwpx", DocumentFormat::Hwpx, hwpx.as_slice()),
    ] {
        let path = dir.path().join(name);
        std::fs::write(&path, input).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(path.clone()).unwrap();
        let version = preview.version;
        let before = preview.editor.encode_document(version, format).unwrap();
        let first = preview.capture_agent_layout_audit(0..1).unwrap();
        for range in [1..2, 0..2, 0..0, 2..3] {
            assert!(matches!(preview.capture_agent_layout_audit(range), Err(DocumentError::InvalidPageRange)));
        }
        assert!(preview.read_agent_layout_audit(&first).unwrap().cells.is_empty());
        assert!(preview.browse_page(PageDirection::Next).unwrap());
        assert_eq!(preview.read_agent_layout_audit(&first), Err(DocumentError::InvalidPageRange));
        let second = preview.capture_agent_layout_audit(1..2).unwrap();
        let (model_target, _) = preview.prepare_model_layout_audit(Some(7)).unwrap();
        assert!(preview.model_layout_audit_is_current(Some(7), &model_target));
        assert!(!preview.model_layout_audit_is_current(Some(8), &model_target));
        let report = preview.read_agent_layout_audit(&second).unwrap();
        let (gui_layout, gui_cells) = preview.current_cell_audit().unwrap();
        assert_eq!(report.version, version);
        assert_eq!(report.pages, 1..2);
        assert_eq!(report.layout, gui_layout.issues);
        assert_eq!(report.cells.len(), 1, "{format:?}: {report:?}");
        let warning = &report.cells[0];
        assert_eq!(warning.cell, gui_cells.issues[0].cell);
        assert_eq!(warning.cell.owner.anchor.section, tables[1].anchor.section);
        assert_eq!(warning.cell.owner.anchor.paragraph, tables[1].anchor.index);
        assert_eq!(warning.cell.owner.control, tables[1].control);
        assert_eq!(warning.cell.model_cell, 0);
        assert_eq!(warning.cell.rows, 0..1);
        assert_eq!(warning.cell.columns, 0..2);
        let jueony_editor_native::layout_audit::projected_cells::Kind::TextOutside { bounds, .. } =
            gui_cells.issues[0].kind
        else {
            panic!("{format:?}: expected text overflow");
        };
        assert_eq!(warning.kind, CellWarningKind::TextOutside { bounds });
        assert_eq!(preview.version, version);
        assert_eq!(preview.editor.encode_document(version, format).unwrap(), before);
        assert_eq!(preview.editor.undo(version), Err(DocumentError::HistoryUnavailable));
        assert_eq!(preview.editor.redo(version), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&path).unwrap(), input);
        let mut other = Preview::new().unwrap();
        other.open_file(path).unwrap();
        assert_ne!(other.version.document, version.document);
        assert_eq!(other.version.revision, version.revision);
        assert_eq!(other.read_agent_layout_audit(&first), Err(DocumentError::StaleVersion));

        let plain = dir.path().join(format!("plain-{name}"));
        std::fs::write(&plain, encoder.encode_document(blank, format).unwrap()).unwrap();
        preview.open_file(plain).unwrap();
        assert_eq!(preview.read_agent_layout_audit(&first), Err(DocumentError::StaleVersion));
        let before_edit = preview.capture_agent_layout_audit(0..1).unwrap();
        let current = preview.version;
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let edit = preview.editor.paste_body(current, at, at, "글").unwrap();
        preview.apply_edit(Ok(edit));
        assert_ne!(preview.version, current);
        assert_eq!(preview.page().unwrap().index, 0);
        assert_eq!(preview.read_agent_layout_audit(&before_edit), Err(DocumentError::StaleVersion));
        assert!(!preview.model_layout_audit_is_current(Some(7), &model_target));
        eprintln!("{format:?}: exact page and overflow owner, stale/cross-document rejection, unchanged bytes and no Undo/Redo");
    }
}
