//! Typing right after a freshly linked word goes in as plain text after the link, as in Hangul.

use super::Preview;
use crate::selection::Direction;

#[test]
fn typing_at_the_end_of_a_new_link_adds_plain_text_after_it() {
    let mut preview = Preview::new().unwrap();
    for unit in "Link here".encode_utf16() {
        preview.committed_unit(unit);
    }
    for _ in 0..9 {
        preview.move_horizontal(Direction::Left, false);
    }
    for _ in 0..8 {
        preview.move_horizontal(Direction::Right, true);
    }
    preview.insert_hyperlink("Link her", "https://example.com/").unwrap();
    assert_eq!(preview.caret.byte, 8);
    let before = preview.version;
    preview.committed_unit(u16::from(b'X'));
    assert_ne!(preview.version, before, "typing was refused: {:?}", preview.notice());
    assert_eq!(preview.editor.paragraph(preview.version, preview.caret.paragraph), Ok("Link herXe"));
}

#[test]
fn a_followed_link_and_then_every_link_take_their_looks_in_one_step_each() {
    use jueony_editor_native::{TextPosition, TextRange};
    let mut preview = Preview::new().unwrap();
    for unit in "one two three".encode_utf16() {
        preview.committed_unit(unit);
    }
    let paragraph = preview.caret.paragraph;
    for (bytes, uri) in [(0..3, "https://a.example/"), (8..13, "https://b.example/")] {
        preview.select_found_range(&TextRange { paragraph, bytes: bytes.clone() });
        preview.insert_hyperlink(&"one two three"[bytes], uri).unwrap();
    }
    let colour_at = |preview: &Preview, byte| preview.editor.body_text_color_at(preview.version, TextPosition { paragraph, byte }).unwrap();
    let rect = preview.editor.caret_rect(preview.version, TextPosition { paragraph, byte: 0 }).unwrap();
    let before = preview.version;
    assert_eq!(preview.visit_hyperlink_at(rect.x + 3.0, rect.y + rect.height / 2.0).as_deref(), Some("https://a.example/"));
    assert_eq!(preview.version.revision, before.revision + 1);
    // 열어 본 링크 is 보라 until chosen otherwise; the other link stays blue.
    assert_eq!(colour_at(&preview, 0)[..3], [128, 0, 128]);
    assert_eq!(colour_at(&preview, 8)[..3], [0, 0, 255]);
    let plain = rect_free_point(&preview, paragraph);
    assert_eq!(preview.visit_hyperlink_at(plain.0, plain.1), None);

    let look = jueony_editor_native::HyperlinkLook { text: [255, 0, 0], underline: false, shade: None };
    assert_eq!(preview.restyle_all_hyperlinks(look), Ok(2));
    assert_eq!(colour_at(&preview, 0)[..3], [255, 0, 0]);
    assert_eq!(colour_at(&preview, 8)[..3], [255, 0, 0]);
    assert_eq!(colour_at(&preview, 4)[..3], [0, 0, 0], "text between the links");
    preview.restore_history(false);
    assert_eq!(colour_at(&preview, 8)[..3], [0, 0, 255], "one undo step");
}

/// A point over "two", which is not linked.
fn rect_free_point(preview: &Preview, paragraph: jueony_editor_native::Paragraph) -> (f64, f64) {
    let rect = preview.editor.caret_rect(preview.version, jueony_editor_native::TextPosition { paragraph, byte: 4 }).unwrap();
    (rect.x + 3.0, rect.y + rect.height / 2.0)
}

#[test]
fn a_document_without_links_restyles_nothing() {
    let mut preview = Preview::new().unwrap();
    let before = preview.version;
    assert_eq!(preview.restyle_all_hyperlinks(crate::phrases::hyperlink_look()), Ok(0));
    assert_eq!(preview.version, before);
}

#[test]
fn a_chosen_link_font_goes_on_new_links() {
    use jueony_editor_native::{TextPosition, TextRange};
    crate::phrases::save_preference_texts(&[(crate::phrases::LINK_FONT, "Arial".to_owned())]);
    let mut preview = Preview::new().unwrap();
    for unit in "link text".encode_utf16() {
        preview.committed_unit(unit);
    }
    let paragraph = preview.caret.paragraph;
    preview.select_found_range(&TextRange { paragraph, bytes: 0..4 });
    preview.insert_hyperlink("link", "https://example.com/").unwrap();
    crate::phrases::save_preference_texts(&[]);
    let name_at = |byte| {
        let ids = preview.editor.body_font_ids_at(preview.version, TextPosition { paragraph, byte }).unwrap();
        let latin = preview.editor.font_declarations(preview.version, 1).unwrap();
        latin.into_iter().find(|(id, _)| *id == ids[1]).unwrap().1
    };
    assert_eq!(name_at(0), "Arial");
    assert_ne!(name_at(5), "Arial", "text after the link keeps its font");
    assert_eq!(preview.editor.body_hyperlinks(preview.version, paragraph).unwrap(), vec![(0..4, "https://example.com/".to_owned())]);
}

#[test]
fn the_shown_default_line_break_lists_lay_out_like_the_built_in_ones() {
    let line_starts = || {
        use jueony_editor_native::{EditReceipt, ReplaceText, TextPosition, TextRange};
        let mut preview = Preview::new().unwrap();
        let paragraph = preview.caret.paragraph;
        let text = "가나다라마바사아자(차.카)타,파「하」!".repeat(40);
        let version = preview.editor.replace_text(ReplaceText { version: preview.version, range: TextRange { paragraph, bytes: 0..0 }, replacement: &text }).unwrap();
        preview.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph, byte: 0 } }));
        let page = preview.page().unwrap();
        let mut runs: Vec<(f64, f64, String)> = page.text.iter().map(|run| (run.bounds.y, run.bounds.x, run.text.clone())).collect();
        runs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        runs.dedup_by(|later, earlier| (later.0 - earlier.0).abs() < 0.5);
        runs.into_iter().map(|(_, _, text)| text.chars().next().unwrap_or(' ')).collect::<String>()
    };
    let built_in = line_starts();
    jueony_editor_native::set_line_break_forbidden(Some((crate::phrases::DEFAULT_LINE_START, crate::phrases::DEFAULT_LINE_END)));
    let shown = line_starts();
    jueony_editor_native::set_line_break_forbidden(Some(("", "")));
    let none = line_starts();
    jueony_editor_native::set_line_break_forbidden(None);
    assert!(built_in.len() > 5, "{built_in}");
    assert_eq!(shown, built_in);
    assert_ne!(none, built_in, "empty lists let marks start lines");
}

#[test]
fn a_block_over_a_page_break_selects_both_pages_to_print() {
    use crate::selection::Direction;
    let mut preview = Preview::new().unwrap();
    for unit in "앞쪽".encode_utf16() {
        preview.committed_unit(unit);
    }
    assert_eq!(preview.selected_pages(), None, "no block");
    assert!(preview.insert_page_break());
    for unit in "뒤쪽".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.move_horizontal(Direction::Left, true);
    assert_eq!(preview.selected_pages(), Some(1..2), "a block on the second page");
    for _ in 0..4 {
        preview.move_horizontal(Direction::Left, true);
    }
    assert_eq!(preview.selected_pages(), Some(0..2), "a block over the break");
}
