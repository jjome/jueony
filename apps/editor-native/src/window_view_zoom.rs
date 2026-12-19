use super::*;

impl WindowState {
    pub(super) fn prompt_zoom_percent(&self, hwnd: HWND) {
        use jueony_editor_native::view_preferences::ZoomPercent;
        let Some((width, height)) = self.document_viewport(hwnd) else { return };
        if !self.begin_file_prompt(hwnd) { return; }
        let tab = self.active_document_tab();
        let (version, percent) = {
            let preview = self.preview.borrow();
            let zoom = self.view.get().page(width, height, preview.sheet()).zoom;
            (preview.document_version(), (zoom * 100.0).round().clamp(15.0, 300.0) as u16)
        };
        let answer = crate::story_dialog::edit_single_line(hwnd, "확대율 지정", "확대율을 15~300 사이의 정수로 입력하세요.", &percent.to_string());
        self.end_file_prompt(hwnd);
        if self.active_document_tab() != tab || !self.preview.borrow().is_current_version(version) {
            return;
        }
        match answer {
            Ok(Some(value)) => {
                if let Some(percent) = value.trim().parse::<u16>().ok().and_then(ZoomPercent::new) {
                    self.change_view(hwnd, |view, width, height, sheet| view.set_zoom_percent(percent, width, height, sheet));
                } else {
                    self.set_notice(hwnd, "확대율은 15~300 사이의 정수여야 합니다.");
                }
            }
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "확대율 입력 창을 열 수 없습니다."),
        }
    }

    pub(super) fn change_view(&self, hwnd: HWND, change: impl FnOnce(&mut View, f32, f32, Sheet)) {
        self.sync_shown_page();
        if let (Some((width, height)), Ok(preview)) = (self.document_viewport(hwnd), self.preview.try_borrow()) {
            let mut view = self.view.get();
            change(
                &mut view,
                width,
                height,
                preview.sheet(),
            );
            self.view.set(view);
            preview.record_painted_object_owners(None);
            preview.clear_mixed_object_focus();
            invalidate(hwnd);
        }
    }
}
