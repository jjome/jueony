use std::cell::{Cell, RefCell};
use std::fmt;

use jueony_editor_native::ParagraphAlignment;
use jueony_editor_native::macro_store::{MacroDefinition, final_two_line::FinalTwoLineRecording};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    BN_SETFOCUS, BS_DEFPUSHBUTTON, BS_NOTIFY, CBN_SETFOCUS, CBS_DROPDOWNLIST, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL,
    DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
    EN_SETFOCUS, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, EndDialog, GetDlgItem,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IDCANCEL,
    IDOK, LBN_SELCHANGE, LBN_SETFOCUS, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, LB_ADDSTRING, LB_ERR, LB_GETCURSEL,
    SendMessageW, SetDlgItemTextW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_HSCROLL, WM_INITDIALOG, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_VSCROLL,
    WS_BORDER, WS_CAPTION, WS_CHILD, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
    WS_VSCROLL,
};
use windows::core::{Error, PCWSTR};

#[path = "macro_library_dialog/viewport.rs"]
mod viewport;
use viewport::CatalogViewport;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) use viewport::TEST_CATALOG_WORK_AREA;

const WORKSPACE: u16 = 610;
const DEFINITIONS: u16 = 611;
const NAME: u16 = 612;
const NEEDLE: u16 = 613;
const REPLACEMENT: u16 = 614;
const STATUS: u16 = 615;
const NEW: u16 = 616;
const RUN: u16 = 617;
const DELETE: u16 = 618;
const RENAME: u16 = 673;
const RUN_CELL: u16 = 619;
const RECORD_SECTION: u16 = 620;
const RUN_SECTION: u16 = 621;
const COPY_FORM: u16 = 622;
const COPY_FORM_FROM_FILE: u16 = 680;
const COPY_FORM_STORY: u16 = 682;
const REGISTERED_FORM: u16 = 683;
const DRAFT_LETTER: u16 = 625;
const DRAFT_PLAN: u16 = 626;
const DRAFT_RESULTS: u16 = 627;
const RECORD_BODY: u16 = 628;
const RUN_BODY: u16 = 629;
const RECORD_BACKGROUND: u16 = 630;
const RUN_BACKGROUND: u16 = 631;
const SAVE_BLANK_TABLE: u16 = 632;
const RUN_BLANK_TABLE: u16 = 633;
const RUN_RECORDED_CELL: u16 = 634;
const RECORD_CENTER: u16 = 635;
const RUN_CENTER: u16 = 636;
const ALIGNMENT_TARGET: u16 = 655;
const EXPORT_MANUAL: u16 = 656;
const IMPORT_MANUAL: u16 = 657;
const REPLAY_LEGACY_BODY: u16 = 684;
const REQUEST_MANUAL_MODEL: u16 = 658;
const REQUEST_MANUAL_MODEL_COLUMNS_REMAP: u16 = crate::document_menu::MenuCommand::ModelSectionColumns as u16;
const RECORD_BODY_LINE: u16 = 659;
const ALIGNMENT_CHOICES: [(ParagraphAlignment, &str); 5] = [
    (ParagraphAlignment::Center, "가운데"),
    (ParagraphAlignment::Left, "왼쪽"),
    (ParagraphAlignment::Right, "오른쪽"),
    (ParagraphAlignment::Justify, "양쪽"),
    (ParagraphAlignment::Distribute, "배분"),
];
const RECORD_MASTER_LINE: u16 = crate::document_menu::MenuCommand::SectionMasterLine as u16;
const NESTED_BOTTOM_CAPTION_END: u16 = crate::document_menu::MenuCommand::ReplaceNestedBottomCaption as u16;
const NESTED_CAPTION_END: u16 = crate::document_menu::MenuCommand::ReplaceNestedTopCaption as u16;
const RUN_MASTER_LINE: u16 = crate::document_menu::MenuCommand::SectionMasterPosition as u16;
const RUN_MASTER_LINE_INSTITUTION: u16 = crate::document_menu::MenuCommand::ModelMasterLine as u16;
const RECORD_MASTER_POSITION: u16 = 637;
const RUN_MASTER_POSITION: u16 = 638;
const RECORD_TABLE_ROW_BREAK: u16 = 639;
const RUN_TABLE_ROW_BREAK: u16 = 640;
const RECORD_TABLE_CELL_BREAK: u16 = 678;
const RECORD_TABLE_NO_BREAK: u16 = 679;
const CELL_VERTICAL_ALIGNMENT_RECORDING: u16 = 681;
const RECORD_PNG_RESIZE: u16 = 641;
const RUN_PNG_RESIZE: u16 = 642;
const PNG_PLACEMENT_RECORDING: u16 = 685;
const RECIPE_EXTENSION: u16 = 697;
const RECORD_PARAGRAPH_STYLE: u16 = 643;
const RUN_PARAGRAPH_STYLE: u16 = 644;
const RECORD_HEADING_REPEAT: u16 = 645;
const RUN_HEADING_REPEAT: u16 = 646;
const RECORD_FINAL_TWO_LINE: u16 = 647;
const RUN_FINAL_TWO_LINE: u16 = 648;
const EXPORT_FINAL_TWO_LINE: u16 = 649;
const IMPORT_FINAL_TWO_LINE: u16 = 650;
const RECORD_RECTANGLE_AXIS: u16 = 651;
const RUN_RECTANGLE_AXIS: u16 = 652;
const RECORD_SIMPLE_ROW: u16 = 653;
const RUN_SIMPLE_ROW: u16 = 654;
const RECORD_LEFT_COLUMN: u16 = 672;
const RECORD_SIMPLE_COLUMN: u16 = 660;
const RUN_SIMPLE_COLUMN: u16 = 661;
const RECORD_EMPTY_COLUMN_DELETE: u16 = 662;
const RUN_EMPTY_COLUMN_DELETE: u16 = 663;
const RECORD_EMPTY_ROW_DELETE: u16 = 664;
const RUN_EMPTY_ROW_DELETE: u16 = 665;
const REQUEST_MANUAL_MODEL_SAVE: u16 = 666;
const CELL_BOLD_RECORDING: u16 = 667;
const CELL_CENTER_RECORDING: u16 = 674;
const CELL_LEFT_RECORDING: u16 = 675;
const CELL_RIGHT_RECORDING: u16 = 676;
const DELETE_RECORDING: u16 = 677;
const RECORD_SECTION_TABS: u16 = 668;
const RUN_SECTION_TABS: u16 = 669;
const RECORD_FIXED_COLUMNS: u16 = crate::document_menu::MenuCommand::SectionTwoColumns as u16;
const RUN_FIXED_COLUMNS: u16 = crate::document_menu::MenuCommand::SectionOneColumn as u16;
const RECORD_SECTION_LINE_NUMBERS: u16 = 670;
const RUN_SECTION_LINE_NUMBERS: u16 = 671;
pub(crate) const IMPORT_DEFINITION: u16 = 623;
const CANCEL: u16 = IDCANCEL.0 as u16;
const SELECTED: isize = IDOK.0 as isize;
const FAILED: isize = 3;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MacroLibraryAction {
    NewDefinition,
    RecordFinalTwoLine,
    RunFinalTwoLine(usize),
    ExportFinalTwoLine(usize),
    ImportFinalTwoLine,
    ExportManual(usize),
    ImportManual,
    ReplayLegacyBody,
    RequestManualModel(usize),
    RequestManualModelColumnsRemap(usize),
    RequestManualModelSave(usize),
    ImportDefinition,
    Run(usize),
    RunCell(usize),
    RunRecordedCell(usize),
    RecordCenter(usize, ParagraphAlignment),
    RunCenter(usize),
    RecordMasterLine(usize),
    RunMasterLine(usize),
    NestedCaptionEnd(usize),
    NestedBottomCaptionEnd(usize),
    RunMasterLineInstitution(usize),
    RecordMasterPosition(usize),
    RunMasterPosition(usize),
    RecordTableRowBreak(usize),
    RecordTableCellBreak(usize),
    RecordTableNoBreak(usize),
    RunTableRowBreak(usize),
    RecordRectangleAxis(usize),
    RunRectangleAxis(usize),
    RecordPngResize(usize),
    RunPngResize(usize),
    PngPlacementRecording(usize),
    RecipeExtension(usize),
    RecordParagraphStyle(usize),
    RunParagraphStyle(usize),
    RecordSimpleRow(usize),
    RecordSimpleColumn(usize),
    RecordLeftColumn(usize),
    RunSimpleColumn(usize),
    RecordEmptyColumnDelete(usize),
    RunEmptyColumnDelete(usize),
    RecordEmptyRowDelete(usize),
    RunEmptyRowDelete(usize),
    RunSimpleRow(usize),
    CellBoldRecording(usize),
    CellAlignmentRecording(usize, ParagraphAlignment),
    CellVerticalAlignmentRecording(usize),
    RecordHeadingRepeat(usize),
    RunHeadingRepeat(usize),
    RecordSection(usize),
    RecordSectionTabs(usize),
    RunSectionTabs(usize),
    RecordFixedColumns(usize),
    RunFixedColumns(usize),
    RecordSectionLineNumbers(usize),
    RunSectionLineNumbers(usize),
    RunSection(usize),
    CopyForm(usize),
    CopyFormFromFile(usize),
    CopyFormStory(usize),
    RegisteredForm(usize),
    RecordBody(usize),
    RecordBodyLine(usize),
    RunBody(usize),
    RecordBackground(usize),
    RunBackground(usize),
    SaveBlankTable(usize),
    RunBlankTable(usize),
    BasicDraft(jueony_editor_native::business_template::drafts::BasicDraft),
    Delete(usize),
    DeleteRecording(usize),
    Rename(usize),
}

#[derive(Debug)]
pub(crate) enum MacroLibraryDialogError {
    InvalidOwner,
    InvalidSnapshot,
    DisplayUnavailable,
    Windows(Error),
}

impl fmt::Display for MacroLibraryDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidOwner | Self::Windows(_) => "저장된 반복 치환 정의를 열 수 없습니다.",
            Self::InvalidSnapshot => "이 업무의 저장된 정의 목록을 확인하세요.",
            Self::DisplayUnavailable => "선택한 정의의 이름과 템플릿을 정확히 표시할 수 없습니다.",
        })
    }
}

impl std::error::Error for MacroLibraryDialogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Windows(error) => Some(error),
            _ => None,
        }
    }
}

impl From<Error> for MacroLibraryDialogError {
    fn from(error: Error) -> Self {
        Self::Windows(error)
    }
}

/// Returns an intent against exactly the caller's immutable definition list.
pub(crate) fn show_macro_library(
    owner: HWND, workspace_name: &str, definitions: &[MacroDefinition],
    two_line: &[(String, FinalTwoLineRecording)],
) -> Result<Option<MacroLibraryAction>, MacroLibraryDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(MacroLibraryDialogError::InvalidOwner);
    }
    if workspace_name.trim().is_empty() || workspace_name.chars().any(char::is_control)
        || definitions.first().is_some_and(|first| definitions.iter().any(|other| other.workspace() != first.workspace()))
    {
        return Err(MacroLibraryDialogError::InvalidSnapshot);
    }
    let state = Catalog {
        workspace_name, definitions, two_line, displayed: Cell::new(None),
        action: Cell::new(None), failure: RefCell::new(None), viewport: RefCell::new(None),
    };
    let instance = unsafe { GetModuleHandleW(None)? };
    let template = native_template();
    // The aligned template and the borrowed list live through the synchronous modal loop.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const Catalog<'_>) as isize),
        )
    };
    if let Some(error) = state.failure.into_inner() {
        return Err(error);
    }
    match result {
        SELECTED => state.action.get().map(Some).ok_or(MacroLibraryDialogError::DisplayUnavailable),
        result if result == CANCEL as isize => Ok(None),
        _ => Err(Error::from_thread().into()),
    }
}

struct Catalog<'a> {
    workspace_name: &'a str,
    definitions: &'a [MacroDefinition],
    two_line: &'a [(String, FinalTwoLineRecording)],
    displayed: Cell<Option<usize>>,
    action: Cell<Option<MacroLibraryAction>>,
    failure: RefCell<Option<MacroLibraryDialogError>>,
    viewport: RefCell<Option<CatalogViewport>>,
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(parameter.0 as *const Catalog<'_>) };
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        match initialize(window, state).and_then(|cancel| {
            state.viewport.replace(CatalogViewport::fit(window)?);
            Ok(cancel)
        }) {
            Ok(cancel) => {
                let _ = unsafe { SetFocus(Some(cancel)) };
                return 0;
            }
            Err(error) => fail(window, state, error),
        }
        return 1;
    }
    let id = word.0 as u16;
    let notification = (word.0 >> 16) as u32;
    if message == WM_CLOSE || (message == WM_COMMAND && id == CANCEL && notification == 0) {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    let scroll = matches!(message, WM_MOUSEWHEEL | WM_MOUSEHWHEEL)
        || (parameter.0 == 0 && matches!(message, WM_HSCROLL | WM_VSCROLL));
    if message != WM_COMMAND && !scroll {
        return 0;
    }
    let state = unsafe { (GetWindowLongPtrW(window, STATE) as *const Catalog<'_>).as_ref() };
    let Some(state) = state else { return 0 };
    let focus = message == WM_COMMAND && matches!(notification, BN_SETFOCUS | CBN_SETFOCUS | EN_SETFOCUS | LBN_SETFOCUS);
    if scroll || focus {
        let Ok(mut viewport) = state.viewport.try_borrow_mut() else { return 0; };
        let Some(viewport) = viewport.as_mut() else { return 0; };
        let result = if scroll {
            viewport.scroll(window, message, word, parameter)
        } else {
            viewport.reveal(window, HWND(parameter.0 as *mut _))
        };
        if let Err(error) = result { fail(window, state, error); }
        return 1;
    }
    let result = match (id, notification) {
        (DEFINITIONS, LBN_SELCHANGE) => refresh_selection(window, state),
        (DRAFT_LETTER | DRAFT_PLAN | DRAFT_RESULTS, 0) => {
            use jueony_editor_native::business_template::drafts::BasicDraft;
            let kind = match id {
                DRAFT_LETTER => BasicDraft::OfficialLetter,
                DRAFT_PLAN => BasicDraft::Plan,
                _ => BasicDraft::Results,
            };
            close_with(window, state, MacroLibraryAction::BasicDraft(kind))
        }
        (RECORD_FINAL_TWO_LINE, 0) => close_with(window, state, MacroLibraryAction::RecordFinalTwoLine),
        (NEW, 0) => close_with(window, state, MacroLibraryAction::NewDefinition),
        (IMPORT_MANUAL, 0) => close_with(window, state, MacroLibraryAction::ImportManual),
        (REPLAY_LEGACY_BODY, 0) => close_with(window, state, MacroLibraryAction::ReplayLegacyBody),
        (IMPORT_FINAL_TWO_LINE, 0) => close_with(window, state, MacroLibraryAction::ImportFinalTwoLine),
        (IMPORT_DEFINITION, 0) => close_with(window, state, MacroLibraryAction::ImportDefinition),
        (RECIPE_EXTENSION, 0) => choose_displayed(window, state, id),
        (RECORD_TABLE_CELL_BREAK | RECORD_TABLE_NO_BREAK | COPY_FORM_FROM_FILE | COPY_FORM_STORY | REGISTERED_FORM | CELL_VERTICAL_ALIGNMENT_RECORDING, 0) =>
            choose_displayed(window, state, id),
        (NESTED_BOTTOM_CAPTION_END | NESTED_CAPTION_END | RECORD_MASTER_LINE | RUN_MASTER_LINE | RUN_MASTER_LINE_INSTITUTION | RECORD_FIXED_COLUMNS | RUN_FIXED_COLUMNS | RECORD_SECTION_LINE_NUMBERS | RUN_SECTION_LINE_NUMBERS | RECORD_SECTION_TABS | RUN_SECTION_TABS | CELL_BOLD_RECORDING | CELL_CENTER_RECORDING | CELL_LEFT_RECORDING | CELL_RIGHT_RECORDING | RECORD_BODY_LINE | REQUEST_MANUAL_MODEL | REQUEST_MANUAL_MODEL_COLUMNS_REMAP | REQUEST_MANUAL_MODEL_SAVE | EXPORT_MANUAL | EXPORT_FINAL_TWO_LINE | RUN_FINAL_TWO_LINE | RUN | RUN_CELL | RECORD_SECTION | RUN_SECTION | COPY_FORM | RECORD_BODY | RUN_BODY | RECORD_BACKGROUND | RUN_BACKGROUND | SAVE_BLANK_TABLE | RUN_BLANK_TABLE | RUN_RECORDED_CELL | RECORD_CENTER | RUN_CENTER | RECORD_MASTER_POSITION | RUN_MASTER_POSITION | RECORD_TABLE_ROW_BREAK | RUN_TABLE_ROW_BREAK | RECORD_RECTANGLE_AXIS | RUN_RECTANGLE_AXIS | RECORD_PNG_RESIZE | RUN_PNG_RESIZE | PNG_PLACEMENT_RECORDING | RECORD_PARAGRAPH_STYLE | RUN_PARAGRAPH_STYLE | RECORD_HEADING_REPEAT | RUN_HEADING_REPEAT | RECORD_SIMPLE_ROW | RUN_SIMPLE_ROW | RECORD_LEFT_COLUMN | RECORD_SIMPLE_COLUMN | RUN_SIMPLE_COLUMN | RECORD_EMPTY_COLUMN_DELETE | RUN_EMPTY_COLUMN_DELETE | RECORD_EMPTY_ROW_DELETE | RUN_EMPTY_ROW_DELETE | RENAME | DELETE | DELETE_RECORDING, 0) => choose_displayed(window, state, id),
        _ => return 0,
    };
    if let Err(error) = result {
        fail(window, state, error);
    }
    1
}

const TWO_LINE_ROW_PREFIX: &str = "[두 줄] ";
const DEFINITION_ROW_PREFIX: &str = "[정의] ";

fn definition_row_label(name: &str) -> std::borrow::Cow<'_, str> {
    if name.starts_with(TWO_LINE_ROW_PREFIX) || name.starts_with(DEFINITION_ROW_PREFIX) {
        return format!("{DEFINITION_ROW_PREFIX}{name}").into();
    }
    name.into()
}

fn initialize(window: HWND, state: &Catalog<'_>) -> Result<HWND, MacroLibraryDialogError> {
    set_exact_text(window, WORKSPACE, state.workspace_name)?;
    let alignment = unsafe { GetDlgItem(Some(window), ALIGNMENT_TARGET.into())? };
    for (index, (_, label)) in ALIGNMENT_CHOICES.iter().enumerate() {
        let label = terminated(label);
        let row = unsafe { SendMessageW(alignment, CB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize))) };
        if usize::try_from(row.0).ok() != Some(index) {
            return Err(MacroLibraryDialogError::DisplayUnavailable);
        }
    }
    unsafe { SendMessageW(alignment, CB_SETCURSEL, Some(WPARAM(0)), None) };
    let list = unsafe { GetDlgItem(Some(window), DEFINITIONS.into())? };
    for (index, definition) in state.definitions.iter().enumerate() {
        let label = terminated(&definition_row_label(definition.name()));
        let row = unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize))) };
        if usize::try_from(row.0).ok() != Some(index) {
            return Err(MacroLibraryDialogError::DisplayUnavailable);
        }
    }
    for (index, (name, _)) in state.two_line.iter().enumerate() {
        let label = terminated(&format!("{TWO_LINE_ROW_PREFIX}{name}"));
        let row = unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize))) };
        if usize::try_from(row.0).ok() != Some(state.definitions.len() + index) {
            return Err(MacroLibraryDialogError::DisplayUnavailable);
        }
    }
    refresh_selection(window, state)?;
    Ok(unsafe { GetDlgItem(Some(window), CANCEL.into())? })
}

fn selected_index(window: HWND, state: &Catalog<'_>) -> Result<Option<usize>, MacroLibraryDialogError> {
    let list = unsafe { GetDlgItem(Some(window), DEFINITIONS.into())? };
    let row = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
    if row == LB_ERR as isize {
        return Ok(None);
    }
    usize::try_from(row).ok().filter(|index| *index < state.definitions.len() + state.two_line.len()).map(Some)
        .ok_or(MacroLibraryDialogError::DisplayUnavailable)
}

fn refresh_selection(window: HWND, state: &Catalog<'_>) -> Result<(), MacroLibraryDialogError> {
    let index = selected_index(window, state)?;
    let definition = index.and_then(|index| state.definitions.get(index));
    let recording = index.and_then(|index| index.checked_sub(state.definitions.len()))
        .and_then(|index| state.two_line.get(index));
    let lines = recording.map(|(_, recipe)| recipe.lines.join("\r\n"));
    let fields = match (definition, recording) {
        (Some(definition), _) => detail_fields(definition),
        (_, Some((name, recipe))) => [(NAME, name.as_str()), (NEEDLE, recipe.source.as_str()),
            (REPLACEMENT, lines.as_deref().unwrap_or_default())],
        _ => [(NAME, ""), (NEEDLE, ""), (REPLACEMENT, "")],
    };
    for (id, value) in fields {
        set_exact_text(window, id, value)?;
    }
    let status = match (index, recording) {
        (_, Some((_, recipe))) if recipe.resolved_format.is_none() => "두 줄 v1 기록 · 서식 증거가 없어 재기록이 필요합니다.",
        (_, Some(_)) => "두 줄 v2 기록 · 현재 대상과 서식을 확인한 뒤 실행합니다.",
        (Some(_), _) => "",
        (None, _) if state.definitions.is_empty() && state.two_line.is_empty() => "저장된 정의 또는 기록이 없습니다.",
        (None, _) => "정의 또는 기록을 선택하세요.",
    };
    set_exact_text(window, STATUS, status)?;
    for id in [NESTED_BOTTOM_CAPTION_END, NESTED_CAPTION_END, RECORD_MASTER_LINE, RUN_MASTER_LINE, RUN_MASTER_LINE_INSTITUTION, RECORD_FIXED_COLUMNS, RUN_FIXED_COLUMNS, RECORD_SECTION_LINE_NUMBERS, RUN_SECTION_LINE_NUMBERS, RECORD_SECTION_TABS, RUN_SECTION_TABS, CELL_BOLD_RECORDING, CELL_CENTER_RECORDING, CELL_LEFT_RECORDING, CELL_RIGHT_RECORDING, RECORD_BODY_LINE, REQUEST_MANUAL_MODEL, REQUEST_MANUAL_MODEL_COLUMNS_REMAP, REQUEST_MANUAL_MODEL_SAVE, EXPORT_MANUAL, RUN, RUN_CELL, RECORD_SECTION, RUN_SECTION, COPY_FORM, RECORD_BODY, RUN_BODY, RECORD_BACKGROUND, RUN_BACKGROUND, SAVE_BLANK_TABLE, RUN_BLANK_TABLE, RUN_RECORDED_CELL, RECORD_CENTER, RUN_CENTER, RECORD_MASTER_POSITION, RUN_MASTER_POSITION, RECORD_TABLE_ROW_BREAK, RUN_TABLE_ROW_BREAK, RECORD_RECTANGLE_AXIS, RUN_RECTANGLE_AXIS, RECORD_PNG_RESIZE, RUN_PNG_RESIZE, PNG_PLACEMENT_RECORDING, RECORD_PARAGRAPH_STYLE, RUN_PARAGRAPH_STYLE, RECORD_HEADING_REPEAT, RUN_HEADING_REPEAT, RECORD_SIMPLE_ROW, RUN_SIMPLE_ROW, RECORD_LEFT_COLUMN, RECORD_SIMPLE_COLUMN, RUN_SIMPLE_COLUMN, RECORD_EMPTY_COLUMN_DELETE, RUN_EMPTY_COLUMN_DELETE, RECORD_EMPTY_ROW_DELETE, RUN_EMPTY_ROW_DELETE, RENAME, DELETE, DELETE_RECORDING] {
        let button = unsafe { GetDlgItem(Some(window), id.into())? };
        let _ = unsafe { EnableWindow(button, definition.is_some()) };
    }
    let has_evidence = recording.is_some_and(|(_, recipe)| recipe.resolved_format.is_some());
    for id in [RECORD_TABLE_CELL_BREAK, RECORD_TABLE_NO_BREAK, COPY_FORM_FROM_FILE, COPY_FORM_STORY, REGISTERED_FORM, CELL_VERTICAL_ALIGNMENT_RECORDING] {
        let button = unsafe { GetDlgItem(Some(window), id.into())? };
        let _ = unsafe { EnableWindow(button, definition.is_some()) };
    }
    let recipe_extension = unsafe { GetDlgItem(Some(window), RECIPE_EXTENSION.into())? };
    let _ = unsafe { EnableWindow(recipe_extension, definition.is_some()) };
    for id in [RUN_FINAL_TWO_LINE, EXPORT_FINAL_TWO_LINE] {
        let button = unsafe { GetDlgItem(Some(window), id.into())? };
        let _ = unsafe { EnableWindow(button, has_evidence) };
    }
    state.displayed.set(index);
    Ok(())
}

fn choose_displayed(window: HWND, state: &Catalog<'_>, command: u16) -> Result<(), MacroLibraryDialogError> {
    let index = selected_index(window, state)?;
    if index != state.displayed.get() {
        // The new row needs its own explicit action after its details become visible.
        return refresh_selection(window, state);
    }
    let Some(index) = index else { return Ok(()) };
    if index >= state.definitions.len() {
        let row = index - state.definitions.len();
        let (name, recipe) = &state.two_line[row];
        if !matches!(command, RUN_FINAL_TWO_LINE | EXPORT_FINAL_TWO_LINE) || recipe.resolved_format.is_none() {
            return Ok(());
        }
        let lines = recipe.lines.join("\r\n");
        for (id, value) in [(NAME, name.as_str()), (NEEDLE, recipe.source.as_str()), (REPLACEMENT, &lines)] {
            verify_text(window, id, &terminated(value))?;
        }
        let action = if command == EXPORT_FINAL_TWO_LINE {
            MacroLibraryAction::ExportFinalTwoLine(row)
        } else {
            MacroLibraryAction::RunFinalTwoLine(row)
        };
        return close_with(window, state, action);
    }
    if matches!(command, RUN_FINAL_TWO_LINE | EXPORT_FINAL_TWO_LINE) {
        return Ok(());
    }
    for (id, value) in detail_fields(&state.definitions[index]) {
        verify_text(window, id, &terminated(value))?;
    }
    let action = match command {
        RUN => MacroLibraryAction::Run(index),
        RUN_CELL => MacroLibraryAction::RunCell(index),
        RUN_RECORDED_CELL => MacroLibraryAction::RunRecordedCell(index),
        RECORD_CENTER => {
            let combo = unsafe { GetDlgItem(Some(window), ALIGNMENT_TARGET.into())? };
            let row = unsafe { SendMessageW(combo, CB_GETCURSEL, None, None) };
            let (target, _) = usize::try_from(row.0).ok().and_then(|row| ALIGNMENT_CHOICES.get(row))
                .ok_or(MacroLibraryDialogError::DisplayUnavailable)?;
            MacroLibraryAction::RecordCenter(index, *target)
        },
        RUN_CENTER => MacroLibraryAction::RunCenter(index),
        EXPORT_MANUAL => MacroLibraryAction::ExportManual(index),
        REQUEST_MANUAL_MODEL_COLUMNS_REMAP => MacroLibraryAction::RequestManualModelColumnsRemap(index),
        REQUEST_MANUAL_MODEL => MacroLibraryAction::RequestManualModel(index),
        REQUEST_MANUAL_MODEL_SAVE => MacroLibraryAction::RequestManualModelSave(index),
        RECORD_MASTER_LINE => MacroLibraryAction::RecordMasterLine(index),
        RUN_MASTER_LINE_INSTITUTION => MacroLibraryAction::RunMasterLineInstitution(index),
        NESTED_CAPTION_END => MacroLibraryAction::NestedCaptionEnd(index),
        NESTED_BOTTOM_CAPTION_END => MacroLibraryAction::NestedBottomCaptionEnd(index),
        RUN_MASTER_LINE => MacroLibraryAction::RunMasterLine(index),
        RECORD_MASTER_POSITION => MacroLibraryAction::RecordMasterPosition(index),
        RUN_MASTER_POSITION => MacroLibraryAction::RunMasterPosition(index),
        RECORD_TABLE_ROW_BREAK => MacroLibraryAction::RecordTableRowBreak(index),
        RECORD_TABLE_CELL_BREAK => MacroLibraryAction::RecordTableCellBreak(index),
        RECORD_TABLE_NO_BREAK => MacroLibraryAction::RecordTableNoBreak(index),
        RUN_TABLE_ROW_BREAK => MacroLibraryAction::RunTableRowBreak(index),
        RECORD_RECTANGLE_AXIS => MacroLibraryAction::RecordRectangleAxis(index),
        RUN_RECTANGLE_AXIS => MacroLibraryAction::RunRectangleAxis(index),
        RECORD_PNG_RESIZE => MacroLibraryAction::RecordPngResize(index),
        RUN_PNG_RESIZE => MacroLibraryAction::RunPngResize(index),
        PNG_PLACEMENT_RECORDING => MacroLibraryAction::PngPlacementRecording(index),
        RECIPE_EXTENSION => MacroLibraryAction::RecipeExtension(index),
        RECORD_PARAGRAPH_STYLE => MacroLibraryAction::RecordParagraphStyle(index),
        RUN_PARAGRAPH_STYLE => MacroLibraryAction::RunParagraphStyle(index),
        RECORD_SIMPLE_ROW => MacroLibraryAction::RecordSimpleRow(index),
        RUN_SIMPLE_ROW => MacroLibraryAction::RunSimpleRow(index),
        RECORD_LEFT_COLUMN => MacroLibraryAction::RecordLeftColumn(index),
        RECORD_SIMPLE_COLUMN => MacroLibraryAction::RecordSimpleColumn(index),
        RUN_SIMPLE_COLUMN => MacroLibraryAction::RunSimpleColumn(index),
        RECORD_EMPTY_COLUMN_DELETE => MacroLibraryAction::RecordEmptyColumnDelete(index),
        RUN_EMPTY_COLUMN_DELETE => MacroLibraryAction::RunEmptyColumnDelete(index),
        RECORD_EMPTY_ROW_DELETE => MacroLibraryAction::RecordEmptyRowDelete(index),
        RUN_EMPTY_ROW_DELETE => MacroLibraryAction::RunEmptyRowDelete(index),
        CELL_BOLD_RECORDING => MacroLibraryAction::CellBoldRecording(index),
        CELL_CENTER_RECORDING => MacroLibraryAction::CellAlignmentRecording(index, ParagraphAlignment::Center),
        CELL_LEFT_RECORDING => MacroLibraryAction::CellAlignmentRecording(index, ParagraphAlignment::Left),
        CELL_RIGHT_RECORDING => MacroLibraryAction::CellAlignmentRecording(index, ParagraphAlignment::Right),
        CELL_VERTICAL_ALIGNMENT_RECORDING => MacroLibraryAction::CellVerticalAlignmentRecording(index),
        RECORD_HEADING_REPEAT => MacroLibraryAction::RecordHeadingRepeat(index),
        RUN_HEADING_REPEAT => MacroLibraryAction::RunHeadingRepeat(index),
        RECORD_SECTION_LINE_NUMBERS => MacroLibraryAction::RecordSectionLineNumbers(index),
        RUN_SECTION_LINE_NUMBERS => MacroLibraryAction::RunSectionLineNumbers(index),
        RECORD_FIXED_COLUMNS => MacroLibraryAction::RecordFixedColumns(index),
        RUN_FIXED_COLUMNS => MacroLibraryAction::RunFixedColumns(index),
        RECORD_SECTION_TABS => MacroLibraryAction::RecordSectionTabs(index),
        RUN_SECTION_TABS => MacroLibraryAction::RunSectionTabs(index),
        RECORD_SECTION => MacroLibraryAction::RecordSection(index),
        RUN_SECTION => MacroLibraryAction::RunSection(index),
        COPY_FORM => MacroLibraryAction::CopyForm(index),
        COPY_FORM_FROM_FILE => MacroLibraryAction::CopyFormFromFile(index),
        COPY_FORM_STORY => MacroLibraryAction::CopyFormStory(index),
        REGISTERED_FORM => MacroLibraryAction::RegisteredForm(index),
        RECORD_BODY => MacroLibraryAction::RecordBody(index),
        RECORD_BODY_LINE => MacroLibraryAction::RecordBodyLine(index),
        RUN_BODY => MacroLibraryAction::RunBody(index),
        RECORD_BACKGROUND => MacroLibraryAction::RecordBackground(index),
        RUN_BACKGROUND => MacroLibraryAction::RunBackground(index),
        SAVE_BLANK_TABLE => MacroLibraryAction::SaveBlankTable(index),
        RUN_BLANK_TABLE => MacroLibraryAction::RunBlankTable(index),
        RENAME => MacroLibraryAction::Rename(index),
        DELETE_RECORDING => MacroLibraryAction::DeleteRecording(index),
        _ => MacroLibraryAction::Delete(index),
    };
    close_with(window, state, action)
}

fn close_with(window: HWND, state: &Catalog<'_>, action: MacroLibraryAction) -> Result<(), MacroLibraryDialogError> {
    state.action.set(Some(action));
    Ok(unsafe { EndDialog(window, SELECTED)? })
}

fn detail_fields(definition: &MacroDefinition) -> [(u16, &str); 3] {
    [(NAME, definition.name()), (NEEDLE, definition.needle_template()), (REPLACEMENT, definition.replacement_template())]
}

fn fail(window: HWND, state: &Catalog<'_>, error: MacroLibraryDialogError) {
    *state.failure.borrow_mut() = Some(error);
    let _ = unsafe { EndDialog(window, FAILED) };
}

fn terminated(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

fn set_exact_text(window: HWND, id: u16, value: &str) -> Result<(), MacroLibraryDialogError> {
    let expected = terminated(value);
    unsafe { SetDlgItemTextW(window, id.into(), PCWSTR(expected.as_ptr()))? };
    verify_text(window, id, &expected)
}

fn verify_text(window: HWND, id: u16, expected: &[u16]) -> Result<(), MacroLibraryDialogError> {
    let field = unsafe { GetDlgItem(Some(window), id.into())? };
    let length = i32::try_from(expected.len() - 1).map_err(|_| MacroLibraryDialogError::DisplayUnavailable)?;
    if unsafe { GetWindowTextLengthW(field) } != length {
        return Err(MacroLibraryDialogError::DisplayUnavailable);
    }
    let mut actual = vec![0; expected.len()];
    if unsafe { GetWindowTextW(field, &mut actual) } != length || actual != expected {
        return Err(MacroLibraryDialogError::DisplayUnavailable);
    }
    Ok(())
}

fn native_template() -> Vec<u32> {
    const STATIC: u16 = 0x0082;
    const EDIT: u16 = 0x0081;
    const BUTTON: u16 = 0x0080;
    const LIST: u16 = 0x0083;
    const LABEL: u16 = u16::MAX;
    const TAB: u32 = WS_TABSTOP.0;
    const READ_ONLY: u32 = TAB | WS_BORDER.0 | ES_READONLY as u32;
    const LINE: u32 = READ_ONLY | ES_AUTOHSCROLL as u32;
    const WRAPPED: u32 = READ_ONLY | WS_VSCROLL.0 | (ES_MULTILINE | ES_AUTOVSCROLL) as u32;
    const LIST_STYLE: u32 = TAB | WS_BORDER.0 | WS_VSCROLL.0 | (LBS_NOINTEGRALHEIGHT | LBS_NOTIFY) as u32;
    let controls = [
        (LABEL, STATIC, [12, 13, 35, 12], 0, "업무"),
        (WORKSPACE, EDIT, [52, 10, 318, 15], LINE, ""),
        (LABEL, STATIC, [12, 37, 120, 12], 0, "저장된 정의"),
        (DEFINITIONS, LIST, [12, 54, 120, 99], LIST_STYLE, ""),
        (RUN_MASTER_LINE_INSTITUTION, BUTTON, [12, 157, 120, 18], TAB, "바탕쪽 기관 값으로 실행"),
        (NESTED_CAPTION_END, BUTTON, [12, 180, 120, 18], TAB, "위쪽 캡션 기록·실행"),
        (LABEL, STATIC, [145, 37, 66, 12], 0, "선택한 이름"),
        (NAME, EDIT, [214, 34, 156, 15], LINE, ""),
        (LABEL, STATIC, [145, 55, 225, 12], 0, "찾을 템플릿"),
        (NEEDLE, EDIT, [145, 70, 225, 53], WRAPPED, ""),
        (LABEL, STATIC, [145, 132, 225, 12], 0, "바꿀 템플릿"),
        (REPLACEMENT, EDIT, [145, 147, 225, 32], WRAPPED, ""),
        (NESTED_BOTTOM_CAPTION_END, BUTTON, [145, 182, 120, 18], TAB, "아래쪽 캡션 기록·실행"),
        (RENAME, BUTTON, [278, 182, 92, 18], TAB, "이름 변경"),
        (STATUS, STATIC, [12, 210, 256, 17], 0, ""),
        (DELETE_RECORDING, BUTTON, [278, 207, 92, 18], TAB, "업무 기록 삭제"),
        (NEW, BUTTON, [12, 233, 78, 18], TAB, "새 정의"),
        (RUN, BUTTON, [92, 233, 66, 18], TAB, "본문 실행"),
        (RUN_CELL, BUTTON, [162, 233, 66, 18], TAB, "셀 치환 기록"),
        (DELETE, BUTTON, [232, 233, 56, 18], TAB, "삭제 요청"),
        (CANCEL, BUTTON, [292, 233, 78, 18], TAB | BS_DEFPUSHBUTTON as u32, "취소"),
        (RECORD_SECTION, BUTTON, [12, 256, 100, 18], TAB, "구역 용지 기록"),
        (RUN_SECTION, BUTTON, [118, 256, 100, 18], TAB, "구역 기록 실행"),
        (SAVE_BLANK_TABLE, BUTTON, [12, 371, 124, 18], TAB, "빈 표 레시피 저장"),
        (RECORD_CENTER, BUTTON, [12, 394, 124, 18], TAB, "문단 정렬 기록"),
        (ALIGNMENT_TARGET, 0x0085, [278, 394, 92, 82], TAB | CBS_DROPDOWNLIST as u32 | WS_VSCROLL.0, ""),
        (RUN_CENTER, BUTTON, [145, 394, 124, 18], TAB, "문단 정렬 기록 실행"),
        (RECORD_MASTER_POSITION, BUTTON, [12, 417, 124, 18], TAB, "바탕쪽 위치 기록"),
        (RUN_MASTER_POSITION, BUTTON, [145, 417, 124, 18], TAB, "바탕쪽 위치 기록 실행"),
        (RECORD_TABLE_ROW_BREAK, BUTTON, [12, 440, 57, 18], TAB, "행 나눔 기록"),
        (RECORD_TABLE_CELL_BREAK, BUTTON, [72, 440, 57, 18], TAB, "셀 나눔 기록"),
        (RECORD_TABLE_NO_BREAK, BUTTON, [132, 440, 78, 18], TAB, "나누지 않음 기록"),
        (RUN_TABLE_ROW_BREAK, BUTTON, [213, 440, 62, 18], TAB, "쪽 나눔 실행"),
        (RECORD_PNG_RESIZE, BUTTON, [12, 463, 124, 18], TAB, "PNG 크기 기록"),
        (RUN_PNG_RESIZE, BUTTON, [145, 463, 124, 18], TAB, "PNG 크기 기록 실행"),
        (RECORD_PARAGRAPH_STYLE, BUTTON, [12, 486, 124, 18], TAB, "본문 스타일 기록"),
        (RUN_PARAGRAPH_STYLE, BUTTON, [145, 486, 124, 18], TAB, "문단 스타일 기록 실행"),
        (RECORD_HEADING_REPEAT, BUTTON, [12, 509, 124, 18], TAB, "제목 행 반복 기록"),
        (RUN_HEADING_REPEAT, BUTTON, [145, 509, 124, 18], TAB, "제목 행 반복 기록 실행"),
        (RUN_RECORDED_CELL, BUTTON, [278, 371, 92, 18], TAB, "셀 기록 실행"),
        (RUN_BLANK_TABLE, BUTTON, [145, 371, 124, 18], TAB, "빈 표 레시피 실행"),
        (RECORD_BACKGROUND, BUTTON, [12, 348, 124, 18], TAB, "구역 단색 배경 기록"),
        (RUN_BACKGROUND, BUTTON, [145, 348, 124, 18], TAB, "구역 배경 기록 실행"),
        (RECORD_BODY, BUTTON, [12, 325, 124, 18], TAB, "본문 선택 치환 기록"),
        (RUN_BODY, BUTTON, [145, 325, 124, 18], TAB, "본문 기록 실행"),
        (DRAFT_LETTER, BUTTON, [12, 302, 100, 18], TAB, "공문 기본 초안"),
        (DRAFT_PLAN, BUTTON, [118, 302, 100, 18], TAB, "계획 기본 초안"),
        (DRAFT_RESULTS, BUTTON, [224, 302, 146, 18], TAB, "결과 보고 기본 초안"),
        (COPY_FORM, BUTTON, [224, 256, 54, 18], TAB, "열린 양식 사본"),
        (COPY_FORM_FROM_FILE, BUTTON, [281, 256, 42, 18], TAB, "파일 사본"),
        (REGISTERED_FORM, BUTTON, [326, 256, 44, 18], TAB, "등록 양식"),
        (RECORD_FINAL_TWO_LINE, BUTTON, [148, 279, 120, 18], TAB, "마지막 본문 두 줄 삽입"),
        (COPY_FORM_STORY, BUTTON, [274, 279, 96, 18], TAB, "머리말·꼬리말 사본"),
        (RUN_FINAL_TWO_LINE, BUTTON, [278, 325, 92, 18], TAB, "두 줄 기록 실행"),
        (EXPORT_FINAL_TWO_LINE, BUTTON, [278, 716, 92, 18], TAB, "두 줄 기록 내보내기"),
        (IMPORT_FINAL_TWO_LINE, BUTTON, [278, 417, 92, 18], TAB, "두 줄 기록 가져오기"),
        (RECORD_RECTANGLE_AXIS, BUTTON, [278, 440, 92, 18], TAB, "사각형 크기 기록"),
        (RUN_RECTANGLE_AXIS, BUTTON, [278, 463, 92, 18], TAB, "사각형 기록 실행"),
        (RECORD_SIMPLE_ROW, BUTTON, [278, 486, 92, 18], TAB, "표 빈 행 기록"),
        (RUN_SIMPLE_ROW, BUTTON, [278, 509, 92, 18], TAB, "빈 행 기록 실행"),
        (EXPORT_MANUAL, BUTTON, [12, 532, 124, 18], TAB, "반복 작업 기록 내보내기"),
        (IMPORT_MANUAL, BUTTON, [145, 532, 124, 18], TAB, "반복 작업 기록 가져오기"),
        (REPLAY_LEGACY_BODY, BUTTON, [278, 532, 92, 18], TAB, "레거시 본문 재생"),
        (REQUEST_MANUAL_MODEL_SAVE, BUTTON, [278, 555, 92, 18], TAB, "AI 재생과 기록 저장"),
        (REQUEST_MANUAL_MODEL, BUTTON, [12, 555, 124, 18], TAB, "업무 기록 AI 요청"),
        (RECORD_BODY_LINE, BUTTON, [145, 555, 124, 18], TAB, "본문 한 줄 입력 기록"),
        (RECORD_LEFT_COLUMN, BUTTON, [12, 578, 60, 18], TAB, "왼쪽 열 기록"),
        (RECORD_SIMPLE_COLUMN, BUTTON, [75, 578, 61, 18], TAB, "오른쪽 열 기록"),
        (RUN_SIMPLE_COLUMN, BUTTON, [145, 578, 124, 18], TAB, "빈 열 기록 실행"),
        (RECORD_EMPTY_COLUMN_DELETE, BUTTON, [12, 601, 124, 18], TAB, "표 빈 열 삭제 기록"),
        (RUN_EMPTY_COLUMN_DELETE, BUTTON, [145, 601, 124, 18], TAB, "빈 열 삭제 실행"),
        (RECORD_EMPTY_ROW_DELETE, BUTTON, [12, 624, 124, 18], TAB, "표 빈 행 삭제 기록"),
        (RUN_EMPTY_ROW_DELETE, BUTTON, [145, 624, 124, 18], TAB, "빈 행 삭제 실행"),
        (RECORD_SECTION_LINE_NUMBERS, BUTTON, [278, 578, 92, 18], TAB, "구역 줄 번호 기록"),
        (RUN_SECTION_LINE_NUMBERS, BUTTON, [278, 601, 92, 18], TAB, "줄 번호 기록 실행"),
        (RECORD_MASTER_LINE, BUTTON, [278, 647, 92, 18], TAB, "바탕쪽 편집 기록"),
        (RUN_MASTER_LINE, BUTTON, [278, 670, 92, 18], TAB, "바탕쪽 기록 실행"),
        (RECORD_FIXED_COLUMNS, BUTTON, [12, 670, 124, 18], TAB, "구역 1·2단 전환 기록"),
        (RUN_FIXED_COLUMNS, BUTTON, [145, 670, 124, 18], TAB, "구역 단 전환 실행"),
        (REQUEST_MANUAL_MODEL_COLUMNS_REMAP, BUTTON, [278, 348, 92, 18], TAB, "다른 구역 단 재생(AI)"),
        (RECORD_SECTION_TABS, BUTTON, [12, 647, 124, 18], TAB, "구역 기본 탭 기록"),
        (RUN_SECTION_TABS, BUTTON, [145, 647, 124, 18], TAB, "기본 탭 기록 실행"),
        (CELL_BOLD_RECORDING, BUTTON, [278, 624, 92, 18], TAB, "셀 굵기 기록·실행"),
        (CELL_CENTER_RECORDING, BUTTON, [12, 693, 87, 18], TAB, "셀 가로 가운데"),
        (CELL_LEFT_RECORDING, BUTTON, [103, 693, 84, 18], TAB, "셀 가로 왼쪽"),
        (CELL_RIGHT_RECORDING, BUTTON, [191, 693, 84, 18], TAB, "셀 가로 오른쪽"),
        (CELL_VERTICAL_ALIGNMENT_RECORDING, BUTTON, [279, 693, 91, 18], TAB, "셀 세로 정렬 기록·실행"),
        (PNG_PLACEMENT_RECORDING, BUTTON, [12, 716, 124, 18], TAB, "PNG 배치 기록·실행"),
        (RECIPE_EXTENSION, BUTTON, [145, 716, 124, 18], TAB, "구역·쪽·표·개체 기록·실행"),
        (IMPORT_DEFINITION, BUTTON, [12, 279, 130, 18], TAB, "이전 정의 가져오기"),
    ];
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, controls.len() as u16, 0, 0, 383, 745, 0, 0];
    units.extend("저장된 반복 치환".encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, text) in controls {
        if units.len() % 2 != 0 {
            units.push(0);
        }
        let style = style | (WS_CHILD | WS_VISIBLE).0 | if class == BUTTON { BS_NOTIFY as u32 } else { 0 };
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definition_rows_cannot_look_like_two_line_recording_rows() {
        let shared = "동일 이름";
        let recording = format!("{TWO_LINE_ROW_PREFIX}{shared}");
        assert_eq!(definition_row_label(shared), shared);
        assert_eq!(definition_row_label(&recording), "[정의] [두 줄] 동일 이름");
        let escaped = definition_row_label(&recording);
        assert_eq!(definition_row_label(&escaped), "[정의] [정의] [두 줄] 동일 이름");
        assert_ne!(definition_row_label(&escaped), escaped);
        assert_ne!(definition_row_label(&recording), recording);
    }

    #[test]
    fn missing_owner_cannot_display_the_catalog() {
        assert!(matches!(show_macro_library(HWND::default(), "업무", &[], &[]), Err(MacroLibraryDialogError::InvalidOwner)));
    }
}
