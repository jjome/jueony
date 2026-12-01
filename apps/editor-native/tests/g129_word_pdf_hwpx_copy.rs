#![cfg(windows)]
//! G129: Word copies into a verified HWPX keep the source's paper size, orientation and reading
//! order, and every output page has that paper's size. The PDF side is checked next to its private
//! writer in `src/pdf_copy.rs` (`g129_pdf_copy_*`).

#[path = "support/word_fixture.rs"]
mod word_fixture;

use std::{fs, path::Path};

use jueony_editor_native::{
    DocumentError, DocumentVersion, FileError, Jueony, PageLength, PageOrientation, Paragraph, SectionPageSetup,
    docx_copy::{self, DocxCopyError},
    open,
};

const WORD_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn document(body: &str, section: &str) -> String {
    format!(r#"<w:document xmlns:w="{WORD_NS}"><w:body>{body}<w:sectPr>{section}</w:sectPr></w:body></w:document>"#)
}

fn paragraphs(texts: &[&str]) -> String {
    texts.iter().map(|text| format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")).collect()
}

fn default_paper() -> SectionPageSetup {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    editor.section_page_setup(blank, 0).unwrap()
}

/// The single section's paper and the size of every laid-out page, in DIP.
fn assert_paper(editor: &Jueony, version: DocumentVersion, expected: SectionPageSetup, case: &str) {
    assert_eq!(editor.section_page_setup(version, 0).unwrap(), expected, "{case}");
    assert_eq!(editor.section_page_setup(version, 1), Err(DocumentError::InvalidRange), "{case}: one section");
    let (width, height) = match expected.orientation {
        PageOrientation::Portrait => (expected.paper_width.0, expected.paper_height.0),
        PageOrientation::Landscape => (expected.paper_height.0, expected.paper_width.0),
    };
    let total = editor.page_layout(version, 0..0).unwrap().total_pages;
    assert!(total >= 1, "{case}");
    let layout = editor.page_layout(version, 0..total).unwrap();
    for page in &layout.pages {
        assert!((page.size.width - f64::from(width) / 75.0).abs() < 0.05, "{case}: page {} width", page.index);
        assert!((page.size.height - f64::from(height) / 75.0).abs() < 0.05, "{case}: page {} height", page.index);
    }
}

fn copy(folder: &Path, name: &str, xml: &str) -> (std::path::PathBuf, std::path::PathBuf, Vec<u8>, docx_copy::Reviewed) {
    let source = folder.join(format!("{name}.docx"));
    let target = folder.join(format!("{name}.hwpx"));
    let bytes = word_fixture::package(xml);
    fs::write(&source, &bytes).unwrap();
    let review = docx_copy::Reviewed::load(&source).unwrap();
    (source, target, bytes, review)
}

#[test]
fn g129_docx_copy_keeps_source_paper_orientation_and_reading_order() {
    let folder = tempfile::tempdir().unwrap();
    let defaults = default_paper();
    let texts = ["첫째 문단", "둘째 문단", "셋째 문단"];
    // (case, w:pgSz attributes, expected paper)
    let letter = SectionPageSetup { paper_width: PageLength(12_240 * 5), paper_height: PageLength(15_840 * 5), ..defaults };
    let a4_landscape = SectionPageSetup {
        paper_width: PageLength(11_906 * 5), paper_height: PageLength(16_838 * 5), orientation: PageOrientation::Landscape,
        ..defaults
    };
    let cases = [
        ("letter", r#"<w:pgSz w:w="12240" w:h="15840"/>"#, Some(letter)),
        ("a4-landscape", r#"<w:pgSz w:w="16838" w:h="11906" w:orient="landscape"/>"#, Some(a4_landscape)),
        // No usable paper keeps the default paper and says nothing about it.
        ("no-paper", "", None),
        ("tiny-paper", r#"<w:pgSz w:w="100" w:h="100"/>"#, None),
    ];
    for (case, size, expected) in cases {
        let (source, target, bytes, review) = copy(folder.path(), case, &document(&paragraphs(&texts), size));
        assert_eq!(review.paper(), expected, "{case}");
        assert_eq!(review.report()["preserved_paper"], expected.is_some(), "{case}");
        let notice = review.detailed_losses().iter().any(|loss| loss.starts_with("Section paper size and orientation are retained"));
        assert_eq!(notice, expected.is_some(), "{case}");

        // A stale approval writes nothing; the approved one writes the copy once.
        assert_eq!(docx_copy::save(&source, &target, &"0".repeat(64)), Err(DocxCopyError::SourceChanged), "{case}");
        assert!(!target.exists());
        docx_copy::save(&source, &target, review.source_hash()).unwrap();
        let written = fs::read(&target).unwrap();
        assert_eq!(
            docx_copy::save(&source, &target, review.source_hash()),
            Err(DocxCopyError::SaveCopy(FileError::TargetExists)), "{case}",
        );
        assert_eq!(fs::read(&target).unwrap(), written);
        assert_eq!(fs::read(&source).unwrap(), bytes, "{case}: source unchanged");

        let mut editor = open();
        let version = editor.open_file(target).unwrap();
        for (index, text) in texts.iter().enumerate() {
            assert_eq!(editor.paragraph(version, Paragraph { section: 0, index }), Ok(*text), "{case}: reading order");
        }
        assert_paper(&editor, version, expected.unwrap_or(defaults), case);
        println!("{case}: paper, orientation, page sizes and reading order verified");
    }
}

/// A DOCX with two sections — Letter landscape, then A4 portrait — is copied as one section on
/// the last section's paper, and the review says that the first section's paper is not used.
#[test]
fn g129_docx_copy_discloses_that_only_the_last_section_paper_is_used() {
    let folder = tempfile::tempdir().unwrap();
    let first = r#"<w:p><w:pPr><w:sectPr><w:pgSz w:w="15840" w:h="12240" w:orient="landscape"/></w:sectPr></w:pPr><w:r><w:t>첫 구역 문단</w:t></w:r></w:p>"#;
    let body = format!("{first}{}", paragraphs(&["둘째 구역 문단"]));
    let xml = document(&body, r#"<w:pgSz w:w="11906" w:h="16838"/>"#);
    let (source, target, _, review) = copy(folder.path(), "two-sections", &xml);
    let a4 = SectionPageSetup { paper_width: PageLength(11_906 * 5), paper_height: PageLength(16_838 * 5), ..default_paper() };
    assert_eq!(review.paper(), Some(a4));
    assert_eq!(review.report()["source_sections"], 2);
    let losses = review.detailed_losses();
    assert!(losses.iter().any(|loss| loss == "The DOCX has 2 sections; only the last section's paper size and orientation are used, and section breaks are omitted."),
        "{losses:?}");

    // One section, the paragraphs of both source sections in order, on the last section's paper.
    docx_copy::save(&source, &target, review.source_hash()).unwrap();
    let mut editor = open();
    let version = editor.open_file(target).unwrap();
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 0 }), Ok("첫 구역 문단"));
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 1 }), Ok("둘째 구역 문단"));
    assert_paper(&editor, version, a4, "two-sections");

    // A single-section source says nothing about sections.
    let (_, _, _, single) = copy(folder.path(), "one-section", &document(&paragraphs(&["한 구역"]), r#"<w:pgSz w:w="11906" w:h="16838"/>"#));
    assert_eq!(single.report()["source_sections"], 1);
    assert!(!single.detailed_losses().iter().any(|loss| loss.contains("sections")));
}

/// A 2×2 plain table with cells 가, 나, 다, 라 between two body paragraphs.
fn table_body() -> String {
    let cell = |text: &str| format!("<w:tc><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>");
    let table = format!(
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol/><w:gridCol/></w:tblGrid><w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>",
        cell("가"), cell("나"), cell("다"), cell("라"),
    );
    format!("{}{table}{}", paragraphs(&["표 앞 문단"]), paragraphs(&["표 뒤 문단"]))
}

/// On A5 portrait the body is narrower than the usual table width: the table is fitted to the
/// body, so the paper the review promises is the paper the saved copy has.
#[test]
fn g129_docx_table_copy_fits_the_table_to_an_a5_portrait_body() {
    let folder = tempfile::tempdir().unwrap();
    let defaults = default_paper();
    let a5 = SectionPageSetup { paper_width: PageLength(8_391 * 5), paper_height: PageLength(11_906 * 5), ..defaults };
    let body_width = a5.paper_width.0 - a5.margins.left.0 - a5.margins.right.0 - a5.margins.gutter.0;
    assert!(body_width < 32_000, "A5 portrait body ({body_width}) is narrower than the usual table width");
    let xml = document(&table_body(), r#"<w:pgSz w:w="8391" w:h="11906"/>"#);
    let (source, target, bytes, review) = copy(folder.path(), "a5-table", &xml);
    assert_eq!(review.paper(), Some(a5));
    assert_eq!(review.report()["preserved_paper"], true);
    docx_copy::save(&source, &target, review.source_hash()).unwrap();
    assert_eq!(fs::read(&source).unwrap(), bytes);

    let mut editor = open();
    let version = editor.open_file(target).unwrap();
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 0 }), Ok("표 앞 문단"));
    let tables = editor.tables(version, Paragraph { section: 0, index: 1 }).unwrap();
    assert_eq!(tables.len(), 1);
    for (index, text) in ["가", "나", "다", "라"].into_iter().enumerate() {
        let cell = jueony_editor_native::CellParagraph {
            table: tables[0], row: (index / 2) as u16, column: (index % 2) as u16, paragraph: 0,
        };
        assert_eq!(editor.cell_paragraph(version, cell), Ok(text), "cell {index}");
    }
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 2 }), Ok("표 뒤 문단"));
    assert_paper(&editor, version, a5, "a5-table");
}

#[test]
fn g129_docx_table_copy_keeps_paragraph_table_paragraph_order_on_landscape_letter() {
    let folder = tempfile::tempdir().unwrap();
    let cell = |text: &str| format!("<w:tc><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>");
    let table = format!(
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol/><w:gridCol/></w:tblGrid><w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>",
        cell("가"), cell("나"), cell("다"), cell("라"),
    );
    let body = format!("{}{table}{}", paragraphs(&["표 앞 문단"]), paragraphs(&["표 뒤 문단"]));
    let xml = document(&body, r#"<w:pgSz w:w="15840" w:h="12240" w:orient="landscape"/>"#);
    let (source, target, bytes, review) = copy(folder.path(), "table", &xml);
    let expected = SectionPageSetup {
        paper_width: PageLength(12_240 * 5), paper_height: PageLength(15_840 * 5), orientation: PageOrientation::Landscape,
        ..default_paper()
    };
    assert_eq!(review.paper(), Some(expected));
    docx_copy::save(&source, &target, review.source_hash()).unwrap();
    assert_eq!(fs::read(&source).unwrap(), bytes);

    let mut editor = open();
    let version = editor.open_file(target).unwrap();
    // Paragraph, then the table anchored at the next paragraph with its cells row by row, then paragraph.
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 0 }), Ok("표 앞 문단"));
    let anchor = Paragraph { section: 0, index: 1 };
    let tables = editor.tables(version, anchor).unwrap();
    assert_eq!(tables.len(), 1);
    for (index, text) in ["가", "나", "다", "라"].into_iter().enumerate() {
        let cell = jueony_editor_native::CellParagraph {
            table: tables[0], row: (index / 2) as u16, column: (index % 2) as u16, paragraph: 0,
        };
        assert_eq!(editor.cell_paragraph(version, cell), Ok(text), "cell {index}");
    }
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 2 }), Ok("표 뒤 문단"));
    assert_paper(&editor, version, expected, "table");
}
