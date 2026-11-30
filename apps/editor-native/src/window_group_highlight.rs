use super::*;

impl WindowState {
    pub(super) fn group_highlight_blocks_input(&self, message: u32) -> bool {
        use windows::Win32::UI::WindowsAndMessaging::{
            WM_CLEAR, WM_CUT, WM_IME_CHAR, WM_PASTE, WM_SYSCHAR, WM_SYSKEYDOWN, WM_UNICHAR,
        };
        matches!(message, WM_COMMAND | WM_KEYDOWN | WM_SYSKEYDOWN | WM_CHAR | WM_SYSCHAR
            | WM_UNICHAR | WM_IME_CHAR | WM_CUT | WM_CLEAR | WM_PASTE)
            && self.group_text_highlight.borrow().is_some()
    }

    pub(super) fn route_group_highlight_input(
        &self, hwnd: HWND, message: u32, input: WPARAM, parameter: LPARAM,
    ) -> Option<LRESULT> {
        use windows::Win32::UI::{
            Input::KeyboardAndMouse::{VK_F10, VK_MENU},
            WindowsAndMessaging::{WM_SYSCHAR, WM_SYSKEYDOWN},
        };
        if message == WM_COMMAND && matches!(
            MenuCommand::from_window_message(input, parameter),
            Some(MenuCommand::ViewTextBoxParagraphs | MenuCommand::EditTextBox),
        ) {
            // These commands revalidate the selected group child before using it.
            return None;
        }
        let key = input.0 as u16;
        if (message == WM_SYSKEYDOWN && (key == VK_MENU.0 || key == VK_F10.0))
            || message == WM_SYSCHAR || (message == WM_KEYDOWN && key == VK_F10.0)
        {
            // Let the Win32 menu handle access keys. The resulting command is checked below.
            return Some(unsafe { DefWindowProcW(hwnd, message, input, parameter) });
        }
        let allowed = match message {
            WM_COMMAND => parameter.0 != 0 || recent_menu_index(input, parameter).is_some()
                || MenuCommand::from_window_message(input, parameter).is_some_and(independent_section_selection_menu),
            WM_KEYDOWN => {
                let control = pressed(VK_CONTROL.0);
                let shift = pressed(VK_SHIFT.0);
                self.independent_read_only_shortcut(input, key, control, shift)
                    || matches!(key, k if [VK_TAB.0, VK_LEFT.0, VK_RIGHT.0, VK_UP.0, VK_DOWN.0,
                        VK_PRIOR.0, VK_NEXT.0].contains(&k))
            }
            _ => false,
        };
        if allowed || (message == WM_KEYDOWN && key == VK_ESCAPE.0) {
            if message == WM_KEYDOWN && key == VK_ESCAPE.0 {
                self.remember_direct_group_focus(None);
            }
            self.clear_group_text_highlight();
            invalidate(hwnd);
        }
        if allowed { None } else { Some(LRESULT(0)) }
    }

    pub(super) fn clear_group_text_highlight(&self) {
        if self.group_text_highlight.borrow_mut().take().is_some() {
            self.story_writes_suspended.set(self.rectangle_caret.get().is_some());
        }
    }

    pub(super) fn current_group_frame(&self, hwnd: HWND, preview: &Preview) -> Option<GroupPaintFrame> {
        if self.file_prompt.get() || self.tsf_is_composing() || preview.cell_view_active()
            || unsafe { GetFocus() } != hwnd
        {
            return None;
        }
        let size = self.document_client_size(hwnd)?;
        Some(GroupPaintFrame {
            tab: self.active_document_tab()?,
            version: preview.document_version(),
            page: preview.page()?.index,
            view: self.view.get(),
            viewport: (size.width, size.height, dpi(hwnd), self.tab_height.get(), self.document_client_left(hwnd)),
        })
    }

    pub(super) fn group_hit_in_painted_frame(
        &self, hwnd: HWND, preview: &Preview, x: f64, y: f64,
    ) -> Option<GroupTextHighlight> {
        if self.model_session.has_request() || self.model_session.has_review() {
            return None;
        }
        let frame = self.group_paint_frame.get()?;
        if self.current_group_frame(hwnd, preview) != Some(frame) {
            return None;
        }
        let hit = preview.group_text_hit(x, y)?;
        preview.group_file_is_current().then_some(GroupTextHighlight { frame, point: (x, y), hit, root_selected: false })
    }

    pub(super) fn current_group_text_box_highlight(&self, hwnd: HWND, preview: &Preview) -> Option<GroupTextHighlight> {
        let selected = self.group_text_highlight.borrow().clone()?;
        if self.current_group_frame(hwnd, preview) != Some(selected.frame)
            || self.group_paint_frame.get() != Some(selected.frame)
            || self.model_session.has_request() || self.model_session.has_review()
        {
            return None;
        }
        Some(selected)
    }

    pub(super) fn selected_nested_group_text_box_view(&self, hwnd: HWND, preview: &Preview) -> Option<String> {
        let selected = self.current_group_text_box_highlight(hwnd, preview)?;
        let GroupTextHit::Nested(expected) = &selected.hit else { return None; };
        let (hit, text) = preview.nested_group_text_view(selected.point.0, selected.point.1)?;
        (hit == *expected && preview.group_file_is_current()).then_some(text)
    }

    pub(super) fn selected_group_text_box_view(
        &self, hwnd: HWND, preview: &Preview,
    ) -> Option<(GroupTextHighlight, jueony_editor_native::DirectGroupTextHit, String)> {
        let selected = self.current_group_text_box_highlight(hwnd, preview)?;
        if selected.root_selected { return None; }
        let GroupTextHit::Direct(expected) = &selected.hit else { return None; };
        let (hit, text) = preview.direct_group_text_view(selected.point.0, selected.point.1)?;
        (hit == *expected && preview.group_file_is_current()).then_some((selected, hit, text))
    }
}
