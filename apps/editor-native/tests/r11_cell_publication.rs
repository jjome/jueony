#![cfg(windows)]

use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentError, DocumentFormat, Paragraph, ReplaceCellText, TextPosition,
    macro_replay::CellParagraphProposal, macro_store::MacroStore,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use std::os::windows::fs::OpenOptionsExt;

#[test]
fn r11_cell_recording_rolls_back_and_retries_without_crossing_workspaces() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let profile = tempfile::tempdir().unwrap();
        let store = MacroStore::open(profile.path()).unwrap();
        let mut workspaces = WorkspaceStore::open(profile.path()).unwrap();
        let mut create = |name| match workspaces.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
            WorkspaceChange::WorkspaceCreated(workspace) => workspace,
            _ => panic!("workspace creation"),
        };
        let workspace = create("합성 업무 A");
        let other = create("합성 업무 B");
        let definition = store.save(workspace, "셀 치환", "전", "후").unwrap();
        let peer = store.save(other, definition.name(), "별도", "다른 값").unwrap();
        assert!(store.remove(workspace, &peer).is_err());
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let table = editor.insert_table(blank, TextPosition { paragraph, byte: 0 }, 2, 2).unwrap();
        let target = CellParagraph { table: editor.tables(table, paragraph).unwrap()[0], row: 0, column: 0, paragraph: 0 };
        let filled = editor.replace_cell_text(ReplaceCellText {
            version: table, range: CellTextRange { paragraph: target, bytes: 0..0 }, replacement: "원본",
        }).unwrap().version;
        let bytes = editor.encode_document(filled, format).unwrap();
        let version = editor.open_document(&bytes).unwrap();
        let snapshot = editor.encode_document(version, format).unwrap();
        let proposal = |editor: &jueony_editor_native::Jueony| CellParagraphProposal::preview(editor, version, target, "검토 완료").unwrap().approve();
        let path = profile.path().join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
        let blocker = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(path).unwrap();
        assert!(proposal(&editor).record(&mut editor, version, |recipe| {
            store.save_reviewed_recording(&definition, None, recipe)
        }).unwrap().is_err());
        drop(blocker);
        assert_eq!(editor.encode_document(version, format).unwrap(), snapshot);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        assert!(store.load_recording(workspace, definition.name()).unwrap().is_none());
        let edited = proposal(&editor).record(&mut editor, version, |recipe| {
            store.save_reviewed_recording(&definition, None, recipe)
        }).unwrap().unwrap();
        assert_eq!(edited.revision, version.revision + 1);
        assert_eq!(editor.cell_paragraph(edited, target), Ok("검토 완료"));
        assert!(store.list(other).unwrap() == vec![peer]);
        assert!(store.load_recording(other, definition.name()).unwrap().is_none());
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.cell_paragraph(undone, target), Ok("원본"));
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));

        let stored = store.load_recording(workspace, definition.name()).unwrap().unwrap();
        let file = profile.path().join(format!("macro-definitions-{}.recordings.json", workspace.get()));
        let prior = std::fs::read(&file).unwrap();
        let conflict = CellParagraphProposal::preview(&editor, undone, target, "다른 결과").unwrap().approve();
        assert!(conflict.record(&mut editor, undone, |recipe| {
            store.save_reviewed_recording(&definition, Some(&stored), recipe)
        }).unwrap().is_err());
        assert_eq!(editor.cell_paragraph(undone, target), Ok("원본"));
        assert_eq!(std::fs::read(file).unwrap(), prior);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
    }
}
