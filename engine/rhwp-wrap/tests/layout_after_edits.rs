//! What an edit does to the page around it: objects stay where Hangul 2024 puts them, and nothing
//! is lost or sent to another page (12-20, compared with Hangul's own page images).
use rhwp_wrap::*;

const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222,
    0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn body(paragraph: usize) -> BodyParagraph {
    BodyParagraph { section: 0, paragraph }
}

fn at(paragraph: usize, byte: usize) -> TextPosition {
    TextPosition { paragraph: body(paragraph), byte }
}

fn written(lines: &[&str]) -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    for (index, line) in lines.iter().enumerate() {
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(index), bytes: 0..0 }, replacement: line }).unwrap();
        if index + 1 < lines.len() {
            document.apply(DocumentEdit::SplitParagraph { at: at(index, line.len()) }).unwrap();
        }
    }
    document
}

fn reopened(document: &Document, format: DocumentFormat) -> Document {
    open_document(&document.encode(format).unwrap()).unwrap()
}

fn page(document: &Document, index: u32) -> Page {
    document.layout(PageRange(index..index + 1)).unwrap().pages.remove(0)
}

/// The top left corner of the run that starts with `text`, and its page.
fn place(document: &Document, text: &str) -> (u32, f64, f64) {
    let pages = document.layout(PageRange(0..1)).unwrap().total_pages;
    (0..pages).find_map(|index| page(document, index).text.iter().find(|run| run.text.starts_with(text)).map(|run| (index, run.bounds.x, run.bounds.y)))
        .unwrap_or_else(|| panic!("{text} is not drawn"))
}

fn text_art(text: &str) -> DrawnContent {
    DrawnContent::TextArt(Box::new(TextArtLook {
        text: text.into(), font: "함초롬돋움".into(), bold: false, italic: false, shape: 42, align: 0, line_spacing: 120, char_spacing: 100,
        fill: chart_spec::Paint::Solid([0, 0, 200]), line: chart_spec::Stroke { paint: chart_spec::Paint::None, ..Default::default() }, shadow: 0, shadow_color: [0, 0, 0], shadow_offset: (0, 0),
    }))
}

/// A 자리 차지 picture stands above its paragraph's line. It stays there when the file is opened
/// and any paragraph typed in.
#[test]
fn typing_leaves_a_picture_above_its_line() {
    let mut document = written(&["앞 문단", "그림 문단", "뒤 문단"]);
    let picture = document.insert_inline_png(at(1, "그림 문단".len()), PageLength(9000), PageLength(7500), PNG).unwrap();
    let object = BodyObjectAddress { anchor: picture.anchor, control: picture.control };
    let mut look = document.object_look(object).unwrap();
    (look.treat_as_char, look.wrap) = (false, 1);
    document.set_object_looks(&[(object, look)]).unwrap();
    let check = |document: &Document, label: &str| {
        let bounds = page(document, 0).pictures[0].bounds;
        let (line, next) = (place(document, "그림").2, place(document, "뒤 ").2);
        assert!((line - (bounds.y + bounds.height)).abs() < 2.0, "{label}: the line at {line} under {bounds:?}");
        assert!((next - line - 21.3).abs() < 1.5, "{label}: the next line at {next} after {line}");
    };
    check(&document, "changed");
    for format in FORMATS {
        for typed in 0..3 {
            let mut again = reopened(&document, format);
            again.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(typed), bytes: 0..0 }, replacement: "가" }).unwrap();
            again.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(typed), bytes: 0.."가".len() }, replacement: "" }).unwrap();
            check(&again, &format!("{format:?} typed in {typed}"));
        }
    }
}

/// 왼쪽 단 좁게: the lines are laid out for the new width, and a picture wider than what is left
/// of its line goes to the next one with nothing lost.
#[test]
fn uneven_columns_keep_every_paragraph() {
    let lines = ["하나", "그림", "셋", "넷", "다섯"];
    let mut document = written(&lines);
    document.insert_inline_png(at(1, "그림".len()), PageLength(12_000), PageLength(7500), PNG).unwrap();
    document.set_section_columns(0, 2, PageLength(2268)).unwrap();
    let body_width = 42_520;
    let narrow = (body_width - 2268) / 3;
    document.set_section_column_widths(0, &[(PageLength(narrow), PageLength(2268)), (PageLength(body_width - 2268 - narrow), PageLength(0))]).unwrap();
    for document in [&document, &reopened(&document, DocumentFormat::Hwp), &reopened(&document, DocumentFormat::Hwpx)] {
        let mut above = 0.0;
        for line in lines {
            let (page, _, y) = place(document, line);
            assert!(page == 0 && y > above, "{line} at {y} after {above}");
            above = y;
        }
    }
}

/// New 글맵시 stands at the left, 어울림: the paragraphs beside it give way, and one that takes
/// more lines there does not send the next one to another page.
#[test]
fn paragraphs_give_way_to_new_text_art() {
    for (width, lines) in [(12_000, 1), (36_000, 3)] {
        let mut document = written(&["첫째", "둘째 문단에 적은 조금 긴 글", "셋째", "넷째"]);
        document.insert_drawn_content(&CommentParagraph::Body(body(0)), 0, &text_art("글맵시"), PageLength(width), PageLength(15_000)).unwrap();
        for document in [&document, &reopened(&document, DocumentFormat::Hwp), &reopened(&document, DocumentFormat::Hwpx)] {
            let right = 113.4 + f64::from(width) / 75.0;
            let (second, third) = (place(document, "둘째"), place(document, "셋째"));
            for (page, x, _) in [place(document, "첫째"), second, third, place(document, "넷째")] {
                assert!(page == 0 && x > right - 1.0, "{width}: {x} on page {page}");
            }
            assert!(third.2 - second.2 > 21.0 * f64::from(lines), "{width}: {second:?} {third:?}");
        }
    }
}

/// Hangul draws 글맵시 in a square of 14173 and stretches it with the object's matrix.
#[test]
fn text_art_is_stored_in_hanguls_square() {
    let mut document = written(&["글"]);
    document.insert_drawn_content(&CommentParagraph::Body(body(0)), 0, &text_art("글맵시"), PageLength(12_756), PageLength(4252)).unwrap();
    let bytes = document.encode(DocumentFormat::Hwp).unwrap();
    let again = open_document(&bytes).unwrap();
    let hwpx = again.encode(DocumentFormat::Hwpx).unwrap();
    for document in [&document, &again, &open_document(&hwpx).unwrap()] {
        let path = ObjectPath { section: 0, paragraph: 0, steps: Vec::new(), control: 2 };
        assert_eq!(document.drawn_content(&path), Some(text_art("글맵시")));
        let shapes = page(document, 0).simple_shapes.len();
        assert!(shapes > 0, "the letters are drawn");
    }
}

/// 미주 does not share a page with 각주: it starts on the next one, without its separator.
#[test]
fn endnotes_start_a_page_after_footnotes() {
    let mut document = written(&["본문"]);
    document.add_body_note(at(0, "본문".len()), BodyNoteKind::Endnote).unwrap();
    assert_eq!(document.layout(PageRange(0..1)).unwrap().total_pages, 1);
    document.add_body_note(at(0, "본".len()), BodyNoteKind::Footnote).unwrap();
    for document in [&document, &reopened(&document, DocumentFormat::Hwp), &reopened(&document, DocumentFormat::Hwpx)] {
        assert_eq!(document.layout(PageRange(0..1)).unwrap().total_pages, 2);
        assert!(page(document, 1).rules.is_empty(), "no separator at the top of the page");
    }
}

/// Several form objects before the text leave no marks of their places in it.
#[test]
fn form_objects_leave_no_letters() {
    let mut document = written(&["첫째 문단"]);
    for kind in [0, 1, 5] {
        document.apply(DocumentEdit::InsertFormObject { at: at(0, 0), kind }).unwrap();
    }
    for document in [&document, &reopened(&document, DocumentFormat::Hwp), &reopened(&document, DocumentFormat::Hwpx)] {
        let shown: String = page(document, 0).text.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(shown, "첫째 문단");
    }
}

/// A table that runs into 글맵시 above it goes below it, and the paragraph after it below the
/// table at the full width, as Hangul stores them (an object of 5000 in the first paragraph: the
/// table from 5000, the next paragraph after it).
#[test]
fn a_table_goes_below_the_object_beside_it() {
    let mut document = written(&["첫째", "", "뒤 문단", "끝 문단"]);
    document.insert_table_with_width(at(1, 0), 2, 2, PageLength(18_000)).unwrap();
    let last = |document: &Document| place(document, "끝").2 - place(document, "뒤").2;
    document.insert_drawn_content(&CommentParagraph::Body(body(0)), 0, &text_art("글맵시"), PageLength(12_000), PageLength(15_000)).unwrap();
    for (label, document) in [("changed", &document), ("hwp", &reopened(&document, DocumentFormat::Hwp)), ("hwpx", &reopened(&document, DocumentFormat::Hwpx))] {
        let page = page(document, 0);
        let bottom = 132.3 + 200.0;
        let table = page.table_cells.iter().map(|cell| cell.bounds).reduce(|a, b| if a.y < b.y { a } else { b }).unwrap();
        assert!(table.y > bottom - 0.5 && table.y < bottom + 5.0, "the table at {table:?}");
        let next = place(document, "뒤");
        assert!(next.1 < 114.0 && next.2 > table.y + 33.5 && next.2 < table.y + 70.0, "{label}: {next:?} after the table at {table:?}");
        assert!((last(document) - 21.3).abs() < 1.0);
    }
}
