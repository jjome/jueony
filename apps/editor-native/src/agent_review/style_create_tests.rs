use super::*;
use jueony_editor_native::{Paragraph, TextPosition, open};

#[test]
fn a010_create_style_approval_preserves_shared_records_in_both_formats() {
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let selection = StyleCreationSelection { caret: at, anchor: None };
    let body = seed.paste_body(blank, at, at, "본문🙂").unwrap().version;
    let (body, source) = seed.create_paragraph_style(body, 0, "원본 가").unwrap();
    let body = seed.set_paragraph_style(body, at.paragraph, source).unwrap();
    let tab = DocumentTabId::new(1).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join(format!("source.{ext}"));
        let bytes = seed.encode_document(body, format).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let mut editor = open();
        let before = editor.open_file(path.clone()).unwrap();
        let baseline = editor.encode_document(before, format).unwrap();
        let original = catalog(&editor, before).unwrap();
        let character = editor.character_style_declarations(before).unwrap()[0].0;
        assert!(CreateStyleReview::capture(&editor, before, tab, selection, character, "글자 스타일 시도", format).is_err());
        for duplicate in ["원본 가", "원본 \u{1100}\u{1161}"] {
            assert!(CreateStyleReview::capture(&editor, before, tab, selection, source, duplicate, format).is_err());
        }
        let capture = |editor: &Jueony| CreateStyleReview::capture(editor, before, tab, selection, source, "새 공유 스타일", format).unwrap();
        let (review, text) = capture(&editor);
        assert!(text.before.contains(&format!("원본 가 (#{source})")));
        assert!(text.after.contains("새 공유 스타일"));
        drop(capture(&editor));
        let stale = capture(&editor).0.approve();
        let wrong_tab = capture(&editor).0.approve();
        assert_eq!(wrong_tab.apply(&mut editor, before, DocumentTabId::new(2).unwrap(), selection), Err(AgentEditError::ChangedContext));
        assert_eq!(editor.encode_document(before, format).unwrap(), baseline);
        let (after, new) = review.approve().apply(&mut editor, before, tab, selection).unwrap();
        assert_eq!(after.revision, before.revision + 1);
        assert_eq!(stale.apply(&mut editor, after, tab, selection), Err(AgentEditError::StaleRevision));
        let save = scratch.path().join(format!("saved.{ext}"));
        editor.save_new_file(after, save.clone()).unwrap();
        let mut reopened = open();
        let revision = reopened.open_file(save).unwrap();
        let styles = catalog(&reopened, revision).unwrap();
        let (added, existing) = styles.split_last().unwrap();
        assert_eq!(existing, original);
        assert_eq!(added.id, new);
        assert_eq!(added.shapes, reopened.paragraph_style_shape_ids(revision, source).unwrap());
        assert_eq!(reopened.paragraph_style(revision, at.paragraph), Ok(source));
        assert_eq!(reopened.paragraph(revision, at.paragraph), Ok("본문🙂"));
        let undone = editor.undo(after).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), baseline);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
}
