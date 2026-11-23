use crate::contracts::{DocumentEngine, DocumentError, DocumentFormat};
use crate::model::{
    DocumentPage, PageLayout, PageRect, PageTextRun, Paragraph, TextPosition, TextRange,
};
use rhwp_wrap::{
    BodyParagraph, Document, DocumentCheckpoint, DocumentEdit, EditDocumentError, NewDocument, OpenDocumentError,
    LayoutDocumentError, PageRange, ReadDocumentError,
};
use std::ops::Range;

pub(crate) struct RhwpWrap;

fn body_paragraph(paragraph: Paragraph) -> BodyParagraph {
    BodyParagraph {
        section: paragraph.section,
        paragraph: paragraph.index,
    }
}

fn page_rect(rect: rhwp_wrap::Rect) -> PageRect {
    PageRect { x: rect.x, y: rect.y, width: rect.width, height: rect.height }
}

fn edit_error(error: EditDocumentError) -> DocumentError {
    match error {
        EditDocumentError::ParagraphNotFound | EditDocumentError::InvalidRange => {
            DocumentError::InvalidRange
        }
        EditDocumentError::UnsupportedContent | EditDocumentError::InvalidTableSize => {
            DocumentError::Unsupported
        }
        EditDocumentError::EditFailed | EditDocumentError::RecoveryFailed => {
            DocumentError::EngineFailure
        }
    }
}

fn returned_caret(edit: rhwp_wrap::AppliedEdit) -> Result<TextPosition, DocumentError> {
    let caret = edit.insertion_end.ok_or(DocumentError::EngineFailure)?;
    Ok(TextPosition {
        paragraph: Paragraph {
            section: caret.paragraph.section,
            index: caret.paragraph.paragraph,
        },
        byte: caret.byte,
    })
}

impl DocumentEngine for RhwpWrap {
    type Document = Document;
    type Checkpoint = DocumentCheckpoint;

    fn create(&self) -> Result<Document, DocumentError> {
        rhwp_wrap::new_document(NewDocument::A4Portrait).map_err(|_| DocumentError::EngineFailure)
    }

    fn open(&self, bytes: &[u8]) -> Result<Document, DocumentError> {
        rhwp_wrap::open_document(bytes).map_err(|error| match error {
            OpenDocumentError::UnsupportedFormat => DocumentError::Unsupported,
            OpenDocumentError::ProtectedDocument => DocumentError::ProtectedDocument,
            OpenDocumentError::InvalidDocument => DocumentError::InvalidDocument,
            OpenDocumentError::OpenFailed => DocumentError::EngineFailure,
        })
    }

    fn checkpoint(&self, document: &mut Document) -> Result<DocumentCheckpoint, DocumentError> {
        document.checkpoint().map_err(|_| DocumentError::EngineFailure)
    }

    fn restore(&self, document: &mut Document, checkpoint: &DocumentCheckpoint) -> Result<(), DocumentError> {
        document.restore_checkpoint(checkpoint).map_err(|_| DocumentError::EngineFailure)
    }

    fn paragraph<'a>(
        &self,
        document: &'a Document,
        paragraph: Paragraph,
    ) -> Result<&'a str, DocumentError> {
        document.paragraph_text(body_paragraph(paragraph)).map_err(|error| match error {
            ReadDocumentError::ParagraphNotFound | ReadDocumentError::InvalidRange => {
                DocumentError::InvalidRange
            }
        })
    }

    fn replace(
        &self,
        document: &mut Document,
        range: TextRange,
        replacement: &str,
    ) -> Result<(), DocumentError> {
        let range = rhwp_wrap::TextRange {
            paragraph: body_paragraph(range.paragraph),
            bytes: range.bytes,
        };
        document
            .apply(DocumentEdit::ReplaceText { range, replacement })
            .map(|_| ())
            .map_err(edit_error)
    }

    fn split_paragraph(
        &self,
        document: &mut Document,
        at: TextPosition,
    ) -> Result<TextPosition, DocumentError> {
        let at = rhwp_wrap::TextPosition {
            paragraph: body_paragraph(at.paragraph),
            byte: at.byte,
        };
        returned_caret(document.apply(DocumentEdit::SplitParagraph { at }).map_err(edit_error)?)
    }

    fn join_paragraphs(
        &self,
        document: &mut Document,
        first: Paragraph,
    ) -> Result<TextPosition, DocumentError> {
        let first = body_paragraph(first);
        returned_caret(document.apply(DocumentEdit::JoinParagraphs { first }).map_err(edit_error)?)
    }

    fn encode(&self, document: &Document, format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        let format = match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        document.encode(format).map_err(|_| DocumentError::EngineFailure)
    }

    fn layout(&self, document: &Document, pages: Range<u32>) -> Result<PageLayout, DocumentError> {
        let layout = document.layout(PageRange(pages)).map_err(|error| match error {
            LayoutDocumentError::InvalidPageRange => DocumentError::InvalidPageRange,
            LayoutDocumentError::LayoutFailed => DocumentError::EngineFailure,
        })?;
        let pages = layout.pages.into_iter().map(|page| DocumentPage {
            index: page.index,
            size: page_rect(page.size),
            text: page.text.into_iter().map(|run| PageTextRun {
                text: run.text,
                bounds: page_rect(run.bounds),
                baseline_y: run.baseline_y,
                font_family: run.font_family,
                font_size: run.font_size,
            }).collect(),
            tables: page.tables.into_iter().map(page_rect).collect(),
        }).collect();
        Ok(PageLayout { total_pages: layout.total_pages, pages })
    }
}
