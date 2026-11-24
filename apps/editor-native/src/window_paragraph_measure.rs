use super::{FindDialog, HWND, WPARAM, WindowState, WM_KEYDOWN, invalidate, pressed};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{VK_CONTROL, VK_D, VK_F, VK_F5, VK_F6, VK_F7, VK_F8, VK_G, VK_I, VK_MENU, VK_SHIFT},
    WindowsAndMessaging::WM_SYSKEYDOWN,
};

#[derive(Clone, Copy)]
pub(super) enum ParagraphMeasure {
    Left(i32),
    Right(i32),
    Both(i32),
    FirstLine(i32),
}

pub(super) fn measure_shortcut(message: u32, input: WPARAM) -> Option<ParagraphMeasure> {
    if !matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN) || !pressed(VK_CONTROL.0) {
        return None;
    }
    // HWP stores paragraph geometry in 200 units per point.
    let point = 200;
    match (pressed(VK_MENU.0), pressed(VK_SHIFT.0), input.0 as u16) {
        (true, false, key) if key == VK_F5.0 => Some(ParagraphMeasure::Left(-point)),
        (true, false, key) if key == VK_F6.0 => Some(ParagraphMeasure::Left(point)),
        (true, false, key) if key == VK_F7.0 => Some(ParagraphMeasure::Right(point)),
        (true, false, key) if key == VK_F8.0 => Some(ParagraphMeasure::Right(-point)),
        (false, false, key) if key == VK_F5.0 => Some(ParagraphMeasure::FirstLine(-point)),
        (false, false, key) if key == VK_F6.0 => Some(ParagraphMeasure::FirstLine(point)),
        (false, false, key) if key == VK_F7.0 => Some(ParagraphMeasure::Both(-point)),
        (false, false, key) if key == VK_F8.0 => Some(ParagraphMeasure::Both(point)),
        // Ctrl+Shift+E and Ctrl+Shift+O already belong to Export PDF and Open.
        (false, true, key) if key == VK_G.0 => Some(ParagraphMeasure::Left(point)),
        (false, true, key) if key == VK_D.0 => Some(ParagraphMeasure::Right(point)),
        (false, true, key) if key == VK_F.0 => Some(ParagraphMeasure::Right(-point)),
        (false, true, key) if key == VK_I.0 => Some(ParagraphMeasure::FirstLine(point)),
        _ => None,
    }
}

impl WindowState {
    pub(super) fn handle_paragraph_measure(&self, hwnd: HWND, message: u32, input: WPARAM) -> bool {
        let Some(measure) = measure_shortcut(message, input) else { return false };
        self.apply_paragraph_measure(hwnd, measure);
        true
    }

    fn apply_paragraph_measure(&self, hwnd: HWND, measure: ParagraphMeasure) {
        self.run_body_format_shortcut(hwnd, |preview| {
            let (left, right, indent) = match measure {
                ParagraphMeasure::Left(delta) => (delta, 0, 0),
                ParagraphMeasure::Right(delta) => (0, delta, 0),
                ParagraphMeasure::Both(delta) => (delta, delta, 0),
                ParagraphMeasure::FirstLine(delta) => (0, 0, delta),
            };
            preview.adjust_body_paragraph_measure(left, right, indent);
        });
    }

    pub(super) fn run_body_format_shortcut(&self, hwnd: HWND, edit: impl FnOnce(&mut super::Preview)) {
        if self.file_prompt.get() || self.tsf_is_composing() || self.text_drag.get().is_some()
            || !self.find_dialog.try_borrow().is_ok_and(|dialog| dialog.as_ref().and_then(FindDialog::window).is_none())
        {
            return;
        }
        let Ok(preview) = self.preview.try_borrow() else { return };
        let target = preview.body_formatting_target();
        let tab = self.active_document_tab();
        drop(preview);
        if !self.drain_tsf(hwnd, false) || self.active_document_tab() != tab
            || !self.tsf.try_borrow().is_ok_and(|tsf| tsf.as_ref().is_none_or(|session| {
                !session.lock_is_active() && session.document_change_ready()
            }))
        {
            return;
        }
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        if preview.matches_body_formatting_target(&target) {
            edit(&mut preview);
            self.sync_active_tsf(&mut preview);
            invalidate(hwnd);
        }
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_paragraph_measure_test.rs"]
mod tests;
