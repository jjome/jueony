#[cfg(windows)]
pub mod mutation_lock_store;
pub mod mutation_policy;
pub mod memo_editing;
pub use model::{ParagraphStyleBasics, ParagraphTabStop, ParagraphTabs};
pub use model::{PageNumberLocation, PageNumberPlacement};
#[path = "adapters/rhwp_wrap.rs"]
mod adapters;
pub mod bookmark_editing;
mod contracts;
pub mod document_compare;
pub mod document_context;
pub mod document_read_loop;
#[cfg(windows)]
pub mod document_read_seed;
pub mod selection_read;
#[path = "domain/services/editing.rs"]
mod editing;
mod factory;
pub mod field_editing;
#[path = "adapters/file_storage.rs"]
mod file_storage;
mod host;
#[path = "domain/services/history.rs"]
mod history;
mod jueony;
pub mod note_editing;
pub mod layout_audit;
pub mod macro_recipe;
pub mod macro_replay;
pub mod business_form;
#[cfg(windows)]
pub mod macro_store;
#[path = "domain/model.rs"]
mod model;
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
#[cfg(windows)]
pub mod docx_copy;
#[cfg(windows)]
pub mod pdf_copy;
#[cfg(windows)]
pub mod pdf_ocr_copy;
mod recovery;
#[cfg(windows)]
mod protected_page;
#[cfg(windows)]
pub use protected_page::ProtectedFirstPage;
#[path = "adapters/recovery_store.rs"]
mod recovery_store;
#[cfg(windows)]
pub mod view_preferences;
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
#[cfg(all(windows, feature = "native-isolated-desktop-tests"))]
pub use file_storage::{observe_next_save_final_probe, observe_next_save_readback};
#[cfg(windows)]
pub use file_storage::{PasswordChangeError, PasswordCopyError, PreparedUnprotectedCopy, ProtectedCopyEditSession, ProtectedFileOpen, ProtectedFileReadSession};
#[cfg(windows)]
pub use host::{PreparedFileOpen, PreparedPlainFile};
#[cfg(windows)]
#[doc(hidden)]
pub use file_storage::pdf_file::write_new_pdf;
pub use model::PageHideFlags;
#[cfg(windows)]
pub use jueony::{final_two_line_approval, user_style_shortcuts};
pub use jueony::{BodyPagePaperPastePreview, PageHidePreview, SectionBreakPreview, SectionBreakSettings, SectionMergePreview, PngBodyPageAppendPreview, PngBodyPageTransferPreview};

pub use jueony::{BodyPageRemovalPreview, BodyPageTextCopyPreview, BodyPageWeightCopyPreview, Jueony, StoredSumApproval, open};
pub use recovery::{DraftId, DraftRecovery, DraftRecoveryError, DraftRecoveryMetadata, DraftSnapshot, DraftTextBoxSelection};
#[cfg(windows)]
pub use recovery::DraftDiscardApproval;
pub use model::{
    PageBasicRectangle, PageTextBox, RectangleAxis, RectangleSelection,
    PageEquation,
    BodyObjectAddress, BodyObjectStory, ReplaceBodyObjectText,
    BodyCaretRect, BodyCharacterFormat, BodyReplacementReceipt, BodyTextMatches, BodyUnderline, CellEditReceipt,
    CharacterStyleSelection,
    CellParagraph, CellTextPosition, CellTextRange, CharacterFormat, DocumentId, DocumentPage, DocumentSourceLocation,
    DocumentVersion, EditReceipt, FontSlant, FontWeight, FormatBodyText, HeaderFooterAddress, HeaderFooterKind,
    HeaderFooterPages, HeaderFooterReceipt, PageCaretRect, PageLayout, PageLength,
    PageMargins, PageOrientation, PagePicture, PageRect, PageTextRun, Paragraph, ParagraphAlignment, ParagraphGeometry, ParagraphNumbering,
    ReplaceCellText, ReplaceHeaderFooterText, ReplaceText,
    SectionPageSetup, TableAddress, TableCellRegion, TableColumnReceipt, TableColumnSide, TableCreationReceipt,
    TableDimensions, TableRowReceipt, TableSpanEdit, TableDateStep, TablePrecision, TableValueEdit, TableValueOutcome, TableValueReceipt, TableIntegerFillReceipt, TableFormulaFill, TextPosition, TextRange,
};
pub use rhwp_wrap::{LineNumberRestart, SectionLineNumbers};
pub use rhwp_wrap::is_nested_caption_end_change;
pub use rhwp_wrap::is_nested_hangul_caption_end_change;
pub use rhwp_wrap::is_manual_nested_hangul_caption_end_change;
pub(crate) use rhwp_wrap::supports_nested_hangul_caption_text;

pub use rhwp_wrap::{NestedCaptionDirection, NestedVerticalCaption};
pub use rhwp_wrap::ParagraphOutline;
pub use rhwp_wrap::{BasicNumbering, BasicNumberingPattern};
pub use rhwp_wrap::{PageBorderInclusion, PageBorderPages, SectionPageBorderPolicy};

pub use rhwp_wrap::{BackgroundParity, PageGradient, PageGradientPaint, PagePngBackground};
pub use rhwp_wrap::{CellPadding, TablePageBreak, TablePagination};
pub use rhwp_wrap::TableDelimiter;

pub use rhwp_wrap::BodyScript;
