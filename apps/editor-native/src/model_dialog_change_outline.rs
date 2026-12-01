//! Structure list of the change-approval window (N029).
//!
//! The two read-only panes keep the exact text the user approves. The list above them names the
//! document structures that text changes and moves both panes to the selected one.

use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    UI::WindowsAndMessaging::{
        GetClientRect, GetDlgItem, GetWindowLongPtrW, GetWindowRect, LB_ADDSTRING, LB_GETCURSEL, LBN_SELCHANGE,
        LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, MapDialogRect, SW_HIDE, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW,
        SetWindowPos, ShowWindow, WS_BORDER, WS_TABSTOP, WS_VSCROLL,
    },
};

use super::{
    ACTION, CANCEL, Control, DIALOG_STATE, DOCUMENT_CHANGE_AFTER_LABEL, DOCUMENT_CHANGE_BEFORE_LABEL, DialogState,
    EDIT_AFTER, EDIT_BEFORE, ModelDialogError, STATIC, control, document_change_work_area, native_error, run_dialog,
    set_text, text_change_review,
};
use crate::review_structure::{ReviewStructure, StructureSource};

#[cfg(all(test, windows, feature = "native-isolated-desktop-tests"))]
#[path = "model_dialog_change_outline_test.rs"]
mod desktop_tests;

pub(crate) const CHANGE_OUTLINE_LABEL: u16 = 126;
pub(crate) const CHANGE_OUTLINE: u16 = 127;

/// Mnemonic and fixed start of the list label. The counts by structure kind follow it.
pub(crate) const CHANGE_OUTLINE_HEADING: &str = "변경 구조(&S)";

const LIST_BOX: u16 = 0x0083;
/// Dialog units by which the list and its label push the two panes and the buttons down.
const OUTLINE_SPACE: u16 = 52;
const LIST_HEIGHT: i32 = 34;
const MIN_LIST_HEIGHT: i32 = 20;
/// Height of the two-pane templates this list is added to.
const BASE_HEIGHT: u16 = 272;

// Edit-control messages from winuser.h.
const EM_SETSEL: u32 = 0x00B1;
const EM_LINESCROLL: u32 = 0x00B6;
const EM_LINEFROMCHAR: u32 = 0x00C9;
const EM_GETFIRSTVISIBLELINE: u32 = 0x00CE;

const OUTLINE_CONTROLS: [Control; 2] = [
    control(CHANGE_OUTLINE_LABEL, STATIC, [12, 12, 354, 11], 0, CHANGE_OUTLINE_HEADING),
    control(CHANGE_OUTLINE, LIST_BOX, [12, 25, 354, LIST_HEIGHT as u16],
        (WS_TABSTOP.0 | WS_BORDER.0 | WS_VSCROLL.0) | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32, ""),
];

/// Asks for approval of the exact before/after text and lists the document structures it changes.
///
/// `base` is a two-pane template: cancel, before label and pane, after label and pane, action.
/// `source` is the kind the caller knows it edits, or the units its producer typed. Without
/// either the units are read from the text.
pub(super) fn confirm(
    owner: HWND, title: &str, before: &str, after: &str, base: &[Control; 6], source: impl Into<StructureSource>,
) -> Result<bool, ModelDialogError> {
    // Reject text the window cannot show before reading its structure.
    text_change_review(before, after, false)?;
    let structure: ReviewStructure = source.into().resolve(before, after);
    let mut state = text_change_review(before, after, false)?;
    state.outline = Some(&structure);
    run_dialog(owner, &state, title, BASE_HEIGHT + OUTLINE_SPACE, &outlined(base))
}

/// Keeps Cancel first for the initial focus, then follows the visual order: list, panes, action.
fn outlined(base: &[Control; 6]) -> Vec<Control> {
    let mut controls = Vec::with_capacity(base.len() + OUTLINE_CONTROLS.len());
    for (index, source) in base.iter().enumerate() {
        let mut item = *source;
        item.geometry[1] += OUTLINE_SPACE;
        match index {
            1 => item.id = DOCUMENT_CHANGE_BEFORE_LABEL,
            3 => item.id = DOCUMENT_CHANGE_AFTER_LABEL,
            _ => {}
        }
        controls.push(item);
        if index == 0 {
            controls.extend(OUTLINE_CONTROLS);
        }
    }
    controls
}

/// Fills the list and fits the window to the work area. Other dialogs are left as they are.
pub(super) fn initialize(window: HWND, state: &DialogState<'_>) -> Result<(), ModelDialogError> {
    let Some(structure) = state.outline else { return Ok(()) };
    set_text(window, CHANGE_OUTLINE_LABEL, &format!("{CHANGE_OUTLINE_HEADING} {}", structure.summary()))?;
    let list = unsafe { GetDlgItem(Some(window), i32::from(CHANGE_OUTLINE)) }.map_err(native_error)?;
    for (index, row) in structure.rows().iter().enumerate() {
        let row: Vec<u16> = row.encode_utf16().chain([0]).collect();
        let added = unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(row.as_ptr() as isize))) };
        if added.0 != index as isize {
            return Err(ModelDialogError::TextUnavailable);
        }
    }
    fit(window)
}

/// Moves both panes to the structure selected in the list. Returns whether the command was the list's.
pub(super) fn select(window: HWND, word: WPARAM) -> bool {
    if word.0 as u16 != CHANGE_OUTLINE || (word.0 >> 16) as u32 != LBN_SELCHANGE as u32 {
        return false;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) } as *const DialogState<'_>;
    // The modal call that owns the state outlives every command of its window.
    let Some(structure) = (unsafe { pointer.as_ref() }).and_then(|state| state.outline) else { return true };
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(CHANGE_OUTLINE)) }) else { return true };
    let row = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
    let Some((before, after)) = usize::try_from(row).ok().and_then(|row| structure.row_target(row)) else {
        return true;
    };
    reveal(window, EDIT_BEFORE, before);
    reveal(window, EDIT_AFTER, after);
    true
}

/// Puts the caret at a UTF-16 position of a pane and scrolls its line to the top of the pane.
fn reveal(window: HWND, pane: u16, position: usize) {
    let Ok(pane) = (unsafe { GetDlgItem(Some(window), i32::from(pane)) }) else { return };
    unsafe {
        SendMessageW(pane, EM_SETSEL, Some(WPARAM(position)), Some(LPARAM(position as isize)));
        let line = SendMessageW(pane, EM_LINEFROMCHAR, Some(WPARAM(position)), None).0;
        let first = SendMessageW(pane, EM_GETFIRSTVISIBLELINE, None, None).0;
        SendMessageW(pane, EM_LINESCROLL, None, Some(LPARAM(line - first)));
    }
}

fn fit(window: HWND) -> Result<(), ModelDialogError> {
    // Without a known work area the window keeps its template layout.
    let Ok(area) = document_change_work_area(window) else { return Ok(()) };
    let mut frame = RECT::default();
    unsafe { GetWindowRect(window, &mut frame) }.map_err(native_error)?;
    let natural_width = frame.right - frame.left;
    let natural_height = frame.bottom - frame.top;
    let width = natural_width.min(area.right - area.left);
    let height = natural_height.min(area.bottom - area.top);
    if width <= 0 || height <= 0 {
        return Err(ModelDialogError::TextUnavailable);
    }
    let left = frame.left.clamp(area.left, area.right - width);
    let top = frame.top.clamp(area.top, area.bottom - height);
    if (left, top, width, height) == (frame.left, frame.top, natural_width, natural_height) {
        return Ok(());
    }
    unsafe { SetWindowPos(window, None, left, top, width, height, SWP_NOACTIVATE | SWP_NOZORDER) }
        .map_err(native_error)?;
    if (width, height) != (natural_width, natural_height) {
        reflow(window)?;
    }
    Ok(())
}

/// Lays the controls out in a window smaller than its template.
///
/// The panes and buttons keep the sizes they have without the list. The list takes at most a
/// fifth of the pane space, then gives way to its one-line summary, then to nothing.
fn reflow(window: HWND) -> Result<(), ModelDialogError> {
    let mut client = RECT::default();
    unsafe { GetClientRect(window, &mut client) }.map_err(native_error)?;
    let pixels = |x, y| {
        let mut rect = RECT { right: x, bottom: y, ..Default::default() };
        unsafe { MapDialogRect(window, &mut rect) }.map_err(native_error)?;
        Ok::<_, ModelDialogError>((rect.right, rect.bottom))
    };
    let (margin_x, margin_y) = pixels(12, 10)?;
    let (button_gap, label_height) = pixels(4, 11)?;
    let (button_width, button_height) = pixels(70, 16)?;
    let (min_width, min_pane_height) = pixels(100, 26)?;
    let (_, label_gap) = pixels(0, 2)?;
    let (_, row_gap) = pixels(0, 7)?;
    let (_, footer_gap) = pixels(0, 9)?;
    let (_, stack_gap) = pixels(0, 4)?;
    let (_, outline_gap) = pixels(0, 5)?;
    let (_, full_list_height) = pixels(0, LIST_HEIGHT)?;
    let (_, min_list_height) = pixels(0, MIN_LIST_HEIGHT)?;

    let content_width = client.right - 2 * margin_x;
    let stacked = content_width < 2 * button_width + button_gap;
    let footer_height = if stacked { 2 * button_height + stack_gap } else { button_height };
    let available = client.bottom - 2 * margin_y - 2 * (label_height + label_gap) - row_gap - footer_gap - footer_height;
    if content_width < min_width || available < 2 * min_pane_height {
        return Err(ModelDialogError::TextUnavailable);
    }
    let list_height = full_list_height.min(available / 5);
    let heading = label_height + outline_gap;
    let show_list = list_height >= min_list_height
        && available - heading - label_gap - list_height >= 2 * min_pane_height;
    let show_label = show_list || available - heading >= 2 * min_pane_height;

    let place = |id: u16, x, y, width, height| {
        let child = unsafe { GetDlgItem(Some(window), i32::from(id)) }.map_err(native_error)?;
        unsafe { SetWindowPos(child, None, x, y, width, height, SWP_NOACTIVATE | SWP_NOZORDER) }
            .map_err(native_error)
    };
    let hide = |id: u16| {
        if let Ok(child) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            // A hidden control leaves the tab order and the accessible tree.
            let _ = unsafe { ShowWindow(child, SW_HIDE) };
        }
    };
    let mut y = margin_y;
    let mut pane_space = available;
    if show_label {
        place(CHANGE_OUTLINE_LABEL, margin_x, y, content_width, label_height)?;
        y += label_height;
        pane_space -= heading;
    } else {
        hide(CHANGE_OUTLINE_LABEL);
    }
    if show_list {
        y += label_gap;
        place(CHANGE_OUTLINE, margin_x, y, content_width, list_height)?;
        y += list_height;
        pane_space -= label_gap + list_height;
    } else {
        hide(CHANGE_OUTLINE);
    }
    if show_label {
        y += outline_gap;
    }
    for (label, field, pane_height) in [
        (DOCUMENT_CHANGE_BEFORE_LABEL, EDIT_BEFORE, pane_space / 2),
        (DOCUMENT_CHANGE_AFTER_LABEL, EDIT_AFTER, pane_space - pane_space / 2),
    ] {
        place(label, margin_x, y, content_width, label_height)?;
        y += label_height + label_gap;
        place(field, margin_x, y, content_width, pane_height)?;
        y += pane_height + row_gap;
    }
    let cancel_left = client.right - margin_x - button_width;
    let cancel_top = client.bottom - margin_y - button_height;
    let (apply_left, apply_top) = if stacked {
        (cancel_left, cancel_top - button_height - stack_gap)
    } else {
        (cancel_left - button_width - button_gap, cancel_top)
    };
    place(CANCEL, cancel_left, cancel_top, button_width, button_height)?;
    place(ACTION, apply_left, apply_top, button_width, button_height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{AGENT_EDIT_CONTROLS, BUTTON, EDIT};

    #[test]
    fn outline_follows_cancel_and_moves_the_two_panes_down_without_changing_them() {
        let controls = outlined(&AGENT_EDIT_CONTROLS);
        assert_eq!(controls.iter().map(|item| item.id).collect::<Vec<_>>(), [
            CANCEL, CHANGE_OUTLINE_LABEL, CHANGE_OUTLINE, DOCUMENT_CHANGE_BEFORE_LABEL, EDIT_BEFORE,
            DOCUMENT_CHANGE_AFTER_LABEL, EDIT_AFTER, ACTION,
        ]);
        assert_eq!(controls.iter().map(|item| item.class).collect::<Vec<_>>(),
            [BUTTON, STATIC, LIST_BOX, STATIC, EDIT, STATIC, EDIT, BUTTON]);
        // The label directly before the list in window order is what names the list for assistive tools.
        assert_eq!(controls[1].text, CHANGE_OUTLINE_HEADING);
        assert_ne!(controls[2].style & WS_TABSTOP.0, 0);
        for (shifted, source) in controls.iter().filter(|item| !matches!(item.id, CHANGE_OUTLINE_LABEL | CHANGE_OUTLINE))
            .zip(&AGENT_EDIT_CONTROLS)
        {
            assert_eq!(shifted.geometry[1], source.geometry[1] + OUTLINE_SPACE);
            assert_eq!((shifted.geometry[0], shifted.geometry[2], shifted.geometry[3], shifted.style, shifted.text),
                (source.geometry[0], source.geometry[2], source.geometry[3], source.style, source.text));
        }
        // Nothing overlaps from the top of the list down to the buttons.
        let rows: Vec<_> = controls[1..7].iter().map(|item| (item.geometry[1], item.geometry[1] + item.geometry[3])).collect();
        assert!(rows.windows(2).all(|pair| pair[0].1 <= pair[1].0), "{rows:?}");
        assert!(controls.iter().all(|item| item.geometry[1] + item.geometry[3] <= BASE_HEIGHT + OUTLINE_SPACE));
    }
}
