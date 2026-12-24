#[derive(Clone, Copy)]
pub(crate) enum ManualTargetKind { Body, Alignment, Table, InlinePng, Rectangle, SectionPaper, SectionBackground, MasterPosition, SectionTabs, SectionLineNumbers, SectionColumns, SectionColumnsRemap, MasterLine }

use jueony_editor_native::macro_replay::manual_model::{
    ApprovedManualReplay, ApprovedManualTransmission, ManualContext, ManualModelError,
    ManualReplayReview, ManualTarget, PreparedManualRequest,
};
use jueony_editor_native::macro_store::MacroStore as ManualMacroStore;
#[path = "preview/character_shape.rs"]
mod character_shape;
pub(crate) use character_shape::{CharacterShape, CharacterShapeTarget};
#[path = "preview/search_list.rs"]
mod search_list;
#[path = "preview/annotations.rs"]
pub(crate) mod annotations;
#[path = "preview/story_tools.rs"]
mod story_tools;
#[path = "preview/story_lists.rs"]
mod story_lists;
pub(crate) use story_tools::{BrowseBy, ItemPart, MarkPlace};
#[path = "preview/ruby_editing.rs"]
mod ruby_editing;
#[cfg(windows)]
#[path = "preview/story_screens.rs"]
mod story_screens;
#[cfg(windows)]
pub(crate) use story_screens::StoryBackdrop;
#[path = "preview/section_tools.rs"]
mod section_tools;
pub(crate) use section_tools::MarginPreset;
#[path = "preview/story_conversion.rs"]
mod story_conversion;
pub(crate) mod text_format;
mod cell_insertion;
pub(crate) use story_conversion::StoryBlockOwner;
#[path = "preview/cell_paragraphs.rs"]
mod cell_paragraphs;
#[path = "preview/xml_reading.rs"]
mod xml_reading;
#[path = "preview/go_to.rs"]
mod go_to;
#[path = "preview/presentation_settings.rs"]
mod presentation_settings;
#[path = "preview/page_views.rs"]
mod page_views;
pub(crate) use self::page_views::PagePlace;
#[path = "preview/pane_lists.rs"]
mod pane_lists;
pub(crate) use self::pane_lists::{Heading, ListedObject};
#[cfg(test)]
#[path = "preview/presentation_settings_test.rs"]
mod presentation_settings_test;
#[path = "preview/ole_objects.rs"]
mod ole_objects;
#[path = "preview/selected_object.rs"]
mod selected_object;
pub(crate) mod object_looks;
#[path = "preview/pictures.rs"]
mod pictures;
#[path = "preview/chart_art.rs"]
pub(crate) mod chart_art;
pub(crate) use go_to::CellAggregate;
pub(crate) use search_list::{ReferenceLead, SearchHit};
#[path = "preview/track_changes.rs"]
mod track_changes;
#[path = "preview/document_info.rs"]
mod document_info;
#[path = "preview/output.rs"]
mod output;
pub(crate) use track_changes::{ChangeLine, ChangeMarks, ShownChanges};
#[path = "preview/paragraph_shape.rs"]
mod paragraph_shape;
pub(crate) use paragraph_shape::{ParagraphShape, ParagraphShapeTarget};
#[path = "preview/rectangle_view.rs"]
mod rectangle_view;
#[path = "preview/rectangle_set_view.rs"]
mod rectangle_set_view;
#[path = "preview/rectangle_object_mix.rs"]
mod rectangle_object_mix;
#[path = "preview/object_box.rs"]
mod object_box;
mod object_group;
#[path = "preview/object_links.rs"]
mod object_links;
pub(crate) mod object_mouse;
#[path = "preview/drawn_text_box.rs"]
pub(crate) mod drawn_text_box;
#[path = "preview/column_block.rs"]
pub(crate) mod column_block;
#[path = "preview/page_border.rs"]
mod page_border;
#[path = "preview/cell_looks.rs"]
mod cell_looks;
pub(crate) use cell_looks::CellsTarget;
#[path = "preview/table_ops.rs"]
mod table_ops;
#[path = "preview/table_mouse.rs"]
pub(crate) mod table_mouse;
#[path = "preview/table_properties.rs"]
mod table_properties;
pub(crate) use table_properties::TableProperties;
#[cfg(test)]
#[path = "preview/template_document_test.rs"]
mod template_document_test;
#[cfg(test)]
#[path = "preview/ruby_insert_test.rs"]
mod ruby_insert_test;
#[path = "preview/cell_notes.rs"]
mod cell_notes;
#[path = "preview/nested_cell_notes.rs"]
mod nested_cell_notes;
#[cfg(test)]
#[path = "preview/nested_cell_note_test.rs"]
mod nested_cell_note_test;
#[cfg(test)]
#[path = "preview/merged_cell_caret_test.rs"]
mod merged_cell_caret_test;
#[cfg(test)]
#[path = "preview/cell_note_test.rs"]
mod cell_note_test;
#[cfg(test)]
#[path = "preview/note_shape_test.rs"]
mod note_shape_test;
#[cfg(test)]
#[path = "preview/hyperlink_typing_test.rs"]
mod hyperlink_typing_test;
#[cfg(test)]
#[path = "preview/document_link_test.rs"]
mod document_link_test;
#[cfg(test)]
#[path = "preview/compatible_document_test.rs"]
mod compatible_document_test;
#[path = "preview/group_child_order.rs"]
mod group_child_order;
#[path = "preview/group_draft.rs"]
mod group_draft;
#[path = "preview/cell_text_box.rs"]
mod cell_text_box;
#[path = "preview/rotated_text_box.rs"]
mod rotated_text_box;
#[path = "preview/draft_pages.rs"]
mod draft_pages;
#[path = "preview/captioned_text_box.rs"]
mod captioned_text_box;
#[path = "preview/deep_group.rs"]
mod deep_group;
#[cfg(test)]
#[path = "preview/equation_properties_test.rs"]
mod equation_properties_test;
#[path = "preview/text_box_story_draft.rs"]
mod text_box_story_draft;
#[path = "preview/picture_pair_view.rs"]
mod picture_pair_view;
#[path = "preview/security.rs"]
mod security;
pub(crate) use security::FoundDetail;
#[cfg(test)]
#[path = "preview/agent_port_harness_test.rs"]
mod agent_port_harness_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    /// G068 window tests: the page of the next approved agent section tab change fails to
    /// render after it was drawn, as an engine failure would, so the change must not be recorded.
    pub(crate) static FAIL_NEXT_SECTION_TABS_RENDER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
#[cfg(test)]
#[path = "preview/g068_agent_render_test.rs"]
mod g068_agent_render_test;
#[cfg(test)]
#[path = "preview/g069_agent_section_tabs_test.rs"]
mod g069_agent_section_tabs_test;
#[cfg(test)]
#[path = "preview/section_settings_test.rs"]
mod section_settings_test;
#[cfg(test)]
#[path = "preview/g070_agent_terminal_owner_test.rs"]
mod g070_agent_terminal_owner_test;

pub(crate) use picture_pair_view::MixedObjectOwner;
#[path = "preview_agent_header_footer.rs"]
mod agent_header_footer;
#[path = "preview_agent_layout_audit.rs"]
pub(crate) mod agent_layout_audit;
pub(crate) use agent_header_footer::{HeaderFooterAlignmentReview, HeaderFooterBoldReview, HeaderFooterCreationReview, HeaderFooterDeletionReview, HeaderFooterTextReview};

#[path = "preview_agent_master_line.rs"]
mod agent_master_line;
pub(crate) use agent_master_line::MasterLineAgentReview;

#[allow(dead_code)] // The typed Agent port has no provider or menu registration.
#[path = "preview_agent_solid_background.rs"]
mod agent_solid_background;
pub(crate) use agent_solid_background::SolidBackgroundAgentReview;

#[path = "preview_selection_read.rs"]
mod selection_read;
pub(crate) use selection_read::LocalCellReadTarget;

use std::ops::Range;
use jueony_editor_native::PageRect;

#[path = "preview_list_keys.rs"]
mod list_keys;
pub(crate) use list_keys::{stepped_outline_level, BodyList, ListToggled};
#[path = "preview_word_delete.rs"]
mod word_delete;
#[path = "preview_format_copy.rs"]
mod format_copy;
#[cfg(test)]
#[path = "preview/g021_paragraph_measure_test.rs"]
mod g021_paragraph_measure_test;
#[cfg(test)]
#[path = "preview/nr12_agent_tests.rs"]
mod nr12_agent_tests;
#[path = "preview_block_selection.rs"]
mod block_selection;
use block_selection::{BlockSelection, ReadOnlyBodySpan, ResponseReturnSelection, WrappedLineEnd};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "preview/body_font_menu.rs"]
pub(crate) mod body_font_menu;
#[path = "preview/paste_choice.rs"]
mod paste_choice;
#[path = "preview/clip_piece.rs"]
pub(crate) mod clip_piece;
#[path = "preview/span_format.rs"]
mod span_format;
#[path = "preview/text_direction.rs"]
mod text_direction;
#[path = "preview/office_formats.rs"]
mod office_formats;
#[path = "preview/cell_block_span.rs"]
mod cell_block_span;
#[path = "preview/hangul_editing.rs"]
mod hangul_editing;
#[path = "preview/body_size.rs"]
mod body_size;
#[path = "preview/agent_body_weight.rs"]
mod agent_body_weight;
#[path = "preview/agent_body_paragraph_format.rs"]
mod agent_body_paragraph_format;
#[path = "preview/body_style_selection.rs"]
pub(crate) mod body_style_selection;
#[path = "preview/nested_table_fill.rs"]
mod nested_table_fill;
#[path = "preview/character_style_agent.rs"]
mod character_style_agent;
#[path = "preview/style_transfer_agent.rs"]
mod style_transfer_agent;
#[path = "preview/agent_multi_range.rs"]
mod agent_multi_range;
#[path = "preview/nested_table_read.rs"]
pub(crate) mod nested_table_read;

use jueony_editor_native::{
    BodyObjectAddress, BodyObjectStory, ReplaceBodyObjectText,
    BodyCaretRect, BodyUnderline, CellEditReceipt, CellParagraph, CellTextPosition, CellTextRange, CharacterFormat,
    DocumentError, DocumentFormat, DocumentPage, DocumentSourceLocation, DocumentVersion, DraftSnapshot, DraftTextBoxSelection,
    EditReceipt, FileError, FontSlant, FontWeight, FormatBodyText, HeaderFooterAddress, HeaderFooterKind,
    HeaderFooterPages, HeaderFooterTemplate, Jueony,
    PageLength, Paragraph, ParagraphAlignment, ReplaceCellText, ReplaceHeaderFooterText, ReplaceText, SaveReceipt, SectionPageSetup,
    TableAddress, TableColumnSide, TableDateStep, TableDimensions, TableValueEdit, TableValueOutcome, TableSpanEdit, TextPosition, TextRange, open,
};

use crate::agent_review::{AgentEditError, AgentToolPortError, WindowAgentReview};

#[path = "preview_month_fill_agent.rs"]
pub(crate) mod month_fill_agent;
#[path = "preview_formula_fill_agent.rs"]
pub(crate) mod formula_fill_agent;
#[cfg(test)]
use crate::agent_review::{AgentEditCapture, AgentEditOutcome, ApprovedAgentEdit};
use jueony_editor_native::view_preferences::{
    BodyPictureAddress, CellCoordinate, CellDocumentFingerprint, CellTablePath, CellViewLocation, CellViewResolver,
    StoredCellSelection, StoredPictureSelection,
};
use jueony_editor_native::macro_replay::{ApprovedCellParagraph, CellParagraphProposal, DocumentMacro, ReplayError};
use jueony_editor_native::macro_replay::{ApprovedSectionPageSetup, SectionPageSetupProposal};
use jueony_editor_native::macro_recipe::{ApprovedMacro, BodyReplacementRecipe, MacroProposal, MacroRecipeError};
use jueony_editor_native::document_compare::{DocumentCompareError, DocumentComparison, compare_documents_with_flat_table};
use jueony_editor_native::document_compare::{ComparisonSelection, ComparisonSide};
use crate::clipboard::{ClipboardCommand, ClipboardError, PasteFormat, PasteInput, TextClipboard, copy_selection, read_paragraph, read_text};
use crate::file_dialog::document_format;
use crate::find_dialog::FindDirection;
use crate::page::{PageDirection, Sheet, View};
use crate::selection::{BodySelection, Direction, horizontal_span, text_span};
use crate::text_store::{LocatedPendingEdit, TextSnapshot};
#[cfg(test)]
use crate::text_store::ParagraphSnapshot;

#[path = "preview_table_calculation.rs"]
pub(crate) mod table_calculation;
#[path = "preview_table_pagination.rs"]
mod table_pagination;
#[path = "preview_table_geometry_agent.rs"]
mod table_geometry_agent;
#[path = "preview_table_cell_size.rs"]
pub(crate) mod table_cell_size;
pub(crate) use table_calculation::CalculationFormat;


#[path = "preview_table_formula_fill.rs"]
mod table_formula_fill;

#[path = "preview_bookmark_navigation.rs"]
mod bookmark_navigation;
pub(crate) use bookmark_navigation::BookmarkNavigation;

const FIRST_PARAGRAPH: Paragraph = Paragraph { section: 0, index: 0 };
const START: TextPosition = TextPosition { paragraph: FIRST_PARAGRAPH, byte: 0 };
/// Notices for 문자열을 표로 without a body block and 표를 문자열로 outside a body table.
pub(crate) const TEXT_TABLE_SELECTION: &str = "본문에서 표로 만들 문단을 블록으로 선택하세요.";
pub(crate) const TABLE_TO_TEXT_TARGET: &str = "변환할 본문 표의 셀을 선택하세요.";

pub(crate) struct BodyFormattingTarget {
    owner: Arc<()>,
    version: DocumentVersion,
    file: Option<PathBuf>,
    caret: TextPosition,
    anchor: Option<TextPosition>,
    cell_view: Option<(CellTablePath, CellViewLocation, Option<u32>)>,
    picture: Option<(DocumentVersion, u32, BodyObjectAddress)>,
    picture_pair: Option<(DocumentVersion, u32, [BodyObjectAddress; 2])>,
    equation: Option<(DocumentVersion, u32, BodyObjectAddress)>,
    text_box: Option<(DocumentVersion, u32, BodyObjectAddress)>,
}

impl BodyFormattingTarget {
    pub(crate) fn accept_section_tab_version(&mut self, before: DocumentVersion, after: DocumentVersion) -> bool {
        if self.version != before || before.document != after.document
            || (before != after && before.revision.checked_add(1) != Some(after.revision))
        {
            return false;
        }
        self.version = after;
        true
    }
}

struct TextCut {
    version: DocumentVersion,
    paragraph: DocumentSourceLocation,
    caret: usize,
    anchor: Option<usize>,
    range: Range<usize>,
    text: String,
}

#[path = "preview_agent_section_columns.rs"]
mod agent_section_columns;
pub(crate) use agent_section_columns::SectionColumnsReview;

#[path = "preview_agent_section_layout.rs"]
mod agent_section_layout;

pub(crate) struct AuditSource {
    editor: Arc<()>,
    file: Option<PathBuf>,
}

pub(crate) enum RectangleMacroProposal {
    Axis(jueony_editor_native::macro_replay::RectangleResizeProposal),
    Size(jueony_editor_native::macro_replay::RectangleSizeProposal),
}

pub(crate) struct LinkedOriginalSource {
    pub profile: PathBuf,
    pub workspace: jueony_editor_native::workspaces::WorkspaceId,
    pub identity: jueony_editor_native::workspaces::LinkedFileIdentity,
    pub canonical_path: PathBuf,
    pub content: jueony_editor_native::view_preferences::DocumentContentFingerprint,
}

pub struct Preview {
    formatting_owner: Arc<()>,
    /// The 환경 설정 사용자 정보 change (`phrases::user_info_generation`) this document's 사용자 정보
    /// fields last caught up with.
    user_info_seen: u64,
    linked_original_name: Option<String>,
    /// The tab label of the document this preview is an editing screen of.
    screen_label: Option<String>,
    linked_original_source: Option<LinkedOriginalSource>,
    format_copy_source: Option<(DocumentVersion, TextPosition)>,
    editor: Jueony,
    version: DocumentVersion,
    saved_version: Option<DocumentVersion>,
    /// Typed for the encrypted draft about to be restored; taken by the restore.
    draft_password: Option<zeroize::Zeroizing<Vec<u8>>>,
    /// 백그라운드 저장 at work, and the version it writes.
    background_save: Option<(std::thread::JoinHandle<Result<Vec<u8>, DocumentError>>, DocumentVersion)>,
    bookmark_history: bookmark_navigation::BookmarkHistory,
    caret: TextPosition,
    selection: BodySelection,
    block_selection: Option<BlockSelection>,
    /// 칸 단위 블록 (F4), while it is being set.
    column_block: Option<column_block::ColumnBlock>,
    wrapped_line_end: Option<WrappedLineEnd>,
    /// Which side of a 덧말 at the caret the caret is on (a 덧말 has one text position for both).
    ruby_side: Option<ruby_editing::RubySide>,
    /// A nested cell block started on the back side of a 각주/미주 mark: the version and the
    /// block's anchor byte. Hangul 2024 (12-18) keeps the mark when such a block goes.
    nested_block_after_mark: Option<(DocumentVersion, u32)>,
    /// A table cell block started on the back side of a 각주/미주 mark: the version and where it
    /// began. Hangul 2024 (12-18) keeps the mark when such a block goes or is typed over.
    cell_block_after_mark: Option<(DocumentVersion, CellTextPosition)>,
    /// The inside edge of a 누름틀 or link the cell caret stands at, for the version and caret it
    /// was set at: `true` the start of the field beginning there, `false` the end of the one
    /// ending there (Hangul 2024 has a caret place inside and outside each edge, 12-17).
    cell_field_side: Option<(DocumentVersion, CellTextPosition, bool)>,
    cell_focus: Option<CellFocus>,
    /// F5 was pressed on the cell block: its arrows widen it, where they moved its one cell.
    cell_block_widens: bool,
    /// A block that crosses the paragraphs of the focused cell (12-16): its anchor, while the
    /// caret stays where it was put.
    cell_span: Option<cell_paragraphs::CellSpan>,
    picture_focus: Option<(DocumentVersion, u32, BodyObjectAddress)>,
    picture_pair_focus: Option<(DocumentVersion, u32, [BodyObjectAddress; 2])>,
    mixed_object_focus: std::cell::Cell<Option<(DocumentVersion, u32, [MixedObjectOwner; 2])>>,
    direct_object_triple: std::cell::RefCell<Option<picture_pair_view::DirectObjectTriple>>,
    pending_direct_object_triple: std::cell::RefCell<Option<picture_pair_view::PendingDirectObjectTriple>>,
    pending_mixed_object_restore: std::cell::Cell<Option<(DocumentVersion, u32, [MixedObjectOwner; 2])>>,
    equation_focus: Option<(DocumentVersion, u32, BodyObjectAddress)>,
    /// The OLE object chosen with the pointer, and the caret that choice placed.
    ole_focus: Option<(DocumentVersion, u32, BodyObjectAddress, TextPosition)>,
    /// An object in a cell, text box or note chosen with the pointer (`preview/selected_object.rs`).
    object_focus: Option<(DocumentVersion, u32, jueony_editor_native::ObjectPath, TextPosition)>,
    painted_object_owners: std::cell::RefCell<Option<(DocumentVersion, u32, crate::render::PaintedObjectOwners)>>,
    rectangle_pair_focus: Option<(DocumentVersion, u32, usize, Option<usize>)>,
    rectangle_triple_focus: Option<(DocumentVersion, u32, Vec<usize>)>,
    /// N015 click order over the page's mixed rectangle, picture and equation set.
    rectangle_object_mix: Option<(DocumentVersion, u32, Vec<usize>)>,
    /// 개체 선택's box: the chosen objects on one page, with their bounds there.
    box_selection: Option<(DocumentVersion, u32, Vec<(jueony_editor_native::BodyObjectAddress, PageRect)>)>,
    /// N014 text box in a direct table cell, read and viewed through its cell path.
    cell_text_box_focus: Option<(DocumentVersion, u32, jueony_editor_native::CellTextBoxAddress)>,
    /// G091 the range left by the last cell text box edit, published with unsaved recovery drafts.
    cell_text_box_draft: Option<(DocumentVersion, u32, jueony_editor_native::CellTextBoxAddress, DraftTextBoxSelection)>,
    /// N014 a text box three or more group levels deep, with the click point that hit its line.
    deep_group_focus: Option<(DocumentVersion, u32, (f64, f64), jueony_editor_native::DeepGroupTextHit)>,
    /// N015 click points and hits of children in one direct group: text runs of direct and
    /// one-level nested children, and direct Rectangle children picked by their shape.
    group_child_order: Option<(DocumentVersion, u32,
        Vec<((f64, f64), jueony_editor_native::view_preferences::group_child_order::GroupChildHit)>)>,
    /// N014·G091 the group child edited last, published with unsaved recovery drafts.
    group_draft: Option<group_draft::GroupDraft>,
    restored_group_child: Option<(DocumentVersion, u32, jueony_editor_native::PageRect)>,
    rectangle_focus: Option<(DocumentVersion, u32, jueony_editor_native::PageBasicRectangle, (f64, f64))>,
    text_box_focus: Option<(DocumentVersion, u32, BodyObjectAddress)>,
    draft_text_box: Option<(DocumentVersion, u32, DraftTextBoxSelection)>,
    /// The block a 머리말/꼬리말, 각주/미주 or 글상자 box held when it applied, for 편집 > 글자 바꾸기.
    story_block: Option<story_conversion::StoryBlock>,
    /// On a 바탕쪽 or 머리말/꼬리말 editing screen: the page behind it.
    #[cfg(windows)]
    story_backdrop: Option<Arc<StoryBackdrop>>,
    /// On an editing screen, the step its history stood at when it opened.
    story_opened: Option<u64>,
    cell_view: Option<CellViewFocus>,
    merge_start: Option<(DocumentVersion, CellParagraph)>,
    merged_cell: Option<(DocumentVersion, CellParagraph)>,
    /// N009: a clicked cell that holds one stored table formula. Its field takes no caret, so the
    /// cell itself is the selection the stored formula refresh and edit menus start from.
    stored_formula_cell: Option<(DocumentVersion, u32, CellParagraph)>,
    file: Option<PathBuf>,
    recovered_format: Option<DocumentFormat>,
    recovery_claim: Option<jueony_editor_native::DraftRestoreClaim>,
    page: Option<DocumentPage>,
    notice: Option<String>,
    pending_high_surrogate: Option<u16>,
    /// 글자 모양 chosen with nothing selected: Hangul gives it to the text typed next at that spot.
    pending_shape: Option<character_shape::PendingShape>,
    cell_search: Option<cell_search::CellSearch>,
    body_span_overlay: Option<(DocumentVersion, u32, Vec<jueony_editor_native::CellSearchFragment>)>,
    read_only_body_span: Option<ReadOnlyBodySpan>,
    response_return_selection: Option<ResponseReturnSelection>,
}

#[path = "preview_cell_search.rs"]
mod cell_search;

#[path = "preview_agent_blank_table.rs"]
mod agent_blank_table;

#[path = "preview_agent_basic_draft.rs"]
mod agent_basic_draft;
#[path = "preview_agent_form_fill.rs"]
mod agent_form_fill;

#[cfg(windows)]
#[path = "preview_history_restore.rs"]
mod history_restore;
#[path = "preview_recipe_extension.rs"]
pub(crate) mod recipe_extension;

pub(crate) enum ReadOnlyFootnoteDialog {
    Two(String),
    Three(String),
    Four(String),
    Extended(String),
}

#[derive(PartialEq, Eq)]
pub(crate) struct SelectedCaptionEdit {
    version: DocumentVersion,
    owner: BodyObjectAddress,
    paragraph: usize,
    pub(crate) original: String,
}

impl SelectedCaptionEdit {
    pub(crate) fn owner(&self) -> BodyObjectAddress {
        self.owner
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn paragraph_index(&self) -> usize {
        self.paragraph
    }
}

pub(crate) struct HeaderFooterSelection {
    owner: Arc<()>,
    version: DocumentVersion,
    page: u32,
    caret: TextPosition,
    pub(crate) address: HeaderFooterAddress,
    original: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct PictureResize {
    version: DocumentVersion,
    owner: BodyObjectAddress,
    pub(crate) size: (PageLength, PageLength),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct PicturePlacement {
    version: DocumentVersion,
    owner: BodyObjectAddress,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CharacterCommand {
    Bold,
    Italic,
    Underline,
}

#[derive(Clone, Copy)]
pub struct TextDrag {
    version: DocumentVersion,
    anchor: PointerPosition,
}

impl TextDrag {
    pub(crate) fn is_body(self) -> bool {
        matches!(self.anchor, PointerPosition::Body { .. })
    }
}

#[derive(Clone, Copy)]
enum PointerPosition {
    Body { anchor: TextPosition, page: u32 },
    Cell(CellTextPosition),
    /// A cell of a body table pressed where there is no text to select.
    CellBlock(TableAddress, CellCoordinate),
    Picture,
    CellView,
}

struct CellViewFocus {
    version: DocumentVersion,
    path: CellTablePath,
    location: CellViewLocation,
    text_anchor: Option<u32>,
    page: u32,
    caret: Option<BodyCaretRect>,
    block: Vec<jueony_editor_native::PageRect>,
    input_field: Option<CellInputFieldFocus>,
}

#[derive(Clone)]
pub(crate) struct CellInputFieldFocus {
    token: Arc<()>,
    pub(crate) address: jueony_editor_native::field_editing::CellInputFieldAddress,
    pub(crate) range: (usize, usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CellFocus {
    caret: CellTextPosition,
    anchor: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TableFillSelection {
    version: DocumentVersion,
    page: u32,
    first: CellParagraph,
    through: (u16, u16),
}

#[derive(Clone, Copy)]
pub(crate) enum TableFillKind {
    Integers,
    Dates(TableDateStep),
    /// Copy the first cell's text, or each row's left cell across a rectangle.
    Copies,
}

impl TableFillKind {
    fn minimum_distance(self) -> u16 {
        match self {
            Self::Integers => 2,
            Self::Dates(_) | Self::Copies => 1,
        }
    }
}

impl TableFillSelection {
    fn is_grid(self) -> bool {
        self.first.row != self.through.0 && self.first.column != self.through.1
    }

    fn top_left(self) -> CellParagraph {
        CellParagraph {
            row: self.first.row.min(self.through.0),
            column: self.first.column.min(self.through.1),
            ..self.first
        }
    }

    fn bottom_right(self) -> (u16, u16) {
        (self.first.row.max(self.through.0), self.first.column.max(self.through.1))
    }
}

pub(crate) struct TableFillPreview {
    kind: TableFillKind,
    editor: Arc<()>,
    selection: TableFillSelection,
    pub(crate) values: Vec<String>,
    /// The first cell's full path when the block lies inside a nested table.
    nested: Option<jueony_editor_native::NestedCellAddress>,
}

pub(crate) enum GradientChange {
    Gradient(jueony_editor_native::PageGradient),
    Replace(Option<[u8; 3]>),
}

pub(crate) struct MasterPositionReview {
    target: (DocumentVersion, TextPosition),
    format: DocumentFormat,
    proposal: jueony_editor_native::macro_replay::MasterPositionProposal,
}

pub(crate) struct MasterPositionApproval {
    target: (DocumentVersion, TextPosition),
    format: DocumentFormat,
    approved: jueony_editor_native::macro_replay::ApprovedMasterPosition,
}

impl MasterPositionReview {
    pub(crate) fn review(&self) -> jueony_editor_native::macro_replay::MasterPositionChange {
        self.proposal.review()
    }

    pub(crate) fn approve(self) -> MasterPositionApproval {
        MasterPositionApproval { target: self.target, format: self.format, approved: self.proposal.approve() }
    }
}

impl Preview {
    pub fn new() -> Result<Self, DocumentError> {
        Self::new_with_defaults(Default::default())
    }

    pub(crate) fn new_with_defaults(
        defaults: jueony_editor_native::view_preferences::NewDocumentDefaults,
    ) -> Result<Self, DocumentError> {
        let mut editor = open();
        let version = editor.create_new_document(
            defaults.paper, defaults.font_ids, crate::phrases::new_document_binding(), crate::phrases::new_document_program(),
        )?;
        if let Some(stamp) = document_info::new_document_stamp() {
            document_info::stamp_new_document(&mut editor, version, &stamp);
        }
        let page = first_page(&editor, version)?;
        Ok(Self {
            formatting_owner: Arc::new(()),
            user_info_seen: crate::phrases::user_info_generation(),
            linked_original_name: None,
            screen_label: None,
            linked_original_source: None,
            format_copy_source: None,
            editor,
            version,
            saved_version: Some(version),
            draft_password: None,
            background_save: None,
            bookmark_history: bookmark_navigation::BookmarkHistory::default(),
            caret: START,
            selection: BodySelection::default(),
            block_selection: None,
            column_block: None,
            wrapped_line_end: None,
            ruby_side: None,
            nested_block_after_mark: None,
            cell_block_after_mark: None,
            cell_field_side: None,
            cell_focus: None,
            cell_block_widens: false,
            cell_span: None,
            picture_focus: None,
            picture_pair_focus: None,
            mixed_object_focus: std::cell::Cell::new(None),
            direct_object_triple: std::cell::RefCell::new(None),
            pending_direct_object_triple: std::cell::RefCell::new(None),
            pending_mixed_object_restore: std::cell::Cell::new(None),
            equation_focus: None,
            ole_focus: None,
            object_focus: None,
            painted_object_owners: std::cell::RefCell::new(None),
            rectangle_pair_focus: None,
            rectangle_triple_focus: None,
            rectangle_object_mix: None,
            box_selection: None,
            cell_text_box_focus: None,
            cell_text_box_draft: None,
            deep_group_focus: None,
            group_child_order: None,
            group_draft: None,
            restored_group_child: None,
            rectangle_focus: None,
            text_box_focus: None,
            draft_text_box: None,
            story_block: None,
            #[cfg(windows)]
            story_backdrop: None,
            story_opened: None,
            cell_view: None,
            merge_start: None,
            merged_cell: None,
            stored_formula_cell: None,
            file: None,
            recovered_format: None,
            recovery_claim: None,
            page: Some(page),
            notice: None,
            pending_high_surrogate: None,
            pending_shape: None,
            cell_search: None,
            body_span_overlay: None,
            read_only_body_span: None,
            response_return_selection: None,
        })
    }

    pub(crate) fn direct_group_text_hit(&self, x: f64, y: f64) -> Option<jueony_editor_native::DirectGroupTextHit> {
        let page = self.page()?;
        if page.text_boxes.iter().any(|item| {
            let b = item.bounds;
            x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height
        }) {
            return None;
        }
        self.editor.direct_group_text_hit(self.version, page.index, x, y)
    }

    pub(crate) fn group_text_hit(&self, x: f64, y: f64) -> Option<jueony_editor_native::GroupTextHit> {
        let page = self.page()?;
        if page.text_boxes.iter().any(|item| {
            let b = item.bounds;
            x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height
        }) {
            return None;
        }
        self.editor.group_text_hit(self.version, page.index, x, y)
    }

    pub(crate) fn nested_group_text_hit(&self, x: f64, y: f64) -> Option<jueony_editor_native::NestedGroupTextHit> {
        let page = self.page()?;
        if page.text_boxes.iter().any(|item| {
            let b = item.bounds;
            x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height
        }) {
            return None;
        }
        self.editor.nested_group_text_hit(self.version, page.index, x, y)
    }

    pub(crate) fn group_file_is_current(&self) -> bool {
        self.editor.verified_streaming_view_source(self.version).is_ok()
    }

    pub(crate) fn nested_group_text_view(&self, x: f64, y: f64) -> Option<(jueony_editor_native::NestedGroupTextHit, String)> {
        let page = self.page()?;
        if page.text_boxes.iter().any(|item| {
            let b = item.bounds;
            x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height
        }) {
            return None;
        }
        self.editor.nested_group_text_view(self.version, page.index, x, y)
    }

    pub(crate) fn direct_group_text_view(&self, x: f64, y: f64) -> Option<(jueony_editor_native::DirectGroupTextHit, String)> {
        let page = self.page()?;
        if page.text_boxes.iter().any(|item| {
            let b = item.bounds;
            x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height
        }) {
            return None;
        }
        self.editor.direct_group_text_view(self.version, page.index, x, y)
    }

    pub(crate) fn replace_group_text_line(
        &mut self, point: (f64, f64), hit: &jueony_editor_native::DirectGroupTextHit,
        original: &str, replacement: &str, preflight: bool,
    ) -> Result<bool, DocumentError> {
        if self.content_read_only() || self.page().map(|page| page.index) != Some(0) {
            return Err(DocumentError::Unsupported);
        }
        let (updated, changed) = self.editor.replace_group_text_line(
            self.version, point, hit, original, replacement, preflight,
        )?;
        if updated != self.version {
            self.refresh_story_page(updated);
        }
        if changed && !preflight {
            self.remember_group_draft(point, group_draft::GroupDraftChild::Direct(hit.clone()), replacement);
        }
        Ok(changed)
    }

    pub fn page(&self) -> Option<&DocumentPage> {
        self.page.as_ref()
    }

    pub(crate) fn new_body_draft(
        defaults: jueony_editor_native::view_preferences::NewDocumentDefaults, text: &str,
    ) -> Result<Self, DocumentError> {
        let mut preview = Self::new_with_defaults(defaults)?;
        let receipt = preview.editor.paste_body(preview.version, START, START, text)?;
        let page = first_page(&preview.editor, receipt.version)?;
        preview.publish_body_edit(receipt, Ok(page));
        Ok(preview)
    }

    pub(crate) fn content_read_only(&self) -> bool {
        self.editor.document_content_read_only(self.version).unwrap_or(true)
    }

    pub(crate) fn screen_label(&self) -> Option<&str> {
        self.screen_label.as_deref()
    }

    pub(crate) fn set_screen_label(&mut self, label: String) {
        self.screen_label = Some(label);
    }

    pub(crate) fn linked_original_name(&self) -> Option<&str> {
        self.linked_original_name.as_deref()
    }

    pub(crate) fn linked_original_source(&self) -> Option<&LinkedOriginalSource> {
        self.linked_original_source.as_ref()
    }

    pub(crate) fn new_read_only_reference(bytes: &[u8], name: String) -> Result<Self, DocumentError> {
        let mut preview = Self::new_with_defaults(Default::default())?;
        let version = preview.editor.open_read_only_document(bytes)?;
        preview.activate_document(version)?;
        preview.saved_version = Some(version);
        preview.linked_original_name = Some(name);
        Ok(preview)
    }

    pub(crate) fn new_linked_original(
        snapshot: jueony_editor_native::workspaces::OpenedLinkedOriginal,
    ) -> Result<(Self, (f32, f32)), DocumentError> {
        let mut preview = Self::new_read_only_reference(&snapshot.bytes, snapshot.file_name)?;
        preview.linked_original_source = Some(LinkedOriginalSource {
            profile: snapshot.profile, workspace: snapshot.workspace, identity: snapshot.identity,
            canonical_path: snapshot.canonical_path,
            content: jueony_editor_native::view_preferences::DocumentContentFingerprint::of(&snapshot.bytes),
        });
        let point = preview.focus_reference_location(snapshot.location)?;
        Ok((preview, point))
    }

    pub(crate) fn focus_reference_location(
        &mut self, location: DocumentSourceLocation,
    ) -> Result<(f32, f32), DocumentError> {
        let version = self.document_version();
        self.editor.source_text(version, location)?;
        let caret = match location {
            DocumentSourceLocation::Body(paragraph) => {
                let position = TextPosition { paragraph, byte: 0 };
                let caret = self.editor.caret_rect(version, position)?;
                self.set_body_selection(position, position, true).ok_or(DocumentError::InvalidPageRange)?;
                caret
            }
            DocumentSourceLocation::Cell(paragraph) if !self.content_read_only() => {
                let position = CellTextPosition { paragraph, byte: 0 };
                self.focus_direct_cell_caret(position)?
            }
            DocumentSourceLocation::Cell(paragraph) => self.focus_linked_original_cell(paragraph)
                .ok_or(DocumentError::Unsupported)?,
        };
        if self.page().map(|page| page.index) != Some(caret.page_index) {
            return Err(DocumentError::InvalidPageRange);
        }
        Ok((caret.x as f32, caret.y as f32))
    }

    fn focus_direct_cell_caret(&mut self, position: CellTextPosition) -> Result<BodyCaretRect, DocumentError> {
        // The editor resolves and verifies the addressed cell on the caret's owning page.
        // Its native geometry is rounded independently from the read-only hit-test projection.
        let rect = self.editor.cell_caret_rect(self.version, position)?;
        let page = document_page(&self.editor, self.version, rect.page_index)?;
        self.set_cell_selection(position, position.byte).ok_or(DocumentError::InvalidRange)?;
        self.page = Some(page);
        Ok(rect)
    }

    fn focus_linked_original_cell(&mut self, paragraph: CellParagraph) -> Option<BodyCaretRect> {
        let version = self.version;
        let path = CellTablePath::new(paragraph.table, &[]).ok()?;
        let cell = CellCoordinate { row: paragraph.row, column: paragraph.column };
        let location = CellViewLocation::Caret { cell, paragraph: paragraph.paragraph.try_into().ok()?, byte: 0 };
        // Use the exact direct-cell locator from history and the read-only view resolver.
        let caret = self.editor.cell_caret_rect(version, CellTextPosition { paragraph, byte: 0 }).ok()?;
        let resolver = self.editor.cell_view_resolver(version).ok()?;
        let rendered = resolver.caret(&path, location)?;
        let (page, block) = resolver.block(&path, cell, cell)?;
        let [bounds] = block.as_slice() else { return None };
        if page != caret.page_index || rendered.page_index != page
            || rendered.x != caret.x || rendered.y != caret.y || rendered.height != caret.height
            || !(bounds.x..bounds.x + bounds.width).contains(&caret.x)
            || !(bounds.y..bounds.y + bounds.height).contains(&caret.y)
        {
            return None;
        }
        self.publish_cell_view(CellViewFocus {
            version, path, location, text_anchor: None, page, caret: Some(rendered),
            block: Vec::new(), input_field: None,
        })?;
        Some(caret)
    }

    pub(crate) fn new_reviewed_document_copy(bytes: &[u8], format: DocumentFormat) -> Result<Self, DocumentError> {
        let mut preview = Self::new_with_defaults(Default::default())?;
        let version = preview.editor.open_document(bytes)?;
        preview.activate_document(version)?;
        preview.saved_version = None;
        preview.recovered_format = Some(format);
        Ok(preview)
    }

    pub(crate) fn page_with_version(&self) -> Option<(DocumentVersion, &DocumentPage)> {
        self.page().map(|page| (self.version, page))
    }

    pub fn sheet(&self) -> Sheet {
        self.page.as_ref().map_or(Sheet::A4, page_sheet)
    }

    pub(crate) fn current_page_setup(&self) -> Result<(DocumentVersion, usize, SectionPageSetup), DocumentError> {
        let section = self.active_section();
        let setup = self.editor.section_page_setup(self.version, section)?;
        Ok((self.version, section, setup))
    }

    pub(crate) fn current_master_line(&self) -> Result<((DocumentVersion, TextPosition), Option<String>), DocumentError> {
        let target = self.body_insertion()?;
        let text = self.editor.section_master_line(target.0, target.1.paragraph.section)?;
        Ok((target, text))
    }

    pub(crate) fn apply_master_line(
        &mut self, target: (DocumentVersion, TextPosition), text: Option<&str>,
    ) -> Result<(), DocumentError> {
        if self.body_insertion()? != target {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.set_section_master_line(target.0, target.1.paragraph.section, text)?;
        if updated != self.version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    pub(crate) fn preview_master_line_macro(
        &self, at: (DocumentVersion, TextPosition), request: Result<Option<String>, &DocumentMacro>, institution: Option<&str>,
    ) -> Result<jueony_editor_native::macro_replay::MasterLineProposal, ReplayError> {
        if self.body_insertion().ok() != Some(at) {
            return Err(ReplayError::ChangedMasterLine);
        }
        let section = at.1.paragraph.section;
        let format = self.preferred_format();
        match request {
            Ok(text) => jueony_editor_native::macro_replay::MasterLineProposal::preview_edit(&self.editor, at.0, section, format, text),
            Err(recipe) => match institution {
                Some(value) => recipe.preview_master_line_with_institution(&self.editor, at.0, section, format, value),
                None => recipe.preview_recorded_master_line_edit(&self.editor, at.0, section, format),
            },
        }
    }

    pub(crate) fn apply_master_line_macro<P>(
        &mut self, at: (DocumentVersion, TextPosition), approved: jueony_editor_native::macro_replay::ApprovedMasterLineRecording,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<(), P>, ReplayError> {
        if self.body_insertion().ok() != Some(at) || approved.section() != at.1.paragraph.section {
            return Err(ReplayError::ChangedMasterLine);
        }
        match approved.apply(&mut self.editor, at.0, publish)? {
            Ok(version) => {
                self.refresh_formatted_body(version);
                Ok(Ok(()))
            }
            Err(error) => Ok(Err(error)),
        }
    }

    pub(crate) fn current_master_position(
        &self,
    ) -> Result<((DocumentVersion, TextPosition), PageLength), DocumentError> {
        let target = self.body_insertion()?;
        let position = self.editor.section_master_position(target.0, target.1.paragraph.section)?;
        Ok((target, position))
    }

    pub(crate) fn apply_master_position(
        &mut self, target: (DocumentVersion, TextPosition), position: PageLength,
    ) -> Result<bool, DocumentError> {
        if self.body_insertion()? != target {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.set_section_master_position(target.0, target.1.paragraph.section, position)?;
        if updated == self.version {
            return Ok(false);
        }
        self.refresh_formatted_body(updated);
        Ok(true)
    }

    pub(crate) fn preview_master_position_macro(
        &self, captured: (DocumentVersion, TextPosition), position: PageLength,
    ) -> Result<MasterPositionReview, ReplayError> {
        if self.body_insertion().ok() != Some(captured) {
            return Err(ReplayError::ChangedMasterPosition);
        }
        let proposal = jueony_editor_native::macro_replay::MasterPositionProposal::preview(
            &self.editor, captured.0, captured.1.paragraph.section, position,
        )?;
        Ok(MasterPositionReview { target: captured, format: self.preferred_format(), proposal })
    }

    pub(crate) fn preview_recorded_master_position(
        &self, recording: &DocumentMacro, captured: (DocumentVersion, TextPosition),
    ) -> Result<MasterPositionReview, ReplayError> {
        if self.body_insertion().ok() != Some(captured) {
            return Err(ReplayError::ChangedMasterPosition);
        }
        let proposal = recording.preview_recorded_master_position(&self.editor, captured.0, captured.1.paragraph.section)?;
        Ok(MasterPositionReview { target: captured, format: self.preferred_format(), proposal })
    }

    pub(crate) fn apply_master_position_macro(
        &mut self, approval: MasterPositionApproval,
        save: Option<(
            &jueony_editor_native::macro_store::MacroStore,
            &jueony_editor_native::macro_store::MacroDefinition,
        )>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, ReplayError> {
        let MasterPositionApproval { target, format, approved } = approval;
        if self.body_insertion().ok() != Some(target) || self.preferred_format() != format {
            return Err(ReplayError::ChangedMasterPosition);
        }
        let updated = if let Some((store, definition)) = save {
            match approved.apply_with_recording(&mut self.editor, target.0, |recipe| {
                store.insert_recording_for_reviewed_definition(definition, recipe)
            })? {
                Ok(version) => version,
                Err(error) => return Ok(Err(error)),
            }
        } else {
            approved.apply(&mut self.editor, target.0)?
        };
        self.cancel_pending_input();
        self.refresh_formatted_body(updated);
        Ok(Ok(()))
    }

    pub(crate) fn preview_background_recording(
        &self, captured: (DocumentVersion, TextPosition), color: Option<[u8; 3]>,
    ) -> Result<jueony_editor_native::macro_replay::SectionBackgroundProposal, ReplayError> {
        if self.body_insertion().ok() != Some(captured) {
            return Err(ReplayError::ChangedSectionBackground);
        }
        jueony_editor_native::macro_replay::SectionBackgroundProposal::preview(
            &self.editor, captured.0, captured.1.paragraph.section, color,
        )
    }

    pub(crate) fn preview_background_at_selected_section(
        &self, recording: &DocumentMacro,
    ) -> Result<(usize, jueony_editor_native::macro_replay::SectionBackgroundProposal), ReplayError> {
        let (version, at) = self.body_insertion().map_err(|_| ReplayError::ChangedSectionBackground)?;
        recording.preview_background_at_selected_section(&self.editor, version, at.paragraph.section)
    }

    #[cfg(test)]
    pub(crate) fn preview_recorded_background(
        &self, recording: &DocumentMacro,
    ) -> Result<jueony_editor_native::macro_replay::SectionBackgroundProposal, ReplayError> {
        let (version, at) = self.body_insertion().map_err(|_| ReplayError::ChangedSectionBackground)?;
        recording.preview_recorded_background(&self.editor, version, at.paragraph.section)
    }

    pub(crate) fn apply_background_recording<P>(
        &mut self, approved: jueony_editor_native::macro_replay::ApprovedSectionBackground,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<(), P>, ReplayError> {
        let (version, at) = self.body_insertion().map_err(|_| ReplayError::ChangedSectionBackground)?;
        if at.paragraph.section != approved.section()
            || (self.file_path().is_some() && self.view_source().is_err())
        {
            return Err(ReplayError::ChangedSectionBackground);
        }
        let updated = match publish {
            Some(publish) => match approved.record(&mut self.editor, version, publish)? {
                Ok(version) => version,
                Err(error) => return Ok(Err(error)),
            },
            None => approved.apply(&mut self.editor, version)?,
        };
        if updated != version {
            self.cancel_pending_input();
            self.refresh_formatted_body(updated);
        }
        Ok(Ok(()))
    }

    pub(crate) fn current_page_gradient(
        &self, parity: Option<jueony_editor_native::BackgroundParity>,
    ) -> Result<((DocumentVersion, TextPosition), Option<jueony_editor_native::PageGradient>), DocumentError> {
        let target = self.body_insertion()?;
        let gradient = self.editor.section_page_gradient(target.0, target.1.paragraph.section, parity)?;
        Ok((target, gradient))
    }

    pub(crate) fn apply_page_gradient(
        &mut self, target: (DocumentVersion, TextPosition), parity: Option<jueony_editor_native::BackgroundParity>,
        change: GradientChange,
    ) -> Result<bool, DocumentError> {
        if self.body_insertion()? != target {
            return Err(DocumentError::StaleVersion);
        }
        let section = target.1.paragraph.section;
        let updated = match change {
            GradientChange::Gradient(gradient) =>
                self.editor.set_section_page_gradient(target.0, section, parity, gradient)?,
            GradientChange::Replace(color) =>
                self.editor.replace_section_page_gradient(target.0, section, parity, color)?,
        };
        if updated == self.version {
            return Ok(false);
        }
        self.refresh_formatted_body(updated);
        Ok(true)
    }

    pub(crate) fn apply_section_png_background(
        &mut self, target: (DocumentVersion, TextPosition), bytes: &[u8], sha256: [u8; 32],
    ) -> Result<bool, DocumentError> {
        if self.body_insertion()? != target {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.set_section_png_background(target.0, target.1.paragraph.section, bytes, sha256)?;
        if updated == self.version {
            return Ok(false);
        }
        self.refresh_formatted_body(updated);
        Ok(true)
    }

    pub(crate) fn current_solid_background(&self, parity: Option<jueony_editor_native::BackgroundParity>) -> Result<((DocumentVersion, TextPosition), Option<[u8; 3]>), DocumentError> {
        let target = self.body_insertion()?;
        let section = target.1.paragraph.section;
        let text = match parity {
            Some(parity) => self.editor.section_parity_background(target.0, section, parity),
            None => self.editor.section_solid_background(target.0, section),
        }?;
        Ok((target, text))
    }

    pub(crate) fn apply_solid_background(
        &mut self, target: (DocumentVersion, TextPosition), parity: Option<jueony_editor_native::BackgroundParity>, text: Option<[u8; 3]>,
    ) -> Result<(), DocumentError> {
        if self.body_insertion()? != target {
            return Err(DocumentError::StaleVersion);
        }
        let section = target.1.paragraph.section;
        let updated = match parity {
            Some(parity) => self.editor.set_section_parity_background(target.0, section, parity, text),
            None => self.editor.set_section_solid_background(target.0, section, text),
        }?;
        if updated != self.version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    pub(crate) fn current_page_number_placement(
        &self,
    ) -> Result<(DocumentVersion, TextPosition, Option<jueony_editor_native::PageNumberPlacement>), DocumentError> {
        let (version, caret) = self.agent_body_insert_position().map_err(|_| DocumentError::Unsupported)?;
        self.editor.check_document_edit_policy(version)?;
        let current = self.editor.page_number_placement(version)?;
        if current.is_none() && self.preferred_format() == DocumentFormat::Hwpx {
            self.editor.check_first_hwpx_page_number(version, caret.paragraph)?;
        }
        Ok((version, caret, current))
    }

    pub(crate) fn apply_page_number_placement(&mut self,
        expected: (DocumentVersion, TextPosition, Option<jueony_editor_native::PageNumberPlacement>),
        location: jueony_editor_native::PageNumberLocation,
    ) -> Result<(), DocumentError> {
        if self.current_page_number_placement()? != expected {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret, previous) = expected;
        let updated = self.editor.set_page_number_placement(version, caret.paragraph, previous, location)?;
        if updated != version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    pub(crate) fn current_section_line_numbers(
        &self,
    ) -> Result<(DocumentVersion, usize, jueony_editor_native::SectionLineNumbers), DocumentError> {
        let (version, at) = self.section_target()?;
        let section = at.paragraph.section;
        Ok((version, section, self.editor.section_line_numbers(version, section)?))
    }

    pub(crate) fn current_section_page_border_policy(
        &self,
    ) -> Result<(DocumentVersion, usize, jueony_editor_native::SectionPageBorderPolicy), DocumentError> {
        let (version, at) = self.body_insertion()?;
        let section = at.paragraph.section;
        Ok((version, section, self.editor.section_page_border_policy(version, section)?))
    }

    pub(crate) fn check_agent_line_numbers(&self, tab: Option<u64>, target: &crate::agent_review::LineNumberTarget)
        -> Result<(), crate::agent_review::AgentEditError> {
        use crate::agent_review::AgentEditError;
        if tab != target.tab || !Arc::ptr_eq(&self.story_view_owner(), &target.owner)
            || self.current_section_line_numbers().ok() != Some(target.current)
        {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(())
    }

    pub(crate) fn preflight_agent_line_numbers(&self, target: &crate::agent_review::LineNumberTarget)
        -> Result<(), crate::agent_review::AgentEditError>
    {
        target.preflight(&self.editor)
    }

    pub(crate) fn apply_agent_line_numbers(&mut self, tab: Option<u64>, target: crate::agent_review::LineNumberTarget)
        -> Result<bool, String> {
        self.check_agent_line_numbers(tab, &target).map_err(|error| error.to_string())?;
        target.preflight(&self.editor).map_err(|error| error.to_string())?;
        self.apply_section_line_numbers(target.current, target.settings)
            .map_err(|_| "현재 구역에 줄 번호를 적용하지 못했습니다.".to_owned())
    }

    pub(crate) fn preview_section_line_numbers_macro(
        &self, captured: (DocumentVersion, usize, jueony_editor_native::SectionLineNumbers), request: Result<jueony_editor_native::SectionLineNumbers, &DocumentMacro>,
    ) -> Result<(usize, jueony_editor_native::macro_replay::SectionLineNumbersProposal), ReplayError> {
        if self.current_section_line_numbers().ok() != Some(captured) {
            return Err(ReplayError::ChangedSectionLineNumbers);
        }
        match request {
            Ok(settings) => jueony_editor_native::macro_replay::SectionLineNumbersProposal::preview(&self.editor, captured.0, captured.1, settings).map(|proposal| (captured.1, proposal)),
            Err(recipe) => recipe.preview_section_line_numbers_at_selected_section(&self.editor, captured.0, captured.1),
        }
    }

    pub(crate) fn apply_section_line_numbers_macro<P>(
        &mut self, captured: (DocumentVersion, usize, jueony_editor_native::SectionLineNumbers),
        approved: jueony_editor_native::macro_replay::ApprovedSectionLineNumbers,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<(), P>, ReplayError> {
        if self.current_section_line_numbers().ok() != Some(captured) || approved.section() != captured.1 {
            return Err(ReplayError::ChangedSectionLineNumbers);
        }
        let updated = match publish {
            Some(publish) => match approved.record(&mut self.editor, captured.0, publish)? {
                Ok(version) => version,
                Err(error) => return Ok(Err(error)),
            },
            None => approved.apply(&mut self.editor, captured.0)?,
        };
        if updated != captured.0 {
            self.cancel_pending_input();
            self.refresh_formatted_body(updated);
        }
        Ok(Ok(()))
    }

    pub(crate) fn apply_section_line_numbers(
        &mut self,
        captured: (DocumentVersion, usize, jueony_editor_native::SectionLineNumbers),
        settings: jueony_editor_native::SectionLineNumbers,
    ) -> Result<bool, DocumentError> {
        if self.current_section_line_numbers()? != captured {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.set_section_line_numbers(captured.0, captured.1, settings)?;
        if version == self.version {
            return Ok(false);
        }
        self.refresh_section_edit(version);
        Ok(true)
    }

    pub(crate) fn apply_section_page_border_policy(
        &mut self,
        captured: (DocumentVersion, usize, jueony_editor_native::SectionPageBorderPolicy),
        settings: jueony_editor_native::SectionPageBorderPolicy,
    ) -> Result<bool, DocumentError> {
        if self.current_section_page_border_policy()? != captured {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.set_section_page_border_policy(captured.0, captured.1, settings)?;
        if version == self.version {
            return Ok(false);
        }
        self.refresh_formatted_body(version);
        Ok(true)
    }

    pub(crate) fn capture_agent_section_paper(
        &self, tab: Option<u64>, setup: SectionPageSetup,
    ) -> Result<crate::agent_review::section_paper::SectionPaperTarget, crate::agent_review::AgentEditError> {
        use crate::agent_review::section_paper::{SectionPaperReview, SectionPaperTarget};
        let review = SectionPaperReview::capture(&self.editor, self.version, self.active_section(), setup)?;
        review.preflight(&self.editor)?;
        Ok(SectionPaperTarget { tab, review })
    }

    pub(crate) fn check_agent_section_paper(
        &self, tab: Option<u64>, target: &crate::agent_review::section_paper::SectionPaperTarget,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        use crate::agent_review::AgentEditError;
        if tab != target.tab { return Err(AgentEditError::ChangedContext); }
        target.review.check(&self.editor, self.version, self.active_section())
    }

    pub(crate) fn apply_agent_section_paper(
        &mut self, tab: Option<u64>, target: crate::agent_review::section_paper::SectionPaperTarget,
    ) -> Result<bool, crate::agent_review::AgentEditError> {
        self.check_agent_section_paper(tab, &target)?;
        target.review.preflight(&self.editor)?;
        self.apply_page_setup(self.version, self.active_section(), target.review.setup())
            .map_err(crate::agent_review::document_error)
    }

    pub(crate) fn capture_agent_section_tabs(
        &self, tab: Option<u64>, spacing: PageLength,
    ) -> Result<crate::agent_review::section_tabs::SectionTabsTarget, crate::agent_review::AgentEditError> {
        use crate::agent_review::section_tabs::{SectionTabsReview, SectionTabsTarget};
        let (version, at) = self.body_insertion().map_err(|_| crate::agent_review::AgentEditError::ChangedContext)?;
        let review = SectionTabsReview::capture(&self.editor, version, at.paragraph.section, spacing)?;
        Ok(SectionTabsTarget { tab, review })
    }

    pub(crate) fn check_agent_section_tabs(
        &self, tab: Option<u64>, target: &crate::agent_review::section_tabs::SectionTabsTarget,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        use crate::agent_review::AgentEditError;
        if tab != target.tab {
            return Err(AgentEditError::ChangedContext);
        }
        let (version, at) = self.body_insertion().map_err(|_| AgentEditError::ChangedContext)?;
        target.review.check(&self.editor, version, at.paragraph.section)
    }

    pub(crate) fn apply_agent_section_tabs(
        &mut self, tab: Option<u64>, target: crate::agent_review::section_tabs::SectionTabsTarget,
    ) -> Result<bool, crate::agent_review::AgentEditError> {
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        if FAIL_NEXT_SECTION_TABS_RENDER.replace(false) {
            return self.apply_agent_section_tabs_with(tab, target, |layout, index| {
                validate_page(layout, index)?;
                Err(DocumentError::EngineFailure)
            });
        }
        self.apply_agent_section_tabs_with(tab, target, validate_page)
    }

    /// G068: the approved spacing is recorded only together with the page it shows. When that
    /// page cannot be rendered, the document, the page, caret, selection, dirty state and both
    /// history stacks stay as they were; the page kept on screen is the one rendered before the
    /// change and is not checked against the refused spacing.
    fn apply_agent_section_tabs_with(
        &mut self, tab: Option<u64>, target: crate::agent_review::section_tabs::SectionTabsTarget,
        validate: impl Fn(jueony_editor_native::PageLayout, u32) -> Result<DocumentPage, DocumentError>,
    ) -> Result<bool, crate::agent_review::AgentEditError> {
        self.check_agent_section_tabs(tab, &target)?;
        let section = self.caret.paragraph.section;
        let approved = target.review.authorize(true).ok_or(crate::agent_review::AgentEditError::ChangedContext)?;
        let displayed = self.page().map_or(0, |page| page.index);
        let (version, page) = approved.apply_for_preview(&mut self.editor, self.version, section, self.caret, displayed, validate)?;
        let Some(page) = page else { return Ok(false) };
        self.version = version;
        self.page = Some(page);
        self.notice = None;
        Ok(true)
    }

    pub(crate) fn current_section_tabs(&self) -> Result<(DocumentVersion, usize, PageLength), DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() {
            return Err(DocumentError::Unsupported);
        }
        let section = self.active_section();
        Ok((self.version, section, self.editor.section_default_tab_spacing(self.version, section)?))
    }

    pub(crate) fn preview_section_tabs_macro(
        &self, captured: (DocumentVersion, usize, PageLength), request: Result<PageLength, &DocumentMacro>,
    ) -> Result<jueony_editor_native::macro_replay::SectionTabsProposal, ReplayError> {
        if self.current_section_tabs().ok() != Some(captured) {
            return Err(ReplayError::ChangedSectionTabs);
        }
        match request {
            Ok(spacing) => jueony_editor_native::macro_replay::SectionTabsProposal::preview(&self.editor, captured.0, captured.1, spacing),
            Err(recipe) => recipe.preview_section_tabs_at_selected_section(&self.editor, captured.0, captured.1),
        }
    }

    pub(crate) fn apply_section_tabs_macro<P>(
        &mut self, captured: (DocumentVersion, usize, PageLength),
        approved: jueony_editor_native::macro_replay::ApprovedSectionTabs,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<(), P>, ReplayError> {
        if self.current_section_tabs().ok() != Some(captured) || approved.section() != captured.1 {
            return Err(ReplayError::ChangedSectionTabs);
        }
        let updated = match publish {
            Some(publish) => match approved.record(&mut self.editor, captured.0, publish)? {
                Ok(version) => version,
                Err(error) => return Ok(Err(error)),
            },
            None => approved.apply(&mut self.editor, captured.0)?,
        };
        if updated != captured.0 {
            self.cancel_pending_input();
            self.refresh_formatted_body(updated);
        }
        Ok(Ok(()))
    }

    pub(crate) fn apply_section_tabs(
        &mut self, captured: (DocumentVersion, usize, PageLength), spacing: PageLength,
    ) -> Result<DocumentVersion, DocumentError> {
        if self.current_section_tabs()? != captured {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.set_section_default_tab_spacing(captured.0, captured.1, spacing)?;
        if version != self.version {
            self.refresh_formatted_body(version);
        }
        Ok(version)
    }

    /// 구역 설정 창(Ctrl+N,G)이 여는 캐럿 구역: 판, 구역, 설정, 기본 탭 간격(읽을 수 없으면 `None`).
    pub(crate) fn current_section_settings(
        &self,
    ) -> Result<(DocumentVersion, usize, jueony_editor_native::SectionSettings, Option<PageLength>), DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() {
            return Err(DocumentError::Unsupported);
        }
        let section = self.active_section();
        let settings = self.editor.section_settings(self.version, section)?;
        let tabs = self.editor.section_default_tab_spacing(self.version, section).ok();
        Ok((self.version, section, settings, tabs))
    }

    /// 창을 연 뒤 판과 구역이 그대로일 때만 구역 설정과 기본 탭 간격을 쓴다. `everywhere`면
    /// 문서의 모든 구역에 쓴다. 바뀐 것이 있으면 `true`.
    pub(crate) fn apply_section_settings(
        &mut self, captured: (DocumentVersion, usize), settings: jueony_editor_native::SectionSettings,
        tabs: Option<PageLength>, everywhere: bool,
    ) -> Result<bool, DocumentError> {
        let (version, section, _, _) = self.current_section_settings()?;
        if (version, section) != captured {
            return Err(DocumentError::StaleVersion);
        }
        let mut updated = version;
        let mut tabs_refused = false;
        let mut failure = None;
        let sections = if everywhere { 0..usize::MAX } else { section..section + 1 };
        for index in sections {
            let written = self.editor.section_settings(updated, index).and_then(|current| {
                if current == settings { Ok(updated) } else { self.editor.set_section_settings(updated, index, settings) }
            });
            match written {
                Ok(next) => updated = next,
                Err(DocumentError::InvalidRange) if everywhere && index > 0 => break,
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            }
            let current_tabs = self.editor.section_default_tab_spacing(updated, index).ok();
            if let Some(spacing) = tabs.filter(|spacing| Some(*spacing) != current_tabs) {
                match self.editor.set_section_default_tab_spacing(updated, index, spacing) {
                    Ok(next) => updated = next,
                    Err(_) => tabs_refused = true,
                }
            }
        }
        if updated != version {
            self.cancel_pending_input();
            self.refresh_formatted_body(updated);
        }
        if let Some(error) = failure {
            return Err(error);
        }
        if tabs_refused {
            // 구역 속성은 들어갔다. 다단 구역 등 탭 간격을 쓰지 못한 구역만 알린다.
            self.show_notice("기본 탭 간격은 이 구역에 적용할 수 없어 그대로 두었습니다.");
        }
        Ok(updated != version)
    }

    /// 구역 설정의 적용 범위를 바꾸는 본문 블록의 두 끝, 앞의 것이 먼저. 여러 구역에 걸친 블록(읽기
    /// 전용 범위)도 포함한다. 블록이 없거나 표·개체에 있으면 `None`.
    pub(crate) fn section_scope_selection(&self) -> Option<(TextPosition, TextPosition)> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.block_selection_active() {
            return None;
        }
        if let Some(ends) = self.read_only_body_endpoints() {
            return Some(ends);
        }
        self.selection.span(self.caret).ok().flatten().map(|span| (span.start, span.end))
    }

    /// 구역 설정 '선택된 구역': 창을 연 뒤 판과 구역이 그대로일 때만 구역 `sections`에 한 번에 쓴다.
    pub(crate) fn apply_selected_sections_settings(
        &mut self, captured: (DocumentVersion, usize), sections: std::ops::RangeInclusive<usize>,
        settings: jueony_editor_native::SectionSettings, tabs: Option<PageLength>,
    ) -> Result<bool, DocumentError> {
        let (version, section, _, _) = self.current_section_settings()?;
        if (version, section) != captured {
            return Err(DocumentError::StaleVersion);
        }
        let mut updated = self.editor.set_selected_sections_settings(version, *sections.start(), *sections.end(), settings)?;
        let tabs_refused = self.apply_tabs_to(&mut updated, sections, tabs);
        if updated != version {
            self.cancel_pending_input();
            self.refresh_formatted_body(updated);
        }
        if tabs_refused {
            self.show_notice("기본 탭 간격은 이 구역에 적용할 수 없어 그대로 두었습니다.");
        }
        Ok(updated != version)
    }

    /// 구역 설정 '선택된 문자열': 창을 연 뒤 판·구역·블록이 그대로일 때만 블록만의 구역을 만들어 쓴다.
    /// 캐럿은 새 구역의 처음으로 간다.
    pub(crate) fn apply_selected_text_section_settings(
        &mut self, captured: (DocumentVersion, usize), block: (TextPosition, TextPosition),
        settings: jueony_editor_native::SectionSettings, tabs: Option<PageLength>,
    ) -> Result<(), DocumentError> {
        let (version, section, _, _) = self.current_section_settings()?;
        if (version, section) != captured || self.section_scope_selection() != Some(block) {
            return Err(DocumentError::StaleVersion);
        }
        let receipt = self.editor.set_selected_text_section_settings(version, block.0, block.1, settings)?;
        let mut updated = receipt.version;
        let new_section = receipt.caret.paragraph.section;
        let tabs_refused = self.apply_tabs_to(&mut updated, new_section..=new_section, tabs);
        self.cancel_pending_input();
        self.cancel_read_only_body_span();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: receipt.caret }));
        if tabs_refused {
            self.show_notice("기본 탭 간격은 이 구역에 적용할 수 없어 그대로 두었습니다.");
        }
        Ok(())
    }

    /// 구역 `sections`의 기본 탭 간격을 `tabs`로 맞춘다. 쓰지 못한 구역이 있으면 `true`.
    fn apply_tabs_to(&mut self, updated: &mut DocumentVersion, sections: std::ops::RangeInclusive<usize>, tabs: Option<PageLength>) -> bool {
        let Some(spacing) = tabs else { return false };
        let mut refused = false;
        for index in sections {
            if self.editor.section_default_tab_spacing(*updated, index).ok() == Some(spacing) {
                continue;
            }
            match self.editor.set_section_default_tab_spacing(*updated, index, spacing) {
                Ok(next) => *updated = next,
                Err(_) => refused = true,
            }
        }
        refused
    }

    /// 문단 번호 정의마다 견본 글자(글머리표 및 문단 번호 창).
    pub(crate) fn numbering_previews(&self, version: DocumentVersion) -> Vec<(u16, String)> {
        self.editor.paragraph_numbering_previews(version).unwrap_or_default()
    }

    pub(crate) fn apply_section_columns(&mut self, count: u8, gap: PageLength) {
        let Ok((version, at)) = self.section_target() else {
            self.show_notice("본문에 캐럿을 놓고 단을 설정하세요.");
            return;
        };
        match self.editor.set_section_columns(version, at.paragraph.section, count, gap) {
            Ok(updated) if updated != version => self.refresh_section_edit(updated),
            Ok(_) => {}
            Err(_) => self.show_notice("현재 구역의 단 설정을 바꿀 수 없습니다."),
        }
    }

    pub(crate) fn preview_fixed_columns_macro(
        &self, at: (DocumentVersion, TextPosition), saved: Option<&DocumentMacro>,
    ) -> Result<jueony_editor_native::macro_replay::SectionColumnsProposal, ReplayError> {
        if self.body_insertion().ok() != Some(at) {
            return Err(ReplayError::ChangedSectionColumns);
        }
        let section = at.1.paragraph.section;
        let format = self.preferred_format();
        match saved {
            Some(recipe) => {
                let proposal = recipe.preview_section_columns_at_selected_section(&self.editor, at.0, section, format)?;
                if proposal.remapped_from().is_some() && !self.fixed_columns_remap_target_is_current(at) {
                    return Err(ReplayError::ChangedSectionColumns);
                }
                Ok(proposal)
            }
            None => jueony_editor_native::macro_replay::SectionColumnsProposal::preview(&self.editor, at.0, section, format),
        }
    }

    fn fixed_columns_remap_target_is_current(&self, at: (DocumentVersion, TextPosition)) -> bool {
        self.agent_body_insert_position().ok() == Some(at)
            && self.editor.caret_rect(at.0, at.1).is_ok_and(|rect| {
                self.page().is_some_and(|page| page.index == rect.page_index)
            })
    }

    pub(crate) fn apply_fixed_columns_macro<P>(
        &mut self, at: (DocumentVersion, TextPosition), approved: jueony_editor_native::macro_replay::ApprovedSectionColumns,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<(), P>, ReplayError> {
        if self.body_insertion().ok() != Some(at) || approved.section() != at.1.paragraph.section
            || (approved.is_remapped() && !self.fixed_columns_remap_target_is_current(at))
        {
            return Err(ReplayError::ChangedSectionColumns);
        }
        let updated = match publish {
            Some(publish) => match approved.record(&mut self.editor, at.0, publish)? {
                Ok(version) => version,
                Err(error) => return Ok(Err(error)),
            },
            None => approved.apply(&mut self.editor, at.0)?,
        };
        self.cancel_pending_input();
        self.refresh_formatted_body(updated);
        Ok(Ok(()))
    }

    pub(crate) fn section_columns_at(
        &self, target: (DocumentVersion, TextPosition),
    ) -> Result<(u8, PageLength), DocumentError> {
        self.editor.section_columns(target.0, target.1.paragraph.section)
    }

    /// 개요 번호 모양: the marks the document's outline levels use now.
    pub(crate) fn outline_scheme(&self) -> Result<[(String, u8); 7], DocumentError> {
        let (version, _) = self.body_insertion()?;
        self.editor.outline_scheme(version)
    }

    /// Gives the outline levels new marks; returns whether anything changed.
    pub(crate) fn set_outline_scheme(&mut self, levels: &jueony_editor_native::text_format::OutlineScheme<'_>) -> Result<bool, DocumentError> {
        let (version, _) = self.body_insertion()?;
        let updated = self.editor.set_outline_scheme(version, levels)?;
        if updated != version {
            self.refresh_formatted_body(updated);
        }
        Ok(updated != version)
    }

    /// Whether the caret's section draws a 구분선 between its columns.
    pub(crate) fn section_column_separator(&self) -> Result<Option<(u8, u8, u32)>, DocumentError> {
        let (version, at) = self.section_target()?;
        self.editor.section_column_separator(version, at.paragraph.section)
    }

    /// 어느 문서에서나 읽는 쪽 번호: (위치 1–10, 번호 모양 0–5, 줄표 넣기).
    pub(crate) fn section_page_number_anywhere(&self) -> Result<Option<(u8, u8, bool)>, DocumentError> {
        let (version, at) = self.body_insertion()?;
        self.editor.section_page_number_anywhere(version, at.paragraph.section)
    }

    /// 커서가 있는 문단에 쪽 번호를 넣거나, 있는 쪽 번호를 바꾼다.
    pub(crate) fn set_section_page_number_anywhere(&mut self, position: u8, shape: u8, dashes: bool) -> Result<(), DocumentError> {
        let (version, at) = self.body_insertion()?;
        let number = (at.paragraph.index, position, shape, dashes);
        let updated = self.editor.set_section_page_number_anywhere(version, at.paragraph.section, number)?;
        if updated != version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    /// 쪽 번호의 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) 과 줄표 넣기.
    pub(crate) fn section_page_number_style(&self) -> Result<Option<(u8, bool)>, DocumentError> {
        let (version, at) = self.body_insertion()?;
        self.editor.section_page_number_style(version, at.paragraph.section)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    pub(crate) fn section_column_direction(&self) -> Result<u8, DocumentError> {
        let (version, at) = self.section_target()?;
        self.editor.section_column_direction(version, at.paragraph.section)
    }

    /// Draws or removes the 구분선 between the columns of the caret's section.
    pub(crate) fn set_section_column_separator(&mut self, line: Option<(u8, u8, u32)>) -> Result<(), DocumentError> {
        let (version, at) = self.section_target()?;
        let updated = self.editor.set_section_column_separator(version, at.paragraph.section, line)?;
        if updated != version {
            self.refresh_section_edit(updated);
        }
        Ok(())
    }

    /// 쪽 번호의 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) 과 줄표 넣기.
    pub(crate) fn set_section_page_number_style(&mut self, style: Option<(u8, bool)>) -> Result<(), DocumentError> {
        let (version, at) = self.body_insertion()?;
        let updated = self.editor.set_section_page_number_style(version, at.paragraph.section, style)?;
        if updated != version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    pub(crate) fn set_section_column_direction(&mut self, direction: u8) -> Result<(), DocumentError> {
        let (version, at) = self.section_target()?;
        let updated = self.editor.set_section_column_direction(version, at.paragraph.section, direction)?;
        if updated != version {
            self.refresh_section_edit(updated);
        }
        Ok(())
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    pub(crate) fn section_column_kind(&self) -> Result<u8, DocumentError> {
        let (version, at) = self.section_target()?;
        self.editor.section_column_kind(version, at.paragraph.section)
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    pub(crate) fn set_section_column_kind(&mut self, kind: u8) -> Result<(), DocumentError> {
        let (version, at) = self.section_target()?;
        let updated = self.editor.set_section_column_kind(version, at.paragraph.section, kind)?;
        if updated != version {
            self.refresh_section_edit(updated);
        }
        Ok(())
    }

    /// 단별 너비: each column's width and the gap after it, in HWPUNIT; the last gap is 0.
    pub(crate) fn section_column_widths(&self) -> Result<Vec<(u32, u32)>, DocumentError> {
        let (version, at) = self.section_target()?;
        self.editor.section_column_widths(version, at.paragraph.section)
    }

    /// Gives the caret section's columns widths of their own (단 너비 동일하게 off).
    pub(crate) fn set_section_column_widths(&mut self, columns: &[(u32, u32)]) -> Result<(), DocumentError> {
        let (version, at) = self.section_target()?;
        let updated = self.editor.set_section_column_widths(version, at.paragraph.section, columns)?;
        if updated != version {
            self.refresh_section_edit(updated);
        }
        Ok(())
    }

    pub(crate) fn set_captured_section_columns(
        &mut self, target: (DocumentVersion, TextPosition), count: u8, gap: PageLength,
    ) -> Result<(), DocumentError> {
        if self.section_target()? != target {
            return Err(DocumentError::StaleVersion);
        }
        let (version, at) = target;
        let updated = self.editor.set_section_columns(version, at.paragraph.section, count, gap)?;
        if updated != version {
            self.refresh_section_edit(updated);
        }
        Ok(())
    }

    pub(crate) fn apply_page_setup(
        &mut self, version: DocumentVersion, section: usize, setup: SectionPageSetup,
    ) -> Result<bool, DocumentError> {
        if self.version != version || self.active_section() != section {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.set_section_page_setup(version, section, setup)?;
        if updated == version {
            return Ok(false);
        }
        self.publish_page_setup(updated);
        Ok(true)
    }

    pub(crate) fn current_page_binding(&self) -> Option<jueony_editor_native::PageBinding> {
        self.editor.section_page_binding(self.version, self.active_section()).ok()
    }

    /// Stores 제본 for the caret's section. `Ok(false)` when it already had that value.
    pub(crate) fn apply_page_binding(
        &mut self, section: usize, binding: jueony_editor_native::PageBinding,
    ) -> Result<bool, DocumentError> {
        if self.active_section() != section {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.version;
        let updated = self.editor.set_section_range_page_binding(version, section..section + 1, binding)?;
        if updated == version {
            return Ok(false);
        }
        self.publish_page_setup(updated);
        Ok(true)
    }
    pub(crate) fn current_page_grid(&self) -> Option<(i16, i16)> {
        self.editor.section_page_grid(self.version, self.active_section()).ok()
    }

    /// Stores 줄 격자 and 글자 격자 for the caret's section. `Ok(false)` when it already had that value.
    pub(crate) fn apply_page_grid(
        &mut self, section: usize, grid: (i16, i16),
    ) -> Result<bool, DocumentError> {
        if self.active_section() != section {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.version;
        let updated = self.editor.set_section_range_page_grid(version, section..section + 1, grid)?;
        if updated == version {
            return Ok(false);
        }
        self.publish_page_setup(updated);
        Ok(true)
    }


    pub(crate) fn apply_all_section_page_setup(
        &mut self, version: DocumentVersion, section: usize, setup: SectionPageSetup,
    ) -> Result<bool, DocumentError> {
        if self.version != version || self.active_section() != section {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.set_all_section_page_setup(version, setup)?;
        if updated == version {
            return Ok(false);
        }
        self.publish_page_setup(updated);
        Ok(true)
    }

    pub(crate) fn page_setup_for_section_range(
        &self, version: DocumentVersion, active: usize, sections: &std::ops::Range<usize>,
    ) -> Result<SectionPageSetup, DocumentError> {
        if self.version != version || self.active_section() != active {
            return Err(DocumentError::StaleVersion);
        }
        if sections.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        self.editor.section_page_setup(version, sections.end - 1)?;
        self.editor.section_page_setup(version, sections.start)
    }

    pub(crate) fn apply_section_range_page_setup(
        &mut self, version: DocumentVersion, active: usize, sections: std::ops::Range<usize>, setup: SectionPageSetup,
    ) -> Result<bool, DocumentError> {
        if self.version != version || self.active_section() != active {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.set_section_range_page_setup(version, sections, setup)?;
        if updated == version {
            return Ok(false);
        }
        self.publish_page_setup(updated);
        Ok(true)
    }

    pub(crate) fn preview_section_macro(
        &self, version: DocumentVersion, section: usize, updated: SectionPageSetup,
    ) -> Result<SectionPageSetupProposal, ReplayError> {
        if section != self.active_section() {
            return Err(ReplayError::ChangedSectionPageSetup);
        }
        SectionPageSetupProposal::preview(&self.editor, version, section, updated)
    }

    pub(crate) fn preview_section_paper_at_selected_section(
        &self, recording: &DocumentMacro,
    ) -> Result<(usize, SectionPageSetupProposal), ReplayError> {
        recording.preview_section_paper_at_selected_section(&self.editor, self.version, self.active_section())
    }

    #[cfg(test)]
    pub(crate) fn preview_recorded_section(
        &self, recording: &DocumentMacro,
    ) -> Result<SectionPageSetupProposal, ReplayError> {
        recording.preview_recorded_section(&self.editor, self.version, self.active_section())
    }

    pub(crate) fn apply_section_macro<P>(
        &mut self, approved: ApprovedSectionPageSetup, publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<(), P>, ReplayError> {
        if approved.section() != self.active_section() {
            return Err(ReplayError::ChangedSectionPageSetup);
        }
        let updated = match publish {
            Some(publish) => match approved.record(&mut self.editor, self.version, publish)? {
                Ok(version) => version,
                Err(error) => return Ok(Err(error)),
            },
            None => approved.apply(&mut self.editor, self.version)?,
        };
        if updated != self.version {
            self.cancel_pending_input();
            self.publish_page_setup(updated);
        }
        Ok(Ok(()))
    }

    fn publish_page_setup(&mut self, updated: DocumentVersion) {
        let displayed = self.page().map_or(0, |page| page.index);
        self.version = updated;
        let index = self.active_caret_at(self.active_byte()).map_or(displayed, |rect| rect.page_index);
        self.page = document_page(&self.editor, updated, index)
            .or_else(|_| first_page(&self.editor, updated)).ok();
        self.notice = self.page.is_none().then(|| "쪽 표시를 갱신하지 못했습니다.".to_owned());
    }

    fn active_section(&self) -> usize {
        self.cell_focus.map_or(self.caret.paragraph.section, |cell| cell.caret.paragraph.table.anchor.section)
    }

    pub(crate) fn header_footer_target(&self) -> (DocumentVersion, usize) {
        (self.version, self.active_section())
    }

    pub(crate) fn capture_read_seed(
        &self, scope: jueony_editor_native::document_read_seed::ReadSeedScope, section: usize,
    ) -> Result<jueony_editor_native::document_read_seed::ApprovedReadSeed,
        jueony_editor_native::document_read_seed::ReadSeedError> {
        use jueony_editor_native::document_read_seed::{ApprovedReadSeed, ReadSeedError};
        if self.header_footer_target() != (scope.version, section) {
            return Err(ReadSeedError::ScopeChanged);
        }
        ApprovedReadSeed::after_user_approval(&self.editor, scope, section)
    }

    pub(crate) fn review_seed_paragraph(
        &self, seed: &mut jueony_editor_native::document_read_seed::ApprovedReadSeed,
        scope: &jueony_editor_native::document_read_seed::ReadSeedScope, paragraph: Paragraph,
    ) -> Result<String, jueony_editor_native::document_read_seed::ReadSeedError> {
        use jueony_editor_native::document_read_seed::ReadSeedError;
        if self.header_footer_target() != (scope.version, paragraph.section) {
            return Err(ReadSeedError::ScopeChanged);
        }
        self.editor.check_document_edit_policy(scope.version)
            .map_err(|error| ReadSeedError::Context(error.into()))?;
        seed.review_paragraph(&self.editor, scope, paragraph)
    }

    pub(crate) fn consume_read_seed(
        &self, seed: &jueony_editor_native::document_read_seed::ApprovedReadSeed,
        scope: &jueony_editor_native::document_read_seed::ReadSeedScope, section: usize,
    ) -> Result<Vec<u8>, jueony_editor_native::document_read_seed::ReadSeedError> {
        use jueony_editor_native::document_read_seed::ReadSeedError;
        if self.header_footer_target() != (scope.version, section) {
            return Err(ReadSeedError::ScopeChanged);
        }
        seed.into_seed_payload(&self.editor, scope, &std::sync::atomic::AtomicBool::new(false))
    }

    pub(crate) fn create_header_footer(
        &mut self, target: (DocumentVersion, usize), kind: HeaderFooterKind, pages: HeaderFooterPages,
        template: HeaderFooterTemplate,
    ) -> Result<(), DocumentError> {
        if self.header_footer_target() != target {
            return Err(DocumentError::StaleVersion);
        }
        // Hangul 2024 puts an empty 머리말/꼬리말 in the caret's paragraph, so it applies from that
        // page on (12-22). A caret elsewhere (a cell, another section) keeps the section's start.
        let anchor = (template == HeaderFooterTemplate::Empty && self.cell_focus.is_none()
            && self.caret.paragraph.section == target.1 && self.caret.paragraph.index != 0)
            .then_some(self.caret.paragraph);
        let receipt = match anchor.map(|anchor| self.editor.create_header_footer_in(target.0, anchor, kind, pages)) {
            Some(Ok(receipt)) => receipt,
            _ => self.editor.create_header_footer_from_template(target.0, target.1, kind, pages, template)?,
        };
        self.refresh_story_page(receipt.version);
        Ok(())
    }

    pub(crate) fn header_footer_for_edit(
        &self, kind: HeaderFooterKind,
    ) -> Result<Option<(DocumentVersion, HeaderFooterAddress, String)>, DocumentError> {
        let page = self.page().ok_or(DocumentError::InvalidPageRange)?;
        let Some(address) = self.editor.page_header_footer(self.version, page.index, kind)? else { return Ok(None) };
        let original = self.editor.header_footer_text(self.version, address)?.to_owned();
        Ok(Some((self.version, address, original)))
    }

    pub(crate) fn two_paragraph_header_footer(
        &self, kind: HeaderFooterKind,
    ) -> Option<(DocumentVersion, u32, HeaderFooterAddress, String, [[u8; 32]; 2])> {
        let page = self.page()?.index;
        let owner = self.editor.page_header_footer(self.version, page, kind).ok().flatten()?;
        let (text, styles) = self.editor.two_paragraph_header_footer(self.version, page, owner)?;
        Some((self.version, page, owner, text, styles))
    }

    /// Reads the displayed header or footer when it is a fully rendered plain
    /// story of three or four paragraphs, with each paragraph's format digest.
    pub(crate) fn paragraph_header_footer(
        &self, kind: HeaderFooterKind,
    ) -> Option<(DocumentVersion, u32, HeaderFooterAddress, String, Vec<[u8; 32]>)> {
        let page = self.page()?.index;
        let owner = self.editor.page_header_footer(self.version, page, kind).ok().flatten()?;
        let (text, styles) = self.editor.header_footer_view(self.version, page, owner)?;
        jueony_editor_native::view_preferences::STORY_VIEW_PARAGRAPHS.contains(&styles.len())
            .then_some((self.version, page, owner, text, styles))
    }

    /// Reads a footnote of a direct table cell drawn on the displayed page,
    /// with its drawn number and each paragraph's format digest: the one in
    /// the caret's cell, otherwise the only cell footnote on the page. Every
    /// footnote on the page must be drawn whole.
    pub(crate) fn cell_footnote_view(
        &self,
    ) -> Option<(DocumentVersion, u32, jueony_editor_native::note_editing::CellFootnoteView)> {
        use jueony_editor_native::note_editing::CellFootnoteView;
        let page = self.page()?.index;
        let views = self.editor.page_cell_footnote_views(self.version, page).ok()?;
        let caret = self.cell_focus.as_ref().map(|focus| focus.caret.paragraph);
        Some((self.version, page, CellFootnoteView::choose(views, caret)?))
    }

    /// Reads the footnote of the body text box selected on the displayed page,
    /// by click or for its caret, when it is the box's only footnote and the
    /// page's footnotes pass the page proof.
    pub(crate) fn text_box_footnote_view(
        &self,
    ) -> Option<(DocumentVersion, u32, jueony_editor_native::note_editing::TextBoxFootnoteView)> {
        let (version, selected_page, owner) = self.text_box_focus?;
        let page = self.page()?.index;
        if version != self.version || page != selected_page {
            return None;
        }
        let views = self.editor.page_text_box_footnote_views(self.version, page).ok()?;
        let view = views.into_iter().find(|view| view.owner == owner)?;
        Some((self.version, page, view))
    }

    /// Selects a body text box drawn on the displayed page the way a click on
    /// it does. Isolated desktop tests only.
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn select_text_box_for_test(&mut self, owner: BodyObjectAddress) -> bool {
        let Some(page) = self.page().filter(|page| page.text_boxes.iter().any(|item| item.owner == owner)).map(|page| page.index)
        else {
            return false;
        };
        let caret = TextPosition { paragraph: owner.anchor, byte: 0 };
        if self.set_pointer_selection(caret, caret).is_none() {
            return false;
        }
        self.text_box_focus = Some((self.version, page, owner));
        true
    }

    /// The cell footnote after `current` (cell paragraph and control) in the
    /// same cell on the displayed page, wrapping to the cell's first one; the
    /// one `cell_footnote_view` chooses when `current` is absent or gone.
    pub(crate) fn next_cell_footnote_view(
        &self, current: Option<(CellParagraph, usize)>,
    ) -> Option<(DocumentVersion, u32, jueony_editor_native::note_editing::CellFootnoteView)> {
        use jueony_editor_native::note_editing::CellFootnoteView;
        let page = self.page()?.index;
        let views = self.editor.page_cell_footnote_views(self.version, page).ok()?;
        let next = current.and_then(|current| CellFootnoteView::next_after(views.clone(), current));
        let caret = self.cell_focus.as_ref().map(|focus| focus.caret.paragraph);
        Some((self.version, page, next.or_else(|| CellFootnoteView::choose(views, caret))?))
    }

    pub(crate) fn header_footer_for_deletion(
        &self, kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterSelection>, DocumentError> {
        self.header_footer_selection(kind, true)
    }

    pub(crate) fn header_footer_for_format(
        &self, kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterSelection>, DocumentError> {
        self.header_footer_selection(kind, false)
    }

    fn header_footer_selection(
        &self, kind: HeaderFooterKind, direct_only: bool,
    ) -> Result<Option<HeaderFooterSelection>, DocumentError> {
        let page = self.page().ok_or(DocumentError::InvalidPageRange)?.index;
        let (version, caret) = self.body_insertion()?;
        let address = if direct_only {
            self.editor.direct_page_header_footer(version, page, kind)?
        } else {
            self.editor.page_header_footer(version, page, kind)?
        };
        let Some(address) = address else { return Ok(None) };
        let original = self.editor.header_footer_text(version, address)?.to_owned();
        Ok(Some(HeaderFooterSelection { owner: self.formatting_owner.clone(), version, page, caret, address, original }))
    }

    fn verify_header_footer_selection(&self, target: &HeaderFooterSelection, direct_only: bool) -> Result<(), DocumentError> {
        if !Arc::ptr_eq(&self.formatting_owner, &target.owner) || self.version != target.version {
            return Err(DocumentError::StaleVersion);
        }
        let current = self.header_footer_selection(target.address.kind, direct_only)?.ok_or(DocumentError::StaleVersion)?;
        if (current.page, current.caret, current.address, current.original.as_str()) !=
            (target.page, target.caret, target.address, target.original.as_str())
        {
            return Err(DocumentError::StaleVersion);
        }
        Ok(())
    }

    pub(crate) fn delete_header_footer(&mut self, target: HeaderFooterSelection) -> Result<(), DocumentError> {
        self.verify_header_footer_selection(&target, true)?;
        let updated = self.editor.delete_header_footer(target.version, target.address)?;
        self.refresh_story_page(updated);
        Ok(())
    }

    pub(crate) fn center_header_footer(&mut self, target: HeaderFooterSelection) -> Result<bool, DocumentError> {
        self.verify_header_footer_selection(&target, false)?;
        let updated = self.editor.center_header_footer(target.version, target.address)?;
        if updated == target.version {
            return Ok(false);
        }
        self.refresh_story_page(updated);
        Ok(true)
    }

    pub(crate) fn bold_header_footer(&mut self, target: HeaderFooterSelection) -> Result<bool, DocumentError> {
        self.verify_header_footer_selection(&target, false)?;
        let updated = self.editor.bold_header_footer(target.version, target.address)?;
        if updated == target.version {
            return Ok(false);
        }
        self.refresh_story_page(updated);
        Ok(true)
    }

    pub(crate) fn restore_story_view(
        &self, fingerprint: CellDocumentFingerprint,
        saved: jueony_editor_native::view_preferences::StoredHeaderFooterSelection,
        owner: HeaderFooterAddress,
    ) -> Option<jueony_editor_native::view_preferences::RestoredHeaderFooterSelection> {
        let restored = saved.restore(fingerprint, &self.editor, self.version).ok()?;
        (restored.owner == owner && self.page()?.index == restored.page).then_some(restored)
    }

    pub(crate) fn capture_story_view(
        &self, fingerprint: CellDocumentFingerprint, owner: HeaderFooterAddress,
        (anchor, focus): (usize, usize), body_return: Option<TextPosition>,
    ) -> Option<jueony_editor_native::view_preferences::StoredHeaderFooterSelection> {
        use jueony_editor_native::view_preferences::{RestoredHeaderFooterSelection, StoredHeaderFooterSelection};
        StoredHeaderFooterSelection::capture(fingerprint, &self.editor, self.version, RestoredHeaderFooterSelection {
            page: self.page()?.index, owner, anchor, focus, body_return: body_return.unwrap_or(self.caret),
        }).ok()
    }

    pub(crate) fn return_from_story(&mut self, body: TextPosition) {
        self.set_pointer_selection(body, body);
    }

    pub(crate) fn apply_header_footer_text(
        &mut self, version: DocumentVersion, address: HeaderFooterAddress, original: &str, edited: &str,
    ) -> Result<bool, DocumentError> {
        let page = self.page().ok_or(DocumentError::InvalidPageRange)?;
        if self.version != version || self.editor.page_header_footer(version, page.index, address.kind)? != Some(address)
            || self.editor.header_footer_text(version, address)? != original
        {
            return Err(DocumentError::StaleVersion);
        }
        if original == edited {
            return Ok(false);
        }
        // 글자 바꾸기 in the box changes characters one for one; each keeps its own shape then.
        if one_for_one(original, edited) {
            if let Ok(updated) = self.editor.replace_header_footer_characters(version, address, edited) {
                self.refresh_story_page(updated);
                return Ok(updated != version);
            }
        }
        let (bytes, replacement) = story_difference(original, edited);
        let updated = self.editor.replace_header_footer_text(ReplaceHeaderFooterText {
            version, address, bytes, replacement,
        })?;
        self.refresh_story_page(updated);
        Ok(updated != version)
    }

    fn selected_direct_table(&self) -> Option<BodyObjectAddress> {
        let (path, _) = self.cell_view_location()?;
        if !path.owners().is_empty() {
            return None;
        }
        let table = path.root();
        Some(BodyObjectAddress { anchor: table.anchor, control: table.control })
    }

    fn selected_caption_owner(&self) -> Option<BodyObjectAddress> {
        if let Some((version, page, owner)) = self.picture_focus {
            return (version == self.version && self.page().is_some_and(|current| current.index == page))
                .then_some(owner);
        }
        self.selected_direct_table()
    }

    pub(crate) fn text_box_view_matches(&self, captured: &SelectedCaptionEdit) -> bool {
        captured.paragraph == 0
            && self.page_has_unique_restorable_text_box(captured.owner)
            && self.selected_text_box_for_edit().is_ok_and(|current| current == *captured)
    }

    pub(crate) fn saved_text_box_view_matches(&self, captured: &SelectedCaptionEdit) -> bool {
        if let Some(rotated) = self.displayed_rotated_text_box(captured.owner) {
            return rotated.story_paragraphs == captured.paragraph.checked_add(1)
                && self.selected_text_box_for_edit().is_ok_and(|current| current == *captured);
        }
        if captured.paragraph == 0 {
            return self.text_box_view_matches(captured) || self.captioned_single_view_matches(captured);
        }
        self.page().is_some_and(|page| {
            let mut matching = page.text_boxes.iter().filter(|item| item.owner == captured.owner);
            let (Some(item), None) = (matching.next(), matching.next()) else { return false; };
            let plain = match captured.paragraph {
                1 => item.restorable_second_paragraph,
                2 => item.restorable_middle_paragraph,
                3..=15 => item.restorable_plain_paragraph_count == captured.paragraph.checked_add(1),
                _ => false,
            };
            plain || ((1..=15).contains(&captured.paragraph)
                && item.captioned_story_paragraphs == captured.paragraph.checked_add(1))
        })
            && self.selected_text_box_for_edit().is_ok_and(|current| current == *captured)
    }

    pub(crate) fn selected_text_box_paragraphs(&self) -> Option<(SelectedCaptionEdit, String)> {
        let capture = self.selected_text_box_for_edit().ok()?;
        let page = self.page()?;
        let rotated = self.displayed_rotated_text_box(capture.owner)
            .map(|item| capture.paragraph >= 1 && item.story_paragraphs == capture.paragraph.checked_add(1));
        if let Some(supported) = rotated {
            if !supported {
                return None;
            }
        } else {
            let mut matching = page.text_boxes.iter().filter(|item| item.owner == capture.owner);
            let item = matching.next()?;
            if matching.next().is_some() || !(match capture.paragraph {
                1 => item.restorable_second_paragraph,
                2 => item.restorable_middle_paragraph,
                3..=15 => item.restorable_plain_paragraph_count == capture.paragraph.checked_add(1),
                _ => false,
            } || ((1..=15).contains(&capture.paragraph)
                && item.captioned_story_paragraphs == capture.paragraph.checked_add(1))) {
                return None;
            }
        }
        let mut displayed = String::new();
        for paragraph in 0..capture.paragraph {
            displayed.push_str(self.editor.body_object_text(
                self.version, capture.owner, BodyObjectStory::TextBox, paragraph,
            ).ok()?);
            displayed.push_str("\r\n");
        }
        displayed.push_str(&capture.original);
        Some((capture, displayed))
    }

    fn page_has_unique_restorable_text_box(&self, owner: BodyObjectAddress) -> bool {
        self.page().is_some_and(|page| {
            let mut matching = page.text_boxes.iter().filter(|text_box| text_box.owner == owner);
            matches!((matching.next(), matching.next()), (Some(text_box), None) if text_box.restorable_selection)
        })
    }

    fn supports_draft_text_box(&self, owner: BodyObjectAddress) -> bool {
        self.page().is_some_and(|page| match page.index {
            0 => self.page_has_unique_restorable_text_box(owner) || self.page_has_unique_captioned_single(owner),
            1 => matches!(page.text_boxes.as_slice(), [item]
                if item.owner == owner && item.restorable_selection)
                && self.draft_text_box_second_page(owner).is_some(),
            _ => false,
        })
    }

    #[cfg(test)]
    pub(crate) fn capture_later_text_box_evidence(
        &self, captured: &SelectedCaptionEdit, range: (usize, usize),
    ) -> Option<(DraftSnapshot, u32, DraftTextBoxSelection)> {
        let displayed = self.page()?;
        let page = displayed.index;
        if !self.has_unsaved_changes() || page < 2
            || !matches!(displayed.text_boxes.as_slice(), [item]
                if item.owner == captured.owner && item.restorable_selection)
            || !self.text_box_view_matches(captured)
        {
            return None;
        }
        let selection = DraftTextBoxSelection::capture(captured.owner, &captured.original, range)?;
        let snapshot = DraftSnapshot::capture(&self.editor, captured.version, self.preferred_format()).ok()?;
        Self::check_later_text_box_evidence(&snapshot, page, selection)
            .then_some((snapshot, page, selection))
    }

    #[cfg(test)]
    pub(crate) fn check_later_text_box_evidence(
        snapshot: &DraftSnapshot, page: u32, selection: DraftTextBoxSelection,
    ) -> bool {
        let mut editor = jueony_editor_native::open();
        let Ok(version) = snapshot.restore(&mut editor) else { return false };
        Self::later_text_box_target(&editor, version, page, selection).is_some()
    }

    fn later_text_box_target(
        editor: &Jueony, version: DocumentVersion, page: u32, selection: DraftTextBoxSelection,
    ) -> Option<(DocumentPage, TextPosition)> {
        let owner = selection.owner();
        let layout = document_page(editor, version, page).ok()?;
        if page < 2 || !matches!(layout.text_boxes.as_slice(), [item]
            if item.owner == owner && item.restorable_selection)
            || selection.restore(owner, editor.body_object_text(version, owner, BodyObjectStory::TextBox, 0).ok()?).is_none()
        {
            return None;
        }
        let following = Paragraph { index: owner.anchor.index.checked_add(1)?, ..owner.anchor };
        let caret = [owner.anchor, following].into_iter().map(|paragraph| TextPosition { paragraph, byte: 0 })
            .find(|&at| editor.caret_rect(version, at).is_ok_and(|rect| rect.page_index == page))?;
        Some((layout, caret))
    }

    fn draft_text_box_second_page(&self, owner: BodyObjectAddress) -> Option<(DocumentPage, TextPosition)> {
        let version = self.version;
        let mut layout = self.editor.page_layout(version, 0..2).ok()?;
        if layout.total_pages != 2 || layout.pages.len() != 2 {
            return None;
        }
        let first = layout.pages.remove(0);
        if first.index != 0 || first.text_boxes.iter().any(|item| item.owner == owner) {
            return None;
        }
        let second = validate_page(layout, 1).ok()?;
        if !matches!(second.text_boxes.as_slice(), [item]
            if item.owner == owner && item.restorable_selection)
        {
            return None;
        }
        // A paragraph containing an inline Rectangle may have no editable body caret geometry.
        let following = Paragraph { index: owner.anchor.index.checked_add(1)?, ..owner.anchor };
        let caret = [owner.anchor, following].into_iter()
            .map(|paragraph| TextPosition { paragraph, byte: 0 })
            .find(|&at| self.editor.caret_rect(version, at).is_ok_and(|rect| rect.page_index == second.index))?;
        Some((second, caret))
    }

    pub(crate) fn remember_draft_text_box(
        &mut self, owner: BodyObjectAddress, range: (usize, usize),
    ) {
        self.draft_text_box = self.selected_text_box_for_edit().ok()
            .filter(|current| current.owner == owner && (self.supports_draft_text_box(owner)
                || self.page().is_some_and(|page| page.index >= 2 && matches!(page.text_boxes.as_slice(), [_]))
                    && self.text_box_view_matches(current)))
            .and_then(|current| DraftTextBoxSelection::capture(owner, &current.original, range))
            .and_then(|selection| Some((self.version, self.page()?.index, selection)))
            .or_else(|| self.story_draft_selection(owner, range))
            .or_else(|| self.rotated_draft_selection(owner, range));
    }

    pub(crate) fn draft_text_box_range(&self, captured: &SelectedCaptionEdit) -> Option<(usize, usize)> {
        let (version, page, selection) = self.draft_text_box?;
        (self.has_unsaved_changes() && captured.version == version
            && self.page()?.index == page
            && (self.supports_draft_text_box(captured.owner)
                || (page >= 2 && self.text_box_view_matches(captured))))
            .then(|| selection.restore(captured.owner, &captured.original)).flatten()
            .or_else(|| self.story_draft_range(captured))
            .or_else(|| self.rotated_draft_range(captured))
    }

    pub(crate) fn recovered_text_box_caret_acp(&self, owner: BodyObjectAddress) -> Option<u32> {
        self.recovered_format?;
        self.draft_text_box_caret_acp(owner)
    }

    pub(crate) fn draft_text_box_caret_acp(&self, owner: BodyObjectAddress) -> Option<u32> {
        let capture = self.selected_text_box_for_edit().ok()?;
        if capture.owner != owner || capture.paragraph != 0 { return None; }
        let (anchor, focus) = self.draft_text_box_range(&capture)?;
        if anchor != focus { return None; }
        let acp = u32::try_from(capture.original.get(..focus)?.encode_utf16().count()).ok()?;
        let page = self.page()?;
        let [item] = page.text_boxes.as_slice() else { return None; };
        if item.owner != owner { return None; }
        crate::render::rectangle_story_caret_run(page, item.story_runs?, acp).map(|_| acp)
    }

    pub(crate) fn visible_selected_text_box(&self) -> Option<BodyObjectAddress> {
        let (version, page_index, owner) = self.text_box_focus?;
        let page = self.page()?;
        (version == self.version && page.index == page_index
            && matches!(page.text_boxes.as_slice(), [item] if item.owner == owner && item.restorable_selection))
            .then_some(owner)
    }

    pub(crate) fn selected_text_box_for_edit(&self) -> Result<SelectedCaptionEdit, DocumentError> {
        let (version, page, owner) = self.text_box_focus.ok_or(DocumentError::Unsupported)?;
        if version != self.version || self.page().is_none_or(|current| current.index != page) {
            return Err(DocumentError::StaleVersion);
        }
        let story = BodyObjectStory::TextBox;
        let mut paragraph = 0;
        let mut original = self.editor.body_object_text(version, owner, story, paragraph)?;
        loop {
            match self.editor.body_object_text(version, owner, story, paragraph + 1) {
                Ok(text) => { paragraph += 1; original = text; }
                Err(DocumentError::InvalidRange) => break,
                Err(error) => return Err(error),
            }
        }
        Ok(SelectedCaptionEdit { version, owner, paragraph, original: original.to_owned() })
    }

    pub(crate) fn apply_selected_text_box_text(
        &mut self, capture: SelectedCaptionEdit, edited: &str,
    ) -> Result<bool, DocumentError> {
        let current = self.selected_text_box_for_edit().map_err(|_| DocumentError::StaleVersion)?;
        if (current.version, current.owner, current.paragraph, &current.original)
            != (capture.version, capture.owner, capture.paragraph, &capture.original)
        {
            return Err(DocumentError::StaleVersion);
        }
        if edited == capture.original {
            return Ok(false);
        }
        let _source = self.hold_text_box_edit_source(capture.version)?;
        let (bytes, replacement) = story_difference(&capture.original, edited);
        self.replace_selected_text_box_text(capture, bytes, replacement)
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn insert_at_selected_text_box_start(
        &mut self, owner: BodyObjectAddress, character: char,
    ) -> Result<bool, DocumentError> {
        self.insert_at_selected_text_box_caret(owner, 0, character)
    }

    pub(crate) fn move_selected_text_box_caret(&self, owner: BodyObjectAddress, acp: u32, backward: bool) -> Option<u32> {
        let page = self.page()?;
        let [text_box] = page.text_boxes.as_slice() else { return None; };
        if text_box.owner != owner { return None; }
        let capture = self.selected_text_box_for_edit().ok()?;
        if capture.owner != owner || capture.paragraph != 0 { return None; }
        let byte = text_box_caret_byte(&capture.original, acp)?;
        let next = if backward {
            acp.checked_sub(capture.original[..byte].chars().next_back()?.len_utf16() as u32)
        } else {
            acp.checked_add(capture.original[byte..].chars().next()?.len_utf16() as u32)
        }?;
        crate::render::rectangle_story_caret_run(page, text_box.story_runs?, next).map(|_| next)
    }

    pub(crate) fn insert_at_selected_text_box_caret(
        &mut self, owner: BodyObjectAddress, acp: u32, character: char,
    ) -> Result<bool, DocumentError> {
        let (capture, byte) = self.selected_text_box_caret_for_edit(owner, acp)?;
        let _source = self.hold_text_box_edit_source(capture.version)?;
        let changed = self.replace_selected_text_box_text(capture, byte..byte, character.encode_utf8(&mut [0; 4]))?;
        if changed {
            let caret = byte + character.len_utf8();
            self.remember_draft_text_box(owner, (caret, caret));
        }
        Ok(changed)
    }

    pub(crate) fn delete_at_selected_text_box_caret(
        &mut self, owner: BodyObjectAddress, acp: u32, backward: bool,
    ) -> Result<bool, DocumentError> {
        let (capture, byte) = self.selected_text_box_caret_for_edit(owner, acp)?;
        let bytes = if backward {
            capture.original[..byte].char_indices().next_back().map(|(start, _)| start..byte)
        } else {
            capture.original[byte..].chars().next().map(|character| byte..byte + character.len_utf8())
        };
        let Some(bytes) = bytes else { return Ok(false) };
        let _source = self.hold_text_box_edit_source(capture.version)?;
        let caret = bytes.start;
        let changed = self.replace_selected_text_box_text(capture, bytes, "")?;
        if changed {
            self.remember_draft_text_box(owner, (caret, caret));
        }
        Ok(changed)
    }

    fn hold_text_box_edit_source(&self, version: DocumentVersion) -> Result<Option<std::fs::File>, DocumentError> {
        self.file.as_ref().map(|_| self.editor.hold_verified_source(version)).transpose()
            .map_err(|_| DocumentError::StaleVersion)
    }

    fn selected_text_box_caret_for_edit(
        &self, owner: BodyObjectAddress, acp: u32,
    ) -> Result<(SelectedCaptionEdit, usize), DocumentError> {
        let capture = self.selected_text_box_for_edit()?;
        if capture.owner != owner || capture.paragraph != 0 {
            return Err(DocumentError::StaleVersion);
        }
        let byte = text_box_caret_byte(&capture.original, acp).ok_or(DocumentError::InvalidRange)?;
        Ok((capture, byte))
    }

    fn replace_selected_text_box_text(
        &mut self, capture: SelectedCaptionEdit, bytes: Range<usize>, replacement: &str,
    ) -> Result<bool, DocumentError> {
        let version = self.editor.replace_body_object_text(ReplaceBodyObjectText {
            version: capture.version, owner: capture.owner, story: BodyObjectStory::TextBox,
            paragraph: capture.paragraph, bytes, replacement,
        })?;
        self.refresh_story_page(version);
        self.text_box_focus = self.page().filter(|page| page.text_boxes.iter().any(|item| item.owner == capture.owner)
            || page.rotated_text_boxes.iter().any(|item| item.owner == capture.owner))
            .map(|page| (version, page.index, capture.owner));
        Ok(version != capture.version)
    }

    pub(crate) fn selected_caption_for_edit(&self) -> Result<SelectedCaptionEdit, DocumentError> {
        let owner = self.selected_caption_owner().ok_or(DocumentError::Unsupported)?;
        let story = BodyObjectStory::Caption;
        if !self.editor.body_object_owners(self.version, owner.anchor, story)?.contains(&owner) {
            return Err(DocumentError::Unsupported);
        }
        let mut paragraph = 0;
        let mut original = self.editor.body_object_text(self.version, owner, story, paragraph)?;
        loop {
            match self.editor.body_object_text(self.version, owner, story, paragraph + 1) {
                Ok(next) => {
                    paragraph += 1;
                    original = next;
                }
                Err(DocumentError::InvalidRange) => break,
                Err(error) => return Err(error),
            }
        }
        Ok(SelectedCaptionEdit { version: self.version, owner, paragraph, original: original.to_owned() })
    }

    pub(crate) fn first_table_caption_for_edit(&self) -> Result<SelectedCaptionEdit, DocumentError> {
        let last = self.selected_caption_for_edit()?;
        if self.picture_focus.is_some() || self.selected_direct_table() != Some(last.owner) || last.paragraph != 1 {
            return Err(DocumentError::Unsupported);
        }
        let original = self.editor.body_object_text(self.version, last.owner, BodyObjectStory::Caption, 0)?;
        if original.is_empty() {
            return Err(DocumentError::Unsupported);
        }
        Ok(SelectedCaptionEdit { paragraph: 0, original: original.to_owned(), ..last })
    }

    pub(crate) fn apply_first_table_caption_character(
        &mut self, capture: SelectedCaptionEdit, edited: &str,
    ) -> Result<bool, DocumentError> {
        if self.first_table_caption_for_edit().ok().as_ref() != Some(&capture) {
            return Err(DocumentError::StaleVersion);
        }
        let digit_tail = edited.strip_prefix(&capture.original)
            .is_some_and(|tail| matches!(tail.as_bytes(), [digit] if digit.is_ascii_digit()));
        if capture.original != edited && !digit_tail {
            let (range, replacement) = story_difference(&capture.original, edited);
            let mut previous = capture.original[range].chars();
            let mut next = replacement.chars();
            let (Some(previous_character), Some(next_character)) = (previous.next(), next.next()) else {
                return Err(DocumentError::InvalidRange);
            };
            if previous.next().is_some() || next.next().is_some()
                || previous_character.len_utf16() != next_character.len_utf16() || next_character.is_control()
            {
                return Err(DocumentError::InvalidRange);
            }
        }
        self.apply_selected_caption_text(capture, edited)
    }

    pub(crate) fn apply_selected_caption_text(
        &mut self, capture: SelectedCaptionEdit, edited: &str,
    ) -> Result<bool, DocumentError> {
        let SelectedCaptionEdit { version, owner, paragraph, original } = capture;
        let story = BodyObjectStory::Caption;
        if self.version != version || self.selected_caption_owner() != Some(owner)
            || self.editor.body_object_text(version, owner, story, paragraph)? != original
        {
            return Err(DocumentError::StaleVersion);
        }
        if edited == original {
            return Ok(false);
        }
        let (bytes, replacement) = story_difference(&original, edited);
        let updated = self.editor.replace_body_object_text(ReplaceBodyObjectText {
            version, owner, story, paragraph, bytes, replacement,
        })?;
        self.refresh_story_page(updated);
        if let Some((_, page, owner)) = self.picture_focus {
            self.picture_focus = Some((updated, page, owner));
        }
        Ok(updated != version)
    }

    pub(crate) fn picture_resize_for_edit(&self) -> Result<PictureResize, DocumentError> {
        let owner = self.picture_focus.and_then(|_| self.selected_caption_owner())
            .ok_or(DocumentError::Unsupported)?;
        self.picture_resize_for_owner(owner)
    }

    pub(crate) fn picture_resize_for_owner(&self, owner: BodyObjectAddress) -> Result<PictureResize, DocumentError> {
        let size = self.editor.inline_png_size(self.version, owner)?;
        Ok(PictureResize { version: self.version, owner, size })
    }

    pub(crate) fn preview_png_resize_macro(
        &self, capture: PictureResize,
        size: Result<(PageLength, PageLength), &DocumentMacro>,
    ) -> Result<jueony_editor_native::macro_replay::InlinePngResizeProposal, ReplayError> {
        if self.picture_resize_for_edit().ok() != Some(capture) {
            return Err(ReplayError::ChangedInlinePng);
        }
        match size {
            Ok(size) => jueony_editor_native::macro_replay::InlinePngResizeProposal::preview(
                &self.editor, capture.version, capture.owner, size,
            ),
            Err(recording) => recording.preview_recorded_inline_png_resize(&self.editor, capture.version, capture.owner),
        }
    }

    pub(crate) fn apply_png_resize_macro(
        &mut self, capture: PictureResize,
        approved: jueony_editor_native::macro_replay::ApprovedInlinePngResize,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), jueony_editor_native::macro_store::MacroStoreError>>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, ReplayError> {
        if self.picture_resize_for_edit().ok() != Some(capture) {
            return Err(ReplayError::ChangedInlinePng);
        }
        let updated = if let Some(publish) = publish {
            match approved.record(&mut self.editor, capture.version, publish)? {
                Ok(updated) => updated,
                Err(error) => return Ok(Err(error)),
            }
        } else {
            approved.apply(&mut self.editor, capture.version)?
        };
        self.refresh_picture_resize(updated);
        Ok(Ok(()))
    }

    pub(crate) fn picture_selection_bounds(&self) -> Option<jueony_editor_native::PageRect> {
        let (version, page, owner) = self.picture_focus?;
        let displayed = self.page()?;
        if version != self.version || page != displayed.index {
            return None;
        }
        displayed.pictures.iter().find(|picture| picture.owner == Some(owner) && picture.inline)
            .map(|picture| picture.bounds)
    }

    pub(crate) fn capture_picture_view(&self, fingerprint: CellDocumentFingerprint) -> Option<StoredPictureSelection> {
        self.picture_selection_bounds()?;
        let (_, _, owner) = self.picture_focus?;
        if !self.has_painted_inline_pictures(&[owner]) { return None; }
        let address = BodyPictureAddress {
            section: owner.anchor.section.try_into().ok()?,
            paragraph: owner.anchor.index.try_into().ok()?,
            control: owner.control.try_into().ok()?,
        };
        StoredPictureSelection::capture(fingerprint, &self.editor, self.version, address).ok()
    }

    pub(crate) fn has_unpainted_inline_picture_selection(&self) -> bool {
        self.picture_selection_bounds().is_some()
            && self.picture_focus.is_some_and(|(_, _, owner)| !self.has_painted_inline_pictures(&[owner]))
    }

    pub(crate) fn restore_picture_view(&mut self, fingerprint: CellDocumentFingerprint, saved: StoredPictureSelection) {
        let Ok(address) = saved.restore(fingerprint, &self.editor, self.version) else { return };
        let owner = BodyObjectAddress {
            anchor: Paragraph { section: address.section as usize, index: address.paragraph as usize },
            control: address.control as usize,
        };
        let matches = |page: &DocumentPage| page.pictures.iter().any(|picture| picture.owner == Some(owner) && picture.inline);
        if !self.page().is_some_and(matches) {
            let Ok(count) = self.page_count() else { return };
            let Some(page) = (0..count).find_map(|index| document_page(&self.editor, self.version, index).ok().filter(matches))
                else { return };
            self.page = Some(page);
        }
        if let Some(page) = self.page() {
            self.picture_focus = Some((self.version, page.index, owner));
        }
    }

    pub(crate) fn picture_placement_for_edit(&self) -> Option<PicturePlacement> {
        let (_, _, owner) = self.picture_focus?;
        if self.selected_caption_owner() != Some(owner) { return None; }
        self.picture_placement_for_owner(owner)
    }

    pub(crate) fn picture_placement_for_owner(&self, owner: BodyObjectAddress) -> Option<PicturePlacement> {
        let mut pictures = self.page()?.pictures.iter().filter(|picture| picture.owner == Some(owner));
        if pictures.next()?.inline || pictures.next().is_some() { return None; }
        Some(PicturePlacement { version: self.version, owner })
    }

    pub(crate) fn apply_inline_placement(&mut self, capture: PicturePlacement) -> Result<bool, DocumentError> {
        if self.picture_placement_for_edit() != Some(capture) {
            return Err(DocumentError::StaleVersion);
        }
        self.apply_context_picture_placement(capture)
    }

    pub(crate) fn apply_context_picture_placement(&mut self, capture: PicturePlacement) -> Result<bool, DocumentError> {
        if self.picture_placement_for_owner(capture.owner) != Some(capture) {
            return Err(DocumentError::StaleVersion);
        }
        // The confirmation dialog can outlive the file bound to this preview.
        let _source = self.file.as_ref().map(|_| self.editor.hold_verified_source(capture.version))
            .transpose().map_err(|_| DocumentError::StaleVersion)?;
        let version = self.editor.make_body_png_inline(capture.version, capture.owner)?;
        if version == capture.version {
            return Ok(false);
        }
        self.refresh_inline_placement(version, capture.owner);
        Ok(true)
    }

    pub(crate) fn preview_png_placement_macro(
        &self, capture: PicturePlacement, saved: Option<&DocumentMacro>,
    ) -> Result<jueony_editor_native::macro_replay::PngPlacementProposal, ReplayError> {
        if self.picture_placement_for_edit() != Some(capture) { return Err(ReplayError::ChangedInlinePng); }
        let format = self.preferred_format();
        if let Some(saved) = saved {
            return saved.preview_recorded_png_placement(&self.editor, capture.version, capture.owner, format);
        }
        jueony_editor_native::macro_replay::PngPlacementProposal::preview(&self.editor, capture.version, capture.owner, format)
    }

    pub(crate) fn apply_png_placement_macro(
        &mut self, capture: PicturePlacement, approved: jueony_editor_native::macro_replay::ApprovedPngPlacement,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), jueony_editor_native::macro_store::MacroStoreError>>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, ReplayError> {
        if self.picture_placement_for_edit() != Some(capture) { return Err(ReplayError::ChangedInlinePng); }
        let format = self.preferred_format();
        let version = match approved.apply(&mut self.editor, capture.version, capture.owner, format, publish)? {
            Ok(version) => version,
            Err(error) => return Ok(Err(error)),
        };
        self.refresh_inline_placement(version, capture.owner);
        Ok(Ok(()))
    }

    fn refresh_inline_placement(&mut self, version: DocumentVersion, owner: BodyObjectAddress) {
        self.refresh_story_page(version);
        self.picture_focus = self.page().filter(|page| page.pictures.iter().any(|picture| {
            picture.owner == Some(owner) && picture.inline
        })).map(|page| (version, page.index, owner));
    }

    pub(crate) fn apply_picture_resize(
        &mut self, capture: PictureResize, size: (PageLength, PageLength),
    ) -> Result<bool, DocumentError> {
        if self.picture_resize_for_edit().ok() != Some(capture) {
            return Err(DocumentError::StaleVersion);
        }
        self.commit_picture_resize(capture, size)
    }

    pub(crate) fn apply_context_picture_resize(
        &mut self, capture: PictureResize, size: (PageLength, PageLength),
    ) -> Result<bool, DocumentError> {
        if self.picture_resize_for_owner(capture.owner).ok() != Some(capture) {
            return Err(DocumentError::StaleVersion);
        }
        self.commit_picture_resize(capture, size)
    }

    fn commit_picture_resize(
        &mut self, capture: PictureResize, size: (PageLength, PageLength),
    ) -> Result<bool, DocumentError> {
        // The size dialog pumps messages. Hold the verified file through the edit,
        // so a replacement at the same path cannot authorize a stale picture.
        let _source = self.file.as_ref().map(|_| self.editor.hold_verified_source(capture.version))
            .transpose().map_err(|_| DocumentError::StaleVersion)?;
        let updated = self.editor.resize_inline_png(capture.version, capture.owner, size)?;
        if updated == capture.version {
            return Ok(false);
        }
        self.refresh_picture_resize(updated);
        Ok(true)
    }

    fn refresh_picture_resize(&mut self, updated: DocumentVersion) {
        self.refresh_story_page(updated);
        if let Some((_, page, owner)) = self.picture_focus {
            self.picture_focus = Some((updated, page, owner));
        }

    }

    pub(crate) fn story_view_owner(&self) -> Arc<()> {
        self.formatting_owner.clone()
    }

    pub(crate) fn capture_body_note_view(
        &self, fingerprint: jueony_editor_native::view_preferences::CellDocumentFingerprint,
        version: DocumentVersion, address: jueony_editor_native::note_editing::BodyNoteAddress,
        range: (usize, usize),
    ) -> Option<jueony_editor_native::view_preferences::footnote_view::BodyNoteView> {
        self.body_insertion().ok()?;
        let (current, current_address, _) = self.body_note_for_edit(address.kind).ok()??;
        if current != version || current_address != address {
            return None;
        }
        jueony_editor_native::view_preferences::footnote_view::BodyNoteView::capture_note(
            fingerprint, &self.editor, version, address, range,
        )
    }

    pub(crate) fn restore_body_note_view(
        &self, stored: jueony_editor_native::view_preferences::footnote_view::BodyNoteView,
        fingerprint: jueony_editor_native::view_preferences::CellDocumentFingerprint,
        version: DocumentVersion, address: jueony_editor_native::note_editing::BodyNoteAddress,
    ) -> Option<(usize, usize)> {
        if address.kind == jueony_editor_native::note_editing::BodyNoteKind::Endnote {
            stored.restore_note_on_page(fingerprint, &self.editor, version, address, self.page()?.index)
        } else {
            stored.restore_note(fingerprint, &self.editor, version, address)
        }
    }

    pub(crate) fn paragraph_footnote_view<const PARAGRAPHS: u8>(
        &self, version: DocumentVersion, address: jueony_editor_native::note_editing::BodyNoteAddress,
    ) -> Result<Option<String>, DocumentError> {
        let page = self.page().ok_or(DocumentError::InvalidRange)?.index;
        match PARAGRAPHS {
            2 => self.editor.two_paragraph_footnote_view(version, page, address),
            3 => self.editor.three_paragraph_footnote_view(version, page, address).map(Some),
            4 => self.editor.four_paragraph_footnote_view(version, page, address).map(Some),
            0 => self.editor.extended_root_footnote_view(version, page, address).map(Some),
            _ => Err(DocumentError::Unsupported),
        }
    }

    /// Story evidence of a root footnote or header/footer, for the text a saved
    /// selection addresses. Regenerated paragraph identities are not part of it.
    pub(crate) fn story_evidence(
        &self, version: DocumentVersion, owner: jueony_editor_native::story_evidence::StoryOwner, text: &str,
    ) -> Option<jueony_editor_native::story_evidence::StoryEvidenceFingerprint> {
        use jueony_editor_native::story_evidence::StoryOwner;
        let evidence = match owner {
            StoryOwner::HeaderFooter(address) => self.editor.header_footer_story_evidence(version, address),
            StoryOwner::RootFootnote(address) => self.editor.root_footnote_story_evidence(version, address),
        }?;
        evidence.fingerprint(text)
    }

    pub(crate) fn read_only_footnote_dialog_text(
        &self, version: DocumentVersion, address: jueony_editor_native::note_editing::BodyNoteAddress,
    ) -> Option<ReadOnlyFootnoteDialog> {
        if address.kind != jueony_editor_native::note_editing::BodyNoteKind::Footnote {
            return None;
        }
        match self.paragraph_footnote_view::<2>(version, address) {
            Ok(Some(text)) => Some(ReadOnlyFootnoteDialog::Two(text)),
            Err(DocumentError::Unsupported) => match self.paragraph_footnote_view::<3>(version, address) {
                Ok(Some(text)) => Some(ReadOnlyFootnoteDialog::Three(text)),
                Err(DocumentError::Unsupported) => match self.paragraph_footnote_view::<4>(version, address) {
                    Ok(Some(text)) => Some(ReadOnlyFootnoteDialog::Four(text)),
                    Err(DocumentError::Unsupported) => self.paragraph_footnote_view::<0>(version, address)
                        .ok().flatten().map(ReadOnlyFootnoteDialog::Extended),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }

    pub(crate) fn body_note_for_edit(
        &self, kind: jueony_editor_native::note_editing::BodyNoteKind,
    ) -> Result<Option<(DocumentVersion, jueony_editor_native::note_editing::BodyNoteAddress, String)>, DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.selection.anchor().is_some() {
            return Ok(None);
        }
        let Some(address) = self.body_note_at(self.caret, kind)? else { return Ok(None) };
        // Page browsing leaves the body caret in place. A note editor may only
        // target a marker on the displayed body page.
        let marker_page = self.editor.caret_rect(self.version, self.caret)?.page_index;
        if self.page().map(|page| page.index) != Some(marker_page) {
            return Ok(None);
        }
        let text = self.editor.body_note_text(self.version, address)?.to_owned();
        Ok(Some((self.version, address, text)))
    }

    fn body_note_at(
        &self, position: TextPosition, kind: jueony_editor_native::note_editing::BodyNoteKind,
    ) -> Result<Option<jueony_editor_native::note_editing::BodyNoteAddress>, DocumentError> {
        let mut target = None;
        for address in self.editor.body_notes(self.version, position.paragraph)? {
            if address.kind == kind && address.paragraph == 0
                && self.editor.body_note_return_position(self.version, address)? == position
            {
                if target.replace(address).is_some() {
                    return Err(DocumentError::Unsupported);
                }
            }
        }
        Ok(target)
    }

    pub(crate) fn apply_body_note_text(
        &mut self, version: DocumentVersion, address: jueony_editor_native::note_editing::BodyNoteAddress,
        original: &str, edited: &str,
    ) -> Result<bool, DocumentError> {
        let target = self.body_note_for_edit(address.kind)?;
        if !target.is_some_and(|(current, owner, text)| current == version && owner == address && text == original) {
            return Err(DocumentError::InvalidRange);
        }
        if original == edited {
            return Ok(false);
        }
        // 글자 바꾸기 in the box changes characters one for one; each keeps its own shape then.
        if one_for_one(original, edited) {
            if let Ok(updated) = self.editor.replace_body_note_characters(version, address, edited) {
                let return_to = self.editor.body_note_return_position(updated, address)?;
                self.apply_edit(Ok(EditReceipt { version: updated, caret: return_to }));
                return Ok(updated != version);
            }
        }
        let (bytes, replacement) = story_difference(original, edited);
        let receipt = self.editor.replace_body_note_text(jueony_editor_native::note_editing::ReplaceBodyNoteText {
            version, address, bytes, replacement,
        })?;
        self.apply_edit(Ok(EditReceipt { version: receipt.version, caret: receipt.return_to }));
        Ok(true)
    }

    pub(crate) fn body_bookmark_at_caret(
        &self,
    ) -> Result<Option<(DocumentVersion, jueony_editor_native::bookmark_editing::BodyBookmark)>, DocumentError> {
        if self.cell_focus.is_some() || self.selection.anchor().is_some() {
            return Ok(None);
        }
        let mut matches = self.editor.body_bookmarks(self.version)?.into_iter()
            .filter(|bookmark| bookmark.position == self.caret);
        let target = matches.next();
        if matches.next().is_some() {
            return Err(DocumentError::Unsupported);
        }
        Ok(target.map(|bookmark| (self.version, bookmark)))
    }

    pub(crate) fn rename_body_bookmark(
        &mut self, owner: (Arc<()>, DocumentVersion), bookmark: jueony_editor_native::bookmark_editing::BodyBookmark, name: &str,
    ) -> Result<bool, DocumentError> {
        self.verify_bookmark_owner(&owner)?;
        let version = owner.1;
        if self.body_bookmark_at_caret()? != Some((version, bookmark.clone())) {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.rename_body_bookmark(version, bookmark.address, name)?;
        if updated == version {
            return Ok(false);
        }
        self.refresh_story_page(updated);
        Ok(true)
    }

    pub(crate) fn delete_body_bookmark(
        &mut self, owner: (Arc<()>, DocumentVersion), bookmark: jueony_editor_native::bookmark_editing::BodyBookmark,
    ) -> Result<(), DocumentError> {
        self.verify_bookmark_owner(&owner)?;
        let version = owner.1;
        if self.body_bookmark_at_caret()?.as_ref() != Some(&(version, bookmark.clone())) {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.delete_body_bookmark(version, bookmark.address)?;
        self.refresh_story_page(updated);
        Ok(())
    }

    pub(crate) fn add_note(&mut self, kind: jueony_editor_native::note_editing::BodyNoteKind) -> Result<(), DocumentError> {
        // A cell of a table inside a table cell takes one at its caret too (Hangul 2024, 12-18).
        if let Some(result) = self.add_nested_cell_note(kind) {
            return result;
        }
        // A table cell, a merged one included, takes a footnote at its caret (Hangul 2024, 12-17).
        if let Some(result) = self.add_cell_note(kind) {
            return result;
        }
        let (version, at) = self.body_insertion()?;
        let receipt = self.editor.add_body_note(version, at, kind)?;
        self.apply_edit(Ok(EditReceipt { version: receipt.version, caret: at }));
        Ok(())
    }

    pub(crate) fn add_body_bookmark(
        &mut self, owner: (Arc<()>, DocumentVersion), at: TextPosition, name: &str,
    ) -> Result<(), DocumentError> {
        self.verify_bookmark_owner(&owner)?;
        if self.body_insertion()? != (owner.1, at) {
            return Err(DocumentError::StaleVersion);
        }
        let receipt = self.editor.add_body_bookmark(owner.1, at, name)?;
        self.refresh_story_page(receipt.version);
        Ok(())
    }

    pub(crate) fn input_field_at_caret(
        &self,
    ) -> Result<Option<(DocumentVersion, jueony_editor_native::field_editing::BodyField)>, DocumentError> {
        let (version, position) = self.body_insertion()?;
        let mut fields = self.editor.body_fields(version)?.into_iter().filter(|field| {
            field.range.paragraph == position.paragraph
                && field.range.bytes.start <= position.byte && position.byte <= field.range.bytes.end
        });
        let target = fields.next();
        if fields.next().is_some() {
            return Err(DocumentError::Unsupported);
        }
        Ok(target.map(|field| (version, field)))
    }

    pub(crate) fn capture_input_field_view(
        &self, fingerprint: jueony_editor_native::view_preferences::CellDocumentFingerprint,
        version: DocumentVersion, field: &jueony_editor_native::field_editing::BodyField, range: (usize, usize),
    ) -> Option<jueony_editor_native::view_preferences::input_field_view::InputFieldView> {
        let (current, target) = self.input_field_at_caret().ok()??;
        if current != version || &target != field {
            return None;
        }
        jueony_editor_native::view_preferences::input_field_view::InputFieldView::capture(
            fingerprint, &self.editor, version, field, range,
        )
    }

    pub(crate) fn restore_input_field_view(
        &self, stored: jueony_editor_native::view_preferences::input_field_view::InputFieldView,
        fingerprint: jueony_editor_native::view_preferences::CellDocumentFingerprint,
        generation: jueony_editor_native::view_preferences::ViewSourceGeneration,
        version: DocumentVersion, field: &jueony_editor_native::field_editing::BodyField,
    ) -> Option<(usize, usize)> {
        stored.restore_bound(fingerprint, generation, &self.editor, version, field)
    }

    pub(crate) fn replace_input_field_value(
        &mut self, version: DocumentVersion, field: jueony_editor_native::field_editing::BodyField, value: &str,
    ) -> Result<bool, DocumentError> {
        if !self.input_field_at_caret()?.is_some_and(|(current, target)| current == version && target == field) {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.replace_body_field_value(version, field.address, value)?;
        if updated == version {
            return Ok(false);
        }
        let caret = TextPosition { paragraph: field.range.paragraph, byte: field.range.bytes.start };
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(true)
    }

    #[cfg(test)]
    pub(crate) fn body_memo_at_caret(
        &self,
    ) -> Result<Option<(DocumentVersion, jueony_editor_native::memo_editing::BodyMemo)>, DocumentError> {
        let (version, caret) = self.body_insertion()?;
        let mut matches = self.editor.body_memos(version)?.into_iter().filter(|memo| memo.position == caret);
        let target = matches.next();
        if matches.next().is_some() {
            return Err(DocumentError::Unsupported);
        }
        Ok(target.map(|memo| (version, memo)))
    }

    fn refresh_story_page(&mut self, updated: DocumentVersion) {
        let index = self.page().map_or(0, |page| page.index);
        self.version = updated;
        self.page = document_page(&self.editor, updated, index).or_else(|_| first_page(&self.editor, updated)).ok();
        self.notice = self.page.is_none().then(|| "쪽 표시를 갱신하지 못했습니다.".to_owned());
    }

    pub(crate) fn insert_section_break(&mut self) -> bool {
        let Ok((version, at)) = self.body_insertion() else {
            self.show_notice("본문 문단 안에 캐럿을 놓고 구역을 나누세요.");
            return false;
        };
        match self.editor.insert_section_break(version, at) {
            Ok(receipt) => {
                self.apply_edit(Ok(receipt));
                true
            }
            Err(_) => {
                self.show_notice("현재 위치에서 구역을 나눌 수 없습니다.");
                false
            }
        }
    }

    pub(crate) fn check_agent_page_hide(&self, tab: Option<u64>, target: &crate::agent_review::PageHideTarget)
        -> Result<(), crate::agent_review::AgentEditError>
    {
        use crate::agent_review::AgentEditError;
        if tab != target.tab || !Arc::ptr_eq(&self.story_view_owner(), &target.owner) {
            return Err(AgentEditError::ChangedContext);
        }
        let (version, current) = self.capture_page_hide().map_err(|_| AgentEditError::ChangedContext)?;
        if version != target.version || current.page() != target.plan.page() || current.flags() != target.plan.flags() {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(())
    }

    pub(crate) fn apply_agent_page_hide(&mut self, tab: Option<u64>, target: crate::agent_review::PageHideTarget)
        -> Result<bool, crate::agent_review::AgentEditError>
    {
        use crate::agent_review::AgentEditError;
        self.check_agent_page_hide(tab, &target)?;
        target.preflight(&self.editor)?;
        self.apply_page_hide(target.version, target.plan, target.flags).map_err(|_| AgentEditError::ChangedContext)
    }
    pub(crate) fn capture_page_hide(&self) -> Result<(DocumentVersion, jueony_editor_native::PageHidePreview), DocumentError> {
        let (version, at) = self.unselected_body_page_insertion()?;
        let page = self.page().ok_or(DocumentError::InvalidRange)?.index;
        let plan = self.editor.preview_page_hide(version, page)?;
        if at.paragraph != plan.paragraph() {
            return Err(DocumentError::InvalidRange);
        }
        Ok((version, plan))
    }

    pub(crate) fn apply_page_hide(&mut self, version: DocumentVersion, plan: jueony_editor_native::PageHidePreview,
        flags: jueony_editor_native::PageHideFlags) -> Result<bool, DocumentError> {
        let (current, at) = self.unselected_body_page_insertion()?;
        if version != current || at.paragraph != plan.paragraph() || self.page().map(|page| page.index) != Some(plan.page()) {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.set_page_hide_flags(version, plan.page(), plan, flags)?;
        if updated == version { return Ok(false); }
        self.refresh_formatted_body(updated);
        Ok(true)
    }


    pub(crate) fn capture_body_page_removal(
        &self,
    ) -> Result<((DocumentVersion, TextPosition), jueony_editor_native::BodyPageRemovalPreview), DocumentError> {
        let target = self.body_insertion()?;
        let page = self.page().ok_or(DocumentError::InvalidRange)?.index;
        let plan = self.editor.preview_body_page_removal(target.0, page)?;
        if plan.paragraph() != target.1.paragraph || self.editor.caret_rect(target.0, target.1)?.page_index != page
            || plan.text().encode_utf16().count() > 512
        {
            return Err(DocumentError::Unsupported);
        }
        Ok((target, plan))
    }

    fn unselected_body_page_insertion(&self) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        if self.block_selection_active() || self.has_picture_focus() || self.has_rectangle_focus()
            || self.equation_focus.is_some() || self.text_box_focus.is_some() || self.merged_cell.is_some()
        {
            return Err(DocumentError::InvalidRange);
        }
        self.body_insertion()
    }

    pub(crate) fn calendar_stamp_target(&self) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        if self.pending_high_surrogate.is_some() {
            return Err(DocumentError::InvalidRange);
        }
        self.unselected_body_page_insertion()
    }

    pub(crate) fn insert_calendar_stamp(
        &mut self, target: (DocumentVersion, TextPosition), text: &str,
    ) -> Result<(), DocumentError> {
        if self.calendar_stamp_target()? != target {
            return Err(DocumentError::StaleVersion);
        }
        let (version, at) = target;
        let receipt = self.editor.paste_body(version, at, at, text)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    fn body_page_text_insertion(&self) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        let (version, at) = self.unselected_body_page_insertion()?;
        if self.page().map(|current| current.index) != Some(self.editor.caret_rect(version, at)?.page_index) {
            return Err(DocumentError::InvalidRange);
        }
        Ok((version, at))
    }

    pub(crate) fn capture_inline_png_copy(&self) -> Result<(DocumentVersion, u32, BodyObjectAddress), DocumentError> {
        let (version, page, owner) = self.picture_focus.ok_or(DocumentError::InvalidRange)?;
        let displayed = self.page().filter(|shown| shown.index == page && version == self.version)
            .ok_or(DocumentError::StaleVersion)?;
        if displayed.pictures.len() != 1 || displayed.pictures[0].owner != Some(owner)
            || !displayed.tables.is_empty() || !displayed.text_boxes.is_empty() || !displayed.equations.is_empty()
            || displayed.basic_rectangle.is_some() || displayed.basic_rectangle_pair.is_some() || displayed.basic_rectangle_triple.is_some()
            || !displayed.basic_rectangle_set.is_empty()
        {
            return Err(DocumentError::Unsupported);
        }
        self.editor.inline_png_for_cut(version, owner)?;
        self.editor.inline_png_size(version, owner)?;
        Ok((version, page, owner))
    }

    pub(crate) fn capture_png_body_page(&self) -> Result<(DocumentVersion, u32, BodyObjectAddress), DocumentError> {
        let (version, page, owner) = self.capture_inline_png_copy()?;
        match self.editor.check_png_body_page_source(version, page, owner) {
            Ok(()) => {}
            Err(DocumentError::Unsupported) => self.editor.check_rowless_png_page_transfer_source(version, page, owner)?,
            Err(error) => return Err(error),
        }
        Ok((version, page, owner))
    }

    pub(crate) fn review_png_body_page_append(
        &self, version: DocumentVersion, page: u32, owner: BodyObjectAddress,
    ) -> Result<jueony_editor_native::PngBodyPageAppendPreview, DocumentError> {
        let at = self.inline_png_copy_destination(version, owner)?;
        self.editor.preview_png_body_page_append(version, page, owner, at)
    }

    pub(crate) fn apply_png_body_page_append(
        &mut self, approval: jueony_editor_native::PngBodyPageAppendPreview,
    ) -> Result<(), DocumentError> {
        if approval.destination() != self.body_page_text_insertion()? {
            return Err(DocumentError::StaleVersion);
        }
        let receipt = self.editor.append_png_body_page(approval)?;
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    pub(crate) fn review_parked_body_page_paper_paste(
        &self, origin: &Preview, source: DocumentVersion, page: u32,
    ) -> Result<((DocumentVersion, TextPosition), jueony_editor_native::BodyPagePaperPastePreview), DocumentError> {
        if !origin.is_current_version(source) {
            return Err(DocumentError::StaleVersion);
        }
        let target = self.body_page_text_insertion()?;
        let target_page = self.page().ok_or(DocumentError::InvalidRange)?.index;
        let approval = self.editor.preview_body_page_paper_paste_from(
            &origin.editor, source, page, target.0, target_page,
        )?;
        Ok((target, approval))
    }

    pub(crate) fn apply_parked_body_page_paper_paste(
        &mut self, origin: &Preview, source: DocumentVersion, target: (DocumentVersion, TextPosition),
        approval: jueony_editor_native::BodyPagePaperPastePreview,
    ) -> Result<(), DocumentError> {
        if !origin.is_current_version(source)
            || self.body_page_text_insertion()? != target
            || self.page().map(|page| page.index) != Some(approval.target().1)
        {
            return Err(DocumentError::StaleVersion);
        }
        let receipt = self.editor.apply_body_page_paper_paste_from(&origin.editor, approval)?;
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    pub(crate) fn review_parked_png_page(
        &self, origin: &Preview, version: DocumentVersion, page: u32, owner: BodyObjectAddress,
    ) -> Result<((DocumentVersion, TextPosition), jueony_editor_native::PngBodyPageTransferPreview), DocumentError> {
        origin.verify_parked_page_source(version)?;
        let target = self.body_page_text_insertion()?;
        let approval = self.editor.preview_png_body_page_transfer_from(
            &origin.editor, version, page, owner, target.0, target.1,
        )?;
        Ok((target, approval))
    }

    pub(crate) fn apply_parked_png_page(
        &mut self, origin: &Preview, version: DocumentVersion,
        target: (DocumentVersion, TextPosition), approval: jueony_editor_native::PngBodyPageTransferPreview,
    ) -> Result<(), DocumentError> {
        origin.verify_parked_page_source(version)?;
        if self.body_page_text_insertion()? != target {
            return Err(DocumentError::StaleVersion);
        }
        let receipt = self.editor.append_png_body_page_transfer_from(&origin.editor, approval)?;
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    pub(crate) fn inline_png_copy_destination(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<TextPosition, DocumentError> {
        let (current, at) = self.body_page_text_insertion()?;
        if current != version { return Err(DocumentError::StaleVersion); }
        if at.paragraph == owner.anchor { return Err(DocumentError::InvalidRange); }
        Ok(at)
    }

    pub(crate) fn apply_inline_png_copy(
        &mut self, version: DocumentVersion, page: u32, owner: BodyObjectAddress, at: TextPosition,
    ) -> Result<(), DocumentError> {
        if self.inline_png_copy_destination(version, owner)? != at {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.duplicate_inline_png(version, page, owner, at)?;
        self.apply_edit(Ok(EditReceipt { version, caret: at }));
        Ok(())
    }

    pub(crate) fn capture_body_page_text_source(&self) -> Result<(DocumentVersion, u32, usize), DocumentError> {
        self.body_page_text_insertion()?;
        let ((version, _), plan) = self.capture_body_page_removal()?;
        Ok((version, plan.page(), plan.text().len()))
    }

    pub(crate) fn capture_body_page_paper_source(&self) -> Result<(DocumentVersion, u32, usize), DocumentError> {
        let (version, at) = self.body_page_text_insertion()?;
        let page = self.page().ok_or(DocumentError::InvalidRange)?.index;
        let paragraph = self.editor.body_page_paper_source(version, page)?;
        let text = self.editor.paragraph(version, paragraph)?;
        if at.paragraph != paragraph || text.encode_utf16().count() > 512 {
            return Err(DocumentError::Unsupported);
        }
        Ok((version, page, text.len()))
    }

    pub(crate) fn review_parked_body_page_weight(
        &self, origin: &Self, source: DocumentVersion, page: u32, len: usize,
    ) -> Result<((DocumentVersion, TextPosition), jueony_editor_native::BodyPageWeightCopyPreview), DocumentError> {
        origin.verify_parked_page_source(source)?;
        let target = self.body_page_text_insertion()?;
        let approval = self.editor.preview_body_page_weight_copy_from(
            &origin.editor, source, page, 0..len, target.0, target.1,
        )?;
        Ok((target, approval))
    }

    pub(crate) fn apply_parked_body_page_weight(
        &mut self, origin: &Self, source: DocumentVersion, target: (DocumentVersion, TextPosition),
        approval: jueony_editor_native::BodyPageWeightCopyPreview,
    ) -> Result<(), DocumentError> {
        origin.verify_parked_page_source(source)?;
        if self.body_page_text_insertion()? != target {
            return Err(DocumentError::StaleVersion);
        }
        let receipt = self.editor.paste_body_page_weight_from(&origin.editor, approval)?;
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    fn verify_parked_page_source(&self, version: DocumentVersion) -> Result<(), DocumentError> {
        if !self.is_current_version(version) {
            return Err(DocumentError::StaleVersion);
        }
        crate::agent_review::verify_bound_source(&self.editor, version)
            .map_err(|_| DocumentError::StaleVersion)
    }

    pub(crate) fn review_body_page_text_paste(
        &self, source: DocumentVersion, page: u32,
    ) -> Result<jueony_editor_native::BodyPageTextCopyPreview, DocumentError> {
        let (destination, at) = self.body_page_text_insertion()?;
        if source != destination {
            return Err(DocumentError::StaleVersion);
        }
        self.editor.preview_body_page_text_copy(source, page, destination, at)
    }

    pub(crate) fn paste_reviewed_body_page_text(
        &mut self, approval: jueony_editor_native::BodyPageTextCopyPreview,
    ) -> Result<(), DocumentError> {
        if approval.destination() != self.body_page_text_insertion()? {
            return Err(DocumentError::StaleVersion);
        }
        let receipt = self.editor.paste_body_page_text(approval)?;
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    pub(crate) fn review_body_page_weight_paste(
        &self, source: DocumentVersion, page: u32, len: usize,
    ) -> Result<((DocumentVersion, TextPosition), jueony_editor_native::BodyPageWeightCopyPreview), DocumentError> {
        let target = self.body_page_text_insertion()?;
        if source != target.0 {
            return Err(DocumentError::StaleVersion);
        }
        let approval = self.editor.preview_body_page_weight_copy(source, page, 0..len, target.1)?;
        Ok((target, approval))
    }

    pub(crate) fn paste_reviewed_body_page_weight(
        &mut self, target: (DocumentVersion, TextPosition), approval: jueony_editor_native::BodyPageWeightCopyPreview,
    ) -> Result<(), DocumentError> {
        if target != self.body_page_text_insertion()? {
            return Err(DocumentError::StaleVersion);
        }
        let receipt = self.editor.paste_body_page_weight(approval)?;
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    pub(crate) fn apply_body_page_removal(
        &mut self, target: (DocumentVersion, TextPosition), plan: jueony_editor_native::BodyPageRemovalPreview,
    ) -> Result<(), DocumentError> {
        if self.body_insertion()? != target || self.page().map(|page| page.index) != Some(plan.page()) {
            return Err(DocumentError::StaleVersion);
        }
        let receipt = self.editor.remove_body_page(target.0, plan.page(), plan)?;
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    pub(crate) fn empty_section_at_caret(&self) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        let (version, caret) = self.body_insertion()?;
        if !self.editor.can_remove_empty_section(version, caret) {
            return Err(DocumentError::Unsupported);
        }
        Ok((version, caret))
    }

    pub(crate) fn remove_captured_empty_section(
        &mut self, target: (DocumentVersion, TextPosition),
    ) -> Result<(), DocumentError> {
        if self.body_insertion()? != target {
            return Err(DocumentError::StaleVersion);
        }
        let receipt = self.editor.remove_empty_section(target.0, target.1)?;
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    pub(crate) fn merge_current_body_section(&mut self) -> bool {
        let Ok((version, at)) = self.body_insertion() else {
            self.show_notice("본문에 캐럿을 놓고 이전 구역과 합치세요.");
            return false;
        };
        if at.paragraph.section == 0 {
            self.show_notice("첫 구역 앞에는 합칠 구역이 없습니다.");
            return false;
        }
        match self.editor.merge_section_boundary(version, at.paragraph.section) {
            Ok(receipt) => {
                self.apply_edit(Ok(receipt));
                true
            }
            Err(_) => {
                self.show_notice("현재 구역을 이전 구역과 합칠 수 없습니다.");
                false
            }
        }
    }

    fn agent_section_merge_context(&self, tab: u64) -> Result<crate::agent_review::section_merge::SectionMergeContext, AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        if self.editor.caret_rect(version, caret).map_err(crate::agent_review::document_error)?.page_index != page {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(crate::agent_review::section_merge::SectionMergeContext { tab, version, caret, page, format: self.preferred_format() })
    }

    pub(crate) fn prepare_agent_section_merge(&self, tab: u64) -> Result<crate::agent_review::section_merge::SectionMergeReview, AgentEditError> {
        crate::agent_review::section_merge::SectionMergeReview::prepare(&self.editor, self.agent_section_merge_context(tab)?)
    }

    pub(crate) fn prepare_agent_empty_section_removal(&self, tab: u64) -> Result<crate::agent_review::section_merge::SectionMergeReview, AgentEditError> {
        crate::agent_review::section_merge::SectionMergeReview::prepare_empty_removal(&self.editor, self.agent_section_merge_context(tab)?)
    }

    pub(crate) fn check_agent_section_merge(&self, tab: u64, review: &crate::agent_review::section_merge::SectionMergeReview) -> Result<(), AgentEditError> {
        review.check(&self.editor, self.agent_section_merge_context(tab)?)
    }

    pub(crate) fn apply_agent_section_merge(&mut self, tab: u64, review: crate::agent_review::section_merge::SectionMergeReview) -> Result<(), AgentEditError> {
        let live = self.agent_section_merge_context(tab)?;
        let receipt = review.apply(&mut self.editor, live)?;
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    pub(crate) fn body_insertion(&self) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        if self.cell_focus.is_some() || self.active_cell_view().is_some() || self.selected_bytes()?.is_some() {
            return Err(DocumentError::InvalidRange);
        }
        let snapshot = self.text_snapshot()?;
        Ok((snapshot.version, self.caret))
    }

    pub(crate) fn agent_body_insert_position(&self) -> Result<(DocumentVersion, TextPosition), AgentEditError> {
        if self.block_selection_active() || self.has_picture_focus() || self.has_rectangle_focus()
            || self.equation_focus.is_some() || self.text_box_focus.is_some() || self.merged_cell.is_some()
            || self.pending_high_surrogate.is_some()
        {
            return Err(AgentEditError::ProtectedRange);
        }
        self.body_insertion().map_err(crate::agent_review::document_error)
    }

    pub(crate) fn capture_agent_section_break(
        &self, tab: Option<u64>,
    ) -> Result<crate::agent_review::SectionBreakTarget, AgentEditError> {
        use crate::agent_review::{SectionBreakTarget, document_error};
        let tab = tab.ok_or(AgentEditError::ChangedContext)?;
        let (version, at) = self.agent_body_insert_position()?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        if self.editor.caret_rect(version, at).map_err(document_error)?.page_index != page {
            return Err(AgentEditError::ChangedContext);
        }
        let body = self.editor.paragraph(version, at.paragraph).map_err(document_error)?;
        if body.encode_utf16().count() > 512 || body.contains('\0') {
            return Err(AgentEditError::ProtectedRange);
        }
        let text = crate::agent_review::section_break_text(page, at, &body).ok_or(AgentEditError::InvalidRange)?;
        let approval = self.editor.preview_section_break(version, at).map_err(document_error)?;
        Ok(SectionBreakTarget {
            owner: self.story_view_owner(), tab, version, at, page, approval,
            text: crate::agent_review::AgentReviewText { before: text.before, after: text.after, changed: 1 },
            units: text.units,
        })
    }

    pub(crate) fn check_agent_section_break(
        &self, tab: Option<u64>, target: &crate::agent_review::SectionBreakTarget,
    ) -> Result<(), AgentEditError> {
        if tab != Some(target.tab) || !Arc::ptr_eq(&self.story_view_owner(), &target.owner)
            || self.agent_body_insert_position()? != (target.version, target.at)
            || self.page().map(|page| page.index) != Some(target.page)
            || self.editor.caret_rect(target.version, target.at)
                .map_err(crate::agent_review::document_error)?.page_index != target.page
        {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(())
    }

    pub(crate) fn prepare_agent_section_break(
        &self, tab: Option<u64>, mut target: crate::agent_review::SectionBreakTarget,
        settings: jueony_editor_native::SectionBreakSettings,
    ) -> Result<crate::agent_review::SectionBreakTarget, AgentEditError> {
        use crate::agent_review::document_error;
        use crate::page_setup_dialog::format_mm;
        use jueony_editor_native::{PageOrientation, SectionBreakSettings};

        self.check_agent_section_break(tab, &target)?;
        if settings == SectionBreakSettings::default() {
            return Ok(target);
        }
        target.approval = self.editor.preview_section_break_with_settings(target.version, target.at, self.preferred_format(), settings)
            .map_err(document_error)?;
        let mut details = String::new();
        if let Some(paper) = settings.paper {
            let orientation = match paper.orientation {
                PageOrientation::Portrait => "세로",
                PageOrientation::Landscape => "가로",
            };
            let m = paper.margins;
            details.push_str(&format!(
                "새 구역 용지 {} × {} mm · {}\n여백(mm) 왼쪽 {} · 오른쪽 {} · 위 {} · 아래 {}\n머리말 여백 {} · 꼬리말 여백 {} · 제본 {}\n",
                format_mm(paper.paper_width), format_mm(paper.paper_height), orientation,
                format_mm(m.left), format_mm(m.right), format_mm(m.top), format_mm(m.bottom),
                format_mm(m.header), format_mm(m.footer), format_mm(m.gutter),
            ));
        }
        if let Some(inclusion) = settings.border_inclusion {
            let label = |inside| if inside { "포함" } else { "제외" };
            details.push_str(&format!(
                "새 구역 쪽 테두리(공통·홀수·짝수) 머리말 {} · 꼬리말 {}\n",
                label(inclusion.header), label(inclusion.footer),
            ));
        }
        details.push('\n');
        target.text.after.insert_str(0, &details);
        Ok(target)
    }

    pub(crate) fn apply_agent_section_break(
        &mut self, tab: Option<u64>, target: crate::agent_review::SectionBreakTarget,
    ) -> Result<bool, AgentEditError> {
        self.check_agent_section_break(tab, &target)?;
        let edit = self.editor.apply_section_break(target.approval, target.version, target.at)
            .map_err(crate::agent_review::document_error)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(edit));
        Ok(true)
    }

    pub(crate) fn prepare_agent_body_insert(
        &self, captured: (DocumentVersion, TextPosition), insertion: &str,
    ) -> Result<crate::agent_review::body_paragraph_insert::BodyParagraphInsertReview, AgentEditError> {
        use crate::agent_review::body_paragraph_insert::BodyParagraphInsertReview;
        if self.agent_body_insert_position()? != captured {
            return Err(AgentEditError::ChangedContext);
        }
        BodyParagraphInsertReview::prepare(&self.editor, captured.0, body_insert_target(captured.1),
            insertion, self.preferred_format())
    }

    pub(crate) fn check_agent_body_insert(
        &self, review: &crate::agent_review::body_paragraph_insert::BodyParagraphInsertReview,
    ) -> Result<(), AgentEditError> {
        let (version, at) = self.agent_body_insert_position()?;
        review.check_target(&self.editor, version, body_insert_target(at))
    }

    pub(crate) fn apply_agent_body_insert(
        &mut self, review: crate::agent_review::body_paragraph_insert::BodyParagraphInsertReview,
    ) -> Result<bool, AgentEditError> {
        let (version, at) = self.agent_body_insert_position()?;
        let receipt = review.approve().apply(&mut self.editor, version, body_insert_target(at))?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(true)
    }

    pub(crate) fn can_insert_page_break(&self) -> bool {
        self.page_break_position().is_ok_and(|(version, at)| self.editor.can_insert_page_break(version, at))
    }

    fn page_break_position(&self) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        if self.has_body_span() || self.cell_focus.is_some() || self.cell_view_active()
            || self.block_selection_active() || self.picture_focus.is_some() || self.has_rectangle_focus()
            || self.equation_focus.is_some() || self.text_box_focus.is_some() || self.pending_high_surrogate.is_some()
        {
            return Err(DocumentError::InvalidRange);
        }
        let Some(bytes) = self.selected_bytes()? else { return self.body_insertion() };
        let at = TextPosition { paragraph: self.caret.paragraph, byte: bytes.start };
        if !self.editor.is_editable_body_selection(self.version, TextRange { paragraph: at.paragraph, bytes }) {
            return Err(DocumentError::InvalidRange);
        }
        Ok((self.version, at))
    }

    pub(crate) fn insert_page_break(&mut self) -> bool {
        let Ok((version, at)) = self.page_break_position() else {
            self.show_notice("쪽을 나눌 본문 위치에 캐럿을 놓으세요.");
            return false;
        };
        let result = self.editor.insert_page_break(version, at);
        let changed = result.is_ok();
        if changed {
            self.cancel_pending_input();
        }
        self.apply_edit(result);
        changed
    }

    pub(crate) fn picture_insertion(&self) -> Result<(DocumentVersion, TextPosition, SectionPageSetup), DocumentError> {
        let (version, caret) = self.body_insertion()?;
        let setup = self.editor.section_page_setup(self.version, self.caret.paragraph.section)?;
        Ok((version, caret, setup))
    }

    /// [`Self::picture_insertion`], or the same for a caret in a cell, where the position is the
    /// table's paragraph.
    pub(crate) fn picture_or_cell_insertion(&self) -> Result<(DocumentVersion, TextPosition, SectionPageSetup), DocumentError> {
        if !self.inserts_in_cell() {
            return self.picture_insertion();
        }
        let setup = self.editor.section_page_setup(self.version, self.active_section())?;
        Ok((self.version, self.caret, setup))
    }

    pub(crate) fn preview_final_two_line_macro(
        &self, target: jueony_editor_native::final_two_line_approval::FinalTwoLineTarget, lines: [&str; 2],
    ) -> Result<(jueony_editor_native::final_two_line_approval::FinalTwoLineReview, String), DocumentError> {
        use jueony_editor_native::final_two_line_approval::FinalTwoLineReview;
        if self.body_insertion()? != (target.version, target.caret) {
            return Err(DocumentError::StaleVersion);
        }
        let review = FinalTwoLineReview::prepare(&self.editor, target, lines)?;
        let before = self.editor.paragraph(target.version, target.caret.paragraph)?.to_owned();
        Ok((review, before))
    }

    pub(crate) fn apply_final_two_line_macro(
        &mut self, workspace: jueony_editor_native::workspaces::WorkspaceId,
        approved: jueony_editor_native::final_two_line_approval::ApprovedFinalTwoLinePaste,
        store: &jueony_editor_native::macro_store::MacroStore, name: &str, end_byte: usize,
        recorded: Option<&jueony_editor_native::macro_store::final_two_line::FinalTwoLineRecording>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, DocumentError> {
        use jueony_editor_native::final_two_line_approval::FinalTwoLineTarget;
        let (version, caret) = self.body_insertion()?;
        let target = FinalTwoLineTarget { workspace, version, caret };
        let applied = if let Some(recorded) = recorded {
            approved.replay(&mut self.editor, target, store, name, recorded)
        } else {
            approved.apply_and_record(&mut self.editor, target, store, name)
        };
        let updated = match applied? {
            Ok(updated) => updated,
            Err(error) => return Ok(Err(error)),
        };
        self.cancel_pending_input();
        let paragraph = Paragraph { index: caret.paragraph.index + 1, ..caret.paragraph };
        self.apply_edit(Ok(EditReceipt { version: updated, caret: TextPosition { paragraph, byte: end_byte } }));
        Ok(Ok(()))
    }

    pub(crate) fn capture_center_paragraph(&self, target: ParagraphAlignment) -> Result<DocumentMacro, ReplayError> {
        let (version, at) = self.body_insertion().map_err(|_| ReplayError::ChangedAlignmentTarget)?;
        DocumentMacro::align_paragraph(&self.editor, version, at.paragraph, target)
    }

    pub(crate) fn preview_paragraph_style_macro(
        &self, target: (DocumentVersion, TextPosition), recording: Option<&DocumentMacro>,
    ) -> Result<jueony_editor_native::macro_replay::ParagraphStyleProposal, ReplayError> {
        if self.body_insertion().ok() != Some(target) {
            return Err(ReplayError::ChangedParagraphStyle);
        }
        if let Some(recording) = recording {
            return recording.preview_recorded_paragraph_style(&self.editor, target.0, target.1.paragraph);
        }
        let catalog = self.editor.paragraph_style_declarations(target.0)
            .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
        let mut body = catalog.iter().filter(|(_, name)| name == "본문");
        let (id, name) = body.next().ok_or(ReplayError::ChangedParagraphStyle)?;
        if body.next().is_some() {
            return Err(ReplayError::ChangedParagraphStyle);
        }
        jueony_editor_native::macro_replay::ParagraphStyleProposal::preview(
            &self.editor, target.0, target.1.paragraph, (*id, name),
        )
    }

    pub(crate) fn apply_paragraph_style_macro(
        &mut self, target: (DocumentVersion, TextPosition),
        approved: jueony_editor_native::macro_replay::ApprovedParagraphStyle,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), jueony_editor_native::macro_store::MacroStoreError>>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, ReplayError> {
        if self.body_insertion().ok() != Some(target) {
            return Err(ReplayError::ChangedParagraphStyle);
        }
        let updated = if let Some(publish) = publish {
            match approved.record(&mut self.editor, target.0, publish)? {
                Ok(updated) => updated,
                Err(error) => return Ok(Err(error)),
            }
        } else {
            approved.apply(&mut self.editor, target.0)?
        };
        self.cancel_pending_input();
        self.refresh_formatted_body(updated);
        Ok(Ok(()))
    }

    pub(crate) fn preview_center_paragraph(
        &self, recipe: &DocumentMacro,
    ) -> Result<jueony_editor_native::macro_replay::CenterParagraphProposal, ReplayError> {
        let (version, at) = self.body_insertion().map_err(|_| ReplayError::ChangedAlignmentTarget)?;
        recipe.preview_center_paragraph(&self.editor, version, at.paragraph)
    }

    pub(crate) fn apply_center_paragraph(
        &mut self, approved: jueony_editor_native::macro_replay::ApprovedCenterParagraph,
    ) -> Result<(), ReplayError> {
        let (version, at) = self.body_insertion().map_err(|_| ReplayError::ChangedAlignmentTarget)?;
        let updated = approved.apply(&mut self.editor, version, at.paragraph)?;
        if updated != version {
            self.cancel_pending_input();
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    pub(crate) fn blank_table_recipe(
        &self, captured: (DocumentVersion, TextPosition), dimensions: TableDimensions, width: Option<PageLength>,
    ) -> Result<DocumentMacro, ReplayError> {
        if self.body_insertion().ok() != Some(captured) {
            return Err(ReplayError::ChangedTableTarget);
        }
        DocumentMacro::blank_table(&self.editor, captured.0, captured.1, dimensions, width)
    }

    pub(crate) fn preview_blank_table_recipe(
        &self, recording: &DocumentMacro,
    ) -> Result<jueony_editor_native::macro_replay::BlankTableProposal, ReplayError> {
        let (version, at) = self.body_insertion().map_err(|_| ReplayError::ChangedTableTarget)?;
        recording.preview_blank_table(&self.editor, version, at)
    }

    pub(crate) fn apply_blank_table_recipe(
        &mut self, approved: jueony_editor_native::macro_replay::ApprovedBlankTable,
    ) -> Result<(), ReplayError> {
        let (version, at) = self.body_insertion().map_err(|_| ReplayError::ChangedTableTarget)?;
        let updated = approved.apply(&mut self.editor, version, at)?;
        if updated != version {
            self.cancel_pending_input();
            self.apply_edit(Ok(EditReceipt { version: updated, caret: at }));
        }
        Ok(())
    }

    fn body_width(&self, version: DocumentVersion, section: usize) -> Option<PageLength> {
        let setup = self.editor.section_page_setup(version, section).ok()?;
        let (short, long) = (setup.paper_width.0.min(setup.paper_height.0), setup.paper_width.0.max(setup.paper_height.0));
        let paper = match setup.orientation {
            jueony_editor_native::PageOrientation::Portrait => short,
            jueony_editor_native::PageOrientation::Landscape => long,
        };
        let margins = setup.margins;
        paper.checked_sub(margins.left.0)?.checked_sub(margins.right.0)?.checked_sub(margins.gutter.0)
            .filter(|width| *width > 0).map(PageLength)
    }

    /// 표 만들기's 단에 맞춤 width at the caret: its column (the body in one column) less the table's
    /// 1 mm outer margin on each side.
    fn table_fit_width(&self, version: DocumentVersion, at: TextPosition) -> Option<u32> {
        self.editor.table_column_width_at(version, at.paragraph).ok()
            .or_else(|| self.body_width(version, at.paragraph.section))
            .and_then(|column| column.0.checked_sub(566))
    }

    /// 표 만들기 with its 높이 (whole-table height) and 글자처럼 취급; without either it is [`Self::insert_table`].
    pub(crate) fn insert_table_with_layout(
        &mut self, base: (DocumentVersion, TextPosition), dimensions: TableDimensions, width: Option<PageLength>,
        height: Option<PageLength>, placement: jueony_editor_native::TablePlacement,
    ) -> Result<(), DocumentError> {
        if height.is_none() && placement == jueony_editor_native::TablePlacement::default() {
            return self.insert_table(base, dimensions, width);
        }
        if self.body_insertion()? != base {
            return Err(DocumentError::StaleVersion);
        }
        let (version, at) = base;
        // 단에 맞춤 leaves the table's 1 mm outer margin on each side, as Hangul's 148.0 mm in a 150 mm column.
        let fitted = || self.table_fit_width(version, at).map(PageLength);
        let width = width.or_else(fitted).ok_or(DocumentError::InvalidTableWidth)?;
        let receipt = self.editor.insert_table_with_layout(
            version, at, dimensions.rows, dimensions.columns, width, height, placement,
        )?;
        let paragraph = CellParagraph { table: receipt.table, row: 0, column: 0, paragraph: 0 };
        let cell = CellTextPosition { paragraph, byte: 0 };
        if self.editor.cell_caret_rect(receipt.version, cell).is_ok() {
            self.publish_cell_caret(receipt.version, cell);
        } else {
            self.apply_edit(Ok(EditReceipt { version: receipt.version, caret: at }));
        }
        Ok(())
    }

    pub(crate) fn insert_table(
        &mut self, base: (DocumentVersion, TextPosition), dimensions: TableDimensions, width: Option<PageLength>,
    ) -> Result<(), DocumentError> {
        if self.body_insertion()? != base {
            return Err(DocumentError::StaleVersion);
        }
        let (version, at) = base;
        // Hangul's 단에 맞춤 draws a solid grid across the body width; the plain engine path
        // reuses the blank document's borderless fill, so prefer the bordered creation path. 단에
        // 맞춤 leaves the table's 1 mm outer margin on each side (Hangul's 41954 in a 42520 column);
        // the whole body width never fitted, so 단에 맞춤 used to take the plain path.
        let fitted = match width {
            Some(_) => None,
            None => self.table_fit_width(version, at).and_then(|width| {
                self.editor.insert_table_with_width(version, at, dimensions.rows, dimensions.columns, PageLength(width)).ok()
            }),
        };
        let (version, table) = if let Some(receipt) = fitted {
            (receipt.version, Some(receipt.table))
        } else if let Some(width) = width {
            let receipt = self.editor.insert_table_with_width(version, at, dimensions.rows, dimensions.columns, width)?;
            (receipt.version, Some(receipt.table))
        } else {
            let version = self.editor.insert_table(version, at, dimensions.rows, dimensions.columns)?;
            let table = self.editor.tables(version, at.paragraph).ok().and_then(|tables| match tables.as_slice() {
                [table] => Some(*table),
                _ => None,
            });
            (version, table)
        };
        let cell = table.and_then(|table| {
            let paragraph = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            let cell = CellTextPosition { paragraph, byte: 0 };
            self.editor.cell_caret_rect(version, cell).ok().map(|_| cell)
        });
        if let Some(cell) = cell {
            self.publish_cell_caret(version, cell);
        } else {
            self.apply_edit(Ok(EditReceipt { version, caret: at }));
        }
        Ok(())
    }

    /// The body selection 문자열을 표로 converts, checked before its dialog opens.
    pub(crate) fn text_table_selection(&self) -> Option<(TextPosition, TextPosition)> {
        if self.cell_focus.is_some() || self.cell_view_active() {
            return None;
        }
        self.selection.span(self.caret).ok().flatten().map(|span| (span.start, span.end))
    }

    /// 문자열을 표로 with the 분리 방법 and 구분자 유지 chosen in its dialog.
    pub(crate) fn convert_tabular_text(&mut self, delimiter: jueony_editor_native::TableDelimiter, keep_delimiter: bool) {
        let Some((start, end)) = self.text_table_selection() else {
            self.show_notice(TEXT_TABLE_SELECTION);
            return;
        };
        match self.editor.convert_text_to_table(self.version, start, end, &delimiter, keep_delimiter) {
            Ok(receipt) => {
                self.apply_edit(Ok(receipt));
                self.show_notice("선택한 문자열을 표로 바꿨습니다.");
            }
            Err(_) => self.show_notice("개체와 필드가 없는 본문 문자열을 선택하세요."),
        }
    }

    /// The body table 표를 문자열로 converts, checked before its dialog opens.
    pub(crate) fn table_to_text_target(&self) -> Option<TableAddress> {
        self.cell_focus.map(|cell| cell.caret.paragraph.table)
            .or_else(|| self.active_cell_view().filter(|view| view.path.owners().is_empty()).map(|view| view.path.root()))
    }

    /// 표를 문자열로 with the 분리 방법 chosen in its dialog; the caret goes to the end of the last
    /// row, as in Hangul.
    pub(crate) fn convert_table_to_text(&mut self, delimiter: jueony_editor_native::TableDelimiter) {
        let Some(table) = self.table_to_text_target() else {
            self.show_notice(TABLE_TO_TEXT_TARGET);
            return;
        };
        match self.editor.convert_table_to_delimited_text(self.version, table, delimiter) {
            Ok(receipt) => {
                self.apply_edit(Ok(receipt));
                self.show_notice("선택한 표를 문자열로 바꿨습니다.");
            }
            Err(_) => self.show_notice("단순한 비병합 본문 표만 변환할 수 있습니다."),
        }
    }

    pub(crate) fn insert_picture(
        &mut self, version: DocumentVersion, at: TextPosition, size: (PageLength, PageLength), png: &[u8],
    ) -> Result<(), DocumentError> {
        if self.body_insertion()? != (version, at) {
            return Err(DocumentError::StaleVersion);
        }
        // NR-23 4차: PNG keeps the PNG checks; JPEG, BMP and TIFF use the same insertion checks.
        let version = self.editor.insert_inline_picture(version, at, size.0, size.1, png)?;
        self.apply_edit(Ok(EditReceipt { version, caret: at }));
        Ok(())
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn text_snapshot(&self) -> Result<TextSnapshot<'_>, DocumentError> {
        if self.has_read_only_body_span() || self.has_read_only_direct_objects() {
            return Err(DocumentError::InvalidRange);
        }
        self.tsf_text_snapshot()
    }

    pub(crate) fn tsf_text_snapshot(&self) -> Result<TextSnapshot<'_>, DocumentError> {
        if let Some(cell) = self.cell_focus {
            let at = cell.caret;
            let text = self.editor.cell_paragraph(self.version, at.paragraph)?;
            text_span(at.byte, cell.anchor, text).map_err(|_| DocumentError::InvalidRange)?;
            return Ok(TextSnapshot {
                version: self.version, paragraph: DocumentSourceLocation::Cell(at.paragraph),
                text, caret: at.byte, anchor: cell.anchor,
            });
        }
        let paragraph = self.caret.paragraph;
        let text = self.editor.paragraph(self.version, paragraph)?;
        let anchor = self.selection.anchor().filter(|anchor| anchor.paragraph == paragraph);
        text_span(self.caret.byte, anchor.map(|anchor| anchor.byte), text)
            .map_err(|_| DocumentError::InvalidRange)?;
        Ok(TextSnapshot {
            version: self.version,
            paragraph: DocumentSourceLocation::Body(paragraph),
            text,
            caret: self.caret.byte,
            anchor: anchor.map(|anchor| anchor.byte),
        })
    }

    #[cfg(test)]
    pub fn paragraph_snapshot(&self) -> Result<ParagraphSnapshot<'_>, DocumentError> {
        let snapshot = self.text_snapshot()?;
        let DocumentSourceLocation::Body(paragraph) = snapshot.paragraph else {
            return Err(DocumentError::InvalidRange);
        };
        Ok(ParagraphSnapshot {
            version: snapshot.version, paragraph, text: snapshot.text, caret: snapshot.caret, anchor: snapshot.anchor,
        })
    }

    pub fn move_horizontal(&mut self, direction: Direction, extend: bool) {
        let extend = extend || self.block_selection_active();
        self.text_box_focus = None;
        self.picture_focus = None;
        self.clear_picture_pair_focus();
        self.equation_focus = None;
        self.clear_rectangle_focus();
        self.cancel_pending_input();
        self.merged_cell = None;
        if self.has_body_span() && !extend {
            if let Some((start, end)) = self.read_only_body_endpoints() {
                let at = match direction { Direction::Left => start, Direction::Right => end };
                self.set_body_selection(at, at, true);
                return;
            }
            if let Ok(Some(span)) = self.selection.span(self.caret) {
                let at = match direction { Direction::Left => span.start, Direction::Right => span.end };
                self.set_body_selection(at, at, true);
            }
            return;
        }
        if let Some(cell) = self.cell_focus {
            if extend && cell.anchor.is_none_or(|anchor| anchor == cell.caret.byte) {
                self.note_cell_block_side();
            }
            // The cell caret crosses a 덧말 in two steps too, as in the body (12-15).
            if self.cell_span().is_some() && self.move_cell_across_paragraphs(direction, extend) {
                return;
            }
            if !extend && self.step_across_ruby(direction) {
                return;
            }
            // Into or out of a 누름틀 or link on its edge without moving (12-17).
            if !extend && self.cell_span().is_none() && self.step_through_cell_field_edge(direction) {
                return;
            }
            // Over a 상호 참조 (or another field the caret does not go into) in one step.
            if self.cell_span().is_none() && self.step_over_cell_field(direction, extend) {
                return;
            }
            // At a paragraph's edge the caret goes on into the cell's next or previous paragraph
            // (12-16), and from the cell's end into the next cell.
            if self.move_cell_across_paragraphs(direction, extend) {
                self.notice = None;
                return;
            }
            let moved = self.editor.cell_paragraph(self.version, cell.caret.paragraph).and_then(|text| {
                horizontal_span(cell.caret.byte, cell.anchor, text, direction, extend)
                    .map_err(|_| DocumentError::InvalidRange)
            });
            match moved {
                Ok((byte, anchor)) => {
                    let was_inside = self.cell_caret_inside_field();
                    self.cell_focus = Some(CellFocus { caret: CellTextPosition { byte, ..cell.caret }, anchor });
                    self.notice = None;
                    if !extend {
                        self.arrive_beside_ruby(direction);
                        self.arrive_at_cell_field_edge(direction, cell.caret.byte, was_inside);
                    }
                }
                Err(_) => self.show_notice("선택 위치를 확인할 수 없습니다."),
            }
            return;
        }
        if extend {
            self.extend_body_horizontal(direction);
            return;
        }
        if self.step_across_ruby(direction) {
            return;
        }
        // At a paragraph's edge ← and → go on over the paragraph break, as in Hangul 2024 (12-22:
        // ← at the start of the second paragraph puts the caret after the first one's last letter).
        let no_block = self.selection.anchor().is_none_or(|anchor| anchor == self.caret);
        let length = self.editor.paragraph(self.version, self.caret.paragraph).map(str::len).ok();
        let forward = direction == Direction::Right;
        if no_block && length.is_some_and(|length| self.caret.byte == if forward { length } else { 0 })
            && let Some(paragraph) = self.adjacent_editable_body_paragraph(forward)
            && let Ok(adjacent) = self.editor.paragraph(self.version, paragraph)
        {
            let target = TextPosition { paragraph, byte: if forward { 0 } else { adjacent.len() } };
            if self.set_body_selection(target, target, true).is_some() {
                self.clear_wrapped_line_end();
                self.notice = None;
                return;
            }
        }
        let moved = self.editor.paragraph(self.version, self.caret.paragraph)
            .and_then(|text| self.selection.horizontal(self.caret, text, direction, extend)
                .map_err(|_| DocumentError::InvalidRange));
        match moved {
            Ok(position) => {
                self.caret = position;
                self.notice = None;
                self.arrive_beside_ruby(direction);
            }
            Err(_) => self.show_notice("선택 위치를 확인할 수 없습니다."),
        }
    }

    fn extend_body_horizontal(&mut self, direction: Direction) {
        let caret = self.caret;
        let anchor = self.selection.anchor().unwrap_or(caret);
        let Ok(text) = self.editor.paragraph(self.version, caret.paragraph) else { return };
        let Ok((byte, _)) = horizontal_span(caret.byte, None, text, direction, true) else { return };
        let mut next = TextPosition { byte, ..caret };
        if byte == caret.byte {
            let index = match direction {
                Direction::Left => caret.paragraph.index.checked_sub(1),
                Direction::Right => caret.paragraph.index.checked_add(1),
            };
            let Some(index) = index else { return };
            next.paragraph.index = index;
            let Ok(adjacent) = self.editor.paragraph(self.version, next.paragraph) else { return };
            next.byte = match direction { Direction::Left => adjacent.len(), Direction::Right => 0 };
        }
        self.set_body_selection(next, anchor, true);
    }

    pub(crate) fn apply_selected_equation_script(
        &mut self, version: DocumentVersion, format: DocumentFormat,
selected: &jueony_editor_native::PageEquation, script: Option<&str>,
    ) -> Result<bool, DocumentError> {
        if self.version != version || self.preferred_format() != format
            || self.selected_equation() != Some(selected) || self.content_read_only()
        {
            return Err(DocumentError::StaleVersion);
        }
        let page = self.page().ok_or(DocumentError::Unsupported)?.index;
        let _source = self.hold_text_box_edit_source(version)?;
        if let Some(source) = &_source
            && source.metadata().map_err(|_| DocumentError::StaleVersion)?.permissions().readonly()
        {
            return Err(DocumentError::Unsupported);
        }
        let updated = self.editor.replace_inline_equation_script(
            version, format, page, selected.owner, &selected.script, script,
        )?;
        if updated != version {
            self.refresh_story_page(updated);
            self.equation_focus = self.page().filter(|page| page.equations.iter().any(|item| item.owner == selected.owner))
                .map(|page| (updated, page.index, selected.owner));
        }
        Ok(updated != version)
    }

    pub(crate) fn selected_equation(&self) -> Option<&jueony_editor_native::PageEquation> {
        let (version, page_index, owner) = self.equation_focus?;
        let page = self.page()?;
        if version != self.version || page_index != page.index {
            return None;
        }
        page.equations.iter().find(|equation| equation.owner == owner)
    }

    pub(crate) fn record_painted_object_owners(&self, owners: Option<crate::render::PaintedObjectOwners>) {
        self.painted_object_owners.replace(owners.and_then(|owners| {
            Some((self.version, self.page()?.index, owners))
        }));
    }

    pub(crate) fn has_painted_equation(&self, owner: BodyObjectAddress) -> bool {
        self.painted_object_owners.borrow().as_ref().is_some_and(|(version, page, painted)| {
            *version == self.version && self.page().is_some_and(|current| current.index == *page)
                && painted.equations.iter().filter(|current| current.owner == owner).count() == 1
        })
    }

    pub(crate) fn has_painted_equation_pair(&self, owners: [BodyObjectAddress; 2]) -> bool {
        let Some(page) = self.page() else { return false; };
        let [first, second] = page.equations.as_slice() else { return false; };
        let Some(companion) = jueony_editor_native::view_preferences::equation_pair_companion(page) else { return false; };
        if first.owner == second.owner
            || first.script.is_empty() || second.script.is_empty() || first.script == second.script
            || (owners != [first.owner, second.owner] && owners != [second.owner, first.owner])
        {
            return false;
        }
        let (Some(first), Some(second)) = (crate::render::PaintedEquation::from_equation(first),
            crate::render::PaintedEquation::from_equation(second)) else { return false; };
        self.painted_object_owners.borrow().as_ref().is_some_and(|(version, index, painted)| {
            *version == self.version && *index == page.index && first.payload != second.payload
                && if let Some(picture) = companion {
                    picture.owner.is_some_and(|owner| crate::render::DirectObjectPaint::TwoEquations {
                        equations: [first, second],
                        picture: crate::render::PaintedPicture {
                            owner,
                            payload: jueony_editor_native::view_preferences::DocumentContentFingerprint::of(&picture.png),
                        },
                    }.matches(&painted.equations, &painted.pictures))
                } else {
                    painted.equations.as_slice() == [first, second]
                        || painted.equations.as_slice() == [second, first]
                }
        })
    }

    pub(crate) fn has_painted_inline_pictures(&self, owners: &[BodyObjectAddress]) -> bool {
        self.painted_object_owners.borrow().as_ref().is_some_and(|(version, page, painted)| {
            *version == self.version && self.page().is_some_and(|current| current.index == *page)
                && owners.iter().all(|owner| painted.pictures.iter().filter(|current| current.owner == *owner).count() == 1)
        })
    }

    pub(crate) fn has_painted_floating_picture(&self, owner: BodyObjectAddress) -> bool {
        self.painted_object_owners.borrow().as_ref().is_some_and(|(version, page, painted)| {
            *version == self.version && self.page().is_some_and(|current| current.index == *page)
                && painted.floating_pictures.iter().filter(|current| **current == owner).count() == 1
        })
    }

    pub(crate) fn capture_equation_view(
        &self, fingerprint: CellDocumentFingerprint,
    ) -> Option<jueony_editor_native::view_preferences::StoredEquationSelection> {
        let equation = self.selected_equation()?;
        if !self.has_painted_equation(equation.owner) { return None; }
        jueony_editor_native::view_preferences::StoredEquationSelection::capture(fingerprint, self.page()?, equation.owner)
    }

    pub(crate) fn restore_equation_view(
        &mut self, fingerprint: CellDocumentFingerprint,
        saved: jueony_editor_native::view_preferences::StoredEquationSelection,
    ) {
        let Ok(page) = document_page(&self.editor, self.version, saved.page()) else { return; };
        let Some(owner) = saved.restore(fingerprint, &page) else { return; };
        let at = TextPosition { paragraph: owner.anchor, byte: 0 };
        if self.set_pointer_selection(at, at).is_none() { return; }
        self.record_painted_object_owners(None);
        self.equation_focus = Some((self.version, page.index, owner));
        self.page = Some(page);
    }

    pub(crate) fn selected_rectangle(&self) -> Option<(jueony_editor_native::PageBasicRectangle, (f64, f64))> {
        let (version, index, rectangle, point) = self.rectangle_focus?;
        let page = self.page()?;
        (version == self.version && index == page.index && page.basic_rectangle == Some(rectangle)
            && rectangle.hits(point.0, point.1)).then_some((rectangle, point))
    }

    pub(crate) fn rectangle_selection(
        &self, rectangle: jueony_editor_native::PageBasicRectangle,
    ) -> Result<jueony_editor_native::RectangleSelection, DocumentError> {
        if self.selected_rectangle().map(|(selected, _)| selected) != Some(rectangle) {
            return Err(DocumentError::StaleVersion);
        }
        let page = self.page().ok_or(DocumentError::StaleVersion)?.index;
        self.editor.rectangle_selection(self.version, page, rectangle.owner)
    }

    pub(crate) fn preview_rectangle_macro(
        &self, selection: jueony_editor_native::RectangleSelection,
        request: Result<(PageLength, PageLength), &DocumentMacro>,
    ) -> Result<RectangleMacroProposal, ReplayError> {
        use jueony_editor_native::{RectangleAxis, macro_replay::{RectangleResizeProposal, RectangleSizeProposal}};
        let rectangle = self.selected_rectangle().ok_or(ReplayError::ChangedRectangle)?.0;
        if self.rectangle_selection(rectangle).ok() != Some(selection) {
            return Err(ReplayError::ChangedRectangle);
        }
        let format = self.preferred_format();
        match request {
            Ok(size) => {
                let before = selection.size();
                match (before.0 != size.0, before.1 != size.1) {
                    (true, false) => RectangleResizeProposal::preview(&self.editor, selection, format, RectangleAxis::Width, size.0).map(RectangleMacroProposal::Axis),
                    (false, true) => RectangleResizeProposal::preview(&self.editor, selection, format, RectangleAxis::Height, size.1).map(RectangleMacroProposal::Axis),
                    (true, true) => RectangleSizeProposal::preview(&self.editor, selection, format, size).map(RectangleMacroProposal::Size),
                    (false, false) => Err(ReplayError::ChangedRectangle),
                }
            }
            Err(recording) if recording.is_rectangle_size_recording() =>
                recording.preview_recorded_rectangle_size(&self.editor, selection, format).map(RectangleMacroProposal::Size),
            Err(recording) => recording.preview_recorded_rectangle_resize(&self.editor, selection, format).map(RectangleMacroProposal::Axis),
        }
    }

    pub(crate) fn apply_rectangle_macro(
        &mut self, selection: jueony_editor_native::RectangleSelection,
        proposal: RectangleMacroProposal,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), jueony_editor_native::macro_store::MacroStoreError>>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, ReplayError> {
        let rectangle = self.selected_rectangle().ok_or(ReplayError::ChangedRectangle)?.0;
        if self.rectangle_selection(rectangle).ok() != Some(selection) {
            return Err(ReplayError::ChangedRectangle);
        }
        let result = match (proposal, publish) {
            (RectangleMacroProposal::Axis(proposal), Some(publish)) => proposal.approve().record(&mut self.editor, selection, publish),
            (RectangleMacroProposal::Size(proposal), Some(publish)) => proposal.approve().record(&mut self.editor, selection, publish),
            (RectangleMacroProposal::Axis(proposal), None) => proposal.approve().apply(&mut self.editor, selection).map(Ok),
            (RectangleMacroProposal::Size(proposal), None) => proposal.approve().apply(&mut self.editor, selection).map(Ok),
        }?;
        let updated = match result {
            Ok(updated) => updated,
            Err(error) => return Ok(Err(error)),
        };
        self.refresh_story_page(updated);
        self.clear_rectangle_focus();
        Ok(Ok(()))
    }

    pub(crate) fn resize_rectangle(
        &mut self, selection: jueony_editor_native::RectangleSelection, size: (PageLength, PageLength),
    ) -> Result<bool, DocumentError> {
        let rectangle = self.selected_rectangle().ok_or(DocumentError::StaleVersion)?.0;
        if self.rectangle_selection(rectangle)? != selection {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.resize_rectangle(selection, size)?;
        if updated == self.version {
            return Ok(false);
        }
        self.refresh_story_page(updated);
        self.clear_rectangle_focus();
        Ok(true)
    }

    pub(crate) fn resize_rectangle_axis(
        &mut self, selection: jueony_editor_native::RectangleSelection,
        axis: jueony_editor_native::RectangleAxis, extent: PageLength,
    ) -> Result<bool, DocumentError> {
        let rectangle = self.selected_rectangle().ok_or(DocumentError::StaleVersion)?.0;
        if self.rectangle_selection(rectangle)? != selection {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.resize_rectangle_axis(selection, axis, extent)?;
        if updated == self.version {
            return Ok(false);
        }
        self.refresh_story_page(updated);
        self.clear_rectangle_focus();
        Ok(true)
    }

    pub(crate) fn clear_rectangle_focus(&mut self) {
        self.rectangle_focus = None;
        self.rectangle_pair_focus = None;
        self.clear_rectangle_triple_focus();
        self.rectangle_object_mix = None;
        self.cell_text_box_focus = None;
        self.group_child_order = None;
        self.deep_group_focus = None;
        self.restored_group_child = None;
    }

    pub(crate) fn clear_pointer_object_focus(&mut self) {
        self.clear_rectangle_focus();
        self.stored_formula_cell = None;
        self.block_selection = None;
        self.text_box_focus = None;
        self.equation_focus = None;
        self.ole_focus = None;
        self.object_focus = None;
        self.picture_focus = None;
        self.clear_picture_pair_focus();
    }

    pub fn begin_text_drag(&mut self, x: f64, y: f64) -> Option<TextDrag> {
        self.clear_pointer_object_focus();
        let version = self.version;
        if self.finish_text_box_link(x, y) {
            return Some(TextDrag { version: self.version, anchor: PointerPosition::Picture });
        }
        // A click on a group chooses the whole group, as Hangul does (개체 풀기 then applies).
        if self.choose_group_at(x, y) {
            return Some(TextDrag { version, anchor: PointerPosition::Picture });
        }
        let picture = self.page().and_then(|page| {
            let contains = |bounds: jueony_editor_native::PageRect| {
                x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
            };
            page.pictures.iter().rev()
                .find_map(|picture| {
                    if !contains(picture.bounds)
                        || (!picture.inline && page.text.iter().any(|run| contains(run.bounds)))
                    {
                        return None;
                    }
                    picture.owner
                })
                .map(|owner| (page.index, owner))
        });
        let anchor = if let Some((page, owner)) = picture {
            let caret = TextPosition { paragraph: owner.anchor, byte: 0 };
            self.set_pointer_selection(caret, caret)?;
            self.picture_focus = Some((version, page, owner));
            self.show_notice("그림을 선택했습니다.");
            PointerPosition::Picture
        } else if let Some((page, owner)) = self.page().and_then(|page| page.ole_object_at(x, y).map(|ole| (page.index, ole.owner))) {
            // An OLE object is chosen as Hangul does: 두 번 누르면 its program opens it.
            let caret = TextPosition { paragraph: owner.anchor, byte: 0 };
            self.set_pointer_selection(caret, caret)?;
            self.ole_focus = Some((version, page, owner, self.caret));
            self.show_notice("OLE 개체를 선택했습니다. 두 번 누르면 개체를 편집합니다.");
            PointerPosition::Picture
        } else if let Some((page, owner)) = self.page().and_then(|page| {
            page.equation_at(x, y).map(|equation| (page.index, equation.owner))
        }) {
            let caret = TextPosition { paragraph: owner.anchor, byte: 0 };
            self.set_pointer_selection(caret, caret)?;
            self.record_painted_object_owners(None);
            self.equation_focus = Some((version, page, owner));
            self.show_notice("수식을 선택했습니다.");
            PointerPosition::Picture
        } else if let Some((page, owner)) = self.page().and_then(|page| {
            page.text_boxes.iter().rev().find(|item| {
                let bounds = item.bounds;
                x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
            }).map(|item| (page.index, item.owner))
        }) {
            let caret = TextPosition { paragraph: owner.anchor, byte: 0 };
            self.set_pointer_selection(caret, caret)?;
            self.text_box_focus = Some((version, page, owner));
            self.show_notice("글상자를 선택했습니다.");
            PointerPosition::Picture
        } else if self.choose_inner_object_at(x, y) {
            PointerPosition::Picture
        } else if let Some((page, owner)) = self.page().and_then(|page| {
            // Rotated boxes are hit inside their rotated frame and stay read-only for F2 input.
            page.rotated_text_boxes.iter().rev().find(|item| item.hits(x, y)).map(|item| (page.index, item.owner))
        }) {
            let caret = TextPosition { paragraph: owner.anchor, byte: 0 };
            self.set_pointer_selection(caret, caret)?;
            self.text_box_focus = Some((version, page, owner));
            self.show_notice("회전한 글상자를 선택했습니다.");
            PointerPosition::Picture
        } else if let Some((page, owner)) = self.page().and_then(|page| {
            // A text box in a table cell is chosen before the cell itself takes the click.
            page.cell_text_boxes.iter().rev().find(|item| {
                let bounds = item.bounds;
                x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
            }).map(|item| (page.index, item.owner))
        }) {
            let caret = TextPosition { paragraph: owner.table.anchor, byte: 0 };
            self.set_pointer_selection(caret, caret)?;
            self.cell_text_box_focus = Some((version, page, owner));
            self.show_notice("표 셀 글상자를 선택했습니다.");
            PointerPosition::Picture
        } else if let Some((page, hit)) = self.deep_group_hit_at(x, y) {
            self.deep_group_focus = Some((version, page, (x, y), hit));
            self.show_notice("세 단계 이상 묶인 그룹 안 글상자를 선택했습니다.");
            PointerPosition::Picture
        } else if let Some((page, rectangle)) = self.page().and_then(|page| {
            page.basic_rectangle.filter(|rectangle| rectangle.hits(x, y)).map(|rectangle| (page.index, rectangle))
        }) {
            let caret = TextPosition { paragraph: rectangle.owner.anchor, byte: 0 };
            self.set_pointer_selection(caret, caret)?;
            self.rectangle_focus = Some((version, page, rectangle, (x, y)));
            self.show_notice("사각형을 선택했습니다.");
            PointerPosition::Picture
        } else if let Some(caret) = self.cell_hit(x, y) {
            self.set_cell_selection(caret, caret.byte)?;
            self.click_beside_ruby(x);
            PointerPosition::Cell(caret)
        } else if let Some((page, cell)) = self.stored_formula_cell_at(x, y) {
            // N009: a stored formula's field takes no caret, so the cell itself is selected for the
            // stored formula refresh and edit menus, local and Agent.
            let caret = TextPosition { paragraph: cell.table.anchor, byte: 0 };
            self.set_pointer_selection(caret, caret)?;
            self.stored_formula_cell = Some((version, page, cell));
            self.show_notice("저장 수식 셀을 선택했습니다.");
            PointerPosition::Picture
        } else if let Some(focus) = self.nested_cell_input_field_at(x, y) {
            self.publish_cell_view(focus)?;
            PointerPosition::CellView
        } else if let Some((path, location, caret)) = self.nested_cell_hit(x, y) {
            if matches!(location, CellViewLocation::Block { .. }) {
                self.set_cell_view(path, location)?;
            } else {
                self.publish_cell_view(CellViewFocus {
                    version, path, location, text_anchor: None, page: caret.page_index, caret: Some(caret), block: Vec::new(),
                    input_field: None,
                })?;
                self.click_beside_nested_overlap(x);
                self.click_beside_nested_note(x);
            }
            PointerPosition::CellView
        } else if let Some(region) = self.page.as_ref()?.merged_cell_at(x, y).copied() {
            let caret = TextPosition { paragraph: region.table.anchor, byte: 0 };
            self.set_pointer_selection(caret, caret)?;
            self.merged_cell = Some((version, CellParagraph {
                table: region.table, row: region.row, column: region.column, paragraph: 0,
            }));
            self.show_notice("병합 셀을 선택했습니다.");
            PointerPosition::CellBlock(region.table, CellCoordinate { row: region.row, column: region.column })
        } else if let Some(region) = self.page.as_ref()?.table_cell_at(x, y).copied() {
            // A visible cell with unsupported text must not leave a body story under the caret.
            let path = CellTablePath::new(region.table, &[]).ok()?;
            let cell = CellCoordinate { row: region.row, column: region.column };
            self.set_cell_view(path, CellViewLocation::Block { anchor: cell, focus: cell })?;
            let focus = self.editor.cell_view_resolver(version).ok()
                .and_then(|resolver| {
                    let (field, byte) = resolver.input_field_hit(self.page()?.index, x, y)?;
                    let owner = field.address.paragraph;
                    (owner.table == region.table && owner.row == cell.row && owner.column == cell.column)
                        .then_some(CellInputFieldFocus {
                            token: Arc::new(()), address: field.address, range: (byte, byte),
                        })
                });
            let in_field = focus.is_some();
            self.cell_view.as_mut()?.input_field = focus;
            if in_field { PointerPosition::CellView } else { PointerPosition::CellBlock(region.table, cell) }
        } else if self.choose_drawing_object_at(x, y) {
            // A drawing object no other choice took (a drawn rectangle, ellipse, line) off the
            // text is chosen as Hangul does, for Shift+클릭, G and Delete.
            PointerPosition::Picture
        } else {
            let caret = self.body_hit(x, y)?;
            self.set_pointer_selection(caret, caret)?;
            self.click_beside_ruby(x);
            PointerPosition::Body { anchor: caret, page: self.page()?.index }
        };
        Some(TextDrag { version, anchor })
    }

    pub fn extend_text_drag(&mut self, drag: TextDrag, x: f64, y: f64) -> bool {
        if drag.version != self.version {
            return false;
        }
        // A drag into another cell chooses the cells between, as in Hangul.
        let pressed = match drag.anchor {
            PointerPosition::Cell(CellTextPosition { paragraph: at, .. }) => Some((at.table, CellCoordinate { row: at.row, column: at.column })),
            PointerPosition::CellBlock(table, cell) => Some((table, cell)),
            _ => None,
        };
        if let Some(changed) = pressed.and_then(|(table, cell)| self.drag_cell_block(table, cell, x, y)) {
            return changed;
        }
        match drag.anchor {
            PointerPosition::Body { anchor, page } => self.body_hit(x, y).and_then(|caret| {
                let displayed = self.page()?.index;
                if displayed == page {
                    return self.set_pointer_selection(caret, anchor);
                }
                if self.editor.caret_rect(self.version, caret).ok()?.page_index != displayed {
                    return None;
                }
                self.set_body_selection(caret, anchor, true)
            }),
            // A drag may run across the paragraphs of its cell (12-16).
            PointerPosition::Cell(anchor) => self.cell_hit(x, y).filter(|caret| {
                let (from, to) = (caret.paragraph, anchor.paragraph);
                from.table == to.table && from.row == to.row && from.column == to.column
            }).and_then(|caret| {
                let before = (self.cell_focus, self.cell_span());
                self.set_cell_span(caret, anchor)?;
                Some(before != (self.cell_focus, self.cell_span()))
            }),
            PointerPosition::CellBlock(..) | PointerPosition::CellView | PointerPosition::Picture => None,
        }.unwrap_or(false)
    }

    /// The cell block from `anchor` to the cell at (`x`, `y`) of the same body table, once the
    /// pointer left `anchor`; whether it is another block than before.
    fn drag_cell_block(&mut self, table: TableAddress, anchor: CellCoordinate, x: f64, y: f64) -> Option<bool> {
        let page = self.page()?;
        let region = page.table_cell_at(x, y).or_else(|| page.merged_cell_at(x, y)).filter(|region| region.table == table)?;
        let focus = CellCoordinate { row: region.row, column: region.column };
        let path = CellTablePath::new(table, &[]).ok()?;
        let before = self.active_cell_view().filter(|view| view.path == path).map(|view| view.location)
            .filter(|location| matches!(location, CellViewLocation::Block { .. }));
        if focus == anchor && before.is_none() {
            return None;
        }
        let location = CellViewLocation::Block { anchor, focus };
        if before == Some(location) {
            return Some(false);
        }
        self.set_cell_view(path, location)?;
        Some(true)
    }

    pub(crate) fn scroll_body_drag_edge(
        &mut self, drag: TextDrag, direction: PageDirection, view: &mut View,
        viewport: (f32, f32), pointer_x: f32,
    ) -> bool {
        let PointerPosition::Body { anchor, .. } = drag.anchor else { return false };
        if drag.version != self.version || self.selection.is_read_only()
            || self.selection.anchor().unwrap_or(self.caret) != anchor
            || self.cell_focus.is_some() || self.cell_view.is_some() || self.merged_cell.is_some()
        {
            return false;
        }
        let Some(page) = self.page() else { return false };
        let displayed = page.index;
        let mut scrolled = *view;
        let (width, height) = viewport;
        let steps = match direction {
            PageDirection::Previous => -0.5,
            PageDirection::Next => 0.5,
        };
        scrolled.scroll(0.0, steps, width, height, self.sheet());
        let edge = self.body_drag_edge_hit(page, anchor, scrolled, viewport, pointer_x, direction);
        let selection_changed = edge.filter(|at| *at != self.caret)
            .and_then(|at| self.set_body_selection(at, anchor, true)) == Some(true);
        if scrolled != *view {
            *view = scrolled;
            return true;
        }
        if selection_changed {
            return true;
        }
        if edge != Some(self.caret) {
            return false;
        }

        let (adjacent, entry) = match direction {
            PageDirection::Previous => (displayed.checked_sub(1), PageDirection::Next),
            PageDirection::Next => (displayed.checked_add(1), PageDirection::Previous),
        };
        let Some(adjacent) = adjacent.filter(|next| self.page_count().is_ok_and(|count| *next < count))
            else { return false };
        let Ok(page) = document_page(&self.editor, self.version, adjacent) else { return false };
        scrolled.scroll_to_vertical_edge(entry, width, height, page_sheet(&page));
        let Some(caret) = self.body_drag_edge_hit(&page, anchor, scrolled, viewport, pointer_x, entry)
            else { return false };
        if self.set_body_selection(caret, anchor, true) != Some(true) {
            return false;
        }
        *view = scrolled;
        true
    }

    fn body_drag_edge_hit(
        &self, page: &DocumentPage, anchor: TextPosition, view: View, (width, height): (f32, f32),
        pointer_x: f32, edge: PageDirection,
    ) -> Option<TextPosition> {
        let sheet = page_sheet(page);
        let projected = view.page(width, height, sheet);
        let top = f64::from((-projected.top / projected.zoom).max(0.0));
        let bottom = f64::from(((height - crate::hangul_chrome::bottom_height() - projected.top) / projected.zoom).min(sheet.height));
        let left = f64::from((-projected.left / projected.zoom).max(0.0));
        let right = f64::from(((width - projected.left) / projected.zoom).min(sheet.width));
        let pointer_x = f64::from((pointer_x - projected.left) / projected.zoom);
        let edge_y = match edge {
            PageDirection::Previous => top,
            PageDirection::Next => bottom,
        };
        let mut samples: Vec<_> = page.text.iter().filter_map(|run| {
            let bounds = run.bounds;
            let (x0, x1) = (bounds.x.max(left), (bounds.x + bounds.width).min(right));
            let (y0, y1) = (bounds.y.max(top), (bounds.y + bounds.height).min(bottom));
            if run.text.is_empty() || x0 >= x1 || y0 >= y1 {
                return None;
            }
            // Keep the sample inside the run and the viewport even at a clipped edge.
            let inset = ((x1 - x0) / 4.0).min(0.01);
            let x = pointer_x.clamp(x0 + inset, x1 - inset);
            let y = (y0 + y1) / 2.0;
            Some((x, y, y0, y1))
        }).collect();
        samples.sort_unstable_by(|a, b| (a.1 - edge_y).abs().total_cmp(&(b.1 - edge_y).abs())
            .then_with(|| (a.0 - pointer_x).abs().total_cmp(&(b.0 - pointer_x).abs())));
        samples.into_iter().find_map(|(x, y, y0, y1)| {
            let at = self.editor.hit_test_body(self.version, page.index, x, y).ok()??;
            if at.paragraph.section != anchor.paragraph.section {
                return None;
            }
            let rect = self.editor.caret_rect(self.version, at).ok()?;
            (rect.page_index == page.index && rect.y < y1 && rect.y + rect.height > y0).then_some(at)
        })
    }

    pub(crate) fn cell_endnote_read_cell(&self, x: f64, y: f64) -> Option<CellParagraph> {
        let page = self.page()?;
        let mut matching = page.table_cells.iter().filter(|region| {
            let bounds = region.bounds;
            x >= bounds.x && x < bounds.x + bounds.width
                && y >= bounds.y && y < bounds.y + bounds.height
        });
        let region = matching.next()?;
        matching.next().is_none().then_some(CellParagraph {
            table: region.table, row: region.row, column: region.column, paragraph: 0,
        })
    }

    pub(crate) fn read_cell_endnote_at(
        &self, x: f64, y: f64, expected: CellParagraph,
    ) -> Option<(jueony_editor_native::DirectCellEndnoteAddress, String)> {
        let page = self.page()?;
        let resolver = self.editor.cell_view_resolver(self.version).ok()?;
        let source = resolver.read_direct_cell_endnote(page.index, x, y, expected)?;
        Some((source.address, source.text.to_owned()))
    }

    fn body_hit(&self, x: f64, y: f64) -> Option<TextPosition> {
        let page_index = self.page.as_ref()?.index;
        self.editor.hit_test_body(self.version, page_index, x, y).ok().flatten()
    }

    /// N009: the one direct table cell under (x, y) on the shown page whose paragraph holds a
    /// stored table formula, with the page index.
    fn stored_formula_cell_at(&self, x: f64, y: f64) -> Option<(u32, CellParagraph)> {
        let page = self.page()?;
        let mut regions = page.table_cells.iter().filter(|region| {
            let bounds = region.bounds;
            x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
        });
        let region = regions.next()?;
        if regions.next().is_some() {
            return None;
        }
        let cell = CellParagraph { table: region.table, row: region.row, column: region.column, paragraph: 0 };
        self.editor.stored_formula_parts(self.version, cell)?;
        Some((page.index, cell))
    }

    /// N009: the stored formula cell a click selected, while that selection is still the current
    /// one: the same revision and page, no cell caret or cell view, and the body caret parked at
    /// the table where the click put it.
    pub(crate) fn selected_stored_formula_cell(&self) -> Option<CellParagraph> {
        let (version, page, cell) = self.stored_formula_cell?;
        let parked = TextPosition { paragraph: cell.table.anchor, byte: 0 };
        (version == self.version && self.page()?.index == page && self.cell_focus.is_none()
            && self.active_cell_view().is_none() && self.caret == parked
            && self.editor.stored_formula_parts(version, cell).is_some())
            .then_some(cell)
    }

    fn cell_hit(&self, x: f64, y: f64) -> Option<CellTextPosition> {
        let page = self.page.as_ref()?;
        // A merged cell takes the caret as any cell (Hangul 2024, 12-17); one holding what the
        // caret cannot stand in is still chosen as a whole.
        page.table_cell_at(x, y).or_else(|| page.merged_cell_at(x, y))?;
        self.editor.hit_test_cell(self.version, page.index, x, y).ok().flatten()
    }

    fn nested_cell_input_field_at(&self, x: f64, y: f64) -> Option<CellViewFocus> {
        let page = self.page()?;
        if !page.tables.iter().any(|rect| {
            x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
        }) {
            return None;
        }
        let resolver = self.editor.cell_view_resolver(self.version).ok()?;
        let (path, field, byte, caret) = resolver.nested_input_field_hit(page.index, x, y)?;
        let owner = field.address.paragraph;
        let location = CellViewLocation::Caret {
            cell: CellCoordinate { row: owner.row, column: owner.column },
            paragraph: owner.paragraph.try_into().ok()?,
            byte: field.bytes.start.checked_add(byte)?.try_into().ok()?,
        };
        Some(CellViewFocus {
            version: self.version, path, location, text_anchor: None, page: page.index, caret: Some(caret), block: Vec::new(),
            input_field: Some(CellInputFieldFocus { token: Arc::new(()), address: field.address, range: (byte, byte) }),
        })
    }

    fn nested_cell_hit(&self, x: f64, y: f64) -> Option<(CellTablePath, CellViewLocation, BodyCaretRect)> {
        let page = self.page()?;
        if !page.tables.iter().any(|rect| {
            x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
        }) {
            return None;
        }
        self.editor.cell_view_resolver(self.version).ok()?.hit(page.index, x, y)
            .filter(|(path, location, _)| {
                if !path.owners().is_empty() {
                    return true;
                }
                let CellViewLocation::Caret { cell, .. } = *location else { return false };
                self.editor.cell_paragraph(self.version, CellParagraph {
                    table: path.root(), row: cell.row, column: cell.column, paragraph: 1,
                }).is_ok()
            })
    }

    fn set_pointer_selection(&mut self, caret: TextPosition, anchor: TextPosition) -> Option<bool> {
        self.set_body_selection(caret, anchor, false)
    }

    fn set_body_selection(&mut self, caret: TextPosition, anchor: TextPosition, follow_caret: bool) -> Option<bool> {
        self.stored_formula_cell = None;
        self.clear_rectangle_focus();
        self.text_box_focus = None;
        self.picture_focus = None;
        self.clear_picture_pair_focus();
        self.equation_focus = None;
        let text = self.editor.paragraph(self.version, caret.paragraph).ok()?;
        let anchor_text = self.editor.paragraph(self.version, anchor.paragraph).ok()?;
        let selection = BodySelection::between_paragraphs(caret, text, anchor, anchor_text).ok()?;
        let page = if follow_caret || caret.paragraph != anchor.paragraph {
            // A paragraph that only holds a table or picture may have no caret of its own.
            self.editor.caret_rect(self.version, caret).ok().map(|rect| rect.page_index)
                .or_else(|| self.page().map(|page| page.index).filter(|_| caret.paragraph != anchor.paragraph))
        } else {
            None
        };
        let overlay = if caret.paragraph != anchor.paragraph {
            let span = selection.span(caret).ok()??;
            let page = page?;
            if !follow_caret && self.editor.caret_rect(self.version, anchor).is_ok_and(|rect| rect.page_index != page) {
                return None;
            }
            let fragments = self.editor.body_span_fragments(self.version, page, span.start, span.end).ok()?;
            Some((self.version, page, fragments))
        } else {
            None
        };
        if let Some(page) = page.filter(|index| follow_caret && self.page().map(|page| page.index) != Some(*index)) {
            self.page = Some(document_page(&self.editor, self.version, page).ok()?);
        }
        let changed = self.cell_focus.take().is_some() || self.caret != caret || self.selection.anchor() != selection.anchor();
        self.caret = caret;
        self.selection = selection;
        self.read_only_body_span = None;
        self.body_span_overlay = overlay;
        self.merged_cell = None;
        self.cell_view = None;
        self.notice = None;
        self.cancel_pending_input();
        Some(changed)
    }

    pub(crate) fn has_body_span(&self) -> bool {
        self.selection.is_read_only() || self.selection.anchor().is_some_and(|anchor| anchor.paragraph != self.caret.paragraph)
    }

    pub(crate) fn body_span_fragments(&self) -> std::borrow::Cow<'_, [jueony_editor_native::CellSearchFragment]> {
        use std::borrow::Cow;

        if self.has_read_only_body_span() {
            return Cow::Borrowed(self.current_read_only_body_span().map_or(&[], |span| span.fragments.as_slice()));
        }
        let Some((_, cached_page, fragments)) = self.body_span_overlay.as_ref()
            .filter(|(version, _, _)| *version == self.version && self.has_body_span()) else {
            return Cow::Borrowed(&[]);
        };
        let Some(page) = self.page().map(|page| page.index) else { return Cow::Borrowed(&[]) };
        if page == *cached_page {
            return Cow::Borrowed(fragments);
        }
        let Ok(Some(span)) = self.selection.span(self.caret) else { return Cow::Borrowed(&[]) };
        Cow::Owned(self.editor.body_span_fragments(self.version, page, span.start, span.end).unwrap_or_default())
    }

    fn set_cell_selection(&mut self, caret: CellTextPosition, anchor: usize) -> Option<bool> {
        self.stored_formula_cell = None;
        self.clear_rectangle_focus();
        self.text_box_focus = None;
        self.picture_focus = None;
        self.clear_picture_pair_focus();
        self.equation_focus = None;
        let text = self.editor.cell_paragraph(self.version, caret.paragraph).ok()?;
        self.merged_cell = None;
        self.cell_view = None;
        let range = text_span(caret.byte, Some(anchor), text).ok()?;
        let next = CellFocus { caret, anchor: range.map(|_| anchor) };
        let changed = self.cell_focus != Some(next) || self.cell_span.is_some();
        self.cell_focus = Some(next);
        self.cell_span = None;
        self.selection.clear();
        self.notice = None;
        self.cancel_pending_input();
        Some(changed)
    }

    pub(crate) fn cell_has_focus(&self) -> bool {
        self.cell_focus.is_some()
    }

    fn active_cell_view(&self) -> Option<&CellViewFocus> {
        self.cell_view.as_ref().filter(|focus| focus.version == self.version && self.page().is_some_and(|page| page.index == focus.page))
    }

    pub(crate) fn cell_input_field_view(&self) -> Option<(CellInputFieldFocus, &str)> {
        let focus = self.active_cell_view()?.input_field.as_ref()?;
        let field = self.selected_cell_input_field(focus)?;
        Some((focus.clone(), field.value))
    }

    pub(crate) fn cell_input_field_path(&self) -> Option<&CellTablePath> {
        let view = self.active_cell_view()?;
        view.input_field.as_ref()?;
        Some(&view.path)
    }

    pub(crate) fn selected_cell_input_field(
        &self, opened: &CellInputFieldFocus,
    ) -> Option<jueony_editor_native::field_editing::CellInputField<'_>> {
        let view = self.active_cell_view()?;
        let current = view.input_field.as_ref()?;
        if !Arc::ptr_eq(&opened.token, &current.token) {
            return None;
        }
        if view.path.owners().is_empty() {
            self.editor.cell_input_field(self.version, current.address).ok()
        } else {
            self.editor.cell_view_resolver(self.version).ok()?.nested_input_field(&view.path, current.address)
        }
    }

    pub(crate) fn clear_cell_input_field_focus(&mut self) {
        if let Some(focus) = self.cell_view.as_mut() {
            focus.input_field = None;
        }
    }

    pub(crate) fn capture_cell_input_field_view(
        &mut self, opened: &CellInputFieldFocus, original: &str, range: (usize, usize),
    ) -> bool {
        let Some(field) = self.selected_cell_input_field(opened) else { return false };
        if field.value != original
            || !field.value.is_char_boundary(range.0) || !field.value.is_char_boundary(range.1)
        {
            return false;
        }
        if let Some(field) = self.cell_view.as_mut().and_then(|focus| focus.input_field.as_mut()) {
            field.range = range;
        }
        true
    }

    pub(crate) fn cell_view_active(&self) -> bool { self.active_cell_view().is_some() }

    /// The merged cell chosen as a whole (one whose content the caret cannot stand in, or one
    /// just merged), or the merged cell the cell caret is in: Hangul 2024 gives a merged cell
    /// the caret as any cell (12-17), and its cell commands work on it there.
    pub(crate) fn selected_merged_cell(&self) -> Option<CellParagraph> {
        self.chosen_merged_cell().or_else(|| self.caret_merged_cell())
    }

    /// The merged cell chosen as a whole, with no caret in it.
    pub(crate) fn chosen_merged_cell(&self) -> Option<CellParagraph> {
        self.merged_cell.filter(|(version, _)| *version == self.version).map(|(_, cell)| cell)
    }

    /// The merged cell (named by its first row and column) the cell caret stands in.
    pub(crate) fn caret_merged_cell(&self) -> Option<CellParagraph> {
        let at = self.cell_focus.filter(|_| !self.cell_view_active() && self.merged_cell.is_none())?.caret.paragraph;
        self.page()?.merged_cells.iter()
            .any(|region| region.table == at.table && (region.row, region.column) == (at.row, at.column))
            .then_some(CellParagraph { paragraph: 0, ..at })
    }

    pub(crate) fn cell_view_overlay(&self) -> (Option<BodyCaretRect>, &[jueony_editor_native::PageRect]) {
        self.active_cell_view().map_or((None, &[]), |focus| (focus.caret, focus.block.as_slice()))
    }

    fn publish_cell_view(&mut self, focus: CellViewFocus) -> Option<()> {
        let page = document_page(&self.editor, self.version, focus.page).ok()?;
        let anchor = TextPosition { paragraph: focus.path.root().anchor, byte: 0 };
        self.set_pointer_selection(anchor, anchor)?;
        self.page = Some(page);
        self.cell_view = Some(focus);
        Some(())
    }

    pub(crate) fn current_cell_audit(
        &self,
    ) -> Result<(jueony_editor_native::layout_audit::LayoutAuditReport,
                 jueony_editor_native::layout_audit::projected_cells::Report), DocumentError> {
        use jueony_editor_native::layout_audit::{audit_layout, projected_cells};
        let page = self.page().ok_or(DocumentError::InvalidPageRange)?.index;
        let checked = audit_layout(&self.editor, self.version, page..page + 1)
            .map_err(|_| DocumentError::InvalidPageRange)?;
        let report = projected_cells::audit(&self.editor, &checked)?;
        Ok((checked, report))
    }

    pub(crate) fn audit_source(&self) -> AuditSource {
        AuditSource { editor: self.editor.review_identity(), file: self.file_path().map(Path::to_owned) }
    }

    pub(crate) fn caption_audit_point(
        &self, checked: &jueony_editor_native::layout_audit::LayoutAuditReport,
        source: &AuditSource, caption: &(u32, jueony_editor_native::layout_audit::projected_cells::RightCaption),
    ) -> Option<(f32, f32)> {
        let report = self.current_audit_for_navigation(checked, source, caption.0)?;
        report.right_captions.contains(caption).then_some((caption.1.bounds.x as f32, caption.1.bounds.y as f32))
    }

    pub(crate) fn text_box_audit_point(
        &self, checked: &jueony_editor_native::layout_audit::LayoutAuditReport,
        source: &AuditSource, text_box: &(u32, jueony_editor_native::layout_audit::projected_cells::RightTextBox),
    ) -> Option<(f32, f32)> {
        let report = self.current_audit_for_navigation(checked, source, text_box.0)?;
        report.right_text_boxes.contains(text_box).then_some((text_box.1.bounds.x as f32, text_box.1.bounds.y as f32))
    }

    pub(crate) fn repeated_title_audit_point(
        &self, checked: &jueony_editor_native::layout_audit::LayoutAuditReport, source: &AuditSource,
        issue: &jueony_editor_native::layout_audit::projected_cells::Issue,
    ) -> Option<(f32, f32)> {
        use jueony_editor_native::layout_audit::projected_cells::Kind;
        let Kind::RepeatedTitleOutside { bounds } = issue.kind else { return None; };
        let report = self.current_audit_for_navigation(checked, source, issue.page_index)?;
        report.issues.contains(issue).then_some((bounds.x as f32, bounds.y as f32))
    }

    fn current_audit_for_navigation(
        &self, checked: &jueony_editor_native::layout_audit::LayoutAuditReport, source: &AuditSource, page: u32,
    ) -> Option<jueony_editor_native::layout_audit::projected_cells::Report> {
        if checked.version != self.version || !Arc::ptr_eq(&source.editor, &self.editor.review_identity())
            || source.file.as_deref() != self.file_path()
            || self.page()?.index != page
            || !matches!(self.view_source(), Ok(_) | Err(FileError::NoFileBinding))
        {
            return None;
        }
        jueony_editor_native::layout_audit::projected_cells::audit(&self.editor, checked).ok()
    }

    pub(crate) fn follow_cell_audit(
        &mut self, checked: &jueony_editor_native::layout_audit::LayoutAuditReport,
        issue: &jueony_editor_native::layout_audit::projected_cells::Issue,
    ) -> bool {
        if checked.version != self.version {
            return false;
        }
        let Ok(Some((path, location, caret))) =
            jueony_editor_native::layout_audit::projected_cells::caret_target(&self.editor, checked, issue)
        else { return false };
        self.publish_cell_view(CellViewFocus {
            version: self.version, path, location, text_anchor: None, page: caret.page_index, caret: Some(caret), block: Vec::new(),
            input_field: None,
        }).is_some()
    }

    fn set_cell_view(&mut self, path: CellTablePath, location: CellViewLocation) -> Option<()> {
        let version = self.version;
        let resolver = self.editor.cell_view_resolver(version).ok()?;
        if let CellViewLocation::Caret { cell, paragraph, byte } = location {
            if path.owners().is_empty() {
                let caret = CellTextPosition {
                    paragraph: CellParagraph { table: path.root(), row: cell.row, column: cell.column, paragraph: paragraph as usize },
                    byte: byte as usize,
                };
                if let Ok(rect) = self.editor.cell_caret_rect(version, caret) {
                    let page = document_page(&self.editor, version, rect.page_index).ok()?;
                    self.set_cell_selection(caret, caret.byte)?;
                    self.page = Some(page);
                    return Some(());
                }
            }
        }
        let (page, caret, block) = match location {
            CellViewLocation::Caret { .. } => {
                let caret = resolver.caret(&path, location)?;
                (caret.page_index, Some(caret), Vec::new())
            }
            CellViewLocation::Block { anchor, focus } => {
                let (page, bounds) = resolver.block(&path, anchor, focus)?;
                (page, None, bounds)
            }
        };
        self.publish_cell_view(CellViewFocus { version, path, location, text_anchor: None, page, caret, block, input_field: None })
    }

    /// 셀 내용 지우기 (Ctrl+E or Delete on a cell block): every cell of the block in a top-level
    /// table keeps its paragraphs but loses their text, as Hangul leaves them empty. Returns
    /// whether a cell changed.
    pub(crate) fn clear_cell_block(&mut self) -> Result<bool, DocumentError> {
        if let Ok(changed) = self.clear_table_block() {
            return Ok(changed);
        }
        let (path, location) = self.cell_view_location().ok_or(DocumentError::Unsupported)?;
        let CellViewLocation::Block { anchor, focus } = location else { return Err(DocumentError::Unsupported) };
        if !path.owners().is_empty() {
            return Err(DocumentError::Unsupported);
        }
        let table = path.root();
        let mut version = self.version;
        for row in anchor.row.min(focus.row)..=anchor.row.max(focus.row) {
            for column in anchor.column.min(focus.column)..=anchor.column.max(focus.column) {
                for paragraph in 0.. {
                    let address = CellParagraph { table, row, column, paragraph };
                    let Ok(text) = self.editor.cell_paragraph(version, address) else { break };
                    if text.is_empty() {
                        continue;
                    }
                    let length = text.len();
                    version = self.editor.replace_cell_text(ReplaceCellText {
                        version, range: CellTextRange { paragraph: address, bytes: 0..length }, replacement: "",
                    })?.version;
                }
            }
        }
        if version == self.version {
            return Ok(false);
        }
        self.refresh_formatted_body(version);
        self.set_cell_view(path, location);
        Ok(true)
    }

    /// Ctrl+Enter on a cell block of a top-level table: a row goes in below the block's last
    /// row and the block stays, as in Hangul.
    pub(crate) fn insert_row_below_cell_block(&mut self) -> bool {
        let Some((path, CellViewLocation::Block { anchor, focus })) = self.cell_view_location() else { return false };
        if !path.owners().is_empty() {
            return false;
        }
        if self.insert_table_strips(true, true, 1).is_ok() {
            return true;
        }
        let bottom = CellCoordinate { row: anchor.row.max(focus.row), column: focus.column };
        if self.set_cell_view(path, CellViewLocation::Caret { cell: bottom, paragraph: 0, byte: 0 }).is_none() {
            return false;
        }
        let before = self.version;
        self.insert_table_row(true);
        let grew = self.version != before;
        // The table's address can move with the edit, so the block is taken again from the caret.
        if let Some(table) = self.cell_focus.map(|cell| cell.caret.paragraph.table) {
            if let Ok(path) = CellTablePath::new(table, &[]) {
                self.set_cell_view(path, CellViewLocation::Block { anchor, focus });
            }
        }
        grew
    }

    /// Ctrl+Backspace on a cell block of a top-level table: every row the block spans goes, and
    /// the caret stays in the first column of the block at the row that follows, as in Hangul.
    pub(crate) fn delete_cell_block_rows(&mut self) -> bool {
        let Some((path, CellViewLocation::Block { anchor, focus })) = self.cell_view_location() else { return false };
        if !path.owners().is_empty() {
            return false;
        }
        if self.delete_table_strips(true).is_ok() {
            return true;
        }
        let top = CellCoordinate { row: anchor.row.min(focus.row), column: anchor.column.min(focus.column) };
        if self.set_cell_view(path, CellViewLocation::Caret { cell: top, paragraph: 0, byte: 0 }).is_none() {
            return false;
        }
        let start = self.version;
        for _ in top.row..=anchor.row.max(focus.row) {
            let before = self.version;
            self.delete_table_strip(true);
            if self.version == before {
                break;
            }
        }
        self.version != start
    }

    /// F5: a cell block of the caret's cell, whose arrows move it; on it again, a block whose
    /// arrows widen it; once more, the whole table (Hangul 2024). Esc ends it.
    pub(crate) fn press_cell_block(&mut self) -> bool {
        let Some((path, CellViewLocation::Block { anchor, focus })) = self.cell_view_location() else {
            return self.toggle_cell_block();
        };
        if !self.cell_block_widens && anchor == focus {
            self.cell_block_widens = true;
            return true;
        }
        let corner = |preview: &Self, from: CellCoordinate, step: i32| {
            let mut cell = from;
            for (dx, dy) in [(step, 0), (0, step)] {
                while let Some(next) = preview.step_block_focus(&path, cell, dx, dy).filter(|next| *next != cell) {
                    cell = next;
                }
            }
            cell
        };
        let (first, last) = (corner(self, anchor, -1), corner(self, focus, 1));
        self.set_cell_view(path, CellViewLocation::Block { anchor: first, focus: last }).is_some()
    }

    pub(crate) fn toggle_cell_block(&mut self) -> bool {
        self.block_selection = None;
        self.cell_block_widens = false;
        let Some((path, location)) = self.cell_view_location() else { return false };
        let location = match location {
            CellViewLocation::Caret { cell, .. } => CellViewLocation::Block { anchor: cell, focus: cell },
            CellViewLocation::Block { focus, .. } => CellViewLocation::Caret { cell: focus, paragraph: 0, byte: 0 },
        };
        self.set_cell_view(path, location).is_some()
    }

    pub(crate) fn can_edit_direct_cell_block_focus(&self) -> bool {
        self.direct_cell_block_edit_location().is_some()
    }

    pub(crate) fn edit_direct_cell_block_focus(&mut self) {
        if let Some((path, caret)) = self.direct_cell_block_edit_location() {
            self.set_cell_view(path, caret);
        }
    }

    fn direct_cell_block_edit_location(&self) -> Option<(CellTablePath, CellViewLocation)> {
        let (path, location) = self.cell_view_location()?;
        let CellViewLocation::Block { focus, .. } = location else { return None; };
        if !path.owners().is_empty() { return None; }
        let cell = CellParagraph {
            table: path.root(), row: focus.row, column: focus.column, paragraph: 0,
        };
        self.editor.cell_paragraph(self.version, cell).ok()?;
        let rect = self.editor.cell_caret_rect(self.version, CellTextPosition { paragraph: cell, byte: 0 }).ok()?;
        (self.page()?.index == rect.page_index).then_some((path, CellViewLocation::Caret {
            cell: focus, paragraph: 0, byte: 0,
        }))
    }

    pub(crate) fn move_cell_view(&mut self, dx: i32, dy: i32) {
        self.move_cell_view_with_selection(dx, dy, false);
    }

    fn move_cell_view_with_selection(&mut self, dx: i32, dy: i32, extend: bool) {
        let Some(focus) = self.active_cell_view() else { return };
        let path = focus.path.clone();
        let mut text_anchor = None;
        let next = match focus.location {
            CellViewLocation::Block { anchor, focus } => {
                let Some(next) = self.step_block_focus(&path, focus, dx, dy) else { return };
                let moves = anchor == focus && !extend && !self.cell_block_widens;
                CellViewLocation::Block { anchor: if moves { next } else { anchor }, focus: next }
            }
            CellViewLocation::Caret { cell, paragraph, byte } => {
                if dx == 0 { return; }
                if extend {
                    text_anchor = Some(focus.text_anchor.unwrap_or(byte));
                    if focus.text_anchor.is_none() {
                        // Started on a 각주/미주 mark's back side, the block leaves the mark (12-18).
                        let after = self.nested_note_side() == Some(true);
                        self.nested_block_after_mark = after.then_some((self.version, byte));
                    }
                } else if self.step_across_nested_overlap(dx > 0) || self.step_across_nested_note(dx > 0) {
                    // A 글자 겹치기 is crossed in two steps, as in the body (12-17), and so is a
                    // 각주/미주 mark (12-18).
                    return;
                }
                let Some(resolver) = self.editor.cell_view_resolver(self.version).ok() else { return };
                let Some(text) = resolver.cell_paragraph(&path, cell, paragraph) else { return };
                let byte = byte as usize;
                let next = if dx < 0 {
                    text.get(..byte).and_then(|prefix| prefix.char_indices().next_back().map(|(at, _)| at))
                } else {
                    text.get(byte..).and_then(|suffix| suffix.chars().next().map(|ch| byte + ch.len_utf8()))
                };
                let Some(byte) = next.and_then(|byte| byte.try_into().ok()) else { return };
                CellViewLocation::Caret { cell, paragraph, byte }
            }
        };
        if let Some(anchor) = text_anchor {
            self.set_nested_text_selection(path, next, anchor);
        } else if self.set_cell_view(path, next).is_some() && matches!(next, CellViewLocation::Caret { .. }) {
            // → arriving where a 글자 겹치기 or a 각주/미주 mark is stops in front of it, ← after it.
            self.set_nested_overlap_side(dx < 0);
            self.set_nested_note_side(dx < 0);
        }
    }

    pub(crate) fn extend_cell_view(&mut self, dx: i32, dy: i32) {
        self.move_cell_view_with_selection(dx, dy, true);
    }

    fn cell_view_location(&self) -> Option<(CellTablePath, CellViewLocation)> {
        if let Some(focus) = self.active_cell_view() {
            return Some((focus.path.clone(), focus.location));
        }
        let caret = self.cell_focus?.caret;
        let address = caret.paragraph;
        let path = CellTablePath::new(address.table, &[]).ok()?;
        Some((path, CellViewLocation::Caret {
            cell: CellCoordinate { row: address.row, column: address.column },
            paragraph: address.paragraph.try_into().ok()?, byte: caret.byte.try_into().ok()?,
        }))
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn cell_caret_coordinate_for_test(&self) -> Option<CellCoordinate> {
        match self.cell_view_location()?.1 {
            CellViewLocation::Caret { cell, .. } => Some(cell),
            CellViewLocation::Block { .. } => None,
        }
    }

    pub(crate) fn capture_cell_view(&self, fingerprint: CellDocumentFingerprint) -> Option<StoredCellSelection> {
        if self.has_unsaved_changes() { return None; }
        let (path, location) = self.cell_view_location()?;
        let resolver = self.editor.cell_view_resolver(self.version).ok()?;
        StoredCellSelection::capture(fingerprint, path, location, &resolver).ok()
    }

    pub(crate) fn restore_cell_view(&mut self, fingerprint: CellDocumentFingerprint, saved: &StoredCellSelection) {
        let validated = self.editor.cell_view_resolver(self.version).ok().and_then(|resolver| {
            saved.restore(fingerprint, &resolver).ok().map(|(path, location)| (path.clone(), location))
        });
        if let Some((path, location)) = validated {
            self.set_cell_view(path, location);
        }
    }

    pub(crate) fn table_fill_selection(&self, minimum_distance: u16) -> Option<TableFillSelection> {
        let selected = self.active_cell_view()?;
        let CellViewLocation::Block { anchor, focus } = selected.location else { return None };
        let rows = anchor.row.abs_diff(focus.row);
        let columns = anchor.column.abs_diff(focus.column);
        if !selected.path.owners().is_empty() || (rows == 0) == (columns == 0)
            || !(minimum_distance..1000).contains(&rows.max(columns))
        {
            return None;
        }
        let first = CellParagraph {
            table: selected.path.root(), row: anchor.row, column: anchor.column, paragraph: 0,
        };
        Some(TableFillSelection {
            version: self.version, page: selected.page, first, through: (focus.row, focus.column),
        })
    }

    /// A straight block is offered by its shape, and the review reports a bad seed.
    /// A rectangle continues every row from its own seeds, so it is offered only when
    /// the whole rectangle has a valid plan. An empty row or a value past the range keeps it off.
    pub(crate) fn can_fill_table(&self, kind: TableFillKind) -> bool {
        self.table_fill_selection(kind.minimum_distance()).is_some()
            || (self.manual_fill_grid_selection(kind).is_some() && self.preview_manual_table_fill(kind).is_ok())
            || self.nested_fill_selection(kind).is_some()
    }

    pub(crate) fn manual_fill_grid_selection(&self, kind: TableFillKind) -> Option<TableFillSelection> {
        self.table_fill_grid_selection().filter(|selection| {
            selection.first.column.abs_diff(selection.through.1) >= kind.minimum_distance()
        })
    }

    fn table_fill_grid_selection(&self) -> Option<TableFillSelection> {
        let selected = self.active_cell_view()?;
        let CellViewLocation::Block { anchor, focus } = selected.location else { return None };
        let rows = usize::from(anchor.row.abs_diff(focus.row)) + 1;
        let columns = usize::from(anchor.column.abs_diff(focus.column)) + 1;
        let count = rows.checked_mul(columns)?;
        let page = self.page()?;
        if !selected.path.owners().is_empty() || rows == 1 || columns == 1 || count > 200
            || selected.block.len() != count || page.index != selected.page
        {
            return None;
        }
        let table = selected.path.root();
        let row_range = anchor.row.min(focus.row)..=anchor.row.max(focus.row);
        let column_range = anchor.column.min(focus.column)..=anchor.column.max(focus.column);
        let mut cells = std::collections::BTreeSet::new();
        for cell in page.table_cells.iter().filter(|cell| {
            cell.table == table && row_range.contains(&cell.row) && column_range.contains(&cell.column)
        }) {
            if !cells.insert((cell.row, cell.column)) { return None; }
        }
        if cells.len() != count { return None; }
        Some(TableFillSelection {
            version: self.version, page: selected.page,
            first: CellParagraph { table, row: anchor.row, column: anchor.column, paragraph: 0 },
            through: (focus.row, focus.column),
        })
    }

    pub(crate) fn preview_manual_table_fill(&self, kind: TableFillKind) -> Result<TableFillPreview, DocumentError> {
        if let Some((selection, first)) = self.nested_fill_selection(kind) {
            return self.preview_nested_table_fill(kind, selection, first);
        }
        let Some(selection) = self.manual_fill_grid_selection(kind) else { return self.preview_table_fill(kind); };
        let values = match kind {
            TableFillKind::Integers => self.editor.preview_table_integers(selection.version, selection.first, selection.through),
            TableFillKind::Dates(step) => self.editor.preview_table_date_grid(selection.version, selection.top_left(), selection.bottom_right(), step),
            TableFillKind::Copies => self.editor.preview_table_copies(selection.version, selection.first, selection.through),
        }?;
        Ok(TableFillPreview { kind, editor: self.editor.review_identity(), selection, values, nested: None })
    }

    pub(crate) fn preview_table_fill(&self, kind: TableFillKind) -> Result<TableFillPreview, DocumentError> {
        let selection = self.table_fill_selection(kind.minimum_distance()).ok_or(DocumentError::InvalidRange)?;
        let TableFillSelection { version, first, through, .. } = selection;
        let values = match kind {
            TableFillKind::Integers => self.editor.preview_table_integers(version, first, through),
            TableFillKind::Dates(step) => self.editor.preview_table_dates(version, first, through, step),
            TableFillKind::Copies => self.editor.preview_table_copies(version, first, through),
        }?;
        Ok(TableFillPreview { kind, editor: self.editor.review_identity(), selection, values, nested: None })
    }

    pub(crate) fn apply_table_fill(&mut self, proposal: TableFillPreview) -> Result<bool, DocumentError> {
        if proposal.nested.is_some() {
            return self.apply_nested_table_fill(proposal);
        }
        let current = if proposal.selection.is_grid() { self.manual_fill_grid_selection(proposal.kind) }
            else { self.table_fill_selection(proposal.kind.minimum_distance()) };
        if !Arc::ptr_eq(&proposal.editor, &self.editor.review_identity()) || current != Some(proposal.selection)
        {
            return Err(DocumentError::StaleVersion);
        }
        let TableFillSelection { version, first, through, .. } = proposal.selection;
        let view = self.active_cell_view().map(|view| (view.path.clone(), view.location));
        let (version, changed_cells) = match proposal.kind {
            TableFillKind::Integers => {
                let receipt = self.editor.fill_table_integers(version, first, through)?;
                (receipt.version, receipt.changed_cells)
            }
            TableFillKind::Dates(step) => {
                let edit = if proposal.selection.is_grid() {
                    TableValueEdit::FillDateGrid {
                        top_left: proposal.selection.top_left(), bottom_right: proposal.selection.bottom_right(), step,
                    }
                } else {
                    TableValueEdit::FillDates { seed: first, through, step }
                };
                let receipt = self.editor.edit_table_values(version, edit)?;
                let TableValueOutcome::DatesFilled(changed) = receipt.outcome else {
                    return Err(DocumentError::EngineFailure);
                };
                (receipt.version, changed)
            }
            TableFillKind::Copies => {
                let receipt = self.editor.edit_table_values(version, TableValueEdit::FillCopies { first, through })?;
                let TableValueOutcome::CopiesFilled(changed) = receipt.outcome else {
                    return Err(DocumentError::EngineFailure);
                };
                (receipt.version, changed)
            }
        };
        if changed_cells == 0 {
            return Ok(false);
        }
        let caret = TextPosition { paragraph: first.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        if let Some((path, location)) = view {
            self.set_cell_view(path, location);
        }
        Ok(true)
    }

    pub(crate) fn mark_table_merge_start(&mut self) {
        let Some(cell) = self.cell_focus else {
            return self.show_notice("병합할 첫 셀을 선택하세요.");
        };
        self.merge_start = Some((self.version, cell.caret.paragraph));
        self.show_notice("같은 표의 끝 셀을 선택한 뒤 셀 병합을 실행하세요.");
    }

    fn agent_rectangle_merge_context(&self, tab: u64) -> Result<crate::agent_review::RectangleMergeContext, AgentEditError> {
        let Some((table, TableSpanEdit::Merge { start: (0, 0), end })) = self.table_span_request(false) else {
            return Err(AgentEditError::ChangedContext);
        };
        if self.page().map(|page| page.index) != Some(0) {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(crate::agent_review::RectangleMergeContext {
            tab, version: self.version, format: self.preferred_format(), end,
            owner: CellParagraph { table, row: 0, column: 0, paragraph: 0 },
        })
    }

    pub(crate) fn capture_agent_rectangle_merge(&self, tab: u64) -> Result<crate::agent_review::RectangleMergeTarget, AgentEditError> {
        crate::agent_review::RectangleMergeTarget::capture(&self.editor, self.agent_rectangle_merge_context(tab)?)
    }

    pub(crate) fn check_agent_rectangle_merge(&self, tab: u64, target: &crate::agent_review::RectangleMergeTarget) -> Result<(), AgentEditError> {
        target.verify(&self.editor, self.agent_rectangle_merge_context(tab)?)
    }

    pub(crate) fn propose_agent_rectangle_merge(&self, tab: u64, target: crate::agent_review::RectangleMergeTarget)
        -> Result<(crate::agent_review::RectangleMergeReview, crate::agent_review::AgentReviewText), AgentEditError>
    {
        target.propose(&self.editor, self.agent_rectangle_merge_context(tab)?)
    }

    pub(crate) fn apply_agent_rectangle_merge(&mut self, tab: u64, approved: crate::agent_review::ApprovedRectangleMerge)
        -> Result<(), AgentEditError>
    {
        let context = self.agent_rectangle_merge_context(tab)?;
        let version = approved.apply(&mut self.editor, context)?;
        let caret = TextPosition { paragraph: context.owner.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(())
    }

    fn table_span_request(&self, split: bool) -> Option<(TableAddress, TableSpanEdit)> {
        if split {
            // 셀 나누기 with the caret in a merged cell splits it (12-17).
            if let Some(cell) = self.caret_merged_cell() {
                return Some((cell.table, TableSpanEdit::Split { cell: (cell.row, cell.column) }));
            }
            let (version, cell) = self.merged_cell?;
            let visible = self.page.as_ref()?.merged_cells.iter().any(|region| {
                region.table == cell.table && (region.row, region.column) == (cell.row, cell.column)
            });
            return (version == self.version && visible && self.caret.paragraph == cell.table.anchor
                && self.cell_focus.is_none()).then_some((
                    cell.table, TableSpanEdit::Split { cell: (cell.row, cell.column) },
                ));
        }
        let (version, anchor) = self.merge_start?;
        let focus = self.cell_focus?.caret.paragraph;
        if version != self.version || anchor.table != focus.table
            || (anchor.row, anchor.column) == (focus.row, focus.column) {
            return None;
        }
        let start = (anchor.row.min(focus.row), anchor.column.min(focus.column));
        let end = (anchor.row.max(focus.row), anchor.column.max(focus.column));
        Some((focus.table, TableSpanEdit::Merge { start, end }))
    }

    pub(crate) fn can_edit_table_span(&self, split: bool) -> bool {
        if let Some((path, edit)) = self.nested_table_span_request(split) {
            return self.editor.can_edit_nested_table_span(self.version, path, edit);
        }
        if let Some((path, edit)) = self.direct_block_span_request(split) {
            return self.editor.can_edit_table_span(self.version, path.root(), edit);
        }
        self.table_span_request(split).is_some_and(|(table, edit)| self.editor.can_edit_table_span(self.version, table, edit))
    }

    pub(crate) fn body_cell_subdivision_target(&self) -> Option<(DocumentVersion, CellTextPosition)> {
        self.subdivision_target_in_format(DocumentFormat::Hwpx)
    }

    fn subdivision_target_in_format(&self, format: DocumentFormat) -> Option<(DocumentVersion, CellTextPosition)> {
        let focus = self.cell_focus?;
        (self.preferred_format() == format && focus.anchor.is_none() && focus.caret.paragraph.paragraph == 0)
            .then_some((self.version, focus.caret))
    }

    pub(crate) fn capture_hwp_subdivision_selection(
        &self, scope: crate::agent_review::agent_cell_subdivision::SubdivisionScope,
    ) -> Result<crate::agent_review::agent_cell_subdivision::SubdivisionSelection, AgentEditError> {
        let target = self.subdivision_target_in_format(DocumentFormat::Hwp).ok_or(AgentEditError::ProtectedRange)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        if self.file_path().is_none() {
            return Err(AgentEditError::SourceUnavailable);
        }
        crate::agent_review::agent_cell_subdivision::SubdivisionSelection::capture_in_format(
            &self.editor, target, page, Some(scope), DocumentFormat::Hwp,
        )
    }

    pub(crate) fn capture_hwp_subdivision(
        &self, scope: crate::agent_review::agent_cell_subdivision::SubdivisionScope, rows: u16, columns: u16,
    ) -> Result<crate::agent_review::SubdivisionTarget, AgentEditError> {
        let target = self.capture_hwp_subdivision_selection(scope)?.hwp_subdivision(rows, columns)?;
        target.check_supported(&self.editor, self.version)?;
        Ok(target)
    }

    pub(crate) fn capture_agent_subdivision(&self, rows: u16, columns: u16) -> Result<crate::agent_review::SubdivisionTarget, AgentEditError> {
        let target = self.body_cell_subdivision_target().ok_or(AgentEditError::ProtectedRange)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        crate::agent_review::SubdivisionTarget::capture(&self.editor, target, page, rows, columns)
    }

    pub(crate) fn capture_supported_agent_subdivision(
        &self, rows: u16, columns: u16,
    ) -> Result<crate::agent_review::SubdivisionTarget, AgentEditError> {
        let target = self.capture_agent_subdivision(rows, columns)?;
        target.check_supported(&self.editor, self.version)?;
        Ok(target)
    }

    pub(crate) fn capture_agent_thirds(
        &self, scope: crate::agent_review::agent_cell_subdivision::SubdivisionScope, rows: u16, columns: u16,
    ) -> Result<crate::agent_review::SubdivisionTarget, AgentEditError> {
        let target = self.body_cell_subdivision_target().ok_or(AgentEditError::ProtectedRange)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        if self.file_path().is_none() {
            return Err(AgentEditError::SourceUnavailable);
        }
        let sealed = crate::agent_review::SubdivisionTarget::capture_thirds(&self.editor, target, page, scope, rows, columns)?;
        sealed.check_supported(&self.editor, self.version)?;
        Ok(sealed)
    }

    pub(crate) fn capture_agent_subdivision_selection(
        &self, scope: crate::agent_review::agent_cell_subdivision::SubdivisionScope,
    ) -> Result<crate::agent_review::agent_cell_subdivision::SubdivisionSelection, AgentEditError> {
        use crate::agent_review::agent_cell_subdivision::SubdivisionSelection;
        if self.preferred_format() == DocumentFormat::Hwp {
            return self.capture_hwp_subdivision_selection(scope);
        }
        let target = self.body_cell_subdivision_target().ok_or(AgentEditError::ProtectedRange)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        if self.file_path().is_none() {
            return Err(AgentEditError::SourceUnavailable);
        }
        SubdivisionSelection::capture(&self.editor, target, page, Some(scope))
    }

    pub(crate) fn prepare_agent_bounded_subdivision(
        &self, selection: crate::agent_review::agent_cell_subdivision::SubdivisionSelection, rows: u16, columns: u16,
    ) -> Result<crate::agent_review::SubdivisionTarget, AgentEditError> {
        let target = selection.bounded_grid(rows, columns)?;
        self.verify_agent_subdivision_target(&target)?;
        target.check_supported(&self.editor, self.version)?;
        Ok(target)
    }

    /// N005: seals the selected plain body cell without a grid, for the model to choose one.
    /// A copy of the document must accept some split of the cell before anything is sent.
    pub(crate) fn capture_agent_chosen_subdivision(
        &self, scope: crate::agent_review::agent_cell_subdivision::SubdivisionScope,
    ) -> Result<crate::agent_review::agent_cell_subdivision::SubdivisionSelection, AgentEditError> {
        let selection = self.capture_agent_subdivision_selection(scope)?;
        selection.check_splittable(&self.editor, self.version)?;
        Ok(selection)
    }

    /// The sealed cell is still the selected cell of the same document version, page and source.
    pub(crate) fn verify_agent_subdivision_selection(
        &self, selection: &crate::agent_review::agent_cell_subdivision::SubdivisionSelection,
    ) -> Result<(), AgentEditError> {
        let target = self.subdivision_target_in_format(selection.format()).ok_or(AgentEditError::ChangedContext)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        selection.verify(&self.editor, target, page)
    }

    /// N005: binds the model's grid to the sealed cell. The review then runs the copy dry run.
    pub(crate) fn prepare_agent_chosen_subdivision(
        &self, selection: crate::agent_review::agent_cell_subdivision::SubdivisionSelection, rows: u16, columns: u16,
    ) -> Result<crate::agent_review::SubdivisionTarget, AgentEditError> {
        let target = selection.chosen_grid(rows, columns)?;
        self.verify_agent_subdivision_target(&target)?;
        Ok(target)
    }

    pub(crate) fn verify_agent_subdivision_target(
        &self, sealed: &crate::agent_review::SubdivisionTarget,
    ) -> Result<(), AgentEditError> {
        let target = self.subdivision_target_in_format(sealed.format()).ok_or(AgentEditError::ChangedContext)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        sealed.verify(&self.editor, target, page)
    }

    pub(crate) fn propose_agent_subdivision(
        &self, sealed: crate::agent_review::SubdivisionTarget, calls: Option<&[crate::agent_review::SubdivisionCall]>,
    ) -> Result<(crate::agent_review::SubdivisionReview, crate::agent_review::AgentReviewText), AgentEditError> {
        let target = self.subdivision_target_in_format(sealed.format()).ok_or(AgentEditError::ChangedContext)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        sealed.propose(&self.editor, target, page, calls)
    }

    pub(crate) fn apply_agent_subdivision(&mut self, approved: crate::agent_review::ApprovedSubdivision) -> Result<(), AgentEditError> {
        let target = self.subdivision_target_in_format(approved.format()).ok_or(AgentEditError::ChangedContext)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        let (rows, columns) = approved.checked_dimensions(&self.editor, target, page)?;
        self.subdivide_selected_body_cell(target, rows, columns).map_err(AgentEditError::Engine)
    }

    pub(crate) fn apply_manual_hwp_subdivision(
        &mut self, selection: crate::agent_review::agent_cell_subdivision::SubdivisionSelection, rows: u16, columns: u16,
    ) -> Result<(), AgentEditError> {
        let sealed = selection.hwp_subdivision(rows, columns)?;
        self.verify_agent_subdivision_target(&sealed)?;
        let target = self.subdivision_target_in_format(DocumentFormat::Hwp).ok_or(AgentEditError::ChangedContext)?;
        self.subdivide_selected_body_cell(target, rows, columns).map_err(AgentEditError::Engine)
    }

    pub(crate) fn subdivide_selected_body_cell(
        &mut self, target: (DocumentVersion, CellTextPosition), rows: u16, columns: u16,
    ) -> Result<(), DocumentError> {
        let format = self.preferred_format();
        if format == DocumentFormat::Hwp && !crate::agent_review::agent_cell_subdivision::supports_hwp_subdivision(rows, columns) {
            return Err(DocumentError::Unsupported);
        }
        if self.subdivision_target_in_format(format) != Some(target) {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.subdivide_body_cell(target.0, target.1.paragraph, rows, columns)?;
        let caret = TextPosition { paragraph: target.1.paragraph.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(())
    }

    pub(crate) fn edit_table_span(&mut self, split: bool) {
        if let Some((path, edit)) = self.nested_table_span_request(split) {
            let path = path.clone();
            let Ok(version) = self.editor.edit_nested_table_span(self.version, &path, edit) else {
                return self.show_notice("현재 중첩 표의 셀을 병합하거나 나눌 수 없습니다.");
            };
            let (row, column) = match edit {
                TableSpanEdit::Merge { start, .. } => start,
                TableSpanEdit::Split { cell } => cell,
            };
            let caret = TextPosition { paragraph: path.root().anchor, byte: 0 };
            self.apply_edit(Ok(EditReceipt { version, caret }));
            let cell = CellCoordinate { row, column };
            self.set_cell_view(path, CellViewLocation::Block { anchor: cell, focus: cell });
            return;
        }
        if let Some((path, edit)) = self.direct_block_span_request(split) {
            return self.apply_direct_block_span(path, edit);
        }
        let Some((table, edit)) = self.table_span_request(split) else {
            return self.show_notice("편집할 셀 또는 병합 범위를 선택하세요.");
        };
        let Ok(version) = self.editor.edit_table_span(self.version, table, edit) else {
            return self.show_notice("현재 표의 셀을 병합하거나 나눌 수 없습니다.");
        };
        self.merge_start = None;
        let caret = TextPosition { paragraph: table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        self.merged_cell = match edit {
            TableSpanEdit::Merge { start: (row, column), .. } => Some((
                version, CellParagraph { table, row, column, paragraph: 0 },
            )),
            TableSpanEdit::Split { .. } => None,
        };
    }

    fn nested_table_span_request(&self, split: bool) -> Option<(&CellTablePath, TableSpanEdit)> {
        let focus = self.active_cell_view()?;
        if focus.path.owners().len() != 1 {
            return None;
        }
        let edit = match (split, focus.location) {
            (true, CellViewLocation::Caret { cell, .. }) => TableSpanEdit::Split { cell: (cell.row, cell.column) },
            (true, CellViewLocation::Block { anchor, focus }) if anchor == focus => {
                TableSpanEdit::Split { cell: (anchor.row, anchor.column) }
            }
            (false, CellViewLocation::Block { anchor, focus }) if anchor.row == focus.row && anchor.column != focus.column => {
                TableSpanEdit::Merge {
                    start: (anchor.row, anchor.column.min(focus.column)),
                    end: (anchor.row, anchor.column.max(focus.column)),
                }
            }
            _ => return None,
        };
        Some((&focus.path, edit))
    }

    pub(crate) fn move_table_cell(&mut self, backwards: bool) {
        let Some(source) = self.cell_focus.map(|cell| cell.caret.paragraph) else { return };
        let Some(page) = self.page.as_ref() else { return };
        let current = (source.row, source.column);
        let same_table = page.table_cells.iter().chain(&page.merged_cells).filter(|cell| cell.table == source.table);
        let candidate = if backwards {
            same_table.filter(|cell| (cell.row, cell.column) < current).max_by_key(|cell| (cell.row, cell.column))
        } else {
            same_table.filter(|cell| (cell.row, cell.column) > current).min_by_key(|cell| (cell.row, cell.column))
        };
        let Some(target) = candidate else {
            return self.show_notice(if backwards { "이 쪽에서 표의 첫 셀입니다." } else { "이 쪽에서 표의 마지막 셀입니다." });
        };
        let paragraph = CellParagraph { row: target.row, column: target.column, paragraph: 0, ..source };
        let caret = CellTextPosition { paragraph, byte: 0 };
        if self.editor.cell_caret_rect(self.version, caret).is_ok_and(|geometry| geometry.page_index == page.index) {
            self.set_cell_selection(caret, 0);
        } else {
            self.show_notice("다음 표 셀의 편집 위치를 확인할 수 없습니다.");
        }
    }

    pub(crate) fn insert_table_row(&mut self, below: bool) {
        let Some(caret) = self.cell_focus.map(|cell| cell.caret) else {
            return self.insert_strip_or_say(true, below);
        };
        let address = caret.paragraph;
        let Some(next_row) = address.row.checked_add(1) else {
            return self.show_notice("표 행을 더 넣을 수 없습니다.");
        };
        let row = if below { next_row } else { address.row };
        if !matches!(self.view_source(), Ok(_) | Err(FileError::NoFileBinding)) {
            return self.show_notice("디스크의 원본 파일이 바뀌어 행을 넣지 않았습니다.");
        }
        let (version, table) = match self.editor.insert_table_row(self.version, address.table, row) {
            Ok(receipt) => (receipt.version, receipt.table),
            // A merged table keeps every span through its verified grid edit.
            Err(DocumentError::Unsupported) => match self.editor.edit_merged_table_grid(
                self.version, address.table, jueony_editor_native::MergedTableEdit::InsertRow { index: row },
            ) {
                Ok((version, _)) => (version, address.table),
                Err(_) => return self.insert_strip_or_say(true, below),
            },
            Err(_) => return self.insert_strip_or_say(true, below),
        };
        let paragraph = CellParagraph {
            table, row: if below { address.row } else { next_row }, ..address
        };
        self.finish_table_structure(version, CellTextPosition { paragraph, ..caret }, "표에 빈 행을 넣었습니다.");
    }

    pub(crate) fn insert_table_column(&mut self, side: TableColumnSide) {
        let Some(caret) = self.cell_focus.map(|cell| cell.caret) else {
            return self.insert_strip_or_say(false, side == TableColumnSide::Right);
        };
        let source = caret.paragraph;
        if !matches!(self.view_source(), Ok(_) | Err(FileError::NoFileBinding)) {
            return self.show_notice("디스크의 원본 파일이 바뀌어 열을 넣지 않았습니다.");
        }
        let (version, table, inserted_column) = match self.editor.insert_table_column(self.version, source.table, source.column, side) {
            Ok(receipt) => (receipt.version, receipt.table, receipt.inserted_column),
            Err(DocumentError::TableColumnWouldChangeLayout) => {
                return self.insert_strip_or_say(false, side == TableColumnSide::Right);
            }
            // A merged table keeps every span through its verified grid edit.
            Err(DocumentError::Unsupported) => {
                let index = source.column.saturating_add(u16::from(side == TableColumnSide::Right));
                match self.editor.edit_merged_table_grid(
                    self.version, source.table, jueony_editor_native::MergedTableEdit::InsertColumn { index },
                ) {
                    Ok((version, _)) => (version, source.table, index),
                    Err(_) => return self.insert_strip_or_say(false, side == TableColumnSide::Right),
                }
            }
            Err(_) => return self.insert_strip_or_say(false, side == TableColumnSide::Right),
        };
        let paragraph = CellParagraph {
            table,
            column: source.column + u16::from(inserted_column <= source.column),
            ..source
        };
        self.finish_table_structure(version, CellTextPosition { paragraph, ..caret }, "표에 빈 열을 넣었습니다.");
    }

    fn finish_table_structure(&mut self, version: DocumentVersion, caret: CellTextPosition, notice: &str) {
        if self.editor.cell_caret_rect(version, caret).is_ok() {
            self.publish_cell_caret(version, caret);
        } else {
            let caret = TextPosition { paragraph: caret.paragraph.table.anchor, byte: 0 };
            self.apply_edit(Ok(EditReceipt { version, caret }));
        }
        if self.page.is_some() {
            self.show_notice(notice);
        }
    }

    fn selected_bytes(&self) -> Result<Option<Range<usize>>, DocumentError> {
        if self.cell_focus.is_some() {
            return Ok(None);
        }
        let text = self.editor.paragraph(self.version, self.caret.paragraph)?;
        self.selection.range(self.caret, text).map(|range| range.map(|range| range.bytes))
            .map_err(|_| DocumentError::InvalidRange)
    }

    fn active_byte(&self) -> usize {
        self.cell_focus.map_or(self.caret.byte, |cell| cell.caret.byte)
    }

    fn active_selection(&self) -> Result<Option<Range<usize>>, DocumentError> {
        if self.cell_view_active() {
            return Err(DocumentError::Unsupported);
        }
        if self.cell_focus.is_none() {
            return self.selected_bytes();
        }
        let snapshot = self.text_snapshot()?;
        text_span(snapshot.caret, snapshot.anchor, snapshot.text).map_err(|_| DocumentError::InvalidRange)
    }

    pub(crate) fn toggle_character_format(&mut self, command: CharacterCommand) {
        if self.toggle_block_format(command) {
            return;
        }
        if self.story_format_target().is_some() {
            return self.toggle_story_character(command);
        }
        // With nothing selected Hangul switches the format for the text typed next at the caret.
        let empty = matches!(self.selected_bytes(), Ok(None)) || matches!(self.selected_bytes(), Ok(Some(ref bytes)) if bytes.is_empty());
        if empty && self.cell_focus.is_none() {
            if let Ok(target) = self.character_shape_target() {
                let mut after = target.shape.clone();
                match command {
                    CharacterCommand::Bold => after.bold = !after.bold,
                    CharacterCommand::Italic => after.italic = !after.italic,
                    CharacterCommand::Underline => after.underline = !after.underline,
                }
                return self.apply_character_shape(&target, &after);
            }
        }
        let bytes = match self.selected_bytes() {
            Ok(Some(bytes)) => bytes,
            _ => return self.show_notice("서식을 바꿀 한 문단의 본문을 선택하세요."),
        };
        let range = TextRange { paragraph: self.caret.paragraph, bytes };
        let start = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
        let result = match command {
            CharacterCommand::Underline => self.editor.body_underline_at(self.version, start).and_then(|style| match style {
                BodyUnderline::Off => self.editor.set_body_underline(self.version, range, true),
                BodyUnderline::Single => self.editor.set_body_underline(self.version, range, false),
                BodyUnderline::Other => Err(DocumentError::Unsupported),
            }),
            CharacterCommand::Bold => self.editor.body_character_format_at(self.version, start).and_then(|style| {
                let weight = match style.weight {
                    FontWeight::Bold => FontWeight::Regular,
                    FontWeight::Regular => FontWeight::Bold,
                };
                let format = CharacterFormat { weight: Some(weight), ..CharacterFormat::default() };
                self.editor.set_body_character_format(FormatBodyText { version: self.version, range, format })
            }),
            CharacterCommand::Italic => self.editor.body_character_format_at(self.version, start).and_then(|style| {
                let slant = match style.slant {
                    FontSlant::Italic => FontSlant::Upright,
                    FontSlant::Upright => FontSlant::Italic,
                };
                let format = CharacterFormat { slant: Some(slant), ..CharacterFormat::default() };
                self.editor.set_body_character_format(FormatBodyText { version: self.version, range, format })
            }),
        };
        match result {
            Ok(version) => self.refresh_formatted_body(version),
            Err(_) => self.toggle_story_character(command),
        }
    }

    pub(crate) fn align_body_paragraph(&mut self, alignment: ParagraphAlignment) {
        let change = jueony_editor_native::text_format::ParagraphChange { alignment: Some(alignment), ..Default::default() };
        // Hangul 2024 (12-22): 왼쪽·가운데·오른쪽 정렬 also set the 한글 줄 나눔 기준 to 어절
        // (breakNonLatinWord BREAK_WORD); 양쪽·배분·나눔 정렬 leave it.
        if matches!(alignment, ParagraphAlignment::Left | ParagraphAlignment::Center | ParagraphAlignment::Right)
            && self.story_format_target().is_none()
            && let Ok(breaking) = self.editor.paragraph_breaking(self.version, self.caret.paragraph)
            && !breaking.korean_by_word
        {
            let after = jueony_editor_native::ParagraphBreaking { korean_by_word: true, ..breaking };
            self.change_paragraphs(jueony_editor_native::text_format::ParagraphChange { breaking: Some((breaking, after)), ..change });
            return;
        }
        if self.story_format_target().is_some() {
            self.change_paragraphs(change);
            return;
        }
        if self.align_block(alignment) {
            return;
        }
        match self.editor.set_paragraph_alignment(self.version, self.caret.paragraph, alignment) {
            Ok(version) if version != self.version => self.refresh_formatted_body(version),
            Ok(_) => self.show_notice("현재 문단에 같은 정렬이 적용되어 있습니다."),
            Err(_) => {
                self.change_paragraphs(change);
            }
        }
    }

    pub(crate) fn indent_body_first_line(&mut self) {
        self.apply_body_paragraph_measure(
            |geometry| { geometry.indent = 2000; Ok(()) },
            "현재 문단의 첫 줄은 이미 10pt 들여쓰기 상태입니다.",
            "현재 문단의 첫 줄 들여쓰기를 바꿀 수 없습니다.",
        );
    }

    pub(crate) fn space_after_body_paragraph(&mut self) {
        self.apply_body_paragraph_measure(
            |geometry| { geometry.spacing_after = 1200; Ok(()) },
            "현재 문단 뒤에 이미 6pt 간격이 적용되어 있습니다.",
            "현재 문단 뒤 간격을 바꿀 수 없습니다.",
        );
    }

    pub(crate) fn adjust_body_paragraph_measure(&mut self, left: i32, right: i32, indent: i32) {
        if (self.cell_focus.is_some() || self.cell_view_active() || self.text_box_focus.is_some() || self.chosen_merged_cell().is_some())
            && self.story_format_target().is_some()
        {
            self.change_paragraphs(jueony_editor_native::text_format::ParagraphChange {
                measure_step: (left, right, indent), ..Default::default()
            });
            return;
        }
        if self.block_selection_active() || self.has_picture_focus() || self.has_rectangle_focus()
            || self.equation_focus.is_some() || self.text_box_focus.is_some() || self.merged_cell.is_some()
            || self.pending_high_surrogate.is_some()
        {
            return;
        }
        const LIMIT: i32 = 999 * 200;
        let adjust = |value: &mut i32, delta: i32, minimum: i32| {
            if delta != 0 {
                if !(minimum..=LIMIT).contains(value) {
                    return Err(DocumentError::Unsupported);
                }
                *value = value.saturating_add(delta).clamp(minimum, LIMIT);
            }
            Ok(())
        };
        let adjust_geometry = |geometry: &mut jueony_editor_native::ParagraphGeometry| {
            // Hangul lets a paragraph reach past the page margins, so margins go below zero too.
            adjust(&mut geometry.margin_left, left, -LIMIT)?;
            adjust(&mut geometry.margin_right, right, -LIMIT)?;
            adjust(&mut geometry.indent, indent, -LIMIT)
        };
        if self.has_body_span() && (left != 0 || right != 0 || indent != 0)
            && self.cell_focus.is_none() && !self.cell_view_active()
        {
            let anchor = self.selection.anchor().unwrap_or(self.caret);
            let result = (|| {
                let span = self.selection.span(self.caret).map_err(|_| DocumentError::InvalidRange)?
                    .ok_or(DocumentError::InvalidRange)?;
                let first = span.start.paragraph;
                let last = span.end.paragraph;
                if first.section != last.section || first.index >= last.index || span.end.byte == 0
                {
                    return Err(DocumentError::InvalidRange);
                }
                self.editor.body_span_plain_text(self.version, span.start, span.end)?;
                let measure = |paragraph| -> Result<_, DocumentError> {
                    let mut geometry = self.editor.paragraph_geometry(self.version, paragraph)?;
                    adjust_geometry(&mut geometry)?;
                    Ok(geometry)
                };
                let geometries = (first.index..=last.index)
                    .map(|index| measure(Paragraph { index, ..first }))
                    .collect::<Result<Vec<_>, _>>()?;
                self.editor.set_contiguous_paragraph_geometries(self.version, first, &geometries)
            })();
            match result {
                Ok(version) if version != self.version => {
                    self.refresh_formatted_body(version);
                    if self.set_body_selection(self.caret, anchor, true).is_none()
                        || self.body_span_fragments().is_empty()
                    {
                        self.selection.clear();
                        self.body_span_overlay = None;
                        self.show_notice("문단 서식을 적용했습니다. 선택 위치를 다시 표시할 수 없습니다.");
                    }
                }
                Ok(_) => self.show_notice("현재 문단의 위치가 조절 한계에 있습니다."),
                // Over tables, objects or sections each paragraph steps from its own measure.
                Err(_) => {
                    self.change_paragraphs(jueony_editor_native::text_format::ParagraphChange {
                        measure_step: (left, right, indent), ..Default::default()
                    });
                }
            }
            return;
        }
        self.apply_body_paragraph_measure(
            adjust_geometry,
            "현재 문단의 위치가 조절 한계에 있습니다.",
            "현재 문단의 여백 또는 첫 줄 위치를 바꿀 수 없습니다.",
        );
    }

    fn apply_body_paragraph_measure(
        &mut self, update: impl FnOnce(&mut jueony_editor_native::ParagraphGeometry) -> Result<(), DocumentError>,
        unchanged_notice: &str, failure_notice: &str,
    ) {
        if let Some(target) = self.story_format_target() {
            let Ok(before) = self.look_at(&target).map(|look| look.geometry) else { return self.show_notice(failure_notice) };
            let mut after = before;
            if update(&mut after).is_err() {
                return self.show_notice(failure_notice);
            }
            if after == before {
                return self.show_notice(unchanged_notice);
            }
            self.change_paragraphs(jueony_editor_native::text_format::ParagraphChange { geometry: Some((before, after)), ..Default::default() });
            return;
        }
        if self.cell_focus.is_some() || self.cell_view_active() || self.selected_bytes().is_err() {
            return self.show_notice("서식을 바꿀 일반 본문 문단에 캐럿을 놓거나 본문을 선택하세요.");
        }
        let paragraph = self.caret.paragraph;
        let result = self.editor.paragraph_geometry(self.version, paragraph).and_then(|mut geometry| {
            // Paragraph distances are stored in 1/14400 inch, or 200 units per point.
            update(&mut geometry)?;
            self.editor.set_paragraph_geometry(self.version, paragraph, geometry)
        });
        match result {
            Ok(version) if version != self.version => self.refresh_formatted_body(version),
            Ok(_) => self.show_notice(unchanged_notice),
            Err(_) => self.show_notice(failure_notice),
        }
    }

    /// Basic bullet characters `paragraph` could gain; none where it cannot take one.
    pub(crate) fn editor_new_bullets(&self, version: DocumentVersion, paragraph: Paragraph) -> Vec<char> {
        self.editor.new_basic_bullet_characters(version, paragraph).unwrap_or_default()
    }

    /// The bullets the document defines, by id.
    pub(crate) fn bullet_declarations(&self, version: DocumentVersion) -> Result<Vec<(u16, char)>, DocumentError> {
        self.editor.paragraph_bullet_declarations(version)
    }

    pub(crate) fn basic_bullet_target(&self) -> Result<(Paragraph, Vec<char>), DocumentError> {
        let (version, paragraph, _) = self.bullet_target()?;
        Ok((paragraph, self.editor.new_basic_bullet_characters(version, paragraph)?))
    }

    pub(crate) fn create_basic_bullet(&mut self, paragraph: Paragraph, character: char) -> Result<(), DocumentError> {
        let (version, _) = self.editor.create_basic_bullet(self.version, paragraph, character)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn paragraph_decoration_target(&self, border: bool) -> Result<(Paragraph, Option<[u8; 3]>), DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.has_body_span() {
            return Err(DocumentError::Unsupported);
        }
        let paragraph = self.caret.paragraph;
        let color = if border {
            self.editor.paragraph_solid_border(self.version, paragraph)?
        } else {
            self.editor.paragraph_solid_background(self.version, paragraph)?
        };
        Ok((paragraph, color))
    }

    /// Stores or removes the caret paragraph's solid border or background, for 문단 모양's
    /// 테두리/배경 tab. Leaves the document alone when it already has that value.
    pub(crate) fn store_paragraph_decoration(&mut self, color: Option<[u8; 3]>, border: bool) -> Result<(), DocumentError> {
        let (paragraph, current) = self.paragraph_decoration_target(border)?;
        if current == color {
            return Ok(());
        }
        let updated = match (color, border) {
            (Some(color), _) => return self.set_paragraph_decoration(paragraph, color, border),
            (None, true) => self.editor.clear_paragraph_solid_border(self.version, paragraph)?,
            (None, false) => self.editor.clear_paragraph_solid_background(self.version, paragraph)?,
        };
        if updated != self.version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    /// The caret paragraph's 테두리/배경, for 문단 모양.
    pub(crate) fn paragraph_frame_target(&self) -> Result<(Paragraph, jueony_editor_native::ParagraphFrame), DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.has_body_span() {
            return Err(DocumentError::Unsupported);
        }
        let paragraph = self.caret.paragraph;
        Ok((paragraph, self.editor.paragraph_frame(self.version, paragraph)?))
    }

    /// Gives the caret paragraph this 테두리/배경; leaves it alone when it already has it.
    pub(crate) fn store_paragraph_frame(&mut self, frame: jueony_editor_native::ParagraphFrame) -> Result<(), DocumentError> {
        let (paragraph, current) = self.paragraph_frame_target()?;
        if current == frame {
            return Ok(());
        }
        let updated = self.editor.set_paragraph_frame(self.version, paragraph, frame)?;
        if updated != self.version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    pub(crate) fn set_paragraph_decoration(&mut self, paragraph: Paragraph, color: [u8; 3], border: bool) -> Result<(), DocumentError> {
        let updated = if border {
            self.editor.set_paragraph_solid_border(self.version, paragraph, color)?
        } else {
            self.editor.set_paragraph_solid_background(self.version, paragraph, color)?
        };
        if updated != self.version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    pub(crate) fn bullet_target(&self) -> Result<(DocumentVersion, Paragraph, Option<u16>), DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.has_body_span() {
            return Err(DocumentError::Unsupported);
        }
        let paragraph = self.caret.paragraph;
        Ok((self.version, paragraph, self.editor.paragraph_bullet(self.version, paragraph)?))
    }

    pub(crate) fn bullet_choices(&self, version: DocumentVersion) -> Result<Vec<(u16, String)>, DocumentError> {
        let mut choices = vec![(0, "글머리표 해제".to_owned())];
        choices.extend(self.editor.paragraph_bullet_declarations(version)?.into_iter()
            .map(|(id, mark)| (id, format!("{} 글머리표", crate::bullet_dialog::bullet_glyph(mark)))));
        Ok(choices)
    }

    pub(crate) fn apply_bullet(
        &mut self, version: DocumentVersion, paragraph: Paragraph, id: Option<u16>,
    ) -> Result<(), DocumentError> {
        if self.bullet_target().map(|(current, at, _)| (current, at)) != Ok((version, paragraph)) {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.set_paragraph_bullet(version, paragraph, id)?;
        if updated != version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    pub(crate) fn current_paragraph_numbering(
        &self,
    ) -> Result<(DocumentVersion, Paragraph, Option<jueony_editor_native::ParagraphNumbering>, u16), DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.has_body_span() {
            return Err(DocumentError::Unsupported);
        }
        let paragraph = self.caret.paragraph;
        let numbering = self.editor.paragraph_numbering(self.version, paragraph)?;
        let definitions = self.editor.paragraph_numbering_definition_count(self.version)?;
        Ok((self.version, paragraph, numbering, definitions))
    }

    pub(crate) fn apply_paragraph_numbering(
        &mut self, version: DocumentVersion, paragraph: Paragraph,
        numbering: Option<jueony_editor_native::ParagraphNumbering>,
    ) -> Result<(), DocumentError> {
        if self.current_paragraph_numbering().map(|(current, target, _, _)| (current, target))
            != Ok((version, paragraph))
        {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.set_paragraph_numbering(version, paragraph, numbering)?;
        if updated != version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    pub(crate) fn basic_numbering_target(&self) -> Option<Paragraph> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.has_body_span() {
            return None;
        }
        let paragraph = self.caret.paragraph;
        self.editor.basic_numbering_is_supported(self.version, paragraph).ok()?.then_some(paragraph)
    }

    pub(crate) fn create_basic_numbering(
        &mut self, paragraph: Paragraph, numbering: jueony_editor_native::BasicNumbering,
    ) -> Result<(), DocumentError> {
        let (updated, _) = self.editor.create_basic_numbering(self.version, paragraph, numbering)?;
        self.refresh_formatted_body(updated);
        Ok(())
    }

    pub(crate) fn cloneable_basic_numberings(&self) -> Result<Vec<u16>, DocumentError> {
        self.editor.cloneable_basic_numberings(self.version)
    }

    pub(crate) fn clone_basic_numbering(
        &mut self, paragraph: Paragraph, source: u16, level: u8,
    ) -> Result<(), DocumentError> {
        let (version, _) = self.editor.clone_basic_numbering(self.version, paragraph, source, level)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn current_paragraph_outline(
        &self,
    ) -> Result<(Paragraph, jueony_editor_native::ParagraphOutline), DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.has_body_span() {
            return Err(DocumentError::Unsupported);
        }
        let paragraph = self.caret.paragraph;
        Ok((paragraph, self.editor.paragraph_outline(self.version, paragraph)?))
    }

    pub(crate) fn apply_paragraph_outline(&mut self, paragraph: Paragraph, level: Option<u8>) -> Result<(), DocumentError> {
        let updated = self.editor.set_paragraph_outline(self.version, paragraph, level)?;
        if updated != self.version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    pub(crate) fn current_paragraph_tabs(
        &self,
    ) -> Result<(DocumentVersion, Paragraph, jueony_editor_native::ParagraphTabs), DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() {
            return Err(DocumentError::Unsupported);
        }
        let paragraph = self.caret.paragraph;
        Ok((self.version, paragraph, self.editor.paragraph_tabs(self.version, paragraph)?))
    }

    pub(crate) fn apply_paragraph_tabs(
        &mut self, version: DocumentVersion, paragraph: Paragraph, tabs: jueony_editor_native::ParagraphTabs,
    ) -> Result<(), DocumentError> {
        if self.version != version || self.caret.paragraph != paragraph
            || self.cell_focus.is_some() || self.cell_view_active()
        {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.set_paragraph_tabs(version, paragraph, tabs)?;
        if updated != version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    fn refresh_formatted_body(&mut self, version: DocumentVersion) {
        self.version = version;
        let current = self.page().map_or(0, |page| page.index);
        let index = self.editor.caret_rect(version, self.caret).map_or(current, |rect| rect.page_index);
        self.page = document_page(&self.editor, version, index).ok();
        self.notice = self.page.is_none().then(|| "쪽 표시를 갱신하지 못했습니다.".to_owned());
    }

    pub fn find_body(&mut self, query: &str, direction: FindDirection) -> Option<[BodyCaretRect; 2]> {
        let found = match self.editor.find_body_text(self.version, query) {
            Ok(found) => found,
            Err(_) => {
                self.show_notice("본문을 검색하지 못했습니다.");
                return None;
            }
        };
        let count = found.ranges.len();
        if count == 0 {
            self.show_notice("본문에 일치하는 문구가 없습니다.");
            return None;
        }

        let forward = direction == FindDirection::Forward;
        let caret = body_order(self.caret);
        let anchor = self.selection.anchor().map_or(caret, body_order);
        let cursor = if forward { caret.max(anchor) } else { caret.min(anchor) };
        let split = found.ranges.partition_point(|range| {
            let byte = if forward { range.bytes.start } else { range.bytes.end };
            let boundary = body_order(TextPosition { paragraph: range.paragraph, byte });
            if forward { boundary < cursor } else { boundary <= cursor }
        });
        let available = if !found.has_more {
            count
        } else if forward {
            count - split
        } else {
            split
        };

        for offset in 0..available {
            let index = if forward {
                (split + offset) % count
            } else {
                (split + count - 1 - offset) % count
            };
            if let Ok(bounds) = self.select_search_range(&found.ranges[index], forward) {
                let [start, end] = bounds;
                let message = if start.page_index != end.page_index {
                    "검색 결과가 여러 쪽에 걸쳐 있습니다.".to_owned()
                } else if (end.y - start.y).abs() >= start.height.min(end.height) {
                    "검색 결과가 여러 줄에 걸쳐 있습니다.".to_owned()
                } else if found.has_more {
                    format!("검색 결과 {}번째입니다. 결과 앞부분만 표시합니다.", index + 1)
                } else {
                    format!("검색 결과 {count}개 중 {}번째입니다.", index + 1)
                };
                self.show_notice(message);
                return Some(bounds);
            }
        }
        self.show_notice(if found.has_more && available == 0 {
            "검색 결과 한도에 도달했습니다. 문구를 더 구체적으로 입력하세요."
        } else {
            "이동할 수 있는 본문 검색 결과가 없습니다."
        });
        None
    }

    fn select_search_range(
        &mut self, range: &TextRange, forward: bool,
    ) -> Result<[BodyCaretRect; 2], DocumentError> {
        let start = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
        let end = TextPosition { byte: range.bytes.end, ..start };
        let start_rect = self.editor.caret_rect(self.version, start)?;
        let end_rect = self.editor.caret_rect(self.version, end)?;
        let (caret, anchor, page_index) = if forward {
            (end, start, end_rect.page_index)
        } else {
            (start, end, start_rect.page_index)
        };
        let text = self.editor.paragraph(self.version, range.paragraph)?;
        let selection = BodySelection::between(caret, anchor, text).map_err(|_| DocumentError::InvalidRange)?;
        if !self.page().is_some_and(|page| page.index == page_index) {
            self.page = Some(document_page(&self.editor, self.version, page_index)?);
        }
        self.selection = selection;
        self.caret = caret;
        self.cell_focus = None;
        self.cell_view = None;
        self.cancel_pending_input();
        Ok([start_rect, end_rect])
    }

    pub fn replace_search_match(&mut self, query: &str, replacement: &str) -> Option<[BodyCaretRect; 2]> {
        let selected = self.selected_bytes().ok().flatten().filter(|range| {
            self.editor.paragraph(self.version, self.caret.paragraph).ok()
                .and_then(|text| text.get(range.clone()))
                .is_some_and(|found| jueony_editor_native::search::matches_search(found, query))
        });
        let Some(selected) = selected else { return self.find_body(query, FindDirection::Forward) };
        if query == replacement {
            self.show_notice("바꿀 문구가 찾는 문구와 같습니다.");
            return None;
        }
        let previous = self.version;
        self.cancel_pending_input();
        let (selected, replacement) = match self.editor.paragraph(self.version, self.caret.paragraph) {
            Ok(text) => jueony_editor_native::search::particle_corrected(text, selected.clone(), replacement),
            Err(_) => (selected, replacement.to_owned()),
        };
        self.replace(selected, &replacement);
        if self.version != previous {
            self.show_replace_count(1);
        }
        None
    }

    pub fn replace_all_search_matches(&mut self, query: &str, replacement: &str) {
        if query == replacement {
            self.show_notice("바꿀 문구가 찾는 문구와 같습니다.");
            return;
        }
        match self.editor.replace_all_body_text(self.version, query, replacement) {
            Ok(receipt) if receipt.replaced == 0 => self.show_notice("바꿀 본문 문구가 없습니다."),
            Ok(receipt) => {
                let caret = self.adjusted_caret(receipt.version);
                self.cancel_pending_input();
                self.apply_edit(Ok(EditReceipt { version: receipt.version, caret }));
                self.show_replace_count(receipt.replaced);
            }
            Err(DocumentError::TooManyMatches) => self.show_notice("일치 항목이 너무 많습니다. 문구를 더 구체적으로 입력하세요."),
            Err(_) => self.show_notice("본문 문구를 바꾸지 못했습니다."),
        }
    }

    fn show_replace_count(&mut self, count: usize) {
        let suffix = if self.page.is_none() { " 쪽 표시를 갱신하지 못했습니다." } else { "" };
        self.show_notice(format!("본문 문구 {count}개를 바꿨습니다.{suffix}"));
    }

    pub(crate) fn preview_macro(
        &self, recipe: &BodyReplacementRecipe, variables: &BTreeMap<String, String>,
    ) -> Result<MacroProposal, MacroRecipeError> {
        recipe.preview(&self.editor, self.version, variables)
    }

    pub(crate) fn manual_model_context(&self, workspace: jueony_editor_native::workspaces::WorkspaceId, tab: u64, kind: ManualTargetKind) -> Option<ManualContext> {
        let target = match kind {
            ManualTargetKind::Alignment => ManualTarget::Alignment(self.body_insertion().ok()?.1.paragraph),
            ManualTargetKind::InlinePng => ManualTarget::InlinePng(self.picture_resize_for_edit().ok()?.owner),
            ManualTargetKind::Rectangle => ManualTarget::Rectangle(self.rectangle_selection(self.selected_rectangle()?.0).ok()?),
            ManualTargetKind::SectionPaper => ManualTarget::SectionPaper(self.current_page_setup().ok()?.1),
            ManualTargetKind::SectionBackground => ManualTarget::SectionBackground(self.current_solid_background(None).ok()?.0.1.paragraph.section),
            ManualTargetKind::MasterLine => ManualTarget::MasterLine(self.body_insertion().ok()?.1),
            ManualTargetKind::MasterPosition => ManualTarget::MasterPosition((self.current_master_position().ok()?.0).1),
            ManualTargetKind::SectionTabs => ManualTarget::SectionTabs(self.current_section_tabs().ok()?.1),
            ManualTargetKind::SectionColumns => ManualTarget::SectionColumns(self.body_insertion().ok()?.1),
            ManualTargetKind::SectionColumnsRemap => {
                let selected = self.body_insertion().ok()?;
                if !self.fixed_columns_remap_target_is_current(selected) { return None; }
                ManualTarget::SectionColumnsRemap(selected.1)
            }
            ManualTargetKind::SectionLineNumbers => ManualTarget::SectionLineNumbers(self.current_section_line_numbers().ok()?.1),
            ManualTargetKind::Table => ManualTarget::Table(self.current_table_row_break_macro().ok()?.1),
            ManualTargetKind::Body if self.cell_focus.is_none() && !self.cell_view_active() =>
                ManualTarget::Body(self.body_recording_range().ok()?),
            ManualTargetKind::Body => return None,
        };
        Some(ManualContext { workspace, tab, version: self.version, format: self.preferred_format(), target })
    }

    pub(crate) fn manual_model_review_text(&self, review: &ManualReplayReview) -> Result<(String, String), ManualModelError> {
        review.local_review(&self.editor)
    }

    pub(crate) fn manual_columns_remap_confirmation(
        &self, prepared: &PreparedManualRequest,
    ) -> Result<((usize, usize), [(u8, PageLength); 2]), ManualModelError> {
        prepared.section_columns_remap_confirmation(&self.editor)
    }

    pub(crate) fn prepare_manual_model(&self, store: &ManualMacroStore, name: &str, context: ManualContext) -> Result<PreparedManualRequest, ManualModelError> {
        PreparedManualRequest::prepare(store, name, &self.editor, context)
    }

    pub(crate) fn manual_model_wire_plan(&self, request: &ApprovedManualTransmission, store: &ManualMacroStore, current: &ManualContext) -> Result<String, ManualModelError> {
        request.wire_plan(store, &self.editor, current)
    }

    pub(crate) fn accept_manual_model_response(&self, request: ApprovedManualTransmission, text: &str, store: &ManualMacroStore, current: &ManualContext) -> Result<ManualReplayReview, ManualModelError> {
        request.accept_response(text, store, &self.editor, current)
    }

    pub(crate) fn apply_manual_model(&mut self, approved: ApprovedManualReplay, store: &ManualMacroStore, current: &ManualContext, save_as: Option<&str>) -> Result<(), ManualModelError> {
        let inserts_left_column = approved.inserts_left_table_column();
        let structure_caret = approved.structure_caret();
        let version = match save_as {
            Some(name) => approved.apply_and_save_as(store, &mut self.editor, current, name)?,
            None => approved.apply(store, &mut self.editor, current)?,
        };
        self.cancel_pending_input();
        if let Some(caret) = structure_caret {
            // A section split or merge can move or remove the old caret paragraph.
            self.apply_edit(Ok(EditReceipt { version, caret }));
            return Ok(());
        }
        match &current.target {
            ManualTarget::Body(_) => {
                let caret = self.adjusted_caret(version);
                self.apply_edit(Ok(EditReceipt { version, caret }));
            }
            ManualTarget::Alignment(_) => self.refresh_formatted_body(version),
            ManualTarget::InlinePng(_) => self.refresh_picture_resize(version),
            ManualTarget::SectionPaper(_) => self.publish_page_setup(version),
            ManualTarget::SectionBackground(_) | ManualTarget::MasterPosition(_) | ManualTarget::SectionTabs(_) | ManualTarget::SectionLineNumbers(_) | ManualTarget::SectionColumns(_) | ManualTarget::SectionColumnsRemap(_) | ManualTarget::MasterLine(_) => self.refresh_formatted_body(version),
            ManualTarget::Rectangle(_) => {
                self.refresh_story_page(version);
                self.clear_rectangle_focus();
            }
            ManualTarget::Table(cell) => {
                let mut caret = self.cell_focus.map(|focus| focus.caret).unwrap_or(CellTextPosition { paragraph: *cell, byte: 0 });
                if inserts_left_column {
                    caret.paragraph.column += 1;
                }
                self.finish_table_structure(version, caret, "승인한 표 기록을 재생했습니다.");
            }
        }
        Ok(())
    }

    pub(crate) fn capture_body_line_recording(&self) -> Result<(DocumentVersion, TextRange), ReplayError> {
        let range = self.body_recording_range()?;
        if !range.bytes.is_empty() || self.cell_focus.is_some() || self.cell_view_active() {
            return Err(ReplayError::ChangedText);
        }
        Ok((self.version, range))
    }

    pub(crate) fn preview_body_line_recording(
        &self, captured: (DocumentVersion, TextRange), text: &str,
    ) -> Result<jueony_editor_native::macro_replay::BodySelectionProposal, ReplayError> {
        if self.capture_body_line_recording()? != captured {
            return Err(ReplayError::ChangedText);
        }
        jueony_editor_native::macro_replay::BodySelectionProposal::preview(
            &self.editor, captured.0, captured.1, "", text,
        )
    }

    fn body_recording_range(&self) -> Result<TextRange, ReplayError> {
        if let Some(range) = self.agent_selection().map_err(|_| ReplayError::ChangedText)? {
            return Ok(range);
        }
        let (_, caret) = self.body_insertion().map_err(|_| ReplayError::ChangedText)?;
        Ok(TextRange { paragraph: caret.paragraph, bytes: caret.byte..caret.byte })
    }

    pub(crate) fn body_recording_review(
        &self, proposal: &jueony_editor_native::macro_replay::BodySelectionProposal,
    ) -> Result<(String, String), ReplayError> {
        let (before, after) = proposal.review();
        if !before.is_empty() {
            return Ok((before.into(), after.into()));
        }
        let range = self.body_recording_range()?;
        let text = self.editor.paragraph(self.version, range.paragraph)
            .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
        let (left, right) = text.split_at(range.bytes.start);
        let position = format!("문단 {} · 바이트 위치 {}\n", range.paragraph.index + 1, range.bytes.start);
        Ok((format!("{position}{}", text.replace('\t', " [탭] ")),
            format!("{position}{}", format!("{left}{after}{right}").replace('\t', " [탭] "))))
    }

    pub(crate) fn preview_body_recording(
        &self, input: Option<(&BodyReplacementRecipe, &BTreeMap<String, String>)>,
        recording: Option<&DocumentMacro>,
    ) -> Result<jueony_editor_native::macro_replay::BodySelectionProposal, ReplayError> {
        if self.cell_focus.is_some() || self.cell_view_active() {
            return Err(ReplayError::ChangedText);
        }
        let range = self.body_recording_range()?;
        if let Some(recording) = recording {
            return recording.preview_recorded_body(&self.editor, self.version, range);
        }
        let (recipe, variables) = input.ok_or(ReplayError::ChangedText)?;
        let (before, after) = recipe.resolve(variables).map_err(ReplayError::Recipe)?;
        let before = if range.bytes.is_empty() { "" } else { before.as_str() };
        jueony_editor_native::macro_replay::BodySelectionProposal::preview(
            &self.editor, self.version, range, before, &after,
        )
    }

    pub(crate) fn apply_body_recording(
        &mut self, approved: jueony_editor_native::macro_replay::ApprovedBodySelection,
    ) -> Result<DocumentMacro, ReplayError> {
        if self.cell_focus.is_some() || self.cell_view_active()
            || self.body_recording_range().as_ref().ok() != Some(approved.range())
        {
            return Err(ReplayError::ChangedText);
        }
        self.commit_body_recording(approved, None)
    }

    pub(crate) fn review_legacy_body_replay(
        &self, replay: &jueony_editor_native::macro_store::legacy_body_exchange::LegacyBodyReplay,
    ) -> Result<(LegacyBodyApproval, Option<Paragraph>, String, String), Box<dyn std::error::Error>> {
        use crate::agent_review::{AgentReplaceRequest, AgentToolScope, document_error};
        use jueony_editor_native::macro_store::legacy_body_exchange::LegacyBodyPlan;
        if let Some(pair) = replay.review_pair(&self.editor, self.version)? {
            let mut before = Vec::with_capacity(pair.len());
            let mut after = Vec::with_capacity(pair.len());
            let mut requests = Vec::with_capacity(pair.len());
            for (slot, edit) in pair.iter().enumerate() {
                let paragraph = edit.range.paragraph;
                let whole = TextRange { paragraph, bytes: 0..edit.before.len() };
                if !self.editor.body_range_has_single_character_shape(self.version, whole).map_err(document_error)? {
                    return Err(AgentEditError::ProtectedRange.into());
                }
                let label = format!("구역 {} · 문단 {}", paragraph.section + 1, paragraph.index + 1);
                let mut result = edit.before.to_owned();
                result.replace_range(edit.range.bytes.clone(), edit.replacement);
                before.push(format!("{label}\r\n{}", edit.before));
                after.push(format!("{label}\r\n{result}"));
                requests.push(AgentReplaceRequest { slot, replacement: edit.replacement.into() });
            }
            let ranges = pair.map(|edit| edit.range);
            let review = AgentToolScope::capture(&self.editor, self.version, &ranges)?.propose(requests)?;
            return Ok((LegacyBodyApproval::Pair { ranges, review }, None, before.join("\r\n\r\n"), after.join("\r\n\r\n")));
        }
        let (paragraph, before, plan) = replay.review(&self.editor, self.version)?;
        let (approval, before, after) = match plan {
            LegacyBodyPlan::Replace { proposal, after } => (LegacyBodyApproval::Replace(proposal), before.into(), after),
            LegacyBodyPlan::Append(paragraphs) => {
                let review = crate::agent_review::body_paragraph_insert::LegacyBodyAppendReview::prepare(
                    &self.editor, self.version, paragraph, paragraphs, self.preferred_format(),
                )?;
                (LegacyBodyApproval::Append(review), before.into(), format!("{before}\r\n{}", paragraphs.join("\r\n")))
            }
            LegacyBodyPlan::Format(properties) => {
                let review = crate::agent_review::body_weight::BodyWeightReview::prepare_legacy(
                    &self.editor, self.version, paragraph, self.preferred_format(), properties,
                )?;
                let (old_style, new_style) = review.legacy_labels();
                let old = format!("{before}\r\n\r\n{old_style}");
                let new = format!("{before}\r\n\r\n{new_style}");
                (LegacyBodyApproval::Format(review), old, new)
            }
            LegacyBodyPlan::ParagraphGeometry(geometry) => {
                let review = crate::agent_review::body_paragraph_format::BodyParagraphFormatReview::prepare_legacy(
                    &self.editor, self.version, paragraph, self.preferred_format(), geometry,
                )?;
                let comparison = review.comparison();
                let old = format!("{before}\r\n\r\n{}", comparison.before);
                let new = format!("{before}\r\n\r\n{}", comparison.after);
                (LegacyBodyApproval::ParagraphFormat(review), old, new)
            }
            LegacyBodyPlan::Table(rows) => {
                let review = crate::agent_review::blank_table::LegacyFilledTableReview::prepare(
                    &self.editor, self.version, paragraph, self.preferred_format(), rows,
                )?;
                let after = review.after_text();
                (LegacyBodyApproval::Table(review), before.into(), after)
            }
        };
        Ok((approval, Some(paragraph), before, after))
    }

    pub(crate) fn apply_legacy_body_replay(
        &mut self, approved: LegacyBodyApproval,
    ) -> Result<(), Box<dyn std::error::Error>> {
        match approved {
            LegacyBodyApproval::Replace(proposal) => {
                let approved = proposal.approve();
                let range = approved.range();
                let caret = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
                self.commit_body_recording(approved, Some(caret))
                    .map_err(|_| "검토한 문단이 변경되었거나 편집할 수 없습니다.")?;
            }
            LegacyBodyApproval::Pair { ranges, review } => {
                let format = self.preferred_format();
                let version = review.approve().apply_legacy_text_batch(&mut self.editor, self.version, &ranges, format)?;
                let caret = TextPosition { paragraph: ranges[0].paragraph, byte: ranges[0].bytes.start };
                self.cancel_pending_input();
                self.apply_edit(Ok(EditReceipt { version, caret }));
            }
            LegacyBodyApproval::Append(review) => {
                let receipt = review.apply(&mut self.editor, self.version)?;
                self.cancel_pending_input();
                self.apply_edit(Ok(receipt));
            }
            LegacyBodyApproval::Format(review) => {
                let receipt = review.apply_legacy(&mut self.editor, self.version)?;
                self.cancel_pending_input();
                self.apply_edit(Ok(receipt));
            }
            LegacyBodyApproval::ParagraphFormat(review) => {
                let receipt = review.apply_legacy(&mut self.editor, self.version)?;
                self.cancel_pending_input();
                self.apply_edit(Ok(receipt));
            }
            LegacyBodyApproval::Table(review) => {
                let format = self.preferred_format();
                let receipt = review.apply(&mut self.editor, self.version, format)?;
                self.cancel_pending_input();
                self.apply_edit(Ok(receipt));
            }
        }
        Ok(())
    }

    fn commit_body_recording(
        &mut self, approved: jueony_editor_native::macro_replay::ApprovedBodySelection, caret: Option<TextPosition>,
    ) -> Result<DocumentMacro, ReplayError> {
        let mut recording = DocumentMacro::default();
        let version = recording.record_approved_body(&mut self.editor, self.version, approved)?;
        let caret = caret.unwrap_or_else(|| self.adjusted_caret(version));
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(recording)
    }

    pub(crate) fn review_simple_row_macro(
        &self, version: DocumentVersion, cell: CellParagraph, saved: Option<&DocumentMacro>,
    ) -> Result<jueony_editor_native::macro_replay::SimpleTableRowReview, ReplayError> {
        if self.current_table_row_break_macro()? != (version, cell) {
            return Err(ReplayError::ChangedTableTarget);
        }
        let format = self.preferred_format();
        match saved {
            Some(recipe) => recipe.preview_simple_table_row(&self.editor, version, cell.table, format),
            None => jueony_editor_native::macro_replay::SimpleTableRowRecipe::capture(
                &self.editor, version, cell.table, cell.row.checked_add(1).ok_or(ReplayError::ChangedTableTarget)?, format,
            ),
        }
    }

    pub(crate) fn apply_simple_row_macro(
        &mut self, version: DocumentVersion, cell: CellParagraph,
        approved: jueony_editor_native::macro_replay::ApprovedSimpleTableRow,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), jueony_editor_native::macro_store::MacroStoreError>>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, ReplayError> {
        if self.current_table_row_break_macro()? != (version, cell) {
            return Err(ReplayError::ChangedTableTarget);
        }
        let mut caret = self.cell_focus.ok_or(ReplayError::ChangedTableTarget)?.caret;
        if caret.paragraph.row >= approved.insertion_row() {
            caret.paragraph.row = caret.paragraph.row.checked_add(1).ok_or(ReplayError::ChangedTableTarget)?;
        }
        let format = self.preferred_format();
        let updated = match publish {
            Some(publish) => match approved.apply_with_publication(&mut self.editor, version, cell.table, format, publish)? {
                Ok(updated) => updated,
                Err(error) => return Ok(Err(error)),
            },
            None => approved.apply(&mut self.editor, version, cell.table, format)?.0.version,
        };
        self.finish_table_structure(updated, caret, "표에 빈 행을 넣었습니다.");
        Ok(Ok(()))
    }

    pub(crate) fn review_simple_column_macro(
        &self, version: DocumentVersion, cell: CellParagraph, saved: Option<&DocumentMacro>, delete: bool, left: bool,
    ) -> Result<jueony_editor_native::macro_replay::SimpleTableColumnReview, ReplayError> {
        if self.current_table_row_break_macro()? != (version, cell) {
            return Err(ReplayError::ChangedTableTarget);
        }
        let format = self.preferred_format();
        match saved {
            Some(recipe) if delete => recipe.preview_delete_empty_table_column_macro(&self.editor, version, cell, format),
            Some(recipe) if left => recipe.preview_insert_left_table_column(&self.editor, version, cell, format),
            Some(recipe) => recipe.preview_simple_table_column(&self.editor, version, cell, format),
            None if delete => jueony_editor_native::macro_replay::SimpleTableColumnRecipe::capture_delete(&self.editor, version, cell, format),
            None if left => jueony_editor_native::macro_replay::SimpleTableColumnRecipe::capture_left(&self.editor, version, cell, format),
            None => jueony_editor_native::macro_replay::SimpleTableColumnRecipe::capture(
                &self.editor, version, cell, format,
            ),
        }
    }

    pub(crate) fn apply_simple_column_macro(
        &mut self, version: DocumentVersion, cell: CellParagraph,
        approved: jueony_editor_native::macro_replay::ApprovedSimpleTableColumn, delete: bool,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), jueony_editor_native::macro_store::MacroStoreError>>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, ReplayError> {
        if self.current_table_row_break_macro()? != (version, cell) {
            return Err(ReplayError::ChangedTableTarget);
        }
        let mut caret = self.cell_focus.ok_or(ReplayError::ChangedTableTarget)?.caret;
        if delete || approved.is_left_insertion() {
            caret.paragraph.column = approved.result_caret_column();
        }
        if delete { caret.byte = 0; }
        let format = self.preferred_format();
        let updated = match publish {
            Some(publish) => match approved.apply_with_publication(&mut self.editor, version, cell, format, publish)? {
                Ok(updated) => updated,
                Err(error) => return Ok(Err(error)),
            },
            None if delete => approved.apply_delete(&mut self.editor, version, cell, format)?,
            None => approved.apply(&mut self.editor, version, cell, format)?.version,
        };
        self.finish_table_structure(updated, caret, if delete { "표의 빈 열을 삭제했습니다." } else { "표에 빈 열을 넣었습니다." });
        Ok(Ok(()))
    }

    pub(crate) fn review_empty_row_delete_macro(
        &self, version: DocumentVersion, cell: CellParagraph, saved: Option<&DocumentMacro>,
    ) -> Result<jueony_editor_native::macro_replay::empty_table_row_recording::EmptyTableRowReview, ReplayError> {
        if self.current_table_row_break_macro()? != (version, cell) {
            return Err(ReplayError::ChangedTableTarget);
        }
        let format = self.preferred_format();
        match saved {
            Some(recipe) => recipe.preview_empty_table_row_delete(&self.editor, version, cell, format),
            None => jueony_editor_native::macro_replay::empty_table_row_recording::EmptyTableRowRecipe::capture(
                &self.editor, version, cell, format,
            ),
        }
    }

    pub(crate) fn apply_empty_row_delete_macro(
        &mut self, version: DocumentVersion, cell: CellParagraph,
        approved: jueony_editor_native::macro_replay::empty_table_row_recording::ApprovedEmptyTableRow,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), jueony_editor_native::macro_store::MacroStoreError>>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, ReplayError> {
        if self.current_table_row_break_macro()? != (version, cell) {
            return Err(ReplayError::ChangedTableTarget);
        }
        let mut caret = self.cell_focus.ok_or(ReplayError::ChangedTableTarget)?.caret;
        caret.paragraph.row = approved.result_caret_row();
        caret.byte = 0;
        let format = self.preferred_format();
        let updated = match publish {
            Some(publish) => match approved.apply_with_publication(&mut self.editor, version, cell, format, publish)? {
                Ok(updated) => updated,
                Err(error) => return Ok(Err(error)),
            },
            None => approved.apply(&mut self.editor, version, cell, format)?,
        };
        self.finish_table_structure(updated, caret, "표의 빈 행을 삭제했습니다.");
        Ok(Ok(()))
    }

    pub(crate) fn current_table_row_break_macro(&self) -> Result<(DocumentVersion, CellParagraph), ReplayError> {
        let cell = self.cell_focus.ok_or(ReplayError::ChangedTableRowBreak)?.caret.paragraph;
        Ok((self.version, cell))
    }

    pub(crate) fn preview_table_row_break_macro(
        &self, version: DocumentVersion, cell: CellParagraph, recording: Option<&DocumentMacro>, record_mode: Option<jueony_editor_native::TablePageBreak>,
    ) -> Result<jueony_editor_native::macro_replay::TableRowBreakProposal, ReplayError> {
        if self.current_table_row_break_macro()? != (version, cell) {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        match recording {
            Some(recording) => recording.preview_recorded_table_row_break(&self.editor, version, cell),
            None => jueony_editor_native::macro_replay::TableRowBreakProposal::preview_mode(
                &self.editor, version, cell, record_mode.ok_or(ReplayError::ChangedTableRowBreak)?,
            ),
        }
    }

    pub(crate) fn apply_table_row_break_macro(
        &mut self, version: DocumentVersion, cell: CellParagraph,
        approved: jueony_editor_native::macro_replay::ApprovedTableRowBreak,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), jueony_editor_native::macro_store::MacroStoreError>>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, ReplayError> {
        let (current, selected) = self.current_table_row_break_macro()?;
        if current != version || selected != cell {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        let caret = self.cell_focus.ok_or(ReplayError::ChangedTableRowBreak)?.caret;
        let updated = if let Some(publish) = publish {
            match approved.record(&mut self.editor, version, publish)? {
                Ok(version) => version,
                Err(error) => return Ok(Err(error)),
            }
        } else {
            approved.apply(&mut self.editor, version)?
        };
        self.cancel_pending_input();
        self.publish_cell_caret(updated, caret);
        Ok(Ok(()))
    }

    pub(crate) fn preview_cell_bold_macro(
        &self, version: DocumentVersion, cell: CellParagraph, saved: Option<&DocumentMacro>,
    ) -> Result<jueony_editor_native::macro_replay::CellBoldProposal, ReplayError> {
        if self.current_table_row_break_macro()? != (version, cell) {
            return Err(ReplayError::ChangedCellBold);
        }
        let format = self.preferred_format();
        match saved {
            Some(recipe) => recipe.preview_recorded_cell_bold(&self.editor, version, cell, format),
            None => jueony_editor_native::macro_replay::CellBoldProposal::preview(&self.editor, version, cell, format),
        }
    }

    pub(crate) fn preview_cell_vertical_alignment_macro(
        &self, version: DocumentVersion, cell: CellParagraph, saved: Option<&DocumentMacro>,
        alignment: Option<jueony_editor_native::CellVerticalAlignment>,
    ) -> Result<jueony_editor_native::macro_replay::CellVerticalAlignmentProposal, ReplayError> {
        if self.current_table_row_break_macro()? != (version, cell) {
            return Err(ReplayError::ChangedCellVerticalAlignment);
        }
        let format = self.preferred_format();
        match saved {
            Some(recipe) => recipe.preview_recorded_cell_vertical_alignment(&self.editor, version, cell, format),
            None => jueony_editor_native::macro_replay::CellVerticalAlignmentProposal::preview(
                &self.editor, version, cell, format, alignment.ok_or(ReplayError::ChangedCellVerticalAlignment)?,
            ),
        }
    }

    pub(crate) fn apply_cell_vertical_alignment_macro(
        &mut self, version: DocumentVersion, cell: CellParagraph,
        proposal: jueony_editor_native::macro_replay::CellVerticalAlignmentProposal,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), jueony_editor_native::macro_store::MacroStoreError>>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, ReplayError> {
        if self.current_table_row_break_macro()? != (version, cell) {
            return Err(ReplayError::ChangedCellVerticalAlignment);
        }
        let caret = self.cell_focus.ok_or(ReplayError::ChangedCellVerticalAlignment)?.caret;
        let format = self.preferred_format();
        let updated = match proposal.apply_confirmed(&mut self.editor, version, cell, format, publish)? {
            Ok(updated) => updated,
            Err(error) => return Ok(Err(error)),
        };
        self.cancel_pending_input();
        self.publish_cell_caret(updated, caret);
        Ok(Ok(()))
    }

    pub(crate) fn apply_cell_bold_macro(
        &mut self, version: DocumentVersion, cell: CellParagraph,
        approval: jueony_editor_native::macro_replay::ApprovedCellBold,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), jueony_editor_native::macro_store::MacroStoreError>>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, ReplayError> {
        if self.current_table_row_break_macro()? != (version, cell) {
            return Err(ReplayError::ChangedCellBold);
        }
        let caret = self.cell_focus.ok_or(ReplayError::ChangedCellBold)?.caret;
        let updated = match publish {
            Some(publish) => match approval.record(&mut self.editor, version, publish)? {
                Ok(version) => version,
                Err(error) => return Ok(Err(error)),
            },
            None => approval.apply(&mut self.editor, version)?,
        };
        self.cancel_pending_input();
        self.publish_cell_caret(updated, caret);
        Ok(Ok(()))
    }

    pub(crate) fn preview_heading_repeat_macro(
        &self, version: DocumentVersion, cell: CellParagraph, recording: Option<&DocumentMacro>,
    ) -> Result<jueony_editor_native::macro_replay::TableHeadingRepeatProposal, ReplayError> {
        if self.current_table_row_break_macro()? != (version, cell) {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        match recording {
            Some(recording) => recording.preview_recorded_table_heading_repeat(&self.editor, version, cell),
            None => jueony_editor_native::macro_replay::TableHeadingRepeatProposal::preview_toggle(&self.editor, version, cell),
        }
    }

    pub(crate) fn apply_heading_repeat_macro(
        &mut self, version: DocumentVersion, cell: CellParagraph,
        approved: jueony_editor_native::macro_replay::ApprovedTableHeadingRepeat,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), jueony_editor_native::macro_store::MacroStoreError>>,
    ) -> Result<Result<(), jueony_editor_native::macro_store::MacroStoreError>, ReplayError> {
        let (current, selected) = self.current_table_row_break_macro()?;
        if current != version || selected != cell {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        let caret = self.cell_focus.ok_or(ReplayError::ChangedTableRowBreak)?.caret;
        let updated = if let Some(publish) = publish {
            match approved.record(&mut self.editor, version, publish)? {
                Ok(version) => version,
                Err(error) => return Ok(Err(error)),
            }
        } else {
            approved.apply(&mut self.editor, version)?
        };
        self.cancel_pending_input();
        self.publish_cell_caret(updated, caret);
        Ok(Ok(()))
    }

    pub(crate) fn preview_cell_macro(
        &self, recipe: &BodyReplacementRecipe, variables: &BTreeMap<String, String>,
    ) -> Result<CellParagraphProposal, ReplayError> {
        let target = self.cell_focus.ok_or(ReplayError::ChangedCellText)?.caret.paragraph;
        let (needle, replacement) = recipe.resolve(variables).map_err(ReplayError::Recipe)?;
        let current = self.editor.cell_paragraph(self.version, target)
            .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
        // This command replaces the selected cell paragraph as one unit.
        if current != needle || current == replacement {
            return Err(ReplayError::MissingMatch);
        }
        CellParagraphProposal::preview(&self.editor, self.version, target, &replacement)
    }

    pub(crate) fn preview_recorded_cell(
        &self, recording: &DocumentMacro,
    ) -> Result<CellParagraphProposal, ReplayError> {
        let target = self.cell_focus.ok_or(ReplayError::ChangedCellText)?.caret.paragraph;
        recording.preview_recorded_cell(&self.editor, self.version, target)
    }

    pub(crate) fn record_cell_macro<P>(
        &mut self, approved: ApprovedCellParagraph, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<(), P>, ReplayError> {
        let caret = self.cell_focus.ok_or(ReplayError::ChangedCellText)?.caret;
        if caret.paragraph != approved.target() {
            return Err(ReplayError::ChangedCellText);
        }
        match approved.record(&mut self.editor, self.version, publish)? {
            Ok(version) => {
                self.cancel_pending_input();
                self.publish_cell_caret(version, CellTextPosition { byte: 0, ..caret });
                Ok(Ok(()))
            }
            Err(error) => Ok(Err(error)),
        }
    }

    pub(crate) fn apply_cell_macro(
        &mut self, approved: ApprovedCellParagraph,
    ) -> Result<DocumentMacro, ReplayError> {
        let caret = self.cell_focus.ok_or(ReplayError::ChangedCellText)?.caret;
        if caret.paragraph != approved.target() {
            return Err(ReplayError::ChangedCellText);
        }
        let mut recording = DocumentMacro::default();
        let version = recording.record_cell_paragraph(&mut self.editor, self.version, approved)?;
        self.cancel_pending_input();
        self.publish_cell_caret(version, CellTextPosition { byte: 0, ..caret });
        Ok(recording)
    }

    pub(crate) fn apply_macro(&mut self, approved: ApprovedMacro) -> Result<(), MacroRecipeError> {
        let receipt = approved.apply(&mut self.editor, self.version)?;
        if receipt.replaced != 0 {
            let caret = self.adjusted_caret(receipt.version);
            self.cancel_pending_input();
            self.apply_edit(Ok(EditReceipt { version: receipt.version, caret }));
        }
        self.show_replace_count(receipt.replaced);
        Ok(())
    }

    pub fn clipboard(&mut self, command: ClipboardCommand, clipboard: &mut impl TextClipboard) {
        self.clipboard_with_tab_guard(command, clipboard, || true);
    }

    pub(crate) fn clipboard_with_tab_guard(
        &mut self, command: ClipboardCommand, clipboard: &mut impl TextClipboard, tab_unchanged: impl Fn() -> bool,
    ) {
        if command != ClipboardCommand::Paste && !self.copy_allowed() {
            return self.show_notice("복사를 제한한 배포용 문서입니다.");
        }
        crate::clipboard::set_copy_blocked(false);
        let result = match command {
            ClipboardCommand::Copy | ClipboardCommand::Cut =>
                self.copy_or_cut(clipboard, command == ClipboardCommand::Cut, &tab_unchanged),
            ClipboardCommand::Paste => self.paste(clipboard, &tab_unchanged),
        };
        if let Err(error) = result {
            self.show_clipboard_error(error);
        }
    }

    pub(crate) fn show_clipboard_error(&mut self, error: ClipboardError) {
        {
            self.show_notice(match error {
                ClipboardError::Busy => "다른 프로그램에서 클립보드를 사용 중입니다.",
                ClipboardError::TransferFailed => "클립보드 내용을 전달하지 못했습니다.",
                ClipboardError::InvalidText => "클립보드 텍스트나 선택을 읽을 수 없습니다.",
                ClipboardError::UnsupportedFormat => "현재 클립보드 형식은 붙여넣을 수 없습니다.",
                ClipboardError::UnsupportedTarget => "현재 선택은 이 클립보드 명령을 지원하지 않습니다.",
                ClipboardError::TooLarge => "클립보드 텍스트가 붙여넣기 크기 제한을 초과했습니다.",
                ClipboardError::UnsupportedMultiline => "표 셀에는 한 문단의 일반 텍스트를 붙여넣을 수 있습니다.",
            });
        }
    }

    pub(crate) fn selected_whole_table_for_copy(&self) -> Option<TableAddress> {
        let (path, CellViewLocation::Block { anchor, focus }) = self.cell_view_location()? else { return None };
        let rows = (anchor.row.min(focus.row), anchor.row.max(focus.row));
        let columns = (anchor.column.min(focus.column), anchor.column.max(focus.column));
        let resolver = self.editor.cell_view_resolver(self.version).ok()?;
        (rows == (0, 1) && columns == (0, 1) && resolver.has_exact_flat_grid(&path, 2, 2))
            .then(|| path.root())
    }

    fn copy_or_cut(&mut self, clipboard: &mut impl TextClipboard, cut: bool, tab_unchanged: &impl Fn() -> bool)
        -> Result<(), ClipboardError>
    {
        match self.copy_piece(clipboard, cut, tab_unchanged) {
            Err(ClipboardError::UnsupportedFormat) => {}
            done => return done,
        }
        if let Some([MixedObjectOwner::Equation(first), MixedObjectOwner::Equation(second)]) = self.mixed_object_owners() {
            if cut {
                return Err(ClipboardError::UnsupportedTarget);
            }
            return self.copy_equation_pair_scripts(clipboard, [first, second], tab_unchanged);
        }
        if let Some(table) = self.selected_whole_table_for_copy() {
            if cut {
                return self.cut_whole_table(clipboard, table, tab_unchanged);
            }
            let fragment = self.editor.extract_plain_table_fragment(self.version, table)
                .map_err(|_| ClipboardError::UnsupportedTarget)?;
            return clipboard.write_table_fragment(&fragment);
        }

        if !cut {
            if let Some((rectangle, _)) = self.selected_rectangle() {
                let source = self.view_source().map_err(|_| ClipboardError::UnsupportedTarget)?;
                let fragment = self.editor.extract_plain_rectangle_fragment(self.version, rectangle.owner)
                    .map_err(|_| ClipboardError::UnsupportedTarget)?;
                if self.view_source().ok().as_ref() != Some(&source) {
                    return Err(ClipboardError::UnsupportedTarget);
                }
                return clipboard.write_rectangle_fragment(&fragment);
            }
        }

        if cut && self.rectangle_focus.is_some() {
            return self.cut_single_rectangle(clipboard, tab_unchanged);
        }

        if cut && self.cell_view.is_some() {
            return self.cut_nested_text(clipboard);
        }
        if cut && self.picture_focus.is_some() {
            return self.cut_inline_png(clipboard, tab_unchanged);
        }
        if !cut && self.picture_focus.is_some() {
            return self.copy_inline_png(clipboard, tab_unchanged);
        }
        if !cut && self.equation_focus.is_some() {
            return self.copy_equation_script(clipboard, tab_unchanged);
        }
        if self.has_picture_focus() || self.has_rectangle_focus() || self.text_box_focus.is_some()
            || self.equation_focus.is_some() || self.merged_cell.is_some() || self.cell_view_active()
        {
            return Err(ClipboardError::UnsupportedTarget);
        }
        if let Some(text) = self.cell_span_text() {
            // A block across the paragraphs of a cell, a line break between them (12-16).
            copy_selection(clipboard, &text)?;
            if cut {
                self.delete_cell_span();
            }
            return Ok(());
        }
        if self.has_body_span() {
            if cut {
                return self.cut_body_span(clipboard, tab_unchanged);
            }
            if self.has_read_only_body_span() {
                let span = self.current_read_only_body_span().ok_or(ClipboardError::InvalidText)?;
                copy_selection(clipboard, &span.text)?;
                return Ok(());
            }
            let span = self.selection.span(self.caret).map_err(|_| ClipboardError::InvalidText)?
                .ok_or(ClipboardError::InvalidText)?;
            let selected = self.editor.body_span_plain_text(self.version, span.start, span.end)
                .map_err(|_| ClipboardError::InvalidText)?;
            copy_selection(clipboard, &selected)?;
            return Ok(());
        }
        let snapshot = self.text_snapshot().map_err(|_| ClipboardError::InvalidText)?;
        let Some(range) = text_span(snapshot.caret, snapshot.anchor, snapshot.text)
            .map_err(|_| ClipboardError::InvalidText)? else { return Ok(()) };
        let selected = snapshot.text.get(range.clone()).ok_or(ClipboardError::InvalidText)?;
        if !cut {
            copy_selection(clipboard, selected)?;
            return Ok(());
        }
        let target = TextCut {
            version: snapshot.version, paragraph: snapshot.paragraph, caret: snapshot.caret,
            anchor: snapshot.anchor, range, text: selected.to_owned(),
        };
        let bold = self.editor.text_cut_bold_runs(target.version, target.paragraph, target.range.clone())
            .map_err(|_| ClipboardError::UnsupportedTarget)?;
        clipboard.write_confirmed_text_cut(&target.text, &bold)?;
        self.finish_text_cut(target)
    }

    fn copy_inline_png(&self, clipboard: &mut impl TextClipboard, tab_unchanged: &impl Fn() -> bool)
        -> Result<(), ClipboardError>
    {
        let unavailable = ClipboardError::UnsupportedTarget;
        if self.has_ordered_object_selection() || !tab_unchanged() {
            return Err(unavailable);
        }
        let (version, page, owner) = self.picture_focus.ok_or(unavailable)?;
        if version != self.version { return Err(unavailable); }
        let document_page = self.page().filter(|current| current.index == page).ok_or(unavailable)?;
        let mut matches = document_page.pictures.iter().filter(|picture| picture.owner == Some(owner));
        let picture = matches.next().filter(|picture| picture.inline && !picture.png.is_empty()).ok_or(unavailable)?;
        if matches.next().is_some() { return Err(unavailable); }
        let stamp = self.editor.inline_png_view_stamp(version, owner)
            .map_err(|_| unavailable)?.ok_or(unavailable)?;
        let payload = jueony_editor_native::view_preferences::DocumentContentFingerprint::of(&picture.png);
        let same_frame = self.painted_object_owners.borrow().as_ref().is_some_and(|(drawn, index, painted)| {
            if *drawn != version || *index != page { return false; }
            let mut receipts = painted.pictures.iter().filter(|item| item.owner == owner);
            receipts.next().is_some_and(|item| item.payload == payload) && receipts.next().is_none()
        });
        if stamp.0 != payload || !same_frame {
            return Err(unavailable);
        }
        let _source = self.file.as_ref().map(|_| self.editor.hold_verified_source(version))
            .transpose().map_err(|_| unavailable)?;
        if !tab_unchanged() { return Err(unavailable); }
        clipboard.write_png(&picture.png)
    }

    fn copy_equation_pair_scripts(
        &self, clipboard: &mut impl TextClipboard, owners: [BodyObjectAddress; 2],
        tab_unchanged: &impl Fn() -> bool,
    ) -> Result<(), ClipboardError> {
        let unsupported = ClipboardError::UnsupportedTarget;
        if !tab_unchanged() || !self.has_painted_equation_pair(owners) {
            return Err(unsupported);
        }
        let page = self.page().ok_or(unsupported)?;
        let script = |owner| {
            let equation = page.equations.iter().find(|item| item.owner == owner).ok_or(unsupported)?;
            if equation.script.is_empty() || equation.script.len() > 4096
                || equation.script.chars().any(char::is_control)
            {
                return Err(unsupported);
            }
            Ok(equation.script.as_str())
        };
        let [first, second] = owners;
        let text = format!("{}\r\n{}", script(first)?, script(second)?);
        let _source = self.file.as_ref().map(|_| self.editor.hold_verified_source(self.version))
            .transpose().map_err(|_| unsupported)?;
        if !tab_unchanged() {
            return Err(unsupported);
        }
        // Keep each script separate without advertising a single-equation clipboard object.
        clipboard.write(&text)
    }

    fn copy_equation_script(&self, clipboard: &mut impl TextClipboard, tab_unchanged: &impl Fn() -> bool)
        -> Result<(), ClipboardError>
    {
        let unsupported = ClipboardError::UnsupportedTarget;
        if self.has_ordered_object_selection() || !tab_unchanged() {
            return Err(unsupported);
        }
        let equation = self.selected_equation().filter(|item| !item.script.is_empty()).ok_or(unsupported)?;
        let expected = crate::render::PaintedEquation::from_equation(equation).ok_or(unsupported)?;
        let same_frame = self.painted_object_owners.borrow().as_ref().is_some_and(|(version, index, painted)| {
            if *version != self.version || self.page().is_none_or(|page| page.index != *index) {
                return false;
            }
            let mut owners = painted.equations.iter().filter(|item| item.owner == equation.owner);
            owners.next() == Some(&expected) && owners.next().is_none()
        });
        if !same_frame { return Err(unsupported); }
        let _source = self.file.as_ref().map(|_| self.editor.hold_verified_source(self.version))
            .transpose().map_err(|_| unsupported)?;
        if !tab_unchanged() { return Err(unsupported); }
        clipboard.write_equation(&equation.script)
    }

    pub(crate) fn inline_png_deletion_target(&self) -> Option<(DocumentVersion, BodyObjectAddress, PageRect)> {
        if self.content_read_only() || self.has_ordered_object_selection()
            || self.editor.check_document_edit_policy(self.version).is_err()
        {
            return None;
        }
        Some((self.version, self.selected_caption_owner()?, self.picture_selection_bounds()?))
    }

    pub(crate) fn selected_inline_png_bytes(
        &self, target: (DocumentVersion, BodyObjectAddress, PageRect),
    ) -> Result<Vec<u8>, DocumentError> {
        if self.inline_png_deletion_target() != Some(target) {
            return Err(DocumentError::StaleVersion);
        }
        self.editor.inline_png_for_cut(target.0, target.1)
    }

    pub(crate) fn delete_selected_inline_png(
        &mut self, target: (DocumentVersion, BodyObjectAddress, PageRect), png: &[u8],
    ) -> Result<(), DocumentError> {
        if self.inline_png_deletion_target() != Some(target) {
            return Err(DocumentError::StaleVersion);
        }
        let (version, owner, _) = target;
        let source = self.file.as_ref().map(|_| self.editor.hold_verified_source(version))
            .transpose().map_err(|_| DocumentError::StaleVersion)?;
        if let Some(file) = &source
            && file.metadata().map_err(|_| DocumentError::StaleVersion)?.permissions().readonly()
        {
            return Err(DocumentError::Unsupported);
        }
        let receipt = self.editor.remove_cut_inline_png(version, owner, png)?;
        self.cancel_pending_input();
        self.picture_focus = None;
        self.clear_picture_pair_focus();
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    fn cut_inline_png(&mut self, clipboard: &mut impl TextClipboard, tab_unchanged: &impl Fn() -> bool)
        -> Result<(), ClipboardError>
    {
        let version = self.version;
        self.editor.check_document_edit_policy(version).map_err(|_| ClipboardError::UnsupportedTarget)?;
        let selection = self.picture_focus;
        let bounds = self.picture_selection_bounds().ok_or(ClipboardError::UnsupportedTarget)?;
        let owner = self.selected_caption_owner().ok_or(ClipboardError::UnsupportedTarget)?;
        let verified_source = |preview: &Self| match preview.editor.verified_streaming_view_source(preview.version) {
            Ok(source) => Ok(Some(source)),
            Err(FileError::NoFileBinding) if preview.file_path().is_none() => Ok(None),
            Err(_) => Err(ClipboardError::UnsupportedTarget),
        };
        let source = verified_source(self)?;
        let png = self.editor.inline_png_for_cut(version, owner)
            .map_err(|_| ClipboardError::UnsupportedTarget)?;
        clipboard.write_png(&png)?;
        if self.version != version || self.picture_focus != selection
            || self.picture_selection_bounds() != Some(bounds) || !tab_unchanged()
            || verified_source(self)? != source
        {
            return Err(ClipboardError::UnsupportedTarget);
        }
        let result = self.editor.remove_cut_inline_png(version, owner, &png);
        if result.is_ok() {
            self.cancel_pending_input();
            self.picture_focus = None;
            self.clear_picture_pair_focus();
        }
        self.apply_edit(result);
        Ok(())
    }

    fn cut_single_rectangle(&mut self, clipboard: &mut impl TextClipboard, tab_unchanged: &impl Fn() -> bool)
        -> Result<(), ClipboardError>
    {
        if self.preferred_format() == DocumentFormat::Hwpx && self.has_unsaved_changes() {
            return Err(ClipboardError::UnsupportedTarget);
        }
        let version = self.version;
        let selection = self.rectangle_focus;
        let (rectangle, _) = self.selected_rectangle().ok_or(ClipboardError::UnsupportedTarget)?;
        let source = self.editor.view_source(version).map_err(|_| ClipboardError::UnsupportedTarget)?;
        let fragment = self.editor.prepare_plain_rectangle_cut(version, rectangle.owner)
            .map_err(|_| ClipboardError::UnsupportedTarget)?;
        clipboard.write_rectangle_fragment(&fragment)?;
        if self.version != version || self.rectangle_focus != selection
            || self.selected_rectangle().map(|(shape, _)| shape) != Some(rectangle)
            || !tab_unchanged() || self.editor.view_source(version).ok().as_ref() != Some(&source)
        {
            return Err(ClipboardError::UnsupportedTarget);
        }
        let receipt = self.editor.remove_plain_rectangle_for_cut(version, rectangle.owner, &fragment)
            .map_err(|_| ClipboardError::UnsupportedTarget)?;
        self.cancel_pending_input();
        self.clear_rectangle_focus();
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    fn cut_whole_table(&mut self, clipboard: &mut impl TextClipboard, table: TableAddress, tab_unchanged: &impl Fn() -> bool)
        -> Result<(), ClipboardError>
    {
        if self.preferred_format() == DocumentFormat::Hwpx && self.has_unsaved_changes() {
            return Err(ClipboardError::UnsupportedTarget);
        }
        let version = self.version;
        let selection = self.cell_view_location();
        let source = self.editor.view_source(version).map_err(|_| ClipboardError::UnsupportedTarget)?;
        let fragment = self.editor.prepare_plain_table_cut(version, table)
            .map_err(|_| ClipboardError::UnsupportedTarget)?;
        clipboard.write_table_fragment(&fragment)?;
        if self.version != version || self.cell_view_location() != selection
            || self.selected_whole_table_for_copy() != Some(table) || !tab_unchanged()
            || self.editor.view_source(version).ok().as_ref() != Some(&source)
        {
            return Err(ClipboardError::UnsupportedTarget);
        }
        let receipt = self.editor.remove_plain_table_for_cut(version, table, &fragment)
            .map_err(|_| ClipboardError::UnsupportedTarget)?;
        self.cancel_pending_input();
        self.cell_view = None;
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    pub(crate) fn can_cut_selected_body_span(&self) -> bool {
        !self.has_body_span() || self.selected_body_span_cut_text().is_ok()
    }

    fn selected_body_span_cut_text(&self) -> Result<String, ClipboardError> {
        if self.has_read_only_body_span()
            || !self.body_span_overlay.as_ref().is_some_and(|(version, _, _)| *version == self.version)
        {
            return Err(ClipboardError::UnsupportedTarget);
        }
        let span = self.selection.span(self.caret).map_err(|_| ClipboardError::InvalidText)?
            .ok_or(ClipboardError::InvalidText)?;
        self.editor.body_span_cut_text(self.version, span.start, span.end)
            .map_err(|_| ClipboardError::UnsupportedTarget)
    }

    fn cut_body_span(
        &mut self, clipboard: &mut impl TextClipboard, tab_unchanged: &impl Fn() -> bool,
    ) -> Result<(), ClipboardError> {
        if !tab_unchanged() || self.editor.check_document_edit_policy(self.version).is_err() {
            return Err(ClipboardError::UnsupportedTarget);
        }
        let (version, anchor, caret) = (self.version, self.selection.anchor(), self.caret);
        let anchor = anchor.ok_or(ClipboardError::InvalidText)?;
        let text = self.selected_body_span_cut_text()?;
        // Prevent replacement of a bound source during publication and the one edit.
        let _source = self.file.as_ref().map(|_| self.editor.hold_verified_source(version))
            .transpose().map_err(|_| ClipboardError::UnsupportedTarget)?;
        clipboard.write_confirmed_plain_cut(&text)?;

        if !tab_unchanged() || self.version != version || self.selection.anchor() != Some(anchor) || self.caret != caret
            || self.selected_body_span_cut_text().as_deref() != Ok(text.as_str())
        {
            return Err(ClipboardError::InvalidText);
        }
        let receipt = self.editor.paste_body(version, anchor, caret, "")
            .map_err(|_| ClipboardError::UnsupportedTarget)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    fn finish_text_cut(&mut self, target: TextCut) -> Result<(), ClipboardError> {
        let current = self.text_snapshot().map_err(|_| ClipboardError::InvalidText)?;
        if self.has_body_span() || current.version != target.version || current.paragraph != target.paragraph
            || current.caret != target.caret || current.anchor != target.anchor
            || current.text.get(target.range.clone()) != Some(target.text.as_str())
        {
            return Err(ClipboardError::InvalidText);
        }
        self.cancel_pending_input();
        self.replace(target.range, "");
        Ok(())
    }

    fn cut_nested_text(&mut self, clipboard: &mut impl TextClipboard) -> Result<(), ClipboardError> {
        let focus = self.active_cell_view().ok_or(ClipboardError::UnsupportedTarget)?;
        let version = focus.version;
        let path = focus.path.clone();
        let location = focus.location;
        let page = focus.page;
        let anchor = focus.text_anchor.ok_or(ClipboardError::UnsupportedTarget)?;
        let (address, caret) = body_style_selection::nested_text_position(&path, location)
            .ok_or(ClipboardError::UnsupportedTarget)?;
        let text = self.editor.nested_cell_text(version, &address).map_err(|_| ClipboardError::UnsupportedTarget)?;
        let bytes = text_span(caret, Some(anchor as usize), text).map_err(|_| ClipboardError::InvalidText)?
            .ok_or(ClipboardError::InvalidText)?;
        let selected = text.get(bytes.clone()).ok_or(ClipboardError::InvalidText)?.to_owned();
        let bold = self.editor.nested_text_cut_bold_runs(version, &address, bytes.clone())
            .map_err(|_| ClipboardError::UnsupportedTarget)?;
        clipboard.write_confirmed_text_cut(&selected, &bold)?;

        if !self.active_cell_view().is_some_and(|focus| {
            focus.version == version && focus.path == path && focus.location == location
                && focus.text_anchor == Some(anchor) && focus.page == page
        }) || self.editor.nested_cell_text(version, &address).ok().and_then(|text| text.get(bytes.clone()))
            != Some(selected.as_str())
        {
            return Err(ClipboardError::InvalidText);
        }
        let Some((version, byte)) = self.editor.delete_cell_word(version, &address, Some(bytes), false)
            .map_err(|_| ClipboardError::UnsupportedTarget)? else { return Err(ClipboardError::InvalidText) };
        self.cancel_pending_input();
        self.version = version;
        self.cell_view = None;
        if let CellViewLocation::Caret { cell, paragraph, .. } = location {
            if self.set_cell_view(path, CellViewLocation::Caret { cell, paragraph, byte: byte as u32 }).is_some() {
                return Ok(());
            }
        }
        self.apply_edit(Ok(EditReceipt { version, caret: self.caret }));
        Ok(())
    }

    fn has_paste_target(&self) -> bool {
        !self.has_read_only_body_span() && !self.has_read_only_direct_objects() && !self.has_rectangle_triple_focus()
            && !self.cell_view_active() && self.merged_cell.is_none() && !self.has_picture_focus()
            && self.equation_focus.is_none() && self.text_box_focus.is_none()
    }

    pub(crate) fn can_paste_format(&self, format: PasteFormat) -> bool {
        self.has_paste_target() && self.editor.check_document_edit_policy(self.version).is_ok()
            && match format {
                PasteFormat::Rectangle => self.rectangle_paste_insertion().is_ok_and(|(version, at)| {
                    self.preferred_format() == DocumentFormat::Hwp && self.empty_paste_host(version, at)
                }),
                PasteFormat::Table => self.has_table_paste_target() && self.empty_paste_host(self.version, self.caret),
                PasteFormat::Html => self.has_html_paste_target(),
                PasteFormat::Unicode => true,
                PasteFormat::Png => self.picture_insertion().is_ok(),
                PasteFormat::Equation => self.equation_paste_insertion().is_ok(),
            }
    }

    fn has_table_paste_target(&self) -> bool {
        self.can_paste_choice() && self.body_insertion().is_ok() && self.caret.byte == 0
    }

    fn has_html_paste_target(&self) -> bool {
        self.cell_focus.is_none() && !self.has_body_span()
    }

    fn empty_paste_host(&self, version: DocumentVersion, at: TextPosition) -> bool {
        at.byte == 0 && self.editor.paragraph(version, at.paragraph).is_ok_and(str::is_empty)
    }

    fn rectangle_paste_insertion(&self) -> Result<(DocumentVersion, TextPosition), ClipboardError> {
        if !self.can_paste_choice() || self.view_source().is_err() {
            return Err(ClipboardError::UnsupportedTarget);
        }
        self.body_insertion().map_err(|_| ClipboardError::UnsupportedTarget)
    }

    fn equation_paste_insertion(&self) -> Result<(DocumentVersion, TextPosition), ClipboardError> {
        let (version, at) = self.body_insertion().map_err(|_| ClipboardError::UnsupportedTarget)?;
        if self.editor.paragraph(version, at.paragraph).is_ok_and(|text| at.byte == text.len()) {
            Ok((version, at))
        } else {
            Err(ClipboardError::UnsupportedTarget)
        }
    }

    pub(crate) fn equation_menu_insertion(&self) -> Result<(DocumentVersion, TextPosition), ClipboardError> {
        if !self.has_paste_target() || self.has_rectangle_focus() || self.block_selection_active()
            || self.editor.check_document_edit_policy(self.version).is_err()
        {
            return Err(ClipboardError::UnsupportedTarget);
        }
        self.equation_paste_insertion()
    }

    pub(crate) fn apply_equation_insertion(
        &mut self, version: DocumentVersion, at: TextPosition, format: DocumentFormat, script: &str,
    ) -> Result<(), ClipboardError> {
        let _source = self.file.as_ref().map(|_| self.editor.hold_verified_source(version))
            .transpose().map_err(|_| ClipboardError::UnsupportedTarget)?;
        let version = self.editor.insert_clipboard_equation(version, at, format, script)
            .map_err(|_| ClipboardError::UnsupportedTarget)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version, caret: at }));
        Ok(())
    }

    /// 붙이기 tries the clipboard's forms best first until one goes in.
    fn paste(&mut self, clipboard: &mut impl TextClipboard, tab_unchanged: &impl Fn() -> bool) -> Result<(), ClipboardError> {
        let mut failure = None;
        for attempt in 0.. {
            let Some(read) = clipboard.read_next_paste(attempt) else { break };
            let version = self.version;
            let Err(error) = read.and_then(|input| self.paste_input(input, tab_unchanged)) else { return Ok(()) };
            if self.version != version || error == ClipboardError::Busy || !tab_unchanged() {
                return Err(error);
            }
            failure.get_or_insert(error);
        }
        failure.map_or(Ok(()), Err)
    }

    pub(crate) fn paste_input(&mut self, input: PasteInput, tab_unchanged: &impl Fn() -> bool) -> Result<(), ClipboardError> {
        use jueony_editor_native::clip_model::ClipContent;
        match &input {
            PasteInput::Piece { document, cells } => return self.paste_content(ClipContent::Piece(document), *cells),
            PasteInput::Document(document) => return self.paste_content(ClipContent::Document(document), false),
            PasteInput::Markup(html) => return self.paste_content(ClipContent::Html(html), input.is_cells() && self.pastes_on_cells()),
            PasteInput::Picture(picture) => return self.paste_picture_anywhere(picture),
            PasteInput::Text(Some(text)) if !self.has_paste_target() || (self.cell_focus.is_some() && text.contains(['\r', '\n'])) => {
                let text = text.clone();
                return self.paste_text_anywhere(&text);
            }
            PasteInput::Png(png) if self.picture_insertion().is_err() || self.cell_focus.is_some() => return self.paste_picture_anywhere(png),
            _ => {}
        }
        if !self.has_paste_target() {
            return Err(ClipboardError::UnsupportedTarget);
        }
        let input = match input {
            PasteInput::Piece { .. } | PasteInput::Document(_) | PasteInput::Markup(_) | PasteInput::Picture(_) => {
                return Err(ClipboardError::UnsupportedFormat);
            }
            PasteInput::Equation(script) => {
                let (version, at) = self.equation_paste_insertion()?;
                if !tab_unchanged() { return Err(ClipboardError::UnsupportedTarget); }
                return self.apply_equation_insertion(version, at, self.preferred_format(), &script);
            }
            PasteInput::Png(png) => {
                let (version, at, setup) = self.picture_insertion().map_err(|_| ClipboardError::UnsupportedTarget)?;
                if png.len() as u64 > crate::picture_input::MAX_PNG_BYTES { return Err(ClipboardError::TooLarge); }
                let size = crate::picture_input::inline_dimensions(&png, setup).map_err(|error| match error {
                    DocumentError::ImageLimit => ClipboardError::TooLarge,
                    DocumentError::InvalidImage => ClipboardError::UnsupportedFormat,
                    _ => ClipboardError::UnsupportedTarget,
                })?;
                let _source = self.file.as_ref().map(|_| self.editor.hold_verified_source(version))
                    .transpose().map_err(|_| ClipboardError::UnsupportedTarget)?;
                if !tab_unchanged() { return Err(ClipboardError::UnsupportedTarget); }
                self.insert_picture(version, at, size, &png).map_err(|_| ClipboardError::UnsupportedTarget)?;
                self.cancel_pending_input();
                return Ok(());
            }
            PasteInput::Rectangle(fragment) => {
                let (version, at) = self.rectangle_paste_insertion()?;
                let edit = self.editor.insert_plain_rectangle_fragment(version, at, &fragment)
                    .map_err(|_| ClipboardError::UnsupportedTarget)?;
                self.cancel_pending_input();
                self.apply_edit(Ok(edit));
                return Ok(());
            }
            PasteInput::Table(fragment) => {
                if !self.has_table_paste_target() {
                    return Err(ClipboardError::UnsupportedTarget);
                }
                let result = self.editor.insert_plain_table_fragment(self.version, self.caret, &fragment);
                if result.is_err() { return Err(ClipboardError::UnsupportedTarget); }
                self.apply_edit(result);
                return Ok(());
            }
            PasteInput::Text(text) => text,
            PasteInput::Html(runs) => {
                if !self.has_html_paste_target() {
                    return Err(ClipboardError::UnsupportedTarget);
                }
                let bytes = self.active_selection().map_err(|_| ClipboardError::InvalidText)?
                    .unwrap_or(self.caret.byte..self.caret.byte);
                let range = TextRange { paragraph: self.caret.paragraph, bytes };
                let runs: Vec<_> = runs.iter().map(|(text, bold)| (text.as_str(), *bold)).collect();
                let result = self.editor.paste_inline_body(self.version, range, &runs);
                if result.is_ok() {
                    self.cancel_pending_input();
                }
                self.apply_edit(result);
                return Ok(());
            }
        };
        if self.cell_focus.is_some() {
            if let Some(text) = read_paragraph(input)? {
                let at = self.active_byte();
                let range = self.active_selection().map_err(|_| ClipboardError::InvalidText)?.unwrap_or(at..at);
                self.cancel_pending_input();
                self.replace(range, &text);
            }
            return Ok(());
        }
        if let Some(text) = read_text(input)? {
            let anchor = self.selection.anchor().unwrap_or(self.caret);
            let result = self.editor.paste_body(self.version, anchor, self.caret, &text);
            if result.is_ok() {
                self.cancel_pending_input();
            } else if self.paste_text_anywhere(&text).is_ok() {
                return Ok(());
            }
            self.apply_edit(result);
        }
        Ok(())
    }

    pub fn active_caret_at(&self, byte: usize) -> Result<BodyCaretRect, DocumentError> {
        match self.cell_focus {
            Some(cell) => self.editor.cell_caret_rect(self.version, CellTextPosition { byte, ..cell.caret }),
            None => self.editor.caret_rect(self.version, TextPosition { byte, ..self.caret }),
        }
    }

    pub fn apply_tsf_edit(&mut self, edit: LocatedPendingEdit) {
        if self.has_ordered_object_selection() {
            return;
        }
        if self.has_read_only_body_span() {
            self.cancel_read_only_body_span();
            return;
        }
        if self.cell_view_active() || self.has_body_span() {
            return;
        }
        if !self.text_snapshot().is_ok_and(|snapshot| {
            snapshot.version == edit.expected && snapshot.paragraph == edit.paragraph
        }) {
            self.notice_tsf_error();
            return;
        }
        if let DocumentSourceLocation::Cell(paragraph) = edit.paragraph {
            // Text composed over a block across the cell's paragraphs replaces the block.
            if self.cell_focus.is_some_and(|cell| cell.caret.paragraph == paragraph && edit.bytes == (cell.caret.byte..cell.caret.byte))
                && self.type_over_cell_span(&edit.replacement)
            {
                return;
            }
            if self.cell_focus.is_some_and(|cell| cell.caret.paragraph == paragraph)
                && (self.type_before_cell_ruby(&edit.bytes, &edit.replacement)
                    || self.type_into_cell_field_edge(&edit.bytes, &edit.replacement))
            {
                self.restore_tsf_anchor(&edit);
                return;
            }
            let result = self.editor.type_cell_text(ReplaceCellText {
                version: edit.expected,
                range: CellTextRange { paragraph, bytes: edit.bytes.clone() },
                replacement: &edit.replacement,
            });
            self.apply_cell_edit(result, Some(edit.caret));
            self.give_pending_shape(edit.bytes.start);
            self.restore_tsf_anchor(&edit);
            return;
        }
        let DocumentSourceLocation::Body(paragraph) = edit.paragraph else { return };
        if paragraph == self.caret.paragraph && self.type_before_ruby(&edit.bytes, &edit.replacement) {
            self.give_pending_shape(edit.bytes.start);
            self.restore_tsf_anchor(&edit);
            return;
        }
        let request = ReplaceText {
            version: edit.expected,
            range: TextRange { paragraph, bytes: edit.bytes.clone() },
            replacement: &edit.replacement,
        };
        let result = self.editor.replace_text(request).map(|version| EditReceipt {
            version,
            caret: TextPosition { paragraph, byte: edit.caret },
        });
        self.apply_edit(result);
        self.give_pending_shape(edit.bytes.start);
        self.restore_tsf_anchor(&edit);
    }

    fn restore_tsf_anchor(&mut self, edit: &LocatedPendingEdit) {
        let Some(anchor) = edit.restored_anchor.filter(|&anchor| anchor > edit.caret) else { return };
        if !self.text_snapshot().is_ok_and(|snapshot| {
            snapshot.version.document == edit.expected.document
                && snapshot.version != edit.expected
                && snapshot.paragraph == edit.paragraph && snapshot.caret == edit.caret
                && snapshot.text.is_char_boundary(edit.caret) && snapshot.text.is_char_boundary(anchor)
        }) {
            return;
        }
        match edit.paragraph {
            DocumentSourceLocation::Body(paragraph) => {
                self.set_body_selection(
                    TextPosition { paragraph, byte: edit.caret }, TextPosition { paragraph, byte: anchor }, false,
                );
            }
            DocumentSourceLocation::Cell(paragraph) => {
                self.set_cell_selection(CellTextPosition { paragraph, byte: edit.caret }, anchor);
            }
        }
    }

    pub fn notice_tsf_error(&mut self) {
        self.show_notice("한글 조합 입력을 처리하지 못했습니다.");
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.saved_version != Some(self.version)
    }

    fn agent_selection(&self) -> Result<Option<TextRange>, DocumentError> {
        Ok(self.selected_bytes()?.map(|bytes| TextRange { paragraph: self.caret.paragraph, bytes }))
    }

    pub(crate) fn matches_agent_review_selection(&self, review: &WindowAgentReview) -> bool {
        if review.spans_paragraphs() {
            return self.matches_agent_span(review);
        }
        review.matches_selection(&self.editor, self.agent_selection().ok().flatten().as_ref())
    }

    pub(crate) fn check_agent_read_range_source(&self, review: &WindowAgentReview) -> Result<(), AgentEditError> {
        review.check_read_range_source(&self.editor, self.version)
    }

    pub(crate) fn matches_body_candidate_target(&self, review: &WindowAgentReview) -> bool {
        if self.version != review.version() || self.cell_focus.is_some() {
            return false;
        }
        // The capture already validated the UTF-8 range at this exact version.
        let Some(anchor) = self.selection.anchor().filter(|anchor| {
            anchor.paragraph == self.caret.paragraph && anchor.byte != self.caret.byte
        }) else { return false };
        let bytes = anchor.byte.min(self.caret.byte)..anchor.byte.max(self.caret.byte);
        review.matches_selection(&self.editor, Some(&TextRange { paragraph: self.caret.paragraph, bytes }))
    }

    pub(crate) fn capture_agent_tool_review(
        &self, slots: Option<Vec<TextRange>>,
    ) -> Result<WindowAgentReview, AgentToolPortError> {
        let selection = self.agent_selection().map_err(|error| AgentToolPortError::Edit(AgentEditError::Engine(error)))?
            .ok_or(AgentToolPortError::Edit(AgentEditError::InvalidRange))?;
        WindowAgentReview::capture(&self.editor, self.version, selection, slots)
    }

    pub(crate) fn capture_read_paragraph_review(
        &self, version: DocumentVersion, read: &TextRange,
    ) -> Option<(TextRange, WindowAgentReview)> {
        if self.version != version || self.editor.check_document_edit_policy(version).is_err() {
            return None;
        }
        let range = self.agent_selection().ok().flatten()?;
        if range.paragraph != read.paragraph || range.bytes.is_empty()
            || range.bytes.start < read.bytes.start || range.bytes.end > read.bytes.end
        {
            return None;
        }
        let review = WindowAgentReview::capture(&self.editor, version, range.clone(), None).ok()?;
        Some((range, review))
    }

    pub(crate) fn read_paragraph_editor_identity(&self) -> Arc<()> {
        self.editor.review_identity()
    }

    pub(crate) fn capture_agent_bookmark(&self) -> Result<crate::agent_review::BookmarkTarget, AgentEditError> {
        let (version, at) = self.body_insertion().map_err(|_| AgentEditError::InvalidRange)?;
        crate::agent_review::BookmarkTarget::capture(&self.editor, version, at)
    }

    pub(crate) fn capture_supported_agent_bookmark(&self) -> Result<crate::agent_review::BookmarkTarget, AgentEditError> {
        let target = self.capture_agent_bookmark()?;
        target.check_supported(&self.editor, self.preferred_format())?;
        Ok(target)
    }

    pub(crate) fn propose_agent_bookmark(
        &self, target: crate::agent_review::BookmarkTarget, calls: Vec<crate::agent_review::AddBookmarkCall>,
    ) -> Result<(crate::agent_review::BookmarkReview, crate::agent_review::AgentReviewText), String> {
        let (version, at) = self.body_insertion().map_err(|_| AgentEditError::InvalidRange.to_string())?;
        target.propose(&self.editor, version, at, calls)
    }

    pub(crate) fn apply_agent_bookmark(&mut self, review: crate::agent_review::ApprovedBookmarkReview) -> Result<(), AgentEditError> {
        let (version, at) = self.body_insertion().map_err(|_| AgentEditError::InvalidRange)?;
        let format = self.preferred_format();
        let receipt = review.apply(&mut self.editor, version, at, format)?;
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    pub(crate) fn capture_agent_bookmark_rename(&self) -> Result<crate::agent_review::RenameBookmarkTarget, AgentEditError> {
        let (version, at) = self.body_insertion().map_err(|_| AgentEditError::InvalidRange)?;
        let (_, bookmark) = self.body_bookmark_at_caret().map_err(AgentEditError::Engine)?
            .filter(|(_, bookmark)| bookmark.position == at).ok_or(AgentEditError::InvalidRange)?;
        crate::agent_review::RenameBookmarkTarget::capture(&self.editor, version, bookmark)
    }

    pub(crate) fn capture_supported_agent_bookmark_rename(&self) -> Result<crate::agent_review::RenameBookmarkTarget, AgentEditError> {
        let target = self.capture_agent_bookmark_rename()?;
        target.check_supported(&self.editor, self.preferred_format())?;
        Ok(target)
    }

    pub(crate) fn propose_agent_bookmark_rename(
        &self, target: crate::agent_review::RenameBookmarkTarget, calls: Vec<crate::agent_review::RenameBookmarkCall>,
    ) -> Result<(crate::agent_review::BookmarkReview, crate::agent_review::AgentReviewText), String> {
        let (version, at) = self.body_insertion().map_err(|_| AgentEditError::InvalidRange.to_string())?;
        target.propose(&self.editor, version, at, calls)
    }

    pub(crate) fn capture_agent_bookmark_delete(&self) -> Result<crate::agent_review::DeleteBookmarkTarget, AgentEditError> {
        let (version, _) = self.body_insertion().map_err(|_| AgentEditError::InvalidRange)?;
        let (_, bookmark) = self.body_bookmark_at_caret().map_err(AgentEditError::Engine)?
            .ok_or(AgentEditError::InvalidRange)?;
        crate::agent_review::DeleteBookmarkTarget::capture(&self.editor, version, bookmark)
    }

    pub(crate) fn capture_supported_agent_bookmark_delete(&self) -> Result<crate::agent_review::DeleteBookmarkTarget, AgentEditError> {
        let target = self.capture_agent_bookmark_delete()?;
        target.check_supported(&self.editor, self.preferred_format())?;
        Ok(target)
    }

    pub(crate) fn propose_agent_bookmark_delete(
        &self, target: crate::agent_review::DeleteBookmarkTarget, calls: Vec<crate::agent_review::DeleteBookmarkCall>,
    ) -> Result<(crate::agent_review::DeleteBookmarkReview, crate::agent_review::AgentReviewText), String> {
        let (version, at) = self.body_insertion().map_err(|_| AgentEditError::InvalidRange.to_string())?;
        let bookmark = self.body_bookmark_at_caret().map_err(|error| AgentEditError::Engine(error).to_string())?;
        target.propose(&self.editor, version, at, bookmark.as_ref().map(|(_, bookmark)| bookmark), calls)
    }

    pub(crate) fn apply_agent_bookmark_delete(
        &mut self, review: crate::agent_review::ApprovedDeleteBookmarkReview,
    ) -> Result<(), AgentEditError> {
        let (version, at) = self.body_insertion().map_err(|_| AgentEditError::InvalidRange)?;
        let bookmark = self.body_bookmark_at_caret().map_err(AgentEditError::Engine)?;
        let format = self.preferred_format();
        let updated = review.apply(&mut self.editor, version, at, bookmark.as_ref().map(|(_, bookmark)| bookmark), format)?;
        self.refresh_story_page(updated);
        Ok(())
    }

    /// Places the cell caret through the same check a click uses. Isolated
    /// desktop tests only; the cell footnote view test needs it without the
    /// model loopback feature.
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn select_simple_cell_text_for_test(&mut self, caret: CellTextPosition, anchor: usize) {
        assert_eq!(self.set_cell_selection(caret, anchor), Some(true));
    }

    fn simple_cell_text_selection(&self) -> Result<(u32, CellTextRange), AgentEditError> {
        let focus = self.cell_focus.ok_or(AgentEditError::ChangedContext)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        let paragraph = focus.caret.paragraph;
        let text = self.editor.cell_paragraph(self.version, paragraph).map_err(crate::agent_review::document_error)?;
        let span = text_span(focus.caret.byte, focus.anchor, text)
            .map_err(|_| AgentEditError::InvalidRange)?.ok_or(AgentEditError::InvalidRange)?;
        Ok((page, CellTextRange { paragraph, bytes: span }))
    }

    pub(crate) fn capture_simple_cell_text(
        &self, tab: u64,
    ) -> Result<(crate::agent_review::SimpleCellTextTarget, String), AgentEditError> {
        let (page, range) = self.simple_cell_text_selection()?;
        let format = self.preferred_format();
        let target = crate::agent_review::SimpleCellTextTarget::capture(
            &self.editor, self.version, page, tab, range.clone(), format,
        )?;
        let excerpt = target.excerpt(&self.editor, self.version, page, tab, &range, format)?.to_owned();
        Ok((target, excerpt))
    }

    pub(crate) fn check_simple_cell_text(
        &self, tab: u64, target: &crate::agent_review::SimpleCellTextTarget,
    ) -> Result<(), AgentEditError> {
        let (page, range) = self.simple_cell_text_selection()?;
        target.excerpt(&self.editor, self.version, page, tab, &range, self.preferred_format()).map(|_| ())
    }

    pub(crate) fn apply_simple_cell_text(
        &mut self, tab: u64, review: crate::agent_review::SimpleCellTextReview,
    ) -> Result<(), AgentEditError> {
        let (page, range) = self.simple_cell_text_selection()?;
        let format = self.preferred_format();
        let byte = range.bytes.start + review.replacement_len();
        let updated = review.apply_after_confirmation(true, &mut self.editor, self.version, page, tab, &range, format)?;
        self.publish_cell_caret(updated, CellTextPosition { paragraph: range.paragraph, byte });
        Ok(())
    }

    pub(crate) fn capture_agent_replace_primary(
        &self, paragraph: usize, range: std::ops::Range<usize>,
    ) -> Result<crate::agent_review::ReplacePrimaryTarget, AgentEditError> {
        let cell = self.selected_merged_cell().ok_or(AgentEditError::InvalidRange)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        crate::agent_review::ReplacePrimaryTarget::capture(&self.editor, self.version, page, cell, self.preferred_format(), paragraph, range)
    }

    pub(crate) fn check_agent_replace_primary(&self, target: &crate::agent_review::ReplacePrimaryTarget) -> Result<(), AgentEditError> {
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        target.verify(&self.editor, self.version, page, self.selected_merged_cell(), self.preferred_format())
    }

    pub(crate) fn propose_agent_replace_primary(
        &self, target: crate::agent_review::ReplacePrimaryTarget, calls: &[crate::agent_review::ReplacePrimaryCall],
    ) -> Result<(crate::agent_review::ReplacePrimaryReview, crate::agent_review::AgentReviewText), AgentEditError> {
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        target.propose(&self.editor, self.version, page, self.selected_merged_cell(), self.preferred_format(), calls)
    }

    pub(crate) fn apply_agent_replace_primary(
        &mut self, review: crate::agent_review::ApprovedReplacePrimaryReview,
    ) -> Result<(), AgentEditError> {
        let cell = self.selected_merged_cell().ok_or(AgentEditError::ChangedContext)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        let format = self.preferred_format();
        let version = review.apply(&mut self.editor, self.version, page, cell, format)?;
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: cell.table.anchor, byte: 0 } }));
        self.merged_cell = Some((version, cell));
        Ok(())
    }

    pub(crate) fn capture_agent_split_primary(&self) -> Result<crate::agent_review::SplitPrimaryTarget, AgentEditError> {
        let cell = self.selected_merged_cell().ok_or(AgentEditError::InvalidRange)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        crate::agent_review::SplitPrimaryTarget::capture(&self.editor, self.version, page, cell, self.preferred_format())
    }

    pub(crate) fn propose_agent_split_primary(
        &self, target: crate::agent_review::SplitPrimaryTarget, calls: &[crate::agent_review::SplitPrimaryCall],
    ) -> Result<(crate::agent_review::SplitPrimaryReview, crate::agent_review::AgentReviewText), AgentEditError> {
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        target.propose(&self.editor, self.version, page, self.selected_merged_cell(), self.preferred_format(), calls)
    }

    pub(crate) fn apply_agent_split_primary(
        &mut self, review: crate::agent_review::ApprovedSplitPrimaryReview,
    ) -> Result<(), AgentEditError> {
        let cell = self.selected_merged_cell().ok_or(AgentEditError::ChangedContext)?;
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        let format = self.preferred_format();
        let (version, page) = review.apply(&mut self.editor, self.version, page, Some(cell), format)?;
        self.merged_cell = None;
        self.publish_body_edit(EditReceipt { version, caret: TextPosition { paragraph: cell.table.anchor, byte: 0 } }, Ok(page));
        Ok(())
    }

    pub(crate) fn apply_agent_tool_review(&mut self, review: WindowAgentReview) -> Result<bool, AgentToolPortError> {
        self.apply_agent_tool_review_with(review, validate_page)
    }

    pub(crate) fn applied_read_range_text(&self, original: &TextRange, replacement_len: usize) -> Option<&str> {
        let end = original.bytes.start.checked_add(replacement_len)?;
        self.editor.paragraph(self.version, original.paragraph).ok()?.get(original.bytes.start..end)
    }

    pub(crate) fn capture_agent_history(&self, profile: Option<&Path>)
        -> Result<Option<jueony_editor_native::document_history::ApprovedEditHistory>, String> {
        let Some(profile) = profile else { return Ok(None); };
        self.editor.capture_approved_edit_history(self.version, profile, self.preferred_format())
            .map_err(|_| "업무 원본이 바뀌었거나 잠겨 있어 AI 제안을 적용할 수 없습니다.".into())
    }

    pub(crate) fn record_agent_history(
        &self, history: jueony_editor_native::document_history::ApprovedEditHistory,
    ) -> std::io::Result<()> {
        history.record(&self.editor, self.version)
    }

    fn apply_agent_tool_review_with(
        &mut self, review: WindowAgentReview,
        validate: impl Fn(jueony_editor_native::PageLayout, u32) -> Result<DocumentPage, DocumentError>,
    ) -> Result<bool, AgentToolPortError> {
        let selection = self.agent_review_apply_selection(&review);
        let format = self.preferred_format();
        let displayed = self.page().map_or(0, |page| page.index);
        let (receipt, page) = review.apply(&mut self.editor, self.version, selection, format, displayed, validate)?;
        let Some(page) = page else {
            return Ok(false);
        };
        self.publish_body_edit(receipt, Ok(page));
        Ok(true)
    }

    #[cfg(test)]
    pub fn capture_agent_edit(&self) -> Result<AgentEditCapture, AgentEditError> {
        let bytes = self.selected_bytes().map_err(AgentEditError::Engine)?
            .ok_or(AgentEditError::InvalidRange)?;
        AgentEditCapture::capture(&self.editor, self.version, TextRange { paragraph: self.caret.paragraph, bytes })
    }

    pub(crate) fn document_version(&self) -> DocumentVersion {
        self.version
    }

    pub(crate) fn reference_editor(&self) -> &Jueony {
        &self.editor
    }

    pub fn is_current_version(&self, version: DocumentVersion) -> bool {
        self.version == version
    }

    pub(crate) fn follow_comparison(
        &mut self, comparison: &DocumentComparison, other: &Jueony, selection: ComparisonSelection,
    ) -> Option<[BodyCaretRect; 2]> {
        if comparison.before_version() != self.version {
            return None;
        }
        let target = comparison.resolve_destination(&self.editor, other, ComparisonSide::Before, selection).ok()??;
        match target.location {
            DocumentSourceLocation::Body(paragraph) => {
                let caret = TextPosition { paragraph, byte: 0 };
                let rect = self.editor.caret_rect(self.version, caret).ok()?;
                self.set_body_selection(caret, caret, true)?;
                Some([rect; 2])
            }
            DocumentSourceLocation::Cell(paragraph) => {
                if comparison_cell_is_merged(comparison, selection) {
                    let (focus, bounds) = self.comparison_merged_focus(paragraph)?;
                    self.publish_cell_view(focus)?;
                    self.show_notice("현재본의 병합 셀 시작 위치를 강조했습니다.");
                    return Some(bounds);
                }
                let caret = CellTextPosition { paragraph, byte: 0 };
                let rect = self.editor.cell_caret_rect(self.version, caret).ok()?;
                let page = document_page(&self.editor, self.version, rect.page_index).ok()?;
                self.set_cell_selection(caret, 0)?;
                self.page = Some(page);
                Some([rect; 2])
            }
        }
    }

    pub(crate) fn comparison_target_visibility<'a>(
        &'a self, comparison: &'a DocumentComparison, targets: impl Iterator<Item = ComparisonSelection> + 'a,
    ) -> impl Iterator<Item = bool> + 'a {
        let page = std::cell::OnceCell::new();
        targets.map(move |selection| {
            let Some(cell) = comparison_cell(comparison, selection).filter(|cell| cell.span != (1, 1)) else {
                return true;
            };
            comparison.before_version() == self.version && page.get_or_init(|| self.comparison_merged_page()).as_ref()
                .is_some_and(|page| comparison_merged_region(page, cell.address).is_some())
        })
    }

    fn comparison_merged_page(&self) -> Option<DocumentPage> {
        let layout = self.editor.page_layout(self.version, 0..1).ok()?;
        if layout.total_pages != 1 {
            return None;
        }
        validate_page(layout, 0).ok()
    }

    fn comparison_merged_focus(&self, paragraph: CellParagraph) -> Option<(CellViewFocus, [BodyCaretRect; 2])> {
        let version = self.version;
        let page = self.comparison_merged_page()?;
        let region = comparison_merged_region(&page, paragraph)?;
        let path = CellTablePath::new(paragraph.table, &[]).ok()?;
        let cell = CellCoordinate { row: paragraph.row, column: paragraph.column };
        let (owner_page, block) = self.editor.cell_view_resolver(version).ok()?.block(&path, cell, cell)?;
        if owner_page != page.index || block.as_slice() != [region] {
            return None;
        }
        let location = CellViewLocation::Block { anchor: cell, focus: cell };
        let bounds = [region.x, region.x + region.width].map(|x| BodyCaretRect {
            page_index: owner_page, x, y: region.y, height: region.height, turned: false
        });
        Some((CellViewFocus {
            version, path, location, text_anchor: None, page: owner_page, caret: None, block, input_field: None,
        }, bounds))
    }

    pub(crate) fn compare_body(&self, other: &Jueony, version: DocumentVersion) -> Result<DocumentComparison, DocumentCompareError> {
        compare_documents_with_flat_table(&self.editor, self.version, other, version)
    }

    #[cfg(test)]
    pub fn apply_agent_edit(&mut self, edit: ApprovedAgentEdit) -> Result<bool, AgentEditError> {
        match edit.apply(&mut self.editor, self.version)? {
            AgentEditOutcome::Applied(receipt) => {
                self.apply_edit(Ok(receipt));
                Ok(true)
            }
            AgentEditOutcome::Unchanged(_) => Ok(false),
        }
    }

    pub fn dirty_version(&self) -> Option<DocumentVersion> {
        self.has_unsaved_changes().then_some(self.version)
    }

    pub fn recovery_snapshot(&self, version: DocumentVersion) -> Result<DraftSnapshot, DocumentError> {
        self.recovery_snapshot_with(version, &[])
    }

    /// [`Self::recovery_snapshot`] with what is being typed on an editing screen or in a memo box
    /// put into the draft; the document stays as it is.
    pub(crate) fn recovery_snapshot_with(
        &self, version: DocumentVersion, typed: &[jueony_editor_native::TypedStory],
    ) -> Result<DraftSnapshot, DocumentError> {
        let selection = self.draft_text_box.filter(|(captured, _, selection)| {
            *captured == version
                && self.page().is_some_and(|page| self.text_box_focus == Some((version, page.index, selection.owner())))
                && (self.supports_draft_text_box(selection.owner()) || self.holds_story_draft(*selection)
                    || self.holds_rotated_draft(*selection))
        }).map(|(_, _, selection)| selection);
        let display_name = self.file_path().and_then(Path::file_name)
            .map_or_else(|| "제목 없음".to_owned(), |name| name.to_string_lossy().into_owned());
        let captured_at_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).ok()
            .and_then(|duration| u64::try_from(duration.as_millis()).ok())
            .unwrap_or_default();
        let metadata = jueony_editor_native::DraftRecoveryMetadata {
            workspace_id: None,
            display_name,
            dirty: self.has_unsaved_changes() || !typed.is_empty(),
            captured_at_ms,
        };
        if !typed.is_empty() {
            // A place the draft cannot take it at leaves the draft of the document alone.
            return match DraftSnapshot::capture_typed(&self.editor, version, self.preferred_format(), typed) {
                Ok(snapshot) => Ok(snapshot.with_metadata(metadata)),
                Err(_) => self.recovery_snapshot_with(version, &[]),
            };
        }
        let mut snapshot = DraftSnapshot::capture(&self.editor, version, self.preferred_format())?
            .with_text_box_selection(selection.or_else(|| self.cell_text_box_draft_selection(version))
                .or_else(|| self.group_draft_selection(version))).with_metadata(metadata);
        if let Some((captured, page, selection)) = self.draft_text_box
            && self.has_unsaved_changes() && self.version == version && captured == version
            && page >= 2 && self.page().is_some_and(|current| current.index == page)
            && self.selected_text_box_for_edit().is_ok_and(|current| {
                (self.text_box_view_matches(&current) && selection.restore(current.owner, &current.original).is_some())
                    || self.holds_later_story(&current, selection)
            })
        {
            snapshot.prepare_later_text_box_selection(page, selection);
        }
        Ok(snapshot)
    }

    pub fn file_path(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    pub(crate) fn rename_workspace_binding(
        &mut self, store: &mut jueony_editor_native::workspaces::WorkspaceStore,
        prepared: jueony_editor_native::workspaces::PreparedDocumentRename,
    ) -> std::io::Result<()> {
        let target = self.editor.rename_workspace_binding(self.version, store, prepared)?;
        self.file = Some(target);
        Ok(())
    }

    pub(crate) fn workspace_history_document_id(
        &self, store: &mut jueony_editor_native::workspaces::WorkspaceStore,
        workspace: jueony_editor_native::workspaces::WorkspaceId,
    ) -> std::io::Result<Option<String>> {
        self.editor.workspace_history_document_id(self.version, store, workspace)
    }

    pub(crate) fn body_formatting_target(&self) -> BodyFormattingTarget {
        BodyFormattingTarget {
            owner: self.formatting_owner.clone(),
            version: self.version,
            file: self.file.clone(),
            caret: self.caret,
            anchor: self.selection.anchor(),
            cell_view: self.formatting_cell_view(),
            picture: self.picture_focus,
            picture_pair: self.picture_pair_focus,
            equation: self.equation_focus,
            text_box: self.text_box_focus,
        }
    }

    pub(crate) fn matches_body_formatting_target(&self, target: &BodyFormattingTarget) -> bool {
        Arc::ptr_eq(&self.formatting_owner, &target.owner)
            && self.version == target.version
            && self.file == target.file
            && self.caret == target.caret
            && self.selection.anchor() == target.anchor
            && self.cell_focus.is_none()
            && self.formatting_cell_view() == target.cell_view
            && self.picture_focus == target.picture
            && self.picture_pair_focus == target.picture_pair
            && self.equation_focus == target.equation
            && self.text_box_focus == target.text_box
    }

    fn formatting_cell_view(&self) -> Option<(CellTablePath, CellViewLocation, Option<u32>)> {
        self.active_cell_view().map(|focus| (focus.path.clone(), focus.location, focus.text_anchor))
    }

    pub(crate) fn verified_view_source(&self) -> Result<jueony_editor_native::view_preferences::VerifiedViewSource, FileError> {
        self.editor.verified_view_source(self.version)
    }

    pub(crate) fn view_source(&self) -> Result<(PathBuf, jueony_editor_native::view_preferences::DocumentContentFingerprint), FileError> {
        self.editor.view_source(self.version)
    }

    pub(crate) fn prepare_file_open(&self, path: PathBuf) -> Result<jueony_editor_native::PreparedFileOpen, FileError> {
        crate::security_level::follow_for_linked_pictures();
        self.editor.prepare_file_open(path)
    }

    pub(crate) fn attach_prepared_file(&mut self, prepared: jueony_editor_native::PreparedPlainFile) -> Result<(), FileError> {
        let path = prepared.path().to_owned();
        let version = self.editor.attach_prepared_file(prepared)?;
        self.activate_open_file(version, path)
    }

    pub(crate) fn write_password_copy(
        &self, target: PathBuf, password: &[u8], confirmation: &[u8],
    ) -> Result<(), FileError> {
        self.editor.export_password_protected_copy(self.version, target, self.preferred_format(), password, confirmation)
            .map(|_| ())
            .map_err(|error| match error {
                jueony_editor_native::PasswordCopyError::File(error) => error,
                jueony_editor_native::PasswordCopyError::InvalidConfirmation => FileError::InvalidTarget,
            })
    }

    pub(crate) fn capture_view_selection(
        &self, fingerprint: jueony_editor_native::view_preferences::DocumentContentFingerprint,
    ) -> Option<jueony_editor_native::view_preferences::StoredBodySelection> {
        if self.has_unsaved_changes() || self.cell_focus.is_some() || self.cell_view_active()
            || self.selected_equation().is_some()
        {
            return None;
        }
        let anchor = self.selection.anchor().filter(|_| !self.has_read_only_body_span()).unwrap_or(self.caret);
        jueony_editor_native::view_preferences::StoredBodySelection::capture(
            fingerprint, anchor, self.caret,
            |paragraph| self.editor.paragraph(self.version, paragraph).ok(),
        ).ok()
    }

    pub(crate) fn restore_view_selection(
        &mut self, fingerprint: jueony_editor_native::view_preferences::DocumentContentFingerprint,
        selection: jueony_editor_native::view_preferences::StoredBodySelection,
    ) {
        let version = self.version;
        let Ok((anchor, focus)) = selection.restore(fingerprint, |paragraph| self.editor.paragraph(version, paragraph).ok()) else {
            return;
        };
        let Ok(rect) = self.editor.caret_rect(version, focus) else { return };
        let Ok(page) = document_page(&self.editor, version, rect.page_index) else { return };
        if self.version == version && self.set_pointer_selection(focus, anchor).is_some() {
            self.page = Some(page);
        }
    }

    pub fn preferred_format(&self) -> DocumentFormat {
        self.file_path().and_then(document_format).or(self.recovered_format).unwrap_or_else(crate::phrases::new_save_format)
    }

    /// The UI asks about unsaved changes before attempting to replace the current view.
    pub fn new_document(&mut self) -> Result<(), DocumentError> {
        self.new_document_with_defaults(Default::default())
    }

    pub(crate) fn new_document_with_defaults(
        &mut self, defaults: jueony_editor_native::view_preferences::NewDocumentDefaults,
    ) -> Result<(), DocumentError> {
        let version = self.editor.create_new_document(
            defaults.paper, defaults.font_ids, crate::phrases::new_document_binding(), crate::phrases::new_document_program(),
        )?;
        if let Some(stamp) = document_info::new_document_stamp() {
            document_info::stamp_new_document(&mut self.editor, version, &stamp);
        }
        self.activate_document(version)?;
        self.saved_version = Some(version);
        self.file = None;
        self.recovered_format = None;
        self.show_notice("새 문서를 열었습니다.");
        Ok(())
    }

    /// 바탕 문서: a new document starts as the content of `template`, untitled, so 저장 asks for
    /// a name and the template file itself is never written.
    pub(crate) fn new_document_from_template(&mut self, template: PathBuf) -> Result<(), FileError> {
        let mut version = self.editor.open_file(template)?;
        if let Some(stamp) = document_info::new_document_stamp() {
            let shown = crate::field_input_dialog::user_info_values(crate::phrases::preference_text);
            version = document_info::start_from_template(&mut self.editor, version, &stamp, &shown);
        }
        self.activate_document(version).map_err(FileError::Document)?;
        self.saved_version = Some(version);
        self.file = None;
        self.recovered_format = None;
        self.show_notice("바탕 문서로 새 문서를 열었습니다.");
        Ok(())
    }

    /// Remakes the untouched startup document on 새 문서's paper, fonts and 제본, without a notice.
    pub(crate) fn restart_blank_with_defaults(
        &mut self, defaults: jueony_editor_native::view_preferences::NewDocumentDefaults,
    ) -> Result<(), DocumentError> {
        let notice = self.notice.take();
        let made = self.new_document_with_defaults(defaults);
        self.notice = notice;
        made
    }

    pub fn open_file(&mut self, path: PathBuf) -> Result<(), FileError> {
        crate::security_level::follow_for_linked_pictures();
        let version = self.editor.open_file(path.clone())?;
        self.activate_open_file(version, path)
    }

    fn activate_open_file(&mut self, version: DocumentVersion, path: PathBuf) -> Result<(), FileError> {
        self.activate_document(version).map_err(FileError::Document)?;
        self.bind_workspace_edit_policy(version, &path);
        self.saved_version = Some(version);
        self.file = Some(path);
        self.recovered_format = None;
        self.read_pictures_beside_document();
        self.show_notice("문서를 열었습니다.");
        Ok(())
    }

    pub(crate) fn restore_claimed_untitled(
        &mut self, draft: crate::recovery_prompt::ClaimedRecoveryDraft,
    ) -> Result<(), DocumentError> {
        self.restore_untitled(&draft.snapshot)?;
        self.recovery_claim = Some(draft.claim);
        Ok(())
    }

    fn release_recovery_claim(&mut self) {
        self.recovery_claim = None;
    }

    pub fn restore_untitled(&mut self, snapshot: &DraftSnapshot) -> Result<(), DocumentError> {
        let version = self.restore_snapshot(snapshot)?;
        self.activate_document(version)?;
        self.saved_version = None;
        self.file = None;
        self.recovered_format = Some(snapshot.format());
        if let Some((index, selection)) = snapshot.captured_text_box_selection() {
            if let Some((page, caret)) = Self::later_text_box_target(&self.editor, version, index, selection)
                .or_else(|| Self::later_story_target(&self.editor, version, index, selection))
                && self.set_pointer_selection(caret, caret).is_some()
            {
                self.page = Some(page);
                self.text_box_focus = Some((version, index, selection.owner()));
                self.draft_text_box = Some((version, index, selection));
            }
        } else if let Some(selection) = snapshot.text_box_selection() {
            let owner = selection.owner();
            if self.supports_draft_text_box(owner)
                && (snapshot.has_verified_integrity_envelope()
                    || self.page().is_some_and(|page| page.text_boxes.len() == 1))
                && self.editor.body_object_text(self.version, owner, BodyObjectStory::TextBox, 0)
                    .is_ok_and(|text| selection.restore(owner, text).is_some())
            {
                self.text_box_focus = Some((self.version, 0, owner));
                self.draft_text_box = Some((self.version, 0, selection));
            } else if snapshot.has_verified_integrity_envelope()
                && let Some((page, caret)) = self.draft_text_box_second_page(owner)
                && self.version == version
                && self.editor.body_object_text(version, owner, BodyObjectStory::TextBox, 0)
                    .is_ok_and(|text| selection.restore(owner, text).is_some())
                && self.set_pointer_selection(caret, caret).is_some()
            {
                let index = page.index;
                self.page = Some(page);
                self.text_box_focus = Some((version, index, owner));
                self.draft_text_box = Some((version, index, selection));
            } else if snapshot.has_verified_integrity_envelope() {
                // A multi-paragraph story binds its range to every paragraph of the same owner.
                if !self.restore_story_draft(version, selection) {
                    // A rotated box binds its range to the painted rotation as well; a group
                    // child binds it to its child path. Each reader rejects the others' digests.
                    if !self.restore_rotated_draft(version, selection) && !self.restore_cell_text_box_draft(version, selection) {
                        self.restore_group_draft(version, selection);
                    }
                }
            }
        }
        self.show_notice("자동 복구 초안을 열었습니다. 저장할 때 새 이름을 선택하세요.");
        Ok(())
    }

    fn activate_document(&mut self, version: DocumentVersion) -> Result<(), DocumentError> {
        let next_page = first_page(&self.editor, version);
        let replace = next_page.and_then(|page| self.editor.close_document(self.version).map(|()| page));
        let page = match replace {
            Ok(page) => page,
            Err(error) => {
                // Release the new candidate and keep the previous view on failure.
                let _ = self.editor.close_document(version);
                return Err(error);
            }
        };
        // A document opened or made now is not refreshed for 사용자 정보 changed before it came.
        self.user_info_seen = crate::phrases::user_info_generation();
        self.show_document(version, page);
        Ok(())
    }

    /// Shows `version` from `page` and drops the view state of the document shown before. The
    /// caller has already closed that document, or the engine closed it.
    fn show_document(&mut self, version: DocumentVersion, page: DocumentPage) {
        self.version = version;
        self.linked_original_name = None;
        self.linked_original_source = None;
        self.release_recovery_claim();
        self.draft_text_box = None;
        self.group_draft = None;
        self.cell_text_box_draft = None;
        self.restored_group_child = None;
        self.caret = START;
        self.bookmark_history = bookmark_navigation::BookmarkHistory::default();
        self.selection.clear();
        self.cell_focus = None;
        // An equation, picture, text box or rectangle selected in the document shown before
        // belongs to that document. `selected_equation` and its kin already ignore it because
        // its version is gone, but paste eligibility reads the raw focus and would refuse.
        self.clear_pointer_object_focus();
        self.page = Some(page);
        self.cancel_pending_input();
    }

    pub fn save_file(&mut self) -> Result<(), FileError> {
        // 한글 2024 (12-16): a save makes every 상호 참조 show what its target is now.
        self.refresh_cross_references();
        self.stamp_summary_for_save();
        let receipt = self.editor.save_document(self.version)?;
        self.mark_saved(receipt);
        Ok(())
    }

    /// 한글 표준 문서(*.hwpx) 백그라운드 저장: the changed document is written on another thread while
    /// editing goes on; `finish_background_save` puts it into the file.
    pub(crate) fn start_background_save(&mut self) -> Result<(), FileError> {
        self.refresh_cross_references();
        self.stamp_summary_for_save();
        let version = self.version;
        let job = self.editor.bound_encode_job(version).ok_or(FileError::NoFileBinding)?;
        let worker = std::thread::Builder::new().name("background-save".to_owned()).spawn(job).map_err(|_| FileError::WriteFailed)?;
        self.background_save = Some((worker, version));
        Ok(())
    }

    /// Ends a 백그라운드 저장 whose bytes are ready, or with `wait` any; None while there is nothing
    /// to end. Changes made since it began stay unsaved.
    pub(crate) fn finish_background_save(&mut self, wait: bool) -> Option<Result<(), FileError>> {
        if !wait && self.background_save.as_ref().is_some_and(|(worker, _)| !worker.is_finished()) {
            return None;
        }
        let (worker, version) = self.background_save.take()?;
        let encoded = worker.join().unwrap_or(Err(DocumentError::EngineFailure)).map_err(FileError::Document);
        let saved = encoded.and_then(|bytes| self.editor.save_encoded(version, bytes));
        Some(match saved {
            Ok(receipt) => {
                self.mark_saved(receipt);
                Ok(())
            }
            Err(error) => {
                self.show_notice("백그라운드 저장을 끝내지 못했습니다. 문서를 다시 저장하세요.");
                Err(error)
            }
        })
    }

    pub(crate) fn background_saving(&self) -> bool {
        self.background_save.is_some()
    }

    pub const HISTORY_SAVE_WARNING: &str = "문서를 저장했지만 업무 문서 이력을 기록하지 못했습니다.";

    pub fn save_workspace_file(
        &mut self, new_path: Option<PathBuf>, directory: &Path,
        workspace: jueony_editor_native::workspaces::WorkspaceId,
    ) -> Result<(), FileError> {
        let Ok(mut store) = jueony_editor_native::workspaces::WorkspaceStore::open(directory) else {
            match new_path {
                Some(path) => self.save_new_file(path)?,
                None => self.save_file()?,
            }
            self.show_notice(Self::HISTORY_SAVE_WARNING);
            return Ok(());
        };
        let copy = new_path.is_some();
        self.refresh_cross_references();
        self.stamp_summary_for_save();
        let (receipt, history) = self.editor.save_document_with_automatic_history(self.version, new_path, &mut store, workspace)?;
        if copy {
            self.bind_workspace_edit_policy(receipt.version, &receipt.path);
        }
        self.mark_saved(receipt);
        if history.is_err() {
            self.show_notice(Self::HISTORY_SAVE_WARNING);
        }
        Ok(())
    }

    pub fn save_new_file(&mut self, path: PathBuf) -> Result<(), FileError> {
        self.refresh_cross_references();
        self.stamp_summary_for_save();
        let receipt = self.editor.save_new_file(self.version, path)?;
        self.bind_workspace_edit_policy(receipt.version, &receipt.path);
        self.mark_saved(receipt);
        Ok(())
    }

    fn bind_workspace_edit_policy(&mut self, version: DocumentVersion, path: &Path) {
        use crate::profile_directory::{ProfileArea, ProfileDirectory};
        #[cfg(test)]
        {
            #[cfg(feature = "native-isolated-desktop-tests")]
            if crate::profile_directory::MACRO_TEST_PROFILE.with_borrow(Option::is_none) {
                return;
            }
            #[cfg(not(feature = "native-isolated-desktop-tests"))]
            return;
        }
        #[allow(unreachable_code)]
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces)
            .and_then(|profile| profile.ensure()).ok();
        #[allow(unreachable_code)]
        self.editor.bind_workspace_edit_policy(version, profile, path.to_owned());
    }

    pub(crate) fn hold_pdf_output_source(&self) -> Result<Option<std::fs::File>, FileError> {
        self.file.as_ref().map(|_| self.editor.hold_verified_source(self.version)).transpose()
    }

    pub fn export_pdf(&mut self, path: PathBuf) -> Result<(), FileError> {
        let pages = self.page_count().map_err(FileError::Document)?;
        self.editor.export_new_pdf(self.version, 0..pages, path)?;
        self.show_notice("PDF를 내보냈습니다.");
        Ok(())
    }

    pub fn page_count(&self) -> Result<u32, DocumentError> {
        self.editor.page_layout(self.version, 0..0).map(|layout| layout.total_pages)
    }

    /// 미리 보기 이미지 저장: page 1 drawn small (24 dpi, as a file browser's thumbnail) as the PNG
    /// preview the next save writes. False when it cannot be drawn.
    pub(crate) fn store_preview_image(&mut self) -> bool {
        let Ok(pdf) = self.editor.pdf_bytes(self.version, 0..1) else { return false };
        let mut png = None;
        // Windows' PDF drawing runs off the window's own thread.
        let drawn = std::thread::scope(|scope| scope.spawn(|| crate::print_raster::render_pages(&pdf, 0..1, 24, |page| {
            let rgb: Vec<u8> = page.bgrx.chunks_exact(page.stride)
                .flat_map(|row| row[..page.width as usize * 4].chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0]]))
                .collect();
            png = Some(crate::chart_image::encode_png(page.width, page.height, &rgb));
            std::ops::ControlFlow::Continue(())
        }).is_ok()).join().unwrap_or(false));
        let Some(png) = png.filter(|_| drawn) else { return false };
        self.editor.set_preview_png(self.version, png).is_ok()
    }

    /// 텍스트 저장 › 줄바꿈 유지: the text as the pages lay it out, one laid-out line per line.
    pub(crate) fn laid_out_text(&self) -> Option<String> {
        let count = self.page_count().ok()?;
        let layout = self.editor.page_layout(self.version, 0..count).ok()?;
        let mut lines: Vec<String> = Vec::new();
        for page in &layout.pages {
            let mut runs: Vec<&jueony_editor_native::PageTextRun> = page.text.iter().filter(|run| !run.text.is_empty()).collect();
            runs.sort_by(|a, b| a.baseline_y.total_cmp(&b.baseline_y).then(a.bounds.x.total_cmp(&b.bounds.x)));
            let mut current = String::new();
            let mut line: Option<(f64, f64)> = None;
            for run in runs {
                match line {
                    // Same line: a visible gap between runs is a space.
                    Some((baseline, right)) if (run.baseline_y - baseline).abs() <= run.bounds.height * 0.4 => {
                        let gap = run.bounds.x - right;
                        if gap > run.bounds.height * 0.2 && !current.ends_with(' ') && !run.text.starts_with(' ') {
                            current.push(' ');
                        }
                    }
                    Some(_) => lines.push(std::mem::take(&mut current).trim_end().to_owned()),
                    None => {}
                }
                current.push_str(&run.text);
                line = Some((run.baseline_y, run.bounds.x + run.bounds.width));
            }
            if line.is_some() {
                lines.push(current.trim_end().to_owned());
            }
        }
        Some(lines.join("\r\n"))
    }

    /// 텍스트 문서로 저장: the body paragraphs, one per line, in code `code` (see
    /// `text_import::TEXT_CODES`). Err names why when it cannot be written.
    pub(crate) fn save_text_copy(&self, path: &Path, code: usize) -> Result<(), &'static str> {
        let text = if crate::phrases::preference(crate::phrases::TEXT_KEEP_LINES) {
            self.laid_out_text().ok_or("쪽의 줄을 읽을 수 없습니다.")?
        } else {
            self.body_paragraph_texts().into_iter().map(|(_, text)| text).collect::<Vec<_>>().join("\r\n")
        };
        let bytes = crate::text_import::encode(&text, code).ok_or("한국어(KS 완성형)로 쓸 수 없는 글자가 있습니다. 다른 코드를 고르세요.")?;
        std::fs::write(path, bytes).map_err(|_| "텍스트 문서를 쓸 수 없습니다.")
    }

    /// 인터넷 문서로 저장: writes the document as HTML at `path`; the document stays bound to its
    /// own file.
    /// 금칙 문자's lists on the stored lines of the file at `path` (the 바탕 문서); true when it changed.
    pub(crate) fn apply_line_rules_to_file(path: &Path) -> Result<bool, FileError> {
        let mut editor = jueony_editor_native::open();
        let version = editor.open_file(path.to_path_buf())?;
        match editor.apply_line_break_rule(version).map_err(FileError::Document)? {
            Some(version) => editor.save_document(version).map(|_| true),
            None => Ok(false),
        }
    }

    pub(crate) fn save_html_copy(&self, path: &Path) -> bool {
        if crate::phrases::preference_text(crate::phrases::HTML_SAVE_KIND).trim() == "1" {
            use jueony_editor_native::office_formats::{OfficeFormat, export};
            return self.conversion_source().and_then(|(bytes, title)| export(&bytes, &title, OfficeFormat::Html).ok())
                .is_some_and(|made| std::fs::write(path, made.bytes).is_ok());
        }
        let title = self.file_path().and_then(Path::file_stem).map_or_else(|| "빈 문서".to_owned(), |stem| stem.to_string_lossy().into_owned());
        self.editor.export_html(self.version, &title).is_some_and(|html| std::fs::write(path, html).is_ok())
    }

    /// 동시 저장: the saved document again as `kind` (0 PDF, 1 HWP, 2 HWPX, 3 HTML) in `folder` (beside the
    /// document when none), under the document's name. Returns where it went.
    pub(crate) fn save_companion_copy(&self, kind: u8, folder: Option<&Path>) -> Option<PathBuf> {
        let saved = self.file_path()?;
        let extension = ["pdf", "hwp", "hwpx", "htm"].get(usize::from(kind))?;
        let target = folder.map_or_else(|| saved.parent().map(Path::to_path_buf), |folder| Some(folder.to_path_buf()))?
            .join(saved.file_stem()?).with_extension(extension);
        if target == saved {
            // Already saved in that format there.
            return Some(target);
        }
        // A plain file beside a protected one would give its content away.
        if self.protection().open_password && matches!(kind, 0 | 3) {
            return None;
        }
        if kind == 3 {
            return self.save_html_copy(&target).then_some(target);
        }
        let bytes = match kind {
            0 => self.editor.pdf_bytes(self.version, 0..self.page_count().ok()?).ok()?,
            1 => self.editor.encode_companion(self.version, DocumentFormat::Hwp).ok()?,
            _ => self.editor.encode_companion(self.version, DocumentFormat::Hwpx).ok()?,
        };
        std::fs::write(&target, bytes).ok()?;
        Some(target)
    }

    /// The document as it stands now, as a file of its own to give away: under its own passwords.
    pub(crate) fn protected_copy(&self, format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        if self.protection().distribution.is_some() {
            return Err(DocumentError::ProtectedDocument);
        }
        self.editor.encode_companion(self.version, format)
    }

    pub fn browse_page(&mut self, direction: PageDirection) -> Result<bool, DocumentError> {
        let displayed = self.page().map_or(0, |page| page.index);
        let count = self.page_count()?;
        if count == 0 {
            return Err(DocumentError::InvalidPageRange);
        }
        let next = match direction {
            PageDirection::Previous => displayed.saturating_sub(1),
            PageDirection::Next => displayed.saturating_add(1).min(count - 1),
        };
        if next == displayed {
            return Ok(false);
        }
        self.clear_wrapped_line_end();
        let page = document_page(&self.editor, self.version, next)?;
        self.clear_rectangle_focus();
        self.clear_picture_pair_focus();
        self.page = Some(page);
        self.cancel_read_only_body_span();
        self.show_notice(format!("{} / {count}쪽", next + 1));
        Ok(true)
    }

    pub fn print_pdf(&self, pages: Range<u32>, omit: u8) -> Result<Vec<u8>, DocumentError> {
        self.editor.print_pdf_bytes(self.version, pages, omit)
    }

    /// The number each page prints, for 쪽 번호 기준으로 인쇄.
    pub fn printed_page_numbers(&self) -> Result<Vec<u32>, DocumentError> {
        self.editor.printed_page_numbers(self.version)
    }

    /// [`Self::print_preview_pdf`] as a job for another thread.
    pub(crate) fn pdf_pages_job(&self, pages: &[u32]) -> Result<jueony_editor_native::PagesJob, DocumentError> {
        if cfg!(test) {
            let made = self.print_preview_pdf(pages);
            return Ok(Box::new(move || made));
        }
        self.editor.pdf_pages_job(self.version, pages.to_vec())
    }

    pub fn print_preview_pdf(&self, pages: &[u32]) -> Result<Vec<u8>, DocumentError> {
        self.editor.preview_pdf_pages(self.version, pages)
    }

    pub fn show_notice(&mut self, message: impl Into<String>) {
        self.notice = Some(message.into());
    }

    fn mark_saved(&mut self, receipt: SaveReceipt) {
        self.release_recovery_claim();
        self.saved_version = Some(receipt.version);
        self.file = Some(receipt.path);
        self.recovered_format = None;
        self.show_notice("문서를 저장했습니다.");
    }

    pub fn cancel_pending_input(&mut self) {
        self.clear_wrapped_line_end();
        self.pending_high_surrogate = None;
    }

    pub fn committed_unit(&mut self, unit: u16) -> bool {
        if unit == 8 && self.delete_chosen() {
            return true;
        }
        if self.has_ordered_object_selection() {
            return false;
        }
        if unit == 8 {
            if self.pending_high_surrogate.take().is_some() {
                return false;
            }
            self.leave_tracked_deletion(true);
            // BackSpace before a 덧말 leaves the caret before it; one that lands on a 덧말 took
            // what was after it.
            let side = self.caret_ruby_side();
            if side == Some(true) {
                // Right after a 덧말 the window asks first (덧말을 지울까요?) and deletes it.
                return true;
            }
            let done = self.backspace();
            self.keep_ruby_side(side.or(Some(true)));
            return done;
        }
        if self.has_body_span() {
            return self.type_over_body_span(unit);
        }
        if unit == 13 {
            self.cancel_pending_input();
            // Enter in a cell of a table inside a table cell splits its paragraph (12-18).
            if let Some(done) = self.split_nested_cell_paragraph() {
                return done;
            }
            if self.cell_focus.is_some() {
                // Enter splits the cell's paragraph, as in Hangul (12-16).
                self.split_focused_cell_paragraph();
                return true;
            }
            let result = self.editor.split_paragraph(self.version, self.caret);
            self.apply_edit(result);
            return true;
        }
        self.decode_unit(unit).is_some_and(|character| self.insert_character(character))
    }

    pub(crate) fn insert_special_input(&mut self, character: char) {
        if self.has_read_only_body_span() || self.has_read_only_direct_objects()
            || self.cell_view_active() || self.merged_cell.is_some() || self.has_picture_focus()
            || self.equation_focus.is_some() || self.text_box_focus.is_some()
        {
            return;
        }
        if let Some(anchor) = self.selection.anchor().filter(|_| self.has_body_span()) {
            self.cancel_pending_input();
            let result = self.editor.paste_body(
                self.version, anchor, self.caret, character.encode_utf8(&mut [0; 4]),
            );
            self.apply_edit(result);
        } else {
            self.insert_character(character);
        }
    }

    /// 강제 줄 나누기 (Shift+Enter): a line break inside the paragraph, as Hangul inserts it.
    pub(crate) fn insert_line_break(&mut self) -> bool {
        if self.has_ordered_object_selection() || self.has_read_only_direct_objects() || self.has_body_span() {
            return false;
        }
        self.cancel_pending_input();
        if self.cell_focus.is_some() {
            self.show_notice("현재 표에서는 한 문단 안의 입력을 지원합니다.");
            return true;
        }
        let at = self.active_byte();
        match self.active_selection() {
            Ok(range) => self.replace(range.unwrap_or(at..at), "\n"),
            Err(_) => self.show_notice("선택 위치를 확인할 수 없습니다."),
        }
        true
    }

    pub fn insert_character(&mut self, character: char) -> bool {
        // Tab types a tab in body text, as in Hangul; other control characters are not text.
        if (character.is_control() && character != '\t') || self.has_read_only_direct_objects() {
            return false;
        }
        self.cancel_pending_input();
        let nested_start = self.nested_typing_start();
        if let Some(typed) = self.type_in_nested_cell(character.encode_utf8(&mut [0; 4])) {
            if let Some(start) = nested_start {
                self.give_pending_shape(start);
            }
            return typed;
        }
        let at = self.active_byte();
        match self.active_selection() {
            Ok(range) => {
                let range = range.or_else(|| self.overwritten_range(at));
                let start = range.as_ref().map_or(at, |range| range.start);
                self.replace(range.unwrap_or(at..at), character.encode_utf8(&mut [0; 4]));
                self.give_pending_shape(start);
            }
            Err(_) => self.show_notice("선택 위치를 확인할 수 없습니다."),
        }
        true
    }

    /// In 수정, the character after the caret that a typed one replaces; none at a paragraph
    /// end, before an object or control, or in 삽입.
    fn overwritten_range(&self, at: usize) -> Option<std::ops::Range<usize>> {
        if !crate::phrases::overwrite() || self.caret_before_ruby() {
            return None;
        }
        let snapshot = self.text_snapshot().ok().filter(|snapshot| snapshot.caret == at)?;
        let next = snapshot.text.get(at..)?.chars().next()?;
        (!next.is_control() && next != '\u{FFFC}').then(|| at..at + next.len_utf8())
    }

    fn decode_unit(&mut self, unit: u16) -> Option<char> {
        if (0xd800..=0xdbff).contains(&unit) {
            self.pending_high_surrogate = Some(unit);
            return None;
        }
        let previous = self.pending_high_surrogate.take();
        if (0xdc00..=0xdfff).contains(&unit) {
            let first = previous?;
            char::decode_utf16([first, unit]).next()?.ok()
        } else {
            char::from_u32(u32::from(unit))
        }
    }

    fn backspace(&mut self) -> bool {
        if self.exit_empty_block_selection() {
            return true;
        }
        // In a cell of a table inside a table cell the character before the caret goes (12-17).
        if let Some(done) = self.erase_in_nested_cell(true) {
            return done;
        }
        if self.delete_chosen() {
            return true;
        }
        if self.delete_body_selection() || self.delete_cell_span() {
            return true;
        }
        match self.active_selection() {
            Ok(Some(range)) => { self.replace(range, ""); return true; }
            Err(_) => { self.show_notice("선택 위치를 확인할 수 없습니다."); return true; }
            Ok(None) => {}
        }
        if let Some(cell) = self.cell_focus {
            // Right behind a field the window asks first and takes it away whole (Hangul 2024).
            if self.cell_field_to_delete(true).is_some() {
                return true;
            }
            let byte = cell.caret.byte;
            let previous = self.editor.cell_paragraph(self.version, cell.caret.paragraph).ok()
                .and_then(|text| text.get(..byte)).and_then(|prefix| prefix.char_indices().next_back());
            if let Some((last, _)) = previous {
                // The letter right after a 각주/미주 mark goes without the mark (12-18).
                if self.erase_after_cell_note(last..byte) {
                    return true;
                }
                let inside = self.cell_caret_in_field();
                self.replace(last..byte, "");
                self.keep_inside_cell_field(inside);
                return true;
            }
            // At a paragraph's start it joins the paragraph before, as in Hangul.
            return self.join_cell_paragraph_backward();
        }
        let TextPosition { paragraph, byte } = self.caret;
        if byte == 0 {
            let Some(index) = paragraph.index.checked_sub(1) else { return self.join_section_backward() };
            let first = Paragraph { index, ..paragraph };
            let result = self.editor.join_paragraphs(self.version, first);
            self.apply_edit(result);
        } else if let Some((last, _)) = self.editor.paragraph(self.version, paragraph)
            .ok().and_then(|text| text.get(..byte)).and_then(|text| text.char_indices().next_back())
        {
            self.replace(last..byte, "");
        } else {
            self.show_notice("입력 위치를 읽을 수 없습니다.");
        }
        true
    }

    pub(crate) fn has_ctrl_t_body_selection(&self) -> bool {
        if self.cell_focus.is_some() || self.cell_view_active() || self.block_selection_active()
            || self.has_picture_focus() || self.has_rectangle_focus() || self.equation_focus.is_some()
            || self.text_box_focus.is_some() || self.has_read_only_body_span()
        {
            return false;
        }
        if self.has_body_span() {
            return self.body_span_overlay.as_ref().is_some_and(|(version, _, _)| *version == self.version)
                && self.selection.span(self.caret).ok().flatten().is_some_and(|span| {
                    self.editor.body_span_plain_text(self.version, span.start, span.end).is_ok()
                });
        }
        self.selected_bytes().ok().flatten().is_some_and(|bytes| {
            self.editor.is_editable_body_selection(self.version, TextRange { paragraph: self.caret.paragraph, bytes })
        })
    }

    /// 지우기 (Ctrl+E): removes what is selected. As in Hangul, a bare caret with nothing selected
    /// is left alone instead of losing the next character.
    pub(crate) fn erase_selection(&mut self) {
        // On a cell block it empties the cells (셀 내용 지우기); on 개체 선택's box it takes the
        // chosen objects away.
        if self.cell_view_active() && self.clear_cell_block().is_ok() {
            return;
        }
        if self.has_box_selection() {
            let _ = self.delete_box_objects();
            return;
        }
        let bare_caret = self.selection.anchor().is_none_or(|anchor| anchor == self.caret)
            && self.cell_focus.is_none() && !self.cell_view_active() && !self.block_selection_active()
            && !self.has_picture_focus() && !self.has_rectangle_focus() && self.equation_focus.is_none()
            && self.text_box_focus.is_none() && !self.has_body_span();
        if !bare_caret {
            self.delete();
        }
    }

    pub fn delete(&mut self) {
        if self.delete_chosen() {
            return;
        }
        if self.has_read_only_direct_objects() {
            return;
        }
        self.cancel_pending_input();
        if self.exit_empty_block_selection() {
            return;
        }
        self.leave_tracked_deletion(false);
        if self.erase_in_nested_cell(false).is_some() {
            return;
        }
        // In a cell a block across its paragraphs goes, and at a paragraph's end the next one joins.
        if self.delete_body_selection() || self.delete_cell_span() || self.join_cell_paragraph_forward() {
            return;
        }
        // Right in front of a field in a cell the window asks first and takes it away whole.
        if self.cell_field_to_delete(false).is_some() {
            return;
        }
        let range = self.text_snapshot().and_then(|snapshot| {
            let selected = text_span(snapshot.caret, snapshot.anchor, snapshot.text)
                .map_err(|_| DocumentError::InvalidRange)?;
            if selected.is_some() {
                return Ok(selected);
            }
            let at = snapshot.caret;
            let tail = snapshot.text.get(at..).ok_or(DocumentError::InvalidRange)?;
            Ok(tail.chars().next().map(|next| at..at + next.len_utf8()))
        });
        // Delete after a 덧말 leaves the caret after it. Right before a 덧말 or a 차례 표식 the
        // window asks first and removes that instead.
        let side = self.caret_ruby_side();
        if side == Some(false) || self.contents_mark_to_delete().is_some() {
            return;
        }
        let inside = self.cell_caret_in_field();
        match range {
            // On a cell's 각주/미주 mark's back side the letter after it goes without the mark (12-18).
            Ok(Some(range)) if side == Some(true) && self.erase_after_cell_note(range.clone()) => {}
            Ok(Some(range)) => self.replace(range, ""),
            Ok(None) => self.join_body_forward(),
            Err(_) => self.show_notice("선택 위치를 확인할 수 없습니다."),
        }
        self.keep_ruby_side(side);
        self.keep_inside_cell_field(inside);
    }

    /// A character typed over a block that runs across paragraphs (Ctrl+A, Shift+↓) replaces the
    /// whole block in one edit, as in Hangul. Enter and read-only spans are left alone.
    fn type_over_body_span(&mut self, unit: u16) -> bool {
        if self.has_read_only_body_span() && unit != 13 {
            // A block over sections goes as a whole for the typed letter.
            return self.decode_unit(unit).filter(|character| !character.is_control() || *character == '\t')
                .is_some_and(|character| self.paste_text_anywhere(&character.to_string()).is_ok());
        }
        if self.has_read_only_body_span() || unit == 13 || self.has_read_only_direct_objects() {
            return false;
        }
        let Some(character) = self.decode_unit(unit) else { return false };
        if character.is_control() && character != '\t' {
            return false;
        }
        let Some(anchor) = self.selection.anchor() else { return false };
        if !self.body_span_overlay.as_ref().is_some_and(|(version, _, _)| *version == self.version) {
            return false;
        }
        let result = self.editor.paste_body(self.version, anchor, self.caret, character.encode_utf8(&mut [0; 4]));
        if result.is_err() && self.paste_text_anywhere(&character.to_string()).is_ok() {
            return true;
        }
        self.apply_edit(result);
        true
    }

    /// 줄 뒤 지우기 (Alt+Y): removes from the caret to the end of its line.
    pub(crate) fn delete_to_line_end(&mut self) {
        if !self.allows_body_line_caret_move() || self.has_body_span() || self.has_ordered_object_selection() {
            return;
        }
        let caret = self.caret;
        if self.selection.anchor().is_some_and(|anchor| anchor != caret) {
            self.set_body_selection(caret, caret, false);
        }
        self.extend_body_line_edge(true);
        if self.caret != caret {
            self.delete();
        }
    }

    fn delete_body_selection(&mut self) -> bool {
        if self.has_read_only_body_span() {
            return true;
        }
        let Some(anchor) = self.selection.anchor().filter(|_| self.has_body_span()) else { return false };
        if self.body_span_overlay.as_ref().is_some_and(|(version, _, _)| *version == self.version) {
            let result = self.editor.paste_body(self.version, anchor, self.caret, "");
            self.apply_edit(result);
        } else {
            self.show_notice("선택 위치를 확인할 수 없습니다.");
        }
        true
    }

    fn replace(&mut self, bytes: Range<usize>, replacement: &str) {
        if let Some(cell) = self.cell_focus {
            if self.type_over_cell_span(replacement) {
                return;
            }
            if self.replace_cell_block_after_note(&bytes, replacement) {
                return;
            }
            if self.type_before_cell_ruby(&bytes, replacement) || self.type_into_cell_field_edge(&bytes, replacement) {
                return;
            }
            let result = self.editor.type_cell_text(ReplaceCellText {
                version: self.version,
                range: CellTextRange { paragraph: cell.caret.paragraph, bytes },
                replacement,
            });
            self.apply_cell_edit(result, None);
            return;
        }
        if self.type_before_ruby(&bytes, replacement) {
            return;
        }
        let paragraph = self.caret.paragraph;
        let next_byte = bytes.start + replacement.len();
        let request = ReplaceText {
            version: self.version,
            range: TextRange { paragraph, bytes },
            replacement,
        };
        let result = self.editor.replace_text(request).map(|version| EditReceipt {
            version,
            caret: TextPosition { paragraph, byte: next_byte },
        });
        self.apply_edit(result);
    }

    fn apply_cell_edit(&mut self, result: Result<CellEditReceipt, DocumentError>, requested_byte: Option<usize>) {
        let Ok(CellEditReceipt { version, mut caret }) = result else {
            return self.show_notice("현재 셀의 입력을 적용할 수 없습니다.");
        };
        if let Some(byte) = requested_byte.filter(|&byte| {
            self.editor.cell_paragraph(version, caret.paragraph).is_ok_and(|text| text.is_char_boundary(byte))
        }) {
            caret.byte = byte;
        }
        self.publish_cell_caret(version, caret);
    }

    fn publish_cell_caret(&mut self, version: DocumentVersion, caret: CellTextPosition) {
        let displayed = self.page().map_or(0, |page| page.index);
        let page_index = self.editor.cell_caret_rect(version, caret).map_or(displayed, |rect| rect.page_index);
        let page = document_page(&self.editor, version, page_index).or_else(|_| first_page(&self.editor, version));
        self.version = version;
        self.cell_focus = Some(CellFocus { caret, anchor: None });
        self.cell_span = None;
        self.page = page.ok();
        self.notice = self.page.is_none().then(|| "쪽 표시를 갱신하지 못했습니다.".to_owned());
    }

    pub(crate) fn history_menu_availability(&self) -> (bool, bool) {
        if self.has_read_only_body_span() || self.has_read_only_direct_objects() {
            return (false, false);
        }
        self.editor.history_availability(self.version)
    }

    pub fn restore_history(&mut self, redo: bool) {
        self.cancel_pending_input();
        // Undoing Enter in a cell takes the caret's paragraph away; the caret goes back to where
        // the paragraph was split, the end of the one before as it is now (12-16).
        let split = self.cell_focus.filter(|focus| focus.caret.byte == 0).and_then(|focus| {
            let previous = CellParagraph { paragraph: focus.caret.paragraph.paragraph.checked_sub(1)?, ..focus.caret.paragraph };
            Some(CellTextPosition { paragraph: previous, byte: self.editor.cell_paragraph(self.version, previous).ok()?.len() })
        });
        let result = if redo { self.editor.redo(self.version) } else { self.editor.undo(self.version) };
        match result {
            Ok(version) => {
                if let Some(split) = split.filter(|split| {
                    let focus = self.cell_focus.map(|focus| focus.caret.paragraph);
                    focus.is_some_and(|paragraph| self.editor.cell_paragraph(version, paragraph).is_err())
                        && self.editor.cell_paragraph(version, split.paragraph).is_ok()
                }) {
                    self.cell_focus = Some(CellFocus { caret: split, anchor: None });
                }
                if self.restore_cell_focus(version).is_some() {
                    return;
                }
                let caret = self.adjusted_caret(version);
                self.apply_edit(Ok(EditReceipt { version, caret }));
            }
            Err(DocumentError::HistoryUnavailable) => self.show_notice("이동할 편집 이력이 없습니다."),
            Err(_) => self.show_notice("편집 이력을 적용할 수 없습니다."),
        }
    }

    pub(crate) fn undo_text_box_edit_at_caret(
        &mut self, applied: DocumentVersion, owner: BodyObjectAddress, acp: u32,
    ) -> Result<Option<DocumentVersion>, DocumentError> {
        // N014: a rotated one-line box in caret mode undoes the same way as a plain box.
        let rotated = self.displayed_rotated_text_box(owner).is_some();
        if self.version != applied || (self.visible_selected_text_box() != Some(owner) && !rotated) {
            return Err(DocumentError::StaleVersion);
        }
        let index = self.page().ok_or(DocumentError::Unsupported)?.index;
        let _source = self.hold_text_box_edit_source(applied)?;
        let version = self.editor.undo(applied)?;
        self.cancel_pending_input();
        let restored = document_page(&self.editor, version, index).ok().filter(|page| {
            let plain = match page.text_boxes.as_slice() {
                [text_box] => text_box.owner == owner && text_box.restorable_selection
                    && text_box.story_runs.and_then(|runs| crate::render::rectangle_story_caret_run(page, runs, acp)).is_some()
                    && self.editor.body_object_text(version, owner, BodyObjectStory::TextBox, 0)
                        .is_ok_and(|text| text_box_caret_byte(text, acp).is_some()),
                _ => false,
            };
            plain || (rotated && self.rotated_caret_survives(page, version, owner, acp))
        });
        if let Some(page) = restored {
            self.version = version;
            self.text_box_focus = Some((version, index, owner));
            self.page = Some(page);
            self.notice = None;
            // The rotated caret is shown from the draft range, so it follows the undone text.
            let byte = self.editor.body_object_text(version, owner, BodyObjectStory::TextBox, 0).ok()
                .and_then(|text| text_box_caret_byte(text, acp));
            if let Some(byte) = byte.filter(|_| rotated) {
                self.remember_draft_text_box(owner, (byte, byte));
            }
            Ok(Some(version))
        } else {
            let caret = self.adjusted_caret(version);
            self.apply_edit(Ok(EditReceipt { version, caret }));
            Ok(None)
        }
    }

    fn restore_cell_focus(&mut self, version: DocumentVersion) -> Option<()> {
        let mut caret = self.cell_focus?.caret;
        let previous = self.page.as_ref()?;
        let table = caret.paragraph.table;
        let text = self.editor.cell_paragraph(version, caret.paragraph).ok()?;
        caret.byte = text.floor_char_boundary(caret.byte.min(text.len()));
        let geometry = self.editor.cell_caret_rect(version, caret).ok()?;
        let page = document_page(&self.editor, version, geometry.page_index).ok()?;
        let previous_cells = previous.table_cells.iter().filter(|cell| cell.table == table).map(|cell| (cell.row, cell.column));
        let next_cells = page.table_cells.iter().filter(|cell| cell.table == table).map(|cell| (cell.row, cell.column));
        // A structural undo must not leave focus on a numeric address that now names a different cell.
        if previous.index != page.index || !previous_cells.eq(next_cells) {
            return None;
        }
        self.version = version;
        self.cell_focus = Some(CellFocus { caret, anchor: None });
        self.page = Some(page);
        self.notice = None;
        Some(())
    }

    fn adjusted_caret(&self, version: DocumentVersion) -> TextPosition {
        self.editor.paragraph(version, self.caret.paragraph).ok().map_or(START, |text| TextPosition {
            byte: text.floor_char_boundary(self.caret.byte.min(text.len())),
            ..self.caret
        })
    }

    fn apply_edit(&mut self, result: Result<EditReceipt, DocumentError>) {
        match result {
            Ok(EditReceipt { version, caret }) => {
                let displayed = self.page().map_or(0, |page| page.index);
                let page = self.editor.page_after_caret(version, caret, displayed)
                    .and_then(|(rect, layout)| validate_page(layout, rect.map_or(displayed, |rect| rect.page_index)))
                    .or_else(|_| first_page(&self.editor, version));
                self.publish_body_edit(EditReceipt { version, caret }, page);
            }
            Err(DocumentError::ProtectedDocument) => self.show_notice("수정 금지 상태이거나 보호 정책을 확인할 수 없습니다."),
            Err(_) => self.show_notice("입력 변경을 적용할 수 없습니다."),
        }
    }

    fn publish_body_edit(&mut self, receipt: EditReceipt, page: Result<DocumentPage, DocumentError>) {
        self.version = receipt.version;
        self.caret = receipt.caret;
        self.selection.clear();
        self.cell_focus = None;
        self.page = page.ok();
        self.notice = self.page.is_none().then(|| "쪽 표시를 갱신하지 못했습니다.".to_owned());
    }
}

pub(crate) enum LegacyBodyApproval {
    Replace(jueony_editor_native::macro_replay::BodySelectionProposal),
    Pair { ranges: [TextRange; 2], review: crate::agent_review::AgentToolReview },
    Append(crate::agent_review::body_paragraph_insert::LegacyBodyAppendReview),
    Format(crate::agent_review::body_weight::BodyWeightReview),
    ParagraphFormat(crate::agent_review::body_paragraph_format::BodyParagraphFormatReview),
    Table(crate::agent_review::blank_table::LegacyFilledTableReview),
}

fn body_insert_target(at: TextPosition) -> crate::agent_review::body_paragraph_insert::BodyInsertTarget {
    crate::agent_review::body_paragraph_insert::BodyInsertTarget {
        location: DocumentSourceLocation::Body(at.paragraph), anchor: None, caret: at.byte,
    }
}

fn body_order(position: TextPosition) -> (usize, usize, usize) {
    (position.paragraph.section, position.paragraph.index, position.byte)
}

fn text_box_caret_byte(text: &str, acp: u32) -> Option<usize> {
    let mut units = 0;
    for (byte, character) in text.char_indices() {
        if units == acp { return Some(byte); }
        units += character.len_utf16() as u32;
        if units > acp { return None; }
    }
    (units == acp).then_some(text.len())
}

/// Whether `edited` changes `old` only character for character, each into one of the same UTF-16
/// length, as 글자 바꾸기 does.
fn one_for_one(old: &str, edited: &str) -> bool {
    old.chars().count() == edited.chars().count()
        && old.chars().zip(edited.chars()).all(|(a, b)| a.len_utf16() == b.len_utf16())
}

fn story_difference<'a>(old: &str, edited: &'a str) -> (Range<usize>, &'a str) {
    let matching_bytes = |characters: &mut dyn Iterator<Item = (char, char)>| {
        characters.take_while(|(left, right)| left == right).map(|(left, _)| left.len_utf8()).sum::<usize>()
    };
    let start = matching_bytes(&mut old.chars().zip(edited.chars()));
    let tail = matching_bytes(&mut old[start..].chars().rev().zip(edited[start..].chars().rev()));
    (start..old.len() - tail, &edited[start..edited.len() - tail])
}

fn first_page(editor: &Jueony, version: DocumentVersion) -> Result<DocumentPage, DocumentError> {
    document_page(editor, version, 0)
}

fn page_sheet(page: &DocumentPage) -> Sheet {
    Sheet { width: page.size.width as f32, height: page.size.height as f32 }
}

fn document_page(editor: &Jueony, version: DocumentVersion, index: u32) -> Result<DocumentPage, DocumentError> {
    let end = index.checked_add(1).ok_or(DocumentError::InvalidPageRange)?;
    validate_page(editor.page_layout(version, index..end)?, index)
}

fn comparison_cell(
    report: &DocumentComparison, selection: ComparisonSelection,
) -> Option<&jueony_editor_native::document_compare::ComparedCell> {
    let ComparisonSelection::FlatTableCell { change } = selection else { return None };
    let jueony_editor_native::document_compare::FlatTableComparison::Matched { changes, .. } = report.flat_table()? else {
        return None;
    };
    changes.get(change)
}

fn comparison_cell_is_merged(report: &DocumentComparison, selection: ComparisonSelection) -> bool {
    comparison_cell(report, selection).is_some_and(|cell| cell.span != (1, 1))
}

fn comparison_merged_region(page: &DocumentPage, address: CellParagraph) -> Option<jueony_editor_native::PageRect> {
    let mut regions = page.merged_cells.iter().filter(|region| {
        (region.table, region.row, region.column) == (address.table, address.row, address.column)
    });
    let bounds = regions.next()?.bounds;
    (regions.next().is_none() && bounds.width > 0.0 && bounds.height > 0.0).then_some(bounds)
}

pub(crate) fn validate_page(layout: jueony_editor_native::PageLayout, index: u32) -> Result<DocumentPage, DocumentError> {
    let page = layout.pages.into_iter().next()
        .ok_or(DocumentError::EngineFailure)?;
    let width = page.size.width as f32;
    let height = page.size.height as f32;
    if page.index == index && width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
        Ok(page)
    } else {
        Err(DocumentError::EngineFailure)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_position_recording_rejects_replaced_definition_in_both_formats() {
        use jueony_editor_native::macro_store::{MacroStore, MacroStoreError};
        use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};

        let scratch = tempfile::tempdir().unwrap();
        let store = MacroStore::open(scratch.path()).unwrap();
        let mut workspaces = WorkspaceStore::open(scratch.path()).unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: extension },
            ).unwrap() else { panic!("workspace creation") };
            let name = "master-position";
            store.save(workspace, name, "before", "after").unwrap();
            let reviewed = store.list(workspace).unwrap().pop().unwrap();

            let mut fixture_editor = jueony_editor_native::open();
            let blank = fixture_editor.create_document().unwrap();
            let seeded = fixture_editor.set_section_master_line(blank, 0, Some("Synthetic master")).unwrap();
            let source = scratch.path().join(format!("source.{extension}"));
            fixture_editor.save_new_file(seeded, source.clone()).unwrap();
            let source_bytes = std::fs::read(&source).unwrap();

            let mut preview = Preview::new().unwrap();
            let initial = preview.document_version();
            preview.open_file(source.clone()).unwrap();
            assert_eq!(preview.preferred_format(), format);
            let (target, before) = preview.current_master_position().unwrap();
            assert_eq!(target.0, preview.document_version());
            assert_ne!(target.0.document, initial.document);
            let approved = preview.preview_master_position_macro(target, PageLength(2600)).unwrap().approve();

            // Replace the definition after the last read preceding publication.
            assert!(store.list(workspace).unwrap() == vec![reviewed.clone()]);
            assert!(store.remove(workspace, &reviewed).unwrap());
            store.save(workspace, name, "before", "different").unwrap();
            let rejected = preview.apply_master_position_macro(approved, Some((&store, &reviewed))).unwrap();
            assert!(matches!(rejected, Err(MacroStoreError::ChangedDefinition)));
            assert_eq!(preview.current_master_position().unwrap(), (target, before));
            assert_eq!(preview.editor.undo(target.0), Err(DocumentError::HistoryUnavailable));
            assert!(store.load_recording(workspace, name).unwrap().is_none());

            let replacement = store.list(workspace).unwrap().pop().unwrap();
            let approved = preview.preview_master_position_macro(target, PageLength(2600)).unwrap().approve();
            preview.apply_master_position_macro(approved, Some((&store, &replacement))).unwrap().unwrap();
            assert!(store.load_recording(workspace, name).unwrap().is_some());
            assert_eq!(preview.current_master_position().unwrap().1, PageLength(2600));

            let output = scratch.path().join(format!("result.{extension}"));
            preview.editor.save_new_file(preview.version, output.clone()).unwrap();
            let mut reopened = jueony_editor_native::open();
            let version = reopened.open_file(output).unwrap();
            assert_eq!(reopened.section_master_position(version, 0), Ok(PageLength(2600)));
            assert_eq!(std::fs::read(source).unwrap(), source_bytes);

            preview.restore_history(false);
            let (restored, position) = preview.current_master_position().unwrap();
            assert_eq!(position, before);
            assert_eq!(preview.editor.undo(restored.0), Err(DocumentError::HistoryUnavailable));
        }
    }

    #[test]
    fn master_position_approval_rejects_format_switch_and_other_document() {
        for (format, other_format) in [
            (DocumentFormat::Hwp, DocumentFormat::Hwpx),
            (DocumentFormat::Hwpx, DocumentFormat::Hwp),
        ] {
            let mut preview = Preview::new().unwrap();
            let blank = preview.version;
            let seeded = preview.editor.set_section_master_line(blank, 0, Some("같은 바탕쪽")).unwrap();
            let original = preview.editor.encode_document(seeded, format).unwrap();
            let alternate = preview.editor.encode_document(seeded, other_format).unwrap();
            let mut recipe = DocumentMacro::default();
            let record = jueony_editor_native::macro_replay::MasterPositionProposal::preview(
                &preview.editor, seeded, 0, PageLength(2600),
            ).unwrap().approve();
            recipe.record_master_position(&mut preview.editor, seeded, record).unwrap();

            preview.version = preview.editor.open_document(&original).unwrap();
            preview.recovered_format = Some(format);
            let (target, _) = preview.current_master_position().unwrap();
            let stale_format = preview.preview_recorded_master_position(&recipe, target).unwrap().approve();
            preview.recovered_format = Some(other_format);
            assert_eq!(preview.body_insertion().unwrap(), target);
            assert!(matches!(preview.apply_master_position_macro(stale_format, None), Err(ReplayError::ChangedMasterPosition)));
            assert_eq!(preview.editor.section_master_position(target.0, 0), Ok(PageLength(1200)));
            assert_eq!(preview.editor.undo(target.0), Err(DocumentError::HistoryUnavailable));

            preview.recovered_format = Some(format);
            let displaced = preview.preview_recorded_master_position(&recipe, target).unwrap().approve();
            preview.version = preview.editor.open_document(&original).unwrap();
            let (other, _) = preview.current_master_position().unwrap();
            assert_ne!(other.0.document, target.0.document);
            assert!(matches!(preview.apply_master_position_macro(displaced, None), Err(ReplayError::ChangedMasterPosition)));
            assert_eq!(preview.editor.section_master_position(other.0, 0), Ok(PageLength(1200)));
            assert_eq!(preview.editor.undo(other.0), Err(DocumentError::HistoryUnavailable));

            preview.version = preview.editor.open_document(&alternate).unwrap();
            preview.recovered_format = Some(other_format);
            let (fresh, _) = preview.current_master_position().unwrap();
            let approved = preview.preview_recorded_master_position(&recipe, fresh).unwrap().approve();
            preview.apply_master_position_macro(approved, None).unwrap().unwrap();
            assert_eq!(preview.current_master_position().unwrap().1, PageLength(2600));
            preview.restore_history(false);
            assert_eq!(preview.current_master_position().unwrap().1, PageLength(1200));
        }
    }

    #[test]
    fn selected_table_caption_rejects_approval_after_owner_switch_in_both_formats() {
        let select = |preview: &mut Preview, table: TableAddress| {
            for page in 0..preview.page_count().unwrap() {
                let layout = document_page(&preview.editor, preview.version, page).unwrap();
                if let Some(cell) = layout.table_cells.iter().find(|cell| cell.table == table) {
                    let x = cell.bounds.x + cell.bounds.width / 2.0;
                    let y = cell.bounds.y + cell.bounds.height / 2.0;
                    preview.page = Some(layout);
                    assert!(preview.begin_text_drag(x, y).is_some());
                    assert_eq!(preview.selected_direct_table(), Some(BodyObjectAddress {
                        anchor: table.anchor, control: table.control,
                    }));
                    return;
                }
            }
            panic!("table has no clickable cell");
        };
        for (format, fixture) in [
            (DocumentFormat::Hwp, include_bytes!("../tests/fixtures/object-stories.hwp").as_slice()),
            (DocumentFormat::Hwpx, include_bytes!("../tests/fixtures/object-stories.hwpx").as_slice()),
        ] {
            let mut preview = Preview::new().unwrap();
            let version = preview.editor.open_document(fixture).unwrap();
            let anchor = Paragraph { section: 0, index: 1 };
            let first = preview.editor.tables(version, anchor).unwrap()[0];
            let receipt = preview.editor.insert_table_with_width(version, TextPosition {
                paragraph: Paragraph { section: 0, index: 2 }, byte: 0,
            }, 1, 1, PageLength(6_000)).unwrap();
            let before = preview.editor.encode_document(receipt.version, format).unwrap();
            preview.version = preview.editor.open_document(&before).unwrap();
            let before = preview.editor.encode_document(preview.version, format).unwrap();
            let version = preview.version;

            select(&mut preview, first);
            let approved = preview.selected_caption_for_edit().unwrap();
            assert_eq!(approved.original, "가😀다");
            select(&mut preview, receipt.table);
            assert_eq!(preview.apply_selected_caption_text(approved, "가한글𐐷다"), Err(DocumentError::StaleVersion));
            assert_eq!(preview.version, version);
            assert_eq!(preview.editor.encode_document(version, format).unwrap(), before);
            assert_eq!(preview.editor.undo(version), Err(DocumentError::HistoryUnavailable));

            select(&mut preview, first);
            let approved = preview.selected_caption_for_edit().unwrap();
            let owner = approved.owner;
            let paragraph = approved.paragraph;
            assert_eq!(preview.apply_selected_caption_text(approved, "가한글𐐷다"), Ok(true));
            assert_eq!(preview.version.revision, version.revision + 1);
            let output = preview.editor.encode_document(preview.version, format).unwrap();
            let reopened = preview.editor.open_document(&output).unwrap();
            assert_eq!(preview.editor.body_object_text(reopened, owner, BodyObjectStory::Caption, paragraph), Ok("가한글𐐷다"));
            assert_eq!(preview.editor.tables(reopened, receipt.table.anchor).unwrap(), [receipt.table]);
            let undone = preview.editor.undo(preview.version).unwrap();
            assert_eq!(preview.editor.encode_document(undone, format).unwrap(), before);
        }
    }

    struct TestClipboard {
        text: Option<String>,
        reject_writes: bool,
    }

    impl TextClipboard for TestClipboard {
        fn read(&mut self) -> Result<Option<String>, ClipboardError> {
            Ok(self.text.clone())
        }

        fn write(&mut self, text: &str) -> Result<(), ClipboardError> {
            if self.reject_writes {
                return Err(ClipboardError::Busy);
            }
            self.text = Some(text.to_owned());
            Ok(())
        }

        fn write_confirmed_text_cut(&mut self, text: &str, _: &[Range<usize>]) -> Result<(), ClipboardError> {
            self.write(text)
        }
    }

    #[test]
    fn confirmed_cut_rejects_a_moved_selection_and_old_revision() {
        let mut preview = Preview::new().unwrap();
        for unit in "한🙂글".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.move_horizontal(Direction::Left, false);
        preview.move_horizontal(Direction::Left, true);
        let original = preview.version;
        let make_target = |preview: &Preview| {
            let snap = preview.text_snapshot().unwrap();
            TextCut {
                version: snap.version, paragraph: snap.paragraph, caret: snap.caret, anchor: snap.anchor,
                range: 3..7, text: "🙂".to_owned(),
            }
        };
        let stale_selection = make_target(&preview);
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(preview.finish_text_cut(stale_selection), Err(ClipboardError::InvalidText));
        assert_eq!(preview.version, original);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한🙂글");
        preview.move_horizontal(Direction::Left, true);
        let stale_version = make_target(&preview);
        preview.insert_character('가');
        let current = preview.version;
        assert_eq!(preview.finish_text_cut(stale_version), Err(ClipboardError::InvalidText));
        assert_eq!(preview.version, current);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한가글");
    }

    #[test]
    fn clipboard_commands_keep_the_selection_on_failure_and_edit_once_on_success() {
        let mut preview = Preview::new().unwrap();
        for unit in "한📝글".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.move_horizontal(Direction::Left, false);
        preview.move_horizontal(Direction::Left, true);
        assert_eq!(preview.selected_bytes().unwrap(), Some(3..7));
        let before = preview.version;

        let mut clipboard = TestClipboard { text: Some("이전".into()), reject_writes: true };
        preview.clipboard(ClipboardCommand::Cut, &mut clipboard);
        assert_eq!(preview.version, before);
        assert_eq!(preview.selected_bytes().unwrap(), Some(3..7));
        assert_eq!(clipboard.text.as_deref(), Some("이전"));

        clipboard.reject_writes = false;
        preview.clipboard(ClipboardCommand::Copy, &mut clipboard);
        assert_eq!(preview.version, before);
        assert_eq!(preview.selected_bytes().unwrap(), Some(3..7));
        assert_eq!(clipboard.text.as_deref(), Some("📝"));

        preview.clipboard(ClipboardCommand::Cut, &mut clipboard);
        assert_eq!(preview.version.revision, before.revision + 1);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한글");
        assert!(preview.selected_bytes().unwrap().is_none());
        preview.clipboard(ClipboardCommand::Paste, &mut clipboard);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한📝글");
        assert_eq!(preview.version.revision, before.revision + 2);

    }

    #[test]
    fn body_clipboard_pastes_paragraphs_and_tabs_in_one_undo_step_in_both_formats() {
        let scratch = tempfile::tempdir().unwrap();
        for extension in ["hwp", "hwpx"] {
            let source = scratch.path().join(format!("source.{extension}"));
            let mut preview = Preview::new().unwrap();
            for character in "앞📝뒤".chars() {
                assert!(preview.insert_character(character));
            }
            preview.save_new_file(source.clone()).unwrap();
            let original = std::fs::read(&source).unwrap();
            preview.open_file(source.clone()).unwrap();
            let start = TextPosition { byte: 3, ..START };
            let end = TextPosition { byte: 7, ..START };
            preview.set_pointer_selection(start, end).unwrap();
            let before = preview.version;
            let mut clipboard = TestClipboard { text: Some("거절\t문단\n둘".into()), reject_writes: false };
            preview.clipboard(ClipboardCommand::Paste, &mut clipboard);
            assert_eq!(preview.version.revision, before.revision + 1);
            assert_eq!(preview.editor.paragraph(preview.version, START.paragraph).unwrap(), "앞거절\t문단");
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "둘뒤");
            preview.restore_history(false);
            assert_eq!(preview.editor.paragraph(preview.version, START.paragraph).unwrap(), "앞📝뒤");
            preview.set_pointer_selection(start, end).unwrap();
            let before = preview.version;

            clipboard.text = Some("한\r\n둘".into());
            preview.clipboard(ClipboardCommand::Paste, &mut clipboard);
            assert_eq!(preview.version.revision, before.revision + 1);
            assert_eq!(preview.editor.paragraph(preview.version, START.paragraph).unwrap(), "앞한");
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "둘뒤");
            preview.restore_history(false);
            assert_eq!(preview.editor.paragraph(preview.version, START.paragraph).unwrap(), "앞📝뒤");
            assert_eq!(std::fs::read(source).unwrap(), original);
        }
    }

    #[test]
    fn mouse_drag_spans_paragraphs_only_for_its_revision() {
        let mut preview = Preview::new().unwrap();
        for unit in "한\r둘".encode_utf16() {
            assert!(preview.committed_unit(unit));
        }
        let source = preview.editor.caret_rect(preview.version, START).unwrap();
        let other = preview.active_caret_at(0).unwrap();
        let hit_y = |rect: BodyCaretRect| rect.y + rect.height / 2.0;
        let drag = preview.begin_text_drag(source.x, hit_y(source)).unwrap();
        assert_eq!(preview.caret, START);
        assert!(preview.extend_text_drag(drag, other.x, hit_y(other)));
        assert_eq!(preview.caret, TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: 0 });
        assert_eq!(preview.selection.anchor(), Some(START));

        assert!(preview.begin_text_drag(source.x, hit_y(source)).is_some());
        assert!(preview.committed_unit('새' as u16));
        let current = preview.caret;
        assert!(!preview.extend_text_drag(drag, source.x, hit_y(source)));
        assert_eq!(preview.caret, current);
        assert!(preview.selection.anchor().is_none());

        let other = preview.editor.caret_rect(preview.version, TextPosition {
            paragraph: Paragraph { section: 0, index: 1 }, byte: 0,
        }).unwrap();
        assert!(preview.begin_text_drag(other.x, hit_y(other)).is_some());
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "둘");
    }

    #[test]
    fn nr23_win32_cell_modal_cancel_approve_and_single_undo() {
        const TEST: &str = "preview::tests::nr23_win32_cell_modal_cancel_approve_and_single_undo";
        const CHILD: &str = "JUEONY_NR23_WIN32_MACRO_TEST_CHILD";
        // On an inactive desktop, running this modal and WinRT print raster tests in
        // one process can fail after the test harness has reported both as passing.
        if std::env::var_os(CHILD).is_none() {
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", TEST, "--test-threads=1", "--nocapture"])
                .env(CHILD, "1")
                .output()
                .expect("launch the Win32 macro test process");
            if !child.status.success() {
                // Long child logs are truncated by the runner, so the panic comes first and only
                // the end of each stream follows it.
                let (stdout, stderr) = (String::from_utf8_lossy(&child.stdout), String::from_utf8_lossy(&child.stderr));
                let panic: Vec<&str> = stderr.lines().chain(stdout.lines())
                    .skip_while(|line| !line.contains("panicked at")).take(16).collect();
                let tail = |text: &str| {
                    let lines: Vec<&str> = text.lines().collect();
                    lines[lines.len().saturating_sub(40)..].join("\n")
                };
                panic!(
                    "Win32 macro test process failed ({}); child panic:\n{}\n--- child stderr (last 40 lines) ---\n{}\n--- child stdout (last 40 lines) ---\n{}",
                    child.status, if panic.is_empty() { "(no panic line)".to_owned() } else { panic.join("\n") },
                    tail(&stderr), tail(&stdout),
                );
            }
            return;
        }
        #[cfg(feature = "native-isolated-desktop-tests")]
        crate::window::on_test_desktop("StoredMacro", |desktop| {
            use windows::{Win32::Foundation::HANDLE, core::BOOL};
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> BOOL);
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
            exercise_nr23_win32_cell_and_section_modals();
        });
        #[cfg(not(feature = "native-isolated-desktop-tests"))]
        exercise_nr23_win32_cell_and_section_modals();
    }

    fn exercise_nr23_win32_cell_and_section_modals() {
        use sha2::{Digest, Sha256};
        use crate::{macro_dialog::read_template_recipe, macro_library_dialog::{MacroLibraryAction, show_macro_library},
            model_dialog::{confirm_cell_macro_edit, confirm_form_copy, confirm_section_macro_edit}};
        use jueony_editor_native::{CellParagraph, macro_store::MacroStore,
            workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore}};
        use std::{cell::RefCell, time::{Duration, Instant}};
        use windows::{
            core::{PCWSTR, w},
            Win32::{Foundation::{HWND, LPARAM, WPARAM}, UI::WindowsAndMessaging::*},
        };

        struct Step {
            title: Vec<u16>,
            command: usize,
            started: Instant,
            observed: bool,
        }
        thread_local! { static STEP: RefCell<Option<Step>> = const { RefCell::new(None) }; }

        unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
            let action = STEP.with_borrow_mut(|state| {
                let step = state.as_mut()?;
                if let Some(popup) = unsafe {
                    FindWindowExW(None, None, w!("#32770"), PCWSTR(step.title.as_ptr())).ok()
                        .filter(|popup| GetWindow(*popup, GW_OWNER).ok() == Some(owner))
                } {
                    if step.started.elapsed() >= Duration::from_secs(5) {
                        return Some((popup, IDCANCEL.0 as usize));
                    }
                    if !step.observed {
                        step.observed = true;
                        return Some((popup, step.command));
                    }
                    return None;
                }
                if step.started.elapsed() >= Duration::from_secs(5) {
                    unsafe { PostQuitMessage(1); }
                }
                None
            });
            if let Some((popup, command)) = action {
                unsafe {
                    if matches!(command, 619..=622 | 630 | 631) {
                        let _ = SendDlgItemMessageW(popup, 611, LB_SETCURSEL, WPARAM(0), LPARAM(0));
                        let _ = SendMessageW(popup, WM_COMMAND, Some(WPARAM(611 | (LBN_SELCHANGE as usize) << 16)), Some(LPARAM(0)));
                    } else if command == IDOK.0 as usize && GetDlgItem(Some(popup), 592).is_ok() {
                        let _ = SetDlgItemTextW(popup, 592, w!("old=원본\r\nnew=승인"));
                    }
                    let _ = SendMessageW(popup, WM_COMMAND, Some(WPARAM(command)), Some(LPARAM(0)));
                }
            }
        }

        fn modal<T>(owner: HWND, title: &str, command: usize, invoke: impl FnOnce() -> T) -> T {
            STEP.set(Some(Step {
                title: title.encode_utf16().chain([0]).collect(), command,
                started: Instant::now(), observed: false,
            }));
            let timer = unsafe { SetTimer(Some(owner), 1, 20, Some(drive)) };
            assert_ne!(timer, 0);
            let result = invoke();
            unsafe { let _ = KillTimer(Some(owner), timer); }
            assert!(STEP.take().unwrap().observed, "modal did not open: {title}");
            result
        }

        struct Owner(HWND);
        impl Drop for Owner {
            fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.0); } }
        }
        let owner = Owner(unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("NR23 test owner"), WS_OVERLAPPED,
                0, 0, 240, 180, None, None, None, None)
        }.unwrap());
        let scratch = tempfile::tempdir().unwrap();
        let mut workspaces = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 업무" }
        ).unwrap() else { panic!("workspace creation") };
        let store = MacroStore::open(scratch.path()).unwrap();
        store.save(workspace, "셀 정의", "${old}", "${new}").unwrap();

        let mut source = Preview::new().unwrap();
        let version = source.editor.insert_table(source.version, START, 2, 2).unwrap();
        let table = source.editor.tables(version, START.paragraph).unwrap()[0];
        let target = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let populated = source.editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: target, bytes: 0..0 }, replacement: "원본",
        }).unwrap().version;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = scratch.path().join(format!("original.{ext}"));
            let bytes = source.editor.encode_document(populated, format).unwrap();
            let original_hash = Sha256::digest(&bytes);
            std::fs::write(&original, &bytes).unwrap();
            let mut view = Preview::new().unwrap();
            view.open_file(original.clone()).unwrap();
            view.set_cell_selection(CellTextPosition { paragraph: target, byte: 0 }, 0).unwrap();
            let definitions = store.list(workspace).unwrap();
            assert_eq!(modal(owner.0, "저장된 반복 치환", 619, ||
                show_macro_library(owner.0, "합성 업무", &definitions, &[])).unwrap(), Some(MacroLibraryAction::RunCell(0)));
            let definition = &definitions[0];
            let input = modal(owner.0, "본문 반복 치환", IDOK.0 as usize, ||
                read_template_recipe(owner.0, Some((definition.needle_template(), definition.replacement_template()))))
                .unwrap().unwrap();
            let version = view.version;
            for accept in [false, true] {
                let proposal = view.preview_cell_macro(&input.recipe, &input.variables).unwrap();
                let review = proposal.review();
                assert_eq!((&*review.before, &*review.after), ("원본", "승인"));
                let command = if accept { IDOK } else { IDCANCEL };
                let accepted = modal(owner.0, "표 셀 반복 치환 확인", command.0 as usize, ||
                    confirm_cell_macro_edit(owner.0, &review.before, &review.after)).unwrap();
                assert_eq!(accepted, accept);
                if accepted {
                    let recording = view.apply_cell_macro(proposal.approve()).unwrap();
                    let name = format!("셀 정의 {ext}");
                    store.save_recording(workspace, &name, &recording).unwrap();
                    assert_eq!(MacroStore::open(scratch.path()).unwrap().load_recording(workspace, &name).unwrap(),
                        Some(recording));
                } else {
                    assert_eq!(view.version, version);
                    assert_eq!(view.editor.undo(version), Err(DocumentError::HistoryUnavailable));
                }
            }
            assert_eq!(view.version.revision, version.revision + 1);
            assert_eq!(view.editor.cell_paragraph(view.version, target).unwrap(), "승인");
            let output = scratch.path().join(format!("output.{ext}"));
            view.save_new_file(output.clone()).unwrap();
            let mut consumer = Preview::new().unwrap();
            consumer.open_file(output).unwrap();
            assert_eq!(consumer.editor.cell_paragraph(consumer.version, target).unwrap(), "승인");
            view.restore_history(false);
            assert_eq!(view.editor.cell_paragraph(view.version, target).unwrap(), "원본");
            assert_eq!(view.editor.undo(view.version), Err(DocumentError::HistoryUnavailable));
            assert_eq!(Sha256::digest(std::fs::read(original).unwrap()), original_hash);

            let mut untitled = Preview::new().unwrap();
            untitled.version = untitled.editor.open_document(&bytes).unwrap();
            untitled.page = Some(first_page(&untitled.editor, untitled.version).unwrap());
            untitled.set_cell_selection(CellTextPosition { paragraph: target, byte: 0 }, 0).unwrap();
            assert!(untitled.file_path().is_none());
            let start = untitled.version;
            let proposal = untitled.preview_cell_macro(&input.recipe, &input.variables).unwrap();
            assert!(!modal(owner.0, "표 셀 반복 치환 확인", IDCANCEL.0 as usize, ||
                confirm_cell_macro_edit(owner.0, &proposal.review().before, &proposal.review().after)).unwrap());
            assert_eq!(untitled.version, start);
            assert!(untitled.file_path().is_none());
            assert!(modal(owner.0, "표 셀 반복 치환 확인", IDOK.0 as usize, ||
                confirm_cell_macro_edit(owner.0, &proposal.review().before, &proposal.review().after)).unwrap());
            untitled.apply_cell_macro(proposal.approve()).unwrap();
            assert!(untitled.file_path().is_none());
            let first_save = scratch.path().join(format!("first-save.{ext}"));
            untitled.save_new_file(first_save.clone()).unwrap();
            let mut reopened = Preview::new().unwrap();
            reopened.open_file(first_save).unwrap();
            assert_eq!(reopened.editor.cell_paragraph(reopened.version, target).unwrap(), "승인");
            untitled.restore_history(false);
            assert_eq!(untitled.editor.cell_paragraph(untitled.version, target).unwrap(), "원본");
            assert_eq!(untitled.editor.undo(untitled.version), Err(DocumentError::HistoryUnavailable));

            let blank = Preview::new().unwrap();
            let section_bytes = blank.editor.encode_document(blank.version, format).unwrap();
            let section_hash = Sha256::digest(&section_bytes);
            let section_file = scratch.path().join(format!("section-source.{ext}"));
            std::fs::write(&section_file, &section_bytes).unwrap();
            let mut author = blank;
            assert!(author.file_path().is_none());
            let (version, section, before) = author.current_page_setup().unwrap();
            let mut after = before;
            after.margins.left = PageLength(before.margins.left.0 + 700);
            let definitions = store.list(workspace).unwrap();
            assert_eq!(modal(owner.0, "저장된 반복 치환", 620, ||
                show_macro_library(owner.0, "합성 업무", &definitions, &[])).unwrap(), Some(MacroLibraryAction::RecordSection(0)));
            let proposal = author.preview_section_macro(version, section, after).unwrap();
            assert!(modal(owner.0, "구역 용지 기록 확인", IDOK.0 as usize, ||
                confirm_section_macro_edit(owner.0, proposal.review())).unwrap());
            let name = format!("구역 정의 {ext}");
            author.apply_section_macro(proposal.approve(), Some(|recipe: &DocumentMacro| store.insert_recording(workspace, &name, recipe))).unwrap().unwrap();
            let recording = MacroStore::open(scratch.path()).unwrap().load_recording(workspace, &name).unwrap().unwrap();

            let mut consumer = Preview::new().unwrap();
            consumer.open_file(section_file.clone()).unwrap();
            assert_eq!(modal(owner.0, "저장된 반복 치환", 621, ||
                show_macro_library(owner.0, "합성 업무", &definitions, &[])).unwrap(), Some(MacroLibraryAction::RunSection(0)));
            let original_version = consumer.version;
            let preview = consumer.preview_recorded_section(&recording).unwrap();
            assert!(!modal(owner.0, "구역 용지 기록 확인", IDCANCEL.0 as usize, ||
                confirm_section_macro_edit(owner.0, preview.review())).unwrap());
            drop(preview);
            assert_eq!(consumer.editor.undo(original_version), Err(DocumentError::HistoryUnavailable));
            let preview = consumer.preview_recorded_section(&recording).unwrap();
            assert!(modal(owner.0, "구역 용지 기록 확인", IDOK.0 as usize, ||
                confirm_section_macro_edit(owner.0, preview.review())).unwrap());
            consumer.apply_section_macro(preview.approve(), None::<fn(&DocumentMacro) -> Result<(), ()>>).unwrap().unwrap();
            assert_eq!(consumer.version.revision, original_version.revision + 1);
            assert_eq!(consumer.current_page_setup().unwrap().2, after);
            assert!(consumer.preview_recorded_section(&recording).is_err());
            let output = scratch.path().join(format!("section-output.{ext}"));
            consumer.save_new_file(output.clone()).unwrap();
            let mut reopened = Preview::new().unwrap();
            reopened.open_file(output).unwrap();
            assert_eq!(reopened.current_page_setup().unwrap().2, after);
            consumer.restore_history(false);
            assert_eq!(consumer.current_page_setup().unwrap().2, before);
            assert_eq!(consumer.editor.undo(consumer.version), Err(DocumentError::HistoryUnavailable));
            {
                let mut source = jueony_editor_native::open();
                let original = source.create_document().unwrap();
                let old = [210, 220, 230];
                let new = [230, 220, 210];
                let original = source.set_section_solid_background(original, 0, Some(old)).unwrap();
                let input = scratch.path().join(format!("agent-solid-source.{ext}"));
                source.save_new_file(original, input.clone()).unwrap();
                let bytes = std::fs::read(&input).unwrap();
                let mut view = Preview::new().unwrap();
                view.open_file(input.clone()).unwrap();
                let review = view.review_agent_solid_background(new).unwrap();
                assert_eq!((review.review().section, review.review().before, review.review().after),
                    (0, Some(old), Some(new)));
                let accept = modal(owner.0, "구역 단색 배경 기록 확인", IDCANCEL.0 as usize, ||
                    crate::model_dialog::confirm_background_macro(owner.0, review.review())).unwrap();
                assert!(review.respond(accept).is_none());
                let before = view.version;
                assert_eq!(view.current_solid_background(None).unwrap().1, Some(old));
                assert_eq!(view.editor.undo(before), Err(DocumentError::HistoryUnavailable));

                let stale = view.review_agent_solid_background(new).unwrap().respond(true).unwrap();
                let review = view.review_agent_solid_background(new).unwrap();
                let accept = modal(owner.0, "구역 단색 배경 기록 확인", IDOK.0 as usize, ||
                    crate::model_dialog::confirm_background_macro(owner.0, review.review())).unwrap();
                view.apply_agent_solid_background(review.respond(accept).unwrap()).unwrap();
                assert_eq!(view.version.revision, before.revision + 1);
                assert_eq!(view.current_solid_background(None).unwrap().1, Some(new));
                assert!(view.apply_agent_solid_background(stale).is_err());
                assert_eq!(view.version.revision, before.revision + 1);
                let output = scratch.path().join(format!("agent-solid-copy.{ext}"));
                view.save_new_file(output.clone()).unwrap();
                let mut reopened = Preview::new().unwrap();
                reopened.open_file(output).unwrap();
                assert_eq!(reopened.current_solid_background(None).unwrap().1, Some(new));
                view.restore_history(false);
                assert_eq!(view.current_solid_background(None).unwrap().1, Some(old));
                assert_eq!(view.editor.undo(view.version), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(input).unwrap(), bytes);
                println!("A044 {ext}: typed solid color review, Win32 cancel and approval, stale rejection, reopen, one Undo");
            }
            {
                let mut source = jueony_editor_native::open();
                let original = source.create_document().unwrap();
                let old = "이전 바탕쪽";
                let new = "새 바탕쪽";
                let original = source.set_section_master_line(original, 0, Some(old)).unwrap();
                let input = scratch.path().join(format!("agent-master-source.{ext}"));
                source.save_new_file(original, input.clone()).unwrap();
                let bytes = std::fs::read(&input).unwrap();
                let mut view = Preview::new().unwrap();
                view.open_file(input.clone()).unwrap();
                let review = view.review_agent_master_line(new.into()).unwrap();
                assert_eq!(review.comparison(), (Some(old), Some(new)));
                let accept = modal(owner.0, "바탕쪽 텍스트 변경 확인", IDCANCEL.0 as usize, ||
                    crate::model_dialog::confirm_agent_master_line(owner.0, review.comparison())).unwrap();
                assert!(review.respond(accept).is_none());
                let before = view.version;
                assert_eq!(view.current_master_line().unwrap().1.as_deref(), Some(old));
                assert_eq!(view.editor.undo(before), Err(DocumentError::HistoryUnavailable));

                let foreign = view.review_agent_master_line(new.into()).unwrap().respond(true).unwrap();
                let mut other = Preview::new().unwrap();
                other.open_file(input.clone()).unwrap();
                assert_eq!(other.apply_agent_master_line(foreign), Err(DocumentError::StaleVersion));
                assert_eq!(other.current_master_line().unwrap().1.as_deref(), Some(old));
                let switched = other.review_agent_master_line(new.into()).unwrap().respond(true).unwrap();
                other.open_file(section_file.clone()).unwrap();
                assert_eq!(other.apply_agent_master_line(switched), Err(DocumentError::StaleVersion));
                assert!(view.review_agent_master_line(String::new()).is_err());
                let stale = view.review_agent_master_line(new.into()).unwrap().respond(true).unwrap();
                let review = view.review_agent_master_line(new.into()).unwrap();
                let accept = modal(owner.0, "바탕쪽 텍스트 변경 확인", IDOK.0 as usize, ||
                    crate::model_dialog::confirm_agent_master_line(owner.0, review.comparison())).unwrap();
                view.apply_agent_master_line(review.respond(accept).unwrap()).unwrap();
                assert_eq!(view.version.revision, before.revision + 1);
                assert_eq!(view.current_master_line().unwrap().1.as_deref(), Some(new));
                assert_eq!(view.apply_agent_master_line(stale), Err(DocumentError::StaleVersion));
                assert_eq!(view.version.revision, before.revision + 1);
                let output = scratch.path().join(format!("agent-master-copy.{ext}"));
                view.save_new_file(output.clone()).unwrap();
                let mut reopened = Preview::new().unwrap();
                reopened.open_file(output).unwrap();
                assert_eq!(reopened.current_master_line().unwrap().1.as_deref(), Some(new));
                view.restore_history(false);
                assert_eq!(view.current_master_line().unwrap().1.as_deref(), Some(old));
                assert_eq!(view.editor.undo(view.version), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&input).unwrap(), bytes);
                println!("A045 {ext}: typed master text comparison, cancel, foreign view and stale approval, reopen, one Undo");

                let mut view = Preview::new().unwrap();
                view.open_file(input.clone()).unwrap();
                let before = view.version;
                let review = view.review_agent_master_line_deletion().unwrap();
                assert_eq!(review.comparison(), (Some(old), None));
                let accept = modal(owner.0, "바탕쪽 텍스트 삭제 확인", IDCANCEL.0 as usize, ||
                    crate::model_dialog::confirm_agent_master_line(owner.0, review.comparison())).unwrap();
                assert!(review.respond(accept).is_none());
                assert_eq!(view.current_master_line().unwrap().1.as_deref(), Some(old));
                assert_eq!(view.editor.undo(before), Err(DocumentError::HistoryUnavailable));

                let foreign = view.review_agent_master_line_deletion().unwrap().respond(true).unwrap();
                let mut other = Preview::new().unwrap();
                other.open_file(input.clone()).unwrap();
                assert_eq!(other.apply_agent_master_line(foreign), Err(DocumentError::StaleVersion));
                let switched = other.review_agent_master_line_deletion().unwrap().respond(true).unwrap();
                other.open_file(section_file.clone()).unwrap();
                assert_eq!(other.apply_agent_master_line(switched), Err(DocumentError::StaleVersion));
                assert!(other.review_agent_master_line_deletion().is_err());

                let stale = view.review_agent_master_line_deletion().unwrap().respond(true).unwrap();
                let review = view.review_agent_master_line_deletion().unwrap();
                let accept = modal(owner.0, "바탕쪽 텍스트 삭제 확인", IDOK.0 as usize, ||
                    crate::model_dialog::confirm_agent_master_line(owner.0, review.comparison())).unwrap();
                view.apply_agent_master_line(review.respond(accept).unwrap()).unwrap();
                assert_eq!(view.version.revision, before.revision + 1);
                assert_eq!(view.current_master_line().unwrap().1, None);
                assert_eq!(view.apply_agent_master_line(stale), Err(DocumentError::StaleVersion));
                let output = scratch.path().join(format!("agent-master-deleted.{ext}"));
                view.save_new_file(output.clone()).unwrap();
                let mut reopened = Preview::new().unwrap();
                reopened.open_file(output).unwrap();
                assert_eq!(reopened.current_master_line().unwrap().1, None);
                view.restore_history(false);
                assert_eq!(view.current_master_line().unwrap().1.as_deref(), Some(old));
                assert_eq!(view.editor.undo(view.version), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&input).unwrap(), bytes);

                let mut multi = rhwp_wrap::new_document(rhwp_wrap::NewDocument::default()).unwrap();
                let text = rhwp_wrap::MasterPageText {
                    text: "첫 줄\n둘째 줄".into(), x: rhwp_wrap::PageLength(1200), y: rhwp_wrap::PageLength(3000),
                    font_size: 1000, color: [0; 3], bold: false,
                };
                multi.set_section_master_text(0, Some(&text)).unwrap();
                let wire_format = match format {
                    DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
                    DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
                };
                let multi_path = scratch.path().join(format!("agent-master-multiline.{ext}"));
                let multi_bytes = multi.encode(wire_format).unwrap();
                std::fs::write(&multi_path, &multi_bytes).unwrap();
                reopened.open_file(multi_path.clone()).unwrap();
                assert!(matches!(reopened.review_agent_master_line_deletion(), Err(DocumentError::Unsupported)));
                assert_eq!(std::fs::read(multi_path).unwrap(), multi_bytes);
                println!("A046 {ext}: cancel, one-line deletion, wrong owner/document/revision, multiline rejection, reopen and single Undo");
            }
            {
                let mut author = jueony_editor_native::open();
                let blank = author.create_document().unwrap();
                let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
                let source = author.paste_body(blank, at, at, "보존할 본문 한 줄").unwrap().version;
                let input = scratch.path().join(format!("agent-combined-source.{ext}"));
                author.save_new_file(source, input.clone()).unwrap();
                let original = std::fs::read(&input).unwrap();
                let mut view = Preview::new().unwrap();
                view.open_file(input.clone()).unwrap();
                let initial_version = view.version;
                let initial = view.page().unwrap().clone();
                let rgb = [210, 220, 230];
                let master = "구분되는 바탕쪽";

                let stale_master = view.review_agent_master_line(master.into()).unwrap().respond(true).unwrap();
                let review = view.review_agent_solid_background(rgb).unwrap();
                let accepted = modal(owner.0, "구역 단색 배경 기록 확인", IDOK.0 as usize, ||
                    crate::model_dialog::confirm_background_macro(owner.0, review.review())).unwrap();
                view.apply_agent_solid_background(review.respond(accepted).unwrap()).unwrap();
                let with_background = view.page().unwrap().clone();
                assert_eq!(with_background.solid_background.unwrap().1, rgb);
                let mut without_background = with_background.clone();
                without_background.solid_background = initial.solid_background;
                assert_eq!(without_background, initial);
                assert_eq!(view.apply_agent_master_line(stale_master), Err(DocumentError::StaleVersion));
                assert_eq!(view.version.revision, initial_version.revision + 1);
                assert_eq!(view.page(), Some(&with_background));

                let stale_color = view.review_agent_solid_background([230, 220, 210]).unwrap().respond(true).unwrap();
                let review = view.review_agent_master_line(master.into()).unwrap();
                let accepted = modal(owner.0, "바탕쪽 텍스트 변경 확인", IDOK.0 as usize, ||
                    crate::model_dialog::confirm_agent_master_line(owner.0, review.comparison())).unwrap();
                view.apply_agent_master_line(review.respond(accepted).unwrap()).unwrap();
                let with_master = view.page().unwrap().clone();
                assert_eq!(view.current_master_line().unwrap().1.as_deref(), Some(master));
                let mut without_master = with_master.clone();
                without_master.text.retain(|run| run.text != master);
                assert_ne!(without_master.text.len(), with_master.text.len());
                assert_eq!(without_master, with_background);
                assert!(view.apply_agent_solid_background(stale_color).is_err());
                assert_eq!(view.version.revision, initial_version.revision + 2);
                assert_eq!(view.page(), Some(&with_master));

                let stale_master = view.review_agent_master_line("오래된 변경".into()).unwrap().respond(true).unwrap();
                let review = view.review_agent_master_line_deletion().unwrap();
                let accepted = modal(owner.0, "바탕쪽 텍스트 삭제 확인", IDOK.0 as usize, ||
                    crate::model_dialog::confirm_agent_master_line(owner.0, review.comparison())).unwrap();
                view.apply_agent_master_line(review.respond(accepted).unwrap()).unwrap();
                assert_eq!(view.current_master_line().unwrap().1, None);
                assert_eq!(view.apply_agent_master_line(stale_master), Err(DocumentError::StaleVersion));
                assert_eq!(view.version.revision, initial_version.revision + 3);
                assert_eq!(view.page(), Some(&with_background));

                let output = scratch.path().join(format!("agent-combined-copy.{ext}"));
                view.save_new_file(output.clone()).unwrap();
                let mut reopened = Preview::new().unwrap();
                reopened.open_file(output).unwrap();
                assert_eq!(reopened.page(), Some(&with_background));
                assert_eq!(reopened.current_master_line().unwrap().1, None);
                for expected in [&with_master, &with_background, &initial] {
                    view.restore_history(false);
                    assert_eq!(view.page(), Some(expected));
                }
                assert_eq!(view.editor.undo(view.version), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(input).unwrap(), original);
                println!("A044–A046 {ext}: three Win32 approvals, stale cross-operation rejection, unchanged body/layout, reopen and three Undo steps");
            }
            let mut background = Preview::new().unwrap();
            background.open_file(section_file.clone()).unwrap();
            let (captured, before) = background.current_solid_background(None).unwrap();
            assert_eq!(modal(owner.0, "저장된 반복 치환", 630, ||
                show_macro_library(owner.0, "합성 업무", &definitions, &[])).unwrap(), Some(MacroLibraryAction::RecordBackground(0)));
            let color = Some([207, 229, 250]);
            let proposal = background.preview_background_recording(captured, color).unwrap();
            let stale = background.preview_background_recording(captured, color).unwrap().approve();
            assert!(!modal(owner.0, "구역 단색 배경 기록 확인", IDCANCEL.0 as usize, ||
                crate::model_dialog::confirm_background_macro(owner.0, proposal.review())).unwrap());
            assert_eq!(background.editor.undo(captured.0), Err(DocumentError::HistoryUnavailable));
            assert!(modal(owner.0, "구역 단색 배경 기록 확인", IDOK.0 as usize, ||
                crate::model_dialog::confirm_background_macro(owner.0, proposal.review())).unwrap());
            let mut recording = None;
            background.apply_background_recording(proposal.approve(), Some(|recipe: &DocumentMacro| {
                recording = Some(recipe.clone());
                Ok::<(), ()>(())
            })).unwrap().unwrap();
            let recording = recording.unwrap();
            let applied = background.version;
            assert_eq!(applied.revision, captured.0.revision + 1);
            assert!(matches!(background.apply_background_recording(stale, None::<fn(&DocumentMacro) -> Result<(), ()>>),
                Err(ReplayError::Recipe(MacroRecipeError::StaleRevision))));
            assert_eq!(background.version, applied);
            assert_eq!(background.current_solid_background(None).unwrap().1, color);
            let WorkspaceChange::WorkspaceCreated(other_workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: &format!("별도 배경 업무 {ext}") },
            ).unwrap() else { panic!("workspace creation") };
            let name = format!("구역 배경 {ext}");
            store.save_recording(workspace, &name, &recording).unwrap();
            assert!(store.load_recording(other_workspace, &name).unwrap().is_none());
            let record = store.load_recording(workspace, &name).unwrap().unwrap();
            assert_eq!(modal(owner.0, "저장된 반복 치환", 631, ||
                show_macro_library(owner.0, "합성 업무", &definitions, &[])).unwrap(), Some(MacroLibraryAction::RunBackground(0)));
            let incompatible = background.editor.encode_document(applied, format).unwrap();
            assert_eq!(record.replay(&incompatible, format, &BTreeMap::new()), Err(ReplayError::ChangedSectionBackground));
            assert!(matches!(record.preview_recorded_background(&background.editor, applied, 1),
                Err(ReplayError::ChangedSectionBackground)));
            assert!(matches!(background.preview_recorded_background(&record), Err(ReplayError::ChangedSectionBackground)));
            assert_eq!(background.version, applied);
            background.restore_history(false);
            assert_eq!(background.current_solid_background(None).unwrap().1, before);
            assert_eq!(background.editor.undo(background.version), Err(DocumentError::HistoryUnavailable));
            let replay = background.preview_recorded_background(&record).unwrap();
            assert!(modal(owner.0, "구역 단색 배경 기록 확인", IDOK.0 as usize, ||
                crate::model_dialog::confirm_background_macro(owner.0, replay.review())).unwrap());
            background.apply_background_recording(replay.approve(), None::<fn(&DocumentMacro) -> Result<(), ()>>).unwrap().unwrap();
            let output = scratch.path().join(format!("background-output.{ext}"));
            background.save_new_file(output.clone()).unwrap();
            let mut reader = jueony_editor_native::open();
            let reopened = reader.open_file(output).unwrap();
            assert_eq!(reader.section_solid_background(reopened, 0), Ok(color));
            assert_eq!(Sha256::digest(std::fs::read(section_file).unwrap()), section_hash);

            use jueony_editor_native::{business_form::BusinessForm, macro_replay::VariableType};
            let mut template = jueony_editor_native::open();
            let blank = template.create_document().unwrap();
            let filled = template.replace_text(ReplaceText {
                version: blank,
                range: TextRange { paragraph: START.paragraph, bytes: 0..0 },
                replacement: "보고 건수: COUNT",
            }).unwrap();
            let mut body = Preview::new().unwrap();
            let encoded = template.encode_document(filled, format).unwrap();
            body.version = body.editor.open_document(&encoded).unwrap();
            body.page = Some(first_page(&body.editor, body.version).unwrap());
            let end = TextPosition { paragraph: START.paragraph, byte: "보고".len() };
            body.set_body_selection(end, START, false).unwrap();
            let recipe = BodyReplacementRecipe::new("보고", "확인").unwrap();
            let vars = BTreeMap::new();
            let version = body.version;
            let preview = body.preview_body_recording(Some((&recipe, &vars)), None).unwrap();
            let (before, after) = preview.review();
            assert!(!modal(owner.0, "본문 선택 치환 확인", IDCANCEL.0 as usize, ||
                crate::model_dialog::confirm_body_selection_macro(owner.0, before, after)).unwrap());
            assert_eq!(body.version, version);
            let stale = body.preview_body_recording(Some((&recipe, &vars)), None).unwrap().approve();
            assert!(modal(owner.0, "본문 선택 치환 확인", IDOK.0 as usize, ||
                crate::model_dialog::confirm_body_selection_macro(owner.0, before, after)).unwrap());
            let recording = body.apply_body_recording(preview.approve()).unwrap();
            let name = format!("본문 기록 {ext}");
            store.save_recording(workspace, &name, &recording).unwrap();
            body.set_body_selection(TextPosition { byte: "확인".len(), ..end }, START, false).unwrap();
            let changed = body.version;
            assert!(matches!(body.apply_body_recording(stale), Err(ReplayError::Recipe(MacroRecipeError::StaleRevision))));
            assert_eq!(body.version, changed);
            body.restore_history(false);
            assert_eq!(body.paragraph_snapshot().unwrap().text, "보고 건수: COUNT");
            assert_eq!(body.editor.undo(body.version), Err(DocumentError::HistoryUnavailable));
            let loaded = store.load_recording(workspace, &name).unwrap().unwrap();
            body.set_body_selection(TextPosition { byte: "보고 ".len(), ..end }, START, false).unwrap();
            let before_replay = body.version;
            assert!(matches!(body.preview_body_recording(None, Some(&loaded)), Err(ReplayError::ChangedText)));
            assert_eq!(body.version, before_replay);
            body.set_body_selection(end, START, false).unwrap();
            let replay = body.preview_body_recording(None, Some(&loaded)).unwrap();
            body.apply_body_recording(replay.approve()).unwrap();
            let output = scratch.path().join(format!("body-replayed.{ext}"));
            body.save_new_file(output.clone()).unwrap();
            let reopened = template.open_file(output).unwrap();
            assert_eq!(template.paragraph(reopened, START.paragraph).unwrap(), "확인 건수: COUNT");
            body.restore_history(false);
            assert_eq!(body.paragraph_snapshot().unwrap().text, "보고 건수: COUNT");
            assert_eq!(template.encode_document(filled, format).unwrap(), encoded);

            let source_path = scratch.path().join(format!("template.{ext}"));
            template.save_new_file(filled, source_path.clone()).unwrap();
            let source_hash = Sha256::digest(std::fs::read(&source_path).unwrap());
            let occupied = scratch.path().join(format!("occupied.{ext}"));
            std::fs::write(&occupied, b"protected destination").unwrap();
            let output = scratch.path().join(format!("form-copy.{ext}"));
            let mut recipe = DocumentMacro::default();
            recipe.declare_variable("count", VariableType::Integer).unwrap();
            recipe.add_replacement("COUNT", "${count}").unwrap();
            let form = BusinessForm::open_template(source_path.clone(), recipe).unwrap();
            assert_eq!(modal(owner.0, "저장된 반복 치환", 622, ||
                show_macro_library(owner.0, "합성 업무", &definitions, &[])).unwrap(), Some(MacroLibraryAction::CopyForm(0)));
            let values = |count: &str| BTreeMap::from([("count".into(), count.into())]);
            assert_eq!(form.preview(&values("2.5")).err(), Some(ReplayError::InvalidVariable("count".into())));
            assert!(!output.exists());

            for accept in [false, true] {
                let review = form.preview(&values("12")).unwrap();
                let draft = review.document_bytes(format).unwrap();
                let draft = template.open_document(&draft).unwrap();
                let after = template.paragraph(draft, START.paragraph).unwrap();
                assert_eq!(after, "보고 건수: 12");
                let command = if accept { IDOK } else { IDCANCEL };
                let accepted = modal(owner.0, "업무 양식 사본 확인", command.0 as usize, ||
                    confirm_form_copy(owner.0, "보고 건수: COUNT", after)).unwrap();
                assert_eq!(accepted, accept);
                if accepted {
                    let mut approved = review.approve();
                    assert_eq!(approved.save_new_file(occupied.clone()), Err(FileError::TargetExists));
                    approved.save_new_file(output.clone()).unwrap();
                    let saved = template.open_file(output.clone()).unwrap();
                    assert_eq!(template.paragraph(saved, START.paragraph).unwrap(), "보고 건수: 12");
                } else {
                    assert!(!output.exists());
                }
                assert_eq!(std::fs::read(&occupied).unwrap(), b"protected destination");
                assert_eq!(Sha256::digest(std::fs::read(&source_path).unwrap()), source_hash);
            }
        }
    }

    #[test]
    fn table_cell_selection_edits_only_its_scoped_unicode_paragraph() {
        use jueony_editor_native::CellParagraph;

        let mut preview = Preview::new().unwrap();
        preview.version = preview.editor.insert_table(preview.version, START, 2, 2).unwrap();
        let table = preview.editor.tables(preview.version, START.paragraph).unwrap()[0];
        let target = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..target };
        preview.version = preview.editor.replace_cell_text(ReplaceCellText {
            version: preview.version, range: CellTextRange { paragraph: target, bytes: 0..0 },
            replacement: "셀😀끝",
        }).unwrap().version;
        preview.page = Some(first_page(&preview.editor, preview.version).unwrap());
        let hit = preview.editor.cell_caret_rect(preview.version, CellTextPosition { paragraph: target, byte: 7 }).unwrap();
        assert!(preview.begin_text_drag(hit.x, hit.y + hit.height / 2.0).is_some());
        assert_eq!(preview.text_snapshot().unwrap().paragraph, DocumentSourceLocation::Cell(target));
        assert_eq!(preview.caret, START);
        assert!(preview.selection.anchor().is_none());

        preview.move_horizontal(Direction::Left, true);
        assert_eq!(preview.active_selection().unwrap(), Some(3..7));
        let untouched = preview.version;
        preview.extend_body_document_edge(false);
        assert_eq!(preview.text_snapshot().unwrap().paragraph, DocumentSourceLocation::Cell(target));
        assert_eq!(preview.active_selection().unwrap(), Some(0..7));
        preview.extend_body_document_edge(true);
        assert_eq!(preview.active_selection().unwrap(), Some(7..10));
        assert_eq!(preview.version, untouched);
        assert!(!preview.has_body_span());
        preview.set_cell_selection(CellTextPosition { paragraph: target, byte: 3 }, 7).unwrap();
        let version = preview.version;
        preview.apply_tsf_edit(LocatedPendingEdit {
            expected: version, paragraph: DocumentSourceLocation::Cell(neighbor), bytes: 3..7,
            replacement: "다른 셀 변경".into(), caret: 6, restored_anchor: None,
        });
        assert_eq!(preview.version, version);
        preview.apply_tsf_edit(LocatedPendingEdit {
            expected: version, paragraph: DocumentSourceLocation::Cell(target), bytes: 3..7,
            replacement: "한글".into(), caret: 9, restored_anchor: None,
        });
        assert_eq!(preview.text_snapshot().unwrap().text, "셀한글끝");
        // Enter splits the cell's paragraph at the caret, as in Hangul (12-16); one undo joins it.
        assert!(preview.committed_unit(13));
        assert_eq!(preview.text_snapshot().unwrap().text, "끝");
        assert_eq!(preview.editor.cell_paragraph(preview.version, target).unwrap(), "셀한글");
        assert_eq!(preview.editor.cell_paragraph(preview.version, neighbor).unwrap(), "");
        assert_eq!(preview.editor.paragraph(preview.version, START.paragraph).unwrap(), "");
        preview.restore_history(false);
        assert_eq!(preview.editor.cell_paragraph(preview.version, target).unwrap(), "셀한글끝");
        preview.restore_history(false);
        assert_eq!(preview.text_snapshot().unwrap().text, "셀😀끝");
        preview.restore_history(true);
        assert_eq!(preview.text_snapshot().unwrap().text, "셀한글끝");

        let mut clipboard = TestClipboard { text: Some(" 새".into()), reject_writes: false };
        preview.clipboard(ClipboardCommand::Paste, &mut clipboard);
        assert!(preview.text_snapshot().unwrap().text.contains(" 새"));
    }

    fn integer_fill_fixture(seeds: [&str; 2]) -> (Preview, TableAddress) {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, TableDimensions { rows: 2, columns: 4 }, None).unwrap();
        let table = preview.cell_focus.unwrap().caret.paragraph.table;
        for (column, seed) in seeds.into_iter().enumerate() {
            if column != 0 { preview.move_table_cell(false); }
            for unit in seed.encode_utf16() { assert!(preview.committed_unit(unit)); }
        }
        preview.move_table_cell(true);
        assert!(preview.toggle_cell_block() && preview.press_cell_block());
        preview.move_cell_view(3, 0);
        (preview, table)
    }

    fn integer_fill_bytes(preview: &Preview) -> [Vec<u8>; 2] {
        [DocumentFormat::Hwp, DocumentFormat::Hwpx]
            .map(|format| preview.editor.encode_document(preview.version, format).unwrap())
    }

    #[test]
    fn integer_fill_menu_flow_uses_f5_selection_and_saves_both_formats() {
        let (mut preview, table) = integer_fill_fixture(["007", "010"]);
        let base = preview.version;
        let original = integer_fill_bytes(&preview);
        let approved = preview.preview_table_fill(TableFillKind::Integers).unwrap();
        assert_eq!(approved.values, ["013", "016"]);
        preview.move_cell_view(-1, 0);
        assert_eq!(preview.apply_table_fill(approved), Err(DocumentError::StaleVersion));
        assert_eq!(preview.version, base);
        assert_eq!(integer_fill_bytes(&preview), original);
        preview.move_cell_view(1, 0);
        let approved = preview.preview_table_fill(TableFillKind::Integers).unwrap();
        preview.apply_table_fill(approved).unwrap();
        assert_eq!(preview.version.revision, base.revision + 1);
        let after = integer_fill_bytes(&preview);
        preview.restore_history(false);
        assert_eq!(integer_fill_bytes(&preview), original);
        preview.restore_history(true);
        assert_eq!(integer_fill_bytes(&preview), after);

        let folder = tempfile::tempdir().unwrap();
        for extension in ["hwp", "hwpx"] {
            let file = folder.path().join(format!("integer-fill.{extension}"));
            preview.save_new_file(file.clone()).unwrap();
            let mut reopened = Preview::new().unwrap();
            reopened.open_file(file).unwrap();
            let table = reopened.editor.tables(reopened.version, table.anchor).unwrap()[0];
            for (column, value) in ["007", "010", "013", "016"].into_iter().enumerate() {
                let cell = CellParagraph { table, row: 0, column: column as u16, paragraph: 0 };
                assert_eq!(reopened.editor.cell_paragraph(reopened.version, cell).unwrap(), value);
            }
        }
    }

    #[test]
    fn integer_fill_menu_flow_refuses_rectangles_and_numeric_overflow() {
        let (mut preview, _) = integer_fill_fixture(["999999999998", "999999999999"]);
        let base = preview.version;
        let original = integer_fill_bytes(&preview);
        assert!(preview.can_fill_table(TableFillKind::Integers));
        assert!(matches!(preview.preview_table_fill(TableFillKind::Integers), Err(DocumentError::InvalidRange)));
        preview.move_cell_view(0, 1);
        assert!(!preview.can_fill_table(TableFillKind::Integers));
        assert!(matches!(preview.preview_table_fill(TableFillKind::Integers), Err(DocumentError::InvalidRange)));
        assert_eq!(preview.version, base);
        assert_eq!(integer_fill_bytes(&preview), original);
    }

    #[test]
    fn date_fill_menu_flow_reuses_f5_selection_history_and_both_file_formats() {
        for (step, expected) in [
            (TableDateStep::Days(1), ["2024-02-01", "2024-02-02", "2024-02-03"]),
            (TableDateStep::Months(1), ["2024-02-29", "2024-03-31", "2024-04-30"]),
            (TableDateStep::Years(1), ["2025-01-31", "2026-01-31", "2027-01-31"]),
        ] {
            let (mut preview, table) = integer_fill_fixture(["2024-01-31", "old"]);
            let kind = TableFillKind::Dates(step);
            let base = preview.version;
            let original = integer_fill_bytes(&preview);
            let proposal = preview.preview_table_fill(kind).unwrap();
            assert_eq!(proposal.values, expected);
            preview.move_cell_view(-1, 0);
            assert_eq!(preview.apply_table_fill(proposal), Err(DocumentError::StaleVersion));
            assert_eq!(preview.version, base);
            assert_eq!(integer_fill_bytes(&preview), original);
            preview.move_cell_view(1, 0);

            let proposal = preview.preview_table_fill(kind).unwrap();
            preview.apply_table_fill(proposal).unwrap();
            assert_eq!(preview.version.revision, base.revision + 1);
            let after = integer_fill_bytes(&preview);
            preview.restore_history(false);
            assert_eq!(integer_fill_bytes(&preview), original);
            preview.restore_history(true);
            assert_eq!(integer_fill_bytes(&preview), after);

            let folder = tempfile::tempdir().unwrap();
            for extension in ["hwp", "hwpx"] {
                let file = folder.path().join(format!("date-fill.{extension}"));
                preview.save_new_file(file.clone()).unwrap();
                let mut reopened = Preview::new().unwrap();
                reopened.open_file(file).unwrap();
                let table = reopened.editor.tables(reopened.version, table.anchor).unwrap()[0];
                for (column, value) in std::iter::once("2024-01-31").chain(expected).enumerate() {
                    let cell = CellParagraph { table, row: 0, column: column as u16, paragraph: 0 };
                    assert_eq!(reopened.editor.cell_paragraph(reopened.version, cell).unwrap(), value);
                }
            }
        }
    }

    #[test]
    fn date_fill_menu_flow_rejects_dates_outside_the_calendar() {
        let (mut preview, _) = integer_fill_fixture(["9999-12-31", "keep"]);
        let kind = TableFillKind::Dates(TableDateStep::Days(1));
        let before = integer_fill_bytes(&preview);
        let version = preview.version;
        assert!(preview.can_fill_table(kind));
        assert!(matches!(preview.preview_table_fill(kind), Err(DocumentError::InvalidTableDate)));
        preview.move_cell_view(0, 1);
        assert!(!preview.can_fill_table(kind));
        assert!(matches!(preview.preview_table_fill(kind), Err(DocumentError::InvalidRange)));
        assert_eq!(preview.version, version);
        assert_eq!(integer_fill_bytes(&preview), before);
    }

    #[test]
    fn new_simple_table_activates_a_blank_cell_and_is_undoable() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        let size = TableDimensions { rows: 2, columns: 3 };
        preview.insert_table(base, size, None).unwrap();
        assert_eq!(preview.page().unwrap().table_cells.len(), 6);
        assert!(matches!(preview.text_snapshot().unwrap().paragraph,
            DocumentSourceLocation::Cell(address) if address.row == 0 && address.column == 0));
        let inserted = preview.version;
        assert!(preview.committed_unit('한' as u16));
        assert_eq!(preview.text_snapshot().unwrap().text, "한");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = preview.editor.encode_document(preview.version, format).unwrap();
            let opened = preview.editor.open_document(&bytes).unwrap();
            let table = preview.editor.tables(opened, START.paragraph).unwrap()[0];
            let at = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            assert_eq!(preview.editor.cell_paragraph(opened, at).unwrap(), "한");
            assert_eq!(preview.editor.page_layout(opened, 0..1).unwrap().pages[0].table_cells.len(), 6);
        }
        preview.restore_history(false);
        assert_eq!(preview.text_snapshot().unwrap().text, "");
        assert!(preview.version.revision > inserted.revision);
        preview.restore_history(false);
        assert!(preview.page().unwrap().table_cells.is_empty());
        assert_eq!(preview.text_snapshot().unwrap().paragraph, DocumentSourceLocation::Body(START.paragraph));
    }

    /// G123: a table/cell size target captured for one cell is refused once the selection or the
    /// document version changed, before anything is written. An unchanged size makes no history.
    /// A normal size applies to the whole column as one undoable edit on one page, and the same
    /// format reopens with it. The source file stays as it was.
    #[test]
    fn g123_cell_size_target_refuses_stale_selection_and_version_and_round_trips_both_formats() {
        let scratch = tempfile::tempdir().unwrap();
        let click = |preview: &mut Preview, row: u16, column: u16| {
            let layout = document_page(&preview.editor, preview.version, 0).unwrap();
            let cell = layout.table_cells.iter().find(|cell| (cell.row, cell.column) == (row, column)).unwrap();
            let (x, y) = (cell.bounds.x + cell.bounds.width / 2.0, cell.bounds.y + cell.bounds.height / 2.0);
            preview.page = Some(layout);
            assert!(preview.begin_text_drag(x, y).is_some(), "click {row},{column}");
        };
        // About 40 mm in HWP units.
        let narrow = PageLength(11_339);
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut made = Preview::new().unwrap();
            let base = made.body_insertion().unwrap();
            made.insert_table(base, TableDimensions { rows: 2, columns: 2 }, None).unwrap();
            assert!(made.committed_unit('가' as u16));
            let source = scratch.path().join(format!("g123.{extension}"));
            made.save_new_file(source.clone()).unwrap();
            drop(made);
            let original = std::fs::read(&source).unwrap();

            let mut preview = Preview::new().unwrap();
            preview.open_file(source.clone()).unwrap();
            let table = preview.editor.tables(preview.version, START.paragraph).unwrap()[0];
            let at = |row, column| CellParagraph { table, row, column, paragraph: 0 };
            let opened = preview.version;
            click(&mut preview, 0, 1);
            let (target, (width, height)) = preview.table_cell_size_target().expect("one body cell");
            assert_eq!(preview.apply_table_cell_size(target, (width, height)), Ok(false), "{format:?}: unchanged");
            assert_eq!(preview.version, opened, "{format:?}");

            // Another cell is selected after the target was captured.
            let (target, _) = preview.table_cell_size_target().unwrap();
            click(&mut preview, 1, 1);
            assert_eq!(preview.apply_table_cell_size(target, (narrow, height)), Err(DocumentError::StaleVersion), "{format:?}");
            assert_eq!(preview.version, opened, "{format:?}: selection change");

            // The document changed after the target was captured.
            click(&mut preview, 0, 1);
            let (target, _) = preview.table_cell_size_target().unwrap();
            assert!(preview.committed_unit('나' as u16));
            let typed = preview.version;
            assert_eq!(preview.apply_table_cell_size(target, (narrow, height)), Err(DocumentError::StaleVersion), "{format:?}");
            assert_eq!(preview.version, typed, "{format:?}: version change");
            preview.restore_history(false);
            assert_eq!(preview.editor.cell_paragraph(preview.version, at(0, 1)).unwrap(), "", "{format:?}");
            assert!(std::fs::read(&source).unwrap() == original, "{format:?}: refusals keep the source");

            // A fresh target applies to the whole column as one edit on one page.
            click(&mut preview, 0, 1);
            let (target, _) = preview.table_cell_size_target().unwrap();
            let before = preview.version;
            let sizes = |preview: &Preview| -> Vec<(PageLength, PageLength)> {
                [(0, 0), (0, 1), (1, 0), (1, 1)].into_iter()
                    .map(|(row, column)| preview.editor.table_cell_size(preview.version, at(row, column)).unwrap()).collect()
            };
            let old = sizes(&preview);
            assert_eq!(preview.apply_table_cell_size(target, (narrow, height)), Ok(true), "{format:?}");
            assert_eq!(preview.version.revision, before.revision + 1, "{format:?}");
            // The whole column takes the width. Every row keeps its height and the other column is untouched.
            let new = sizes(&preview);
            for (index, ((old_width, old_height), (new_width, new_height))) in old.iter().zip(&new).enumerate() {
                let expected = if index % 2 == 1 { narrow } else { *old_width };
                assert_eq!((*new_width, *new_height), (expected, *old_height), "{format:?} cell {index}");
            }
            assert_eq!(preview.page_count().unwrap(), 1, "{format:?}");
            preview.restore_history(false);
            assert_eq!(sizes(&preview), old, "{format:?}: undo");
            preview.restore_history(true);
            assert_eq!(sizes(&preview), new, "{format:?}: redo");

            let output = scratch.path().join(format!("g123-narrow.{extension}"));
            preview.save_new_file(output.clone()).unwrap();
            let mut reader = jueony_editor_native::open();
            let saved = reader.open_file(output).unwrap();
            let saved_table = reader.tables(saved, START.paragraph).unwrap()[0];
            let saved_at = CellParagraph { table: saved_table, row: 1, column: 1, paragraph: 0 };
            assert_eq!(reader.table_cell_size(saved, saved_at).unwrap(), new[3], "{format:?} reopened");
            assert_eq!(reader.page_layout(saved, 0..1).unwrap().total_pages, 1, "{format:?} reopened");
            assert!(std::fs::read(&source).unwrap() == original, "{format:?}: the source file is unchanged");
        }
    }

    #[test]
    fn bound_workspace_rejects_direct_input_and_a_macro_prepared_before_lock() {
        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
        let profile = tempfile::tempdir().unwrap();
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(profile.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(id_a) = store.apply(WorkspaceCommand::CreateWorkspace { name: "A" }).unwrap()
            else { panic!("expected workspace A") };
        store.set_work_root(id_a, Some(a.path())).unwrap();
        let WorkspaceChange::WorkspaceCreated(id_b) = store.apply(WorkspaceCommand::CreateWorkspace { name: "B" }).unwrap()
            else { panic!("expected workspace B") };
        store.set_work_root(id_b, Some(b.path())).unwrap();
        let path = a.path().join("input.hwpx");
        let mut preview = Preview::new().unwrap();
        for unit in "이전 본문".encode_utf16() { preview.committed_unit(unit); }
        preview.save_new_file(path.clone()).unwrap();
        let version = preview.version;
        preview.editor.bind_workspace_edit_policy(version, Some(profile.path().to_owned()), path.clone());
        let recipe = BodyReplacementRecipe::new("이전", "변경").unwrap();
        let proposal = preview.preview_macro(&recipe, &BTreeMap::new()).unwrap();
        let root = store.state().workspace(id_a).unwrap().work_root().unwrap();
        let service = WorkspaceMutations::for_workspace(root, profile.path(), id_a).unwrap();
        service.protect_directory(&FolderRelativePath::root(), true).unwrap();
        assert_eq!(store.state().active_workspace(), Some(id_b));
        preview.committed_unit('X' as u16);
        assert_eq!(preview.version, version);
        assert_eq!(preview.apply_macro(proposal.approve()), Err(MacroRecipeError::Document(DocumentError::ProtectedDocument)));
        assert_eq!(preview.version, version);
        assert_eq!(preview.text_snapshot().unwrap().text, "이전 본문");
        service.protect_directory(&FolderRelativePath::root(), false).unwrap();
        preview.committed_unit('X' as u16);
        assert_ne!(preview.version, version);
    }

    #[test]
    fn reviewed_macro_updates_two_paragraphs_once_and_refuses_a_stale_view() {
        let mut preview = Preview::new().unwrap();
        for unit in "이전 부서 계획\r이전 부서 결과".encode_utf16() {
            preview.committed_unit(unit);
        }
        let recipe = BodyReplacementRecipe::new("${old} 부서", "${new} 부서").unwrap();
        let vars = BTreeMap::from([("old".into(), "이전".into()), ("new".into(), "새".into())]);
        let proposal = preview.preview_macro(&recipe, &vars).unwrap();
        assert_eq!((proposal.review().needle, proposal.review().replacement), ("이전 부서", "새 부서"));
        assert_eq!(proposal.review().replacements, 2);
        let base = preview.version;
        preview.apply_macro(proposal.approve()).unwrap();
        assert_eq!(preview.version.revision, base.revision + 1);
        assert_eq!(preview.editor.paragraph(preview.version, START.paragraph).unwrap(), "새 부서 계획");
        assert_eq!(preview.text_snapshot().unwrap().text, "새 부서 결과");
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, START.paragraph).unwrap(), "이전 부서 계획");
        assert_eq!(preview.text_snapshot().unwrap().text, "이전 부서 결과");

        let stale = preview.preview_macro(&recipe, &vars).unwrap();
        preview.committed_unit('끝' as u16);
        assert!(matches!(preview.apply_macro(stale.approve()), Err(MacroRecipeError::StaleRevision)));
        assert_eq!(preview.editor.paragraph(preview.version, START.paragraph).unwrap(), "이전 부서 계획");
    }

    #[test]
    fn find_wraps_body_order_and_replaces_only_an_exact_match() {
        let mut preview = Preview::new().unwrap();
        for unit in "한📝 둘\r다른 한📝".encode_utf16() {
            let _ = preview.committed_unit(unit);
        }
        let version = preview.version;
        assert!(preview.find_body("한📝", FindDirection::Forward).is_some());
        assert_eq!(preview.caret, TextPosition { byte: 7, ..START });
        assert_eq!(preview.selected_bytes().unwrap(), Some(0..7));
        assert_eq!(preview.version, version);
        assert!(preview.find_body("한📝", FindDirection::Backward).is_some());
        assert_eq!(preview.caret.paragraph.index, 1);
        assert_eq!(preview.selected_bytes().unwrap(), Some(7..14));
        assert!(preview.replace_search_match("둘", "셋").is_some());
        assert_eq!(preview.version, version);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한📝 둘");
        assert!(preview.replace_search_match("둘", "셋").is_none());
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한📝 셋");
        assert_eq!(preview.notice(), Some("본문 문구 1개를 바꿨습니다."));

        preview.replace_all_search_matches("한📝", "");
        assert_eq!(preview.paragraph_snapshot().unwrap().text, " 셋");
        assert_eq!(preview.notice(), Some("본문 문구 2개를 바꿨습니다."));
        let replaced = preview.version;
        preview.replace_all_search_matches("없는 말", "새 말");
        assert_eq!(preview.version, replaced);
        assert_eq!(preview.notice(), Some("바꿀 본문 문구가 없습니다."));
        preview.restore_history(false);
        assert_eq!(preview.editor.find_body_text(preview.version, "한📝").unwrap().ranges.len(), 2);
    }

    #[test]
    fn finding_a_later_page_updates_the_effective_page_and_keeps_it_after_edit() {
        let mut preview = Preview::new().unwrap();
        let long_body = format!("목표 {} 끝 목표", "이어지는 본문 ".repeat(420));
        let version = preview.editor.replace_text(ReplaceText {
            version: preview.version,
            range: TextRange { paragraph: START.paragraph, bytes: 0..0 },
            replacement: &long_body,
        }).unwrap();
        preview.apply_edit(Ok(EditReceipt { version, caret: START }));
        assert!(preview.page_count().unwrap() > 1);
        assert!(preview.find_body("목표", FindDirection::Forward).is_some());
        assert_eq!(preview.page().unwrap().index, 0);
        let later = preview.find_body("목표", FindDirection::Forward).unwrap();
        assert!(later[1].page_index > 0);
        assert_eq!(preview.page().unwrap().index, later[1].page_index);
        assert_eq!(preview.selected_bytes().unwrap(), Some(long_body.len() - "목표".len()..long_body.len()));
        preview.replace_search_match("목표", "완료");
        assert!(preview.paragraph_snapshot().unwrap().text.ends_with("완료"));
        assert_eq!(preview.page().unwrap().index, later[1].page_index);
        assert!(preview.find_body("목표", FindDirection::Forward).is_some());
        assert_eq!(preview.page().unwrap().index, 0);
    }

    #[test]
    fn browsing_another_page_keeps_the_caret_and_editing_returns_to_it() {
        let mut preview = Preview::new().unwrap();
        let body = "여러 쪽으로 이어지는 본문 ".repeat(420);
        let version = preview.editor.replace_text(ReplaceText {
            version: preview.version,
            range: TextRange { paragraph: START.paragraph, bytes: 0..0 },
            replacement: &body,
        }).unwrap();
        preview.apply_edit(Ok(EditReceipt { version, caret: START }));
        assert!(!preview.browse_page(PageDirection::Previous).unwrap());
        assert!(preview.browse_page(PageDirection::Next).unwrap());
        assert_eq!(preview.page().unwrap().index, 1);
        assert_eq!(preview.version, version);
        assert_eq!(preview.caret, START);
        assert!(preview.browse_page(PageDirection::Previous).unwrap());
        assert_eq!(preview.page().unwrap().index, 0);
        assert!(preview.browse_page(PageDirection::Next).unwrap());
        preview.committed_unit('한' as u16);
        assert_eq!(preview.page().unwrap().index, 0);
        assert!(preview.paragraph_snapshot().unwrap().text.starts_with('한'));
    }

    #[test]
    fn approved_model_replacement_edits_the_selected_text_once() {
        let mut preview = Preview::new().unwrap();
        assert!(matches!(preview.capture_agent_edit(), Err(AgentEditError::InvalidRange)));
        for unit in "한📝글".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.move_horizontal(Direction::Left, false);
        preview.move_horizontal(Direction::Left, true);
        let before = preview.version;
        let capture = preview.capture_agent_edit().unwrap();
        assert_eq!(capture.selected_text(), "📝");
        let proposal = capture.propose("새".to_owned()).unwrap();
        assert_eq!(proposal.preview().after, "새");
        assert!(preview.is_current_version(before));
        assert!(preview.apply_agent_edit(proposal.approve()).unwrap());
        assert_eq!(preview.version.revision, before.revision + 1);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한새글");
        preview.restore_history(false);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한📝글");
    }

    #[test]
    fn typing_and_delete_replace_the_current_unicode_selection() {
        let mut preview = Preview::new().unwrap();
        for unit in "한📝글".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.move_horizontal(Direction::Left, false);
        preview.move_horizontal(Direction::Left, true);
        preview.committed_unit('새' as u16);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한새글");
        preview.move_horizontal(Direction::Left, true);
        preview.delete();
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한글");
        assert!(preview.selected_bytes().unwrap().is_none());
    }

    #[test]
    fn a_table_with_explicit_width_focuses_its_first_cell_and_leaves_room_for_a_column() {
        let mut preview = Preview::new().unwrap();
        for unit in "표 앞".encode_utf16() {
            preview.committed_unit(unit);
        }
        let base = preview.body_insertion().unwrap();
        let size = TableDimensions { rows: 2, columns: 2 };
        assert_eq!(preview.insert_table(base, size, Some(PageLength(1))), Err(DocumentError::InvalidTableWidth));
        assert!(preview.is_current_version(base.0));
        preview.insert_table(base, size, Some(PageLength(21_501))).unwrap();
        let active = preview.cell_focus.unwrap().caret.paragraph;
        assert_eq!((active.row, active.column, active.paragraph), (0, 0, 0));
        let page = preview.page().unwrap();
        assert_eq!(page.table_cells.len(), 4);
        assert!((page.table_cells[0].bounds.width - 10_751.0 / 75.0).abs() < 0.02);
        preview.insert_table_column(TableColumnSide::Right);
        assert_eq!(preview.page().unwrap().table_cells.len(), 6);
        assert_eq!(preview.cell_focus.unwrap().caret.paragraph, active);
        preview.restore_history(false);
        assert_eq!(preview.page().unwrap().table_cells.len(), 4);
        preview.restore_history(false);
        assert!(preview.page().unwrap().table_cells.is_empty());
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "표 앞");
    }

    #[test]
    fn inserting_a_symbol_replaces_one_scalar_and_keeps_a_single_undo_step() {
        let mut preview = Preview::new().unwrap();
        for unit in "한📝글".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.move_horizontal(Direction::Left, false);
        preview.move_horizontal(Direction::Left, true);
        let before = preview.version;
        assert!(!preview.committed_unit(0xd800));
        assert!(preview.insert_character('※'));
        assert!(!preview.committed_unit(0xdc00));
        assert_eq!(preview.version.revision, before.revision + 1);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한※글");
        preview.restore_history(false);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한📝글");
    }

    /// 개요 스타일 자동 적용: a level takes its "개요 N" style; taking 개요 off returns to 바탕글.
    #[test]
    fn outline_style_follows_the_outline_level() {
        let mut preview = Preview::new().unwrap();
        preview.insert_character('가');
        let paragraph = preview.caret.paragraph;
        let styles = preview.editor.paragraph_style_declarations(preview.version).unwrap();
        let style_of = |name: &str| styles.iter().find(|(_, style)| style == name).map(|(id, _)| *id).unwrap();
        preview.set_body_outline(paragraph, Some(1), true).unwrap();
        assert_eq!(preview.editor.paragraph_style(preview.version, paragraph).unwrap(), style_of("개요 2"));
        preview.set_body_outline(paragraph, None, true).unwrap();
        assert_eq!(preview.editor.paragraph_style(preview.version, paragraph).unwrap(), 0);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "가");
    }

    /// 수정 (<Insert>): a typed character replaces the next one, a whole emoji included, and
    /// adds at the paragraph end; 삽입 inserts again.
    /// 미리 보기 이미지 저장: page 1's thumbnail is in the saved file; saving stays clean.
    #[test]
    fn a_saved_file_carries_its_first_page_as_preview() {
        let scratch = tempfile::tempdir().unwrap();
        let mut preview = Preview::new().unwrap();
        preview.insert_character('가');
        assert!(preview.store_preview_image());
        let saved = scratch.path().join("미리보기.hwpx");
        preview.save_new_file(saved.clone()).unwrap();
        let reopened = rhwp_wrap::open_document(&std::fs::read(&saved).unwrap()).unwrap();
        let png = reopened.preview_png().unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert!((150..260).contains(&width) && height > width, "an A4 page at 24 dpi: {width}x{height}");
    }

    /// 줄바꿈 유지: a paragraph that wraps comes out as its laid-out lines, words intact.
    #[test]
    fn laid_out_text_keeps_the_wrapped_lines() {
        let mut preview = Preview::new().unwrap();
        let sentence = "줄바꿈 유지 시험 문장입니다. ".repeat(12);
        for unit in format!("{}\r끝", sentence.trim_end()).encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.cancel_pending_input();
        let text = preview.laid_out_text().unwrap();
        let lines: Vec<&str> = text.split("\r\n").collect();
        assert!(lines.len() >= 3, "the long paragraph wraps: {lines:?}");
        assert_eq!(lines.last(), Some(&"끝"));
        let words = |text: &str| text.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(words(&lines[..lines.len() - 1].join(" ")), words(&sentence));
    }

    /// 텍스트 문서로 저장: the body text in the chosen code, read back the same.
    #[test]
    fn a_text_copy_holds_the_body_in_its_code() {
        let scratch = tempfile::tempdir().unwrap();
        let mut preview = Preview::new().unwrap();
        for unit in "첫 문단\r둘째 문단".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.cancel_pending_input();
        for code in 0..crate::text_import::TEXT_CODES.len() {
            let path = scratch.path().join(format!("본문{code}.txt"));
            preview.save_text_copy(&path, code).unwrap();
            let (text, _) = crate::text_import::decode(&std::fs::read(&path).unwrap(), 0).unwrap();
            assert_eq!(text, "첫 문단\r\n둘째 문단", "code {code}");
        }
    }

    /// 빈 쪽 없이 이어서 인쇄: a page with nothing on it is found; pages with text are not.
    #[test]
    fn blank_pages_are_the_ones_with_nothing_on_them() {
        let mut preview = Preview::new().unwrap();
        for unit in "첫 쪽".encode_utf16() {
            preview.committed_unit(unit);
        }
        assert!(preview.insert_page_break());
        assert!(preview.insert_page_break());
        for unit in "셋째 쪽".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.cancel_pending_input();
        assert_eq!(preview.page_count().unwrap(), 3);
        assert_eq!(preview.blank_pages(0..3), vec![1]);
        assert_eq!(preview.blank_pages(2..3), Vec::<u32>::new());
    }

    /// 가리키면 설명 표시: the link under a page point gives its address; plain text gives none.
    #[test]
    fn a_link_under_the_pointer_gives_its_address() {
        let mut preview = Preview::new().unwrap();
        for unit in "링크 글자".encode_utf16() {
            preview.committed_unit(unit);
        }
        let paragraph = preview.caret.paragraph;
        preview.select_found_range(&TextRange { paragraph, bytes: 0.."링크".len() });
        preview.insert_hyperlink("링크", "https://example.com").unwrap();
        let point = |byte: usize| {
            let rect = preview.editor.caret_rect(preview.version, TextPosition { paragraph, byte }).unwrap();
            (rect.x + 3.0, rect.y + rect.height / 2.0)
        };
        let (x, y) = point(0);
        assert_eq!(preview.hyperlink_at(x, y).as_deref(), Some("https://example.com"));
        let (x, y) = point("링크 ".len());
        assert_eq!(preview.hyperlink_at(x, y), None);
    }

    /// 동시 저장 writes the saved document again beside it or in its own folder.
    #[test]
    fn a_companion_copy_follows_the_saved_document() {
        let scratch = tempfile::tempdir().unwrap();
        let mut preview = Preview::new().unwrap();
        assert_eq!(preview.save_companion_copy(0, None), None, "nothing saved yet");
        preview.insert_character('가');
        let saved = scratch.path().join("보고서.hwpx");
        preview.save_new_file(saved.clone()).unwrap();
        let pdf = preview.save_companion_copy(0, None).unwrap();
        assert_eq!(pdf, scratch.path().join("보고서.pdf"));
        assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF-"));
        let other = scratch.path().join("사본");
        std::fs::create_dir(&other).unwrap();
        let hwp = preview.save_companion_copy(1, Some(&other)).unwrap();
        assert_eq!(hwp, other.join("보고서.hwp"));
        assert!(jueony_editor_native::open().open_file(hwp).is_ok(), "the copy opens");
        let before = std::fs::read(&saved).unwrap();
        assert_eq!(preview.save_companion_copy(2, None), Some(saved.clone()), "the same file is not written again");
        assert_eq!(std::fs::read(&saved).unwrap(), before);
        let html = preview.save_companion_copy(3, None).unwrap();
        assert_eq!(html, scratch.path().join("보고서.htm"));
        let page = std::fs::read_to_string(&html).unwrap();
        assert!(page.starts_with("<!DOCTYPE html>") && page.contains("<title>보고서</title>"));
    }

    #[test]
    fn overwrite_replaces_the_next_character_until_insert_returns() {
        let mut preview = Preview::new().unwrap();
        for unit in "가📝다".encode_utf16() {
            preview.committed_unit(unit);
        }
        for _ in 0..3 {
            preview.move_horizontal(Direction::Left, false);
        }
        assert!(crate::phrases::toggle_overwrite() && crate::phrases::overwrite());
        preview.move_horizontal(Direction::Right, false);
        assert!(preview.insert_character('X'));
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "가X다");
        assert!(preview.insert_character('Y'));
        assert!(preview.insert_character('Z'));
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "가XYZ");
        assert!(crate::phrases::toggle_overwrite() && !crate::phrases::overwrite());
        preview.move_horizontal(Direction::Left, false);
        assert!(preview.insert_character('W'));
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "가XYWZ");
    }

    #[test]
    fn commits_hangul_and_a_surrogate_pair_and_erases_a_complete_scalar() {
        let mut preview = Preview::new().unwrap();
        for unit in "한📝글".encode_utf16() {
            preview.committed_unit(unit);
        }
        assert_eq!(preview.editor.paragraph(preview.version, FIRST_PARAGRAPH).unwrap(), "한📝글");
        assert!(preview.notice().is_none());
        let visible: String = preview.page().unwrap().text.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(visible, "한📝글");
        assert!(preview.committed_unit(8));
        assert!(preview.committed_unit(8));
        assert_eq!(preview.editor.paragraph(preview.version, FIRST_PARAGRAPH).unwrap(), "한");
        assert!(!preview.committed_unit(0xd800));
        preview.cancel_pending_input();
        assert!(!preview.committed_unit(0xdc00));
        assert_eq!(preview.editor.paragraph(preview.version, FIRST_PARAGRAPH).unwrap(), "한");
    }

    #[test]
    fn enter_and_backspace_edit_the_active_paragraph_with_undo_and_redo() {
        let mut preview = Preview::new().unwrap();
        preview.committed_unit('앞' as u16);
        assert!(preview.committed_unit(13));
        let second = Paragraph { section: 0, index: 1 };
        assert_eq!(preview.caret, TextPosition { paragraph: second, byte: 0 });
        preview.committed_unit('뒤' as u16);
        assert_eq!(preview.editor.paragraph(preview.version, second).unwrap(), "뒤");

        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, second).unwrap(), "");
        assert!(preview.committed_unit(8));
        assert_eq!(preview.caret, TextPosition { paragraph: FIRST_PARAGRAPH, byte: "앞".len() });
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, second).unwrap(), "");
        preview.restore_history(true);
        assert_eq!(preview.editor.paragraph(preview.version, second), Err(DocumentError::InvalidRange));
    }

    #[test]
    fn a_failed_open_leaves_the_active_edit_and_binding() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("현재.hwp");
        let broken = directory.path().join("손상.hwpx");
        std::fs::write(&broken, b"invalid file").unwrap();
        let mut preview = Preview::new().unwrap();
        preview.save_new_file(original.clone()).unwrap();
        preview.committed_unit('한' as u16);
        let version = preview.version;
        assert!(preview.open_file(broken).is_err());
        assert_eq!(preview.version, version);
        assert_eq!(preview.file_path(), Some(original.as_path()));
        assert_eq!(preview.editor.paragraph(version, FIRST_PARAGRAPH).unwrap(), "한");
        assert!(preview.has_unsaved_changes());
    }

    #[test]
    fn stale_disk_approval_preserves_selection_caret_and_prior_undo_in_both_formats() {
        use crate::agent_review::{AgentToolCall, REPLACE_BODY_TOOL};

        for extension in ["hwp", "hwpx"] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("work.{extension}"));
            let mut preview = Preview::new().unwrap();
            for unit in "원문 목표".encode_utf16() {
                preview.committed_unit(unit);
            }
            preview.save_new_file(source.clone()).unwrap();
            preview.open_file(source.clone()).unwrap();
            preview.insert_character('전');
            assert!(preview.find_body("목표", FindDirection::Forward).is_some());
            let before_text = preview.paragraph_snapshot().unwrap().text.to_owned();
            let before_selection = preview.selected_bytes().unwrap();
            let before_version = preview.version;
            let before_caret = preview.caret;
            let mut review = preview.capture_agent_tool_review(None).unwrap();
            review.receive(vec![AgentToolCall {
                id: "local-stale-source".into(),
                name: REPLACE_BODY_TOOL.into(),
                slot: 0,
                replacement: "제안".into(),
            }]).unwrap();
            review.confirm().unwrap();

            let mut external = Preview::new().unwrap();
            external.open_file(source.clone()).unwrap();
            external.insert_character('외');
            external.save_file().unwrap();
            let bytes = std::fs::read(&source).unwrap();
            assert_eq!(preview.apply_agent_tool_review(review), Err(AgentToolPortError::Edit(AgentEditError::SourceChanged)));
            assert_eq!(preview.version, before_version);
            assert_eq!(preview.caret, before_caret);
            assert_eq!(preview.selected_bytes().unwrap(), before_selection);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, before_text);
            assert_eq!(preview.file_path(), Some(source.as_path()));
            assert!(preview.has_unsaved_changes());
            preview.restore_history(false);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "원문 목표");
            assert_eq!(std::fs::read(source).unwrap(), bytes);
        }
    }

    #[test]
    fn failed_save_as_preserves_the_dirty_file_binding_and_existing_target() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("현재.hwpx");
        let occupied = directory.path().join("기존.hwp");
        std::fs::write(&occupied, b"unexpected target").unwrap();
        let mut preview = Preview::new().unwrap();
        preview.save_new_file(original.clone()).unwrap();
        preview.committed_unit('한' as u16);
        assert_eq!(preview.save_new_file(occupied.clone()), Err(FileError::TargetExists));
        assert_eq!(preview.file_path(), Some(original.as_path()));
        assert!(preview.has_unsaved_changes());
        assert_eq!(std::fs::read(occupied).unwrap(), b"unexpected target");
        preview.save_file().unwrap();
        assert!(!preview.has_unsaved_changes());
        let mut reopened = Preview::new().unwrap();
        reopened.open_file(original).unwrap();
        assert_eq!(reopened.editor.paragraph(reopened.version, FIRST_PARAGRAPH).unwrap(), "한");
    }

    #[test]
    fn pdf_export_keeps_the_current_document_dirty_and_at_its_saved_path() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("원본.hwp");
        let target = directory.path().join("문서.pdf");
        let mut preview = Preview::new().unwrap();
        preview.save_new_file(source.clone()).unwrap();
        let original = std::fs::read(&source).unwrap();
        preview.committed_unit('한' as u16);

        preview.export_pdf(target.clone()).unwrap();
        assert!(std::fs::read(target).unwrap().starts_with(b"%PDF-"));
        assert_eq!(preview.file_path(), Some(source.as_path()));
        assert!(preview.has_unsaved_changes());
        assert_eq!(std::fs::read(source).unwrap(), original);
    }

    #[test]
    fn g067_agent_render_failure_keeps_dirty_view_and_both_history_stacks() {
        use crate::agent_review::{AgentToolCall, REPLACE_BODY_TOOL};
        use std::{cell::Cell, fs};

        for extension in ["hwp", "hwpx"] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("source.{extension}"));
            let mut preview = Preview::new().unwrap();
            for unit in "목표 원문".encode_utf16() {
                preview.committed_unit(unit);
            }
            preview.save_new_file(source.clone()).unwrap();
            preview.open_file(source.clone()).unwrap();
            let original = fs::read(&source).unwrap();
            preview.caret = TextPosition { byte: "목표 원문".len(), ..START };
            assert!(preview.insert_character('!'));
            assert!(preview.insert_character('?'));
            preview.restore_history(false);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "목표 원문!");

            let approve = |preview: &mut Preview, id: &str| {
                assert!(preview.find_body("목표", FindDirection::Forward).is_some());
                let mut review = preview.capture_agent_tool_review(None).unwrap();
                review.receive(vec![AgentToolCall {
                    id: id.into(), name: REPLACE_BODY_TOOL.into(), slot: 0, replacement: "승인".into(),
                }]).unwrap();
                review.confirm().unwrap();
                review
            };
            let review = approve(&mut preview, "fail");
            let version = preview.version;
            let dirty = preview.dirty_version();
            let caret = preview.caret;
            let selection = preview.selected_bytes().unwrap();
            let page = preview.page().unwrap().clone();
            let rendered = Cell::new(0);
            assert_eq!(preview.apply_agent_tool_review_with(review, |layout, index| {
                let candidate = validate_page(layout, index)?;
                assert!(candidate.text.iter().map(|run| run.text.as_str()).collect::<String>().contains("승인"));
                rendered.set(rendered.get() + 1);
                Err(DocumentError::EngineFailure)
            }), Err(AgentToolPortError::Edit(AgentEditError::Engine(DocumentError::EngineFailure))));
            assert_eq!(rendered.get(), 2, "caret page and first-page fallback both failed");
            assert_eq!(preview.page_with_version(), Some((version, &page)));
            assert_eq!(preview.caret, caret);
            assert_eq!(preview.selected_bytes().unwrap(), selection);
            assert_eq!(preview.dirty_version(), dirty);
            assert_eq!(preview.file_path(), Some(source.as_path()));
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "목표 원문!");
            assert_eq!(fs::read(&source).unwrap(), original);

            preview.restore_history(false);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "목표 원문");
            preview.restore_history(true);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "목표 원문!");
            preview.restore_history(true);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "목표 원문!?");
            preview.restore_history(false);
            let retry = approve(&mut preview, "retry");
            assert!(preview.apply_agent_tool_review(retry).unwrap());
            let approved = preview.page().unwrap().clone();
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "승인 원문!");
            preview.restore_history(false);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "목표 원문!");
            preview.restore_history(true);
            assert_eq!(preview.page(), Some(&approved));
            let copy = scratch.path().join(format!("approved.{extension}"));
            preview.save_new_file(copy.clone()).unwrap();
            let mut reopened = Preview::new().unwrap();
            reopened.open_file(copy).unwrap();
            assert_eq!(reopened.page(), Some(&approved));
            assert_eq!(fs::read(source).unwrap(), original);
        }
    }

    #[test]
    fn approved_agent_body_review_publishes_one_workspace_event() {
        use crate::{
            agent_edit_controller::{ReviewApplication, ReviewDecision},
            agent_review::{AgentToolCall, REPLACE_BODY_TOOL},
            model_session::ModelSession,
        };
        use jueony_editor_native::{
            document_history::WorkspaceHistory,
            workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore},
        };
        use std::{cell::RefCell, fs};
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path().join("work");
            fs::create_dir(&root).unwrap();
            let mut store = WorkspaceStore::open(scratch.path()).unwrap();
            let WorkspaceChange::WorkspaceCreated(workspace) =
                store.apply(WorkspaceCommand::CreateWorkspace { name: "A" }).unwrap() else { panic!() };
            store.set_work_root(workspace, Some(&root)).unwrap();
            let path = root.join(format!("agent.{extension}"));
            let preview = RefCell::new(Preview::new().unwrap());
            {
                let mut preview = preview.borrow_mut();
                for unit in "목표 원문".encode_utf16() { preview.committed_unit(unit); }
                preview.save_workspace_file(Some(path.clone()), scratch.path(), workspace).unwrap();
                let version = preview.version;
                preview.editor.bind_workspace_edit_policy(version, Some(scratch.path().to_owned()), path.clone());
            }
            let disk = fs::read(&path).unwrap();
            let session = ModelSession::default();
            let stage = |id: &str| {
                let mut preview = preview.borrow_mut();
                preview.find_body("목표", FindDirection::Forward).unwrap();
                let review = preview.capture_agent_tool_review(None).unwrap();
                session.prepare_document_review(&preview, review, |review| review.receive(vec![AgentToolCall {
                    id: id.into(), name: REPLACE_BODY_TOOL.into(), slot: 0, replacement: "승인".into(),
                }])).unwrap().0
            };
            let apply = |id| session.apply_document_review(
                id, &preview, Some(1), || false, || unreachable!(), || Ok(Some(scratch.path().to_owned())),
            );
            let cancelled = stage("cancelled");
            assert!(matches!(session.resolve_document_review(cancelled, Ok(false)), ReviewDecision::Notice(_)));
            assert!(matches!(apply(cancelled), ReviewApplication::Ignored));
            let approved = stage("approved");
            assert!(matches!(session.resolve_document_review(approved, Ok(true)), ReviewDecision::Queue));
            assert!(matches!(apply(approved), ReviewApplication::Changed));
            assert!(matches!(apply(approved), ReviewApplication::Ignored));
            let id = {
                let preview = preview.borrow();
                assert_eq!(preview.paragraph_snapshot().unwrap().text, "승인 원문");
                assert!(preview.has_unsaved_changes());
                assert_eq!(fs::read(&path).unwrap(), disk);
                preview.editor.workspace_history_document_id(preview.version, &mut store, workspace).unwrap().unwrap()
            };
            let history = WorkspaceHistory::open(&mut store, workspace).unwrap();
            let versions = history.versions(&id, format).unwrap();
            assert_eq!(versions.len(), 2);
            let event = versions.iter().find(|item| item.name.starts_with("ai-")).unwrap();
            assert!(history.read_before_version(&id, format, &event.id).unwrap().is_some());

            preview.borrow_mut().restore_history(false);
            let unavailable = stage("unavailable-history-profile");
            assert!(matches!(session.resolve_document_review(unavailable, Ok(true)), ReviewDecision::Queue));
            assert!(matches!(session.apply_document_review(
                unavailable, &preview, Some(1), || false, || unreachable!(),
                || Err("injected history profile failure".into()),
            ), ReviewApplication::ChangedWithHistoryError));
            assert_eq!(preview.borrow().paragraph_snapshot().unwrap().text, "승인 원문");
            assert_eq!(history.versions(&id, format).unwrap().len(), 2);

            preview.borrow_mut().restore_history(false);
            let locked = stage("locked-after-approval");
            assert!(matches!(session.resolve_document_review(locked, Ok(true)), ReviewDecision::Queue));
            let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
            let policy = WorkspaceMutations::for_workspace(root, scratch.path(), workspace).unwrap();
            let relative = FolderRelativePath::parse(Path::new(path.file_name().unwrap())).unwrap();
            policy.protect_file(&relative, true).unwrap();
            assert!(matches!(session.apply_document_review(
                locked, &preview, Some(1), || false, || unreachable!(),
                || Err("injected history profile failure".into()),
            ), ReviewApplication::Notice(_)));
            assert_eq!(preview.borrow().paragraph_snapshot().unwrap().text, "목표 원문");
            assert_eq!(history.versions(&id, format).unwrap().len(), 2);
            policy.protect_file(&relative, false).unwrap();

            use std::os::windows::fs::OpenOptionsExt;
            let writer_lock = scratch.path().join(format!("DocumentHistory/workspace-{}.git/jueony-history.lock", workspace.get()));
            let blocked_writer = fs::OpenOptions::new().read(true).share_mode(0).open(writer_lock).unwrap();
            let blocked = stage("blocked-git");
            assert!(matches!(session.resolve_document_review(blocked, Ok(true)), ReviewDecision::Queue));
            assert!(matches!(apply(blocked), ReviewApplication::ChangedWithHistoryError));
            assert_eq!(preview.borrow().paragraph_snapshot().unwrap().text, "승인 원문");
            assert_eq!(fs::read(&path).unwrap(), disk);
            drop(blocked_writer);
            assert_eq!(history.versions(&id, format).unwrap().len(), 2);
        }
    }

    #[test]
    fn g068_recovery_render_cannot_authorize_a_new_document_or_revision() {
        use crate::agent_review::{AgentToolCall, REPLACE_BODY_TOOL};
        use jueony_editor_native::DraftRecovery;
        use sha2::{Digest, Sha256};
        use std::fs;

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let original = scratch.path().join(format!("original.{extension}"));
            let copy = scratch.path().join(format!("recovered.{extension}"));
            let recovery = scratch.path().join("drafts");
            fs::create_dir(&recovery).unwrap();
            let store = DraftRecovery::open(&recovery).unwrap();
            let mut preview = Preview::new().unwrap();
            for unit in "목표 원문".encode_utf16() {
                preview.committed_unit(unit);
            }
            preview.save_new_file(original.clone()).unwrap();
            let source_bytes = fs::read(&original).unwrap();
            let snapshot = preview.recovery_snapshot(preview.version).unwrap();
            let id = store.publish(None, &snapshot).unwrap();
            let draft = fs::read_dir(&recovery).unwrap().map(|entry| entry.unwrap().path())
                .find(|path| path.extension().is_some_and(|ext| ext == "snapshot")).unwrap();
            let draft_bytes = fs::read(&draft).unwrap();
            let approve = |preview: &mut Preview, id: &str| {
                assert!(preview.find_body("목표", FindDirection::Forward).is_some());
                let mut review = preview.capture_agent_tool_review(None).unwrap();
                review.receive(vec![AgentToolCall {
                    id: id.into(), name: REPLACE_BODY_TOOL.into(), slot: 0, replacement: "승인".into(),
                }]).unwrap();
                review.confirm().unwrap();
                review
            };
            let from_original = approve(&mut preview, "original");
            let original_version = preview.version;
            drop(store);
            let store = DraftRecovery::open(&recovery).unwrap();
            preview.restore_untitled(&store.read(&id).unwrap().unwrap()).unwrap();
            let restored_version = preview.version;
            assert_ne!(restored_version.document, original_version.document);
            assert_eq!(preview.preferred_format(), format);
            assert_eq!(preview.save_file(), Err(FileError::NoFileBinding));
            let from_recovery = approve(&mut preview, "restored");
            let restored_page = preview.page().unwrap().clone();
            let restored_caret = preview.caret;
            assert_eq!(preview.apply_agent_tool_review(from_original),
                Err(AgentToolPortError::Edit(AgentEditError::StaleDocument)));
            assert_eq!(preview.page_with_version(), Some((restored_version, &restored_page)));
            assert_eq!(preview.caret, restored_caret);
            assert_eq!(preview.editor.undo(restored_version), Err(DocumentError::HistoryUnavailable));

            preview.selection.clear();
            preview.caret = TextPosition { byte: "목표 원문".len(), ..START };
            assert!(preview.insert_character('!'));
            let current_review = approve(&mut preview, "current");
            let current = preview.version;
            let current_page = preview.page().unwrap().clone();
            let current_selection = preview.selected_bytes().unwrap();
            let current_caret = preview.caret;
            assert_eq!(preview.apply_agent_tool_review(from_recovery),
                Err(AgentToolPortError::Edit(AgentEditError::StaleRevision)));
            assert_eq!(preview.page_with_version(), Some((current, &current_page)));
            assert_eq!(preview.selected_bytes().unwrap(), current_selection);
            assert_eq!(preview.caret, current_caret);
            assert!(!copy.exists());

            assert!(preview.apply_agent_tool_review(current_review).unwrap());
            assert_eq!(preview.version.revision, current.revision + 1);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "승인 원문!");
            let approved_page = preview.page().unwrap().clone();
            assert_ne!(approved_page, current_page);
            preview.restore_history(false);
            assert_eq!(preview.page(), Some(&current_page));
            preview.restore_history(false);
            assert_eq!(preview.page(), Some(&restored_page));
            preview.restore_history(true);
            assert_eq!(preview.page(), Some(&current_page));
            preview.restore_history(true);
            assert_eq!(preview.page(), Some(&approved_page));

            preview.save_new_file(copy.clone()).unwrap();
            let mut reopened = Preview::new().unwrap();
            reopened.open_file(copy.clone()).unwrap();
            assert_eq!(reopened.page(), Some(&approved_page));
            assert_eq!(reopened.preferred_format(), format);
            assert_eq!(fs::read(original).unwrap(), source_bytes);
            assert_eq!(fs::read(draft).unwrap(), draft_bytes);
            eprintln!("{format:?} G068 original {:x}, draft {:x}, approved copy {:x}",
                Sha256::digest(source_bytes), Sha256::digest(draft_bytes), Sha256::digest(fs::read(copy).unwrap()));
        }
    }

    #[test]
    fn restored_view_is_dirty_untitled_and_keeps_the_snapshot_format() {
        let scratch = tempfile::tempdir().unwrap();
        let original = scratch.path().join("source.hwp");
        let mut authored = Preview::new().unwrap();
        authored.committed_unit('한' as u16);
        authored.save_new_file(original.clone()).unwrap();
        let original_bytes = std::fs::read(&original).unwrap();
        let snapshot = DraftSnapshot::capture(&authored.editor, authored.version, DocumentFormat::Hwp).unwrap();

        let mut preview = Preview::new().unwrap();
        preview.restore_untitled(&snapshot).unwrap();
        assert!(preview.has_unsaved_changes());
        assert!(preview.file_path().is_none());
        assert_eq!(preview.preferred_format(), DocumentFormat::Hwp);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한");
        assert_eq!(preview.save_file(), Err(FileError::NoFileBinding));

        let copied = scratch.path().join("recovered.hwp");
        preview.save_new_file(copied.clone()).unwrap();
        assert_eq!(preview.file_path(), Some(copied.as_path()));
        assert!(!preview.has_unsaved_changes());
        assert_eq!(std::fs::read(&original).unwrap(), original_bytes);
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
impl Preview {
    pub(crate) fn approved_test_read_loop(
        &self, confirm: impl FnOnce(DocumentVersion) -> bool,
    ) -> Option<jueony_editor_native::document_read_loop::DocumentReadLoop> {
        use jueony_editor_native::{document_context::ApprovedDocumentContext, document_read_loop::DocumentReadLoop};
        if !confirm(self.version) {
            return None;
        }
        let context = ApprovedDocumentContext::from_user_approval(&self.editor, self.version, vec![]).unwrap();
        Some(DocumentReadLoop::new(context))
    }

    pub(crate) fn step_test_read_loop(
        &self, run: &mut jueony_editor_native::document_read_loop::DocumentReadLoop,
        cancelled: &std::sync::atomic::AtomicBool,
        observe: impl FnOnce(&jueony_editor_native::document_read_loop::Observation)
            -> Result<jueony_editor_native::document_read_loop::ReadAction, jueony_editor_native::document_read_loop::PlannerFailure>,
    ) -> Result<jueony_editor_native::document_read_loop::Progress, jueony_editor_native::document_read_loop::ReadLoopError> {
        run.step_with_planner(&self.editor, cancelled, observe)
    }

    pub(crate) fn test_read_loop_undo(&mut self) -> Result<DocumentVersion, DocumentError> {
        self.editor.undo(self.version)
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
impl Preview {
    pub(crate) fn serialize_for_page_approval_test(&self, format: DocumentFormat) -> Vec<u8> {
        self.editor.encode_document(self.version, format).unwrap()
    }
}
