use std::cell::{Cell, RefCell};
use std::fmt;

use jueony_editor_native::{HeaderFooterKind, HeaderFooterPages};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{CAccPropServices, IAccPropServices, Name_Property_GUID};
use windows::Win32::UI::Controls::{EM_GETSEL, EM_POSFROMCHAR, EM_SETLIMITTEXT, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetActiveWindow, GetFocus, GetKeyState, GetKeyboardState, IsWindowEnabled, SetFocus, SetKeyboardState,
    VK_CONTROL, VK_LEFT, VK_MENU, VK_SHIFT, VK_V,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
    ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NOHIDESEL, ES_READONLY, ES_WANTRETURN, EndDialog,
    GetCaretPos, GetDlgItem, GetParent, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IDCANCEL, IDOK, OBJID_CLIENT, PostMessageW, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_APP, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_INITDIALOG, WM_KEYDOWN, WM_KILLFOCUS, WM_SYSCHAR, WM_SYSKEYDOWN,
    WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{Error, PCWSTR, Result as WinResult, w};

pub(crate) const EDIT: u16 = 610;
const RESTORE_SELECTION: u32 = WM_APP + 41;
const MESSAGE: u16 = 611;
const APPLY: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FAILED: isize = 3;
const MAX_UNITS: usize = 4096;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

#[derive(Debug)]
pub(crate) enum StoryDialogError {
    InvalidOwner,
    InvalidText,
    Windows(Error),
}

impl fmt::Display for StoryDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidOwner | Self::Windows(_) => "텍스트 편집 창을 열 수 없습니다.",
            Self::InvalidText => "한 줄의 텍스트만 편집할 수 있습니다.",
        })
    }
}

impl std::error::Error for StoryDialogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self { Self::Windows(error) => Some(error), _ => None }
    }
}

pub(crate) fn edit_story_text(
    owner: HWND, kind: HeaderFooterKind, pages: HeaderFooterPages, original: &str,
    initial_selection: Option<(usize, usize)>,
) -> Result<(Option<String>, Option<(usize, usize)>), StoryDialogError> {
    let title = match kind { HeaderFooterKind::Header => "머리말 편집", HeaderFooterKind::Footer => "꼬리말 편집" };
    let label = match pages {
        HeaderFooterPages::All => "모든 쪽에 적용되는 원본 선언 편집",
        HeaderFooterPages::Even => "짝수 쪽에 적용되는 원본 선언 편집",
        HeaderFooterPages::Odd => "홀수 쪽에 적용되는 원본 선언 편집",
    };
    let (text, units) = show_native_text(owner, title, label, original, false, initial_selection, SelectionCapture::Original, Some(TextDialogAction::Convertible), false)?;
    let selection = units.and_then(|(start, end)| {
        let byte = |offset| original.char_indices().map(|(index, _)| index).chain([original.len()])
            .find(|&index| original[..index].encode_utf16().count() == offset);
        Some((byte(start)?, byte(end)?))
    });
    Ok((text, selection))
}

pub(crate) fn edit_object_caption(owner: HWND, original: &str) -> Result<Option<String>, StoryDialogError> {
    edit_single_line(owner, "개체 캡션 마지막 문단 편집", "선택한 본문 표 또는 그림에 적용", original)
}

pub(crate) fn edit_single_line(
    owner: HWND, title: &str, label: &str, original: &str,
) -> Result<Option<String>, StoryDialogError> {
    show_native_text(owner, title, label, original, false, None, SelectionCapture::Off, None, false).map(|(text, _)| text)
}

/// Text of any number of lines, as `\n`.
pub(crate) fn edit_lines(owner: HWND, title: &str, label: &str, original: &str) -> Result<Option<String>, StoryDialogError> {
    let text = original.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\r\n");
    show_native_text(owner, title, label, &text, false, None, SelectionCapture::Off, None, true).map(|(text, _)| text)
}

pub(crate) fn edit_labeled_single_line(
    owner: HWND, title: &str, label: &str, original: &str,
) -> Result<Option<String>, StoryDialogError> {
    show_native_text(owner, title, label, original, false, None, SelectionCapture::Off,
        Some(TextDialogAction::EditName(label)), false).map(|(text, _)| text)
}

pub(crate) fn edit_tracked_single_line(
    owner: HWND, title: &str, label: &str, original: &str, view: Option<Option<(usize, usize)>>,
) -> Result<(Option<String>, Option<(usize, usize)>), StoryDialogError> {
    let (edited, units) = show_native_text(owner, title, label, original, false, view.flatten(),
        if view.is_some() { SelectionCapture::Original } else { SelectionCapture::Off }, None, false)?;
    Ok((edited, utf16_selection(original, units)))
}

/// The 각주/미주 box: [`edit_tracked_single_line`] whose context menu (and Alt+F9, Alt+Shift+F9)
/// runs 글자 바꾸기 on the box's block, as Hangul converts a block in a note being edited (12-16).
pub(crate) fn edit_tracked_note_line(
    owner: HWND, title: &str, label: &str, original: &str, view: Option<Option<(usize, usize)>>,
) -> Result<(Option<String>, Option<(usize, usize)>), StoryDialogError> {
    let (edited, units) = show_native_text(owner, title, label, original, false, view.flatten(),
        if view.is_some() { SelectionCapture::Original } else { SelectionCapture::Off }, Some(TextDialogAction::Convertible), false)?;
    Ok((edited, utf16_selection(original, units)))
}

/// The box of a 머리말/꼬리말 or 각주/미주 of several paragraphs holding 숨은 설명 or 글자 겹치기
/// (Hangul 2024 edits such a story on the page, 12-18): `original` holds a line a paragraph
/// (joined by `\n`, given back so) with their marks, and its context menu offers 글자 바꾸기,
/// 글자 겹치기 and 숨은 설명 as the one-line boxes do. `caret` (a byte of `original`) is where the
/// caret starts. Enter splits a paragraph and a line break taken out joins two (12-18).
pub(crate) fn edit_story_lines(
    owner: HWND, title: &str, label: &str, original: &str, caret: Option<usize>,
) -> Result<Option<String>, StoryDialogError> {
    let shown = original.replace('\n', "\r\n");
    let selection = caret.filter(|&byte| original.is_char_boundary(byte)).map(|byte| {
        let at = byte + original[..byte].matches('\n').count();
        (at, at)
    });
    show_native_text(owner, title, label, &shown, false, selection, SelectionCapture::Off, Some(TextDialogAction::Convertible), true)
        .map(|(text, _)| text)
}

/// G091·N014: a group line edit that opens with `initial` and returns the selection in the
/// confirmed line, which is the original line when it was not changed.
pub(crate) fn edit_tracked_group_line(
    owner: HWND, title: &str, label: &str, original: &str, initial: Option<(usize, usize)>,
) -> Result<(Option<String>, Option<(usize, usize)>), StoryDialogError> {
    let (edited, units) = show_native_text(owner, title, label, original, false, initial,
        SelectionCapture::Edited, None, false)?;
    let range = edited.as_deref().and_then(|text| utf16_selection(text, units));
    Ok((edited, range))
}

pub(crate) fn inspect_cell_input_field(
    owner: HWND, original: &str, selection: (usize, usize),
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    if !valid_text(original) {
        return Err(StoryDialogError::InvalidText);
    }
    let (_, units) = show_native_text(owner, "표 셀 누름틀 값 보기", "읽기 전용", original, true,
        Some(selection), SelectionCapture::Original, None, false)?;
    Ok(utf16_selection(original, units))
}

pub(crate) fn inspect_group_text_box(
    owner: HWND, text: &str, selection: Option<(usize, usize)>,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    confirm_read_only_selection(owner, "그룹 글상자 문단 보기", text, selection)
}

/// Read-only view of a text box story in a table cell: one paragraph, or two to sixteen.
pub(crate) fn inspect_cell_text_box(
    owner: HWND, text: &str, selection: Option<(usize, usize)>,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    if text.contains("\r\n") {
        view_text_box_paragraph_selection(owner, text, selection)
    } else {
        confirm_read_only_selection(owner, "표 셀 글상자 보기", text, selection)
    }
}

pub(crate) fn inspect_nested_group_text_box(
    owner: HWND, text: &str, selection: Option<(usize, usize)>,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    confirm_read_only_selection(owner, "중첩 그룹 글상자 문단 보기", text, selection)
}

pub(crate) fn utf16_selection(original: &str, units: Option<(usize, usize)>) -> Option<(usize, usize)> {
    units.and_then(|(anchor, focus)| {
        let byte = |offset| original.char_indices().map(|(index, _)| index).chain([original.len()])
            .find(|&index| original[..index].encode_utf16().count() == offset);
        Some((byte(anchor)?, byte(focus)?))
    })
}

#[cfg(test)]
#[test]
fn g099_four_paragraph_native_utf16_selection_rejects_partial_units() {
    use jueony_editor_native::view_preferences::footnote_view::ParagraphFootnoteSelection;

    let text = "  가🙂다\r\n라😀끝\r\n셋째 문단\r\n마🙂지막 줄";
    let selected = ("  가🙂다\r\n라😀끝\r\n셋째 문단\r\n마🙂".len(), "  가".len());
    assert_eq!(utf16_selection(text, Some((24, 3))), Some(selected));
    assert!(ParagraphFootnoteSelection::<4>::range_is_valid(text, selected));
    for surrogate in [4, 10, 23] {
        assert_eq!(utf16_selection(text, Some((24, surrogate))), None);
    }
    for separator in [6, 12, 19] {
        for legal in [separator, separator + 2] {
            let range = utf16_selection(text, Some((24, legal))).unwrap();
            assert!(ParagraphFootnoteSelection::<4>::range_is_valid(text, range));
        }
        let between = utf16_selection(text, Some((24, separator + 1))).unwrap();
        assert!(!ParagraphFootnoteSelection::<4>::range_is_valid(text, between));
        assert!(!ParagraphFootnoteSelection::<4>::range_is_valid(text, (between.1, between.0)));
    }
}

#[cfg(test)]
#[test]
fn g099_kept_header_selection_goes_to_units_and_back_for_the_box_on_the_page() {
    let header = "나😀라";
    let kept = ("나😀".len(), "나".len());
    assert_eq!(byte_selection_units(header, kept), Some((3, 1)));
    assert_eq!(utf16_selection(header, byte_selection_units(header, kept)), Some(kept));
    assert_eq!(byte_selection_units(header, (header.len(), 0)), Some((4, 0)));
    // Inside a character, or past the text, nothing is kept.
    assert_eq!(byte_selection_units(header, (1, 0)), None);
    assert_eq!(byte_selection_units(header, (header.len() + 1, 0)), None);
}

#[cfg(test)]
#[test]
fn g099_paired_footnotes_keep_their_own_native_utf16_ranges() {
    use jueony_editor_native::view_preferences::footnote_view::TwoParagraphFootnoteSelection;

    for (text, units, bytes, partial, separator) in [
        ("  가🙂다\r\n라😀끝", (12, 3), ("  가🙂다\r\n라😀끝".len(), "  가".len()), 4, 7),
        ("  다른🚀 각주\r\n끝🧪둘", (14, 4), ("  다른🚀 각주\r\n끝🧪".len(), "  다른".len()), 5, 10),
    ] {
        assert_eq!(utf16_selection(text, Some(units)), Some(bytes));
        assert!(TwoParagraphFootnoteSelection::range_is_valid(text, bytes));
        assert_eq!(utf16_selection(text, Some((units.0, partial))), None);
        let in_crlf = utf16_selection(text, Some((units.0, separator))).unwrap();
        assert!(!TwoParagraphFootnoteSelection::range_is_valid(text, in_crlf));
    }
}

pub(crate) fn edit_text_box(
    owner: HWND, original: &str, initial: Option<(usize, usize)>, tracked: bool,
) -> Result<(Option<String>, Option<(usize, usize)>), StoryDialogError> {
    let capture = if tracked { SelectionCapture::Edited } else { SelectionCapture::Off };
    let (edited, units) = show_native_text(owner, "글상자 마지막 문단 편집", "선택한 본문 글상자에 적용",
        original, false, initial, capture, Some(TextDialogAction::Convertible), false)?;
    let range = edited.as_deref().zip(units).and_then(|(text, (anchor, focus))| {
        let byte = |offset| text.char_indices().map(|(index, _)| index).chain([text.len()])
            .find(|&index| text[..index].encode_utf16().count() == offset);
        Some((byte(anchor)?, byte(focus)?))
    });
    Ok((edited, range))
}

pub(crate) fn view_text_box_paragraph_selection(
    owner: HWND, text: &str, initial: Option<(usize, usize)>,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    use jueony_editor_native::view_preferences::text_box_view::TextBoxView;
    if !TextBoxView::story_range_is_valid(text, (0, 0)) {
        return Err(StoryDialogError::InvalidText);
    }
    let lines = text.split("\r\n").count() as u8;
    let valid = |range| TextBoxView::story_range_is_valid(text, range);
    let (confirmed, units) = show_native_text(
        owner, "글상자 문단 보기", "읽기 전용 · 확인하면 선택 위치를 기억합니다.",
        text, true, initial.filter(|&range| valid(range)), SelectionCapture::Paragraphs(lines), None, true,
    )?;
    Ok(confirmed.and_then(|_| utf16_selection(text, units)).filter(|&range| valid(range)))
}

pub(crate) fn view_paragraph_footnote<const PARAGRAPHS: u8>(
    owner: HWND, text: &str, initial: Option<(usize, usize)>,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    use jueony_editor_native::view_preferences::footnote_view::ParagraphFootnoteSelection;

    let title = match PARAGRAPHS {
        2 => return view_two_paragraph_selection(owner, "각주 두 문단 보기", text, initial),
        3 => "각주 세 문단 보기",
        4 => "각주 네 문단 보기",
        0 => "각주 여러 문단 보기",
        _ => return Err(StoryDialogError::InvalidText),
    };
    let valid = |range| ParagraphFootnoteSelection::<PARAGRAPHS>::range_is_valid(text, range);
    if !valid((0, 0)) {
        return Err(StoryDialogError::InvalidText);
    }
    let (confirmed, units) = show_native_text(
        owner, title, "읽기 전용 · 확인하면 선택 위치를 기억합니다.",
        text, true, Some(initial.filter(|&range| valid(range)).unwrap_or((0, 0))),
        SelectionCapture::Paragraphs(if PARAGRAPHS == 0 { text.split("\r\n").count() as u8 } else { PARAGRAPHS }), None, true,
    )?;
    Ok(confirmed.and_then(|_| utf16_selection(text, units)).filter(|&range| valid(range)))
}

/// Read-only view of a three- or four-paragraph header or footer.
pub(crate) fn view_paragraph_header_footer(
    owner: HWND, title: &str, text: &str, styles: &[[u8; 32]], initial: Option<(usize, usize)>,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    use jueony_editor_native::view_preferences::ParagraphStorySelection;
    let valid = |range| ParagraphStorySelection::range_is_valid(text, styles, range);
    if !valid((0, 0)) {
        return Err(StoryDialogError::InvalidText);
    }
    let (confirmed, units) = show_native_text(
        owner, title, "읽기 전용 · 확인하면 선택 위치를 기억합니다.",
        text, true, Some(initial.filter(|&range| valid(range)).unwrap_or((0, 0))),
        SelectionCapture::Paragraphs(styles.len() as u8), None, true,
    )?;
    Ok(confirmed.and_then(|_| utf16_selection(text, units)).filter(|&range| valid(range)))
}

/// Read-only view of a footnote owned by a direct table cell, of one to sixteen paragraphs.
pub(crate) fn view_cell_footnote(
    owner: HWND, text: &str, paragraphs: usize, initial: Option<(usize, usize)>,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    view_page_footnote(owner, "표 셀 각주 보기", text, paragraphs, initial)
}

/// Read-only view of the only footnote of a body text box, of one to sixteen paragraphs.
pub(crate) fn view_text_box_footnote(
    owner: HWND, text: &str, paragraphs: usize, initial: Option<(usize, usize)>,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    view_page_footnote(owner, "글상자 각주 보기", text, paragraphs, initial)
}

fn view_page_footnote(
    owner: HWND, title: &str, text: &str, paragraphs: usize, initial: Option<(usize, usize)>,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    use jueony_editor_native::view_preferences::footnote_view::CellFootnoteSelection;
    let valid = |range| CellFootnoteSelection::range_is_valid(text, range);
    if paragraphs != text.split("\r\n").count() || !valid((0, 0)) {
        return Err(StoryDialogError::InvalidText);
    }
    if paragraphs == 1 {
        return Ok(confirm_read_only_selection(owner, title, text, initial)?.filter(|&range| valid(range)));
    }
    let lines = u8::try_from(paragraphs).map_err(|_| StoryDialogError::InvalidText)?;
    let (confirmed, units) = show_native_text(
        owner, title, "읽기 전용 · 확인하면 선택 위치를 기억합니다.",
        text, true, Some(initial.filter(|&range| valid(range)).unwrap_or((0, 0))),
        SelectionCapture::Paragraphs(lines), None, true,
    )?;
    Ok(confirmed.and_then(|_| utf16_selection(text, units)).filter(|&range| valid(range)))
}

pub(crate) fn view_two_paragraph_header_footer(
    owner: HWND, title: &str, text: &str, initial: Option<(usize, usize)>,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    view_two_paragraph_selection(owner, title, text, initial)
}

fn view_two_paragraph_selection(
    owner: HWND, title: &str, text: &str, initial: Option<(usize, usize)>,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    use jueony_editor_native::view_preferences::text_box_view::TextBoxView;
    if text.split("\r\n").count() != 2 || !TextBoxView::paragraph_range_is_valid(text, (0, 0)) {
        return Err(StoryDialogError::InvalidText);
    }
    let (confirmed, units) = show_native_text(
        owner, title, "읽기 전용 · 확인하면 선택 위치를 기억합니다.",
        text, true, Some(initial.unwrap_or((0, 0))), SelectionCapture::Paragraphs(2), None, true,
    )?;
    Ok(confirmed.and_then(|_| utf16_selection(text, units))
        .filter(|&range| TextBoxView::paragraph_range_is_valid(text, range)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SelectionCapture {
    Off,
    Original,
    ConfirmReadOnly,
    Edited,
    Paragraphs(u8),
}

pub(crate) fn confirm_cell_endnote_selection(
    owner: HWND, original: &str, initial: Option<(usize, usize)>,
    save_as: &dyn Fn(HWND, (usize, usize)) -> String,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    if !valid_text(original) {
        return Err(StoryDialogError::InvalidText);
    }
    let (approved, units) = show_native_text(
        owner, "표 셀 미주 읽기", "읽기 전용 · Alt+V 다른 이름으로 저장 · 확인하면 선택 범위를 기억합니다.",
        original, true, Some(initial.unwrap_or((0, 0))), SelectionCapture::ConfirmReadOnly,
        Some(TextDialogAction::CellEndnoteSaveAs(save_as)), false,
    )?;
    Ok(approved.filter(|text| text == original).and_then(|_| utf16_selection(original, units)))
}

fn confirm_read_only_selection(
    owner: HWND, title: &str, original: &str, initial: Option<(usize, usize)>,
) -> Result<Option<(usize, usize)>, StoryDialogError> {
    if !valid_text(original) {
        return Err(StoryDialogError::InvalidText);
    }
    let (approved, units) = show_native_text(
        owner, title, "읽기 전용 · 확인하면 선택 범위를 기억합니다.",
        original, true, Some(initial.unwrap_or((0, 0))), SelectionCapture::ConfirmReadOnly, None, false,
    )?;
    Ok(approved.filter(|text| text == original).and_then(|_| utf16_selection(original, units)))
}

pub(crate) fn inspect_text(owner: HWND, title: &str, label: &str, text: &str) -> Result<(), StoryDialogError> {
    show_native_text(owner, title, label, text, true, None, SelectionCapture::Off, None, false).map(|_| ())
}

pub(crate) fn inspect_selected_text(owner: HWND, title: &str, label: &str, text: &str) -> Result<(), StoryDialogError> {
    show_native_text(owner, title, label, text, true, Some((0, text.len())), SelectionCapture::Off, None, true).map(|_| ())
}

pub(crate) fn inspect_reference_cell(owner: HWND, address: &str, text: &str) -> Result<(), StoryDialogError> {
    show_native_text(owner, "Excel 원본 셀 · 읽기 전용", address, text, true, None,
        SelectionCapture::Off, None, true).map(|_| ())
}

pub(crate) fn inspect_text_with_child(
    owner: HWND, title: &str, label: &str, text: &str, child_title: &str,
    open_child: &dyn Fn(HWND) -> Result<String, String>,
) -> Result<(), StoryDialogError> {
    show_native_text(owner, title, label, text, true, None, SelectionCapture::Off,
        Some(TextDialogAction::Child(child_title, open_child)), false).map(|_| ())
}

pub(crate) const STYLE_UP: u16 = 612;
pub(crate) const STYLE_DOWN: u16 = 613;
pub(crate) const CHILD_ACTION: u16 = 614;

struct StyleMove<'a> {
    available: [bool; 2],
    apply: &'a dyn Fn(usize) -> Result<(), &'static str>,
}

enum TextDialogAction<'a> {
    StyleMove(StyleMove<'a>),
    Child(&'a str, &'a dyn Fn(HWND) -> Result<String, String>),
    EditName(&'a str),
    CellEndnoteSaveAs(&'a dyn Fn(HWND, (usize, usize)) -> String),
    /// 글자 바꾸기 on the box's block from its context menu (머리말/꼬리말 and 글상자 boxes).
    Convertible,
    /// The 숨은 설명 window's 숨은 설명 지우기 button: it sets the cell and closes the window
    /// without applying the text; Shift+Esc applies the text, as Hangul's 닫기 does.
    RemoveComment(&'a Cell<bool>),
}

pub(crate) const REMOVE_ACTION: u16 = 615;

pub(crate) fn edit_single_line_with_child(
    owner: HWND, title: &str, label: &str, original: &str, child_title: &str,
    open_child: &dyn Fn(HWND) -> Result<String, String>,
) -> Result<Option<String>, StoryDialogError> {
    show_native_text(owner, title, label, original, false, None, SelectionCapture::Off,
        Some(TextDialogAction::Child(child_title, open_child)), false).map(|(text, _)| text)
}

pub(crate) fn edit_style_name(
    owner: HWND, title: &str, label: &str, original: &str, available: [bool; 2],
    apply: &dyn Fn(usize) -> Result<(), &'static str>,
) -> Result<Option<String>, StoryDialogError> {
    show_native_text(owner, title, label, original, false, None,
        SelectionCapture::Off, Some(TextDialogAction::StyleMove(StyleMove { available, apply })), false).map(|(text, _)| text)
}

pub(crate) fn edit_paste_choice_text(owner: HWND, initial: &str) -> Result<Option<String>, StoryDialogError> {
    let text = initial.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\r\n");
    show_native_text(owner, "골라 붙이기 — 텍스트만", "외부 서식 없이 넣을 텍스트를 확인하세요 (최대 4096 UTF-16 단위).",
        &text, false, None, SelectionCapture::Off, None, true).map(|(text, _)| text)
}

/// What the 숨은 설명 window says above its text: what a line is, and that the `objects` tables
/// and objects of the comment, which it does not show, stay.
pub(crate) fn hidden_comment_label(objects: usize) -> String {
    let kept = if objects == 0 {
        "고치지 않은 글자의 글자 모양과 문단 모양은 그대로 둡니다.".to_owned()
    } else {
        format!("글자·문단 모양은 그대로 두고, 표·개체 {objects}개는 보이지 않지만 그대로 남습니다.")
    };
    format!("숨은 설명 내용 (줄마다 한 문단, ↵는 강제 줄 나눔). {kept}")
}

/// What the 숨은 설명 window ends with.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HiddenCommentEdit {
    /// 닫기 (or Shift+Esc): the comment takes this text, a line for each paragraph.
    Change(String),
    /// 숨은 설명 지우기: the comment goes, with all it holds.
    Remove,
}

/// What the window's outcome means: removal wins over a text that was never applied.
pub(crate) fn hidden_comment_outcome(text: Option<String>, removed: bool) -> Option<HiddenCommentEdit> {
    if removed {
        return Some(HiddenCommentEdit::Remove);
    }
    text.map(|text| HiddenCommentEdit::Change(text.replace("\r\n", "\n").replace('\r', "\n")))
}

/// 고치기 on a 숨은 설명: its text, a line for each of its paragraphs, with the caret before the
/// first letter. Hangul 2024 opens the 숨은 설명 itself for editing, the caret at its start, with
/// a 숨은 설명 tab holding 숨은 설명 지우기 and 닫기 (Shift+Esc) (12-14, 12-15, 12-17); Jueony has
/// no such screen and shows its text here, with the same two commands (닫기 applies the text,
/// as leaving Hangul's screen keeps what was typed; 취소 or Esc leaves it unchanged). `objects`
/// is how many tables and objects the comment holds besides the text.
pub(crate) fn edit_hidden_comment(owner: HWND, text: &str, objects: usize) -> Result<Option<HiddenCommentEdit>, StoryDialogError> {
    let removed = Cell::new(false);
    let (text, _) = show_native_text(owner, "숨은 설명", &hidden_comment_label(objects), &text.replace('\n', "\r\n"), false, Some((0, 0)),
        SelectionCapture::Off, Some(TextDialogAction::RemoveComment(&removed)), true)?;
    Ok(hidden_comment_outcome(text, removed.get()))
}

pub(crate) fn edit_body_insert_paragraphs(owner: HWND) -> Result<Option<String>, StoryDialogError> {
    show_native_text(owner, "본문 여러 문단 삽입 제안", "2~3문단을 줄마다 하나씩 입력하세요. 문구는 이 문서에만 사용됩니다.",
        "", false, None, SelectionCapture::Off, None, true).map(|(text, _)| text)
}

fn show_native_text(
    owner: HWND, title: &str, label: &str, original: &str, read_only: bool,
    selection: Option<(usize, usize)>, capture: SelectionCapture, action: Option<TextDialogAction<'_>>, multiline: bool,
) -> Result<(Option<String>, Option<(usize, usize)>), StoryDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(StoryDialogError::InvalidOwner);
    }
    if (!read_only || matches!(capture, SelectionCapture::Paragraphs(_)))
        && !(if multiline { valid_multiline_text(original) } else { valid_text(original) }) {
        return Err(StoryDialogError::InvalidText);
    }
    let template = native_template(title, label, read_only, multiline, capture, action.as_ref());
    let state = DialogState {
        action, multiline,
        initial: original.encode_utf16().chain([0]).collect(), applied: RefCell::new(None), failure: Cell::new(None),
        capture,
        directed_selection: Cell::new(None),
        initial_selection: selection.and_then(|(a, b)| Some((
            original.get(..a)?.encode_utf16().count(), original.get(..b)?.encode_utf16().count(),
        ))),
    };
    let instance = unsafe { GetModuleHandleW(None) }.map_err(StoryDialogError::Windows)?;
    // The DWORD-aligned template and modal state stay live through the dialog loop.
    let response = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const DialogState) as isize))
    };
    if let Some(error) = state.failure.take() {
        return Err(StoryDialogError::Windows(error));
    }
    let selection = state.directed_selection.get();
    match response {
        response if response == APPLY as isize => Ok((state.applied.into_inner(), selection)),
        response if response == CANCEL as isize => Ok((None, selection)),
        _ => Err(StoryDialogError::Windows(Error::from_thread())),
    }
}

struct DialogState<'a> {
    multiline: bool,
    action: Option<TextDialogAction<'a>>,
    initial: Vec<u16>,
    applied: RefCell<Option<String>>,
    failure: Cell<Option<Error>>,
    capture: SelectionCapture,
    directed_selection: Cell<Option<(usize, usize)>>,
    initial_selection: Option<(usize, usize)>,
}

fn annotate_edit_name(edit: HWND, name: Option<&str>) {
    let Ok(_apartment) = crate::file_dialog::DialogApartment::enter() else { return };
    let Ok(service) = (unsafe { CoCreateInstance::<_, IAccPropServices>(&CAccPropServices, None, CLSCTX_INPROC_SERVER) })
        else { return };
    unsafe {
        if let Some(name) = name {
            let name: Vec<_> = name.encode_utf16().chain([0]).collect();
            let _ = service.SetHwndPropStr(edit, OBJID_CLIENT.0 as u32, 0, Name_Property_GUID, PCWSTR(name.as_ptr()));
        } else {
            let _ = service.ClearHwndProps(edit, OBJID_CLIENT.0 as u32, 0, &[Name_Property_GUID]);
        }
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, data: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(data.0 as *const DialogState) };
        unsafe { SetWindowLongPtrW(window, STATE, data.0) };
        let initialized = (|| -> WinResult<()> {
            let edit = unsafe { GetDlgItem(Some(window), EDIT.into())? };
            unsafe { SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(MAX_UNITS + 1)), None) };
            unsafe { SetDlgItemTextW(window, EDIT.into(), PCWSTR(state.initial.as_ptr()))? };
            if let Some(TextDialogAction::EditName(name)) = state.action.as_ref() {
                annotate_edit_name(edit, Some(name));
            }
            if state.capture != SelectionCapture::Off && !unsafe { SetWindowSubclass(edit, Some(selection_edit_proc), 1, state as *const DialogState as usize) }.as_bool() {
                return Err(Error::from_thread());
            }
            if matches!(state.action, Some(TextDialogAction::Convertible)) {
                crate::edit_box_conversion::clear_block();
            }
            if matches!(state.action, Some(TextDialogAction::Convertible))
                && !unsafe { SetWindowSubclass(edit, Some(conversion_edit_proc), 2, 0) }.as_bool()
            {
                return Err(Error::from_thread());
            }
            if state.initial_selection.is_some() {
                unsafe { PostMessageW(Some(window), RESTORE_SELECTION, WPARAM(0), LPARAM(0))? };
            } else {
                // Start in the text field, as Hangul does, so typing goes straight into it.
                const WM_NEXTDLGCTL: u32 = 0x0028;
                unsafe { PostMessageW(Some(window), WM_NEXTDLGCTL, WPARAM(edit.0 as usize), LPARAM(1))? };
                // WM_NEXTDLGCTL selects the whole text. A view that keeps its selection starts with
                // the caret before the first unit instead, so one key cannot replace the whole story.
                if state.capture != SelectionCapture::Off {
                    unsafe { PostMessageW(Some(edit), EM_SETSEL, WPARAM(0), LPARAM(0))? };
                }
            }
            Ok(())
        })();
        if let Err(error) = initialized { fail(window, state, error); }
        return 1;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, STATE) } as *const DialogState;
    let state = unsafe { pointer.as_ref() };
    if message == WM_DESTROY {
        if matches!(state.and_then(|state| state.action.as_ref()), Some(TextDialogAction::EditName(_)))
            && let Ok(edit) = unsafe { GetDlgItem(Some(window), EDIT.into()) }
        {
            annotate_edit_name(edit, None);
        }
        return 0;
    }
    if message == RESTORE_SELECTION {
        if let Some((anchor, focus)) = state.and_then(|state| state.initial_selection) {
            if let Ok(edit) = unsafe { GetDlgItem(Some(window), EDIT.into()) } {
                if !restore_owned_edit_focus(window, edit) {
                    return 1;
                }
                if let Some(SelectionCapture::Paragraphs(lines)) = state.map(|state| state.capture)
                    && visible_paragraph_endpoints(edit, anchor, focus, lines).is_none()
                {
                    return 1;
                }
                if state.is_some_and(|state| state.capture != SelectionCapture::Off) && anchor > focus {
                    restore_reverse_directed_selection(edit, anchor, focus);
                } else {
                    set_edit_selection(edit, anchor, focus);
                }
            }
        }
        return 1;
    }
    if let Some(TextDialogAction::RemoveComment(removed)) = state.and_then(|state| state.action.as_ref()) {
        if message == WM_COMMAND && word.0 == usize::from(REMOVE_ACTION) {
            removed.set(true);
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            return 1;
        }
        // Shift+Esc is Hangul's 닫기 for the 숨은 설명 screen: it keeps what was typed. Esc
        // reaches the dialog as IDCANCEL with no control handle.
        if message == WM_COMMAND && word.0 == usize::from(CANCEL) && data.0 == 0
            && unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0
            && let Some(state) = state
        {
            if let Err(error) = apply_text(window, state) { fail(window, state, error); }
            return 1;
        }
    }
    if message == WM_CLOSE || message == WM_COMMAND && word.0 == usize::from(CANCEL) {
        if let Some(state) = state { remember_selection(window, state); }
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message == WM_COMMAND && matches!(word.0 as u16, STYLE_UP | STYLE_DOWN) {
        let direction = usize::from(word.0 as u16 == STYLE_DOWN);
        if let Some(TextDialogAction::StyleMove(action)) = state.and_then(|state| state.action.as_ref()) {
            if action.available[direction] {
                match (action.apply)(direction) {
                    Ok(()) => { let _ = unsafe { EndDialog(window, CANCEL as isize) }; }
                    Err(message) => {
                        let message: Vec<_> = message.encode_utf16().chain([0]).collect();
                        let _ = unsafe { SetDlgItemTextW(window, MESSAGE.into(), PCWSTR(message.as_ptr())) };
                    }
                }
            }
        }
        return 1;
    }
    if message == WM_COMMAND && word.0 == usize::from(CHILD_ACTION) {
        if let Some(TextDialogAction::Child(_, open)) = state.and_then(|state| state.action.as_ref()) {
            let status = match open(window) { Ok(status) | Err(status) => status };
            let status: Vec<_> = status.encode_utf16().chain([0]).collect();
            let _ = unsafe { SetDlgItemTextW(window, MESSAGE.into(), PCWSTR(status.as_ptr())) };
        }
        return 1;
    }
    if message != WM_COMMAND || word.0 != usize::from(APPLY) {
        return 0;
    }
    if let Some(state) = state {
        if matches!(state.capture, SelectionCapture::Paragraphs(_)) {
            remember_selection(window, state);
            state.applied.replace(Some(String::new()));
            let _ = unsafe { EndDialog(window, APPLY as isize) };
        } else if let Err(error) = apply_text(window, state) { fail(window, state, error); }
    }
    1
}

fn apply_text(window: HWND, state: &DialogState) -> WinResult<()> {
    let edit = unsafe { GetDlgItem(Some(window), EDIT.into())? };
    let length = unsafe { GetWindowTextLengthW(edit) } as usize;
    if length <= MAX_UNITS {
        let mut units = vec![0; length + 1];
        let read = unsafe { GetWindowTextW(edit, &mut units) } as usize;
        if read == length {
            if let Ok(value) = String::from_utf16(&units[..read]) {
                if if state.multiline { valid_multiline_text(&value) } else { valid_text(&value) } {
                    // A story box's block stays for 편집 > 글자 바꾸기 once the box is gone.
                    if matches!(state.action, Some(TextDialogAction::Convertible)) {
                        crate::edit_box_conversion::remember_block(edit);
                    }
                    remember_selection(window, state);
                    let value = if state.multiline { value.replace("\r\n", "\n") } else { value };
                    state.applied.replace(Some(value));
                    return unsafe { EndDialog(window, APPLY as isize) };
                }
            }
        }
    }
    let message = if state.multiline { w!("입력한 문구를 읽을 수 없습니다.") } else { w!("한 줄의 일반 텍스트를 입력하세요.") };
    unsafe { SetDlgItemTextW(window, MESSAGE.into(), message) }
}

fn restore_owned_edit_focus(dialog: HWND, edit: HWND) -> bool {
    let active_owner = || unsafe {
        GetActiveWindow() == dialog && IsWindowEnabled(dialog).as_bool()
            && IsWindowEnabled(edit).as_bool() && GetDlgItem(Some(dialog), EDIT.into()).ok() == Some(edit)
    };
    if !active_owner() {
        return false;
    }
    if unsafe { GetFocus() } != edit {
        let _ = unsafe { SetFocus(Some(edit)) };
    }
    active_owner() && unsafe { GetFocus() } == edit
}

pub(crate) fn set_edit_selection(edit: HWND, anchor: usize, focus: usize) {
    // The Common Controls 6 EDIT keeps its caret when asked for the range it already holds, so a
    // forward request over the same reversed range would leave the caret on the left. Collapse first.
    if anchor != focus {
        unsafe { SendMessageW(edit, EM_SETSEL, Some(WPARAM(anchor)), Some(LPARAM(anchor as isize))) };
    }
    unsafe { SendMessageW(edit, EM_SETSEL, Some(WPARAM(anchor)), Some(LPARAM(focus as isize))) };
}

pub(super) fn restore_reverse_directed_selection(edit: HWND, anchor: usize, focus: usize) {
    // A standard Win32 EDIT normalizes reversed EM_SETSEL arguments. Extend from the
    // anchor with its own Shift+Left handling so the active endpoint is really on the left.
    set_edit_selection(edit, anchor, anchor);
    let mut saved = [0u8; 256];
    if unsafe { GetKeyboardState(&mut saved) }.is_ok() {
        let mut shifted = saved;
        shifted[VK_CONTROL.0 as usize] = 0;
        shifted[VK_MENU.0 as usize] = 0;
        shifted[VK_SHIFT.0 as usize] = 0x80;
        if unsafe { SetKeyboardState(&shifted) }.is_ok() {
            let mut previous = anchor;
            while previous > focus {
                unsafe { SendMessageW(edit, WM_KEYDOWN, Some(WPARAM(VK_LEFT.0.into())), Some(LPARAM(1))) };
                let (start, end) = edit_selection(edit);
                if end != anchor || start >= previous || start < focus {
                    break;
                }
                previous = start;
            }
            let _ = unsafe { SetKeyboardState(&saved) };
            if previous == focus {
                return;
            }
        }
    }
    set_edit_selection(edit, focus, focus);
}

/// The box's context menu with 글자 바꾸기 (see [`crate::edit_box_conversion`]).
unsafe extern "system" fn conversion_edit_proc(
    edit: HWND, message: u32, word: WPARAM, data: LPARAM, _: usize, _: usize,
) -> windows::Win32::Foundation::LRESULT {
    if message == windows::Win32::UI::WindowsAndMessaging::WM_CONTEXTMENU
        && let Ok(dialog) = unsafe { GetParent(edit) }
    {
        crate::edit_box_conversion::context_menu(edit, dialog, data, &Cell::new(false));
        return windows::Win32::Foundation::LRESULT(0);
    }
    if (message == windows::Win32::UI::WindowsAndMessaging::WM_SYSKEYDOWN || message == windows::Win32::UI::WindowsAndMessaging::WM_KEYDOWN)
        && let Ok(dialog) = unsafe { GetParent(edit) }
        && crate::edit_box_conversion::shortcut(edit, dialog, word, &Cell::new(false))
    {
        return windows::Win32::Foundation::LRESULT(0);
    }
    unsafe { DefSubclassProc(edit, message, word, data) }
}

unsafe extern "system" fn selection_edit_proc(
    edit: HWND, message: u32, word: WPARAM, data: LPARAM, _: usize, reference: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::Foundation::LRESULT;

    let state = unsafe { &*(reference as *const DialogState) };
    if let Some(TextDialogAction::CellEndnoteSaveAs(save_as)) = state.action.as_ref()
        && (message == WM_SYSKEYDOWN && word.0 == usize::from(VK_V.0)
            || message == WM_SYSCHAR && word.0 == usize::from(b'v'))
        && data.0 & (1 << 29) != 0 && unsafe { GetFocus() } == edit
        && unsafe { GetKeyState(i32::from(VK_CONTROL.0)) } >= 0
        && unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } >= 0
    {
        if message == WM_SYSKEYDOWN && data.0 & (1 << 30) == 0
            && let Ok(dialog) = unsafe { GetParent(edit) }
        {
            remember_directed_selection(edit, state);
            if let Some((anchor, focus)) = state.directed_selection.get()
                && let Ok(original) = String::from_utf16(&state.initial[..state.initial.len() - 1])
                && let Some(range) = utf16_selection(&original, Some((anchor, focus)))
            {
                let notice: Vec<_> = save_as(dialog, range).encode_utf16().chain([0]).collect();
                let _ = unsafe { SetDlgItemTextW(dialog, MESSAGE.into(), PCWSTR(notice.as_ptr())) };
                if restore_owned_edit_focus(dialog, edit) {
                    if anchor > focus {
                        restore_reverse_directed_selection(edit, anchor, focus);
                    } else {
                        set_edit_selection(edit, anchor, focus);
                    }
                }
            }
        }
        return LRESULT(0);
    }
    if message == WM_KILLFOCUS {
        remember_directed_selection(edit, state);
    }
    unsafe { DefSubclassProc(edit, message, word, data) }
}

fn remember_directed_selection(edit: HWND, state: &DialogState) {
    let units = unsafe { GetWindowTextLengthW(edit) } as usize;
    if matches!(state.capture, SelectionCapture::Original | SelectionCapture::ConfirmReadOnly | SelectionCapture::Paragraphs(_)) {
        // Other story selections are only reusable against the original text.
        let mut text = vec![0; state.initial.len()];
        if units + 1 != text.len() || unsafe { GetWindowTextW(edit, &mut text) } as usize != units
            || text != state.initial
        {
            state.directed_selection.set(None);
            return;
        }
    }
    if let SelectionCapture::Paragraphs(lines) = state.capture {
        let (start, end) = edit_selection(edit);
        state.directed_selection.set(paragraph_selection_direction(edit, start, end, lines));
        return;
    }
    state.directed_selection.set(line_selection_direction(edit));
}

/// The (anchor, focus) UTF-16 selection of a single-line EDIT, its direction read from the
/// caret; `None` when the caret's side cannot be told.
pub(crate) fn line_selection_direction(edit: HWND) -> Option<(usize, usize)> {
    let units = unsafe { GetWindowTextLengthW(edit) } as usize;
    let (start, end) = edit_selection(edit);
    if start == end {
        return Some((start, end));
    }
    let position = |index| {
        let point = unsafe { SendMessageW(edit, EM_POSFROMCHAR, Some(WPARAM(index)), None) }.0;
        (point != -1).then_some(i32::from(point as i16))
    };
    let mut caret = POINT::default();
    unsafe { GetCaretPos(&mut caret) }.ok()?;
    let start_x = position(start);
    let end_x = position(end);
    match (start_x, end_x) {
        (Some(a), Some(b)) if a == caret.x && b != caret.x => Some((end, start)),
        (Some(a), Some(b)) if a != caret.x && b == caret.x => Some((start, end)),
        // The native single-line edit can omit the position just after the last UTF-16 unit.
        (Some(a), None) if end == units => {
            Some(if a == caret.x { (end, start) } else { (start, end) })
        }
        _ => None,
    }
}

/// Puts back an (anchor, focus) UTF-16 selection with its caret on the focus side.
pub(crate) fn restore_directed_selection(edit: HWND, anchor: usize, focus: usize) {
    if anchor > focus {
        restore_reverse_directed_selection(edit, anchor, focus);
    } else {
        set_edit_selection(edit, anchor, focus);
    }
}

/// The (anchor, focus) UTF-16 units of a byte selection of `original`.
pub(crate) fn byte_selection_units(original: &str, bytes: (usize, usize)) -> Option<(usize, usize)> {
    Some((original.get(..bytes.0)?.encode_utf16().count(), original.get(..bytes.1)?.encode_utf16().count()))
}

/// The visible points of a paragraph selection's two endpoints, or `None` when either is off the
/// shown lines. A standard EDIT answers `EM_POSFROMCHAR` with -1 just after its last unit, as the
/// single-line capture above also allows for; an endpoint at the end of the text is checked
/// through the last unit, whose line it shares, and given back unmeasured (`Some(None)`).
fn visible_paragraph_endpoints(
    edit: HWND, start: usize, end: usize, lines: u8,
) -> Option<(Option<POINT>, Option<POINT>)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::Controls::{EM_GETLINECOUNT, EM_GETRECT};
    if unsafe { SendMessageW(edit, EM_GETLINECOUNT, None, None) }.0 != isize::from(lines) {
        return None;
    }
    let mut bounds = RECT::default();
    unsafe { SendMessageW(edit, EM_GETRECT, None, Some(LPARAM((&raw mut bounds) as isize))) };
    let units = unsafe { GetWindowTextLengthW(edit) } as usize;
    let position = |index: usize| -> Option<Option<POINT>> {
        let measured = if index == units && index > 0 { index - 1 } else { index };
        let value = unsafe { SendMessageW(edit, EM_POSFROMCHAR, Some(WPARAM(measured)), None) }.0;
        let point = POINT { x: i32::from(value as i16), y: i32::from((value >> 16) as i16) };
        (value != -1 && point.x >= bounds.left && point.x < bounds.right
            && point.y >= bounds.top && point.y < bounds.bottom).then_some((measured == index).then_some(point))
    };
    Some((position(start)?, position(end)?))
}

pub(super) fn paragraph_selection_direction(edit: HWND, start: usize, end: usize, lines: u8) -> Option<(usize, usize)> {
    let (first, last) = visible_paragraph_endpoints(edit, start, end, lines)?;
    let mut caret = POINT::default();
    unsafe { GetCaretPos(&mut caret) }.ok()?;
    let same = |point: Option<POINT>| point.map(|point| (point.x, point.y) == (caret.x, caret.y));
    match (same(first), same(last)) {
        (Some(true), Some(true)) | (None, None) if start == end => Some((start, end)),
        (Some(true), Some(false) | None) if start != end => Some((end, start)),
        // With the end of the text unmeasured, a caret away from the start sits at that end.
        (Some(false), Some(true) | None) => Some((start, end)),
        _ => None,
    }
}

fn edit_selection(edit: HWND) -> (usize, usize) {
    let mut start = 0u32;
    let mut end = 0u32;
    unsafe { SendMessageW(edit, EM_GETSEL, Some(WPARAM((&mut start as *mut u32) as usize)),
        Some(LPARAM((&mut end as *mut u32) as isize))) };
    (start as usize, end as usize)
}

fn remember_selection(window: HWND, state: &DialogState) {
    let Ok(edit) = (unsafe { GetDlgItem(Some(window), EDIT.into()) }) else { return };
    if state.capture != SelectionCapture::Off && unsafe { GetFocus() } == edit {
        remember_directed_selection(edit, state);
    }
}

fn valid_multiline_text(value: &str) -> bool {
    value.encode_utf16().take(MAX_UNITS + 1).count() <= MAX_UNITS
        && !value.chars().any(|character| character.is_control() && !matches!(character, '\r' | '\n' | '\t'))
}

fn valid_text(value: &str) -> bool {
    value.encode_utf16().count() <= MAX_UNITS && !value.chars().any(char::is_control)
}

#[cfg(test)]
pub(crate) unsafe extern "system" fn apply_sample_story(owner: HWND, _: u32, timer: usize, _: u32) {
    apply_sample_story_text(owner, timer, w!("가새 머리말📝다"), APPLY);
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) unsafe extern "system" fn apply_sample_footer(owner: HWND, _: u32, timer: usize, _: u32) {
    apply_sample_story_text(owner, timer, w!("꼬리 새📝로"), APPLY);
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) unsafe extern "system" fn cancel_sample_story(owner: HWND, _: u32, timer: usize, _: u32) {
    apply_sample_story_text(owner, timer, w!("취소할 한글📝"), CANCEL);
}

#[cfg(test)]
fn apply_sample_story_text(owner: HWND, timer: usize, replacement: PCWSTR, button: u16) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_ENABLEDPOPUP, GetWindow, KillTimer, PostQuitMessage};

    thread_local! { static ATTEMPTS: Cell<u32> = const { Cell::new(0) }; }
    let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&dialog| dialog != owner);
    let Some(dialog) = popup.filter(|&dialog| unsafe { GetDlgItem(Some(dialog), EDIT.into()) }.is_ok()) else {
        let attempts = ATTEMPTS.with(|n| { let count = n.get() + 1; n.set(count); count });
        if attempts >= 160 {
            let _ = unsafe { KillTimer(Some(owner), timer) };
            if let Some(popup) = popup {
                unsafe { SendMessageW(popup, WM_CLOSE, None, None) };
            } else {
                unsafe { PostQuitMessage(1) };
            }
        }
        return;
    };
    let _ = unsafe { KillTimer(Some(owner), timer) };
    unsafe {
        let _ = SetDlgItemTextW(dialog, EDIT.into(), replacement);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.into())), Some(LPARAM(0)));
        let state = GetWindowLongPtrW(dialog, STATE) as *const DialogState;
        if state.as_ref().is_some_and(|state| state.applied.borrow().is_none()) {
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(CANCEL.into())), Some(LPARAM(0)));
        }
    }
}

fn fail(window: HWND, state: &DialogState, error: Error) {
    state.failure.set(Some(error));
    let _ = unsafe { EndDialog(window, FAILED) };
}

fn native_template(
    title: &str, label: &str, read_only: bool, multiline: bool, capture: SelectionCapture, action: Option<&TextDialogAction<'_>>,
) -> Vec<u32> {
    const BUTTON: u16 = 0x80;
    const FIELD: u16 = 0x81;
    const STATIC: u16 = 0x82;
    let tracked = capture != SelectionCapture::Off;
    let (height, mut fields) = if read_only && capture == SelectionCapture::ConfirmReadOnly {
        let save_as = matches!(action, Some(TextDialogAction::CellEndnoteSaveAs(_)));
        let (height, help_height, edit_y, button_y) = if save_as { (108, 20, 35, 84) } else { (72, 12, 25, 48) };
        let mut fields = vec![
            (u16::MAX, STATIC, [10, 10, 282, help_height], 0, label),
            (EDIT, FIELD, [10, edit_y, 282, 17], WS_TABSTOP.0 | WS_BORDER.0
                | (ES_READONLY | ES_AUTOHSCROLL | ES_NOHIDESEL) as u32, ""),
            (APPLY, BUTTON, [150, button_y, 72, 16], WS_TABSTOP.0, "범위 기억"),
            (CANCEL, BUTTON, [230, button_y, 62, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "닫기"),
        ];
        if save_as {
            fields.push((MESSAGE, STATIC, [10, 57, 282, 22], 0, ""));
        }
        (height, fields)
    } else if read_only && multiline && tracked {
        let extra = match capture {
            // One edit line per paragraph, up to the sixteen-paragraph text box story.
            SelectionCapture::Paragraphs(lines @ 5..=16) => 12 * u16::from(lines - 4),
            _ => 0,
        };
        (144 + extra, vec![
            (u16::MAX, STATIC, [10, 12, 282, 20], 0, label),
            (EDIT, FIELD, [10, 36, 282, 72 + extra], WS_TABSTOP.0 | WS_BORDER.0
                | (ES_MULTILINE | ES_READONLY | ES_NOHIDESEL) as u32, ""),
            (APPLY, BUTTON, [160, 115 + extra, 62, 16], WS_TABSTOP.0, "확인"),
            (CANCEL, BUTTON, [230, 115 + extra, 62, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
        ])
    } else if read_only && tracked {
        (72, vec![
            (CANCEL, BUTTON, [230, 48, 62, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "닫기"),
            (u16::MAX, STATIC, [10, 10, 282, 12], 0, label),
            (EDIT, FIELD, [10, 25, 282, 17], WS_TABSTOP.0 | WS_BORDER.0
                | (ES_READONLY | ES_AUTOHSCROLL | ES_NOHIDESEL) as u32, ""),
        ])
    } else if read_only {
        (144, vec![
            (CANCEL, BUTTON, [230, 115, 62, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "닫기"),
            (u16::MAX, STATIC, [10, 12, 282, 20], 0, label),
            // Long reference texts (shortcut list, command map, license notices) need a visible scroll position.
            (EDIT, FIELD, [10, 36, 282, 72], WS_TABSTOP.0 | WS_BORDER.0 | WS_VSCROLL.0
                | (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY) as u32, ""),
        ])
    } else if multiline {
        (144, vec![
            (u16::MAX, STATIC, [10, 12, 282, 20], 0, label),
            (EDIT, FIELD, [10, 36, 282, 72], WS_TABSTOP.0 | WS_BORDER.0
                | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32, ""),
            (APPLY, BUTTON, [160, 115, 62, 16], WS_TABSTOP.0, "확인"),
            (CANCEL, BUTTON, [230, 115, 62, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
            (MESSAGE, STATIC, [10, 116, 145, 14], 0, ""),
        ])
    } else {
        (100, vec![
            (CANCEL, BUTTON, [230, 75, 62, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
            (if matches!(action, Some(TextDialogAction::StyleMove(_))) { 609 } else { u16::MAX }, STATIC, [10, 12, 282, 12], 0, label),
            (EDIT, FIELD, [10, 29, 282, 17], WS_TABSTOP.0 | WS_BORDER.0 | (ES_AUTOHSCROLL | ES_NOHIDESEL) as u32, ""),
            (MESSAGE, STATIC, [10, 53, 282, 14], 0, ""),
            (APPLY, BUTTON, [160, 75, 62, 16], WS_TABSTOP.0, "적용"),
        ])
    };
    if let Some(TextDialogAction::StyleMove(moves)) = action {
        use windows::Win32::UI::WindowsAndMessaging::WS_DISABLED;
        for (index, (id, x, label)) in [(STYLE_UP, 10, "위로 이동"), (STYLE_DOWN, 80, "아래로 이동")].into_iter().enumerate() {
            let style = if moves.available[index] { WS_TABSTOP.0 } else { WS_DISABLED.0 };
            fields.push((id, BUTTON, [x, 75, 62, 16], style, label));
        }
    }
    if let Some(TextDialogAction::Child(title, _)) = action {
        let y = if read_only {
            fields.push((MESSAGE, STATIC, [10, 17, 282, 17], 0, ""));
            if let Some(label) = fields.iter_mut().find(|field| field.0 == u16::MAX) {
                label.2 = [10, 4, 282, 12];
            }
            115
        } else {
            75
        };
        fields.push((CHILD_ACTION, BUTTON, [10, y, 120, 16], WS_TABSTOP.0, title));
    }
    let mut height = height;
    if let Some(TextDialogAction::RemoveComment(_)) = action {
        // 숨은 설명 지우기 and 닫기 as on Hangul's 숨은 설명 tab, then 취소; the message goes below.
        for field in fields.iter_mut() {
            match field.0 {
                APPLY => field.4 = "닫기",
                MESSAGE => field.2 = [10, 135, 282, 14],
                _ => {}
            }
        }
        fields.push((REMOVE_ACTION, BUTTON, [10, 115, 100, 16], WS_TABSTOP.0, "숨은 설명 지우기"));
        height += 18;
    }
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, fields.len() as u16, 0, 0, 304, height, 0, 0];
    units.extend(title.encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, text) in fields {
        if units.len() % 2 != 0 { units.push(0); }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}


#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod owned_focus_tests {
    use super::*;
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::SetActiveWindow,
        WindowsAndMessaging::{CreateWindowExW, DestroyWindow, GW_ENABLEDPOPUP, GetWindow, KillTimer,
            PostQuitMessage, SetTimer, ShowWindow, SW_SHOWNOACTIVATE, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW},
    };

    const TIMER: usize = 19_020;
    thread_local! {
        static OTHER: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
        static CHECKS: Cell<Option<(bool, bool, bool)>> = const { Cell::new(None) };
        static ATTEMPTS: Cell<u8> = const { Cell::new(0) };
        static SAVED: Cell<bool> = const { Cell::new(false) };
    }

    struct Owner(HWND);
    impl Owner {
        fn create() -> Self {
            Self(unsafe { CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("N020 합성 창"),
                WS_OVERLAPPEDWINDOW, 0, 0, 160, 100, None, None, None, None).unwrap() })
        }
    }
    impl Drop for Owner {
        fn drop(&mut self) { let _ = unsafe { DestroyWindow(self.0) }; }
    }

    #[test]
    fn n020_story_restore_leaves_an_independent_window_active() {
        crate::window::on_test_desktop("N020StoryRestoreOwnership", |_| {
            let owner = Owner::create();
            let other = Owner::create();
            unsafe {
                let _ = ShowWindow(owner.0, SW_SHOWNOACTIVATE);
                let _ = ShowWindow(other.0, SW_SHOWNOACTIVATE);
                let _ = SetActiveWindow(owner.0);
            }
            OTHER.set(other.0);
            CHECKS.set(None);
            ATTEMPTS.set(0);
            SAVED.set(false);
            assert_ne!(unsafe { SetTimer(Some(owner.0), TIMER, 15, Some(probe)) }, 0);
            let result = confirm_cell_endnote_selection(owner.0, "가나다라", Some((9, 3)), &|_, range| {
                SAVED.set(range == (9, 3));
                unsafe {
                    let _ = SetActiveWindow(other.0);
                    let _ = SetFocus(Some(other.0));
                }
                "합성 저장 결과".to_owned()
            });
            let _ = unsafe { KillTimer(Some(owner.0), TIMER) };
            assert_eq!(result.unwrap(), None);
            assert_eq!(CHECKS.take(), Some((true, true, true)));
            assert!(SAVED.get(), "Alt+V must reach the active cell-note dialog before focus changes");
        });
    }

    unsafe extern "system" fn probe(owner: HWND, _: u32, _: usize, _: u32) {
        let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|dialog| *dialog != owner);
        let Some((dialog, edit)) = dialog.and_then(|dialog| {
            unsafe { GetDlgItem(Some(dialog), EDIT.into()) }.ok().map(|edit| (dialog, edit))
        }) else {
            if ATTEMPTS.replace(ATTEMPTS.get() + 1) >= 100 {
                let _ = unsafe { KillTimer(Some(owner), TIMER) };
                if let Some(dialog) = dialog {
                    unsafe { SendMessageW(dialog, WM_CLOSE, None, None) };
                } else {
                    unsafe { PostQuitMessage(1) };
                }
            }
            return;
        };
        let _ = unsafe { KillTimer(Some(owner), TIMER) };
        set_edit_selection(edit, 0, 0);
        let other = OTHER.get();
        unsafe {
            let _ = SetActiveWindow(other);
            let _ = SetFocus(Some(other));
        }
        let independent_active = unsafe { GetActiveWindow() == other && GetFocus() == other };
        unsafe { SendMessageW(dialog, RESTORE_SELECTION, None, None); }
        let inactive_restore_preserved = independent_active && edit_selection(edit) == (0, 0)
            && unsafe { GetActiveWindow() == other && GetFocus() == other };

        let _ = unsafe { SetActiveWindow(dialog) };
        unsafe { SendMessageW(dialog, RESTORE_SELECTION, None, None); }
        let active_restore_applied = edit_selection(edit) == (1, 3)
            && unsafe { GetActiveWindow() == dialog && GetFocus() == edit };

        unsafe { SendMessageW(edit, WM_SYSKEYDOWN, Some(WPARAM(usize::from(VK_V.0))), Some(LPARAM(1 | 1 << 29))); }
        let nested_restore_preserved = unsafe { GetActiveWindow() == other && GetFocus() == other };
        CHECKS.set(Some((inactive_restore_preserved, active_restore_applied, nested_restore_preserved)));
        unsafe { SendMessageW(dialog, WM_CLOSE, None, None); }
    }
}
