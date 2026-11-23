use crate::model::{
    BodyCaretRect, BodyCharacterFormat, BodyUnderline, CellParagraph, CellTextPosition, CellTextRange,
    CharacterFormat, DocumentSourceLocation, HeaderFooterAddress, HeaderFooterKind, HeaderFooterPages,
    PageCaretRect, PageLayout, PageLength, Paragraph, ParagraphAlignment, ParagraphGeometry, ParagraphNumbering, ParagraphTabs,
    SectionPageSetup, TableAddress, TableColumnSide, TableDimensions, TextPosition, TextRange,
};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentFormat {
    Hwp,
    Hwpx,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentError {
    DocumentNotFound,
    StaleVersion,
    InvalidRange,
    TooManyMatches,
    InvalidPageRange,
    InvalidPageGeometry,
    InvalidTableWidth,
    InvalidPoint,
    Unsupported,
    InvalidDocument,
    InvalidImage,
    HeaderFooterAlreadyDeclared,
    TableColumnWouldChangeLayout,
    TableCreationWouldChangeLayout,
    ImageLimit,
    ProtectedDocument,
    EngineFailure,
    HistoryUnavailable,
    DocumentIdExhausted,
    RevisionExhausted,
}

pub(crate) trait DocumentEngine {
    type Document;
    type Checkpoint;

    fn create(&self) -> Result<Self::Document, DocumentError>;
    fn open(&self, bytes: &[u8]) -> Result<Self::Document, DocumentError>;

    fn checkpoint(&self, document: &mut Self::Document) -> Result<Self::Checkpoint, DocumentError>;

    fn restore(
        &self,
        document: &mut Self::Document,
        checkpoint: &Self::Checkpoint,
    ) -> Result<(), DocumentError>;

    fn paragraph<'a>(
        &self,
        document: &'a Self::Document,
        paragraph: Paragraph,
    ) -> Result<&'a str, DocumentError>;

    fn editable_body_paragraphs<'a>(
        &self,
        document: &'a Self::Document,
    ) -> impl Iterator<Item = (Paragraph, &'a str)> + 'a;

    fn paragraph_alignment(&self, document: &Self::Document, paragraph: Paragraph) -> Result<ParagraphAlignment, DocumentError>;

    fn set_paragraph_alignment(
        &self, document: &mut Self::Document, paragraph: Paragraph, alignment: ParagraphAlignment,
    ) -> Result<bool, DocumentError>;

    fn paragraph_geometry(&self, _: &Self::Document, _: Paragraph) -> Result<ParagraphGeometry, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_geometry(
        &self, _: &mut Self::Document, _: Paragraph, _: ParagraphGeometry,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_style(&self, _: &Self::Document, _: Paragraph) -> Result<u8, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_style(
        &self, _: &mut Self::Document, _: Paragraph, _: u8,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_numbering(&self, _: &Self::Document, _: Paragraph) -> Result<Option<ParagraphNumbering>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_numbering(
        &self, _: &mut Self::Document, _: Paragraph, _: Option<ParagraphNumbering>,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_tabs(&self, _: &Self::Document, _: Paragraph) -> Result<ParagraphTabs, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_tabs(
        &self, _: &mut Self::Document, _: Paragraph, _: ParagraphTabs,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn source_locations<'a>(
        &self,
        document: &'a Self::Document,
    ) -> impl Iterator<Item = DocumentSourceLocation> + 'a;

    fn source_text<'a>(
        &self,
        document: &'a Self::Document,
        location: DocumentSourceLocation,
    ) -> Result<&'a str, DocumentError>;

    // On failure the open document retains its original contents.
    fn replace(
        &self,
        document: &mut Self::Document,
        range: TextRange,
        replacement: &str,
    ) -> Result<(), DocumentError>;

    // Disjoint ranges refer to the original document. On failure all ranges retain their text.
    fn replace_body_ranges(
        &self,
        document: &mut Self::Document,
        ranges: &[TextRange],
        replacement: &str,
    ) -> Result<usize, DocumentError>;

    fn split_paragraph(
        &self,
        document: &mut Self::Document,
        at: TextPosition,
    ) -> Result<TextPosition, DocumentError>;

    fn join_paragraphs(
        &self,
        document: &mut Self::Document,
        first: Paragraph,
    ) -> Result<TextPosition, DocumentError>;

    fn insert_table(
        &self,
        document: &mut Self::Document,
        at: TextPosition,
        rows: u16,
        columns: u16,
    ) -> Result<(), DocumentError>;

    /// Creates one table and returns its current address, dimensions, and exact width.
    /// On failure the open document retains its original contents.
    fn insert_table_with_width(
        &self,
        document: &mut Self::Document,
        at: TextPosition,
        rows: u16,
        columns: u16,
        width: PageLength,
    ) -> Result<(TableAddress, TableDimensions, PageLength), DocumentError>;

    fn insert_inline_png(
        &self, document: &mut Self::Document, at: TextPosition, width: PageLength, height: PageLength, png: &[u8],
    ) -> Result<(), DocumentError>;

    fn header_footers(&self, document: &Self::Document, section: usize) -> Result<Vec<HeaderFooterAddress>, DocumentError>;

    fn create_header_footer(
        &self, document: &mut Self::Document, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages,
    ) -> Result<HeaderFooterAddress, DocumentError>;

    fn header_footer_text<'a>(
        &self, document: &'a Self::Document, address: HeaderFooterAddress,
    ) -> Result<&'a str, DocumentError>;

    fn replace_header_footer_text(
        &self, document: &mut Self::Document, address: HeaderFooterAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<bool, DocumentError>;

    fn tables(
        &self,
        document: &Self::Document,
        anchor: Paragraph,
    ) -> Result<Vec<TableAddress>, DocumentError>;

    fn insert_table_row(
        &self,
        document: &mut Self::Document,
        table: TableAddress,
        row: u16,
    ) -> Result<TableDimensions, DocumentError>;

    /// Returns the new column index and table dimensions. On failure the document is unchanged.
    fn insert_table_column(
        &self,
        document: &mut Self::Document,
        table: TableAddress,
        selected_column: u16,
        side: TableColumnSide,
    ) -> Result<(u16, TableDimensions), DocumentError>;

    fn cell_paragraph<'a>(
        &self,
        document: &'a Self::Document,
        address: CellParagraph,
    ) -> Result<&'a str, DocumentError>;

    /// Returns the caret and whether the engine changed the document.
    fn replace_cell_text(
        &self,
        document: &mut Self::Document,
        range: CellTextRange,
        replacement: &str,
    ) -> Result<(CellTextPosition, bool), DocumentError>;

    fn cell_caret_rect(
        &self,
        document: &Self::Document,
        at: CellTextPosition,
    ) -> Result<PageCaretRect, DocumentError>;

    fn hit_test_cell(
        &self,
        document: &Self::Document,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<CellTextPosition>, DocumentError>;

    fn encode(
        &self,
        document: &Self::Document,
        format: DocumentFormat,
    ) -> Result<Vec<u8>, DocumentError>;

    fn layout(
        &self,
        document: &Self::Document,
        pages: Range<u32>,
    ) -> Result<PageLayout, DocumentError>;

    fn pdf(&self, document: &Self::Document, pages: Range<u32>) -> Result<Vec<u8>, DocumentError>;

    fn section_page_setup(&self, document: &Self::Document, section: usize) -> Result<SectionPageSetup, DocumentError>;

    fn set_section_page_setup(
        &self,
        document: &mut Self::Document,
        section: usize,
        setup: SectionPageSetup,
    ) -> Result<bool, DocumentError>;

    fn caret_rect(&self, document: &Self::Document, at: TextPosition) -> Result<BodyCaretRect, DocumentError>;

    fn hit_test_body(
        &self,
        document: &Self::Document,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<TextPosition>, DocumentError>;

    fn set_body_character_format(
        &self,
        document: &mut Self::Document,
        range: TextRange,
        format: CharacterFormat,
    ) -> Result<bool, DocumentError>;

    fn body_character_format_at(
        &self,
        document: &Self::Document,
        at: TextPosition,
    ) -> Result<BodyCharacterFormat, DocumentError>;

    fn body_underline_at(&self, document: &Self::Document, at: TextPosition) -> Result<BodyUnderline, DocumentError>;

    fn set_body_underline(
        &self,
        document: &mut Self::Document,
        range: TextRange,
        enabled: bool,
    ) -> Result<bool, DocumentError>;

    fn body_font_ids_at(&self, _: &Self::Document, _: TextPosition) -> Result<[u16; 7], DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn font_declarations(&self, _: &Self::Document, _: usize) -> Result<Vec<(u16, String)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_body_font_ids(
        &self,
        _: &mut Self::Document,
        _: TextRange,
        _: [u16; 7],
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }
}
