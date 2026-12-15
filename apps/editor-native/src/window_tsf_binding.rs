use super::*;

impl WindowState {
    pub(super) fn owns_tsf_window(&self, hwnd: HWND) -> bool {
        unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) == std::ptr::from_ref(self) as isize }
    }

    pub(super) fn try_attach_tsf(&self, hwnd: HWND) -> bool {
        self.tsf_attach_lost_focus.set(false);
        let focus = unsafe { GetFocus() };
        let tab = self.active_document_tab();
        let projection = self.preview.try_borrow().ok().and_then(|preview| {
            crate::text_store::TextStore::new(preview.tsf_text_snapshot().ok()?).ok()
        });
        let Some(projection) = projection else { return false };
        // The projection owns its text. Neither RefCell is borrowed across COM.
        let Ok(mut slot) = self.tsf.try_borrow_mut() else { return false };
        let previous = slot.take();
        drop(slot);
        drop(previous);
        let focus_changed = || self.tsf_attach_lost_focus.get() || unsafe { GetFocus() } != focus;
        if !self.owns_tsf_window(hwnd) || focus_changed() {
            self.tsf_restore_on_focus.set(self.owns_tsf_window(hwnd));
            return false;
        }
        let Ok(session) = TsfSession::from_store(hwnd, projection, Rc::clone(&self.story_writes_suspended))
            else { return false };
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        window_tabs_test::during_tsf_attach(self, hwnd);
        if !self.owns_tsf_window(hwnd) {
            return false;
        }
        if focus_changed() {
            self.tsf_restore_on_focus.set(true);
            return false;
        }
        let current = tab == self.active_document_tab() && self.preview.try_borrow().ok()
            .and_then(|preview| preview.tsf_text_snapshot().ok().map(|snapshot| session.matches_attach_snapshot(snapshot)))
            == Some(true);
        if !current {
            self.tsf_restore_on_focus.set(true);
            return false;
        }
        let Ok(mut slot) = self.tsf.try_borrow_mut() else { return false };
        debug_assert!(slot.is_none());
        *slot = Some(session);
        self.tsf_restore_on_focus.set(false);
        true
    }

    pub(super) fn detach_tsf(&self) {
        let session = self.tsf.try_borrow_mut().ok().and_then(|mut stored| stored.take());
        drop(session);
    }

    pub(super) fn route_tsf_key(&self, message: &MSG) -> bool {
        if self.rectangle_caret.get().is_some() || (message.message == WM_KEYDOWN
            && message.wParam.0 as u16 == windows::Win32::UI::Input::KeyboardAndMouse::VK_F2.0
            && self.rectangle_caret_target(message.hwnd).is_some())
        {
            return false;
        }
        if self.preview.try_borrow().is_ok_and(|preview| preview.has_read_only_body_span()) {
            return false;
        }
        if message.message == WM_KEYDOWN {
            let (key, control, shift) = (message.wParam.0 as u16, pressed(VK_CONTROL.0), pressed(VK_SHIFT.0));
            if window_body_style::default_style_shortcut(message.message, message.wParam).is_some()
                || file_shortcut(key, control, shift).is_some()
                || find_shortcut(key, control, shift).is_some()
                || model_shortcut(key, control, shift).is_some()
                || character_shortcut(key, control, shift).is_some()
                || page_shortcut(key, control, shift).is_some()
                || (body_select_all_shortcut(key, control, shift)
                    && unsafe { GetFocus() } == message.hwnd && !self.tsf_is_composing())
                || (body_selection_edge_key(key, shift).is_some() && !self.tsf_is_composing())
                || self.plain_body_line_key(message.hwnd, key, control, shift).is_some()
                || (word_delete_direction(key, control, shift).is_some() && !self.tsf_is_composing())
                || (!control && (key == VK_UP.0 || key == VK_DOWN.0) && !self.tsf_is_composing()
                    && self.preview.try_borrow().is_ok_and(|preview| preview.block_selection_active()))
                || (!control && !shift && !self.tsf_is_composing()
                    && (key == VK_F3.0 || (key == VK_ESCAPE.0 && self.preview.try_borrow()
                        .is_ok_and(|preview| preview.block_selection_active() || preview.has_ordered_object_selection()))))
                || (key == VK_F5.0 && !control && !shift)
                || (key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F6.0 && control && shift)
                || (self.reference_focus_key(message.message, message.wParam) && self.reference_pane_focus_available())
                || (!control && cell_view_arrow(key).is_some() && self.cell_view_active())
                || (key == VK_TAB.0 && (control || (self.cell_has_focus() && !self.tsf_is_composing())))
            {
                return false;
            }
        }
        !self.file_prompt.get()
            && self.preview.try_borrow().is_ok_and(|preview| !preview.has_body_span() && !preview.has_ordered_object_selection())
            && self.tsf.try_borrow().ok().is_some_and(|tsf| {
                tsf.as_ref().is_some_and(|tsf| {
                    let plain_escape = message.message == WM_KEYDOWN && message.wParam.0 == usize::from(VK_ESCAPE.0)
                        && !pressed(VK_CONTROL.0) && !pressed(VK_SHIFT.0)
                        && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0);
                    let cancelling = plain_escape && tsf.is_composing() && tsf.owns_keyboard_message(message);
                    tsf.route_key(message, cancelling).unwrap_or(cancelling)
                })
            })
    }

    pub(super) fn sync_tsf(&self, preview: &mut Preview, tsf: &TsfSession) -> bool {
        let synced = preview.tsf_text_snapshot().ok().is_some_and(|snapshot| tsf.synchronize(snapshot).is_ok());
        if !synced {
            preview.notice_tsf_error();
        }
        synced
    }

    pub(super) fn sync_active_tsf(&self, preview: &mut Preview) {
        if let Ok(tsf) = self.tsf.try_borrow() {
            if let Some(tsf) = tsf.as_ref() {
                self.sync_tsf(preview, tsf);
            }
        }
    }

    pub(super) fn tsf_update(&self, hwnd: HWND) {
        if !self.file_prompt.get() {
            self.drain_tsf(hwnd, false);
            let redraw = self.tsf.try_borrow().ok().is_some_and(|tsf| {
                tsf.as_ref().is_some_and(TsfSession::take_redraw)
            });
            if redraw || self.tsf_is_composing() {
                if let Ok(mut preview) = self.preview.try_borrow_mut() {
                    preview.clear_wrapped_line_end();
                    if self.tsf_is_composing() {
                        preview.cancel_read_only_body_span();
                    }
                }
                invalidate(hwnd);
            }
        }
    }

    pub(super) fn drain_tsf(&self, hwnd: HWND, finish_composition: bool) -> bool {
        let Ok(tsf) = self.tsf.try_borrow() else { return false };
        let Some(tsf) = tsf.as_ref() else { return true };
        if tsf.lock_is_active() {
            return false;
        }
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return false };
        if finish_composition && (tsf.finish_composition().is_err() || tsf.is_composing()) {
            preview.notice_tsf_error();
            invalidate(hwnd);
            return false;
        }
        let (version, paragraph) = match preview.tsf_text_snapshot() {
            Ok(snapshot) => (snapshot.version, snapshot.paragraph),
            // A caret cell that takes no typing (one holding only a 계산식) has no text store to
            // drain: 되돌리기, 고치기 and 계산식 go on there instead of failing as a lost composition.
            Err(_) if preview.cell_has_focus() && !tsf.is_composing() => return true,
            Err(_) => {
                preview.notice_tsf_error();
                invalidate(hwnd);
                return false;
            }
        };
        let synchronized = match tsf.take_pending_edit_at(version, paragraph) {
            Ok(None) => true,
            Ok(Some(edit)) => {
                preview.apply_tsf_edit(edit);
                invalidate(hwnd);
                self.sync_tsf(&mut preview, tsf)
            }
            Err(_) => {
                preview.notice_tsf_error();
                invalidate(hwnd);
                self.sync_tsf(&mut preview, tsf)
            }
        };
        drop(preview);
        synchronized && tsf.flush_callbacks().is_ok() && (!finish_composition || tsf.document_change_ready())
    }
}
