use ::rhwp::model::control::{AutoNumberType, Control};

use super::{FOOTNOTE_VIEW_MAX_UTF16, direct_footnote_on_page, page_root_footnote_owner, paired_footnote_paint_matches_model, rendered_root_footnote_paragraphs, root_footnote_paint_matches_model, sole_footnote_on_page, supports_body_caret};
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
                    note.paragraphs[1].insert_text_at(0, &"x".repeat(FOOTNOTE_VIEW_MAX_UTF16));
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
                    assert!(note.paragraphs[1].text.encode_utf16().count() > FOOTNOTE_VIEW_MAX_UTF16);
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

#[test]
#[ignore = "requires the sealed three-paragraph HWP fixture from B132"]
fn g099_sealed_three_paragraph_root_footnote_hwp() {
    exercise_sealed_three_paragraph_note(
        DocumentFormat::Hwp,
        "root-three-paragraph-note.hwp",
        "28ed2cfebb643492a7cf551018262d95faf2d879557677b475ed6f71674edfec",
    );
}

#[test]
#[ignore = "requires the sealed three-paragraph HWPX fixture from B132"]
fn g099_sealed_three_paragraph_root_footnote_hwpx() {
    exercise_sealed_three_paragraph_note(
        DocumentFormat::Hwpx,
        "root-three-paragraph-note.hwpx",
        "a0277f516995c75ec9df3feeeec5f97dadeef3dace048cf75f079a839089f5e9",
    );
}

fn exercise_sealed_three_paragraph_note(format: DocumentFormat, name: &str, digest: &str) {
    use sha2::{Digest, Sha256};

    let fixtures = std::path::PathBuf::from(
        std::env::var_os("JUEONY_G099_THREE_PARAGRAPH_FOOTNOTE_FIXTURES")
            .expect("disposable B132 fixture directory"),
    );
    assert!(fixtures.is_absolute());
    let path = fixtures.join(name);
    let input = std::fs::read(&path).unwrap();
    let sha256 = Sha256::digest(&input).iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    assert_eq!(sha256, digest);
    let document = open_document(&input).unwrap();
    let before = document.encode(format).unwrap();
    let layout = document.inner.layout(PageRange(0..1)).unwrap();
    let addresses = document.body_notes(BODY).unwrap();
    let [first, second, third] = addresses.as_slice() else { panic!("three saved root note paragraphs") };
    for (index, address) in addresses.iter().enumerate() {
        assert_eq!(*address, BodyNoteAddress { paragraph: index, ..*first });
    }
    let expected = [NOTE_FIRST, SECOND, "지원 범위 밖"];
    assert_eq!([*first, *second, *third].map(|address| document.body_note_text(address).unwrap()), expected);
    assert_eq!(document.two_paragraph_footnote_view(0, *first), Err(BodyNoteError::UnsupportedContent));
    assert!(document.body_note_view_text(*first).is_err());

    let text = document.three_paragraph_footnote_view(0, *first).expect("exact source-to-render scalar coverage");
    assert_eq!(text, "  가🙂다\r\n라😀끝\r\n지원 범위 밖");
    let mut split = text.split("\r\n");
    let source = [split.next().unwrap(), split.next().unwrap(), split.next().unwrap()];
    assert!(split.next().is_none());
    assert_eq!(source, expected);
    let tree = document.inner.core.build_page_render_tree(0).unwrap();

    // Equal scalar counts are insufficient evidence. Keep the original paint
    // tree while changing one model scalar without changing UTF-8/UTF-16 length.
    let wrong = [source[0], source[1], "주원 범위 밖"];
    assert_eq!(wrong[2].len(), source[2].len());
    assert!(root_footnote_paint_matches_model(&tree.root, source, "1)"));
    assert!(!root_footnote_paint_matches_model(&tree.root, wrong, "1)"));

    let logical_point = |units: usize| {
        let mut start = 0;
        for (index, text) in source.into_iter().enumerate() {
            let mut offset = start;
            for (byte, scalar) in text.char_indices() {
                if offset == units {
                    return Some((index, byte));
                }
                offset += scalar.len_utf16();
            }
            if offset == units {
                return Some((index, text.len()));
            }
            start = offset + 2;
        }
        None
    };
    assert_eq!((logical_point(16), logical_point(3)), (Some((2, "지원".len())), Some((0, "  가".len()))));
    assert_eq!((logical_point(6), logical_point(8)), (Some((0, NOTE_FIRST.len())), Some((1, 0))));
    assert_eq!((logical_point(12), logical_point(14)), (Some((1, SECOND.len())), Some((2, 0))));
    for invalid in [4, 7, 10, 13, 22, usize::MAX] {
        assert_eq!(logical_point(invalid), None);
    }
    let unsupported = Err(BodyNoteError::UnsupportedContent);
    assert_eq!(document.three_paragraph_footnote_view(1, *first), unsupported);
    assert_eq!(document.three_paragraph_footnote_view(0, *second), unsupported);
    assert_eq!(document.three_paragraph_footnote_view(0, BodyNoteAddress { kind: BodyNoteKind::Endnote, ..*first }), unsupported);
    assert_eq!(document.three_paragraph_footnote_view(0, BodyNoteAddress { control: usize::MAX, ..*first }), Err(BodyNoteError::NoteNotFound));

    for update in [0, 1, 2] {
        let mut disposable = open_document(&input).unwrap();
        let host = &mut disposable.inner.core.document_mut().sections[0].paragraphs[0];
        let Control::Footnote(note) = &mut host.controls[first.control] else { panic!("disposable root note") };
        match update {
            0 => note.paragraphs.push(note.paragraphs[2].clone()),
            1 => {
                note.paragraphs[2].raw_header_extra.resize(12, 0);
                note.paragraphs[2].raw_header_extra[10] = 1;
            }
            2 => {
                note.paragraphs[2].insert_text_at(0, &"x".repeat(FOOTNOTE_VIEW_MAX_UTF16));
            }
            _ => unreachable!(),
        }
        assert_eq!(direct_footnote_on_page(&disposable.inner.core, 0), Ok(*first));
        assert_eq!(disposable.three_paragraph_footnote_view(0, *first), unsupported);
    }
    assert_eq!(document.inner.layout(PageRange(0..1)).unwrap(), layout);
    assert_eq!(document.encode(format).unwrap(), before);
    assert_eq!(std::fs::read(path).unwrap(), input);
}

const THIRD: &str = "셋째 문단";
const FOURTH: &str = "마🙂지막 줄";

fn extended_note_seed(additional: &[&str]) -> Document {
    let mut seed = note_seed();
    let [_, last] = seed.body_notes(BODY).unwrap().try_into().unwrap();
    let mut previous = SECOND;
    for (index, text) in additional.iter().enumerate() {
        let old_paragraph = index + 1;
        let core = &mut seed.inner.core;
        core.split_paragraph_in_footnote_native(0, 0, last.control, old_paragraph, previous.chars().count(), None).unwrap();
        core.insert_text_in_footnote_native(0, 0, last.control, old_paragraph + 1, 0, text).unwrap();
        previous = text;
    }
    seed
}

#[test]
fn g099_four_paragraph_root_footnote_hwp() {
    exercise_four_paragraph_note(DocumentFormat::Hwp, "hwp");
}

#[test]
fn g099_four_paragraph_root_footnote_hwpx() {
    exercise_four_paragraph_note(DocumentFormat::Hwpx, "hwpx");
}

#[test]
fn g099_extended_root_footnote_in_both_formats() {
    let fifth = "다섯째🚀 문단";
    let sixth = "여섯째 문단";
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        for additional in [vec![THIRD, FOURTH, fifth], vec![THIRD, FOURTH, fifth, sixth]] {
            let bytes = extended_note_seed(&additional).encode(format).unwrap();
            let document = open_document(&bytes).unwrap();
            let before = document.encode(format).unwrap();
            let notes = document.body_notes(BODY).unwrap();
            let expected = [NOTE_FIRST, SECOND].into_iter().chain(additional).collect::<Vec<_>>().join("\r\n");
            let actual = document.extended_root_footnote_view(0, notes[0]).unwrap();
            assert_eq!(actual, expected);
            if actual.split("\r\n").count() == 5 {
                if let Some(directory) = std::env::var_os("JUEONY_G099_EXTENDED_FOOTNOTE_FIXTURES") {
                    use std::io::Write;
                    let directory = std::path::PathBuf::from(directory);
                    assert!(directory.is_absolute() && directory.is_dir());
                    let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
                    std::fs::OpenOptions::new().write(true).create_new(true)
                        .open(directory.join(format!("root-five-paragraph-note.{extension}"))).unwrap()
                        .write_all(&bytes).unwrap();
                }
            }
            for address in &notes[1..] {
                assert_eq!(document.extended_root_footnote_view(0, *address), Err(BodyNoteError::UnsupportedContent));
            }
            assert_eq!(document.extended_root_footnote_view(1, notes[0]), Err(BodyNoteError::UnsupportedContent));
            assert_eq!(document.encode(format).unwrap(), before);
        }
    }
}

/// Root footnotes of nine to sixteen plain paragraphs are read like text box
/// stories; seventeen paragraphs are refused.
#[test]
fn g099_root_footnotes_up_to_sixteen_paragraphs_in_both_formats() {
    let rows = |last: usize| (3..=last).map(|index| format!("{index}번째 문단")).collect::<Vec<_>>();
    let twelve = rows(12);
    let twelve: Vec<&str> = twelve.iter().map(String::as_str).collect();
    let seventeen = rows(17);
    let seventeen: Vec<&str> = seventeen.iter().map(String::as_str).collect();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let document = open_document(&extended_note_seed(&twelve).encode(format).unwrap()).unwrap();
        let owner = document.body_notes(BODY).unwrap()[0];
        let expected = [NOTE_FIRST, SECOND].into_iter().chain(twelve.iter().copied()).collect::<Vec<_>>().join("\r\n");
        assert_eq!(expected.split("\r\n").count(), 12);
        assert_eq!(document.extended_root_footnote_view(0, owner), Ok(expected), "{format:?}");
        let evidence = document.root_footnote_format_evidence(owner).unwrap();
        assert_eq!(evidence.styles.len(), 12);

        let over = open_document(&extended_note_seed(&seventeen).encode(format).unwrap()).unwrap();
        let owner = over.body_notes(BODY).unwrap()[0];
        assert_eq!(over.extended_root_footnote_view(0, owner), Err(BodyNoteError::UnsupportedContent));
        assert!(over.root_footnote_format_evidence(owner).is_none());
    }
}

/// Two two-paragraph root footnotes that share the second page are read there
/// by owner; the first page refuses them.
#[test]
fn g099_paired_root_footnotes_on_a_later_page_in_both_formats() {
    let unsupported = Err(BodyNoteError::UnsupportedContent);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut seed = paired_note_seed(4);
        // Break before both markers so the body text and both notes move to the next page.
        seed.inner.core.insert_page_break_native(0, 0, 1).unwrap();
        let document = open_document(&seed.encode(format).unwrap()).unwrap();
        let before = document.encode(format).unwrap();
        assert_eq!(document.inner.core.page_count(), 2, "{format:?}");
        let owners: Vec<_> = (0..4)
            .filter_map(|paragraph| document.body_notes(BodyParagraph { section: 0, paragraph }).ok())
            .flatten()
            .filter(|note| note.kind == BodyNoteKind::Footnote && note.paragraph == 0)
            .collect();
        let [first, second] = owners.as_slice() else { panic!("two root footnotes") };
        assert_eq!(page_root_footnote_owner(&document.inner.core, 1, 0), Ok(*first));
        assert_eq!(page_root_footnote_owner(&document.inner.core, 1, 1), Ok(*second));
        assert_eq!(document.two_paragraph_footnote_view(1, *first), Ok(Some([NOTE_FIRST, SECOND].join("\r\n"))));
        assert_eq!(document.two_paragraph_footnote_view(1, *second), Ok(Some([OTHER_FIRST, OTHER_LAST].join("\r\n"))));
        assert_eq!(document.two_paragraph_footnote_view(0, *first), unsupported);
        assert_eq!(document.two_paragraph_footnote_view(0, *second), unsupported);
        assert_eq!(document.encode(format).unwrap(), before);
    }
}

/// Adds a root footnote at body scalar `marker` with one paragraph per entry.
/// The first entry follows the note's two leading spaces.
fn add_root_note(document: &mut Document, marker: usize, paragraphs: &[&str]) {
    let core = &mut document.inner.core;
    let made: serde_json::Value = serde_json::from_str(&core.insert_footnote_native(0, 0, marker).unwrap()).unwrap();
    let control = usize::try_from(made["controlIdx"].as_u64().unwrap()).unwrap();
    core.insert_text_in_footnote_native(0, 0, control, 0, 2, paragraphs[0]).unwrap();
    // The first split counts the two leading spaces and the number slot.
    let mut end = paragraphs[0].chars().count() + 3;
    for (index, text) in paragraphs.iter().enumerate().skip(1) {
        core.split_paragraph_in_footnote_native(0, 0, control, index - 1, end, None).unwrap();
        core.insert_text_in_footnote_native(0, 0, control, index, 0, text).unwrap();
        end = text.chars().count();
    }
}

fn root_footnotes(document: &Document) -> Vec<BodyNoteAddress> {
    document.body_notes(BODY).unwrap().into_iter()
        .filter(|note| note.kind == BodyNoteKind::Footnote && note.paragraph == 0)
        .collect()
}

fn body_seed() -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.inner.core.insert_text_native(0, 0, 0, "본문 표시 위치").unwrap();
    document
}

/// Three root footnotes drawn whole on one page are each read by owner; the
/// single-paragraph note keeps its own view.
#[test]
fn g099_three_root_footnotes_on_one_page_in_both_formats() {
    // The two-paragraph view answers `Option`; the longer views answer the text.
    let unsupported: Result<String, BodyNoteError> = Err(BodyNoteError::UnsupportedContent);
    let unsupported_two: Result<Option<String>, BodyNoteError> = Err(BodyNoteError::UnsupportedContent);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut seed = paired_note_seed(4);
        add_root_note(&mut seed, 6, &["셋째 각주"]);
        let document = open_document(&seed.encode(format).unwrap()).unwrap();
        let before = document.encode(format).unwrap();
        let core = &document.inner.core;
        assert_eq!(core.page_count(), 1, "{format:?}");
        assert!(core.get_page_footnote_info_native(0, 2).is_ok());
        assert!(core.get_page_footnote_info_native(0, 3).is_err());
        let roots = root_footnotes(&document);
        let [first, second, third] = roots.as_slice() else { panic!("three root footnotes") };
        assert_eq!((0..3).map(|slot| page_root_footnote_owner(core, 0, slot).ok()).collect::<Vec<_>>(),
            roots.iter().copied().map(Some).collect::<Vec<_>>());
        assert_eq!(document.two_paragraph_footnote_view(0, *first), Ok(Some([NOTE_FIRST, SECOND].join("\r\n"))));
        assert_eq!(document.two_paragraph_footnote_view(0, *second), Ok(Some([OTHER_FIRST, OTHER_LAST].join("\r\n"))));
        assert_eq!(document.two_paragraph_footnote_view(0, *third), Ok(None));
        assert_eq!(document.three_paragraph_footnote_view(0, *first), unsupported);
        assert_eq!(document.two_paragraph_footnote_view(1, *first), unsupported_two);
        assert_eq!(document.encode(format).unwrap(), before);
    }
}

/// Two root footnotes sharing a page are read by owner when one of them has
/// three or more paragraphs, each with the view that fits its own length.
#[test]
fn g099_root_footnote_pairs_with_a_longer_note_in_both_formats() {
    // The two-paragraph view answers `Option`; the longer views answer the text.
    let unsupported: Result<String, BodyNoteError> = Err(BodyNoteError::UnsupportedContent);
    let unsupported_two: Result<Option<String>, BodyNoteError> = Err(BodyNoteError::UnsupportedContent);
    let fifth = "다섯째🚀 문단";
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        // Two paragraphs beside three.
        let mut seed = note_seed();
        add_root_note(&mut seed, 4, &[&OTHER_FIRST[2..], OTHER_LAST, THIRD]);
        let document = open_document(&seed.encode(format).unwrap()).unwrap();
        let before = document.encode(format).unwrap();
        assert_eq!(document.inner.core.page_count(), 1, "{format:?}");
        let [first, second]: [BodyNoteAddress; 2] = root_footnotes(&document).try_into().unwrap();
        assert_eq!(document.two_paragraph_footnote_view(0, first), Ok(Some([NOTE_FIRST, SECOND].join("\r\n"))));
        assert_eq!(document.three_paragraph_footnote_view(0, second), Ok([OTHER_FIRST, OTHER_LAST, THIRD].join("\r\n")));
        assert_eq!(document.two_paragraph_footnote_view(0, second), unsupported_two);
        assert_eq!(document.four_paragraph_footnote_view(0, second), unsupported);
        assert_eq!(document.three_paragraph_footnote_view(1, second), unsupported);
        assert_eq!(document.encode(format).unwrap(), before);

        // Five paragraphs beside four.
        let mut seed = body_seed();
        add_root_note(&mut seed, 2, &[FIRST, SECOND, THIRD, FOURTH, fifth]);
        add_root_note(&mut seed, 4, &[&OTHER_FIRST[2..], OTHER_LAST, THIRD, FOURTH]);
        let document = open_document(&seed.encode(format).unwrap()).unwrap();
        let before = document.encode(format).unwrap();
        assert_eq!(document.inner.core.page_count(), 1, "{format:?}");
        let [first, second]: [BodyNoteAddress; 2] = root_footnotes(&document).try_into().unwrap();
        assert_eq!(document.extended_root_footnote_view(0, first), Ok([NOTE_FIRST, SECOND, THIRD, FOURTH, fifth].join("\r\n")));
        assert_eq!(document.four_paragraph_footnote_view(0, second), Ok([OTHER_FIRST, OTHER_LAST, THIRD, FOURTH].join("\r\n")));
        assert_eq!(document.extended_root_footnote_view(0, second), unsupported);
        assert_eq!(document.three_paragraph_footnote_view(0, second), unsupported);
        assert_eq!(document.extended_root_footnote_view(1, first), unsupported);
        assert_eq!(document.encode(format).unwrap(), before);
    }
}

/// A multi-paragraph root footnote whose marker moves to the second page is
/// read on that page only, in both formats.
#[test]
fn g099_multi_paragraph_root_footnote_on_a_later_page_in_both_formats() {
    let unsupported = Err(BodyNoteError::UnsupportedContent);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut seed = extended_note_seed(&[THIRD]);
        // Break before the marker so the body text and the note move to the next page.
        seed.inner.core.insert_page_break_native(0, 0, 1).unwrap();
        let document = open_document(&seed.encode(format).unwrap()).unwrap();
        let before = document.encode(format).unwrap();
        assert_eq!(document.inner.core.page_count(), 2, "{format:?}");
        let owner = (0..4)
            .filter_map(|paragraph| document.body_notes(BodyParagraph { section: 0, paragraph }).ok())
            .flatten()
            .find(|note| note.kind == BodyNoteKind::Footnote && note.paragraph == 0)
            .unwrap();
        assert_eq!(sole_footnote_on_page(&document.inner.core, 1), Ok(owner));
        assert!(sole_footnote_on_page(&document.inner.core, 0).is_err());
        let expected = [NOTE_FIRST, SECOND, THIRD].join("\r\n");
        assert_eq!(document.three_paragraph_footnote_view(0, owner), unsupported);
        assert_eq!(document.three_paragraph_footnote_view(1, owner), Ok(expected));
        assert_eq!(document.four_paragraph_footnote_view(1, owner), unsupported);
        assert_eq!(document.encode(format).unwrap(), before);
    }
}

fn exercise_four_paragraph_note(format: DocumentFormat, extension: &str) {
    let unsupported = Err(BodyNoteError::UnsupportedContent);
    let original = extended_note_seed(&[THIRD, FOURTH]).encode(format).unwrap();
    let document = open_document(&original).unwrap();
    let before = document.encode(format).unwrap();
    let layout = document.inner.layout(PageRange(0..1)).unwrap();
    let addresses = document.body_notes(BODY).unwrap();
    let [first, second, third, fourth] = addresses.as_slice() else { panic!("exactly four sorted note paragraphs") };
    for (paragraph, address) in addresses.iter().enumerate() {
        assert_eq!(*address, BodyNoteAddress { paragraph, ..*first });
    }
    assert_eq!(document.inner.core.page_count(), 1);
    assert_eq!(direct_footnote_on_page(&document.inner.core, 0), Ok(*first));
    let source = [NOTE_FIRST, SECOND, THIRD, FOURTH];
    assert_eq!([*first, *second, *third, *fourth].map(|at| document.body_note_text(at).unwrap()), source);
    assert_eq!(document.four_paragraph_footnote_view(0, *first), Ok(source.join("\r\n")));
    assert_eq!(document.two_paragraph_footnote_view(0, *first), Err(BodyNoteError::UnsupportedContent));
    assert_eq!(document.three_paragraph_footnote_view(0, *first), unsupported);
    assert_eq!(document.four_paragraph_footnote_view(1, *first), unsupported);
    assert_eq!(document.four_paragraph_footnote_view(u32::MAX, *first), unsupported);
    for address in [second, third, fourth] {
        assert_eq!(document.four_paragraph_footnote_view(0, *address), unsupported);
    }
    assert_eq!(document.four_paragraph_footnote_view(0, BodyNoteAddress { kind: BodyNoteKind::Endnote, ..*first }), unsupported);
    assert_eq!(document.four_paragraph_footnote_view(0, BodyNoteAddress { control: usize::MAX, ..*first }), Err(BodyNoteError::NoteNotFound));
    let unknown = BodyNoteAddress { anchor: BodyParagraph { section: usize::MAX, paragraph: 0 }, ..*first };
    assert_eq!(document.four_paragraph_footnote_view(0, unknown), Err(BodyNoteError::BodyNotFound));

    let tree = document.inner.core.build_page_render_tree(0).unwrap();
    assert!(root_footnote_paint_matches_model(&tree.root, source, "1)"));
    for (index, old) in source.into_iter().enumerate() {
        let mut altered = source.map(str::to_owned);
        let (offset, scalar) = old.char_indices().nth(if index == 0 { 2 } else { 0 }).unwrap();
        altered[index].replace_range(offset..offset + scalar.len_utf8(), "틀");
        assert_eq!(altered[index].len(), old.len());
        assert_eq!(altered[index].encode_utf16().count(), old.encode_utf16().count());
        assert!(!root_footnote_paint_matches_model(&tree.root, altered.each_ref().map(String::as_str), "1)"),
            "same-length but stale model paragraph {index}");
    }
    for mutated in invalid_four_paragraph_paints(&tree.root) {
        assert!(!root_footnote_paint_matches_model(&mutated, source, "1)"));
    }
    assert!(!root_footnote_paint_matches_model(&tree.root, source, "2)"));

    for case in 0..4 {
        let mut malformed = open_document(&original).unwrap();
        let Control::Footnote(note) = &mut malformed.inner.core.document_mut().sections[0].paragraphs[0].controls[first.control]
            else { panic!("checked note owner") };
        match case {
            0 => note.paragraphs.push(note.paragraphs[3].clone()),
            1 => {
                note.paragraphs[3].raw_header_extra.resize(12, 0);
                note.paragraphs[3].raw_header_extra[10] = 1;
            }
            2 => {
                note.paragraphs[3].insert_text_at(0, &"🙂".repeat(FOOTNOTE_VIEW_MAX_UTF16 / 2));
            }
            3 => {
                let [Control::AutoNumber(marker)] = note.paragraphs[0].controls.as_mut_slice() else { panic!("note number") };
                marker.suffix_char = '.';
            }
            _ => unreachable!(),
        }
        assert_eq!(direct_footnote_on_page(&malformed.inner.core, 0), Ok(*first));
        if case == 3 {
            // A number in another look (`1.`) is read as drawn: any 주석 모양 label is accepted.
            assert_eq!(malformed.four_paragraph_footnote_view(0, *first), Ok([NOTE_FIRST, SECOND, THIRD, FOURTH].join("\r\n")));
            continue;
        }
        assert_eq!(malformed.four_paragraph_footnote_view(0, *first), unsupported, "model refusal {case}");
    }

    let mut second_note = extended_note_seed(&[THIRD, FOURTH]);
    second_note.inner.core.insert_footnote_native(0, 0, 4).unwrap();
    let second_note = open_document(&second_note.encode(format).unwrap()).unwrap();
    assert_eq!(second_note.inner.core.page_count(), 1);
    assert!(second_note.inner.core.get_page_footnote_info_native(0, 1).is_ok());
    let second_note_addresses = second_note.body_notes(BODY).unwrap();
    let owner = second_note_addresses.iter().find(|at| at.paragraph == 3).unwrap();
    // A second whole plain footnote on the page no longer hides the
    // four-paragraph note: a page of two to sixteen such notes is read by owner.
    assert_eq!(second_note.four_paragraph_footnote_view(0, BodyNoteAddress { paragraph: 0, ..*owner }),
        Ok([NOTE_FIRST, SECOND, THIRD, FOURTH].join("\r\n")));

    let mut second_page = extended_note_seed(&[THIRD, FOURTH]);
    second_page.inner.core.insert_page_break_native(0, 0, 5).unwrap();
    let second_page = open_document(&second_page.encode(format).unwrap()).unwrap();
    assert_eq!(second_page.inner.core.page_count(), 2);
    let owner = second_page.body_notes(BODY).unwrap()[0];
    assert_eq!(second_page.body_note_text(owner), Ok(NOTE_FIRST));
    // A later page no longer blocks the note rendered whole with its marker on
    // the first page; the page that shows neither still refuses it.
    assert_eq!(second_page.four_paragraph_footnote_view(0, owner), Ok(source.join("\r\n")));
    assert_eq!(second_page.four_paragraph_footnote_view(1, owner), unsupported);

    let control = open_document(&extended_note_seed(&[THIRD]).encode(format).unwrap()).unwrap();
    let owner = control.body_notes(BODY).unwrap()[0];
    assert_eq!(control.three_paragraph_footnote_view(0, owner), Ok(source[..3].join("\r\n")));
    assert_eq!(control.four_paragraph_footnote_view(0, owner), unsupported);
    let control = open_document(&note_seed().encode(format).unwrap()).unwrap();
    let owner = control.body_notes(BODY).unwrap()[0];
    assert_eq!(control.two_paragraph_footnote_view(0, owner), Ok(Some(source[..2].join("\r\n"))));
    assert_eq!(control.four_paragraph_footnote_view(0, owner), unsupported);

    assert_eq!(document.inner.layout(PageRange(0..1)).unwrap(), layout);
    assert_eq!(document.encode(format).unwrap(), before);
    if let Some(directory) = std::env::var_os("JUEONY_G099_EXPORT_FOUR_PARAGRAPH_FOOTNOTES") {
        use std::io::Write;
        let directory = std::path::PathBuf::from(directory);
        assert!(directory.is_absolute() && directory.is_dir());
        let path = directory.join(format!("root-four-paragraph-note.{extension}"));
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
        file.write_all(&original).unwrap();
        file.sync_all().unwrap();
        assert_eq!(std::fs::read(path).unwrap(), original);
    }
}

fn invalid_four_paragraph_paints(
    root: &::rhwp::renderer::render_tree::RenderNode,
) -> Vec<::rhwp::renderer::render_tree::RenderNode> {
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
    use super::FIRST_FOOTNOTE_PARAGRAPH;

    fn first_run(node: &mut RenderNode, paragraph: usize) -> Option<&mut RenderNode> {
        if matches!(&node.node_type, RenderNodeType::TextRun(run)
            if run.para_index == Some(FIRST_FOOTNOTE_PARAGRAPH - paragraph) && !run.text.is_empty())
        {
            return Some(node);
        }
        node.children.iter_mut().find_map(|child| first_run(child, paragraph))
    }

    (0..5).map(|case| {
        let mut invalid = root.clone();
        let area = invalid.children.iter_mut().find(|node| matches!(node.node_type, RenderNodeType::FootnoteArea)).unwrap();
        match case {
            0 => first_run(area, 3).unwrap().visible = false,
            1 => first_run(area, 3).unwrap().bbox.y += 10_000.0,
            2 => {
                let RenderNodeType::TextRun(run) = &mut first_run(area, 3).unwrap().node_type else { unreachable!() };
                run.section_index = Some(1);
            }
            3 => {
                let RenderNodeType::TextRun(run) = &mut first_run(area, 3).unwrap().node_type else { unreachable!() };
                run.char_start = Some(1);
            }
            4 => {
                let first = area.children.iter_mut().position(|child| first_run(child, 0).is_some()).unwrap();
                let last = area.children.iter_mut().position(|child| first_run(child, 3).is_some()).unwrap();
                assert_ne!(first, last);
                area.children.swap(first, last);
            }
            _ => unreachable!(),
        }
        invalid
    }).collect()
}

const OTHER_FIRST: &str = "  다른🚀 각주";
const OTHER_LAST: &str = "끝🧪둘";

fn paired_note_seed(second_marker: usize) -> Document {
    let mut document = note_seed();
    let first = document.body_notes(BODY).unwrap()[0];
    let core = &mut document.inner.core;
    let made = core.insert_footnote_native(0, 0, second_marker).unwrap();
    let made: serde_json::Value = serde_json::from_str(&made).unwrap();
    let control = usize::try_from(made["controlIdx"].as_u64().unwrap()).unwrap();
    assert_ne!(control, first.control);
    core.insert_text_in_footnote_native(0, 0, control, 0, 2, &OTHER_FIRST[2..]).unwrap();
    core.split_paragraph_in_footnote_native(0, 0, control, 0, OTHER_FIRST.chars().count() + 1, None).unwrap();
    core.insert_text_in_footnote_native(0, 0, control, 1, 0, OTHER_LAST).unwrap();
    document
}

#[test]
fn g099_two_root_two_paragraph_footnotes_hwp() {
    exercise_paired_note(DocumentFormat::Hwp, "hwp");
}

#[test]
fn g099_two_root_two_paragraph_footnotes_hwpx() {
    exercise_paired_note(DocumentFormat::Hwpx, "hwpx");
}

fn exercise_paired_note(format: DocumentFormat, extension: &str) {
    let input = paired_note_seed(4).encode(format).unwrap();
    let mut document = open_document(&input).unwrap();
    let encoded_before = document.encode(format).unwrap();
    let baseline_layout = document.layout(PageRange(0..1)).unwrap();
    let undo = document.checkpoint().unwrap();
    let unsupported = Err(BodyNoteError::UnsupportedContent);
    let [first, first_last, second, second_last] = document.body_notes(BODY).unwrap().try_into().unwrap();
    let owners = [first, second];
    let sources = [[NOTE_FIRST, SECOND], [OTHER_FIRST, OTHER_LAST]];
    let view = |doc: &Document, address| doc.two_paragraph_footnote_view(0, address).unwrap().unwrap();
    let core = &document.inner.core;
    assert_eq!(core.page_count(), 1);
    assert_eq!([page_root_footnote_owner(core, 0, 0), page_root_footnote_owner(core, 0, 1)], owners.map(Ok));
    assert!(core.get_page_footnote_info_native(0, 2).is_err());
    let return_to = owners.map(|owner| document.body_note_return_position(owner).unwrap());
    assert_eq!(return_to, ["본문", "본문 표"].map(|prefix| TextPosition { paragraph: BODY, byte: prefix.len() }));
    for (slot, (owner, source)) in owners.into_iter().zip(sources).enumerate() {
        let text = view(&document, owner);
        assert_eq!(text, source.join("\r\n"));
        assert_eq!(text.encode_utf16().count(), [12, 15][slot]);
        assert_eq!(document.two_paragraph_footnote_view(1, owner), unsupported);
        assert_eq!(document.two_paragraph_footnote_view(0, BodyNoteAddress { kind: BodyNoteKind::Endnote, ..owner }), unsupported);
        assert_eq!(document.two_paragraph_footnote_view(0, BodyNoteAddress { control: usize::MAX, ..owner }), Err(BodyNoteError::NoteNotFound));
    }
    assert_eq!(document.two_paragraph_footnote_view(0, first_last), unsupported);
    assert_eq!(document.two_paragraph_footnote_view(0, second_last), unsupported);
    assert_ne!(view(&document, first), view(&document, second));

    let paint = core.build_page_render_tree(0).unwrap();
    assert!(paired_footnote_paint_matches_model(&paint.root, owners, sources));
    assert!(!paired_footnote_paint_matches_model(&paint.root, [second, first], sources));
    assert!(!paired_footnote_paint_matches_model(&paint.root, owners, [sources[1], sources[0]]));
    assert!(!paired_footnote_paint_matches_model(&paint.root, owners,
        [sources[0], [OTHER_FIRST, "틀🧪둘"]]), "same UTF-16 length and stale sibling content");
    for invalid in invalid_paired_note_paints(&paint.root) {
        assert!(!paired_footnote_paint_matches_model(&invalid, owners, sources));
    }

    assert_eq!(document.encode(format).unwrap(), encoded_before);
    assert_eq!(document.layout(PageRange(0..1)).unwrap(), baseline_layout);
    let edit = document.replace_body_note_text(second_last, 0.."끝".len(), "새").unwrap();
    assert!(edit.changed);
    assert_eq!(edit.return_to, return_to[1]);
    assert_eq!(view(&document, first), sources[0].join("\r\n"));
    assert_eq!(view(&document, second), [OTHER_FIRST, "새🧪둘"].join("\r\n"));
    let redo = document.checkpoint().unwrap();
    document.restore_checkpoint(&undo).unwrap();
    assert_eq!(document.encode(format).unwrap(), encoded_before);
    assert_eq!(document.layout(PageRange(0..1)).unwrap(), baseline_layout);
    assert_eq!(view(&document, second), sources[1].join("\r\n"));
    document.restore_checkpoint(&redo).unwrap();
    assert_eq!(view(&document, first), sources[0].join("\r\n"));
    assert_eq!(view(&document, second), [OTHER_FIRST, "새🧪둘"].join("\r\n"));

    let ambiguous = open_document(&paired_note_seed(2).encode(format).unwrap()).unwrap();
    let [a, _, b, _] = ambiguous.body_notes(BODY).unwrap().try_into().unwrap();
    assert_ne!(a, b);
    assert_eq!(ambiguous.inner.core.page_count(), 1);
    assert_eq!(ambiguous.body_note_return_position(a), ambiguous.body_note_return_position(b));
    for owner in [a, b] { assert_eq!(ambiguous.two_paragraph_footnote_view(0, owner), unsupported); }

    // A third root footnote no longer hides the pair (see
    // g099_three_root_footnotes_on_one_page_in_both_formats), but a third
    // note whose marker shares a position with another makes the page ambiguous.
    let mut extra = paired_note_seed(4);
    add_root_note(&mut extra, 2, &["셋째 각주"]);
    let extra = open_document(&extra.encode(format).unwrap()).unwrap();
    assert!(extra.inner.core.get_page_footnote_info_native(0, 2).is_ok());
    let roots = root_footnotes(&extra);
    assert_eq!(roots.len(), 3);
    let positions: Vec<_> = roots.iter().map(|&owner| extra.body_note_return_position(owner).unwrap()).collect();
    assert!(positions.iter().enumerate().any(|(index, position)| positions[..index].contains(position)));
    for owner in roots {
        assert!(matches!(extra.two_paragraph_footnote_view(0, owner), Err(BodyNoteError::UnsupportedContent) | Ok(None)));
    }

    if let Some(directory) = std::env::var_os("JUEONY_G099_EXPORT_PAIRED_TWO_PARAGRAPH_FOOTNOTES") {
        use std::io::Write;
        let directory = std::path::PathBuf::from(directory);
        assert!(directory.is_absolute() && directory.is_dir());
        let path = directory.join(format!("paired-root-two-paragraph-footnotes.{extension}"));
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
        file.write_all(&input).unwrap();
        file.sync_all().unwrap();
        assert_eq!(std::fs::read(path).unwrap(), input);
    }
}

fn invalid_paired_note_paints(
    root: &::rhwp::renderer::render_tree::RenderNode,
) -> Vec<::rhwp::renderer::render_tree::RenderNode> {
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
    use super::FIRST_FOOTNOTE_PARAGRAPH;

    fn text_run(node: &mut RenderNode, slot: usize, paragraph: usize) -> Option<&mut RenderNode> {
        if matches!(&node.node_type, RenderNodeType::TextRun(run)
            if run.section_index == Some(slot) && run.para_index == Some(FIRST_FOOTNOTE_PARAGRAPH - paragraph)
                && !run.text.is_empty())
        {
            return Some(node);
        }
        node.children.iter_mut().find_map(|child| text_run(child, slot, paragraph))
    }

    fn body_marker(node: &mut RenderNode, number: u16) -> Option<&mut RenderNode> {
        if matches!(&node.node_type, RenderNodeType::FootnoteMarker(marker) if marker.number == number) {
            return Some(node);
        }
        node.children.iter_mut().find_map(|child| body_marker(child, number))
    }

    (0..6).map(|case| {
        let mut invalid = root.clone();
        let area = invalid.children.iter_mut().find(|node| matches!(node.node_type, RenderNodeType::FootnoteArea)).unwrap();
        match case {
            0 => text_run(area, 1, 1).unwrap().visible = false,
            1 => text_run(area, 1, 1).unwrap().bbox.y += 10_000.0,
            2 => {
                let RenderNodeType::TextRun(run) = &mut text_run(area, 1, 1).unwrap().node_type else { unreachable!() };
                run.section_index = Some(0);
            }
            3 => {
                let RenderNodeType::TextRun(run) = &mut text_run(area, 1, 0).unwrap().node_type else { unreachable!() };
                run.display_text = Some("1)".to_owned());
            }
            4 => {
                let y = text_run(area, 0, 1).unwrap().bbox.y;
                text_run(area, 1, 0).unwrap().bbox.y = y;
            }
            5 => {
                let control = match &body_marker(&mut invalid, 1).unwrap().node_type {
                    RenderNodeType::FootnoteMarker(marker) => marker.control_index,
                    _ => unreachable!(),
                };
                let RenderNodeType::FootnoteMarker(marker) = &mut body_marker(&mut invalid, 2).unwrap().node_type else { unreachable!() };
                marker.control_index = control;
            }
            _ => unreachable!(),
        }
        invalid
    }).collect()
}

/// Root footnotes too long for their page. The pinned engine splits a note
/// across pages only for stored HWP5 pagination and otherwise moves an
/// overflowing note to a later page, so synthesized notes mostly exercise the
/// refusal path: no page without the marker reads the note, the marker page
/// reads the whole note or nothing, and a note moved whole to a later page is
/// refused on its marker page. Whenever a searched size does split across
/// exactly two pages, the marker page must read the whole note.
#[test]
fn g099_root_footnote_continued_on_the_next_page_in_both_formats() {
    let unsupported: Result<String, BodyNoteError> = Err(BodyNoteError::UnsupportedContent);
    // Rows without spaces draw every character, so line breaks leave no gaps.
    let rows = [6, 12, 20].map(|repeat| "가나다라마바사아자차카타파하".repeat(repeat));
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let (mut split, mut reaching_next_page) = (0, 0);
        for row in &rows {
            for paragraphs in 2..=16usize {
                let mut texts = vec![FIRST];
                texts.extend(std::iter::repeat(row.as_str()).take(paragraphs - 1));
                let units = NOTE_FIRST.encode_utf16().count() + row.encode_utf16().count() * (paragraphs - 1);
                if units + (paragraphs - 1) * 2 > FOOTNOTE_VIEW_MAX_UTF16 {
                    continue;
                }
                let mut seed = body_seed();
                add_root_note(&mut seed, 2, &texts);
                let document = open_document(&seed.encode(format).unwrap()).unwrap();
                let core = &document.inner.core;
                let [owner] = root_footnotes(&document).try_into().unwrap();
                let on = |page: u32, slot: usize| page_root_footnote_owner(core, page, slot).ok() == Some(owner);
                let on_page = |page: u32| (0..16).any(|slot| on(page, slot));
                let last_on_first = (0..16).take_while(|slot| core.get_page_footnote_info_native(0, *slot).is_ok()).last();
                let continues = last_on_first.is_some_and(|slot| on(0, slot)) && on(1, 0) && !on_page(2);
                let before = document.encode(format).unwrap();
                let expected = [NOTE_FIRST].into_iter().chain(texts[1..].iter().copied()).collect::<Vec<_>>().join("\r\n");
                let read = |page: u32| match paragraphs {
                    2 => document.two_paragraph_footnote_view(page, owner).map(Option::unwrap),
                    3 => document.three_paragraph_footnote_view(page, owner),
                    4 => document.four_paragraph_footnote_view(page, owner),
                    _ => document.extended_root_footnote_view(page, owner),
                };
                let case = format!("{format:?}: {paragraphs} paragraphs of {} characters", row.chars().count());
                assert_eq!(read(1), unsupported, "{case}: the next page has no marker");
                let on_marker_page = read(0);
                assert!(on_marker_page == Ok(expected.clone()) || on_marker_page == unsupported,
                    "{case}: the marker page reads the whole note or nothing, not {on_marker_page:?}");
                if !on_page(0) {
                    assert_eq!(on_marker_page, unsupported, "{case}: the note was moved whole to a later page");
                }
                if on_page(1) {
                    reaching_next_page += 1;
                }
                if continues {
                    split += 1;
                    assert_eq!(on_marker_page, Ok(expected), "{case}: a note proven on two pages is read whole");
                    if split == 1 {
                        export_page_fixture("continued-root-footnote", format, &before);
                    }
                }
                assert_eq!(document.encode(format).unwrap(), before);
            }
        }
        eprintln!("{format:?}: {split} notes split across two pages, {reaching_next_page} reaching the next page");
    }
}

/// A two-paragraph footnote control numbered `number`, built by the engine
/// for a body paragraph.
fn root_note_control(number: u16) -> Control {
    let mut seed = body_seed();
    add_root_note(&mut seed, 2, &[FIRST, SECOND]);
    let [note] = root_footnotes(&seed).try_into().unwrap();
    let mut control = seed.inner.core.document().sections[0].paragraphs[0].controls[note.control].clone();
    let Control::Footnote(footnote) = &mut control else { panic!("root footnote") };
    footnote.number = number;
    control
}

/// A body text box whose first paragraph owns `notes` two-paragraph
/// footnotes numbered from 1, saved in `format`, with the shape's control index.
fn text_box_with_notes(format: DocumentFormat, notes: u16) -> (usize, Vec<u8>) {
    use ::rhwp::model::shape::ShapeObject;
    let mut seed = body_seed();
    seed.inner.core.create_shape_control_native(
        0, 0, 0, 30_000, 12_000, 2_000, 2_000, false, "Square", "textbox", false, false, &[],
    ).unwrap();
    let mut model = ::rhwp::DocumentCore::from_bytes(&seed.encode(DocumentFormat::Hwp).unwrap()).unwrap().document().clone();
    let control = model.sections[0].paragraphs[0].controls.iter()
        .position(|item| matches!(item, Control::Shape(_))).unwrap();
    let Control::Shape(shape) = &mut model.sections[0].paragraphs[0].controls[control] else { panic!("text box shape") };
    let ShapeObject::Rectangle(rectangle) = shape.as_mut() else { panic!("text box rectangle") };
    let host = &mut rectangle.drawing.text_box.as_mut().unwrap().paragraphs[0];
    for number in 1..=notes {
        host.controls.push(root_note_control(number));
        host.ctrl_data_records.push(None);
        host.char_count += 8;
        host.control_mask |= 1 << 0x11;
        host.has_para_text = true;
    }
    let bytes = match format {
        DocumentFormat::Hwp => ::rhwp::serializer::serialize_hwp(&model).unwrap(),
        DocumentFormat::Hwpx => ::rhwp::serializer::serialize_hwpx(&model).unwrap(),
    };
    (control, bytes)
}

/// The only footnote of a body text box is read on its page with the text
/// box as owner; a text box with two footnotes is refused, since the page
/// names the text box but not which of its notes it draws.
#[test]
fn g099_text_box_footnote_is_read_with_its_text_box_in_both_formats() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let (control, bytes) = text_box_with_notes(format, 1);
        let document = open_document(&bytes).unwrap();
        let before = document.encode(format).unwrap();
        let views = document.page_text_box_footnote_views(0).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
        let [view] = views.as_slice() else { panic!("{format:?}: one text box footnote") };
        assert_eq!(view.owner, crate::BodyObjectAddress { anchor: BODY, control });
        assert_eq!((view.paragraph, view.control, view.number), (0, 0, 1));
        assert_eq!(view.text, [NOTE_FIRST, SECOND].join("\r\n"));
        assert_eq!(view.style_fingerprints.len(), 2);
        assert_eq!(document.page_cell_footnote_views(0), Ok(Vec::new()));
        assert_eq!(document.page_text_box_footnote_views(1), Err(BodyNoteError::UnsupportedContent));
        export_page_fixture("text-box-footnote", format, &before);
        assert_eq!(document.encode(format).unwrap(), before);

        let (_, two) = text_box_with_notes(format, 2);
        let two = open_document(&two).unwrap();
        assert!(two.inner.core.get_page_footnote_info_native(0, 1).is_ok(), "{format:?}: two text box notes on the page");
        assert_eq!(two.page_text_box_footnote_views(0), Err(BodyNoteError::UnsupportedContent));
    }
}

/// Writes `name` in `format` for the Win32 page footnote tests when
/// `JUEONY_G099_FOOTNOTE_PAGE_FIXTURES` names an empty folder.
fn export_page_fixture(name: &str, format: DocumentFormat, bytes: &[u8]) {
    use std::io::Write;
    let Some(directory) = std::env::var_os("JUEONY_G099_FOOTNOTE_PAGE_FIXTURES") else { return };
    let directory = std::path::PathBuf::from(directory);
    assert!(directory.is_absolute() && directory.is_dir());
    let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true)
        .open(directory.join(format!("{name}.{extension}"))).unwrap();
    file.write_all(bytes).unwrap();
    file.sync_all().unwrap();
}
