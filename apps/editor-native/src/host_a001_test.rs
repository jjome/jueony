//! A001: a failed new document preparation registers no document session in the host.

use super::*;
use crate::model::{PageLength, SectionPageSetup};

#[test]
fn a001_failed_new_document_preparation_registers_no_host_session() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut host = Host::open();
        let kept = host.create_document().unwrap();
        assert_eq!(host.documents.len(), 1);
        let a4 = host.section_page_setup(kept, 0).unwrap();
        let before = host.encode(kept, format).unwrap();
        let narrow = SectionPageSetup { paper_width: PageLength(1), ..a4 };
        for (paper, fonts) in [(Some(narrow), None), (None, Some([u16::MAX; 7])), (Some(narrow), Some([u16::MAX; 7]))] {
            assert_eq!(host.create_document_with_defaults(paper, fonts), Err(DocumentError::InvalidRange));
            assert_eq!(host.documents.len(), 1, "{format:?}");
            assert!(host.files.is_empty());
        }
        assert_eq!(host.encode(kept, format).unwrap(), before);

        let next = host.create_document_with_defaults(Some(a4), None).unwrap();
        assert_eq!(host.documents.len(), 2);
        assert_ne!(next.document, kept.document);
        assert_eq!(next.revision, 0);
        let reopened = host.open_document(&host.encode(next, format).unwrap()).unwrap();
        assert_eq!(host.paragraph(reopened, Paragraph { section: 0, index: 0 }).unwrap(), "");
        assert_eq!(host.section_page_setup(reopened, 0).unwrap(), a4);
        assert_eq!(host.documents.len(), 3);
        host.close_document(reopened).unwrap();
        assert_eq!(host.documents.len(), 2);
    }
}

/// 환경 설정's 제본 is part of the new blank document: it survives saving and leaves nothing to undo.
#[test]
fn a001_new_document_binding_is_part_of_the_blank_document() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        for binding in [crate::PageBinding::Facing, crate::PageBinding::Top] {
            let mut host = Host::open();
            let made = host.create_document_with_page_defaults(None, None, Some(binding)).unwrap();
            assert_eq!(made.revision, 0);
            assert_eq!(host.section_page_binding(made, 0).unwrap(), binding);
            assert_eq!(host.history_availability(made), (false, false), "{format:?}");
            let reopened = host.open_document(&host.encode(made, format).unwrap()).unwrap();
            assert_eq!(host.section_page_binding(reopened, 0).unwrap(), binding, "{format:?}");
        }
        let mut host = Host::open();
        let plain = host.create_document_with_page_defaults(None, None, None).unwrap();
        assert_eq!(host.section_page_binding(plain, 0).unwrap(), crate::PageBinding::OneSide);
    }
}

/// 호환 문서's "현재 설정 값을 새 문서에 적용": Hangul's 새 문서 (12-16, FileNew, FileNewTab and a
/// new tab) starts with the chosen program and its layout switches, with nothing to undo.
#[test]
fn a001_new_document_program_is_part_of_the_blank_document() {
    use crate::CompatibleProgram::*;
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        for program in [Hangul, Hangul2007, MsWord, Hunmin] {
            let mut host = Host::open();
            let made = host.create_new_document(None, None, Some(crate::PageBinding::Facing), program).unwrap();
            assert_eq!(made.revision, 0);
            assert_eq!(host.compatible_program(made).unwrap(), program);
            assert_eq!(host.section_page_binding(made, 0).unwrap(), crate::PageBinding::Facing);
            assert_eq!(host.history_availability(made), (false, false), "{program:?} {format:?}");
            let reopened = host.open_document(&host.encode(made, format).unwrap()).unwrap();
            assert_eq!(host.compatible_program(reopened).unwrap(), program, "{format:?}");
        }
        // Without the setting a new document stays 한글 문서, the same bytes as before.
        let mut host = Host::open();
        let plain = host.create_document_with_page_defaults(None, None, None).unwrap();
        let hangul = host.create_new_document(None, None, None, Hangul).unwrap();
        assert_eq!(host.compatible_program(plain).unwrap(), Hangul);
        assert_eq!(host.encode(plain, format).unwrap(), host.encode(hangul, format).unwrap());
    }
}

/// 환경 설정's 하이퍼링크 글자 모양 dresses a new link in the same history entry.
#[test]
fn a001_hyperlink_look_is_part_of_the_link_edit() {
    let mut host = Host::open();
    let made = host.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let typed = host.replace(ReplaceText { version: made, range: TextRange { paragraph, bytes: 0..0 }, replacement: "링크 글자" }).unwrap();
    let look = crate::HyperlinkLook { text: [255, 0, 0], underline: false, shade: Some([255, 255, 0]) };
    let linked = host.insert_hyperlink_with_look(typed, TextRange { paragraph, bytes: 0.."링크".len() }, "https://example.com", look).unwrap();
    assert_eq!(linked.revision, typed.revision + 1, "one history entry");
    let at = TextPosition { paragraph, byte: 0 };
    assert_eq!(&host.body_text_color_at(linked, at).unwrap()[..3], &[255, 0, 0]);
    assert_eq!(host.body_underline_at(linked, at).unwrap(), crate::model::BodyUnderline::Off);
    assert_eq!(&host.body_shade_color_at(linked, at).unwrap()[..3], &[255, 255, 0]);
    let other = host.create_document().unwrap();
    let typed = host.replace(ReplaceText { version: other, range: TextRange { paragraph, bytes: 0..0 }, replacement: "링크 글자" }).unwrap();
    let plain = host.insert_hyperlink_with_look(typed, TextRange { paragraph, bytes: 0.."링크".len() }, "https://example.org", Default::default()).unwrap();
    let later = at;
    assert_eq!(&host.body_text_color_at(plain, later).unwrap()[..3], &[0, 0, 255]);
    // A link keeps its blue underline, which reads as a coloured (not plain black) underline.
    assert_ne!(host.body_underline_at(plain, later).unwrap(), crate::model::BodyUnderline::Off);
}
