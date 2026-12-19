use super::*;

impl WindowState {
    pub(super) fn rectangle_caret_target(&self, hwnd: HWND) -> Option<crate::render::SelectedTextBoxFrame> {
        if unsafe { GetFocus() } != hwnd || self.file_prompt.get()
            || !self.tsf.try_borrow().is_ok_and(|tsf| {
                tsf.as_ref().is_none_or(|session| !session.is_composing()
                    && !session.lock_is_active() && session.document_change_ready())
            })
        {
            return None;
        }
        let preview = self.preview.try_borrow().ok()?;
        let owner = match preview.visible_selected_text_box() {
            Some(owner) => {
                let [item] = preview.page()?.text_boxes.as_slice() else { return None };
                if item.owner != owner || !item.restorable_selection || item.story_runs.is_none() {
                    return None;
                }
                owner
            }
            // N014: a rotated one-line box whose restored caret is shown takes input there.
            None => preview.rotated_text_box_caret()?.0,
        };
        Some(crate::render::SelectedTextBoxFrame {
            owner, version: preview.document_version(), tab: self.active_document_tab(),
        })
    }

    pub(super) fn rectangle_caret_key(&self, hwnd: HWND, input: WPARAM, flags: LPARAM) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_F2;
        let key = input.0 as u16;
        if let Some(scope) = self.rectangle_caret.get() {
            if key == VK_Z.0 && pressed(VK_CONTROL.0) && !pressed(VK_SHIFT.0)
                && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0)
            {
                if flags.0 & PREVIOUS_KEY_STATE == 0 {
                    self.undo_rectangle_caret_edit(hwnd);
                }
                return true;
            }
            if pressed(VK_CONTROL.0)
                && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0)
                && let Some(command @ (FileCommand::Save | FileCommand::SaveNew)) =
                    file_shortcut(key, true, pressed(VK_SHIFT.0))
            {
                if flags.0 & PREVIOUS_KEY_STATE == 0 && unsafe { GetFocus() } == hwnd {
                    self.run_file_command(hwnd, command);
                }
                return true;
            }
            if key == VK_ESCAPE.0 {
                self.clear_rectangle_caret();
                invalidate(hwnd);
            } else if !pressed(VK_CONTROL.0) && !pressed(VK_SHIFT.0)
                && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0)
            {
                if (key == VK_LEFT.0 || key == VK_RIGHT.0) && self.rectangle_caret_target(hwnd) == Some(scope) {
                    let current = self.rectangle_caret_acp.get();
                    if let Some(next) = self.preview.borrow().move_selected_text_box_caret(scope.owner, current, key == VK_LEFT.0) {
                        self.rectangle_caret_acp.set(next);
                        self.rectangle_caret_painted.set(false);
                        invalidate(hwnd);
                    }
                } else if (key == VK_BACK.0 || key == VK_DELETE.0)
                    && self.rectangle_caret_target(hwnd) == Some(scope)
                    && self.preview.try_borrow().is_ok_and(|preview| preview.text_box_comment_at(scope.owner, self.rectangle_caret_acp.get()).is_some())
                {
                    // At a 숨은 설명 both keys ask first, as in a cell.
                    if flags.0 & PREVIOUS_KEY_STATE == 0 {
                        self.confirm_text_box_comment_delete(hwnd, scope.owner, self.rectangle_caret_acp.get());
                    }
                } else if key == VK_BACK.0 || key == VK_DELETE.0 {
                    self.apply_rectangle_caret_edit(hwnd, flags, |preview, owner, acp| {
                        preview.delete_at_selected_text_box_caret(owner, acp, key == VK_BACK.0)
                    });
                }
            }
            return true;
        }
        // N014: typing a letter or digit on the shown restored caret of a rotated one-line box
        // enters caret mode there; the key's WM_CHAR then reaches the caret as one edit.
        let typed = (u16::from(b'0')..=u16::from(b'9')).contains(&key) || (u16::from(b'A')..=u16::from(b'Z')).contains(&key);
        if typed && !pressed(VK_CONTROL.0) && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0)
            && let Some(target) = self.rectangle_caret_target(hwnd)
        {
            let rotated = self.preview.borrow().rotated_text_box_caret()
                .filter(|(owner, _)| *owner == target.owner).map(|(_, acp)| acp);
            if let Some(acp) = rotated {
                if flags.0 & PREVIOUS_KEY_STATE == 0 {
                    self.enter_rectangle_caret(hwnd, target, acp);
                }
                return false;
            }
        }
        if key != VK_F2.0 || pressed(VK_CONTROL.0) || pressed(VK_SHIFT.0) {
            return false;
        }
        if flags.0 & PREVIOUS_KEY_STATE == 0 && !self.file_prompt.get() && self.open_chosen_text_box(hwnd) {
            return true;
        }
        let Some(target) = self.rectangle_caret_target(hwnd) else { return false };
        if flags.0 & PREVIOUS_KEY_STATE == 0 {
            let acp = {
                let preview = self.preview.borrow();
                preview.recovered_text_box_caret_acp(target.owner)
                    .or_else(|| preview.rotated_text_box_caret().filter(|(owner, _)| *owner == target.owner).map(|(_, acp)| acp))
                    .unwrap_or(0)
            };
            self.enter_rectangle_caret(hwnd, target, acp);
        }
        true
    }

    pub(super) fn enter_rectangle_caret(&self, hwnd: HWND, target: crate::render::SelectedTextBoxFrame, acp: u32) {
        self.rectangle_caret_painted.set(false);
        self.rectangle_caret_acp.set(acp);
        self.story_writes_suspended.set(true);
        self.rectangle_caret.set(Some(target));
        self.clear_tsf_viewport();
        invalidate(hwnd);
    }

    pub(super) fn clear_rectangle_caret(&self) -> bool {
        self.rectangle_caret_undo.set(None);
        self.rectangle_caret_acp.set(0);
        self.rectangle_caret_painted.set(false);
        self.story_writes_suspended.set(self.group_text_highlight.borrow().is_some());
        self.rectangle_caret.take().is_some()
    }

    pub(super) fn undo_rectangle_caret_edit(&self, hwnd: HWND) -> bool {
        let Some((scope, applied, acp)) = self.rectangle_caret_undo.get() else { return false; };
        let applied_scope = crate::render::SelectedTextBoxFrame { version: applied, ..scope };
        if self.rectangle_caret.get().is_none_or(|current| current != scope && current != applied_scope)
            || self.rectangle_caret_target(hwnd) != Some(applied_scope)
        {
            self.rectangle_caret_undo.set(None);
            return false;
        }
        let result = self.preview.borrow_mut().undo_text_box_edit_at_caret(applied, scope.owner, acp);
        match result {
            Ok(restored) => {
                self.clear_rectangle_caret();
                if let Some(version) = restored {
                    self.rectangle_caret.set(Some(crate::render::SelectedTextBoxFrame { version, ..scope }));
                    self.rectangle_caret_acp.set(acp);
                    self.story_writes_suspended.set(true);
                }
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "글상자 편집을 되돌릴 수 없습니다."),
        }
        true
    }

    pub(super) fn rectangle_caret_character(&self, hwnd: HWND, input: WPARAM, flags: LPARAM) {
        // This is one committed WM_CHAR code unit. TSF preedit still belongs to TSF.
        let Some(character) = u16::try_from(input.0).ok().and_then(|unit| char::from_u32(u32::from(unit)))
            .filter(|character| character.is_ascii_alphanumeric() || ('\u{ac00}'..='\u{d7a3}').contains(character))
            else { return };
        self.apply_rectangle_caret_edit(hwnd, flags, |preview, owner, acp| {
            preview.insert_at_selected_text_box_caret(owner, acp, character)
        });
    }

    pub(super) fn apply_rectangle_caret_edit(
        &self, hwnd: HWND, flags: LPARAM,
        edit: impl FnOnce(&mut Preview, jueony_editor_native::BodyObjectAddress, u32) -> std::result::Result<bool, DocumentError>,
    ) {
        let Some(scope) = self.rectangle_caret.get() else { return };
        let acp = self.rectangle_caret_acp.get();
        if flags.0 & PREVIOUS_KEY_STATE != 0 || flags.0 & 0xffff != 1
            || self.rectangle_caret_target(hwnd) != Some(scope) || !self.rectangle_caret_painted.get()
        {
            return;
        }
        // Require a fresh successful paint for the same scope before mutating the story.
        self.rectangle_caret_painted.set(false);
        invalidate(hwnd);
        let _ = unsafe { UpdateWindow(hwnd) };
        if !self.rectangle_caret_painted.replace(false) || self.rectangle_caret.get() != Some(scope)
            || self.rectangle_caret_acp.get() != acp
            || self.rectangle_caret_target(hwnd) != Some(scope)
        {
            return;
        }
        let result = edit(&mut self.preview.borrow_mut(), scope.owner, acp);
        match result {
            Ok(true) => {
                let applied = self.preview.borrow().document_version();
                self.rectangle_caret_undo.set(Some((scope, applied, acp)));
                let updated_scope = crate::render::SelectedTextBoxFrame { version: applied, ..scope };
                if self.rectangle_caret_target(hwnd) == Some(updated_scope)
                    && let Some(next) = self.preview.borrow().text_box_caret_acp_for(scope.owner)
                {
                    self.rectangle_caret.set(Some(updated_scope));
                    self.rectangle_caret_acp.set(next);
                }
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                // Queued input must use the caret receipt from the edited frame.
                let _ = unsafe { UpdateWindow(hwnd) };
            }
            Ok(false) => self.rectangle_caret_painted.set(true),
            Err(_) => self.set_notice(hwnd, "글상자 문구를 변경할 수 없습니다."),
        }
    }
}
