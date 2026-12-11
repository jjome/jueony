use super::{FindDialog, HWND, WPARAM, WindowState, WM_KEYDOWN, invalidate, pressed};
use jueony_editor_native::ParagraphAlignment;
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{VK_CONTROL, VK_D, VK_E, VK_F, VK_F5, VK_F6, VK_F7, VK_F8, VK_G, VK_I, VK_MENU, VK_O, VK_SHIFT},
    WindowsAndMessaging::WM_SYSKEYDOWN,
};

#[path = "window_paragraph_margin_keys.rs"]
mod margin_keys;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ParagraphMeasure {
    Left(i32),
    Right(i32),
    Both(i32),
    FirstLine(i32),
}

/// N022: which of Ctrl+F7 and Ctrl+F8 widens both paragraph margins. Hancom's published
/// shortcut table and the files an installed Hancom 2024 saved disagree on this one pair,
/// so the direction is a profile setting. Every other chord has one direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum BothMarginKeys {
    /// Ctrl+F7 widens and Ctrl+F8 narrows, as recorded from an installed Hancom 2024.
    #[default]
    InstalledHancom,
    /// Ctrl+F7 narrows and Ctrl+F8 widens, as Hancom's published shortcut table lists them.
    PublishedTable,
}

/// The paragraph measure of one Ctrl chord. It is pure so that the whole table can be
/// checked without a window and compared with a Hancom installation key by key.
pub(super) fn measure_for_chord(alt: bool, shift: bool, key: u16, both: BothMarginKeys) -> Option<ParagraphMeasure> {
    // HWP stores paragraph geometry in 200 units per point.
    let point = 200;
    let widen_both = match both {
        BothMarginKeys::InstalledHancom => point,
        BothMarginKeys::PublishedTable => -point,
    };
    match (alt, shift, key) {
        (true, false, key) if key == VK_F5.0 => Some(ParagraphMeasure::Left(-point)),
        (true, false, key) if key == VK_F6.0 => Some(ParagraphMeasure::Left(point)),
        (true, false, key) if key == VK_F7.0 => Some(ParagraphMeasure::Right(point)),
        (true, false, key) if key == VK_F8.0 => Some(ParagraphMeasure::Right(-point)),
        (false, false, key) if key == VK_F5.0 => Some(ParagraphMeasure::FirstLine(-point)),
        (false, false, key) if key == VK_F6.0 => Some(ParagraphMeasure::FirstLine(point)),
        (false, false, key) if key == VK_F7.0 => Some(ParagraphMeasure::Both(widen_both)),
        (false, false, key) if key == VK_F8.0 => Some(ParagraphMeasure::Both(-widen_both)),
        // Hangul gives Ctrl+Shift+E and Ctrl+Shift+O the same measures as Ctrl+Alt+F5 and Ctrl+F5.
        (false, true, key) if key == VK_E.0 => Some(ParagraphMeasure::Left(-point)),
        (false, true, key) if key == VK_O.0 => Some(ParagraphMeasure::FirstLine(-point)),
        (false, true, key) if key == VK_G.0 => Some(ParagraphMeasure::Left(point)),
        (false, true, key) if key == VK_D.0 => Some(ParagraphMeasure::Right(point)),
        (false, true, key) if key == VK_F.0 => Some(ParagraphMeasure::Right(-point)),
        (false, true, key) if key == VK_I.0 => Some(ParagraphMeasure::FirstLine(point)),
        _ => None,
    }
}

/// Recognizes a paragraph measure chord. The amount uses the default direction of
/// Ctrl+F7 and Ctrl+F8; `handle_paragraph_measure` applies the profile setting.
pub(super) fn measure_shortcut(message: u32, input: WPARAM) -> Option<ParagraphMeasure> {
    if !matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN) || !pressed(VK_CONTROL.0) {
        return None;
    }
    measure_for_chord(pressed(VK_MENU.0), pressed(VK_SHIFT.0), input.0 as u16, BothMarginKeys::default())
}

impl WindowState {
    pub(super) fn handle_paragraph_measure(&self, hwnd: HWND, message: u32, input: WPARAM) -> bool {
        let Some(measure) = measure_shortcut(message, input) else { return false };
        // Only Ctrl+F7 and Ctrl+F8 produce a both-margins measure.
        let measure = match measure {
            ParagraphMeasure::Both(delta) if self.both_margin_keys() == BothMarginKeys::PublishedTable =>
                ParagraphMeasure::Both(-delta),
            measure => measure,
        };
        self.apply_paragraph_measure(hwnd, measure);
        true
    }

    fn apply_paragraph_measure(&self, hwnd: HWND, measure: ParagraphMeasure) {
        let (left, right, indent) = match measure {
            ParagraphMeasure::Left(delta) => (delta, 0, 0),
            ParagraphMeasure::Right(delta) => (0, delta, 0),
            ParagraphMeasure::Both(delta) => (delta, delta, 0),
            ParagraphMeasure::FirstLine(delta) => (0, 0, delta),
        };
        if self.cell_has_focus() || self.cell_view_active() {
            self.apply_cell_measure_shortcut(hwnd, left, right, indent);
            return;
        }
        self.run_body_format_shortcut(hwnd, |preview| {
            preview.adjust_body_paragraph_measure(left, right, indent);
        });
    }

    fn apply_cell_measure_shortcut(&self, hwnd: HWND, left: i32, right: i32, indent: i32) {
        use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
        if !self.format_shortcut_available() || unsafe { GetFocus() } != hwnd
            || !self.active_document_allows_cell_edit()
        {
            return;
        }
        let Some(target) = self.preview.try_borrow().ok().and_then(|preview| preview.editable_cell_margin_target()) else { return };
        let tab = self.active_document_tab();
        if !self.drain_tsf(hwnd, false) || self.active_document_tab() != tab
            || !self.format_shortcut_available() || !self.format_shortcut_tsf_ready()
            || unsafe { GetFocus() } != hwnd || !self.active_document_allows_cell_edit()
        {
            return;
        }
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        match preview.adjust_cell_paragraph_measure(target, left, right, indent) {
            Ok(true) => self.sync_active_tsf(&mut preview),
            Ok(false) if indent != 0 => preview.show_notice("선택한 셀 문단의 첫 줄 위치가 조절 한계에 있습니다."),
            Ok(false) => preview.show_notice("선택한 셀 문단의 여백이 조절 한계에 있습니다."),
            Err(_) if indent != 0 => preview.show_notice("선택한 셀 문단의 첫 줄 위치를 바꿀 수 없습니다."),
            Err(_) => preview.show_notice("선택한 셀 문단의 여백을 바꿀 수 없습니다."),
        }
        invalidate(hwnd);
    }

    /// 표 셀 캐럿의 문단 정렬. 셀 여백 키와 같은 입력·문서 확인을 거친다.
    pub(super) fn apply_cell_alignment_shortcut(&self, hwnd: HWND, alignment: ParagraphAlignment) {
        use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
        if !self.format_shortcut_available() || unsafe { GetFocus() } != hwnd
            || !self.active_document_allows_cell_edit()
        {
            return;
        }
        let Some(target) = self.preview.try_borrow().ok().and_then(|preview| preview.editable_cell_margin_target()) else {
            return self.set_notice(hwnd, "정렬할 셀의 첫 문단에 캐럿을 놓으세요.");
        };
        let tab = self.active_document_tab();
        if !self.drain_tsf(hwnd, false) || self.active_document_tab() != tab
            || !self.format_shortcut_available() || !self.format_shortcut_tsf_ready()
            || unsafe { GetFocus() } != hwnd || !self.active_document_allows_cell_edit()
        {
            return;
        }
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        match preview.align_cell_paragraph(target, alignment) {
            Ok(true) => self.sync_active_tsf(&mut preview),
            Ok(false) => preview.show_notice("현재 셀 문단에 같은 정렬이 적용되어 있습니다."),
            Err(_) => preview.show_notice("현재 셀 문단에는 왼쪽·가운데·오른쪽 정렬만 바꿀 수 있습니다."),
        }
        invalidate(hwnd);
    }

    fn format_shortcut_available(&self) -> bool {
        !self.file_prompt.get() && !self.tsf_is_composing() && self.text_drag.get().is_none()
            && self.find_dialog.try_borrow().is_ok_and(|dialog| dialog.as_ref().and_then(FindDialog::window).is_none())
    }

    fn format_shortcut_tsf_ready(&self) -> bool {
        self.tsf.try_borrow().is_ok_and(|tsf| tsf.as_ref().is_none_or(|session| {
            !session.lock_is_active() && session.document_change_ready()
        }))
    }

    pub(super) fn run_body_format_shortcut(&self, hwnd: HWND, edit: impl FnOnce(&mut super::Preview)) {
        if !self.format_shortcut_available() { return; }
        let Ok(preview) = self.preview.try_borrow() else { return };
        let target = preview.body_formatting_target();
        let tab = self.active_document_tab();
        drop(preview);
        if !self.drain_tsf(hwnd, false) || self.active_document_tab() != tab || !self.format_shortcut_tsf_ready() {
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

#[cfg(test)]
mod g021_chords {
    use super::ParagraphMeasure::{Both, FirstLine, Left, Right};
    use super::*;

    const POINT: i32 = 200;

    #[test]
    fn g021_each_chord_moves_one_measure_by_one_point() {
        let installed = BothMarginKeys::InstalledHancom;
        for (alt, shift, key, measure) in [
            (true, false, VK_F5, Left(-POINT)),
            (true, false, VK_F6, Left(POINT)),
            (false, true, VK_G, Left(POINT)),
            (true, false, VK_F7, Right(POINT)),
            (false, true, VK_D, Right(POINT)),
            (true, false, VK_F8, Right(-POINT)),
            (false, true, VK_F, Right(-POINT)),
            (false, false, VK_F5, FirstLine(-POINT)),
            (false, false, VK_F6, FirstLine(POINT)),
            (false, true, VK_I, FirstLine(POINT)),
            (false, false, VK_F7, Both(POINT)),
            (false, false, VK_F8, Both(-POINT)),
        ] {
            assert_eq!(measure_for_chord(alt, shift, key.0, installed), Some(measure), "alt {alt} shift {shift} key {}", key.0);
        }
        // The published table reverses only the both-margins pair.
        let published = BothMarginKeys::PublishedTable;
        assert_eq!(measure_for_chord(false, false, VK_F7.0, published), Some(Both(-POINT)));
        assert_eq!(measure_for_chord(false, false, VK_F8.0, published), Some(Both(POINT)));
        assert_eq!(measure_for_chord(true, false, VK_F5.0, published), Some(Left(-POINT)));
        // Ctrl+Shift+E and Ctrl+Shift+O are Hangul's other keys for Ctrl+Alt+F5 and Ctrl+F5.
        assert_eq!(measure_for_chord(false, true, VK_E.0, installed), Some(Left(-POINT)));
        assert_eq!(measure_for_chord(false, true, VK_O.0, installed), Some(FirstLine(-POINT)));
    }
}
