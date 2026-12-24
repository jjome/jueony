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

    /// A key pressed while 개체 선택 holds just one table: `None` when it is not one of the keys
    /// Hangul gives that state, `Some(None)` when it ran, and `Some(Some(label))` for a Hangul
    /// feature Jueony does not have yet.
    fn chosen_table_key(&self, hwnd: HWND, key: u16, control: bool, shift: bool, state: LPARAM) -> Option<Option<&'static str>> {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_C, VK_E, VK_L, VK_NEXT, VK_P, VK_PRIOR, VK_T};
        if self.tsf_is_composing() || pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0)
            || !self.preview.try_borrow().is_ok_and(|preview| preview.boxed_table().is_some())
        {
            return None;
        }
        let first = state.0 & PREVIOUS_KEY_STATE == 0;
        let missing = match (control, shift) {
            (false, false) if key == VK_F5.0 => {
                if first {
                    self.run_edit_key(hwnd, |preview| { preview.select_boxed_table_first_cell(); });
                }
                return Some(None);
            }
            // 지우기 takes the chosen table away, as Delete does.
            (true, false) if key == VK_E.0 => {
                if first {
                    self.delete_boxed_objects(hwnd);
                }
                return Some(None);
            }
            // 개체 속성 (P), 테두리 (L) and 배경 (C): 표/셀 속성 on that tab.
            (false, false) if key == VK_P.0 || key == VK_L.0 || key == VK_C.0 => {
                if first {
                    let tab = if key == VK_P.0 { 0 } else if key == VK_L.0 { 2 } else { 3 };
                    self.open_table_properties(hwnd, tab);
                }
                return Some(None);
            }
            (false, false) if key == VK_T.0 => {
                if first {
                    self.open_table_flip(hwnd);
                }
                return Some(None);
            }
            // 맨 앞으로 (Shift+PageUp) and 맨 뒤로 (Shift+PageDown) among the page's objects.
            (false, true) if key == VK_PRIOR.0 || key == VK_NEXT.0 => {
                if first {
                    let front = key == VK_PRIOR.0;
                    self.run_edit_key(hwnd, |preview| match preview.move_chosen_table_to_edge(front) {
                        Ok(true) => preview.show_notice(if front { "표를 맨 앞으로 옮겼습니다." } else { "표를 맨 뒤로 옮겼습니다." }),
                        Ok(false) => preview.show_notice(if front { "표가 이미 맨 앞에 있습니다." } else { "표가 이미 맨 뒤에 있습니다." }),
                        Err(_) => preview.show_notice("이 표의 순서는 바꿀 수 없습니다."),
                    });
                }
                return Some(None);
            }
            // 글 앞으로 (Shift+Home) and 글 뒤로 (Shift+End) float the table over or under the text.
            (false, true) if key == VK_HOME.0 || key == VK_END.0 => {
                if first {
                    let wrap = if key == VK_HOME.0 { 2 } else { 3 };
                    self.run_edit_key(hwnd, |preview| match preview.place_chosen_table(wrap) {
                        Ok(true) => preview.show_notice(if wrap == 2 { "표를 글 앞으로 놓았습니다." } else { "표를 글 뒤로 놓았습니다." }),
                        Ok(false) => {}
                        Err(_) => preview.show_notice("이 표의 배치는 바꿀 수 없습니다."),
                    });
                }
                return Some(None);
            }
            _ => return None,
        };
        Some(first.then_some(missing))
    }

    pub(super) fn character(&self, hwnd: HWND, input: WPARAM) {
        if self.cell_view_active() {
            return;
        }
        // Ctrl+H, Ctrl+J and Ctrl+M make these characters too; those keys are shortcuts (Ctrl+Shift+H
        // 가로 합계, Ctrl+Shift+J 가로 평균), not a Backspace or Enter (12-22: 가로 합계 in a cell
        // reading "80" left "8" and the sum, the 0 taken by the Backspace character).
        if pressed(VK_CONTROL.0) && [0x08, 0x0A, 0x0D].contains(&input.0) {
            return;
        }
        // A chosen table, or objects chosen by 개체 선택, take letters as their own keys, not as text.
        if self.preview.try_borrow().is_ok_and(|preview| preview.boxed_table().is_some() || preview.has_box_selection()) {
            return;
        }
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        // 표 안에서 <Tab>으로 셀 이동: the key already moved the caret; its tab character is not typed.
        if input.0 == 0x09 && self.cell_has_focus() && crate::phrases::preference(crate::phrases::TABLE_TAB) {
            return;
        }
        // Backspace right after a 덧말 asks first, as in Hangul.
        if input.0 == 0x08 && self.confirm_control_delete(hwnd, true) {
            invalidate(hwnd);
            return;
        }
        // Enter with the caret inside a link's text follows the link (Hangul 2024, 12-19).
        if input.0 == 0x0D && !pressed(VK_SHIFT.0) && !pressed(VK_CONTROL.0)
            && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0) && self.follow_link_at_caret(hwnd)
        {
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
        // 글자판 자동 변경 looks at a word once a space or a mark ends it.
        if typed && matches!(input.0, 0x20 | 0x21 | 0x2C | 0x2E | 0x3F) {
            self.correct_keyboard_mistype(hwnd);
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
        // 표를 선택한 상태 (a table chosen by 개체 선택): Hangul's own keys for it.
        if unsafe { GetFocus() } == hwnd {
            if let Some(missing) = self.chosen_table_key(hwnd, key, control, shift, state) {
                if let Some(label) = missing {
                    self.set_notice(hwnd, format!("‘{label}’ 기능은 아직 Jueony에 없습니다."));
                }
                return true;
            }
        }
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
        // Home/End in a table cell go to the ends of the caret's line, Shift extending (12-16).
        if !control && (key == VK_HOME.0 || key == VK_END.0) && self.cell_has_focus() && !self.cell_view_active()
            && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0) && unsafe { GetFocus() } == hwnd
        {
            if !self.tsf_is_composing() && self.paint_error.get().is_none() {
                let end = key == VK_END.0;
                self.run_edit_key(hwnd, |preview| { preview.move_cell_line_edge(end, shift); });
            }
            return true;
        }
        if let Some(end) = self.plain_body_line_key(hwnd, key, control, shift) {
            self.run_edit_key(hwnd, |preview| preview.move_body_line_edge(end));
            return true;
        }
        // In a table cell Hangul's Ctrl+Enter adds a row below, Ctrl+Backspace deletes the row, and
        // Ctrl+Shift+H·V·J·B·K·N type the row or column sum, average or product at the caret.
        let alt_down = pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0);
        // On a cell block the same two keys act on the rows the block spans.
        if control && !alt_down && !shift && self.cell_view_active() && unsafe { GetFocus() } == hwnd
            && (key == windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN.0 || key == VK_BACK.0)
        {
            if state.0 & PREVIOUS_KEY_STATE == 0 && !self.tsf_is_composing() {
                self.cancel_text_drag(hwnd);
                let insert = key != VK_BACK.0;
                self.run_edit_key(hwnd, |preview| {
                    if insert { preview.insert_row_below_cell_block(); } else { preview.delete_cell_block_rows(); }
                });
            }
            return true;
        }
        if control && !alt_down && self.cell_has_focus() && !self.cell_view_active() && unsafe { GetFocus() } == hwnd {
            use crate::preview::CellAggregate::{Average, Product, Sum};
            use windows::Win32::UI::Input::KeyboardAndMouse::{VK_B, VK_H, VK_J, VK_K, VK_N, VK_RETURN, VK_V};
            let first = state.0 & PREVIOUS_KEY_STATE == 0;
            if !shift && key == VK_RETURN.0 {
                if first {
                    let rows = self.preview.try_borrow().ok().and_then(|preview| preview.page().map(|page| page.table_cells.len()));
                    self.menu_command(hwnd, WPARAM(MenuCommand::InsertRowBelow as usize), LPARAM(0));
                    // Hangul's caret goes on into the new row.
                    let grew = self.preview.try_borrow().ok().and_then(|preview| preview.page().map(|page| page.table_cells.len())) > rows;
                    if grew {
                        self.run_edit_key(hwnd, |preview| { preview.move_vertical_through_table(true); });
                    }
                }
                return true;
            }
            if !shift && key == VK_BACK.0 {
                if first {
                    self.menu_command(hwnd, WPARAM(MenuCommand::DeleteTableRow as usize), LPARAM(0));
                }
                return true;
            }
            let aggregate = match key {
                key if key == VK_H.0 => Some((Sum, true)),
                key if key == VK_V.0 => Some((Sum, false)),
                key if key == VK_J.0 => Some((Average, true)),
                key if key == VK_B.0 => Some((Average, false)),
                key if key == VK_K.0 => Some((Product, true)),
                key if key == VK_N.0 => Some((Product, false)),
                _ => None,
            };
            if let Some((aggregate, across)) = aggregate.filter(|_| shift) {
                if first && !self.tsf_is_composing() {
                    self.run_edit_key(hwnd, |preview| {
                        if preview.insert_cell_aggregate(aggregate, across).is_err() {
                            preview.show_notice("계산할 숫자 셀이 이 줄이나 칸에 없습니다.");
                        }
                    });
                }
                return true;
            }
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
        // Ctrl+Alt+F9 opens 한자 단어 등록, as in Hangul.
        if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F9.0 && control && !shift
            && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(i32::from(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0)) } < 0
        {
            if state.0 & PREVIOUS_KEY_STATE == 0 && !self.tsf_is_composing() {
                self.menu_command(hwnd, WPARAM(MenuCommand::RegisterHanjaWord as usize), LPARAM(0));
            }
            return true;
        }
        // Ctrl+F9 opens 한자 부수/총획수로 입력 and Ctrl+Shift+F9 한자 새김 입력, as in Hangul.
        if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F9.0 && control
            && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(i32::from(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0)) } >= 0
        {
            if state.0 & PREVIOUS_KEY_STATE == 0 && !self.tsf_is_composing() {
                let command = if shift { MenuCommand::InputHanjaByMeaning } else { MenuCommand::InputHanjaByRadical };
                self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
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
                self.run_edit_key(hwnd, |preview| {
                    preview.cancel_column_block();
                    preview.expand_block_selection();
                });
            }
            return true;
        }
        // F4 starts a 칸 단위 블록, as in Hangul. While it is set the arrows shape it, Delete and
        // Backspace erase each line's part, and Esc ends it; any other key ends it first.
        if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F4.0 && !control && !shift {
            if !self.tsf_is_composing() && state.0 & PREVIOUS_KEY_STATE == 0 {
                self.run_edit_key(hwnd, |preview| {
                    if !preview.start_column_block() {
                        preview.show_notice("칸 단위 블록은 본문 글자에서 시작합니다.");
                    }
                });
            }
            return true;
        }
        if self.preview.try_borrow().is_ok_and(|preview| preview.column_block_active()) {
            use crate::preview::column_block::ColumnMove;
            use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_UP};
            let step = match key {
                key if key == VK_LEFT.0 => Some(ColumnMove::Left),
                key if key == VK_RIGHT.0 => Some(ColumnMove::Right),
                key if key == VK_UP.0 => Some(ColumnMove::Up),
                key if key == VK_DOWN.0 => Some(ColumnMove::Down),
                _ => None,
            };
            if let Some(step) = step.filter(|_| !control) {
                self.run_edit_key(hwnd, |preview| { preview.move_column_block(step); });
                return true;
            }
            if (key == VK_DELETE.0 || key == VK_BACK.0) && !control && !shift {
                self.run_edit_key(hwnd, |preview| {
                    if preview.delete_column_block().is_err() {
                        preview.show_notice("칸 단위 블록을 지우지 못했습니다. 원문은 유지됩니다.");
                    }
                });
                return true;
            }
            if key == VK_ESCAPE.0 {
                self.run_edit_key(hwnd, Preview::cancel_column_block);
                return true;
            }
            // Modifier keys alone (Alt for Alt+C) keep the block; anything else ends it first.
            if ![VK_CONTROL.0, VK_SHIFT.0, windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0].contains(&key) {
                self.run_edit_key(hwnd, Preview::cancel_column_block);
            }
        }
        // Delete on 개체 선택's box takes every chosen object.
        if key == VK_DELETE.0 && !control && !shift && self.delete_boxed_objects(hwnd) {
            return true;
        }
        // 개체 묶기 (G) and 개체 풀기 (U) on the chosen objects.
        {
            use windows::Win32::UI::Input::KeyboardAndMouse::{VK_G, VK_U};
            if (key == VK_G.0 || key == VK_U.0) && !control && !shift
                && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0)
                && self.preview.try_borrow().is_ok_and(|preview| preview.has_box_selection() && preview.boxed_table().is_none())
            {
                if state.0 & PREVIOUS_KEY_STATE == 0 {
                    self.group_boxed_objects(hwnd, key == VK_G.0);
                }
                return true;
            }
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
        // Shift+Esc leaves the table (표 빠져나가기).
        if key == VK_ESCAPE.0 && !control && shift && (self.cell_has_focus() || self.cell_view_active()) {
            if !self.tsf_is_composing() && state.0 & PREVIOUS_KEY_STATE == 0 {
                self.run_edit_key(hwnd, |preview| { preview.leave_table(); });
            }
            return true;
        }
        // Shift+Esc outside a table closes 숨은 설명's editing screen (Hangul's 닫기).
        if key == VK_ESCAPE.0 && !control && shift && self.hidden_comment_screen_open() {
            if !self.tsf_is_composing() && state.0 & PREVIOUS_KEY_STATE == 0 {
                self.close_hidden_comment_screen_asked(hwnd);
            }
            return true;
        }
        // Esc with nothing chosen goes out of the text box being edited, the box chosen.
        if key == VK_ESCAPE.0 && !control && !shift && state.0 & PREVIOUS_KEY_STATE == 0 && !self.cell_has_focus()
            && !self.cell_view_active() && self.leave_text_box_by_key(hwnd)
        {
            return true;
        }
        // Shift+F5 also takes the current cell as a block (Hangul: 셀 블록 확장으로 시작).
        if key == VK_F5.0 && !control && (!shift || (self.cell_has_focus() && !self.cell_view_active())) {
            if !self.tsf_is_composing() && state.0 & PREVIOUS_KEY_STATE == 0 {
                self.run_edit_key(hwnd, |preview| { preview.press_cell_block(); });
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
        // Ctrl+Shift+PageUp/PageDown select to the document's start or end, as Ctrl+Shift+Home/End do (Hangul 2024, 12-25).
        let page_edge = {
            use windows::Win32::UI::Input::KeyboardAndMouse::{VK_MENU, VK_NEXT, VK_PRIOR};
            (control && shift && !pressed(VK_MENU.0) && (key == VK_PRIOR.0 || key == VK_NEXT.0)).then_some(key == VK_NEXT.0)
        };
        if let Some(end) = body_selection_edge_key(key, shift).or(page_edge) {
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
        // 다시 실행 is Ctrl+Shift+Z: Hangul's Ctrl+Y is 한 줄 지우기.
        if control && key == VK_Z.0 {
            // On and around the editing screens the steps go through them.
            if self.file_prompt.get()
                || (if shift { self.redo_through_hidden_comment(hwnd) } else { self.undo_through_hidden_comment(hwnd) })
            {
                return true;
            }
            if self.drain_tsf(hwnd, true) {
                if let Ok(mut preview) = self.preview.try_borrow_mut() {
                    preview.restore_history(shift);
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
            // Delete right before a 덧말 or a 차례 표식 inside a paragraph asks first, as in Hangul.
            if self.confirm_control_delete(hwnd, false) {
                invalidate(hwnd);
                return true;
            }
            // Delete on a cell block empties its cells, as Hangul's 셀 내용 지우기 does.
            self.run_edit_key(hwnd, |preview| {
                if !(preview.cell_view_active() && preview.clear_cell_block().is_ok()) {
                    preview.delete();
                }
            });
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
            self.run_edit_key(hwnd, |preview| {
                // Into, through and out of a table first, as Hangul's ↑ and ↓ go.
                if lines == 1 && !shift {
                    moved = preview.move_vertical_through_table(down);
                } else if lines == 1 {
                    // Shift+↑/↓ in a cell selects across its paragraphs (12-16).
                    moved = preview.extend_cell_vertical(down);
                } else if shift {
                    // Shift+PageUp/PageDown in a cell selects to its start or end (12-17).
                    moved = preview.extend_cell_to_edge(down);
                } else {
                    // PageUp/PageDown in a cell go out of the table into the body (12-16).
                    moved = preview.page_out_of_cell(down, lines);
                }
                if moved.is_none() {
                    moved = preview.move_body_visual_lines(down, shift, lines);
                }
            });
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
