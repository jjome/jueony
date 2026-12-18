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
    assert!(preview.has_unsaved_changes(), "a changed document stays changed");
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

/// A link to a bookmark as Hangul stores it (`?name;0;0;0;`) gives its address and where it
/// starts, wherever in it the click was, and the bookmark gives its place (하이퍼링크 이전·다음).
#[test]
fn a_followed_bookmark_link_gives_its_start_and_its_bookmark_place() {
    use jueony_editor_native::{DocumentFormat, DocumentSourceLocation, Paragraph, ReplaceText, StoryPosition, TextPosition, TextRange};
    use std::io::{Read, Write};
    let mut editor = jueony_editor_native::open();
    let paragraph = Paragraph { section: 0, index: 0 };
    let blank = editor.create_document().unwrap();
    let text = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞 go there 끝",
    }).unwrap();
    let split = editor.split_paragraph(text, TextPosition { paragraph, byte: "앞 go there 끝".len() }).unwrap();
    let second_paragraph = split.caret.paragraph;
    let second = editor.replace_text(ReplaceText {
        version: split.version, range: TextRange { paragraph: second_paragraph, bytes: 0..0 }, replacement: "target",
    }).unwrap();
    let mark = TextPosition { paragraph: second_paragraph, byte: "tar".len() };
    let marked = editor.add_body_bookmark(second, mark, "mark").unwrap().version;
    let link = "앞 ".len().."앞 go there".len();
    let linked = editor.insert_hyperlink(marked, TextRange { paragraph, bytes: link.clone() }, "https://placeholder.example/").unwrap();
    let hwpx = editor.encode_document(linked, DocumentFormat::Hwpx).unwrap();
    // Rewrite the web address into Hangul's same-document bookmark form.
    let mut source = zip::ZipArchive::new(std::io::Cursor::new(hwpx)).unwrap();
    let mut target = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let mut rewritten = false;
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name.ends_with(".xml") {
            let xml = String::from_utf8(bytes).unwrap();
            let replaced = xml.replace("https\\://placeholder.example/;1;0;0;", "?mark;0;0;0;");
            rewritten |= replaced != xml;
            bytes = replaced.into_bytes();
        }
        let options = zip::write::SimpleFileOptions::default().compression_method(if name == "mimetype" {
            zip::CompressionMethod::Stored
        } else {
            zip::CompressionMethod::Deflated
        });
        target.start_file(name, options).unwrap();
        target.write_all(&bytes).unwrap();
    }
    assert!(rewritten, "the link command was not found in the package");
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("bookmark-link.hwpx");
    std::fs::write(&path, target.finish().unwrap().into_inner()).unwrap();

    let mut preview = Preview::new().unwrap();
    preview.open_file(path).unwrap();
    let place = |paragraph, byte| StoryPosition { paragraph: DocumentSourceLocation::Body(paragraph), byte };
    let inside = preview.editor.caret_rect(preview.version, TextPosition { paragraph, byte: link.start + "go t".len() }).unwrap();
    assert!(!preview.has_unsaved_changes());
    let opened = preview.version;
    assert_eq!(preview.visit_hyperlink_from_at(inside.x + 2.0, inside.y + inside.height / 2.0),
        Some(("?mark".to_owned(), place(paragraph, link.start))));
    // Hangul 2024 (12-19): the followed link turns 보라 but the document does not count as
    // changed, so closing it or 현재 탭으로 asks nothing.
    assert_ne!(preview.version, opened);
    assert_eq!(preview.editor.body_text_color_at(preview.version, TextPosition { paragraph, byte: link.start }).unwrap()[..3], [128, 0, 128]);
    assert!(!preview.has_unsaved_changes(), "a followed link is not a change");
    assert_eq!(preview.body_bookmark_story_position("mark"), Some(place(second_paragraph, mark.byte)));
    assert_eq!(preview.body_bookmark_story_position("없는 책갈피"), None);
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

/// 그림(메타 파일) 형식으로 개체 붙이기: the picture made from a copied object goes in as a
/// picture at the caret, in one step.
#[test]
fn a_picture_of_a_copied_object_pastes_as_a_picture() {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{CloseEnhMetaFile, CreateEnhMetaFileW, DeleteEnhMetaFile, GetEnhMetaFileBits};
    let frame = RECT { left: 0, top: 0, right: 2540, bottom: 1270 };
    let canvas = unsafe { CreateEnhMetaFileW(None, None, Some(&frame), None) };
    let picture = unsafe { CloseEnhMetaFile(canvas) };
    let mut emf = vec![0_u8; unsafe { GetEnhMetaFileBits(picture, None) } as usize];
    unsafe { GetEnhMetaFileBits(picture, Some(&mut emf)) };
    let _ = unsafe { DeleteEnhMetaFile(Some(picture)) };
    let png = crate::ole_insert::metafile_picture(&emf).unwrap();
    let mut preview = Preview::new().unwrap();
    let before = preview.version;
    preview.clipboard(crate::clipboard::ClipboardCommand::Paste, &mut crate::clipboard::PictureClipboard(Some(png.clone())));
    assert_ne!(preview.version, before, "{:?}", preview.notice());
    assert!(matches!(preview.page().unwrap().pictures.as_slice(), [item] if item.png == png));
}

/// 환경 설정's 금칙 문자 사용자 설정 reaches lines already laid out (as a file stores them), in
/// one undoable step that leaves the text alone; a rule they keep changes nothing.
#[test]
fn a_new_line_break_rule_lays_out_lines_that_go_against_it() {
    use jueony_editor_native::{EditReceipt, ReplaceText, TextPosition, TextRange};
    let mut preview = Preview::new().unwrap();
    let paragraph = preview.caret.paragraph;
    let text = "가나다라마바사아자차#".repeat(60);
    let version = preview.editor.replace_text(ReplaceText { version: preview.version, range: TextRange { paragraph, bytes: 0..0 }, replacement: &text }).unwrap();
    preview.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph, byte: 0 } }));
    let line_starts = |preview: &Preview| {
        let page = preview.page().unwrap();
        let mut runs: Vec<(f64, f64, String)> = page.text.iter().map(|run| (run.bounds.y, run.bounds.x, run.text.clone())).collect();
        runs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        runs.dedup_by(|later, earlier| (later.0 - earlier.0).abs() < 0.5);
        runs.into_iter().map(|(_, _, text)| text.chars().next().unwrap_or(' ')).collect::<String>()
    };
    let stored = line_starts(&preview);
    let laid_out = preview.version;
    jueony_editor_native::set_line_break_forbidden(Some(("※", "")));
    let kept = preview.apply_line_break_rule();
    let unchanged = preview.version;
    jueony_editor_native::set_line_break_forbidden(Some(("#", "")));
    let applied = preview.apply_line_break_rule();
    let after = line_starts(&preview);
    let again = preview.apply_line_break_rule();
    jueony_editor_native::set_line_break_forbidden(None);
    assert!(stored.contains('#'), "{stored}");
    assert_eq!(kept, Ok(false));
    assert_eq!(unchanged, laid_out, "a rule the lines keep makes no edit");
    assert_eq!(applied, Ok(true));
    assert_ne!(preview.version, laid_out);
    assert!(!after.contains('#'), "{after}");
    assert_eq!(again, Ok(false), "once applied, nothing goes against the rule");
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok(text.as_str()));
    preview.restore_history(false);
    assert_eq!(line_starts(&preview), stored, "one undo step brings the stored lines back");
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

/// Hangul 2024 (12-15): a place's name chosen on the 한글 문서 tab while text was selected goes
/// in as a new link in front of the selected text, which stays unlinked; other text replaces the
/// selection, as Hangul's `InsertHyperlink` does with it (12-17).
#[test]
fn a_place_name_goes_in_front_of_the_selection_and_other_text_replaces_it() {
    use jueony_editor_native::TextRange;
    for (ahead, display, text, link) in [(true, "갈피1", "가갈피1나다라", 3..10), (false, "다른글", "가다른글라", 3..12)] {
        let mut preview = Preview::new().unwrap();
        for unit in "가나다라".encode_utf16() {
            preview.committed_unit(unit);
        }
        let paragraph = preview.caret.paragraph;
        preview.select_found_range(&TextRange { paragraph, bytes: 3..9 });
        let made = if ahead { preview.insert_hyperlink_ahead(display, "https://example.com/") } else { preview.insert_hyperlink(display, "https://example.com/") };
        made.unwrap();
        assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok(text), "{display}");
        let links: Vec<_> = preview.editor.body_hyperlinks(preview.version, paragraph).unwrap().into_iter().map(|(bytes, _)| bytes).collect();
        assert_eq!(links, [link.clone()], "{display}");
        assert_eq!(preview.caret.byte, link.end, "{display}");
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("가나다라"), "{display}: one undo step");
    }
    let goes = crate::hyperlink_dialog::goes_ahead_of_selection;
    assert!(goes(1, "나다", "1.첫 개요", "1.첫 개요"));
    assert!(!goes(1, "나다", "나다", "나다"), "the selected text itself is linked");
    assert!(!goes(1, "", "1.첫 개요", "1.첫 개요"), "nothing selected");
    assert!(!goes(1, "나다", "고친 글", "1.첫 개요"), "text typed over the name");
    assert!(!goes(0, "나다", "1.첫 개요", "1.첫 개요"), "a web address");
}
