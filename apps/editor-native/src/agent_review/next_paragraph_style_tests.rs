use super::*;
use super::next_paragraph_style::{NextStyleReview, style_links, unique_style_link};
use jueony_editor_native::{Paragraph, workspaces::{WorkspaceCommand, WorkspaceStore}};

#[test]
fn synthetic_next_style_rejects_ambiguous_display_names() {
    let links = [(1, "같은 이름".into(), Some(1)), (2, "같은 이름".into(), Some(2)), (3, "고유 이름".into(), None)];
    assert_eq!(unique_style_link(&links, 1), Err(AgentEditError::OutsideScope));
    assert_eq!(unique_style_link(&links, 2), Err(AgentEditError::OutsideScope));
    assert_eq!(unique_style_link(&links, 3), Ok(&links[2]));
}

#[test]
fn synthetic_next_style_review_uses_app_revision_and_copy_readback() {
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let text = "본문🙂";
    let at = TextPosition { paragraph, byte: "본문".len() };
    let version = seed.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
    }).unwrap();
    let (version, source) = seed.create_paragraph_style(version, 0, "합성 제목").unwrap();
    let (version, next) = seed.create_paragraph_style(version, 0, "합성 본문").unwrap();
    let version = seed.set_paragraph_style(version, paragraph, source).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join(format!("source.{ext}"));
        let original = seed.encode_document(version, format).unwrap();
        std::fs::write(&path, &original).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무".into() }).unwrap();
        let workspace = store.state().active_workspace();
        let stamp = (None, Some((workspace, store.state().revision())));
        let mut editor = open();
        let opened = editor.open_file(path.clone()).unwrap();
        let original_links = style_links(&editor, opened).unwrap();
        assert_eq!(editor.next_paragraph_style(opened, source), Ok(Some(source)));
        assert!(NextStyleReview::prepare(&editor, opened, at, source, u8::MAX, format, stamp).is_err());
        assert!(NextStyleReview::prepare(&editor, opened, at, 0, next, format, stamp).is_err());
        assert!(NextStyleReview::prepare(&editor, opened, at, next, source, format, stamp).is_err());
        assert!(NextStyleReview::prepare(&editor, opened, at, source, source, format, stamp).is_err());
        let prepare = |editor: &Jueony| NextStyleReview::prepare(editor, opened, at, source, next, format, stamp).unwrap();
        drop(prepare(&editor)); // Dismissal never reaches the approval port.
        // N029: the structure unit shows the current next style before and the proposed one after.
        let reviewed = prepare(&editor);
        let shown = reviewed.comparison(&editor).unwrap();
        let units = reviewed.structure_units();
        let [unit] = units.as_slice() else { panic!("{units:?}") };
        assert_eq!(unit.operation, crate::review_structure::StructureOperation::Replace);
        assert_eq!((unit.before.clone(), unit.after.clone()),
            (format!("다음 스타일: 합성 제목 (#{source})"), format!("다음 스타일: 합성 본문 (#{next})")));
        assert!(shown.before.ends_with(&unit.before), "{}", shown.before);
        assert!(shown.after.ends_with(&unit.after), "{}", shown.after);
        assert_eq!(reviewed.comparison(&editor).unwrap().before, shown.before);
        drop(reviewed);
        let stale = prepare(&editor).approve();
        let mut other = open();
        let other_version = other.open_document(&original).unwrap();
        assert_eq!(prepare(&editor).approve().apply(&mut other, other_version, at, stamp), Err(AgentEditError::StaleDocument));
        let moved = TextPosition { paragraph, byte: 0 };
        assert_eq!(prepare(&editor).approve().apply(&mut editor, opened, moved, stamp), Err(AgentEditError::OutsideScope));
        let character = editor.character_style_declarations(opened).unwrap()[0].0;
        assert!(NextStyleReview::prepare(&editor, opened, at, source, character, format, stamp).is_err());
        assert!(NextStyleReview::prepare(&editor, opened, at, character, next, format, stamp).is_err());
        store.apply(WorkspaceCommand::RenameWorkspace {
            workspace: workspace.unwrap(), name: "수정한 업무".into(),
        }).unwrap();
        let changed_stamp = (None, Some((store.state().active_workspace(), store.state().revision())));
        assert_eq!(prepare(&editor).approve().apply(&mut editor, opened, at, changed_stamp), Err(AgentEditError::ChangedContext));
        let approved = NextStyleReview::prepare(&editor, opened, at, source, next, format, changed_stamp).unwrap().approve();
        let applied = approved.apply(&mut editor, opened, at, changed_stamp).unwrap();
        assert_eq!(applied.revision, opened.revision + 1);
        assert_eq!(stale.apply(&mut editor, applied, at, stamp), Err(AgentEditError::StaleRevision));
        assert_eq!(editor.next_paragraph_style(applied, source), Ok(Some(next)));
        assert_eq!(editor.paragraph_style(applied, paragraph), Ok(source));
        assert_eq!(editor.paragraph(applied, paragraph), Ok(text));
        let undone = editor.undo(applied).unwrap();
        assert_eq!(style_links(&editor, undone).unwrap(), original_links);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.next_paragraph_style(redone, source), Ok(Some(next)));
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let late = NextStyleReview::prepare(&editor, redone, at, source, source, format, changed_stamp).unwrap().approve();
        std::fs::write(&path, b"external replacement").unwrap();
        assert_eq!(late.apply(&mut editor, redone, at, changed_stamp), Err(AgentEditError::SourceChanged));
        assert_eq!(editor.next_paragraph_style(redone, source), Ok(Some(next)));
        assert_eq!(std::fs::read(path).unwrap(), b"external replacement");
    }
}
