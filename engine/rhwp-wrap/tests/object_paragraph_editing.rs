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

fn plain(bytes: &[u8]) -> Document {
    let mut document = open_document(bytes).unwrap();
    document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(8), bytes: 0..0 }, replacement: "글" }).unwrap();
    document
}

/// 글자 모양, 문단 모양 and lists apply to a paragraph that holds objects, and the objects stay.
#[test]
fn looks_apply_to_a_paragraph_beside_its_objects() {
    type Change = fn(&mut Document, BodyParagraph, TextRange) -> Result<(), EditDocumentError>;
    let changes: [(&str, Change); 14] = [
        ("align", |d, p, _| d.set_body_paragraph_alignment(p, ParagraphAlignment::Center).map(drop)),
        ("spacing", |d, p, _| d.set_body_percent_line_spacing(p, 200).map(drop)),
        ("geometry", |d, p, _| { let mut g = d.body_paragraph_geometry(p)?; g.margin_left = 2000; d.set_body_paragraph_geometry(p, g).map(drop) }),
        ("breaking", |d, p, _| { let b = d.body_paragraph_breaking(p)?; d.set_body_paragraph_breaking(p, b).map(drop) }),
        ("options", |d, p, _| { let o = d.body_paragraph_options(p)?; d.set_body_paragraph_options(p, o).map(drop) }),
        ("style", |d, p, _| d.set_body_paragraph_style(p, 1).map(drop)),
        ("outline", |d, p, _| d.set_body_paragraph_outline(p, Some(1)).map(drop)),
        ("bullet", |d, p, _| {
            let character = d.new_basic_bullet_characters(p)?[0];
            d.create_basic_bullet(p, character).map(drop)
        }),
        ("numbering", |d, p, _| d.create_basic_numbering(p, BasicNumbering { pattern: BasicNumberingPattern::Decimal, level: 0, start: 1 }).map(drop)),
        ("size", |d, _, r| d.set_body_font_size(r, 1500).map(drop)),
        ("underline", |d, _, r| d.set_body_underline(r, true).map(drop)),
        ("colour", |d, _, r| d.set_body_text_color(r, [255, 0, 0]).map(drop)),
        ("metrics", |d, p, r| {
            let mut metrics = d.body_character_metrics_at(TextPosition { paragraph: p, byte: 0 }).map_err(|_| EditDocumentError::InvalidRange)?;
            metrics.ratios = [80; 7];
            d.set_body_character_metrics(r, metrics).map(drop)
        }),
        ("bold", |d, p, r| d.clip_format(&ClipSpot { anchor: p, path: Vec::new(), byte: r.bytes.start }, &ClipSpot { anchor: p, path: Vec::new(), byte: r.bytes.end },
            &SpanFormat { bold: Some(true), ..Default::default() }).map(drop)),
    ];
    let source = source();
    let mut refused = Vec::new();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = source.encode(format).unwrap();
        for (index, name) in NAMES.iter().enumerate().take(7) {
            for (label, change) in changes {
                let mut document = open_document(&bytes).unwrap();
                let range = TextRange { paragraph: paragraph(index), bytes: 0..name.len() };
                if let Err(error) = change(&mut document, paragraph(index), range) {
                    // Refused for a plain paragraph of this document too: nothing of the objects.
                    if change(&mut plain(&bytes), paragraph(8), TextRange { paragraph: paragraph(8), bytes: 0..3 }) == Err(error) {
                        continue;
                    }
                    refused.push(format!("{format:?} {name} {label} {error:?}"));
                    continue;
                }
                let again = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(again.paragraph_text(paragraph(index)).unwrap(), *name, "{format:?} {label}");
                assert_eq!(again.pictures_in_paragraph(paragraph(index)).unwrap().len(), usize::from(index == 0), "{format:?} {name} {label}");
            }
        }
    }
    assert!(refused.is_empty(), "{refused:#?}");
}

/// Notes pasted in before others are numbered with them, in the body and in a cell.
#[test]
fn pasted_notes_are_numbered_again() {
    let mut piece = new_document(NewDocument::default()).unwrap();
    piece.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(0), bytes: 0..0 }, replacement: "a" }).unwrap();
    piece.add_body_note(at(0, 1), BodyNoteKind::Footnote).unwrap();
    let piece = piece.encode(DocumentFormat::Hwp).unwrap();
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(0), bytes: 0..0 }, replacement: "bc" }).unwrap();
    document.add_body_note(at(0, 2), BodyNoteKind::Footnote).unwrap();
    let spot = ClipSpot { anchor: paragraph(0), path: Vec::new(), byte: 0 };
    document.clip_paste(ClipContent::Document(&piece), &ClipPlace::Text { start: spot.clone(), end: spot }).unwrap();
    let marks: String = document.layout(PageRange(0..1)).unwrap().pages[0].text.iter().map(|run| run.text.as_str()).collect();
    assert!(marks.contains("1)") && marks.contains("2)"), "{marks}");
}

/// A word put in place of one beside an object leaves the object where it stood: a note's number
/// stays after the word, and a memo stays over it.
#[test]
fn a_word_replaced_beside_an_object_keeps_its_place() {
    let origin = source();
    let (texts, counts) = content(&origin);
    let mut refused = Vec::new();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = origin.encode(format).unwrap();
        for index in 0..7 {
            let length = texts[index].len();
            let letter = texts[index].chars().next().unwrap().len_utf8();
            for (range, new) in [(0..length, "새로운 말"), (0..length, "새"), (0..letter, "처음"), (letter..length, "나중")] {
                let what = format!("{format:?} {} {range:?} {new}", NAMES[index]);
                let mut document = open_document(&bytes).unwrap();
                let edit = DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(index), bytes: range.clone() }, replacement: new };
                if let Err(error) = document.apply(edit) {
                    refused.push(format!("{what}: {error:?}"));
                    assert_eq!(content(&document).0, texts, "{what}");
                    continue;
                }
                let mut text = texts[index].clone();
                text.replace_range(range, new);
                let (now, kept) = content(&document);
                assert_eq!((&now[index], kept), (&text, counts), "{what}");
                stays_in_files(&document, &what);
                if matches!(index, 2 | 3) {
                    let page = &document.layout(PageRange(0..1)).unwrap().pages[0];
                    let y = document.caret_rect(at(index, 0)).unwrap().y;
                    let mark = page.note_marks.iter().find(|mark| (mark.bounds.y - y).abs() < 10.0).unwrap_or_else(|| panic!("{what}: no mark"));
                    let words = page.text.iter().filter(|run| (run.bounds.y - y).abs() < 10.0).map(|run| run.bounds.x + run.bounds.width).fold(0.0, f64::max);
                    assert!(mark.bounds.x + 1.0 >= words, "{what}: the number at {} stands before the text's end {words}", mark.bounds.x);
                }
            }
        }
    }
    // Only one letter next to a field's edge is left alone: which side new text is on is not known.
    assert!(refused.iter().all(|line| (line.contains("메모") || line.contains("누름")) && line.contains("Unsupported")), "{refused:#?}");
}

/// A 누름틀 is filled by typing where its prompt stands, letter after letter, and changed inside;
/// what is typed at its end later goes after it.
#[test]
fn typing_at_a_prompt_fills_the_field() {
    for with_picture in [false, true] {
        let mut document = new_document(NewDocument::default()).unwrap();
        let typed = |document: &mut Document, from: usize, to: usize, text: &str| document
            .apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(0), bytes: from..to }, replacement: text })
            .unwrap_or_else(|error| panic!("{with_picture} {from}..{to} {text}: {error:?}"));
        typed(&mut document, 0, 0, "ab");
        document.apply(DocumentEdit::InsertInputField { at: at(0, 2), guide: "이름" }).unwrap();
        if with_picture {
            document.insert_inline_png(at(0, 1), PageLength(3000), PageLength(3000), PNG).unwrap();
        }
        let value = |document: &Document| document.body_fields().unwrap()[0].value.clone();
        typed(&mut document, 2, 2, "가");
        typed(&mut document, 5, 5, "다");
        assert_eq!(value(&document), "가다");
        typed(&mut document, 5, 5, "나");
        assert_eq!(value(&document), "가나다");
        typed(&mut document, 8, 11, "");
        assert_eq!(value(&document), "가나");
        typed(&mut document, 8, 8, "라");
        assert_eq!(value(&document), "가나라");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let again = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!((value(&again).as_str(), again.paragraph_text(paragraph(0)).unwrap()), ("가나라", "ab가나라"), "{format:?}");
        }
        // Coming back from elsewhere, the end is outside.
        typed(&mut document, 0, 0, "x");
        typed(&mut document, 12, 12, "!");
        assert_eq!((value(&document).as_str(), document.paragraph_text(paragraph(0)).unwrap()), ("가나라", "xab가나라!"));
        // Emptied, it shows its prompt again and takes text.
        typed(&mut document, 3, 12, "");
        assert_eq!(document.empty_field_guides().len(), 1);
        typed(&mut document, 3, 3, "마");
        assert_eq!((value(&document).as_str(), document.paragraph_text(paragraph(0)).unwrap()), ("마", "xab마!"));
    }
}

/// The same in a table's cell, whose empty 누름틀 is listed with its prompt.
#[test]
fn typing_at_a_prompt_in_a_cell_fills_the_field() {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::InsertTable { at: at(0, 0), rows: 1, columns: 2 }).unwrap();
    let table = document.layout(PageRange(0..1)).unwrap().pages[0].table_cells[0].table;
    let cell = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
    let typed = |document: &mut Document, from: usize, to: usize, text: &str| document
        .replace_cell_text(CellTextRange { paragraph: cell, bytes: from..to }, text).unwrap_or_else(|error| panic!("{from}..{to} {text}: {error:?}"));
    typed(&mut document, 0, 0, "ab");
    let place = document.format_places(&FormatTarget::Cell(CellConversionSpan::Text(CellTextRange { paragraph: cell, bytes: 2..2 }))).unwrap()[0].0.clone();
    document.insert_in_story(&place, 2, StoryObject::InputField { guide: "이름" }).unwrap();
    assert_eq!(document.empty_cell_field_guides(), vec![(CellTextPosition { paragraph: cell, byte: 2 }, "이름".to_owned())]);
    // A click on the prompt goes into the field.
    let caret = document.cell_caret_rect(CellTextPosition { paragraph: cell, byte: 2 }).unwrap();
    let hit = document.hit_test_cell(0, caret.x + 8.0, caret.y + caret.height / 2.0).unwrap();
    assert_eq!(hit, Some(CellTextPosition { paragraph: cell, byte: 2 }));
    typed(&mut document, 2, 2, "가");
    assert!(document.empty_cell_field_guides().is_empty());
    document.type_into_cell_field(CellTextPosition { paragraph: cell, byte: 5 }, false, "나").unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let again = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(again.cell_paragraph_text(cell).unwrap(), "ab가나", "{format:?}");
        assert_eq!(again.cell_fields(cell).unwrap()[0].bytes, 2..8, "{format:?}");
    }
    // Emptied it shows its prompt again, and the text beside it is still typed in.
    typed(&mut document, 2, 8, "");
    assert_eq!(document.empty_cell_field_guides().len(), 1);
    typed(&mut document, 1, 1, "c");
    assert_eq!(document.empty_cell_field_guides()[0].0.byte, 3);
    document.cell_caret_rect(CellTextPosition { paragraph: cell, byte: 3 }).unwrap();
    typed(&mut document, 3, 3, "다");
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let again = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!((again.cell_paragraph_text(cell).unwrap(), again.cell_fields(cell).unwrap()[0].bytes.clone()), ("acb다", 3..6), "{format:?}");
    }
}
