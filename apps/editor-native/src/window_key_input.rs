use super::*;

impl WindowState {
    pub(super) fn wheel(&self, hwnd: HWND, input: WPARAM) {
        let steps = ((input.0 >> 16) as i16) as f32 / 120.0;
        self.change_view(hwnd, |view, width, height, sheet| {
            if input.0 & MK_CONTROL != 0 {
                view.change_zoom(steps, width, height, sheet);
            } else if input.0 & MK_SHIFT != 0 {
                view.scroll(-steps, 0.0, width, height, sheet);
            } else {
                view.scroll(0.0, -steps, width, height, sheet);
            }
        });
    }

    pub(super) fn character(&self, hwnd: HWND, input: WPARAM) {
        if self.cell_view_active() {
            return;
        }
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        // 표 안에서 <Tab>으로 셀 이동: the key already moved the caret; its tab character is not typed.
        if input.0 == 0x09 && self.cell_has_focus() && crate::phrases::preference(crate::phrases::TABLE_TAB) {
            return;
        }
        let mut typed = false;
        // Shift+Enter is 강제 줄 나누기: a new line inside the same paragraph.
        let line_break = input.0 == 0x0D && pressed(VK_SHIFT.0) && !pressed(VK_CONTROL.0)
            && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0);
        if let Ok(mut preview) = self.preview.try_borrow_mut() {
            if line_break && preview.insert_line_break() {
                self.sync_active_tsf(&mut preview);
                invalidate(hwnd);
            } else if !line_break && preview.committed_unit(input.0 as u16) {
                self.sync_active_tsf(&mut preview);
                invalidate(hwnd);
                typed = true;
            }
        }
        // 빠른 교정 runs once a word is ended by a space.
        if typed && input.0 == 0x20 {
            self.apply_quick_correct(hwnd);
        }
    }

    /// How many caret lines fit in the document view: what 한 화면 앞·뒤로 moves.
    fn screen_lines(&self, hwnd: HWND) -> usize {
        let Some((width, height)) = self.document_viewport(hwnd) else { return 20 };
        let Ok(preview) = self.preview.try_borrow() else { return 20 };
        let zoom = f64::from(self.view.get().page(width, height, preview.sheet()).zoom);
        let line = preview.caret_line_height().filter(|line| *line > 0.0).unwrap_or(16.0);
        if zoom <= 0.0 {
            return 20;
        }
        ((f64::from(height) / zoom / line).floor() as usize).saturating_sub(1).clamp(1, 200)
    }

    pub(super) fn key(&self, hwnd: HWND, input: WPARAM, state: LPARAM) -> bool {
        if self.reference_focus_key(WM_KEYDOWN, input) {
            if state.0 & PREVIOUS_KEY_STATE == 0 {
                self.focus_reference_pane();
            }
            return true;
        }
        let key = input.0 as u16;
        let control = pressed(VK_CONTROL.0);
        let shift = pressed(VK_SHIFT.0);
        // <Insert> switches 삽입 and 수정, as the status bar shows; 삽입 잠금 keeps 삽입.
        if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_INSERT.0 && !control && !shift
            && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0) && unsafe { GetFocus() } == hwnd
        {
            if state.0 & PREVIOUS_KEY_STATE == 0 {
                if crate::phrases::toggle_overwrite() {
                    invalidate(hwnd);
                } else {
                    self.set_notice(hwnd, "삽입 잠금이 켜져 있어 수정 상태로 바꿀 수 없습니다. 환경 설정 › 편집에서 끌 수 있습니다.");
                }
            }
            return true;
        }
        if body_select_all_shortcut(key, control, shift) && unsafe { GetFocus() } == hwnd {
            if state.0 & PREVIOUS_KEY_STATE == 0 {
                self.select_all_body(hwnd);
            }
            return true;
        }
        if let Some(end) = self.plain_body_line_key(hwnd, key, control, shift) {
            self.run_edit_key(hwnd, |preview| preview.move_body_line_edge(end));
            return true;
        }
        if page_break_shortcut(key) {
            if state.0 & PREVIOUS_KEY_STATE == 0 {
                self.insert_page_break(hwnd);
            }
            return true;
        }
        if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F7.0 && !control && !shift
            && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0)
            && unsafe { GetFocus() } == hwnd
        {
            if state.0 & PREVIOUS_KEY_STATE == 0 && !self.tsf_is_composing() {
                self.menu_command(hwnd, WPARAM(MenuCommand::PageSetup as usize), LPARAM(0));
            }
            return true;
        }
        if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F6.0 && control && shift {
            if state.0 & PREVIOUS_KEY_STATE == 0 {
                self.toggle_document_focus(hwnd);
            }
            return true;
        }
        if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F6.0 && !control && !shift
            && self.focus_chat_splitter(hwnd)
        {
            return true;
        }
        // Shift+F8 opens 빠른 교정 내용, as in Hangul.
        if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F8.0 && !control && shift {
            if state.0 & PREVIOUS_KEY_STATE == 0 && !self.tsf_is_composing() {
                self.open_quick_corrections(hwnd);
            }
            return true;
        }
        // F9 opens 한자로 바꾸기 for the syllable before the caret, as in Hangul.
        if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F9.0 && !control && !shift {
            if state.0 & PREVIOUS_KEY_STATE == 0 && !self.tsf_is_composing() {
                self.menu_command(hwnd, WPARAM(MenuCommand::ConvertHanja as usize), LPARAM(0));
            }
            return true;
        }
        // Without a chat pane to focus, F6 opens 스타일 as in Hangul.
        if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F6.0 && !control && !shift {
            if state.0 & PREVIOUS_KEY_STATE == 0 && !self.tsf_is_composing() {
                self.menu_command(hwnd, WPARAM(MenuCommand::ParagraphStyle as usize), LPARAM(0));
            }
            return true;
        }
        if key == VK_F3.0 && !control && !shift {
            if !self.tsf_is_composing() && state.0 & PREVIOUS_KEY_STATE == 0 {
                self.run_edit_key(hwnd, Preview::expand_block_selection);
            }
            return true;
        }
        // Delete on 개체 선택's box takes every chosen object.
        if key == VK_DELETE.0 && !control && !shift && self.delete_boxed_objects(hwnd) {
            return true;
        }
        if key == VK_ESCAPE.0 && !control && !shift && !self.tsf_is_composing()
            && self.preview.try_borrow().is_ok_and(|preview| preview.has_ordered_object_selection())
        {
            self.run_edit_key(hwnd, |preview| {
                preview.clear_box_selection();
                preview.clear_picture_pair_focus();
            });
            return true;
        }
        // Esc, once nothing is chosen, ends 개체 선택.
        if key == VK_ESCAPE.0 && !control && !shift && self.end_object_box_mode(hwnd) {
            return true;
        }
        if key == VK_ESCAPE.0 && !control && !shift && !self.tsf_is_composing()
            && self.preview.try_borrow().is_ok_and(|preview| preview.block_selection_active())
        {
            self.run_edit_key(hwnd, Preview::cancel_block_selection);
            return true;
        }
        if key == VK_F5.0 && !control && !shift {
            if !self.tsf_is_composing() && state.0 & PREVIOUS_KEY_STATE == 0 {
                self.run_edit_key(hwnd, |preview| { preview.toggle_cell_block(); });
            }
            return true;
        }
        if !control && self.cell_view_active() {
            if let Some((dx, dy)) = cell_view_arrow(key) {
                self.run_edit_key(hwnd, |preview| {
                    if shift { preview.extend_cell_view(dx, dy); } else { preview.move_cell_view(dx, dy); }
                });
                return true;
            }
        }
        if !control && (key == VK_UP.0 || key == VK_DOWN.0)
            && self.preview.try_borrow().is_ok_and(|preview| preview.block_selection_active())
        {
            if !self.tsf_is_composing() && self.paint_error.get().is_none() {
                self.run_edit_key(hwnd, |preview| preview.extend_block_visual_line(key == VK_DOWN.0));
            }
            return true;
        }
        if let Some(end) = body_selection_edge_key(key, shift) {
            if !self.tsf_is_composing() && self.paint_error.get().is_none() {
                let mut reveal = None;
                self.run_edit_key(hwnd, |preview| {
                    if control {
                        let page = preview.page().map(|page| page.index);
                        preview.extend_body_document_edge(end);
                        if preview.has_read_only_body_span() && page != preview.page().map(|page| page.index) {
                            reveal = preview.tsf_text_snapshot().ok()
                                .and_then(|snapshot| preview.active_caret_at(snapshot.caret).ok());
                        }
                    } else {
                        preview.extend_body_line_edge(end);
                    }
                });
                if let Some(rect) = reveal {
                    self.reveal_search_match(hwnd, rect.page_index, [rect; 2]);
                }
            }
            return true;
        }
        if key == VK_TAB.0 && control {
            if state.0 & PREVIOUS_KEY_STATE == 0 {
                self.cycle_document_tab(hwnd, shift);
            }
            return true;
        }
        // 환경 설정 › 표 안에서 <Tab>으로 셀 이동; without it Tab types a tab in the cell.
        if key == VK_TAB.0 && !control && self.cell_has_focus() && crate::phrases::preference(crate::phrases::TABLE_TAB) {
            if !self.tsf_is_composing() {
                self.cancel_text_drag(hwnd);
                self.run_edit_key(hwnd, |preview| preview.move_table_cell(shift));
            }
            return true;
        }
        if key == VK_T.0 && control && !shift
            && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0)
            && unsafe { GetFocus() } == hwnd
            && self.preview.try_borrow().is_ok_and(|preview| preview.has_ctrl_t_body_selection())
        {
            if state.0 & PREVIOUS_KEY_STATE == 0 {
                self.run_body_format_shortcut(hwnd, |preview| {
                    if unsafe { GetFocus() } == hwnd && !self.tsf_is_composing()
                        && self.document_protection.get() == document_tab_session::TabProtection::Unprotected
                        && window_tabs::document_protection(&self.tab_protection_store(), preview.file_path())
                            == document_tab_session::TabProtection::Unprotected
                        && preview.has_ctrl_t_body_selection()
                    {
                        preview.delete();
                    }
                });
            }
            return true;
        }
        if let Some(command) = file_shortcut(key, control, shift) {
            if state.0 & PREVIOUS_KEY_STATE == 0 {
                self.run_file_command(hwnd, command);
            }
            return true;
        }
        if let Some(mode) = find_shortcut(key, control, shift) {
            if state.0 & PREVIOUS_KEY_STATE == 0 {
                // Hangul's Ctrl+F opens the 탐색 pane; Ctrl+H keeps the 찾아 바꾸기 dialog.
                match mode {
                    FindDialogMode::Find => self.show_find_pane(hwnd),
                    _ => self.open_find_dialog(hwnd, mode),
                }
            }
            return true;
        }
        if let Some(command) = model_shortcut(key, control, shift) {
            if state.0 & PREVIOUS_KEY_STATE == 0 {
                self.run_model_command(hwnd, command, None);
            }
            return true;
        }
        if workspace_shortcut(key, control, shift) {
            if state.0 & PREVIOUS_KEY_STATE == 0 {
                self.open_workspaces(hwnd);
            }
            return true;
        }
        if let Some(command) = character_shortcut(key, control, shift) {
            if state.0 & PREVIOUS_KEY_STATE == 0 {
                self.run_character_format(hwnd, command);
            }
            return true;
        }
        if let Some(direction) = page_shortcut(key, control, shift) {
            // 문서의 처음·끝으로: the caret goes there; where it cannot, the pages turn as before.
            let mut moved = None;
            if !self.tsf_is_composing() {
                self.run_edit_key(hwnd, |preview| moved = preview.move_body_document_edge(direction == PageDirection::Next));
            }
            match moved {
                Some(rect) => self.reveal_search_match(hwnd, rect.page_index, [rect; 2]),
                None => self.navigate_document_page(hwnd, direction),
            }
            return true;
        }
        if control && (key == VK_Z.0 || key == VK_Y.0) {
            if !self.file_prompt.get() && self.drain_tsf(hwnd, true) {
                if let Ok(mut preview) = self.preview.try_borrow_mut() {
                    preview.restore_history(key == VK_Y.0 || shift);
                    self.sync_active_tsf(&mut preview);
                    invalidate(hwnd);
                }
            }
            return true;
        }
        if let Some(direction) = word_delete_direction(key, control, shift) {
            if !self.tsf_is_composing() {
                self.run_edit_key(hwnd, |preview| preview.delete_word(direction));
            }
            return true;
        }
        if control {
            let clipboard = match key {
                key if key == VK_C.0 => Some(ClipboardCommand::Copy),
                key if key == VK_X.0 => Some(ClipboardCommand::Cut),
                key if key == VK_V.0 && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0) => Some(ClipboardCommand::Paste),
                _ => None,
            };
            if let Some(command) = clipboard {
                if state.0 & PREVIOUS_KEY_STATE == 0 {
                    self.run_clipboard(hwnd, command);
                }
                return true;
            }
        } else if key == VK_LEFT.0 || key == VK_RIGHT.0 {
            let direction = if key == VK_LEFT.0 { Direction::Left } else { Direction::Right };
            let mut reveal = None;
            self.run_edit_key(hwnd, |preview| {
                let previous = preview.page().map(|page| page.index);
                preview.move_horizontal(direction, shift);
                if previous != preview.page().map(|page| page.index) {
                    reveal = preview.text_snapshot().ok()
                        .filter(|snapshot| matches!(snapshot.paragraph, jueony_editor_native::DocumentSourceLocation::Body(_)))
                        .and_then(|snapshot| preview.active_caret_at(snapshot.caret).ok());
                }
            });
            if let Some(rect) = reveal {
                self.reveal_search_match(hwnd, rect.page_index, [rect; 2]);
            }
            return true;
        } else if key == VK_DELETE.0 {
            self.run_edit_key(hwnd, Preview::delete);
            return true;
        }
        // ↑/↓ move the caret a line and PageUp/PageDown a screen of lines, as in Hangul; the view
        // follows the caret. Where the caret cannot move (objects, cells), the keys scroll.
        let alt = pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0);
        let vertical = [VK_UP.0, VK_DOWN.0, VK_PRIOR.0, VK_NEXT.0].contains(&key);
        if vertical && !control && !alt && !self.tsf_is_composing() && self.paint_error.get().is_none() {
            let down = key == VK_DOWN.0 || key == VK_NEXT.0;
            let lines = if key == VK_PRIOR.0 || key == VK_NEXT.0 { self.screen_lines(hwnd) } else { 1 };
            let mut moved = None;
            self.run_edit_key(hwnd, |preview| moved = preview.move_body_visual_lines(down, shift, lines));
            if let Some(rect) = moved {
                self.reveal_search_match(hwnd, rect.page_index, [rect; 2]);
                return true;
            }
        }
        let change: fn(&mut View, f32, f32, Sheet) = match key {
            0x30 if control => |view, _, _, _| *view = View::fit(),
            0x31 if control => |view, _, _, _| view.actual_size(),
            key if control && (key == VK_OEM_PLUS.0 || key == VK_ADD.0) => {
                |view, width, height, sheet| view.change_zoom(1.0, width, height, sheet)
            }
            key if control && (key == VK_OEM_MINUS.0 || key == VK_SUBTRACT.0) => {
                |view, width, height, sheet| view.change_zoom(-1.0, width, height, sheet)
            }
            key if key == VK_LEFT.0 => |view, w, h, sheet| view.scroll(-1.0, 0.0, w, h, sheet),
            key if key == VK_RIGHT.0 => |view, w, h, sheet| view.scroll(1.0, 0.0, w, h, sheet),
            key if key == VK_UP.0 => |view, w, h, sheet| view.scroll(0.0, -1.0, w, h, sheet),
            key if key == VK_DOWN.0 => |view, w, h, sheet| view.scroll(0.0, 1.0, w, h, sheet),
            key if key == VK_PRIOR.0 => |view, w, h, sheet| view.scroll(0.0, -8.0, w, h, sheet),
            key if key == VK_NEXT.0 => |view, w, h, sheet| view.scroll(0.0, 8.0, w, h, sheet),
            _ => return false,
        };
        self.change_view(hwnd, change);
        true
    }
}
