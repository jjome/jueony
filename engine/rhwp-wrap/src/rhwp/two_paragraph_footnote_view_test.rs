use ::rhwp::model::control::{AutoNumberType, Control};

use super::{TWO_PARAGRAPH_FOOTNOTE_MAX_UTF16, direct_footnote_on_page, rendered_root_footnote_paragraphs, supports_body_caret};
use super::super::header_footer_view::plain_style;
use crate::{
    BodyNoteAddress, BodyNoteError, BodyNoteKind, BodyParagraph, Document, DocumentFormat, NewDocument, PageRange,
    TextPosition, new_document, open_document,
};

const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const FIRST: &str = "가🙂다";
const NOTE_FIRST: &str = "  가🙂다";
const SECOND: &str = "라😀끝";

fn note_seed() -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    let core = &mut document.inner.core;
    core.insert_text_native(0, 0, 0, "본문 표시 위치").unwrap();
    core.insert_footnote_native(0, 0, 2).unwrap();
    let [address] = document.body_notes(BODY).unwrap().try_into().unwrap();

    let core = &mut document.inner.core;
    core.insert_text_in_footnote_native(0, 0, address.control, 0, 2, FIRST).unwrap();
    let Control::Footnote(note) = &core.document().sections[0].paragraphs[0].controls[address.control] else {
        panic!("expected a root footnote");
    };
    let [first] = note.paragraphs.as_slice() else { panic!("expected the unsplit note") };
    assert_eq!(first.text, NOTE_FIRST);
    assert!(matches!(first.controls.as_slice(), [Control::AutoNumber(number)] if number.number_type == AutoNumberType::Footnote));
    assert_eq!(first.control_text_positions(), [0]);
    // Text insertion uses its scalar offset. The split axis also counts the
    // verified single movable AutoNumber slot before the first text scalar.
    let logical_end = first.text.chars().count() + 1;
    core.split_paragraph_in_footnote_native(0, 0, address.control, 0, logical_end, None).unwrap();
    core.insert_text_in_footnote_native(0, 0, address.control, 1, 0, SECOND).unwrap();
    let [first, second] = document.body_notes(BODY).unwrap().try_into().unwrap();
    assert_eq!(document.body_note_text(first), Ok(NOTE_FIRST));
    assert_eq!(document.body_note_text(second), Ok(SECOND));
    document
}

#[test]
fn g099_rendered_root_two_paragraph_footnote_in_hwp() {
    exercise_rendered_note(DocumentFormat::Hwp);
}

#[test]
fn g099_rendered_root_two_paragraph_footnote_in_hwpx() {
    exercise_rendered_note(DocumentFormat::Hwpx);
}

fn exercise_rendered_note(format: DocumentFormat) {
    let input = note_seed().encode(format).unwrap();
    let document = open_document(&input).unwrap();
    let before = document.encode(format).unwrap();
    let page = document.inner.layout(PageRange(0..1)).unwrap();
    let [first, second] = document.body_notes(BODY).unwrap().try_into().unwrap();
    let core = &document.inner.core;
    let model = core.document();
    assert_eq!(direct_footnote_on_page(core, 0), Ok(first));
    let host = &model.sections[0].paragraphs[0];
    let Control::Footnote(note) = &host.controls[first.control] else { panic!("saved root note") };
    let [one, two] = note.paragraphs.as_slice() else { panic!("saved note paragraph count") };
    assert_eq!([document.body_note_text(first).unwrap(), document.body_note_text(second).unwrap()], [NOTE_FIRST, SECOND]);
    let [Control::AutoNumber(number)] = one.controls.as_slice() else { panic!("saved automatic note number") };
    assert_eq!(one.control_text_positions(), [0]);
    assert_eq!((number.number_type, number.format, number.superscript), (AutoNumberType::Footnote, 0, false));
    assert_eq!((note.number, number.prefix_char, number.suffix_char), (1, '\0', ')'));
    let after_slot = one.text.strip_prefix(' ').expect("verified automatic-number slot");
    let expected = [format!("{}{}{after_slot}", note.number, number.suffix_char), two.text.clone()];
    assert_eq!(rendered_root_footnote_paragraphs(core, 0, BODY.section), Some(expected), "exact saved text with the rendered number");

    assert_eq!(document.two_paragraph_footnote_view(0, first), Ok(Some(format!("{NOTE_FIRST}\r\n{SECOND}"))));
    assert_eq!(document.body_note_return_position(first), Ok(TextPosition { paragraph: BODY, byte: "본문".len() }));
    assert!(plain_style(one, &model.doc_info).is_some());
    assert!(plain_style(two, &model.doc_info).is_some());
    assert!(document.body_note_view_text(first).is_err(), "existing one-paragraph view guard");
    let unsupported = Err(BodyNoteError::UnsupportedContent);
    assert_eq!(document.two_paragraph_footnote_view(1, first), unsupported);
    assert_eq!(document.two_paragraph_footnote_view(0, second), unsupported);
    assert_eq!(document.two_paragraph_footnote_view(0, BodyNoteAddress { kind: BodyNoteKind::Endnote, ..first }), unsupported);
    assert_eq!(document.two_paragraph_footnote_view(0, BodyNoteAddress { control: usize::MAX, ..first }), Err(BodyNoteError::NoteNotFound));
    assert_eq!(document.inner.layout(PageRange(0..1)).unwrap(), page);
    assert_eq!(document.encode(format).unwrap(), before);
    export_windows_fixtures(format, &input);
}

#[test]
fn g099_two_paragraph_footnote_rejects_extra_opaque_oversized_and_combined_host() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let input = note_seed().encode(format).unwrap();
        for mutation in [0, 1, 2] {
            let mut document = open_document(&input).unwrap();
            let [first, _] = document.body_notes(BODY).unwrap().try_into().unwrap();
            assert!(document.two_paragraph_footnote_view(0, first).unwrap().is_some(), "{format:?}: before mutation {mutation}");
            let core = &mut document.inner.core;
            let Control::Footnote(note) = &mut core.document_mut().sections[0].paragraphs[0].controls[first.control] else {
                panic!("fixture root note");
            };
            match mutation {
                0 => note.paragraphs.push(note.paragraphs[1].clone()),
                1 => {
                    note.paragraphs[1].raw_header_extra.resize(12, 0);
                    note.paragraphs[1].raw_header_extra[10] = 1;
                }
                2 => {
                    note.paragraphs[1].insert_text_at(0, &"x".repeat(TWO_PARAGRAPH_FOOTNOTE_MAX_UTF16));
                }
                _ => unreachable!(),
            }
            let model = core.document();
            let Control::Footnote(note) = &model.sections[0].paragraphs[0].controls[first.control] else {
                panic!("mutated fixture root note");
            };
            match mutation {
                0 => assert_eq!(note.paragraphs.len(), 3),
                1 => assert!(plain_style(&note.paragraphs[1], &model.doc_info).is_none()),
                2 => {
                    assert!(note.paragraphs[1].text.encode_utf16().count() > TWO_PARAGRAPH_FOOTNOTE_MAX_UTF16);
                    assert!(plain_style(&note.paragraphs[1], &model.doc_info).is_some());
                }
                _ => unreachable!(),
            }
            assert_eq!(direct_footnote_on_page(core, 0), Ok(first));
            assert_eq!(document.two_paragraph_footnote_view(0, first), Err(BodyNoteError::UnsupportedContent), "{format:?}: mutation {mutation}");
        }

        let mut combined = open_document(&input).unwrap();
        let [first, _] = combined.body_notes(BODY).unwrap().try_into().unwrap();
        assert!(combined.two_paragraph_footnote_view(0, first).unwrap().is_some());
        combined.inner.core.create_header_footer_native(0, true, 0).unwrap();
        combined.inner.core.create_header_footer_native(0, false, 0).unwrap();
        let [first, _] = combined.body_notes(BODY).unwrap().try_into().unwrap();
        let core = &combined.inner.core;
        let host = &core.document().sections[0].paragraphs[0];
        assert_eq!(direct_footnote_on_page(core, 0), Ok(first));
        assert!(host.controls.iter().any(|control| matches!(control, Control::Header(_))));
        assert!(host.controls.iter().any(|control| matches!(control, Control::Footer(_))));
        assert!(!supports_body_caret(host));
        assert_eq!(combined.two_paragraph_footnote_view(0, first), Err(BodyNoteError::UnsupportedContent));
    }
}
fn export_windows_fixtures(format: DocumentFormat, two: &[u8]) {
    use std::io::Write;

    let Some(directory) = std::env::var_os("JUEONY_G099_EXPORT_TWO_PARAGRAPH_FOOTNOTES") else { return };
    let directory = std::path::PathBuf::from(directory);
    assert!(directory.is_absolute() && directory.is_dir());
    let ext = match format { DocumentFormat::Hwp => "hwp", DocumentFormat::Hwpx => "hwpx" };
    let mut three = note_seed();
    let [_, second] = three.body_notes(BODY).unwrap().try_into().unwrap();
    let core = &mut three.inner.core;
    core.split_paragraph_in_footnote_native(0, 0, second.control, 1, SECOND.chars().count(), None).unwrap();
    core.insert_text_in_footnote_native(0, 0, second.control, 2, 0, "지원 범위 밖").unwrap();
    let three = three.encode(format).unwrap();
    let reopened = open_document(&three).unwrap();
    let [first, _, _] = reopened.body_notes(BODY).unwrap().try_into().unwrap();
    assert_eq!(reopened.body_note_text(first), Ok(NOTE_FIRST));
    assert_eq!(reopened.two_paragraph_footnote_view(0, first), Err(BodyNoteError::UnsupportedContent));
    for (tag, bytes) in [("two", two), ("three", three.as_slice())] {
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true)
            .open(directory.join(format!("root-{tag}-paragraph-note.{ext}"))).unwrap();
        file.write_all(bytes).unwrap();
        file.sync_all().unwrap();
    }
}
