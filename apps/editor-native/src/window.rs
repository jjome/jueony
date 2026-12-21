#[path = "audit_dialog.rs"]
mod audit_dialog;
use crate::preview::TableFillKind;
#[cfg(test)]
use crate::page::STATUS_HEIGHT;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use jueony_editor_native::reference_open_snapshot::{OpenReferencePair, OpenReferenceView};
use std::thread::JoinHandle;
use std::time::Instant;

use jueony_editor_native::{BodyCaretRect, DocumentError, DocumentPage, DocumentVersion, FileError, HeaderFooterKind, HeaderFooterPages, ParagraphAlignment, SectionPageSetup, TableColumnSide, TableDateStep, TextPosition};
use jueony_editor_native::model_runtime::{ApiKey, ModelReferenceData, ModelSelection, ProviderId};
use jueony_editor_native::note_editing::BodyNoteKind;
use jueony_editor_native::macro_store::MacroStore;
use jueony_editor_native::view_preferences::{AutoRecoverySchedule, ViewPreferences, ViewPreferencesStore};
use jueony_editor_native::workspaces::{WorkspaceId, WorkspaceStore};
use windows::Win32::Foundation::{
    E_FAIL, ERROR_ACCESS_DENIED, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, EndPaint, InvalidateRect, PAINTSTRUCT, UpdateWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, GetFocus, GetKeyState, ReleaseCapture, SetActiveWindow, SetCapture, SetFocus,
    VK_ADD, VK_B, VK_BACK, VK_C, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_END, VK_F, VK_F3, VK_F5, VK_H, VK_HOME, VK_I, VK_LEFT, VK_M, VK_N,
    VK_NEXT, VK_OEM_MINUS, VK_E, VK_OEM_PLUS, VK_O, VK_P, VK_PRIOR, VK_R, VK_RIGHT, VK_S, VK_SHIFT,
    VK_SUBTRACT, VK_T, VK_TAB, VK_U, VK_UP, VK_V, VK_W, VK_X, VK_Y, VK_Z,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW,
    DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetClientRect, GetMessageW, GetWindowLongPtrW,
    HMENU, IDC_ARROW, IDNO, IDYES, IsDialogMessageW, IsWindow, KillTimer, LoadCursorW,
    MB_DEFBUTTON2, MB_DEFBUTTON3, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING,
    MB_ICONQUESTION, MB_OK, MB_YESNO, MB_YESNOCANCEL, MSG, MessageBoxW, PostQuitMessage, RegisterClassW, SW_SHOW,
    SWP_NOACTIVATE, SWP_NOZORDER, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
    TranslateMessage, UnregisterClassW, WINDOW_EX_STYLE, WM_CANCELMODE, WM_CAPTURECHANGED,
    WM_CHAR, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_DPICHANGED, WM_ENTERMENULOOP, WM_ERASEBKGND,
    WM_IME_STARTCOMPOSITION, WM_INITMENUPOPUP, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOVE, WM_RBUTTONDOWN,
    WM_ACTIVATE, WM_NCCALCSIZE, WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST, WM_NOTIFY, WM_PAINT, WM_SETFOCUS,
    WM_SETCURSOR, WM_SIZE, WM_TIMER, WNDCLASSW, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW,
};

#[path = "window_manual_macro_model.rs"]
mod window_manual_macro_model;
#[path = "window_agent_recipe.rs"]
mod window_agent_recipe;
#[path = "window_recipe_extension.rs"]
mod window_recipe_extension;
#[path = "window_tabs.rs"]
mod window_tabs;
#[path = "window_selection_read.rs"]
mod window_selection_read;
#[path = "window_chat_pane.rs"]
mod window_chat_pane;
use window_tabs::WindowTabs;
#[path = "document_tab_session.rs"]
mod document_tab_session;
#[path = "window_document_view.rs"]
mod window_document_view;
#[path = "window_business_review_bundle.rs"]
mod window_business_review_bundle;
#[path = "window_business_review_reader.rs"]
mod window_business_review_reader;
#[path = "window_body_form_fields.rs"]
mod window_body_form_fields;
#[path = "window_business_templates.rs"]
mod window_business_templates;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_business_review_bundle_test.rs"]
mod window_business_review_bundle_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_cell_endnote_read_test.rs"]
mod window_cell_endnote_read_test;
use window_document_view::{DocumentViewBinding, FileSaveOutcome};
#[path = "window_paragraph_tabs.rs"]
mod window_paragraph_tabs;
#[path = "window_calendar_stamp.rs"]
mod window_calendar_stamp;
#[path = "window_basic_list_agent.rs"]
mod window_basic_list_agent;
#[path = "window_body_font.rs"]
mod window_body_font;
#[path = "window_equation_context.rs"]
mod window_equation_context;
#[path = "window_equation_edit.rs"]
mod window_equation_edit;
#[path = "window_chart_art.rs"]
mod window_chart_art;
#[path = "window_picture_context.rs"]
mod window_picture_context;
#[path = "window_table_calculation.rs"]
mod window_table_calculation;
#[path = "window_table_pagination.rs"]
mod window_table_pagination;
#[path = "window_section_break_review.rs"]
mod window_section_break_review;
#[path = "window_agent_section_columns.rs"]
mod window_agent_section_columns;
#[path = "window_agent_table_row_split.rs"]
mod window_agent_table_row_split;
#[path = "window_agent_nested_cell.rs"]
mod window_agent_nested_cell;
#[path = "window_agent_nested_span.rs"]
mod window_agent_nested_span;
#[path = "window_table_cell_size.rs"]
mod window_table_cell_size;
#[path = "window_table_cell_padding.rs"]
mod window_table_cell_padding;
#[path = "window_body_style.rs"]
mod window_body_style;
#[path = "window_paste_choice.rs"]
mod window_paste_choice;
#[path = "window_hangul_shortcuts.rs"]
mod window_hangul_shortcuts;
#[path = "window_view_keys.rs"]
mod window_view_keys;
#[path = "window_quick_menu.rs"]
mod window_quick_menu;
#[path = "window_quick_bookmarks.rs"]
mod window_quick_bookmarks;

#[path = "window_split_view.rs"]
mod window_split_view;
#[path = "window_preference_actions.rs"]
mod window_preference_actions;
#[path = "window_ruler.rs"]
mod window_ruler;
#[path = "window_task_panes.rs"]
mod window_task_panes;
#[path = "window_view_commands.rs"]
mod window_view_commands;
#[path = "window_tool_rows.rs"]
mod window_tool_rows;
#[path = "window_own_keyboard.rs"]
mod window_own_keyboard;
#[path = "window_scroll_bars.rs"]
mod window_scroll_bars;
#[path = "window_shape_dialogs.rs"]
mod window_shape_dialogs;
#[path = "window_text_format.rs"]
mod window_text_format;
#[path = "window_track_changes.rs"]
mod window_track_changes;
#[path = "window_find_pane.rs"]
mod window_find_pane;
#[path = "window_chrome.rs"]
mod window_chrome;
#[path = "window_common_snippets.rs"]
mod window_common_snippets;
#[path = "window_special_input.rs"]
mod window_special_input;
#[path = "window_body_size.rs"]
mod window_body_size;
#[path = "window_paragraph_measure.rs"]
mod window_paragraph_measure;
#[path = "window_format_copy.rs"]
mod window_format_copy;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_body_indent_test.rs"]
mod window_body_indent_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_body_spacing_test.rs"]
mod window_body_spacing_test;
#[path = "window_agent_review.rs"]
pub(crate) mod window_agent_review;
#[path = "window_candidate_activity.rs"]
mod window_candidate_activity;
#[path = "window_agent_loop.rs"]
mod window_agent_loop;
use window_agent_review::AGENT_APPLY_MESSAGE;
#[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
pub(crate) fn take_openai_edit_test_port() -> Option<u16> {
    window_model_agent_test::take_openai_loopback_port()
}
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_model_agent_test.rs"]
pub(crate) mod window_model_agent_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_split_table_test.rs"]
mod window_split_table_test;
/// Window classes are per process: tests that create the editor window hold this so two of them
/// never register the class at once.
#[cfg(test)]
pub(crate) static TEST_WINDOW_CLASS: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_tabs_test.rs"]
mod window_tabs_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_test_state.rs"]
pub(crate) mod window_test_state;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_microsoft_ime_gate.rs"]
mod window_microsoft_ime_gate;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_n024_connection_test.rs"]
mod window_n024_connection_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_pdf_copy_test.rs"]
mod window_pdf_copy_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_table_conversion_test.rs"]
mod window_table_conversion_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_point_memo_test.rs"]
mod window_point_memo_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_input_field_test.rs"]
mod window_input_field_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_bookmark_test.rs"]
mod window_bookmark_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_inherited_story_test.rs"]
mod window_inherited_story_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_footnote_test.rs"]
mod window_footnote_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_hangul_dialogs_test.rs"]
mod window_hangul_dialogs_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) use window_tabs_test::on_test_desktop;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) fn with_test_editor_window(exercise: impl FnOnce(HWND)) {
    let window = Window::create().unwrap();
    unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
    window.draw_initial_frame().unwrap();
    exercise(window.hwnd);
}
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_body_span_paste_test.rs"]
mod body_span_paste_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_word_delete_test.rs"]
mod word_delete_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_g019_test.rs"]
mod g019_test;
use windows::core::{Error, HRESULT, PCWSTR, Result, w};

use crate::{
    accessibility::PageAccessibility,
    agent_review::{AgentToolCall, REPLACE_BODY_TOOL, WindowAgentReview},
    auto_recovery::{AutoRecovery, RecoveryUpdate},
    chat_record::ChatRecording,
    clipboard::{ClipboardCommand, WindowsClipboard},
    comparison_text::{comparison_targets, comparison_text},
    document_menu::{MenuCommand, install_document_menu, populate_recent_menu, recent_menu_index},
    file_dialog,
    find_dialog::{FindDialog, FindDialogEvent, FindDialogMode, FindDirection, FindScope},
    image_file_dialog::open_png,
    insert_table_dialog::insert_table_options,
    launch_arguments::{LaunchArguments, parse_launch_arguments},
    macro_dialog::{MacroDialogInput, read_basic_draft_variables, read_macro_definition, read_macro_recipe, read_template_recipe},
    macro_library_dialog::{MacroLibraryAction, show_macro_library},
    model_dialog::{
        ApprovedModelRequest, confirm_cell_macro_edit, confirm_form_copy, confirm_macro_edit, confirm_model_request, confirm_section_macro_edit,
        show_document_comparison, show_model_response,
    },
    model_job::{ModelJob, ModelOutput, delete_saved_key, load_saved_key, provider_label, remember_key},
    model_session::{ModelCompletion, ModelSession},
    n_up::NUpMode,
    page::{PageDirection, Sheet, View},
    page_setup_dialog::edit_page_setup,
    picture_input::{inline_dimensions, read_png},
    pointer::ClientPoint,
    preview::{TextDrag, CharacterCommand, Preview},
    print_dialog::{select_printer, select_printer_with_order},
    print_preview::{PreviewOutcome, show_preview},
    print_sink::{PrintScale, QueuedPrintJob},
    print_workflow::{PageOrder, PrintWorkflowError, start_print_preview, start_print_with_options},
    profile_directory::{ProfileArea, ProfileDirectory, ProfileError},
    recent_documents::RecentDocuments,
    recovery_manager::{RecoverySelection, show_recovery_manager},
    recovery_prompt::{RecoveryPromptError, startup_draft},
    reference_review_dialog::{confirm_excel_reference_transfer, confirm_pdf_reference_transfer, confirm_reference_transfer, confirm_word_reference_transfer},
    reference_selection_dialog::SelectedReference,
    render::{DrawnCaret, Frame, Renderer, TextCaret},
    selection::Direction,
    story_dialog::edit_story_text,
    tsf::{CaretRect, TSF_UPDATE_MESSAGE, TsfSession},
    workspace_chat_view::show_workspace_chat,
    workspace_dialog::show_workspace_dialog,
    workspace_session::{MacroLibraryObservation, WorkspaceSession},
};

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_cell_find_test.rs"]
mod cell_find_test;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_comparison_test.rs"]
mod comparison_test;
#[path = "window_history_comparison.rs"]
mod history_comparison;
#[path = "window_history_summary.rs"]
mod window_history_summary;
#[path = "window_google_account.rs"]
mod window_google_account;
#[path = "window_chatgpt_account.rs"]
mod window_chatgpt_account;

const WINDOW_CLASS: PCWSTR = w!("JueonyNativeWindow");
// Button and modifier flags in the low word of the mouse message's WPARAM.
const MK_LBUTTON: usize = 0x0001;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    static BEFORE_MIXED_RESTORE_PUBLICATION: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}
const MK_SHIFT: usize = 0x0004;
const MK_CONTROL: usize = 0x0008;
const PREVIOUS_KEY_STATE: isize = 1 << 30;
const PRINT_POLL_TIMER: usize = 1;
const RECOVERY_TIMER: usize = 2;
const BACKGROUND_SAVE_TIMER: usize = 0x4A57_2B10;
const BODY_DRAG_EDGE_TIMER: usize = 4;
const BODY_DRAG_EDGE_INTERVAL_MS: u32 = 55;
const BODY_DRAG_EDGE_INSET: f32 = 18.0;
const RECOVERY_FAILED: &str = "자동 복구본을 저장하지 못했습니다.";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FileCommand {
    ImportDocxCopy,
    ImportPdfCopy,
    ImportPdfOcrCopy,
    New,
    Open,
    NewTab,
    OpenInNewTab,
    CloseTab,
    OpenRecent(usize),
    Save,
    SaveNew,
    SavePasswordCopy,
    ExportReviewBundle,
    OpenReviewBundle,
    OpenReviewBundleAttachment,
    ArchiveReviewBundle,
    FillBodyFormFields,
    BusinessTemplates,
    PageSetup,
    AllSectionsPageSetup,
    SectionRangePageSetup,
    RemoveEmptySection,
    RemoveBodyPage,
    HideBodyPage,
    CaptureBodyPageText,
    PasteBodyPageText,
    PasteBodyPagePaper,
    PasteBodyPageWeight,
    CaptureInlinePng,
    PasteInlinePng,
    CapturePngBodyPage,
    AppendPngBodyPage,
    SectionPngBackground,
    SectionLineNumbers,
    SectionPageBorderPolicy,

    SectionColumnsDialog,
    SectionMasterLine,
    SectionMasterPosition,
    SectionPageGradient(Option<jueony_editor_native::BackgroundParity>),
    SectionSolidBackground(Option<jueony_editor_native::BackgroundParity>),
    InsertPng,
    InsertEquation,
    InsertSymbol,
    InsertCalendarStamp,
    InsertCalendarStampNow,
    InsertCalendarCode,
    InsertTable,
    ExportPdf,
    Print(NUpMode),
    PrintFit,
    PrintOrdered(NUpMode),
    PrintPreview,
    Recover,
    AutoRecoverySettings,
    ChatHistory,
    MacroReplace,
    CompareBody,
    MacroLibrary,
    AddFootnote,
    AddEndnote,
    EditBodyNote(BodyNoteKind),
    MoveBodyNote { kind: BodyNoteKind, forward: bool },
    RenameBodyBookmark,
    DeleteBodyBookmark,
    AddBodyBookmark,
    NavigateBookmark(crate::preview::BookmarkNavigation),
    EditBodyInputField,
    DeleteBodyMemo,
    FindBodyMemo,
    MoveBodyMemo { forward: bool },
    EditStory(HeaderFooterKind),
    EditObjectCaption,
    EditFirstTableCaption,
    EditTextBox,
    ResizePicture,
    DeletePicture,
    InspectEquation,
    EditEquation,
    DeleteEquation,
    InspectRectangle,
    /// 개체 속성 of the chosen drawing objects, pictures, groups or equations.
    ObjectProperties,
    /// 개체 속성 of the chosen OLE object.
    OleObjectProperties,
    CreateStory(HeaderFooterKind),
    /// 머리말/꼬리말 (Ctrl+N,H): 만들 자리에 이미 있으면 그것을 편집한다.
    HeaderFooterDialog,
    DeleteStory(HeaderFooterKind),
    FormatStory(HeaderFooterKind, StoryFormat),
    Close,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StoryFormat {
    Center,
    Bold,
}

#[path = "window_clip_piece.rs"]
mod window_clip_piece;
#[path = "window_edit_clipboard.rs"]
mod window_edit_clipboard;

#[path = "window_shortcut_keys.rs"]
mod window_shortcut_keys;
use window_shortcut_keys::{body_select_all_shortcut, body_selection_edge_key, cell_view_arrow, character_shortcut, file_shortcut, find_shortcut, model_shortcut, page_break_shortcut, page_shortcut, word_delete_direction};

#[path = "window_find.rs"]
mod window_find;

#[path = "window_chat_history.rs"]
mod window_chat_history;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ModelCommand {
    Prompt,
    LocalPrompt,
    LocalConnectionCheck,
    ReadSeed,
    ReadSeedParagraph,
    ReviewReadParagraph,
    EditReadParagraph,
    EditLocalReadParagraph,
    Rewrite,
    BodyCandidates,
    ReadSuggestion { retry: bool },
    BodyDraft,
    LayoutAudit,
    LocalLayoutAudit,
    LocalCombinedLayoutAudit,
    LocalCellRead,
    LocalBodyRead,
    CombinedLayoutAudit,
    WithReference,
    CitationRewrite,
    Bookmark,
    BookmarkRename,
    BookmarkDelete,
    SplitPrimary,
    RectangleMerge,
    AssignTitles,
    RepeatTitles,
    /// G047·G048·G049: a locally selected HWPX table geometry change.
    TableGeometry(crate::agent_review::agent_table_geometry::TableGeometryKind),
    TablePageBreak,
    JoinTables,
    CellAlignment,
    CellBold,
    CellPadding,
    RowHeight,
    CellWidth,
    InsertRepeatedBodyRow,
    InsertVerticalMergeRow,
    InsertFirstRepeatedTitleRow,
    InsertLastRepeatedTitleRow,
    InsertSimpleRow,
    DeleteRepeatedBodyRow,
    DeleteVerticalMergeRow,
    DeleteEmptyFirstTitleRow,
    DeleteEmptyLastTitleRow,
    DeleteEmptyRow,
    DeleteEmptyColumn,
    InsertSimpleColumn,
    FormulaFill,
    StoredSum,
    StoredFormulaEdit,
    CopyFill,
    MonthFill,
    DateIntervalFill,
    SectionTabs,
    SectionPaper,
    SectionLayout(crate::agent_review::section_layout::SectionLayoutKind),
    SectionMerge,
    RemoveEmptySection,
    PageHide,
    SectionBreak,
    SectionColumns,
    PositionedNestedCaption(crate::preview::nested_table_read::NestedCaptionCommand),
    NestedCellText,
    /// G132: true splits one merged nested cell, false merges selected cells in one nested row.
    NestedSpan(bool),
    TableRowSplit,
    LineNumbers,
    SolidBackground,
    MasterLine { delete: bool },
    HeaderFooterAlignment,
    HeaderFooterBold,
    HeaderFooterCreation(HeaderFooterKind),
    HeaderFooterDeletion(HeaderFooterKind),
    HeaderFooterText,
    StyleRename,
    StyleCreate,
    BlankTable,
    BodyParagraphInsert,
    NextStyle,
    ApplyStyle,
    BasicListCreate { bullet: bool },
    ChangeStoredList,
    BodyWeight,
    BodyParagraphFormat,
    ParagraphOutline,
    NumberingClone,
    Subdivision { rows: u16, columns: u16 },
    BoundedSubdivision,
    ChosenSubdivision,
    ReplacePrimary,
    SimpleCellText,
    SimpleCellTextWithExcel,
    ReplacePrimaryChar,
}

#[path = "window_recent_documents.rs"]
mod window_recent_documents;

#[path = "window_model_keys.rs"]
mod window_model_keys;

#[path = "window_view_profile.rs"]
mod window_view_profile;

#[path = "window_workspaces.rs"]
mod window_workspaces;

#[path = "window_header_footer_agent.rs"]
mod window_header_footer_agent;

#[path = "window_body_input_field.rs"]
mod window_body_input_field;

#[path = "window_hidden_comment.rs"]
mod window_hidden_comment;

#[path = "window_story_screens.rs"]
mod window_story_screens;
#[path = "window_typed_recovery.rs"]
mod window_typed_recovery;
#[path = "window_note_screens.rs"]
mod window_note_screens;

#[path = "window_text_boxes.rs"]
mod window_text_boxes;

#[path = "window_print_output.rs"]
mod window_print_output;

#[path = "window_xml_form.rs"]
mod window_xml_form;

#[path = "window_reading.rs"]
mod window_reading;

#[path = "window_mail_merge_output.rs"]
mod window_mail_merge_output;

#[path = "window_cell_looks.rs"]
mod window_cell_looks;

#[path = "window_object_caption.rs"]
mod window_object_caption;

struct ModelPreferences {
    provider: ProviderId,
    model: String,
    key: Arc<ApiKey>,
}

#[derive(Clone, Default)]
struct FindInputs {
    query: String,
    replacement: String,
    scope: FindScope,
    last_search: Option<(jueony_editor_native::DocumentId, FindDirection)>,
}

#[derive(Clone, Copy)]
struct FindPrefix {
    epoch: u64,
    version: DocumentVersion,
    time: u32,
    started: Instant,
    suffix: Option<u16>,
}

struct SeedFollowup {
    request: usize,
    seed: jueony_editor_native::document_read_seed::ApprovedReadSeed,
    scope: jueony_editor_native::document_read_seed::ReadSeedScope,
    section: usize,
    suggested: Option<jueony_editor_native::Paragraph>,
    source: (std::path::PathBuf, jueony_editor_native::view_preferences::DocumentContentFingerprint),
}

struct ReadParagraphScope {
    scope: jueony_editor_native::document_read_seed::ReadSeedScope,
    editor: std::sync::Arc<()>,
    range: jueony_editor_native::TextRange,
    reviewed_range: Option<jueony_editor_native::TextRange>,
    source: (std::path::PathBuf, jueony_editor_native::view_preferences::DocumentContentFingerprint),
}

struct ReadParagraphProof(ReadParagraphScope);

struct ReferenceTabScope {
    profile: PathBuf,
    workspace: jueony_editor_native::workspaces::WorkspaceId,
    document: jueony_editor_native::DocumentId,
    editor: Arc<()>,
}

struct ReadSuggestionScope {
    tab: Option<crate::document_tabs::DocumentTabId>,
    workspace: Option<(PathBuf, Option<crate::model_job::BodyDraftGeneration>)>,
}

pub(crate) struct LocalSelectionSummaryScope {
    tab: crate::document_tabs::DocumentTabId,
    tab_epoch: u64,
    selection: LocalSummarySelection,
    environment: crate::preview::agent_layout_audit::LayoutAuditEnvironment,
    policy: crate::preview::agent_layout_audit::LayoutAuditPolicy,
}

enum LocalSummarySelection {
    Cell(crate::preview::LocalCellReadTarget),
    Body(DocumentVersion, jueony_editor_native::TextRange),
}

pub(crate) type LocalConnectionScope = (
    Option<crate::document_tabs::DocumentTabId>, u64, Option<(Option<WorkspaceId>, u64)>,
);

#[derive(Clone, Copy, PartialEq)]
struct GroupPaintFrame {
    tab: crate::document_tabs::DocumentTabId,
    version: DocumentVersion,
    page: u32,
    view: View,
    viewport: (u32, u32, u32, u32, i32),
}

impl GroupPaintFrame {
    fn keeps_direct_group_visible(
        self, previous: Self, preview: &Preview, bounds: jueony_editor_native::PageRect,
    ) -> bool {
        let (width, height, dpi, tabs, left) = self.viewport;
        let (_, _, previous_dpi, previous_tabs, previous_left) = previous.viewport;
        if self.tab != previous.tab || self.version != previous.version || self.page != previous.page
            || self.view != previous.view || (dpi, tabs, left) != (previous_dpi, previous_tabs, previous_left)
        {
            return false;
        }
        let Some(height) = height.checked_sub(tabs) else { return false; };
        let scale = 96.0 / dpi as f32;
        let (width, height) = (width as f32 * scale, height as f32 * scale);
        let page = self.view.page(width, height, preview.sheet());
        let x = page.left + bounds.x as f32 * page.zoom;
        let y = page.top + bounds.y as f32 * page.zoom;
        let right = x + bounds.width as f32 * page.zoom;
        let bottom = y + bounds.height as f32 * page.zoom;
        x >= page.left.max(0.0) && y >= page.top.max(0.0)
            && right <= page.right.min(width) && bottom <= page.bottom.min(height - crate::hangul_chrome::bottom_height())
            && x < right && y < bottom
    }
}

use jueony_editor_native::GroupTextHit;

#[derive(Clone)]
struct GroupTextHighlight {
    frame: GroupPaintFrame,
    point: (f64, f64),
    hit: GroupTextHit,
    root_selected: bool,
}

impl GroupTextHighlight {
    fn bounds(&self) -> Option<jueony_editor_native::PageRect> {
        match &self.hit {
            GroupTextHit::Direct(hit) if self.root_selected => hit.root_bounds,
            GroupTextHit::Direct(hit) => Some(hit.bounds),
            GroupTextHit::Nested(hit) => Some(hit.bounds),
        }
    }
}
struct WindowState {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    synthetic_connection: RefCell<Option<window_n024_connection_test::PendingConnection>>,
    renderer: RefCell<Renderer>,
    preview: RefCell<Preview>,
    body_page_text: Cell<Option<window_body_page_text::CapturedBodyPageText>>,
    inline_png: Cell<Option<window_inline_png_copy::CapturedInlinePng>>,
    png_capture_scope: Cell<Option<window_inline_png_copy::PngTabScope>>,
    png_tab_scope: RefCell<std::collections::HashMap<crate::document_tabs::DocumentTabId, window_inline_png_copy::PngTabScope>>,
    reference_tab_scope: RefCell<std::collections::HashMap<crate::document_tabs::DocumentTabId, ReferenceTabScope>>,
    png_body_page: Cell<Option<window_inline_png_copy::CapturedInlinePng>>,
    accessibility: RefCell<Option<PageAccessibility>>,
    accessible_version: Cell<Option<(DocumentVersion, u32)>>,
    tsf: RefCell<Option<TsfSession>>,
    tsf_attaching: Cell<bool>,
    tsf_attach_lost_focus: Cell<bool>,
    tsf_restore_on_focus: Cell<bool>,
    view: Cell<View>,
    startup_view: Cell<View>,
    cell_block_enter_held: Cell<bool>,
    tabs: RefCell<Option<WindowTabs>>,
    tab_height: Cell<u32>,
    chrome: window_chrome::Chrome,
    chat_pane: window_chat_pane::ChatPane,
    split_view: window_split_view::SplitView,
    task_panes: window_task_panes::TaskPanes,
    tool_rows: window_tool_rows::ToolRows,
    own_keyboard: window_own_keyboard::OwnKeyboard,
    view_profile: RefCell<Option<ProfileDirectory>>,
    document_protection: Cell<document_tab_session::TabProtection>,
    document_view: RefCell<Option<DocumentViewBinding>>,
    first_frame: Cell<bool>,
    dropping_window: Cell<bool>,
    paint_error: Cell<Option<HRESULT>>,
    user_style_shortcuts: RefCell<Option<jueony_editor_native::user_style_shortcuts::UserStyleShortcuts>>,
    file_prompt: Cell<bool>,
    /// 숨은 설명's editing screen, while it is open: the document waiting aside and the comment.
    hidden_comment_screen: RefCell<Option<window_hidden_comment::HiddenCommentScreen>>,
    /// The last 숨은 설명 screen closed with a change, opened again when that change is undone.
    hidden_comment_closed: RefCell<Vec<window_hidden_comment::ClosedHiddenCommentScreen>>,
    /// A 숨은 설명 screen undo left with redo steps of its own (redo goes back into it).
    hidden_comment_left: RefCell<Vec<window_hidden_comment::LeftHiddenCommentScreen>>,
    /// The section the 바탕쪽 commands work on: it may go on with the 바탕쪽 of a section before it.
    master_section: Cell<usize>,
    page_number_prefix: RefCell<Option<window_page_number_position::PageNumberPrefix>>,
    page_number_prefix_key_held: Cell<bool>,
    calendar_prefix: Cell<Option<window_calendar_stamp::CalendarPrefix>>,
    group_paint_frame: Cell<Option<GroupPaintFrame>>,
    group_text_highlight: RefCell<Option<GroupTextHighlight>>,
    /// 매크로 정의 in progress: the slot being recorded and what it has so far.
    key_macro: RefCell<Option<(usize, crate::keyboard_macro::MacroSlot)>>,
    /// 일시 중지 of the macro being defined, and the macro being run.
    key_macro_paused: Cell<bool>,
    macro_run: RefCell<Option<window_macro_run::MacroRun>>,
    rectangle_caret: Cell<Option<crate::render::SelectedTextBoxFrame>>,
    rectangle_caret_acp: Cell<u32>,
    rectangle_caret_undo: Cell<Option<(crate::render::SelectedTextBoxFrame, DocumentVersion, u32)>>,
    story_writes_suspended: Rc<Cell<bool>>,
    rectangle_caret_painted: Cell<bool>,
    cell_endnote_read: RefCell<Option<window_document_view::CellEndnoteReadRequest>>,
    text_drag: Cell<Option<TextDrag>>,
    body_drag_edge: Cell<Option<LPARAM>>,
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    scripted_paste: Cell<Option<&'static str>>,
    find_dialog: RefCell<Option<FindDialog>>,
    find_inputs: RefCell<FindInputs>,
    find_prefix: Cell<Option<FindPrefix>>,
    /// 전체 화면 (Ctrl+G,Z): where the window was and the floating 전체 화면 닫기 button.
    full_screen: RefCell<Option<window_view_keys::FullScreen>>,
    /// 글자판 보기 (Alt+F1): the floating keyboard view, if open.
    keyboard_view: Cell<Option<HWND>>,
    recent_menu: Cell<Option<HMENU>>,
    recent_profile: RefCell<Option<ProfileDirectory>>,
    recent_paths: RefCell<Vec<PathBuf>>,
    print_job: RefCell<Option<JoinHandle<std::result::Result<QueuedPrintJob, PrintWorkflowError>>>>,
    /// 저장하기 may go on in the background while this is set.
    background_save_wanted: Cell<bool>,
    recovery: RefCell<Option<AutoRecovery>>,
    recovery_catalog: RefCell<Option<ProfileDirectory>>,
    auto_recovery_schedule: Cell<AutoRecoverySchedule>,
    model_preferences: RefCell<Vec<ModelPreferences>>,
    last_provider: Cell<ProviderId>,
    model_session: ModelSession,
    provider_failure: RefCell<Option<window_model_completion::ProviderFailureDetails>>,
    reference_search_return: RefCell<Option<ReferenceSearchReturn>>,
    candidate_activity: RefCell<Option<window_candidate_activity::CandidateActivity>>,
    read_suggestion_scope: RefCell<Option<ReadSuggestionScope>>,
    seed_followup: RefCell<Option<SeedFollowup>>,
    pending_read_paragraph: RefCell<Option<(usize, ReadParagraphScope)>>,
    read_paragraph_proof: RefCell<Option<ReadParagraphProof>>,
    approved_local_summary: RefCell<Option<(LocalSelectionSummaryScope, jueony_editor_native::model_runtime::GenerationOutcome)>>,
    manual_model: RefCell<Option<window_manual_macro_model::PendingManualModel>>,
    /// G087: an approved request for the agent to choose one saved recipe.
    agent_recipe: RefCell<Option<window_agent_recipe::PendingAgentRecipe>>,
    pending_form_suggestions: RefCell<Option<window_body_form_fields::PendingFormSuggestions>>,
    manual_model_tab_epoch: Cell<u64>,
    agent_loop: RefCell<window_agent_loop::AgentLoopSlot>,
}

struct ReferenceSearchReturn {
    source_tab: crate::document_tabs::DocumentTabId,
    source_version: DocumentVersion,
    request_tab: crate::document_tabs::DocumentTabId,
    request_version: DocumentVersion,
    profile: PathBuf,
    source: jueony_editor_native::workspaces::LinkedOriginal,
    command: ModelCommand,
    provider: Option<ProviderId>,
}

struct Window {
    hwnd: HWND,
    instance: HINSTANCE,
    state: Box<WindowState>,
}

#[cfg(test)]
pub(crate) fn verify_recovered_tab_first_save(
    draft: crate::recovery_prompt::ClaimedRecoveryDraft, output: &std::path::Path, expected: &str,
) {
    let format = draft.format();
    let window = Window::create().unwrap();
    let state = &window.state;
    let hwnd = window.hwnd;
    state.enable_document_tabs(hwnd).unwrap();
    assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
    let original = state.active_document_tab().unwrap();
    let version = state.preview.borrow().document_version();

    state.restore_recovery_document_tab(hwnd, draft);
    let recovered = state.active_document_tab().unwrap();
    assert_ne!(recovered, original);
    {
        let preview = state.preview.borrow();
        assert!(preview.file_path().is_none());
        assert!(preview.has_unsaved_changes());
        assert_eq!(preview.text_snapshot().unwrap().text, expected);
    }
    state.cycle_document_tab(hwnd, true);
    assert_eq!(state.active_document_tab(), Some(original));
    {
        let preview = state.preview.borrow();
        assert_eq!(preview.document_version(), version);
        assert!(preview.has_unsaved_changes());
        assert_eq!(preview.text_snapshot().unwrap().text, "X");
    }
    state.cycle_document_tab(hwnd, false);
    assert_eq!(state.active_document_tab(), Some(recovered));

    let session = state.document_file_session();
    let (save_format, save_version) = session.save_dialog_target(false).unwrap();
    assert_eq!(save_format, format);
    assert!(matches!(
        session.save_first_if_current(Some(recovered), save_version, output.to_owned()),
        Some(Ok(window_document_view::FileSaveOutcome::Written))
    ));
    let preview = state.preview.borrow();
    assert_eq!(preview.file_path(), Some(output));
    assert!(!preview.has_unsaved_changes());
    drop(preview);
    let mut reopened = jueony_editor_native::open();
    let reopened_version = reopened.open_file(output.to_owned()).unwrap();
    assert_eq!(reopened.paragraph(reopened_version, jueony_editor_native::Paragraph { section: 0, index: 0 }), Ok(expected));
}

#[path = "window_message_dispatch.rs"]
mod window_message_dispatch;

pub fn run(launch: LaunchArguments) -> Result<()> {
    configure_dpi()?;
    // 금칙 문자 설정 before the first document is laid out on this thread.
    crate::phrases::apply_line_break_rules();
    window_object_looks::load_new_object_look();
    let window = Window::start(launch, Window::draw_initial_frame)?;
    unsafe {
        let mut message = MSG::default();
        loop {
            match GetMessageW(&mut message, None, 0, 0).0 {
                -1 => return Err(Error::from_thread()),
                0 => return Ok(()),
                _ => window.dispatch_message(&message),
            }
        }
    }
}

#[path = "window_read_only_section.rs"]
mod window_read_only_section;

#[path = "window_key_input.rs"]
mod window_key_input;

#[path = "window_key_macro.rs"]
mod window_key_macro;
#[path = "window_macro_run.rs"]
mod window_macro_run;
#[path = "window_security.rs"]
mod window_security;
#[path = "window_privacy_protection.rs"]
mod window_privacy_protection;
#[path = "window_shift_space.rs"]
mod window_shift_space;

#[path = "window_hangul_file.rs"]
mod window_hangul_file;
#[path = "window_output_commands.rs"]
mod window_output_commands;

#[path = "window_document_audit.rs"]
mod window_document_audit;

#[path = "window_document_open.rs"]
mod window_document_open;
#[path = "window_office_formats.rs"]
mod window_office_formats;
#[path = "window_send.rs"]
mod window_send;

fn independent_section_selection_menu(command: MenuCommand) -> bool {
    use MenuCommand::*;
    matches!(command,
        New | NewWindow | DocumentInfo | DocumentMadang | StartAssistant | PrintWatermark | SavePagesAsPictures | SaveSettings | HelpPages | AboutJueony | Open | NewTab | OpenInNewTab | CloseTab | Close | Save | SaveAs | SaveBlock | SaveHangul97 | SavePhoneCopy | ConvertPdf | ConvertPictures | SavePasswordCopy | ProtectOriginal | ChangeDocumentPassword | UnlockWriting | SaveDistribution
        | EditDistribution | ChangeDistributionPassword | DocumentSecurityLevel | MacroSecurityLevel | DocumentMacros
        | ExportPdf | SendLetter | SendBrowser | SendWebFolder
        | ExportReviewBundle | OpenReviewBundle | OpenReviewBundleAttachment | ArchiveReviewBundle
        | FillBodyFormFields | BusinessTemplates | Print | PrintFit | PrintOrdered | PrintTwoUp | PrintFourUp | PrintPreview
        | Find | PreviousPage | NextPage | FitPage | FitWidth | ActualSize | SetZoomPercent
        | SaveStartupView | ResetStartupView | ExportStartupView | ImportStartupView | DocumentFocusView | AutoRecoverySettings | NewDocumentPaperDefaults
        | NewDocumentFontDefaults | ExportNewDocumentDefaults | ImportNewDocumentDefaults
        | ManageCommonSnippets | ExportCommonSnippets | ImportCommonSnippets
        | Workspaces | WorkspaceChat | WorkspaceNavigationPane | WorkspaceChatPane
        | FindBodyBookmark | PreviousBodyBookmark | NextBodyBookmark | BackBodyBookmark | ForwardBodyBookmark
        | FindBodyMemo | PreviousBodyMemo | NextBodyMemo | PreviousFootnote | NextFootnote
        | PreviousEndnote | NextEndnote | AuditCells | CompareBody
        | ScrollLineUp | ScrollLineDown | RecalcPageCount
        | ZoomIn | ZoomOut | NextDocumentTab | PreviousDocumentTab | ShowShortcutMatrix | ShowHangulCommandMap
        | ToggleBasicToolbar | ToggleFormatToolbar | CustomizeToolbars
        | NextSplitPane | ZoomLock | PagesSingle | PagesTwo | PagesFacing | PagesGrid | PagesAuto
        | ToggleHorizontalScrollBar | ToggleVerticalScrollBar | ToggleHorizontalRuler | ToggleVerticalRuler
        | PaneOutline | PanePages | PaneClipboard | PaneStyles | PaneBookmarks | PaneObjects | PaneQuickRun | PaneDictionary | PaneSide
        | HanjaReadingSettings | ToggleUserToolbar | ToggleAutoKeyboard | OptionalModules
        | ShowProductLicense | ShowThirdPartyNotices | ShowEngineNotices | ShowSvg2PdfNotices
        | ShowRustCrateNotices | ShowRustLibraryNotices
        | FullScreen | MinimizeAllWindows | RunPresentation | HanjaDictionary | HancomDictionary | Thesaurus
        | ShowKeyboardLayout | ChangeKeyboardLayout
    )
}

#[cfg(test)]
#[test]
fn section_selection_keeps_independent_menu_commands_available() {
    use MenuCommand::*;
    assert_eq!(SavePasswordCopy as u16, 1851);
    for command in [SavePasswordCopy, WorkspaceNavigationPane, WorkspaceChatPane, DocumentFocusView,
        Print, PrintOrdered, PrintTwoUp, PrintFourUp, PrintPreview, Find, NextPage, FitWidth]
    {
        assert!(independent_section_selection_menu(command), "{command:?}");
    }
    for command in [Cut, Paste, PasteBodyPageText, ParagraphSpacingAfter, Bold, Replace] {
        assert!(!independent_section_selection_menu(command), "{command:?}");
    }
}

#[path = "window_group_highlight.rs"]
mod window_group_highlight;

#[path = "window_annotations.rs"]
mod window_annotations;
#[path = "window_forms.rs"]
mod window_forms;

fn configure_dpi() -> Result<()> {
    match unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) } {
        // An executable manifest or an earlier call can configure process DPI first.
        Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => Ok(()),
        result => result,
    }
}

impl Window {
    fn start(launch: LaunchArguments, draw_first_frame: impl FnOnce(&Self) -> Result<()>) -> Result<Self> {
        let window = Self::create()?;
        let state = &window.state;
        let hwnd = window.hwnd;
        state.recent_profile.replace(ProfileDirectory::for_current_user(ProfileArea::RecentDocuments).ok());
        if let Ok(profile) = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences) {
            state.load_view_profile(profile);
        }
        if let Err(error) = state.enable_document_tabs(hwnd) {
            state.set_notice(hwnd, error.to_string());
        }
        crate::screen_fit::fit_startup_window(hwnd, dpi(hwnd));
        let maximized = state.restore_window_placement(hwnd);
        let show = if maximized { windows::Win32::UI::WindowsAndMessaging::SW_SHOWMAXIMIZED } else { SW_SHOW };
        unsafe { let _ = ShowWindow(hwnd, show); }
        // Keep the window and its services inside startup until the first frame succeeds.
        draw_first_frame(&window)?;
        let plain = matches!(launch, LaunchArguments::Blank);
        window.open_initial_document(launch);
        state.restore_chat_pane_view(hwnd);
        state.restore_workspace_pane(hwnd);
        crate::view_layout::restore_arrangement();
        state.restore_tool_rows(hwnd);
        state.restore_task_panes(hwnd);
        if plain {
            state.run_start_setting(hwnd);
        }
        Ok(window)
    }

    fn open_initial_document(&self, launch: LaunchArguments) {
        match launch {
            LaunchArguments::Blank => {
                self.state.restore_on_startup(self.hwnd);
                self.state.offer_start_assistant(self.hwnd);
            }
            LaunchArguments::NewWindow => self.state.start_new_window(self.hwnd),
            LaunchArguments::Open(path) => self.open_launch_document(path, None),
            LaunchArguments::OpenAt(path, place) => self.open_launch_document(path, Some(place)),
        }
    }

    /// The document named at launch; with a place (another window's 새 창으로), the caret goes there.
    fn open_launch_document(&self, path: PathBuf, place: Option<crate::launch_arguments::LaunchPlace>) {
        if let Ok(profile) = ProfileDirectory::for_current_user(ProfileArea::Recovery)
            .and_then(ProfileDirectory::scope_recovery)
        {
            self.state.start_recovery_timer(self.hwnd, profile);
        }
        let blank = self.state.preview.borrow().document_version().document;
        self.state.open_document_path(self.hwnd, path);
        if let Some(place) = place {
            if self.state.preview.borrow().document_version().document != blank {
                self.state.go_to_launch_place(self.hwnd, &place);
            }
        }
    }

    fn create() -> Result<Self> {
        Self::create_with_menu(install_document_menu)
    }

    fn create_with_menu(install_menu: impl FnOnce(HWND) -> Result<HMENU>) -> Result<Self> {
        let preview = Preview::new()
            .map_err(|error| Error::new(E_FAIL, format!("빈 문서를 준비할 수 없습니다. {error:?}")))?;
        let state = Box::new(WindowState {
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            synthetic_connection: RefCell::new(None),
            renderer: RefCell::new(Renderer::new()?),
            preview: RefCell::new(preview),
            body_page_text: Cell::new(None),
            inline_png: Cell::new(None),
            png_capture_scope: Cell::new(None),
            png_tab_scope: RefCell::new(std::collections::HashMap::new()),
            reference_tab_scope: RefCell::new(std::collections::HashMap::new()),
            png_body_page: Cell::new(None),
            accessibility: RefCell::new(None),
            accessible_version: Cell::new(None),
            tsf: RefCell::new(None),
            tsf_attaching: Cell::new(false),
            tsf_attach_lost_focus: Cell::new(false),
            tsf_restore_on_focus: Cell::new(false),
            view: Cell::new(View::fit()),
            startup_view: Cell::new(View::fit()),
            cell_block_enter_held: Cell::new(false),
            tabs: RefCell::new(None),
            tab_height: Cell::new(0),
            chrome: window_chrome::Chrome::default(),
            chat_pane: window_chat_pane::ChatPane::default(),
            split_view: Default::default(),
            task_panes: Default::default(),
            tool_rows: Default::default(),
            own_keyboard: Default::default(),
            view_profile: RefCell::new(None),
            document_protection: Cell::default(),
            document_view: RefCell::new(None),
            first_frame: Cell::new(false),
            dropping_window: Cell::new(false),
            paint_error: Cell::new(None),
            user_style_shortcuts: RefCell::new(None),
            file_prompt: Cell::new(false),
            hidden_comment_screen: RefCell::new(None),
            hidden_comment_closed: RefCell::new(Vec::new()),
            hidden_comment_left: RefCell::new(Vec::new()),
            master_section: Cell::new(0),
            page_number_prefix: RefCell::new(None),
            page_number_prefix_key_held: Cell::new(false),
            calendar_prefix: Cell::new(None),
            group_paint_frame: Cell::new(None),
            group_text_highlight: RefCell::new(None),
            key_macro: RefCell::new(None),
            key_macro_paused: Cell::new(false),
            macro_run: RefCell::new(None),
            rectangle_caret: Cell::new(None),
            rectangle_caret_acp: Cell::new(0),
            rectangle_caret_undo: Cell::new(None),
            story_writes_suspended: Rc::new(Cell::new(false)),
            rectangle_caret_painted: Cell::new(false),
            cell_endnote_read: RefCell::new(None),
            text_drag: Cell::new(None),
            body_drag_edge: Cell::new(None),
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            scripted_paste: Cell::new(None),
            find_dialog: RefCell::new(None),
            find_inputs: RefCell::new(FindInputs::default()),
            find_prefix: Cell::new(None),
            full_screen: RefCell::new(None),
            keyboard_view: Cell::new(None),
            recent_menu: Cell::new(None),
            recent_profile: RefCell::new(None),
            recent_paths: RefCell::new(Vec::new()),
            print_job: RefCell::new(None),
            background_save_wanted: Cell::new(false),
            recovery: RefCell::new(None),
            recovery_catalog: RefCell::new(None),
            auto_recovery_schedule: Cell::new(AutoRecoverySchedule::DEFAULT),
            model_preferences: RefCell::new(Vec::new()),
            last_provider: Cell::new(ProviderId::OpenAiResponses),
            model_session: ModelSession::default(),
            provider_failure: RefCell::new(None),
            reference_search_return: RefCell::new(None),
            candidate_activity: RefCell::new(None),
            read_suggestion_scope: RefCell::new(None),
            seed_followup: RefCell::new(None),
            pending_read_paragraph: RefCell::new(None),
            read_paragraph_proof: RefCell::new(None),
            approved_local_summary: RefCell::new(None),
            manual_model: RefCell::new(None),
            agent_recipe: RefCell::new(None),
            pending_form_suggestions: RefCell::new(None),
            manual_model_tab_epoch: Cell::new(0),
            agent_loop: RefCell::default(),
        });
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let class = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: WINDOW_CLASS,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                let error = Error::from_thread();
                // Another editor window of this process registered the identical class first; its
                // later UnregisterClassW fails harmlessly while this window still uses the class.
                if error.code() != windows::Win32::Foundation::ERROR_CLASS_ALREADY_EXISTS.to_hresult() {
                    return Err(error);
                }
            }
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                WINDOW_CLASS,
                w!("Jueony"),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                1050,
                820,
                None,
                None,
                Some(instance),
                Some((&raw const *state).cast::<c_void>()),
            );
            match hwnd {
                Ok(hwnd) => {
                    let window = Self { hwnd, instance, state };
                    let recent = install_menu(hwnd)?;
                    window.state.recent_menu.set(Some(recent));
                    window.state.attach_chrome(hwnd);
                    window.state.attach_tsf(hwnd);
                    window.state.accessibility.replace(PageAccessibility::attach(hwnd).ok());
                    Ok(window)
                }
                Err(error) => {
                    let _ = UnregisterClassW(WINDOW_CLASS, Some(instance));
                    Err(error)
                }
            }
        }
    }

    fn draw_initial_frame(&self) -> Result<()> {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
            let _ = UpdateWindow(self.hwnd);
        }
        if self.state.first_frame.get() {
            Ok(())
        } else {
            let code = self.state.paint_error.get().unwrap_or(E_FAIL);
            Err(Error::new(code, "Direct2D did not draw the initial page."))
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                self.state.dropping_window.set(true);
                let _ = DestroyWindow(self.hwnd);
            }
            let _ = UnregisterClassW(WINDOW_CLASS, Some(self.instance));
        }
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        // The owning Window retains this allocation through WM_NCDESTROY.
        let creation = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize) };
    }
    let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() };
    let Some(state) = state else {
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    };
    // 편집 화면 나누기 and 쪽 배열: the bars between panes, then the pane and page under a click.
    if matches!(message, WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE | WM_CAPTURECHANGED)
        && state.split_divider_input(hwnd, message, lparam)
    {
        return LRESULT(0);
    }
    if matches!(message, WM_LBUTTONDOWN | WM_RBUTTONDOWN | 0x0203) {
        state.point_at_view(hwnd, lparam);
    }

    if matches!(message, WM_KILLFOCUS | WM_CANCELMODE | WM_ENTERMENULOOP | WM_INITMENUPOPUP | WM_COMMAND
        | WM_CLOSE | WM_NCDESTROY | WM_LBUTTONDOWN | WM_MBUTTONDOWN | WM_RBUTTONDOWN | WM_IME_STARTCOMPOSITION)
    {
        state.find_prefix.set(None);
        state.cancel_page_number_prefix(hwnd);
        state.cancel_calendar_prefix();
        window_hangul_shortcuts::cancel_hangul_chord();
    }
    if state.group_highlight_blocks_input(message)
        && let Some(result) = state.route_group_highlight_input(hwnd, message, wparam, lparam)
    {
        return result;
    }

    match message {
        WM_NCCALCSIZE => {
            if let Some(result) = state.chrome_nccalcsize(hwnd, wparam, lparam) {
                return result;
            }
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
        WM_NCHITTEST => {
            if let Some(result) = state.chrome_nchittest(hwnd, lparam) {
                return result;
            }
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
        WM_ACTIVATE => {
            state.refresh_chrome();
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
        WM_PAINT => state.paint(hwnd),
        WM_SIZE => {
            if let Ok(preview) = state.preview.try_borrow() {
                preview.stage_mixed_objects_for_resize();
            }
            state.layout_chat_pane(hwnd);
        }
        WM_MOVE => invalidate(hwnd),
        // WM_GETMINMAXINFO arrives inside SetWindowPos, so these skip the shared post-message checks.
        message if crate::modal_activation::route_owner_message(hwnd, message, wparam, lparam) => return LRESULT(0),
        message if crate::screen_fit::route_owner_message(hwnd, message, wparam, lparam) => return LRESULT(0),
        WM_SETFOCUS => {
            if unsafe { GetFocus() } == hwnd && state.tsf_restore_on_focus.replace(false) {
                state.attach_tsf(hwnd);
            }
            state.update_tab_name();
            invalidate(hwnd);
        }
        WM_KILLFOCUS => {
            state.finish_own_keyboard(hwnd);
            state.page_number_prefix_key_held.set(false);
            state.cancel_shape_drawing(hwnd);
            state.cancel_object_mouse(hwnd);
            state.cancel_text_box_draw(hwnd);
            if state.tsf_attaching.get() {
                state.tsf_attach_lost_focus.set(true);
            }
            state.group_paint_frame.set(None);
            state.clear_group_text_highlight();
            state.clear_rectangle_caret();
            state.cancel_text_drag(hwnd);
            if let Ok(mut preview) = state.preview.try_borrow_mut() {
                preview.cancel_pending_input();
                preview.record_painted_object_owners(None);
                preview.clear_mixed_object_focus();
            }
            invalidate(hwnd);
        }
        WM_ERASEBKGND => return LRESULT(1),
        // 새 창으로 from another Jueony window: show the document when a tab here holds it.
        windows::Win32::UI::WindowsAndMessaging::WM_COPYDATA if window_hyperlink_history::is_link_request(lparam) =>
            return LRESULT(state.linked_document_request(hwnd, lparam)),
        message if message != 0 && message == window_hyperlink_history::show_linked_message() => state.show_linked_request(hwnd),
        WM_SETCURSOR if state.split_divider_cursor(hwnd, wparam, lparam) => return LRESULT(1),
        // 글상자 (Ctrl+N,B): a drag on the page draws the box; Esc gives up.
        WM_SETCURSOR if state.text_box_draw_cursor(hwnd, wparam, lparam) => return LRESULT(1),
        // A hand over a link a click would follow, as Hangul shows it.
        WM_SETCURSOR if state.link_cursor(hwnd, wparam, lparam) => return LRESULT(1),
        // Handles, objects that can be moved and the drawing tools.
        WM_SETCURSOR if state.object_cursor(hwnd, wparam, lparam) => return LRESULT(1),
        WM_SETCURSOR if state.table_pointer(hwnd, wparam, lparam) => return LRESULT(1),
        // Ctrl down or up shows or takes away the hand over an object's link at once (12-19).
        WM_KEYDOWN | windows::Win32::UI::WindowsAndMessaging::WM_KEYUP if state.refresh_link_pointer(hwnd, message, wparam, lparam) => {}
        // 글상자 연결: the next press names the box the text goes on in; Esc gives up.
        WM_LBUTTONDOWN if state.link_text_box_click(hwnd, lparam) => {}
        WM_KEYDOWN if wparam.0 == usize::from(windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE.0)
            && state.cancel_text_box_link(hwnd) => (),
        // A click beside the text box being edited goes back to the document first.
        WM_LBUTTONDOWN if state.leave_text_box_on_click(hwnd, lparam) => {}
        WM_LBUTTONDOWN if state.begin_drawn_text_box(hwnd, lparam) => {}
        WM_MOUSEMOVE if state.extend_drawn_text_box(hwnd, lparam) => {}
        WM_LBUTTONUP if state.end_drawn_text_box(hwnd, lparam) => {}
        WM_KEYDOWN if wparam.0 == usize::from(windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE.0)
            && state.cancel_text_box_draw(hwnd) => (),
        WM_CANCELMODE | WM_CAPTURECHANGED if window_draw_text_box::text_box_draw_mode() && {
            state.cancel_text_box_draw(hwnd);
            false
        } => {}
        // A memo box is typed in and a form object used or chosen where it is pressed.
        WM_LBUTTONDOWN if state.annotation_click(hwnd, wparam, lparam) => {}
        // A press on a 각주/미주 edits it there; one outside the note being edited leaves it.
        WM_LBUTTONDOWN if state.note_click(hwnd, wparam, lparam) => {}
        // 도형 그리기, and moving, resizing and turning chosen objects.
        WM_LBUTTONDOWN if state.begin_object_mouse(hwnd, wparam, lparam) => {}
        WM_MOUSEMOVE if state.move_object_mouse(hwnd, wparam, lparam) => {}
        WM_LBUTTONUP if state.end_object_mouse(hwnd, wparam, lparam) => {}
        // 개체 선택: a box drag chooses objects instead of placing the caret.
        WM_LBUTTONDOWN if state.begin_object_box(hwnd, lparam) => {}
        WM_LBUTTONUP if state.end_object_box(hwnd, lparam) => {}
        // A cell border dragged, and 표 그리기 and 표 지우개.
        WM_LBUTTONDOWN if state.begin_table_drag(hwnd, wparam, lparam) => {}
        WM_MOUSEMOVE if state.extend_table_drag(hwnd, lparam) => {}
        WM_LBUTTONUP if state.end_table_drag(hwnd, lparam) => {}
        WM_KEYDOWN if wparam.0 == usize::from(windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE.0) && state.end_table_tool(hwnd) => (),
        WM_CANCELMODE | WM_CAPTURECHANGED if window_table_ops::table_drag_active() && {
            state.drop_table_drag(hwnd);
            false
        } => {}
        WM_LBUTTONDOWN if {
            if state.clear_rectangle_caret() { invalidate(hwnd); }
            state.begin_text_drag(hwnd, wparam, lparam)
        } => {
            if wparam.0 & (MK_CONTROL | MK_SHIFT) == 0 {
                state.double_click_word(hwnd, lparam);
                state.arm_object_move(hwnd, wparam, lparam);
            }
        }
        WM_MOUSEMOVE if wparam.0 & MK_LBUTTON != 0 && state.extend_text_drag(hwnd, lparam) => {
            state.update_body_drag_edge(hwnd, lparam);
        }
        WM_MOUSEMOVE if wparam.0 & MK_LBUTTON == 0 && { state.hover_document(hwnd, lparam); false } => {}
        // WM_MOUSELEAVE: the hover tip goes with the pointer.
        0x02A3 if { window_pointer_drag::hide_document_tip(hwnd); false } => {}
        WM_LBUTTONUP if state.extend_text_drag(hwnd, lparam) => state.cancel_text_drag(hwnd),
        WM_CAPTURECHANGED => {
            state.drop_stroke(hwnd);
            state.cancel_object_mouse(hwnd);
            state.text_drag.set(None);
            state.stop_body_drag_edge(hwnd);
        }
        WM_CANCELMODE => {
            if state.clear_rectangle_caret() { invalidate(hwnd); }
            state.cancel_text_drag(hwnd);
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
        WM_DPICHANGED => {
            if let Ok(preview) = state.preview.try_borrow() {
                preview.record_painted_object_owners(None);
                preview.clear_mixed_object_focus();
            }
            let rect = unsafe { &*(lparam.0 as *const RECT) };
            let _ = unsafe {
                SetWindowPos(
                    hwnd,
                    None,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
            };
            state.layout_chat_pane(hwnd);
        }
        WM_MOUSEWHEEL if state.wheel_split_pane(hwnd, wparam, lparam) => {}
        WM_MOUSEWHEEL => state.wheel(hwnd, wparam),
        WM_CONTEXTMENU if state.equation_context_menu(hwnd, wparam, lparam)
            || state.picture_context_menu(hwnd, wparam, lparam)
            || state.text_box_read_context_menu(hwnd, wparam, lparam)
            || state.table_cell_size_context_menu(hwnd, wparam, lparam)
            || state.quick_context_menu(hwnd, wparam, lparam) => (),
        WM_KEYDOWN if state.annotation_key(hwnd, wparam) => (),
        WM_KEYDOWN if state.rectangle_caret_key(hwnd, wparam, lparam) => (),
        WM_CHAR if state.rectangle_caret.get().is_some() => state.rectangle_caret_character(hwnd, wparam, lparam),
        windows::Win32::UI::WindowsAndMessaging::WM_SYSKEYDOWN if state.rectangle_caret.get().is_some() =>
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        WM_KEYDOWN if state.read_only_section_key(hwnd, wparam, lparam) => (),
        windows::Win32::UI::WindowsAndMessaging::WM_SYSKEYDOWN
            if state.preview.try_borrow().is_ok_and(|preview| {
                preview.has_read_only_body_span() || preview.has_read_only_direct_objects()
            })
                && (window_special_input::special_character(message, wparam).is_some()
                    || (state.preview.try_borrow().is_ok_and(|preview| preview.has_read_only_direct_objects())
                        && (window_paragraph_measure::measure_shortcut(message, wparam).is_some()
                            || window_body_size::body_size_shortcut(message, wparam).is_some()
                            || window_body_size::body_script_shortcut(message, wparam)
                            || window_body_size::direct_body_format_shortcut(message, wparam).is_some()))
                    || window_paste_choice::paste_choice_shortcut(message, wparam)) => (),
        message if state.handle_special_input(hwnd, message, wparam, lparam) => (),
        message if state.handle_paste_choice(hwnd, message, wparam, lparam) => (),
        window_box_format::BOX_FORMAT => state.format_from_box(hwnd, wparam, lparam),
        message if state.handle_paragraph_measure(hwnd, message, wparam) => (),
        message if state.handle_body_size(hwnd, message, wparam) => (),
        message if state.handle_body_script(hwnd, message, wparam, lparam) => (),
        message if state.handle_direct_body_format(hwnd, message, wparam, lparam) => (),
        WM_KEYDOWN if state.handle_default_body_style(hwnd, wparam, lparam) => (),
        WM_KEYDOWN if state.key(hwnd, wparam, lparam) => (),
        WM_CHAR => state.character(hwnd, wparam),
        WM_INITMENUPOPUP if state.prepare_recent_menu(wparam, lparam) || state.prepare_edit_menu(hwnd, wparam) => (),
        WM_COMMAND if state.box_editor_command(hwnd, wparam, lparam) => (),
        WM_COMMAND if state.paste_button_command(hwnd, wparam, lparam) => (),
        WM_COMMAND if state.history_summary_command(hwnd, wparam, lparam) => (),
        WM_COMMAND if state.workspace_pane_command(hwnd, wparam, lparam) => (),
        WM_COMMAND if state.full_screen_button_command(hwnd, wparam, lparam) => (),
        WM_COMMAND if state.menu_command(hwnd, wparam, lparam) => (),
        WM_NOTIFY => {
            if let Some(result) = unsafe { state.workspace_tree_notification(hwnd, lparam) } {
                state.check_candidate_dispatch_target(None);
                return result;
            }
            if !unsafe { state.document_tab_notification(hwnd, wparam, lparam) }
                && !state.find_notification(hwnd, message, lparam)
            {
                return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
            }
        }
        TSF_UPDATE_MESSAGE => {
            // Zero is the existing explicit refresh used by the reference pane.
            if wparam.0 == 0 || state.tsf.try_borrow().ok().is_some_and(|slot| {
                slot.as_ref().is_some_and(|session| {
                    if !session.owns_update(wparam) {
                        return false;
                    }
                    if state.file_prompt.get() {
                        session.defer_modal_update();
                        return false;
                    }
                    true
                })
            }) {
                state.tsf_update(hwnd);
            }
        }
        AGENT_APPLY_MESSAGE => state.apply_queued_agent_review(hwnd, wparam.0),
        WM_CLOSE => {
            // 환경 설정 › 확인하고 끝내기.
            let asked = crate::phrases::preference(crate::phrases::CONFIRM_QUIT);
            if !asked || unsafe { MessageBoxW(Some(hwnd), w!("Jueony를 끝낼까요?"), w!("Jueony"), MB_YESNO | MB_ICONQUESTION) } == IDYES {
                state.run_file_command(hwnd, FileCommand::Close);
            }
        }
        WM_TIMER if wparam.0 == PRINT_POLL_TIMER => state.finish_print_if_ready(hwnd),
        WM_TIMER if wparam.0 == RECOVERY_TIMER => state.poll_auto_recovery(hwnd),
        WM_TIMER if wparam.0 == BACKGROUND_SAVE_TIMER => state.end_background_save(hwnd, false),
        WM_TIMER if wparam.0 == window_macro_run::MACRO_TIMER => state.macro_tick(hwnd),
        WM_TIMER if wparam.0 == BODY_DRAG_EDGE_TIMER => state.scroll_body_drag_edge(hwnd),
        WM_TIMER if wparam.0 == window_object_mouse::OBJECT_DRAG_TIMER => state.object_drag_timer(hwnd),
        WM_TIMER if wparam.0 == window_note_screens::NOTE_TIMER => state.settle_note_place(hwnd),
        WM_TIMER if wparam.0 == window_page_number_position::PAGE_NUMBER_PREFIX_TIMER => state.expire_page_number_prefix(hwnd),
        WM_TIMER if wparam.0 == window_history_summary::SUMMARY_TIMER => state.check_history_summary(hwnd, true),
        WM_TIMER if wparam.0 == window_hangul_shortcuts::CLOSE_TAB_CHORD_TIMER => state.expire_close_tab_chord(hwnd),
        WM_TIMER => state.finish_model_if_ready(hwnd, wparam.0),
        WM_DESTROY => {
            // Failed startup and owner teardown already return to their caller.
            if !state.dropping_window.get() {
                // The frame to remember is the one from before 전체 화면.
                state.end_full_screen(hwnd);
                state.persist_window_placement(hwnd);
                unsafe { PostQuitMessage(0) };
            }
        }
        WM_NCDESTROY => {
            state.stop_body_drag_edge(hwnd);
            window_google_account::retire_google_account_link(hwnd);
            window_chatgpt_account::retire_chatgpt_account_link(hwnd);
            crate::document_menu::release_document_menu(hwnd);
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            state.synthetic_connection.take();
            if let Some(id) = state.model_session.retire_request() {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
            }
            state.cancel_agent_review();
            state.close_find_dialog();
            state.detach_tsf();
            if let Ok(mut accessibility) = state.accessibility.try_borrow_mut() {
                accessibility.take();
            }
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
        _ if state.find_notification(hwnd, message, lparam) => (),
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    state.check_candidate_dispatch_target(None);
    state.check_history_summary(hwnd, message == WM_COMMAND && lparam.0 == 0);
    LRESULT(0)
}

impl WindowState {
    fn attach_tsf(&self, hwnd: HWND) {
        if self.tsf_attaching.replace(true) {
            return;
        }
        let attached = self.try_attach_tsf(hwnd) || (unsafe { GetFocus() } == hwnd
            && self.tsf_restore_on_focus.replace(false) && self.try_attach_tsf(hwnd));
        self.tsf_attaching.set(false);
        if !attached && !self.tsf_restore_on_focus.get() && self.owns_tsf_window(hwnd) {
            if let Ok(mut preview) = self.preview.try_borrow_mut() {
                preview.notice_tsf_error();
            }
        }
    }

    fn cell_has_focus(&self) -> bool {
        self.preview.try_borrow().is_ok_and(|preview| preview.cell_has_focus())
    }

    fn cell_view_active(&self) -> bool {
        self.preview.try_borrow().is_ok_and(|preview| preview.cell_view_active())
    }

    fn set_notice(&self, hwnd: HWND, message: impl Into<String>) {
        if let Ok(mut preview) = self.preview.try_borrow_mut() {
            preview.show_notice(message);
            invalidate(hwnd);
        }
    }

    fn tsf_is_composing(&self) -> bool {
        self.tsf.try_borrow().ok().is_some_and(|tsf| {
            tsf.as_ref().is_some_and(TsfSession::is_composing)
        })
    }

    fn end_document_read_modal(&self) {
        self.file_prompt.set(false);
        if let Ok(slot) = self.tsf.try_borrow() {
            if let Some(session) = slot.as_ref() {
                let _ = session.resume_modal_update();
            }
        }
    }

    fn document_read_input_ready(&self) -> bool {
        // Leave pending commits for the normal TSF update message.
        self.tsf.try_borrow().is_ok_and(|slot| {
            slot.as_ref().is_none_or(|session| !session.lock_is_active() && session.document_change_ready())
        })
    }
}

#[path = "window_insert_commands.rs"]
mod window_insert_commands;

#[path = "window_local_audit.rs"]
mod window_local_audit;

fn show_file_error(hwnd: HWND, message: &str) {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    window_tabs_test::trace_r12_close(format_args!("opening file error: {message}"));
    let wide: Vec<_> = message.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { MessageBoxW(Some(hwnd), PCWSTR(wide.as_ptr()), w!("Jueony"), MB_OK | MB_ICONERROR) };
}

#[path = "window_text_import.rs"]
mod window_text_import;

#[path = "window_read_requests.rs"]
mod window_read_requests;

fn confirm_text_import(hwnd: HWND, title: PCWSTR, message: &str) -> bool {
    let wide: Vec<_> = message.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(hwnd), PCWSTR(wide.as_ptr()),
        title, MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) == IDYES }
}

#[path = "window_body_notes.rs"]
mod window_body_notes;
#[path = "window_box_format.rs"]
pub(crate) mod window_box_format;

#[path = "window_file_commands.rs"]
mod window_file_commands;

fn file_error_message(error: FileError) -> &'static str {
    match error {
        FileError::ExternalChange => "다른 프로그램에서 파일을 변경했습니다. 새 이름으로 저장하세요.",
        FileError::AtomicSaveUnavailable => "이 저장 위치에서는 원자 저장을 사용할 수 없습니다. 새 이름으로 저장하세요.",
        FileError::NotFound => "파일을 찾을 수 없습니다.",
        FileError::TargetExists => "같은 이름의 파일이 있습니다. 새 파일 이름을 선택하세요.",
        FileError::InvalidTarget | FileError::FormatMismatch => "선택한 파일의 경로와 형식을 확인하세요.",
        FileError::PermissionDenied => "파일에 접근할 수 있는 권한이 없습니다.",
        FileError::OutcomeUnknown => "저장 결과를 확인할 수 없습니다. 파일을 다시 확인하세요.",
        FileError::ReadFailed => "파일을 읽지 못했습니다.",
        FileError::WriteFailed => "파일을 쓰지 못했습니다.",
        FileError::NoFileBinding => "새 파일 이름을 선택하세요.",
        FileError::Document(DocumentError::ContentLoss) => {
            "문서 내용이 손실될 수 있어 저장을 중단했습니다. 다른 형식으로 변환하려던 경우 현재 문서 형식으로 새 이름을 지정해 다시 시도하세요."
        }
        FileError::Document(_) => "선택한 문서를 처리하지 못했습니다.",
    }
}

#[path = "window_object_commands.rs"]
mod window_object_commands;

#[path = "window_object_looks.rs"]
mod window_object_looks;

#[path = "window_ole_object.rs"]
mod window_ole_object;
#[path = "window_pictures.rs"]
mod window_pictures;

#[path = "window_table_commands.rs"]
mod window_table_commands;

fn open_reference_source(hwnd: HWND) -> std::result::Result<
    Option<crate::reference_source::ReferenceSource>, Box<dyn std::error::Error>,
> {
    open_reference_source_with_tab(hwnd, None)
}

#[path = "window_local_model.rs"]
mod window_local_model;

fn open_reference_source_with_tab(
    hwnd: HWND, access: Option<&crate::reference_selection_dialog::OpenTabAccess<'_>>,
) -> std::result::Result<Option<crate::reference_source::ReferenceSource>, Box<dyn std::error::Error>> {
    let select = |directory: &Path, pdf: Option<&Path>| match access {
        Some(access) => crate::reference_source::select_with_open_tab(hwnd, directory, pdf, access),
        None => crate::reference_source::select(hwnd, directory, pdf),
    };
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((directory, pdf_tool)) = window_model_agent_test::fixture_reference_source() {
        return select(&directory, pdf_tool.as_deref());
    }
    let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces)?;
    let directory = profile.existing()?.ok_or("먼저 참고 자료를 사용할 업무를 만드세요.")?;
    let pdf_tool = std::env::var_os("JUEONY_PDFTOTEXT").map(PathBuf::from);
    select(&directory, pdf_tool.as_deref())
}

#[path = "window_recovery_session.rs"]
mod window_recovery_session;

#[path = "window_menu_dispatch.rs"]
mod window_menu_dispatch;

fn workspace_session_fixture() -> Option<PathBuf> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some(directory) = window_model_agent_test::fixture_directory() {
        return Some(directory);
    }
    None
}

impl ModelCommand {
    fn is_document_read(self) -> bool {
        matches!(
            self,
            Self::ReadSeed | Self::ReadSeedParagraph | Self::ReviewReadParagraph
                | Self::ReadSuggestion { .. } | Self::LayoutAudit | Self::LocalLayoutAudit | Self::LocalCombinedLayoutAudit
                | Self::LocalCellRead | Self::LocalBodyRead | Self::CombinedLayoutAudit
        )
    }
}

#[path = "window_header_footer.rs"]
mod window_header_footer;

#[path = "window_model_requests.rs"]
mod window_model_requests;
#[path = "window_translation.rs"]
mod window_translation;
pub(crate) use window_translation::TranslationTarget;

fn read_range_policy_snapshot() -> Option<Option<(PathBuf, [u8; 32])>> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    let fixture = window_model_agent_test::institutional_policy_fixture();
    #[cfg(not(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests")))]
    let fixture = None;
    jueony_editor_native::model_runtime::institutional_policy::configured_policy_snapshot(fixture).ok()
}
fn load_window_model_key(provider: ProviderId) -> std::result::Result<Option<ApiKey>, Box<dyn std::error::Error>> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if window_model_agent_test::fixture_active() {
        return Ok(None);
    }
    load_saved_key(provider)
}

#[path = "window_story_tools.rs"]
mod window_story_tools;
#[path = "window_body_bookmarks.rs"]
mod window_body_bookmarks;

#[path = "window_body_commands.rs"]
mod window_body_commands;

fn parse_solid_background(input: &str) -> std::result::Result<Option<[u8; 3]>, &'static str> {
    let input = input.trim();
    if input.is_empty() {
        return Ok(None);
    }
    let hex = input.strip_prefix('#').filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("색상을 #RRGGBB 형식으로 입력하세요.")?;
    let [_, r, g, b] = u32::from_str_radix(hex, 16).map_err(|_| "색상을 #RRGGBB 형식으로 입력하세요.")?.to_be_bytes();
    Ok(Some([r, g, b]))
}

#[path = "window_new_document_defaults.rs"]
mod window_new_document_defaults;

#[path = "window_macro_library.rs"]
mod window_macro_library;

use crate::workspace_session::current_macro_workspace;

#[path = "window_body_navigation_keys.rs"]
mod window_body_navigation_keys;

#[path = "window_reference_requests.rs"]
mod window_reference_requests;
#[path = "window_response_navigation.rs"]
mod window_response_navigation;

fn approve_reference_request(
    hwnd: HWND, store: &mut WorkspaceStore, source: &SelectedReference, model: &ModelSelection,
) -> std::result::Result<Option<ModelReferenceData>, Box<dyn std::error::Error>> {
    use crate::reference_approval::{review_native, review_temporary};

    match source {
        SelectedReference::OpenTab(_) | SelectedReference::OpenPair { .. } | SelectedReference::ClosedWithOpenTab { .. } => Err("열린 문서 인용의 탭을 확인할 수 없습니다.".into()),
        SelectedReference::Native(source) => review_native(store, source, model, |review| {
            confirm_reference_transfer(hwnd, review)
        }),
        SelectedReference::Temporary { references, citation, revision } => {
            review_temporary(store, model, references, citation, *revision, |review| {
                crate::reference_review_dialog::confirm_temporary_reference_transfer(hwnd, review)
            })
        }
        SelectedReference::Pdf { references, citation } => {
            let review = references.capture_pdf_review(store, model, std::slice::from_ref(citation))?;
            let Some(approved) = confirm_pdf_reference_transfer(hwnd, review)? else { return Ok(None) };
            return Ok(Some(references.consume_pdf_approval(store, model, approved)?));
        }
        SelectedReference::Excel { reference, citation } => {
            let review = reference.capture_review(store, model, citation)?;
            let Some(approved) = confirm_excel_reference_transfer(hwnd, review)? else { return Ok(None) };
            return Ok(Some(reference.consume_approval(store, model, approved)?));
        }
        SelectedReference::Word { reference, citation } => {
            let review = reference.capture_review(store, model, std::slice::from_ref(citation))?;
            let Some(approved) = confirm_word_reference_transfer(hwnd, review)? else { return Ok(None) };
            return Ok(Some(reference.consume_approval(store, model, approved)?));
        }
    }
}

#[path = "window_document_save.rs"]
mod window_document_save;

fn invalidate(hwnd: HWND) {
    let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
}

#[path = "window_pointer_drag.rs"]
mod window_pointer_drag;
#[path = "window_hyperlink_history.rs"]
mod window_hyperlink_history;
#[path = "window_link_save_box.rs"]
mod window_link_save_box;

#[path = "window_draw_text_box.rs"]
mod window_draw_text_box;
#[path = "window_object_mouse.rs"]
mod window_object_mouse;
#[path = "window_shape_drawing.rs"]
mod window_shape_drawing;
#[path = "window_table_ops.rs"]
mod window_table_ops;

#[path = "window_model_completion.rs"]
mod window_model_completion;

fn client_size(hwnd: HWND) -> Option<D2D_SIZE_U> {
    let mut rect = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rect) }.ok()?;
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    (width > 0 && height > 0).then_some(D2D_SIZE_U {
        width: width as u32,
        height: height as u32,
    })
}

#[path = "window_view_zoom.rs"]
mod window_view_zoom;

fn viewport_in_screen(hwnd: HWND, size: D2D_SIZE_U, dpi: u32, left: i32) -> Option<RECT> {
    let mut origin = POINT::default();
    if !unsafe { ClientToScreen(hwnd, &mut origin) }.as_bool() {
        return None;
    }
    origin.x = origin.x.checked_add(left)?;
    let width = i32::try_from(size.width).ok()?;
    let height = i32::try_from(size.height).ok()? - (crate::hangul_chrome::bottom_height() * dpi as f32 / 96.0).ceil() as i32;
    (width > 0 && height > 0).then_some(RECT {
        left: origin.x,
        top: origin.y,
        right: origin.x.checked_add(width)?,
        bottom: origin.y.checked_add(height)?,
    })
}

#[path = "window_tsf_binding.rs"]
mod window_tsf_binding;

#[path = "window_paint.rs"]
mod window_paint;

fn screen_caret(caret: DrawnCaret, viewport: RECT, dpi: u32) -> Option<CaretRect> {
    let to_pixel = |origin: i32, dip: f32| {
        let absolute = f64::from(origin) + (f64::from(dip) * f64::from(dpi) / 96.0).round();
        (absolute >= f64::from(i32::MIN) && absolute <= f64::from(i32::MAX)).then_some(absolute as i32)
    };
    let left = to_pixel(viewport.left, caret.bounds.left)?;
    let top = to_pixel(viewport.top, caret.bounds.top)?;
    let right = to_pixel(viewport.left, caret.bounds.right)?.max(left.checked_add(1)?);
    let bottom = to_pixel(viewport.top, caret.bounds.bottom)?.max(top.checked_add(1)?);
    let screen = RECT { left, top, right, bottom };
    let clipped = left < viewport.left || top < viewport.top || right > viewport.right || bottom > viewport.bottom;
    Some(CaretRect { position: caret.position, screen, clipped })
}

#[path = "window_text_direction.rs"]
mod window_text_direction;
#[path = "window_section_structure.rs"]
mod window_section_structure;

fn dpi(hwnd: HWND) -> u32 {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((owner, scale)) = TEST_WINDOW_DPI.get() {
        if hwnd == owner {
            return scale;
        }
    }
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 { 96 } else { dpi }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    // Sending WM_DPICHANGED in isolation does not update GetDpiForWindow.
    static TEST_WINDOW_DPI: Cell<Option<(HWND, u32)>> = const { Cell::new(None) };
}

#[path = "window_key_routes.rs"]
mod window_key_routes;

fn pressed(key: u16) -> bool {
    (unsafe { GetKeyState(i32::from(key)) }) < 0
}

#[path = "window_rectangle_caret.rs"]
mod window_rectangle_caret;

#[cfg(test)]
#[path = "recovery_process_test.rs"]
mod recovery_process_test;

#[cfg(all(test, feature = "native-window-performance"))]
#[path = "window_performance_test.rs"]
mod window_performance_test;

#[cfg(test)]
#[path = "window_section_break_test.rs"]
mod window_section_break_test;

#[cfg(test)]
#[path = "window_section_merge_test.rs"]
mod window_section_merge_test;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_agent_paragraph_tabs_test.rs"]
mod window_agent_paragraph_tabs_test;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_agent_paragraph_decoration_test.rs"]
mod window_agent_paragraph_decoration_test;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_form_copy_test.rs"]
mod window_form_copy_test;

#[cfg(test)]
#[path = "window_section_columns_test.rs"]
mod window_section_columns_test;

#[path = "window_section_design.rs"]
mod window_section_design;
#[path = "window_section_tools.rs"]
mod window_section_tools;

#[path = "window_section_agent.rs"]
mod window_section_agent;

fn parse_section_columns(value: &str) -> Option<(u8, jueony_editor_native::PageLength)> {
    let (count, gap) = value.split_once(',')?;
    let count = count.trim().parse::<u8>().ok()?;
    let gap = gap.trim().parse::<u32>().ok()?;
    (count > 0 && gap <= i16::MAX as u32 && (count != 1 || gap == 0))
        .then_some((count, jueony_editor_native::PageLength(gap)))
}

#[cfg(test)]
#[path = "window_master_page_test.rs"]
#[cfg(feature = "native-isolated-desktop-tests")]
mod window_master_page_test;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_solid_background_test.rs"]
mod window_solid_background_test;

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::{Duration, Instant};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationValuePattern, UIA_ValuePatternId, UIA_WindowControlTypeId,
    };
    use windows::Win32::UI::Controls::{edt1, edt2, psh1, psh2};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetDlgItem, GetMenuItemCount, IDOK, PM_REMOVE, PeekMessageW, SW_SHOWNOACTIVATE, SendMessageW,
        SetDlgItemTextW, WM_COMMAND,
    };

    use crate::text_store::{ActiveEnd, Selection};

    #[test]
    #[cfg(feature = "native-isolated-desktop-tests")]
    fn b090_native_symbol_menu_roundtrips_supplementary_scalar_in_body() {
        use super::window_tabs_test::shortcut;
        use crate::symbol_dialog::tests::with_code_selection;
        use jueony_editor_native::{DocumentFormat, Paragraph};
        use windows::Win32::UI::WindowsAndMessaging::{
            GetMenuState, GetSubMenu, MF_BYCOMMAND, MF_GRAYED,
        };

        window_tabs_test::on_worker_desktop(
            "b090_native_symbol_menu_roundtrips_supplementary_scalar_in_body",
            || {
                let window = Window::create().unwrap();
                let hwnd = window.hwnd;
                unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); let _ = SetFocus(Some(hwnd)); }
                assert_eq!(unsafe { GetFocus() }, hwnd);
                window.draw_initial_frame().unwrap();
                let edit_menu = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 1) };
                assert!(!edit_menu.0.is_null());
                let item = unsafe {
                    GetMenuState(edit_menu, MenuCommand::InsertSymbol as u32, MF_BYCOMMAND)
                };
                assert_ne!(item, u32::MAX);
                assert_eq!(item & MF_GRAYED.0, 0);
                let command = |menu: MenuCommand| {
                    unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None); }
                };

                let scratch = tempfile::tempdir().unwrap();
                let mut editor = jueony_editor_native::open();
                let paragraph = Paragraph { section: 0, index: 0 };
                let at = TextPosition { paragraph, byte: 0 };
                let original = "앞한😀A뒤";
                let expected = "앞📝뒤";
                let blank = editor.create_document().unwrap();
                let seed = editor.paste_body(blank, at, at, original).unwrap().version;
                for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
                    let bytes = editor.encode_document(seed, format).unwrap();
                    let input = scratch.path().join(format!("input.{ext}"));
                    std::fs::write(&input, &bytes).unwrap();
                    window.state.open_document_path(hwnd, input.clone());
                    let state = &window.state;
                    for _ in 0..4 {
                        shortcut(state, hwnd, VK_RIGHT.0, false, false);
                    }
                    for _ in 0..3 {
                        shortcut(state, hwnd, VK_LEFT.0, false, true);
                    }
                    let revision = {
                        let preview = state.preview.borrow();
                        let before = preview.paragraph_snapshot().unwrap();
                        assert_eq!(before.text, original);
                        assert_eq!((before.caret, before.anchor), ("앞".len(), Some("앞한😀A".len())));
                        before.version.revision
                    };

                    let staging = state.tsf.borrow().as_ref().unwrap().staging_view();
                    assert_eq!(staging, (
                        original.encode_utf16().collect::<Vec<_>>(),
                        Selection { start: 1, end: 5, active: ActiveEnd::Start, interim: false },
                    ));
                    with_code_selection(hwnd, || command(MenuCommand::InsertSymbol));
                    {
                        let preview = window.state.preview.borrow();
                        let after = preview.paragraph_snapshot().unwrap();
                        assert_eq!((after.text, after.caret, after.anchor, after.version.revision),
                            (expected, "앞📝".len(), None, revision + 1));
                        let rendered: String = preview.page().unwrap().text.iter()
                            .map(|run| run.text.as_str()).collect();
                        assert!(rendered.contains(expected), "{ext}: {rendered:?}");
                    }

                    let output = scratch.path().join(format!("output.{ext}"));
                    window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let reopened = editor.open_file(output).unwrap();
                    assert_eq!(editor.paragraph(reopened, paragraph).unwrap(), expected);
                    for (menu, text) in [
                        (MenuCommand::Undo, original),
                        (MenuCommand::Undo, original),
                        (MenuCommand::Redo, expected),
                    ] {
                        command(menu);
                        assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().text, text);
                    }
                    assert_eq!(std::fs::read(input).unwrap(), bytes);
                }
            },
        );
    }

    #[test]
    fn hanguls_paragraph_keys_leave_pdf_open_and_ai_to_the_menus() {
        // Ctrl+Shift+E, Ctrl+Shift+O, Ctrl+Shift+R and Ctrl+Shift+W are Hangul's paragraph keys.
        assert_eq!(file_shortcut(VK_E.0, true, true), None);
        assert_eq!(file_shortcut(VK_O.0, true, true), None);
        assert_eq!(file_shortcut(VK_O.0, true, false), None, "Ctrl+O is 문서 끼워 넣기, as in Hangul");
        assert_eq!(file_shortcut(VK_E.0, true, false), None);
        assert_eq!(file_shortcut(VK_E.0, false, true), None);
        assert_eq!(file_shortcut(VK_S.0, true, true), Some(FileCommand::SaveNew));
        assert_eq!(file_shortcut(VK_P.0, true, false), Some(FileCommand::Print(NUpMode::One)));
        assert_eq!(file_shortcut(VK_P.0, false, false), None);
        assert_eq!(file_shortcut(VK_N.0, true, false), Some(FileCommand::New));
        assert_eq!(file_shortcut(VK_N.0, true, true), None);
        assert_eq!(model_shortcut(VK_M.0, true, true), Some(ModelCommand::Prompt));
        assert_eq!(model_shortcut(VK_R.0, true, true), None);
        assert_eq!(model_shortcut(VK_M.0, true, false), None);
        assert_eq!(model_shortcut(VK_M.0, false, true), None);
    }

    #[test]
    fn page_browsing_uses_control_and_a_page_key() {
        assert_eq!(page_shortcut(VK_PRIOR.0, true, false), Some(PageDirection::Previous));
        assert_eq!(page_shortcut(VK_NEXT.0, true, false), Some(PageDirection::Next));
        assert_eq!(page_shortcut(VK_NEXT.0, false, false), None);
        assert_eq!(page_shortcut(VK_NEXT.0, true, true), None);
        assert_eq!(page_shortcut(VK_M.0, true, false), None);
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn direct2d_draws_and_ui_automation_finds_the_native_window() {
        configure_dpi().unwrap();
        let window = Window::create().unwrap();
        assert!(window.state.tsf.borrow().is_some());
        let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let (_, first_carets) = window.state.tsf.borrow().as_ref().unwrap().geometry_snapshot();
        assert_eq!(first_carets.len(), 1);
        assert_eq!(first_carets[0].position, 0);

        for unit in "한📝글".encode_utf16() {
            unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1))) };
        }
        let visible: String = window.state.preview.borrow().page().unwrap().text.iter()
            .map(|run| run.text.as_str()).collect();
        assert_eq!(visible, "한📝글");
        verify_body_mouse_selection(&window);

        // Set thread-local modifier state and send key messages to this test window only.
        // Clipboard behavior is tested with a fake provider in preview tests.
        let mut saved = [0; 256];
        unsafe { GetKeyboardState(&mut saved).unwrap() };
        let mut plain = saved;
        plain[VK_SHIFT.0 as usize] = 0;
        plain[VK_CONTROL.0 as usize] = 0;
        let mut shifted = plain;
        shifted[VK_SHIFT.0 as usize] = 0x80;
        unsafe {
            SetKeyboardState(&plain).unwrap();
            SendMessageW(window.hwnd, WM_KEYDOWN, Some(WPARAM(VK_LEFT.0.into())), Some(LPARAM(1)));
            SetKeyboardState(&shifted).unwrap();
            SendMessageW(window.hwnd, WM_KEYDOWN, Some(WPARAM(VK_LEFT.0.into())), Some(LPARAM(1)));
            SetKeyboardState(&saved).unwrap();
        }
        let selection = window.state.tsf.borrow().as_ref().unwrap().staging_view().1;
        assert_eq!(selection, crate::text_store::Selection {
            start: 1, end: 3, active: crate::text_store::ActiveEnd::Start, interim: false,
        });
        window.draw_initial_frame().unwrap();
        let (_, selection_endpoints) = window.state.tsf.borrow().as_ref().unwrap().geometry_snapshot();
        assert_eq!(selection_endpoints.len(), 2);
        assert!(selection_endpoints.iter().all(|point| !point.clipped));
        unsafe {
            SetKeyboardState(&plain).unwrap();
            SendMessageW(window.hwnd, WM_KEYDOWN, Some(WPARAM(VK_RIGHT.0.into())), Some(LPARAM(1)));
            SendMessageW(window.hwnd, WM_KEYDOWN, Some(WPARAM(VK_RIGHT.0.into())), Some(LPARAM(1)));
            SetKeyboardState(&saved).unwrap();
        }

        for unit in [13u16, '둘' as u16] {
            unsafe {
                SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1)))
            };
        }
        let visible: String = window.state.preview.borrow().page().unwrap().text.iter()
            .map(|run| run.text.as_str()).collect();
        assert_eq!(visible, "한📝글둘");
        let staging = window.state.tsf.borrow().as_ref().unwrap().staging_view();
        assert_eq!(String::from_utf16(&staging.0).unwrap(), "둘");
        assert_eq!(staging.1, crate::text_store::Selection::caret(1));

        let before = client_size(window.hwnd).unwrap();
        unsafe {
            SetWindowPos(window.hwnd, None, 0, 0, 620, 540, SWP_NOACTIVATE | SWP_NOZORDER)
        }
        .unwrap();
        assert_ne!(client_size(window.hwnd).unwrap(), before);
        let mut zoomed = window.state.view.get();
        zoomed.actual_size();
        window.state.view.set(zoomed);
        window.state.first_frame.set(false);
        window.draw_initial_frame().unwrap();
        let (viewport, zoomed_carets) = window.state.tsf.borrow().as_ref().unwrap().geometry_snapshot();
        assert!(viewport.is_some());
        assert_eq!(zoomed_carets.len(), 1);
        assert_eq!(zoomed_carets[0].position, 1);
        assert_ne!(zoomed_carets[0].screen, first_carets[0].screen);
        verify_find_dialog_workflow(&window);

        // UI Automation queries are routed from an MTA thread while the window thread pumps RPC.
        let hwnd = window.hwnd.0.addr();
        let page_hwnd = window.state.accessibility.borrow().as_ref().unwrap().hwnd().0.addr();
        let automation = thread::spawn(move || query_automation(hwnd, page_hwnd));
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut message = MSG::default();
        while !automation.is_finished() {
            assert!(Instant::now() < deadline, "UI Automation query timed out");
            unsafe {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    if message.message != WM_KEYDOWN || word_delete_direction(message.wParam.0 as u16, pressed(VK_CONTROL.0), pressed(VK_SHIFT.0)).is_none() {
                        let _ = TranslateMessage(&message);
                    }
                    DispatchMessageW(&message);
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        let (name, is_window, native_handle) = automation.join().unwrap().unwrap();
        assert_eq!(name, "Jueony");
        assert!(is_window);
        assert_eq!(native_handle, hwnd);
        verify_document_menu(&window);
        verify_page_setup_command(&window);
        verify_character_format_commands(&window);
        verify_cell_input(&window);
        verify_table_columns(&window);
        verify_picture_input(&window);
        verify_explicit_document_launch(&window);
        verify_recent_documents(&window);
        verify_story_edit(&window);
        verify_startup_view(&window);
    }

    pub(super) fn verify_startup_view(window: &Window) {
        use jueony_editor_native::view_preferences::ZoomPercent;
        let temporary = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(temporary.path(), ProfileArea::ViewPreferences).unwrap();
        let state = &window.state;
        state.load_view_profile(profile.clone());
        assert!(profile.existing().unwrap().is_none());
        assert_eq!(state.view.get().preference(), ViewPreferences::FitPage);

        let numeric = ViewPreferences::Percent(ZoomPercent::new(173).unwrap());
        state.view.set(View::from_preference(numeric));
        let before = state.preview.borrow().paragraph_snapshot().unwrap().version;
        let command = |command: MenuCommand| unsafe {
            SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0)))
        };
        command(MenuCommand::SaveStartupView);
        assert!(state.preview.borrow().is_current_version(before));
        let store = ViewPreferencesStore::open(&profile.existing().unwrap().unwrap()).unwrap();
        assert_eq!(store.load().unwrap().value(), Some(numeric));

        command(MenuCommand::ActualSize);
        assert_eq!(state.view.get().preference(), ViewPreferences::ActualSize);
        state.load_view_profile(profile);
        assert_eq!(state.view.get().preference(), numeric);
        let opened = temporary.path().join("보기 설정 원본.hwpx");
        let fixture = include_bytes!("../tests/fixtures/story.hwpx");
        std::fs::write(&opened, fixture).unwrap();
        state.open_document_path(window.hwnd, opened.clone());
        assert_eq!(state.view.get().preference(), numeric);
        command(MenuCommand::FitPage);
        assert_eq!(state.view.get().preference(), ViewPreferences::FitPage);
        command(MenuCommand::New);
        assert_eq!(state.view.get().preference(), numeric);
        assert_eq!(std::fs::read(opened).unwrap(), fixture);
    }

    fn verify_story_edit(window: &Window) {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("머리말 회귀.hwpx");
        let fixture = include_bytes!("../tests/fixtures/story.hwpx");
        std::fs::write(&path, fixture).unwrap();
        let hwnd = window.hwnd;
        window.state.open_document_path(hwnd, path.clone());
        let timer = unsafe { SetTimer(Some(hwnd), 0x342, 30, Some(crate::story_dialog::apply_sample_story)) };
        assert_ne!(timer, 0);
        let menu = |command| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0))) };
        menu(MenuCommand::EditHeader);
        let read_header = || window.state.preview.borrow().header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2;
        assert_eq!(read_header(), "가새 머리말📝다");
        assert_eq!(window.state.preview.borrow().text_snapshot().unwrap().text, "본문 유지");
        menu(MenuCommand::Undo);
        assert_eq!(read_header(), "가😀다");
        assert_eq!(std::fs::read(path).unwrap(), fixture);
    }

    pub(super) fn verify_recent_documents(window: &Window) {
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::RecentDocuments).unwrap();
        window.state.recent_profile.replace(Some(profile.clone()));
        let menu = window.state.recent_menu.get().unwrap();
        let refresh = || unsafe {
            SendMessageW(window.hwnd, WM_INITMENUPOPUP, Some(WPARAM(menu.0 as usize)), Some(LPARAM(0)))
        };
        refresh();
        assert!(profile.existing().unwrap().is_none());
        assert!(window.state.recent_paths.borrow().is_empty());

        let mut editor = jueony_editor_native::open();
        let first = scratch.path().join("첫 파일.Hwp");
        let second = scratch.path().join("둘째 파일 & 📝.Hwpx");
        for path in [&first, &second] {
            let blank = editor.create_document().unwrap();
            editor.save_new_file(blank, path.to_path_buf()).unwrap();
            window.state.open_document_path(window.hwnd, path.to_path_buf());
        }
        refresh();
        let listed = window.state.recent_paths.borrow();
        assert_eq!(listed.iter().map(|path| path.file_name()).collect::<Vec<_>>(), [second.file_name(), first.file_name()]);
        drop(listed);
        let store = RecentDocuments::open(&profile.existing().unwrap().unwrap()).unwrap();
        store.record(&first).unwrap();
        let command = unsafe { windows::Win32::UI::WindowsAndMessaging::GetMenuItemID(menu, 0) };
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0))) };
        assert_eq!(window.state.preview.borrow().file_path().and_then(Path::file_name), second.file_name());
        assert_eq!(store.paths().unwrap()[0].file_name(), second.file_name());
        window.state.recent_profile.take();
    }

    fn verify_explicit_document_launch(window: &Window) {
        use crate::launch_arguments::parse_launch_arguments;
        use jueony_editor_native::{Paragraph, ReplaceText, TextRange, open};

        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "명시해서 연 파일 📝",
        }).unwrap();
        for name in ["시작 원본 한글 📝.HWP", "시작 원본 서식 📝.HwpX"] {
            let path = scratch.path().join(name);
            editor.save_new_file(version, path.clone()).unwrap();
            let original = std::fs::read(&path).unwrap();
            let launch = parse_launch_arguments([path.clone().into_os_string()]).unwrap();
            window.open_initial_document(launch);
            let _ = unsafe { KillTimer(Some(window.hwnd), RECOVERY_TIMER) };
            window.state.recovery.take();
            let preview = window.state.preview.borrow();
            assert_eq!(preview.file_path(), Some(path.as_path()));
            assert_eq!(preview.text_snapshot().unwrap().text, "명시해서 연 파일 📝");
            assert!(!preview.has_unsaved_changes());
            assert_eq!(std::fs::read(&path).unwrap(), original);
        }
    }

    fn verify_picture_input(window: &Window) {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("그림 원본.PNG");
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 64, 32);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[160, 30, 250, 170].repeat(64 * 32)).unwrap();
        writer.finish().unwrap();
        std::fs::write(&path, &png).unwrap();

        window.state.preview.borrow_mut().new_document().unwrap();
        let insertion = window.state.preview.borrow().picture_insertion().unwrap();
        window.state.apply_png_path(window.hwnd, insertion, &path);
        {
            let preview = window.state.preview.borrow();
            let picture = &preview.page().unwrap().pictures[0];
            assert_eq!(picture.png, png);
            assert!((picture.bounds.width - 64.0).abs() < 0.02);
            assert!((picture.bounds.height - 32.0).abs() < 0.02);
            assert!(preview.has_unsaved_changes());
        }
        window.draw_initial_frame().unwrap();
        let undo = |command| unsafe {
            SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0)))
        };
        undo(MenuCommand::Undo);
        assert!(window.state.preview.borrow().page().unwrap().pictures.is_empty());
        undo(MenuCommand::Redo);
        assert_eq!(window.state.preview.borrow().page().unwrap().pictures[0].png, png);
        assert_eq!(std::fs::read(&path).unwrap(), png);
    }

    fn verify_cell_input(window: &Window) {
        use jueony_editor_native::{CellParagraph, CellTextPosition, CellTextRange, DocumentSourceLocation,
            Paragraph, ReplaceCellText, TextPosition, open};

        let scratch = tempfile::tempdir().unwrap();
        let fixture = scratch.path().join("scoped-cell.hwpx");
        let body = Paragraph { section: 0, index: 0 };
        let mut editor = open();
        let version = editor.create_document().unwrap();
        let version = editor.insert_table(version, TextPosition { paragraph: body, byte: 0 }, 2, 2).unwrap();
        let table = editor.tables(version, body).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "셀😀끝",
        }).unwrap().version;
        let expected = editor.cell_caret_rect(version, CellTextPosition { paragraph: cell, byte: 7 }).unwrap();
        editor.save_new_file(version, fixture.clone()).unwrap();

        let mut preview = window.state.preview.borrow_mut();
        preview.open_file(fixture).unwrap();
        window.state.sync_active_tsf(&mut preview);
        let size = client_size(window.hwnd).unwrap();
        let scale = dpi(window.hwnd) as f32 / 96.0;
        let page = View::fit().page(size.width as f32 / scale, size.height as f32 / scale, preview.sheet());
        let x = (page.left + expected.x as f32 * page.zoom) * scale;
        let y = (page.top + (expected.y + expected.height / 2.0) as f32 * page.zoom) * scale;
        let at = mouse_parameter(x.round() as i16, y.round() as i16);
        drop(preview);
        window.state.view.set(View::fit());
        unsafe {
            SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_LBUTTON)), Some(at));
            SendMessageW(window.hwnd, WM_LBUTTONUP, Some(WPARAM(0)), Some(at));
        }
        let active = window.state.preview.borrow();
        let snapshot = active.text_snapshot().unwrap();
        assert_eq!(snapshot.paragraph, DocumentSourceLocation::Cell(cell));
        assert_eq!(snapshot.caret, 7);
        drop(active);
        let (staging, selection) = window.state.tsf.borrow().as_ref().unwrap().staging_view();
        assert_eq!(String::from_utf16(&staging).unwrap(), "셀😀끝");
        assert_eq!(selection, Selection::caret(3));

        unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM('한' as usize)), Some(LPARAM(1))) };
        assert_eq!(window.state.preview.borrow().text_snapshot().unwrap().text, "셀😀한끝");
        window.draw_initial_frame().unwrap();
        let (_, carets) = window.state.tsf.borrow().as_ref().unwrap().geometry_snapshot();
        assert_eq!(carets[0].position, 4);

        let version = window.state.preview.borrow().text_snapshot().unwrap().version;
        unsafe {
            SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::InsertColumnLeft as usize)), Some(LPARAM(0)));
        }
        {
            let preview = window.state.preview.borrow();
            assert!(preview.is_current_version(version));
            assert_eq!(preview.page().unwrap().table_cells.len(), 4);
            assert!(preview.notice().unwrap().contains("여유가 있는 표"));
        }
        let mut saved = [0; 256];
        unsafe { GetKeyboardState(&mut saved).unwrap() };
        let mut keys = saved;
        keys[VK_CONTROL.0 as usize] = 0;
        keys[VK_SHIFT.0 as usize] = 0;
        unsafe {
            SetKeyboardState(&keys).unwrap();
            SendMessageW(window.hwnd, WM_KEYDOWN, Some(WPARAM(VK_TAB.0.into())), Some(LPARAM(1)));
            SetKeyboardState(&saved).unwrap();
        }
        assert_eq!(window.state.preview.borrow().text_snapshot().unwrap().paragraph,
            DocumentSourceLocation::Cell(CellParagraph { column: 1, ..cell }));
        assert!(window.state.tsf.borrow().as_ref().unwrap().staging_view().0.is_empty());

        keys[VK_SHIFT.0 as usize] = 0x80;
        unsafe {
            SetKeyboardState(&keys).unwrap();
            SendMessageW(window.hwnd, WM_KEYDOWN, Some(WPARAM(VK_TAB.0.into())), Some(LPARAM(1)));
            SetKeyboardState(&saved).unwrap();
        }
        let preview = window.state.preview.borrow();
        let snapshot = preview.text_snapshot().unwrap();
        assert_eq!(snapshot.paragraph, DocumentSourceLocation::Cell(cell));
        assert_eq!(snapshot.text, "셀😀한끝");
        assert_eq!(snapshot.version, version);
        drop(preview);

        let command = |menu: MenuCommand| unsafe {
            SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), Some(LPARAM(0)))
        };
        command(MenuCommand::InsertRowAbove);
        {
            let preview = window.state.preview.borrow();
            let snapshot = preview.text_snapshot().unwrap();
            assert_eq!(snapshot.paragraph, DocumentSourceLocation::Cell(CellParagraph { row: 1, ..cell }));
            assert_eq!(snapshot.text, "셀😀한끝");
            assert_eq!(preview.page().unwrap().table_cells.len(), 6);
        }
        command(MenuCommand::InsertRowBelow);
        assert_eq!(window.state.preview.borrow().page().unwrap().table_cells.len(), 8);
        command(MenuCommand::Undo);
        let preview = window.state.preview.borrow();
        assert_eq!(preview.page().unwrap().table_cells.len(), 6);
        assert!(!preview.cell_has_focus());
    }

    fn verify_table_columns(window: &Window) {
        use jueony_editor_native::DocumentSourceLocation;
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("빈 열 입력.hwpx");
        let fixture = include_bytes!("../tests/fixtures/narrow-table.hwpx");
        std::fs::write(&path, fixture).unwrap();
        let command = |command: MenuCommand| unsafe {
            SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0)))
        };
        for (side, expected_column) in [(MenuCommand::InsertColumnLeft, 1), (MenuCommand::InsertColumnRight, 0)] {
            window.state.open_document_path(window.hwnd, path.clone());
            let at = {
                let preview = window.state.preview.borrow();
                let cell = preview.page().unwrap().table_cells.iter().find(|cell| cell.row == 0 && cell.column == 0).unwrap();
                let size = client_size(window.hwnd).unwrap();
                let dpi_scale = dpi(window.hwnd) as f32 / 96.0;
                let page = window.state.view.get().page(size.width as f32 / dpi_scale, size.height as f32 / dpi_scale, preview.sheet());
                let x = page.left + (cell.bounds.x + cell.bounds.width / 3.0) as f32 * page.zoom;
                let y = page.top + (cell.bounds.y + cell.bounds.height / 2.0) as f32 * page.zoom;
                mouse_parameter((x * dpi_scale).round() as i16, (y * dpi_scale).round() as i16)
            };
            unsafe {
                SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_LBUTTON)), Some(at));
                SendMessageW(window.hwnd, WM_LBUTTONUP, Some(WPARAM(0)), Some(at));
            }
            let (before, caret) = {
                let preview = window.state.preview.borrow();
                let focused = preview.text_snapshot().unwrap();
                assert_eq!(focused.text, "ㄱ🙂 왼쪽");
                (focused.version, focused.caret)
            };
            command(side);
            {
                let preview = window.state.preview.borrow();
                let edited = preview.text_snapshot().unwrap();
                let DocumentSourceLocation::Cell(active) = edited.paragraph else { panic!("table editing context was lost") };
                assert_eq!(active.column, expected_column);
                assert_eq!(edited.caret, caret);
                assert_eq!(edited.text, "ㄱ🙂 왼쪽");
                assert_eq!(edited.version.revision, before.revision + 1);
                assert_eq!(preview.page().unwrap().table_cells.len(), 6);
            }
            assert_eq!(String::from_utf16(&window.state.tsf.borrow().as_ref().unwrap().staging_view().0).unwrap(), "ㄱ🙂 왼쪽");
            command(MenuCommand::Undo);
            assert_eq!(window.state.preview.borrow().page().unwrap().table_cells.len(), 4);
            assert!(!window.state.preview.borrow().cell_has_focus());
            command(MenuCommand::Redo);
            assert_eq!(window.state.preview.borrow().page().unwrap().table_cells.len(), 6);
            assert_eq!(std::fs::read(&path).unwrap(), fixture);
        }
    }

    fn verify_page_setup_command(window: &Window) {
        use jueony_editor_native::{PageLength, PageOrientation};

        let (version, section, original) = window.state.preview.borrow().current_page_setup().unwrap();
        let hwnd = window.hwnd;
        let run = |command: MenuCommand| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0)))
        };
        let timer = unsafe { SetTimer(Some(hwnd), 0x341, 30, Some(crate::page_setup_dialog::apply_landscape_in_test)) };
        assert_ne!(timer, 0);
        run(MenuCommand::PageSetup);
        let applied = window.state.preview.borrow().current_page_setup().unwrap();
        assert_eq!(applied.0.revision, version.revision + 1);
        assert_eq!(applied.1, section);
        assert_eq!(applied.2.orientation, PageOrientation::Landscape);
        assert_eq!(applied.2.margins.left, PageLength(7200));
        assert!(window.state.preview.borrow().sheet().width > window.state.preview.borrow().sheet().height);
        run(MenuCommand::Undo);
        assert_eq!(window.state.preview.borrow().current_page_setup().unwrap().2, original);
        run(MenuCommand::Redo);
        assert_eq!(window.state.preview.borrow().current_page_setup().unwrap().2, applied.2);
    }

    fn verify_character_format_commands(window: &Window) {
        use jueony_editor_native::{BodyUnderline, FontSlant, FontWeight};

        let hwnd = window.hwnd;
        for unit in "한글".encode_utf16() {
            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1))) };
        }
        let mut saved = [0; 256];
        unsafe { GetKeyboardState(&mut saved).unwrap() };
        let mut keys = saved;
        keys[VK_SHIFT.0 as usize] = 0x80;
        keys[VK_CONTROL.0 as usize] = 0;
        unsafe {
            SetKeyboardState(&keys).unwrap();
            for _ in 0..2 {
                SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(VK_LEFT.0.into())), Some(LPARAM(1)));
            }
            keys[VK_SHIFT.0 as usize] = 0;
            keys[VK_CONTROL.0 as usize] = 0x80;
            SetKeyboardState(&keys).unwrap();
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(VK_B.0.into())), Some(LPARAM(1)));
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(VK_B.0.into())), Some(LPARAM(1 | PREVIOUS_KEY_STATE)));
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(VK_I.0.into())), Some(LPARAM(1)));
            SetKeyboardState(&saved).unwrap();
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Underline as usize)), Some(LPARAM(0)));
        }
        let preview = window.state.preview.borrow();
        let page = preview.page().unwrap();
        assert_eq!(page.text.iter().map(|run| run.text.as_str()).collect::<String>(), "한글");
        assert!(page.text.iter().all(|run| run.font_weight == FontWeight::Bold
            && run.font_slant == FontSlant::Italic && run.underline == BodyUnderline::Single));
        let selection = preview.text_snapshot().unwrap();
        let original = (selection.caret, selection.anchor);
        drop(preview);
        let align = |command| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0)))
        };
        align(MenuCommand::ParagraphLeft);
        let left = window.state.preview.borrow().active_caret_at(original.0).unwrap().x;
        align(MenuCommand::ParagraphRight);
        let preview = window.state.preview.borrow();
        let snapshot = preview.text_snapshot().unwrap();
        assert_eq!((snapshot.caret, snapshot.anchor), original);
        assert!(preview.active_caret_at(original.0).unwrap().x > left + 50.0);
        assert!(preview.page().unwrap().text.iter().all(|run| run.font_weight == FontWeight::Bold && run.underline == BodyUnderline::Single));
    }

    fn verify_document_menu(window: &Window) {
        let menu = unsafe { crate::document_menu::document_menu(window.hwnd) };
        assert_eq!(unsafe { GetMenuItemCount(Some(menu)) }, 5);
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join("menu-source.hwpx");
        window.state.preview.borrow_mut().save_new_file(source.clone()).unwrap();
        let original = std::fs::read(&source).unwrap();
        let before = window.state.preview.borrow().paragraph_snapshot().unwrap().version;
        let invoke = |command: MenuCommand, data: LPARAM| unsafe {
            SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(data))
        };
        invoke(MenuCommand::New, LPARAM(1));
        assert!(window.state.preview.borrow().is_current_version(before));
        invoke(MenuCommand::New, LPARAM(0));
        assert!(window.state.accessible_version.get().is_none());
        {
            let preview = window.state.preview.borrow();
            assert!(preview.file_path().is_none());
            assert!(!preview.has_unsaved_changes());
            assert!(!preview.is_current_version(before));
            assert!(preview.paragraph_snapshot().unwrap().text.is_empty());
        }
        assert_eq!(std::fs::read(source).unwrap(), original);
        unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM('한' as usize)), Some(LPARAM(1))) };
        invoke(MenuCommand::Undo, LPARAM(0));
        assert!(window.state.preview.borrow().paragraph_snapshot().unwrap().text.is_empty());
    }

    fn verify_find_dialog_workflow(window: &Window) {
        let shortcut = |key: u16| {
            let mut saved = [0; 256];
            unsafe { GetKeyboardState(&mut saved).unwrap() };
            let mut control = saved;
            control[VK_SHIFT.0 as usize] = 0;
            control[VK_CONTROL.0 as usize] = 0x80;
            unsafe {
                SetKeyboardState(&control).unwrap();
                SendMessageW(window.hwnd, WM_KEYDOWN, Some(WPARAM(key.into())), Some(LPARAM(1)));
                SetKeyboardState(&saved).unwrap();
            }
            window.state.find_dialog.borrow().as_ref().unwrap().window().unwrap()
        };
        let command = |dialog: HWND, control: u32| {
            let button = unsafe { GetDlgItem(Some(dialog), control as i32) }.unwrap();
            unsafe {
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(control as usize)), Some(LPARAM(button.0 as isize)))
            };
        };
        let find = shortcut(VK_F.0);
        unsafe { SetDlgItemTextW(find, edt1 as i32, w!("한📝글")).unwrap() };
        let version = window.state.preview.borrow().paragraph_snapshot().unwrap().version;
        command(find, IDOK.0 as u32);
        let selection = window.state.tsf.borrow().as_ref().unwrap().staging_view().1;
        assert_eq!(selection, Selection { start: 0, end: 4, active: ActiveEnd::End, interim: false });
        assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().version, version);

        let replace = shortcut(VK_H.0);
        assert!(!unsafe { IsWindow(Some(find)) }.as_bool());
        unsafe { SetDlgItemTextW(replace, edt2 as i32, w!("바꾼📝")).unwrap() };
        window.state.file_prompt.set(true);
        command(replace, psh1);
        window.state.file_prompt.set(false);
        assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().version, version);
        command(replace, psh1);
        assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().text, "바꾼📝");

        unsafe {
            SetDlgItemTextW(replace, edt1 as i32, w!("둘")).unwrap();
            SetDlgItemTextW(replace, edt2 as i32, w!("")).unwrap();
        };
        command(replace, psh2);
        let preview = window.state.preview.borrow();
        assert_eq!(preview.paragraph_snapshot().unwrap().version.revision, version.revision + 2);
        assert_eq!(preview.notice(), Some("본문 문구 1개를 바꿨습니다."));
        let visible: String = preview.page().unwrap().text.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(visible, "바꾼📝");
        drop(preview);

        let edit = unsafe { GetDlgItem(Some(replace), edt1 as i32) }.unwrap();
        let escape = MSG { hwnd: edit, message: WM_KEYDOWN, wParam: WPARAM(VK_ESCAPE.0.into()), ..Default::default() };
        assert!(window.state.route_find_dialog(&escape));
        assert!(!unsafe { IsWindow(Some(replace)) }.as_bool());
    }

    fn verify_body_mouse_selection(window: &Window) {
        let size = client_size(window.hwnd).unwrap();
        let px_per_dip = dpi(window.hwnd) as f32 / 96.0;
        let (width, height) = (size.width as f32 / px_per_dip, size.height as f32 / px_per_dip);
        let mut view = View::fit();
        view.actual_size();
        let preview = window.state.preview.borrow();
        let sheet = preview.sheet();
        view.change_zoom(1.0, width, height, sheet);
        view.scroll(0.0, 1.0, width, height, sheet);
        let page = view.page(width, height, sheet);
        assert!(page.zoom > 1.0 && page.top < 0.0);
        let parameter = |rect: BodyCaretRect| {
            let x = (page.left + rect.x as f32 * page.zoom) * px_per_dip;
            let y = (page.top + (rect.y + rect.height / 2.0) as f32 * page.zoom) * px_per_dip;
            mouse_parameter(x.round() as i16, y.round() as i16)
        };
        let first = parameter(preview.active_caret_at(3).unwrap());
        let last = parameter(preview.active_caret_at(7).unwrap());
        let end = parameter(preview.active_caret_at(10).unwrap());
        let revision = preview.paragraph_snapshot().unwrap().version;
        drop(preview);

        let send = |message, flags, position| unsafe {
            SendMessageW(window.hwnd, message, Some(WPARAM(flags)), Some(position));
        };
        let selection = || window.state.tsf.borrow().as_ref().unwrap().staging_view().1;
        window.state.view.set(view);

        send(WM_LBUTTONDOWN, MK_LBUTTON, first);
        assert_eq!(unsafe { GetCapture() }, window.hwnd);
        assert_eq!(selection(), Selection::caret(1));
        send(WM_LBUTTONUP, 0, last);
        assert_ne!(unsafe { GetCapture() }, window.hwnd);
        assert_eq!(selection(), Selection { start: 1, end: 3, active: ActiveEnd::End, interim: false });

        send(WM_LBUTTONDOWN, MK_LBUTTON, last);
        send(WM_MOUSEMOVE, MK_LBUTTON, first);
        let reverse = Selection { start: 1, end: 3, active: ActiveEnd::Start, interim: false };
        assert_eq!(selection(), reverse);
        send(WM_MOUSEMOVE, MK_LBUTTON, mouse_parameter(-6, -7));
        assert_eq!(selection(), reverse);
        send(WM_CANCELMODE, 0, first);
        assert_ne!(unsafe { GetCapture() }, window.hwnd);
        send(WM_LBUTTONUP, 0, end);
        assert_eq!(selection(), reverse);

        let status = mouse_parameter(80, (size.height - 1) as i16);
        send(WM_LBUTTONDOWN, MK_LBUTTON, status);
        send(WM_LBUTTONUP, 0, status);
        assert_eq!(selection(), reverse);
        assert_ne!(unsafe { GetCapture() }, window.hwnd);

        send(WM_LBUTTONDOWN, MK_LBUTTON, end);
        send(WM_LBUTTONUP, 0, end);
        assert_eq!(selection(), Selection::caret(4));
        assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().version, revision);
        window.state.view.set(View::fit());
        invalidate(window.hwnd);
    }

    fn mouse_parameter(x: i16, y: i16) -> LPARAM {
        LPARAM(((y as u16 as isize) << 16) | x as u16 as isize)
    }

    #[test]
    fn maps_drawn_carets_at_150_percent_with_a_negative_monitor_origin() {
        use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
        let viewport = RECT { left: -320, top: 27, right: 640, bottom: 400 };
        let painted = DrawnCaret {
            position: 4,
            bounds: D2D_RECT_F { left: 12.0, top: 25.0, right: 13.0, bottom: 42.0 },
        };
        let mapped = screen_caret(painted, viewport, 144).unwrap();
        assert_eq!(mapped.position, 4);
        assert_eq!(mapped.screen, RECT { left: -302, top: 65, right: -300, bottom: 90 });
        assert!(!mapped.clipped);
        let with_scroll = DrawnCaret {
            bounds: D2D_RECT_F { top: -25.0, bottom: -8.0, ..painted.bounds },
            ..painted
        };
        assert!(screen_caret(with_scroll, viewport, 144).unwrap().clipped);
    }

    fn query_automation(hwnd: usize, page_hwnd: usize) -> Result<(String, bool, usize)> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let properties = (|| {
                let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
                let element = client.ElementFromHandle(HWND(std::ptr::without_provenance_mut(hwnd)))?;
                let page = client.ElementFromHandle(HWND(std::ptr::without_provenance_mut(page_hwnd)))?;
                let text: IUIAutomationValuePattern = page.GetCurrentPatternAs(UIA_ValuePatternId)?;
                assert_eq!(page.CurrentName()?.to_string(), "현재 쪽 텍스트");
                assert!(text.CurrentIsReadOnly()?.as_bool());
                assert_eq!(text.CurrentValue()?.to_string(), "바꾼📝");
                Ok((
                    element.CurrentName()?.to_string(),
                    element.CurrentControlType()? == UIA_WindowControlTypeId,
                    element.CurrentNativeWindowHandle()?.0.addr(),
                ))
            })();
            CoUninitialize();
            properties
        }
    }
}

#[path = "window_page_number_position.rs"]
mod window_page_number_position;
#[path = "window_recovery_preferences.rs"]
mod window_recovery_preferences;
#[path = "window_legacy_model_keys.rs"]
mod window_legacy_model_keys;
#[path = "window_open_tabs.rs"]
mod window_open_tabs;
#[path = "window_screen_state.rs"]
mod window_screen_state;

#[path = "window_line_numbers.rs"]
mod window_line_numbers;

#[path = "window_page_setup_scope.rs"]
mod window_page_setup_scope;

#[path = "window_page_border_policy.rs"]
mod window_page_border_policy;

#[path = "window_master_position.rs"]
mod window_master_position;

#[path = "window_page_gradient.rs"]
mod window_page_gradient;

#[path = "window_page_background_png.rs"]
mod window_page_background_png;

#[path = "window_remove_empty_section.rs"]
mod window_remove_empty_section;

#[path = "window_remove_body_page.rs"]
mod window_remove_body_page;
#[path = "window_section_tabs_agent.rs"]
mod window_section_tabs_agent;
#[path = "window_section_layout_agent.rs"]
mod window_section_layout_agent;
#[path = "window_page_hide.rs"]
mod window_page_hide;

#[path = "window_body_page_text.rs"]
mod window_body_page_text;
#[path = "window_inline_png_copy.rs"]
mod window_inline_png_copy;
