use super::*;

impl WindowState {
    pub(super) fn run_edit_key(&self, hwnd: HWND, edit: impl FnOnce(&mut Preview)) {
        if !self.file_prompt.get() && self.drain_tsf(hwnd, true) {
            if let Ok(mut preview) = self.preview.try_borrow_mut() {
                edit(&mut preview);
                #[cfg(test)]
                preview.test_log_wrapped_line_end("after-key-before-tsf-sync");
                self.sync_active_tsf(&mut preview);
                #[cfg(test)]
                preview.test_log_wrapped_line_end("after-tsf-sync");
                invalidate(hwnd);
            }
        }
    }

    pub(super) fn run_clipboard(&self, hwnd: HWND, command: ClipboardCommand) {
        // With nothing selected in a cell of an inner table there is nothing to copy.
        if command != ClipboardCommand::Paste && self.preview.try_borrow().is_ok_and(|preview| {
            preview.cell_view_active() && preview.clip_source().is_none()
        }) {
            return;
        }
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        if command == ClipboardCommand::Paste {
            if let Some(text) = self.scripted_paste.get() {
                self.run_edit_key(hwnd, |preview| {
                    preview.clipboard(command, &mut body_span_paste_test::ScriptedClipboard(text));
                });
                return;
            }
        }
        if command == ClipboardCommand::Paste && self.paste_copied_object(hwnd) {
            return;
        }
        if command == ClipboardCommand::Paste && !self.paste_may_go_on(hwnd) {
            return;
        }
        let sequence = crate::clipboard_history::sequence();
        let before = self.preview.borrow().document_version();
        self.run_edit_key(hwnd, |preview| {
            let tab = self.active_document_tab();
            preview.clipboard_with_tab_guard(command, &mut WindowsClipboard(hwnd), || self.active_document_tab() == tab);
        });
        if command != ClipboardCommand::Paste && !cfg!(test) && crate::clipboard_history::sequence() != sequence {
            // 클립보드 작업 창 keeps what was copied or cut here.
            crate::clipboard_history::remember(hwnd);
        }
        if command == ClipboardCommand::Paste && !self.preview.try_borrow().is_ok_and(|preview| preview.is_current_version(before)) {
            self.show_paste_button(hwnd);
        }
    }

    pub(super) fn select_all_body(&self, hwnd: HWND) {
        if unsafe { GetFocus() } != hwnd || self.file_prompt.get() || self.tsf_is_composing()
            || self.paint_error.get().is_some() || !self.document_read_input_ready()
            || self.group_text_highlight.borrow().is_some()
        {
            return;
        }
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return; };
        if !preview.select_all_body() {
            return;
        }
        self.sync_active_tsf(&mut preview);
        drop(preview);
        self.cancel_text_drag(hwnd);
        invalidate(hwnd);
    }
}
