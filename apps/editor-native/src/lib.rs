#[cfg(windows)]
pub mod mutation_lock_store;
pub mod mutation_policy;
pub mod memo_editing;
pub mod annotations;
pub use model::{ParagraphStyleBasics, ParagraphStyleDetails, ParagraphStyleOwners, ParagraphTabStop, ParagraphTabs};
pub use model::{BodyRuby, CellFormula, FieldInputSpec, ModifyData, ModifyKind, ModifyTarget, NoteShape, PageBorderEntry, PageBorderLine, PageBorderSetting, PageFill, PageFillPicture, PageNumberLocation, PageNumberPlacement};
pub use model::{CrossReferenceTarget, ReferencePlace};
pub use model::{BodyOleObject, OleFrame, PageOleObject};
#[path = "domain/object_change.rs"]
mod object_change;
pub use object_change::{NewObjectLook, ObjectChange, ObjectOrder, apply_new_object_look, has_new_object_look, set_new_object_look};
pub use adapters::{
    ObjectAlignment, ObjectEquation, ObjectFill, ObjectGradient, ObjectKind, ObjectLine, ObjectLook, ObjectPicture, ObjectShadow,
    ObjectTextBox, PictureGlowLook, PictureReflectionLook, PictureShadowLook,
};
pub use model::{DeepGroupTextHit, DirectGroupShapeHit, DirectGroupTextHit, GroupTextHit, NestedGroupTextHit};
pub use model::{DirectCellEndnoteAddress, DirectCellEndnoteText};
pub use model::{
    PRESENTATION_EFFECTS, Presentation, PresentationAsset, PresentationColor, PresentationFill, PresentationGradation,
    PresentationImage,
};
#[path = "adapters/rhwp_wrap.rs"]
mod adapters;
mod metafile_png;
/// A metafile (EMF or WMF) drawn on white as a PNG; the 붙이기 of a copied OLE object as a picture uses it too.
pub use metafile_png::metafile_png;
pub use metafile_png::metafile_file_png;
pub use adapters::{PlainRectangleFragment, PlainTableFragment};
pub mod cell_looks;
/// Painted outlines and pictures of drawing objects, shared with the engine without copying.
pub use adapters::{InkCommand, InkPaint, InkSegment, InkStroke};
/// 차트 and 글맵시 as their dialogs show and change them.
pub use adapters::{DrawnContent, TextArtLook, chart_spec};
pub use model::{ObjectPath, ObjectStep, PageDrawing, PageDrawings, PageObject, PageObjectKind};
pub mod picture_edits;
/// Every paragraph of a document and the changes 찾아 바꾸기, 조판 부호 지우기 and 차례 make to them.
pub use adapters::story_edits;
pub use adapters::engine_calls::{document_copy, read_linked_pictures_on_open, translated_document, translation_texts};
/// Makes a PDF of chosen pages, on any thread.
pub type PagesJob = Box<dyn FnOnce() -> Result<Vec<u8>, DocumentError> + Send>;
/// Makes the HWPX a conversion starts from, on any thread.
pub type ConversionJob = Box<dyn FnOnce() -> Option<Vec<u8>> + Send>;
pub mod bookmark_editing;
pub mod floating_picture_editing;
pub mod object_geometry;
mod contracts;
pub mod document_compare;
pub mod document_security;
pub mod document_context;
pub mod document_read_loop;
#[cfg(windows)]
pub mod agent_ports;
#[cfg(windows)]
pub mod agent_context;
#[cfg(windows)]
pub mod agent_run_record;
#[cfg(windows)]
pub mod agent_loop;
#[cfg(windows)]
pub mod agent_recipe;
#[cfg(windows)]
pub mod agent_scope;
#[cfg(windows)]
pub mod agent_story;
#[cfg(windows)]
pub mod document_read_seed;
pub mod document_reading;
pub mod selection_read;
pub mod table_ops;
#[path = "domain/services/editing.rs"]
mod editing;
mod factory;
/// Character and paragraph shapes, new lists and inserted objects in any story.
pub mod text_format;
pub mod field_editing;
#[cfg(windows)]
#[path = "adapters/protected_file.rs"]
mod protected_file;
#[path = "adapters/file_storage.rs"]
mod file_storage;
mod host;
#[path = "domain/services/history.rs"]
mod history;
mod jueony;
pub mod note_editing;
mod story_screens;
pub use story_screens::{DocumentStories, EditedStory, MasterPageChange, MasterPageInfo, MasterPageKind, StoryScreen, TextBoxPlace};
pub mod layout_audit;
pub mod macro_recipe;
pub mod macro_replay;
pub mod business_form;
#[cfg(windows)]
pub mod business_template;
#[cfg(windows)]
pub mod business_review_bundle;
#[cfg(windows)]
pub mod macro_store;
#[path = "domain/search.rs"]
pub mod search;
#[path = "domain/model.rs"]
mod model;
#[path = "domain/text_direction.rs"]
mod text_direction;
pub use text_direction::{TextDirection, TextDirectionTarget};
#[path = "domain/text_change.rs"]
mod text_change;
pub mod tracked_changes;
pub use text_change::{StoryPosition, TextChange};
pub mod clip_model;
#[cfg(windows)]
pub mod model_runtime;
#[cfg(windows)]
pub mod reference_index;
#[cfg(windows)]
pub mod reference_open_snapshot;
#[cfg(windows)]
pub mod pdf_reference;
#[cfg(windows)]
pub mod reference_transfer;
#[cfg(windows)]
pub mod temporary_references;
// N033·G084·G126: the model asks attached references for evidence through a local tool port.
#[cfg(windows)]
pub mod reference_agent;
// N036: BM25 and hybrid passage ranking that the reference tool offers the model.
#[cfg(windows)]
pub mod reference_ranking;
#[cfg(windows)]
pub mod docx_copy;
#[cfg(windows)]
pub mod pdf_copy;
#[cfg(windows)]
pub mod pdf_ocr_copy;
// 다른 이름으로 저장하기's other formats, 블록 저장, 모바일 최적화 문서, PDF·그림 변환.
#[cfg(windows)]
pub mod office_formats;
#[path = "office_formats/copy_part.rs"]
mod copy_part;
pub use copy_part::CopyPart;
mod recovery;
#[cfg(windows)]
mod protected_page;
#[cfg(windows)]
pub use protected_page::ProtectedFirstPage;
#[path = "adapters/recovery_scope.rs"]
mod recovery_scope;
pub use recovery_scope::{RecoveryScopeError, RecoveryScopeKey, RecoveryScopePhase, RecoveryScopePin};
#[cfg(windows)]
pub use recovery_scope::{
    ConversionResume, UnresolvedConversion, discard_unresolved_conversion, resume_protected_conversions, unresolved_conversions,
};
#[path = "adapters/recovery_store.rs"]
mod recovery_store;
#[cfg(windows)]
pub mod view_preferences;
#[cfg(windows)]
pub mod story_evidence;
#[cfg(windows)]
pub mod environment_defaults;
#[cfg(windows)]
pub mod screen_state;
#[cfg(windows)]
pub mod workspaces;
#[allow(dead_code)]
#[path = "../../editor/src-tauri/src/storage.rs"]
mod native_storage;
#[cfg(windows)]
pub mod document_history;
#[cfg(windows)]
pub use jueony::workspace_history_restore;
#[cfg(windows)]
mod automatic_history;

pub use contracts::{CellCharacterFormat, CellVerticalAlignment, DocumentError, DocumentFormat};
pub use editing::cell_find::{CellReplacementReceipt, CellSearchFragment, CellSearchLocation, CellTextMatch, CellTextMatches};
pub use editing::nested_cell_find::{CellPathStep, NestedCellAddress, NestedCellTextMatch, NestedCellTextMatches};
pub use file_storage::{FileError, PdfReceipt, SaveReceipt};
pub use host::save::SaveStage;
#[cfg(windows)]
pub use host::protected_conversion::ProtectedConversionError;
#[cfg(all(windows, feature = "native-isolated-desktop-tests"))]
pub use file_storage::{observe_next_save_final_probe, observe_next_save_publish, observe_next_save_readback};
#[cfg(windows)]
pub use protected_file::{PasswordChangeError, PasswordCopyError, PreparedUnprotectedCopy, ProtectedCopyEditSession, ProtectedFileOpen, ProtectedFileReadSession};
#[cfg(windows)]
pub use host::{PreparedFileOpen, PreparedPlainFile};
pub use host::security::CopyPassword;
#[cfg(windows)]
#[doc(hidden)]
pub use file_storage::pdf_file::write_new_pdf;
pub use model::PageHideFlags;
#[cfg(windows)]
pub use jueony::{final_two_line_approval, user_style_shortcuts};
pub use jueony::{BodyPagePaperPastePreview, PageHidePreview, SectionBreakPreview, SectionBreakSettings, SectionMergePreview, PngBodyPageAppendPreview, PngBodyPageTransferPreview};

pub use jueony::{BodyPageRemovalPreview, BodyPageTextCopyPreview, BodyPageWeightCopyPreview, Jueony, StoredSumApproval, open};
#[cfg(windows)]
pub use jueony::HwpSumCopyApproval;
pub use jueony::set_line_break_forbidden;
pub use recovery::{DraftId, DraftRecovery, DraftRecoveryError, DraftRecoveryMetadata, DraftSnapshot, DraftSourceOrigin, DraftTextBoxSelection, TypedStory, SCOPED_DRAFT_SCHEMA};
#[cfg(windows)]
pub use recovery::{DraftDiscardApproval, DraftRestoreClaim};
pub use model::{
    CellTextBoxAddress, PageBasicRectangle, PageCellTextBox, PageRotatedTextBox, PageRule, PageSimpleShape, ParagraphFrame, CharacterFrame, PageTextBox, RectangleAxis, RectangleSelection, TextBoxStoryRuns,
    PageEquation,
    BodyObjectAddress, BodyObjectStory, CommentParagraph, HiddenCommentAddress, ReplaceBodyObjectText, StoryParagraph, OVERLAP_MARK, HIDDEN_COMMENT_MARK,
    BodyCaretRect, BodyCharacterFormat, BodyReplacementReceipt, BodyScript, BodyTextMatches, BodyUnderline, CellEditReceipt,
    CharacterStyleSelection,
    CellParagraph, CellTextPosition, CellTextRange, CharacterFormat, DocumentId, DocumentPage, DocumentSourceLocation,
    DocumentVersion, EditReceipt, FontSlant, FontWeight, FormatBodyText, HeaderFooterAddress, HeaderFooterKind,
    DocumentInsertOptions, PageNumberText,
    HeaderFooterTemplate, HeaderFooterPages, HeaderFooterReceipt, LineNumberRestart, PageCaretRect, PageLayout, PageLength,
    PageBinding, PageMargins, PageOrientation, PagePicture, PageRect, PageTextRun, RunEffects, RunMark, RunStroke, Paragraph, ParagraphAlignment, ParagraphBreaking, ParagraphGeometry, ParagraphOptions, ParagraphNumbering,
    ReplaceCellText, ReplaceHeaderFooterText, ReplaceText,
    SectionLineNumbers, SectionPageSetup, SectionPageStart, SectionSettings, BodyCharacterEffects, BodyCharacterMetrics, TableAddress, TableCellRegion, TableColumnReceipt, TableColumnSide, TableCreationReceipt, TablePlacement, TablePosition, TableGradient, HyperlinkLook,
    TableDimensions, TableRowReceipt, TableSpanEdit, TableDateStep, TablePrecision, TableValueEdit, TableValueOutcome, TableValueReceipt, TableIntegerFillReceipt, TableFormulaFill, TextPosition, TextRange,
};
pub use model::{MergedTableEdit, NestedTableFill};
/// The standard character a bullet stored as a Wingdings or Symbol private-use character (Hangul's
/// default bullet U+F06C) reads as in dialogs and menus (●); the document draws it in its font.
pub fn readable_bullet_char(mark: char) -> char {
    adapters::readable_bullet_char(mark)
}

/// 글자 바꾸기 (대문자/소문자, 전각/반각, 일어) over selected characters: the same count back, one for
/// one, as a block in the document converts. The 머리말/꼬리말 and 글상자 boxes use it on their text.
pub fn convert_characters(chars: &[char], conversion: CharacterConversion) -> Vec<char> {
    adapters::convert_characters(chars, conversion)
}

/// Whether the edit adds or removes one trailing ASCII letter.
pub fn is_nested_caption_end_change(source: &str, replacement: &str) -> bool {
    adapters::RhwpWrap::is_nested_caption_end_change(source, replacement)
}

/// Whether the edit is supported for a single-run Korean caption with one emoji.
pub fn is_nested_hangul_caption_end_change(source: &str, replacement: &str) -> bool {
    adapters::RhwpWrap::is_nested_hangul_caption_end_change(source, replacement)
}

/// Whether the manual top-caption edit is supported, including bounded plain Hangul.
pub fn is_manual_nested_hangul_caption_end_change(source: &str, replacement: &str) -> bool {
    adapters::RhwpWrap::is_manual_nested_hangul_caption_end_change(source, replacement)
}

pub(crate) fn supports_nested_hangul_caption_text(text: &str) -> bool {
    adapters::RhwpWrap::supports_nested_hangul_caption_text(text)
}

/// Whether one body cell can be split into this many rows and columns.
pub fn supports_body_cell_subdivision_dimensions(rows: u16, columns: u16) -> bool {
    adapters::RhwpWrap::supports_body_cell_subdivision_dimensions(rows, columns)
}

/// Hangul 2024's 계산식 형식 list in its order (기본 형식, 정수형, 소수점 이하 한~네 자리), as each
/// is stored without its thousands comma.
pub fn formula_formats() -> &'static [&'static str] {
    adapters::RhwpWrap::formula_formats()
}

/// Hangul 2024's 주소록 필드 선택하기 list (메일 머지 필드 넣기): each label and the field command
/// Hangul stores for it.
pub fn mail_merge_address_fields() -> Vec<(&'static str, String)> {
    adapters::RhwpWrap::mail_merge_address_fields()
}

pub use model::{
    CharacterStyleDefinitionChange, CharacterStyleDefinitionEdit, CharacterStyleLink, CharacterStyleLinkedRange,
    CharacterStyleOwnership, CharacterStyleStory,
};

pub use model::{NestedCaptionDirection, NestedVerticalCaption};
pub use model::{BasicNumbering, BasicNumberingPattern, ParagraphOutline};
pub use model::{BulletChoice, NumberingChoice, ParagraphListChange, ParagraphListEdit};
pub use model::{PageBorderInclusion, PageBorderPages, SectionPageBorderPolicy};

pub use model::{BackgroundParity, PageGradient, PageGradientPaint, PagePngBackground};
pub use contracts::{CellConversionSpan, CellPadding, CharacterConversion, CharacterReplacement, CompatibleProgram, DocumentFont, DocumentPictureFile, ConversionParagraph, ConversionPlace, ConversionScope, StoryCharacterReplacement, TableDelimiter, TablePageBreak, TablePagination};
