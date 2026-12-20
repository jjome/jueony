//! A paragraph that holds a picture, an equation, a note, a memo, a field, a shape or a table is
//! edited like any other: the caret stands in it, text is typed, Enter and Backspace work, and
//! other objects go in, at both ends, in both formats.
use rhwp_wrap::*;

const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222,
    0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];
const NAMES: [&str; 8] = ["그림", "수식", "각주", "미주", "메모", "누름", "도형", "표"];

fn paragraph(index: usize) -> BodyParagraph {
    BodyParagraph { section: 0, paragraph: index }
}

fn at(index: usize, byte: usize) -> TextPosition {
    TextPosition { paragraph: paragraph(index), byte }
}

fn source() -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    for (index, name) in NAMES.iter().enumerate() {
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(index), bytes: 0..0 }, replacement: name }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: at(index, name.len()) }).unwrap();
    }
    let end = NAMES[0].len();
    document.insert_inline_png(at(0, end), PageLength(3000), PageLength(3000), PNG).unwrap();
    document.insert_equation_in(&CommentParagraph::Body(paragraph(1)), end, "a").unwrap();
    document.add_body_note(at(2, end), BodyNoteKind::Footnote).unwrap();
    document.add_body_note(at(3, end), BodyNoteKind::Endnote).unwrap();
    document.edit_annotation(&AnnotationEdit::InsertMemo {
        paragraph: CommentParagraph::Body(paragraph(4)), bytes: 0..end, last: None, word: false, text: "글".into(), author: "가온".into(),
        created: 134_000_000_000_000_000,
    }).unwrap();
    document.apply(DocumentEdit::InsertInputField { at: at(5, end), guide: "이름" }).unwrap();
    document.apply(DocumentEdit::InsertShape {
        at: at(6, end), kind: 1, size: (PageLength(3000), PageLength(2000)), offset: (PageLength(40_000), PageLength(40_000)), text: "",
    }).unwrap();
    document
}

/// What must come back from a file: each paragraph's text, and how many objects, notes and memos.
fn content(document: &Document) -> (Vec<String>, [usize; 4]) {
    let texts = (0..).map_while(|index| document.paragraph_text(paragraph(index)).ok().map(str::to_owned)).collect();
    let objects = document.layout(PageRange(0..1)).unwrap().pages[0].drawings.objects.len();
    (texts, [objects, document.note_views().len(), document.memo_views().len(), document.body_bookmarks().unwrap().len()])
}

fn stays_in_files(document: &Document, what: &str) {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let reopened = open_document(&document.encode(format).unwrap_or_else(|error| panic!("{what} {format:?}: {error:?}"))).unwrap();
        assert_eq!(content(&reopened), content(document), "{what} {format:?}");
    }
}

#[test]
fn every_paragraph_with_an_object_is_edited_at_both_ends() {
    let origin = source();
    stays_in_files(&origin, "source");
    let (texts, counts) = content(&origin);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = origin.encode(format).unwrap();
        for index in 0..7 {
            let length = texts[index].len();
            for byte in [0, length] {
                let what = format!("{format:?} {} {byte}", NAMES[index]);
                let fresh = || open_document(&bytes).unwrap();
                let place = at(index, byte);
                let caret = fresh().caret_rect(place).unwrap_or_else(|error| panic!("{what}: caret {error:?}"));

                // The end of the 누름틀's own text is inside the field, whose typing has a way of its own.
                if !(index == 5 && byte == length) {
                    let mut typed = fresh();
                    typed.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: place.paragraph, bytes: byte..byte }, replacement: "XY" })
                        .unwrap_or_else(|error| panic!("{what}: typing {error:?}"));
                    let after = typed.caret_rect(at(index, byte + 2)).unwrap();
                    assert!((after.y - caret.y).abs() < 30.0 && after.x > caret.x, "{what}: {caret:?} then {after:?}");
                    assert_eq!(content(&typed).1, counts, "{what}");
                    stays_in_files(&typed, &what);
                    typed.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: place.paragraph, bytes: byte..byte + 2 }, replacement: "" })
                        .unwrap_or_else(|error| panic!("{what}: taking out {error:?}"));
                    assert_eq!(content(&typed), (texts.clone(), counts), "{what}: taken out again");
                }

                let mut split = fresh();
                split.apply(DocumentEdit::SplitParagraph { at: place }).unwrap_or_else(|error| panic!("{what}: Enter {error:?}"));
                assert_eq!(content(&split).1, counts, "{what}: Enter");
                stays_in_files(&split, &what);
                split.apply(DocumentEdit::JoinParagraphs { first: place.paragraph }).unwrap_or_else(|error| panic!("{what}: Backspace {error:?}"));
                assert_eq!(content(&split), (texts.clone(), counts), "{what}: joined");

                let mut noted = fresh();
                noted.add_body_note(place, BodyNoteKind::Footnote).unwrap_or_else(|error| panic!("{what}: note {error:?}"));
                assert_eq!(content(&noted).1[1], counts[1] + 1, "{what}");
                stays_in_files(&noted, &what);

                let mut marked = fresh();
                marked.add_body_bookmark(place, "자리").unwrap_or_else(|error| panic!("{what}: bookmark {error:?}"));
                assert_eq!(content(&marked).1[3], counts[3] + 1, "{what}");
                stays_in_files(&marked, &what);

                let mut pictured = fresh();
                let address = pictured.insert_inline_png(place, PageLength(1000), PageLength(1000), PNG).unwrap_or_else(|error| panic!("{what}: picture {error:?}"));
                assert_eq!(address.anchor, place.paragraph);
                assert_eq!(content(&pictured).1[0], counts[0] + 1, "{what}");
                stays_in_files(&pictured, &what);

                let mut tabled = fresh();
                tabled.insert_table_with_width(place, 2, 2, PageLength(20_000)).unwrap_or_else(|error| panic!("{what}: table {error:?}"));
                assert_eq!(content(&tabled).1[0], counts[0] + 1, "{what}");
                stays_in_files(&tabled, &what);
            }
        }
    }
}

#[test]
fn a_click_on_the_text_beside_an_object_finds_its_place() {
    let document = source();
    let page = &document.layout(PageRange(0..1)).unwrap().pages[0];
    for (index, name) in NAMES.iter().enumerate().take(7) {
        let run = page.text.iter().find(|run| run.text.starts_with(name)).unwrap_or_else(|| panic!("{name} is drawn"));
        let middle = run.bounds.y + run.bounds.height / 2.0;
        let hit = |x: f64| document.hit_test_body(0, x, middle).unwrap();
        assert_eq!(hit(run.bounds.x + 1.0), Some(at(index, 0)), "{name}");
        assert_eq!(hit(run.bounds.x + run.bounds.width * 0.5).map(|place| place.paragraph), Some(paragraph(index)), "{name}");
    }
}

/// The caret counts a note's mark: it is after the mark, and the text after it has its own places.
#[test]
fn the_caret_goes_past_a_note_mark() {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(0), bytes: 0..0 }, replacement: "abcd" }).unwrap();
    let plain: Vec<f64> = (0..=4).map(|byte| document.caret_rect(at(0, byte)).unwrap().x).collect();
    document.add_body_note(at(0, 2), BodyNoteKind::Footnote).unwrap();
    let noted: Vec<f64> = (0..=4).map(|byte| document.caret_rect(at(0, byte)).unwrap().x).collect();
    assert_eq!(noted[..2], plain[..2]);
    let mark = noted[2] - plain[2];
    assert!(mark > 2.0, "{plain:?} {noted:?}");
    for byte in 3..=4 {
        assert!((noted[byte] - plain[byte] - mark).abs() < 1.0, "{plain:?} {noted:?}");
    }
}

/// An inline picture after the text that does not fit in what is left of its line goes to the next
/// one, as in Hangul 2024; one that fits stays.
#[test]
fn a_picture_that_does_not_fit_goes_to_the_next_line() {
    for (width, below) in [(10_000, false), (40_000, true)] {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(0), bytes: 0..0 }, replacement: "그림을 넣을 줄에 적은 글" }).unwrap();
        let end = document.paragraph_text(paragraph(0)).unwrap().len();
        document.insert_inline_png(at(0, end), PageLength(width), PageLength(3000), PNG).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(0), bytes: 0..0 }, replacement: "가" }).unwrap();
        for document in [&document, &open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap(),
            &open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap()]
        {
            let page = &document.layout(PageRange(0..1)).unwrap().pages[0];
            let text = page.text[0].bounds;
            let picture = page.drawings.objects[0].bounds;
            if below {
                assert!(picture.y >= text.y + text.height - 1.0 && (picture.x - text.x).abs() < 2.0, "{text:?} {picture:?}");
            } else {
                assert!(picture.x > text.x + 50.0 && (picture.y - text.y).abs() < 2.0, "{text:?} {picture:?}");
            }
        }
    }
}

/// Home and End find the line's ends in paragraphs with objects and in columns too.
#[test]
fn a_line_has_its_ends_beside_objects_and_in_columns() {
    let document = source();
    for (index, name) in NAMES.iter().enumerate().take(7) {
        let (line, wrapped) = document.visible_body_line_end(0, at(index, 0)).unwrap_or_else(|| panic!("{name}"));
        assert_eq!((line, wrapped), (0..document.paragraph_text(paragraph(index)).unwrap().len(), None), "{name}");
    }
    let mut document = new_document(NewDocument::default()).unwrap();
    let text = "가나다라 마바사아 ".repeat(12);
    document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(0), bytes: 0..0 }, replacement: &text }).unwrap();
    document.set_section_columns(0, 3, PageLength(2000)).unwrap();
    let (first, wrapped) = document.visible_body_line_end(0, at(0, 3)).unwrap();
    assert!(first.start == 0 && first.end > 10 && first.end < text.len(), "{first:?}");
    let start = document.caret_rect(at(0, 0)).unwrap();
    let end = wrapped.unwrap();
    assert!((end.y - start.y).abs() < 1.0 && end.x > start.x + 60.0, "{start:?} {end:?}");
    let (second, _) = document.visible_body_line_end(0, at(0, first.end + 3)).unwrap();
    assert_eq!(second.start, first.end);
}

/// A note's editing screen begins with the note's number: its space stays one space in both
/// formats, however often the screen is saved.
#[test]
fn a_note_s_screen_keeps_one_space_for_the_number() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(0), bytes: 0..0 }, replacement: "abcd" }).unwrap();
        let mut document = open_document(&document.encode(format).unwrap()).unwrap();
        let note = document.add_body_note(at(0, 2), BodyNoteKind::Footnote).unwrap();
        let place = ControlPlace { paragraph: CommentParagraph::Body(paragraph(0)), control: note.control };
        let mut screen = open_document(&document.note_screen(&place, 0, None).unwrap().document).unwrap();
        assert_eq!(screen.paragraph_text(paragraph(0)).unwrap(), "  ", "{format:?}");
        screen.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(0), bytes: 2..2 }, replacement: "X" }).unwrap();
        for _ in 0..2 {
            screen = open_document(&screen.encode(format).unwrap()).unwrap();
            assert_eq!(screen.paragraph_text(paragraph(0)).unwrap(), "  X", "{format:?}");
        }
    }
}

/// 쪽·단·다단 나누기 divide a paragraph that holds objects like Enter does; the object stays on its
/// side, and the document's end is found in such a paragraph.
#[test]
fn breaks_divide_a_paragraph_beside_its_objects() {
    let source = source();
    for (index, name) in NAMES.iter().enumerate().take(7) {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = source.encode(format).unwrap();
            for (byte, kind) in [(0, 0), (3, 0), (name.len(), 0), (3, 1), (name.len(), 2)] {
                let mut document = open_document(&bytes).unwrap();
                let here = at(index, byte);
                let label = format!("{name} {format:?} {byte} {kind}");
                let edit = match kind {
                    0 => { assert!(document.can_insert_page_break(here), "{label}"); document.insert_page_break(here) }
                    1 => { assert!(document.can_insert_column_break(here), "{label}"); document.insert_column_break(here) }
                    _ => { assert!(document.can_insert_multi_column_break(here), "{label}"); document.insert_multi_column_break(here, 2, PageLength(1000)) }
                }.unwrap_or_else(|error| panic!("{label}: {error:?}"));
                assert_eq!(edit.insertion_end, Some(at(index + 1, 0)), "{label}");
                let again = open_document(&document.encode(format).unwrap()).unwrap();
                for document in [&document, &again] {
                    assert_eq!(document.paragraph_text(paragraph(index)).unwrap(), &name[..byte], "{label}");
                    assert_eq!(document.paragraph_text(paragraph(index + 1)).unwrap(), &name[byte..], "{label}");
                    let page = |index| document.caret_rect(at(index, 0)).unwrap().page_index;
                    // New columns on a page with a 각주 (the third paragraph has one) start on the next page, as in Hangul 2024.
                    let next = kind != 2 || index >= 2;
                    assert_eq!(page(index + 1), page(index) + u32::from(next), "{label}");
                }
            }
        }
    }
    let mut document = new_document(NewDocument::default()).unwrap();
    document.insert_equation_in(&CommentParagraph::Body(paragraph(0)), 0, "a").unwrap();
    assert_eq!((document.body_document_edge(false), document.body_document_edge(true)), (Some(at(0, 0)), Some(at(0, 0))));
}

/// Ctrl+Home and Ctrl+End go to the first and last body line in view beside objects and a table.
#[test]
fn the_lines_in_view_are_found_beside_objects() {
    let mut document = source();
    let end = NAMES[7].len();
    document.insert_table_with_width(at(7, end), 2, 2, PageLength(20000)).unwrap();
    let whole = Rect { x: 0.0, y: 0.0, width: 900.0, height: 1200.0 };
    let (first, ..) = document.viewport_body_line(0, whole, false).unwrap();
    assert_eq!(first, at(0, 0));
    let (last, ..) = document.viewport_body_line(0, whole, true).unwrap();
    assert!(last.paragraph.paragraph >= 7, "{last:?}");
    // Below the middle of the first line only the second one is whole.
    let second = document.caret_rect(at(1, 0)).unwrap();
    let cut = Rect { y: second.y - 6.0, height: 40.0, ..whole };
    let (line, start, _) = document.viewport_body_line(0, cut, true).unwrap();
    assert_eq!((line, start), (at(1, NAMES[1].len()), 0));
}
