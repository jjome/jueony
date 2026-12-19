use super::*;

impl WindowState {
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
