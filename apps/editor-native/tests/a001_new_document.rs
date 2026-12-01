//! A001: a new body document through the public Jueony facade.
//! Acceptance: new document, version and defaults, reopening in both formats,
//! and no partial session when preparation fails.

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, PageLength, PageMargins, PageOrientation, Paragraph,
    ReplaceText, SectionPageSetup, TextPosition, TextRange, open,
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const START: TextPosition = TextPosition { paragraph: BODY, byte: 0 };
const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
const DRAFT: &str = "새 문서 초안 🙂";

/// The declared face name behind each of the seven body language slots at the start of the body.
fn body_font_names(editor: &Jueony, version: DocumentVersion) -> Vec<String> {
    let ids = editor.body_font_ids_at(version, START).unwrap();
    ids.iter().enumerate().map(|(language, id)| {
        editor.font_declarations(version, language).unwrap().into_iter()
            .find(|(candidate, _)| candidate == id).map(|(_, name)| name)
            .unwrap_or_else(|| panic!("language {language} uses an undeclared face {id}"))
    }).collect()
}

/// Checks a reopened copy against the document it was saved from.
fn assert_same_new_document(
    reader: &Jueony, reopened: DocumentVersion, source: &Jueony, saved: DocumentVersion, text: &str,
) {
    assert_eq!(reopened.revision, 0);
    assert_eq!(reader.paragraph(reopened, BODY).unwrap(), text);
    assert_eq!(reader.section_page_setup(reopened, 0).unwrap(), source.section_page_setup(saved, 0).unwrap());
    assert_eq!(reader.section_page_setup(reopened, 1), Err(DocumentError::InvalidRange));
    assert_eq!(body_font_names(reader, reopened), body_font_names(source, saved));
    assert_eq!(reader.page_layout(reopened, 0..1).unwrap().total_pages, 1);
}

#[test]
fn a001_new_document_is_blank_at_its_first_revision_and_reopens_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let first = editor.create_document().unwrap();
    let second = editor.create_document().unwrap();
    assert_ne!(first.document, second.document);
    assert_eq!((first.revision, second.revision), (0, 0));
    assert_eq!(editor.paragraph(first, BODY).unwrap(), "");
    assert_eq!(editor.undo(first), Err(DocumentError::HistoryUnavailable));
    let a4 = editor.section_page_setup(first, 0).unwrap();
    assert_eq!((a4.paper_width, a4.paper_height, a4.orientation), (PageLength(59_528), PageLength(84_186), PageOrientation::Portrait));
    assert_eq!(editor.section_page_setup(second, 0).unwrap(), a4);
    let layout = editor.page_layout(first, 0..1).unwrap();
    assert_eq!(layout.total_pages, 1);
    assert!(layout.pages[0].tables.is_empty());

    // The first edit is revision 1 and makes the starting version stale.
    let drafted = editor.replace_text(ReplaceText {
        version: first, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: DRAFT,
    }).unwrap();
    assert_eq!((drafted.document, drafted.revision), (first.document, 1));
    assert_eq!(editor.paragraph(first, BODY), Err(DocumentError::StaleVersion));
    assert_eq!(editor.paragraph(second, BODY).unwrap(), "");

    for (format, extension) in FORMATS {
        // Encoded bytes and a newly saved file both reopen as the same blank or drafted document.
        let mut reader = open();
        for (version, text) in [(second, ""), (drafted, DRAFT)] {
            let bytes = editor.encode_document(version, format).unwrap();
            let reopened = reader.open_document(&bytes).unwrap();
            assert_same_new_document(&reader, reopened, &editor, version, text);
        }
        let fresh = editor.create_document().unwrap();
        let path = scratch.path().join(format!("new.{extension}"));
        let receipt = editor.save_new_file(fresh, path.clone()).unwrap();
        assert_eq!(receipt.format, format);
        let reopened = reader.open_file(path).unwrap();
        assert_same_new_document(&reader, reopened, &editor, receipt.version, "");
    }
    let undone = editor.undo(drafted).unwrap();
    assert_eq!(editor.paragraph(undone, BODY).unwrap(), "");
    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
}

#[test]
fn a001_new_document_defaults_set_paper_and_fonts_and_reopen_in_both_formats() {
    let mut editor = open();
    let probe = editor.create_document().unwrap();
    let a4 = editor.section_page_setup(probe, 0).unwrap();
    let template = editor.body_font_ids_at(probe, START).unwrap();
    // Every declared face is a choice the new document fonts dialog offers; prefer a different one.
    let mut fonts = template;
    for (language, slot) in fonts.iter_mut().enumerate() {
        if let Some((id, _)) = editor.font_declarations(probe, language).unwrap().into_iter().find(|(id, _)| *id != *slot) {
            *slot = id;
        }
    }
    let paper = SectionPageSetup {
        orientation: PageOrientation::Landscape,
        margins: PageMargins { left: PageLength(a4.margins.left.0 + 700), ..a4.margins },
        ..a4
    };

    let created = editor.create_document_with_defaults(Some(paper), Some(fonts)).unwrap();
    assert_ne!(created.document, probe.document);
    assert_eq!(created.revision, 0);
    // The defaults are part of the new document, not an edit that Undo could remove.
    assert_eq!(editor.undo(created), Err(DocumentError::HistoryUnavailable));
    assert_eq!(editor.section_page_setup(created, 0).unwrap(), paper);
    assert_eq!(editor.body_font_ids_at(created, START).unwrap(), fonts);
    assert_eq!(editor.paragraph(created, BODY).unwrap(), "");
    let layout = editor.page_layout(created, 0..1).unwrap();
    let page = &layout.pages[0];
    assert!((page.size.width - f64::from(a4.paper_height.0) / 75.0).abs() < 0.05);
    assert!((page.size.height - f64::from(a4.paper_width.0) / 75.0).abs() < 0.05);

    // Each default alone leaves the other at the blank template value.
    let paper_only = editor.create_document_with_defaults(Some(paper), None).unwrap();
    assert_eq!(editor.body_font_ids_at(paper_only, START).unwrap(), template);
    let fonts_only = editor.create_document_with_defaults(None, Some(fonts)).unwrap();
    assert_eq!(editor.section_page_setup(fonts_only, 0).unwrap(), a4);
    let neither = editor.create_document_with_defaults(None, None).unwrap();
    assert_eq!(editor.section_page_setup(neither, 0).unwrap(), a4);
    assert_eq!(editor.body_font_ids_at(neither, START).unwrap(), template);

    // Keep the blank state of both formats before the first edit makes `created` stale.
    let names = body_font_names(&editor, created);
    let blank: Vec<_> = FORMATS.iter().map(|(format, _)| editor.encode_document(created, *format).unwrap()).collect();
    let drafted = editor.replace_text(ReplaceText {
        version: created, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: DRAFT,
    }).unwrap();
    assert_eq!(drafted.revision, 1);
    for ((format, _), blank) in FORMATS.iter().zip(&blank) {
        let mut reader = open();
        let reopened = reader.open_document(blank).unwrap();
        assert_eq!(reopened.revision, 0);
        assert_eq!(reader.paragraph(reopened, BODY).unwrap(), "");
        assert_eq!(reader.section_page_setup(reopened, 0).unwrap(), paper);
        assert_eq!(body_font_names(&reader, reopened), names);
        let reopened = reader.open_document(&editor.encode_document(drafted, *format).unwrap()).unwrap();
        assert_same_new_document(&reader, reopened, &editor, drafted, DRAFT);
        assert_eq!(reader.section_page_setup(reopened, 0).unwrap(), paper);
        assert_eq!(body_font_names(&reader, reopened), names);
    }
}

#[test]
fn a001_failed_new_document_preparation_returns_no_document_and_keeps_others() {
    let mut editor = open();
    let kept = editor.create_document().unwrap();
    let kept = editor.replace_text(ReplaceText {
        version: kept, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: DRAFT,
    }).unwrap();
    let before: Vec<_> = FORMATS.iter().map(|(format, _)| editor.encode_document(kept, *format).unwrap()).collect();
    let a4 = editor.section_page_setup(kept, 0).unwrap();
    let narrow = SectionPageSetup { paper_width: PageLength(1), ..a4 };
    for (paper, fonts) in [(Some(narrow), None), (None, Some([u16::MAX; 7])), (Some(narrow), Some([u16::MAX; 7]))] {
        assert_eq!(editor.create_document_with_defaults(paper, fonts), Err(DocumentError::InvalidRange));
    }
    // The failed preparations changed no live document and did not block the next new document.
    for ((format, _), bytes) in FORMATS.iter().zip(&before) {
        assert_eq!(&editor.encode_document(kept, *format).unwrap(), bytes);
    }
    assert_eq!(editor.paragraph(kept, BODY).unwrap(), DRAFT);
    let next = editor.create_document_with_defaults(Some(a4), None).unwrap();
    assert_ne!(next.document, kept.document);
    assert_eq!(next.revision, 0);
    assert_eq!(editor.paragraph(next, BODY).unwrap(), "");
    assert_eq!(editor.undo(next), Err(DocumentError::HistoryUnavailable));
}
