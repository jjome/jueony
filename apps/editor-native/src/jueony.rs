use crate::TableDateStep;
use crate::memo_editing::{BodyMemo, BodyMemoAddress};
use crate::note_editing::{BodyNoteCreationReceipt, BodyNoteKind};
use crate::field_editing::{BodyField, BodyFieldAddress};
use crate::bookmark_editing::{BodyBookmark, BodyBookmarkAddress, BodyBookmarkReceipt};
use crate::model::{ParagraphTabs};
use crate::contracts::{DocumentError, DocumentFormat};
use crate::file_storage::{FileError, PdfReceipt, SaveReceipt};
use crate::history::Direction;
use crate::host::Host;
use crate::model::{
    BodyObjectAddress, BodyObjectStory, ReplaceBodyObjectText,
    BodyCaretRect, BodyCharacterFormat, BodyReplacementReceipt, BodyTextMatches, BodyUnderline,
    CellEditReceipt, CellParagraph, CellTextPosition, DocumentSourceLocation, DocumentVersion, EditReceipt,
    FormatBodyText, HeaderFooterAddress, HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate, HeaderFooterReceipt, PageCaretRect,
    PageLayout, PageLength, Paragraph, ParagraphAlignment, ParagraphBreaking, ParagraphGeometry, ParagraphOptions, ParagraphNumbering,
    ReplaceCellText, ReplaceHeaderFooterText, ReplaceText, SectionPageSetup, TableAddress,
    TableColumnReceipt, TableColumnSide, TableCreationReceipt, TableRowReceipt, TextPosition, TextRange,
};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

#[cfg(windows)]
#[path = "user_style_shortcuts.rs"]
pub mod user_style_shortcuts;

#[cfg(windows)]
#[path = "final_two_line_approval.rs"]
pub mod final_two_line_approval;

#[cfg(windows)]
#[path = "workspace_history_restore.rs"]
pub mod workspace_history_restore;

#[path = "jueony_security.rs"]
mod security;
#[path = "jueony_recipe_extension.rs"]
mod recipe_extension;
#[path = "jueony_cell_looks.rs"]
mod cell_looks;
#[path = "jueony_section_tools.rs"]
mod section_tools;
// 변경 내용 추적, 문서 비교 and the versions kept in a document.
#[path = "jueony_tracking.rs"]
mod tracking;
#[path = "jueony_form_fill.rs"]
mod form_fill;
#[path = "jueony_story_screens.rs"]
mod story_screens;
#[path = "jueony_story_edits.rs"]
mod story_edits;
// N012: public API for a named character style's stored link.
#[path = "jueony_character_style_definition.rs"]
mod character_style_definition;
// N013: institution styles before a new document's first save.
#[path = "jueony_gallery_before_save.rs"]
mod gallery_before_save;

pub struct Jueony {
    host: Host,
    identity: Arc<()>,
}

pub fn open() -> Jueony {
    Jueony { host: Host::open(), identity: Arc::new(()) }
}

/// 환경 설정 › 금칙 문자 설정's 사용자 설정: the characters no line may start with and those no
/// line may end with, for layout on this thread from now on; `None` is 기본 값으로 설정.
pub fn set_line_break_forbidden(lists: Option<(&str, &str)>) {
    crate::adapters::set_line_break_forbidden(lists);
}

#[derive(Debug)]
pub struct PageHidePreview {
    owner: Arc<()>,
    version: DocumentVersion,
    page: u32,
    target: crate::adapters::PageHideTarget,
    source: Option<(PathBuf, crate::view_preferences::DocumentContentFingerprint)>,
}

impl PageHidePreview {
    pub fn page(&self) -> u32 { self.page }
    pub fn flags(&self) -> crate::PageHideFlags { self.target.flags() }
    pub fn paragraph(&self) -> Paragraph { self.target.paragraph() }
}

#[derive(Debug)]
pub struct BodyPageRemovalPreview {
    owner: Arc<()>,
    version: DocumentVersion,
    plan: crate::adapters::BodyPageRemovalTarget,
}

impl BodyPageRemovalPreview {
    pub fn page(&self) -> u32 { self.plan.page() }
    pub fn paragraph(&self) -> crate::Paragraph { self.plan.paragraph() }
    pub fn text(&self) -> &str { self.plan.text() }
}

/// Read-only proof of one complete body paragraph and the exact paste destination.
#[derive(Debug)]
pub struct BodyPagePaperPastePreview {
    owner: Arc<()>,
    source_owner: Arc<()>,
    source: DocumentVersion,
    source_page: u32,
    target: DocumentVersion,
    plan: crate::adapters::engine_calls::BodyPagePaperPastePlan,
}

impl BodyPagePaperPastePreview {
    pub fn source(&self) -> (DocumentVersion, u32) { (self.source, self.source_page) }
    pub fn target(&self) -> (DocumentVersion, u32) { (self.target, self.plan.target_page()) }
    pub fn source_text(&self) -> &str { self.plan.source_text() }
    pub fn restores_target_paper(&self) -> bool { self.plan.restores_target_paper() }
}

/// Read-only proof of one complete body paragraph and the exact paste destination.
#[derive(Debug)]
pub struct BodyPageTextCopyPreview {
    owner: Arc<()>,
    source: DocumentVersion,
    source_paragraph: Paragraph,
    page: u32,
    text: String,
    destination: DocumentVersion,
    at: TextPosition,
}

impl BodyPageTextCopyPreview {
    pub fn page(&self) -> u32 { self.page }
    pub fn text(&self) -> &str { &self.text }
    pub fn destination(&self) -> (DocumentVersion, TextPosition) { (self.destination, self.at) }
}

/// Approved insertion of one selected body-page run with basic text weight.
#[derive(Debug)]
pub struct BodyPageWeightCopyPreview {
    page: BodyPageTextCopyPreview,
    target_owner: Arc<()>,
    text: String,
    bold: Vec<Range<usize>>,
}

impl BodyPageWeightCopyPreview {
    pub fn text(&self) -> &str { &self.text }
}

/// Approval for appending one verified source to a specific caret in the same revision.
#[derive(Debug)]
pub struct PngBodyPageAppendPreview {
    owner: Arc<()>,
    version: DocumentVersion,
    at: TextPosition,
    source: crate::adapters::engine_calls::PngBodyPageSource,
}

impl PngBodyPageAppendPreview {
    pub fn text(&self) -> &str { self.source.text() }
    pub fn destination(&self) -> (DocumentVersion, TextPosition) { (self.version, self.at) }
}

/// Read-only approval evidence for one adjacent body section boundary.
#[derive(Debug)]
pub struct SectionMergePreview {
    owner: Arc<()>,
    version: DocumentVersion,
    right: usize,
    before: [u8; 32],
}

/// Read-only approval evidence for a specific body section and caret.
#[derive(Debug)]
pub struct SectionBreakPreview {
    owner: Arc<()>,
    settings: SectionBreakSettings,
    version: DocumentVersion,
    at: TextPosition,
    before: [u8; 32],
}

/// Optional settings applied to the new section by the same approved edit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SectionBreakSettings {
    pub paper: Option<crate::SectionPageSetup>,
    pub border_inclusion: Option<crate::PageBorderInclusion>,
}

impl SectionBreakPreview {
    pub fn settings(&self) -> SectionBreakSettings { self.settings }
}

/// A read-only source and a distinct destination bound to their exact revisions.
#[derive(Debug)]
pub struct PngBodyPageTransferPreview {
    identity: Arc<()>,
    source_identity: Arc<()>,
    source: DocumentVersion,
    page: u32,
    owner: BodyObjectAddress,
    destination: DocumentVersion,
    at: TextPosition,
    evidence: crate::adapters::engine_calls::PngBodyPageTransfer,
}

impl Jueony {
    #[doc(hidden)]
    pub fn a038_hwp_empty_tail(&self, version: DocumentVersion, table: TableAddress) -> bool {
        self.host.a038_hwp_empty_tail(version, table)
    }

    #[doc(hidden)]
    pub fn a036_hwp_empty_tail(&self, version: DocumentVersion, table: TableAddress) -> bool {
        self.host.a036_hwp_empty_tail(version, table)
    }

    #[cfg(windows)]
    /// Returns the bound payload fingerprint and stored size of a direct inline PNG.
    pub fn inline_png_view_stamp(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<Option<(crate::view_preferences::DocumentContentFingerprint, PageLength, PageLength)>, DocumentError> {
        self.host.inline_png_view_stamp(version, owner)
    }
    pub(crate) fn host_identity(&self) -> Arc<()> {
        Arc::clone(&self.identity)
    }

    /// Binds a pending review to this editor instance.
    pub fn review_identity(&self) -> Arc<()> {
        self.host_identity()
    }

    pub fn create_document(&mut self) -> Result<DocumentVersion, DocumentError> {
        self.host.create_document()
    }

    pub fn create_document_with_defaults(
        &mut self, paper: Option<SectionPageSetup>, font_ids: Option<[u16; 7]>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.create_document_with_defaults(paper, font_ids)
    }

    /// Like [`Self::create_document_with_defaults`], with 환경 설정's 제본 (none keeps 한쪽).
    pub fn create_document_with_page_defaults(
        &mut self, paper: Option<SectionPageSetup>, font_ids: Option<[u16; 7]>, binding: Option<crate::PageBinding>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.create_document_with_page_defaults(paper, font_ids, binding)
    }

    /// 새 문서: [`Self::create_document_with_page_defaults`] kept compatible with `program`, the
    /// 호환 문서 that "현재 설정 값을 새 문서에 적용" chose; part of the blank document, not an edit.
    pub fn create_new_document(
        &mut self, paper: Option<SectionPageSetup>, font_ids: Option<[u16; 7]>, binding: Option<crate::PageBinding>,
        program: crate::CompatibleProgram,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.create_new_document(paper, font_ids, binding, program)
    }

    /// Load an unbound, read-only snapshot.
    #[cfg(windows)]
    pub fn open_read_only_document(&mut self, bytes: &[u8]) -> Result<DocumentVersion, DocumentError> {
        self.host.open_read_only_document(bytes)
    }

    #[cfg(windows)]
    pub fn document_content_read_only(&self, version: DocumentVersion) -> Result<bool, DocumentError> {
        self.host.document_content_read_only(version)
    }

    pub fn open_document(&mut self, bytes: &[u8]) -> Result<DocumentVersion, DocumentError> {
        self.host.open_document(bytes)
    }

    pub fn open_file(&mut self, path: PathBuf) -> Result<DocumentVersion, FileError> {
        self.host.open_file(path)
    }

    /// Prepares an ordinary document or preserves the exact file for password input.
    #[cfg(windows)]
    pub fn prepare_file_open(&self, path: PathBuf) -> Result<crate::PreparedFileOpen, FileError> {
        self.host.prepare_file_open(path)
    }

    /// Registers the already-parsed plain document after confirming the file still matches.
    #[cfg(windows)]
    pub fn attach_prepared_file(&mut self, prepared: crate::PreparedPlainFile) -> Result<DocumentVersion, FileError> {
        self.host.attach_prepared_file(prepared)
    }

    /// Opens an authenticated protected file in a separate, metadata-only session.
    #[cfg(windows)]
    pub fn open_protected_file(
        &self, path: PathBuf, password: &[u8],
    ) -> Result<crate::ProtectedFileReadSession, FileError> {
        crate::ProtectedFileReadSession::open(path, password)
    }

    #[cfg(windows)]
    pub fn view_source(&self, version: DocumentVersion) -> Result<(PathBuf, crate::view_preferences::DocumentContentFingerprint), FileError> {
        self.host.view_source(version)
    }

    /// Holds a read handle to the verified source of the current document version.
    #[cfg(windows)]
    pub fn hold_verified_source(&self, version: DocumentVersion) -> Result<std::fs::File, FileError> {
        self.host.hold_verified_source(version)
    }

    /// Returns a fresh proof for a bound, unchanged Windows file entry.
    #[cfg(windows)]
    pub fn verified_view_source(
        &self, version: DocumentVersion,
    ) -> Result<crate::view_preferences::VerifiedViewSource, FileError> {
        self.host.verified_view_source(version)
    }

    /// Verifies the saved file entry and content without materializing its bytes.
    #[cfg(windows)]
    pub fn verified_streaming_view_source(
        &self, version: DocumentVersion,
    ) -> Result<crate::view_preferences::VerifiedViewSource, FileError> {
        self.host.verified_streaming_view_source(version)
    }

    pub fn paragraph(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<&str, DocumentError> {
        self.host.paragraph(version, paragraph)
    }

    pub fn body_span_plain_text(
        &self, version: DocumentVersion, start: TextPosition, end: TextPosition,
    ) -> Result<String, DocumentError> {
        self.host.body_span_plain_text(version, start, end)
    }

    /// Exact Unicode text for an editable ordinary body paragraph span.
    pub fn body_span_cut_text(
        &self, version: DocumentVersion, start: TextPosition, end: TextPosition,
    ) -> Result<String, DocumentError> {
        self.host.body_span_clipboard_text(version, start, end, true)
    }

    pub fn single_section_body_edge(&self, version: DocumentVersion, end: bool) -> Option<TextPosition> {
        self.host.single_section_body_edge(version, end)
    }

    pub fn body_document_edge(&self, version: DocumentVersion, end: bool) -> Option<TextPosition> {
        self.host.body_document_edge(version, end)
    }

    pub fn read_body_section_projection(
        &self, version: DocumentVersion, page: u32, start: TextPosition, end: TextPosition,
    ) -> Result<(String, Vec<crate::CellSearchFragment>), DocumentError> {
        self.host.read_body_section_projection(version, page, start, end)
    }

    pub fn paragraph_tabs(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<ParagraphTabs, DocumentError> {
        self.host.paragraph_tabs(version, paragraph)
    }

    pub fn set_paragraph_tabs(
        &mut self, version: DocumentVersion, paragraph: Paragraph, tabs: ParagraphTabs,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_tabs(version, paragraph, tabs)
    }

    pub fn paragraph_style(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<u8, DocumentError> {
        self.host.paragraph_style(version, paragraph)
    }

    /// The stored shapes of one paragraph style, for the 스타일 dialog.
    pub fn paragraph_style_details(
        &self, version: DocumentVersion, id: u8,
    ) -> Result<crate::ParagraphStyleDetails, DocumentError> {
        self.host.paragraph_style_details(version, id)
    }

    #[cfg(windows)]
    pub fn stored_paragraph_style_basics(
        &self, version: DocumentVersion, paragraph: Paragraph,
    ) -> Result<crate::ParagraphStyleBasics, DocumentError> {
        self.host.stored_paragraph_style_basics(version, paragraph)
    }

    #[cfg(windows)]
    pub fn match_paragraph_style_basics(
        &self, version: DocumentVersion, expected: &crate::ParagraphStyleBasics, fonts: [&str; 7],
    ) -> Result<(), DocumentError> {
        self.host.match_paragraph_style_basics(version, expected, fonts)
    }

    /// Lists stored paragraph-style IDs and display names for this revision.
    pub fn next_paragraph_style(&self, version: DocumentVersion, style: u8) -> Result<Option<u8>, DocumentError> {
        self.host.next_paragraph_style(version, style)
    }

    pub fn set_next_paragraph_style(
        &mut self, version: DocumentVersion, style: u8, next: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_next_paragraph_style(version, style, next)
    }

    pub fn paragraph_style_declarations(&self, version: DocumentVersion) -> Result<Vec<(u8, String)>, DocumentError> {
        self.host.paragraph_style_declarations(version)
    }

    /// Changes the local name of an existing paragraph style while keeping its declaration ID.
    pub fn delete_unused_character_style(
        &mut self, version: DocumentVersion, id: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_unused_character_style(version, id)
    }

    pub fn delete_unused_paragraph_style(
        &mut self, version: DocumentVersion, id: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_unused_paragraph_style(version, id)
    }

    pub fn move_paragraph_style(
        &mut self, version: DocumentVersion, from: u8, to: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.move_paragraph_style(version, from, to)
    }

    pub fn nested_leaf_style_alignment(
        &self, version: DocumentVersion, address: &crate::NestedCellAddress, id: u8,
    ) -> Result<(u16, crate::ParagraphAlignment), DocumentError> {
        self.host.nested_leaf_style_alignment(version, address, id)
    }

    pub fn set_nested_leaf_style_alignment(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, id: u8, shape: u16,
        value: crate::ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_nested_leaf_style_alignment(version, address, id, shape, value)
    }

    pub fn plain_body_style_alignment(
        &self, version: DocumentVersion, id: u8,
    ) -> Result<(u16, crate::ParagraphAlignment), DocumentError> {
        self.host.plain_body_style_alignment(version, id)
    }

    pub fn set_plain_body_style_alignment(
        &mut self, version: DocumentVersion, id: u8, shape: u16, alignment: crate::ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_plain_body_style_alignment(version, id, shape, alignment)
    }

    pub fn rename_character_style(
        &mut self, version: DocumentVersion, id: u8, name: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.rename_character_style(version, id, name)
    }

    pub fn rename_paragraph_style(
        &mut self, version: DocumentVersion, id: u8, name: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.rename_paragraph_style(version, id, name)
    }

    #[cfg(windows)]
    pub fn paragraph_style_owners(
        &self, version: DocumentVersion, id: u8,
    ) -> Result<crate::ParagraphStyleOwners, DocumentError> {
        self.host.paragraph_style_owners(version, id)
    }

    /// Lists available document-local character styles by declaration ID.
    pub fn character_style_declarations(&self, version: DocumentVersion) -> Result<Vec<(u8, String)>, DocumentError> {
        self.host.character_style_declarations(version)
    }

    /// Copies the declared character shape to the selection without changing any style definitions.
    pub fn apply_character_style(
        &mut self, version: DocumentVersion, selection: crate::CharacterStyleSelection, style: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.apply_character_style(version, selection, style)
    }

    /// Reads the saved paragraph and character shape IDs at this document version.
    #[cfg(windows)]
    pub fn paragraph_style_shape_ids(&self, version: DocumentVersion, style: u8) -> Result<(u16, u16), DocumentError> {
        self.host.paragraph_style_shape_ids(version, style)
    }

    /// Adds one paragraph style reusing the source definition's stored shapes.
    /// Returns the revision and new document-local style ID.
    pub fn create_body_character_style(
        &mut self, version: DocumentVersion, range: crate::TextRange, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        self.host.create_body_character_style(version, range, name)
    }

    pub fn create_paragraph_style(
        &mut self, version: DocumentVersion, source: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        self.host.create_paragraph_style(version, source, name)
    }

    /// Applies an existing paragraph style to one body paragraph.
    /// Reapplying its current style leaves the version unchanged.
    /// Import a paragraph style using matching resources already in the target document.
    #[cfg(windows)]
    pub fn import_portable_paragraph_pair(
        &mut self, version: DocumentVersion, source: &std::path::Path,
    ) -> Result<(DocumentVersion, [u8; 2]), DocumentError> {
        self.host.import_portable_paragraph_pair(version, source)
    }

    /// Appends the portable v1 paragraph styles and their next links in one edit.
    #[cfg(windows)]
    pub fn import_portable_paragraph_styles(
        &mut self, version: DocumentVersion, source: &std::path::Path,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        self.host.import_portable_styles(version, source, crate::workspaces::PortableStyleScope::Paragraphs)
    }

    #[cfg(windows)]
    pub fn import_portable_styles(
        &mut self, version: DocumentVersion, source: &std::path::Path,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        self.host.import_portable_styles(version, source, crate::workspaces::PortableStyleScope::AllSupported)
    }

    #[cfg(windows)]
    pub fn import_reviewed_portable_styles(
        &mut self, version: DocumentVersion, source: &std::path::Path,
        review: &crate::workspaces::PortableStyleImportReview,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        self.host.import_reviewed_portable_styles(version, source, review)
    }

    /// Adds the sole self-linked paragraph style from a reviewed institution profile.
    #[cfg(windows)]
    pub fn import_reviewed_gallery_paragraph(
        &mut self, version: DocumentVersion, store: &mut crate::workspaces::WorkspaceStore,
        review: &crate::workspaces::StyleGalleryPreview, source: &std::path::Path,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        if review.entries.iter().flat_map(|entry| &entry.styles).any(|style| style.style_type != 0) {
            return Err(DocumentError::Unsupported);
        }
        self.import_reviewed_gallery_styles(version, store, review, source)
    }

    #[cfg(windows)]
    pub fn import_reviewed_gallery_styles(
        &mut self, version: DocumentVersion, store: &mut crate::workspaces::WorkspaceStore,
        review: &crate::workspaces::StyleGalleryPreview, source: &std::path::Path,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        self.host.import_reviewed_gallery_styles(version, store, review, source)
    }

    pub fn import_paragraph_style(
        &mut self, version: DocumentVersion, source_bytes: &[u8], style: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        self.host.import_paragraph_style(version, source_bytes, style, name)
    }

    pub fn import_character_style(
        &mut self, version: DocumentVersion, source_bytes: &[u8], style: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        self.host.import_character_style(version, source_bytes, style, name)
    }

    pub fn set_paragraph_style(
        &mut self, version: DocumentVersion, paragraph: Paragraph, style_id: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_style(version, paragraph, style_id)
    }

    pub(crate) fn set_paragraph_style_with_recording<P>(
        &mut self, version: DocumentVersion, paragraph: Paragraph, style: u8,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_paragraph_style_with_recording(version, paragraph, style, publish)
    }

    pub fn paragraph_alignment(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<ParagraphAlignment, DocumentError> {
        self.host.paragraph_alignment(version, paragraph)
    }

    /// Updates one general body paragraph. Equal alignment leaves the version unchanged.
    pub fn set_paragraph_alignment(
        &mut self, version: DocumentVersion, paragraph: Paragraph, alignment: ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_alignment(version, paragraph, alignment)
    }

    pub fn body_percent_line_spacing(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<i32, DocumentError> {
        self.host.body_percent_line_spacing(version, paragraph)
    }

    /// Updates editable percentage line spacing in one history entry.
    pub fn set_body_percent_line_spacing(
        &mut self, version: DocumentVersion, paragraph: Paragraph, percent: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_body_percent_line_spacing(version, paragraph, percent)
    }

    pub fn paragraph_geometry(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<ParagraphGeometry, DocumentError> {
        self.host.paragraph_geometry(version, paragraph)
    }

    /// Updates one general body paragraph. Equal geometry leaves the version unchanged.
    pub fn set_paragraph_geometry(
        &mut self, version: DocumentVersion, paragraph: Paragraph, geometry: ParagraphGeometry,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_geometry(version, paragraph, geometry)
    }

    pub fn paragraph_breaking(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<ParagraphBreaking, DocumentError> {
        self.host.paragraph_breaking(version, paragraph)
    }

    /// Changes one body paragraph's 줄 나눔 기준. Equal settings leave the version unchanged.
    pub fn set_paragraph_breaking(
        &mut self, version: DocumentVersion, paragraph: Paragraph, breaking: ParagraphBreaking,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_breaking(version, paragraph, breaking)
    }

    /// Whether one body paragraph is written from right to left.
    pub fn paragraph_rtl(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<bool, DocumentError> {
        self.host.paragraph_rtl(version, paragraph)
    }

    /// Makes one body paragraph run from right to left, or takes that away. An equal setting leaves the
    /// version unchanged.
    pub fn set_paragraph_rtl(
        &mut self, version: DocumentVersion, paragraph: Paragraph, rtl: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_rtl(version, paragraph, rtl)
    }

    pub fn paragraph_options(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<ParagraphOptions, DocumentError> {
        self.host.paragraph_options(version, paragraph)
    }

    /// Changes one body paragraph's 문단 모양 확장 settings. Equal settings leave the version unchanged.
    pub fn set_paragraph_options(
        &mut self, version: DocumentVersion, paragraph: Paragraph, options: ParagraphOptions,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_options(version, paragraph, options)
    }

    pub fn set_adjacent_paragraph_geometries(
        &mut self, version: DocumentVersion, first: Paragraph, geometries: [ParagraphGeometry; 2],
    ) -> Result<DocumentVersion, DocumentError> {
        self.set_contiguous_paragraph_geometries(version, first, &geometries)
    }

    /// Sets the geometry of consecutive body paragraphs in one section as a single edit.
    /// The slice must contain at least two entries starting at the given paragraph.
    pub fn set_contiguous_paragraph_geometries(
        &mut self, version: DocumentVersion, first: Paragraph, geometries: &[ParagraphGeometry],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_contiguous_paragraph_geometries(version, first, geometries)
    }

    pub fn new_basic_bullet_characters(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<char>, DocumentError> {
        self.host.new_basic_bullet_characters(version, paragraph)
    }

    /// Adds one basic character bullet and applies it in the same history entry.
    pub fn create_basic_bullet(
        &mut self, version: DocumentVersion, paragraph: Paragraph, character: char,
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        self.host.create_basic_bullet(version, paragraph, character)
    }

    pub fn paragraph_solid_border(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Option<[u8; 3]>, DocumentError> {
        self.host.paragraph_solid_border(version, paragraph)
    }

    pub fn set_paragraph_solid_border(
        &mut self, version: DocumentVersion, paragraph: Paragraph, color: [u8; 3],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_solid_border(version, paragraph, color)
    }

    /// 문단 모양's 테두리/배경 of one body paragraph.
    pub fn paragraph_frame(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<crate::ParagraphFrame, DocumentError> {
        self.host.paragraph_frame(version, paragraph)
    }

    /// Gives one body paragraph this 테두리/배경, as one undoable edit.
    pub fn set_paragraph_frame(
        &mut self, version: DocumentVersion, paragraph: Paragraph, frame: crate::ParagraphFrame,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_frame(version, paragraph, frame)
    }

    pub fn paragraph_solid_background(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Option<[u8; 3]>, DocumentError> {
        self.host.paragraph_solid_background(version, paragraph)
    }

    pub fn set_paragraph_solid_background(
        &mut self, version: DocumentVersion, paragraph: Paragraph, color: [u8; 3],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_solid_background(version, paragraph, color)
    }

    /// Removes one general body paragraph's solid background and keeps its border, as one edit.
    /// A paragraph without a background leaves the version unchanged.
    pub fn clear_paragraph_solid_background(
        &mut self, version: DocumentVersion, paragraph: Paragraph,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.clear_paragraph_decoration(version, paragraph, false)
    }

    /// Removes one general body paragraph's border on all four sides and keeps its background,
    /// as one edit. A paragraph without a border leaves the version unchanged.
    pub fn clear_paragraph_solid_border(
        &mut self, version: DocumentVersion, paragraph: Paragraph,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.clear_paragraph_decoration(version, paragraph, true)
    }

    pub fn paragraph_bullet_declarations(&self, version: DocumentVersion) -> Result<Vec<(u16, char)>, DocumentError> {
        self.host.paragraph_bullet_declarations(version)
    }

    /// 문단 번호 정의마다 1–3수준 견본 글자(글머리표 및 문단 번호 창의 문단 번호 칸).
    pub fn paragraph_numbering_previews(&self, version: DocumentVersion) -> Result<Vec<(u16, String)>, DocumentError> {
        self.host.paragraph_numbering_previews(version)
    }

    /// 구역 설정 창(Ctrl+N,G)의 값.
    pub fn section_settings(&self, version: DocumentVersion, section: usize) -> Result<crate::SectionSettings, DocumentError> {
        self.host.section_settings(version, section)
    }

    /// 모든 구역의 프레젠테이션 설정, 구역 순서대로(프레젠테이션 구역이 아니면 `None`).
    pub fn presentation_sections(&self, version: DocumentVersion) -> Result<Vec<Option<crate::Presentation>>, DocumentError> {
        self.host.presentation_sections(version)
    }

    /// 프레젠테이션 배경 그림이나 효과음으로 문서에 포함된 바이트.
    pub fn presentation_asset(&self, version: DocumentVersion, id: u16) -> Result<Option<Vec<u8>>, DocumentError> {
        self.host.presentation_asset(version, id)
    }

    /// 구역 `sections`마다 같은 프레젠테이션 설정을 쓴다(`None`이면 프레젠테이션 구역을 없앤다). 새
    /// 배경 그림이나 효과음은 함께 포함한다. 한 번의 되돌리기 단계이며, 바뀐 것이 없으면 같은 판이다.
    pub fn set_presentation_sections(
        &mut self, version: DocumentVersion, sections: std::ops::Range<usize>, value: Option<crate::Presentation>,
        assets: Vec<crate::PresentationAsset>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_presentation_sections(version, sections, value, assets)
    }

    /// 프레젠테이션 범위: `chosen[i]`인 구역만 프레젠테이션 구역으로 남긴다. 새로 고른 구역은
    /// `added`를 받고, 빠진 구역은 설정을 잃고, 그대로인 구역은 바뀌지 않는다. 한 번의 되돌리기 단계다.
    pub fn set_presentation_range(
        &mut self, version: DocumentVersion, chosen: Vec<bool>, added: crate::Presentation,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_presentation_range(version, chosen, added)
    }

    /// 구역 설정을 쓴다. 바뀐 것이 없으면 같은 판을 돌려준다.
    pub fn set_section_settings(
        &mut self, version: DocumentVersion, section: usize, settings: crate::SectionSettings,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_settings(version, section, settings)
    }

    /// 구역 설정의 적용 범위 '선택된 구역': 구역 `first..=last`에 같은 설정을 쓴다.
    pub fn set_selected_sections_settings(
        &mut self, version: DocumentVersion, first: usize, last: usize, settings: crate::SectionSettings,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_selected_sections_settings(version, first, last, settings)
    }

    /// 글자 방향 of a target, and whether its headers and footers are vertical with it.
    pub fn text_direction(
        &self, version: DocumentVersion, target: &crate::TextDirectionTarget,
    ) -> Result<(crate::TextDirection, bool), DocumentError> {
        self.host.text_direction(version, target)
    }

    /// 글자 방향: writes a section, cells or a text box across or down the page. Returns also the
    /// start of the section made for it, if one was.
    pub fn set_text_direction(
        &mut self, version: DocumentVersion, target: &crate::TextDirectionTarget, direction: crate::TextDirection, vertical_headers: bool,
    ) -> Result<(DocumentVersion, Option<TextPosition>), DocumentError> {
        self.host.set_text_direction(version, target, direction, vertical_headers)
    }

    /// 구역 설정의 적용 범위 '선택된 문자열': 블록 `start..end`만의 구역을 만들어 설정을 쓴다.
    /// 캐럿은 그 구역의 처음이다.
    pub fn set_selected_text_section_settings(
        &mut self, version: DocumentVersion, start: TextPosition, end: TextPosition, settings: crate::SectionSettings,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.set_selected_text_section_settings(version, start, end, settings)
    }

    pub fn paragraph_bullet(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Option<u16>, DocumentError> {
        self.host.paragraph_bullet(version, paragraph)
    }

    pub fn set_paragraph_bullet(
        &mut self, version: DocumentVersion, paragraph: Paragraph, definition: Option<u16>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_bullet(version, paragraph, definition)
    }

    pub fn paragraph_numbering_definition_count(&self, version: DocumentVersion) -> Result<u16, DocumentError> {
        self.host.paragraph_numbering_definition_count(version)
    }

    pub fn basic_numbering_is_supported(
        &self, version: DocumentVersion, paragraph: Paragraph,
    ) -> Result<bool, DocumentError> {
        self.host.basic_numbering_is_supported(version, paragraph)
    }

    pub fn cloneable_basic_numberings(&self, version: DocumentVersion) -> Result<Vec<u16>, DocumentError> {
        self.host.cloneable_basic_numberings(version)
    }

    /// Copies a stored basic numbering to a separate definition and applies it in a single edit.
    pub fn clone_basic_numbering(
        &mut self, version: DocumentVersion, paragraph: Paragraph, source: u16, level: u8,
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        self.host.clone_basic_numbering(version, paragraph, source, level)
    }

    /// Appends a decimal numbering definition and applies it in a single edit.
    pub fn create_basic_numbering(
        &mut self, version: DocumentVersion, paragraph: Paragraph, numbering: crate::BasicNumbering,
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        self.host.create_basic_numbering(version, paragraph, numbering)
    }

    /// 문단 번호, 글머리표 or 개요 for several paragraphs as one edit (one undo step). Nothing
    /// changes when a paragraph refuses it.
    pub fn apply_paragraph_lists(
        &mut self, version: DocumentVersion, edit: &crate::ParagraphListEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.apply_paragraph_lists(version, edit)
    }

    pub fn paragraph_numbering(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Option<ParagraphNumbering>, DocumentError> {
        self.host.paragraph_numbering(version, paragraph)
    }

    pub fn paragraph_outline(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<crate::ParagraphOutline, DocumentError> {
        self.host.paragraph_outline(version, paragraph)
    }

    /// Applies a zero-based level from the stored section outline, or clears the paragraph outline.
    pub fn set_paragraph_outline(
        &mut self, version: DocumentVersion, paragraph: Paragraph, level: Option<u8>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_outline(version, paragraph, level)
    }

    #[cfg(windows)]
    pub fn import_paragraph_outline_binding(
        &mut self, version: DocumentVersion, paragraph: Paragraph, source: &std::path::Path,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.import_paragraph_outline_binding(version, paragraph, source)
    }

    #[cfg(windows)]
    pub fn export_paragraph_outline_binding(
        &self, version: DocumentVersion, paragraph: Paragraph, path: &std::path::Path,
    ) -> Result<(), FileError> {
        self.host.export_paragraph_outline_binding(version, paragraph, path)
    }

    /// Applies an existing numbering definition to one body paragraph.
    /// Reapplying its current numbering leaves the version unchanged.
    pub fn set_paragraph_numbering(
        &mut self, version: DocumentVersion, paragraph: Paragraph, numbering: Option<ParagraphNumbering>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_numbering(version, paragraph, numbering)
    }

    pub(crate) fn comparison_source_table(&self, version: DocumentVersion, max_cells: usize) -> Result<Option<crate::model::ComparisonSourceTable<'_>>, DocumentError> {
        self.host.comparison_source_table(version, max_cells)
    }

    pub(crate) fn comparison_source_sum_table(&self, version: DocumentVersion, max_cells: usize) -> Option<crate::model::ComparisonSumTable<'_>> {
        self.host.comparison_source_sum_table(version, max_cells)
    }

    pub(crate) fn flat_table_form(&self, version: DocumentVersion) -> Result<crate::adapters::form_projection::TableFormProjection, DocumentError> {
        self.host.flat_table_form(version)
    }

    /// Lists readable body and direct table-cell locations at this document revision.
    pub fn source_locations(
        &self,
        version: DocumentVersion,
    ) -> Result<impl Iterator<Item = DocumentSourceLocation> + '_, DocumentError> {
        self.host.source_locations(version)
    }

    #[doc(hidden)]
    pub fn editable_body_addresses_in_section(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<impl Iterator<Item = Paragraph> + '_, DocumentError> {
        self.host.editable_body_addresses_in_section(version, section)
    }

    /// Checks a nonempty, single-paragraph body selection without changing the document.
    pub fn is_editable_body_selection(&self, version: DocumentVersion, range: TextRange) -> bool {
        let TextRange { paragraph, bytes } = range;
        !bytes.is_empty()
            && self.paragraph(version, paragraph).is_ok_and(|text| text.get(bytes).is_some())
            && self.editable_body_addresses_in_section(version, paragraph.section)
                .is_ok_and(|mut addresses| addresses.any(|address| address == paragraph))
    }

    /// Reads the specified location without changing the document or its history.
    pub fn source_text(
        &self,
        version: DocumentVersion,
        location: DocumentSourceLocation,
    ) -> Result<&str, DocumentError> {
        self.host.source_text(version, location)
    }

    /// Returns up to 4,096 case-sensitive, nonoverlapping matches in editable body order.
    pub fn find_body_text(&self, version: DocumentVersion, needle: &str) -> Result<BodyTextMatches, DocumentError> {
        self.host.find_body_text(version, needle)
    }

    /// Replaces all literal editable-body matches in one undoable edit.
    pub fn replace_all_body_text(
        &mut self,
        version: DocumentVersion,
        needle: &str,
        replacement: &str,
    ) -> Result<BodyReplacementReceipt, DocumentError> {
        self.host.replace_all_body_text(version, needle, replacement)
    }

    pub fn replace_text(&mut self, request: ReplaceText<'_>) -> Result<DocumentVersion, DocumentError> {
        self.host.replace(request)
    }

    /// Applies disjoint body replacements anchored to one revision as one undoable edit.
    pub fn replace_text_batch(
        &mut self, version: DocumentVersion, requests: Vec<ReplaceText<'_>>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_batch(version, requests)
    }

    /// Commits a body edit only after the updated document can produce a validated preview page.
    pub fn replace_text_batch_for_preview(
        &mut self, version: DocumentVersion, requests: Vec<ReplaceText<'_>>, caret: TextPosition,
        displayed: u32, validate: impl Fn(PageLayout, u32) -> Result<crate::DocumentPage, DocumentError>,
    ) -> Result<(DocumentVersion, Option<crate::DocumentPage>), DocumentError> {
        self.host.replace_batch_for_preview(version, requests, caret, displayed, validate)
    }

    /// Report whether the current document offers Undo and Redo, in that order.
    #[cfg(windows)]
    #[doc(hidden)]
    pub fn history_availability(&self, version: DocumentVersion) -> (bool, bool) {
        self.host.history_availability(version)
    }

    /// The known body and cell text changes made after `since`, oldest first, so positions
    /// recorded then can follow the text (이전 커서 위치). Changes the editor cannot describe,
    /// such as formatting or objects, are left out.
    pub fn text_changes_since(&self, since: DocumentVersion) -> Vec<crate::TextChange> {
        self.host.text_changes_since(since)
    }

    pub fn undo(&mut self, version: DocumentVersion) -> Result<DocumentVersion, DocumentError> {
        self.host.restore(version, Direction::Undo)
    }

    pub fn redo(&mut self, version: DocumentVersion) -> Result<DocumentVersion, DocumentError> {
        self.host.restore(version, Direction::Redo)
    }

    /// Return the UTF-8 range of the verified visible body line containing the caret.
    #[cfg(windows)]
    #[doc(hidden)]
    pub fn body_line_range(
        &self, version: DocumentVersion, page: u32, at: TextPosition,
    ) -> Option<std::ops::Range<usize>> {
        self.host.body_line_range(version, page, at)
    }

    /// The unrounded width in DIPs from the start of a body paragraph's first line to `at` on
    /// that line, when the line is plain text. Caret rectangles round x to 0.1 DIP.
    #[cfg(windows)]
    #[doc(hidden)]
    pub fn first_line_advance(&self, version: DocumentVersion, page: u32, at: TextPosition) -> Option<f64> {
        self.host.first_line_advance(version, page, at)
    }

    #[cfg(windows)]
    #[doc(hidden)]
    pub fn visible_body_line_end(
        &self, version: DocumentVersion, page: u32, at: TextPosition,
    ) -> Option<(std::ops::Range<usize>, Option<crate::BodyCaretRect>)> {
        self.host.visible_body_line_end(version, page, at)
    }

    #[cfg(windows)]
    #[doc(hidden)]
    pub fn viewport_body_line(
        &self, version: DocumentVersion, page: u32, viewport: [f64; 4], end: bool,
    ) -> Option<(TextPosition, usize, Option<crate::BodyCaretRect>)> {
        self.host.viewport_body_line(version, page, viewport, end)
    }

    /// Return the projected text-run intervals for a same-section body selection.
    pub fn body_span_fragments(
        &self, version: DocumentVersion, page: u32, start: TextPosition, end: TextPosition,
    ) -> Result<Vec<crate::CellSearchFragment>, DocumentError> {
        self.host.body_span_fragments(version, page, start, end)
    }

    /// Replace a contiguous body selection as one edit. Empty text deletes a nonempty selection.
    pub fn paste_body(
        &mut self, version: DocumentVersion, anchor: TextPosition, caret: TextPosition, clipboard: &str,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.paste_body(version, anchor, caret, clipboard)
    }

    /// Check that one editable nested paragraph range can be represented by clipboard HTML.
    pub fn nested_text_cut_bold_runs(
        &self, version: DocumentVersion, address: &crate::NestedCellAddress, bytes: std::ops::Range<usize>,
    ) -> Result<Vec<std::ops::Range<usize>>, DocumentError> {
        self.host.nested_text_cut_bold_runs(version, address, bytes)
    }

    /// Return selection-relative UTF-8 ranges that can be represented as bold in clipboard HTML.
    pub fn text_cut_bold_runs(
        &self, version: DocumentVersion, location: crate::DocumentSourceLocation, bytes: std::ops::Range<usize>,
    ) -> Result<Vec<std::ops::Range<usize>>, DocumentError> {
        self.host.text_cut_bold_runs(version, location, bytes)
    }

    /// Replace one body range with inline text and explicit weight in one history step.
    pub fn paste_inline_body(
        &mut self, version: DocumentVersion, range: TextRange, runs: &[(&str, bool)],
    ) -> Result<EditReceipt, DocumentError> {
        self.host.paste_inline_body(version, range, runs)
    }

    pub fn can_insert_page_break(&self, version: DocumentVersion, at: TextPosition) -> bool {
        self.host.can_insert_page_break(version, at)
    }

    pub fn insert_page_break(&mut self, version: DocumentVersion, at: TextPosition) -> Result<EditReceipt, DocumentError> {
        self.host.insert_page_break(version, at)
    }

    /// 문서 끼워 넣기: another HWP or HWPX file's body, tables and pictures go in at `at`, as one
    /// edit; the caret goes after them.
    pub fn insert_document(&mut self, version: DocumentVersion, at: TextPosition, bytes: &[u8]) -> Result<EditReceipt, DocumentError> {
        self.host.insert_document(version, at, bytes)
    }

    /// A copied piece of the document in every clipboard form, or a sample of 모양 복사.
    pub fn clip_read(&self, version: DocumentVersion, read: crate::clip_model::ClipRead<'_>) -> Result<crate::clip_model::ClipPiece, DocumentError> {
        self.host.clip_read(version, read)
    }

    /// Pastes or deletes a piece, or puts copied shapes on a selection, as one undo step; the new
    /// version and where the caret goes.
    pub fn clip_edit(
        &mut self, version: DocumentVersion, edit: crate::clip_model::ClipEdit<'_>,
    ) -> Result<(DocumentVersion, Option<crate::clip_model::ClipSpot>), DocumentError> {
        self.host.clip_edit(version, edit)
    }

    /// OLE 개체 삽입: an embedded OLE object (its compound-file storage) of `width`×`height` HWP
    /// units at `at`, as one edit.
    pub fn insert_ole_object(&mut self, version: DocumentVersion, at: TextPosition, storage: &[u8], width: u32, height: u32, icon: bool, link: bool) -> Result<EditReceipt, DocumentError> {
        self.host.insert_ole_object(version, at, storage, width, height, icon, link)
    }

    /// 금칙 문자 사용자 설정 (see [`set_line_break_forbidden`]) on lines the document stored: the
    /// paragraphs whose stored lines go against it are laid out again, as one edit. `None` when
    /// none does. A document opened while the rule is set gets this on opening.
    pub fn apply_line_break_rule(&mut self, version: DocumentVersion) -> Result<Option<DocumentVersion>, DocumentError> {
        self.host.apply_line_break_rule(version)
    }

    /// 그림 넣기·바꾸기·연결·용량 줄이기, 동영상 and 그리기마당, as one edit.
    pub fn edit_pictures(&mut self, version: DocumentVersion, edit: &crate::picture_edits::PictureEdit) -> Result<DocumentVersion, DocumentError> {
        self.host.edit_pictures(version, edit)
    }

    /// Every picture in the document, in order.
    pub fn document_pictures(&self, version: DocumentVersion) -> Result<Vec<crate::picture_edits::DocumentPicture>, DocumentError> {
        self.host.document_pictures(version)
    }

    pub fn picture_query(&self, version: DocumentVersion, query: crate::picture_edits::PictureQuery) -> Result<Vec<u8>, DocumentError> {
        self.host.picture_query(version, query)
    }

    /// 연결 그림 새로 고침: reads linked files again; not an edit.
    pub fn refresh_linked_pictures(
        &mut self, version: DocumentVersion, folder: Option<&std::path::Path>, again: bool,
    ) -> Result<(usize, Vec<String>), DocumentError> {
        self.host.refresh_linked_pictures(version, folder, again)
    }

    /// Every OLE object directly in the body, with its storage, size and display.
    pub fn body_ole_objects(&self, version: DocumentVersion) -> Result<Vec<crate::BodyOleObject>, DocumentError> {
        self.host.body_ole_objects(version)
    }

    /// OLE 개체 고치기: the object at `owner` keeps the storage its program saved (with a fresh
    /// picture) at `width`×`height` HWP units, as one edit.
    pub fn replace_ole_object(
        &mut self, version: DocumentVersion, owner: crate::BodyObjectAddress, storage: &[u8], width: u32, height: u32,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_ole_object(version, owner, storage, width, height)
    }

    /// OLE 연결's 원본 변경 and 연결 끊기: another storage, linked or embedded, as one edit.
    #[allow(clippy::too_many_arguments)]
    pub fn relink_ole_object(
        &mut self, version: DocumentVersion, owner: crate::BodyObjectAddress, storage: &[u8], width: u32, height: u32, icon: bool, link: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.relink_ole_object(version, owner, storage, width, height, icon, link)
    }

    /// 개체 속성: the OLE object at `owner` takes `width`×`height` HWP units, as one edit.
    pub fn resize_ole_object(&mut self, version: DocumentVersion, owner: crate::BodyObjectAddress, width: u32, height: u32) -> Result<DocumentVersion, DocumentError> {
        self.host.resize_ole_object(version, owner, width, height)
    }

    /// 개체 속성 (기본, 여백/캡션) of the OLE object at `owner`.
    pub fn ole_object_frame(&self, version: DocumentVersion, owner: crate::BodyObjectAddress) -> Result<crate::OleFrame, DocumentError> {
        self.host.ole_object_frame(version, owner)
    }

    /// Sets the 개체 속성 of the OLE object at `owner`, as one edit.
    pub fn set_ole_object_frame(&mut self, version: DocumentVersion, owner: crate::BodyObjectAddress, frame: &crate::OleFrame) -> Result<DocumentVersion, DocumentError> {
        self.host.set_ole_object_frame(version, owner, frame)
    }

    /// 개체 속성 of the drawing object, picture, group, equation or OLE object at `owner`.
    pub fn object_look(&self, version: DocumentVersion, owner: crate::BodyObjectAddress) -> Result<crate::ObjectLook, DocumentError> {
        self.host.object_look(version, owner)
    }

    /// The picture the shape at `owner` is filled with.
    pub fn object_fill_picture(&self, version: DocumentVersion, owner: crate::BodyObjectAddress) -> Option<Vec<u8>> {
        self.host.object_fill_picture(version, owner)
    }

    /// 이전 글상자 and 다음 글상자 the text box at `owner` is linked to.
    pub fn linked_text_boxes(
        &self, version: DocumentVersion, owner: crate::BodyObjectAddress,
    ) -> Result<(Option<crate::BodyObjectAddress>, Option<crate::BodyObjectAddress>), DocumentError> {
        self.host.linked_text_boxes(version, owner)
    }

    /// Applies one change to body objects (개체 속성, 순서, 맞춤, 글상자) as one edit; the same version
    /// back when nothing changed.
    pub fn change_objects(&mut self, version: DocumentVersion, change: &crate::ObjectChange) -> Result<DocumentVersion, DocumentError> {
        self.host.change_objects(version, change)
    }

    /// 메일 머지 필드 넣기: a mail merge field named `name` showing `{{name}}`, as one edit.
    pub fn insert_mail_merge_field(&mut self, version: DocumentVersion, at: TextPosition, name: &str) -> Result<EditReceipt, DocumentError> {
        self.host.insert_mail_merge_field(version, at, name)
    }

    /// 메일 머지 필드 넣기 in a body table's cell, as one edit; returns the caret after the field.
    pub fn insert_mail_merge_field_in_cell(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, name: &str,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        self.host.insert_mail_merge_field_in_cell(version, at, name)
    }

    /// 필드 입력 (Ctrl+K,E): the field `spec` names, as one edit; `editable` is 양식 모드에서 편집 가능.
    pub fn insert_field_input(
        &mut self, version: DocumentVersion, at: TextPosition, spec: &crate::FieldInputSpec, editable: bool,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.insert_field_input(version, at, spec, editable)
    }

    /// 제목 차례 표시 (Ctrl+K,T; `hide` false) or 차례 숨기기 (Ctrl+K,S; `hide` true) at the start of
    /// `paragraph`, as one edit. The version stays when the paragraph has that mark already.
    pub fn mark_contents(&mut self, version: DocumentVersion, paragraph: Paragraph, hide: bool) -> Result<DocumentVersion, DocumentError> {
        self.host.mark_contents(version, paragraph, hide)
    }

    /// The body paragraphs carrying 제목 차례 표시 (`.1`) or 차례 숨기기 (`.2`), in document order.
    pub fn contents_marks(&self, version: DocumentVersion) -> Result<Vec<(Paragraph, bool, bool)>, DocumentError> {
        self.host.contents_marks(version)
    }

    /// The names of the document's mail merge fields, in order.
    pub fn mail_merge_fields(&self, version: DocumentVersion) -> Result<Vec<String>, DocumentError> {
        self.host.mail_merge_fields(version)
    }

    /// 메일 머지 만들기: the merged document as HWPX bytes, one page run per record.
    pub fn mail_merge(&self, version: DocumentVersion, records: &[Vec<(String, String)>], continue_pages: bool) -> Result<Vec<u8>, DocumentError> {
        self.host.mail_merge(version, records, continue_pages)
    }

    pub fn can_insert_column_break(&self, version: DocumentVersion, at: TextPosition) -> bool {
        self.host.can_insert_column_break(version, at)
    }

    /// Starts the rest of a body paragraph in the next column of a multi-column region.
    pub fn insert_column_break(&mut self, version: DocumentVersion, at: TextPosition) -> Result<EditReceipt, DocumentError> {
        self.host.insert_column_break(version, at)
    }

    /// Equal-width column count and gap (HWPUNIT) of the column region holding a body paragraph.
    pub fn region_columns_at(&self, version: DocumentVersion, at: Paragraph) -> Result<(u8, PageLength), DocumentError> {
        self.host.region_columns_at(version, at)
    }

    /// The column width 표 만들기's 단에 맞춤 fills at a body paragraph (HWPUNIT, before the table's
    /// outer margins): the narrowest column of its columns, or the body width in one column.
    pub fn table_column_width_at(&self, version: DocumentVersion, at: Paragraph) -> Result<PageLength, DocumentError> {
        self.host.table_column_width_at(version, at)
    }

    pub fn can_insert_multi_column_break(&self, version: DocumentVersion, at: TextPosition) -> bool {
        self.host.can_insert_multi_column_break(version, at)
    }

    /// Splits a body paragraph and starts a new equal-width column region with the rest.
    pub fn insert_multi_column_break(
        &mut self, version: DocumentVersion, at: TextPosition, count: u8, gap: PageLength,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.insert_multi_column_break(version, at, count, gap)
    }

    pub fn split_paragraph(&mut self, version: DocumentVersion, at: TextPosition) -> Result<EditReceipt, DocumentError> {
        self.host.split_paragraph(version, at)
    }

    pub fn check_body_format_source(&self, version: DocumentVersion, source: TextPosition) -> Result<(), DocumentError> {
        self.host.check_body_format_source(version, source)
    }

    #[cfg(windows)]
    pub fn check_document_edit_policy(&self, version: DocumentVersion) -> Result<(), DocumentError> {
        self.host.check_document_edit_policy(version)
    }

    pub fn copy_body_format(
        &mut self, version: DocumentVersion, source: TextPosition, start: TextPosition, end: TextPosition,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.copy_body_format(version, source, start, end)
    }

    /// 모양 복사 limited to the 글자 모양 (`characters`), the 문단 모양 (`paragraphs`) or both.
    pub fn copy_body_format_parts(
        &mut self, version: DocumentVersion, source: TextPosition, start: TextPosition, end: TextPosition,
        characters: bool, paragraphs: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.copy_body_format_parts(version, source, start, end, characters, paragraphs)
    }

    /// 복사한 모양 붙이기 on a cell block (F5→Alt+C).
    pub fn copy_body_format_to_cells(
        &mut self, version: DocumentVersion, source: TextPosition, cells: &[CellParagraph], characters: bool, paragraphs: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.copy_body_format_to_cells(version, source, cells, characters, paragraphs)
    }

    /// 캡션 넣기: a caption reading `text` under a body table that has none.
    pub fn create_table_caption(
        &mut self, version: DocumentVersion, table: TableAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.create_table_caption(version, table, text)
    }

    /// 캡션 넣기 on a body table, picture, equation or drawn shape that has none; an empty
    /// `text` takes Hangul's default by the object's 번호 종류.
    pub fn create_object_caption(
        &mut self, version: DocumentVersion, object: BodyObjectAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.create_object_caption(version, object, text)
    }

    pub fn join_paragraphs(&mut self, version: DocumentVersion, first: Paragraph) -> Result<EditReceipt, DocumentError> {
        self.host.join_paragraphs(version, first)
    }

    /// Splits a supported body section at the current UTF-8 position in one
    /// history entry. The receipt's caret is at the start of the new section.
    pub fn insert_section_break(&mut self, version: DocumentVersion, at: TextPosition) -> Result<EditReceipt, DocumentError> {
        self.host.insert_section_break(version, at)
    }

    /// Reviews an interior body caret for a section split without editing the document.
    pub fn preview_section_break(
        &self, version: DocumentVersion, at: TextPosition,
    ) -> Result<SectionBreakPreview, DocumentError> {
        let before = self.host.section_break_fingerprint(version, at)?;
        Ok(SectionBreakPreview { owner: self.host_identity(), settings: SectionBreakSettings::default(), version, at, before })
    }

    /// Validate the proposed settings on a same-format copy before issuing approval.
    pub fn preview_section_break_with_settings(
        &self, version: DocumentVersion, at: TextPosition, format: crate::DocumentFormat,
        settings: SectionBreakSettings,
    ) -> Result<SectionBreakPreview, DocumentError> {
        let mut approval = self.preview_section_break(version, at)?;
        if settings == SectionBreakSettings::default() {
            return Ok(approval);
        }
        let mut copy = open();
        let source = copy.open_document(&self.encode_document(version, format)?)?;
        let edit = copy.host.insert_section_break_with_settings(source, at, settings)?;
        let section = edit.caret.paragraph.section;
        let expected_paper = copy.section_page_setup(edit.version, section)?;
        let expected_border = if settings.border_inclusion.is_some() {
            Some(copy.section_page_border_policy(edit.version, section)?)
        } else {
            None
        };
        let bytes = copy.encode_document(edit.version, format)?;
        let reopened = copy.open_document(&bytes)?;
        if copy.section_page_setup(reopened, section)? != expected_paper
            || expected_border.is_some_and(|expected| copy.section_page_border_policy(reopened, section) != Ok(expected))
        {
            return Err(DocumentError::EngineFailure);
        }
        approval.settings = settings;
        Ok(approval)
    }

    /// Applies a reviewed split only at the still-current body caret.
    pub fn apply_section_break(
        &mut self, approval: SectionBreakPreview, version: DocumentVersion, at: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        if !Arc::ptr_eq(&approval.owner, &self.identity) || approval.version != version || approval.at != at {
            return Err(DocumentError::StaleVersion);
        }
        if self.host.section_break_fingerprint(version, at)? != approval.before {
            return Err(DocumentError::StaleVersion);
        }
        if approval.settings == SectionBreakSettings::default() {
            self.insert_section_break(version, at)
        } else {
            self.host.insert_section_break_with_settings(version, at, approval.settings)
        }
    }

    /// Captures the supported physical page and its current hide flags.
    pub fn preview_page_hide(&self, version: DocumentVersion, page: u32) -> Result<PageHidePreview, DocumentError> {
        let target = self.host.page_hide_target(version, page)?;
        let source = self.page_hide_source(version)?;
        Ok(PageHidePreview { owner: self.host_identity(), version, page, target, source })
    }

    /// Applies one approved page setting as a single history change.
    pub fn set_page_hide_flags(&mut self, version: DocumentVersion, page: u32,
        approved: PageHidePreview, flags: crate::PageHideFlags) -> Result<DocumentVersion, DocumentError> {
        if !Arc::ptr_eq(&approved.owner, &self.identity) || approved.version != version {
            return Err(DocumentError::StaleVersion);
        }
        if approved.page != page {
            return Err(DocumentError::InvalidRange);
        }
        if self.page_hide_source(version)? != approved.source {
            return Err(DocumentError::StaleVersion);
        }
        self.host.set_page_hide_flags(version, page, &approved.target, flags)
    }

    fn page_hide_source(&self, version: DocumentVersion)
        -> Result<Option<(PathBuf, crate::view_preferences::DocumentContentFingerprint)>, DocumentError>
    {
        match self.view_source(version) {
            Ok(source) => Ok(Some(source)),
            Err(FileError::NoFileBinding) => Ok(None),
            Err(_) => Err(DocumentError::StaleVersion),
        }
    }

    /// Verifies one complete interior body page for explicit removal.
    pub fn preview_body_page_removal(&self, version: DocumentVersion, page: u32) -> Result<BodyPageRemovalPreview, DocumentError> {
        Ok(BodyPageRemovalPreview { owner: self.host_identity(), version, plan: self.host.preview_body_page_removal(version, page)? })
    }

    pub fn remove_body_page(&mut self, version: DocumentVersion, page: u32, approved: BodyPageRemovalPreview) -> Result<EditReceipt, DocumentError> {
        if !Arc::ptr_eq(&approved.owner, &self.identity) || approved.version != version {
            return Err(DocumentError::StaleVersion);
        }
        if approved.page() != page {
            return Err(DocumentError::InvalidRange);
        }
        self.host.remove_body_page(version, page, &approved.plan)
    }

    /// Check the complete paragraph owning a page for original-paper capture.
    pub fn body_page_paper_source(&self, version: DocumentVersion, page: u32) -> Result<Paragraph, DocumentError> {
        self.host.body_page_paper_source(version, page)
    }

    /// Review insertion of a complete page with its original paper.
    pub fn preview_body_page_paper_paste(
        &self, source: DocumentVersion, source_page: u32, target: DocumentVersion, target_page: u32,
    ) -> Result<BodyPagePaperPastePreview, DocumentError> {
        self.preview_body_page_paper_paste_from(self, source, source_page, target, target_page)
    }

    /// Review a source page held by another open tab's editing host.
    pub fn preview_body_page_paper_paste_from(
        &self, origin: &Self, source: DocumentVersion, source_page: u32, target: DocumentVersion, target_page: u32,
    ) -> Result<BodyPagePaperPastePreview, DocumentError> {
        if Arc::ptr_eq(&self.identity, &origin.identity) && source.document == target.document {
            return Err(DocumentError::InvalidRange);
        }
        let plan = self.host.preview_body_page_paper_paste(&origin.host, source, source_page, target, target_page)?;
        Ok(BodyPagePaperPastePreview {
            owner: self.host_identity(), source_owner: origin.host_identity(), source, source_page, target, plan,
        })
    }

    /// Consume approval for the exact source and target revisions.
    pub fn apply_body_page_paper_paste(
        &mut self, approved: BodyPagePaperPastePreview,
    ) -> Result<EditReceipt, DocumentError> {
        if !Arc::ptr_eq(&approved.owner, &self.identity) || !Arc::ptr_eq(&approved.source_owner, &self.identity) {
            return Err(DocumentError::StaleVersion);
        }
        self.host.apply_body_page_paper_paste(approved.source, approved.source_page, approved.target, &approved.plan)
    }

    /// Apply a plan bound to the two independent hosts and their current revisions.
    pub fn apply_body_page_paper_paste_from(
        &mut self, origin: &Self, approved: BodyPagePaperPastePreview,
    ) -> Result<EditReceipt, DocumentError> {
        if !Arc::ptr_eq(&approved.owner, &self.identity) || !Arc::ptr_eq(&approved.source_owner, &origin.identity) {
            return Err(DocumentError::StaleVersion);
        }
        self.host.apply_body_page_paper_paste_from(
            &origin.host, approved.source, approved.source_page, approved.target, &approved.plan,
        )
    }

    /// Review a plain-text copy from one fully owned interior page to a different
    /// body paragraph. The destination supplies all formatting and page setup.
    pub fn preview_body_page_text_copy(
        &self,
        source: DocumentVersion,
        page: u32,
        destination: DocumentVersion,
        at: TextPosition,
    ) -> Result<BodyPageTextCopyPreview, DocumentError> {
        self.host.check_copy(source)?;
        let plan = self.host.preview_body_page_removal(source, page)?;
        let source_paragraph = plan.paragraph();
        if source.document == destination.document
            && at.paragraph == source_paragraph
        {
            return Err(DocumentError::InvalidRange);
        }
        if !self.paragraph(destination, at.paragraph)?.is_char_boundary(at.byte) {
            return Err(DocumentError::InvalidRange);
        }
        // Plain-text insertion inherits the destination shapes; require a supported
        // body paragraph and resolvable character and paragraph shapes at the caret.
        self.check_body_format_source(destination, at)?;
        let text = plan.text();
        if text.chars().any(char::is_control) {
            return Err(DocumentError::Unsupported);
        }
        Ok(BodyPageTextCopyPreview {
            owner: self.host_identity(), source, source_paragraph, page, text: text.to_owned(), destination, at,
        })
    }

    /// Insert the reviewed text at the bound caret as one undoable edit.
    pub fn paste_body_page_text(&mut self, approved: BodyPageTextCopyPreview) -> Result<EditReceipt, DocumentError> {
        self.validate_body_page_text_approval(&approved)?;
        self.host.paste_body(approved.destination, approved.at, approved.at, &approved.text)
    }

    fn validate_body_page_text_approval(&self, approved: &BodyPageTextCopyPreview) -> Result<(), DocumentError> {
        if !Arc::ptr_eq(&approved.owner, &self.identity) {
            return Err(DocumentError::StaleVersion);
        }
        let plan = self.host.preview_body_page_removal(approved.source, approved.page)?;
        if plan.text() != approved.text || plan.paragraph() != approved.source_paragraph {
            return Err(DocumentError::StaleVersion);
        }
        Ok(())
    }

    /// Review a nonempty UTF-8 selection from a verified page for same-document
    /// insertion with normal/bold weight and matching existing paragraph styles.
    pub fn preview_body_page_weight_copy(
        &self, version: DocumentVersion, page: u32, selection: Range<usize>, at: TextPosition,
    ) -> Result<BodyPageWeightCopyPreview, DocumentError> {
        let approved = self.preview_body_page_text_copy(version, page, version, at)?;
        self.host.require_matching_body_weight_copy_format(version, approved.source_paragraph, at.paragraph)?;
        self.review_body_page_weight_runs(self, approved, selection)
    }

    /// Review weight-only insertion between two independently opened documents.
    pub fn preview_body_page_weight_copy_from(
        &self, origin: &Self, source: DocumentVersion, page: u32, selection: Range<usize>,
        destination: DocumentVersion, at: TextPosition,
    ) -> Result<BodyPageWeightCopyPreview, DocumentError> {
        if Arc::ptr_eq(&self.identity, &origin.identity) {
            return Err(DocumentError::InvalidRange);
        }
        let plan = origin.host.preview_body_page_removal(source, page)?;
        let source_paragraph = plan.paragraph();
        if !self.paragraph(destination, at.paragraph)?.is_char_boundary(at.byte) {
            return Err(DocumentError::InvalidRange);
        }
        self.check_body_format_source(destination, at)?;
        self.host.require_cross_document_body_weight_copy_format(
            &origin.host, source, source_paragraph, destination, at.paragraph,
        )?;
        let page = BodyPageTextCopyPreview {
            owner: origin.host_identity(), source, source_paragraph, page, text: plan.text().to_owned(), destination, at,
        };
        self.review_body_page_weight_runs(origin, page, selection)
    }

    fn review_body_page_weight_runs(
        &self, origin: &Self, page: BodyPageTextCopyPreview, selection: Range<usize>,
    ) -> Result<BodyPageWeightCopyPreview, DocumentError> {
        let text = page.text().get(selection.clone()).filter(|text| !text.is_empty())
            .ok_or(DocumentError::InvalidRange)?.to_owned();
        let target_len = self.paragraph(page.destination, page.at.paragraph)?.len();
        self.text_cut_bold_runs(page.destination, DocumentSourceLocation::Body(page.at.paragraph), 0..target_len)?;
        let bold = origin.text_cut_bold_runs(page.source, DocumentSourceLocation::Body(page.source_paragraph), selection)?;
        let run_count = 2 * bold.len() + 1
            - usize::from(bold.first().is_some_and(|range| range.start == 0))
            - usize::from(bold.last().is_some_and(|range| range.end == text.len()));
        if run_count > 128 {
            return Err(DocumentError::Unsupported);
        }
        Ok(BodyPageWeightCopyPreview { page, target_owner: self.host_identity(), text, bold })
    }

    pub fn paste_body_page_weight_from(
        &mut self, origin: &Self, approved: BodyPageWeightCopyPreview,
    ) -> Result<EditReceipt, DocumentError> {
        origin.validate_body_page_text_approval(&approved.page)?;
        if !Arc::ptr_eq(&approved.target_owner, &self.identity) {
            return Err(DocumentError::StaleVersion);
        }
        self.host.require_cross_document_body_weight_copy_format(
            &origin.host, approved.page.source, approved.page.source_paragraph,
            approved.page.destination, approved.page.at.paragraph,
        )?;
        self.apply_body_page_weight_runs(approved)
    }


    /// Apply the reviewed weight runs as one ordinary body history entry.
    pub fn paste_body_page_weight(&mut self, approved: BodyPageWeightCopyPreview) -> Result<EditReceipt, DocumentError> {
        self.validate_body_page_text_approval(&approved.page)?;
        if !Arc::ptr_eq(&approved.target_owner, &self.identity) {
            return Err(DocumentError::StaleVersion);
        }
        self.apply_body_page_weight_runs(approved)
    }

    fn apply_body_page_weight_runs(&mut self, approved: BodyPageWeightCopyPreview) -> Result<EditReceipt, DocumentError> {
        let BodyPageWeightCopyPreview { page, text, bold, .. } = approved;
        let (destination, at) = page.destination();
        let mut runs = Vec::new();
        let mut offset = 0;
        for range in bold {
            if offset < range.start {
                runs.push((&text[offset..range.start], false));
            }
            runs.push((&text[range.clone()], true));
            offset = range.end;
        }
        if offset < text.len() {
            runs.push((&text[offset..], false));
        }
        self.paste_inline_body(destination, TextRange { paragraph: at.paragraph, bytes: at.byte..at.byte }, &runs)
    }

    pub fn can_remove_empty_section(&self, version: DocumentVersion, at: TextPosition) -> bool {
        self.host.can_remove_empty_section(version, at)
    }

    /// Removes the proven empty section at the exact body insertion point.
    pub fn remove_empty_section(&mut self, version: DocumentVersion, at: TextPosition) -> Result<EditReceipt, DocumentError> {
        self.host.remove_empty_section(version, at)
    }

    /// Merges the current body section into its preceding section.
    /// The receipt points to the join in the preceding section.
    pub fn merge_section_boundary(&mut self, version: DocumentVersion, right_section: usize) -> Result<EditReceipt, DocumentError> {
        self.host.merge_section_boundary(version, right_section)
    }

    /// Review the adjacent body sections and original boundary without editing.
    pub fn preview_section_merge(
        &self, version: DocumentVersion, right: usize,
    ) -> Result<SectionMergePreview, DocumentError> {
        let before = self.host.section_merge_fingerprint(version, right)?;
        Ok(SectionMergePreview { owner: self.host_identity(), version, right, before })
    }

    /// Consume approval for the same document revision and boundary.
    pub fn apply_section_merge(
        &mut self, approval: SectionMergePreview, version: DocumentVersion, right: usize,
    ) -> Result<EditReceipt, DocumentError> {
        self.check_section_merge(&approval, version, right)?;
        self.merge_section_boundary(version, right)
    }

    pub fn check_section_merge(
        &self, approval: &SectionMergePreview, version: DocumentVersion, right: usize,
    ) -> Result<(), DocumentError> {
        if !Arc::ptr_eq(&approval.owner, &self.identity) || approval.version != version || approval.right != right {
            return Err(DocumentError::StaleVersion);
        }
        if self.host.section_merge_fingerprint(version, right)? != approval.before {
            return Err(DocumentError::StaleVersion);
        }
        Ok(())
    }

    pub fn insert_table(
        &mut self,
        version: DocumentVersion,
        at: TextPosition,
        rows: u16,
        columns: u16,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_table(version, at, rows, columns)
    }

    /// Each cell's (row, column, [left, right, top, bottom] has a border line) of a body table.
    pub fn table_cell_edges(
        &self, version: DocumentVersion, table: TableAddress,
    ) -> Result<Option<Vec<(u16, u16, [bool; 4])>>, DocumentError> {
        self.host.table_cell_edges(version, table)
    }

    /// The colour of a body table's cell lines, when it is not black.
    /// Each cell's (row, column, [left, right, top, bottom]) lines of a body table: kind, width in
    /// hundredths of a millimetre, colour.
    pub fn table_cell_lines(&self, version: DocumentVersion, table: TableAddress) -> Result<Option<Vec<(u16, u16, [(u8, u16, [u8; 3]); 4])>>, DocumentError> {
        self.host.table_cell_lines(version, table)
    }

    pub fn table_line_color(&self, version: DocumentVersion, table: TableAddress) -> Result<Option<[u8; 3]>, DocumentError> {
        self.host.table_line_color(version, table)
    }

    /// Inserts a 메모 at a body caret with this text and author name.
    pub fn insert_memo(
        &mut self, version: DocumentVersion, at: TextPosition, text: &str, author: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_memo(version, at, text, author)
    }

    /// Inserts an empty 누름틀 at a body caret; `guide` is the text shown until it is filled.
    pub fn insert_input_field(
        &mut self, version: DocumentVersion, at: TextPosition, guide: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_input_field(version, at, guide)
    }

    /// Inserts a 양식 개체 at a body caret; `kind` follows Hangul's menu (0 명령 단추 … 4 입력 상자).
    /// 도형: a 가로 글상자 (0) or 직사각형 (1) in front of the text, anchored at `at`.
    pub fn insert_shape(
        &mut self, version: DocumentVersion, at: TextPosition, kind: u8,
        size: (crate::PageLength, crate::PageLength), offset: (crate::PageLength, crate::PageLength), text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_shape(version, at, kind, size, offset, text)
    }

    pub fn insert_form_object(
        &mut self, version: DocumentVersion, at: TextPosition, kind: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_form_object(version, at, kind)
    }

    /// 새 번호로 시작 at a body caret; `kind`: 0 쪽, 1 각주, 2 미주, 3 그림, 4 표, 5 수식 번호.
    pub fn insert_new_number(
        &mut self, version: DocumentVersion, at: TextPosition, kind: u8, start: u16,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_new_number(version, at, kind, start)
    }

    /// 조판 부호 지우기: removes the chosen kinds (bit n: 각주, 그림, 새 번호, 수식, 양식 개체,
    /// 하이퍼링크) in `range`, or in the whole body when it is None.
    pub fn remove_control_codes(
        &mut self, version: DocumentVersion, range: Option<(TextPosition, TextPosition)>, kinds: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.remove_control_codes(version, range, kinds)
    }

    /// 글자 바꾸기 (대문자/소문자, 전각/반각, 일어) between two body positions of one section.
    pub fn convert_characters(
        &mut self, version: DocumentVersion, start: TextPosition, end: TextPosition, conversion: crate::CharacterConversion,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.convert_characters(version, start, end, conversion)
    }

    /// 글자 바꾸기 in a body table: a block in one cell paragraph or an F5 cell block, as one
    /// undo step.
    pub fn convert_cell_characters(
        &mut self, version: DocumentVersion, span: &crate::CellConversionSpan, conversion: crate::CharacterConversion,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.convert_cell_characters(version, span, conversion)
    }

    /// 한글로 바꾸기: replaces body characters as one undo step, each new text taking the shape
    /// of what it replaces (or of the character before an insertion).
    pub fn replace_characters(
        &mut self, version: DocumentVersion, replacements: &[crate::CharacterReplacement],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_characters(version, replacements)
    }

    /// The paragraphs a block reaches in text order, as 한글로 바꾸기 visits them (Hangul 2024
    /// goes through the block's text and the cells, text boxes, 머리말/꼬리말 and 각주/미주 it holds).
    pub fn conversion_paragraphs(
        &self, version: DocumentVersion, scope: &crate::ConversionScope,
    ) -> Result<Vec<crate::ConversionParagraph>, DocumentError> {
        self.host.conversion_paragraphs(version, scope)
    }

    /// 한글로 바꾸기 in any paragraph [`Self::conversion_paragraphs`] lists, as one undo step.
    pub fn replace_story_characters(
        &mut self, version: DocumentVersion, replacements: &[crate::StoryCharacterReplacement],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_story_characters(version, replacements)
    }

    /// The character and paragraph shape where `target` starts, in the body or any other story.
    pub fn text_look(
        &self, version: DocumentVersion, target: &crate::text_format::FormatTarget,
    ) -> Result<crate::text_format::TextLook, DocumentError> {
        self.host.text_look(version, target)
    }

    /// Every paragraph a target reaches, with the bytes taken.
    pub fn format_places(
        &self, version: DocumentVersion, target: &crate::text_format::FormatTarget,
    ) -> Result<Vec<(crate::ConversionPlace, std::ops::Range<usize>)>, DocumentError> {
        self.host.format_places(version, target)
    }

    /// Every run of highlighted text in the body and in body tables' cells, in text order.
    pub fn highlighted_runs(&self, version: DocumentVersion) -> Vec<(crate::DocumentSourceLocation, std::ops::Range<usize>)> {
        self.host.highlighted_runs(version)
    }

    /// 탭 넣기 (`add`) or 탭 빼기 at the start of every paragraph, as one undo step.
    pub fn tab_paragraphs(
        &mut self, version: DocumentVersion, places: &[crate::ConversionPlace], add: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.tab_paragraphs(version, places, add)
    }

    /// 스타일마당: puts a set of paragraph styles over the document's, as one undo step.
    pub fn apply_style_set(
        &mut self, version: DocumentVersion, entries: &[crate::text_format::StyleSetEntry],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.apply_style_set(version, entries)
    }

    /// The first seven levels of a numbering the document defines (ids count from 1).
    pub fn numbering_spec(&self, version: DocumentVersion, id: u16) -> Option<crate::text_format::NumberingSpec> {
        self.host.numbering_spec(version, id)
    }

    /// The document's picture bullets: each one's id and its stored picture.
    pub fn picture_bullets(&self, version: DocumentVersion) -> Vec<(u16, Vec<u8>)> {
        self.host.picture_bullets(version)
    }

    /// Changes the shapes of everything a request reaches, as one undo step; the version stays the
    /// same when nothing changed.
    pub fn format_text(
        &mut self, version: DocumentVersion, request: &crate::text_format::FormatRequest,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.format_text(version, request)
    }

    /// Puts a picture, shape, form object or field in a paragraph outside the body (a table's
    /// cell, a text box, a 머리말/꼬리말 or a note), as one undo step; returns the byte after it.
    pub fn insert_in_story(
        &mut self, version: DocumentVersion, place: &crate::ConversionPlace, byte: usize, object: &crate::text_format::StoryObject,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.insert_in_story(version, place, byte, object)
    }

    /// 개체 선택's 지우기: removes the body objects at `objects` (pictures, drawings, text boxes,
    /// tables, equations) as one undo step.
    pub fn delete_body_objects(&mut self, version: DocumentVersion, objects: &[BodyObjectAddress]) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_body_objects(version, objects)
    }

    /// 개체 묶기 (G): the floating drawing objects and pictures at `objects`, on one page, become
    /// one group as one undo step; the new version and the group's address.
    pub fn group_body_objects(
        &mut self, version: DocumentVersion, objects: &[BodyObjectAddress],
    ) -> Result<(DocumentVersion, BodyObjectAddress), DocumentError> {
        self.host.group_body_objects(version, objects)
    }

    /// 개체 풀기 (U): the group at `object` becomes its children again as one undo step; the
    /// new version and the children's addresses.
    pub fn ungroup_body_object(
        &mut self, version: DocumentVersion, object: BodyObjectAddress,
    ) -> Result<(DocumentVersion, Vec<BodyObjectAddress>), DocumentError> {
        self.host.ungroup_body_object(version, object)
    }

    /// 개체 선택's drawing objects on `page` (drawing objects, pictures and groups) with their
    /// bounds and whether each is a group.
    pub fn page_drawing_objects(&self, version: DocumentVersion, page: u32) -> Vec<(BodyObjectAddress, crate::PageRect, bool)> {
        self.host.page_drawing_objects(version, page)
    }

    /// One pointer or key edit of body objects (move, copy, resize, turn, reshape, draw) as one
    /// undo step; the new version and the objects to choose.
    pub fn edit_object_geometry(
        &mut self, version: DocumentVersion, edit: &crate::object_geometry::ObjectEdit,
    ) -> Result<(DocumentVersion, Vec<BodyObjectAddress>), DocumentError> {
        self.host.edit_object_geometry(version, edit)
    }

    pub fn object_geometry(&self, version: DocumentVersion, object: BodyObjectAddress) -> Option<crate::object_geometry::ObjectGeometry> {
        self.host.object_geometry(version, object)
    }

    /// The paper points of an unturned line, 연결선, 다각형 or 곡선, and whether it is closed.
    pub fn object_points(&self, version: DocumentVersion, object: BodyObjectAddress) -> Option<(Vec<(i32, i32)>, bool)> {
        self.host.object_points(version, object)
    }

    /// The drawing objects in the groups of a page: the group, the number a 연결선 end names one by
    /// and its box.
    pub fn group_leaf_places(&self, version: DocumentVersion, page: u32) -> Vec<(BodyObjectAddress, usize, crate::PageRect)> {
        self.host.group_leaf_places(version, page)
    }

    /// 개체 보호하기 on one object, or with None (and `locked` false) 모든 보호 개체 해제하기.
    pub fn set_object_lock(
        &mut self, version: DocumentVersion, object: Option<BodyObjectAddress>, locked: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_object_lock(version, object, locked)
    }

    /// 하이퍼링크 on a chosen picture or drawing object (on a group, every object in it):
    /// `command` as Hangul's dialog stores it, `None` takes the link away.
    pub fn set_object_link(
        &mut self, version: DocumentVersion, object: BodyObjectAddress, command: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_object_link(version, object, command)
    }

    /// The link command on a body picture or drawing object, or with `child` on that direct
    /// child of a body group; none without one.
    pub fn body_object_link_command(&self, version: DocumentVersion, object: BodyObjectAddress, child: Option<usize>) -> Option<String> {
        self.host.body_object_link_command(version, object, child)
    }

    /// How many body objects are protected.
    pub fn locked_object_count(&self, version: DocumentVersion) -> Result<usize, DocumentError> {
        self.host.locked_object_count(version)
    }

    /// How many of each 조판 부호 지우기 kind the body holds.
    pub fn control_code_counts(&self, version: DocumentVersion) -> Result<[usize; 6], DocumentError> {
        self.host.control_code_counts(version)
    }

    /// Links a run of body text in one paragraph to an http or https address.
    pub fn insert_hyperlink(&mut self, version: DocumentVersion, range: TextRange, uri: &str) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_hyperlink(version, range, uri)
    }

    /// 미리 보기 이미지 저장: the PNG the next save writes as the file's preview picture; not an edit.
    pub fn set_preview_png(&mut self, version: DocumentVersion, png: Vec<u8>) -> Result<(), DocumentError> {
        self.host.set_preview_png(version, png)
    }

    /// 인터넷 문서 (*.htm): the document as one HTML page.
    pub fn export_html(&self, version: DocumentVersion, title: &str) -> Option<String> {
        self.host.export_html(version, title)
    }

    /// Encodes `version` for its bound file on another thread; [`Self::save_encoded`] then saves it.
    pub fn bound_encode_job(&mut self, version: DocumentVersion) -> Option<crate::PagesJob> {
        self.host.bound_encode_job(version)
    }

    /// Saves what [`Self::bound_encode_job`] made; the document may have changed since.
    pub fn save_encoded(&mut self, version: DocumentVersion, bytes: Vec<u8>) -> Result<SaveReceipt, FileError> {
        self.host.save_encoded(version, bytes)
    }

    /// [`Self::conversion_hwpx`] as a job for another thread, of the document as it is now.
    pub fn conversion_job(&self, version: DocumentVersion) -> Option<crate::ConversionJob> {
        self.host.conversion_job(version)
    }

    /// [`Self::preview_pdf_pages`] as a job for another thread, of the document as it is now.
    pub fn pdf_pages_job(&self, version: DocumentVersion, pages: Vec<u32>) -> Result<crate::PagesJob, DocumentError> {
        self.host.pdf_pages_job(version, pages)
    }

    /// The document as HWPX for a copy in another format, also when HWPX cannot hold all of it.
    pub fn conversion_hwpx(&self, version: DocumentVersion) -> Option<Vec<u8>> {
        self.host.conversion_hwpx(version)
    }

    /// `part` of the document in `bytes` (HWP, HWPX, HWPML or Hangul 97) as a file of its own.
    pub fn document_copy(&self, bytes: &[u8], part: &crate::CopyPart, format: DocumentFormat) -> Option<Vec<u8>> {
        self.host.document_copy(bytes, part, format)
    }

    /// 개체 설명문 of a body picture, table or drawing object; none when it has none.
    pub fn body_object_description(&self, version: DocumentVersion, object: crate::BodyObjectAddress) -> Option<String> {
        self.host.body_object_description(version, object)
    }

    /// The hyperlink on a body picture or drawing object (Ctrl+클릭 follows it): where it leads,
    /// its 대상 종류 and 여는 방법; none without one.
    pub fn body_object_link(&self, version: DocumentVersion, object: crate::BodyObjectAddress) -> Option<(String, u32, u8)> {
        self.host.body_object_link(version, object)
    }

    /// Whether page point (`x`, `y`) of `page_index` holds a link (a 하이퍼링크's text or a
    /// 하이퍼링크로 연결 상호 참조), for the pointer's hand shape.
    pub fn link_under_point(&self, version: DocumentVersion, page_index: u32, x: f64, y: f64) -> bool {
        self.host.link_under_point(version, page_index, x, y)
    }

    /// XML 문서: the schema streams the document carries, if it is an XML form.
    pub fn xml_form_streams(&self, version: DocumentVersion) -> Result<Option<crate::document_reading::XmlFormStreams>, DocumentError> {
        self.host.xml_form_streams(version)
    }

    /// XML 문서: every 누름틀 in document order.
    pub fn xml_form_fields(&self, version: DocumentVersion) -> Result<Vec<crate::document_reading::XmlFormField>, DocumentError> {
        self.host.xml_form_fields(version)
    }

    /// XML 문서: applies `edits` as one undo step; the version stays when nothing changed.
    pub fn edit_xml_form(&mut self, version: DocumentVersion, edits: &[crate::document_reading::XmlFormEdit]) -> Result<DocumentVersion, DocumentError> {
        self.host.edit_xml_form(version, edits)
    }

    /// The body in reading order, for 점자로 바꾸기 and DAISY로 저장하기.
    pub fn reading_content(&self, version: DocumentVersion) -> Result<crate::document_reading::ReadingContent, DocumentError> {
        self.host.reading_content(version)
    }

    /// DAISY 스타일 가져오기: adds the styles the document lacks as one undo step.
    pub fn add_reading_styles(&mut self, version: DocumentVersion, styles: &[crate::document_reading::ReadingStyle]) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.add_reading_styles(version, styles)
    }

    /// The web addresses linked in a body paragraph, with their byte ranges.
    /// 문서 연결: the next document's path, as the file names it; `None` without a link.
    pub fn linked_document(&self, version: DocumentVersion) -> Result<Option<String>, DocumentError> {
        self.host.linked_document(version)
    }

    /// 문서 연결: links to `path` (`None` or blank removes it) as one undo step. HWPX keeps the
    /// link in `linkinfo`, HWP in its `_LinkDoc` stream, as Hangul 2024 reads them.
    pub fn set_linked_document(&mut self, version: DocumentVersion, path: Option<&str>) -> Result<DocumentVersion, DocumentError> {
        self.host.set_linked_document(version, path)
    }

    /// 호환 문서: the program the document keeps compatible with (한글 문서 when it names none).
    pub fn compatible_program(&self, version: DocumentVersion) -> Result<crate::CompatibleProgram, DocumentError> {
        self.host.compatible_program(version)
    }

    /// 호환 문서: chooses `program` with Hangul 2024's layout switches for it, as one undo step;
    /// the version stays when it is already `program`. Saved in HWP and HWPX.
    pub fn set_compatible_program(&mut self, version: DocumentVersion, program: crate::CompatibleProgram) -> Result<DocumentVersion, DocumentError> {
        self.host.set_compatible_program(version, program)
    }

    /// 문서 정보 › 문서 요약: 제목, 주제, 지은이, 키워드, 설명 and 날짜, and whether they can change.
    pub fn document_summary(&self, version: DocumentVersion) -> Result<([String; 6], bool), DocumentError> {
        self.host.document_summary(version)
    }

    /// Replaces the six summary strings as one undo step; the version stays when they are the same.
    pub fn set_document_summary(&mut self, version: DocumentVersion, values: &[String; 6]) -> Result<DocumentVersion, DocumentError> {
        self.host.set_document_summary(version, values)
    }

    /// 문서 정보 › 글꼴 정보: every font the document names, the ones its text uses first.
    pub fn document_fonts(&self, version: DocumentVersion) -> Result<Vec<crate::DocumentFont>, DocumentError> {
        self.host.document_fonts(version)
    }

    /// 문서 정보 › 그림 정보: every picture file the document holds or links to.
    pub fn document_picture_files(&self, version: DocumentVersion) -> Result<Vec<crate::DocumentPictureFile>, DocumentError> {
        self.host.document_picture_files(version)
    }

    /// 문서 정보 › 사용자 지정: the document's own name and value pairs.
    pub fn custom_properties(&self, version: DocumentVersion) -> Result<Vec<(String, String)>, DocumentError> {
        self.host.custom_properties(version)
    }

    /// Replaces the 사용자 지정 pairs as one undo step; the version stays when they are the same.
    pub fn set_custom_properties(&mut self, version: DocumentVersion, properties: &[(String, String)]) -> Result<DocumentVersion, DocumentError> {
        self.host.set_custom_properties(version, properties)
    }

    /// 한글 문서(*.hwp) 압축 저장 for the next HWP save; true when it changed. It records no edit.
    pub fn set_hwp_compression(&mut self, version: DocumentVersion, compressed: bool) -> Result<bool, DocumentError> {
        self.host.set_hwp_compression(version, compressed)
    }

    /// 문서 요약 a document just made starts with (Hangul 2024 gives a new document 지은이 and the
    /// moment it was made). It records no edit: the version and history stay as they are.
    pub fn stamp_document_summary(&mut self, version: DocumentVersion, values: &[String; 6]) -> Result<(), DocumentError> {
        self.host.stamp_document_summary(version, values)
    }

    /// 마지막 저장한 사람 as the document's file holds it.
    pub fn document_last_saved_by(&self, version: DocumentVersion) -> Result<String, DocumentError> {
        self.host.document_last_saved_by(version)
    }

    /// The 제목 Hangul 2024 gives a document saved with an empty 제목: its first body text.
    pub fn summary_title_from_body(&self, version: DocumentVersion) -> Result<String, DocumentError> {
        self.host.summary_title_from_body(version)
    }

    /// Stamps 마지막 저장한 사람 `user`, the modified time `now` (FILETIME ticks, UTC) and a
    /// missing created time, as Hangul 2024 does on each save. It records no edit.
    pub fn stamp_save(&mut self, version: DocumentVersion, user: &str, now: u64) -> Result<bool, DocumentError> {
        self.host.stamp_save(version, user, now)
    }

    /// Gives a document just made the created time `now`. It records no edit.
    pub fn stamp_created(&mut self, version: DocumentVersion, now: u64) -> Result<bool, DocumentError> {
        self.host.stamp_created(version, now)
    }

    /// 사용자 정보 fields show `shown` (command such as `$UserName`, text) anew as one undo step;
    /// the version stays when every such field showed it already.
    pub fn refresh_user_info_fields(&mut self, version: DocumentVersion, shown: &[(String, String)]) -> Result<DocumentVersion, DocumentError> {
        self.host.refresh_user_info_fields(version, shown)
    }

    /// 주석 모양 of a section: its 각주 모양, or 미주 모양 when `endnote`.
    pub fn note_shape(&self, version: DocumentVersion, section: usize, endnote: bool) -> Result<Option<crate::NoteShape>, DocumentError> {
        self.host.note_shape(version, section, endnote)
    }

    /// 주석 모양 설정, each change for one section or the whole document (`None`), as one undo step: every note
    /// of the kind is renumbered and redrawn. The version stays when nothing changed.
    pub fn set_note_shapes(
        &mut self, version: DocumentVersion, changes: &[(Option<usize>, bool, crate::NoteShape)],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_note_shapes(version, changes)
    }

    /// 쪽 테두리/배경 of a section as Hangul 2024's dialog shows it; `None` when it cannot be read.
    pub fn page_border_setting(&self, version: DocumentVersion, section: usize) -> Result<Option<crate::PageBorderSetting>, DocumentError> {
        self.host.page_border_setting(version, section)
    }

    /// 쪽 테두리/배경's 설정 for one section or every section (`None`, 문서 전체) as one undo step.
    /// The version stays when nothing changed.
    pub fn set_page_border_setting(
        &mut self, version: DocumentVersion, section: Option<usize>, setting: &crate::PageBorderSetting,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_page_border_setting(version, section, setting)
    }

    /// 쪽 테두리/배경's 적용 범위 새 구역으로: splits the section at `at` and gives the new section
    /// `setting`, as one undo step. The receipt's caret is at the start of the new section.
    pub fn insert_section_break_with_page_border(
        &mut self, version: DocumentVersion, at: TextPosition, setting: &crate::PageBorderSetting,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.insert_section_break_with_page_border(version, at, setting)
    }

    /// 메모 모양의 적용 범위 새 구역으로: splits the section at `at` and gives the memos from there on
    /// `shape`, as one undo step. The receipt's caret is at the start of the new section.
    pub fn insert_section_break_with_memo_shape(
        &mut self, version: DocumentVersion, at: TextPosition, shape: crate::annotations::MemoShape,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.insert_section_break_with_memo_shape(version, at, shape)
    }

    /// 주석 모양의 적용 범위 새 구역으로: splits the section at `at` and gives the new section
    /// `footnote` and `endnote` as its shapes, as one undo step (Hangul 2024 does both at once).
    /// The receipt's caret is at the start of the new section.
    pub fn insert_section_break_with_note_shapes(
        &mut self, version: DocumentVersion, at: TextPosition, footnote: &crate::NoteShape, endnote: &crate::NoteShape,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.insert_section_break_with_note_shapes(version, at, footnote, endnote)
    }

    /// 글자 겹치기's 넣기 (Hangul 2024): a 글자 겹치기 control in place of `range` (an empty range
    /// puts it at the caret), as one undo step. `shape` is 0 테두리 없음 … 13 반전된 재활용 글자,
    /// `size` the stored 글자 크기 조절 step (−3 is 100 %, each step 10 %) and `inside` 모양 안에
    /// 글자 겹치기.
    pub fn insert_char_overlap(
        &mut self, version: DocumentVersion, range: TextRange, chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_char_overlap(version, range, chars, shape, size, inside)
    }

    /// Where each 글자 겹치기 of a body paragraph sits; the caret there is right after it.
    pub fn body_char_overlaps(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<TextPosition>, DocumentError> {
        self.host.body_char_overlaps(version, paragraph)
    }

    /// Backspace right after a 글자 겹치기: it goes as one undo step and the text stays.
    pub fn delete_char_overlap(&mut self, version: DocumentVersion, at: TextPosition) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_char_overlap(version, at)
    }

    /// 글자 겹치기's 넣기 in a table cell, text box, 머리말/꼬리말 or 각주/미주 paragraph, in place of
    /// `bytes`, as one undo step (Hangul 2024 stores and draws it there as in the body). Gives the
    /// caret byte right after it.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_story_char_overlap(
        &mut self, version: DocumentVersion, paragraph: crate::StoryParagraph, bytes: std::ops::Range<usize>,
        chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.insert_story_char_overlap(version, paragraph, bytes, chars, shape, size, inside)
    }

    /// Each 글자 겹치기 of a story paragraph: the caret byte right after it and its values.
    pub fn story_char_overlaps(
        &self, version: DocumentVersion, paragraph: crate::StoryParagraph,
    ) -> Result<Vec<(usize, crate::ModifyData)>, DocumentError> {
        self.host.story_char_overlaps(version, paragraph)
    }

    /// 고치기 (`Some((chars, shape, size, inside))`) or removal (`None`, Backspace right after it)
    /// of the 글자 겹치기 right before the story caret byte `at`, as one undo step.
    pub fn change_story_char_overlap(
        &mut self, version: DocumentVersion, paragraph: crate::StoryParagraph, at: usize, change: Option<(&str, u8, i8, bool)>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.change_story_char_overlap(version, paragraph, at, change)
    }

    /// The letters of a story paragraph (a merged cell by its first row and column), without its
    /// controls.
    pub fn story_paragraph_text(&self, version: DocumentVersion, paragraph: crate::StoryParagraph) -> Result<String, DocumentError> {
        self.host.story_paragraph_text(version, paragraph)
    }

    /// A story paragraph holding 글자 겹치기 and no other control as the 머리말/꼬리말 edit box
    /// shows it: its text with [`crate::OVERLAP_MARK`] where each one stands (Hangul 2024 edits
    /// such a header on the page, with the caret on each side of every overlap).
    pub fn story_overlap_text(&self, version: DocumentVersion, paragraph: crate::StoryParagraph) -> Result<String, DocumentError> {
        self.host.story_overlap_text(version, paragraph)
    }

    /// The edit box's text for [`Self::story_overlap_text`] (`original`), as one undo step: typed
    /// text goes around the marks, a mark taken out takes its 글자 겹치기 away; a mark cannot be
    /// typed. The version stays when nothing changed.
    pub fn replace_story_overlap_text(
        &mut self, version: DocumentVersion, paragraph: crate::StoryParagraph, original: &str, edited: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_story_overlap_text(version, paragraph, original, edited)
    }

    /// Each 글자 겹치기 of a nested table's cell paragraph: the caret byte right after it and its values.
    pub fn nested_cell_char_overlaps(
        &self, version: DocumentVersion, address: &crate::NestedCellAddress,
    ) -> Result<Vec<(usize, crate::ModifyData)>, DocumentError> {
        self.host.nested_cell_char_overlaps(version, address)
    }

    /// 글자 겹치기's 넣기 in a cell of a table inside a table cell, in place of `bytes`, as one
    /// undo step. Gives the caret byte right after it.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_nested_cell_char_overlap(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, bytes: std::ops::Range<usize>,
        chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.insert_nested_cell_char_overlap(version, address, bytes, chars, shape, size, inside)
    }

    /// 고치기 (`Some`) or removal (`None`) of the 글자 겹치기 right before the nested cell caret
    /// byte `at`, as one undo step.
    pub fn change_nested_cell_char_overlap(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, change: Option<(&str, u8, i8, bool)>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.change_nested_cell_char_overlap(version, address, at, change)
    }

    /// Typing in front of the 글자 겹치기 right before the nested cell caret byte `at`, as one
    /// undo step; gives the caret byte, still in front of it.
    pub fn type_before_nested_cell_char_overlap(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, text: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.type_before_nested_cell_char_overlap(version, address, at, text)
    }

    /// Typing with the body caret in front of the 글자 겹치기 at `at` (Hangul 2024 has a caret
    /// position on each side of one): `text` goes in front of it, as one undo step.
    pub fn type_before_char_overlap(&mut self, version: DocumentVersion, at: TextPosition, text: &str) -> Result<DocumentVersion, DocumentError> {
        self.host.type_before_char_overlap(version, at, text)
    }

    /// Whether body paragraph `paragraph` begins with a table, where Hangul 2024 has a caret
    /// place before the table as well as after it.
    pub fn paragraph_starts_with_table(&self, version: DocumentVersion, paragraph: Paragraph) -> bool {
        self.host.paragraph_starts_with_table(version, paragraph)
    }

    /// Every 색인 표시 in the body: 첫 번째 낱말 and 두 번째 낱말.
    pub fn body_index_marks(&self, version: DocumentVersion) -> Vec<(String, String)> {
        self.host.body_index_marks(version)
    }

    /// 색인 표시 at a body position, kept in the document as Hangul keeps it; one undo step.
    pub fn add_body_index_mark(&mut self, version: DocumentVersion, at: TextPosition, first: &str, second: &str) -> Result<DocumentVersion, DocumentError> {
        self.host.add_body_index_mark(version, at, first, second)
    }

    /// 감추기 flags of a body paragraph: header, footer, master page, border, fill, page number.
    pub fn paragraph_page_hide(&self, version: DocumentVersion, paragraph: Paragraph) -> [bool; 6] {
        self.host.paragraph_page_hide(version, paragraph)
    }

    /// Puts 감추기 in a body paragraph, as one undo step; all false takes it away.
    pub fn set_paragraph_page_hide(&mut self, version: DocumentVersion, paragraph: Paragraph, flags: [bool; 6]) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraph_page_hide(version, paragraph, flags)
    }

    /// Typing with the caret in front of the table that begins `paragraph` (문서의 처음 of a
    /// document that begins with a table): `text` goes before the table, as one undo step.
    pub fn type_before_table(&mut self, version: DocumentVersion, paragraph: Paragraph, text: &str) -> Result<DocumentVersion, DocumentError> {
        self.host.type_before_table(version, paragraph, text)
    }

    /// Typing in front of the 글자 겹치기 at caret byte `at` of a story paragraph, as one undo
    /// step; gives the caret byte, still in front of it.
    pub fn type_before_story_char_overlap(
        &mut self, version: DocumentVersion, paragraph: crate::StoryParagraph, at: usize, text: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.type_before_story_char_overlap(version, paragraph, at, text)
    }

    /// The caret drawn in front of and after the 글자 겹치기 right before `caret` (the caret drawn
    /// at its position), in the body or a story.
    pub fn char_overlap_caret_sides(
        &self, version: DocumentVersion, caret: crate::BodyCaretRect,
    ) -> Result<Option<(crate::BodyCaretRect, crate::BodyCaretRect)>, DocumentError> {
        self.host.char_overlap_caret_sides(version, caret)
    }

    /// 덧말 넣기: `ruby` in place of `range` (an empty range puts it at the caret), as one undo step.
    pub fn insert_ruby(&mut self, version: DocumentVersion, range: TextRange, ruby: &crate::BodyRuby) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_ruby(version, range, ruby)
    }

    /// 덧말 고치기 (`Some`) or 덧말 지우기 (`None`, its 본말 stays as text) for the 덧말 at `at`,
    /// as one undo step; returns the new version and the caret after it.
    pub fn change_ruby(
        &mut self, version: DocumentVersion, at: TextPosition, ruby: Option<&crate::BodyRuby>,
    ) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        self.host.change_ruby(version, at, ruby)
    }

    /// Each 덧말 in a body paragraph: its caret position and texts.
    pub fn body_rubies(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<(TextPosition, crate::BodyRuby)>, DocumentError> {
        self.host.body_rubies(version, paragraph)
    }

    /// 덧말 넣기 in a body table's cell (Hangul 2024 puts 덧말 in cells too), as one undo step;
    /// returns the new version and the cell caret, at the 덧말.
    pub fn insert_cell_ruby(
        &mut self, version: DocumentVersion, range: crate::CellTextRange, ruby: &crate::BodyRuby,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        self.host.insert_cell_ruby(version, range, ruby)
    }

    /// 덧말 고치기 (`Some`) or 덧말 지우기 (`None`) for the 덧말 at a cell caret, as one undo step;
    /// returns the new version and the caret after it.
    pub fn change_cell_ruby(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, ruby: Option<&crate::BodyRuby>,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        self.host.change_cell_ruby(version, at, ruby)
    }

    /// Each 덧말 in a cell paragraph: its caret position and texts.
    pub fn cell_rubies(
        &self, version: DocumentVersion, paragraph: crate::CellParagraph,
    ) -> Result<Vec<(crate::CellTextPosition, crate::BodyRuby)>, DocumentError> {
        self.host.cell_rubies(version, paragraph)
    }

    /// The fields of a cell paragraph (a 상호 참조, 누름틀, 하이퍼링크 …) in order: their bytes,
    /// whether the caret steps over each one whole (Hangul 2024, 12-17), and Hangul's name for it.
    pub fn cell_fields(
        &self, version: DocumentVersion, paragraph: crate::CellParagraph,
    ) -> Result<Vec<(std::ops::Range<usize>, bool, &'static str)>, DocumentError> {
        self.host.cell_fields(version, paragraph)
    }

    /// 지움 for the field right before (`back`, BackSpace) or after (Delete) a cell caret: it goes
    /// with its text as one undo step; returns the new version and the caret, where it began.
    pub fn delete_cell_field(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, back: bool,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        self.host.delete_cell_field(version, at, back)
    }

    /// Typing with the cell caret inside the edge of a 누름틀 or 하이퍼링크 (Hangul 2024 has a caret
    /// place inside and outside each edge, 12-17): the text becomes the field's, and the table's
    /// 계산식 are calculated again as for any typing in a cell, as one undo step. `at_start` is the
    /// start of the field beginning at `at`, otherwise the end of the one ending there.
    pub fn type_into_cell_field(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, at_start: bool, text: &str,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        self.host.type_into_cell_field(version, at, at_start, text)
    }

    /// 덧말을 지움 (Backspace after or Delete before it): the 덧말 at `at` and its 본말 go, as one
    /// undo step.
    pub fn delete_ruby(&mut self, version: DocumentVersion, at: TextPosition) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_ruby(version, at)
    }

    /// Typing with the caret right before the 덧말 at `at`: `text` goes in front of it, as one
    /// undo step (typing right after it is a plain [`Self::replace_text`] at `at`).
    pub fn type_before_ruby(&mut self, version: DocumentVersion, at: TextPosition, text: &str) -> Result<DocumentVersion, DocumentError> {
        self.host.type_before_ruby(version, at, text)
    }

    /// The caret drawn before and after the 덧말 at `at` (one text position has both sides).
    pub fn ruby_caret_sides(
        &self, version: DocumentVersion, at: TextPosition,
    ) -> Result<Option<(crate::BodyCaretRect, crate::BodyCaretRect)>, DocumentError> {
        self.host.ruby_caret_sides(version, at)
    }

    /// 덧말을 지움 at a cell caret: the 덧말 at `at` and its 본말 go, as one undo step.
    pub fn delete_cell_ruby(&mut self, version: DocumentVersion, at: crate::CellTextPosition) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_cell_ruby(version, at)
    }

    /// Typing with the cell caret right before the 덧말 at `at`: `text` goes in front of it, as
    /// one undo step; returns the caret, still before the 덧말.
    pub fn type_before_cell_ruby(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, text: &str,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        self.host.type_before_cell_ruby(version, at, text)
    }

    /// The cell caret drawn before and after the 덧말 at `at`.
    pub fn cell_ruby_caret_sides(
        &self, version: DocumentVersion, at: crate::CellTextPosition,
    ) -> Result<Option<(crate::BodyCaretRect, crate::BodyCaretRect)>, DocumentError> {
        self.host.cell_ruby_caret_sides(version, at)
    }

    /// 고치기 (Ctrl+N,K): the control at the body caret `at`, or else the nearest one before it.
    pub fn modify_target(&self, version: DocumentVersion, at: TextPosition) -> Result<Option<crate::ModifyTarget>, DocumentError> {
        self.host.modify_target(version, at)
    }

    /// What 고치기's dialog shows for the 하이퍼링크, 누름틀, 글자 겹치기, 색인 표시 or 숨은 설명 at
    /// `object`; none for other controls.
    pub fn modify_data(&self, version: DocumentVersion, object: crate::BodyObjectAddress) -> Result<Option<crate::ModifyData>, DocumentError> {
        self.host.modify_data(version, object)
    }

    /// 고치기 for that control: it takes `data`, as one undo step. The version stays when nothing
    /// changed.
    pub fn set_modify_data(
        &mut self, version: DocumentVersion, object: crate::BodyObjectAddress, data: &crate::ModifyData,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_modify_data(version, object, data)
    }

    /// Takes the 색인 표시 or 숨은 설명 at `object` away, its text staying, as one undo step
    /// (Hangul's Delete on it, or 숨은 설명 지우기).
    pub fn delete_marked_control(&mut self, version: DocumentVersion, object: crate::BodyObjectAddress) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_marked_control(version, object)
    }

    /// 숨은 설명's editing screen (Hangul 2024 opens one from 고치기): the paragraphs of the 숨은
    /// 설명 at `object` as a document of their own, with this document's looks and the paper of
    /// the comment's section, encoded in the format the document was opened from.
    pub fn hidden_comment_story(&self, version: DocumentVersion, object: crate::BodyObjectAddress) -> Result<Vec<u8>, DocumentError> {
        self.host.hidden_comment_story(version, object)
    }

    /// Closing 숨은 설명's editing screen: the 숨은 설명 at `object` takes the paragraphs of `story`
    /// (what [`Self::hidden_comment_story`] gave, edited there) with their looks, tables and
    /// pictures, as one undo step.
    pub fn set_hidden_comment_story(
        &mut self, version: DocumentVersion, object: crate::BodyObjectAddress, story: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_hidden_comment_story(version, object, story)
    }

    /// 입력 > 주석 > 숨은 설명 (Hangul 2024's `Comment`): a new, empty 숨은 설명 at the body caret
    /// `at`, stored in HWP and HWPX as Hangul stores one, as one undo step. Gives the new version
    /// and the comment, for its editing screen.
    pub fn insert_hidden_comment(&mut self, version: DocumentVersion, at: TextPosition) -> Result<(DocumentVersion, crate::ModifyTarget), DocumentError> {
        self.host.insert_hidden_comment(version, at)
    }

    /// Each 숨은 설명 of a body, table cell, text box, 머리말/꼬리말, note or nested cell paragraph:
    /// the byte the caret stands at right after it and its control index.
    pub fn hidden_comments_in(&self, version: DocumentVersion, paragraph: &crate::CommentParagraph) -> Result<Vec<(usize, usize)>, DocumentError> {
        self.host.hidden_comments_in(version, paragraph)
    }

    /// Where the caret before `byte` of a paragraph in the body, a cell, a text box or a note is drawn.
    pub fn place_caret_rect(&self, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize) -> Option<crate::BodyCaretRect> {
        self.host.place_caret_rect(version, place, byte)
    }

    /// 입력 > 주석 > 숨은 설명 at `byte` of a body, table cell (merged or in a table inside a
    /// cell), text box, 머리말/꼬리말 or note paragraph, as Hangul 2024 puts one there (12-17), as
    /// one undo step. Gives the new version and the comment's control index.
    pub fn insert_hidden_comment_in(
        &mut self, version: DocumentVersion, paragraph: &crate::CommentParagraph, byte: usize,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.insert_hidden_comment_in(version, paragraph, byte)
    }

    /// [`Self::hidden_comment_story`] for a 숨은 설명 anywhere.
    pub fn hidden_comment_story_in(&self, version: DocumentVersion, comment: &crate::HiddenCommentAddress) -> Result<Vec<u8>, DocumentError> {
        self.host.hidden_comment_story_in(version, comment)
    }

    /// [`Self::set_hidden_comment_story`] for a 숨은 설명 anywhere, as one undo step.
    pub fn set_hidden_comment_story_in(
        &mut self, version: DocumentVersion, comment: &crate::HiddenCommentAddress, story: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_hidden_comment_story_in(version, comment, story)
    }

    /// A 숨은 설명 anywhere taken away with what it holds, the text staying, as one undo step.
    pub fn delete_hidden_comment_in(&mut self, version: DocumentVersion, comment: &crate::HiddenCommentAddress) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_hidden_comment_in(version, comment)
    }

    /// What 상호 참조 can refer to: 표, 그림, 수식, 각주, 미주, 개요 headings and 책갈피, by kind
    /// and then in document order.
    pub fn cross_reference_targets(&self, version: DocumentVersion) -> Result<Vec<crate::CrossReferenceTarget>, DocumentError> {
        self.host.cross_reference_targets(version)
    }

    /// What another Hangul file's bytes offer 상호 참조 when its 파일 picks the file: the targets
    /// that have their ID already, named as they are there, read without opening it.
    pub fn cross_reference_targets_in_file(&self, bytes: &[u8]) -> Result<Vec<crate::CrossReferenceTarget>, DocumentError> {
        self.host.cross_reference_targets_in_file(bytes)
    }

    /// Makes every 상호 참조 show what its target is now, as Hangul 2024 does when a document is
    /// saved or printed (a document also opens that way). The version stays when none changed;
    /// otherwise they change as one undo step, and each change is returned: where the shown
    /// text started before any of them, and its length in bytes before and after.
    pub fn refresh_cross_references(
        &mut self, version: DocumentVersion,
    ) -> Result<(DocumentVersion, Vec<(TextPosition, usize, usize)>), DocumentError> {
        self.host.refresh_cross_references(version)
    }

    /// 상호 참조's 넣기: a reference to `target` of `kind` showing `content` (Hangul's codes) as
    /// `shown`, at `at`, as one undo step; the caret follows it.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_cross_reference(
        &mut self, version: DocumentVersion, at: TextPosition, kind: u8, content: u8, target: &str, shown: &str, link: bool, open: u8,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.insert_cross_reference(version, at, kind, content, target, shown, link, open)
    }

    /// 상호 참조's 넣기 at `byte` of a table cell's or 글상자's paragraph, as one undo step.
    /// Gives the caret byte right after it.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_story_cross_reference(
        &mut self, version: DocumentVersion, paragraph: crate::StoryParagraph, byte: usize, kind: u8, content: u8, target: &str, shown: &str, link: bool, open: u8,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.insert_story_cross_reference(version, paragraph, byte, kind, content, target, shown, link, open)
    }

    /// The 차례 표식 right after the body caret inside its paragraph (`true`: 제목 차례 표시).
    pub fn contents_mark_at(&self, version: DocumentVersion, at: TextPosition) -> Result<Option<bool>, DocumentError> {
        self.host.contents_mark_at(version, at)
    }

    /// Removes the 차례 표식 right after the body caret, as one undo step.
    pub fn remove_contents_mark(&mut self, version: DocumentVersion, at: TextPosition) -> Result<DocumentVersion, DocumentError> {
        self.host.remove_contents_mark(version, at)
    }

    pub fn body_hyperlinks(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<(std::ops::Range<usize>, String)>, DocumentError> {
        self.host.body_hyperlinks(version, paragraph)
    }

    /// The 대상 종류 (`bookmark_editing::LINK_TO_*`) of each link in a body paragraph.
    pub fn body_hyperlink_target_types(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<(std::ops::Range<usize>, u32)>, DocumentError> {
        self.host.body_hyperlink_target_types(version, paragraph)
    }

    /// The 여는 방법 of each link in a body paragraph (0 현재 탭으로, 1 새 탭으로, 2 새 창으로).
    pub fn body_hyperlink_opens(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<(std::ops::Range<usize>, u32)>, DocumentError> {
        self.host.body_hyperlink_opens(version, paragraph)
    }

    /// 하이퍼링크's 한글 문서 tree for this document; an outline paragraph without an ID is offered
    /// with the one a link to it will give it.
    pub fn link_places(&self, version: DocumentVersion) -> Result<crate::bookmark_editing::LinkPlaces, DocumentError> {
        self.host.link_places(version)
    }

    /// The 한글 문서 tree of another Hangul file's bytes, read without opening it as a document.
    pub fn link_places_in_file(&self, bytes: &[u8]) -> Result<crate::bookmark_editing::LinkPlaces, DocumentError> {
        self.host.link_places_in_file(bytes)
    }

    /// Where a link of 대상 종류 `target_type` to `mark` (after the `?`) leads in this document.
    pub fn link_place_position(&self, version: DocumentVersion, target_type: u32, mark: &str) -> Result<Option<TextPosition>, DocumentError> {
        self.host.link_place_position(version, target_type, mark)
    }

    /// The folder of the document's file, which a 상호 참조 to another document whose path starts
    /// with `.` is read from (Hangul 2024, 12-18). Not an edit: the version stays.
    pub fn set_reference_folder(&self, version: DocumentVersion, folder: Option<&std::path::Path>) -> Result<(), DocumentError> {
        self.host.set_reference_folder(version, folder)
    }

    /// 클릭 at page point (`x`, `y`) of `page_index`: the 하이퍼링크로 연결 상호 참조 there (where it
    /// starts) and where its target stands: here, gone, or in the other document it names.
    pub fn linked_cross_reference_at_point(
        &self, version: DocumentVersion, page_index: u32, x: f64, y: f64,
    ) -> Result<Option<(TextPosition, crate::ReferencePlace)>, DocumentError> {
        self.host.linked_cross_reference_at_point(version, page_index, x, y)
    }

    /// As [`Self::insert_hyperlink`], with 환경 설정's 하이퍼링크 글자 모양, as one undo step.
    /// 하이퍼링크 글자 모양's 문서 전체 적용 and 열어 본 링크: linked text at `ranges` takes `look`
    /// in one undo step; every range must lie inside one link.
    pub fn restyle_hyperlinks(&mut self, version: DocumentVersion, ranges: &[TextRange], look: crate::HyperlinkLook) -> Result<DocumentVersion, DocumentError> {
        self.host.restyle_hyperlinks(version, ranges, look)
    }

    pub fn insert_hyperlink_with_look(
        &mut self, version: DocumentVersion, range: TextRange, uri: &str, look: crate::HyperlinkLook,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_hyperlink_with_look(version, range, uri, look)
    }

    /// 하이퍼링크 넣기 with typed text: `display` in place of `at`, linked to `uri`, as one undo step.
    pub fn insert_typed_hyperlink_with_look(
        &mut self, version: DocumentVersion, at: TextRange, display: &str, uri: &str, look: crate::HyperlinkLook,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_typed_hyperlink_with_look(version, at, display, uri, look)
    }

    /// Form objects drawn on a page: [x, y, width, height] in page DIPs, kind, label, checked.
    /// 원고지: turns a blank document into a manuscript sheet.
    pub fn make_manuscript(&mut self, version: DocumentVersion, columns: u16, rows: u16, cell: crate::PageLength, color: [u8; 3]) -> Result<DocumentVersion, DocumentError> {
        self.host.make_manuscript(version, columns, rows, cell, color)
    }

    /// 교정 부호: marks `range` with proofreading mark `kind` (0: 뺌표).
    pub fn insert_proof_mark(&mut self, version: DocumentVersion, range: TextRange, kind: u8, text: &str) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_proof_mark(version, range, kind, text)
    }

    pub fn body_proof_marks(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<(std::ops::Range<usize>, u8, String)>, DocumentError> {
        self.host.body_proof_marks(version, paragraph)
    }

    pub fn form_marks(&self, version: DocumentVersion, page: u32) -> Result<Vec<([f32; 4], u8, String, bool)>, DocumentError> {
        self.host.form_marks(version, page)
    }

    pub fn convert_tabular_text(
        &mut self, version: DocumentVersion, start: TextPosition, end: TextPosition,
    ) -> Result<EditReceipt, DocumentError> {
        self.convert_delimited_text(version, start, end, crate::TableDelimiter::Tab)
    }

    pub fn convert_table_to_text(&mut self, version: DocumentVersion, table: TableAddress) -> Result<EditReceipt, DocumentError> {
        self.convert_table_to_delimited_text(version, table, crate::TableDelimiter::Tab)
    }

    pub fn convert_delimited_text(&mut self, version: DocumentVersion, start: TextPosition, end: TextPosition, delimiter: crate::TableDelimiter) -> Result<EditReceipt, DocumentError> {
        self.convert_text_to_table(version, start, end, &delimiter, false)
    }

    /// 문자열을 표로 with Hangul 2024's 분리 방법 and 구분자 유지 (`keep_delimiter`).
    pub fn convert_text_to_table(
        &mut self, version: DocumentVersion, start: TextPosition, end: TextPosition, delimiter: &crate::TableDelimiter,
        keep_delimiter: bool,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.convert_tabular_text(version, start, end, delimiter, keep_delimiter)
    }

    /// 표를 문자열로; the receipt's caret is at the end of the last row, as in Hangul.
    pub fn convert_table_to_delimited_text(&mut self, version: DocumentVersion, table: TableAddress, delimiter: crate::TableDelimiter) -> Result<EditReceipt, DocumentError> {
        self.host.convert_table_to_text(version, table, &delimiter)
    }

    /// Creates one body table with the requested combined column width and records one edit.
    #[cfg(windows)]
    pub fn prepare_plain_rectangle_cut(&self, version: DocumentVersion, owner: BodyObjectAddress)
        -> Result<crate::PlainRectangleFragment, DocumentError>
    {
        self.host.prepare_plain_rectangle_cut(version, owner)
    }

    #[cfg(windows)]
    pub fn remove_plain_rectangle_for_cut(&mut self, version: DocumentVersion, owner: BodyObjectAddress,
        fragment: &crate::PlainRectangleFragment,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.remove_plain_rectangle_for_cut(version, owner, fragment)
    }

    #[cfg(windows)]
    pub fn extract_plain_rectangle_fragment(&self, version: DocumentVersion, owner: BodyObjectAddress)
        -> Result<crate::PlainRectangleFragment, DocumentError>
    {
        self.host.extract_plain_rectangle_fragment(version, owner)
    }

    #[cfg(windows)]
    pub fn insert_plain_rectangle_fragment(&mut self, version: DocumentVersion, at: TextPosition,
        fragment: &crate::PlainRectangleFragment,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.insert_plain_rectangle_fragment(version, at, fragment)
    }

    pub fn extract_plain_table_fragment(&self, version: DocumentVersion, table: TableAddress)
        -> Result<crate::PlainTableFragment, DocumentError>
    {
        self.host.extract_plain_table_fragment(version, table)
    }

    #[doc(hidden)]
    pub fn insert_legacy_table_after(
        &mut self, version: DocumentVersion, at: TextPosition, values: &[Vec<String>], width: PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_legacy_table_after(version, at, values, width)
    }

    #[cfg(windows)]
    pub fn prepare_plain_table_cut(&self, version: DocumentVersion, table: TableAddress)
        -> Result<crate::PlainTableFragment, DocumentError>
    {
        self.host.prepare_plain_table_cut(version, table)
    }

    #[cfg(windows)]
    pub fn remove_plain_table_for_cut(&mut self, version: DocumentVersion, table: TableAddress,
        fragment: &crate::PlainTableFragment,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.remove_plain_table_for_cut(version, table, fragment)
    }

    pub fn insert_plain_table_fragment(&mut self, version: DocumentVersion, at: TextPosition,
        fragment: &crate::PlainTableFragment,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.insert_plain_table_fragment(version, at, fragment)
    }

    pub fn insert_table_with_width(
        &mut self,
        version: DocumentVersion,
        at: TextPosition,
        rows: u16,
        columns: u16,
        width: PageLength,
    ) -> Result<TableCreationReceipt, DocumentError> {
        self.host.insert_table_with_width(version, at, rows, columns, width)
    }

    /// Creates a table with 표 만들기's 높이 (the whole table's height, shared by its rows) and
    /// 글자처럼 취급, as one undo step.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_table_with_layout(
        &mut self, version: DocumentVersion, at: TextPosition, rows: u16, columns: u16, width: PageLength,
        height: Option<PageLength>, placement: crate::TablePlacement,
    ) -> Result<TableCreationReceipt, DocumentError> {
        self.host.insert_table_with_layout(version, at, rows, columns, width, height, placement)
    }

    pub fn tables(&self, version: DocumentVersion, anchor: Paragraph) -> Result<Vec<TableAddress>, DocumentError> {
        self.host.tables(version, anchor)
    }

    /// Inserts one static PNG in editable body text and records one undo step.
    /// Make a floating body PNG inline at its existing anchor in one history entry.
    pub fn make_body_png_inline(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.make_body_png_inline(version, owner)
    }

    /// Position, stacking and text side of a direct floating body PNG.
    pub fn floating_png_placement(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<crate::floating_picture_editing::FloatingPicturePlacement, DocumentError> {
        self.host.floating_png_placement(version, owner)
    }

    /// Moves, reorders or changes the text side of a direct floating body PNG in one history entry.
    pub fn edit_floating_png(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress,
        edit: crate::floating_picture_editing::FloatingPictureEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.edit_floating_png(version, owner, edit)
    }

    pub(crate) fn record_body_png_inline<P>(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.record_body_png_inline(version, owner, publish)
    }

    /// Read the stored physical size of an inline PNG at the given revision.
    pub fn inline_png_size(&self, version: DocumentVersion, owner: BodyObjectAddress)
        -> Result<(PageLength, PageLength), DocumentError>
    {
        self.host.inline_png_size(version, owner)
    }

    /// Duplicate one supported direct inline PNG at another body paragraph in this document.
    /// The insertion creates an embedded asset and one history entry.
    pub fn duplicate_inline_png(
        &mut self, version: DocumentVersion, page: u32, source: BodyObjectAddress, at: TextPosition,
    ) -> Result<DocumentVersion, DocumentError> {
        if source.anchor == at.paragraph {
            return Err(DocumentError::InvalidRange);
        }
        let png = self.inline_png_for_cut(version, source)?;
        let (width, height) = self.inline_png_size(version, source)?;
        let end = page.checked_add(1).ok_or(DocumentError::InvalidPageRange)?;
        let layout = self.page_layout(version, page..end)?;
        let [page] = layout.pages.as_slice() else { return Err(DocumentError::InvalidPageRange) };
        if page.pictures.len() != 1 || page.pictures[0].owner != Some(source)
            || !page.tables.is_empty() || !page.text_boxes.is_empty() || !page.equations.is_empty()
            || page.basic_rectangle.is_some() || page.basic_rectangle_pair.is_some() || page.basic_rectangle_triple.is_some()
            || !page.basic_rectangle_set.is_empty()
        {
            return Err(DocumentError::Unsupported);
        }
        self.insert_inline_png(version, at, width, height, &png)
    }

    pub fn check_png_body_page_source(
        &self, version: DocumentVersion, page: u32, owner: BodyObjectAddress,
    ) -> Result<(), DocumentError> {
        let source = self.host.inspect_png_body_page(version, page, owner)?;
        if source.text().encode_utf16().count() > 512 { return Err(DocumentError::Unsupported); }
        Ok(())
    }

    /// Check whether a PNG page can be captured for a two-paragraph cross-tab transfer.
    pub fn check_rowless_png_page_transfer_source(
        &self, version: DocumentVersion, page: u32, owner: BodyObjectAddress,
    ) -> Result<(), DocumentError> {
        if self.host.export_png_page_transfer(version, page, owner)?.is_two_paragraph() {
            Ok(())
        } else {
            Err(DocumentError::Unsupported)
        }
    }

    pub fn preview_png_body_page_append(
        &self, version: DocumentVersion, page: u32, owner: BodyObjectAddress, at: TextPosition,
    ) -> Result<PngBodyPageAppendPreview, DocumentError> {
        let source = self.host.inspect_png_body_page(version, page, owner)?;
        let count = self.page_layout(version, page..page + 1)?.total_pages as usize;
        if at.paragraph.section != source.section()
            || at.paragraph.index.checked_add(1) != Some(count)
            || self.paragraph(version, at.paragraph)?.len() != at.byte
        {
            return Err(DocumentError::InvalidRange);
        }
        Ok(PngBodyPageAppendPreview { owner: self.host_identity(), version, at, source })
    }

    pub fn append_png_body_page(&mut self, approved: PngBodyPageAppendPreview) -> Result<EditReceipt, DocumentError> {
        if !Arc::ptr_eq(&approved.owner, &self.identity) { return Err(DocumentError::StaleVersion); }
        self.host.append_png_body_page(approved.version, &approved.source, approved.at)
    }

    pub fn preview_png_body_page_transfer(
        &self, source: DocumentVersion, page: u32, owner: BodyObjectAddress,
        destination: DocumentVersion, at: TextPosition,
    ) -> Result<PngBodyPageTransferPreview, DocumentError> {
        if source.document == destination.document { return Err(DocumentError::InvalidRange); }
        self.preview_png_body_page_transfer_from(self, source, page, owner, destination, at)
    }

    pub fn preview_png_body_page_transfer_from(
        &self, origin: &Jueony, source: DocumentVersion, page: u32, owner: BodyObjectAddress,
        destination: DocumentVersion, at: TextPosition,
    ) -> Result<PngBodyPageTransferPreview, DocumentError> {
        if Arc::ptr_eq(&origin.identity, &self.identity) && source.document == destination.document {
            return Err(DocumentError::InvalidRange);
        }
        let evidence = origin.host.export_png_page_transfer(source, page, owner)?;
        let count = self.page_layout(destination, 0..1)?.total_pages as usize;
        if at.paragraph.section != 0 || at.paragraph.index.checked_add(1) != Some(count)
            || self.paragraph(destination, at.paragraph)?.len() != at.byte
        {
            return Err(DocumentError::InvalidRange);
        }
        self.host.check_png_page_transfer_target(destination, &evidence, at)?;
        Ok(PngBodyPageTransferPreview {
            identity: self.host_identity(), source_identity: origin.host_identity(), source, page, owner, destination, at, evidence,
        })
    }

    pub fn append_png_body_page_transfer(&mut self, approval: PngBodyPageTransferPreview) -> Result<EditReceipt, DocumentError> {
        if !Arc::ptr_eq(&approval.identity, &self.identity) { return Err(DocumentError::StaleVersion); }
        if !Arc::ptr_eq(&approval.source_identity, &self.identity) { return Err(DocumentError::StaleVersion); }
        let current = self.host.export_png_page_transfer(approval.source, approval.page, approval.owner)?;
        if current != approval.evidence { return Err(DocumentError::StaleVersion); }
        self.host.append_png_page_transfer(approval.destination, &approval.evidence, approval.at)
    }

    pub fn append_png_body_page_transfer_from(
        &mut self, origin: &Jueony, approval: PngBodyPageTransferPreview,
    ) -> Result<EditReceipt, DocumentError> {
        if !Arc::ptr_eq(&approval.identity, &self.identity)
            || !Arc::ptr_eq(&approval.source_identity, &origin.identity)
        {
            return Err(DocumentError::StaleVersion);
        }
        let current = origin.host.export_png_page_transfer(approval.source, approval.page, approval.owner)?;
        if current != approval.evidence { return Err(DocumentError::StaleVersion); }
        self.host.append_png_page_transfer(approval.destination, &approval.evidence, approval.at)
    }

    pub fn inline_png_for_cut(&self, version: DocumentVersion, owner: BodyObjectAddress) -> Result<Vec<u8>, DocumentError> {
        self.host.inline_png_for_cut(version, owner)
    }

    pub fn remove_cut_inline_png(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress, png: &[u8],
    ) -> Result<EditReceipt, DocumentError> {
        self.host.remove_cut_inline_png(version, owner, png)
    }

    /// Capture the exact physical page, owner, and stored Rectangle extents.
    pub fn rectangle_selection(
        &self, version: DocumentVersion, page: u32, owner: BodyObjectAddress,
    ) -> Result<crate::RectangleSelection, DocumentError> {
        self.host.rectangle_selection(version, page, owner)
    }

    /// Change one axis of a captured Rectangle and create one history entry.
    /// Apply both stored extents to the selected body rectangle as one edit.
    pub fn resize_rectangle(
        &mut self, selection: crate::RectangleSelection, size: (PageLength, PageLength),
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.resize_rectangle(selection, size)
    }

    pub(crate) fn resize_rectangle_with_recording<P>(
        &mut self, selection: crate::RectangleSelection, size: (PageLength, PageLength),
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.resize_rectangle_with_recording(selection, size, publish)
    }

    pub fn resize_rectangle_axis(
        &mut self, selection: crate::RectangleSelection, axis: crate::RectangleAxis, extent: PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.resize_rectangle_axis(selection, axis, extent)
    }

    pub(crate) fn resize_rectangle_axis_with_recording<P>(
        &mut self, selection: crate::RectangleSelection, axis: crate::RectangleAxis, extent: PageLength,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.resize_rectangle_axis_with_recording(selection, axis, extent, publish)
    }

    /// Resize one inline PNG. A size change creates one history entry.
    pub fn resize_inline_png(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress, size: (PageLength, PageLength),
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.resize_inline_png(version, owner, size)
    }

    pub(crate) fn resize_inline_png_with_recording<P>(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress, size: (PageLength, PageLength),
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.resize_inline_png_with_recording(version, owner, size, publish)
    }

    #[cfg(windows)]
    #[doc(hidden)]
    pub fn replace_inline_equation_script(
        &mut self, version: DocumentVersion, format: DocumentFormat, page: u32,
owner: BodyObjectAddress, original: &str, script: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_inline_equation_script(version, format, page, owner, original, script)
    }

    /// 수식 at `byte` of a body, table cell, text box, 머리말/꼬리말, note or nested cell paragraph,
    /// as one undo step. The new version and the equation's control index.
    pub fn insert_equation_in(
        &mut self, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize, script: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.insert_equation_in(version, place, byte, script)
    }

    /// 수식 고치기 on the equation at `path`, wherever it is, as one undo step; `None` deletes it.
    pub fn set_equation_script(
        &mut self, version: DocumentVersion, path: &crate::ObjectPath, script: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_equation_script(version, path, script)
    }

    /// A new 차트 or 글맵시 of `size` (width and height in HWPUNIT) where text goes, as one undo
    /// step. The new version and the object's control index.
    pub fn insert_drawn_content(
        &mut self, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize, content: &crate::DrawnContent, size: (u32, u32),
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.insert_drawn_content(version, place, byte, content, size)
    }

    /// The 차트 or 글맵시 at `path` becomes `content`, as one undo step; what does not differ stays
    /// as the program that made it wrote it.
    pub fn set_drawn_content(
        &mut self, version: DocumentVersion, path: &crate::ObjectPath, content: &crate::DrawnContent,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_drawn_content(version, path, content)
    }

    /// The 차트 or 글맵시 at `path`.
    pub fn drawn_content(&self, version: DocumentVersion, path: &crate::ObjectPath) -> Option<crate::DrawnContent> {
        self.host.drawn_content(version, path)
    }

    /// The text of a rectangle of cells by row and column.
    pub fn cells_text(&self, version: DocumentVersion, at: &crate::cell_looks::CellsRange) -> Result<Vec<Vec<String>>, DocumentError> {
        self.host.cells_text(version, at)
    }

    pub fn equation_script(&self, version: DocumentVersion, path: &crate::ObjectPath) -> Option<String> {
        self.host.equation_script(version, path)
    }

    /// The equations right at `byte` of a paragraph, in order.
    pub fn equations_at(&self, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize) -> Vec<crate::ObjectPath> {
        self.host.equations_at(version, place, byte)
    }

    pub fn insert_clipboard_equation(
        &mut self, version: DocumentVersion, at: TextPosition, format: DocumentFormat, script: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_clipboard_equation(version, at, format, script)
    }

    pub fn insert_inline_png(
        &mut self, version: DocumentVersion, at: TextPosition, width: PageLength, height: PageLength, png: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_inline_png(version, at, width, height, png)
    }

    pub fn body_notes(
        &self, version: DocumentVersion, anchor: Paragraph,
    ) -> Result<Vec<crate::note_editing::BodyNoteAddress>, DocumentError> {
        self.host.body_notes(version, anchor)
    }

    pub fn body_note_text(
        &self, version: DocumentVersion, address: crate::note_editing::BodyNoteAddress,
    ) -> Result<&str, DocumentError> {
        self.host.body_note_text(version, address)
    }

    /// Read exactly two verified paragraphs of a root footnote on the displayed page.
    pub fn two_paragraph_footnote_view(
        &self, version: DocumentVersion, page: u32, address: crate::note_editing::BodyNoteAddress,
    ) -> Result<Option<String>, DocumentError> {
        self.host.two_paragraph_footnote_view(version, page, address)
    }

    /// Read three verified paragraphs of the sole root footnote on the displayed page.
    pub fn three_paragraph_footnote_view(
        &self, version: DocumentVersion, page: u32, address: crate::note_editing::BodyNoteAddress,
    ) -> Result<String, DocumentError> {
        self.host.three_paragraph_footnote_view(version, page, address)
    }

    /// Read four verified paragraphs of the sole root footnote on the displayed page.
    pub fn extended_root_footnote_view(&self, version: DocumentVersion, page: u32, address: crate::note_editing::BodyNoteAddress) -> Result<String, DocumentError> {
        self.host.extended_root_footnote_view(version, page, address)
    }

    /// Reads every footnote drawn on `page` that a paragraph of a direct,
    /// unmerged, unprotected table cell owns, in page order, when every
    /// footnote on the page, of a cell or of the body, is drawn whole there.
    pub fn page_cell_footnote_views(
        &self, version: DocumentVersion, page: u32,
    ) -> Result<Vec<crate::note_editing::CellFootnoteView>, DocumentError> {
        self.host.page_cell_footnote_views(version, page)
    }

    /// Every footnote of a cell of a table inside a table cell drawn on `page`, in page order:
    /// its cell paragraph and the byte of its mark there.
    pub fn page_nested_cell_footnotes(
        &self, version: DocumentVersion, page: u32,
    ) -> Result<Vec<(crate::NestedCellAddress, usize)>, DocumentError> {
        self.host.page_nested_cell_footnotes(version, page)
    }

    /// Reads every footnote drawn whole on `page` that a body text box owns
    /// as its only footnote, in page order, when the page's footnotes pass
    /// the same page proof as cell footnotes.
    pub fn page_text_box_footnote_views(
        &self, version: DocumentVersion, page: u32,
    ) -> Result<Vec<crate::note_editing::TextBoxFootnoteView>, DocumentError> {
        self.host.page_text_box_footnote_views(version, page)
    }

    pub fn four_paragraph_footnote_view(
        &self, version: DocumentVersion, page: u32, address: crate::note_editing::BodyNoteAddress,
    ) -> Result<String, DocumentError> {
        self.host.four_paragraph_footnote_view(version, page, address)
    }

    pub(crate) fn body_note_view_text(
        &self, version: DocumentVersion, address: crate::note_editing::BodyNoteAddress,
    ) -> Result<&str, DocumentError> {
        self.host.body_note_view_text(version, address)
    }

    pub fn add_body_note(&mut self, version: DocumentVersion, at: TextPosition, kind: BodyNoteKind) -> Result<BodyNoteCreationReceipt, DocumentError> {
        self.host.add_body_note(version, at, kind)
    }

    /// 각주 (Ctrl+N,N) or 미주 (Ctrl+N,E) at a table cell caret, a merged cell's included, as
    /// Hangul 2024 puts either there (12-17), as one undo step.
    pub fn add_cell_note(&mut self, version: DocumentVersion, at: crate::CellTextPosition, kind: BodyNoteKind) -> Result<DocumentVersion, DocumentError> {
        self.host.add_cell_note(version, at, kind)
    }

    /// Typing with the cell caret on the back side of the 각주/미주 mark at `at`: `text` goes after
    /// the mark, as one undo step; returns the caret after the text.
    pub fn type_after_cell_note(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, text: &str,
    ) -> Result<(DocumentVersion, crate::CellTextPosition), DocumentError> {
        self.host.type_after_cell_note(version, at, text)
    }

    /// The cell caret drawn in front of and after the 각주/미주 mark at `at` (Hangul 2024 has a
    /// caret place on each side of it, 12-17).
    pub fn cell_note_caret_sides(
        &self, version: DocumentVersion, at: crate::CellTextPosition,
    ) -> Result<Option<(crate::BodyCaretRect, crate::BodyCaretRect)>, DocumentError> {
        self.host.cell_note_caret_sides(version, at)
    }

    /// Takes away the 각주/미주 whose mark stands right after a table cell caret (Delete in front
    /// of it), as one undo step; the text stays.
    pub fn delete_cell_note(&mut self, version: DocumentVersion, at: crate::CellTextPosition) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_cell_note(version, at)
    }

    /// The first paragraph's text of the 각주/미주 whose mark stands at a table cell caret.
    pub fn cell_note_text(&self, version: DocumentVersion, at: crate::CellTextPosition) -> Result<String, DocumentError> {
        self.host.cell_note_text(version, at)
    }

    /// Replaces `bytes` of the text of the 각주/미주 at a table cell caret, as one undo step
    /// (Hangul 2024 takes the caret into a note put in a cell to type it, 12-17/12-18).
    pub fn replace_cell_note_text(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_cell_note_text(version, at, bytes, replacement)
    }

    /// The 각주/미주 marks of a table cell paragraph: the caret byte in front of each and its kind.
    pub fn cell_notes(&self, version: DocumentVersion, paragraph: crate::CellParagraph) -> Result<Vec<(usize, BodyNoteKind)>, DocumentError> {
        self.host.cell_notes(version, paragraph)
    }

    /// The 각주/미주 marks of a cell paragraph of a table inside a table cell: the caret byte in
    /// front of each and its kind.
    pub fn nested_cell_notes(&self, version: DocumentVersion, address: &crate::NestedCellAddress) -> Result<Vec<(usize, BodyNoteKind)>, DocumentError> {
        self.host.nested_cell_notes(version, address)
    }

    /// 각주 (Ctrl+N,N) or 미주 (Ctrl+N,E) at a caret byte of a cell of a table inside a table cell,
    /// as Hangul 2024 puts either there (12-18), as one undo step; gives the caret byte, in front
    /// of the new mark.
    pub fn add_nested_cell_note(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, kind: BodyNoteKind, after_overlap: bool,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.add_nested_cell_note(version, address, at, kind, after_overlap)
    }

    /// Typing with the nested cell caret on the back side of the 각주/미주 mark at byte `at`: the
    /// text goes after it, as one undo step; gives the caret byte after the text.
    pub fn type_after_nested_cell_note(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, text: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.type_after_nested_cell_note(version, address, at, text)
    }

    /// The first paragraph's text of the 각주/미주 whose mark stands at byte `at` of a nested cell
    /// paragraph.
    pub fn nested_cell_note_text(&self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize) -> Result<String, DocumentError> {
        self.host.nested_cell_note_text(version, address, at)
    }

    /// Replaces `bytes` of the text of the 각주/미주 at byte `at` of a nested cell paragraph, as one
    /// undo step.
    pub fn replace_nested_cell_note_text(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize, bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_nested_cell_note_text(version, address, at, bytes, replacement)
    }

    /// Takes away the 각주/미주 whose mark stands at byte `at` of a nested cell paragraph, as one
    /// undo step; the text stays.
    pub fn delete_nested_cell_note(&mut self, version: DocumentVersion, address: &crate::NestedCellAddress, at: usize) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_nested_cell_note(version, address, at)
    }

    /// Enter at byte `at` of a cell paragraph of a table inside a table cell, plain or holding
    /// 각주/미주 marks, as one undo step: a mark at the caret goes into the new paragraph from its
    /// front side and stays from its back side.
    pub fn split_nested_cell_paragraph(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, bytes: std::ops::Range<usize>, after_mark: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.split_nested_cell_paragraph(version, address, bytes, after_mark)
    }

    /// The caret drawn on each side of the 각주/미주 mark drawn at `caret`.
    pub fn note_mark_caret_sides(
        &self, version: DocumentVersion, caret: crate::BodyCaretRect,
    ) -> Result<Option<(crate::BodyCaretRect, crate::BodyCaretRect)>, DocumentError> {
        self.host.note_mark_caret_sides(version, caret)
    }

    /// [`Self::type_nested_cell_text`] keeping a 각주/미주 mark at the start of `bytes` (the
    /// character after it erased).
    pub fn type_nested_cell_text_after_marks(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.type_nested_cell_text_after_marks(version, address, bytes, replacement)
    }

    /// Navigate between body-owned notes of the same kind without changing the document version.
    pub fn adjacent_body_note(
        &self, version: DocumentVersion, from: crate::note_editing::BodyNoteAddress, forward: bool,
    ) -> Result<Option<crate::note_editing::BodyNoteAddress>, DocumentError> {
        self.host.adjacent_body_note(version, from, forward)
    }

    pub fn page_direct_footnote_style_alignment(
        &self, version: DocumentVersion, page: u32, id: u8,
    ) -> Result<crate::note_editing::FootnoteStyleAlignment, DocumentError> {
        self.host.page_direct_footnote_style_alignment(version, page, id)
    }

    pub fn set_direct_footnote_style_alignment(
        &mut self, version: DocumentVersion, target: crate::note_editing::FootnoteStyleAlignment, value: crate::ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_direct_footnote_style_alignment(version, target, value)
    }

    pub fn body_note_return_position(
        &self, version: DocumentVersion, address: crate::note_editing::BodyNoteAddress,
    ) -> Result<TextPosition, DocumentError> {
        self.host.body_note_return_position(version, address)
    }

    pub fn replace_body_note_text(
        &mut self, request: crate::note_editing::ReplaceBodyNoteText<'_>,
    ) -> Result<crate::note_editing::BodyNoteEditReceipt, DocumentError> {
        self.host.replace_body_note_text(request)
    }

    /// 글자 바꾸기 in a 각주/미주 box: `text` replaces the note paragraph character for character
    /// (the same count, each of the same UTF-16 length), each keeping its shape, as one undo step.
    pub fn replace_body_note_characters(
        &mut self, version: DocumentVersion, address: crate::note_editing::BodyNoteAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_body_note_characters(version, address, text)
    }

    pub fn cell_input_field(&self, version: DocumentVersion, address: crate::field_editing::CellInputFieldAddress) -> Result<crate::field_editing::CellInputField<'_>, DocumentError> {
        self.host.cell_input_field(version, address)
    }

    pub fn body_fields(&self, version: DocumentVersion) -> Result<Vec<BodyField>, DocumentError> {
        self.host.body_fields(version)
    }

    /// Body control codes with Hangul's names, for 보기 > 조판 부호.
    pub fn control_marks(&self, version: DocumentVersion) -> Result<Vec<(TextPosition, &'static str)>, DocumentError> {
        self.host.control_marks(version)
    }

    /// Empty body 누름틀 positions and the prompt text Hangul draws in their place.
    pub fn empty_field_guides(&self, version: DocumentVersion) -> Result<Vec<(TextPosition, String)>, DocumentError> {
        self.host.empty_field_guides(version)
    }

    /// The same in the cells of body tables.
    pub fn empty_cell_field_guides(&self, version: DocumentVersion) -> Result<Vec<(CellTextPosition, String)>, DocumentError> {
        self.host.empty_cell_field_guides(version)
    }

    pub(crate) fn body_field_view_text(&self, version: DocumentVersion, address: BodyFieldAddress) -> Result<&str, DocumentError> {
        self.host.body_field_view_text(version, address)
    }

    pub fn replace_body_field_value(
        &mut self, version: DocumentVersion, address: BodyFieldAddress, value: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_body_field_value(version, address, value)
    }

    pub fn body_bookmarks(&self, version: DocumentVersion) -> Result<Vec<BodyBookmark>, DocumentError> {
        self.host.body_bookmarks(version)
    }

    pub fn add_body_bookmark(
        &mut self, version: DocumentVersion, at: TextPosition, name: &str,
    ) -> Result<BodyBookmarkReceipt, DocumentError> {
        self.host.add_body_bookmark(version, at, name)
    }

    pub fn rename_body_bookmark(
        &mut self, version: DocumentVersion, address: BodyBookmarkAddress, name: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.rename_body_bookmark(version, address, name)
    }

    pub fn delete_body_bookmark(
        &mut self, version: DocumentVersion, address: BodyBookmarkAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_body_bookmark(version, address)
    }

    /// Every memo, 각주/미주 and 양식 개체 of the body, table cells and text boxes.
    pub fn annotations(&self, version: DocumentVersion) -> Result<crate::annotations::Annotations, DocumentError> {
        self.host.annotations(version)
    }

    /// The memos and 양식 개체 on a page, with where they are drawn.
    pub fn page_annotations(&self, version: DocumentVersion, page: u32) -> Result<crate::annotations::PageAnnotations, DocumentError> {
        self.host.page_annotations(version, page)
    }

    pub fn form_font(
        &self, version: DocumentVersion, place: &crate::annotations::ControlPlace,
    ) -> Result<Option<crate::annotations::FormFont>, DocumentError> {
        self.host.form_font(version, place)
    }

    /// One change to memos, notes or form objects, as one undo step.
    pub fn edit_annotation(
        &mut self, version: DocumentVersion, edit: &crate::annotations::AnnotationEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.edit_annotation(version, edit)
    }

    pub fn body_memos(&self, version: DocumentVersion) -> Result<Vec<BodyMemo>, DocumentError> {
        self.host.body_memos(version)
    }

    pub fn update_body_memo(
        &mut self, version: DocumentVersion, address: BodyMemoAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.update_body_memo(version, address, text)
    }

    pub fn delete_body_memo(&mut self, version: DocumentVersion, address: BodyMemoAddress) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_body_memo(version, address)
    }

    pub fn header_footers(&self, version: DocumentVersion, section: usize) -> Result<Vec<HeaderFooterAddress>, DocumentError> {
        self.host.header_footers(version, section)
    }

    pub fn page_header_footer(
        &self, version: DocumentVersion, page: u32, kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterAddress>, DocumentError> {
        self.host.page_header_footer(version, page, kind)
    }

    /// Creates a header or footer holding one of the 머리말/꼬리말 마당 layouts.
    /// Creates an empty header or footer whose control stands in the paragraph `anchor`: it
    /// applies from that page on, as one made at the caret does in Hangul.
    pub fn create_header_footer_in(
        &mut self, version: DocumentVersion, anchor: Paragraph, kind: HeaderFooterKind, pages: HeaderFooterPages,
    ) -> Result<HeaderFooterReceipt, DocumentError> {
        self.host.create_header_footer_in(version, anchor, kind, pages)
    }

    pub fn create_header_footer_from_template(
        &mut self, version: DocumentVersion, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages,
        template: HeaderFooterTemplate,
    ) -> Result<HeaderFooterReceipt, DocumentError> {
        self.host.create_header_footer_from_template(version, section, kind, pages, template)
    }

    /// Creates one empty header or footer directly declared by the selected section.
    pub fn create_header_footer(
        &mut self, version: DocumentVersion, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages,
    ) -> Result<HeaderFooterReceipt, DocumentError> {
        self.host.create_header_footer(version, section, kind, pages)
    }

    pub fn body_object_owners(
        &self, version: DocumentVersion, anchor: Paragraph, story: BodyObjectStory,
    ) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        self.host.body_object_owners(version, anchor, story)
    }

    pub fn body_object_text(
        &self, version: DocumentVersion, owner: BodyObjectAddress, story: BodyObjectStory, paragraph: usize,
    ) -> Result<&str, DocumentError> {
        self.host.body_object_text(version, owner, story, paragraph)
    }

    #[cfg(windows)]
    #[doc(hidden)]
    pub fn replace_group_text_line(
        &mut self, version: DocumentVersion, point: (f64, f64), hit: &crate::DirectGroupTextHit,
        original: &str, replacement: &str, preflight: bool,
    ) -> Result<(DocumentVersion, bool), DocumentError> {
        self.host.replace_group_text_line(version, point, hit, original, replacement, preflight)
    }

    /// Replaces the line of a text box two group levels below a root body group; `preflight`
    /// checks the change on a same-format copy without touching the document.
    #[cfg(windows)]
    #[doc(hidden)]
    pub fn replace_nested_group_text_line(
        &mut self, version: DocumentVersion, point: (f64, f64), hit: &crate::NestedGroupTextHit,
        original: &str, replacement: &str, preflight: bool,
    ) -> Result<(DocumentVersion, bool), DocumentError> {
        self.host.replace_nested_group_text_line(version, point, hit, original, replacement, preflight)
    }

    /// Replaces the line of a text box three or more group levels below a root body group;
    /// `preflight` checks the change on a same-format copy without touching the document.
    #[cfg(windows)]
    #[doc(hidden)]
    pub fn replace_deep_group_text_line(
        &mut self, version: DocumentVersion, point: (f64, f64), hit: &crate::DeepGroupTextHit,
        original: &str, replacement: &str, preflight: bool,
    ) -> Result<(DocumentVersion, bool), DocumentError> {
        self.host.replace_deep_group_text_line(version, point, hit, original, replacement, preflight)
    }

    pub fn replace_body_object_text(
        &mut self, request: ReplaceBodyObjectText<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_body_object_text(request)
    }

    /// One paragraph of a text box in a cell paragraph of a direct body table.
    pub fn cell_text_box_text(
        &self, version: DocumentVersion, owner: crate::CellTextBoxAddress, paragraph: usize,
    ) -> Result<&str, DocumentError> {
        self.host.cell_text_box_text(version, owner, paragraph)
    }

    /// Replaces a UTF-8 range in one plain paragraph of a cell text box and records one edit if it changes.
    pub fn replace_cell_text_box_text(
        &mut self, version: DocumentVersion, owner: crate::CellTextBoxAddress, paragraph: usize,
        bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_cell_text_box_text(version, owner, paragraph, bytes, replacement)
    }

    pub fn header_footer_text(&self, version: DocumentVersion, address: HeaderFooterAddress) -> Result<&str, DocumentError> {
        self.host.header_footer_text(version, address)
    }

    /// Replaces one existing direct header or footer and records one history entry if it changes.
    pub fn direct_page_header_footer(
        &self, version: DocumentVersion, page: u32, kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterAddress>, DocumentError> {
        self.host.direct_page_header_footer(version, page, kind)
    }

    #[doc(hidden)]
    pub fn two_paragraph_header_footer(
        &self, version: DocumentVersion, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, [[u8; 32]; 2])> {
        self.host.two_paragraph_header_footer(version, page, address)
    }

    #[doc(hidden)]
    pub fn header_footer_form(
        &self, version: DocumentVersion, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, Vec<[u8; 32]>)> {
        self.host.header_footer_form(version, page, address)
    }

    /// Reads two to sixteen fully rendered plain paragraphs of the page's
    /// header or footer, read-only, with each paragraph's format digest.
    #[doc(hidden)]
    pub fn header_footer_view(
        &self, version: DocumentVersion, page: u32, address: HeaderFooterAddress,
    ) -> Option<(String, Vec<[u8; 32]>)> {
        self.host.header_footer_view(version, page, address)
    }

    /// Reads what identifies a root footnote as a story. Regenerated paragraph
    /// record identities are returned as provenance apart from that evidence.
    #[cfg(windows)]
    pub fn root_footnote_story_evidence(
        &self, version: DocumentVersion, address: crate::note_editing::BodyNoteAddress,
    ) -> Option<crate::story_evidence::StoryEvidence> {
        self.host.root_footnote_story_evidence(version, address)
    }

    /// Reads what identifies a declared header or footer as a story.
    #[cfg(windows)]
    pub fn header_footer_story_evidence(
        &self, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Option<crate::story_evidence::StoryEvidence> {
        self.host.header_footer_story_evidence(version, address)
    }

    pub(crate) fn direct_story_form(&self, version: DocumentVersion) -> Result<crate::adapters::form_projection::StoryFormProjection, DocumentError> {
        self.host.direct_story_form(version)
    }

    /// Proves on a same-format shadow copy that a floating PNG can be placed inline. `saved` is the
    /// encoded revision and `text` its anchor paragraph, both read from this editor.
    pub(crate) fn prove_inline_png_placement(
        &self, saved: &[u8], format: DocumentFormat, owner: BodyObjectAddress,
        shown_png: &[u8], shown_bounds: [f64; 4], text: &str,
    ) -> Option<crate::contracts::InlinePngPlacementProof> {
        self.host.prove_inline_png_placement(saved, format, owner, shown_png, shown_bounds, text)
    }

    /// The identity of a bound document's original file, for pinning its recovery scope with
    /// `RecoveryScopePin`. The file is checked against its binding first.
    #[cfg(windows)]
    pub fn recovery_scope_key(&self, version: DocumentVersion) -> Result<crate::RecoveryScopeKey, FileError> {
        self.host.recovery_scope_key(version)
    }

    /// Saves the bound plain original as a password-protected original at the same path and
    /// removes its plain drafts, inside the recovery scope pinned for that original. On success the
    /// plain document is closed; open the file again as a protected file. Returns the receipt and
    /// how many plain drafts were removed.
    #[cfg(windows)]
    pub fn convert_to_protected_original(
        &mut self, version: DocumentVersion, password: &[u8], confirmation: &[u8], scope: &mut crate::RecoveryScopePin,
    ) -> Result<(SaveReceipt, usize), crate::ProtectedConversionError> {
        self.host.convert_to_protected_original(version, password, confirmation, scope)
    }

    pub fn delete_header_footer(
        &mut self, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.delete_header_footer(version, address)
    }

    pub fn header_footer_alignment(
        &self, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Result<crate::ParagraphAlignment, DocumentError> {
        self.host.header_footer_alignment(version, address)
    }

    pub fn direct_odd_header_style_alignment(
        &self, version: DocumentVersion, address: HeaderFooterAddress, id: u8,
    ) -> Result<(u16, crate::ParagraphAlignment), DocumentError> {
        self.host.direct_odd_header_style_alignment(version, address, id)
    }

    pub fn set_direct_odd_header_style_alignment(
        &mut self, version: DocumentVersion, address: HeaderFooterAddress, id: u8, shape: u16,
        value: crate::ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_direct_odd_header_style_alignment(version, address, id, shape, value)
    }

    pub fn center_header_footer(
        &mut self, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.center_header_footer(version, address)
    }

    pub fn header_footer_bold(&self, version: DocumentVersion, address: HeaderFooterAddress) -> Result<bool, DocumentError> {
        self.host.header_footer_bold(version, address)
    }

    pub fn bold_header_footer(
        &mut self, version: DocumentVersion, address: HeaderFooterAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.bold_header_footer(version, address)
    }

    pub fn replace_header_footer_text(&mut self, request: ReplaceHeaderFooterText<'_>) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_header_footer_text(request)
    }

    /// 글자 바꾸기 in a 머리말/꼬리말 box: `text` replaces the story paragraph character for character
    /// (the same count, each of the same UTF-16 length), each keeping its shape, as one undo step.
    pub fn replace_header_footer_characters(
        &mut self, version: DocumentVersion, address: HeaderFooterAddress, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_header_footer_characters(version, address, text)
    }

    /// Changes text in a supported single-line story without altering its stored character shape.
    pub fn replace_single_line_header_footer_text(&mut self, request: ReplaceHeaderFooterText<'_>) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_single_line_header_footer_text(request)
    }

    pub(crate) fn replace_header_footer_form_text(
        &mut self, page: u32, paragraph: usize, request: ReplaceHeaderFooterText<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_header_footer_form_text(page, paragraph, request)
    }

    /// Inserts a blank row before the given index, or appends it at the old row count.
    pub fn can_delete_table_strip(&self, version: DocumentVersion, cell: CellParagraph, by_row: bool) -> bool {
        self.host.can_delete_table_strip(version, cell, by_row)
    }

    pub fn delete_table_strip(
        &mut self, version: DocumentVersion, cell: CellParagraph, by_row: bool,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        self.host.delete_table_strip(version, cell, by_row)
    }

    /// Deletes one verified empty row before the bottom row of a flat body table.
    pub fn delete_empty_table_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        self.host.delete_empty_table_row(version, table, row)
    }

    pub fn delete_repeated_first_body_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        self.host.delete_repeated_first_body_row(version, table, row)
    }

    pub fn delete_empty_first_title_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        self.host.delete_empty_first_title_row(version, table, row)
    }

    /// Deletes the verified last empty heading row of a single-page repeating table.
    pub fn delete_empty_last_title_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        self.host.delete_empty_last_title_row(version, table, row)
    }

    /// Deletes one verified empty column before the rightmost column of a flat body table.
    pub fn delete_empty_table_column(
        &mut self, version: DocumentVersion, table: TableAddress, column: u16,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        self.host.delete_empty_table_column(version, table, column)
    }

    /// Edits one row or column of a one-page table whose merged cells tile its grid exactly.
    /// Merged cells across the edited row or column grow or shrink with it.
    pub fn edit_merged_table_grid(
        &mut self, version: DocumentVersion, table: TableAddress, edit: crate::model::MergedTableEdit,
    ) -> Result<(DocumentVersion, crate::TableDimensions), DocumentError> {
        self.host.edit_merged_table_grid(version, table, edit)
    }

    pub fn can_join_table_with_next(&self, version: DocumentVersion, front: TableAddress, rear: TableAddress) -> bool {
        self.host.can_join_table_with_next(version, front, rear)
    }

    /// Joins explicitly addressed adjacent HWPX tables in one history entry.
    pub fn join_table_with_next(
        &mut self, version: DocumentVersion, front: TableAddress, rear: TableAddress,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.join_table_with_next(version, front, rear)
    }

    /// Splits the supported HWPX table as one history entry and returns the rear table address.
    pub fn split_table_at_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<(DocumentVersion, TableAddress), DocumentError> {
        self.host.split_table_at_row(version, table, row)
    }

    /// 표 나누기 of the table that is control `control` of cell paragraph `holder`, as one history
    /// entry. Returns the new version and the cell paragraph whose only control is the new table.
    pub fn split_nested_table_at_row(
        &mut self, version: DocumentVersion, holder: crate::CellParagraph, control: usize, row: u16,
    ) -> Result<(DocumentVersion, crate::CellParagraph), DocumentError> {
        self.host.split_nested_table_at_row(version, holder, control, row)
    }

    /// 표 나누기 of the table that is control `control` of the cell paragraph `holder`, any number
    /// of tables deep, as one history entry. Returns the new version and the cell paragraph whose
    /// only control is the new table.
    pub fn split_table_in_nested_cell(
        &mut self, version: DocumentVersion, holder: &crate::NestedCellAddress, control: usize, row: u16,
    ) -> Result<(DocumentVersion, crate::NestedCellAddress), DocumentError> {
        self.host.split_table_in_nested_cell(version, holder, control, row)
    }

    pub fn insert_table_row(
        &mut self,
        version: DocumentVersion,
        table: TableAddress,
        row: u16,
    ) -> Result<TableRowReceipt, DocumentError> {
        self.host.insert_table_row(version, table, row)
    }

    /// Inserts an empty row in a simple one-page body table. The index may append a row.
    pub fn insert_simple_table_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<TableRowReceipt, DocumentError> {
        self.host.insert_simple_table_row(version, table, row)
    }

    /// Inserts a blank row before the first body row of a repeat-title table.
    pub fn insert_repeated_first_body_row(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
    ) -> Result<TableRowReceipt, DocumentError> {
        self.host.insert_repeated_first_body_row(version, table, row)
    }

    pub fn insert_first_repeated_title_row(
        &mut self, version: DocumentVersion, table: TableAddress,
    ) -> Result<TableRowReceipt, DocumentError> {
        self.host.insert_first_repeated_title_row(version, table)
    }

    pub fn insert_last_repeated_title_row(
        &mut self, version: DocumentVersion, table: TableAddress,
    ) -> Result<TableRowReceipt, DocumentError> {
        self.host.insert_last_repeated_title_row(version, table)
    }

    pub fn insert_before_last_repeated_title_row(
        &mut self, version: DocumentVersion, table: TableAddress, selected_row: u16,
    ) -> Result<TableRowReceipt, DocumentError> {
        self.host.insert_before_last_repeated_title_row(version, table, selected_row)
    }

    pub(crate) fn insert_simple_table_row_with_recording<P>(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.insert_simple_table_row_with_recording(version, table, row, publish)
    }

    pub(crate) fn insert_table_column_with_recording<P>(
        &mut self, version: DocumentVersion, table: TableAddress, column: u16, side: TableColumnSide,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.insert_table_column_with_recording(version, table, column, side, publish)
    }

    pub(crate) fn delete_empty_table_column_with_recording<P>(
        &mut self, version: DocumentVersion, table: TableAddress, column: u16,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.delete_empty_table_column_with_recording(version, table, column, publish)
    }

    pub(crate) fn delete_empty_table_row_with_recording<P>(
        &mut self, version: DocumentVersion, table: TableAddress, row: u16,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.delete_empty_table_row_with_recording(version, table, row, publish)
    }

    #[doc(hidden)]
    pub fn stored_formula_parts(&self, version: DocumentVersion, source: CellParagraph) -> Option<(&str, &str, &str)> {
        self.host.stored_formula_parts(version, source)
    }

    /// Preview the resolved expressions without writing any formula fields.
    pub fn preview_table_formulas(
        &self, version: DocumentVersion, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<Vec<String>, DocumentError> {
        self.host.preview_table_formulas(version, request)
    }

    /// Preview the plain results of resolving and evaluating a table formula template.
    pub fn preview_table_formula_values(
        &self, version: DocumentVersion, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<Vec<String>, DocumentError> {
        self.host.preview_table_formula_values(version, request)
    }

    /// Compare a forward, one-page formula plan with its current cell text without editing.
    pub(crate) fn compare_table_formula_plan(
        &self, version: DocumentVersion, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<Vec<TableFormulaComparison>, DocumentError> {
        let first = request.first;
        if request.through.0 < first.row || request.through.1 < first.column {
            return Err(DocumentError::InvalidRange);
        }
        let expressions = self.preview_table_formulas(version, request)?;
        let layout = self.page_layout(version, 0..1)?;
        let page = layout.pages.first().filter(|_| layout.total_pages == 1).ok_or(DocumentError::Unsupported)?;
        if page.merged_cells.iter().any(|region| region.table == first.table) {
            return Err(DocumentError::Unsupported);
        }
        let vertical = request.through.0 > first.row;
        expressions.into_iter().enumerate().map(|(offset, expression)| {
            let offset = u16::try_from(offset).map_err(|_| DocumentError::InvalidRange)?;
            let target = CellParagraph {
                row: first.row + if vertical { offset } else { 0 },
                column: first.column + if vertical { 0 } else { offset },
                ..first
            };
            if !page.table_cells.iter().any(|region| (region.table, region.row, region.column)
                == (target.table, target.row, target.column))
            {
                return Err(DocumentError::Unsupported);
            }
            let stored = self.cell_paragraph(version, target)?.to_owned();
            let calculated = self.preview_table_calculation(
                version, target, &expression, request.precision, request.group_thousands,
            )?;
            Ok(TableFormulaComparison { target, expression, stored, calculated })
        }).collect()
    }

    /// 블록 합계·평균·곱 into a cell holding text: a calculation field for `formula` showing
    /// `value` at `at`, keeping the cell's text, as one edit.
    pub fn insert_table_formula_at(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, formula: &str, value: &str,
        precision: crate::model::TablePrecision, group_thousands: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_table_formula_at(version, at, formula, value, precision, group_thousands)
    }

    /// 계산식 (표 > 계산식, 고치기): the one calculation field of a cell paragraph, filling the cell
    /// or among its text.
    pub fn cell_formula(&self, version: DocumentVersion, at: crate::CellParagraph) -> Result<Option<crate::model::CellFormula>, DocumentError> {
        self.host.cell_formula(version, at)
    }

    /// 계산식's 설정, as one edit: the cell's own calculation field takes `formula` and the stored
    /// `format` (one of [`crate::formula_formats`], `,` after it for 세 자리마다 쉼표), or a new field
    /// goes in at `at` in a cell without one, keeping its text. The engine calculates the value.
    pub fn set_cell_formula(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, formula: &str, format: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_cell_formula(version, at, formula, format)
    }

    /// 표 안에 표 만들기 (Ctrl+N,T in a cell): a `rows` × `columns` table in the cell paragraph of
    /// `at`, split at the caret as Hangul does, as one edit. Returns the new version and the cell
    /// paragraph whose only control is the new table.
    pub fn insert_table_in_cell(
        &mut self, version: DocumentVersion, at: crate::CellTextPosition, rows: u16, columns: u16,
    ) -> Result<(DocumentVersion, crate::CellParagraph), DocumentError> {
        self.host.insert_table_in_cell(version, at, rows, columns)
    }

    /// Resolve a template for each selected cell and store the formulas in one versioned edit.
    pub fn fill_table_formulas(
        &mut self, version: DocumentVersion, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.fill_table_formulas(version, request)
    }

    /// Review the current field and calculated value of a supported stored SUM.
    pub fn preview_stored_sum_refresh(
        &self, version: DocumentVersion, source: CellParagraph,
    ) -> Result<StoredSumApproval, DocumentError> {
        self.preview_stored_refresh(version, source, false)
    }

    pub fn preview_stored_direct_formula_refresh(
        &self, version: DocumentVersion, source: CellParagraph,
    ) -> Result<StoredSumApproval, DocumentError> {
        self.preview_stored_refresh(version, source, true)
    }

    fn preview_stored_refresh(
        &self, version: DocumentVersion, source: CellParagraph, include_average: bool,
    ) -> Result<StoredSumApproval, DocumentError> {
        let plan = self.host.preview_stored_sum_refresh(version, source, include_average)?;
        self.bind_stored_formula_plan(version, source, plan)
    }

    pub fn preview_stored_direct_formula_edit(
        &self, version: DocumentVersion, source: CellParagraph, expression: &str,
        precision: crate::model::TablePrecision, group_thousands: bool,
    ) -> Result<StoredSumApproval, DocumentError> {
        use crate::model::TablePrecision::*;
        let format = match (precision, group_thousands) {
            (Integer, false) => "%.0f", (Integer, true) => "%.0f,",
            (OneDecimal, false) => "%.1f", (OneDecimal, true) => "%.1f,",
            (TwoDecimals, false) => "%.2f", (TwoDecimals, true) => "%.2f,",
            (General, false) => "%g", (General, true) => "%g,",
        };
        let plan = self.host.preview_stored_formula_edit(version, source, expression, format)?;
        self.bind_stored_formula_plan(version, source, plan)
    }

    fn bind_stored_formula_plan(
        &self, version: DocumentVersion, source: CellParagraph, plan: crate::adapters::StoredSumPlan,
    ) -> Result<StoredSumApproval, DocumentError> {
        Ok(StoredSumApproval {
            editor: self.review_identity(), version, source,
            plan,
            #[cfg(windows)]
            binding: self.stored_sum_source(version)?,
        })
    }

    #[cfg(windows)]
    pub fn preview_bound_hwp_sum_copy(
        &self, version: DocumentVersion, source: CellParagraph,
    ) -> Result<HwpSumCopyApproval, FileError> {
        let (binding, copy) = self.host.preview_bound_hwp_sum_copy(version, source)?;
        Ok(HwpSumCopyApproval { editor: self.review_identity(), version, source, binding, copy })
    }

    #[cfg(windows)]
    pub fn save_bound_hwp_sum_copy(
        &self, version: DocumentVersion, approved: HwpSumCopyApproval, path: PathBuf,
    ) -> Result<SaveReceipt, FileError> {
        if version != approved.version || !std::sync::Arc::ptr_eq(&approved.editor, &self.review_identity()) {
            return Err(FileError::Document(DocumentError::StaleVersion));
        }
        self.host.save_bound_hwp_sum_copy(version, approved.source, &approved.binding, &approved.copy, path)
    }

    #[cfg(windows)]
    fn stored_sum_source(
        &self, version: DocumentVersion,
    ) -> Result<Option<crate::view_preferences::VerifiedViewSource>, DocumentError> {
        match self.verified_view_source(version) {
            Ok(source) => Ok(Some(source)),
            Err(FileError::NoFileBinding) => Ok(None),
            Err(FileError::Document(error)) => Err(error),
            Err(_) => Err(DocumentError::StaleVersion),
        }
    }

    /// Apply a reviewed stored SUM refresh as one edit.
    pub fn apply_stored_sum_refresh(
        &mut self, version: DocumentVersion, approved: StoredSumApproval,
    ) -> Result<DocumentVersion, DocumentError> {
        self.apply_stored_sum_refresh_inner(
            version, approved,
            #[cfg(all(windows, test))]
            || {},
        )
    }

    fn apply_stored_sum_refresh_inner(
        &mut self, version: DocumentVersion, approved: StoredSumApproval,
        #[cfg(all(windows, test))] before_edit: impl FnOnce(),
    ) -> Result<DocumentVersion, DocumentError> {
        if approved.version != version || !std::sync::Arc::ptr_eq(&approved.editor, &self.review_identity()) {
            return Err(DocumentError::StaleVersion);
        }
        // Keep the verified file open through the edit and its history update.
        #[cfg(windows)]
        let _source_guard = self.host.hold_stored_sum_source(version)?;
        #[cfg(windows)]
        if self.stored_sum_source(version)? != approved.binding {
            return Err(DocumentError::StaleVersion);
        }
        #[cfg(all(windows, test))]
        before_edit();
        self.host.apply_stored_sum_refresh(version, approved.source, &approved.plan)
    }

    /// Preview the formatted value without changing the destination cell.
    pub fn preview_table_calculation(
        &self, version: DocumentVersion, target: CellParagraph, formula: &str,
        precision: crate::model::TablePrecision, group_thousands: bool,
    ) -> Result<String, DocumentError> {
        self.host.preview_table_calculation(version, target, formula, precision, group_thousands)
    }

    /// Report whether a supported SUM range preview matches the current cell text.
    #[doc(hidden)]
    pub fn sum_preview_matches_stored(
        &self, version: DocumentVersion, target: CellParagraph, formula: &str,
        precision: crate::model::TablePrecision, group_thousands: bool, calculated: &str,
    ) -> Option<bool> {
        let formula = formula.trim();
        if !formula.starts_with("=SUM(") || !formula.contains(':') {
            return None;
        }
        let plan = self.compare_table_formula_plan(version, crate::model::TableFormulaFill {
            first: target, through: (target.row, target.column), template: formula,
            precision, group_thousands,
        }).ok()?;
        let row = plan.first()?;
        (row.expression == formula && row.calculated == calculated).then(|| row.stored == calculated)
    }

    /// Load a supported stored SUM expression from the cell immediately to the left.
    #[doc(hidden)]
    pub fn adjacent_stored_sum(&self, version: DocumentVersion, target: CellParagraph) -> Option<String> {
        let source = CellParagraph { column: target.column.checked_sub(1)?, ..target };
        let expression = self.host.stored_table_formula(version, source)?;
        let rows = self.compare_table_formula_plan(version, crate::model::TableFormulaFill {
            first: target, through: (target.row, target.column), template: expression,
            precision: crate::model::TablePrecision::TwoDecimals, group_thousands: false,
        }).ok()?;
        (rows.first()?.expression == expression).then(|| expression.to_owned())
    }

    /// Read the destination dates for the specified selection and interval.
    pub fn preview_table_dates(
        &self, version: DocumentVersion, seed: CellParagraph, through: (u16, u16), step: crate::model::TableDateStep,
    ) -> Result<Vec<String>, DocumentError> {
        self.host.preview_table_dates(version, seed, through, step)
    }

    pub fn preview_table_dates_two_rows(
        &self, version: DocumentVersion, top_left: CellParagraph, step: TableDateStep,
    ) -> Result<[String; 2], DocumentError> {
        self.host.preview_table_dates_two_rows(version, top_left, step)
    }

    pub fn preview_table_date_grid(
        &self, version: DocumentVersion, top_left: CellParagraph, bottom_right: (u16, u16), step: TableDateStep,
    ) -> Result<Vec<String>, DocumentError> {
        self.host.preview_table_date_grid(version, top_left, bottom_right, step)
    }

    /// Read values after the first two cells of a line, or after each row's left two cells in a flat grid.
    pub fn preview_table_integers(
        &self, version: DocumentVersion, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, DocumentError> {
        self.host.preview_table_integers(version, first, through)
    }

    /// Read the values that `TableValueEdit::FillNested` would write, in plan order.
    pub fn preview_nested_table_fill(
        &self, version: DocumentVersion, first: &crate::NestedCellAddress, through: (u16, u16),
        fill: crate::model::NestedTableFill,
    ) -> Result<Vec<String>, DocumentError> {
        self.host.preview_nested_table_fill(version, first, through, fill)
    }

    /// Read the fixed values that `TableValueEdit::FillCopies` would write, in plan order.
    pub fn preview_table_copies(
        &self, version: DocumentVersion, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, DocumentError> {
        self.host.preview_table_copies(version, first, through)
    }

    /// Fill a line or each row of a flat grid as one versioned edit using two seeds per line.
    pub fn fill_table_integers(
        &mut self, version: DocumentVersion, first: CellParagraph, through: (u16, u16),
    ) -> Result<crate::model::TableIntegerFillReceipt, DocumentError> {
        self.host.fill_table_integers(version, first, through)
    }

    /// Apply a manual calculation or date fill at the supplied document revision.
    pub fn edit_table_values(
        &mut self, version: DocumentVersion, edit: crate::model::TableValueEdit<'_>,
    ) -> Result<crate::model::TableValueReceipt, DocumentError> {
        self.host.edit_table_values(version, edit)
    }

    pub fn table_outer_margin(&self, version: DocumentVersion, table: TableAddress) -> Result<[i16; 4], DocumentError> {
        self.host.table_outer_margin(version, table)
    }

    /// Set the four default margins that inheriting cells use.
    pub fn set_table_outer_margin(
        &mut self, version: DocumentVersion, table: TableAddress, padding: [i16; 4],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_outer_margin(version, table, padding)
    }

    pub fn table_default_padding(&self, version: DocumentVersion, table: TableAddress) -> Result<[i16; 4], DocumentError> {
        self.host.table_default_padding(version, table)
    }

    /// Set the four default margins that inheriting cells use.
    pub fn set_table_default_padding(
        &mut self, version: DocumentVersion, table: TableAddress, padding: [i16; 4],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_default_padding(version, table, padding)
    }

    pub fn cell_character_format(&self, version: DocumentVersion, cell: CellParagraph, property: crate::CellCharacterFormat) -> Result<crate::CellCharacterFormat, DocumentError> {
        self.host.cell_character_format(version, cell, property)
    }

    pub fn set_cell_character_format(
        &mut self, version: DocumentVersion, cell: CellParagraph, value: crate::CellCharacterFormat,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_cell_character_format(version, cell, value)
    }

    pub fn cell_bold(&self, version: DocumentVersion, cell: CellParagraph) -> Result<bool, DocumentError> {
        self.host.cell_bold(version, cell)
    }

    pub fn set_cell_bold(
        &mut self, version: DocumentVersion, cell: CellParagraph, bold: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_cell_bold(version, cell, bold)
    }

    pub(crate) fn set_cell_bold_with_recording<P>(
        &mut self, version: DocumentVersion, cell: CellParagraph, bold: bool, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_cell_bold_with_recording(version, cell, bold, publish)
    }

    pub fn cell_centered(&self, version: DocumentVersion, cell: CellParagraph) -> Result<bool, DocumentError> {
        self.host.cell_centered(version, cell)
    }

    pub fn center_cell_paragraph(
        &mut self, version: DocumentVersion, cell: CellParagraph,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.center_cell_paragraph(version, cell)
    }

    pub fn cell_fill(&self, version: DocumentVersion, cell: CellParagraph) -> Result<Option<[u8; 3]>, DocumentError> {
        self.host.cell_fill(version, cell)
    }

    pub fn set_cell_fill(
        &mut self, version: DocumentVersion, cell: CellParagraph, color: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_cell_fill(version, cell, color)
    }

    /// Takes every border off a table's cells (label sheets). `label` is the label information Hangul keeps
    /// with such a table, in the order of HWPX `hp:label`'s attributes.
    pub fn make_label_table(&mut self, version: DocumentVersion, table: TableAddress, label: Option<[i32; 11]>) -> Result<DocumentVersion, DocumentError> {
        self.host.make_label_table(version, table, label)
    }

    /// 표마당: lines, first-row, first-column and banded-row colours for a whole table.
    pub fn set_table_look(&mut self, version: DocumentVersion, table: TableAddress, look: [Option<[u8; 3]>; 4]) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_look(version, table, look)
    }

    /// The plain fill every cell of a table shares; `None` when no cell has a fill.
    pub fn table_fill(&self, version: DocumentVersion, table: TableAddress) -> Result<Option<[u8; 3]>, DocumentError> {
        self.host.table_fill(version, table)
    }

    /// A body table's 글자처럼 취급 and 본문과의 배치 (0 어울림, 1 자리 차지, 2 글 앞으로, 3 글 뒤로).
    pub fn table_placement(&self, version: DocumentVersion, table: TableAddress) -> Result<(bool, u8), DocumentError> {
        self.host.table_placement(version, table)
    }

    /// Makes a body table 글자처럼 취급, or floats it with a 본문과의 배치, as one edit.
    pub fn set_table_placement(&mut self, version: DocumentVersion, table: TableAddress, placement: (bool, u8)) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_placement(version, table, placement)
    }

    /// 표 뒤집기: `flip` in Hangul's dialog order (줄 기준, 칸 기준, 줄/칸, 반시계 90도, 180도, 시계 90도),
    /// as one edit.
    pub fn flip_table(&mut self, version: DocumentVersion, table: TableAddress, flip: u8) -> Result<DocumentVersion, DocumentError> {
        self.host.flip_table(version, table, flip)
    }

    /// The grid of a body or nested table: every cell's place, shown size and text.
    pub fn table_grid(&self, version: DocumentVersion, path: &crate::view_preferences::CellTablePath) -> Result<crate::table_ops::TableGrid, DocumentError> {
        self.host.table_grid(version, path)
    }

    /// The rows 정렬 can move in a cell block, each with its cells' texts.
    pub fn table_sort_rows(
        &self, version: DocumentVersion, path: &crate::view_preferences::CellTablePath, first: (u16, u16), last: (u16, u16),
    ) -> Result<Vec<Vec<String>>, DocumentError> {
        self.host.table_sort_rows(version, path, first, last)
    }

    /// One command on a table's rows, columns or cells, merged cells included, as one edit.
    pub fn apply_table_op(
        &mut self, version: DocumentVersion, path: &crate::view_preferences::CellTablePath, op: &crate::table_ops::TableOp,
    ) -> Result<(DocumentVersion, crate::table_ops::TableOpOutcome), DocumentError> {
        self.host.apply_table_op(version, path, op)
    }

    /// 표 그리기 on the page: a one-cell table of that size (HWPUNIT), as one edit.
    pub fn insert_drawn_table(
        &mut self, version: DocumentVersion, at: Paragraph, offset: (i32, i32), size: (u32, u32),
    ) -> Result<(DocumentVersion, TableAddress), DocumentError> {
        self.host.insert_drawn_table(version, at, offset, size)
    }

    /// 맨 앞으로 (`front`) or 맨 뒤로 for a body table, as one edit.
    pub fn move_table_to_edge(&mut self, version: DocumentVersion, table: TableAddress, front: bool) -> Result<DocumentVersion, DocumentError> {
        self.host.move_table_to_edge(version, table, front)
    }

    /// 번호 종류 of a body table: 0 없음, 1 그림, 2 표, 3 수식.
    pub fn table_numbering(&self, version: DocumentVersion, table: TableAddress) -> Result<u8, DocumentError> {
        self.host.table_numbering(version, table)
    }

    /// Sets 번호 종류 of a body table, as one edit.
    pub fn set_table_numbering(&mut self, version: DocumentVersion, table: TableAddress, kind: u8) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_numbering(version, table, kind)
    }

    /// The picture every cell of a body table shows: (채우기 유형, PNG or JPEG bytes).
    pub fn table_fill_picture(&self, version: DocumentVersion, table: TableAddress) -> Result<Option<(u8, Vec<u8>)>, DocumentError> {
        self.host.table_fill_picture(version, table)
    }

    /// Gives every cell of a body table one picture (or keeps theirs, for `None`) placed by
    /// 채우기 유형 `mode`, as one edit.
    pub fn set_table_fill_picture(&mut self, version: DocumentVersion, table: TableAddress, picture: Option<&[u8]>, mode: u8) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_fill_picture(version, table, picture, mode)
    }

    /// The two-colour gradation every cell of a body table shares.
    pub fn table_fill_gradient(&self, version: DocumentVersion, table: TableAddress) -> Result<Option<crate::TableGradient>, DocumentError> {
        self.host.table_fill_gradient(version, table)
    }

    /// Gives every cell of a body table the same gradation, as one edit.
    pub fn set_table_fill_gradient(&mut self, version: DocumentVersion, table: TableAddress, gradient: crate::TableGradient) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_fill_gradient(version, table, gradient)
    }

    /// 무늬 over a body table's shared fill: (모양 1 가로줄 … 6 격자, 무늬 색).
    pub fn table_fill_pattern(&self, version: DocumentVersion, table: TableAddress) -> Result<Option<(u8, [u8; 3])>, DocumentError> {
        self.host.table_fill_pattern(version, table)
    }

    /// Gives every cell of a body table a face colour and a pattern over it, as one edit.
    pub fn set_table_fill_pattern(
        &mut self, version: DocumentVersion, table: TableAddress, color: Option<[u8; 3]>, pattern: Option<(u8, [u8; 3])>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_fill_pattern(version, table, color, pattern)
    }

    /// A body table's own border: (종류, 굵기, 색) as indexes into Hangul's lists.
    pub fn table_border(&self, version: DocumentVersion, table: TableAddress) -> Result<(u8, u8, [u8; 3]), DocumentError> {
        self.host.table_border(version, table)
    }

    /// Gives a body table's own border one line on all four sides, as one edit.
    pub fn set_table_border(&mut self, version: DocumentVersion, table: TableAddress, border: (u8, u8, [u8; 3])) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_border(version, table, border)
    }

    /// 개체 설명문 of a body table.
    pub fn table_description(&self, version: DocumentVersion, table: TableAddress) -> Result<String, DocumentError> {
        self.host.table_description(version, table)
    }

    /// Sets 개체 설명문 of a body table, as one edit.
    pub fn set_table_description(&mut self, version: DocumentVersion, table: TableAddress, text: &str) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_description(version, table, text)
    }

    /// 표/셀 속성's 위치 of a body table.
    pub fn table_position(&self, version: DocumentVersion, table: TableAddress) -> Result<crate::TablePosition, DocumentError> {
        self.host.table_position(version, table)
    }

    /// Moves a body table to a 위치, as one edit.
    pub fn set_table_position(&mut self, version: DocumentVersion, table: TableAddress, position: crate::TablePosition) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_position(version, table, position)
    }

    /// 크기 고정 and 개체 보호하기 of a body table.
    pub fn table_protection(&self, version: DocumentVersion, table: TableAddress) -> Result<(bool, bool), DocumentError> {
        self.host.table_protection(version, table)
    }

    /// Sets 크기 고정 and 개체 보호하기 of a body table, as one edit.
    pub fn set_table_protection(&mut self, version: DocumentVersion, table: TableAddress, protection: (bool, bool)) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_protection(version, table, protection)
    }

    /// 너비 and 높이 of a whole simple body table.
    pub fn table_size(&self, version: DocumentVersion, table: TableAddress) -> Result<(PageLength, PageLength), DocumentError> {
        self.host.table_size(version, table)
    }

    /// Gives a simple body table a new 너비 and 높이, each column and row keeping its share, as one edit.
    pub fn set_table_size(&mut self, version: DocumentVersion, table: TableAddress, size: (PageLength, PageLength)) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_size(version, table, size)
    }

    /// 셀 간격 of a body table in HWP units.
    pub fn table_cell_spacing(&self, version: DocumentVersion, table: TableAddress) -> Result<i16, DocumentError> {
        self.host.table_cell_spacing(version, table)
    }

    /// 표/셀 속성's 셀 간격 (0 to 10 mm in HWP units), as one edit.
    pub fn set_table_cell_spacing(&mut self, version: DocumentVersion, table: TableAddress, spacing: i16) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_cell_spacing(version, table, spacing)
    }

    /// 표/셀 속성's 배경: one plain fill (or none) on every cell of a table, as one edit.
    pub fn set_table_fill(&mut self, version: DocumentVersion, table: TableAddress, color: Option<[u8; 3]>) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_fill(version, table, color)
    }

    pub fn cell_vertical_alignment(&self, version: DocumentVersion, cell: CellParagraph) -> Result<crate::CellVerticalAlignment, DocumentError> {
        self.host.cell_vertical_alignment(version, cell)
    }

    pub fn set_cell_vertical_alignment(
        &mut self, version: DocumentVersion, cell: CellParagraph, alignment: crate::CellVerticalAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_cell_vertical_alignment(version, cell, alignment)
    }

    pub(crate) fn set_cell_vertical_alignment_with_recording<P>(
        &mut self, version: DocumentVersion, cell: CellParagraph,
        alignment: crate::CellVerticalAlignment, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_cell_vertical_alignment_with_recording(version, cell, alignment, publish)
    }

    pub fn cell_alignment(&self, version: DocumentVersion, cell: CellParagraph) -> Result<ParagraphAlignment, DocumentError> {
        self.host.cell_alignment(version, cell)
    }

    pub fn cell_paragraph_geometry(&self, version: DocumentVersion, cell: CellParagraph) -> Result<ParagraphGeometry, DocumentError> {
        self.host.cell_paragraph_geometry(version, cell)
    }

    pub fn set_cell_paragraph_margins(
        &mut self, version: DocumentVersion, cell: CellParagraph, left: i32, right: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_cell_paragraph_margins(version, cell, left, right)
    }

    /// Applies two margin deltas to an adjacent pair as one undoable edit.
    pub fn set_cell_paragraph_indent(
        &mut self, version: DocumentVersion, cell: CellParagraph, indent: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_cell_paragraph_indent(version, cell, indent)
    }

    pub fn adjust_adjacent_cell_paragraph_margins(
        &mut self, version: DocumentVersion, cells: [CellParagraph; 2], left_delta: i32, right_delta: i32,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.adjust_adjacent_cell_paragraph_margins(version, cells, left_delta, right_delta)
    }

    pub fn set_cell_alignment(
        &mut self, version: DocumentVersion, cell: CellParagraph, alignment: ParagraphAlignment,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_cell_alignment(version, cell, alignment)
    }

    pub fn table_cell_padding(&self, version: DocumentVersion, cell: CellParagraph) -> Result<crate::CellPadding, DocumentError> {
        self.host.table_cell_padding(version, cell)
    }

    pub(crate) fn align_table_cell_with_recording<P>(
        &mut self, version: DocumentVersion, cell: CellParagraph, alignment: ParagraphAlignment,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.align_table_cell_with_recording(version, cell, alignment, publish)
    }

    /// Set four custom margins or use the table defaults while keeping the stored cell values.
    pub fn set_table_cell_padding(
        &mut self, version: DocumentVersion, cell: CellParagraph, padding: Option<[i16; 4]>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_cell_padding(version, cell, padding)
    }

    /// Read the selected cell's declared width and height in HWP units.
    pub fn table_cell_size(
        &self, version: DocumentVersion, cell: CellParagraph,
    ) -> Result<(crate::PageLength, crate::PageLength), DocumentError> {
        self.host.table_cell_size(version, cell)
    }

    /// Resize the selected cell's column and row together on a simple grid.
    pub fn equal_rows_pending(&self, version: DocumentVersion, table: TableAddress, columns: u16, rows: (u16, u16)) -> Result<bool, DocumentError> {
        self.host.equal_rows_pending(version, table, columns, rows)
    }

    pub fn equalize_rows(&mut self, version: DocumentVersion, table: TableAddress, columns: u16, rows: (u16, u16)) -> Result<DocumentVersion, DocumentError> {
        self.host.equalize_rows(version, table, columns, rows)
    }

    pub fn equal_columns_pending(&self, version: DocumentVersion, table: TableAddress, rows: u16, columns: (u16, u16)) -> Result<bool, DocumentError> {
        self.host.equal_columns_pending(version, table, rows, columns)
    }

    pub fn equalize_columns(&mut self, version: DocumentVersion, table: TableAddress, rows: u16, columns: (u16, u16)) -> Result<DocumentVersion, DocumentError> {
        self.host.equalize_columns(version, table, rows, columns)
    }

    pub fn set_exact_table_row_height(
        &mut self, version: DocumentVersion, cell: CellParagraph, height: PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_exact_table_row_height(version, cell, height)
    }

    pub fn set_table_cell_size(
        &mut self, version: DocumentVersion, cell: CellParagraph, size: (crate::PageLength, crate::PageLength),
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_cell_size(version, cell, size)
    }

    pub fn table_pagination(&self, version: DocumentVersion, table: TableAddress) -> Result<crate::TablePagination, DocumentError> {
        self.host.table_pagination(version, table)
    }

    #[cfg(windows)]
    pub fn verify_table_title_layout(&self, version: DocumentVersion, table: TableAddress, page: u32) -> Result<(), DocumentError> {
        self.host.verify_table_title_layout(version, table, page)
    }

    pub fn set_table_pagination(&mut self, version: DocumentVersion, table: TableAddress, options: crate::TablePagination) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_pagination(version, table, options)
    }

    /// Change only the current table's page-break policy as one versioned Undo entry.
    /// An unchanged policy returns the input version and adds no history.
    pub fn set_table_page_break(
        &mut self, version: DocumentVersion, table: TableAddress, page_break: crate::TablePageBreak,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_table_page_break(version, table, page_break)
    }

    /// Check whether the selected span can be edited.
    pub fn can_edit_table_span(
        &self, version: DocumentVersion, table: TableAddress, edit: crate::model::TableSpanEdit,
    ) -> bool {
        self.host.can_edit_table_span(version, table, edit)
    }

    /// Apply a merge or split as one versioned Undo entry.
    pub fn edit_table_span(
        &mut self, version: DocumentVersion, table: TableAddress, edit: crate::model::TableSpanEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.edit_table_span(version, table, edit)
    }

    /// Subdivide one unmerged body cell while preserving its original content in the first piece.
    pub fn subdivide_body_cell(
        &mut self, version: DocumentVersion, cell: CellParagraph, rows: u16, columns: u16,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.subdivide_body_cell(version, cell, rows, columns)
    }

    /// Splits one table cell and commits only after the resulting page has been validated.
    pub fn split_table_span_for_preview(
        &mut self, version: DocumentVersion, cell: CellParagraph, page: u32,
        validate: impl FnOnce(PageLayout, u32) -> Result<crate::DocumentPage, DocumentError>,
    ) -> Result<(DocumentVersion, crate::DocumentPage), DocumentError> {
        self.host.split_table_span_for_preview(version, cell, page, validate)
    }

    pub fn can_edit_nested_table_span(
        &self, version: DocumentVersion, path: &crate::view_preferences::CellTablePath, edit: crate::model::TableSpanEdit,
    ) -> bool {
        self.host.can_edit_nested_table_span(version, path, edit)
    }

    pub fn edit_nested_table_span(
        &mut self, version: DocumentVersion, path: &crate::view_preferences::CellTablePath, edit: crate::model::TableSpanEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.edit_nested_table_span(version, path, edit)
    }

    /// Inserts one blank column on the requested side of the selected column.
    /// On success this records one versioned edit and preserves the original column widths.
    pub fn insert_table_column(
        &mut self,
        version: DocumentVersion,
        table: TableAddress,
        selected_column: u16,
        side: TableColumnSide,
    ) -> Result<TableColumnReceipt, DocumentError> {
        self.host.insert_table_column(version, table, selected_column, side)
    }

    pub fn cell_paragraph(&self, version: DocumentVersion, address: CellParagraph) -> Result<&str, DocumentError> {
        self.host.cell_paragraph(version, address)
    }

    /// Borrows the exact open revision for read-only cell state validation.
    #[cfg(windows)]
    pub fn cell_view_resolver(
        &self, version: DocumentVersion,
    ) -> Result<crate::view_preferences::DocumentCellViewResolver<'_>, DocumentError> {
        self.host.cell_view_resolver(version)
    }

    pub fn cell_caret_rect(
        &self,
        version: DocumentVersion,
        at: CellTextPosition,
    ) -> Result<PageCaretRect, DocumentError> {
        self.host.cell_caret_rect(version, at)
    }

    pub fn hit_test_cell(
        &self,
        version: DocumentVersion,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<CellTextPosition>, DocumentError> {
        self.host.hit_test_cell(version, page_index, x, y)
    }

    /// Return page text-run indices and UTF-16 subranges for drawing a cell search match.
    pub fn cell_search_fragments(
        &self, version: DocumentVersion, location: crate::CellSearchLocation<'_>, bytes: Range<usize>,
    ) -> Result<Vec<crate::CellSearchFragment>, DocumentError> {
        self.host.cell_search_fragments(version, location, bytes)
    }

    /// Read the plain leaf paragraph at a nested cell address for this document revision.
    pub fn nested_cell_text(
        &self, version: DocumentVersion, address: &crate::NestedCellAddress,
    ) -> Result<&str, DocumentError> {
        self.host.nested_cell_text(version, address)
    }

    /// Read the selected depth-one table’s plain caption on its visible page.
    pub fn read_nested_table_caption(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<&str, DocumentError> {
        self.host.read_nested_table_caption(version, page, address)
    }

    pub fn replace_nested_top_caption(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.replace_nested_vertical_caption(version, page, address, source, replacement, crate::NestedVerticalCaption::Top)
    }

    pub fn replace_nested_vertical_caption(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str, direction: crate::NestedVerticalCaption,
    ) -> Result<DocumentVersion, DocumentError> {
        self.replace_positioned_nested_caption(version, page, address, source, replacement, crate::NestedCaptionDirection::Vertical(direction))
    }

    pub fn read_nested_vertical_caption(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
        direction: crate::NestedVerticalCaption,
    ) -> Result<&str, DocumentError> {
        self.read_positioned_nested_caption(version, page, address, crate::NestedCaptionDirection::Vertical(direction))
    }

    pub fn inspect_nested_vertical_caption_creation(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption,
    ) -> Result<(), DocumentError> {
        self.host.inspect_nested_vertical_caption_creation(version, page, address, direction)
    }

    pub fn create_nested_vertical_caption(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.create_nested_vertical_caption(version, page, address, direction, text)
    }

    pub fn inspect_nested_vertical_caption_removal(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption,
    ) -> Result<String, DocumentError> {
        self.host.inspect_nested_vertical_caption_removal(version, page, address, direction)
    }

    pub fn remove_nested_vertical_caption(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption, source: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.remove_nested_vertical_caption(version, page, address, direction, source)
    }

    pub fn replace_positioned_nested_caption(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str, direction: crate::NestedCaptionDirection,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_positioned_nested_caption(version, page, address, source, replacement, direction)
    }

    pub fn read_nested_top_caption_for_end_edit(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<&str, DocumentError> {
        self.host.read_nested_top_caption_for_end_edit(version, page, address)
    }

    pub fn change_nested_top_caption_end(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.change_nested_top_caption_end(version, page, address, source, replacement)
    }

    pub fn change_nested_bottom_caption_end(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.change_nested_bottom_caption_end(version, page, address, source, replacement)
    }

    pub fn change_nested_top_caption_hangul_end(
        &mut self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
        source: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.change_nested_top_caption_hangul_end(version, page, address, source, replacement)
    }

    pub(crate) fn nested_bottom_caption_evidence(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<(DocumentFormat, String, [u8; 32]), DocumentError> {
        self.host.nested_bottom_caption_evidence(version, page, address)
    }

    pub(crate) fn record_nested_bottom_caption_end<P>(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress,
        source: &str, replacement: &str, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.record_nested_bottom_caption_end(version, address, source, replacement, publish)
    }

    pub(crate) fn nested_top_caption_evidence(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<(DocumentFormat, String, [u8; 32]), DocumentError> {
        self.host.nested_top_caption_evidence_for_mode(version, page, address, false)
    }

    pub(crate) fn record_nested_top_caption_end<P>(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress,
        source: &str, replacement: &str, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.record_nested_top_caption_end_for_mode(version, address, source, replacement, false, publish)
    }

    pub(crate) fn nested_top_hangul_caption_evidence(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<(DocumentFormat, String, [u8; 32]), DocumentError> {
        self.host.nested_top_caption_evidence_for_mode(version, page, address, true)
    }

    pub(crate) fn record_nested_top_hangul_caption_end<P>(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress,
        source: &str, replacement: &str, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.record_nested_top_caption_end_for_mode(version, address, source, replacement, true, publish)
    }

    pub fn read_positioned_nested_caption(
        &self, version: DocumentVersion, page: u32, address: &crate::NestedCellAddress,
        direction: crate::NestedCaptionDirection,
    ) -> Result<&str, DocumentError> {
        self.host.read_positioned_nested_caption(version, page, address, direction)
    }

    /// Find literal matches within editable leaf paragraphs in nested tables.
    pub fn find_nested_cell_text(
        &self, version: DocumentVersion, needle: &str,
    ) -> Result<crate::NestedCellTextMatches, DocumentError> {
        self.host.find_nested_cell_text(version, needle)
    }

    pub fn delete_cell_word(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress,
        bytes: Option<Range<usize>>, join_next: bool,
    ) -> Result<Option<(DocumentVersion, usize)>, DocumentError> {
        self.host.delete_cell_word(version, address, bytes, join_next)
    }

    /// Typing in a nested table's cell: `bytes` (empty to insert) becomes `replacement`, as one
    /// edit. Returns the new version and the caret byte after the text.
    pub fn type_nested_cell_text(
        &mut self, version: DocumentVersion, address: &crate::NestedCellAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.type_nested_cell_text(version, address, bytes, replacement)
    }

    /// Verify the revision, path, and literal before replacing this result.
    pub fn replace_nested_cell_match(
        &mut self, found: crate::NestedCellTextMatch, needle: &str, replacement: &str,
    ) -> Result<crate::CellReplacementReceipt, DocumentError> {
        self.host.replace_nested_cell_match(found, needle, replacement)
    }

    /// Replace all eligible nested matches in one undoable transaction.
    pub fn replace_all_nested_cell_text(
        &mut self, version: DocumentVersion, needle: &str, replacement: &str,
    ) -> Result<crate::CellReplacementReceipt, DocumentError> {
        self.host.replace_all_nested_cell_text(version, needle, replacement)
    }

    /// Find case-sensitive literal matches within editable direct table-cell paragraphs.
    /// Results do not cross paragraph boundaries. Nested tables have no editable address here.
    pub fn find_cell_text(
        &self, version: DocumentVersion, needle: &str,
    ) -> Result<crate::CellTextMatches, DocumentError> {
        self.host.find_cell_text(version, needle)
    }

    /// Verify the revision, source address, and literal before replacing a result.
    pub fn replace_cell_match(
        &mut self, found: crate::CellTextMatch, needle: &str, replacement: &str,
    ) -> Result<crate::CellReplacementReceipt, DocumentError> {
        self.host.replace_cell_match(found, needle, replacement)
    }

    /// Replace all eligible cell matches in one undoable transaction.
    pub fn replace_all_cell_text(
        &mut self, version: DocumentVersion, needle: &str, replacement: &str,
    ) -> Result<crate::CellReplacementReceipt, DocumentError> {
        self.host.replace_all_cell_text(version, needle, replacement)
    }

    pub fn merged_primary_paragraph(&self, version: DocumentVersion, target: CellParagraph) -> Result<&str, DocumentError> {
        self.host.merged_primary_paragraph(version, target)
    }

    /// Reads stored formatting references, even when the paragraph renders no text.
    #[cfg(windows)]
    pub fn merged_primary_paragraph_shape_ids(
        &self, version: DocumentVersion, target: CellParagraph,
    ) -> Result<(u8, u16, u32), DocumentError> {
        self.host.merged_primary_paragraph_shape_ids(version, target)
    }

    /// Replaces exactly one paragraph in a verified horizontal merged primary cell.
    pub fn replace_merged_primary_paragraph(
        &mut self, version: DocumentVersion, target: CellParagraph, original: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_merged_primary_paragraph(version, target, original, replacement)
    }

    pub fn find_merged_primary_field_tail(&self, version: DocumentVersion, target: CellParagraph, selected: &str)
        -> Result<std::ops::Range<usize>, DocumentError> {
        self.host.find_merged_primary_field_tail(version, target, selected)
    }

    pub fn replace_merged_primary_field_tail(
        &mut self, version: DocumentVersion, range: crate::CellTextRange, original: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_merged_primary_field_tail(version, range, original, replacement)
    }

    pub fn replace_cell_text(&mut self, request: ReplaceCellText<'_>) -> Result<CellEditReceipt, DocumentError> {
        self.host.replace_cell_text(request)
    }

    /// Typing in a cell as Hangul does it: the text changes and, in the same edit, the calculation
    /// fields of its table that read the cell show their new values.
    pub fn type_cell_text(&mut self, request: ReplaceCellText<'_>) -> Result<CellEditReceipt, DocumentError> {
        self.host.type_cell_text(request)
    }

    /// Replaces `range` of a table cell paragraph keeping a 각주/미주 mark at its start, the text
    /// going after it, as one undo step: the character after a mark erased, or a block begun on
    /// its back side erased or typed over, leaves the mark (12-18).
    pub fn replace_cell_text_after_marks(&mut self, version: DocumentVersion, range: crate::CellTextRange, replacement: &str) -> Result<CellEditReceipt, DocumentError> {
        self.host.replace_cell_text_after_marks(version, range, replacement)
    }

    /// Enter in a table cell: the block from `start` to `end` goes and the paragraph splits there,
    /// in one edit (Hangul 2024, 12-16, 12-17); a 덧말 at a plain caret stays when `after_ruby`.
    pub fn split_cell_paragraph(
        &mut self, version: DocumentVersion, start: CellTextPosition, end: CellTextPosition, after_ruby: bool,
    ) -> Result<CellEditReceipt, DocumentError> {
        self.host.split_cell_paragraph(version, start, end, after_ruby)
    }

    /// Replaces a block that crosses the paragraphs of one table cell, joining them.
    pub fn replace_cell_span(
        &mut self, version: DocumentVersion, start: CellTextPosition, end: CellTextPosition, replacement: &str,
    ) -> Result<CellEditReceipt, DocumentError> {
        self.host.replace_cell_span(version, start, end, replacement)
    }

    pub(crate) fn replace_cell_text_with_recording<P>(
        &mut self, request: ReplaceCellText<'_>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.replace_cell_text_with_recording(request, publish)
    }

    pub fn set_body_character_format(&mut self, request: FormatBodyText) -> Result<DocumentVersion, DocumentError> {
        self.host.set_body_character_format(request)
    }

    /// Checks whether a body selection uses one document-local character shape.
    pub fn body_range_has_single_character_shape(&self, version: DocumentVersion, range: TextRange)
        -> Result<bool, DocumentError>
    {
        self.host.body_range_has_single_character_shape(version, range)
    }

    /// Returns the effective style at a current body position, including paragraph-end inheritance.
    pub fn body_character_format_at(
        &self,
        version: DocumentVersion,
        at: TextPosition,
    ) -> Result<BodyCharacterFormat, DocumentError> {
        self.host.body_character_format_at(version, at)
    }

    pub fn body_underline_at(&self, version: DocumentVersion, at: TextPosition) -> Result<BodyUnderline, DocumentError> {
        self.host.body_underline_at(version, at)
    }

    /// Sets or clears a single underline on a supported body range.
    pub fn set_body_underline(
        &mut self,
        version: DocumentVersion,
        range: TextRange,
        enabled: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_body_underline(version, range, enabled)
    }

    pub fn body_strike_at(&self, version: DocumentVersion, at: TextPosition) -> Result<Option<bool>, DocumentError> {
        self.host.body_strike_at(version, at)
    }

    pub fn set_body_strike(&mut self, version: DocumentVersion, range: TextRange, enabled: bool)
        -> Result<DocumentVersion, DocumentError>
    {
        self.host.set_body_strike(version, range, enabled)
    }

    pub fn body_text_color_at(&self, version: DocumentVersion, at: TextPosition) -> Result<[u8; 4], DocumentError> {
        self.host.body_text_color_at(version, at)
    }

    pub fn set_body_text_color(&mut self, version: DocumentVersion, range: TextRange, rgb: [u8; 3])
        -> Result<DocumentVersion, DocumentError>
    {
        self.host.set_body_text_color(version, range, rgb)
    }

    pub fn body_shade_color_at(&self, version: DocumentVersion, at: TextPosition) -> Result<[u8; 4], DocumentError> {
        self.host.body_shade_color_at(version, at)
    }

    pub fn set_body_shade_color(&mut self, version: DocumentVersion, range: TextRange, rgb: [u8; 3])
        -> Result<DocumentVersion, DocumentError>
    {
        self.host.set_body_shade_color(version, range, rgb)
    }

    /// Reads the effective base font size in hundredths of a point.
    pub fn body_script_at(&self, version: DocumentVersion, at: TextPosition) -> Result<crate::BodyScript, DocumentError> {
        self.host.body_script_at(version, at)
    }

    /// Sets the baseline position for a UTF-8 body range.
    pub fn set_body_script(&mut self, version: DocumentVersion, range: TextRange, script: crate::BodyScript)
        -> Result<DocumentVersion, DocumentError>
    {
        self.host.set_body_script(version, range, script)
    }

    /// Turns off bold, italic, underline, strikethrough and scripts in a UTF-8 body range.
    pub fn set_plain_body_character_shape(&mut self, version: DocumentVersion, range: TextRange)
        -> Result<DocumentVersion, DocumentError>
    {
        self.host.set_plain_body_character_shape(version, range)
    }

    pub fn body_font_size_at(&self, version: DocumentVersion, at: TextPosition) -> Result<i32, DocumentError> {
        self.host.body_font_size_at(version, at)
    }

    /// Sets the base font size in hundredths of a point.
    pub fn set_body_font_size(&mut self, version: DocumentVersion, range: TextRange, size: i32)
        -> Result<DocumentVersion, DocumentError>
    {
        self.host.set_body_font_size(version, range, size)
    }

    pub fn body_font_ids_at(&self, version: DocumentVersion, at: TextPosition) -> Result<[u16; 7], DocumentError> {
        self.host.body_font_ids_at(version, at)
    }

    /// Returns the first run's font IDs and the language slots that differ anywhere in the range.
    pub fn body_font_range_ids(&self, version: DocumentVersion, range: TextRange) -> Result<([u16; 7], [bool; 7]), DocumentError> {
        self.host.body_font_range_ids(version, range)
    }

    /// Lists declaration IDs and names for one of the seven language slots.
    pub fn is_plain_ttf_font(&self, version: DocumentVersion, language: usize, id: u16) -> Result<bool, DocumentError> {
        self.host.is_plain_ttf_font(version, language, id)
    }

    pub fn font_declarations(&self, version: DocumentVersion, language: usize) -> Result<Vec<(u16, String)>, DocumentError> {
        self.host.font_declarations(version, language)
    }

    /// Applies seven existing document-local font IDs to a UTF-8 body range.
    pub fn add_verified_ttf_to_body_fonts(
        &mut self, version: DocumentVersion, range: TextRange, names: [&str; 7], confirmed_ttf: [bool; 7],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.add_verified_ttf_to_body_fonts(version, range, names, confirmed_ttf)
    }

    pub fn set_body_font_ids(
        &mut self,
        version: DocumentVersion,
        range: TextRange,
        font_ids: [u16; 7],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_body_font_ids(version, range, font_ids)
    }

    /// 글자 모양's 장평, 자간, 상대 크기 and 글자 위치 at a body position.
    pub fn body_character_metrics_at(&self, version: DocumentVersion, at: TextPosition) -> Result<crate::BodyCharacterMetrics, DocumentError> {
        self.host.body_character_metrics_at(version, at)
    }

    /// Sets 장평, 자간, 상대 크기 and 글자 위치 for every language slot over `range`.
    pub fn set_body_character_metrics(
        &mut self, version: DocumentVersion, range: TextRange, metrics: crate::BodyCharacterMetrics,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_body_character_metrics(version, range, metrics)
    }

    /// 글자 모양's 확장 settings at a body position.
    pub fn body_character_effects_at(&self, version: DocumentVersion, at: TextPosition) -> Result<crate::BodyCharacterEffects, DocumentError> {
        self.host.body_character_effects_at(version, at)
    }

    /// Sets 글자 모양's 확장 settings over `range`.
    pub fn set_body_character_effects(
        &mut self, version: DocumentVersion, range: TextRange, effects: crate::BodyCharacterEffects,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_body_character_effects(version, range, effects)
    }

    /// The solid 테두리 colour and the 배경 colour of body text, as 글자 모양's 테두리/배경 shows them.
    pub fn body_character_decoration_at(&self, version: DocumentVersion, at: TextPosition) -> Result<(Option<[u8; 3]>, Option<[u8; 3]>), DocumentError> {
        self.host.body_character_decoration_at(version, at)
    }

    /// Gives body text a solid 테두리 and a 배경 colour; `None` removes each.
    pub fn set_body_character_decoration(
        &mut self, version: DocumentVersion, range: TextRange, border: Option<[u8; 3]>, fill: Option<[u8; 3]>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_body_character_decoration(version, range, border, fill)
    }

    /// 글자 모양's 테두리/배경 of body text: each side's line, 면 색 and 무늬.
    pub fn body_character_frame_at(&self, version: DocumentVersion, at: TextPosition) -> Result<crate::CharacterFrame, DocumentError> {
        self.host.body_character_frame_at(version, at)
    }

    /// Gives body text this 테두리/배경, as one undoable edit.
    pub fn set_body_character_frame(
        &mut self, version: DocumentVersion, range: TextRange, frame: crate::CharacterFrame,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_body_character_frame(version, range, frame)
    }

    /// Write the selected style as a declaration in a new, blank HWPX document.
    /// The selected paragraph style must use resources equivalent to those in a blank document.
    pub fn export_paragraph_style_copy(
        &self, version: DocumentVersion, style: u8, name: &str, path: std::path::PathBuf,
    ) -> Result<(SaveReceipt, u8), FileError> {
        self.host.export_paragraph_style_copy(version, style, name, path)
    }

    #[cfg(windows)]
    pub fn export_portable_paragraph_pair(
        &self, version: DocumentVersion, style: u8, path: &std::path::Path,
    ) -> Result<(), FileError> {
        self.host.export_portable_paragraph_pair(version, style, path)
    }

    /// Publishes the selected paragraph style and its complete next-style chain.
    #[cfg(windows)]
    pub fn export_portable_paragraph_styles(
        &self, version: DocumentVersion, style: u8, path: &std::path::Path,
    ) -> Result<(), FileError> {
        self.host.export_portable_paragraph_styles(version, style, path)
    }

    #[cfg(windows)]
    pub fn export_portable_paragraph_style_roots(
        &self, version: DocumentVersion, roots: &[u8], path: &std::path::Path,
    ) -> Result<(), FileError> {
        self.host.export_portable_paragraph_style_roots(version, roots, path)
    }

    #[cfg(windows)]
    pub fn export_portable_styles(&self, version: DocumentVersion, style: u8, path: &std::path::Path) -> Result<(), FileError> {
        self.host.export_portable_styles(version, style, path)
    }

    pub fn export_character_style_copy(
        &self, version: DocumentVersion, style: u8, name: &str, path: std::path::PathBuf,
    ) -> Result<(SaveReceipt, u8), FileError> {
        self.host.export_character_style_copy(version, style, name, path)
    }

    pub fn encode_document(&self, version: DocumentVersion, format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        self.host.encode(version, format)
    }

    /// Project the page selected by the committed caret in this exact document version.
    pub fn page_after_caret(
        &self, version: DocumentVersion, at: TextPosition, displayed: u32,
    ) -> Result<(Option<BodyCaretRect>, PageLayout), DocumentError> {
        self.host.page_after_caret(version, at, displayed)
    }

    #[cfg(windows)]
    pub fn group_text_hit(&self, version: DocumentVersion, page: u32, x: f64, y: f64)
        -> Option<crate::GroupTextHit> {
        self.host.group_text_hit(version, page, x, y)
    }

    #[cfg(windows)]
    pub fn nested_group_text_hit(
        &self, version: DocumentVersion, page: u32, x: f64, y: f64,
    ) -> Option<crate::NestedGroupTextHit> {
        self.host.nested_group_text_hit(version, page, x, y)
    }

    #[cfg(windows)]
    pub fn direct_group_text_hit(
        &self, version: DocumentVersion, page: u32, x: f64, y: f64,
    ) -> Option<crate::DirectGroupTextHit> {
        self.host.direct_group_text_hit(version, page, x, y)
    }

    /// N015: a direct child of a root body group under the point, of any shape kind.
    #[cfg(windows)]
    pub fn direct_group_shape_hit(
        &self, version: DocumentVersion, page: u32, x: f64, y: f64,
    ) -> Option<crate::DirectGroupShapeHit> {
        self.host.direct_group_shape_hit(version, page, x, y)
    }

    #[cfg(windows)]
    pub fn nested_group_text_view(
        &self, version: DocumentVersion, page: u32, x: f64, y: f64,
    ) -> Option<(crate::NestedGroupTextHit, String)> {
        self.host.nested_group_text_view(version, page, x, y)
    }

    /// N014: the line of a text box three or more group levels below a root body group.
    #[cfg(windows)]
    pub fn deep_group_text_view(
        &self, version: DocumentVersion, page: u32, x: f64, y: f64,
    ) -> Option<(crate::DeepGroupTextHit, String)> {
        self.host.deep_group_text_view(version, page, x, y)
    }

    #[cfg(windows)]
    pub fn direct_group_text_view(
        &self, version: DocumentVersion, page: u32, x: f64, y: f64,
    ) -> Option<(crate::DirectGroupTextHit, String)> {
        self.host.direct_group_text_view(version, page, x, y)
    }

    pub fn page_layout(&self, version: DocumentVersion, pages: Range<u32>) -> Result<PageLayout, DocumentError> {
        self.host.layout(version, pages)
    }

    /// Reads supported HWPX body line numbering.
    pub fn section_line_numbers(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<crate::SectionLineNumbers, DocumentError> {
        self.host.section_line_numbers(version, section)
    }

    pub fn section_page_border_policy(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<crate::SectionPageBorderPolicy, DocumentError> {
        self.host.section_page_border_policy(version, section)
    }

    /// Returns the effective default tab interval in HWPUNIT (1/100 pt).
    pub fn section_default_tab_spacing(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<crate::PageLength, DocumentError> {
        self.host.section_default_tab_spacing(version, section)
    }

    #[cfg(windows)]
    pub fn page_number_placement(&self, version: DocumentVersion)
        -> Result<Option<crate::PageNumberPlacement>, DocumentError>
    {
        self.host.page_number_placement(version)
    }

    #[cfg(windows)]
    pub fn check_first_hwpx_page_number(&self, version: DocumentVersion, anchor: Paragraph) -> Result<(), DocumentError> {
        self.host.check_first_hwpx_page_number(version, anchor)
    }

    #[cfg(windows)]
    pub fn set_page_number_placement(&mut self, version: DocumentVersion, anchor: Paragraph,
        previous: Option<crate::PageNumberPlacement>, position: crate::PageNumberLocation,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_page_number_placement(version, anchor, previous, position)
    }

    pub(crate) fn set_section_line_numbers_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, settings: crate::SectionLineNumbers,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_section_line_numbers_with_recording(version, section, settings, publish)
    }

    /// Changes HWPX line numbering in one undoable edit.
    pub fn set_section_line_numbers(
        &mut self, version: DocumentVersion, section: usize, settings: crate::SectionLineNumbers,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_line_numbers(version, section, settings)
    }

    pub fn set_section_page_border_policy(
        &mut self, version: DocumentVersion, section: usize, settings: crate::SectionPageBorderPolicy,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_page_border_policy(version, section, settings)
    }

    /// Changes the default tab interval in one undoable edit.
    pub(crate) fn set_section_default_tab_spacing_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, spacing: crate::PageLength,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_section_default_tab_spacing_with_recording(version, section, spacing, publish)
    }

    pub fn set_section_default_tab_spacing(
        &mut self, version: DocumentVersion, section: usize, spacing: crate::PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_default_tab_spacing(version, section, spacing)
    }

    /// G068: sets a section's default tab spacing and records it only after `validate` accepted
    /// the page at `caret` (or the first page) of the changed document. A refused page restores
    /// the document without a new revision or history entry and returns the error. An unchanged
    /// spacing returns the version and no page.
    pub fn set_section_default_tab_spacing_for_preview(
        &mut self, version: DocumentVersion, section: usize, spacing: crate::PageLength, caret: TextPosition,
        displayed: u32, validate: impl Fn(PageLayout, u32) -> Result<crate::DocumentPage, DocumentError>,
    ) -> Result<(DocumentVersion, Option<crate::DocumentPage>), DocumentError> {
        self.host.set_section_default_tab_spacing_for_preview(version, section, spacing, caret, displayed, validate)
    }

    pub(crate) fn project_table_cells(
        &self, version: DocumentVersion, pages: Range<u32>,
    ) -> Result<Vec<crate::model::TableCellPage>, DocumentError> {
        self.host.project_table_cells(version, pages)
    }

    /// 개요 번호 모양: each outline level's format string and number format code.
    pub fn outline_scheme(&self, version: DocumentVersion) -> Result<[(String, u8); 7], DocumentError> {
        self.host.outline_scheme(version)
    }

    /// Gives the outline levels new marks, as one undoable edit.
    pub fn set_outline_scheme(&mut self, version: DocumentVersion, levels: &crate::text_format::OutlineScheme<'_>) -> Result<DocumentVersion, DocumentError> {
        self.host.set_outline_scheme(version, levels)
    }

    /// Whether a 구분선 is drawn between one section's columns.
    pub fn section_column_separator(&self, version: DocumentVersion, section: usize) -> Result<Option<(u8, u8, u32)>, DocumentError> {
        self.host.section_column_separator(version, section)
    }

    /// 어느 문서에서나 읽는 쪽 번호: (위치 1–10, 번호 모양 0–5, 줄표 넣기).
    pub fn section_page_number_anywhere(&self, version: DocumentVersion, section: usize) -> Result<Option<(u8, u8, bool)>, DocumentError> {
        self.host.section_page_number_anywhere(version, section)
    }

    /// 어느 문서에서나 넣는 쪽 번호: (문단, 위치, 번호 모양, 줄표 넣기).
    pub fn set_section_page_number_anywhere(
        &mut self, version: DocumentVersion, section: usize, number: (usize, u8, u8, bool),
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_page_number_anywhere(version, section, number)
    }

    /// 쪽 번호의 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) 과 줄표 넣기.
    pub fn section_page_number_style(&self, version: DocumentVersion, section: usize) -> Result<Option<(u8, bool)>, DocumentError> {
        self.host.section_page_number_style(version, section)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    pub fn section_column_direction(&self, version: DocumentVersion, section: usize) -> Result<u8, DocumentError> {
        self.host.section_column_direction(version, section)
    }

    /// Draws or removes the 구분선 between one section's columns, as one undoable edit.
    pub fn set_section_column_separator(
        &mut self, version: DocumentVersion, section: usize, line: Option<(u8, u8, u32)>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_column_separator(version, section, line)
    }

    /// 쪽 번호의 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) 과 줄표 넣기.
    pub fn set_section_page_number_style(
        &mut self, version: DocumentVersion, section: usize, style: Option<(u8, bool)>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_page_number_style(version, section, style)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    pub fn set_section_column_direction(
        &mut self, version: DocumentVersion, section: usize, direction: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_column_direction(version, section, direction)
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    pub fn section_column_kind(&self, version: DocumentVersion, section: usize) -> Result<u8, DocumentError> {
        self.host.section_column_kind(version, section)
    }

    /// Turns one section's columns into 일반 단 (0), 배분 단 (1) or 평행 단 (2), as one undoable edit.
    pub fn set_section_column_kind(
        &mut self, version: DocumentVersion, section: usize, kind: u8,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_column_kind(version, section, kind)
    }

    /// 단별 너비: each column's width and the gap after it, in HWPUNIT; the last gap is 0.
    pub fn section_column_widths(&self, version: DocumentVersion, section: usize) -> Result<Vec<(u32, u32)>, DocumentError> {
        self.host.section_column_widths(version, section)
    }

    /// Gives one section's two or more columns widths of their own, as one undoable edit.
    pub fn set_section_column_widths(
        &mut self, version: DocumentVersion, section: usize, columns: &[(u32, u32)],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_column_widths(version, section, columns)
    }

    /// Reads one section's equal-width column count and gap in HWPUNIT.
    pub fn section_columns(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<(u8, crate::PageLength), DocumentError> {
        self.host.section_columns(version, section)
    }

    /// Sets equal-width columns in one undoable edit.
    pub(crate) fn set_section_columns_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, count: u8, gap: PageLength,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_section_columns_with_recording(version, section, count, gap, publish)
    }

    pub fn set_section_columns(
        &mut self, version: DocumentVersion, section: usize, count: u8, gap: crate::PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_columns(version, section, count, gap)
    }

    /// Reads a section's uniform solid background as RGB.
    /// Applies pre-read, approved PNG bytes as the first page's background.
    pub fn set_section_png_background(
        &mut self, version: DocumentVersion, section: usize, bytes: &[u8], sha256: [u8; 32],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_png_background(version, section, bytes, sha256)
    }

    pub fn section_png_background_sha256(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<Option<[u8; 32]>, DocumentError> {
        self.host.section_png_background_sha256(version, section)
    }

    pub fn section_solid_background(&self, version: DocumentVersion, section: usize) -> Result<Option<[u8; 3]>, DocumentError> {
        self.host.section_solid_background(version, section)
    }

    pub(crate) fn set_section_solid_background_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, color: Option<[u8; 3]>,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_section_solid_background_with_recording(version, section, color, publish)
    }

    pub fn set_section_solid_background(&mut self, version: DocumentVersion, section: usize, color: Option<[u8; 3]>) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_solid_background(version, section, color)
    }

    pub fn section_parity_background(&self, version: DocumentVersion, section: usize, parity: crate::BackgroundParity) -> Result<Option<[u8; 3]>, DocumentError> {
        self.host.section_parity_background(version, section, parity)
    }

    pub fn section_page_gradient(&self, version: DocumentVersion, section: usize, parity: Option<crate::BackgroundParity>) -> Result<Option<crate::PageGradient>, DocumentError> {
        self.host.section_page_gradient(version, section, parity)
    }

    pub fn set_section_parity_background(&mut self, version: DocumentVersion, section: usize, parity: crate::BackgroundParity, color: Option<[u8; 3]>) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_parity_background(version, section, parity, color)
    }

    pub fn set_section_page_gradient(&mut self, version: DocumentVersion, section: usize, parity: Option<crate::BackgroundParity>, gradient: crate::PageGradient) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_page_gradient(version, section, parity, gradient)
    }

    pub fn replace_section_page_gradient(&mut self, version: DocumentVersion, section: usize, parity: Option<crate::BackgroundParity>, color: Option<[u8; 3]>) -> Result<DocumentVersion, DocumentError> {
        self.host.replace_section_page_gradient(version, section, parity, color)
    }

    /// Reads a section's basic one-line master shared by odd and even pages.
    pub fn section_master_line(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<Option<String>, DocumentError> {
        self.host.section_master_line(version, section)
    }

    /// Reads the horizontal offset of a supported shared master-page line.
    pub fn section_master_position(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<crate::PageLength, DocumentError> {
        self.host.section_master_position(version, section)
    }

    /// Changes or clears a basic one-line master as one undoable edit.
    pub fn set_section_master_line(
        &mut self, version: DocumentVersion, section: usize, text: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_master_line(version, section, text)
    }

    pub(crate) fn section_master_line_style(
        &self, version: DocumentVersion, section: usize,
    ) -> Result<crate::contracts::MasterLineStyle, DocumentError> {
        self.host.section_master_line_style(version, section)
    }

    pub(crate) fn record_section_master_line<P>(
        &mut self, version: DocumentVersion, section: usize, text: Option<&str>,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.record_section_master_line(version, section, text, publish)
    }

    /// Moves a supported shared master-page line horizontally in one edit.
    pub fn set_section_master_position(
        &mut self, version: DocumentVersion, section: usize, position: crate::PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_master_position(version, section, position)
    }

    pub(crate) fn set_table_row_break_with_recording<E>(
        &mut self, version: DocumentVersion, table: TableAddress, settings: crate::TablePagination,
        publish: impl FnOnce() -> Result<(), E>,
    ) -> Result<Result<DocumentVersion, E>, DocumentError> {
        self.host.set_table_row_break_with_recording(version, table, settings, publish)
    }

    pub(crate) fn set_master_position_with_recording<E>(
        &mut self, version: DocumentVersion, section: usize, position: crate::PageLength,
        publish: impl FnOnce() -> Result<(), E>,
    ) -> Result<Result<DocumentVersion, E>, DocumentError> {
        self.host.set_master_position_with_recording(version, section, position, publish)
    }

    pub fn section_page_setup(
        &self,
        version: DocumentVersion,
        section: usize,
    ) -> Result<SectionPageSetup, DocumentError> {
        self.host.section_page_setup(version, section)
    }

    /// Updates a supported section's paper stock, orientation and margins in one history entry.
    pub fn set_section_page_setup(
        &mut self,
        version: DocumentVersion,
        section: usize,
        setup: SectionPageSetup,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_page_setup(version, section, setup)
    }

    pub(crate) fn set_section_page_setup_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, setup: SectionPageSetup,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_section_page_setup_with_recording(version, section, setup, publish)
    }

    /// A section's 제본 (한쪽, 맞쪽 or 위로).
    pub fn section_page_binding(&self, version: DocumentVersion, section: usize) -> Result<crate::PageBinding, DocumentError> {
        self.host.section_page_binding(version, section)
    }

    /// Stores 제본 for a run of sections in one history entry.
    pub fn set_section_range_page_binding(
        &mut self, version: DocumentVersion, sections: std::ops::Range<usize>, binding: crate::PageBinding,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_range_page_binding(version, sections, binding)
    }
    /// A section's 줄 격자 and 글자 격자 pitches (HWPUNIT, 0 off).
    pub fn section_page_grid(&self, version: DocumentVersion, section: usize) -> Result<(i16, i16), DocumentError> {
        self.host.section_page_grid(version, section)
    }

    /// Stores 줄 격자 and 글자 격자 for a run of sections in one history entry.
    pub fn set_section_range_page_grid(
        &mut self, version: DocumentVersion, sections: std::ops::Range<usize>, grid: (i16, i16),
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_range_page_grid(version, sections, grid)
    }


    pub fn set_all_section_page_setup(
        &mut self,
        version: DocumentVersion,
        setup: SectionPageSetup,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_all_section_page_setup(version, setup)
    }

    pub fn set_section_range_page_setup(
        &mut self,
        version: DocumentVersion,
        sections: Range<usize>, setup: SectionPageSetup,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_section_range_page_setup(version, sections, setup)
    }

    /// Returns actual engine geometry for a valid body position at the current version.
    pub fn caret_rect(&self, version: DocumentVersion, at: TextPosition) -> Result<BodyCaretRect, DocumentError> {
        self.host.caret_rect(version, at)
    }

    /// Resolves page-local DIPs into a body edit position at the requested document version.
    pub fn hit_test_body(
        &self,
        version: DocumentVersion,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<TextPosition>, DocumentError> {
        self.host.hit_test_body(version, page_index, x, y)
    }

    /// Renders the specified zero-based, half-open page range at the requested version.
    pub fn pdf_bytes(&self, version: DocumentVersion, pages: Range<u32>) -> Result<Vec<u8>, DocumentError> {
        self.host.pdf_bytes(version, pages)
    }

    /// The print PDF without the object kinds `omit` names: 1 그리기 개체, 2 그림 개체, 4 양식 개체.
    pub fn print_pdf_bytes(&self, version: DocumentVersion, pages: Range<u32>, omit: u8) -> Result<Vec<u8>, DocumentError> {
        self.host.print_pdf(version, pages, omit)
    }

    /// The number each page prints (쪽 번호 매기기 and 새 번호 applied), in page order.
    pub fn printed_page_numbers(&self, version: DocumentVersion) -> Result<Vec<u32>, DocumentError> {
        self.host.printed_page_numbers(version)
    }

    /// Renders a preview snapshot of only the requested zero-based pages, in order.
    pub fn preview_pdf_pages(&self, version: DocumentVersion, pages: &[u32]) -> Result<Vec<u8>, DocumentError> {
        self.host.preview_pdf_pages(version, pages)
    }

    /// Creates and verifies a new PDF file without changing the editing document's file binding.
    pub fn export_new_pdf(
        &self,
        version: DocumentVersion,
        pages: Range<u32>,
        path: PathBuf,
    ) -> Result<PdfReceipt, FileError> {
        self.host.export_new_pdf(version, pages, path)
    }

    /// Updates workspace edit protection only for the current version of a document owned by this editor.
    #[cfg(windows)]
    pub fn bind_workspace_edit_policy(&mut self, version: DocumentVersion, profile: Option<PathBuf>, path: PathBuf) {
        self.host.bind_edit_policy(version, profile, path);
    }

    /// Saves the current revision of a bound document after checking that the original file still matches.
    pub fn save_document(&mut self, version: DocumentVersion) -> Result<SaveReceipt, FileError> {
        self.host.save_document(version)
    }

    /// Records a named snapshot only after the normal bound save is verified.
    #[cfg(windows)]
    pub fn save_workspace_document(
        &mut self, version: DocumentVersion, store: &mut crate::workspaces::WorkspaceStore,
        workspace: crate::workspaces::WorkspaceId, document: &str, name: &str,
    ) -> Result<crate::document_history::WorkspaceSaveOutcome, FileError> {
        use crate::document_history::{WorkspaceHistory, WorkspaceSaveOutcome, authorize_save_path};
        let authorization = authorize_save_path(store, workspace, self.host.bound_save_path(version)?);
        let (receipt, history) = self.host.save_document_with_history(version, |receipt, bytes| {
            let _held = authorization?;
            let _current = authorize_save_path(store, workspace, &receipt.path)?;
            WorkspaceHistory::open(store, workspace)?.record_verified(document, name, receipt, bytes)
        })?;
        Ok(WorkspaceSaveOutcome { receipt, history })
    }

    /// Resolves the permanent ID of the current verified binding for timeline lookup.
    #[cfg(windows)]
    pub fn rename_workspace_binding(
        &mut self, version: DocumentVersion, store: &mut crate::workspaces::WorkspaceStore,
        prepared: crate::workspaces::PreparedDocumentRename,
    ) -> std::io::Result<std::path::PathBuf> {
        self.host.rename_workspace_binding(version, store, prepared)
    }

    #[cfg(windows)]
    pub fn workspace_history_document_id(
        &self, version: DocumentVersion, store: &mut crate::workspaces::WorkspaceStore,
        workspace: crate::workspaces::WorkspaceId,
    ) -> std::io::Result<Option<String>> {
        use crate::automatic_history::{Registry, authorize};
        use std::io::Error;
        let file_error = |error: FileError| Error::other(format!("{error:?}"));
        let _parent = authorize(store, workspace, self.host.bound_save_path(version).map_err(file_error)?)?;
        let registry = Registry::open(store, workspace)?;
        match self.host.bound_history_stamp(version).map_err(file_error)? {
            Some(stamp) => registry.lookup(stamp),
            None => Ok(None),
        }
    }

    /// Prepares history for an approved in-memory edit without writing the source.
    #[cfg(windows)]
    pub fn capture_approved_edit_history(
        &self, version: DocumentVersion, profile: &std::path::Path, format: DocumentFormat,
    ) -> std::io::Result<Option<crate::document_history::ApprovedEditHistory>> {
        use std::io::Error;
        let path = match self.host.bound_save_path(version) {
            Ok(path) => path,
            Err(FileError::NoFileBinding) => return Ok(None),
            Err(error) => return Err(Error::other(format!("{error:?}"))),
        };
        crate::automatic_history::ApprovedEditHistory::capture(self, profile, path, version, format, || {
            self.host.bound_history_stamp(version).map_err(|error| Error::other(format!("{error:?}")))?
                .ok_or_else(|| Error::other("missing bound file stamp"))
        })
    }

    /// Returns a verified disk receipt and the independent automatic history event.
    #[cfg(windows)]
    pub fn save_document_with_automatic_history(
        &mut self, version: DocumentVersion, new_path: Option<PathBuf>,
        store: &mut crate::workspaces::WorkspaceStore, workspace: crate::workspaces::WorkspaceId,
    ) -> Result<(SaveReceipt, std::io::Result<String>), FileError> {
        use crate::automatic_history::{Registry, authorize};
        let selected = match &new_path {
            Some(path) => path,
            None => self.host.bound_save_path(version)?,
        };
        let authorization = authorize(store, workspace, selected);
        let recovery = if new_path.is_none() && authorization.is_ok() {
            Registry::open(store, workspace)
                .and_then(|registry| self.host.recover_bound_history(version, store, &registry))
        } else {
            Ok(())
        };
        self.host.save_with_automatic_history(version, new_path, |receipt, bytes, before, after| {
            let _parent = authorization?;
            let _current_parent = authorize(store, workspace, &receipt.path)?;
            let registry = Registry::open(store, workspace)?;
            let after = after.ok_or_else(|| std::io::Error::other("missing verified file stamp"))?;
            let document = registry.advance(before, after)?;
            let recorded = registry.record_save(store, &document, receipt, bytes);
            recovery.and(recorded)
        })
    }

    /// Creates an isolated, source-bound blank-story review copy when the scoped writer applies.
    #[doc(hidden)]
    #[cfg(windows)]
    pub fn save_blank_story_review_copy(
        &self, version: DocumentVersion, source: &crate::view_preferences::VerifiedViewSource,
        section: usize, kind: HeaderFooterKind, path: PathBuf,
    ) -> Result<bool, FileError> {
        self.host.save_blank_story_review_copy(version, source, section, kind, path)
    }

    /// Writes to an unoccupied destination and binds the current revision to it after success.
    pub fn save_new_file(&mut self, version: DocumentVersion, path: PathBuf) -> Result<SaveReceipt, FileError> {
        self.host.save_new_file(version, path)
    }

    /// Publishes a separate HWPX copy of the current bound revision without changing its binding or history.
    #[cfg(windows)]
    pub fn export_password_protected_hwpx_copy(
        &self, version: DocumentVersion, path: PathBuf, password: &[u8], confirmation: &[u8],
    ) -> Result<SaveReceipt, crate::PasswordCopyError> {
        self.export_password_protected_copy(version, path, DocumentFormat::Hwpx, password, confirmation)
    }

    /// Publishes a separate protected copy in the exact format of the current file binding.
    #[cfg(windows)]
    pub fn export_password_protected_copy(
        &self, version: DocumentVersion, path: PathBuf, format: DocumentFormat,
        password: &[u8], confirmation: &[u8],
    ) -> Result<SaveReceipt, crate::PasswordCopyError> {
        self.host.export_password_protected_copy(version, path, format, password, confirmation)
    }

    /// Releases the live document and its file binding. Reopening creates a new document ID.
    pub fn close_document(&mut self, version: DocumentVersion) -> Result<(), DocumentError> {
        self.host.close_document(version)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TableFormulaComparison {
    pub(crate) target: CellParagraph,
    pub(crate) expression: String,
    pub(crate) stored: String,
    pub(crate) calculated: String,
}

#[cfg(all(test, windows))]
#[path = "n009_formula_read_test.rs"]
mod n009_formula_read_test;

#[cfg(all(test, windows))]
#[path = "n004_merged_paragraph_bound_test.rs"]
mod n004_merged_paragraph_bound_test;

/// A version- and editor-bound preview for one stored SUM field.
#[derive(Debug)]
pub struct StoredSumApproval {
    editor: std::sync::Arc<()>,
    version: DocumentVersion,
    source: CellParagraph,
    plan: crate::adapters::StoredSumPlan,
    #[cfg(windows)]
    binding: Option<crate::view_preferences::VerifiedViewSource>,
}

impl StoredSumApproval {
    pub fn field_id(&self) -> u32 { self.plan.field_id() }
    pub fn expression(&self) -> &str { self.plan.expression() }
    pub fn stored(&self) -> &str { self.plan.stored() }
    pub fn calculated(&self) -> &str { self.plan.calculated() }
}

#[cfg(windows)]
pub struct HwpSumCopyApproval {
    editor: std::sync::Arc<()>,
    version: DocumentVersion,
    source: CellParagraph,
    binding: crate::view_preferences::VerifiedViewSource,
    copy: crate::adapters::BoundHwpSumCopy,
}

#[cfg(windows)]
impl HwpSumCopyApproval {
    pub fn stored(&self) -> &str { self.copy.stored() }
    pub fn calculated(&self) -> &str { self.copy.calculated() }
}

#[cfg(test)]
mod object_caption_tests {
    use crate::DocumentFormat;

    /// Hangul 2024 (12-14, COM): 캡션 넣기 on a chosen picture or equation puts "그림 n" or
    /// "수식 n" under it (fixture `hangul-object-captions-before` is Hangul's document before the
    /// captions). Each caption is one edit that one undo takes back and one redo puts again, in
    /// both formats, and an object takes one caption.
    #[test]
    fn a_picture_and_an_equation_take_a_caption_each_with_one_undo() {
        let hwp: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../engine/rhwp-wrap/tests/fixtures/hangul-object-captions-before.hwp"));
        let hwpx: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../engine/rhwp-wrap/tests/fixtures/hangul-object-captions-before.hwpx"));
        for (format, fixture) in [(DocumentFormat::Hwp, hwp), (DocumentFormat::Hwpx, hwpx)] {
            let mut editor = crate::open();
            let version = editor.open_document(fixture).unwrap();
            let words = |editor: &crate::Jueony, version| -> String {
                editor.page_layout(version, 0..1).unwrap().pages[0].text.iter().map(|run| run.text.as_str()).collect::<Vec<_>>().join("|")
            };
            let page = editor.page_layout(version, 0..1).unwrap().pages.remove(0);
            let picture = page.pictures[0].owner.expect("a body picture");
            let equation = page.equations[0].owner;
            let bare_words = words(&editor, version);
            assert!(!bare_words.contains("그림"), "{format:?}");

            let pictured = editor.create_object_caption(version, picture, "").unwrap();
            let pictured_words = words(&editor, pictured);
            assert!(pictured_words.contains("|그림 |1|"), "{format:?}: {pictured_words}");
            assert!(editor.create_object_caption(pictured, picture, "").is_err(), "{format:?}: one caption");
            let both = editor.create_object_caption(pictured, equation, "").unwrap();
            assert!(words(&editor, both).contains("수식"), "{format:?}: {}", words(&editor, both));

            let undone = editor.undo(both).unwrap();
            assert_eq!(words(&editor, undone), pictured_words, "{format:?}: one undo takes the equation's caption");
            let bare = editor.undo(undone).unwrap();
            assert_eq!(words(&editor, bare), bare_words, "{format:?}: and one more the picture's");
            let redone = editor.redo(bare).unwrap();
            assert_eq!(words(&editor, redone), pictured_words, "{format:?}: one redo puts it again");
        }
    }
}

#[cfg(test)]
mod story_char_overlap_tests {
    use crate::{DocumentFormat, HeaderFooterKind, ModifyData, StoryParagraph};

    /// Hangul 2024 (12-16, COM): a 글자 겹치기 goes into a 머리말 as in the body (fixture
    /// `hangul-char-overlap-story` holds 머리⑫뒤). Each 넣기, 고치기 and removal there is one
    /// undo step, and the control stays through saving in both formats.
    #[test]
    fn a_header_takes_a_char_overlap_with_one_undo_each() {
        let hwp: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../engine/rhwp-wrap/tests/fixtures/hangul-char-overlap-story.hwp"));
        let hwpx: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../engine/rhwp-wrap/tests/fixtures/hangul-char-overlap-story.hwpx"));
        let circle = |chars: &str, shape| ModifyData::CharOverlap { chars: chars.into(), shape, size: -3, inside: false };
        for fixture in [hwp, hwpx] {
            let mut editor = crate::open();
            let version = editor.open_document(fixture).unwrap();
            let owner = editor.header_footers(version, 0).unwrap().into_iter().find(|owner| owner.kind == HeaderFooterKind::Header).unwrap();
            let story = StoryParagraph::HeaderFooter { owner, paragraph: 0 };
            let hangul = vec![("머리".len(), circle("12", 1))];
            assert_eq!(editor.story_char_overlaps(version, story).unwrap(), hangul);
            let (inserted, caret) = editor.insert_story_char_overlap(version, story, 0..0, "가", 3, -3, false).unwrap();
            assert_eq!(caret, 0);
            let both = vec![(0, circle("가", 3)), ("머리".len(), circle("12", 1))];
            assert_eq!(editor.story_char_overlaps(inserted, story).unwrap(), both);
            let changed = editor.change_story_char_overlap(inserted, story, 0, Some(("나", 4, -3, false))).unwrap();
            assert_eq!(editor.story_char_overlaps(changed, story).unwrap()[0], (0, circle("나", 4)));
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let mut reopened = crate::open();
                let saved = reopened.open_document(&editor.encode_document(changed, format).unwrap()).unwrap();
                let owner = reopened.header_footers(saved, 0).unwrap().into_iter().find(|owner| owner.kind == HeaderFooterKind::Header).unwrap();
                let story = StoryParagraph::HeaderFooter { owner, paragraph: 0 };
                assert_eq!(reopened.story_char_overlaps(saved, story).unwrap(), editor.story_char_overlaps(changed, story).unwrap(), "{format:?}");
            }
            let removed = editor.change_story_char_overlap(changed, story, 0, None).unwrap();
            assert_eq!(editor.story_char_overlaps(removed, story).unwrap(), hangul);
            let back = editor.undo(removed).unwrap();
            assert_eq!(editor.story_char_overlaps(back, story).unwrap()[0], (0, circle("나", 4)));
            let back = editor.undo(back).unwrap();
            assert_eq!(editor.story_char_overlaps(back, story).unwrap(), both);
            let back = editor.undo(back).unwrap();
            assert_eq!(editor.story_char_overlaps(back, story).unwrap(), hangul);
            // What cannot be stored is refused.
            assert!(editor.insert_story_char_overlap(back, story, 0..0, "가 나", 1, -3, false).is_err());
        }
    }
}
