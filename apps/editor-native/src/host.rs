use crate::TableDateStep;
use crate::memo_editing::{BodyMemo, BodyMemoAddress};
use crate::field_editing::{BodyField, BodyFieldAddress};
use crate::bookmark_editing::{BodyBookmark, BodyBookmarkAddress, BodyBookmarkReceipt};
use crate::model::{ParagraphTabs};
use crate::adapters::{RhwpWrap, StoredSumPlan};
#[cfg(windows)]
use crate::adapters::{BoundHwpSumCopy, BoundHwpxRectangleCut, BoundHwpxTableCut};
use crate::contracts::{DocumentApprovals, DocumentEngine, DocumentError, DocumentFormat, DocumentReads, DocumentStyleReads};
use crate::editing::{Editing, OpenDocument};
use crate::factory;
use crate::file_storage::pdf_file::write_new_pdf;
use crate::file_storage::{FileBinding, FileError, PdfReceipt, SaveReceipt};
use crate::history::Direction;
use crate::model::{
    BodyObjectAddress, BodyObjectStory, ReplaceBodyObjectText,
    BodyCaretRect, BodyCharacterFormat, BodyReplacementReceipt, BodyTextMatches, BodyUnderline,
    CellEditReceipt, CellParagraph, CellTextPosition, DocumentId, DocumentSourceLocation, DocumentVersion,
    EditReceipt, FormatBodyText, HeaderFooterAddress, HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate, HeaderFooterReceipt,
    PageCaretRect, PageLayout, PageLength,
    Paragraph, ParagraphAlignment, ParagraphBreaking, ParagraphGeometry, ParagraphOptions, ParagraphNumbering, ReplaceCellText, ReplaceHeaderFooterText, ReplaceText, SectionPageSetup,
    TableAddress, TableColumnReceipt, TableColumnSide, TableCreationReceipt, TableRowReceipt, TextPosition, TextRange,
};
use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use crate::note_editing::{BodyNoteAddress, BodyNoteCreationReceipt, BodyNoteEditReceipt, BodyNoteKind, ReplaceBodyNoteText};

type EngineDocument = OpenDocument<<RhwpWrap as DocumentEngine>::Document, <RhwpWrap as DocumentEngine>::Checkpoint>;

#[path = "host_recipe_extension.rs"]
mod recipe_extension;
#[path = "host_cell_looks.rs"]
mod cell_looks;
#[path = "host_section_tools.rs"]
mod section_tools;
#[path = "host_form_fill.rs"]
mod form_fill;
#[path = "host_story_screens.rs"]
mod story_screens;
#[path = "host_story_edits.rs"]
mod story_edits;
// N012: stored character style link and definition edits.
#[path = "host_character_style_definition.rs"]
mod character_style_definition;
// N013: institution styles in a document that has never been saved.
#[path = "host_gallery_before_save.rs"]
mod gallery_before_save;
// R05: encode, verified publication and follow-up in one save order.
#[path = "host_save.rs"]
pub(crate) mod save;
// R05: plain original to protected original inside a pinned recovery scope.
#[cfg(windows)]
#[path = "host_protected_conversion.rs"]
pub(crate) mod protected_conversion;
#[path = "host_security.rs"]
pub(crate) mod security;
#[cfg(test)]
#[path = "host_a001_test.rs"]
mod a001_tests;

#[cfg(windows)]
pub enum PreparedFileOpen {
    Plain(PreparedPlainFile),
    Protected(crate::ProtectedFileOpen),
}

#[cfg(windows)]
pub struct PreparedPlainFile {
    file: FileBinding,
    document: <RhwpWrap as DocumentEngine>::Document,
    distribution: Option<crate::document_security::DistributionLimits>,
}

#[cfg(windows)]
impl PreparedPlainFile {
    pub fn path(&self) -> &std::path::Path { self.file.path() }
}

// Versions can cross public call sites, so document IDs must not collide between hosts.
fn allocate_document_id() -> Result<DocumentId, DocumentError> {
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .map(DocumentId)
        .map_err(|_| DocumentError::DocumentIdExhausted)
}

pub(crate) struct Host {
    editing: Editing<RhwpWrap>,
    documents: HashMap<DocumentId, EngineDocument>,
    files: HashMap<DocumentId, FileBinding>,
    security: HashMap<DocumentId, security::DocumentSecurity>,
}

impl Host {
    pub(crate) fn a038_hwp_empty_tail(&self, version: DocumentVersion, table: TableAddress) -> bool {
        self.current_document(version).is_ok_and(|doc| {
            self.engine().a038_hwp_empty_tail(doc.engine_document(), table)
        })
    }

    pub(crate) fn a036_hwp_empty_tail(&self, version: DocumentVersion, table: TableAddress) -> bool {
        self.current_document(version).is_ok_and(|doc| {
            self.engine().a036_hwp_empty_tail(doc.engine_document(), table)
        })
    }

    pub(crate) fn preview_stored_sum_refresh(
        &self, version: DocumentVersion, source: CellParagraph, include_average: bool,
    ) -> Result<StoredSumPlan, DocumentError> {
        self.engine().preview_stored_sum_refresh(self.current_document(version)?.engine_document(), source, include_average)
    }

    pub(crate) fn apply_stored_sum_refresh(
        &mut self, version: DocumentVersion, source: CellParagraph, approved: &StoredSumPlan,
    ) -> Result<DocumentVersion, DocumentError> {
        self.current_document(version)?;
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.apply_stored_sum_refresh(doc, source, approved)
    }

    pub(crate) fn preview_stored_formula_edit(
        &self, version: DocumentVersion, source: CellParagraph, expression: &str, format: &str,
    ) -> Result<StoredSumPlan, DocumentError> {
        self.engine().preview_stored_formula_edit(self.current_document(version)?.engine_document(), source, expression, format)
    }

    pub(crate) fn stored_formula_parts(&self, version: DocumentVersion, source: CellParagraph) -> Option<(&str, &str, &str)> {
        self.engine().stored_formula_parts(self.current_document(version).ok()?.engine_document(), source)
    }

    pub(crate) fn stored_table_formula(&self, version: DocumentVersion, source: CellParagraph) -> Option<&str> {
        self.engine().stored_table_formula(self.current_document(version).ok()?.engine_document(), source)
    }
    #[cfg(windows)]
    pub(crate) fn paragraph_style_owners(
        &self, version: DocumentVersion, id: u8,
    ) -> Result<crate::ParagraphStyleOwners, DocumentError> {
        self.engine().paragraph_style_owners(self.current_document(version)?.engine_document(), id)
    }
    #[cfg(windows)]
    pub(crate) fn paragraph_style_shape_ids(&self, version: DocumentVersion, style: u8) -> Result<(u16, u16), DocumentError> {
        self.engine().paragraph_style_shape_ids(self.current_document(version)?.engine_document(), style)
    }

    #[cfg(windows)]
    pub(crate) fn merged_primary_paragraph_shape_ids(
        &self, version: DocumentVersion, target: CellParagraph,
    ) -> Result<(u8, u16, u32), DocumentError> {
        self.engine().merged_primary_paragraph_shape_ids(self.current_document(version)?.engine_document(), target)
    }

    #[cfg(windows)]
    pub(crate) fn inline_png_view_stamp(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<Option<(crate::view_preferences::DocumentContentFingerprint, PageLength, PageLength)>, DocumentError> {
        Ok(self.engine().inline_png_view_stamp(self.current_document(version)?.engine_document(), owner))
    }
    #[cfg(windows)]
    pub(crate) fn verify_table_title_layout(&self, version: DocumentVersion, table: TableAddress, page: u32) -> Result<(), DocumentError> {
        self.engine().verify_table_title_layout(self.current_document(version)?.engine_document(), table, page)
    }

    /// The injected document engine. Host reads go through its contract methods.
    fn engine(&self) -> &RhwpWrap {
        self.editing.engine()
    }

    pub(crate) fn open() -> Self {
        Self {
            editing: Editing::new(factory::give()),
            documents: HashMap::new(),
            files: HashMap::new(),
            security: HashMap::new(),
        }
    }

    fn register(
        &mut self,
        prepare: impl FnOnce(&Editing<RhwpWrap>, DocumentId) -> Result<EngineDocument, DocumentError>,
    ) -> Result<DocumentVersion, DocumentError> {
        let id = allocate_document_id()?;
        let document = prepare(&self.editing, id)?;
        let version = document.version();
        self.documents.insert(id, document);
        Ok(version)
    }

    pub(crate) fn create_document(&mut self) -> Result<DocumentVersion, DocumentError> {
        self.register(Editing::create)
    }

    pub(crate) fn create_document_with_defaults(
        &mut self, paper: Option<SectionPageSetup>, font_ids: Option<[u16; 7]>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.create_document_with_page_defaults(paper, font_ids, None)
    }

    /// A new document on the default paper and fonts, bound by 환경 설정's 제본; the binding is
    /// part of the blank document, not an edit to undo.
    pub(crate) fn create_document_with_page_defaults(
        &mut self, paper: Option<SectionPageSetup>, font_ids: Option<[u16; 7]>, binding: Option<crate::PageBinding>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.create_new_document(paper, font_ids, binding, crate::CompatibleProgram::Hangul)
    }

    /// Like [`Self::create_document_with_page_defaults`], kept compatible with `program`: 호환 문서's
    /// "현재 설정 값을 새 문서에 적용" makes every new document start with that program and its
    /// layout switches, as Hangul's 새 문서 template does, so there is nothing to undo either.
    pub(crate) fn create_new_document(
        &mut self, paper: Option<SectionPageSetup>, font_ids: Option<[u16; 7]>, binding: Option<crate::PageBinding>,
        program: crate::CompatibleProgram,
    ) -> Result<DocumentVersion, DocumentError> {
        self.register(|editing, id| {
            let mut document = editing.engine().create_with_defaults(paper, font_ids)?;
            if let Some(binding) = binding {
                editing.engine().set_section_range_page_binding(&mut document, 0..1, binding)?;
            }
            if program != crate::CompatibleProgram::Hangul {
                editing.engine().set_compatible_program(&mut document, program)?;
            }
            editing.create_from(id, document)
        })
    }

    pub(crate) fn paragraph_tabs(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<ParagraphTabs, DocumentError> {
        self.editing.paragraph_tabs(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_paragraph_tabs(
        &mut self, version: DocumentVersion, paragraph: Paragraph, tabs: ParagraphTabs,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_tabs(doc, version, paragraph, tabs)
    }

    pub(crate) fn paragraph_style(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<u8, DocumentError> {
        self.editing.paragraph_style(self.current_document(version)?, paragraph)
    }

    pub(crate) fn paragraph_style_details(
        &self, version: DocumentVersion, id: u8,
    ) -> Result<crate::ParagraphStyleDetails, DocumentError> {
        self.engine().paragraph_style_details(self.current_document(version)?.engine_document(), id)
    }

    #[cfg(windows)]
    pub(crate) fn stored_paragraph_style_basics(
        &self, version: DocumentVersion, paragraph: Paragraph,
    ) -> Result<crate::ParagraphStyleBasics, DocumentError> {
        let id = self.paragraph_style(version, paragraph)?;
        self.engine().stored_paragraph_style_basics(self.current_document(version)?.engine_document(), id)
    }

    #[cfg(windows)]
    pub(crate) fn match_paragraph_style_basics(
        &self, version: DocumentVersion, expected: &crate::ParagraphStyleBasics, fonts: [&str; 7],
    ) -> Result<(), DocumentError> {
        self.engine().match_paragraph_style_basics(
            self.current_document(version)?.engine_document(), expected, fonts,
        )
    }

    /// Reads one stored paragraph style as canonical portable shapes without publishing a file.
    /// A document that was never saved must read the same from both save formats.
    #[cfg(windows)]
    pub(crate) fn stored_portable_paragraph_shapes(
        &self, version: DocumentVersion, style: u8,
    ) -> Result<crate::workspaces::PortableShapes, DocumentError> {
        let Some(format) = self.portable_style_source_format(version) else {
            return self.stored_portable_paragraph_shapes_before_first_save(version, style);
        };
        let exported = self.engine().export_portable_paragraph_styles(
            self.current_document(version)?.engine_document(), &[style], false, Some(format),
        )?;
        crate::workspaces::stored_portable_shapes(&exported).map_err(|_| DocumentError::Unsupported)
    }

    pub(crate) fn next_paragraph_style(&self, version: DocumentVersion, style: u8) -> Result<Option<u8>, DocumentError> {
        self.editing.next_paragraph_style(self.current_document(version)?, style)
    }

    pub(crate) fn set_next_paragraph_style(
        &mut self, version: DocumentVersion, style: u8, next: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_next_paragraph_style(doc, version, style, next)
    }

    pub(crate) fn paragraph_style_declarations(&self, version: DocumentVersion) -> Result<Vec<(u8, String)>, DocumentError> {
        self.editing.paragraph_style_declarations(self.current_document(version)?)
    }

    pub(crate) fn delete_unused_character_style(
        &mut self, version: DocumentVersion, id: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        #[cfg(windows)]
        let _target_hold = self.files.get(&version.document)
            .map(FileBinding::hold_verified_source).transpose().map_err(|error| match error {
                FileError::ExternalChange | FileError::NotFound => DocumentError::StaleVersion,
                FileError::PermissionDenied => DocumentError::ProtectedDocument,
                _ => DocumentError::EngineFailure,
            })?;
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_unused_character_style(doc, version, id)
    }

    pub(crate) fn delete_unused_paragraph_style(
        &mut self, version: DocumentVersion, id: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        #[cfg(windows)]
        let _target_hold = self.files.get(&version.document)
            .map(FileBinding::hold_verified_source).transpose().map_err(|error| match error {
                FileError::ExternalChange | FileError::NotFound => DocumentError::StaleVersion,
                FileError::PermissionDenied => DocumentError::ProtectedDocument,
                _ => DocumentError::EngineFailure,
            })?;
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_unused_paragraph_style(doc, version, id)
    }

    pub(crate) fn move_paragraph_style(
        &mut self, version: DocumentVersion, from: u8, to: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        #[cfg(windows)]
        let _target_hold = self.files.get(&version.document)
            .map(FileBinding::hold_verified_source).transpose().map_err(|error| match error {
                FileError::ExternalChange | FileError::NotFound => DocumentError::StaleVersion,
                FileError::PermissionDenied => DocumentError::ProtectedDocument,
                _ => DocumentError::EngineFailure,
            })?;
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.move_paragraph_style(doc, version, from, to)
    }

    pub(crate) fn nested_leaf_style_alignment(
        &self, version: DocumentVersion, address: &crate::NestedCellAddress, id: u8,
    ) -> Result<(u16, crate::ParagraphAlignment), DocumentError> {
        self.editing.nested_leaf_style_alignment(self.current_document(version)?, address, id)
    }

    pub(crate) fn set_nested_leaf_style_alignment(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, id: u8, shape: u16,
        value: crate::ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_nested_leaf_style_alignment(document, version, address, id, shape, value)
    }

    pub(crate) fn plain_body_style_alignment(
        &self, version: DocumentVersion, id: u8,
    ) -> Result<(u16, crate::ParagraphAlignment), DocumentError> {
        self.editing.plain_body_style_alignment(self.current_document(version)?, id)
    }

    pub(crate) fn set_plain_body_style_alignment(
        &mut self, version: DocumentVersion, id: u8, shape: u16, alignment: crate::ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_plain_body_style_alignment(document, version, id, shape, alignment)
    }

    pub(crate) fn rename_character_style(
        &mut self, version: DocumentVersion, id: u8, name: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        #[cfg(windows)]
        let _target_hold = self.files.get(&version.document)
            .map(FileBinding::hold_verified_source).transpose().map_err(|error| match error {
                FileError::ExternalChange | FileError::NotFound => DocumentError::StaleVersion,
                FileError::PermissionDenied => DocumentError::ProtectedDocument,
                _ => DocumentError::EngineFailure,
            })?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.rename_character_style(document, version, id, name)
    }

    pub(crate) fn rename_paragraph_style(
        &mut self, version: DocumentVersion, id: u8, name: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.rename_paragraph_style(document, version, id, name)
    }

    pub(crate) fn character_style_declarations(&self, version: DocumentVersion) -> Result<Vec<(u8, String)>, DocumentError> {
        self.editing.character_style_declarations(self.current_document(version)?)
    }

    pub(crate) fn apply_character_style(
        &mut self, version: DocumentVersion, selection: crate::CharacterStyleSelection, style: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        self.current_document(version)?;
        #[cfg(windows)]
        let _source = self.files.get(&version.document)
            .map(FileBinding::hold_verified_source).transpose()
            .map_err(|_| DocumentError::StaleVersion)?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.apply_character_style(document, version, selection, style)
    }

    pub(crate) fn create_body_character_style(
        &mut self, version: DocumentVersion, range: crate::TextRange, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        #[cfg(windows)]
        let _target_hold = self.files.get(&version.document)
            .map(FileBinding::hold_verified_source).transpose().map_err(|error| match error {
                FileError::ExternalChange | FileError::NotFound => DocumentError::StaleVersion,
                FileError::PermissionDenied => DocumentError::ProtectedDocument,
                _ => DocumentError::EngineFailure,
            })?;
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.create_body_character_style(doc, version, range, name)
    }

    pub(crate) fn create_paragraph_style(
        &mut self, version: DocumentVersion, source: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.create_paragraph_style(doc, version, source, name)
    }

    #[cfg(windows)]
    pub(crate) fn import_portable_paragraph_pair(
        &mut self, version: DocumentVersion, source: &std::path::Path,
    ) -> Result<(DocumentVersion, [u8; 2]), DocumentError> {
        let (version, ids) = self.import_portable_styles(version, source, crate::workspaces::PortableStyleScope::Pair)?;
        Ok((version, ids.try_into().map_err(|_| DocumentError::EngineFailure)?))
    }

    #[cfg(windows)]
    pub(crate) fn import_portable_styles(
        &mut self, version: DocumentVersion, source: &std::path::Path, scope: crate::workspaces::PortableStyleScope,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        self.current_document(version)?;
        let (_source_hold, styles) = crate::workspaces::hold_portable_styles(source, scope)
            .map_err(|_| DocumentError::Unsupported)?;
        self.import_resolved_portable_styles(version, &styles)
    }

    #[cfg(windows)]
    pub(crate) fn import_reviewed_portable_styles(
        &mut self, version: DocumentVersion, source: &std::path::Path,
        review: &crate::workspaces::PortableStyleImportReview,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        use crate::workspaces::StyleGalleryPreviewError;
        self.current_document(version)?;
        let (_source_hold, styles) = review.hold(source).map_err(|error| match error {
            StyleGalleryPreviewError::SourceChanged => DocumentError::StaleVersion,
            _ => DocumentError::Unsupported,
        })?;
        self.import_resolved_portable_styles(version, &styles)
    }

    #[cfg(windows)]
    pub(crate) fn import_reviewed_gallery_styles(
        &mut self, version: DocumentVersion, store: &mut crate::workspaces::WorkspaceStore,
        review: &crate::workspaces::StyleGalleryPreview, source: &std::path::Path,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        use crate::workspaces::StyleGalleryPreviewError;
        self.current_document(version)?;
        store.with_reviewed_gallery_styles(review, source, |styles| self.import_resolved_portable_styles(version, styles))
            .map_err(|error| match error {
                StyleGalleryPreviewError::WorkspaceChanged | StyleGalleryPreviewError::SourceChanged => DocumentError::StaleVersion,
                _ => DocumentError::Unsupported,
            })?
    }

    #[cfg(windows)]
    fn import_resolved_portable_styles(
        &mut self, version: DocumentVersion, styles: &crate::model::PortableStyles,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        let _target_hold = self.files.get(&version.document)
            .map(FileBinding::hold_verified_source).transpose().map_err(|error| match error {
                FileError::ExternalChange | FileError::NotFound => DocumentError::StaleVersion,
                FileError::PermissionDenied => DocumentError::ProtectedDocument,
                _ => DocumentError::EngineFailure,
            })?;
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        let saved_format = self.files.get(&version.document).map(FileBinding::format);
        self.editing.import_portable_styles(doc, version, styles, saved_format)
    }

    pub(crate) fn import_paragraph_style(
        &mut self, version: DocumentVersion, source_bytes: &[u8], style: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.import_paragraph_style(doc, version, source_bytes, style, name)
    }

    pub(crate) fn import_character_style(
        &mut self, version: DocumentVersion, source_bytes: &[u8], style: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.import_character_style(doc, version, source_bytes, style, name)
    }

    pub(crate) fn set_paragraph_style(
        &mut self, version: DocumentVersion, paragraph: Paragraph, style_id: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_style(doc, version, paragraph, style_id)
    }

    pub(crate) fn set_paragraph_style_with_recording<P>(
        &mut self, version: DocumentVersion, paragraph: Paragraph, style: u8,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_style_with_recording(doc, version, paragraph, style, publish)
    }

    pub(crate) fn paragraph_alignment(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<ParagraphAlignment, DocumentError> {
        self.editing.paragraph_alignment(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_paragraph_alignment(
        &mut self, version: DocumentVersion, paragraph: Paragraph, alignment: ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_alignment(doc, version, paragraph, alignment)
    }

    pub(crate) fn body_percent_line_spacing(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<i32, DocumentError> {
        self.editing.body_percent_line_spacing(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_body_percent_line_spacing(
        &mut self, version: DocumentVersion, paragraph: Paragraph, percent: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_percent_line_spacing(doc, version, paragraph, percent)
    }

    pub(crate) fn paragraph_geometry(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<ParagraphGeometry, DocumentError> {
        self.editing.paragraph_geometry(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_paragraph_geometry(
        &mut self, version: DocumentVersion, paragraph: Paragraph, geometry: ParagraphGeometry,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_geometry(doc, version, paragraph, geometry)
    }

    pub(crate) fn paragraph_breaking(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<ParagraphBreaking, DocumentError> {
        self.editing.paragraph_breaking(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_paragraph_breaking(
        &mut self, version: DocumentVersion, paragraph: Paragraph, breaking: ParagraphBreaking,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_breaking(doc, version, paragraph, breaking)
    }

    pub(crate) fn paragraph_rtl(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<bool, DocumentError> {
        self.editing.paragraph_rtl(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_paragraph_rtl(
        &mut self, version: DocumentVersion, paragraph: Paragraph, rtl: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_rtl(doc, version, paragraph, rtl)
    }

    pub(crate) fn paragraph_options(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<ParagraphOptions, DocumentError> {
        self.editing.paragraph_options(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_paragraph_options(
        &mut self, version: DocumentVersion, paragraph: Paragraph, options: ParagraphOptions,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_options(doc, version, paragraph, options)
    }

    pub(crate) fn new_basic_bullet_characters(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<char>, DocumentError> {
        self.editing.new_basic_bullet_characters(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_contiguous_paragraph_geometries(
        &mut self, version: DocumentVersion, first: Paragraph, geometries: &[ParagraphGeometry],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_contiguous_paragraph_geometries(doc, version, first, geometries)
    }

    pub(crate) fn create_basic_bullet(
        &mut self, version: DocumentVersion, paragraph: Paragraph, character: char,
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.create_basic_bullet(document, version, paragraph, character)
    }

    pub(crate) fn paragraph_solid_border(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Option<[u8; 3]>, DocumentError> {
        self.editing.paragraph_solid_border(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_paragraph_solid_border(
        &mut self, version: DocumentVersion, paragraph: Paragraph, color: [u8; 3],
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_solid_border(document, version, paragraph, color)
    }

    pub(crate) fn paragraph_frame(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<crate::ParagraphFrame, DocumentError> {
        self.editing.paragraph_frame(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_paragraph_frame(
        &mut self, version: DocumentVersion, paragraph: Paragraph, frame: crate::ParagraphFrame,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_frame(document, version, paragraph, frame)
    }

    pub(crate) fn paragraph_solid_background(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Option<[u8; 3]>, DocumentError> {
        self.editing.paragraph_solid_background(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_paragraph_solid_background(
        &mut self, version: DocumentVersion, paragraph: Paragraph, color: [u8; 3],
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_solid_background(document, version, paragraph, color)
    }

    pub(crate) fn clear_paragraph_decoration(
        &mut self, version: DocumentVersion, paragraph: Paragraph, border: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.clear_paragraph_decoration(document, version, paragraph, border)
    }

    pub(crate) fn paragraph_bullet_declarations(&self, version: DocumentVersion) -> Result<Vec<(u16, char)>, DocumentError> {
        Ok(self.editing.paragraph_bullet_declarations(self.current_document(version)?))
    }

    pub(crate) fn paragraph_numbering_previews(&self, version: DocumentVersion) -> Result<Vec<(u16, String)>, DocumentError> {
        Ok(self.editing.paragraph_numbering_previews(self.current_document(version)?))
    }

    pub(crate) fn section_settings(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<crate::SectionSettings, DocumentError> {
        self.editing.section_settings(self.current_document(version)?, section)
    }

    pub(crate) fn presentation_sections(
        &self, version: DocumentVersion,
    ) -> Result<Vec<Option<crate::Presentation>>, DocumentError> {
        self.editing.presentation_sections(self.current_document(version)?)
    }

    pub(crate) fn presentation_asset(&self, version: DocumentVersion, id: u16) -> Result<Option<Vec<u8>>, DocumentError> {
        Ok(self.editing.presentation_asset(self.current_document(version)?, id))
    }

    pub(crate) fn set_presentation_sections(
        &mut self, version: DocumentVersion, sections: std::ops::Range<usize>, value: Option<crate::Presentation>,
        assets: Vec<crate::PresentationAsset>,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_presentation_sections(document, version, sections, value, assets)
    }

    pub(crate) fn set_presentation_range(
        &mut self, version: DocumentVersion, chosen: Vec<bool>, added: crate::Presentation,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_presentation_range(document, version, chosen, added)
    }

    pub(crate) fn set_section_settings(
        &mut self, version: DocumentVersion, section: usize, settings: crate::SectionSettings,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_settings(document, version, section, settings)
    }

    pub(crate) fn set_selected_sections_settings(
        &mut self, version: DocumentVersion, first: usize, last: usize, settings: crate::SectionSettings,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_selected_sections_settings(document, version, first, last, settings)
    }

    pub(crate) fn text_direction(
        &self, version: DocumentVersion, target: &crate::TextDirectionTarget,
    ) -> Result<(crate::TextDirection, bool), DocumentError> {
        self.editing.text_direction(self.current_document(version)?, target)
    }

    pub(crate) fn set_text_direction(
        &mut self, version: DocumentVersion, target: &crate::TextDirectionTarget, direction: crate::TextDirection, vertical_headers: bool,
    ) -> Result<(DocumentVersion, Option<TextPosition>), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_text_direction(document, version, target, direction, vertical_headers)
    }

    pub(crate) fn set_selected_text_section_settings(
        &mut self, version: DocumentVersion, start: TextPosition, end: TextPosition, settings: crate::SectionSettings,
    ) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_selected_text_section_settings(document, version, start, end, settings)
    }

    pub(crate) fn paragraph_bullet(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Option<u16>, DocumentError> {
        self.editing.paragraph_bullet(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_paragraph_bullet(
        &mut self, version: DocumentVersion, paragraph: Paragraph, definition: Option<u16>,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_bullet(doc, version, paragraph, definition)
    }

    pub(crate) fn paragraph_numbering_definition_count(&self, version: DocumentVersion) -> Result<u16, DocumentError> {
        Ok(self.editing.paragraph_numbering_definition_count(self.current_document(version)?))
    }

    pub(crate) fn basic_numbering_is_supported(
        &self, version: DocumentVersion, paragraph: Paragraph,
    ) -> Result<bool, DocumentError> {
        Ok(self.editing.basic_numbering_is_supported(self.current_document(version)?, paragraph))
    }

    pub(crate) fn cloneable_basic_numberings(&self, version: DocumentVersion) -> Result<Vec<u16>, DocumentError> {
        self.editing.cloneable_basic_numberings(self.current_document(version)?)
    }

    pub(crate) fn clone_basic_numbering(
        &mut self, version: DocumentVersion, paragraph: Paragraph, source: u16, level: u8,
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.clone_basic_numbering(document, version, paragraph, source, level)
    }

    pub(crate) fn create_basic_numbering(
        &mut self, version: DocumentVersion, paragraph: Paragraph, numbering: crate::BasicNumbering,
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.create_basic_numbering(document, version, paragraph, numbering)
    }

    pub(crate) fn apply_paragraph_lists(
        &mut self, version: DocumentVersion, edit: &crate::ParagraphListEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.apply_paragraph_lists(document, version, edit)
    }

    pub(crate) fn paragraph_numbering(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Option<ParagraphNumbering>, DocumentError> {
        self.editing.paragraph_numbering(self.current_document(version)?, paragraph)
    }

    pub(crate) fn paragraph_outline(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<crate::ParagraphOutline, DocumentError> {
        self.editing.paragraph_outline(self.current_document(version)?, paragraph)
    }

    pub(crate) fn set_paragraph_outline(
        &mut self, version: DocumentVersion, paragraph: Paragraph, level: Option<u8>,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_outline(document, version, paragraph, level)
    }

    #[cfg(windows)]
    pub(crate) fn import_paragraph_outline_binding(
        &mut self, version: DocumentVersion, paragraph: Paragraph, source: &std::path::Path,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.current_document(version)?;
        let (_source_hold, bytes) = crate::workspaces::read_legacy_source(source)
            .map_err(|_| DocumentError::Unsupported)?;
        let _target_hold = self.files.get(&version.document)
            .map(FileBinding::hold_verified_source).transpose().map_err(|error| match error {
                FileError::ExternalChange | FileError::NotFound => DocumentError::StaleVersion,
                FileError::PermissionDenied => DocumentError::ProtectedDocument,
                _ => DocumentError::EngineFailure,
            })?;
        let level = self.engine().checked_body_outline_binding_level(document.engine_document(), paragraph, &bytes)?;
        self.set_paragraph_outline(version, paragraph, Some(level))
    }

    pub(crate) fn set_paragraph_numbering(
        &mut self, version: DocumentVersion, paragraph: Paragraph, numbering: Option<ParagraphNumbering>,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_numbering(doc, version, paragraph, numbering)
    }

    pub(crate) fn open_document(&mut self, bytes: &[u8]) -> Result<DocumentVersion, DocumentError> {
        self.register(|editing, id| editing.open(id, bytes))
    }

    #[cfg(windows)]
    pub(crate) fn open_read_only_document(&mut self, bytes: &[u8]) -> Result<DocumentVersion, DocumentError> {
        self.register(|editing, id| {
            let mut document = editing.open(id, bytes)?;
            document.seal_content();
            Ok(document)
        })
    }

    #[cfg(windows)]
    pub(crate) fn document_content_read_only(&self, version: DocumentVersion) -> Result<bool, DocumentError> {
        Ok(self.current_document(version)?.content_read_only())
    }

    #[cfg(windows)]
    pub(crate) fn prepare_file_open(&self, path: PathBuf) -> Result<PreparedFileOpen, FileError> {
        let (file, bytes) = FileBinding::open_existing(path)?;
        match self.engine().open(&bytes) {
            Ok(document) => Ok(PreparedFileOpen::Plain(PreparedPlainFile { file, document, distribution: None })),
            Err(DocumentError::ProtectedDocument) if self.engine().is_password_protected(&bytes) =>
                Ok(PreparedFileOpen::Protected(crate::ProtectedFileOpen::from_bound(file))),
            Err(error @ DocumentError::ProtectedDocument) => self.prepare_distribution(file, &bytes, error),
            Err(error) => Err(FileError::Document(error)),
        }
    }

    #[cfg(windows)]
    pub(crate) fn attach_prepared_file(&mut self, prepared: PreparedPlainFile) -> Result<DocumentVersion, FileError> {
        let PreparedPlainFile { file, document, distribution } = prepared;
        let _source = file.hold_verified_source()?;
        let version = self.register(|editing, id| editing.create_from(id, document)).map_err(FileError::Document)?;
        self.files.insert(version.document, file);
        self.note_protection(version, distribution);
        Ok(version)
    }

    pub(crate) fn open_file(&mut self, path: PathBuf) -> Result<DocumentVersion, FileError> {
        let (file, bytes) = FileBinding::open_existing(path)?;
        let version = match self.open_document(&bytes) {
            Err(error @ DocumentError::ProtectedDocument) => return self.open_distribution_file(file, &bytes, error),
            opened => opened.map_err(FileError::Document)?,
        };
        self.files.insert(version.document, file);
        self.note_protection(version, None);
        Ok(version)
    }

    #[cfg(windows)]
    pub(crate) fn view_source(&self, version: DocumentVersion) -> Result<(PathBuf, crate::view_preferences::DocumentContentFingerprint), FileError> {
        self.current_document(version).map_err(FileError::Document)?;
        self.files.get(&version.document).ok_or(FileError::NoFileBinding)?.view_source()
    }

    #[cfg(windows)]
    pub(crate) fn hold_verified_source(&self, version: DocumentVersion) -> Result<std::fs::File, FileError> {
        self.current_document(version).map_err(FileError::Document)?;
        self.files.get(&version.document).ok_or(FileError::NoFileBinding)?.hold_verified_source()
    }

    #[cfg(windows)]
    pub(crate) fn verified_view_source(
        &self, version: DocumentVersion,
    ) -> Result<crate::view_preferences::VerifiedViewSource, FileError> {
        self.current_document(version).map_err(FileError::Document)?;
        self.files.get(&version.document).ok_or(FileError::NoFileBinding)?.verified_view_source()
    }

    #[cfg(windows)]
    pub(crate) fn verified_streaming_view_source(
        &self, version: DocumentVersion,
    ) -> Result<crate::view_preferences::VerifiedViewSource, FileError> {
        self.current_document(version).map_err(FileError::Document)?;
        self.files.get(&version.document).ok_or(FileError::NoFileBinding)?.verified_streaming_view_source()
    }

    #[cfg(windows)]
    pub(crate) fn hold_stored_sum_source(
        &self, version: DocumentVersion,
    ) -> Result<Option<std::fs::File>, DocumentError> {
        self.current_document(version)?;
        self.files.get(&version.document).map(FileBinding::hold_verified_source)
            .transpose().map_err(|_| DocumentError::StaleVersion)
    }

    #[cfg(windows)]
    fn stage_bound_hwp_sum_copy(
        &self, version: DocumentVersion, target: CellParagraph,
    ) -> Result<(std::fs::File, crate::view_preferences::VerifiedViewSource, BoundHwpSumCopy), FileError> {
        self.check_export(version).map_err(FileError::Document)?;
        let document = self.current_document(version).map_err(FileError::Document)?;
        let file = self.files.get(&version.document).ok_or(FileError::NoFileBinding)?;
        if file.format() != DocumentFormat::Hwp { return Err(FileError::FormatMismatch); }
        let _policy = document.hold_edit_policy().map_err(FileError::Document)?;
        let source = file.hold_verified_source()?;
        if source.metadata().map_err(|_| FileError::ReadFailed)?.len() > <RhwpWrap as DocumentApprovals>::HWP_SUM_SOURCE_LIMIT {
            return Err(FileError::Document(DocumentError::Unsupported));
        }
        let binding = file.verified_streaming_view_source()?;
        let (_, original) = file.verified_history_source(version).map_err(|_| FileError::ExternalChange)?;
        let copy = self.engine().prepare_bound_hwp_sum_copy(document.engine_document(), &original, target)
            .map_err(FileError::Document)?;
        Ok((source, binding, copy))
    }

    #[cfg(windows)]
    pub(crate) fn preview_bound_hwp_sum_copy(
        &self, version: DocumentVersion, target: CellParagraph,
    ) -> Result<(crate::view_preferences::VerifiedViewSource, BoundHwpSumCopy), FileError> {
        let (_source, binding, copy) = self.stage_bound_hwp_sum_copy(version, target)?;
        Ok((binding, copy))
    }

    #[cfg(windows)]
    pub(crate) fn save_bound_hwp_sum_copy(
        &self, version: DocumentVersion, target: CellParagraph,
        approved_binding: &crate::view_preferences::VerifiedViewSource, approved: &BoundHwpSumCopy,
        path: PathBuf,
    ) -> Result<SaveReceipt, FileError> {
        let (source, binding, copy) = self.stage_bound_hwp_sum_copy(version, target)?;
        if &binding != approved_binding || &copy != approved { return Err(FileError::ExternalChange); }
        let _policy = self.current_document(version).map_err(FileError::Document)?
            .hold_edit_policy().map_err(FileError::Document)?;
        // The original held since staging is handed to the copy stage and kept until publication.
        save::save_copy(path, version, Some(DocumentFormat::Hwp), |_| Ok((copy.bytes().to_vec(), ())), || Ok(Some(source)))
            .map(|(receipt, ())| receipt)
    }

    fn current_document(&self, version: DocumentVersion) -> Result<&EngineDocument, DocumentError> {
        let doc = self.documents.get(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        if doc.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        Ok(doc)
    }

    #[cfg(windows)]
    pub(crate) fn check_document_edit_policy(&self, version: DocumentVersion) -> Result<(), DocumentError> {
        self.current_document(version)?.hold_edit_policy().map(drop)
    }

    #[cfg(windows)]
    pub(crate) fn history_availability(&self, version: DocumentVersion) -> (bool, bool) {
        let Ok(document) = self.current_document(version) else { return (false, false) };
        if document.content_read_only() || document.edit_policy.as_ref().is_some_and(|(profile, _)| profile.is_none()) {
            return (false, false);
        }
        document.history_availability()
    }

    pub(crate) fn paragraph(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<&str, DocumentError> {
        let doc = self.current_document(version)?;
        self.editing.paragraph(doc, paragraph)
    }

    pub(crate) fn body_span_plain_text(
        &self, version: DocumentVersion, start: TextPosition, end: TextPosition,
    ) -> Result<String, DocumentError> {
        self.body_span_clipboard_text(version, start, end, false)
    }

    pub(crate) fn body_span_clipboard_text(
        &self, version: DocumentVersion, start: TextPosition, end: TextPosition, cut: bool,
    ) -> Result<String, DocumentError> {
        self.engine().body_span_text(self.current_document(version)?.document(), start, end, cut)
    }

    pub(crate) fn single_section_body_edge(&self, version: DocumentVersion, end: bool) -> Option<TextPosition> {
        self.engine().single_section_body_edge(self.current_document(version).ok()?.document(), end)
    }

    pub(crate) fn body_document_edge(&self, version: DocumentVersion, end: bool) -> Option<TextPosition> {
        self.engine().body_document_edge(self.current_document(version).ok()?.document(), end)
    }

    pub(crate) fn read_body_section_projection(
        &self, version: DocumentVersion, page: u32, start: TextPosition, end: TextPosition,
    ) -> Result<(String, Vec<crate::CellSearchFragment>), DocumentError> {
        self.engine().read_body_section_projection(self.current_document(version)?.document(), page, start, end)
    }

    pub(crate) fn comparison_source_table(&self, version: DocumentVersion, max_cells: usize) -> Result<Option<crate::model::ComparisonSourceTable<'_>>, DocumentError> {
        Ok(self.editing.comparison_source_table(self.current_document(version)?, max_cells))
    }

    pub(crate) fn comparison_source_sum_table(&self, version: DocumentVersion, max_cells: usize) -> Option<crate::model::ComparisonSumTable<'_>> {
        self.engine().comparison_source_sum_table(self.current_document(version).ok()?.engine_document(), max_cells)
    }

    pub(crate) fn flat_table_form(&self, version: DocumentVersion) -> Result<crate::adapters::form_projection::TableFormProjection, DocumentError> {
        self.engine().flat_table_form(self.current_document(version)?.document())
    }

    pub(crate) fn source_locations(
        &self,
        version: DocumentVersion,
    ) -> Result<impl Iterator<Item = DocumentSourceLocation> + '_, DocumentError> {
        Ok(self.editing.source_locations(self.current_document(version)?))
    }

    pub(crate) fn editable_body_addresses_in_section(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<impl Iterator<Item = Paragraph> + '_, DocumentError> {
        Ok(self.editing.editable_body_addresses_in_section(self.current_document(version)?, section))
    }

    pub(crate) fn source_text(
        &self,
        version: DocumentVersion,
        location: DocumentSourceLocation,
    ) -> Result<&str, DocumentError> {
        self.editing.source_text(self.current_document(version)?, location)
    }

    pub(crate) fn find_body_text(&self, version: DocumentVersion, needle: &str) -> Result<BodyTextMatches, DocumentError> {
        self.editing.find_body_text(self.current_document(version)?, needle)
    }

    pub(crate) fn replace_all_body_text(
        &mut self,
        version: DocumentVersion,
        needle: &str,
        replacement: &str,
    ) -> Result<BodyReplacementReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_all_body_text(doc, version, needle, replacement)
    }

    pub(crate) fn replace(&mut self, request: ReplaceText<'_>) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&request.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace(doc, request)
    }

    pub(crate) fn replace_batch(
        &mut self, version: DocumentVersion, requests: Vec<ReplaceText<'_>>,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_batch(doc, version, requests)
    }

    pub(crate) fn replace_batch_for_preview(
        &mut self, version: DocumentVersion, requests: Vec<ReplaceText<'_>>, caret: TextPosition,
        displayed: u32, validate: impl Fn(PageLayout, u32) -> Result<crate::DocumentPage, DocumentError>,
    ) -> Result<(DocumentVersion, Option<crate::DocumentPage>), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        // Borrow only the engine field: the document map is mutably borrowed here.
        let engine = self.editing.engine();
        self.editing.replace_batch_projected(doc, version, requests, |candidate| {
            engine.page_after_caret(candidate, caret, displayed)
                .and_then(|(rect, layout)| validate(layout, rect.map_or(displayed, |rect| rect.page_index)))
                .or_else(|_| validate(engine.layout(candidate, 0..1)?, 0))
        })
    }

    pub(crate) fn text_changes_since(&self, since: DocumentVersion) -> Vec<crate::TextChange> {
        self.documents.get(&since.document).map_or_else(Vec::new, |document| document.text_changes_since(since))
    }

    pub(crate) fn restore(
        &mut self,
        version: DocumentVersion,
        direction: Direction,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.restore(doc, version, direction)
    }

    #[cfg(windows)]
    pub(crate) fn body_line_range(
        &self, version: DocumentVersion, page: u32, at: TextPosition,
    ) -> Option<std::ops::Range<usize>> {
        self.engine().body_line_range(self.current_document(version).ok()?.engine_document(), page, at)
    }

    #[cfg(windows)]
    pub(crate) fn first_line_advance(&self, version: DocumentVersion, page: u32, at: TextPosition) -> Option<f64> {
        self.engine().first_line_advance(self.current_document(version).ok()?.engine_document(), page, at)
    }

    #[cfg(windows)]
    pub(crate) fn visible_body_line_end(
        &self, version: DocumentVersion, page: u32, at: TextPosition,
    ) -> Option<(std::ops::Range<usize>, Option<crate::BodyCaretRect>)> {
        self.engine().visible_body_line_end(self.current_document(version).ok()?.engine_document(), page, at)
    }

    #[cfg(windows)]
    pub(crate) fn viewport_body_line(
        &self, version: DocumentVersion, page: u32, viewport: [f64; 4], end: bool,
    ) -> Option<(TextPosition, usize, Option<crate::BodyCaretRect>)> {
        self.engine().viewport_body_line(self.current_document(version).ok()?.engine_document(), page, viewport, end)
    }

    pub(crate) fn body_span_fragments(
        &self, version: DocumentVersion, page: u32, start: TextPosition, end: TextPosition,
    ) -> Result<Vec<crate::CellSearchFragment>, DocumentError> {
        self.editing.body_span_fragments(self.current_document(version)?, page, start, end)
    }

    pub(crate) fn paste_body(
        &mut self, version: DocumentVersion, anchor: TextPosition, caret: TextPosition, clipboard: &str,
    ) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.paste_body(doc, version, anchor, caret, clipboard)
    }

    pub(crate) fn nested_text_cut_bold_runs(
        &self, version: DocumentVersion, address: &crate::NestedCellAddress, bytes: std::ops::Range<usize>,
    ) -> Result<Vec<std::ops::Range<usize>>, DocumentError> {
        self.editing.nested_text_cut_bold_runs(self.current_document(version)?, address, bytes)
    }

    pub(crate) fn text_cut_bold_runs(
        &self, version: DocumentVersion, location: crate::DocumentSourceLocation, bytes: std::ops::Range<usize>,
    ) -> Result<Vec<std::ops::Range<usize>>, DocumentError> {
        self.editing.text_cut_bold_runs(self.current_document(version)?, location, bytes)
    }

    pub(crate) fn paste_inline_body(
        &mut self, version: DocumentVersion, range: TextRange, runs: &[(&str, bool)],
    ) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.paste_inline_body(doc, version, range, runs)
    }

    pub(crate) fn can_insert_page_break(&self, version: DocumentVersion, at: TextPosition) -> bool {
        self.current_document(version).is_ok_and(|document| self.editing.can_insert_page_break(document, at))
    }

    pub(crate) fn insert_page_break(
        &mut self, version: DocumentVersion, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_page_break(document, version, at)
    }

    pub(crate) fn insert_document(&mut self, version: DocumentVersion, at: TextPosition, bytes: &[u8]) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_document(document, version, at, bytes)
    }

    pub(crate) fn clip_read(&self, version: DocumentVersion, read: crate::clip_model::ClipRead<'_>) -> Result<crate::clip_model::ClipPiece, DocumentError> {
        if matches!(read, crate::clip_model::ClipRead::Piece(_)) {
            self.check_copy(version)?;
        }
        self.editing.clip_read(self.current_document(version)?, read)
    }

    pub(crate) fn clip_edit(
        &mut self, version: DocumentVersion, edit: crate::clip_model::ClipEdit<'_>,
    ) -> Result<(DocumentVersion, Option<crate::clip_model::ClipSpot>), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.clip_edit(document, version, edit)
    }

    pub(crate) fn insert_ole_object(&mut self, version: DocumentVersion, at: TextPosition, storage: &[u8], width: u32, height: u32, icon: bool, link: bool) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_ole_object(document, version, at, storage, width, height, icon, link)
    }

    pub(crate) fn apply_line_break_rule(&mut self, version: DocumentVersion) -> Result<Option<DocumentVersion>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.apply_line_break_rule(document, version)
    }

    pub(crate) fn edit_pictures(&mut self, version: DocumentVersion, edit: &crate::picture_edits::PictureEdit) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_pictures(document, version, edit)
    }

    pub(crate) fn document_pictures(&self, version: DocumentVersion) -> Result<Vec<crate::picture_edits::DocumentPicture>, DocumentError> {
        Ok(self.editing.document_pictures(self.current_document(version)?))
    }

    pub(crate) fn picture_query(&self, version: DocumentVersion, query: crate::picture_edits::PictureQuery) -> Result<Vec<u8>, DocumentError> {
        self.editing.picture_query(self.current_document(version)?, query)
    }

    pub(crate) fn refresh_linked_pictures(
        &mut self, version: DocumentVersion, folder: Option<&std::path::Path>, again: bool,
    ) -> Result<(usize, Vec<String>), DocumentError> {
        let document = self.documents.get_mut(&version.document).filter(|document| document.version() == version)
            .ok_or(DocumentError::StaleVersion)?;
        Ok(self.editing.refresh_linked_pictures(document, folder, again))
    }

    pub(crate) fn body_ole_objects(&self, version: DocumentVersion) -> Result<Vec<crate::model::BodyOleObject>, DocumentError> {
        Ok(self.editing.body_ole_objects(self.current_document(version)?))
    }

    pub(crate) fn replace_ole_object(
        &mut self, version: DocumentVersion, owner: crate::BodyObjectAddress, storage: &[u8], width: u32, height: u32,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_ole_object(document, version, owner, storage, width, height)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn relink_ole_object(
        &mut self, version: DocumentVersion, owner: crate::BodyObjectAddress, storage: &[u8], width: u32, height: u32, icon: bool, link: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.relink_ole_object(document, version, owner, storage, width, height, icon, link)
    }

    pub(crate) fn resize_ole_object(&mut self, version: DocumentVersion, owner: crate::BodyObjectAddress, width: u32, height: u32) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.resize_ole_object(document, version, owner, width, height)
    }

    pub(crate) fn ole_object_frame(&self, version: DocumentVersion, owner: crate::BodyObjectAddress) -> Result<crate::model::OleFrame, DocumentError> {
        self.editing.ole_object_frame(self.current_document(version)?, owner)
    }

    pub(crate) fn set_ole_object_frame(&mut self, version: DocumentVersion, owner: crate::BodyObjectAddress, frame: &crate::model::OleFrame) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_ole_object_frame(document, version, owner, frame)
    }

    pub(crate) fn object_look(&self, version: DocumentVersion, owner: crate::BodyObjectAddress) -> Result<crate::ObjectLook, DocumentError> {
        self.editing.object_look(self.current_document(version)?, owner)
    }

    pub(crate) fn object_fill_picture(&self, version: DocumentVersion, owner: crate::BodyObjectAddress) -> Option<Vec<u8>> {
        self.editing.object_fill_picture(self.current_document(version).ok()?, owner)
    }

    pub(crate) fn linked_text_boxes(
        &self, version: DocumentVersion, owner: crate::BodyObjectAddress,
    ) -> Result<(Option<crate::BodyObjectAddress>, Option<crate::BodyObjectAddress>), DocumentError> {
        Ok(self.editing.linked_text_boxes(self.current_document(version)?, owner))
    }

    pub(crate) fn change_objects(&mut self, version: DocumentVersion, change: &crate::ObjectChange) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.change_objects(document, version, change)
    }

    pub(crate) fn insert_mail_merge_field(&mut self, version: DocumentVersion, at: TextPosition, name: &str) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_mail_merge_field(document, version, at, name)
    }

    pub(crate) fn insert_mail_merge_field_in_cell(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, name: &str,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_mail_merge_field_in_cell(document, version, at, name)
    }

    pub(crate) fn insert_field_input(
        &mut self, version: DocumentVersion, at: TextPosition, spec: &crate::FieldInputSpec, editable: bool,
    ) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_field_input(document, version, at, spec, editable)
    }

    pub(crate) fn mark_contents(&mut self, version: DocumentVersion, paragraph: Paragraph, hide: bool) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.mark_contents(document, version, paragraph, hide)
    }

    pub(crate) fn contents_marks(&self, version: DocumentVersion) -> Result<Vec<(Paragraph, bool, bool)>, DocumentError> {
        Ok(self.editing.contents_marks(self.current_document(version)?))
    }

    pub(crate) fn mail_merge_fields(&self, version: DocumentVersion) -> Result<Vec<String>, DocumentError> {
        Ok(self.editing.mail_merge_fields(self.current_document(version)?))
    }

    pub(crate) fn mail_merge(&self, version: DocumentVersion, records: &[Vec<(String, String)>], continue_pages: bool) -> Result<Vec<u8>, DocumentError> {
        self.editing.mail_merge(self.current_document(version)?, records, continue_pages)
    }

    pub(crate) fn can_insert_column_break(&self, version: DocumentVersion, at: TextPosition) -> bool {
        self.current_document(version).is_ok_and(|document| self.editing.can_insert_column_break(document, at))
    }

    pub(crate) fn insert_column_break(
        &mut self, version: DocumentVersion, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_column_break(document, version, at)
    }

    pub(crate) fn region_columns_at(
        &self, version: DocumentVersion, at: Paragraph,
    ) -> Result<(u8, crate::PageLength), DocumentError> {
        self.editing.region_columns_at(self.current_document(version)?, at)
    }

    pub(crate) fn table_column_width_at(&self, version: DocumentVersion, at: Paragraph) -> Result<crate::PageLength, DocumentError> {
        self.editing.table_column_width_at(self.current_document(version)?, at)
    }

    pub(crate) fn can_insert_multi_column_break(&self, version: DocumentVersion, at: TextPosition) -> bool {
        self.current_document(version).is_ok_and(|document| self.editing.can_insert_multi_column_break(document, at))
    }

    pub(crate) fn insert_multi_column_break(
        &mut self, version: DocumentVersion, at: TextPosition, count: u8, gap: crate::PageLength,
    ) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_multi_column_break(document, version, at, count, gap)
    }

    pub(crate) fn split_paragraph(
        &mut self,
        version: DocumentVersion,
        at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.split_paragraph(doc, version, at)
    }

    pub(crate) fn check_body_format_source(&self, version: DocumentVersion, source: TextPosition) -> Result<(), DocumentError> {
        self.editing.check_body_format_source(self.current_document(version)?, source)
    }

    pub(crate) fn copy_body_format(
        &mut self, version: DocumentVersion, source: TextPosition, start: TextPosition, end: TextPosition,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.copy_body_format(doc, version, source, start, end)
    }

    pub(crate) fn copy_body_format_parts(
        &mut self, version: DocumentVersion, source: TextPosition, start: TextPosition, end: TextPosition,
        characters: bool, paragraphs: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.copy_body_format_parts(doc, version, source, start, end, characters, paragraphs)
    }

    pub(crate) fn copy_body_format_to_cells(
        &mut self, version: DocumentVersion, source: TextPosition, cells: &[CellParagraph], characters: bool, paragraphs: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.copy_body_format_to_cells(doc, version, source, cells, characters, paragraphs)
    }

    pub(crate) fn create_table_caption(
        &mut self, version: DocumentVersion, table: TableAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.create_table_caption(doc, version, table, text)
    }

    pub(crate) fn create_object_caption(
        &mut self, version: DocumentVersion, object: crate::BodyObjectAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.create_object_caption(doc, version, object, text)
    }

    pub(crate) fn join_paragraphs(
        &mut self,
        version: DocumentVersion,
        first: Paragraph,
    ) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.join_paragraphs(doc, version, first)
    }

    pub(crate) fn section_break_fingerprint(
        &self, version: DocumentVersion, at: TextPosition,
    ) -> Result<[u8; 32], DocumentError> {
        self.engine().section_break_fingerprint(self.current_document(version)?.engine_document(), at)
    }

    pub(crate) fn insert_section_break(
        &mut self, version: DocumentVersion, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_section_break(document, version, at)
    }

    pub(crate) fn insert_section_break_with_settings(
        &mut self, version: DocumentVersion, at: TextPosition, settings: crate::SectionBreakSettings,
    ) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_section_break_with_settings(document, version, at, settings)
    }

    pub(crate) fn page_hide_target(&self, version: DocumentVersion, page: u32) -> Result<crate::adapters::PageHideTarget, DocumentError> {
        self.editing.page_hide_target(self.current_document(version)?, page)
    }

    pub(crate) fn set_page_hide_flags(&mut self, version: DocumentVersion, page: u32,
        target: &crate::adapters::PageHideTarget, flags: crate::PageHideFlags) -> Result<DocumentVersion, DocumentError> {
        self.current_document(version)?;
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_page_hide_flags(doc, page, target, flags)
    }

    pub(crate) fn require_cross_document_body_weight_copy_format(
        &self, origin: &Self, source: DocumentVersion, source_paragraph: Paragraph,
        target: DocumentVersion, target_paragraph: Paragraph,
    ) -> Result<(), DocumentError> {
        let source = origin.current_document(source)?.engine_document();
        let target = self.current_document(target)?.engine_document();
        if self.engine().matching_cross_document_body_weight_copy_format(target, source, source_paragraph, target_paragraph) {
            Ok(())
        } else {
            Err(DocumentError::Unsupported)
        }
    }

    pub(crate) fn require_matching_body_weight_copy_format(
        &self, version: DocumentVersion, source: Paragraph, target: Paragraph,
    ) -> Result<(), DocumentError> {
        let document = self.current_document(version)?.engine_document();
        if self.engine().matching_body_weight_copy_format(document, source, target) {
            Ok(())
        } else {
            Err(DocumentError::Unsupported)
        }
    }

    pub(crate) fn body_page_paper_source(&self, version: DocumentVersion, page: u32) -> Result<Paragraph, DocumentError> {
        self.engine().body_page_paper_source(self.current_document(version)?.engine_document(), page)
    }

    pub(crate) fn preview_body_page_paper_paste(
        &self, origin: &Self, source: DocumentVersion, source_page: u32, target: DocumentVersion, target_page: u32,
    ) -> Result<crate::adapters::engine_calls::BodyPagePaperPastePlan, DocumentError> {
        let source = origin.current_document(source)?.engine_document();
        self.engine().preview_body_page_paper_paste(
            self.current_document(target)?.engine_document(), source, source_page, target_page,
        )
    }

    pub(crate) fn apply_body_page_paper_paste(
        &mut self, source: DocumentVersion, source_page: u32, target: DocumentVersion,
        approved: &crate::adapters::engine_calls::BodyPagePaperPastePlan,
    ) -> Result<EditReceipt, DocumentError> {
        self.current_document(source)?;
        self.current_document(target)?;
        let [Some(source), Some(target)] = self.documents.get_disjoint_mut([&source.document, &target.document]) else {
            return Err(DocumentError::DocumentNotFound);
        };
        self.editing.apply_body_page_paper_paste(target, source.engine_document(), source_page, approved)
    }

    pub(crate) fn apply_body_page_paper_paste_from(
        &mut self, origin: &Self, source: DocumentVersion, source_page: u32, target: DocumentVersion,
        approved: &crate::adapters::engine_calls::BodyPagePaperPastePlan,
    ) -> Result<EditReceipt, DocumentError> {
        let source = origin.current_document(source)?.engine_document();
        self.current_document(target)?;
        let target = self.documents.get_mut(&target.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.apply_body_page_paper_paste(target, source, source_page, approved)
    }

    pub(crate) fn preview_body_page_removal(&self, version: DocumentVersion, page: u32) -> Result<crate::adapters::BodyPageRemovalTarget, DocumentError> {
        self.editing.preview_body_page_removal(self.current_document(version)?, page)
    }

    pub(crate) fn remove_body_page(&mut self, version: DocumentVersion, page: u32, plan: &crate::adapters::BodyPageRemovalTarget) -> Result<EditReceipt, DocumentError> {
        self.current_document(version)?;
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.remove_body_page(doc, page, plan)
    }

    pub(crate) fn can_remove_empty_section(&self, version: DocumentVersion, at: TextPosition) -> bool {
        self.current_document(version).is_ok_and(|doc| self.editing.can_remove_empty_section(doc, at))
    }

    pub(crate) fn remove_empty_section(
        &mut self, version: DocumentVersion, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.remove_empty_section(doc, version, at)
    }

    pub(crate) fn section_merge_fingerprint(
        &self, version: DocumentVersion, right: usize,
    ) -> Result<[u8; 32], DocumentError> {
        self.engine().section_merge_fingerprint(self.current_document(version)?.engine_document(), right)
    }

    pub(crate) fn merge_section_boundary(
        &mut self, version: DocumentVersion, right_section: usize,
    ) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.merge_section_boundary(document, version, right_section)
    }

    pub(crate) fn insert_table(
        &mut self,
        version: DocumentVersion,
        at: TextPosition,
        rows: u16,
        columns: u16,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_table(doc, version, at, rows, columns)
    }

    pub(crate) fn table_cell_edges(
        &self, version: DocumentVersion, table: TableAddress,
    ) -> Result<Option<Vec<(u16, u16, [bool; 4])>>, DocumentError> {
        Ok(self.editing.table_cell_edges(self.current_document(version)?, table))
    }

    pub(crate) fn table_cell_lines(&self, version: DocumentVersion, table: TableAddress) -> Result<Option<Vec<(u16, u16, [(u8, u16, [u8; 3]); 4])>>, DocumentError> {
        Ok(self.editing.table_cell_lines(self.current_document(version)?, table))
    }

    pub(crate) fn table_line_color(&self, version: DocumentVersion, table: TableAddress) -> Result<Option<[u8; 3]>, DocumentError> {
        Ok(self.editing.table_line_color(self.current_document(version)?, table))
    }

    pub(crate) fn insert_memo(
        &mut self, version: DocumentVersion, at: TextPosition, text: &str, author: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_memo(doc, version, at, text, author)
    }

    pub(crate) fn insert_input_field(
        &mut self, version: DocumentVersion, at: TextPosition, guide: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_input_field(doc, version, at, guide)
    }

    pub(crate) fn insert_shape(
        &mut self, version: DocumentVersion, at: TextPosition, kind: u8,
        size: (crate::PageLength, crate::PageLength), offset: (crate::PageLength, crate::PageLength), text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_shape(doc, version, at, kind, size, offset, text)
    }

    pub(crate) fn insert_form_object(
        &mut self, version: DocumentVersion, at: TextPosition, kind: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_form_object(doc, version, at, kind)
    }

    pub(crate) fn insert_new_number(
        &mut self, version: DocumentVersion, at: TextPosition, kind: u8, start: u16,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_new_number(doc, version, at, kind, start)
    }

    pub(crate) fn remove_control_codes(
        &mut self, version: DocumentVersion, range: Option<(TextPosition, TextPosition)>, kinds: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.remove_control_codes(doc, version, range, kinds)
    }

    pub(crate) fn convert_characters(
        &mut self, version: DocumentVersion, start: TextPosition, end: TextPosition, conversion: crate::CharacterConversion,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.convert_characters(doc, version, start, end, conversion)
    }

    pub(crate) fn convert_cell_characters(
        &mut self, version: DocumentVersion, span: &crate::CellConversionSpan, conversion: crate::CharacterConversion,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.convert_cell_characters(doc, version, span, conversion)
    }

    pub(crate) fn replace_characters(
        &mut self, version: DocumentVersion, replacements: &[crate::CharacterReplacement],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_characters(doc, version, replacements)
    }

    pub(crate) fn conversion_paragraphs(
        &self, version: DocumentVersion, scope: &crate::ConversionScope,
    ) -> Result<Vec<crate::ConversionParagraph>, DocumentError> {
        self.editing.conversion_paragraphs(self.current_document(version)?, scope)
    }

    pub(crate) fn replace_story_characters(
        &mut self, version: DocumentVersion, replacements: &[crate::StoryCharacterReplacement],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_story_characters(doc, version, replacements)
    }

    pub(crate) fn text_look(
        &self, version: DocumentVersion, target: &crate::text_format::FormatTarget,
    ) -> Result<crate::text_format::TextLook, DocumentError> {
        self.editing.text_look(self.current_document(version)?, target)
    }

    pub(crate) fn format_places(
        &self, version: DocumentVersion, target: &crate::text_format::FormatTarget,
    ) -> Result<Vec<(crate::ConversionPlace, std::ops::Range<usize>)>, DocumentError> {
        self.editing.format_places(self.current_document(version)?, target)
    }

    pub(crate) fn highlighted_runs(&self, version: DocumentVersion) -> Vec<(crate::DocumentSourceLocation, std::ops::Range<usize>)> {
        self.current_document(version).map(|document| self.editing.highlighted_runs(document)).unwrap_or_default()
    }

    pub(crate) fn tab_paragraphs(
        &mut self, version: DocumentVersion, places: &[crate::ConversionPlace], add: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.tab_paragraphs(doc, version, places, add)
    }

    pub(crate) fn apply_style_set(
        &mut self, version: DocumentVersion, entries: &[crate::text_format::StyleSetEntry],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.apply_style_set(doc, version, entries)
    }

    pub(crate) fn numbering_spec(&self, version: DocumentVersion, id: u16) -> Option<crate::text_format::NumberingSpec> {
        self.editing.numbering_spec(self.current_document(version).ok()?, id)
    }

    pub(crate) fn picture_bullets(&self, version: DocumentVersion) -> Vec<(u16, Vec<u8>)> {
        self.current_document(version).map(|document| self.editing.picture_bullets(document)).unwrap_or_default()
    }

    pub(crate) fn format_text(
        &mut self, version: DocumentVersion, request: &crate::text_format::FormatRequest,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.format_text(doc, version, request)
    }

    pub(crate) fn insert_in_story(
        &mut self, version: DocumentVersion, place: &crate::ConversionPlace, byte: usize, object: &crate::text_format::StoryObject,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_in_story(doc, version, place, byte, object)
    }

    pub(crate) fn delete_body_objects(&mut self, version: DocumentVersion, objects: &[BodyObjectAddress]) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_body_objects(doc, version, objects)
    }

    pub(crate) fn group_body_objects(
        &mut self, version: DocumentVersion, objects: &[BodyObjectAddress],
    ) -> Result<(DocumentVersion, BodyObjectAddress), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.group_body_objects(doc, version, objects)
    }

    pub(crate) fn ungroup_body_object(
        &mut self, version: DocumentVersion, object: BodyObjectAddress,
    ) -> Result<(DocumentVersion, Vec<BodyObjectAddress>), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.ungroup_body_object(doc, version, object)
    }

    pub(crate) fn page_drawing_objects(&self, version: DocumentVersion, page: u32) -> Vec<(BodyObjectAddress, crate::PageRect, bool)> {
        self.current_document(version).ok()
            .map(|document| self.engine().page_drawing_objects(document.document(), page))
            .unwrap_or_default()
    }

    pub(crate) fn edit_object_geometry(
        &mut self, version: DocumentVersion, edit: &crate::object_geometry::ObjectEdit,
    ) -> Result<(DocumentVersion, Vec<BodyObjectAddress>), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_object_geometry(doc, version, edit)
    }

    pub(crate) fn object_geometry(&self, version: DocumentVersion, object: BodyObjectAddress) -> Option<crate::object_geometry::ObjectGeometry> {
        self.engine().object_geometry(self.current_document(version).ok()?.document(), object)
    }

    pub(crate) fn object_points(&self, version: DocumentVersion, object: BodyObjectAddress) -> Option<(Vec<(i32, i32)>, bool)> {
        self.engine().object_points(self.current_document(version).ok()?.document(), object)
    }

    pub(crate) fn group_leaf_places(&self, version: DocumentVersion, page: u32) -> Vec<(BodyObjectAddress, usize, crate::PageRect)> {
        self.current_document(version).map(|document| self.engine().group_leaf_places(document.document(), page)).unwrap_or_default()
    }

    pub(crate) fn set_object_lock(
        &mut self, version: DocumentVersion, object: Option<BodyObjectAddress>, locked: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_object_lock(doc, version, object, locked)
    }

    pub(crate) fn set_object_link(
        &mut self, version: DocumentVersion, object: BodyObjectAddress, command: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_object_link(doc, version, object, command)
    }

    pub(crate) fn body_object_link_command(&self, version: DocumentVersion, object: BodyObjectAddress, child: Option<usize>) -> Option<String> {
        self.engine().body_object_link_command(self.current_document(version).ok()?.engine_document(), object, child)
    }

    pub(crate) fn locked_object_count(&self, version: DocumentVersion) -> Result<usize, DocumentError> {
        Ok(self.editing.locked_object_count(self.current_document(version)?))
    }

    pub(crate) fn control_code_counts(&self, version: DocumentVersion) -> Result<[usize; 6], DocumentError> {
        Ok(self.editing.control_code_counts(self.current_document(version)?))
    }

    pub(crate) fn insert_hyperlink(&mut self, version: DocumentVersion, range: TextRange, uri: &str) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_hyperlink(doc, version, range, uri)
    }

    pub(crate) fn set_preview_png(&mut self, version: DocumentVersion, png: Vec<u8>) -> Result<(), DocumentError> {
        let document = self.documents.get_mut(&version.document).filter(|document| document.version() == version)
            .ok_or(DocumentError::StaleVersion)?;
        self.editing.set_preview_png(document, png)
    }

    pub(crate) fn export_html(&self, version: DocumentVersion, title: &str) -> Option<String> {
        self.check_export(version).ok()?;
        self.engine().export_html(self.current_document(version).ok()?.engine_document(), title)
    }

    pub(crate) fn conversion_job(&self, version: DocumentVersion) -> Option<crate::ConversionJob> {
        self.check_export(version).ok()?;
        self.engine().conversion_job(self.current_document(version).ok()?.engine_document())
    }

    pub(crate) fn pdf_pages_job(&self, version: DocumentVersion, pages: Vec<u32>) -> Result<crate::PagesJob, DocumentError> {
        self.check_print(version)?;
        self.engine().pdf_pages_job(self.current_document(version)?.engine_document(), pages)
    }

    pub(crate) fn conversion_hwpx(&self, version: DocumentVersion) -> Option<Vec<u8>> {
        self.check_export(version).ok()?;
        self.engine().conversion_hwpx(self.current_document(version).ok()?.engine_document())
    }

    pub(crate) fn document_copy(&self, bytes: &[u8], part: &crate::CopyPart, format: DocumentFormat) -> Option<Vec<u8>> {
        self.engine().document_copy(bytes, part, format)
    }

    pub(crate) fn body_object_description(&self, version: DocumentVersion, object: crate::BodyObjectAddress) -> Option<String> {
        self.engine().body_object_description(self.current_document(version).ok()?.engine_document(), object)
    }

    pub(crate) fn body_object_link(&self, version: DocumentVersion, object: crate::BodyObjectAddress) -> Option<(String, u32, u8)> {
        self.engine().body_object_link(self.current_document(version).ok()?.engine_document(), object)
    }

    pub(crate) fn link_under_point(&self, version: DocumentVersion, page_index: u32, x: f64, y: f64) -> bool {
        self.current_document(version).is_ok_and(|document| self.engine().link_under_point(document.engine_document(), page_index, x, y))
    }

    pub(crate) fn xml_form_streams(&self, version: DocumentVersion) -> Result<Option<crate::document_reading::XmlFormStreams>, DocumentError> {
        Ok(self.engine().xml_form_streams(self.current_document(version)?.engine_document()))
    }

    pub(crate) fn xml_form_fields(&self, version: DocumentVersion) -> Result<Vec<crate::document_reading::XmlFormField>, DocumentError> {
        Ok(self.engine().xml_form_fields(self.current_document(version)?.engine_document()))
    }

    pub(crate) fn edit_xml_form(&mut self, version: DocumentVersion, edits: &[crate::document_reading::XmlFormEdit]) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_xml_form(doc, version, edits)
    }

    pub(crate) fn reading_content(&self, version: DocumentVersion) -> Result<crate::document_reading::ReadingContent, DocumentError> {
        self.engine().reading_content(self.current_document(version)?.engine_document())
    }

    pub(crate) fn add_reading_styles(&mut self, version: DocumentVersion, styles: &[crate::document_reading::ReadingStyle]) -> Result<(DocumentVersion, usize), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.add_reading_styles(doc, version, styles)
    }

    pub(crate) fn linked_document(&self, version: DocumentVersion) -> Result<Option<String>, DocumentError> {
        self.engine().linked_document(self.current_document(version)?.engine_document())
    }

    pub(crate) fn set_linked_document(&mut self, version: DocumentVersion, path: Option<&str>) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_linked_document(doc, version, path)
    }

    pub(crate) fn compatible_program(&self, version: DocumentVersion) -> Result<crate::CompatibleProgram, DocumentError> {
        self.engine().compatible_program(self.current_document(version)?.engine_document())
    }

    pub(crate) fn set_compatible_program(&mut self, version: DocumentVersion, program: crate::CompatibleProgram) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_compatible_program(doc, version, program)
    }

    pub(crate) fn document_summary(&self, version: DocumentVersion) -> Result<([String; 6], bool), DocumentError> {
        self.engine().document_summary(self.current_document(version)?.engine_document())
    }

    pub(crate) fn set_document_summary(&mut self, version: DocumentVersion, values: &[String; 6]) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_document_summary(doc, version, values)
    }

    pub(crate) fn document_fonts(&self, version: DocumentVersion) -> Result<Vec<crate::DocumentFont>, DocumentError> {
        self.engine().document_fonts(self.current_document(version)?.engine_document())
    }

    pub(crate) fn document_picture_files(&self, version: DocumentVersion) -> Result<Vec<crate::DocumentPictureFile>, DocumentError> {
        self.engine().document_picture_files(self.current_document(version)?.engine_document())
    }

    pub(crate) fn custom_properties(&self, version: DocumentVersion) -> Result<Vec<(String, String)>, DocumentError> {
        self.engine().custom_properties(self.current_document(version)?.engine_document())
    }

    pub(crate) fn set_custom_properties(
        &mut self, version: DocumentVersion, properties: &[(String, String)],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_custom_properties(doc, version, properties)
    }

    /// 압축 저장 for the next save; not an edit.
    pub(crate) fn set_hwp_compression(&mut self, version: DocumentVersion, compressed: bool) -> Result<bool, DocumentError> {
        let document = self.documents.get_mut(&version.document).filter(|document| document.version() == version)
            .ok_or(DocumentError::StaleVersion)?;
        self.editing.set_hwp_compression(document, compressed)
    }

    /// 문서 요약 a new document starts with; not an edit (see `EditingService::stamp_document_summary`).
    pub(crate) fn stamp_document_summary(&mut self, version: DocumentVersion, values: &[String; 6]) -> Result<(), DocumentError> {
        let document = self.documents.get_mut(&version.document).filter(|document| document.version() == version)
            .ok_or(DocumentError::StaleVersion)?;
        self.editing.stamp_document_summary(document, values)
    }

    pub(crate) fn document_last_saved_by(&self, version: DocumentVersion) -> Result<String, DocumentError> {
        self.engine().document_last_saved_by(self.current_document(version)?.engine_document())
    }

    pub(crate) fn summary_title_from_body(&self, version: DocumentVersion) -> Result<String, DocumentError> {
        self.engine().summary_title_from_body(self.current_document(version)?.engine_document())
    }

    /// What a save stamps into the summary; not an edit (see `EditingService::stamp_save`).
    pub(crate) fn stamp_save(&mut self, version: DocumentVersion, user: &str, now: u64) -> Result<bool, DocumentError> {
        let document = self.documents.get_mut(&version.document).filter(|document| document.version() == version)
            .ok_or(DocumentError::StaleVersion)?;
        self.editing.stamp_save(document, user, now)
    }

    /// The created time of a document just made; not an edit.
    pub(crate) fn stamp_created(&mut self, version: DocumentVersion, now: u64) -> Result<bool, DocumentError> {
        let document = self.documents.get_mut(&version.document).filter(|document| document.version() == version)
            .ok_or(DocumentError::StaleVersion)?;
        self.editing.stamp_created(document, now)
    }

    pub(crate) fn refresh_user_info_fields(&mut self, version: DocumentVersion, shown: &[(String, String)]) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.refresh_user_info_fields(doc, version, shown)
    }

    pub(crate) fn note_shape(&self, version: DocumentVersion, section: usize, endnote: bool) -> Result<Option<crate::NoteShape>, DocumentError> {
        Ok(self.engine().note_shape(self.current_document(version)?.engine_document(), section, endnote))
    }

    pub(crate) fn set_note_shapes(
        &mut self, version: DocumentVersion, changes: &[(Option<usize>, bool, crate::NoteShape)],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_note_shapes(doc, version, changes)
    }

    pub(crate) fn page_border_setting(&self, version: DocumentVersion, section: usize) -> Result<Option<crate::PageBorderSetting>, DocumentError> {
        Ok(self.engine().page_border_setting(self.current_document(version)?.engine_document(), section))
    }

    pub(crate) fn set_page_border_setting(
        &mut self, version: DocumentVersion, section: Option<usize>, setting: &crate::PageBorderSetting,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_page_border_setting(doc, version, section, setting)
    }

    pub(crate) fn insert_section_break_with_page_border(
        &mut self, version: DocumentVersion, at: TextPosition, setting: &crate::PageBorderSetting,
    ) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_section_break_with_page_border(doc, version, at, setting)
    }

    pub(crate) fn insert_section_break_with_memo_shape(
        &mut self, version: DocumentVersion, at: TextPosition, shape: crate::annotations::MemoShape,
    ) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_section_break_with_memo_shape(doc, version, at, shape)
    }

    pub(crate) fn insert_section_break_with_note_shapes(
        &mut self, version: DocumentVersion, at: TextPosition, footnote: &crate::NoteShape, endnote: &crate::NoteShape,
    ) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_section_break_with_note_shapes(doc, version, at, footnote, endnote)
    }

    pub(crate) fn insert_char_overlap(
        &mut self, version: DocumentVersion, range: TextRange, chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_char_overlap(doc, version, range, chars, shape, size, inside)
    }

    pub(crate) fn body_char_overlaps(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<TextPosition>, DocumentError> {
        Ok(self.engine().body_char_overlaps(self.current_document(version)?.engine_document(), paragraph))
    }

    pub(crate) fn delete_char_overlap(&mut self, version: DocumentVersion, at: TextPosition) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_char_overlap(doc, version, at)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_story_char_overlap(
        &mut self, version: DocumentVersion, paragraph: crate::StoryParagraph, bytes: std::ops::Range<usize>,
        chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_story_char_overlap(doc, version, paragraph, bytes, chars, shape, size, inside)
    }

    pub(crate) fn story_char_overlaps(
        &self, version: DocumentVersion, paragraph: crate::StoryParagraph,
    ) -> Result<Vec<(usize, crate::ModifyData)>, DocumentError> {
        Ok(self.engine().story_char_overlaps(self.current_document(version)?.engine_document(), paragraph))
    }

    pub(crate) fn change_story_char_overlap(
        &mut self, version: DocumentVersion, paragraph: crate::StoryParagraph, at: usize, change: Option<(&str, u8, i8, bool)>,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.change_story_char_overlap(doc, version, paragraph, at, change)
    }

    pub(crate) fn story_paragraph_text(&self, version: DocumentVersion, paragraph: crate::StoryParagraph) -> Result<String, DocumentError> {
        self.engine().story_paragraph_text(self.current_document(version)?.engine_document(), paragraph)
    }

    pub(crate) fn story_overlap_text(&self, version: DocumentVersion, paragraph: crate::StoryParagraph) -> Result<String, DocumentError> {
        self.engine().story_overlap_text(self.current_document(version)?.engine_document(), paragraph)
    }

    pub(crate) fn replace_story_overlap_text(
        &mut self, version: DocumentVersion, paragraph: crate::StoryParagraph, original: &str, edited: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_story_overlap_text(doc, version, paragraph, original, edited)
    }

    pub(crate) fn nested_cell_char_overlaps(
        &self, version: DocumentVersion, address: &crate::NestedCellAddress,
    ) -> Result<Vec<(usize, crate::ModifyData)>, DocumentError> {
        Ok(self.engine().nested_cell_char_overlaps(self.current_document(version)?.engine_document(), address))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_nested_cell_char_overlap(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, bytes: std::ops::Range<usize>,
        chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_nested_cell_char_overlap(doc, version, address, bytes, chars, shape, size, inside)
    }

    pub(crate) fn change_nested_cell_char_overlap(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, change: Option<(&str, u8, i8, bool)>,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.change_nested_cell_char_overlap(doc, version, address, at, change)
    }

    pub(crate) fn type_before_nested_cell_char_overlap(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, text: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.type_before_nested_cell_char_overlap(doc, version, address, at, text)
    }

    pub(crate) fn type_before_char_overlap(&mut self, version: DocumentVersion, at: TextPosition, text: &str) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.type_before_char_overlap(doc, version, at, text)
    }

    pub(crate) fn paragraph_starts_with_table(&self, version: DocumentVersion, paragraph: Paragraph) -> bool {
        self.documents.get(&version.document).filter(|doc| doc.version() == version)
            .is_some_and(|doc| self.editing.paragraph_starts_with_table(doc, paragraph))
    }

    pub(crate) fn body_index_marks(&self, version: DocumentVersion) -> Vec<(String, String)> {
        self.documents.get(&version.document).filter(|doc| doc.version() == version)
            .map_or_else(Vec::new, |doc| self.editing.body_index_marks(doc))
    }

    pub(crate) fn add_body_index_mark(&mut self, version: DocumentVersion, at: TextPosition, first: &str, second: &str) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.add_body_index_mark(doc, version, at, first, second)
    }

    pub(crate) fn paragraph_page_hide(&self, version: DocumentVersion, paragraph: Paragraph) -> [bool; 6] {
        self.documents.get(&version.document).filter(|doc| doc.version() == version)
            .map_or([false; 6], |doc| self.editing.paragraph_page_hide(doc, paragraph))
    }

    pub(crate) fn set_paragraph_page_hide(&mut self, version: DocumentVersion, paragraph: Paragraph, flags: [bool; 6]) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraph_page_hide(doc, version, paragraph, flags)
    }

    pub(crate) fn type_before_table(&mut self, version: DocumentVersion, paragraph: Paragraph, text: &str) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.type_before_table(doc, version, paragraph, text)
    }

    pub(crate) fn type_before_story_char_overlap(
        &mut self, version: DocumentVersion, paragraph: crate::StoryParagraph, at: usize, text: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.type_before_story_char_overlap(doc, version, paragraph, at, text)
    }

    pub(crate) fn char_overlap_caret_sides(
        &self, version: DocumentVersion, caret: BodyCaretRect,
    ) -> Result<Option<(BodyCaretRect, BodyCaretRect)>, DocumentError> {
        Ok(self.engine().char_overlap_caret_sides(self.current_document(version)?.engine_document(), caret))
    }

    pub(crate) fn insert_ruby(&mut self, version: DocumentVersion, range: TextRange, ruby: &crate::BodyRuby) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_ruby(doc, version, range, ruby)
    }

    pub(crate) fn change_ruby(
        &mut self, version: DocumentVersion, at: TextPosition, ruby: Option<&crate::BodyRuby>,
    ) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.change_ruby(doc, version, at, ruby)
    }

    pub(crate) fn body_rubies(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<(TextPosition, crate::BodyRuby)>, DocumentError> {
        Ok(self.engine().body_rubies(self.current_document(version)?.engine_document(), paragraph))
    }

    pub(crate) fn insert_cell_ruby(
        &mut self, version: DocumentVersion, range: crate::CellTextRange, ruby: &crate::BodyRuby,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_cell_ruby(doc, version, range, ruby)
    }

    pub(crate) fn change_cell_ruby(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, ruby: Option<&crate::BodyRuby>,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.change_cell_ruby(doc, version, at, ruby)
    }

    pub(crate) fn cell_rubies(
        &self, version: DocumentVersion, paragraph: crate::CellParagraph,
    ) -> Result<Vec<(crate::CellTextPosition, crate::BodyRuby)>, DocumentError> {
        Ok(self.engine().cell_rubies(self.current_document(version)?.engine_document(), paragraph))
    }

    pub(crate) fn cell_fields(
        &self, version: DocumentVersion, paragraph: crate::CellParagraph,
    ) -> Result<Vec<(std::ops::Range<usize>, bool, &'static str)>, DocumentError> {
        Ok(self.engine().cell_fields(self.current_document(version)?.engine_document(), paragraph))
    }

    pub(crate) fn delete_cell_field(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, back: bool,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_cell_field(doc, version, at, back)
    }

    pub(crate) fn type_into_cell_field(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, at_start: bool, text: &str,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.type_into_cell_field(doc, version, at, at_start, text)
    }

    pub(crate) fn delete_ruby(&mut self, version: DocumentVersion, at: TextPosition) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_ruby(doc, version, at)
    }

    pub(crate) fn type_before_ruby(&mut self, version: DocumentVersion, at: TextPosition, text: &str) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.type_before_ruby(doc, version, at, text)
    }

    pub(crate) fn ruby_caret_sides(
        &self, version: DocumentVersion, at: TextPosition,
    ) -> Result<Option<(BodyCaretRect, BodyCaretRect)>, DocumentError> {
        Ok(self.engine().ruby_caret_sides(self.current_document(version)?.engine_document(), at))
    }

    pub(crate) fn delete_cell_ruby(&mut self, version: DocumentVersion, at: crate::CellTextPosition) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_cell_ruby(doc, version, at)
    }

    pub(crate) fn type_before_cell_ruby(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, text: &str,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.type_before_cell_ruby(doc, version, at, text)
    }

    pub(crate) fn cell_ruby_caret_sides(
        &self, version: DocumentVersion, at: crate::CellTextPosition,
    ) -> Result<Option<(BodyCaretRect, BodyCaretRect)>, DocumentError> {
        Ok(self.engine().cell_ruby_caret_sides(self.current_document(version)?.engine_document(), at))
    }

    pub(crate) fn modify_target(&self, version: DocumentVersion, at: TextPosition) -> Result<Option<crate::ModifyTarget>, DocumentError> {
        Ok(self.engine().modify_target(self.current_document(version)?.engine_document(), at))
    }

    pub(crate) fn modify_data(&self, version: DocumentVersion, object: crate::BodyObjectAddress) -> Result<Option<crate::ModifyData>, DocumentError> {
        Ok(self.engine().modify_data(self.current_document(version)?.engine_document(), object))
    }

    pub(crate) fn set_modify_data(
        &mut self, version: DocumentVersion, object: crate::BodyObjectAddress, data: &crate::ModifyData,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_modify_data(doc, version, object, data)
    }

    pub(crate) fn delete_marked_control(&mut self, version: DocumentVersion, object: crate::BodyObjectAddress) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_marked_control(doc, version, object)
    }

    pub(crate) fn hidden_comment_story(&self, version: DocumentVersion, object: crate::BodyObjectAddress) -> Result<Vec<u8>, DocumentError> {
        self.engine().hidden_comment_story(self.current_document(version)?.engine_document(), object)
    }

    pub(crate) fn set_hidden_comment_story(
        &mut self, version: DocumentVersion, object: crate::BodyObjectAddress, story: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_hidden_comment_story(doc, version, object, story)
    }

    pub(crate) fn insert_hidden_comment(&mut self, version: DocumentVersion, at: TextPosition) -> Result<(DocumentVersion, crate::ModifyTarget), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_hidden_comment(doc, version, at)
    }

    pub(crate) fn hidden_comments_in(&self, version: DocumentVersion, paragraph: &crate::CommentParagraph) -> Result<Vec<(usize, usize)>, DocumentError> {
        Ok(self.engine().hidden_comments_in(self.current_document(version)?.engine_document(), paragraph))
    }

    pub(crate) fn place_caret_rect(&self, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize) -> Option<crate::BodyCaretRect> {
        self.engine().place_caret_rect(self.current_document(version).ok()?.engine_document(), place, byte)
    }

    pub(crate) fn insert_hidden_comment_in(
        &mut self, version: DocumentVersion, paragraph: &crate::CommentParagraph, byte: usize,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_hidden_comment_in(doc, version, paragraph, byte)
    }

    pub(crate) fn hidden_comment_story_in(&self, version: DocumentVersion, comment: &crate::HiddenCommentAddress) -> Result<Vec<u8>, DocumentError> {
        self.engine().hidden_comment_story_in(self.current_document(version)?.engine_document(), comment)
    }

    pub(crate) fn set_hidden_comment_story_in(
        &mut self, version: DocumentVersion, comment: &crate::HiddenCommentAddress, story: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_hidden_comment_story_in(doc, version, comment, story)
    }

    pub(crate) fn delete_hidden_comment_in(&mut self, version: DocumentVersion, comment: &crate::HiddenCommentAddress) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_hidden_comment_in(doc, version, comment)
    }

    pub(crate) fn cross_reference_targets(&self, version: DocumentVersion) -> Result<Vec<crate::CrossReferenceTarget>, DocumentError> {
        Ok(self.engine().cross_reference_targets(self.current_document(version)?.engine_document()))
    }

    pub(crate) fn cross_reference_targets_in_file(&self, bytes: &[u8]) -> Result<Vec<crate::CrossReferenceTarget>, DocumentError> {
        self.engine().cross_reference_targets_in_file(bytes)
    }

    pub(crate) fn refresh_cross_references(
        &mut self, version: DocumentVersion,
    ) -> Result<(DocumentVersion, Vec<(TextPosition, usize, usize)>), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.refresh_cross_references(doc, version)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_cross_reference(
        &mut self, version: DocumentVersion, at: TextPosition, kind: u8, content: u8, target: &str, shown: &str, link: bool, open: u8,
    ) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_cross_reference(doc, version, at, kind, content, target, shown, link, open)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_story_cross_reference(
        &mut self, version: DocumentVersion, paragraph: crate::StoryParagraph, byte: usize, kind: u8, content: u8, target: &str, shown: &str, link: bool, open: u8,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_story_cross_reference(doc, version, paragraph, byte, kind, content, target, shown, link, open)
    }

    pub(crate) fn contents_mark_at(&self, version: DocumentVersion, at: TextPosition) -> Result<Option<bool>, DocumentError> {
        Ok(self.engine().contents_mark_at(self.current_document(version)?.engine_document(), at))
    }

    pub(crate) fn remove_contents_mark(&mut self, version: DocumentVersion, at: TextPosition) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.remove_contents_mark(doc, version, at)
    }

    pub(crate) fn body_hyperlinks(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<(Range<usize>, String)>, DocumentError> {
        self.engine().body_hyperlinks(self.current_document(version)?.engine_document(), paragraph)
    }

    pub(crate) fn body_hyperlink_target_types(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<(Range<usize>, u32)>, DocumentError> {
        self.engine().body_hyperlink_target_types(self.current_document(version)?.engine_document(), paragraph)
    }

    pub(crate) fn body_hyperlink_opens(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<(Range<usize>, u32)>, DocumentError> {
        self.engine().body_hyperlink_opens(self.current_document(version)?.engine_document(), paragraph)
    }

    pub(crate) fn link_places(&self, version: DocumentVersion) -> Result<crate::bookmark_editing::LinkPlaces, DocumentError> {
        self.engine().link_places(self.current_document(version)?.engine_document(), true)
    }

    pub(crate) fn link_places_in_file(&self, bytes: &[u8]) -> Result<crate::bookmark_editing::LinkPlaces, DocumentError> {
        self.engine().link_places_in_file(bytes)
    }

    pub(crate) fn link_place_position(&self, version: DocumentVersion, target_type: u32, mark: &str) -> Result<Option<TextPosition>, DocumentError> {
        self.engine().link_place_position(self.current_document(version)?.engine_document(), target_type, mark)
    }

    pub(crate) fn set_reference_folder(&self, version: DocumentVersion, folder: Option<&std::path::Path>) -> Result<(), DocumentError> {
        self.engine().set_reference_folder(self.current_document(version)?.engine_document(), folder);
        Ok(())
    }

    pub(crate) fn linked_cross_reference_at_point(
        &self, version: DocumentVersion, page_index: u32, x: f64, y: f64,
    ) -> Result<Option<(TextPosition, crate::ReferencePlace)>, DocumentError> {
        Ok(self.engine().linked_cross_reference_at_point(self.current_document(version)?.engine_document(), page_index, x, y))
    }

    pub(crate) fn restyle_hyperlinks(&mut self, version: DocumentVersion, ranges: &[TextRange], look: crate::HyperlinkLook) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.restyle_hyperlinks(doc, version, ranges, look)
    }

    pub(crate) fn insert_hyperlink_with_look(
        &mut self, version: DocumentVersion, range: TextRange, uri: &str, look: crate::HyperlinkLook,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_hyperlink_with_look(doc, version, range, uri, look)
    }

    pub(crate) fn insert_typed_hyperlink_with_look(
        &mut self, version: DocumentVersion, at: TextRange, display: &str, uri: &str, look: crate::HyperlinkLook,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_typed_hyperlink_with_look(doc, version, at, display, uri, look)
    }

    pub(crate) fn make_manuscript(&mut self, version: DocumentVersion, columns: u16, rows: u16, cell: crate::PageLength, color: [u8; 3]) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.make_manuscript(doc, version, columns, rows, cell, color)
    }

    pub(crate) fn insert_proof_mark(&mut self, version: DocumentVersion, range: TextRange, kind: u8, text: &str) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_proof_mark(doc, version, range, kind, text)
    }

    pub(crate) fn body_proof_marks(&self, version: DocumentVersion, paragraph: crate::Paragraph) -> Result<Vec<(std::ops::Range<usize>, u8, String)>, DocumentError> {
        Ok(self.editing.body_proof_marks(self.current_document(version)?, paragraph))
    }

    pub(crate) fn tracking_document(&mut self, version: DocumentVersion) -> Result<(&Editing<RhwpWrap>, &mut EngineDocument), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        Ok((&self.editing, doc))
    }

    pub(crate) fn tracked_document(&self, version: DocumentVersion) -> Result<(&Editing<RhwpWrap>, &EngineDocument), DocumentError> {
        Ok((&self.editing, self.current_document(version)?))
    }

    pub(crate) fn form_marks(&self, version: DocumentVersion, page: u32) -> Result<Vec<([f32; 4], u8, String, bool)>, DocumentError> {
        Ok(self.editing.form_marks(self.current_document(version)?, page))
    }

    #[cfg(windows)]
    pub(crate) fn prepare_plain_rectangle_cut(&self, version: DocumentVersion, owner: BodyObjectAddress)
        -> Result<crate::PlainRectangleFragment, DocumentError>
    {
        self.check_document_edit_policy(version)?;
        if self.files.get(&version.document).is_some_and(|file| file.format() == DocumentFormat::Hwpx) {
            let (_source, cut) = self.stage_bound_hwpx_rectangle_cut(version, owner)?;
            return Ok(cut.fragment());
        }
        self.editing.prepare_plain_rectangle_cut(self.current_document(version)?, owner)
    }

    #[cfg(windows)]
    fn stage_bound_hwpx_rectangle_cut(&self, version: DocumentVersion, owner: BodyObjectAddress)
        -> Result<(std::fs::File, BoundHwpxRectangleCut), DocumentError>
    {
        let document = self.current_document(version)?;
        let _policy = document.hold_edit_policy()?;
        let (source, bytes) = self.bound_hwpx_cut_source(version)?;
        let cut = self.engine().prepare_bound_hwpx_rectangle_cut(document.document(), &bytes, owner)?;
        Ok((source, cut))
    }

    #[cfg(windows)]
    fn bound_hwpx_cut_source(&self, version: DocumentVersion) -> Result<(std::fs::File, Vec<u8>), DocumentError> {
        let file = self.files.get(&version.document).filter(|file| file.format() == DocumentFormat::Hwpx)
            .ok_or(DocumentError::Unsupported)?;
        let source = file.hold_verified_source().map_err(|_| DocumentError::StaleVersion)?;
        let metadata = source.metadata().map_err(|_| DocumentError::StaleVersion)?;
        if metadata.permissions().readonly() { return Err(DocumentError::ProtectedDocument); }
        if metadata.len() > <RhwpWrap as DocumentApprovals>::HWPX_PACKAGE_LIMIT { return Err(DocumentError::Unsupported); }
        let (_, bytes) = file.verified_history_source(version).map_err(|_| DocumentError::StaleVersion)?;
        file.validate_format(&bytes).map_err(|_| DocumentError::Unsupported)?;
        Ok((source, bytes))
    }

    #[cfg(windows)]
    pub(crate) fn remove_plain_rectangle_for_cut(&mut self, version: DocumentVersion, owner: BodyObjectAddress,
        fragment: &crate::PlainRectangleFragment,
    ) -> Result<EditReceipt, DocumentError> {
        if self.files.get(&version.document).is_some_and(|file| file.format() == DocumentFormat::Hwpx) {
            let (_source, cut) = self.stage_bound_hwpx_rectangle_cut(version, owner)?;
            let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
            return self.editing.commit_object_cut(doc, version, |engine, document| {
                engine.commit_bound_hwpx_rectangle_cut(document, cut, fragment)
            });
        }
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.remove_plain_rectangle_for_cut(doc, version, owner, fragment)
    }

    #[cfg(windows)]
    pub(crate) fn extract_plain_rectangle_fragment(&self, version: DocumentVersion, owner: BodyObjectAddress)
        -> Result<crate::PlainRectangleFragment, DocumentError>
    {
        self.check_document_edit_policy(version)?;
        self.editing.extract_plain_rectangle_fragment(self.current_document(version)?, owner)
    }

    #[cfg(windows)]
    pub(crate) fn insert_plain_rectangle_fragment(&mut self, version: DocumentVersion, at: TextPosition,
        fragment: &crate::PlainRectangleFragment,
    ) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_plain_rectangle_fragment(doc, version, at, fragment)
    }

    pub(crate) fn extract_plain_table_fragment(&self, version: DocumentVersion, table: TableAddress)
        -> Result<crate::PlainTableFragment, DocumentError>
    {
        self.editing.extract_plain_table_fragment(self.current_document(version)?, table)
    }

    pub(crate) fn insert_legacy_table_after(
        &mut self, version: DocumentVersion, at: TextPosition, values: &[Vec<String>], width: crate::PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_legacy_table_after(document, version, at, values, width)
    }

    #[cfg(windows)]
    pub(crate) fn prepare_plain_table_cut(&self, version: DocumentVersion, table: TableAddress)
        -> Result<crate::PlainTableFragment, DocumentError>
    {
        self.check_document_edit_policy(version)?;
        if self.files.get(&version.document).is_some_and(|file| file.format() == DocumentFormat::Hwpx) {
            let (_source, cut) = self.stage_bound_hwpx_table_cut(version, table)?;
            return Ok(cut.fragment());
        }
        self.editing.prepare_plain_table_cut(self.current_document(version)?, table)
    }

    #[cfg(windows)]
    fn stage_bound_hwpx_table_cut(&self, version: DocumentVersion, table: TableAddress)
        -> Result<(std::fs::File, BoundHwpxTableCut), DocumentError>
    {
        let document = self.current_document(version)?;
        let _policy = document.hold_edit_policy()?;
        let (source, bytes) = self.bound_hwpx_cut_source(version)?;
        let cut = self.engine().prepare_bound_hwpx_table_cut(document.document(), &bytes, table)?;
        Ok((source, cut))
    }

    #[cfg(windows)]
    pub(crate) fn remove_plain_table_for_cut(&mut self, version: DocumentVersion, table: TableAddress,
        fragment: &crate::PlainTableFragment,
    ) -> Result<EditReceipt, DocumentError> {
        if self.files.get(&version.document).is_some_and(|file| file.format() == DocumentFormat::Hwpx) {
            let (_source, cut) = self.stage_bound_hwpx_table_cut(version, table)?;
            let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
            return self.editing.commit_object_cut(doc, version, |engine, document| {
                engine.commit_bound_hwpx_table_cut(document, cut, fragment)
            });
        }
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.remove_plain_table_for_cut(doc, version, table, fragment)
    }

    pub(crate) fn insert_plain_table_fragment(&mut self, version: DocumentVersion,
        at: TextPosition, fragment: &crate::PlainTableFragment,
    ) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_plain_table_fragment(doc, version, at, fragment)
    }

    pub(crate) fn insert_table_with_width(
        &mut self,
        version: DocumentVersion,
        at: TextPosition,
        rows: u16,
        columns: u16,
        width: PageLength,
    ) -> Result<TableCreationReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_table_with_width(doc, version, at, rows, columns, width)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_table_with_layout(
        &mut self, version: DocumentVersion, at: TextPosition, rows: u16, columns: u16, width: PageLength,
        height: Option<PageLength>, placement: crate::TablePlacement,
    ) -> Result<TableCreationReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_table_with_layout(doc, version, at, rows, columns, width, height, placement)
    }

    pub(crate) fn convert_tabular_text(
        &mut self, version: DocumentVersion, start: TextPosition, end: TextPosition,
        delimiter: &crate::TableDelimiter, keep_delimiter: bool,
    ) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.convert_tabular_text(doc, version, start, end, delimiter, keep_delimiter)
    }

    pub(crate) fn convert_table_to_text(&mut self, version: DocumentVersion, table: TableAddress, delimiter: &crate::TableDelimiter) -> Result<EditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.convert_table_to_text(doc, version, table, delimiter)
    }

    pub(crate) fn tables(&self, version: DocumentVersion, anchor: Paragraph) -> Result<Vec<TableAddress>, DocumentError> {
        self.editing.tables(self.current_document(version)?, anchor)
    }

    pub(crate) fn make_body_png_inline(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.make_body_png_inline(document, version, owner)
    }

    pub(crate) fn floating_png_placement(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<crate::floating_picture_editing::FloatingPicturePlacement, DocumentError> {
        self.editing.floating_png_placement(self.current_document(version)?, owner)
    }

    pub(crate) fn edit_floating_png(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress,
        edit: crate::floating_picture_editing::FloatingPictureEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_floating_png(document, version, owner, edit)
    }

    pub(crate) fn record_body_png_inline<P>(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.record_body_png_inline(document, version, owner, publish)
    }

    pub(crate) fn inline_png_size(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<(PageLength, PageLength), DocumentError> {
        self.editing.inline_png_size(self.current_document(version)?, owner)
    }

    pub(crate) fn export_png_page_transfer(
        &self, version: DocumentVersion, page: u32, owner: BodyObjectAddress,
    ) -> Result<crate::adapters::engine_calls::PngBodyPageTransfer, DocumentError> {
        self.check_copy(version)?;
        self.engine().export_png_page_transfer(self.current_document(version)?.engine_document(), page, owner)
    }

    pub(crate) fn check_png_page_transfer_target(
        &self, version: DocumentVersion, evidence: &crate::adapters::engine_calls::PngBodyPageTransfer, at: TextPosition,
    ) -> Result<(), DocumentError> {
        self.engine().check_png_page_transfer_target(self.current_document(version)?.engine_document(), evidence, at)
    }

    pub(crate) fn append_png_page_transfer(
        &mut self, version: DocumentVersion, evidence: &crate::adapters::engine_calls::PngBodyPageTransfer, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        self.current_document(version)?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.append_png_page_transfer(document, evidence, at)
    }

    pub(crate) fn inspect_png_body_page(
        &self, version: DocumentVersion, page: u32, owner: BodyObjectAddress,
    ) -> Result<crate::adapters::engine_calls::PngBodyPageSource, DocumentError> {
        self.engine().inspect_png_body_page(self.current_document(version)?.engine_document(), page, owner)
    }

    pub(crate) fn append_png_body_page(
        &mut self, version: DocumentVersion, source: &crate::adapters::engine_calls::PngBodyPageSource, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        self.current_document(version)?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.append_png_body_page(document, source, at)
    }

    pub(crate) fn inline_png_for_cut(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<Vec<u8>, DocumentError> {
        self.editing.inline_png_for_cut(self.current_document(version)?, owner)
    }

    pub(crate) fn remove_cut_inline_png(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress, png: &[u8],
    ) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.remove_cut_inline_png(document, version, owner, png)
    }

    pub(crate) fn rectangle_selection(
        &self, version: DocumentVersion, page: u32, owner: BodyObjectAddress,
    ) -> Result<crate::RectangleSelection, DocumentError> {
        let size = self.editing.rectangle_size(self.current_document(version)?, page, owner)?;
        Ok(crate::RectangleSelection { version, page, owner, size })
    }

    pub(crate) fn resize_rectangle(
        &mut self, selection: crate::RectangleSelection, size: (PageLength, PageLength),
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&selection.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.resize_rectangle(document, selection, size)
    }

    pub(crate) fn resize_rectangle_with_recording<P>(
        &mut self, selection: crate::RectangleSelection, size: (PageLength, PageLength),
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&selection.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.resize_rectangle_with_recording(document, selection, size, publish)
    }

    pub(crate) fn resize_rectangle_axis(
        &mut self, selection: crate::RectangleSelection, axis: crate::RectangleAxis, extent: PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&selection.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.resize_rectangle_axis(document, selection, axis, extent)
    }

    pub(crate) fn resize_rectangle_axis_with_recording<P>(
        &mut self, selection: crate::RectangleSelection, axis: crate::RectangleAxis, extent: PageLength,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&selection.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.resize_rectangle_axis_with_recording(document, selection, axis, extent, publish)
    }

    pub(crate) fn resize_inline_png(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress, size: (PageLength, PageLength),
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.resize_inline_png(doc, version, owner, size)
    }

    pub(crate) fn resize_inline_png_with_recording<P>(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress, size: (PageLength, PageLength),
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.resize_inline_png_with_recording(document, version, owner, size, publish)
    }

    #[cfg(windows)]
    pub(crate) fn replace_inline_equation_script(
        &mut self, version: DocumentVersion, format: DocumentFormat, page: u32,
owner: BodyObjectAddress, original: &str, script: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.current_document(version)?;
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_inline_equation_script(doc, format, page, owner, original, script)
    }

    pub(crate) fn insert_equation_in(
        &mut self, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize, script: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_equation_in(document, version, place, byte, script)
    }

    pub(crate) fn set_equation_script(
        &mut self, version: DocumentVersion, path: &crate::ObjectPath, script: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_equation_script(document, version, path, script)
    }

    pub(crate) fn insert_drawn_content(
        &mut self, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize, content: &crate::DrawnContent, size: (u32, u32),
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_drawn_content(document, version, place, byte, content, size)
    }

    pub(crate) fn set_drawn_content(
        &mut self, version: DocumentVersion, path: &crate::ObjectPath, content: &crate::DrawnContent,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_drawn_content(document, version, path, content)
    }

    pub(crate) fn drawn_content(&self, version: DocumentVersion, path: &crate::ObjectPath) -> Option<crate::DrawnContent> {
        self.engine().drawn_content(self.current_document(version).ok()?.engine_document(), path)
    }

    pub(crate) fn cells_text(&self, version: DocumentVersion, at: &crate::cell_looks::CellsRange) -> Result<Vec<Vec<String>>, DocumentError> {
        self.engine().cells_text(self.current_document(version)?.engine_document(), at)
    }

    pub(crate) fn equation_script(&self, version: DocumentVersion, path: &crate::ObjectPath) -> Option<String> {
        self.engine().equation_script(self.current_document(version).ok()?.engine_document(), path)
    }

    pub(crate) fn equations_at(&self, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize) -> Vec<crate::ObjectPath> {
        self.current_document(version).map(|document| self.engine().equations_at(document.engine_document(), place, byte)).unwrap_or_default()
    }

    pub(crate) fn insert_clipboard_equation(
        &mut self, version: DocumentVersion, at: TextPosition, format: DocumentFormat, script: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_clipboard_equation(document, version, at, format, script)
    }

    pub(crate) fn insert_inline_png(
        &mut self, version: DocumentVersion, at: TextPosition, width: crate::model::PageLength,
        height: crate::model::PageLength, png: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_inline_png(doc, version, at, width, height, png)
    }

    pub(crate) fn body_notes(&self, version: DocumentVersion, anchor: Paragraph) -> Result<Vec<BodyNoteAddress>, DocumentError> {
        self.editing.body_notes(self.current_document(version)?, anchor)
    }

    pub(crate) fn body_note_text(&self, version: DocumentVersion, address: BodyNoteAddress) -> Result<&str, DocumentError> {
        self.editing.body_note_text(self.current_document(version)?, address)
    }

    pub(crate) fn two_paragraph_footnote_view(
        &self, version: DocumentVersion, page: u32, address: BodyNoteAddress,
    ) -> Result<Option<String>, DocumentError> {
        self.engine().two_paragraph_footnote_view(self.current_document(version)?.document(), page, address)
    }

    pub(crate) fn three_paragraph_footnote_view(
        &self, version: DocumentVersion, page: u32, address: BodyNoteAddress,
    ) -> Result<String, DocumentError> {
        self.engine().three_paragraph_footnote_view(self.current_document(version)?.document(), page, address)
    }

    pub(crate) fn extended_root_footnote_view(&self, version: DocumentVersion, page: u32, address: BodyNoteAddress) -> Result<String, DocumentError> {
        self.engine().extended_root_footnote_view(self.current_document(version)?.document(), page, address)
    }

    pub(crate) fn page_cell_footnote_views(
        &self, version: DocumentVersion, page: u32,
    ) -> Result<Vec<crate::note_editing::CellFootnoteView>, DocumentError> {
        self.engine().page_cell_footnote_views(self.current_document(version)?.document(), page)
    }

    pub(crate) fn page_nested_cell_footnotes(
        &self, version: DocumentVersion, page: u32,
    ) -> Result<Vec<(crate::NestedCellAddress, usize)>, DocumentError> {
        self.engine().page_nested_cell_footnotes(self.current_document(version)?.document(), page)
    }

    pub(crate) fn page_text_box_footnote_views(
        &self, version: DocumentVersion, page: u32,
    ) -> Result<Vec<crate::note_editing::TextBoxFootnoteView>, DocumentError> {
        self.engine().page_text_box_footnote_views(self.current_document(version)?.document(), page)
    }

    pub(crate) fn four_paragraph_footnote_view(
        &self, version: DocumentVersion, page: u32, address: BodyNoteAddress,
    ) -> Result<String, DocumentError> {
        self.engine().four_paragraph_footnote_view(self.current_document(version)?.document(), page, address)
    }

    pub(crate) fn body_note_view_text(&self, version: DocumentVersion, address: BodyNoteAddress) -> Result<&str, DocumentError> {
        self.editing.body_note_view_text(self.current_document(version)?, address)
    }

    pub(crate) fn add_body_note(
        &mut self, version: DocumentVersion, at: TextPosition, kind: BodyNoteKind,
    ) -> Result<BodyNoteCreationReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.add_body_note(document, version, at, kind)
    }

    pub(crate) fn add_cell_note(&mut self, version: DocumentVersion, at: crate::CellTextPosition, kind: BodyNoteKind) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.add_cell_note(document, version, at, kind)
    }

    pub(crate) fn type_after_cell_note(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, text: &str,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.type_after_cell_note(document, version, at, text)
    }

    pub(crate) fn cell_note_caret_sides(
        &self, version: DocumentVersion, at: crate::CellTextPosition,
    ) -> Result<Option<(BodyCaretRect, BodyCaretRect)>, DocumentError> {
        Ok(self.editing.cell_note_caret_sides(self.current_document(version)?, at))
    }

    pub(crate) fn delete_cell_note(&mut self, version: DocumentVersion, at: crate::CellTextPosition) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_cell_note(document, version, at)
    }

    pub(crate) fn cell_note_text(&self, version: DocumentVersion, at: crate::CellTextPosition) -> Result<String, DocumentError> {
        self.editing.cell_note_text(self.current_document(version)?, at)
    }

    pub(crate) fn replace_cell_note_text(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_cell_note_text(document, version, at, bytes, replacement)
    }

    pub(crate) fn cell_notes(&self, version: DocumentVersion, paragraph: crate::CellParagraph) -> Result<Vec<(usize, BodyNoteKind)>, DocumentError> {
        Ok(self.editing.cell_notes(self.current_document(version)?, paragraph))
    }

    pub(crate) fn nested_cell_notes(
        &self, version: DocumentVersion, address: &crate::NestedCellAddress,
    ) -> Result<Vec<(usize, BodyNoteKind)>, DocumentError> {
        Ok(self.editing.nested_cell_notes(self.current_document(version)?, address))
    }

    pub(crate) fn add_nested_cell_note(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, kind: BodyNoteKind, after_overlap: bool,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.add_nested_cell_note(document, version, address, at, kind, after_overlap)
    }

    pub(crate) fn type_after_nested_cell_note(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, text: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.type_after_nested_cell_note(document, version, address, at, text)
    }

    pub(crate) fn nested_cell_note_text(
        &self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize,
    ) -> Result<String, DocumentError> {
        self.editing.nested_cell_note_text(self.current_document(version)?, address, at)
    }

    pub(crate) fn replace_nested_cell_note_text(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_nested_cell_note_text(document, version, address, at, bytes, replacement)
    }

    pub(crate) fn delete_nested_cell_note(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_nested_cell_note(document, version, address, at)
    }

    pub(crate) fn split_nested_cell_paragraph(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, bytes: std::ops::Range<usize>, after_mark: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.split_nested_cell_paragraph(document, version, address, bytes, after_mark)
    }

    pub(crate) fn note_mark_caret_sides(
        &self, version: DocumentVersion, caret: BodyCaretRect,
    ) -> Result<Option<(BodyCaretRect, BodyCaretRect)>, DocumentError> {
        Ok(self.editing.note_mark_caret_sides(self.current_document(version)?, caret))
    }

    pub(crate) fn type_nested_cell_text_after_marks(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.editing.type_nested_cell_text_after_marks(document, address, bytes, replacement)
    }

    pub(crate) fn adjacent_body_note(
        &self, version: DocumentVersion, from: BodyNoteAddress, forward: bool,
    ) -> Result<Option<BodyNoteAddress>, DocumentError> {
        self.editing.adjacent_body_note(self.current_document(version)?, from, forward)
    }

    pub(crate) fn page_direct_footnote_style_alignment(
        &self, version: DocumentVersion, page: u32, id: u8,
    ) -> Result<crate::note_editing::FootnoteStyleAlignment, DocumentError> {
        self.editing.page_direct_footnote_style_alignment(self.current_document(version)?, page, id)
    }

    pub(crate) fn set_direct_footnote_style_alignment(
        &mut self, version: DocumentVersion, target: crate::note_editing::FootnoteStyleAlignment, value: crate::ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_direct_footnote_style_alignment(document, version, target, value)
    }

    pub(crate) fn body_note_return_position(
        &self, version: DocumentVersion, address: BodyNoteAddress,
    ) -> Result<TextPosition, DocumentError> {
        self.editing.body_note_return_position(self.current_document(version)?, address)
    }

    pub(crate) fn replace_body_note_text(&mut self, request: ReplaceBodyNoteText<'_>) -> Result<BodyNoteEditReceipt, DocumentError> {
        let document = self.documents.get_mut(&request.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_body_note_text(document, request)
    }

    pub(crate) fn replace_body_note_characters(
        &mut self, version: DocumentVersion, address: crate::note_editing::BodyNoteAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_body_note_characters(document, version, address, text)
    }

    pub(crate) fn cell_input_field(&self, version: DocumentVersion, address: crate::field_editing::CellInputFieldAddress) -> Result<crate::field_editing::CellInputField<'_>, DocumentError> {
        self.editing.cell_input_field(self.current_document(version)?, address)
    }

    pub(crate) fn body_fields(&self, version: DocumentVersion) -> Result<Vec<BodyField>, DocumentError> {
        self.editing.body_fields(self.current_document(version)?)
    }

    pub(crate) fn control_marks(&self, version: DocumentVersion) -> Result<Vec<(TextPosition, &'static str)>, DocumentError> {
        Ok(self.editing.control_marks(self.current_document(version)?))
    }

    pub(crate) fn empty_field_guides(&self, version: DocumentVersion) -> Result<Vec<(TextPosition, String)>, DocumentError> {
        Ok(self.editing.empty_field_guides(self.current_document(version)?))
    }

    pub(crate) fn empty_cell_field_guides(&self, version: DocumentVersion) -> Result<Vec<(CellTextPosition, String)>, DocumentError> {
        Ok(self.editing.empty_cell_field_guides(self.current_document(version)?))
    }

    pub(crate) fn body_field_view_text(&self, version: DocumentVersion, address: BodyFieldAddress) -> Result<&str, DocumentError> {
        self.editing.body_field_view_text(self.current_document(version)?, address)
    }

    pub(crate) fn replace_body_field_value(
        &mut self, version: DocumentVersion, address: BodyFieldAddress, value: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_body_field_value(document, version, address, value)
    }

    pub(crate) fn body_bookmarks(&self, version: DocumentVersion) -> Result<Vec<BodyBookmark>, DocumentError> {
        self.editing.body_bookmarks(self.current_document(version)?)
    }

    pub(crate) fn add_body_bookmark(
        &mut self, version: DocumentVersion, at: TextPosition, name: &str,
    ) -> Result<BodyBookmarkReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.add_body_bookmark(document, version, at, name)
    }

    pub(crate) fn rename_body_bookmark(
        &mut self, version: DocumentVersion, address: BodyBookmarkAddress, name: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.rename_body_bookmark(document, version, address, name)
    }

    pub(crate) fn delete_body_bookmark(
        &mut self, version: DocumentVersion, address: BodyBookmarkAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_body_bookmark(document, version, address)
    }

    pub(crate) fn annotations(&self, version: DocumentVersion) -> Result<crate::annotations::Annotations, DocumentError> {
        Ok(self.editing.annotations(self.current_document(version)?))
    }

    pub(crate) fn page_annotations(&self, version: DocumentVersion, page: u32) -> Result<crate::annotations::PageAnnotations, DocumentError> {
        Ok(self.editing.page_annotations(self.current_document(version)?, page))
    }

    pub(crate) fn form_font(
        &self, version: DocumentVersion, place: &crate::annotations::ControlPlace,
    ) -> Result<Option<crate::annotations::FormFont>, DocumentError> {
        Ok(self.editing.form_font(self.current_document(version)?, place))
    }

    pub(crate) fn edit_annotation(
        &mut self, version: DocumentVersion, edit: &crate::annotations::AnnotationEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_annotation(document, version, edit)
    }

    pub(crate) fn body_memos(&self, version: DocumentVersion) -> Result<Vec<BodyMemo>, DocumentError> {
        self.editing.body_memos(self.current_document(version)?)
    }

    pub(crate) fn update_body_memo(
        &mut self, version: DocumentVersion, address: BodyMemoAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.update_body_memo(document, version, address, text)
    }

    pub(crate) fn delete_body_memo(&mut self, version: DocumentVersion, address: BodyMemoAddress) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_body_memo(document, version, address)
    }

    pub(crate) fn header_footers(&self, version: DocumentVersion, section: usize) -> Result<Vec<HeaderFooterAddress>, DocumentError> {
        self.editing.header_footers(self.current_document(version)?, section)
    }

    pub(crate) fn page_header_footer(
        &self, version: DocumentVersion, page: u32, kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterAddress>, DocumentError> {
        self.editing.page_header_footer(self.current_document(version)?, page, kind)
    }

    pub(crate) fn create_header_footer_in(
        &mut self, version: DocumentVersion, anchor: Paragraph, kind: HeaderFooterKind, pages: HeaderFooterPages,
    ) -> Result<HeaderFooterReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.create_header_footer_in(doc, version, anchor, kind, pages)
    }

    pub(crate) fn create_header_footer_from_template(
        &mut self, version: DocumentVersion, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages,
        template: HeaderFooterTemplate,
    ) -> Result<HeaderFooterReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.create_header_footer_from_template(doc, version, section, kind, pages, template)
    }

    pub(crate) fn create_header_footer(
        &mut self, version: DocumentVersion, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages,
    ) -> Result<HeaderFooterReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.create_header_footer(doc, version, section, kind, pages)
    }

    pub(crate) fn body_object_owners(
        &self, version: DocumentVersion, anchor: Paragraph, story: BodyObjectStory,
    ) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        self.editing.body_object_owners(self.current_document(version)?, anchor, story)
    }

    pub(crate) fn body_object_text(
        &self, version: DocumentVersion, owner: BodyObjectAddress, story: BodyObjectStory, paragraph: usize,
    ) -> Result<&str, DocumentError> {
        self.editing.body_object_text(self.current_document(version)?, owner, story, paragraph)
    }

    #[cfg(windows)]
    pub(crate) fn replace_group_text_line(
        &mut self, version: DocumentVersion, point: (f64, f64), hit: &crate::DirectGroupTextHit,
        original: &str, replacement: &str, preflight: bool,
    ) -> Result<(DocumentVersion, bool), DocumentError> {
        let format = self.bound_file_format(version).map_err(|_| DocumentError::StaleVersion)?;
        let source = self.hold_verified_source(version).map_err(|_| DocumentError::StaleVersion)?;
        if source.metadata().map_err(|_| DocumentError::StaleVersion)?.permissions().readonly() {
            return Err(DocumentError::Unsupported);
        }
        if preflight {
            let bytes = self.editing.encode(self.current_document(version)?, format)?;
            let mut copy = self.engine().open(&bytes).map_err(|_| DocumentError::InvalidDocument)?;
            return self.engine().replace_group_text_line(&mut copy, format, point, hit, original, replacement)
                .map(|changed| (version, changed));
        }
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_group_text_line(doc, format, point, hit, original, replacement)
            .map(|updated| (updated, updated != version))
    }

    #[cfg(windows)]
    pub(crate) fn replace_nested_group_text_line(
        &mut self, version: DocumentVersion, point: (f64, f64), hit: &crate::NestedGroupTextHit,
        original: &str, replacement: &str, preflight: bool,
    ) -> Result<(DocumentVersion, bool), DocumentError> {
        let format = self.bound_file_format(version).map_err(|_| DocumentError::StaleVersion)?;
        let source = self.hold_verified_source(version).map_err(|_| DocumentError::StaleVersion)?;
        if source.metadata().map_err(|_| DocumentError::StaleVersion)?.permissions().readonly() {
            return Err(DocumentError::Unsupported);
        }
        if preflight {
            let bytes = self.editing.encode(self.current_document(version)?, format)?;
            let mut copy = self.engine().open(&bytes).map_err(|_| DocumentError::InvalidDocument)?;
            return crate::contracts::DocumentApprovals::replace_nested_group_text_line(
                self.engine(), &mut copy, format, point, hit, original, replacement,
            ).map(|changed| (version, changed));
        }
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_nested_group_text_line(doc, format, point, hit, original, replacement)
            .map(|updated| (updated, updated != version))
    }

    #[cfg(windows)]
    pub(crate) fn replace_deep_group_text_line(
        &mut self, version: DocumentVersion, point: (f64, f64), hit: &crate::DeepGroupTextHit,
        original: &str, replacement: &str, preflight: bool,
    ) -> Result<(DocumentVersion, bool), DocumentError> {
        let format = self.bound_file_format(version).map_err(|_| DocumentError::StaleVersion)?;
        let source = self.hold_verified_source(version).map_err(|_| DocumentError::StaleVersion)?;
        if source.metadata().map_err(|_| DocumentError::StaleVersion)?.permissions().readonly() {
            return Err(DocumentError::Unsupported);
        }
        if preflight {
            let bytes = self.editing.encode(self.current_document(version)?, format)?;
            let mut copy = self.engine().open(&bytes).map_err(|_| DocumentError::InvalidDocument)?;
            return crate::contracts::DocumentApprovals::replace_deep_group_text_line(
                self.engine(), &mut copy, format, point, hit, original, replacement,
            ).map(|changed| (version, changed));
        }
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_deep_group_text_line(doc, format, point, hit, original, replacement)
            .map(|updated| (updated, updated != version))
    }

    pub(crate) fn replace_body_object_text(
        &mut self, request: ReplaceBodyObjectText<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&request.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_body_object_text(doc, request)
    }

    pub(crate) fn cell_text_box_text(
        &self, version: DocumentVersion, owner: crate::CellTextBoxAddress, paragraph: usize,
    ) -> Result<&str, DocumentError> {
        self.editing.cell_text_box_text(self.current_document(version)?, owner, paragraph)
    }

    pub(crate) fn replace_cell_text_box_text(
        &mut self, version: DocumentVersion, owner: crate::CellTextBoxAddress, paragraph: usize,
        bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_cell_text_box_text(doc, version, owner, paragraph, bytes, replacement)
    }

    pub(crate) fn header_footer_text(&self, version: DocumentVersion, address: HeaderFooterAddress) -> Result<&str, DocumentError> {
        self.editing.header_footer_text(self.current_document(version)?, address)
    }

    pub(crate) fn two_paragraph_header_footer(
        &self, version: DocumentVersion, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, [[u8; 32]; 2])> {
        self.engine().two_paragraph_header_footer(self.current_document(version).ok()?.document(), page, address)
    }

    pub(crate) fn header_footer_form(
        &self, version: DocumentVersion, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, Vec<[u8; 32]>)> {
        self.engine().header_footer_form(self.current_document(version).ok()?.document(), page, address)
    }

    pub(crate) fn header_footer_view(
        &self, version: DocumentVersion, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, Vec<[u8; 32]>)> {
        self.engine().header_footer_view(self.current_document(version).ok()?.document(), page, address)
    }

    #[cfg(windows)]
    pub(crate) fn root_footnote_story_evidence(
        &self, version: DocumentVersion, address: BodyNoteAddress,
    ) -> Option<crate::story_evidence::StoryEvidence> {
        self.engine().root_footnote_story_evidence(self.current_document(version).ok()?.document(), address)
    }

    #[cfg(windows)]
    pub(crate) fn header_footer_story_evidence(
        &self, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Option<crate::story_evidence::StoryEvidence> {
        self.engine().header_footer_story_evidence(self.current_document(version).ok()?.document(), address)
    }

    pub(crate) fn direct_story_form(&self, version: DocumentVersion) -> Result<crate::adapters::form_projection::StoryFormProjection, DocumentError> {
        self.engine().direct_story_form(self.current_document(version)?.document())
    }

    pub(crate) fn prove_inline_png_placement(
        &self, saved: &[u8], format: DocumentFormat, owner: BodyObjectAddress,
        shown_png: &[u8], shown_bounds: [f64; 4], text: &str,
    ) -> Option<crate::contracts::InlinePngPlacementProof> {
        self.engine().prove_inline_png_placement(saved, format, owner, shown_png, shown_bounds, text)
    }

    pub(crate) fn direct_page_header_footer(
        &self, version: DocumentVersion, page: u32, kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterAddress>, DocumentError> {
        self.editing.direct_page_header_footer(self.current_document(version)?, page, kind)
    }

    pub(crate) fn delete_header_footer(
        &mut self, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_header_footer(document, version, address)
    }

    pub(crate) fn header_footer_alignment(
        &self, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Result<crate::ParagraphAlignment, DocumentError> {
        self.editing.header_footer_alignment(self.current_document(version)?, address)
    }

    pub(crate) fn direct_odd_header_style_alignment(
        &self, version: DocumentVersion, address: HeaderFooterAddress, id: u8,
    ) -> Result<(u16, crate::ParagraphAlignment), DocumentError> {
        self.editing.direct_odd_header_style_alignment(self.current_document(version)?, address, id)
    }

    pub(crate) fn set_direct_odd_header_style_alignment(
        &mut self, version: DocumentVersion, address: HeaderFooterAddress, id: u8, shape: u16,
        value: crate::ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_direct_odd_header_style_alignment(document, version, address, id, shape, value)
    }

    pub(crate) fn center_header_footer(
        &mut self, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.center_header_footer(document, version, address)
    }

    pub(crate) fn header_footer_bold(
        &self, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Result<bool, DocumentError> {
        self.editing.header_footer_bold(self.current_document(version)?, address)
    }

    pub(crate) fn bold_header_footer(
        &mut self, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.bold_header_footer(document, version, address)
    }

    pub(crate) fn replace_header_footer_text(&mut self, request: ReplaceHeaderFooterText<'_>) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&request.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_header_footer_text(doc, request)
    }

    pub(crate) fn replace_header_footer_characters(
        &mut self, version: DocumentVersion, address: HeaderFooterAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_header_footer_characters(doc, version, address, text)
    }

    pub(crate) fn replace_single_line_header_footer_text(&mut self, request: ReplaceHeaderFooterText<'_>) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&request.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_single_line_header_footer_text(doc, request)
    }

    pub(crate) fn replace_header_footer_form_text(
        &mut self, page: u32, paragraph: usize, request: ReplaceHeaderFooterText<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&request.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_header_footer_form_text(doc, page, paragraph, request)
    }

    pub(crate) fn can_delete_table_strip(&self, version: DocumentVersion, cell: CellParagraph, by_row: bool) -> bool {
        self.current_document(version).is_ok_and(|document| self.editing.can_delete_table_strip(document, cell, by_row))
    }

    pub(crate) fn delete_table_strip(
        &mut self, version: DocumentVersion, cell: CellParagraph, by_row: bool,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        self.current_document(version)?;
        let source = self.files.get(&version.document).map(FileBinding::hold_verified_source)
            .transpose().map_err(|_| DocumentError::StaleVersion)?;
        if let Some(source) = &source {
            if source.metadata().map_err(|_| DocumentError::StaleVersion)?.permissions().readonly() {
                return Err(DocumentError::ProtectedDocument);
            }
        }
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_table_strip(doc, version, cell, by_row)
    }

    pub(crate) fn delete_empty_table_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_empty_table_row(doc, version, table, row)
    }

    pub(crate) fn delete_repeated_first_body_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_repeated_first_body_row(doc, version, table, row)
    }

    pub(crate) fn delete_empty_first_title_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_empty_first_title_row(doc, version, table, row)
    }

    pub(crate) fn delete_empty_last_title_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_empty_last_title_row(doc, version, table, row)
    }

    pub(crate) fn delete_empty_table_column(
        &mut self, version: DocumentVersion, table: TableAddress, column: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_empty_table_column(doc, version, table, column)
    }

    pub(crate) fn edit_merged_table_grid(
        &mut self, version: DocumentVersion, table: TableAddress, edit: crate::model::MergedTableEdit,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        self.current_document(version)?;
        // Hold the verified file through the edit, as the plain strip deletion does.
        let source = self.files.get(&version.document).map(FileBinding::hold_verified_source)
            .transpose().map_err(|_| DocumentError::StaleVersion)?;
        if let Some(source) = &source {
            if source.metadata().map_err(|_| DocumentError::StaleVersion)?.permissions().readonly() {
                return Err(DocumentError::ProtectedDocument);
            }
        }
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_merged_table_grid(doc, version, table, edit)
    }

    pub(crate) fn can_join_table_with_next(&self, version: DocumentVersion, front: TableAddress, rear: TableAddress) -> bool {
        self.current_document(version).is_ok_and(|doc| self.editing.can_join_table_with_next(doc, front, rear))
    }

    pub(crate) fn join_table_with_next(
        &mut self, version: DocumentVersion, front: TableAddress, rear: TableAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.join_table_with_next(doc, version, front, rear)
    }

    pub(crate) fn split_table_at_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, TableAddress), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.split_table_at_row(doc, version, table, row)
    }

    pub(crate) fn split_nested_table_at_row(
        &mut self, version: DocumentVersion, holder: crate::CellParagraph, control: usize, row: u16,
    ) -> Result<(DocumentVersion, crate::CellParagraph), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.split_nested_table_at_row(doc, version, holder, control, row)
    }

    pub(crate) fn split_table_in_nested_cell(
        &mut self, version: DocumentVersion, holder: &crate::NestedCellAddress, control: usize, row: u16,
    ) -> Result<(DocumentVersion, crate::NestedCellAddress), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.split_table_in_nested_cell(doc, version, holder, control, row)
    }

    pub(crate) fn insert_table_row(
        &mut self,
        version: DocumentVersion,
        table: TableAddress,
        row: u16,
    ) -> Result<TableRowReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_table_row(doc, version, table, row, false)
    }

    pub(crate) fn insert_simple_table_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<TableRowReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_table_row(doc, version, table, row, true)
    }

    pub(crate) fn insert_repeated_first_body_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<TableRowReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_repeated_first_body_row(doc, version, table, row)
    }

    pub(crate) fn insert_first_repeated_title_row(
        &mut self, version: DocumentVersion, table: TableAddress,
    ) -> Result<TableRowReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_first_repeated_title_row(doc, version, table)
    }

    pub(crate) fn insert_last_repeated_title_row(
        &mut self, version: DocumentVersion, table: TableAddress,
    ) -> Result<TableRowReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_last_repeated_title_row(doc, version, table)
    }

    pub(crate) fn insert_before_last_repeated_title_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<TableRowReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_before_last_repeated_title_row(doc, version, table, row)
    }

    pub(crate) fn insert_simple_table_row_with_recording<P>(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_simple_table_row_with_recording(doc, version, table, row, publish)
    }

    pub(crate) fn insert_table_column_with_recording<P>(
        &mut self, version: DocumentVersion, table: TableAddress, column: u16, side: TableColumnSide,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_table_column_with_recording(doc, version, table, column, side, publish)
    }

    pub(crate) fn delete_empty_table_column_with_recording<P>(
        &mut self, version: DocumentVersion, table: TableAddress, column: u16,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_empty_table_column_with_recording(doc, version, table, column, publish)
    }

    pub(crate) fn delete_empty_table_row_with_recording<P>(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.delete_empty_table_row_with_recording(doc, version, table, row, publish)
    }

    pub(crate) fn preview_table_formulas(
        &self, version: DocumentVersion, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<Vec<String>, DocumentError> {
        self.editing.preview_table_formulas(self.current_document(version)?, request)
    }

    pub(crate) fn insert_table_formula_at(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, formula: &str, value: &str,
        precision: crate::model::TablePrecision, group_thousands: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_table_formula_at(document, version, at, formula, value, precision, group_thousands)
    }

    pub(crate) fn cell_formula(&self, version: DocumentVersion, at: crate::CellParagraph) -> Result<Option<crate::model::CellFormula>, DocumentError> {
        Ok(self.editing.cell_formula(self.current_document(version)?, at))
    }

    pub(crate) fn set_cell_formula(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, formula: &str, format: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_cell_formula(document, version, at, formula, format)
    }

    pub(crate) fn insert_table_in_cell(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, rows: u16, columns: u16,
    ) -> Result<(DocumentVersion, crate::CellParagraph), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_table_in_cell(document, version, at, rows, columns)
    }

    pub(crate) fn fill_table_formulas(
        &mut self, version: DocumentVersion, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.fill_table_formulas(doc, version, request)
    }

    pub(crate) fn preview_table_formula_values(
        &self, version: DocumentVersion, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<Vec<String>, DocumentError> {
        self.editing.preview_table_formula_values(self.current_document(version)?, request)
    }

    pub(crate) fn preview_table_calculation(
        &self, version: DocumentVersion, target: CellParagraph, formula: &str,
        precision: crate::model::TablePrecision, group_thousands: bool,
    ) -> Result<String, DocumentError> {
        self.editing.preview_table_calculation(self.current_document(version)?, target, formula, precision, group_thousands)
    }

    pub(crate) fn preview_table_dates(
        &self, version: DocumentVersion, seed: CellParagraph, through: (u16, u16), step: crate::model::TableDateStep,
    ) -> Result<Vec<String>, DocumentError> {
        self.editing.preview_table_dates(self.current_document(version)?, seed, through, step)
    }

    pub(crate) fn preview_table_dates_two_rows(
        &self, version: DocumentVersion, top_left: CellParagraph, step: TableDateStep,
    ) -> Result<[String; 2], DocumentError> {
        self.editing.preview_table_dates_two_rows(self.current_document(version)?, top_left, step)
    }

    pub(crate) fn preview_table_date_grid(
        &self, version: DocumentVersion, top_left: CellParagraph, bottom_right: (u16, u16), step: TableDateStep,
    ) -> Result<Vec<String>, DocumentError> {
        self.editing.preview_table_date_grid(self.current_document(version)?, top_left, bottom_right, step)
    }

    pub(crate) fn preview_table_integers(
        &self, version: DocumentVersion, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, DocumentError> {
        self.editing.preview_table_integers(self.current_document(version)?, first, through)
    }

    pub(crate) fn preview_table_copies(
        &self, version: DocumentVersion, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, DocumentError> {
        self.editing.preview_table_copies(self.current_document(version)?, first, through)
    }

    pub(crate) fn preview_nested_table_fill(
        &self, version: DocumentVersion, first: &crate::NestedCellAddress, through: (u16, u16),
        fill: crate::model::NestedTableFill,
    ) -> Result<Vec<String>, DocumentError> {
        self.editing.preview_nested_table_fill(self.current_document(version)?, first, through, fill)
    }

    pub(crate) fn fill_table_integers(
        &mut self, version: DocumentVersion, first: CellParagraph, through: (u16, u16),
    ) -> Result<crate::model::TableIntegerFillReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.fill_table_integers(doc, version, first, through)
    }

    pub(crate) fn edit_table_values(
        &mut self, version: DocumentVersion, edit: crate::model::TableValueEdit<'_>,
    ) -> Result<crate::model::TableValueReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_table_values(doc, version, edit)
    }

    pub(crate) fn table_outer_margin(&self, version: DocumentVersion, table: TableAddress) -> Result<[i16; 4], DocumentError> {
        self.editing.table_outer_margin(self.current_document(version)?, table)
    }

    pub(crate) fn set_table_outer_margin(
        &mut self, version: DocumentVersion, table: TableAddress, padding: [i16; 4],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_outer_margin(doc, version, table, padding)
    }

    pub(crate) fn table_default_padding(&self, version: DocumentVersion, table: TableAddress) -> Result<[i16; 4], DocumentError> {
        self.editing.table_default_padding(self.current_document(version)?, table)
    }

    pub(crate) fn set_table_default_padding(
        &mut self, version: DocumentVersion, table: TableAddress, padding: [i16; 4],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_default_padding(doc, version, table, padding)
    }

    pub(crate) fn cell_character_format(&self, version: DocumentVersion, cell: CellParagraph, property: crate::CellCharacterFormat) -> Result<crate::CellCharacterFormat, DocumentError> {
        self.editing.cell_character_format(self.current_document(version)?, cell, property)
    }

    pub(crate) fn set_cell_character_format(
        &mut self, version: DocumentVersion, cell: CellParagraph, value: crate::CellCharacterFormat,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_cell_character_format(document, version, cell, value)
    }

    pub(crate) fn cell_bold(&self, version: DocumentVersion, cell: CellParagraph) -> Result<bool, DocumentError> {
        self.editing.cell_bold(self.current_document(version)?, cell)
    }

    pub(crate) fn set_cell_bold(
        &mut self, version: DocumentVersion, cell: CellParagraph, bold: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_cell_bold(document, version, cell, bold)
    }

    pub(crate) fn set_cell_bold_with_recording<P>(
        &mut self, version: DocumentVersion, cell: CellParagraph, bold: bool, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_cell_bold_with_recording(document, version, cell, bold, publish)
    }

    pub(crate) fn cell_centered(&self, version: DocumentVersion, cell: CellParagraph) -> Result<bool, DocumentError> {
        self.editing.cell_centered(self.current_document(version)?, cell)
    }

    pub(crate) fn center_cell_paragraph(
        &mut self, version: DocumentVersion, cell: CellParagraph,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.center_cell_paragraph(document, version, cell)
    }

    pub(crate) fn cell_fill(&self, version: DocumentVersion, cell: CellParagraph) -> Result<Option<[u8; 3]>, DocumentError> {
        self.editing.cell_fill(self.current_document(version)?, cell)
    }

    pub(crate) fn set_cell_fill(
        &mut self, version: DocumentVersion, cell: CellParagraph, color: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_cell_fill(document, version, cell, color)
    }

    /// Takes every border off a table's cells (label sheets).
    pub(crate) fn make_label_table(&mut self, version: DocumentVersion, table: TableAddress, label: Option<[i32; 11]>) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.make_label_table(document, version, table, label)
    }

    /// 표마당: lines, first-row, first-column and banded-row colours for a whole table.
    pub(crate) fn set_table_look(&mut self, version: DocumentVersion, table: TableAddress, look: [Option<[u8; 3]>; 4]) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_look(document, version, table, look)
    }

    pub(crate) fn table_fill(&self, version: DocumentVersion, table: TableAddress) -> Result<Option<[u8; 3]>, DocumentError> {
        self.editing.table_fill(self.current_document(version)?, table)
    }

    pub(crate) fn table_placement(&self, version: DocumentVersion, table: TableAddress) -> Result<(bool, u8), DocumentError> {
        self.editing.table_placement(self.current_document(version)?, table)
    }

    pub(crate) fn set_table_placement(&mut self, version: DocumentVersion, table: TableAddress, placement: (bool, u8)) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_placement(document, version, table, placement)
    }

    pub(crate) fn flip_table(&mut self, version: DocumentVersion, table: TableAddress, flip: u8) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.flip_table(document, version, table, flip)
    }

    pub(crate) fn table_grid(&self, version: DocumentVersion, path: &crate::view_preferences::CellTablePath) -> Result<crate::table_ops::TableGrid, DocumentError> {
        self.editing.table_grid(self.current_document(version)?, path)
    }

    pub(crate) fn table_sort_rows(
        &self, version: DocumentVersion, path: &crate::view_preferences::CellTablePath, first: (u16, u16), last: (u16, u16),
    ) -> Result<Vec<Vec<String>>, DocumentError> {
        self.editing.table_sort_rows(self.current_document(version)?, path, first, last)
    }

    pub(crate) fn apply_table_op(
        &mut self, version: DocumentVersion, path: &crate::view_preferences::CellTablePath, op: &crate::table_ops::TableOp,
    ) -> Result<(DocumentVersion, crate::table_ops::TableOpOutcome), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.apply_table_op(document, version, path, op)
    }

    pub(crate) fn insert_drawn_table(
        &mut self, version: DocumentVersion, at: Paragraph, offset: (i32, i32), size: (u32, u32),
    ) -> Result<(DocumentVersion, TableAddress), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_drawn_table(document, version, at, offset, size)
    }

    pub(crate) fn move_table_to_edge(&mut self, version: DocumentVersion, table: TableAddress, front: bool) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.move_table_to_edge(document, version, table, front)
    }

    pub(crate) fn table_cell_spacing(&self, version: DocumentVersion, table: TableAddress) -> Result<i16, DocumentError> {
        self.editing.table_cell_spacing(self.current_document(version)?, table)
    }

    pub(crate) fn table_size(&self, version: DocumentVersion, table: TableAddress) -> Result<(PageLength, PageLength), DocumentError> {
        self.editing.table_size(self.current_document(version)?, table)
    }

    pub(crate) fn table_numbering(&self, version: DocumentVersion, table: TableAddress) -> Result<u8, DocumentError> {
        self.editing.table_numbering(self.current_document(version)?, table)
    }

    pub(crate) fn set_table_numbering(&mut self, version: DocumentVersion, table: TableAddress, kind: u8) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_numbering(document, version, table, kind)
    }

    pub(crate) fn table_fill_picture(&self, version: DocumentVersion, table: TableAddress) -> Result<Option<(u8, Vec<u8>)>, DocumentError> {
        self.editing.table_fill_picture(self.current_document(version)?, table)
    }

    pub(crate) fn set_table_fill_picture(
        &mut self, version: DocumentVersion, table: TableAddress, picture: Option<&[u8]>, mode: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_fill_picture(document, version, table, picture, mode)
    }

    pub(crate) fn table_fill_gradient(&self, version: DocumentVersion, table: TableAddress) -> Result<Option<crate::TableGradient>, DocumentError> {
        self.editing.table_fill_gradient(self.current_document(version)?, table)
    }

    pub(crate) fn set_table_fill_gradient(&mut self, version: DocumentVersion, table: TableAddress, gradient: crate::TableGradient) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_fill_gradient(document, version, table, gradient)
    }

    pub(crate) fn table_fill_pattern(&self, version: DocumentVersion, table: TableAddress) -> Result<Option<(u8, [u8; 3])>, DocumentError> {
        self.editing.table_fill_pattern(self.current_document(version)?, table)
    }

    pub(crate) fn set_table_fill_pattern(
        &mut self, version: DocumentVersion, table: TableAddress, color: Option<[u8; 3]>, pattern: Option<(u8, [u8; 3])>,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_fill_pattern(document, version, table, color, pattern)
    }

    pub(crate) fn table_border(&self, version: DocumentVersion, table: TableAddress) -> Result<(u8, u8, [u8; 3]), DocumentError> {
        self.editing.table_border(self.current_document(version)?, table)
    }

    pub(crate) fn set_table_border(&mut self, version: DocumentVersion, table: TableAddress, border: (u8, u8, [u8; 3])) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_border(document, version, table, border)
    }

    pub(crate) fn table_description(&self, version: DocumentVersion, table: TableAddress) -> Result<String, DocumentError> {
        self.editing.table_description(self.current_document(version)?, table)
    }

    pub(crate) fn set_table_description(&mut self, version: DocumentVersion, table: TableAddress, text: &str) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_description(document, version, table, text)
    }

    pub(crate) fn table_position(&self, version: DocumentVersion, table: TableAddress) -> Result<crate::TablePosition, DocumentError> {
        self.editing.table_position(self.current_document(version)?, table)
    }

    pub(crate) fn set_table_position(&mut self, version: DocumentVersion, table: TableAddress, position: crate::TablePosition) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_position(document, version, table, position)
    }

    pub(crate) fn table_protection(&self, version: DocumentVersion, table: TableAddress) -> Result<(bool, bool), DocumentError> {
        self.editing.table_protection(self.current_document(version)?, table)
    }

    pub(crate) fn set_table_protection(&mut self, version: DocumentVersion, table: TableAddress, protection: (bool, bool)) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_protection(document, version, table, protection)
    }

    pub(crate) fn set_table_size(&mut self, version: DocumentVersion, table: TableAddress, size: (PageLength, PageLength)) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_size(document, version, table, size)
    }

    pub(crate) fn set_table_cell_spacing(&mut self, version: DocumentVersion, table: TableAddress, spacing: i16) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_cell_spacing(document, version, table, spacing)
    }

    /// 표/셀 속성's 배경: one plain fill (or none) on every cell of a table.
    pub(crate) fn set_table_fill(&mut self, version: DocumentVersion, table: TableAddress, color: Option<[u8; 3]>) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_fill(document, version, table, color)
    }

    pub(crate) fn cell_vertical_alignment(&self, version: DocumentVersion, cell: CellParagraph) -> Result<crate::CellVerticalAlignment, DocumentError> {
        self.editing.cell_vertical_alignment(self.current_document(version)?, cell)
    }

    pub(crate) fn set_cell_vertical_alignment(
        &mut self, version: DocumentVersion, cell: CellParagraph, alignment: crate::CellVerticalAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_cell_vertical_alignment(document, version, cell, alignment)
    }

    pub(crate) fn set_cell_vertical_alignment_with_recording<P>(
        &mut self, version: DocumentVersion, cell: CellParagraph,
        alignment: crate::CellVerticalAlignment, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_cell_vertical_alignment_with_recording(document, version, cell, alignment, publish)
    }

    pub(crate) fn cell_alignment(&self, version: DocumentVersion, cell: CellParagraph) -> Result<ParagraphAlignment, DocumentError> {
        self.editing.cell_alignment(self.current_document(version)?, cell)
    }

    pub(crate) fn cell_paragraph_geometry(&self, version: DocumentVersion, cell: CellParagraph) -> Result<ParagraphGeometry, DocumentError> {
        self.editing.cell_paragraph_geometry(self.current_document(version)?, cell)
    }

    pub(crate) fn set_cell_paragraph_margins(
        &mut self, version: DocumentVersion, cell: CellParagraph, left: i32, right: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_cell_paragraph_margins(document, version, cell, left, right)
    }

    pub(crate) fn set_cell_paragraph_indent(
        &mut self, version: DocumentVersion, cell: CellParagraph, indent: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_cell_paragraph_indent(document, version, cell, indent)
    }

    pub(crate) fn adjust_adjacent_cell_paragraph_margins(
        &mut self, version: DocumentVersion, cells: [CellParagraph; 2], left_delta: i32, right_delta: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.adjust_adjacent_cell_paragraph_margins(document, version, cells, left_delta, right_delta)
    }

    pub(crate) fn set_cell_alignment(
        &mut self, version: DocumentVersion, cell: CellParagraph, alignment: ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_cell_alignment(document, version, cell, alignment)
    }

    pub(crate) fn table_cell_padding(&self, version: DocumentVersion, cell: CellParagraph) -> Result<crate::CellPadding, DocumentError> {
        self.editing.table_cell_padding(self.current_document(version)?, cell)
    }

    pub(crate) fn align_table_cell_with_recording<P>(
        &mut self, version: DocumentVersion, cell: CellParagraph, alignment: ParagraphAlignment,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.align_table_cell_with_recording(document, version, cell, alignment, publish)
    }

    pub(crate) fn set_table_cell_padding(
        &mut self, version: DocumentVersion, cell: CellParagraph, padding: Option<[i16; 4]>,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_cell_padding(doc, version, cell, padding)
    }

    pub(crate) fn table_cell_size(
        &self, version: DocumentVersion, cell: CellParagraph,
    ) -> Result<(crate::PageLength, crate::PageLength), DocumentError> {
        self.editing.table_cell_size(self.current_document(version)?, cell)
    }

    pub(crate) fn equal_rows_pending(&self, version: DocumentVersion, table: TableAddress, columns: u16, rows: (u16, u16)) -> Result<bool, DocumentError> {
        self.editing.equal_rows_pending(self.current_document(version)?, table, columns, rows)
    }

    pub(crate) fn equalize_rows(&mut self, version: DocumentVersion, table: TableAddress, columns: u16, rows: (u16, u16)) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.equalize_rows(doc, version, table, columns, rows)
    }

    pub(crate) fn equal_columns_pending(&self, version: DocumentVersion, table: TableAddress, rows: u16, columns: (u16, u16)) -> Result<bool, DocumentError> {
        self.editing.equal_columns_pending(self.current_document(version)?, table, rows, columns)
    }

    pub(crate) fn equalize_columns(&mut self, version: DocumentVersion, table: TableAddress, rows: u16, columns: (u16, u16)) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.equalize_columns(doc, version, table, rows, columns)
    }

    pub(crate) fn set_exact_table_row_height(
        &mut self, version: DocumentVersion, cell: CellParagraph, height: PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_exact_table_row_height(doc, version, cell, height)
    }

    pub(crate) fn set_table_cell_size(
        &mut self, version: DocumentVersion, cell: CellParagraph, size: (crate::PageLength, crate::PageLength),
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_cell_size(doc, version, cell, size)
    }

    pub(crate) fn table_pagination(&self, version: DocumentVersion, table: TableAddress) -> Result<crate::TablePagination, DocumentError> {
        self.editing.table_pagination(self.current_document(version)?, table)
    }

    pub(crate) fn set_table_page_break(&mut self, version: DocumentVersion, table: TableAddress, page_break: crate::TablePageBreak) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_page_break(doc, version, table, page_break)
    }

    pub(crate) fn set_table_pagination(&mut self, version: DocumentVersion, table: TableAddress, options: crate::TablePagination) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_pagination(doc, version, table, options)
    }

    pub(crate) fn can_edit_table_span(
        &self, version: DocumentVersion, table: TableAddress, edit: crate::model::TableSpanEdit,
    ) -> bool {
        self.current_document(version).is_ok_and(|document| self.editing.can_edit_table_span(document, table, edit))
    }

    pub(crate) fn edit_table_span(
        &mut self, version: DocumentVersion, table: TableAddress, edit: crate::model::TableSpanEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_table_span(doc, version, table, edit)
    }

    pub(crate) fn subdivide_body_cell(
        &mut self, version: DocumentVersion, cell: CellParagraph, rows: u16, columns: u16,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.subdivide_body_cell(doc, version, cell, rows, columns)
    }

    pub(crate) fn split_table_span_for_preview(
        &mut self, version: DocumentVersion, cell: CellParagraph, page: u32,
        validate: impl FnOnce(PageLayout, u32) -> Result<crate::DocumentPage, DocumentError>,
    ) -> Result<(DocumentVersion, crate::DocumentPage), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.split_table_span_for_preview(document, version, cell, page, validate)
    }

    pub(crate) fn can_edit_nested_table_span(
        &self, version: DocumentVersion, path: &crate::view_preferences::CellTablePath, edit: crate::model::TableSpanEdit,
    ) -> bool {
        self.current_document(version).is_ok_and(|document| self.editing.can_edit_nested_table_span(document, path, edit))
    }

    pub(crate) fn edit_nested_table_span(
        &mut self, version: DocumentVersion, path: &crate::view_preferences::CellTablePath, edit: crate::model::TableSpanEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_nested_table_span(doc, version, path, edit)
    }

    pub(crate) fn insert_table_column(
        &mut self,
        version: DocumentVersion,
        table: TableAddress,
        selected_column: u16,
        side: TableColumnSide,
    ) -> Result<TableColumnReceipt, DocumentError> {
        self.current_document(version)?;
        let source = self.files.get(&version.document).map(FileBinding::hold_verified_source)
            .transpose().map_err(|_| DocumentError::StaleVersion)?;
        if let Some(source) = &source {
            if source.metadata().map_err(|_| DocumentError::StaleVersion)?.permissions().readonly() {
                return Err(DocumentError::ProtectedDocument);
            }
        }
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_table_column(doc, version, table, selected_column, side)
    }

    pub(crate) fn cell_paragraph(&self, version: DocumentVersion, address: CellParagraph) -> Result<&str, DocumentError> {
        self.editing.cell_paragraph(self.current_document(version)?, address)
    }

    #[cfg(windows)]
    pub(crate) fn cell_view_resolver(
        &self, version: DocumentVersion,
    ) -> Result<crate::view_preferences::DocumentCellViewResolver<'_>, DocumentError> {
        let document = self.current_document(version)?.engine_document();
        Ok(crate::view_preferences::DocumentCellViewResolver::new(document))
    }

    pub(crate) fn cell_caret_rect(
        &self,
        version: DocumentVersion,
        at: CellTextPosition,
    ) -> Result<PageCaretRect, DocumentError> {
        self.editing.cell_caret_rect(self.current_document(version)?, at)
    }

    pub(crate) fn hit_test_cell(
        &self,
        version: DocumentVersion,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<CellTextPosition>, DocumentError> {
        self.editing.hit_test_cell(self.current_document(version)?, page_index, x, y)
    }

    pub(crate) fn cell_search_fragments(
        &self, version: DocumentVersion, location: crate::CellSearchLocation<'_>, bytes: Range<usize>,
    ) -> Result<Vec<crate::CellSearchFragment>, DocumentError> {
        self.editing.cell_search_fragments(self.current_document(version)?, location, bytes)
    }

    pub(crate) fn nested_cell_text(
        &self, version: DocumentVersion, address: &crate::NestedCellAddress,
    ) -> Result<&str, DocumentError> {
        self.editing.nested_cell_text(self.current_document(version)?, address)
    }

    pub(crate) fn read_nested_table_caption(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<&str, DocumentError> {
        self.editing.read_nested_table_caption(self.current_document(version)?, page, address)
    }

    pub(crate) fn read_nested_top_caption_for_end_edit(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<&str, DocumentError> {
        self.editing.read_nested_top_caption_for_end_edit(self.current_document(version)?, page, address)
    }

    pub(crate) fn change_nested_top_caption_end(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        if doc.version() != version { return Err(DocumentError::StaleVersion); }
        self.editing.change_nested_top_caption_end(doc, page, address, source, replacement)
    }

    pub(crate) fn change_nested_bottom_caption_end(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        if doc.version() != version { return Err(DocumentError::StaleVersion); }
        self.editing.change_nested_bottom_caption_end(doc, page, address, source, replacement)
    }

    pub(crate) fn change_nested_top_caption_hangul_end(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        if doc.version() != version { return Err(DocumentError::StaleVersion); }
        self.editing.change_nested_top_caption_hangul_end(doc, page, address, source, replacement)
    }

    pub(crate) fn nested_bottom_caption_evidence(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<(DocumentFormat, String, [u8; 32]), DocumentError> {
        self.editing.nested_bottom_caption_evidence(self.current_document(version)?, page, address)
    }

    pub(crate) fn record_nested_bottom_caption_end<P>(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress,
        source: &str, replacement: &str, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.record_nested_bottom_caption_end(doc, version, address, source, replacement, publish)
    }

    pub(crate) fn nested_top_caption_evidence_for_mode(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress, hangul: bool,
    ) -> Result<(DocumentFormat, String, [u8; 32]), DocumentError> {
        self.editing.nested_top_caption_evidence(self.current_document(version)?, page, address, hangul)
    }

    pub(crate) fn record_nested_top_caption_end_for_mode<P>(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress,
        source: &str, replacement: &str, hangul: bool, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.record_nested_top_caption_end_for_mode(doc, version, address, source, replacement, hangul, publish)
    }

    pub(crate) fn read_positioned_nested_caption(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedCaptionDirection,
    ) -> Result<&str, DocumentError> {
        self.editing.read_positioned_nested_caption(self.current_document(version)?, page, address, direction)
    }

    pub(crate) fn replace_positioned_nested_caption(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str, direction: crate::NestedCaptionDirection,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        if doc.version() != version { return Err(DocumentError::StaleVersion); }
        self.editing.replace_positioned_nested_caption(doc, page, address, source, replacement, direction)
    }

    pub(crate) fn inspect_nested_vertical_caption_creation(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption,
    ) -> Result<(), DocumentError> {
        self.editing.inspect_nested_vertical_caption_creation(self.current_document(version)?, page, address, direction)
    }

    pub(crate) fn create_nested_vertical_caption(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.current_document(version)?;
        let file = self.files.get(&version.document).ok_or(DocumentError::StaleVersion)?;
        let source_guard = file.hold_verified_source().map_err(|_| DocumentError::StaleVersion)?;
        if source_guard.metadata().map_err(|_| DocumentError::StaleVersion)?.permissions().readonly() {
            return Err(DocumentError::ProtectedDocument);
        }
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.create_nested_vertical_caption(doc, page, address, direction, text)
    }

    pub(crate) fn inspect_nested_vertical_caption_removal(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption,
    ) -> Result<String, DocumentError> {
        self.editing.inspect_nested_vertical_caption_removal(self.current_document(version)?, page, address, direction)
    }

    pub(crate) fn remove_nested_vertical_caption(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption, source: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.current_document(version)?;
        let file = self.files.get(&version.document).ok_or(DocumentError::StaleVersion)?;
        let source_guard = file.hold_verified_source().map_err(|_| DocumentError::StaleVersion)?;
        if source_guard.metadata().map_err(|_| DocumentError::StaleVersion)?.permissions().readonly() {
            return Err(DocumentError::ProtectedDocument);
        }
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.remove_nested_vertical_caption(doc, page, address, direction, source)
    }

    pub(crate) fn find_nested_cell_text(
        &self, version: DocumentVersion, needle: &str,
    ) -> Result<crate::NestedCellTextMatches, DocumentError> {
        self.editing.find_nested_cell_text(self.current_document(version)?, needle)
    }

    pub(crate) fn delete_cell_word(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress,
        bytes: Option<Range<usize>>, join_next: bool,
    ) -> Result<Option<(DocumentVersion, usize)>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.editing.delete_cell_word(document, address, bytes, join_next)
    }

    pub(crate) fn type_nested_cell_text(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.editing.type_nested_cell_text(document, address, bytes, replacement)
    }

    pub(crate) fn replace_nested_cell_match(
        &mut self, found: crate::NestedCellTextMatch, needle: &str, replacement: &str,
    ) -> Result<crate::CellReplacementReceipt, DocumentError> {
        let doc = self.documents.get_mut(&found.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_nested_cell_match(doc, found, needle, replacement)
    }

    pub(crate) fn replace_all_nested_cell_text(
        &mut self, version: DocumentVersion, needle: &str, replacement: &str,
    ) -> Result<crate::CellReplacementReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_all_nested_cell_text(doc, version, needle, replacement)
    }

    pub(crate) fn find_cell_text(
        &self, version: DocumentVersion, needle: &str,
    ) -> Result<crate::CellTextMatches, DocumentError> {
        self.editing.find_cell_text(self.current_document(version)?, needle)
    }

    pub(crate) fn replace_cell_match(
        &mut self, found: crate::CellTextMatch, needle: &str, replacement: &str,
    ) -> Result<crate::CellReplacementReceipt, DocumentError> {
        let doc = self.documents.get_mut(&found.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_cell_match(doc, found, needle, replacement)
    }

    pub(crate) fn replace_all_cell_text(
        &mut self, version: DocumentVersion, needle: &str, replacement: &str,
    ) -> Result<crate::CellReplacementReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_all_cell_text(doc, version, needle, replacement)
    }

    pub(crate) fn merged_primary_paragraph(&self, version: DocumentVersion, target: CellParagraph) -> Result<&str, DocumentError> {
        self.editing.merged_primary_paragraph(self.current_document(version)?, target)
    }

    pub(crate) fn replace_merged_primary_paragraph(
        &mut self, version: DocumentVersion, target: CellParagraph, original: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_merged_primary_paragraph(document, version, target, original, replacement)
    }

    pub(crate) fn find_merged_primary_field_tail(&self, version: DocumentVersion, target: CellParagraph, selected: &str)
        -> Result<std::ops::Range<usize>, DocumentError> {
        self.editing.find_merged_primary_field_tail(self.current_document(version)?, target, selected)
    }

    pub(crate) fn replace_merged_primary_field_tail(
        &mut self, version: DocumentVersion, range: crate::CellTextRange, original: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_merged_primary_field_tail(document, version, range, original, replacement)
    }

    pub(crate) fn replace_cell_text(&mut self, request: ReplaceCellText<'_>) -> Result<CellEditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&request.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_cell_text(doc, request)
    }

    pub(crate) fn type_cell_text(&mut self, request: ReplaceCellText<'_>) -> Result<CellEditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&request.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.type_cell_text(doc, request)
    }

    pub(crate) fn replace_cell_text_after_marks(&mut self, version: DocumentVersion, range: crate::CellTextRange, replacement: &str) -> Result<CellEditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_cell_text_after_marks(doc, version, range, replacement)
    }

    pub(crate) fn split_cell_paragraph(
        &mut self, version: DocumentVersion, start: CellTextPosition, end: CellTextPosition, after_ruby: bool,
    ) -> Result<CellEditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.split_cell_paragraph(doc, version, start, end, after_ruby)
    }

    pub(crate) fn replace_cell_span(
        &mut self, version: DocumentVersion, start: CellTextPosition, end: CellTextPosition, replacement: &str,
    ) -> Result<CellEditReceipt, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_cell_span(doc, version, start, end, replacement)
    }

    pub(crate) fn replace_cell_text_with_recording<P>(
        &mut self, request: ReplaceCellText<'_>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&request.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_cell_text_with_recording(doc, request, publish)
    }

    pub(crate) fn set_body_character_format(&mut self, request: FormatBodyText) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&request.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_character_format(doc, request)
    }

    pub(crate) fn body_range_has_single_character_shape(&self, version: DocumentVersion, range: TextRange)
        -> Result<bool, DocumentError>
    {
        self.editing.body_range_has_single_character_shape(self.current_document(version)?, range)
    }

    pub(crate) fn body_character_format_at(
        &self,
        version: DocumentVersion,
        at: TextPosition,
    ) -> Result<BodyCharacterFormat, DocumentError> {
        self.editing.body_character_format_at(self.current_document(version)?, at)
    }

    pub(crate) fn body_underline_at(&self, version: DocumentVersion, at: TextPosition) -> Result<BodyUnderline, DocumentError> {
        self.editing.body_underline_at(self.current_document(version)?, at)
    }

    pub(crate) fn set_body_underline(
        &mut self,
        version: DocumentVersion,
        range: TextRange,
        enabled: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_underline(doc, version, range, enabled)
    }

    pub(crate) fn body_strike_at(&self, version: DocumentVersion, at: TextPosition) -> Result<Option<bool>, DocumentError> {
        self.editing.body_strike_at(self.current_document(version)?, at)
    }

    pub(crate) fn set_body_strike(
        &mut self,
        version: DocumentVersion,
        range: TextRange,
        enabled: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_strike(doc, version, range, enabled)
    }

    pub(crate) fn body_text_color_at(&self, version: DocumentVersion, at: TextPosition) -> Result<[u8; 4], DocumentError> {
        self.editing.body_text_color_at(self.current_document(version)?, at)
    }

    pub(crate) fn set_body_text_color(
        &mut self,
        version: DocumentVersion,
        range: TextRange,
        rgb: [u8; 3],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_text_color(doc, version, range, rgb)
    }

    pub(crate) fn body_shade_color_at(&self, version: DocumentVersion, at: TextPosition) -> Result<[u8; 4], DocumentError> {
        self.editing.body_shade_color_at(self.current_document(version)?, at)
    }

    pub(crate) fn set_body_shade_color(
        &mut self,
        version: DocumentVersion,
        range: TextRange,
        rgb: [u8; 3],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_shade_color(doc, version, range, rgb)
    }

    pub(crate) fn body_script_at(&self, version: DocumentVersion, at: TextPosition) -> Result<crate::BodyScript, DocumentError> {
        self.editing.body_script_at(self.current_document(version)?, at)
    }

    pub(crate) fn set_body_script(
        &mut self,
        version: DocumentVersion,
        range: TextRange,
        script: crate::BodyScript,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_script(doc, version, range, script)
    }

    pub(crate) fn set_plain_body_character_shape(
        &mut self,
        version: DocumentVersion,
        range: TextRange,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_plain_body_character_shape(doc, version, range)
    }

    pub(crate) fn body_font_size_at(&self, version: DocumentVersion, at: TextPosition) -> Result<i32, DocumentError> {
        self.editing.body_font_size_at(self.current_document(version)?, at)
    }

    pub(crate) fn set_body_font_size(
        &mut self,
        version: DocumentVersion,
        range: TextRange,
        size: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_font_size(doc, version, range, size)
    }

    pub(crate) fn body_font_ids_at(&self, version: DocumentVersion, at: TextPosition) -> Result<[u16; 7], DocumentError> {
        self.editing.body_font_ids_at(self.current_document(version)?, at)
    }

    pub(crate) fn body_font_range_ids(&self, version: DocumentVersion, range: TextRange) -> Result<([u16; 7], [bool; 7]), DocumentError> {
        self.editing.body_font_range_ids(self.current_document(version)?, range)
    }

    pub(crate) fn is_plain_ttf_font(&self, version: DocumentVersion, language: usize, id: u16) -> Result<bool, DocumentError> {
        self.editing.is_plain_ttf_font(self.current_document(version)?, language, id)
    }

    pub(crate) fn font_declarations(&self, version: DocumentVersion, language: usize) -> Result<Vec<(u16, String)>, DocumentError> {
        self.editing.font_declarations(self.current_document(version)?, language)
    }

    pub(crate) fn add_verified_ttf_to_body_fonts(
        &mut self, version: DocumentVersion, range: TextRange, names: [&str; 7], confirmed_ttf: [bool; 7],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.add_verified_ttf_to_body_fonts(doc, version, range, names, confirmed_ttf)
    }

    pub(crate) fn set_body_font_ids(
        &mut self,
        version: DocumentVersion,
        range: TextRange,
        font_ids: [u16; 7],
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_font_ids(doc, version, range, font_ids)
    }

    pub(crate) fn body_character_metrics_at(&self, version: DocumentVersion, at: TextPosition) -> Result<crate::BodyCharacterMetrics, DocumentError> {
        self.editing.body_character_metrics_at(self.current_document(version)?, at)
    }

    pub(crate) fn set_body_character_metrics(
        &mut self, version: DocumentVersion, range: TextRange, metrics: crate::BodyCharacterMetrics,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_character_metrics(doc, version, range, metrics)
    }

    pub(crate) fn body_character_effects_at(&self, version: DocumentVersion, at: TextPosition) -> Result<crate::BodyCharacterEffects, DocumentError> {
        self.editing.body_character_effects_at(self.current_document(version)?, at)
    }

    pub(crate) fn set_body_character_effects(
        &mut self, version: DocumentVersion, range: TextRange, effects: crate::BodyCharacterEffects,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_character_effects(doc, version, range, effects)
    }

    pub(crate) fn body_character_decoration_at(&self, version: DocumentVersion, at: TextPosition) -> Result<(Option<[u8; 3]>, Option<[u8; 3]>), DocumentError> {
        self.editing.body_character_decoration_at(self.current_document(version)?, at)
    }

    pub(crate) fn set_body_character_decoration(
        &mut self, version: DocumentVersion, range: TextRange, border: Option<[u8; 3]>, fill: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_character_decoration(doc, version, range, border, fill)
    }

    pub(crate) fn body_character_frame_at(&self, version: DocumentVersion, at: TextPosition) -> Result<crate::CharacterFrame, DocumentError> {
        self.editing.body_character_frame_at(self.current_document(version)?, at)
    }

    pub(crate) fn set_body_character_frame(
        &mut self, version: DocumentVersion, range: TextRange, frame: crate::CharacterFrame,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_character_frame(doc, version, range, frame)
    }

    pub(crate) fn encode(&self, version: DocumentVersion, format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        self.check_export(version)?;
        let doc = self.current_document(version)?;
        self.editing.encode(doc, format)
    }

    pub(crate) fn page_after_caret(
        &self, version: DocumentVersion, at: TextPosition, displayed: u32,
    ) -> Result<(Option<BodyCaretRect>, PageLayout), DocumentError> {
        self.engine().page_after_caret(self.current_document(version)?.document(), at, displayed)
    }

    #[cfg(windows)]
    pub(crate) fn group_text_hit(&self, version: DocumentVersion, page: u32, x: f64, y: f64)
        -> Option<crate::GroupTextHit> {
        self.engine().group_text_hit(self.current_document(version).ok()?.document(), page, x, y)
    }

    #[cfg(windows)]
    pub(crate) fn nested_group_text_hit(
        &self, version: DocumentVersion, page: u32, x: f64, y: f64,
    ) -> Option<crate::NestedGroupTextHit> {
        self.engine().nested_group_text_hit(self.current_document(version).ok()?.document(), page, x, y)
    }

    #[cfg(windows)]
    pub(crate) fn direct_group_text_hit(
        &self, version: DocumentVersion, page: u32, x: f64, y: f64,
    ) -> Option<crate::DirectGroupTextHit> {
        self.engine().direct_group_text_hit(self.current_document(version).ok()?.document(), page, x, y)
    }

    #[cfg(windows)]
    pub(crate) fn direct_group_shape_hit(
        &self, version: DocumentVersion, page: u32, x: f64, y: f64,
    ) -> Option<crate::DirectGroupShapeHit> {
        self.engine().direct_group_shape_hit(self.current_document(version).ok()?.document(), page, x, y)
    }

    #[cfg(windows)]
    pub(crate) fn nested_group_text_view(
        &self, version: DocumentVersion, page: u32, x: f64, y: f64,
    ) -> Option<(crate::NestedGroupTextHit, String)> {
        self.engine().nested_group_text_view(self.current_document(version).ok()?.document(), page, x, y)
    }

    #[cfg(windows)]
    pub(crate) fn deep_group_text_view(
        &self, version: DocumentVersion, page: u32, x: f64, y: f64,
    ) -> Option<(crate::DeepGroupTextHit, String)> {
        self.engine().deep_group_text_view(self.current_document(version).ok()?.document(), page, x, y)
    }

    #[cfg(windows)]
    pub(crate) fn direct_group_text_view(
        &self, version: DocumentVersion, page: u32, x: f64, y: f64,
    ) -> Option<(crate::DirectGroupTextHit, String)> {
        self.engine().direct_group_text_view(self.current_document(version).ok()?.document(), page, x, y)
    }

    pub(crate) fn layout(&self, version: DocumentVersion, pages: Range<u32>) -> Result<PageLayout, DocumentError> {
        let doc = self.current_document(version)?;
        self.editing.layout(doc, pages)
    }

    pub(crate) fn section_line_numbers(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<crate::SectionLineNumbers, DocumentError> {
        self.editing.section_line_numbers(self.current_document(version)?, section)
    }

    pub(crate) fn section_page_border_policy(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<crate::SectionPageBorderPolicy, DocumentError> {
        self.editing.section_page_border_policy(self.current_document(version)?, section)
    }

    pub(crate) fn section_default_tab_spacing(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<crate::PageLength, DocumentError> {
        self.editing.section_default_tab_spacing(self.current_document(version)?, section)
    }

    #[cfg(windows)]
    pub(crate) fn page_number_placement(&self, version: DocumentVersion)
        -> Result<Option<crate::PageNumberPlacement>, DocumentError>
    {
        self.editing.page_number_placement(self.current_document(version)?)
    }

    #[cfg(windows)]
    pub(crate) fn check_first_hwpx_page_number(&self, version: DocumentVersion, anchor: Paragraph) -> Result<(), DocumentError> {
        self.editing.check_first_hwpx_page_number(self.current_document(version)?, anchor)
    }

    #[cfg(windows)]
    pub(crate) fn set_page_number_placement(&mut self, version: DocumentVersion, anchor: Paragraph,
        previous: Option<crate::PageNumberPlacement>, position: crate::PageNumberLocation,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_page_number_placement(document, version, anchor, previous, position)
    }

    pub(crate) fn set_section_line_numbers_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, settings: crate::SectionLineNumbers,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_line_numbers_with_recording(doc, version, section, settings, publish)
    }

    pub(crate) fn set_section_line_numbers(
        &mut self, version: DocumentVersion, section: usize, settings: crate::SectionLineNumbers,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_line_numbers(document, version, section, settings)
    }

    pub(crate) fn set_section_page_border_policy(
        &mut self, version: DocumentVersion, section: usize, settings: crate::SectionPageBorderPolicy,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_page_border_policy(document, version, section, settings)
    }

    pub(crate) fn set_section_default_tab_spacing_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, spacing: crate::PageLength,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_default_tab_spacing_with_recording(doc, version, section, spacing, publish)
    }

    pub(crate) fn set_section_default_tab_spacing(
        &mut self, version: DocumentVersion, section: usize, spacing: crate::PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_default_tab_spacing(document, version, section, spacing)
    }

    /// G068: the section tab change of an approved agent edit, recorded only after the page at
    /// `caret` (or the first page) of the changed document passed `validate`.
    pub(crate) fn set_section_default_tab_spacing_for_preview(
        &mut self, version: DocumentVersion, section: usize, spacing: crate::PageLength, caret: TextPosition,
        displayed: u32, validate: impl Fn(PageLayout, u32) -> Result<crate::DocumentPage, DocumentError>,
    ) -> Result<(DocumentVersion, Option<crate::DocumentPage>), DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        // Borrow only the engine field: the document map is mutably borrowed here.
        let engine = self.editing.engine();
        self.editing.set_section_default_tab_spacing_projected(doc, version, section, spacing, |candidate| {
            engine.page_after_caret(candidate, caret, displayed)
                .and_then(|(rect, layout)| validate(layout, rect.map_or(displayed, |rect| rect.page_index)))
                .or_else(|_| validate(engine.layout(candidate, 0..1)?, 0))
        })
    }

    pub(crate) fn project_table_cells(
        &self, version: DocumentVersion, pages: Range<u32>,
    ) -> Result<Vec<crate::model::TableCellPage>, DocumentError> {
        self.editing.project_table_cells(self.current_document(version)?, pages)
    }

    pub(crate) fn section_columns(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<(u8, crate::PageLength), DocumentError> {
        self.editing.section_columns(self.current_document(version)?, section)
    }

    pub(crate) fn set_section_columns_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, count: u8, gap: PageLength,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_columns_with_recording(doc, version, section, count, gap, publish)
    }

    pub(crate) fn outline_scheme(&self, version: DocumentVersion) -> Result<[(String, u8); 7], DocumentError> {
        self.editing.outline_scheme(self.current_document(version)?)
    }

    pub(crate) fn set_outline_scheme(
        &mut self, version: DocumentVersion, levels: &crate::text_format::OutlineScheme<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_outline_scheme(document, version, levels)
    }

    pub(crate) fn section_column_separator(&self, version: DocumentVersion, section: usize) -> Result<Option<(u8, u8, u32)>, DocumentError> {
        self.editing.section_column_separator(self.current_document(version)?, section)
    }

    /// 어느 문서에서나 읽는 쪽 번호: (위치 1–10, 번호 모양 0–5, 줄표 넣기).
    pub(crate) fn section_page_number_anywhere(&self, version: DocumentVersion, section: usize) -> Result<Option<(u8, u8, bool)>, DocumentError> {
        self.editing.section_page_number_anywhere(self.current_document(version)?, section)
    }

    /// 어느 문서에서나 넣는 쪽 번호: (문단, 위치, 번호 모양, 줄표 넣기).
    pub(crate) fn set_section_page_number_anywhere(
        &mut self, version: DocumentVersion, section: usize, number: (usize, u8, u8, bool),
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_page_number_anywhere(document, version, section, number)
    }

    /// 쪽 번호의 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) 과 줄표 넣기.
    pub(crate) fn section_page_number_style(&self, version: DocumentVersion, section: usize) -> Result<Option<(u8, bool)>, DocumentError> {
        self.editing.section_page_number_style(self.current_document(version)?, section)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    pub(crate) fn section_column_direction(&self, version: DocumentVersion, section: usize) -> Result<u8, DocumentError> {
        self.editing.section_column_direction(self.current_document(version)?, section)
    }

    pub(crate) fn set_section_column_separator(
        &mut self, version: DocumentVersion, section: usize, line: Option<(u8, u8, u32)>,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_column_separator(document, version, section, line)
    }

    /// 쪽 번호의 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) 과 줄표 넣기.
    pub(crate) fn set_section_page_number_style(
        &mut self, version: DocumentVersion, section: usize, style: Option<(u8, bool)>,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_page_number_style(document, version, section, style)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    pub(crate) fn set_section_column_direction(
        &mut self, version: DocumentVersion, section: usize, direction: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_column_direction(document, version, section, direction)
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    pub(crate) fn section_column_kind(&self, version: DocumentVersion, section: usize) -> Result<u8, DocumentError> {
        self.editing.section_column_kind(self.current_document(version)?, section)
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    pub(crate) fn set_section_column_kind(
        &mut self, version: DocumentVersion, section: usize, kind: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_column_kind(document, version, section, kind)
    }

    /// 단별 너비: each column's width and the gap after it, in HWPUNIT; the last gap is 0.
    pub(crate) fn section_column_widths(&self, version: DocumentVersion, section: usize) -> Result<Vec<(u32, u32)>, DocumentError> {
        self.editing.section_column_widths(self.current_document(version)?, section)
    }

    /// Gives two or more columns widths of their own (단 너비 동일하게 off).
    pub(crate) fn set_section_column_widths(
        &mut self, version: DocumentVersion, section: usize, columns: &[(u32, u32)],
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_column_widths(document, version, section, columns)
    }

    pub(crate) fn set_section_columns(
        &mut self, version: DocumentVersion, section: usize, count: u8, gap: crate::PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_columns(document, version, section, count, gap)
    }

    pub(crate) fn section_master_line(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<Option<String>, DocumentError> {
        self.editing.section_master_line(self.current_document(version)?, section)
    }

    pub(crate) fn section_master_position(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<crate::PageLength, DocumentError> {
        self.editing.section_master_position(self.current_document(version)?, section)
    }

    pub(crate) fn section_master_line_style(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<crate::contracts::MasterLineStyle, DocumentError> {
        self.editing.section_master_line_style(self.current_document(version)?, section)
    }

    pub(crate) fn record_section_master_line<P>(
        &mut self, version: DocumentVersion, section: usize, text: Option<&str>,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.record_section_master_line(document, version, section, text, publish)
    }

    pub(crate) fn set_section_master_line(
        &mut self, version: DocumentVersion, section: usize, text: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_master_line(document, version, section, text)
    }

    pub(crate) fn set_section_master_position(
        &mut self, version: DocumentVersion, section: usize, position: crate::PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_master_position(document, version, section, position)
    }

    pub(crate) fn set_table_row_break_with_recording<E>(
        &mut self, version: DocumentVersion, table: TableAddress, settings: crate::TablePagination,
        publish: impl FnOnce() -> Result<(), E>,
    ) -> Result<Result<DocumentVersion, E>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_row_break_with_recording(doc, version, table, settings, publish)
    }

    #[cfg(windows)]
    pub(crate) fn final_two_line_paste_with_recording<E>(
        &mut self, version: DocumentVersion, caret: TextPosition, lines: [&str; 2],
        evidence: &crate::adapters::FinalTwoLineEvidence, publish: impl FnOnce() -> Result<(), E>,
    ) -> Result<Result<DocumentVersion, E>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.final_two_line_paste_with_recording(doc, version, caret, lines, evidence, publish)
    }

    #[cfg(windows)]
    pub(crate) fn bound_format(&self, version: DocumentVersion) -> Result<DocumentFormat, DocumentError> {
        self.current_document(version)?;
        self.files.get(&version.document).map(FileBinding::format).ok_or(DocumentError::Unsupported)
    }

    pub(crate) fn set_master_position_with_recording<E>(
        &mut self, version: DocumentVersion, section: usize, position: crate::PageLength,
        publish: impl FnOnce() -> Result<(), E>,
    ) -> Result<Result<DocumentVersion, E>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_master_position_with_recording(document, version, section, position, publish)
    }

    pub(crate) fn set_section_png_background(
        &mut self, version: DocumentVersion, section: usize, bytes: &[u8], sha256: [u8; 32],
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_png_background(document, version, section, bytes, sha256)
    }

    pub(crate) fn section_png_background_sha256(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<Option<[u8; 32]>, DocumentError> {
        self.editing.section_png_background_sha256(self.current_document(version)?, section)
    }

    pub(crate) fn section_solid_background(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<Option<[u8; 3]>, DocumentError> {
        self.editing.section_solid_background(self.current_document(version)?, section)
    }

    pub(crate) fn set_section_solid_background_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, color: Option<[u8; 3]>,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_solid_background_with_recording(doc, version, section, color, publish)
    }

    pub(crate) fn set_section_solid_background(
        &mut self, version: DocumentVersion, section: usize, color: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_solid_background(document, version, section, color)
    }

    pub(crate) fn section_parity_background(
        &self, version: DocumentVersion, section: usize, parity: crate::BackgroundParity,
    ) -> Result<Option<[u8; 3]>, DocumentError> {
        self.editing.section_parity_background(self.current_document(version)?, section, parity)
    }

    pub(crate) fn section_page_gradient(
        &self, version: DocumentVersion, section: usize, parity: Option<crate::BackgroundParity>,
    ) -> Result<Option<crate::PageGradient>, DocumentError> {
        self.editing.section_page_gradient(self.current_document(version)?, section, parity)
    }

    pub(crate) fn set_section_parity_background(
        &mut self, version: DocumentVersion, section: usize, parity: crate::BackgroundParity, color: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_parity_background(document, version, section, parity, color)
    }

    pub(crate) fn set_section_page_gradient(
        &mut self, version: DocumentVersion, section: usize, parity: Option<crate::BackgroundParity>, gradient: crate::PageGradient,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_page_gradient(document, version, section, parity, gradient)
    }

    pub(crate) fn replace_section_page_gradient(
        &mut self, version: DocumentVersion, section: usize, parity: Option<crate::BackgroundParity>, color: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_section_page_gradient(document, version, section, parity, color)
    }

    pub(crate) fn section_page_binding(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<crate::PageBinding, DocumentError> {
        self.editing.section_page_binding(self.current_document(version)?, section)
    }

    pub(crate) fn set_section_range_page_binding(
        &mut self, version: DocumentVersion, sections: std::ops::Range<usize>, binding: crate::PageBinding,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_range_page_binding(doc, version, sections, binding)
    }
    pub(crate) fn section_page_grid(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<(i16, i16), DocumentError> {
        self.editing.section_page_grid(self.current_document(version)?, section)
    }

    pub(crate) fn set_section_range_page_grid(
        &mut self, version: DocumentVersion, sections: std::ops::Range<usize>, grid: (i16, i16),
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_range_page_grid(doc, version, sections, grid)
    }


    pub(crate) fn section_page_setup(
        &self,
        version: DocumentVersion,
        section: usize,
    ) -> Result<SectionPageSetup, DocumentError> {
        self.editing.section_page_setup(self.current_document(version)?, section)
    }

    pub(crate) fn set_section_page_setup(
        &mut self,
        version: DocumentVersion,
        section: usize,
        setup: SectionPageSetup,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_page_setup(doc, version, section, setup)
    }

    pub(crate) fn set_section_page_setup_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, setup: SectionPageSetup,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_page_setup_with_recording(doc, version, section, setup, publish)
    }

    pub(crate) fn set_all_section_page_setup(
        &mut self,
        version: DocumentVersion,
        setup: SectionPageSetup,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_all_section_page_setup(doc, version, setup)
    }

    pub(crate) fn set_section_range_page_setup(
        &mut self,
        version: DocumentVersion,
        sections: Range<usize>, setup: SectionPageSetup,
    ) -> Result<DocumentVersion, DocumentError> {
        let doc = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_range_page_setup(doc, version, sections, setup)
    }

    pub(crate) fn pdf_bytes(&self, version: DocumentVersion, pages: Range<u32>) -> Result<Vec<u8>, DocumentError> {
        self.check_export(version)?;
        self.editing.pdf(self.current_document(version)?, pages)
    }

    pub(crate) fn print_pdf(&self, version: DocumentVersion, pages: Range<u32>, omit: u8) -> Result<Vec<u8>, DocumentError> {
        self.check_print(version)?;
        self.editing.print_pdf(self.current_document(version)?, pages, omit)
    }

    pub(crate) fn printed_page_numbers(&self, version: DocumentVersion) -> Result<Vec<u32>, DocumentError> {
        self.editing.printed_page_numbers(self.current_document(version)?)
    }

    pub(crate) fn preview_pdf_pages(
        &self, version: DocumentVersion, pages: &[u32],
    ) -> Result<Vec<u8>, DocumentError> {
        self.check_print(version)?;
        self.editing.preview_pdf_pages(self.current_document(version)?, pages)
    }

    pub(crate) fn caret_rect(&self, version: DocumentVersion, at: TextPosition) -> Result<BodyCaretRect, DocumentError> {
        self.editing.caret_rect(self.current_document(version)?, at)
    }

    pub(crate) fn hit_test_body(
        &self,
        version: DocumentVersion,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<TextPosition>, DocumentError> {
        self.editing.hit_test_body(self.current_document(version)?, page_index, x, y)
    }

    pub(crate) fn export_new_pdf(
        &self,
        version: DocumentVersion,
        pages: Range<u32>,
        path: PathBuf,
    ) -> Result<PdfReceipt, FileError> {
        let bytes = self.pdf_bytes(version, pages).map_err(FileError::Document)?;
        let path = write_new_pdf(path, &bytes)?;
        Ok(PdfReceipt { version, path })
    }

    #[cfg(windows)]
    pub(crate) fn export_portable_paragraph_pair(
        &self, version: DocumentVersion, style: u8, path: &std::path::Path,
    ) -> Result<(), FileError> {
        self.publish_portable_json(version, path, |document| {
            let bytes = self.engine().export_portable_paragraph_styles(document, &[style], true, self.portable_style_source_format(version))
                .map_err(FileError::Document)?;
            crate::workspaces::read_portable_paragraph_pair(&bytes)
                .map_err(|_| FileError::Document(DocumentError::EngineFailure))?;
            Ok(bytes)
        })
    }

    #[cfg(windows)]
    pub(crate) fn export_portable_paragraph_styles(
        &self, version: DocumentVersion, style: u8, path: &std::path::Path,
    ) -> Result<(), FileError> {
        self.publish_portable_json(version, path, |document| {
            let bytes = self.engine().export_portable_paragraph_styles(document, &[style], false, self.portable_style_source_format(version))
                .map_err(FileError::Document)?;
            crate::workspaces::read_portable_paragraph_styles(&bytes)
                .map_err(|_| FileError::Document(DocumentError::EngineFailure))?;
            Ok(bytes)
        })
    }

    #[cfg(windows)]
    pub(crate) fn export_portable_paragraph_style_roots(
        &self, version: DocumentVersion, roots: &[u8], path: &std::path::Path,
    ) -> Result<(), FileError> {
        self.publish_portable_json(version, path, |document| {
            let bytes = self.engine().export_portable_paragraph_styles(document, roots, false, self.portable_style_source_format(version))
                .map_err(FileError::Document)?;
            crate::workspaces::read_portable_paragraph_styles(&bytes)
                .map_err(|_| FileError::Document(DocumentError::EngineFailure))?;
            Ok(bytes)
        })
    }

    #[cfg(windows)]
    pub(crate) fn export_portable_styles(
        &self, version: DocumentVersion, style: u8, path: &std::path::Path,
    ) -> Result<(), FileError> {
        self.publish_portable_json(version, path, |document| {
            let bytes = self.engine().export_portable_styles(document, style, self.portable_style_source_format(version))
                .map_err(FileError::Document)?;
            crate::workspaces::read_portable_styles(&bytes)
                .map_err(|_| FileError::Document(DocumentError::EngineFailure))?;
            Ok(bytes)
        })
    }

    #[cfg(windows)]
    pub(crate) fn export_paragraph_outline_binding(
        &self, version: DocumentVersion, paragraph: Paragraph, path: &std::path::Path,
    ) -> Result<(), FileError> {
        self.publish_portable_json(version, path, |document| {
            self.engine().export_body_outline_binding(document, paragraph).map_err(FileError::Document)
        })
    }

    #[cfg(windows)]
    fn portable_style_source_format(&self, version: DocumentVersion) -> Option<DocumentFormat> {
        self.files.get(&version.document).map(FileBinding::format)
    }

    #[cfg(windows)]
    fn publish_portable_json(
        &self, version: DocumentVersion, path: &std::path::Path,
        prepare: impl FnOnce(&<RhwpWrap as DocumentEngine>::Document) -> Result<Vec<u8>, FileError>,
    ) -> Result<(), FileError> {
        if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            || !path.file_name().is_some_and(|name| !name.as_encoded_bytes().contains(&b':'))
        {
            return Err(FileError::InvalidTarget);
        }
        self.check_export(version).map_err(FileError::Document)?;
        let document = self.current_document(version).map_err(FileError::Document)?;
        let bytes = prepare(document.engine_document())?;
        let _verified_source = self.files.get(&version.document)
            .map(FileBinding::hold_verified_source).transpose()?;
        crate::native_storage::write_new_output(path, &bytes).map_err(|error| match error.kind() {
            std::io::ErrorKind::AlreadyExists => FileError::TargetExists,
            std::io::ErrorKind::PermissionDenied => FileError::PermissionDenied,
            _ => FileError::WriteFailed,
        })
    }

    pub(crate) fn export_paragraph_style_copy(
        &self, version: DocumentVersion, style: u8, name: &str, path: PathBuf,
    ) -> Result<(SaveReceipt, u8), FileError> {
        self.check_export(version).map_err(FileError::Document)?;
        let source = self.current_document(version).map_err(FileError::Document)?;
        save::save_copy(path, version, Some(DocumentFormat::Hwpx), |_| {
            self.editing.paragraph_style_copy(source, style, name)
        }, || Ok(None))
    }

    #[cfg(windows)]
    pub(crate) fn export_password_protected_copy(
        &self, version: DocumentVersion, path: PathBuf, format: DocumentFormat,
        password: &[u8], confirmation: &[u8],
    ) -> Result<SaveReceipt, crate::PasswordCopyError> {
        use crate::PasswordCopyError;

        if password.is_empty() || password != confirmation {
            return Err(PasswordCopyError::InvalidConfirmation);
        }
        self.check_export(version).map_err(FileError::Document)?;
        let document = self.current_document(version).map_err(FileError::Document)?;
        let source = self.files.get(&version.document).ok_or(FileError::NoFileBinding)?;
        if source.format() != format || crate::file_storage::path_format(&path) != Some(format) {
            return Err(FileError::FormatMismatch.into());
        }
        // The bound original is held from the end of encoding until the copy is published.
        let engine = self.engine();
        save::save_copy(path, version, Some(format), |format| {
            engine.encode_password_protected_copy(document.engine_document(), format, password).map(|bytes| (bytes, ()))
        }, || source.hold_verified_source().map(Some))
            .map(|(receipt, ())| receipt).map_err(Into::into)
    }

    pub(crate) fn export_character_style_copy(
        &self, version: DocumentVersion, style: u8, name: &str, path: PathBuf,
    ) -> Result<(SaveReceipt, u8), FileError> {
        self.check_export(version).map_err(FileError::Document)?;
        let source = self.current_document(version).map_err(FileError::Document)?;
        save::save_copy(path, version, Some(DocumentFormat::Hwpx), |_| {
            self.editing.character_style_copy(source, style, name)
        }, || Ok(None))
    }

    pub(crate) fn save_document(&mut self, version: DocumentVersion) -> Result<SaveReceipt, FileError> {
        self.save_bound_in_order(version, |_, _, _, _| ()).map(|(receipt, ())| receipt)
    }

    #[cfg(windows)]
    pub(crate) fn rename_workspace_binding(
        &mut self, version: DocumentVersion, store: &mut crate::workspaces::WorkspaceStore,
        prepared: crate::workspaces::PreparedDocumentRename,
    ) -> std::io::Result<PathBuf> {
        use std::io::Error;
        self.current_document(version).map_err(|error| Error::other(format!("{error:?}")))?;
        let document = self.documents.get_mut(&version.document).expect("checked document");
        let binding = self.files.get_mut(&version.document).ok_or_else(|| Error::other("파일 연결이 없습니다."))?;
        let profile = store.directory().to_owned();
        if let Some((bound_profile, source)) = &document.edit_policy {
            if source != binding.path() || bound_profile.as_ref().and_then(|path| path.canonicalize().ok()).as_ref() != Some(&profile) {
                return Err(Error::other("기존 문서의 저장 권한 연결을 확인할 수 없습니다."));
            }
        }
        let target = binding.rename_work_document(store, prepared)?;
        document.edit_policy = Some((Some(profile), target.clone()));
        Ok(target)
    }

    #[cfg(windows)]
    pub(crate) fn bound_save_path(&self, version: DocumentVersion) -> Result<&std::path::Path, FileError> {
        self.current_document(version).map_err(FileError::Document)?;
        self.files.get(&version.document).map(FileBinding::path).ok_or(FileError::NoFileBinding)
    }

    #[cfg(windows)]
    pub(crate) fn save_document_with_history<E>(
        &mut self, version: DocumentVersion,
        record: impl FnOnce(&SaveReceipt, &[u8]) -> Result<(), E>,
    ) -> Result<(SaveReceipt, Result<(), E>), FileError> {
        self.save_bound_in_order(version, |receipt, bytes, _, _| record(receipt, bytes))
    }

    #[cfg(windows)]
    pub(crate) fn bound_history_stamp(&self, version: DocumentVersion) -> Result<Option<[u8; 32]>, FileError> {
        self.current_document(version).map_err(FileError::Document)?;
        let file = self.files.get(&version.document).ok_or(FileError::NoFileBinding)?;
        file.verify_source()?;
        Ok(file.history_stamp())
    }

    /// The identity of the bound original, checked against the file before it is returned.
    #[cfg(windows)]
    pub(crate) fn recovery_scope_key(&self, version: DocumentVersion) -> Result<crate::RecoveryScopeKey, FileError> {
        self.current_document(version).map_err(FileError::Document)?;
        let file = self.files.get(&version.document).ok_or(FileError::NoFileBinding)?;
        file.verify_source()?;
        file.recovery_scope_key().map(crate::RecoveryScopeKey).ok_or(FileError::NoFileBinding)
    }

    #[cfg(windows)]
    pub(crate) fn bound_file_format(&self, version: DocumentVersion) -> Result<DocumentFormat, FileError> {
        self.current_document(version).map_err(FileError::Document)?;
        self.files.get(&version.document).map(FileBinding::format).ok_or(FileError::NoFileBinding)
    }

    #[cfg(windows)]
    pub(crate) fn recover_bound_history(
        &self, version: DocumentVersion, store: &mut crate::workspaces::WorkspaceStore,
        registry: &crate::automatic_history::Registry,
    ) -> std::io::Result<()> {
        let Some(file) = self.files.get(&version.document) else { return Ok(()) };
        let (Some(stamp), Some(hash)) = (file.history_stamp(), file.bound_content_hash()) else { return Ok(()) };
        registry.recover_pending(store, stamp, file.format(), hash, || file.verified_history_source(version))
    }

    #[cfg(windows)]
    pub(crate) fn verified_bound_history_bytes(&self, version: DocumentVersion) -> Result<(SaveReceipt, Vec<u8>), FileError> {
        self.current_document(version).map_err(FileError::Document)?;
        self.files.get(&version.document).ok_or(FileError::NoFileBinding)?
            .verified_history_source(version).map_err(|_| FileError::ExternalChange)
    }

    #[cfg(windows)]
    pub(crate) fn save_with_automatic_history<R>(
        &mut self, version: DocumentVersion, new_path: Option<PathBuf>,
        record: impl FnOnce(&SaveReceipt, &[u8], Option<[u8; 32]>, Option<[u8; 32]>) -> R,
    ) -> Result<(SaveReceipt, R), FileError> {
        match new_path {
            Some(path) => self.save_new_in_order(version, path, |receipt, bytes, after| record(receipt, bytes, None, after)),
            None => self.save_bound_in_order(version, record),
        }
    }

    /// Writes an isolated A021 review copy without rebinding the source document.
    #[cfg(windows)]
    pub(crate) fn save_blank_story_review_copy(
        &self, version: DocumentVersion, source: &crate::view_preferences::VerifiedViewSource,
        section: usize, kind: HeaderFooterKind, path: PathBuf,
    ) -> Result<bool, FileError> {
        self.current_document(version).map_err(FileError::Document)?;
        if version.revision != 0 || section != 1 {
            return Ok(false);
        }
        let file = self.files.get(&version.document).ok_or(FileError::NoFileBinding)?;
        if file.format() != DocumentFormat::Hwpx {
            return Ok(false);
        }

        let source_guard = file.hold_verified_source()?;
        if &file.verified_streaming_view_source()? != source {
            return Err(FileError::ExternalChange);
        }
        let (_, original) = file.verified_history_source(version).map_err(|_| FileError::ReadFailed)?;
        // The review copy derives from the saved original, so it is encoded before a target exists:
        // a source outside the writer's contract returns false without touching the target.
        let Some(bytes) = self.engine().encode_blank_story_review_copy(&original, kind).map_err(FileError::Document)?
        else {
            return Ok(false);
        };
        save::save_copy(path, version, Some(DocumentFormat::Hwpx), |_| Ok((bytes, ())), || Ok(Some(source_guard)))?;
        Ok(true)
    }

    pub(crate) fn save_new_file(&mut self, version: DocumentVersion, path: PathBuf) -> Result<SaveReceipt, FileError> {
        self.save_new_in_order(version, path, |_, _, _| ()).map(|(receipt, ())| receipt)
    }

    #[cfg(windows)]
    pub(crate) fn bind_edit_policy(&mut self, version: DocumentVersion, profile: Option<PathBuf>, path: PathBuf) {
        if let Some(document) = self.documents.get_mut(&version.document).filter(|document| document.version() == version) {
            document.edit_policy = Some((profile, path));
        }
    }

    pub(crate) fn close_document(&mut self, version: DocumentVersion) -> Result<(), DocumentError> {
        self.current_document(version)?;
        self.documents.remove(&version.document);
        self.files.remove(&version.document);
        self.security.remove(&version.document);
        Ok(())
    }
}
