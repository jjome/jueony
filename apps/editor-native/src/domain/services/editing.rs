use crate::TableDateStep;
use crate::memo_editing::{BodyMemo, BodyMemoAddress};
use crate::note_editing::{BodyNoteCreationReceipt, BodyNoteKind};
use crate::field_editing::{BodyField, BodyFieldAddress};
use crate::bookmark_editing::{BodyBookmark, BodyBookmarkAddress, BodyBookmarkReceipt};
use crate::model::{ParagraphTabs};
use crate::contracts::{DocumentEngine, DocumentError, DocumentFormat};
use crate::history::{Direction, History};
use crate::model::{
    BodyObjectAddress, BodyObjectStory, ReplaceBodyObjectText,
    BodyCaretRect, BodyCharacterFormat, BodyReplacementReceipt, BodyTextMatches, BodyUnderline, CellEditReceipt,
    CellParagraph, CellTextPosition, CellTextRange, DocumentId, DocumentSourceLocation, DocumentVersion,
    EditReceipt, FormatBodyText, HeaderFooterAddress, HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate, HeaderFooterReceipt,
    PageCaretRect, PageLayout, PageLength, Paragraph, ParagraphAlignment, ParagraphBreaking, ParagraphGeometry, ParagraphOptions, ParagraphNumbering, ReplaceCellText,
    ReplaceHeaderFooterText, ReplaceText, SectionPageSetup,
    TableAddress, TableColumnReceipt, TableColumnSide, TableCreationReceipt, TableRowReceipt, TextPosition,
    TextRange,
};
use std::ops::Range;

#[path = "body_paste.rs"]
mod body_paste;
#[path = "cell_find.rs"]
pub(crate) mod cell_find;
#[path = "nested_cell_find.rs"]
pub(crate) mod nested_cell_find;
#[path = "recipe_extension_edits.rs"]
mod recipe_extension_edits;
#[path = "section_tool_edits.rs"]
mod section_tool_edits;
// N040: one undoable form fill across the body, cells and header/footer paragraphs.
#[path = "form_fill_edits.rs"]
pub(crate) mod form_fill_edits;
#[path = "story_screen_edits.rs"]
mod story_screen_edits;
// N012: undoable character style definition edits.
#[path = "character_style_definition.rs"]
mod character_style_definition;
#[path = "gallery_before_save.rs"]
mod gallery_before_save;
#[path = "cell_looks_edits.rs"]
mod cell_looks_edits;
#[path = "security_edits.rs"]
mod security_edits;
// 문단 번호, 글머리표 and 개요 over a block as one edit.
#[path = "paragraph_list_edits.rs"]
mod paragraph_list_edits;
// 변경 내용 추적 and the versions kept in the document.
#[path = "tracking_edits.rs"]
mod tracking_edits;
#[path = "story_edits.rs"]
mod story_edits;

const MAX_BODY_MATCHES: usize = 4096;

/// What typing `request` into a cell paragraph whose text is `text` changes, if anything.
fn cell_text_change(text: &str, request: &ReplaceCellText<'_>) -> Option<crate::TextChange> {
    (text.get(request.range.bytes.clone()) != Some(request.replacement)).then(|| crate::TextChange::in_paragraph(
        DocumentSourceLocation::Cell(request.range.paragraph), request.range.bytes.clone(), request.replacement.len(),
    ))
}

pub(crate) struct Editing<E> {
    engine: E,
}

/// How many revisions' text changes a document keeps for caret history (Ctrl+=).
const TEXT_CHANGE_LIMIT: usize = 256;

pub(crate) struct OpenDocument<D, C> {
    document: D,
    version: DocumentVersion,
    history: History<C>,
    /// The text changes known for recent revisions, oldest first, by the revision they made.
    text_changes: std::collections::VecDeque<(u64, Vec<crate::TextChange>)>,
    #[cfg(windows)]
    content_read_only: bool,
    #[cfg(windows)]
    pub(crate) edit_policy: Option<(Option<std::path::PathBuf>, std::path::PathBuf)>,
}

/// Replaces `changes`, given last first so that the places before them stand, and counts those
/// made. A match the engine cannot rewrite, such as one that covers an object, is left alone.
fn replace_each<'a, E: DocumentEngine>(
    engine: &E, document: &mut E::Document, changes: impl Iterator<Item = (&'a TextRange, &'a str)>,
) -> usize {
    changes.filter(|(range, text)| {
        engine.paragraph(document, range.paragraph).ok().and_then(|old| old.get(range.bytes.clone())) != Some(*text)
            && engine.replace(document, (*range).clone(), text).is_ok()
    }).count()
}

impl<D, C> OpenDocument<D, C> {
    #[cfg(windows)]
    pub(crate) fn seal_content(&mut self) {
        self.content_read_only = true;
    }

    /// Undoes `seal_content` once the document's 쓰기 암호 was given.
    #[cfg(windows)]
    pub(crate) fn unseal_content(&mut self) {
        self.content_read_only = false;
    }

    #[cfg(windows)]
    pub(crate) fn content_read_only(&self) -> bool {
        self.content_read_only
    }

    #[cfg(windows)]
    pub(crate) fn hold_edit_policy(&self) -> Result<Option<crate::workspaces::WorkspaceEditHold>, DocumentError> {
        if self.content_read_only { return Err(DocumentError::ProtectedDocument); }
        let Some((profile, path)) = &self.edit_policy else { return Ok(None) };
        let profile = profile.as_ref().ok_or(DocumentError::ProtectedDocument)?;
        crate::workspaces::hold_document_edit(profile, path).map_err(|_| DocumentError::ProtectedDocument)
    }

    #[cfg(windows)]
    pub(crate) fn history_availability(&self) -> (bool, bool) {
        if self.version.next().is_none() {
            return (false, false);
        }
        (
            self.history.target(Direction::Undo).is_some(),
            self.history.target(Direction::Redo).is_some(),
        )
    }

    /// [`crate::Jueony::history_place`].
    pub(crate) fn history_place(&self) -> (u64, Option<u64>) {
        self.history.place()
    }

    pub(crate) fn document(&self) -> &D { &self.document }

    /// Records what the edit from `before` to the current revision did to the text. Nothing is
    /// recorded when the edit changed nothing.
    pub(crate) fn describe_edit(&mut self, before: DocumentVersion, changes: Vec<crate::TextChange>) {
        if self.version == before || changes.is_empty() {
            return;
        }
        self.history.describe_last_edit(changes.clone());
        self.push_text_changes(changes);
    }

    fn push_text_changes(&mut self, changes: Vec<crate::TextChange>) {
        if self.text_changes.len() == TEXT_CHANGE_LIMIT {
            self.text_changes.pop_front();
        }
        self.text_changes.push_back((self.version.revision, changes));
    }

    /// The known text changes after `since`, in the order they were made. Revisions whose
    /// changes are unknown (formatting, objects, older than the kept ones) add nothing.
    pub(crate) fn text_changes_since(&self, since: DocumentVersion) -> Vec<crate::TextChange> {
        if since.document != self.version.document {
            return Vec::new();
        }
        self.text_changes.iter()
            .filter(|(revision, _)| *revision > since.revision && *revision <= self.version.revision)
            .flat_map(|(_, changes)| changes.iter().copied())
            .collect()
    }

    pub(crate) fn version(&self) -> DocumentVersion {
        self.version
    }

    #[cfg(windows)]
    pub(crate) fn engine_document(&self) -> &D {
        &self.document
    }
}

type EngineDocument<E> = OpenDocument<<E as DocumentEngine>::Document, <E as DocumentEngine>::Checkpoint>;

impl<E: DocumentEngine> Editing<E> {
    pub(crate) fn new(engine: E) -> Self {
        Self { engine }
    }

    /// The injected engine, for contract queries that need no revision or history.
    pub(crate) fn engine(&self) -> &E {
        &self.engine
    }

    pub(crate) fn paragraph_tabs(
        &self, document: &EngineDocument<E>, paragraph: Paragraph,
    ) -> Result<ParagraphTabs, DocumentError> {
        self.engine.paragraph_tabs(&document.document, paragraph)
    }

    pub(crate) fn set_paragraph_tabs(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph,
        tabs: ParagraphTabs,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_tabs(doc, paragraph, tabs).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn paragraph_style(
        &self, document: &EngineDocument<E>, paragraph: Paragraph,
    ) -> Result<u8, DocumentError> {
        self.engine.paragraph_style(&document.document, paragraph)
    }

    pub(crate) fn next_paragraph_style(&self, document: &EngineDocument<E>, style: u8) -> Result<Option<u8>, DocumentError> {
        self.engine.next_paragraph_style(&document.document, style)
    }

    pub(crate) fn set_next_paragraph_style(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, style: u8, next: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_next_paragraph_style(doc, style, next).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn paragraph_style_declarations(&self, document: &EngineDocument<E>) -> Result<Vec<(u8, String)>, DocumentError> {
        self.engine.paragraph_style_declarations(&document.document)
    }

    pub(crate) fn delete_unused_character_style(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion, id: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if doc.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(doc, |engine, doc| engine.delete_unused_character_style(doc, id))
            .map(|(version, ())| version)
    }

    pub(crate) fn delete_unused_paragraph_style(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion, id: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if doc.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(doc, |engine, doc| engine.delete_unused_paragraph_style(doc, id))
            .map(|(version, ())| version)
    }

    pub(crate) fn move_paragraph_style(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion, from: u8, to: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if doc.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(doc, |engine, doc| {
            engine.move_paragraph_style(doc, from, to).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn nested_leaf_style_alignment(
        &self, document: &EngineDocument<E>, address: &crate::NestedCellAddress, id: u8,
    ) -> Result<(u16, crate::ParagraphAlignment), DocumentError> {
        self.engine.nested_leaf_style_alignment(&document.document, address, id)
    }

    pub(crate) fn set_nested_leaf_style_alignment(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: &crate::NestedCellAddress,
        id: u8, shape: u16, value: crate::ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_nested_leaf_style_alignment(document, address, id, shape, value)
                .map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn plain_body_style_alignment(
        &self, document: &EngineDocument<E>, id: u8,
    ) -> Result<(u16, crate::ParagraphAlignment), DocumentError> {
        self.engine.plain_body_style_alignment(&document.document, id)
    }

    pub(crate) fn set_plain_body_style_alignment(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, id: u8,
        shape: u16, alignment: crate::ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_plain_body_style_alignment(document, id, shape, alignment)
                .map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn rename_character_style(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, id: u8, name: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.rename_character_style(document, id, name).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn rename_paragraph_style(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, id: u8, name: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.rename_paragraph_style(document, id, name).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn character_style_declarations(&self, document: &EngineDocument<E>) -> Result<Vec<(u8, String)>, DocumentError> {
        self.engine.character_style_declarations(&document.document)
    }

    pub(crate) fn apply_character_style(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        selection: crate::CharacterStyleSelection, style: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.apply_character_style(document, selection, style)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn create_body_character_style(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: crate::TextRange, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, doc| engine.create_body_character_style(doc, range, name))
    }

    pub(crate) fn create_paragraph_style(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, source: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, doc| engine.create_paragraph_style(doc, source, name))
    }

    #[cfg(windows)]
    pub(crate) fn import_portable_styles(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        styles: &crate::model::PortableStyles, saved_format: Option<DocumentFormat>,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, doc| engine.import_portable_styles(doc, styles, saved_format))
    }

    pub(crate) fn import_paragraph_style(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, source_bytes: &[u8],
        style: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let source = self.engine.open(source_bytes)?;
        self.record_change(document, |engine, doc| engine.import_paragraph_style(doc, &source, style, name))
    }

    pub(crate) fn import_character_style(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, source_bytes: &[u8],
        style: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let source = self.engine.open(source_bytes)?;
        self.record_change(document, |engine, doc| engine.import_character_style(doc, &source, style, name))
    }

    pub(crate) fn paragraph_style_copy(
        &self, source: &EngineDocument<E>, style: u8, name: &str,
    ) -> Result<(Vec<u8>, u8), DocumentError> {
        let blank = self.engine.create()?;
        let blank_bytes = self.engine.encode(&blank, DocumentFormat::Hwpx)?;
        let mut copy = self.engine.open(&blank_bytes)?;
        let id = self.engine.import_paragraph_style(&mut copy, &source.document, style, name)?;
        let bytes = self.engine.encode(&copy, DocumentFormat::Hwpx)?;
        let reopened = self.engine.open(&bytes)?;
        if !self.engine.paragraph_style_declarations(&reopened)?.iter()
            .any(|(candidate, label)| *candidate == id && label == name)
        {
            return Err(DocumentError::EngineFailure);
        }
        Ok((bytes, id))
    }

    pub(crate) fn character_style_copy(
        &self, source: &EngineDocument<E>, style: u8, name: &str,
    ) -> Result<(Vec<u8>, u8), DocumentError> {
        let blank = self.engine.create()?;
        let blank_bytes = self.engine.encode(&blank, DocumentFormat::Hwpx)?;
        let mut copy = self.engine.open(&blank_bytes)?;
        let id = self.engine.import_character_style(&mut copy, &source.document, style, name)?;
        let bytes = self.engine.encode(&copy, DocumentFormat::Hwpx)?;
        let reopened = self.engine.open(&bytes)?;
        if !self.engine.character_style_declarations(&reopened)?.iter()
            .any(|(candidate, label)| *candidate == id && label == name)
        {
            return Err(DocumentError::EngineFailure);
        }
        Ok((bytes, id))
    }

    pub(crate) fn set_paragraph_style(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph,
        style_id: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_style(doc, paragraph, style_id).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_paragraph_style_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph,
        style: u8, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.set_paragraph_style(doc, paragraph, style)
        }, publish)
    }

    pub(crate) fn paragraph_alignment(
        &self, document: &EngineDocument<E>, paragraph: Paragraph,
    ) -> Result<ParagraphAlignment, DocumentError> {
        self.engine.paragraph_alignment(&document.document, paragraph)
    }

    pub(crate) fn set_paragraph_alignment(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph,
        alignment: ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_alignment(doc, paragraph, alignment).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_percent_line_spacing(
        &self, document: &EngineDocument<E>, paragraph: Paragraph,
    ) -> Result<i32, DocumentError> {
        self.engine.body_percent_line_spacing(&document.document, paragraph)
    }

    pub(crate) fn set_body_percent_line_spacing(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph, percent: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_body_percent_line_spacing(doc, paragraph, percent).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn paragraph_geometry(
        &self, document: &EngineDocument<E>, paragraph: Paragraph,
    ) -> Result<ParagraphGeometry, DocumentError> {
        self.engine.paragraph_geometry(&document.document, paragraph)
    }

    pub(crate) fn set_paragraph_geometry(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph,
        geometry: ParagraphGeometry,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_geometry(doc, paragraph, geometry).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn paragraph_breaking(
        &self, document: &EngineDocument<E>, paragraph: Paragraph,
    ) -> Result<ParagraphBreaking, DocumentError> {
        self.engine.paragraph_breaking(&document.document, paragraph)
    }

    pub(crate) fn set_paragraph_breaking(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph,
        breaking: ParagraphBreaking,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_breaking(doc, paragraph, breaking).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn paragraph_rtl(&self, document: &EngineDocument<E>, paragraph: Paragraph) -> Result<bool, DocumentError> {
        self.engine.paragraph_rtl(&document.document, paragraph)
    }

    pub(crate) fn set_paragraph_rtl(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph, rtl: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_rtl(doc, paragraph, rtl).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn paragraph_options(
        &self, document: &EngineDocument<E>, paragraph: Paragraph,
    ) -> Result<ParagraphOptions, DocumentError> {
        self.engine.paragraph_options(&document.document, paragraph)
    }

    pub(crate) fn set_paragraph_options(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph,
        options: ParagraphOptions,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_options(doc, paragraph, options).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn paragraph_numbering_definition_count(&self, document: &EngineDocument<E>) -> u16 {
        self.engine.paragraph_numbering_definition_count(&document.document)
    }

    pub(crate) fn set_contiguous_paragraph_geometries(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        first: Paragraph, geometries: &[ParagraphGeometry],
    ) -> Result<DocumentVersion, DocumentError> {
        if geometries.len() < 2 {
            return Err(DocumentError::InvalidRange);
        }
        let last = first.index.checked_add(geometries.len() - 1).ok_or(DocumentError::InvalidRange)?;
        self.publish_recorded_edit(document, version, |engine, doc| {
            let mut changed = false;
            for (index, &geometry) in (first.index..=last).zip(geometries) {
                changed |= engine.set_paragraph_geometry(doc, Paragraph { index, ..first }, geometry)?;
            }
            Ok(changed)
        }, || Ok::<(), DocumentError>(()))?
    }

    pub(crate) fn basic_numbering_is_supported(&self, document: &EngineDocument<E>, paragraph: Paragraph) -> bool {
        self.engine.basic_numbering_is_supported(&document.document, paragraph)
    }

    pub(crate) fn cloneable_basic_numberings(&self, document: &EngineDocument<E>) -> Result<Vec<u16>, DocumentError> {
        self.engine.cloneable_basic_numberings(&document.document)
    }

    pub(crate) fn clone_basic_numbering(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph, source: u16, level: u8,
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.clone_basic_numbering(doc, paragraph, source, level).map(|id| (id, true))
        })
    }

    pub(crate) fn create_basic_numbering(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph,
        numbering: crate::BasicNumbering,
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.create_basic_numbering(doc, paragraph, numbering).map(|id| (id, true))
        })
    }

    pub(crate) fn paragraph_outline(
        &self, document: &EngineDocument<E>, paragraph: Paragraph,
    ) -> Result<crate::ParagraphOutline, DocumentError> {
        self.engine.paragraph_outline(&document.document, paragraph)
    }

    pub(crate) fn set_paragraph_outline(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph, level: Option<u8>,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_outline(doc, paragraph, level).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn new_basic_bullet_characters(
        &self, document: &EngineDocument<E>, paragraph: Paragraph,
    ) -> Result<Vec<char>, DocumentError> {
        self.engine.new_basic_bullet_characters(&document.document, paragraph)
    }

    pub(crate) fn create_basic_bullet(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph, character: char,
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.create_basic_bullet(doc, paragraph, character).map(|id| (id, true))
        })
    }

    pub(crate) fn paragraph_solid_border(&self, document: &EngineDocument<E>, paragraph: Paragraph) -> Result<Option<[u8; 3]>, DocumentError> {
        self.engine.paragraph_solid_border(&document.document, paragraph)
    }

    pub(crate) fn set_paragraph_solid_border(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph, color: [u8; 3],
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_solid_border(doc, paragraph, color).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn paragraph_frame(&self, document: &EngineDocument<E>, paragraph: Paragraph) -> Result<crate::ParagraphFrame, DocumentError> {
        self.engine.paragraph_frame(&document.document, paragraph)
    }

    pub(crate) fn set_paragraph_frame(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph, frame: crate::ParagraphFrame,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_frame(doc, paragraph, frame).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn paragraph_solid_background(
        &self, document: &EngineDocument<E>, paragraph: Paragraph,
    ) -> Result<Option<[u8; 3]>, DocumentError> {
        self.engine.paragraph_solid_background(&document.document, paragraph)
    }

    pub(crate) fn set_paragraph_solid_background(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph, color: [u8; 3],
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_solid_background(doc, paragraph, color).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    /// A016: removes the solid background (`border` false) or the border (`border` true).
    pub(crate) fn clear_paragraph_decoration(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph, border: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            let changed = if border {
                engine.clear_paragraph_solid_border(doc, paragraph)
            } else {
                engine.clear_paragraph_solid_background(doc, paragraph)
            };
            changed.map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn paragraph_bullet_declarations(&self, document: &EngineDocument<E>) -> Vec<(u16, char)> {
        self.engine.paragraph_bullet_declarations(&document.document)
    }

    pub(crate) fn paragraph_numbering_previews(&self, document: &EngineDocument<E>) -> Vec<(u16, String)> {
        self.engine.paragraph_numbering_previews(&document.document)
    }

    pub(crate) fn section_settings(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<crate::SectionSettings, DocumentError> {
        self.engine.section_settings(&document.document, section)
    }

    pub(crate) fn presentation_sections(
        &self, document: &EngineDocument<E>,
    ) -> Result<Vec<Option<crate::Presentation>>, DocumentError> {
        self.engine.presentation_sections(&document.document)
    }

    pub(crate) fn presentation_asset(&self, document: &EngineDocument<E>, id: u16) -> Option<Vec<u8>> {
        self.engine.presentation_asset(&document.document, id)
    }

    /// 프레젠테이션 설정을 한 번의 되돌리기 단계로 쓴다. 바뀐 것이 없으면 판을 그대로 둔다.
    pub(crate) fn set_presentation_sections(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, sections: std::ops::Range<usize>,
        value: Option<crate::Presentation>, assets: Vec<crate::PresentationAsset>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_presentation_sections(document, sections, value, assets)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 프레젠테이션 범위: `chosen[i]`인 구역만 프레젠테이션 구역으로 남긴다. 새로 고른 구역에는
    /// `added`를 쓰고 빠진 구역의 설정은 지우며, 그대로인 구역은 건드리지 않는다. 한 번의 되돌리기
    /// 단계이고, 중간에 실패하면 처음 상태로 돌린다.
    pub(crate) fn set_presentation_range(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, chosen: Vec<bool>, added: crate::Presentation,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let stored = engine.presentation_sections(document)?;
            if stored.len() != chosen.len() {
                return Err(DocumentError::InvalidRange);
            }
            let start = engine.checkpoint(document)?;
            let mut changed = false;
            for (index, (stored, keep)) in stored.iter().zip(&chosen).enumerate() {
                let value = match (stored.is_some(), *keep) {
                    (false, true) => Some(added.clone()),
                    (true, false) => None,
                    _ => continue,
                };
                match engine.set_presentation_sections(document, index..index + 1, value, Vec::new()) {
                    Ok(done) => changed |= done,
                    Err(error) => {
                        let _ = engine.restore(document, &start);
                        return Err(error);
                    }
                }
            }
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 구역 설정을 한 번의 되돌리기 단계로 쓴다. 바뀐 것이 없으면 판을 그대로 둔다.
    pub(crate) fn set_section_settings(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize,
        settings: crate::SectionSettings,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_settings(document, section, settings)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 구역 설정의 '선택된 구역'을 한 번의 되돌리기 단계로 쓴다.
    pub(crate) fn set_selected_sections_settings(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, first: usize, last: usize,
        settings: crate::SectionSettings,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_selected_sections_settings(document, first, last, settings)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn text_direction(
        &self, document: &EngineDocument<E>, target: &crate::TextDirectionTarget,
    ) -> Result<(crate::TextDirection, bool), DocumentError> {
        self.engine.text_direction(&document.document, target)
    }

    /// 글자 방향 in one undo step; also the start of the section made for it, if one was.
    pub(crate) fn set_text_direction(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, target: &crate::TextDirectionTarget,
        direction: crate::TextDirection, vertical_headers: bool,
    ) -> Result<(DocumentVersion, Option<TextPosition>), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_text_direction(document, target, direction, vertical_headers).map(|(changed, caret)| (caret, changed))
        })
    }

    /// 구역 설정의 '선택된 문자열'을 한 번의 되돌리기 단계로 쓴다. 캐럿은 새 구역의 처음이다.
    pub(crate) fn set_selected_text_section_settings(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, start: TextPosition, end: TextPosition,
        settings: crate::SectionSettings,
    ) -> Result<EditReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| {
            engine.set_selected_text_section_settings(document, start, end, settings)
        })?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn paragraph_bullet(&self, document: &EngineDocument<E>, paragraph: Paragraph) -> Result<Option<u16>, DocumentError> {
        self.engine.paragraph_bullet(&document.document, paragraph)
    }

    pub(crate) fn set_paragraph_bullet(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph,
        definition: Option<u16>,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_bullet(doc, paragraph, definition).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn paragraph_numbering(
        &self, document: &EngineDocument<E>, paragraph: Paragraph,
    ) -> Result<Option<ParagraphNumbering>, DocumentError> {
        self.engine.paragraph_numbering(&document.document, paragraph)
    }

    pub(crate) fn set_paragraph_numbering(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph,
        numbering: Option<ParagraphNumbering>,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, doc| {
            engine.set_paragraph_numbering(doc, paragraph, numbering).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn create(&self, id: DocumentId) -> Result<EngineDocument<E>, DocumentError> {
        self.create_from(id, self.engine.create()?)
    }

    pub(crate) fn create_from(&self, id: DocumentId, mut document: E::Document) -> Result<EngineDocument<E>, DocumentError> {
        // 한글 2024 (12-16): a document opens with its 상호 참조 showing what their targets are
        // now, and is not counted as changed for it.
        self.engine.refresh_cross_references(&mut document);
        Ok(OpenDocument {
            document,
            version: DocumentVersion::initial(id),
            history: History::new(),
            text_changes: std::collections::VecDeque::new(),
            #[cfg(windows)]
            content_read_only: false,
            #[cfg(windows)]
            edit_policy: None,
        })
    }

    pub(crate) fn open(
        &self,
        id: DocumentId,
        bytes: &[u8],
    ) -> Result<EngineDocument<E>, DocumentError> {
        self.create_from(id, self.engine.open(bytes)?)
    }

    pub(crate) fn paragraph<'a>(
        &self,
        document: &'a EngineDocument<E>,
        paragraph: Paragraph,
    ) -> Result<&'a str, DocumentError> {
        self.engine.paragraph(&document.document, paragraph)
    }

    pub(crate) fn comparison_source_table<'a>(&self, document: &'a EngineDocument<E>, max_cells: usize) -> Option<crate::model::ComparisonSourceTable<'a>> {
        self.engine.comparison_source_table(&document.document, max_cells)
    }

    pub(crate) fn source_locations<'a>(
        &'a self,
        document: &'a EngineDocument<E>,
    ) -> impl Iterator<Item = DocumentSourceLocation> + 'a {
        self.engine.source_locations(&document.document)
    }

    pub(crate) fn source_text<'a>(
        &self,
        document: &'a EngineDocument<E>,
        location: DocumentSourceLocation,
    ) -> Result<&'a str, DocumentError> {
        self.engine.source_text(&document.document, location)
    }

    pub(crate) fn editable_body_addresses_in_section<'a>(
        &'a self, document: &'a EngineDocument<E>, section: usize,
    ) -> impl Iterator<Item = Paragraph> + 'a {
        self.engine.editable_body_addresses_in_section(&document.document, section)
    }

    pub(crate) fn find_body_text(
        &self,
        document: &EngineDocument<E>,
        needle: &str,
    ) -> Result<BodyTextMatches, DocumentError> {
        if needle.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        let ranges = self.engine.searchable_body_paragraphs(&document.document)
            .flat_map(|(paragraph, text)| crate::search::search_matches(text, needle).into_iter().map(move |bytes| {
                TextRange { paragraph, bytes }
            }));
        let mut ranges: Vec<_> = ranges.take(MAX_BODY_MATCHES + 1).collect();
        let has_more = ranges.len() > MAX_BODY_MATCHES;
        ranges.truncate(MAX_BODY_MATCHES);
        Ok(BodyTextMatches { version: document.version(), ranges, has_more })
    }

    pub(crate) fn replace_all_body_text(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        needle: &str,
        replacement: &str,
    ) -> Result<BodyReplacementReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if needle.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        if needle == replacement {
            return Ok(BodyReplacementReceipt { version, replaced: 0 });
        }
        let found = self.find_body_text(document, needle)?;
        if found.has_more {
            return Err(DocumentError::TooManyMatches);
        }
        if found.ranges.is_empty() {
            return Ok(BodyReplacementReceipt { version, replaced: 0 });
        }
        if crate::search::active_search_options().correct_particles {
            // 조사 자동 교정 gives each match its own text, so replace them one by one in one edit.
            let mut corrected = Vec::with_capacity(found.ranges.len());
            for range in &found.ranges {
                let text = self.paragraph(document, range.paragraph)?;
                let (bytes, text) = crate::search::particle_corrected(text, range.bytes.clone(), replacement);
                corrected.push((TextRange { paragraph: range.paragraph, bytes }, text));
            }
            let (next, replaced) = self.record_optional_change(document, |engine, document| {
                let count = replace_each(engine, document, corrected.iter().map(|(range, text)| (range, text.as_str())).rev());
                Ok((count, count != 0))
            })?;
            if replaced == corrected.len() {
                document.describe_edit(version, corrected.iter().rev().map(|(range, text)| crate::TextChange::in_paragraph(
                    DocumentSourceLocation::Body(range.paragraph), range.bytes.clone(), text.len(),
                )).collect());
            }
            return Ok(BodyReplacementReceipt { version: next, replaced });
        }
        if replacement.chars().any(char::is_control) {
            return Err(DocumentError::Unsupported);
        }
        let (next, replaced) = self.record_optional_change(document, |engine, document| {
            // The plain paragraphs go in one edit; a match beside an object goes on its own.
            let plain: std::collections::HashSet<_> = engine.editable_body_paragraphs(document).map(|(at, _)| (at.section, at.index)).collect();
            let (together, alone): (Vec<_>, Vec<_>) = found.ranges.iter().cloned().partition(|range| plain.contains(&(range.paragraph.section, range.paragraph.index)));
            let count = engine.replace_body_ranges(document, &together, replacement)?
                + replace_each(engine, document, alone.iter().map(|range| (range, replacement)).rev());
            Ok((count, count != 0))
        })?;
        if replaced == found.ranges.len() {
            // The matches are in document order and do not overlap: describe them last first.
            document.describe_edit(version, found.ranges.iter().rev().map(|range| crate::TextChange::in_paragraph(
                DocumentSourceLocation::Body(range.paragraph), range.bytes.clone(), replacement.len(),
            )).collect());
        }
        Ok(BodyReplacementReceipt { version: next, replaced })
    }

    pub(crate) fn replace(
        &self,
        document: &mut EngineDocument<E>,
        request: ReplaceText<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        if request.version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let text = self.paragraph(document, request.range.paragraph)?;
        if !request.range.is_valid_in(text) {
            return Err(DocumentError::InvalidRange);
        }
        if text[request.range.bytes.clone()] == *request.replacement {
            return Ok(document.version());
        }
        let next = document.version().next().ok_or(DocumentError::RevisionExhausted)?;
        #[cfg(windows)]
        let _policy = document.hold_edit_policy()?;
        let before = document.version;
        let change = crate::TextChange::in_paragraph(
            DocumentSourceLocation::Body(request.range.paragraph), request.range.bytes.clone(), request.replacement.len(),
        );
        let previous = self.engine.replace_with_checkpoint(&mut document.document, request.range, request.replacement)?;
        self.engine.record_tracked_edit(&mut document.document, &previous)?;
        document.history.record_edit(previous);
        document.version = next;
        document.describe_edit(before, vec![change]);
        Ok(next)
    }

    pub(crate) fn replace_batch(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        requests: Vec<ReplaceText<'_>>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.replace_batch_projected(document, version, requests, |_| Ok(()))
            .map(|(version, _)| version)
    }

    pub(crate) fn replace_batch_projected<T>(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        mut requests: Vec<ReplaceText<'_>>,
        project: impl FnOnce(&E::Document) -> Result<T, DocumentError>,
    ) -> Result<(DocumentVersion, Option<T>), DocumentError> {
        if version != document.version() || requests.iter().any(|request| request.version != version) {
            return Err(DocumentError::StaleVersion);
        }
        requests.sort_by_key(|request| {
            let range = &request.range;
            (range.paragraph.section, range.paragraph.index, range.bytes.start)
        });
        if requests.windows(2).any(|pair| {
            let left = &pair[0].range;
            let right = &pair[1].range;
            left.paragraph == right.paragraph
                && (left.bytes.start == right.bytes.start || left.bytes.end > right.bytes.start)
        }) {
            return Err(DocumentError::InvalidRange);
        }
        let mut changes = Vec::new();
        for request in requests {
            let text = self.paragraph(document, request.range.paragraph)?;
            let before = text.get(request.range.bytes.clone()).ok_or(DocumentError::InvalidRange)?;
            if before != request.replacement {
                changes.push(request);
            }
        }
        if changes.is_empty() {
            return Ok((version, None));
        }

        let next = version.next().ok_or(DocumentError::RevisionExhausted)?;
        #[cfg(windows)]
        let _policy = document.hold_edit_policy()?;
        let previous = self.engine.checkpoint(&mut document.document)?;
        // Right-to-left, as applied: each change leaves the offsets before it as they were.
        let described: Vec<_> = changes.iter().rev().map(|request| crate::TextChange::in_paragraph(
            DocumentSourceLocation::Body(request.range.paragraph), request.range.bytes.clone(), request.replacement.len(),
        )).collect();
        // Right-to-left keeps the remaining UTF-8 offsets anchored to the reviewed revision.
        for request in changes.into_iter().rev() {
            if let Err(error) = self.engine.replace(&mut document.document, request.range, request.replacement) {
                self.engine.restore(&mut document.document, &previous)?;
                return Err(error);
            }
        }
        self.engine.record_tracked_edit(&mut document.document, &previous)?;
        let projection = match project(&document.document) {
            Ok(value) => value,
            Err(error) => {
                self.engine.restore(&mut document.document, &previous)?;
                return Err(error);
            }
        };
        document.history.record_edit(previous);
        document.version = next;
        document.describe_edit(version, described);
        Ok((next, Some(projection)))
    }

    pub(crate) fn can_insert_page_break(&self, document: &EngineDocument<E>, at: TextPosition) -> bool {
        self.engine.can_insert_page_break(&document.document, at)
    }

    pub(crate) fn insert_page_break(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| engine.insert_page_break(document, at))?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn can_insert_column_break(&self, document: &EngineDocument<E>, at: TextPosition) -> bool {
        self.engine.can_insert_column_break(&document.document, at)
    }

    pub(crate) fn insert_document(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, bytes: &[u8],
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| engine.insert_document(document, at, bytes))?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn clip_read(
        &self, document: &EngineDocument<E>, read: crate::clip_model::ClipRead<'_>,
    ) -> Result<crate::clip_model::ClipPiece, DocumentError> {
        self.engine.clip_read(&document.document, read)
    }

    pub(crate) fn clip_edit(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, edit: crate::clip_model::ClipEdit<'_>,
    ) -> Result<(DocumentVersion, Option<crate::clip_model::ClipSpot>), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.clip_edit(document, edit))
    }

    pub(crate) fn insert_ole_object(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, storage: &[u8], width: u32, height: u32, icon: bool,
        link: bool,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| {
            let before = engine.body_ole_objects(document);
            let caret = engine.insert_ole_object(document, at, storage, width, height)?;
            if icon || link {
                let inserted = engine.body_ole_objects(document).into_iter()
                    .find(|object| object.owner.anchor == at.paragraph && object.storage == storage && !before.contains(object));
                if let Some(object) = inserted {
                    // 아이콘으로 표시: the object's picture already is its icon; the document
                    // records the display too. Without that mark it still shows the icon it stores.
                    if icon {
                        let _ = engine.set_ole_object_icon(document, object.owner, true);
                    }
                    // 연결: the document records the link too. Without that mark the storage is
                    // still OLE's link object, which opens its file when its program opens it.
                    if link {
                        let _ = engine.set_ole_object_link(document, object.owner, true);
                    }
                }
            }
            Ok(caret)
        })?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn edit_pictures(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, edit: &crate::picture_edits::PictureEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.edit_pictures(document, edit)).map(|(version, ())| version)
    }

    pub(crate) fn document_pictures(&self, document: &EngineDocument<E>) -> Vec<crate::picture_edits::DocumentPicture> {
        self.engine.document_pictures(&document.document)
    }

    pub(crate) fn picture_query(&self, document: &EngineDocument<E>, query: crate::picture_edits::PictureQuery) -> Result<Vec<u8>, DocumentError> {
        self.engine.picture_query(&document.document, query)
    }

    /// Not an edit: the version and history stay as they are.
    pub(crate) fn refresh_linked_pictures(&self, document: &mut EngineDocument<E>, folder: Option<&std::path::Path>, again: bool) -> (usize, Vec<String>) {
        self.engine.refresh_linked_pictures(&mut document.document, folder, again)
    }

    pub(crate) fn body_ole_objects(&self, document: &EngineDocument<E>) -> Vec<crate::model::BodyOleObject> {
        self.engine.body_ole_objects(&document.document)
    }

    /// 금칙 문자 사용자 설정 on stored lines, as one edit; `None` when no stored line goes against it.
    pub(crate) fn apply_line_break_rule(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
    ) -> Result<Option<DocumentVersion>, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if !self.engine.breaks_line_break_rule(&document.document) {
            return Ok(None);
        }
        self.record_change(document, |engine, document| engine.apply_line_break_rule(document))
            .map(|(version, ())| Some(version))
    }

    pub(crate) fn replace_ole_object(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, owner: crate::BodyObjectAddress, storage: &[u8], width: u32, height: u32,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.replace_ole_object(document, owner, storage, width, height))
            .map(|(version, ())| version)
    }

    /// OLE 연결's 원본 변경 and 연결 끊기: the object takes another storage and says whether that is a
    /// link, as one edit.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn relink_ole_object(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, owner: crate::BodyObjectAddress, storage: &[u8], width: u32, height: u32,
        icon: bool, link: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| {
            engine.replace_ole_object(document, owner, storage, width, height)?;
            engine.set_ole_object_icon(document, owner, icon)?;
            engine.set_ole_object_link(document, owner, link)
        }).map(|(version, ())| version)
    }

    pub(crate) fn resize_ole_object(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, owner: crate::BodyObjectAddress, width: u32, height: u32,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.resize_ole_object(document, owner, width, height))
            .map(|(version, ())| version)
    }

    pub(crate) fn ole_object_frame(&self, document: &EngineDocument<E>, owner: crate::BodyObjectAddress) -> Result<crate::model::OleFrame, DocumentError> {
        self.engine.ole_object_frame(&document.document, owner)
    }

    pub(crate) fn set_ole_object_frame(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, owner: crate::BodyObjectAddress, frame: &crate::model::OleFrame,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_ole_object_frame(document, owner, frame)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn object_look(&self, document: &EngineDocument<E>, owner: crate::BodyObjectAddress) -> Result<crate::ObjectLook, DocumentError> {
        self.engine.object_look(&document.document, owner)
    }

    pub(crate) fn object_fill_picture(&self, document: &EngineDocument<E>, owner: crate::BodyObjectAddress) -> Option<Vec<u8>> {
        self.engine.object_fill_picture(&document.document, owner)
    }

    pub(crate) fn linked_text_boxes(
        &self, document: &EngineDocument<E>, owner: crate::BodyObjectAddress,
    ) -> (Option<crate::BodyObjectAddress>, Option<crate::BodyObjectAddress>) {
        self.engine.linked_text_boxes(&document.document, owner)
    }

    /// One change to body objects, recorded as one edit when it changed anything.
    pub(crate) fn change_objects(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, change: &crate::ObjectChange,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.change_objects(document, change)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn insert_mail_merge_field(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, name: &str,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| engine.insert_mail_merge_field(document, at, name))?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn insert_mail_merge_field_in_cell(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition, name: &str,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_mail_merge_field_in_cell(document, at, name))
    }

    pub(crate) fn insert_field_input(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, spec: &crate::FieldInputSpec, editable: bool,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| engine.insert_field_input(document, at, spec, editable))?;
        Ok(EditReceipt { version, caret })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_cross_reference(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, kind: u8, content: u8, target: &str, shown: &str, link: bool, open: u8,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| engine.insert_cross_reference(document, at, kind, content, target, shown, link, open))?;
        Ok(EditReceipt { version, caret })
    }

    /// 상호 참조's 넣기 in a table cell's or 글상자's paragraph as one history entry; gives the
    /// caret byte right after it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_story_cross_reference(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: crate::StoryParagraph, byte: usize, kind: u8,
        content: u8, target: &str, shown: &str, link: bool, open: u8,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_story_cross_reference(document, paragraph, byte, kind, content, target, shown, link, open))
    }

    /// 한글 2024 (12-16): saving and printing make every 상호 참조 show what its target is now.
    /// The version stays when none changed; otherwise they change as one undo step.
    pub(crate) fn refresh_cross_references(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
    ) -> Result<(DocumentVersion, Vec<(TextPosition, usize, usize)>), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changes = engine.refresh_cross_references(document);
            let changed = !changes.is_empty();
            Ok((changes, changed))
        })
    }

    pub(crate) fn mark_contents(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: Paragraph, hide: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| engine.mark_contents(document, paragraph, hide).map(|changed| ((), changed)))
            .map(|(version, ())| version)
    }

    pub(crate) fn contents_marks(&self, document: &EngineDocument<E>) -> Vec<(Paragraph, bool, bool)> {
        self.engine.contents_marks(&document.document)
    }

    pub(crate) fn mail_merge_fields(&self, document: &EngineDocument<E>) -> Vec<String> {
        self.engine.mail_merge_fields(&document.document)
    }

    pub(crate) fn mail_merge(&self, document: &EngineDocument<E>, records: &[Vec<(String, String)>], continue_pages: bool) -> Result<Vec<u8>, DocumentError> {
        self.engine.mail_merge(&document.document, records, continue_pages)
    }

    pub(crate) fn insert_column_break(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| engine.insert_column_break(document, at))?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn region_columns_at(
        &self, document: &EngineDocument<E>, at: Paragraph,
    ) -> Result<(u8, PageLength), DocumentError> {
        self.engine.region_columns_at(&document.document, at)
    }

    pub(crate) fn table_column_width_at(&self, document: &EngineDocument<E>, at: Paragraph) -> Result<PageLength, DocumentError> {
        self.engine.table_column_width_at(&document.document, at)
    }

    pub(crate) fn can_insert_multi_column_break(&self, document: &EngineDocument<E>, at: TextPosition) -> bool {
        self.engine.can_insert_multi_column_break(&document.document, at)
    }

    pub(crate) fn insert_multi_column_break(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, count: u8, gap: PageLength,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| {
            engine.insert_multi_column_break(document, at, count, gap)
        })?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn split_paragraph(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if !self.paragraph(document, at.paragraph)?.is_char_boundary(at.byte) {
            return Err(DocumentError::InvalidRange);
        }
        let before = document.version();
        let (version, caret) = self.record_change(document, |engine, document| {
            engine.split_paragraph(document, at)
        })?;
        let at = crate::StoryPosition { paragraph: DocumentSourceLocation::Body(at.paragraph), byte: at.byte };
        let next = crate::StoryPosition { paragraph: DocumentSourceLocation::Body(caret.paragraph), byte: caret.byte };
        document.describe_edit(before, vec![crate::TextChange {
            start: at, removed_end: at, inserted_end: next, removed_breaks_first: false, inserted_breaks_first: true,
        }]);
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn check_body_format_source(&self, doc: &EngineDocument<E>, source: TextPosition) -> Result<(), DocumentError> {
        self.engine.check_body_format_source(&doc.document, source)
    }

    pub(crate) fn copy_body_format(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion,
        source: TextPosition, start: TextPosition, end: TextPosition,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != doc.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(doc, |engine, doc| {
            let changed = engine.copy_body_format(doc, source, start, end)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn copy_body_format_parts(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion,
        source: TextPosition, start: TextPosition, end: TextPosition, characters: bool, paragraphs: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != doc.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(doc, |engine, doc| {
            let changed = engine.copy_body_format_parts(doc, source, start, end, characters, paragraphs)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn copy_body_format_to_cells(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion,
        source: TextPosition, cells: &[CellParagraph], characters: bool, paragraphs: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != doc.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(doc, |engine, doc| {
            let changed = engine.copy_body_format_to_cells(doc, source, cells, characters, paragraphs)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn create_table_caption(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != doc.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(doc, |engine, doc| {
            engine.create_table_caption(doc, table, text)?;
            Ok(((), true))
        }).map(|(version, ())| version)
    }

    pub(crate) fn create_object_caption(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion, object: BodyObjectAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != doc.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(doc, |engine, doc| {
            engine.create_object_caption(doc, object, text)?;
            Ok(((), true))
        }).map(|(version, ())| version)
    }

    pub(crate) fn join_paragraphs(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        first: Paragraph,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let before = document.version();
        let length = self.paragraph(document, first)?.len();
        let (version, caret) = self.record_change(document, |engine, document| {
            engine.join_paragraphs(document, first)
        })?;
        let joined = crate::StoryPosition { paragraph: DocumentSourceLocation::Body(first), byte: length };
        let next = Paragraph { index: first.index + 1, ..first };
        document.describe_edit(before, vec![crate::TextChange {
            start: joined, removed_end: crate::StoryPosition { paragraph: DocumentSourceLocation::Body(next), byte: 0 },
            inserted_end: joined, removed_breaks_first: true, inserted_breaks_first: false,
        }]);
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn insert_section_break(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if !self.paragraph(document, at.paragraph)?.is_char_boundary(at.byte) {
            return Err(DocumentError::InvalidRange);
        }
        let (version, caret) = self.record_change(document, |engine, document| {
            engine.insert_section_break(document, at)
        })?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn insert_section_break_with_settings(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
        settings: crate::SectionBreakSettings,
    ) -> Result<EditReceipt, DocumentError> {
        let new_section = at.paragraph.section.checked_add(1).ok_or(DocumentError::InvalidRange)?;
        let mut caret = None;
        let version = self.publish_recorded_edit(document, version, |engine, document| {
            let moved = engine.insert_section_break(document, at)?;
            if moved.paragraph.section != new_section || moved.paragraph.index != 0 || moved.byte != 0 {
                return Err(DocumentError::EngineFailure);
            }
            if let Some(paper) = settings.paper {
                engine.set_section_page_setup(document, new_section, paper)?;
            }
            if let Some(inclusion) = settings.border_inclusion {
                let inherited = engine.section_page_border_policy(document, new_section)?;
                let policy = crate::SectionPageBorderPolicy {
                    both: inclusion, odd: inclusion, even: inclusion, ..inherited
                };
                engine.set_section_page_border_policy(document, new_section, policy)?;
            }
            caret = Some(moved);
            Ok(true)
        }, || Ok::<(), std::convert::Infallible>(()))?.unwrap_or_else(|never| match never {});
        Ok(EditReceipt { version, caret: caret.expect("successful split records a caret") })
    }

    pub(crate) fn page_hide_target(&self, doc: &EngineDocument<E>, page: u32) -> Result<E::PageHideTarget, DocumentError> {
        self.engine.page_hide_target(&doc.document, page)
    }

    pub(crate) fn set_page_hide_flags(&self, doc: &mut EngineDocument<E>, page: u32,
        target: &E::PageHideTarget, flags: crate::PageHideFlags) -> Result<DocumentVersion, DocumentError> {
        self.record_optional_change(doc, |engine, doc| {
            engine.set_page_hide_flags(doc, page, target, flags).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn preview_body_page_removal(&self, doc: &EngineDocument<E>, page: u32) -> Result<E::BodyPageRemovalTarget, DocumentError> {
        self.engine.preview_body_page_removal(&doc.document, page)
    }

    pub(crate) fn remove_body_page(&self, doc: &mut EngineDocument<E>, page: u32, plan: &E::BodyPageRemovalTarget) -> Result<EditReceipt, DocumentError> {
        let (version, caret) = self.record_change(doc, |engine, doc| engine.remove_body_page(doc, page, plan))?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn can_remove_empty_section(&self, document: &EngineDocument<E>, at: TextPosition) -> bool {
        self.engine.can_remove_empty_section(&document.document, at)
    }

    pub(crate) fn remove_empty_section(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| engine.remove_empty_section(document, at))?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn merge_section_boundary(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, right_section: usize,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| {
            engine.merge_section_boundary(document, right_section)
        })?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn insert_table(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        at: TextPosition,
        rows: u16,
        columns: u16,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| {
            engine.insert_table(document, at, rows, columns)
        }).map(|(version, ())| version)
    }

    pub(crate) fn table_cell_edges(&self, document: &EngineDocument<E>, table: TableAddress) -> Option<Vec<(u16, u16, [bool; 4])>> {
        self.engine.table_cell_edges(&document.document, table)
    }

    pub(crate) fn table_cell_lines(&self, document: &EngineDocument<E>, table: TableAddress) -> Option<Vec<(u16, u16, [(u8, u16, [u8; 3]); 4])>> {
        self.engine.table_cell_lines(&document.document, table)
    }

    pub(crate) fn table_line_color(&self, document: &EngineDocument<E>, table: TableAddress) -> Option<[u8; 3]> {
        self.engine.table_line_color(&document.document, table)
    }

    pub(crate) fn insert_memo(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, text: &str, author: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_memo(document, at, text, author))
            .map(|(version, ())| version)
    }

    pub(crate) fn insert_input_field(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, guide: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_input_field(document, at, guide))
            .map(|(version, ())| version)
    }

    pub(crate) fn insert_shape(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, kind: u8,
        size: (crate::PageLength, crate::PageLength), offset: (crate::PageLength, crate::PageLength), text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_shape(document, at, kind, size, offset, text))
            .map(|(version, ())| version)
    }

    pub(crate) fn insert_form_object(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, kind: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_form_object(document, at, kind))
            .map(|(version, ())| version)
    }

    pub(crate) fn insert_new_number(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, kind: u8, start: u16,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_new_number(document, at, kind, start))
            .map(|(version, ())| version)
    }

    /// 글자 겹치기's 넣기 as one history entry: the selection (if any) becomes the control.
    pub(crate) fn insert_char_overlap(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: TextRange, chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_char_overlap(document, range.clone(), chars, shape, size, inside))
            .map(|(version, ())| version)
    }

    /// Backspace right after a 글자 겹치기 as one history entry: the control goes, the text stays.
    pub(crate) fn delete_char_overlap(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_char_overlap(document, at))
            .map(|(version, ())| version)
    }

    /// 글자 겹치기's 넣기 in a cell, text box, 머리말/꼬리말 or 각주/미주 paragraph as one history
    /// entry; gives the caret byte right after it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_story_char_overlap(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: crate::StoryParagraph,
        bytes: std::ops::Range<usize>, chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| {
            engine.insert_story_char_overlap(document, paragraph, bytes.clone(), chars, shape, size, inside)
        })
    }

    /// 고치기 or removal of a story paragraph's 글자 겹치기 as one history entry.
    pub(crate) fn change_story_char_overlap(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: crate::StoryParagraph, at: usize,
        change: Option<(&str, u8, i8, bool)>,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.change_story_char_overlap(document, paragraph, at, change))
            .map(|(version, ())| version)
    }

    /// The 머리말/꼬리말 edit box's text for a story paragraph holding 글자 겹치기, as one history
    /// entry (none when nothing changed).
    pub(crate) fn replace_story_overlap_text(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: crate::StoryParagraph,
        original: &str, edited: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.replace_story_overlap_text(document, paragraph, original, edited).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    /// 글자 겹치기's 넣기 in a nested table's cell as one history entry; gives the caret byte after it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_nested_cell_char_overlap(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: &crate::NestedCellAddress,
        bytes: std::ops::Range<usize>, chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| {
            engine.insert_nested_cell_char_overlap(document, address, bytes.clone(), chars, shape, size, inside)
        })
    }

    /// 고치기 or removal of a nested table cell's 글자 겹치기 as one history entry.
    pub(crate) fn change_nested_cell_char_overlap(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize,
        change: Option<(&str, u8, i8, bool)>,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.change_nested_cell_char_overlap(document, address, at, change))
            .map(|(version, ())| version)
    }

    /// Typing in front of a nested table cell's 글자 겹치기 as one history entry; gives the caret byte.
    pub(crate) fn type_before_nested_cell_char_overlap(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, text: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if text.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        self.record_change(document, |engine, document| engine.type_before_nested_cell_char_overlap(document, address, at, text))
    }

    /// Typing with the body caret in front of the 글자 겹치기 at `at`, as one history entry.
    pub(crate) fn type_before_char_overlap(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if text.is_empty() || !self.paragraph(document, at.paragraph)?.is_char_boundary(at.byte) {
            return Err(DocumentError::InvalidRange);
        }
        let before = document.version();
        let (version, ()) = self.record_change(document, |engine, document| engine.type_before_char_overlap(document, at, text))?;
        document.describe_edit(before, vec![crate::TextChange::in_paragraph(
            DocumentSourceLocation::Body(at.paragraph), at.byte..at.byte, text.len(),
        )]);
        Ok(version)
    }

    /// Whether body paragraph `paragraph` begins with a table, with a caret place before it.
    pub(crate) fn paragraph_starts_with_table(&self, document: &EngineDocument<E>, paragraph: crate::Paragraph) -> bool {
        self.engine.paragraph_starts_with_table(&document.document, paragraph)
    }

    pub(crate) fn body_index_marks(&self, document: &EngineDocument<E>) -> Vec<(String, String)> {
        self.engine.body_index_marks(&document.document)
    }

    /// 색인 표시 at a body position as one history entry.
    pub(crate) fn add_body_index_mark(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::TextPosition, first: &str, second: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, ()) = self.record_change(document, |engine, document| engine.add_body_index_mark(document, at, first, second))?;
        Ok(version)
    }

    pub(crate) fn paragraph_page_hide(&self, document: &EngineDocument<E>, paragraph: crate::Paragraph) -> [bool; 6] {
        self.engine.paragraph_page_hide(&document.document, paragraph)
    }

    /// 감추기 in a body paragraph as one history entry; the version stays when nothing changes.
    pub(crate) fn set_paragraph_page_hide(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: crate::Paragraph, flags: [bool; 6],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if self.engine.paragraph_page_hide(&document.document, paragraph) == flags {
            return Ok(version);
        }
        let (version, _) = self.record_change(document, |engine, document| engine.set_paragraph_page_hide(document, paragraph, flags))?;
        Ok(version)
    }

    /// Typing with the caret in front of the table that begins `paragraph`, as one history entry.
    pub(crate) fn type_before_table(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: crate::Paragraph, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if text.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        let before = document.version();
        let (version, ()) = self.record_change(document, |engine, document| engine.type_before_table(document, paragraph, text))?;
        document.describe_edit(before, vec![crate::TextChange::in_paragraph(
            DocumentSourceLocation::Body(paragraph), 0..0, text.len(),
        )]);
        Ok(version)
    }

    /// Typing in front of a story paragraph's 글자 겹치기 as one history entry; gives the caret byte.
    pub(crate) fn type_before_story_char_overlap(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: crate::StoryParagraph, at: usize, text: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if text.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        self.record_change(document, |engine, document| engine.type_before_story_char_overlap(document, paragraph, at, text))
    }

    /// 덧말 넣기 as one history entry: the selection (if any) becomes the 덧말.
    pub(crate) fn insert_ruby(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: TextRange, ruby: &crate::BodyRuby,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_ruby(document, range.clone(), ruby))
            .map(|(version, ())| version)
    }

    /// 덧말 고치기 (`Some`) or 지우기 (`None`) as one history entry; returns the caret after it.
    pub(crate) fn change_ruby(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, ruby: Option<&crate::BodyRuby>,
    ) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.change_ruby(document, at, ruby))
    }

    /// 덧말 넣기 in a table cell as one history entry; returns the cell caret.
    pub(crate) fn insert_cell_ruby(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: crate::CellTextRange, ruby: &crate::BodyRuby,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_cell_ruby(document, range.clone(), ruby))
    }

    /// 덧말 고치기 (`Some`) or 지우기 (`None`) in a table cell as one history entry.
    pub(crate) fn change_cell_ruby(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition, ruby: Option<&crate::BodyRuby>,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.change_cell_ruby(document, at, ruby))
    }

    /// 지움 for the field beside a cell caret (BackSpace after it, Delete before it) as one
    /// history entry; gives the caret.
    pub(crate) fn delete_cell_field(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition, back: bool,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_cell_field(document, at, back))
    }

    /// Typing inside the edge of a field in a cell, with the table's 계산식 calculated again, as
    /// one history entry; gives the caret after the text.
    pub(crate) fn type_into_cell_field(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition, at_start: bool, text: &str,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if text.is_empty() || !self.cell_paragraph(document, at.paragraph)?.is_char_boundary(at.byte) {
            return Err(DocumentError::InvalidRange);
        }
        let before = document.version();
        let (version, caret) = self.record_change(document, |engine, document| {
            let caret = engine.type_into_cell_field(document, at, at_start, text)?;
            let _ = engine.refresh_formulas_reading(document, at.paragraph);
            Ok(caret)
        })?;
        document.describe_edit(before, vec![crate::TextChange::in_paragraph(
            DocumentSourceLocation::Cell(at.paragraph), at.byte..at.byte, text.len(),
        )]);
        Ok((version, caret))
    }

    /// 덧말을 지움 (the 덧말 and its 본말) as one history entry.
    pub(crate) fn delete_ruby(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_ruby(document, at))
            .map(|(version, ())| version)
    }

    /// Typing with the caret right before the 덧말 at `at`, as one history entry: `text` goes in
    /// front of the 덧말, as in Hangul.
    pub(crate) fn type_before_ruby(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if text.is_empty() || !self.paragraph(document, at.paragraph)?.is_char_boundary(at.byte) {
            return Err(DocumentError::InvalidRange);
        }
        let before = document.version();
        let (version, ()) = self.record_change(document, |engine, document| engine.type_before_ruby(document, at, text))?;
        document.describe_edit(before, vec![crate::TextChange::in_paragraph(
            DocumentSourceLocation::Body(at.paragraph), at.byte..at.byte, text.len(),
        )]);
        Ok(version)
    }

    /// 덧말을 지움 at a cell caret (the 덧말 and its 본말) as one history entry.
    pub(crate) fn delete_cell_ruby(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_cell_ruby(document, at))
            .map(|(version, ())| version)
    }

    /// Typing with the cell caret right before the 덧말 at `at`, as one history entry.
    pub(crate) fn type_before_cell_ruby(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition, text: &str,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if text.is_empty() || !self.cell_paragraph(document, at.paragraph)?.is_char_boundary(at.byte) {
            return Err(DocumentError::InvalidRange);
        }
        let before = document.version();
        let (version, caret) = self.record_change(document, |engine, document| engine.type_before_cell_ruby(document, at, text))?;
        document.describe_edit(before, vec![crate::TextChange::in_paragraph(
            DocumentSourceLocation::Cell(at.paragraph), at.byte..at.byte, text.len(),
        )]);
        Ok((version, caret))
    }

    /// Removes the 차례 표식 right after the caret as one history entry.
    pub(crate) fn remove_contents_mark(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| engine.remove_contents_mark(document, at).map(|changed| ((), changed)))
            .map(|(version, ())| version)
    }

    pub(crate) fn remove_control_codes(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: Option<(TextPosition, TextPosition)>, kinds: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.remove_control_codes(document, range, kinds)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn convert_characters(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, start: TextPosition, end: TextPosition,
        conversion: crate::CharacterConversion,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.convert_characters(document, start, end, conversion)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn convert_cell_characters(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, span: &crate::CellConversionSpan,
        conversion: crate::CharacterConversion,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.convert_cell_characters(document, span, conversion)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn replace_characters(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, replacements: &[crate::CharacterReplacement],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.replace_characters(document, replacements)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn conversion_paragraphs(
        &self, document: &EngineDocument<E>, scope: &crate::ConversionScope,
    ) -> Result<Vec<crate::ConversionParagraph>, DocumentError> {
        self.engine.conversion_paragraphs(&document.document, scope)
    }

    pub(crate) fn replace_story_characters(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, replacements: &[crate::StoryCharacterReplacement],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.replace_story_characters(document, replacements)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn text_look(
        &self, document: &EngineDocument<E>, target: &crate::text_format::FormatTarget,
    ) -> Result<crate::text_format::TextLook, DocumentError> {
        self.engine.text_look(&document.document, target)
    }

    pub(crate) fn format_places(
        &self, document: &EngineDocument<E>, target: &crate::text_format::FormatTarget,
    ) -> Result<Vec<(crate::ConversionPlace, std::ops::Range<usize>)>, DocumentError> {
        self.engine.format_places(&document.document, target)
    }

    pub(crate) fn highlighted_runs(&self, document: &EngineDocument<E>) -> Vec<(crate::DocumentSourceLocation, std::ops::Range<usize>)> {
        self.engine.highlighted_runs(&document.document)
    }

    pub(crate) fn tab_paragraphs(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, places: &[crate::ConversionPlace], add: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.tab_paragraphs(document, places, add)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn apply_style_set(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, entries: &[crate::text_format::StyleSetEntry],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.apply_style_set(document, entries)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn numbering_spec(&self, document: &EngineDocument<E>, id: u16) -> Option<crate::text_format::NumberingSpec> {
        self.engine.numbering_spec(&document.document, id)
    }

    pub(crate) fn picture_bullets(&self, document: &EngineDocument<E>) -> Vec<(u16, Vec<u8>)> {
        self.engine.picture_bullets(&document.document)
    }

    pub(crate) fn format_text(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, request: &crate::text_format::FormatRequest,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.format_text(document, request)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn insert_in_story(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, place: &crate::ConversionPlace, byte: usize,
        object: &crate::text_format::StoryObject,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            Ok((engine.insert_in_story(document, place, byte, object)?, true))
        })
    }

    pub(crate) fn delete_body_objects(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, objects: &[BodyObjectAddress],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.delete_body_objects(document, objects)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 개체 묶기 as one undo step; the new version and the group's address.
    pub(crate) fn group_body_objects(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, objects: &[BodyObjectAddress],
    ) -> Result<(DocumentVersion, BodyObjectAddress), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let group = engine.group_body_objects(document, objects)?;
            Ok((group, true))
        })
    }

    /// 개체 풀기 as one undo step; the new version and the children's addresses.
    pub(crate) fn ungroup_body_object(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, object: BodyObjectAddress,
    ) -> Result<(DocumentVersion, Vec<BodyObjectAddress>), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let children = engine.ungroup_body_object(document, object)?;
            Ok((children, true))
        })
    }

    /// One pointer or key edit of body objects as one undo step; the objects to choose after it.
    pub(crate) fn edit_object_geometry(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, edit: &crate::object_geometry::ObjectEdit,
    ) -> Result<(DocumentVersion, Vec<BodyObjectAddress>), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let chosen = engine.edit_object_geometry(document, edit)?;
            Ok((chosen, true))
        })
    }

    pub(crate) fn set_object_lock(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, object: Option<BodyObjectAddress>, locked: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_object_lock(document, object, locked)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_object_link(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, object: BodyObjectAddress, command: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_object_link(document, object, command)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn locked_object_count(&self, document: &EngineDocument<E>) -> usize {
        self.engine.locked_object_count(&document.document)
    }

    pub(crate) fn control_code_counts(&self, document: &EngineDocument<E>) -> [usize; 6] {
        self.engine.control_code_counts(&document.document)
    }

    pub(crate) fn insert_hyperlink(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: TextRange, uri: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_hyperlink(document, range.clone(), uri))
            .map(|(version, ())| version)
    }

    /// XML 문서: a list of form edits as one history entry.
    pub(crate) fn edit_xml_form(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, edits: &[crate::document_reading::XmlFormEdit],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| Ok(((), engine.edit_xml_form(document, edits)?))).map(|(version, ())| version)
    }

    /// DAISY 스타일 가져오기 as one history entry; returns how many styles were added.
    pub(crate) fn add_reading_styles(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, styles: &[crate::document_reading::ReadingStyle],
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let added = engine.add_reading_styles(document, styles)?;
            Ok((added, added > 0))
        })
    }

    /// 문서 연결 as one history entry; the version stays when the link is already `path`.
    pub(crate) fn set_linked_document(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, path: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_linked_document(document, path)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 호환 문서 as one history entry; the version stays when the program is already `program`.
    pub(crate) fn set_compatible_program(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, program: crate::CompatibleProgram,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_compatible_program(document, program)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 문서 요약 as one history entry; the version stays when nothing changed.
    pub(crate) fn set_document_summary(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, values: &[String; 6],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_document_summary(document, values)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 사용자 지정 properties as one history entry; the version stays when nothing changed.
    pub(crate) fn set_custom_properties(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, properties: &[(String, String)],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_custom_properties(document, properties)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 한글 문서(*.hwp) 압축 저장 for the next save; not an edit.
    pub(crate) fn set_hwp_compression(&self, document: &mut EngineDocument<E>, compressed: bool) -> Result<bool, DocumentError> {
        self.engine.set_hwp_compression(&mut document.document, compressed)
    }

    /// 문서 요약 of a document just made, before anything else happens to it. It is not an edit:
    /// the version and history stay as they are.
    pub(crate) fn stamp_document_summary(&self, document: &mut EngineDocument<E>, values: &[String; 6]) -> Result<(), DocumentError> {
        self.engine.set_document_summary(&mut document.document, values).map(|_| ())
    }

    /// 마지막 저장한 사람 and the stored times a save writes (Hangul 2024 stamps them on each
    /// save). Not an edit: the version and history stay, as the document is saved right after.
    pub(crate) fn stamp_save(&self, document: &mut EngineDocument<E>, user: &str, now: u64) -> Result<bool, DocumentError> {
        self.engine.stamp_save(&mut document.document, user, now)
    }

    /// The created time of a document just made; not an edit.
    pub(crate) fn stamp_created(&self, document: &mut EngineDocument<E>, now: u64) -> Result<bool, DocumentError> {
        self.engine.stamp_created(&mut document.document, now)
    }

    /// 사용자 정보 fields showing 환경 설정's 사용자 정보 anew, as one history entry; the version
    /// stays when nothing changed.
    pub(crate) fn refresh_user_info_fields(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, shown: &[(String, String)],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.refresh_user_info_fields(document, shown)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 주석 모양 설정 as one history entry; the version stays when nothing changed.
    pub(crate) fn set_note_shapes(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, changes: &[(Option<usize>, bool, crate::NoteShape)],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_note_shapes(document, changes)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 주석 모양의 적용 범위 새 구역으로, as one history entry like Hangul 2024 (12-14): splits the
    /// section at `at` and gives the new section both tabs' shapes (`footnote`, `endnote`). The
    /// receipt's caret is at the start of the new section.
    pub(crate) fn insert_section_break_with_note_shapes(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
        footnote: &crate::NoteShape, endnote: &crate::NoteShape,
    ) -> Result<EditReceipt, DocumentError> {
        let new_section = at.paragraph.section.checked_add(1).ok_or(DocumentError::InvalidRange)?;
        let shapes = [(Some(new_section), false, footnote.clone()), (Some(new_section), true, endnote.clone())];
        let mut caret = None;
        let version = self.publish_recorded_edit(document, version, |engine, document| {
            let moved = engine.insert_section_break(document, at)?;
            if moved.paragraph.section != new_section || moved.paragraph.index != 0 || moved.byte != 0 {
                return Err(DocumentError::EngineFailure);
            }
            engine.set_note_shapes(document, &shapes)?;
            caret = Some(moved);
            Ok(true)
        }, || Ok::<(), std::convert::Infallible>(()))?.unwrap_or_else(|never| match never {});
        Ok(EditReceipt { version, caret: caret.expect("successful split records a caret") })
    }

    /// 메모 모양's 새 구역으로, as one history entry: splits the section at `at` and gives the new
    /// one's memos `shape`. The receipt's caret is at the start of the new section.
    pub(crate) fn insert_section_break_with_memo_shape(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, shape: crate::annotations::MemoShape,
    ) -> Result<EditReceipt, DocumentError> {
        let new_section = at.paragraph.section.checked_add(1).ok_or(DocumentError::InvalidRange)?;
        let edit = crate::annotations::AnnotationEdit::MemoShape { shape, section: Some(new_section) };
        let mut caret = None;
        let version = self.publish_recorded_edit(document, version, |engine, document| {
            let moved = engine.insert_section_break(document, at)?;
            if moved.paragraph.section != new_section || moved.paragraph.index != 0 || moved.byte != 0 {
                return Err(DocumentError::EngineFailure);
            }
            engine.edit_annotation(document, &edit)?;
            caret = Some(moved);
            Ok(true)
        }, || Ok::<(), std::convert::Infallible>(()))?.unwrap_or_else(|never| match never {});
        Ok(EditReceipt { version, caret: caret.expect("successful split records a caret") })
    }

    /// 쪽 테두리/배경's 설정 as one history entry; the version stays when nothing changed.
    pub(crate) fn set_page_border_setting(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: Option<usize>, setting: &crate::PageBorderSetting,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_page_border_setting(document, section, setting)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 쪽 테두리/배경's 적용 범위 새 구역으로, as one history entry: splits the section at `at` and
    /// gives the new section `setting`. The receipt's caret is at the start of the new section.
    pub(crate) fn insert_section_break_with_page_border(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, setting: &crate::PageBorderSetting,
    ) -> Result<EditReceipt, DocumentError> {
        let new_section = at.paragraph.section.checked_add(1).ok_or(DocumentError::InvalidRange)?;
        let mut caret = None;
        let version = self.publish_recorded_edit(document, version, |engine, document| {
            let moved = engine.insert_section_break(document, at)?;
            if moved.paragraph.section != new_section || moved.paragraph.index != 0 || moved.byte != 0 {
                return Err(DocumentError::EngineFailure);
            }
            engine.set_page_border_setting(document, Some(new_section), setting)?;
            caret = Some(moved);
            Ok(true)
        }, || Ok::<(), std::convert::Infallible>(()))?.unwrap_or_else(|never| match never {});
        Ok(EditReceipt { version, caret: caret.expect("successful split records a caret") })
    }

    /// 고치기 for a 하이퍼링크, 누름틀, 글자 겹치기, 색인 표시 or 숨은 설명 as one history entry; the
    /// version stays when nothing changed.
    pub(crate) fn set_modify_data(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, object: crate::BodyObjectAddress, data: &crate::ModifyData,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_modify_data(document, object, data)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// Takes the 색인 표시 or 숨은 설명 at `object` away as one history entry.
    pub(crate) fn delete_marked_control(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, object: crate::BodyObjectAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_marked_control(document, object))
            .map(|(version, ())| version)
    }

    /// The 숨은 설명 at `object` takes the paragraphs of its editing screen `story`, as one
    /// history entry.
    pub(crate) fn set_hidden_comment_story(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, object: crate::BodyObjectAddress, story: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.set_hidden_comment_story(document, object, story))
            .map(|(version, ())| version)
    }

    /// A new, empty 숨은 설명 at the body caret `at`, as one history entry; gives it too.
    pub(crate) fn insert_hidden_comment(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
    ) -> Result<(DocumentVersion, crate::ModifyTarget), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_hidden_comment(document, at))
    }

    /// A new, empty 숨은 설명 at `byte` of a body, cell, text box, 머리말/꼬리말, note or nested
    /// cell paragraph, as one history entry; gives its control index.
    pub(crate) fn insert_hidden_comment_in(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, paragraph: &crate::CommentParagraph, byte: usize,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_hidden_comment_in(document, paragraph, byte))
    }

    /// The 숨은 설명 `comment` takes the paragraphs of its editing screen `story`, as one history
    /// entry.
    pub(crate) fn set_hidden_comment_story_in(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, comment: &crate::HiddenCommentAddress, story: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.set_hidden_comment_story_in(document, comment, story))
            .map(|(version, ())| version)
    }

    /// The 숨은 설명 `comment` taken away with what it holds, as one history entry.
    pub(crate) fn delete_hidden_comment_in(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, comment: &crate::HiddenCommentAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_hidden_comment_in(document, comment))
            .map(|(version, ())| version)
    }

    /// As [`Self::insert_hyperlink`], dressing the link in `look` in the same history entry.
    pub(crate) fn restyle_hyperlinks(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, ranges: &[TextRange], look: crate::HyperlinkLook,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.restyle_hyperlinks(document, ranges, look))
            .map(|(version, ())| version)
    }

    pub(crate) fn insert_hyperlink_with_look(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: TextRange, uri: &str, look: crate::HyperlinkLook,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_hyperlink_with_look(document, range.clone(), uri, look))
            .map(|(version, ())| version)
    }

    /// 하이퍼링크 넣기 with typed text: `display` takes the place of `at` and becomes the link, as
    /// one edit (Hangul 2024 undoes both in one step).
    pub(crate) fn insert_typed_hyperlink_with_look(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextRange, display: &str, uri: &str, look: crate::HyperlinkLook,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if !at.is_valid_in(self.paragraph(document, at.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        let change = crate::TextChange::in_paragraph(DocumentSourceLocation::Body(at.paragraph), at.bytes.clone(), display.len());
        let made = self.record_change(document, |engine, document| {
            let start = engine.checkpoint(document)?;
            let linked = TextRange { paragraph: at.paragraph, bytes: at.bytes.start..at.bytes.start + display.len() };
            let made = engine.replace(document, at.clone(), display)
                .and_then(|_| engine.insert_hyperlink_with_look(document, linked, uri, look));
            if made.is_err() {
                let _ = engine.restore(document, &start);
            }
            made
        }).map(|(version, ())| version)?;
        document.describe_edit(version, vec![change]);
        Ok(made)
    }

    pub(crate) fn make_manuscript(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, columns: u16, rows: u16, cell: crate::PageLength, color: [u8; 3],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.make_manuscript(document, columns, rows, cell, color))
            .map(|(version, ())| version)
    }

    pub(crate) fn insert_proof_mark(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: TextRange, kind: u8, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_proof_mark(document, range.clone(), kind, text))
            .map(|(version, ())| version)
    }

    pub(crate) fn body_proof_marks(&self, document: &EngineDocument<E>, paragraph: crate::Paragraph) -> Vec<(std::ops::Range<usize>, u8, String)> {
        self.engine.body_proof_marks(&document.document, paragraph)
    }

    pub(crate) fn form_marks(&self, document: &EngineDocument<E>, page: u32) -> Vec<([f32; 4], u8, String, bool)> {
        self.engine.form_marks(&document.document, page)
    }

    pub(crate) fn insert_legacy_table_after(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
        values: &[Vec<String>], width: crate::PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let columns = values.first().map(Vec::len).ok_or(DocumentError::InvalidRange)?;
        if !(1..=4).contains(&values.len()) || !(1..=4).contains(&columns)
            || values.iter().any(|row| row.len() != columns || row.iter().any(|text| {
                text.chars().count() > 120 || text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{fffc}'))
            }))
        {
            return Err(DocumentError::InvalidRange);
        }
        let anchor = self.paragraph(document, at.paragraph)?.to_owned();
        if anchor.is_empty() || at.byte != anchor.len() {
            return Err(DocumentError::InvalidRange);
        }
        let next = at.paragraph.index.checked_add(1).ok_or(DocumentError::InvalidRange)?;
        let host = Paragraph { index: next, ..at.paragraph };
        let rows = values.len() as u16;
        let columns = columns as u16;
        let edit = self.publish_recorded_edit(document, version, |engine, document| {
            let empty = engine.split_paragraph(document, at)?;
            if empty.paragraph != host || empty.byte != 0 || !engine.paragraph(document, host)?.is_empty()
                || engine.paragraph(document, at.paragraph)? != anchor.as_str()
            {
                return Err(DocumentError::EngineFailure);
            }
            let (table, dimensions, actual_width) = engine.insert_table_with_width(document, empty, rows, columns, width)?;
            if table.anchor != host || (dimensions.rows, dimensions.columns) != (rows, columns) || actual_width != width {
                return Err(DocumentError::EngineFailure);
            }
            for (row, cells) in values.iter().enumerate() {
                for (column, text) in cells.iter().enumerate() {
                    let cell = CellParagraph { table, row: row as u16, column: column as u16, paragraph: 0 };
                    if !engine.cell_paragraph(document, cell)?.is_empty() {
                        return Err(DocumentError::EngineFailure);
                    }
                    if !text.is_empty() {
                        engine.replace_cell_text(document, CellTextRange { paragraph: cell, bytes: 0..0 }, text)?;
                        if engine.cell_paragraph(document, cell)? != text.as_str() {
                            return Err(DocumentError::EngineFailure);
                        }
                    }
                }
            }
            Ok(true)
        }, || Ok::<(), std::convert::Infallible>(()))?;
        match edit {
            Ok(version) => Ok(version),
            Err(never) => match never {},
        }
    }

    #[cfg(windows)]
    pub(crate) fn prepare_plain_rectangle_cut(&self, document: &EngineDocument<E>, owner: BodyObjectAddress)
        -> Result<crate::PlainRectangleFragment, DocumentError>
    {
        self.engine.prepare_plain_rectangle_cut(&document.document, owner)
    }

    #[cfg(windows)]
    pub(crate) fn remove_plain_rectangle_for_cut(&self, document: &mut EngineDocument<E>,
        version: DocumentVersion, owner: BodyObjectAddress, fragment: &crate::PlainRectangleFragment,
    ) -> Result<EditReceipt, DocumentError> {
        self.commit_object_cut(document, version, |engine, document| {
            engine.remove_plain_rectangle_for_cut(document, owner, fragment)
        })
    }

    pub(crate) fn commit_object_cut(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        apply: impl FnOnce(&E, &mut E::Document) -> Result<TextPosition, DocumentError>,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() { return Err(DocumentError::StaleVersion); }
        let (version, caret) = self.record_change(document, apply)?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn extract_plain_rectangle_fragment(&self, document: &EngineDocument<E>, owner: BodyObjectAddress)
        -> Result<crate::PlainRectangleFragment, DocumentError>
    {
        self.engine.extract_plain_rectangle_fragment(&document.document, owner)
    }

    pub(crate) fn insert_plain_rectangle_fragment(&self, document: &mut EngineDocument<E>,
        version: DocumentVersion, at: TextPosition, fragment: &crate::PlainRectangleFragment,
    ) -> Result<EditReceipt, DocumentError> {
        if document.version() != version { return Err(DocumentError::StaleVersion); }
        let (version, ()) = self.record_change(document, |engine, document| {
            engine.insert_plain_rectangle_fragment(document, at, fragment)
        })?;
        Ok(EditReceipt { version, caret: at })
    }

    pub(crate) fn extract_plain_table_fragment(&self, document: &EngineDocument<E>, table: TableAddress)
        -> Result<crate::PlainTableFragment, DocumentError>
    {
        self.engine.extract_plain_table_fragment(&document.document, table)
    }

    pub(crate) fn prepare_plain_table_cut(&self, document: &EngineDocument<E>, table: TableAddress)
        -> Result<crate::PlainTableFragment, DocumentError>
    {
        self.engine.prepare_plain_table_cut(&document.document, table)
    }

    pub(crate) fn remove_plain_table_for_cut(&self, document: &mut EngineDocument<E>,
        version: DocumentVersion, table: TableAddress, fragment: &crate::PlainTableFragment,
    ) -> Result<EditReceipt, DocumentError> {
        self.commit_object_cut(document, version, |engine, document| {
            engine.remove_plain_table_for_cut(document, table, fragment)
        })
    }

    pub(crate) fn insert_plain_table_fragment(&self, document: &mut EngineDocument<E>,
        version: DocumentVersion, at: TextPosition, fragment: &crate::PlainTableFragment,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() { return Err(DocumentError::StaleVersion); }
        let (version, ()) = self.record_change(document, |engine, document| {
            engine.insert_plain_table_fragment(document, at, fragment)
        })?;
        Ok(EditReceipt { version, caret: at })
    }

    pub(crate) fn insert_table_with_width(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        at: TextPosition,
        rows: u16,
        columns: u16,
        width: PageLength,
    ) -> Result<TableCreationReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, (table, dimensions, width)) = self.record_change(document, |engine, document| {
            engine.insert_table_with_width(document, at, rows, columns, width)
        })?;
        Ok(TableCreationReceipt { version, table, dimensions, width })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_table_with_layout(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, rows: u16, columns: u16,
        width: PageLength, height: Option<PageLength>, placement: crate::TablePlacement,
    ) -> Result<TableCreationReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, (table, dimensions, width)) = self.record_change(document, |engine, document| {
            engine.insert_table_with_layout(document, at, rows, columns, width, height, placement)
        })?;
        Ok(TableCreationReceipt { version, table, dimensions, width })
    }

    pub(crate) fn convert_tabular_text(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, start: TextPosition, end: TextPosition,
        delimiter: &crate::TableDelimiter, keep_delimiter: bool,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, ()) = self.record_change(document, |engine, document| {
            engine.convert_tabular_text(document, start, end, delimiter, keep_delimiter)
        })?;
        Ok(EditReceipt { version, caret: start })
    }

    pub(crate) fn convert_table_to_text(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress,
        delimiter: &crate::TableDelimiter,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| engine.convert_table_to_text(document, table, delimiter))?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn tables(
        &self,
        document: &EngineDocument<E>,
        anchor: Paragraph,
    ) -> Result<Vec<TableAddress>, DocumentError> {
        self.engine.tables(&document.document, anchor)
    }

    pub(crate) fn make_body_png_inline(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.make_body_png_inline(document, owner).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn floating_png_placement(
        &self, document: &EngineDocument<E>, owner: BodyObjectAddress,
    ) -> Result<crate::floating_picture_editing::FloatingPicturePlacement, DocumentError> {
        self.engine.floating_png_placement(&document.document, owner)
    }

    pub(crate) fn edit_floating_png(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, owner: BodyObjectAddress,
        edit: crate::floating_picture_editing::FloatingPictureEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.edit_floating_png(document, owner, edit).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn record_body_png_inline<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, owner: BodyObjectAddress,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, document| engine.make_body_png_inline(document, owner), publish)
    }

    pub(crate) fn inline_png_size(
        &self, document: &EngineDocument<E>, owner: BodyObjectAddress,
    ) -> Result<(PageLength, PageLength), DocumentError> {
        self.engine.inline_png_size(&document.document, owner)
    }

    pub(crate) fn rectangle_size(
        &self, document: &EngineDocument<E>, page: u32, owner: BodyObjectAddress,
    ) -> Result<(PageLength, PageLength), DocumentError> {
        self.engine.rectangle_size(&document.document, page, owner)
    }

    pub(crate) fn resize_rectangle(
        &self, document: &mut EngineDocument<E>, selection: crate::RectangleSelection,
        size: (PageLength, PageLength),
    ) -> Result<DocumentVersion, DocumentError> {
        self.resize_rectangle_with_recording(document, selection, size, || Ok::<(), std::convert::Infallible>(()))
            .map(|result| result.unwrap_or_else(|never| match never {}))
    }

    pub(crate) fn resize_rectangle_with_recording<P>(
        &self, document: &mut EngineDocument<E>, selection: crate::RectangleSelection,
        size: (PageLength, PageLength), publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, selection.version, |engine, document| {
            let changed = engine.resize_rectangle(document, selection, size)?;
            if changed && engine.rectangle_size(document, selection.page, selection.owner).ok() != Some(size) {
                return Err(DocumentError::Unsupported);
            }
            Ok(changed)
        }, publish)
    }

    pub(crate) fn resize_rectangle_axis(
        &self, document: &mut EngineDocument<E>, selection: crate::RectangleSelection,
        axis: crate::RectangleAxis, extent: PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        self.resize_rectangle_axis_with_recording(document, selection, axis, extent, || Ok::<(), std::convert::Infallible>(()))
            .map(|result| result.unwrap_or_else(|never| match never {}))
    }

    pub(crate) fn resize_rectangle_axis_with_recording<P>(
        &self, document: &mut EngineDocument<E>, selection: crate::RectangleSelection,
        axis: crate::RectangleAxis, extent: PageLength, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, selection.version, |engine, document| {
            if !engine.resize_rectangle_axis(document, selection, axis, extent)? {
                return Ok(false);
            }
            let expected = match axis {
                crate::RectangleAxis::Width => (extent, selection.size.1),
                crate::RectangleAxis::Height => (selection.size.0, extent),
            };
            if engine.rectangle_size(document, selection.page, selection.owner).ok() != Some(expected) {
                return Err(DocumentError::Unsupported);
            }
            Ok(true)
        }, publish)
    }

    pub(crate) fn resize_inline_png(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        owner: BodyObjectAddress, size: (PageLength, PageLength),
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.resize_inline_png(document, owner, size).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn resize_inline_png_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        owner: BodyObjectAddress, size: (PageLength, PageLength),
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, document| {
            engine.resize_inline_png(document, owner, size)
        }, publish)
    }

    pub(crate) fn inline_png_for_cut(
        &self, document: &EngineDocument<E>, owner: BodyObjectAddress,
    ) -> Result<Vec<u8>, DocumentError> {
        self.engine.inline_png_for_cut(&document.document, owner)
    }

    pub(crate) fn remove_cut_inline_png(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        owner: BodyObjectAddress, png: &[u8],
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| {
            engine.remove_cut_inline_png(document, owner, png)
        })?;
        Ok(EditReceipt { version, caret })
    }

    /// 수식 anywhere text goes, as one history entry; its control index.
    pub(crate) fn insert_equation_in(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize, script: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if version != document.version() { return Err(DocumentError::StaleVersion); }
        self.record_change(document, |engine, document| engine.insert_equation_in(document, place, byte, script))
    }

    /// A new 차트 or 글맵시 as one history entry; its control index.
    pub(crate) fn insert_drawn_content(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize,
        content: &crate::DrawnContent, (width, height): (u32, u32),
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if version != document.version() { return Err(DocumentError::StaleVersion); }
        self.record_change(document, |engine, document| engine.insert_drawn_content(document, place, byte, content, width, height))
    }

    /// The 차트 or 글맵시 at `path` changed, as one history entry.
    pub(crate) fn set_drawn_content(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, path: &crate::ObjectPath, content: &crate::DrawnContent,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() { return Err(DocumentError::StaleVersion); }
        self.record_optional_change(document, |engine, document| {
            engine.set_drawn_content(document, path, content).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    /// The equation at `path` changed or, with `None`, taken away, as one history entry.
    pub(crate) fn set_equation_script(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, path: &crate::ObjectPath, script: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() { return Err(DocumentError::StaleVersion); }
        self.record_optional_change(document, |engine, document| {
            engine.set_equation_script(document, path, script).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn insert_clipboard_equation(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
        format: crate::DocumentFormat, script: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() { return Err(DocumentError::StaleVersion); }
        self.record_change(document, |engine, document| engine.insert_clipboard_equation(document, at, format, script))
            .map(|(version, ())| version)
    }

    pub(crate) fn insert_inline_png(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
        width: crate::model::PageLength, height: crate::model::PageLength, png: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_inline_png(document, at, width, height, png))
            .map(|(version, ())| version)
    }

    pub(crate) fn body_notes(
        &self, document: &EngineDocument<E>, anchor: Paragraph,
    ) -> Result<Vec<crate::note_editing::BodyNoteAddress>, DocumentError> {
        self.engine.body_notes(&document.document, anchor)
    }

    pub(crate) fn body_note_text<'a>(
        &self, document: &'a EngineDocument<E>, address: crate::note_editing::BodyNoteAddress,
    ) -> Result<&'a str, DocumentError> {
        self.engine.body_note_text(&document.document, address)
    }

    pub(crate) fn body_note_view_text<'a>(
        &self, document: &'a EngineDocument<E>, address: crate::note_editing::BodyNoteAddress,
    ) -> Result<&'a str, DocumentError> {
        self.engine.body_note_view_text(&document.document, address)
    }

    pub(crate) fn add_body_note(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, kind: BodyNoteKind,
    ) -> Result<BodyNoteCreationReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, address) = self.record_change(document, |engine, document| engine.add_body_note(document, at, kind))?;
        Ok(BodyNoteCreationReceipt { version, address })
    }

    /// 각주 or 미주 at a table cell caret (a merged cell's included), as one history entry.
    pub(crate) fn add_cell_note(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition, kind: BodyNoteKind,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.add_cell_note(document, at, kind)).map(|(version, ())| version)
    }

    /// Typing with the cell caret on the back side of the 각주/미주 mark at `at`, as one history
    /// entry: the text goes after the mark.
    pub(crate) fn type_after_cell_note(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition, text: &str,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if text.is_empty() || !self.cell_paragraph(document, at.paragraph)?.is_char_boundary(at.byte) {
            return Err(DocumentError::InvalidRange);
        }
        let before = document.version();
        let (version, caret) = self.record_change(document, |engine, document| engine.type_after_cell_note(document, at, text))?;
        document.describe_edit(before, vec![crate::TextChange::in_paragraph(
            DocumentSourceLocation::Cell(at.paragraph), at.byte..at.byte, text.len(),
        )]);
        Ok((version, caret))
    }

    pub(crate) fn cell_note_caret_sides(
        &self, document: &EngineDocument<E>, at: crate::CellTextPosition,
    ) -> Option<(crate::BodyCaretRect, crate::BodyCaretRect)> {
        self.engine.cell_note_caret_sides(&document.document, at)
    }

    /// The 각주/미주 right after a table cell caret taken away, as one history entry.
    pub(crate) fn delete_cell_note(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_cell_note(document, at)).map(|(version, ())| version)
    }

    pub(crate) fn cell_note_text(
        &self, document: &EngineDocument<E>, at: crate::CellTextPosition,
    ) -> Result<String, DocumentError> {
        self.engine.cell_note_text(&document.document, at)
    }

    /// The text of the 각주/미주 at a table cell caret replaced, as one history entry.
    pub(crate) fn replace_cell_note_text(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition,
        bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.replace_cell_note_text(document, at, bytes, replacement))
            .map(|(version, ())| version)
    }

    pub(crate) fn cell_notes(
        &self, document: &EngineDocument<E>, paragraph: crate::CellParagraph,
    ) -> Vec<(usize, BodyNoteKind)> {
        self.engine.cell_notes(&document.document, paragraph)
    }

    pub(crate) fn nested_cell_notes(
        &self, document: &EngineDocument<E>, address: &crate::NestedCellAddress,
    ) -> Vec<(usize, BodyNoteKind)> {
        self.engine.nested_cell_notes(&document.document, address)
    }

    /// 각주 or 미주 at a nested table cell caret byte, as one history entry.
    pub(crate) fn add_nested_cell_note(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, kind: BodyNoteKind, after_overlap: bool,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.add_nested_cell_note(document, address, at, kind, after_overlap))
    }

    /// Typing on the back side of a 각주/미주 mark in a nested table cell, as one history entry.
    pub(crate) fn type_after_nested_cell_note(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, text: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if text.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        self.record_change(document, |engine, document| engine.type_after_nested_cell_note(document, address, at, text))
    }

    pub(crate) fn nested_cell_note_text(
        &self, document: &EngineDocument<E>, address: &crate::NestedCellAddress, at: usize,
    ) -> Result<String, DocumentError> {
        self.engine.nested_cell_note_text(&document.document, address, at)
    }

    /// The text of the 각주/미주 at a nested table cell caret replaced, as one history entry.
    pub(crate) fn replace_nested_cell_note_text(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize,
        bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.replace_nested_cell_note_text(document, address, at, bytes, replacement))
            .map(|(version, ())| version)
    }

    /// The 각주/미주 at a nested table cell caret taken away, as one history entry.
    pub(crate) fn delete_nested_cell_note(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_nested_cell_note(document, address, at)).map(|(version, ())| version)
    }

    /// Enter in a nested table's cell paragraph, as one history entry.
    pub(crate) fn split_nested_cell_paragraph(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: &crate::NestedCellAddress, bytes: std::ops::Range<usize>, after_mark: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.split_nested_cell_paragraph(document, address, bytes, after_mark))
            .map(|(version, ())| version)
    }

    pub(crate) fn note_mark_caret_sides(
        &self, document: &EngineDocument<E>, caret: crate::BodyCaretRect,
    ) -> Option<(crate::BodyCaretRect, crate::BodyCaretRect)> {
        self.engine.note_mark_caret_sides(&document.document, caret)
    }

    pub(crate) fn adjacent_body_note(
        &self, document: &EngineDocument<E>, from: crate::note_editing::BodyNoteAddress, forward: bool,
    ) -> Result<Option<crate::note_editing::BodyNoteAddress>, DocumentError> {
        self.engine.adjacent_body_note(&document.document, from, forward)
    }

    pub(crate) fn page_direct_footnote_style_alignment(
        &self, document: &EngineDocument<E>, page: u32, id: u8,
    ) -> Result<crate::note_editing::FootnoteStyleAlignment, DocumentError> {
        self.engine.page_direct_footnote_style_alignment(&document.document, page, id)
    }

    pub(crate) fn set_direct_footnote_style_alignment(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, target: crate::note_editing::FootnoteStyleAlignment,
        value: crate::ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_direct_footnote_style_alignment(document, target, value).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_note_return_position(
        &self, document: &EngineDocument<E>, address: crate::note_editing::BodyNoteAddress,
    ) -> Result<TextPosition, DocumentError> {
        self.engine.body_note_return_position(&document.document, address)
    }

    pub(crate) fn replace_body_note_text(
        &self, document: &mut EngineDocument<E>, request: crate::note_editing::ReplaceBodyNoteText<'_>,
    ) -> Result<crate::note_editing::BodyNoteEditReceipt, DocumentError> {
        if document.version() != request.version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, (caret_byte, return_to)) = self.record_optional_change(document, |engine, document| {
            engine.replace_body_note_text(document, request.address, request.bytes, request.replacement)
                .map(|(caret_byte, return_to, changed)| ((caret_byte, return_to), changed))
        })?;
        Ok(crate::note_editing::BodyNoteEditReceipt { version, caret_byte, return_to })
    }

    /// 글자 바꾸기 in a 각주/미주 box: `text` replaces the note paragraph character for character,
    /// each keeping its shape, as one undo step.
    pub(crate) fn replace_body_note_characters(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: crate::note_editing::BodyNoteAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.replace_body_note_characters(document, address, text).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn cell_input_field<'a>(&self, document: &'a EngineDocument<E>, address: crate::field_editing::CellInputFieldAddress) -> Result<crate::field_editing::CellInputField<'a>, DocumentError> {
        self.engine.cell_input_field(&document.document, address)
    }

    pub(crate) fn body_fields(&self, document: &EngineDocument<E>) -> Result<Vec<BodyField>, DocumentError> {
        self.engine.body_fields(&document.document)
    }

    pub(crate) fn control_marks(&self, document: &EngineDocument<E>) -> Vec<(TextPosition, &'static str)> {
        self.engine.control_marks(&document.document)
    }

    pub(crate) fn empty_field_guides(&self, document: &EngineDocument<E>) -> Vec<(TextPosition, String)> {
        self.engine.empty_field_guides(&document.document)
    }

    pub(crate) fn empty_cell_field_guides(&self, document: &EngineDocument<E>) -> Vec<(CellTextPosition, String)> {
        self.engine.empty_cell_field_guides(&document.document)
    }

    pub(crate) fn body_field_view_text<'a>(&self, document: &'a EngineDocument<E>, address: BodyFieldAddress) -> Result<&'a str, DocumentError> {
        self.engine.body_field_view_text(&document.document, address)
    }

    pub(crate) fn replace_body_field_value(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: BodyFieldAddress, value: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.replace_body_field_value(document, address, value).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_bookmarks(&self, document: &EngineDocument<E>) -> Result<Vec<BodyBookmark>, DocumentError> {
        self.engine.body_bookmarks(&document.document)
    }

    pub(crate) fn add_body_bookmark(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, name: &str,
    ) -> Result<BodyBookmarkReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, address) = self.record_change(document, |engine, document| engine.add_body_bookmark(document, at, name))?;
        Ok(BodyBookmarkReceipt { version, address })
    }

    pub(crate) fn rename_body_bookmark(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: BodyBookmarkAddress, name: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.rename_body_bookmark(document, address, name).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn delete_body_bookmark(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: BodyBookmarkAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_body_bookmark(document, address))
            .map(|(version, ())| version)
    }

    pub(crate) fn annotations(&self, document: &EngineDocument<E>) -> crate::annotations::Annotations {
        self.engine.annotations(&document.document)
    }

    pub(crate) fn page_annotations(&self, document: &EngineDocument<E>, page: u32) -> crate::annotations::PageAnnotations {
        self.engine.page_annotations(&document.document, page)
    }

    pub(crate) fn form_font(
        &self, document: &EngineDocument<E>, place: &crate::annotations::ControlPlace,
    ) -> Option<crate::annotations::FormFont> {
        self.engine.form_font(&document.document, place)
    }

    pub(crate) fn edit_annotation(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, edit: &crate::annotations::AnnotationEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.edit_annotation(document, edit)).map(|(version, ())| version)
    }

    pub(crate) fn body_memos(&self, document: &EngineDocument<E>) -> Result<Vec<BodyMemo>, DocumentError> {
        self.engine.body_memos(&document.document)
    }

    pub(crate) fn update_body_memo(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: BodyMemoAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.update_body_memo(document, address, text).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn delete_body_memo(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: BodyMemoAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_body_memo(document, address))
            .map(|(version, ())| version)
    }

    pub(crate) fn header_footers(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<Vec<HeaderFooterAddress>, DocumentError> {
        self.engine.header_footers(&document.document, section)
    }

    pub(crate) fn page_header_footer(
        &self, document: &EngineDocument<E>, page: u32, kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterAddress>, DocumentError> {
        self.engine.page_header_footer(&document.document, page, kind)
    }

    pub(crate) fn create_header_footer(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize,
        kind: HeaderFooterKind, pages: HeaderFooterPages,
    ) -> Result<HeaderFooterReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, address) = self.record_change(document, |engine, document| {
            engine.create_header_footer(document, section, kind, pages)
        })?;
        Ok(HeaderFooterReceipt { version, address })
    }

    pub(crate) fn create_header_footer_in(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, anchor: crate::Paragraph,
        kind: HeaderFooterKind, pages: HeaderFooterPages,
    ) -> Result<HeaderFooterReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, address) = self.record_change(document, |engine, document| {
            engine.create_header_footer_in(document, anchor, kind, pages)
        })?;
        Ok(HeaderFooterReceipt { version, address })
    }

    pub(crate) fn create_header_footer_from_template(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize,
        kind: HeaderFooterKind, pages: HeaderFooterPages, template: HeaderFooterTemplate,
    ) -> Result<HeaderFooterReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, address) = self.record_change(document, |engine, document| {
            engine.create_header_footer_from_template(document, section, kind, pages, template)
        })?;
        Ok(HeaderFooterReceipt { version, address })
    }

    pub(crate) fn direct_page_header_footer(
        &self, document: &EngineDocument<E>, page: u32, kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterAddress>, DocumentError> {
        self.engine.direct_page_header_footer(&document.document, page, kind)
    }

    pub(crate) fn delete_header_footer(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_header_footer(document, address))
            .map(|(version, ())| version)
    }

    pub(crate) fn header_footer_alignment(
        &self, document: &EngineDocument<E>, address: HeaderFooterAddress,
    ) -> Result<crate::ParagraphAlignment, DocumentError> {
        self.engine.header_footer_alignment(&document.document, address)
    }

    pub(crate) fn direct_odd_header_style_alignment(
        &self, document: &EngineDocument<E>, address: HeaderFooterAddress, id: u8,
    ) -> Result<(u16, crate::ParagraphAlignment), DocumentError> {
        self.engine.direct_odd_header_style_alignment(&document.document, address, id)
    }

    pub(crate) fn set_direct_odd_header_style_alignment(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: HeaderFooterAddress,
        id: u8, shape: u16, value: crate::ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_direct_odd_header_style_alignment(document, address, id, shape, value)
                .map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn center_header_footer(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.center_header_footer(document, address).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn header_footer_bold(
        &self, document: &EngineDocument<E>, address: HeaderFooterAddress,
    ) -> Result<bool, DocumentError> {
        self.engine.header_footer_bold(&document.document, address)
    }

    pub(crate) fn bold_header_footer(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.bold_header_footer(document, address).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_object_owners(
        &self, document: &EngineDocument<E>, anchor: Paragraph, story: BodyObjectStory,
    ) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        self.engine.body_object_owners(&document.document, anchor, story)
    }

    pub(crate) fn body_object_text<'a>(
        &self, document: &'a EngineDocument<E>, owner: BodyObjectAddress, story: BodyObjectStory, paragraph: usize,
    ) -> Result<&'a str, DocumentError> {
        self.engine.body_object_text(&document.document, owner, story, paragraph)
    }

    pub(crate) fn replace_body_object_text(
        &self, document: &mut EngineDocument<E>, request: ReplaceBodyObjectText<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != request.version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.replace_body_object_text(document, request).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn cell_text_box_text<'a>(
        &self, document: &'a EngineDocument<E>, owner: crate::CellTextBoxAddress, paragraph: usize,
    ) -> Result<&'a str, DocumentError> {
        self.engine.cell_text_box_text(&document.document, owner, paragraph)
    }

    /// Replaces text in one cell text box paragraph and records one history entry when it changes.
    pub(crate) fn replace_cell_text_box_text(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, owner: crate::CellTextBoxAddress,
        paragraph: usize, bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.replace_cell_text_box_text(document, owner, paragraph, bytes, replacement).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn header_footer_text<'a>(
        &self, document: &'a EngineDocument<E>, address: HeaderFooterAddress,
    ) -> Result<&'a str, DocumentError> {
        self.engine.header_footer_text(&document.document, address)
    }

    pub(crate) fn replace_header_footer_text(
        &self, document: &mut EngineDocument<E>, request: ReplaceHeaderFooterText<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != request.version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.replace_header_footer_text(document, request.address, request.bytes, request.replacement)
                .map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    /// 글자 바꾸기 in a 머리말/꼬리말 box: `text` replaces the story paragraph character for character,
    /// each keeping its shape, as one undo step.
    pub(crate) fn replace_header_footer_characters(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, address: HeaderFooterAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.replace_header_footer_characters(document, address, text).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn replace_single_line_header_footer_text(
        &self, document: &mut EngineDocument<E>, request: ReplaceHeaderFooterText<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != request.version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.replace_single_line_header_footer_text(document, request.address, request.bytes, request.replacement)
                .map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn replace_header_footer_form_text(
        &self, document: &mut EngineDocument<E>, page: u32, paragraph: usize, request: ReplaceHeaderFooterText<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != request.version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.replace_header_footer_form_text(
                document, page, request.address, paragraph, request.bytes, request.replacement,
            ).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn can_delete_table_strip(&self, document: &EngineDocument<E>, cell: CellParagraph, by_row: bool) -> bool {
        self.engine.can_delete_table_strip(&document.document, cell, by_row)
    }

    pub(crate) fn delete_table_strip(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, by_row: bool,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_table_strip(document, cell, by_row))
    }

    pub(crate) fn delete_empty_table_row(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_empty_table_row(document, table, row))
    }

    pub(crate) fn delete_repeated_first_body_row(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_repeated_first_body_row(document, table, row))
    }

    pub(crate) fn delete_empty_first_title_row(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_empty_first_title_row(document, table, row))
    }

    pub(crate) fn delete_empty_last_title_row(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_empty_last_title_row(document, table, row))
    }

    pub(crate) fn delete_empty_table_column(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, column: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.delete_empty_table_column(document, table, column))
    }

    pub(crate) fn edit_merged_table_grid(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress,
        edit: crate::model::MergedTableEdit,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.edit_merged_table_grid(document, table, edit))
    }

    pub(crate) fn can_join_table_with_next(
        &self, document: &EngineDocument<E>, front: TableAddress, rear: TableAddress,
    ) -> bool {
        self.engine.can_join_table_with_next(&document.document, front, rear)
    }

    pub(crate) fn join_table_with_next(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, front: TableAddress, rear: TableAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, ()) = self.record_change(document, |engine, document| engine.join_table_with_next(document, front, rear))?;
        Ok(version)
    }

    pub(crate) fn split_table_at_row(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, TableAddress), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.split_table_at_row(document, table, row))
    }

    pub(crate) fn split_nested_table_at_row(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, holder: CellParagraph, control: usize, row: u16,
    ) -> Result<(DocumentVersion, CellParagraph), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.split_nested_table_at_row(document, holder, control, row))
    }

    pub(crate) fn split_table_in_nested_cell(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, holder: &crate::NestedCellAddress, control: usize, row: u16,
    ) -> Result<(DocumentVersion, crate::NestedCellAddress), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.split_table_in_nested_cell(document, holder, control, row))
    }

    pub(crate) fn insert_table_row(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        table: TableAddress,
        row: u16,
        simple_only: bool,
    ) -> Result<TableRowReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, dimensions) = self.record_change(document, |engine, document| {
            if simple_only {
                engine.insert_simple_table_row(document, table, row)
            } else {
                engine.insert_table_row(document, table, row)
            }
        })?;
        Ok(TableRowReceipt { version, table, inserted_row: row, dimensions })
    }

    pub(crate) fn insert_repeated_first_body_row(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<TableRowReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, dimensions) = self.record_change(document, |engine, document| {
            engine.insert_repeated_first_body_row(document, table, row)
        })?;
        Ok(TableRowReceipt { version, table, inserted_row: row, dimensions })
    }

    pub(crate) fn insert_first_repeated_title_row(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress,
    ) -> Result<TableRowReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, dimensions) = self.record_change(document, |engine, document| {
            engine.insert_first_repeated_title_row(document, table)
        })?;
        Ok(TableRowReceipt { version, table, inserted_row: 0, dimensions })
    }

    pub(crate) fn insert_last_repeated_title_row(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress,
    ) -> Result<TableRowReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, (inserted_row, dimensions)) = self.record_change(document, |engine, document| {
            engine.insert_last_repeated_title_row(document, table)
        })?;
        Ok(TableRowReceipt { version, table, inserted_row, dimensions })
    }

    pub(crate) fn insert_before_last_repeated_title_row(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<TableRowReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, dimensions) = self.record_change(document, |engine, document| {
            engine.insert_before_last_repeated_title_row(document, table, row)
        })?;
        Ok(TableRowReceipt { version, table, inserted_row: row, dimensions })
    }

    pub(crate) fn insert_simple_table_row_with_recording<P>(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, row: u16,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(doc, version, |engine, document| {
            engine.insert_simple_table_row(document, table, row).map(|_| true)
        }, publish)
    }

    pub(crate) fn insert_table_column_with_recording<P>(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, column: u16, side: TableColumnSide,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(doc, version, |engine, document| {
            engine.insert_table_column(document, table, column, side).map(|_| true)
        }, publish)
    }

    pub(crate) fn delete_empty_table_column_with_recording<P>(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, column: u16,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(doc, version, |engine, document| {
            engine.delete_empty_table_column(document, table, column).map(|_| true)
        }, publish)
    }

    pub(crate) fn delete_empty_table_row_with_recording<P>(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, row: u16,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(doc, version, |engine, document| {
            engine.delete_empty_table_row(document, table, row).map(|_| true)
        }, publish)
    }

    pub(crate) fn preview_table_formulas(
        &self, document: &EngineDocument<E>, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<Vec<String>, DocumentError> {
        self.engine.preview_table_formulas(&document.document, request)
    }

    pub(crate) fn fill_table_formulas(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, ()) = self.record_change(document, |engine, document| {
            engine.fill_table_formulas(document, request)
        })?;
        Ok(version)
    }

    pub(crate) fn insert_table_formula_at(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition, formula: &str, value: &str,
        precision: crate::model::TablePrecision, group_thousands: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, ()) = self.record_change(document, |engine, document| {
            engine.insert_table_formula_at(document, at, formula, value, precision, group_thousands)
        })?;
        Ok(version)
    }

    pub(crate) fn cell_formula(&self, document: &EngineDocument<E>, at: crate::CellParagraph) -> Option<crate::model::CellFormula> {
        self.engine.cell_formula(&document.document, at)
    }

    /// 계산식's 설정 as one edit.
    pub(crate) fn set_cell_formula(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition, formula: &str, format: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, ()) = self.record_change(document, |engine, document| engine.set_cell_formula(document, at, formula, format))?;
        Ok(version)
    }

    pub(crate) fn insert_table_in_cell(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: crate::CellTextPosition, rows: u16, columns: u16,
    ) -> Result<(DocumentVersion, CellParagraph), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_table_in_cell(document, at, rows, columns))
    }

    pub(crate) fn preview_table_formula_values(
        &self, document: &EngineDocument<E>, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<Vec<String>, DocumentError> {
        self.engine.preview_table_formula_values(&document.document, request)
    }

    pub(crate) fn preview_table_calculation(
        &self, document: &EngineDocument<E>, target: CellParagraph, formula: &str,
        precision: crate::model::TablePrecision, group_thousands: bool,
    ) -> Result<String, DocumentError> {
        self.engine.preview_table_calculation(&document.document, target, formula, precision, group_thousands)
    }

    pub(crate) fn preview_table_dates(
        &self, document: &EngineDocument<E>, seed: CellParagraph, through: (u16, u16), step: crate::model::TableDateStep,
    ) -> Result<Vec<String>, DocumentError> {
        self.engine.preview_table_dates(&document.document, seed, through, step)
    }

    pub(crate) fn preview_table_dates_two_rows(
        &self, document: &EngineDocument<E>, top_left: CellParagraph, step: TableDateStep,
    ) -> Result<[String; 2], DocumentError> {
        self.engine.preview_table_dates_two_rows(&document.document, top_left, step)
    }

    pub(crate) fn preview_table_date_grid(
        &self, document: &EngineDocument<E>, top_left: CellParagraph, bottom_right: (u16, u16), step: TableDateStep,
    ) -> Result<Vec<String>, DocumentError> {
        self.engine.preview_table_date_grid(&document.document, top_left, bottom_right, step)
    }

    pub(crate) fn preview_table_integers(
        &self, document: &EngineDocument<E>, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, DocumentError> {
        self.engine.preview_table_integers(&document.document, first, through)
    }

    pub(crate) fn preview_table_copies(
        &self, document: &EngineDocument<E>, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, DocumentError> {
        self.engine.preview_table_copies(&document.document, first, through)
    }

    pub(crate) fn preview_nested_table_fill(
        &self, document: &EngineDocument<E>, first: &crate::NestedCellAddress, through: (u16, u16),
        fill: crate::model::NestedTableFill,
    ) -> Result<Vec<String>, DocumentError> {
        self.engine.preview_nested_table_fill(&document.document, first, through, fill)
    }

    pub(crate) fn fill_table_integers(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        first: CellParagraph, through: (u16, u16),
    ) -> Result<crate::model::TableIntegerFillReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, changed_cells) = self.record_optional_change(document, |engine, document| {
            engine.fill_table_integers(document, first, through).map(|count| (count, count != 0))
        })?;
        Ok(crate::model::TableIntegerFillReceipt { version, changed_cells })
    }

    pub(crate) fn edit_table_values(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, edit: crate::model::TableValueEdit<'_>,
    ) -> Result<crate::model::TableValueReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, outcome) = self.record_optional_change(document, |engine, document| {
            engine.edit_table_values(document, edit)
        })?;
        Ok(crate::model::TableValueReceipt { version, outcome })
    }

    pub(crate) fn table_outer_margin(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<[i16; 4], DocumentError> {
        self.engine.table_outer_margin(&document.document, table)
    }

    pub(crate) fn set_table_outer_margin(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, padding: [i16; 4],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if self.table_outer_margin(document, table)? == padding {
            return Ok(version);
        }
        let (version, ()) = self.record_change(document, |engine, document| engine.set_table_outer_margin(document, table, padding))?;
        Ok(version)
    }

    pub(crate) fn table_default_padding(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<[i16; 4], DocumentError> {
        self.engine.table_default_padding(&document.document, table)
    }

    pub(crate) fn set_table_default_padding(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, padding: [i16; 4],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if self.table_default_padding(document, table)? == padding {
            return Ok(version);
        }
        let (version, ()) = self.record_change(document, |engine, document| engine.set_table_default_padding(document, table, padding))?;
        Ok(version)
    }

    pub(crate) fn table_cell_padding(&self, document: &EngineDocument<E>, cell: CellParagraph) -> Result<crate::CellPadding, DocumentError> {
        self.engine.table_cell_padding(&document.document, cell)
    }

    pub(crate) fn cell_character_format(
        &self, document: &EngineDocument<E>, cell: CellParagraph, property: crate::CellCharacterFormat,
    ) -> Result<crate::CellCharacterFormat, DocumentError> {
        self.engine.cell_character_format(&document.document, cell, property)
    }

    pub(crate) fn set_cell_character_format(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, value: crate::CellCharacterFormat,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_cell_character_format(document, cell, value).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn cell_bold(
        &self, document: &EngineDocument<E>, cell: CellParagraph,
    ) -> Result<bool, DocumentError> {
        self.engine.cell_bold(&document.document, cell)
    }

    pub(crate) fn set_cell_bold(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, bold: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_cell_bold(document, cell, bold).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_cell_bold_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, bold: bool,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| engine.set_cell_bold(doc, cell, bold), publish)
    }

    pub(crate) fn cell_centered(
        &self, document: &EngineDocument<E>, cell: CellParagraph,
    ) -> Result<bool, DocumentError> {
        self.engine.cell_centered(&document.document, cell)
    }

    pub(crate) fn center_cell_paragraph(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.center_cell_paragraph(document, cell).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn cell_fill(
        &self, document: &EngineDocument<E>, cell: CellParagraph,
    ) -> Result<Option<[u8; 3]>, DocumentError> {
        self.engine.cell_fill(&document.document, cell)
    }

    pub(crate) fn set_cell_fill(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, color: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_cell_fill(document, cell, color).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn make_label_table(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, label: Option<[i32; 11]>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.make_label_table(document, table, label).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_table_look(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, look: [Option<[u8; 3]>; 4],
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_look(document, table, look).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn table_fill(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<Option<[u8; 3]>, DocumentError> {
        self.engine.table_fill(&document.document, table)
    }

    pub(crate) fn table_placement(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<(bool, u8), DocumentError> {
        self.engine.table_placement(&document.document, table)
    }

    pub(crate) fn set_table_placement(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, placement: (bool, u8),
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_placement(document, table, placement).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn flip_table(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, flip: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.flip_table(document, table, flip).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn table_grid(&self, document: &EngineDocument<E>, path: &crate::view_preferences::CellTablePath) -> Result<crate::table_ops::TableGrid, DocumentError> {
        self.engine.table_grid(&document.document, path)
    }

    pub(crate) fn table_sort_rows(
        &self, document: &EngineDocument<E>, path: &crate::view_preferences::CellTablePath, first: (u16, u16), last: (u16, u16),
    ) -> Result<Vec<Vec<String>>, DocumentError> {
        self.engine.table_sort_rows(&document.document, path, first, last)
    }

    pub(crate) fn apply_table_op(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, path: &crate::view_preferences::CellTablePath, op: &crate::table_ops::TableOp,
    ) -> Result<(DocumentVersion, crate::table_ops::TableOpOutcome), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.apply_table_op(document, path, op).map(|outcome| (outcome, outcome.changed))
        })
    }

    pub(crate) fn insert_drawn_table(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: Paragraph, offset: (i32, i32), size: (u32, u32),
    ) -> Result<(DocumentVersion, TableAddress), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.insert_drawn_table(document, at, offset, size).map(|table| (table, true))
        })
    }

    pub(crate) fn move_table_to_edge(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, front: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.move_table_to_edge(document, table, front).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn table_cell_spacing(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<i16, DocumentError> {
        self.engine.table_cell_spacing(&document.document, table)
    }

    pub(crate) fn table_size(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<(PageLength, PageLength), DocumentError> {
        self.engine.table_size(&document.document, table)
    }

    pub(crate) fn table_numbering(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<u8, DocumentError> {
        self.engine.table_numbering(&document.document, table)
    }

    pub(crate) fn set_table_numbering(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, kind: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_numbering(document, table, kind).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn table_fill_picture(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<Option<(u8, Vec<u8>)>, DocumentError> {
        self.engine.table_fill_picture(&document.document, table)
    }

    pub(crate) fn set_table_fill_picture(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, picture: Option<&[u8]>, mode: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_fill_picture(document, table, picture, mode).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn table_fill_gradient(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<Option<crate::TableGradient>, DocumentError> {
        self.engine.table_fill_gradient(&document.document, table)
    }

    pub(crate) fn set_table_fill_gradient(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, gradient: crate::TableGradient,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_fill_gradient(document, table, gradient).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn table_fill_pattern(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<Option<(u8, [u8; 3])>, DocumentError> {
        self.engine.table_fill_pattern(&document.document, table)
    }

    pub(crate) fn set_table_fill_pattern(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, color: Option<[u8; 3]>, pattern: Option<(u8, [u8; 3])>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_fill_pattern(document, table, color, pattern).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn table_border(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<(u8, u8, [u8; 3]), DocumentError> {
        self.engine.table_border(&document.document, table)
    }

    pub(crate) fn set_table_border(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, border: (u8, u8, [u8; 3]),
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_border(document, table, border).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn table_description(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<String, DocumentError> {
        self.engine.table_description(&document.document, table)
    }

    pub(crate) fn set_table_description(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_description(document, table, text).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn table_position(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<crate::TablePosition, DocumentError> {
        self.engine.table_position(&document.document, table)
    }

    pub(crate) fn set_table_position(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, position: crate::TablePosition,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_position(document, table, position).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn table_protection(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<(bool, bool), DocumentError> {
        self.engine.table_protection(&document.document, table)
    }

    pub(crate) fn set_table_protection(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, protection: (bool, bool),
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_protection(document, table, protection).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_table_size(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, size: (PageLength, PageLength),
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_size(document, table, size).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_table_cell_spacing(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, spacing: i16,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_cell_spacing(document, table, spacing).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_table_fill(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, color: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_table_fill(document, table, color).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn cell_vertical_alignment(
        &self, document: &EngineDocument<E>, cell: CellParagraph,
    ) -> Result<crate::CellVerticalAlignment, DocumentError> {
        self.engine.cell_vertical_alignment(&document.document, cell)
    }

    pub(crate) fn set_cell_vertical_alignment(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, alignment: crate::CellVerticalAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_cell_vertical_alignment(document, cell, alignment).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_cell_vertical_alignment_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph,
        alignment: crate::CellVerticalAlignment, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, document| {
            engine.set_cell_vertical_alignment(document, cell, alignment)
        }, publish)
    }

    pub(crate) fn cell_alignment(
        &self, document: &EngineDocument<E>, cell: CellParagraph,
    ) -> Result<ParagraphAlignment, DocumentError> {
        self.engine.cell_alignment(&document.document, cell)
    }

    pub(crate) fn cell_paragraph_geometry(&self, document: &EngineDocument<E>, cell: CellParagraph) -> Result<ParagraphGeometry, DocumentError> {
        self.engine.cell_paragraph_geometry(&document.document, cell)
    }

    pub(crate) fn set_cell_paragraph_margins(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, left: i32, right: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_cell_paragraph_margins(document, cell, left, right).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_cell_paragraph_indent(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, indent: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_cell_paragraph_indent(document, cell, indent).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn adjust_adjacent_cell_paragraph_margins(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        cells: [CellParagraph; 2], left_delta: i32, right_delta: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.adjust_adjacent_cell_paragraph_margins(document, cells, left_delta, right_delta).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_cell_alignment(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, alignment: ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            engine.set_cell_alignment(document, cell, alignment).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn align_table_cell_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, alignment: ParagraphAlignment,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, document| {
            engine.set_cell_alignment(document, cell, alignment)
        }, publish)
    }

    pub(crate) fn set_table_cell_padding(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, padding: Option<[i16; 4]>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let current = self.table_cell_padding(document, cell)?;
        if current.custom.then_some(current.stored) == padding {
            return Ok(version);
        }
        let (version, ()) = self.record_change(document, |engine, document| engine.set_table_cell_padding(document, cell, padding))?;
        Ok(version)
    }

    pub(crate) fn table_cell_size(
        &self, document: &EngineDocument<E>, cell: CellParagraph,
    ) -> Result<(PageLength, PageLength), DocumentError> {
        self.engine.table_cell_size(&document.document, cell)
    }

    pub(crate) fn equal_rows_pending(&self, doc: &EngineDocument<E>, table: TableAddress, columns: u16, rows: (u16, u16)) -> Result<bool, DocumentError> {
        self.engine.equal_rows_pending(&doc.document, table, columns, rows)
    }

    pub(crate) fn equalize_rows(&self, doc: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, columns: u16, rows: (u16, u16)) -> Result<DocumentVersion, DocumentError> {
        if doc.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !self.equal_rows_pending(doc, table, columns, rows)? {
            return Ok(version);
        }
        let (version, ()) = self.record_change(doc, |engine, doc| engine.equalize_rows(doc, table, columns, rows))?;
        Ok(version)
    }

    pub(crate) fn equal_columns_pending(&self, doc: &EngineDocument<E>, table: TableAddress, rows: u16, columns: (u16, u16)) -> Result<bool, DocumentError> {
        self.engine.equal_columns_pending(&doc.document, table, rows, columns)
    }

    pub(crate) fn equalize_columns(&self, doc: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress, rows: u16, columns: (u16, u16)) -> Result<DocumentVersion, DocumentError> {
        if doc.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !self.equal_columns_pending(doc, table, rows, columns)? {
            return Ok(version);
        }
        let (version, ()) = self.record_change(doc, |engine, doc| engine.equalize_columns(doc, table, rows, columns))?;
        Ok(version)
    }

    pub(crate) fn set_exact_table_row_height(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        cell: CellParagraph, height: PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (width, current) = self.table_cell_size(document, cell)?;
        if height == current {
            return Err(DocumentError::TableRowWouldChangeLayout);
        }
        let (version, ()) = self.record_change(document, |engine, document| {
            let before = engine.layout(document, 0..1)?;
            let rollback = engine.checkpoint(document)?;
            engine.set_table_cell_size(document, cell, (width, height))?;
            let validate = (|| {
                let after = engine.layout(document, 0..1)?;
                let ([original], [changed]) = (before.pages.as_slice(), after.pages.as_slice()) else {
                    return Err(DocumentError::TableRowWouldChangeLayout);
                };
                if before.total_pages != 1 || after.total_pages != 1
                    || original.table_cells.len() != 4 || changed.table_cells.len() != 4
                    || !original.merged_cells.is_empty() || !changed.merged_cells.is_empty()
                {
                    return Err(DocumentError::TableRowWouldChangeLayout);
                }
                // Same 96-DIP reference and tolerance as the G050 HWND check.
                const TOLERANCE: f64 = 0.05;
                let expected_height = f64::from(height.0) * 96.0 / 7200.0;
                for row in 0..2 {
                    for column in 0..2 {
                        let find = |page: &crate::DocumentPage| page.table_cells.iter().find(|region|
                            region.table == cell.table && region.row == row && region.column == column).copied();
                        let (Some(old), Some(new)) = (find(original), find(changed)) else {
                            return Err(DocumentError::TableRowWouldChangeLayout);
                        };
                        let target_height = if row == cell.row { expected_height } else { old.bounds.height };
                        if !((new.bounds.height - target_height).abs() < TOLERANCE
                            && (new.bounds.width - old.bounds.width).abs() < TOLERANCE
                            && (new.bounds.x - old.bounds.x).abs() < TOLERANCE)
                        {
                            return Err(DocumentError::TableRowWouldChangeLayout);
                        }
                    }
                }
                Ok(())
            })();
            if let Err(error) = validate {
                engine.restore(document, &rollback)?;
                return Err(error);
            }
            Ok(())
        })?;
        Ok(version)
    }

    pub(crate) fn set_table_cell_size(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        cell: CellParagraph, size: (PageLength, PageLength),
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if self.table_cell_size(document, cell)? == size {
            return Ok(version);
        }
        let (version, ()) = self.record_change(document, |engine, document| engine.set_table_cell_size(document, cell, size))?;
        Ok(version)
    }

    pub(crate) fn table_pagination(&self, document: &EngineDocument<E>, table: TableAddress) -> Result<crate::TablePagination, DocumentError> {
        self.engine.table_pagination(&document.document, table)
    }

    pub(crate) fn set_table_page_break(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        table: TableAddress, page_break: crate::TablePageBreak,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if self.table_pagination(document, table)?.page_break == page_break {
            return Ok(version);
        }
        let (version, ()) = self.record_change(document, |engine, document| engine.set_table_page_break(document, table, page_break))?;
        Ok(version)
    }

    pub(crate) fn set_table_pagination(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        table: TableAddress, options: crate::TablePagination,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if self.table_pagination(document, table)? == options {
            return Ok(version);
        }
        let (version, ()) = self.record_change(document, |engine, document| engine.set_table_pagination(document, table, options))?;
        Ok(version)
    }

    pub(crate) fn can_edit_table_span(
        &self, document: &EngineDocument<E>, table: TableAddress, edit: crate::model::TableSpanEdit,
    ) -> bool {
        self.engine.can_edit_table_span(&document.document, table, edit)
    }

    pub(crate) fn can_edit_nested_table_span(
        &self, document: &EngineDocument<E>, path: &crate::view_preferences::CellTablePath, edit: crate::model::TableSpanEdit,
    ) -> bool {
        self.engine.can_edit_nested_table_span(&document.document, path, edit)
    }

    pub(crate) fn edit_nested_table_span(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        path: &crate::view_preferences::CellTablePath, edit: crate::model::TableSpanEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, ()) = self.record_change(document, |engine, document| engine.edit_nested_table_span(document, path, edit))?;
        Ok(version)
    }

    pub(crate) fn edit_table_span(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        table: TableAddress, edit: crate::model::TableSpanEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, ()) = self.record_change(document, |engine, document| {
            engine.edit_table_span(document, table, edit)
        })?;
        Ok(version)
    }

    pub(crate) fn subdivide_body_cell(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, rows: u16, columns: u16,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.subdivide_body_cell(document, cell, rows, columns))
            .map(|(version, ())| version)
    }

    pub(crate) fn split_table_span_for_preview(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph, page: u32,
        validate: impl FnOnce(PageLayout, u32) -> Result<crate::DocumentPage, DocumentError>,
    ) -> Result<(DocumentVersion, crate::DocumentPage), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let next = version.next().ok_or(DocumentError::RevisionExhausted)?;
        let end = page.checked_add(1).ok_or(DocumentError::InvalidPageRange)?;
        #[cfg(windows)]
        let _policy = document.hold_edit_policy()?;
        let previous = self.engine.checkpoint(&mut document.document)?;
        let edit = crate::model::TableSpanEdit::Split { cell: (cell.row, cell.column) };
        let result = self.engine.edit_table_span(&mut document.document, cell.table, edit)
            .and_then(|()| self.engine.record_tracked_edit(&mut document.document, &previous))
            .and_then(|()| self.engine.layout(&document.document, page..end))
            .and_then(|layout| validate(layout, page));
        match result {
            Ok(page) => {
                document.history.record_edit(previous);
                document.version = next;
                Ok((next, page))
            }
            Err(error) => {
                self.engine.restore(&mut document.document, &previous)?;
                Err(error)
            }
        }
    }

    pub(crate) fn insert_table_column(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        table: TableAddress,
        selected_column: u16,
        side: TableColumnSide,
    ) -> Result<TableColumnReceipt, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, (inserted_column, dimensions)) = self.record_change(document, |engine, document| {
            engine.insert_table_column(document, table, selected_column, side)
        })?;
        Ok(TableColumnReceipt { version, table, inserted_column, dimensions })
    }

    pub(crate) fn cell_paragraph<'a>(
        &self,
        document: &'a EngineDocument<E>,
        address: CellParagraph,
    ) -> Result<&'a str, DocumentError> {
        self.engine.cell_paragraph(&document.document, address)
    }

    pub(crate) fn cell_caret_rect(
        &self,
        document: &EngineDocument<E>,
        at: CellTextPosition,
    ) -> Result<PageCaretRect, DocumentError> {
        self.engine.cell_caret_rect(&document.document, at)
    }

    pub(crate) fn hit_test_cell(
        &self,
        document: &EngineDocument<E>,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<CellTextPosition>, DocumentError> {
        self.engine.hit_test_cell(&document.document, page_index, x, y)
    }

    pub(crate) fn merged_primary_paragraph<'a>(&self, document: &'a EngineDocument<E>, target: CellParagraph) -> Result<&'a str, DocumentError> {
        self.engine.merged_primary_paragraph(&document.document, target)
    }

    pub(crate) fn replace_merged_primary_paragraph(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        target: CellParagraph, original: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, ()) = self.record_change(document, |engine, document| {
            engine.replace_merged_primary_paragraph(document, target, original, replacement)
        })?;
        Ok(version)
    }

    pub(crate) fn find_merged_primary_field_tail(&self, document: &EngineDocument<E>, target: CellParagraph, selected: &str)
        -> Result<std::ops::Range<usize>, DocumentError> {
        self.engine.find_merged_primary_field_tail(&document.document, target, selected)
    }

    pub(crate) fn replace_merged_primary_field_tail(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        range: crate::CellTextRange, original: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, ()) = self.record_change(document, |engine, document| {
            engine.replace_merged_primary_field_tail(document, range, original, replacement)
        })?;
        Ok(version)
    }

    pub(crate) fn replace_cell_text(
        &self,
        document: &mut EngineDocument<E>,
        request: ReplaceCellText<'_>,
    ) -> Result<CellEditReceipt, DocumentError> {
        if request.version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let text = self.cell_paragraph(document, request.range.paragraph)?;
        if text.get(request.range.bytes.clone()).is_none() {
            return Err(DocumentError::InvalidRange);
        }
        let before = document.version();
        let change = cell_text_change(text, &request);
        let (version, caret) = self.record_optional_change(document, |engine, document| {
            engine.replace_cell_text(document, request.range, request.replacement)
        })?;
        document.describe_edit(before, change.into_iter().collect());
        Ok(CellEditReceipt { version, caret })
    }

    /// Typing in a cell, as Hangul does it: the text changes and, in the same edit, the
    /// calculation fields that read the cell show their new values. A table the engine cannot
    /// calculate keeps its stored values.
    pub(crate) fn type_cell_text(
        &self,
        document: &mut EngineDocument<E>,
        request: ReplaceCellText<'_>,
    ) -> Result<CellEditReceipt, DocumentError> {
        if request.version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let text = self.cell_paragraph(document, request.range.paragraph)?;
        if text.get(request.range.bytes.clone()).is_none() {
            return Err(DocumentError::InvalidRange);
        }
        let input = request.range.paragraph;
        let before = document.version();
        let change = cell_text_change(text, &request);
        let (version, caret) = self.record_optional_change(document, |engine, document| {
            let (caret, changed) = engine.replace_cell_text(document, request.range, request.replacement)?;
            let refreshed = changed && engine.refresh_formulas_reading(document, input).unwrap_or(false);
            Ok((caret, changed || refreshed))
        })?;
        document.describe_edit(before, change.into_iter().collect());
        Ok(CellEditReceipt { version, caret })
    }

    /// [`Self::type_cell_text`] replacing `range` while a 각주/미주 mark at its start stays and the
    /// text goes after it (the character after a mark erased, or a block begun on its back side
    /// erased or typed over, 12-18).
    pub(crate) fn replace_cell_text_after_marks(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: CellTextRange, replacement: &str,
    ) -> Result<CellEditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let request = ReplaceCellText { version, range: range.clone(), replacement };
        let text = self.cell_paragraph(document, range.paragraph)?;
        if text.get(range.bytes.clone()).is_none() {
            return Err(DocumentError::InvalidRange);
        }
        let input = range.paragraph;
        let before = document.version();
        let change = cell_text_change(text, &request);
        let (version, caret) = self.record_optional_change(document, |engine, document| {
            let (caret, changed) = engine.replace_cell_text_after_marks(document, range, replacement)?;
            let refreshed = changed && engine.refresh_formulas_reading(document, input).unwrap_or(false);
            Ok((caret, changed || refreshed))
        })?;
        document.describe_edit(before, change.into_iter().collect());
        Ok(CellEditReceipt { version, caret })
    }

    /// Enter in a cell of text paragraphs: one edit that takes away the ordered block from `start`
    /// to `end` (none when they are the same) and splits the paragraph there, one undo step as in
    /// Hangul 2024 (12-17). Where the paragraph cannot split, the block still goes. With a block,
    /// `after_ruby` says it was begun on the back side of a 각주/미주 mark, which then stays.
    pub(crate) fn split_cell_paragraph(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        start: CellTextPosition, end: CellTextPosition, after_ruby: bool,
    ) -> Result<CellEditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_optional_change(document, |engine, document| {
            if start == end {
                return engine.split_cell_paragraph(document, start, after_ruby).map(|caret| (caret, true));
            }
            // A block of one paragraph begun on a 각주/미주 mark's back side (`after_ruby`) goes
            // without the mark, which stays in front of the split (12-19, as a nested cell's).
            if after_ruby && start.paragraph == end.paragraph && start.byte < end.byte {
                let range = CellTextRange { paragraph: start.paragraph, bytes: start.byte..end.byte };
                let (at, _) = engine.replace_cell_text_after_marks(document, range, "")?;
                let _ = engine.refresh_formulas_reading(document, start.paragraph);
                return Ok((engine.split_cell_paragraph(document, at, true).unwrap_or(at), true));
            }
            let at = engine.replace_cell_span(document, start, end, "")?;
            let _ = engine.refresh_formulas_reading(document, start.paragraph);
            Ok((engine.split_cell_paragraph(document, at, false).unwrap_or(at), true))
        })?;
        Ok(CellEditReceipt { version, caret })
    }

    /// BackSpace, Delete or typing over a block that crosses the paragraphs of one cell: one edit
    /// that joins them, as Hangul's does; the tables that read the cell recalculate in it.
    pub(crate) fn replace_cell_span(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        start: CellTextPosition, end: CellTextPosition, replacement: &str,
    ) -> Result<CellEditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if start == end && replacement.is_empty() {
            return Ok(CellEditReceipt { version, caret: start });
        }
        let (version, caret) = self.record_optional_change(document, |engine, document| {
            let caret = engine.replace_cell_span(document, start, end, replacement)?;
            let _ = engine.refresh_formulas_reading(document, start.paragraph);
            Ok((caret, true))
        })?;
        Ok(CellEditReceipt { version, caret })
    }

    pub(crate) fn replace_cell_text_with_recording<P>(
        &self, doc: &mut EngineDocument<E>, request: ReplaceCellText<'_>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(doc, request.version, |engine, document| {
            engine.replace_cell_text(document, request.range, request.replacement).map(|(_, changed)| changed)
        }, publish)
    }

    pub(crate) fn set_body_character_format(
        &self,
        document: &mut EngineDocument<E>,
        request: FormatBodyText,
    ) -> Result<DocumentVersion, DocumentError> {
        if request.version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let text = self.paragraph(document, request.range.paragraph)?;
        if !request.range.is_valid_in(text) {
            return Err(DocumentError::InvalidRange);
        }
        let (version, ()) = self.record_optional_change(document, |engine, document| {
            let changed = engine.set_body_character_format(document, request.range, request.format)?;
            Ok(((), changed))
        })?;
        Ok(version)
    }

    fn record_change<Outcome>(
        &self,
        document: &mut EngineDocument<E>,
        change: impl FnOnce(&E, &mut E::Document) -> Result<Outcome, DocumentError>,
    ) -> Result<(DocumentVersion, Outcome), DocumentError> {
        self.record_optional_change(document, |engine, document| {
            change(engine, document).map(|value| (value, true))
        })
    }

    fn record_optional_change<Outcome>(
        &self,
        document: &mut EngineDocument<E>,
        change: impl FnOnce(&E, &mut E::Document) -> Result<(Outcome, bool), DocumentError>,
    ) -> Result<(DocumentVersion, Outcome), DocumentError> {
        let next = document.version().next().ok_or(DocumentError::RevisionExhausted)?;
        #[cfg(windows)]
        let _policy = document.hold_edit_policy()?;
        let previous = self.engine.checkpoint(&mut document.document)?;
        let (result, changed) = change(&self.engine, &mut document.document)?;
        if changed {
            self.engine.record_tracked_edit(&mut document.document, &previous)?;
            document.history.record_edit(previous);
            document.version = next;
        }
        Ok((document.version(), result))
    }

    pub(crate) fn restore(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        direction: Direction,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let next = version.next().ok_or(DocumentError::RevisionExhausted)?;
        let target = document.history.target(direction).ok_or(DocumentError::HistoryUnavailable)?;
        #[cfg(windows)]
        let _policy = document.hold_edit_policy()?;
        let previous = self.engine.checkpoint(&mut document.document)?;
        self.engine.restore(&mut document.document, target)?;
        let changes = document.history.record_restore(direction, previous);
        document.version = next;
        // 한글 2024: undo moves recorded caret positions back with the text.
        let changes = match direction {
            Direction::Undo => changes.into_iter().rev().map(crate::TextChange::inverse).collect(),
            Direction::Redo => changes,
        };
        if !changes.is_empty() {
            document.push_text_changes(changes);
        }
        Ok(next)
    }

    pub(crate) fn encode(
        &self,
        document: &EngineDocument<E>,
        format: DocumentFormat,
    ) -> Result<Vec<u8>, DocumentError> {
        self.engine.encode(&document.document, format)
    }

    /// 미리 보기 이미지 저장: sets the preview picture the next save writes. It is not an edit:
    /// the version and history stay as they are.
    pub(crate) fn set_preview_png(&self, document: &mut EngineDocument<E>, png: Vec<u8>) -> Result<(), DocumentError> {
        self.engine.set_preview_png(&mut document.document, png)
    }

    pub(crate) fn layout(
        &self,
        document: &EngineDocument<E>,
        pages: Range<u32>,
    ) -> Result<PageLayout, DocumentError> {
        self.engine.layout(&document.document, pages)
    }

    pub(crate) fn section_line_numbers(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<crate::SectionLineNumbers, DocumentError> {
        self.engine.section_line_numbers(&document.document, section)
    }

    pub(crate) fn section_page_border_policy(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<crate::SectionPageBorderPolicy, DocumentError> {
        self.engine.section_page_border_policy(&document.document, section)
    }

    #[cfg(windows)]
    pub(crate) fn page_number_placement(&self, document: &EngineDocument<E>)
        -> Result<Option<crate::PageNumberPlacement>, DocumentError>
    {
        self.engine.page_number_placement(&document.document)
    }

    #[cfg(windows)]
    pub(crate) fn check_first_hwpx_page_number(&self, document: &EngineDocument<E>, anchor: Paragraph) -> Result<(), DocumentError> {
        self.engine.check_first_hwpx_page_number(&document.document, anchor)
    }

    #[cfg(windows)]
    pub(crate) fn set_page_number_placement(&self, document: &mut EngineDocument<E>, version: DocumentVersion,
        anchor: Paragraph, previous: Option<crate::PageNumberPlacement>, position: crate::PageNumberLocation,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version { return Err(DocumentError::StaleVersion); }
        self.record_optional_change(document, |engine, document| {
            engine.set_page_number_placement(document, anchor, previous, position).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_section_line_numbers_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, settings: crate::SectionLineNumbers,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| engine.set_section_line_numbers(doc, section, settings), publish)
    }

    pub(crate) fn set_section_line_numbers(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, settings: crate::SectionLineNumbers,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_line_numbers(document, section, settings)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_section_page_border_policy(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, settings: crate::SectionPageBorderPolicy,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_page_border_policy(document, section, settings)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn section_default_tab_spacing(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<crate::PageLength, DocumentError> {
        self.engine.section_default_tab_spacing(&document.document, section)
    }

    pub(crate) fn set_section_default_tab_spacing_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize,
        spacing: crate::PageLength, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| engine.set_section_default_tab_spacing(doc, section, spacing), publish)
    }

    pub(crate) fn set_section_default_tab_spacing(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, spacing: crate::PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_default_tab_spacing(document, section, spacing)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// G068: sets the section's default tab spacing and projects the changed document (the page
    /// an approved agent edit shows) before the change is recorded. See `record_projected_change`.
    pub(crate) fn set_section_default_tab_spacing_projected<T>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, spacing: crate::PageLength,
        project: impl FnOnce(&E::Document) -> Result<T, DocumentError>,
    ) -> Result<(DocumentVersion, Option<T>), DocumentError> {
        self.record_projected_change(document, version, |engine, document| {
            engine.set_section_default_tab_spacing(document, section, spacing)
        }, project)
    }

    /// G068: one change whose result must be projected before it is recorded. Like a manual edit,
    /// it holds the document's edit policy and records one Undo step. When the change or the
    /// projection fails, the checkpoint is restored: no new revision, no history entry, and both
    /// history stacks stay as they were, so the view shown before is never checked against the
    /// refused change. An unchanged document returns its version and no projection.
    pub(crate) fn record_projected_change<T>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        change: impl FnOnce(&E, &mut E::Document) -> Result<bool, DocumentError>,
        project: impl FnOnce(&E::Document) -> Result<T, DocumentError>,
    ) -> Result<(DocumentVersion, Option<T>), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let next = version.next().ok_or(DocumentError::RevisionExhausted)?;
        #[cfg(windows)]
        let _policy = document.hold_edit_policy()?;
        let previous = self.engine.checkpoint(&mut document.document)?;
        let changed = match change(&self.engine, &mut document.document) {
            Ok(changed) => changed,
            Err(error) => {
                self.engine.restore(&mut document.document, &previous)?;
                return Err(error);
            }
        };
        if !changed {
            return Ok((version, None));
        }
        self.engine.record_tracked_edit(&mut document.document, &previous)?;
        let projection = match project(&document.document) {
            Ok(projection) => projection,
            Err(error) => {
                self.engine.restore(&mut document.document, &previous)?;
                return Err(error);
            }
        };
        document.history.record_edit(previous);
        document.version = next;
        Ok((next, Some(projection)))
    }

    pub(crate) fn project_table_cells(
        &self, document: &EngineDocument<E>, pages: Range<u32>,
    ) -> Result<Vec<crate::model::TableCellPage>, DocumentError> {
        self.engine.project_table_cells(&document.document, pages)
    }

    pub(crate) fn section_columns(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<(u8, crate::PageLength), DocumentError> {
        self.engine.section_columns(&document.document, section)
    }

    pub(crate) fn set_section_columns_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, count: u8, gap: PageLength,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| engine.set_section_columns(doc, section, count, gap), publish)
    }

    pub(crate) fn set_section_columns(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, count: u8, gap: crate::PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_columns(document, section, count, gap)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn outline_scheme(&self, document: &EngineDocument<E>) -> Result<[(String, u8); 7], DocumentError> {
        self.engine.outline_scheme(&document.document)
    }

    pub(crate) fn set_outline_scheme(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, levels: &crate::text_format::OutlineScheme<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_outline_scheme(document, levels)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn section_column_separator(&self, document: &EngineDocument<E>, section: usize) -> Result<Option<(u8, u8, u32)>, DocumentError> {
        self.engine.section_column_separator(&document.document, section)
    }

    /// 어느 문서에서나 읽는 쪽 번호: (위치 1–10, 번호 모양 0–5, 줄표 넣기).
    pub(crate) fn section_page_number_anywhere(&self, document: &EngineDocument<E>, section: usize) -> Result<Option<(u8, u8, bool)>, DocumentError> {
        self.engine.section_page_number_anywhere(&document.document, section)
    }

    /// 어느 문서에서나 넣는 쪽 번호: (문단, 위치, 번호 모양, 줄표 넣기).
    pub(crate) fn set_section_page_number_anywhere(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, number: (usize, u8, u8, bool),
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_page_number_anywhere(document, section, number)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 쪽 번호의 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) 과 줄표 넣기.
    pub(crate) fn section_page_number_style(&self, document: &EngineDocument<E>, section: usize) -> Result<Option<(u8, bool)>, DocumentError> {
        self.engine.section_page_number_style(&document.document, section)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    pub(crate) fn section_column_direction(&self, document: &EngineDocument<E>, section: usize) -> Result<u8, DocumentError> {
        self.engine.section_column_direction(&document.document, section)
    }

    pub(crate) fn set_section_column_separator(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, line: Option<(u8, u8, u32)>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_column_separator(document, section, line)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 쪽 번호의 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) 과 줄표 넣기.
    pub(crate) fn set_section_page_number_style(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, style: Option<(u8, bool)>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_page_number_style(document, section, style)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    pub(crate) fn set_section_column_direction(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, direction: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_column_direction(document, section, direction)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    pub(crate) fn section_column_kind(&self, document: &EngineDocument<E>, section: usize) -> Result<u8, DocumentError> {
        self.engine.section_column_kind(&document.document, section)
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    pub(crate) fn set_section_column_kind(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, kind: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_column_kind(document, section, kind)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// 단별 너비: each column's width and the gap after it, in HWPUNIT; the last gap is 0.
    pub(crate) fn section_column_widths(&self, document: &EngineDocument<E>, section: usize) -> Result<Vec<(u32, u32)>, DocumentError> {
        self.engine.section_column_widths(&document.document, section)
    }

    /// Gives two or more columns widths of their own (단 너비 동일하게 off).
    pub(crate) fn set_section_column_widths(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, columns: &[(u32, u32)],
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_column_widths(document, section, columns)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn section_master_line(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<Option<String>, DocumentError> {
        self.engine.section_master_line(&document.document, section)
    }

    pub(crate) fn section_master_position(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<crate::PageLength, DocumentError> {
        self.engine.section_master_position(&document.document, section)
    }

    pub(crate) fn section_master_line_style(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<crate::contracts::MasterLineStyle, DocumentError> {
        self.engine.section_master_line_style(&document.document, section)
    }

    pub(crate) fn record_section_master_line<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, text: Option<&str>,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.set_section_master_line(doc, section, text)
        }, publish)
    }

    pub(crate) fn set_section_master_line(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, text: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_master_line(document, section, text)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_section_master_position(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, position: crate::PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_master_position(document, section, position)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    /// Publish a companion recording before committing the edit's version and history.
    pub(crate) fn set_master_position_with_recording<PublishError>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        section: usize, position: crate::PageLength, publish: impl FnOnce() -> Result<(), PublishError>,
    ) -> Result<Result<DocumentVersion, PublishError>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.set_section_master_position(doc, section, position)
        }, publish)
    }

    pub(crate) fn set_table_row_break_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        table: TableAddress, settings: crate::TablePagination, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.set_table_pagination(doc, table, settings)?;
            Ok(true)
        }, publish)
    }

    pub(crate) fn record_nested_bottom_caption_end<P>(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion, address: &crate::NestedCellAddress,
        source: &str, replacement: &str, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(doc, version, |engine, document| {
            engine.change_nested_bottom_caption_end(document, 0, address, source, replacement)
        }, publish)
    }

    pub(crate) fn record_nested_top_caption_end_for_mode<P>(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion, address: &crate::NestedCellAddress,
        source: &str, replacement: &str, hangul: bool, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(doc, version, |engine, document| {
            if hangul {
                if !crate::is_nested_hangul_caption_end_change(source, replacement) {
                    return Err(DocumentError::InvalidRange);
                }
                engine.change_nested_top_caption_hangul_end(document, 0, address, source, replacement)
            } else {
                engine.change_nested_top_caption_end(document, 0, address, source, replacement)
            }
        }, publish)
    }

    fn publish_recorded_edit<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        edit: impl FnOnce(&E, &mut E::Document) -> Result<bool, DocumentError>,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let next = version.next().ok_or(DocumentError::RevisionExhausted)?;
        #[cfg(windows)]
        let _policy = document.hold_edit_policy()?;
        let previous = self.engine.checkpoint(&mut document.document)?;
        let changed = match edit(&self.engine, &mut document.document) {
            Ok(changed) => changed,
            Err(error) => {
                self.engine.restore(&mut document.document, &previous)?;
                return Err(error);
            }
        };
        if !changed {
            return Ok(Ok(version));
        }
        self.engine.record_tracked_edit(&mut document.document, &previous)?;
        if let Err(error) = publish() {
            self.engine.restore(&mut document.document, &previous)?;
            return Ok(Err(error));
        }
        document.history.record_edit(previous);
        document.version = next;
        Ok(Ok(next))
    }

    pub(crate) fn set_section_png_background(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, bytes: &[u8], sha256: [u8; 32],
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_png_background(document, section, bytes, sha256)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn section_png_background_sha256(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<Option<[u8; 32]>, DocumentError> {
        self.engine.section_png_background_sha256(&document.document, section)
    }

    pub(crate) fn section_solid_background(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<Option<[u8; 3]>, DocumentError> {
        self.engine.section_solid_background(&document.document, section)
    }

    pub(crate) fn set_section_solid_background_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize,
        color: Option<[u8; 3]>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| engine.set_section_solid_background(doc, section, color), publish)
    }

    pub(crate) fn set_section_solid_background(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, color: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_solid_background(document, section, color)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn section_parity_background(
        &self, document: &EngineDocument<E>, section: usize, parity: crate::BackgroundParity,
    ) -> Result<Option<[u8; 3]>, DocumentError> {
        self.engine.section_parity_background(&document.document, section, parity)
    }

    pub(crate) fn section_page_gradient(
        &self, document: &EngineDocument<E>, section: usize, parity: Option<crate::BackgroundParity>,
    ) -> Result<Option<crate::PageGradient>, DocumentError> {
        self.engine.section_page_gradient(&document.document, section, parity)
    }

    pub(crate) fn set_section_parity_background(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, parity: crate::BackgroundParity, color: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_parity_background(document, section, parity, color)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_section_page_gradient(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, parity: Option<crate::BackgroundParity>, gradient: crate::PageGradient,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_page_gradient(document, section, parity, gradient)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn replace_section_page_gradient(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize, parity: Option<crate::BackgroundParity>, color: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.replace_section_page_gradient(document, section, parity, color)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn section_page_binding(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<crate::PageBinding, DocumentError> {
        self.engine.section_page_binding(&document.document, section)
    }

    pub(crate) fn set_section_range_page_binding(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, sections: std::ops::Range<usize>,
        binding: crate::PageBinding,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_range_page_binding(document, sections, binding)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }
    pub(crate) fn section_page_grid(
        &self, document: &EngineDocument<E>, section: usize,
    ) -> Result<(i16, i16), DocumentError> {
        self.engine.section_page_grid(&document.document, section)
    }

    pub(crate) fn set_section_range_page_grid(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, sections: std::ops::Range<usize>,
        grid: (i16, i16),
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_range_page_grid(document, sections, grid)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }


    pub(crate) fn section_page_setup(
        &self,
        document: &EngineDocument<E>,
        section: usize,
    ) -> Result<SectionPageSetup, DocumentError> {
        self.engine.section_page_setup(&document.document, section)
    }

    pub(crate) fn set_section_page_setup(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        section: usize,
        setup: SectionPageSetup,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_page_setup(document, section, setup)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_section_page_setup_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize,
        setup: SectionPageSetup, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| engine.set_section_page_setup(doc, section, setup), publish)
    }

    pub(crate) fn set_all_section_page_setup(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        setup: SectionPageSetup,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_all_section_page_setup(document, setup)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_section_range_page_setup(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        sections: Range<usize>, setup: SectionPageSetup,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_section_range_page_setup(document, sections, setup)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn pdf(
        &self,
        document: &EngineDocument<E>,
        pages: Range<u32>,
    ) -> Result<Vec<u8>, DocumentError> {
        self.engine.pdf(&document.document, pages)
    }

    pub(crate) fn print_pdf(&self, document: &EngineDocument<E>, pages: Range<u32>, omit: u8) -> Result<Vec<u8>, DocumentError> {
        self.engine.print_pdf(&document.document, pages, omit)
    }

    pub(crate) fn printed_page_numbers(&self, document: &EngineDocument<E>) -> Result<Vec<u32>, DocumentError> {
        self.engine.printed_page_numbers(&document.document)
    }

    pub(crate) fn preview_pdf_pages(
        &self, document: &EngineDocument<E>, pages: &[u32],
    ) -> Result<Vec<u8>, DocumentError> {
        self.engine.preview_pdf_pages(&document.document, pages)
    }

    pub(crate) fn caret_rect(&self, document: &EngineDocument<E>, at: TextPosition) -> Result<BodyCaretRect, DocumentError> {
        self.engine.caret_rect(&document.document, at)
    }

    pub(crate) fn body_range_has_single_character_shape(&self, document: &EngineDocument<E>, range: TextRange)
        -> Result<bool, DocumentError>
    {
        self.engine.body_range_has_single_character_shape(&document.document, range)
    }

    pub(crate) fn body_character_format_at(
        &self,
        document: &EngineDocument<E>,
        at: TextPosition,
    ) -> Result<BodyCharacterFormat, DocumentError> {
        self.engine.body_character_format_at(&document.document, at)
    }

    pub(crate) fn body_underline_at(
        &self,
        document: &EngineDocument<E>,
        at: TextPosition,
    ) -> Result<BodyUnderline, DocumentError> {
        self.engine.body_underline_at(&document.document, at)
    }

    pub(crate) fn set_body_underline(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        range: TextRange,
        enabled: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_body_underline(document, range, enabled)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_strike_at(
        &self,
        document: &EngineDocument<E>,
        at: TextPosition,
    ) -> Result<Option<bool>, DocumentError> {
        self.engine.body_strike_at(&document.document, at)
    }

    pub(crate) fn set_body_strike(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        range: TextRange,
        enabled: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_body_strike(document, range, enabled)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_text_color_at(
        &self,
        document: &EngineDocument<E>,
        at: TextPosition,
    ) -> Result<[u8; 4], DocumentError> {
        self.engine.body_text_color_at(&document.document, at)
    }

    pub(crate) fn set_body_text_color(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        range: TextRange,
        rgb: [u8; 3],
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_body_text_color(document, range, rgb)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_shade_color_at(
        &self,
        document: &EngineDocument<E>,
        at: TextPosition,
    ) -> Result<[u8; 4], DocumentError> {
        self.engine.body_shade_color_at(&document.document, at)
    }

    pub(crate) fn set_body_shade_color(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        range: TextRange,
        rgb: [u8; 3],
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_body_shade_color(document, range, rgb)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_script_at(
        &self,
        document: &EngineDocument<E>,
        at: TextPosition,
    ) -> Result<crate::BodyScript, DocumentError> {
        self.engine.body_script_at(&document.document, at)
    }

    pub(crate) fn set_body_script(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        range: TextRange,
        script: crate::BodyScript,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_body_script(document, range, script)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_plain_body_character_shape(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        range: TextRange,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_plain_body_character_shape(document, range)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_font_size_at(
        &self,
        document: &EngineDocument<E>,
        at: TextPosition,
    ) -> Result<i32, DocumentError> {
        self.engine.body_font_size_at(&document.document, at)
    }

    pub(crate) fn set_body_font_size(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        range: TextRange,
        size: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_body_font_size(document, range, size)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_font_ids_at(
        &self,
        document: &EngineDocument<E>,
        at: TextPosition,
    ) -> Result<[u16; 7], DocumentError> {
        self.engine.body_font_ids_at(&document.document, at)
    }

    pub(crate) fn body_font_range_ids(
        &self, document: &EngineDocument<E>, range: TextRange,
    ) -> Result<([u16; 7], [bool; 7]), DocumentError> {
        self.engine.body_font_range_ids(&document.document, range)
    }

    pub(crate) fn is_plain_ttf_font(
        &self, document: &EngineDocument<E>, language: usize, id: u16,
    ) -> Result<bool, DocumentError> {
        self.engine.is_plain_ttf_font(&document.document, language, id)
    }

    pub(crate) fn font_declarations(
        &self, document: &EngineDocument<E>, language: usize,
    ) -> Result<Vec<(u16, String)>, DocumentError> {
        self.engine.font_declarations(&document.document, language)
    }

    pub(crate) fn add_verified_ttf_to_body_fonts(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: TextRange,
        names: [&str; 7], confirmed_ttf: [bool; 7],
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.add_verified_ttf_to_body_fonts(document, range, names, confirmed_ttf)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_body_font_ids(
        &self,
        document: &mut EngineDocument<E>,
        version: DocumentVersion,
        range: TextRange,
        font_ids: [u16; 7],
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_body_font_ids(document, range, font_ids)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_character_metrics_at(
        &self, document: &EngineDocument<E>, at: TextPosition,
    ) -> Result<crate::BodyCharacterMetrics, DocumentError> {
        self.engine.body_character_metrics_at(&document.document, at)
    }

    pub(crate) fn set_body_character_metrics(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: TextRange, metrics: crate::BodyCharacterMetrics,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_body_character_metrics(document, range, metrics)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_character_effects_at(
        &self, document: &EngineDocument<E>, at: TextPosition,
    ) -> Result<crate::BodyCharacterEffects, DocumentError> {
        self.engine.body_character_effects_at(&document.document, at)
    }

    pub(crate) fn set_body_character_effects(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: TextRange, effects: crate::BodyCharacterEffects,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_body_character_effects(document, range, effects)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_character_decoration_at(
        &self, document: &EngineDocument<E>, at: TextPosition,
    ) -> Result<(Option<[u8; 3]>, Option<[u8; 3]>), DocumentError> {
        self.engine.body_character_decoration_at(&document.document, at)
    }

    pub(crate) fn set_body_character_decoration(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: TextRange,
        border: Option<[u8; 3]>, fill: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_body_character_decoration(document, range, border, fill)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn body_character_frame_at(&self, document: &EngineDocument<E>, at: TextPosition) -> Result<crate::CharacterFrame, DocumentError> {
        self.engine.body_character_frame_at(&document.document, at)
    }

    pub(crate) fn set_body_character_frame(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: TextRange, frame: crate::CharacterFrame,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_body_character_frame(document, range, frame)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn hit_test_body(
        &self,
        document: &EngineDocument<E>,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<TextPosition>, DocumentError> {
        self.engine.hit_test_body(&document.document, page_index, x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CellTextPosition, CellTextRange, CharacterFormat, TableDimensions, TextRange};

    const FIRST_PARAGRAPH: Paragraph = Paragraph { section: 0, index: 0 };

    struct TestEngine;

    impl DocumentEngine for TestEngine {
        type Document = String;

        fn paragraph_alignment(&self, _: &String, _: Paragraph) -> Result<ParagraphAlignment, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_paragraph_alignment(&self, _: &mut String, _: Paragraph, _: ParagraphAlignment) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }
        type Checkpoint = String;
        type PageHideTarget = ();
        type BodyPageRemovalTarget = ();

        fn cell_caret_rect(&self, _: &String, _: CellTextPosition) -> Result<PageCaretRect, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn hit_test_cell(&self, _: &String, _: u32, _: f64, _: f64) -> Result<Option<CellTextPosition>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn section_line_numbers(&self, _: &String, _: usize) -> Result<crate::SectionLineNumbers, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn section_page_border_policy(&self, _: &String, _: usize) -> Result<crate::SectionPageBorderPolicy, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_section_line_numbers(&self, _: &mut String, _: usize, _: crate::SectionLineNumbers) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_section_page_border_policy(&self, _: &mut String, _: usize, _: crate::SectionPageBorderPolicy) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn section_default_tab_spacing(&self, _: &String, _: usize) -> Result<crate::PageLength, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_section_default_tab_spacing(&self, _: &mut String, _: usize, _: crate::PageLength) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn section_columns(&self, _: &String, _: usize) -> Result<(u8, crate::PageLength), DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_section_columns(&self, _: &mut String, _: usize, _: u8, _: crate::PageLength) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn section_master_line(&self, _: &String, _: usize) -> Result<Option<String>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn section_master_position(&self, _: &String, _: usize) -> Result<crate::PageLength, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_section_master_line(&self, _: &mut String, _: usize, _: Option<&str>) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_section_master_position(&self, _: &mut String, _: usize, _: crate::PageLength) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_section_png_background(&self, _: &mut String, _: usize, _: &[u8], _: [u8; 32]) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn section_png_background_sha256(&self, _: &String, _: usize) -> Result<Option<[u8; 32]>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn section_solid_background(&self, _: &String, _: usize) -> Result<Option<[u8; 3]>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_section_solid_background(&self, _: &mut String, _: usize, _: Option<[u8; 3]>) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn section_parity_background(&self, _: &String, _: usize, _: crate::BackgroundParity) -> Result<Option<[u8; 3]>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn section_page_gradient(&self, _: &String, _: usize, _: Option<crate::BackgroundParity>) -> Result<Option<crate::PageGradient>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_section_parity_background(&self, _: &mut String, _: usize, _: crate::BackgroundParity, _: Option<[u8; 3]>) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_section_page_gradient(&self, _: &mut String, _: usize, _: Option<crate::BackgroundParity>, _: crate::PageGradient) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn replace_section_page_gradient(&self, _: &mut String, _: usize, _: Option<crate::BackgroundParity>, _: Option<[u8; 3]>) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn section_page_setup(&self, _: &String, _: usize) -> Result<SectionPageSetup, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_section_page_setup(&self, _: &mut String, _: usize, _: SectionPageSetup) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_all_section_page_setup(&self, _: &mut String, _: SectionPageSetup) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_section_range_page_setup(&self, _: &mut String, _: std::ops::Range<usize>, _: SectionPageSetup) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn create(&self) -> Result<String, DocumentError> {
            Ok(String::new())
        }

        fn open(&self, bytes: &[u8]) -> Result<String, DocumentError> {
            String::from_utf8(bytes.to_vec()).map_err(|_| DocumentError::InvalidDocument)
        }

        fn checkpoint(&self, doc: &mut String) -> Result<String, DocumentError> {
            Ok(doc.clone())
        }

        fn restore(&self, doc: &mut String, checkpoint: &String) -> Result<(), DocumentError> {
            doc.clone_from(checkpoint);
            Ok(())
        }

        fn paragraph<'a>(&self, doc: &'a String, _: Paragraph) -> Result<&'a str, DocumentError> {
            Ok(doc)
        }

        fn replace(&self, doc: &mut String, range: TextRange, value: &str) -> Result<(), DocumentError> {
            if value == "실패" {
                return Err(DocumentError::EngineFailure);
            }
            doc.replace_range(range.bytes, value);
            Ok(())
        }

        fn can_insert_page_break(&self, _: &String, _: TextPosition) -> bool { false }

        fn insert_page_break(&self, _: &mut String, _: TextPosition) -> Result<TextPosition, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn replace_body_note_text(
            &self, doc: &mut String, address: crate::note_editing::BodyNoteAddress,
            bytes: Range<usize>, value: &str,
        ) -> Result<(usize, TextPosition, bool), DocumentError> {
            let changed = doc.get(bytes.clone()).ok_or(DocumentError::InvalidRange)? != value;
            let caret_byte = bytes.start + value.len();
            self.replace(doc, TextRange { paragraph: address.anchor, bytes }, value)?;
            Ok((caret_byte, TextPosition { paragraph: address.anchor, byte: 0 }, changed))
        }

        fn split_paragraph(&self, _: &mut String, _: TextPosition) -> Result<TextPosition, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn insert_section_break(&self, _: &mut String, _: TextPosition) -> Result<TextPosition, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn page_hide_target(&self, _: &String, _: u32) -> Result<Self::PageHideTarget, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_page_hide_flags(&self, _: &mut String, _: u32, _: &Self::PageHideTarget,
            _: crate::PageHideFlags) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn preview_body_page_removal(&self, _: &String, _: u32) -> Result<Self::BodyPageRemovalTarget, DocumentError> {
            Err(DocumentError::Unsupported)
        }
        fn remove_body_page(&self, _: &mut String, _: u32, _: &Self::BodyPageRemovalTarget) -> Result<TextPosition, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn can_remove_empty_section(&self, _: &String, _: TextPosition) -> bool {
            false
        }

        fn remove_empty_section(&self, _: &mut String, _: TextPosition) -> Result<TextPosition, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn merge_section_boundary(&self, _: &mut String, _: usize) -> Result<TextPosition, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn join_paragraphs(&self, _: &mut String, _: Paragraph) -> Result<TextPosition, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn insert_table(&self, _: &mut String, _: TextPosition, _: u16, _: u16) -> Result<(), DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn insert_table_with_width(
            &self, _: &mut String, _: TextPosition, _: u16, _: u16, _: PageLength,
        ) -> Result<(TableAddress, TableDimensions, PageLength), DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn insert_inline_png(
            &self, _: &mut String, _: TextPosition, _: crate::model::PageLength, _: crate::model::PageLength, _: &[u8],
        ) -> Result<(), DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn header_footers(&self, _: &String, _: usize) -> Result<Vec<HeaderFooterAddress>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn create_header_footer(
            &self, _: &mut String, _: usize, _: HeaderFooterKind, _: HeaderFooterPages,
        ) -> Result<HeaderFooterAddress, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn header_footer_text<'a>(&self, _: &'a String, _: HeaderFooterAddress) -> Result<&'a str, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn replace_header_footer_text(
            &self, _: &mut String, _: HeaderFooterAddress, _: Range<usize>, _: &str,
        ) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn tables(&self, _: &String, _: Paragraph) -> Result<Vec<TableAddress>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn insert_table_row(&self, _: &mut String, _: TableAddress, _: u16) -> Result<TableDimensions, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn preview_table_formulas(
            &self, _: &String, _: crate::model::TableFormulaFill<'_>,
        ) -> Result<Vec<String>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn fill_table_formulas(
            &self, _: &mut String, _: crate::model::TableFormulaFill<'_>,
        ) -> Result<(), DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn preview_table_calculation(
            &self, _: &String, _: CellParagraph, _: &str, _: crate::model::TablePrecision, _: bool,
        ) -> Result<String, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn preview_table_dates(
            &self, _: &String, _: CellParagraph, _: (u16, u16), _: crate::model::TableDateStep,
        ) -> Result<Vec<String>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn preview_table_integers(
            &self, _: &String, _: CellParagraph, _: (u16, u16),
        ) -> Result<Vec<String>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn fill_table_integers(
            &self, _: &mut String, _: CellParagraph, _: (u16, u16),
        ) -> Result<usize, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn edit_table_values(
            &self, _: &mut String, _: crate::model::TableValueEdit<'_>,
        ) -> Result<(crate::model::TableValueOutcome, bool), DocumentError> {
            Err(DocumentError::Unsupported)
        }
        fn table_pagination(&self, _: &String, _: TableAddress) -> Result<crate::TablePagination, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_table_pagination(&self, _: &mut String, _: TableAddress, _: crate::TablePagination) -> Result<(), DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_table_page_break(&self, _: &mut String, _: TableAddress, _: crate::TablePageBreak) -> Result<(), DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn can_edit_table_span(&self, _: &String, _: TableAddress, _: crate::model::TableSpanEdit) -> bool { false }
        fn can_edit_nested_table_span(&self, _: &String, _: &crate::view_preferences::CellTablePath, _: crate::model::TableSpanEdit) -> bool { false }
        fn edit_nested_table_span(&self, _: &mut String, _: &crate::view_preferences::CellTablePath, _: crate::model::TableSpanEdit) -> Result<(), DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn edit_table_span(
            &self, _: &mut String, _: TableAddress, _: crate::model::TableSpanEdit,
        ) -> Result<(), DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn insert_table_column(
            &self, _: &mut String, _: TableAddress, _: u16, _: TableColumnSide,
        ) -> Result<(u16, TableDimensions), DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn cell_paragraph<'a>(&self, _: &'a String, _: CellParagraph) -> Result<&'a str, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn replace_cell_text(&self, _: &mut String, _: CellTextRange, _: &str) -> Result<(CellTextPosition, bool), DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn encode(&self, doc: &String, _: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
            Ok(doc.as_bytes().to_vec())
        }

        fn layout(&self, _: &String, _: Range<u32>) -> Result<PageLayout, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn pdf(&self, _: &String, _: Range<u32>) -> Result<Vec<u8>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn caret_rect(&self, _: &String, _: TextPosition) -> Result<BodyCaretRect, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn hit_test_body(&self, _: &String, _: u32, _: f64, _: f64) -> Result<Option<TextPosition>, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_body_character_format(&self, _: &mut String, _: TextRange, _: CharacterFormat) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn body_character_format_at(&self, _: &String, _: TextPosition) -> Result<BodyCharacterFormat, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn body_underline_at(&self, _: &String, _: TextPosition) -> Result<BodyUnderline, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn set_body_underline(&self, _: &mut String, _: TextRange, _: bool) -> Result<bool, DocumentError> {
            Err(DocumentError::Unsupported)
        }

        fn editable_body_paragraphs<'a>(&self, document: &'a String) -> impl Iterator<Item = (Paragraph, &'a str)> + 'a {
            std::iter::once((FIRST_PARAGRAPH, document.as_str()))
        }

        fn source_locations<'a>(&self, _: &'a String) -> impl Iterator<Item = DocumentSourceLocation> + 'a {
            std::iter::once(DocumentSourceLocation::Body(FIRST_PARAGRAPH))
        }

        fn source_text<'a>(&self, document: &'a String, location: DocumentSourceLocation) -> Result<&'a str, DocumentError> {
            match location {
                DocumentSourceLocation::Body(paragraph) => self.paragraph(document, paragraph),
                DocumentSourceLocation::Cell(_) => Err(DocumentError::Unsupported),
            }
        }

        fn replace_body_ranges(&self, _: &mut String, _: &[TextRange], _: &str) -> Result<usize, DocumentError> {
            Err(DocumentError::Unsupported)
        }
    }

    fn replace(version: DocumentVersion, bytes: Range<usize>, replacement: &str) -> ReplaceText<'_> {
        ReplaceText { version, range: TextRange { paragraph: FIRST_PARAGRAPH, bytes }, replacement }
    }

    #[test]
    fn literal_body_search_reports_when_the_match_limit_is_exceeded() {
        let editing = Editing::new(TestEngine);
        let mut document = editing.create(DocumentId(1)).unwrap();
        let text = "한".repeat(MAX_BODY_MATCHES + 1);
        let original = document.version();
        let version = editing.replace(&mut document, replace(original, 0..0, &text)).unwrap();
        let matches = editing.find_body_text(&document, "한").unwrap();
        assert_eq!(matches.version, version);
        assert!(matches.has_more);
        assert_eq!(matches.ranges.len(), MAX_BODY_MATCHES);
        assert_eq!(matches.ranges.last().unwrap().bytes.end, MAX_BODY_MATCHES * "한".len());
        assert_eq!(
            editing.replace_all_body_text(&mut document, version, "한", "다"),
            Err(DocumentError::TooManyMatches),
        );
        assert_eq!(document.version(), version);
        assert_eq!(editing.paragraph(&document, FIRST_PARAGRAPH).unwrap(), text);
    }

    #[test]
    fn stale_or_failed_edits_keep_the_current_version_and_text() {
        let editing = Editing::new(TestEngine);
        let mut doc = editing.create(DocumentId(1)).unwrap();
        let old = doc.version();
        let current = editing.replace(&mut doc, replace(old, 0..0, "한글")).unwrap();

        assert_eq!(editing.replace(&mut doc, replace(old, 0..3, "대체")), Err(DocumentError::StaleVersion));
        assert_eq!(editing.replace(&mut doc, replace(current, 0..1, "대체")), Err(DocumentError::InvalidRange));
        assert_eq!(editing.replace(&mut doc, replace(current, 0..3, "실패")), Err(DocumentError::EngineFailure));
        assert_eq!(doc.version(), current);
        assert_eq!(editing.encode(&doc, DocumentFormat::Hwp).unwrap(), "한글".as_bytes());
    }

    #[test]
    fn edit_with_same_bytes_keeps_the_reopened_version() {
        let editing = Editing::new(TestEngine);
        let mut doc = editing.open(DocumentId(3), "한글".as_bytes()).unwrap();
        let current = doc.version();

        assert_eq!(editing.replace(&mut doc, replace(current, 0..3, "한")), Ok(current));
    }

    #[test]
    fn note_replacement_records_one_undo_and_preserves_the_return_position() {
        use crate::note_editing::{BodyNoteAddress, BodyNoteKind, ReplaceBodyNoteText};
        let editing = Editing::new(TestEngine);
        let mut doc = editing.open(DocumentId(4), "각주😀".as_bytes()).unwrap();
        let original = doc.version();
        let address = BodyNoteAddress {
            anchor: FIRST_PARAGRAPH, control: 2, paragraph: 0, kind: BodyNoteKind::Footnote,
        };
        let request = |version, bytes, replacement| ReplaceBodyNoteText { version, address, bytes, replacement };
        let start = "각주".len();
        let end = "각주😀".len();
        let unchanged = editing.replace_body_note_text(&mut doc, request(original, start..end, "😀")).unwrap();
        assert_eq!(unchanged.version, original);
        assert_eq!(editing.restore(&mut doc, original, Direction::Undo), Err(DocumentError::HistoryUnavailable));

        let applied = editing.replace_body_note_text(&mut doc, request(original, start..end, "한글")).unwrap();
        assert_eq!(applied.caret_byte, "각주한글".len());
        assert_eq!(applied.return_to, TextPosition { paragraph: FIRST_PARAGRAPH, byte: 0 });
        assert_eq!(editing.replace_body_note_text(&mut doc, request(original, start..end, "😀")),
            Err(DocumentError::StaleVersion));
        let undone = editing.restore(&mut doc, applied.version, Direction::Undo).unwrap();
        assert_eq!(editing.encode(&doc, DocumentFormat::Hwp).unwrap(), "각주😀".as_bytes());
        assert_eq!(editing.restore(&mut doc, undone, Direction::Undo), Err(DocumentError::HistoryUnavailable));
        editing.restore(&mut doc, undone, Direction::Redo).unwrap();
        assert_eq!(editing.encode(&doc, DocumentFormat::Hwp).unwrap(), "각주한글".as_bytes());
    }
}

impl Editing<crate::adapters::RhwpWrap> {
    #[cfg(windows)]
    pub(crate) fn replace_inline_equation_script(
        &self, doc: &mut EngineDocument<crate::adapters::RhwpWrap>, format: DocumentFormat,
page: u32, owner: BodyObjectAddress, original: &str, script: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.record_optional_change(doc, |engine, document| {
            crate::contracts::DocumentApprovals::replace_inline_equation_script(engine, document, format, page, owner, original, script)
                .map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    #[cfg(windows)]
    pub(crate) fn replace_group_text_line(
        &self, doc: &mut EngineDocument<crate::adapters::RhwpWrap>, format: DocumentFormat,
        point: (f64, f64), hit: &crate::DirectGroupTextHit, original: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.record_optional_change(doc, |engine, document| {
            crate::contracts::DocumentApprovals::replace_group_text_line(engine, document, format, point, hit, original, replacement)
                .map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    #[cfg(windows)]
    pub(crate) fn replace_nested_group_text_line(
        &self, doc: &mut EngineDocument<crate::adapters::RhwpWrap>, format: DocumentFormat,
        point: (f64, f64), hit: &crate::NestedGroupTextHit, original: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.record_optional_change(doc, |engine, document| {
            crate::contracts::DocumentApprovals::replace_nested_group_text_line(
                engine, document, format, point, hit, original, replacement,
            ).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    #[cfg(windows)]
    pub(crate) fn replace_deep_group_text_line(
        &self, doc: &mut EngineDocument<crate::adapters::RhwpWrap>, format: DocumentFormat,
        point: (f64, f64), hit: &crate::DeepGroupTextHit, original: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.record_optional_change(doc, |engine, document| {
            crate::contracts::DocumentApprovals::replace_deep_group_text_line(
                engine, document, format, point, hit, original, replacement,
            ).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn apply_stored_sum_refresh(
        &self, doc: &mut EngineDocument<crate::adapters::RhwpWrap>, source: CellParagraph,
        approved: &crate::adapters::StoredSumPlan,
    ) -> Result<DocumentVersion, DocumentError> {
        self.record_optional_change(doc, |engine, document| {
            engine.apply_stored_sum_refresh(document, source, approved).map(|changed| ((), changed))
        }).map(|(version, ())| version)
    }
    pub(crate) fn apply_body_page_paper_paste(
        &self, target: &mut EngineDocument<crate::adapters::RhwpWrap>,
        source: &<crate::adapters::RhwpWrap as DocumentEngine>::Document,
        source_page: u32, approved: &crate::adapters::engine_calls::BodyPagePaperPastePlan,
    ) -> Result<EditReceipt, DocumentError> {
        let (version, caret) = self.record_change(target, |engine, document| {
            crate::contracts::DocumentApprovals::apply_body_page_paper_paste(engine, document, source, source_page, approved)
        })?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn append_png_body_page(
        &self, doc: &mut EngineDocument<crate::adapters::RhwpWrap>,
        source: &crate::adapters::engine_calls::PngBodyPageSource, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        let (version, caret) = self.record_change(doc, |engine, document| {
            crate::contracts::DocumentApprovals::append_png_body_page(engine, document, source, at)
        })?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn append_png_page_transfer(
        &self, doc: &mut EngineDocument<crate::adapters::RhwpWrap>,
        evidence: &crate::adapters::engine_calls::PngBodyPageTransfer, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        let (version, caret) = self.record_change(doc, |engine, document| {
            crate::contracts::DocumentApprovals::append_png_page_transfer(engine, document, evidence, at)
        })?;
        Ok(EditReceipt { version, caret })
    }
}

#[cfg(test)]
#[test]
fn n010_date_fill_retains_seed_separator_in_both_formats() {
    use crate::{CellTextRange, ReplaceCellText, TableDateStep, TableValueEdit, TableValueOutcome};

    let host = Paragraph { section: 0, index: 0 };
    let mut editor = crate::open();
    for (seed, expected) in [
        ("2024-01-31", Some(["2024-02-29", "2024-03-31"])),
        ("2024.01.31", Some(["2024.02.29", "2024.03.31"])),
        ("2024년 01월 31일", Some(["2024년 02월 29일", "2024년 03월 31일"])),
        ("2024년 01월 31일 (수)", Some(["2024년 02월 29일 (목)", "2024년 03월 31일 (일)"])),
        ("2024년 1월 31일", Some(["2024년 2월 29일", "2024년 3월 31일"])),
        ("2024년 1월 3일 (수)", Some(["2024년 2월 3일 (토)", "2024년 3월 3일 (일)"])),
        ("2024년 01월 31일 (목)", None),
        ("2024년 001월 31일", None),
        ("2024.01-31", None),
        ("9999.12.31", None),
    ] {
        let blank = editor.create_document().unwrap();
        let created = editor.insert_table(blank, TextPosition { paragraph: host, byte: 0 }, 3, 2).unwrap();
        let table = editor.tables(created, host).unwrap()[0];
        let at = |table, row, column| CellParagraph { table, row, column, paragraph: 0 };
        let seed_cell = at(table, 0, 0);
        let original = editor.replace_cell_text(ReplaceCellText {
            version: created, range: CellTextRange { paragraph: seed_cell, bytes: 0..0 }, replacement: seed,
        }).unwrap().version;
        let original = editor.replace_cell_text(ReplaceCellText {
            version: original, range: CellTextRange { paragraph: at(table, 1, 1), bytes: 0..0 }, replacement: "보존",
        }).unwrap().version;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = editor.encode_document(original, format).unwrap();
            let base = editor.open_document(&bytes).unwrap();
            let baseline = editor.encode_document(base, format).unwrap();
            let table = editor.tables(base, host).unwrap()[0];
            let seed_cell = at(table, 0, 0);
            let step = TableDateStep::Months(1);
            let through = (2, 0);
            let request = TableValueEdit::FillDates { seed: seed_cell, through, step };
            let preview = editor.preview_table_dates(base, seed_cell, through, step);
            assert_eq!(editor.encode_document(base, format).unwrap(), baseline);
            let Some(expected) = expected else {
                assert_eq!(preview, Err(DocumentError::InvalidTableDate));
                assert_eq!(editor.edit_table_values(base, request), Err(DocumentError::InvalidTableDate));
                assert_eq!(editor.encode_document(base, format).unwrap(), baseline);
                assert_eq!(editor.undo(base), Err(DocumentError::HistoryUnavailable));
                continue;
            };
            assert_eq!(preview.unwrap(), expected);
            let filled = editor.edit_table_values(base, request).unwrap();
            assert_eq!(filled.outcome, TableValueOutcome::DatesFilled(2));
            assert_eq!(filled.version.revision, base.revision + 1);
            assert_eq!(editor.edit_table_values(base, request), Err(DocumentError::StaleVersion));
            let output = editor.encode_document(filled.version, format).unwrap();
            let mut reopened = crate::open();
            let saved = reopened.open_document(&output).unwrap();
            let table = reopened.tables(saved, host).unwrap()[0];
            assert_eq!(reopened.cell_paragraph(saved, at(table, 0, 0)), Ok(seed));
            assert_eq!(reopened.cell_paragraph(saved, at(table, 1, 0)), Ok(expected[0]));
            assert_eq!(reopened.cell_paragraph(saved, at(table, 2, 0)), Ok(expected[1]));
            assert_eq!(reopened.cell_paragraph(saved, at(table, 1, 1)), Ok("보존"));
            let undone = editor.undo(filled.version).unwrap();
            assert_eq!(editor.encode_document(undone, format).unwrap(), baseline);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.encode_document(redone, format).unwrap(), output);
            assert_eq!(editor.redo(redone), Err(DocumentError::HistoryUnavailable));
            println!("{format:?} {seed}: preview, one Undo/Redo and same-format readback");
        }
    }
}

#[cfg(test)]
#[test]
fn n022_contiguous_paragraph_geometries_roll_back_invalid_final_target() {
    let first = Paragraph { section: 0, index: 0 };
    let second = Paragraph { index: 1, ..first };
    let third = Paragraph { index: 2, ..first };
    let start = TextPosition { paragraph: first, byte: 0 };
    let second_end = TextPosition { paragraph: second, byte: "둘째".len() };
    let mut editor = crate::open();
    let blank = editor.create_document().unwrap();
    let two = editor.paste_body(blank, start, start, "앞🙂\n둘째").unwrap().version;
    let three = editor.paste_body(two, second_end, second_end, "\n끝").unwrap().version;
    let protected = editor.insert_table(three, TextPosition { paragraph: third, byte: 0 }, 2, 2).unwrap();

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let blank = editor.create_document().unwrap();
        let two = editor.paste_body(blank, start, start, "앞🙂\n둘째").unwrap().version;
        for (source, error) in [(two, DocumentError::InvalidRange)] {
            let stored = editor.encode_document(source, format).unwrap();
            let base = editor.open_document(&stored).unwrap();
            let before_bytes = editor.encode_document(base, format).unwrap();
            let before_pages = editor.page_layout(base, 0..1).unwrap();
            assert_eq!(editor.paragraph_geometry(base, third), Err(error));
            assert_eq!(editor.body_span_plain_text(base, start, TextPosition { paragraph: third, byte: "끝".len() }), Err(error));
            let before = [first, second].map(|at| editor.paragraph_geometry(base, at).unwrap());
            let desired = before.map(|mut geometry| {
                geometry.margin_left += 200;
                geometry.margin_right += 400;
                geometry
            });

            // Both earlier writes succeed on an independently opened copy of the same bytes.
            let control = editor.open_document(&stored).unwrap();
            let applied_pair = editor.set_adjacent_paragraph_geometries(control, first, desired).unwrap();
            assert_eq!(applied_pair.revision, control.revision + 1);
            assert_eq!([first, second].map(|at| editor.paragraph_geometry(applied_pair, at).unwrap()), desired);

            let entire = [desired[0], desired[1], desired[0]];
            assert_eq!(editor.set_contiguous_paragraph_geometries(base, first, &[]), Err(DocumentError::InvalidRange));
            let overflowing = Paragraph { index: usize::MAX - 1, ..first };
            assert_eq!(editor.set_contiguous_paragraph_geometries(base, overflowing, &entire), Err(DocumentError::InvalidRange));
            assert_eq!(editor.set_contiguous_paragraph_geometries(base, first, &entire), Err(error));
            assert_eq!([first, second].map(|at| editor.paragraph_geometry(base, at).unwrap()), before);
            assert_eq!(editor.page_layout(base, 0..1).unwrap(), before_pages);
            assert_eq!(editor.encode_document(base, format).unwrap(), before_bytes);
            assert_eq!(editor.undo(base), Err(DocumentError::HistoryUnavailable));
            assert_eq!(editor.redo(base), Err(DocumentError::HistoryUnavailable));
        }
        // A table's paragraph takes its shape with the others, and keeps the table (12-20).
        let stored = editor.encode_document(protected, format).unwrap();
        let base = editor.open_document(&stored).unwrap();
        let before_bytes = editor.encode_document(base, format).unwrap();
        let desired = [first, second, third].map(|at| {
            let mut geometry = editor.paragraph_geometry(base, at).unwrap();
            geometry.margin_left += 200;
            geometry
        });
        let tables = editor.page_layout(base, 0..1).unwrap().pages[0].tables.len();
        let shaped = editor.set_contiguous_paragraph_geometries(base, first, &desired).unwrap();
        assert_eq!([first, second, third].map(|at| editor.paragraph_geometry(shaped, at).unwrap()), desired);
        assert_eq!(editor.page_layout(shaped, 0..1).unwrap().pages[0].tables.len(), tables);
        let undone = editor.undo(shaped).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), before_bytes);
    }
}
#[cfg(test)]
#[test]
fn recorded_edit_rolls_back_post_paste_validation_error() {
    let editing = Editing::new(crate::adapters::RhwpWrap);
    let mut editor = crate::open();
    let blank = editor.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let start = TextPosition { paragraph, byte: 0 };
    let seeded = editor.paste_body(blank, start, start, "기존🙂").unwrap().version;
    let end = TextPosition { paragraph, byte: "기존🙂".len() };
    let next = Paragraph { index: 1, ..paragraph };

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(seeded, format).unwrap();
        let mut doc = editing.open(DocumentId(42), &bytes).unwrap();
        let base = doc.version();
        let edited = editing.paste_body(&mut doc, base, end, end, "R").unwrap().version;
        let current = editing.restore(&mut doc, edited, Direction::Undo).unwrap();
        let before_bytes = editing.encode(&doc, format).unwrap();
        let before_layout = editing.layout(&doc, 0..1).unwrap();
        let target = rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 };
        let caret = rhwp_wrap::TextPosition { paragraph: target, byte: end.byte };
        let review = doc.document.review_final_two_line_paste(caret, ["첫🚀", "둘째"]).unwrap();
        let publish_called = std::cell::Cell::new(false);
        let result = editing.publish_recorded_edit(&mut doc, current, |engine, document| {
            engine.paste_body(document, end, end, &["첫🚀", "둘째"])?;
            document.set_body_character_format(
                rhwp_wrap::TextRange {
                    paragraph: rhwp_wrap::BodyParagraph { paragraph: 1, ..target },
                    bytes: 0.."둘째".len(),
                },
                rhwp_wrap::CharacterFormat { weight: Some(rhwp_wrap::FontWeight::Bold), slant: None },
            ).unwrap();
            document.verify_final_two_line_paste(&review)
                .map_err(|_| DocumentError::EngineFailure)?;
            Ok(true)
        }, || {
            publish_called.set(true);
            Ok::<(), ()>(())
        });
        assert_eq!(result, Err(DocumentError::EngineFailure));
        assert!(!publish_called.get());
        assert_eq!(doc.version(), current);
        assert_eq!(editing.paragraph(&doc, paragraph), Ok("기존🙂"));
        assert!(editing.paragraph(&doc, next).is_err());
        assert_eq!(editing.encode(&doc, format).unwrap(), before_bytes);
        assert_eq!(editing.layout(&doc, 0..1).unwrap(), before_layout);
        assert_eq!(editing.restore(&mut doc, current, Direction::Undo), Err(DocumentError::HistoryUnavailable));
        let redone = editing.restore(&mut doc, current, Direction::Redo).unwrap();
        assert_eq!(editing.paragraph(&doc, paragraph), Ok("기존🙂R"));
        let base = editing.restore(&mut doc, redone, Direction::Undo).unwrap();
        let applied = editing.publish_recorded_edit(&mut doc, base, |engine, document| {
            let (_, changed) = engine.paste_body(document, end, end, &["첫🚀", "둘째"])?;
            document.verify_final_two_line_paste(&review)
                .map_err(|_| DocumentError::EngineFailure)?;
            Ok(changed)
        }, || Ok::<(), ()>(())).unwrap().unwrap();
        assert_eq!(applied.revision, base.revision + 1);
        assert_eq!(editing.paragraph(&doc, paragraph), Ok("기존🙂첫🚀"));
        assert_eq!(editing.paragraph(&doc, next), Ok("둘째"));
        let undone = editing.restore(&mut doc, applied, Direction::Undo).unwrap();
        assert_eq!(editing.encode(&doc, format).unwrap(), before_bytes);
        assert_eq!(editing.restore(&mut doc, undone, Direction::Undo), Err(DocumentError::HistoryUnavailable));
        editing.restore(&mut doc, undone, Direction::Redo).unwrap();
        assert_eq!(editing.paragraph(&doc, next), Ok("둘째"));

    }
}

#[cfg(windows)]
impl Editing<crate::adapters::RhwpWrap> {
    pub(crate) fn final_two_line_paste_with_recording<E>(
        &self, doc: &mut EngineDocument<crate::adapters::RhwpWrap>, version: DocumentVersion,
        caret: TextPosition, lines: [&str; 2], evidence: &crate::adapters::FinalTwoLineEvidence,
        publish: impl FnOnce() -> Result<(), E>,
    ) -> Result<Result<DocumentVersion, E>, DocumentError> {
        self.publish_recorded_edit(doc, version, |engine, document| {
            let (_, changed) = engine.paste_body(document, caret, caret, &lines)?;
            evidence.verify(document)?;
            Ok(changed)
        }, publish)
    }
}
