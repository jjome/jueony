//! 주석 모양 from the body: one 설정 (both tabs) is one undo step, and the 미주 모양 stays apart.

use jueony_editor_native::note_editing::BodyNoteKind;

use super::Preview;

#[test]
fn a_note_shape_applies_in_one_undo_step() {
    let mut preview = Preview::new().unwrap();
    for unit in "각주 본문".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.add_note(BodyNoteKind::Footnote).unwrap();
    let (footnote, endnote, section, count) = preview.note_shapes().unwrap();
    assert_eq!((section, count), (0, 1));
    assert_eq!((footnote.number_format, footnote.suffix, footnote.between), (0, Some(')'), 283));
    let mut changed = footnote.clone();
    changed.number_format = 8;
    changed.prefix = Some('(');
    changed.numbering = 1;
    changed.start_number = 3;
    changed.separator_length = -2;
    changed.separator_type = 2;
    let mut end_changed = endnote.clone();
    end_changed.placement = 1;
    let both = [(None, false, changed.clone()), (None, true, end_changed.clone())];
    assert!(preview.set_note_shapes(&both).unwrap());
    assert!(!preview.set_note_shapes(&both).unwrap(), "the same shapes are no new step");
    let (now, endnote_now, _, _) = preview.note_shapes().unwrap();
    assert_eq!((now, endnote_now), (changed.clone(), end_changed.clone()));
    // One undo takes both tabs back; redo brings both.
    preview.restore_history(false);
    assert_eq!(preview.note_shapes().map(|shapes| (shapes.0, shapes.1)), Some((footnote, endnote.clone())));
    preview.restore_history(true);
    assert_eq!(preview.note_shapes().map(|shapes| (shapes.0, shapes.1)), Some((changed, end_changed)));
    // 미주 모양 refuses the footnote-only symbol shapes.
    let mut symbols = endnote;
    symbols.number_format = 0x80;
    assert!(preview.set_note_shapes(&[(Some(0), true, symbols)]).is_err());
}
