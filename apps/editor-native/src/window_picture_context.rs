use super::{window_equation_context::choose_canvas_context_action, *};
use crate::preview::{PicturePlacement, PictureResize};
use jueony_editor_native::PageRect;

#[derive(Clone, Copy, PartialEq)]
struct PictureContextTarget {
    page: u32,
    bounds: PageRect,
    action: PictureContextAction,
}

#[derive(Clone, Copy, PartialEq)]
enum PictureContextAction {
    Resize(PictureResize),
    Place(PicturePlacement),
}

impl WindowState {
    pub(super) fn picture_context_menu(&self, hwnd: HWND, input: WPARAM, position: LPARAM) -> bool {
        let Some(point) = self.canvas_context_anchor(hwnd, input, position) else { return false };
        let Some(target) = self.preview.try_borrow().ok().and_then(|preview| {
            self.visible_context_picture(hwnd, point, &preview, true)
        }) else { return false };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return true };
        let tab = self.active_document_tab();
        let tab_epoch = self.manual_model_tab_epoch.get();
        let current = |preview: &Preview, require_paint| {
            self.manual_model_tab_epoch.get() == tab_epoch
                && self.canvas_context_ready(hwnd)
                && self.formatting_target_matches(preview, &scope)
                && self.visible_context_picture(hwnd, point, preview, require_paint) == Some(target)
        };
        let label = match target.action {
            PictureContextAction::Resize(_) => w!("그림 크기 속성…"),
            PictureContextAction::Place(_) => w!("글자처럼 배치…"),
        };
        self.file_prompt.set(true);
        match choose_canvas_context_action(hwnd, point, MenuCommand::ResizePicture, label) {
            Ok(true) if self.drain_tsf(hwnd, false)
                && self.preview.try_borrow().is_ok_and(|preview| current(&preview, true)) =>
            {
                // The modal can retire the paint receipt when it takes focus.
                match target.action {
                    PictureContextAction::Resize(resize) => self.run_picture_resize_dialog(hwnd, tab, resize, |preview, size| {
                        if !current(preview, false) { return Err(DocumentError::StaleVersion); }
                        preview.apply_context_picture_resize(resize, size)
                    }),
                    PictureContextAction::Place(placement) => self.run_picture_placement_dialog(hwnd, tab, |preview| {
                        if !current(preview, false) { return Err(DocumentError::StaleVersion); }
                        preview.apply_context_picture_placement(placement)
                    }),
                }
            }
            Ok(true) => self.set_notice(hwnd, "메뉴를 연 뒤 그림이나 문서 위치가 바뀌었습니다."),
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "그림 문맥 메뉴를 열 수 없습니다."),
        }
        self.end_file_prompt(hwnd);
        true
    }

    fn visible_context_picture(
        &self, hwnd: HWND, point: POINT, preview: &Preview, require_paint: bool,
    ) -> Option<PictureContextTarget> {
        use super::document_tab_session::TabProtection::Unprotected;
        if preview.cell_has_focus() || preview.cell_view_active() || preview.block_selection_active()
            || preview.has_body_span() || preview.has_ordered_object_selection() || preview.has_rectangle_focus()
            || self.document_protection.get() != Unprotected
            || window_tabs::document_protection(&self.tab_protection_store(), preview.file_path()) != Unprotected
        {
            return None;
        }
        let (x, y) = self.canvas_context_page_point(hwnd, point, preview)?;
        let page = preview.page()?;
        let hits = |bounds: PageRect| {
            x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
        };
        let mut pictures = page.pictures.iter().filter(|picture| hits(picture.bounds));
        let picture = pictures.next()?;
        let owner = picture.owner?;
        if pictures.next().is_some()
            || page.equations.iter().any(|equation| hits(equation.bounds))
            || page.text_boxes.iter().any(|text_box| hits(text_box.bounds))
            || page.tables.iter().copied().any(hits)
            || page.basic_rectangle.iter().chain(page.basic_rectangle_pair.iter().flatten())
                .chain(page.basic_rectangle_triple.iter().flatten()).any(|rectangle| rectangle.hits(x, y))
        {
            return None;
        }
        let action = if picture.inline {
            if require_paint && !preview.has_painted_inline_pictures(&[owner]) { return None; }
            PictureContextAction::Resize(preview.picture_resize_for_owner(owner).ok()?)
        } else {
            if require_paint && !preview.has_painted_floating_picture(owner) { return None; }
            PictureContextAction::Place(preview.picture_placement_for_owner(owner)?)
        };
        Some(PictureContextTarget { page: page.index, bounds: picture.bounds, action })
    }
}
