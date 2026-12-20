use rhwp_wrap::{
    new_document, open_document, BodyParagraph, Document, DocumentEdit, DocumentFormat, NewDocument,
    PageLength, PageMargins, PageOrientation, PageRange, PageSetupError, SectionPageSetup,
    TextPosition, TextRange,
};

const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn sample() -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: BODY, bytes: 0..0 },
        replacement: "용지 한글🙂",
    }).unwrap();
    document
}

fn custom_landscape() -> SectionPageSetup {
    SectionPageSetup {
        paper_width: PageLength(43_520),
        paper_height: PageLength(73_612),
        orientation: PageOrientation::Landscape,
        margins: PageMargins {
            left: PageLength(3_000), right: PageLength(4_000),
            top: PageLength(3_600), bottom: PageLength(6_000),
            header: PageLength(2_000), footer: PageLength(500),
            gutter: PageLength(500),
        },
    }
}

fn dips(value: u32) -> f64 {
    f64::from(value) / 75.0
}

fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!((actual - expected).abs() <= tolerance, "{actual} vs {expected}");
}

#[test]
fn exact_custom_paper_orientation_and_margins_change_layout_and_reopen() {
    let mut document = sample();
    let original = document.section_page_setup(0).unwrap();
    assert_eq!(original.oriented_size(), (PageLength(59_528), PageLength(84_186)));
    assert_eq!(original.orientation, PageOrientation::Portrait);
    let position = TextPosition { paragraph: BODY, byte: 0 };
    let before = document.caret_rect(position).unwrap();
    let setup = custom_landscape();
    assert_eq!(document.set_section_page_setup(0, setup), Ok(true));
    assert_eq!(document.section_page_setup(0), Ok(setup));
    let (width, height) = setup.oriented_size();
    let layout = document.layout(PageRange(0..1)).unwrap();
    near(layout.pages[0].size.width, dips(width.0), 0.0001);
    near(layout.pages[0].size.height, dips(height.0), 0.0001);
    let caret = document.caret_rect(position).unwrap();
    near(caret.x + dips(original.margins.left.0 + original.margins.gutter.0),
        before.x + dips(setup.margins.left.0 + setup.margins.gutter.0), 0.03);
    near(caret.y + dips(original.margins.top.0 + original.margins.header.0),
        before.y + dips(setup.margins.top.0 + setup.margins.header.0), 0.03);

    for format in FORMATS {
        let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.section_page_setup(0), Ok(setup));
        assert_eq!(reopened.paragraph_text(BODY).unwrap(), "용지 한글🙂");
        let layout = reopened.layout(PageRange(0..1)).unwrap();
        near(layout.pages[0].size.width, dips(width.0), 0.0001);
        near(layout.pages[0].size.height, dips(height.0), 0.0001);
        assert_eq!(reopened.set_section_page_setup(0, original), Ok(true), "{format:?}");
        assert_eq!(reopened.section_page_setup(0), Ok(original));
    }
}

#[test]
fn collapsed_body_and_unsupported_structure_preserve_document_bytes() {
    let mut document = sample();
    let current = document.section_page_setup(0).unwrap();
    assert_eq!(document.section_page_setup(1), Err(PageSetupError::SectionNotFound));
    assert_eq!(document.set_section_page_setup(1, current), Err(PageSetupError::SectionNotFound));
    let before = FORMATS.map(|format| document.encode(format).unwrap());
    assert_eq!(document.set_section_page_setup(0, current), Ok(false));

    let mut invalid = current;
    invalid.paper_width = PageLength(0);
    assert_eq!(document.set_section_page_setup(0, invalid), Err(PageSetupError::InvalidGeometry));
    let mut invalid = current;
    invalid.margins.gutter = PageLength(u32::MAX);
    assert_eq!(document.set_section_page_setup(0, invalid), Err(PageSetupError::InvalidGeometry));
    let mut invalid = current;
    invalid.margins.header = PageLength(current.paper_height.0
        - current.margins.top.0 - current.margins.bottom.0 - current.margins.footer.0);
    assert_eq!(document.set_section_page_setup(0, invalid), Err(PageSetupError::InvalidGeometry));
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);

    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: BODY, byte: "용지 한글🙂".len() },
        rows: 1, columns: 1,
    }).unwrap();
    // A section that holds a table takes new paper, and keeps the table and the text.
    assert_eq!(document.set_section_page_setup(0, custom_landscape()), Ok(true));
    for format in FORMATS {
        let reopened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.section_page_setup(0), Ok(custom_landscape()), "{format:?}");
        assert_eq!(reopened.paragraph_text(BODY).unwrap(), "용지 한글🙂", "{format:?}");
        assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages[0].table_cells.len(), 1, "{format:?}");
    }
}
