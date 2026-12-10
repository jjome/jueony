//! 문서 연결: a document names the next; 연결된 문서 포함 follows the chain.

use super::Preview;

fn saved(dir: &std::path::Path, name: &str, text: &str, link: Option<&str>) -> std::path::PathBuf {
    let mut preview = Preview::new().unwrap();
    for unit in text.encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.set_linked_document(link).unwrap();
    let path = dir.join(name);
    preview.save_new_file(path.clone()).unwrap();
    path
}

#[test]
fn the_link_is_saved_undone_and_followed_until_a_repeat() {
    let scratch = tempfile::tempdir().unwrap();
    let c_path = scratch.path().join("c.hwpx");
    let a = saved(scratch.path(), "a.hwpx", "가", Some("b.hwpx"));
    saved(scratch.path(), "b.hwpx", "나", Some(&c_path.to_string_lossy()));
    // c links back to a: the chain stops there instead of going round.
    saved(scratch.path(), "c.hwpx", "다", Some(&a.to_string_lossy()));

    let mut preview = Preview::new().unwrap();
    preview.open_file(a.clone()).unwrap();
    assert_eq!(preview.linked_document().as_deref(), Some("b.hwpx"));
    assert_eq!(preview.linked_chain(), vec![scratch.path().join("b.hwpx"), c_path.clone()]);

    let before = preview.version;
    preview.set_linked_document(Some("b.hwpx")).unwrap();
    assert_eq!(preview.version, before, "the same link is no edit");
    preview.set_linked_document(None).unwrap();
    assert_eq!(preview.linked_document(), None);
    assert!(preview.linked_chain().is_empty());
    preview.restore_history(false);
    assert_eq!(preview.linked_document().as_deref(), Some("b.hwpx"), "undo brings the link back");

    // A missing next document ends the chain.
    preview.set_linked_document(Some("없는 문서.hwpx")).unwrap();
    assert!(preview.linked_chain().is_empty());
}
