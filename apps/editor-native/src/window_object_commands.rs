use super::*;

impl WindowState {
    pub(super) fn inspect_selected_equation(&self, hwnd: HWND) {
        let equation = self.preview.borrow().selected_equation().cloned();
        let Some(equation) = equation else {
            return self.set_notice(hwnd, "본문 직속 수식을 선택하세요.");
        };
        self.inspect_equation(hwnd, &equation);
    }

    pub(super) fn visible_selected_rectangle(&self, hwnd: HWND, preview: &Preview) -> Option<jueony_editor_native::PageBasicRectangle> {
        let (rectangle, (x, y)) = preview.selected_rectangle()?;
        let size = self.document_client_size(hwnd)?;
        let scale = 96.0 / dpi(hwnd) as f32;
        let width = size.width as f32 * scale;
        let height = size.height.checked_sub(self.tab_height.get())? as f32 * scale;
        let page = self.view.get().page(width, height, preview.sheet());
        let x = page.left + x as f32 * page.zoom;
        let y = page.top + y as f32 * page.zoom;
        (x >= page.left.max(0.0) && x < page.right.min(width)
            && y >= page.top.max(0.0) && y < page.bottom.min(height - crate::hangul_chrome::bottom_height()))
            .then_some(rectangle)
    }

    pub(super) fn inspect_selected_rectangle(&self, hwnd: HWND) {
        let Some(rectangle) = self.visible_selected_rectangle(hwnd, &self.preview.borrow()) else {
            return;
        };
        let tab = self.active_document_tab();
        let selection = self.preview.borrow().rectangle_selection(rectangle);
        let Ok(selection) = selection else {
            let bounds = rectangle.bounds;
            let label = format!("조판 경계 (DIP)  X {:.2}  Y {:.2}\r\n너비 {:.2}  높이 {:.2}",
                bounds.x, bounds.y, bounds.width, bounds.height);
            if let Err(error) = crate::story_dialog::inspect_text(hwnd, "선택 사각형 정보", &label, "본문 직속 사각형") {
                self.set_notice(hwnd, error.to_string());
            }
            return;
        };
        let (width, height) = selection.size();
        let original = format!("{}, {}", width.0, height.0);
        let edited = match crate::story_dialog::edit_single_line(
            hwnd, "선택 사각형 정보", "너비, 높이 (HWPUNIT)", &original,
        ) {
            Ok(Some(text)) => text,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let size = edited.split_once(',').and_then(|(width, height)| {
            Some((width.trim().parse::<u32>().ok()?, height.trim().parse::<u32>().ok()?))
        });
        let Some((new_width, new_height)) = size else {
            return self.set_notice(hwnd, "너비와 높이를 쉼표로 구분한 정수로 입력하세요.");
        };
        if tab != self.active_document_tab()
            || self.visible_selected_rectangle(hwnd, &self.preview.borrow()) != Some(rectangle)
        {
            return self.set_notice(hwnd, "선택한 사각형이 바뀌어 크기를 적용하지 않았습니다.");
        }
        use jueony_editor_native::{PageLength, RectangleAxis};
        let mut preview = self.preview.borrow_mut();
        let result = match (new_width != width.0, new_height != height.0) {
            (true, false) => preview.resize_rectangle_axis(selection, RectangleAxis::Width, PageLength(new_width)),
            (false, true) => preview.resize_rectangle_axis(selection, RectangleAxis::Height, PageLength(new_height)),
            (false, false) => return,
            (true, true) => preview.resize_rectangle(selection, (PageLength(new_width), PageLength(new_height))),
        };
        drop(preview);
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(DocumentError::StaleVersion) => self.set_notice(hwnd, "선택한 사각형이 바뀌어 크기를 적용하지 않았습니다."),
            Err(_) => self.set_notice(hwnd, "선택한 사각형의 크기를 변경할 수 없습니다."),
        }
    }

    pub(super) fn edit_selected_picture_size(&self, hwnd: HWND) {
        let tab = self.active_document_tab();
        let placement = self.preview.borrow().picture_placement_for_edit();
        if let Some(placement) = placement {
            self.run_picture_placement_dialog(hwnd, tab, |preview| preview.apply_inline_placement(placement));
            return;
        }
        let capture = self.preview.borrow().picture_resize_for_edit();
        let Ok(capture) = capture else {
            return self.set_notice(hwnd, "크기를 바꿀 본문 PNG 그림을 선택하세요.");
        };
        self.run_picture_resize_dialog(hwnd, tab, capture, |preview, size| preview.apply_picture_resize(capture, size));
    }

    pub(super) fn run_picture_placement_dialog(
        &self, hwnd: HWND, tab: Option<crate::document_tabs::DocumentTabId>,
        apply: impl FnOnce(&mut Preview) -> std::result::Result<bool, DocumentError>,
    ) {
        use windows::Win32::UI::WindowsAndMessaging::{IDOK, MB_OKCANCEL};
        let choice = unsafe {
            MessageBoxW(Some(hwnd), w!("선택한 PNG를 기존 본문 위치에서 글자처럼 취급할까요?"),
                w!("그림 크기 속성 · 배치"), MB_OKCANCEL)
        };
        if choice != IDOK { return; }
        if tab != self.active_document_tab() {
            return self.set_notice(hwnd, "선택한 문서 탭이 바뀌어 그림 배치를 적용하지 않았습니다.");
        }
        let result = apply(&mut self.preview.borrow_mut());
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(DocumentError::StaleVersion) => self.set_notice(hwnd, "선택한 그림이 바뀌어 배치를 적용하지 않았습니다."),
            Err(_) => self.set_notice(hwnd, "선택한 그림을 글자처럼 배치할 수 없습니다."),
        }
    }

    pub(super) fn run_picture_resize_dialog(
        &self, hwnd: HWND, tab: Option<crate::document_tabs::DocumentTabId>, capture: crate::preview::PictureResize,
        apply: impl FnOnce(&mut Preview, (jueony_editor_native::PageLength, jueony_editor_native::PageLength))
            -> std::result::Result<bool, DocumentError>,
    ) {
        let (width, height) = capture.size;
        let original = format!("{}, {}", width.0, height.0);
        let edited = match crate::story_dialog::edit_single_line(
            hwnd, "그림 크기 속성", "너비, 높이 (HWPUNIT, 1/7200인치)", &original,
        ) {
            Ok(Some(edited)) => edited,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let size = edited.split_once(',').and_then(|(width, height)| {
            Some((width.trim().parse::<u32>().ok()?, height.trim().parse::<u32>().ok()?))
        });
        let Some((width, height)) = size.filter(|(width, height)| *width > 0 && *height > 0) else {
            return self.set_notice(hwnd, "너비와 높이를 쉼표로 구분해 양의 정수로 입력하세요.");
        };
        if tab != self.active_document_tab() {
            return self.set_notice(hwnd, "선택한 문서 탭이 바뀌어 그림 크기를 적용하지 않았습니다.");
        }
        let result = apply(&mut self.preview.borrow_mut(),
            (jueony_editor_native::PageLength(width), jueony_editor_native::PageLength(height)));
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(DocumentError::StaleVersion) => self.set_notice(hwnd, "선택한 그림이 바뀌어 크기를 적용하지 않았습니다."),
            Err(_) => self.set_notice(hwnd, "선택한 그림에 해당 크기를 적용할 수 없습니다."),
        }
    }

    pub(super) fn edit_selected_group_text_line(&self, hwnd: HWND) {
        if self.group_text_highlight.borrow().as_ref().is_some_and(|selected| matches!(selected.hit, GroupTextHit::Nested(_))) {
            return self.edit_selected_nested_group_text_line(hwnd);
        }
        let tab_epoch = self.manual_model_tab_epoch.get();
        let Some((selected, hit, original)) = self.selected_group_text_box_view(hwnd, &self.preview.borrow())
            .filter(|(selected, hit, _)| selected.frame.page == 0 && hit.root_bounds.is_some())
            .filter(|_| self.active_document_allows_cell_edit())
        else {
            return self.set_notice(hwnd, "편집할 수 있는 그룹 안의 한 줄 글상자를 선택하세요.");
        };
        let Ok(source) = self.preview.borrow().view_source() else {
            return self.set_notice(hwnd, "그룹 글상자의 원본 파일을 확인할 수 없습니다.");
        };
        let Some(workspace) = self.model_workspace_environment() else {
            return self.set_notice(hwnd, "현재 업무를 확인할 수 없습니다.");
        };
        let owner = self.preview.borrow().story_view_owner();
        let is_current = || {
            if unsafe { GetFocus() } != hwnd || self.manual_model_tab_epoch.get() != tab_epoch
                || !self.active_document_allows_cell_edit()
            {
                return false;
            }
            // Owned dialogs clear the old paint receipt when the editor loses focus.
            invalidate(hwnd);
            let _ = unsafe { UpdateWindow(hwnd) };
            let preview = self.preview.borrow();
            self.manual_model_tab_epoch.get() == tab_epoch
                && self.model_workspace_environment().as_ref() == Some(&workspace)
                && Arc::ptr_eq(&owner, &preview.story_view_owner())
                && self.group_paint_frame.get() == Some(selected.frame)
                && self.current_group_frame(hwnd, &preview) == Some(selected.frame)
                && preview.view_source().as_ref() == Ok(&source)
                && !self.model_session.has_request() && !self.model_session.has_review()
                && self.group_text_highlight.borrow().as_ref().is_none_or(|current| {
                    current.frame == selected.frame && current.point == selected.point
                        && current.hit == selected.hit && !current.root_selected
                })
                && preview.direct_group_text_view(selected.point.0, selected.point.1).as_ref()
                    .is_some_and(|(current, text)| current == &hit && text == &original)
        };

        // G091: the caret recorded by the last edit of this child, also after a recovered draft.
        let initial = self.preview.borrow().group_draft_range(&GroupTextHit::Direct(hit.clone()), &original);
        self.file_prompt.set(true);
        let input = crate::story_dialog::edit_tracked_group_line(
            hwnd, "그룹 글상자 한 줄 편집", "원래 줄의 글자 수와 UTF-16 경계를 유지하세요.", &original, initial,
        );
        self.file_prompt.set(false);
        let (replacement, range) = match input {
            Ok((Some(text), range)) if text != original => (text, range),
            Ok(_) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if !is_current() {
            return self.set_notice(hwnd, "원본이나 선택이 바뀌어 편집을 적용하지 않았습니다.");
        }
        let staged = self.preview.borrow_mut().replace_group_text_line(
            selected.point, &hit, &original, &replacement, true,
        );
        if staged != Ok(true) {
            return self.set_notice(hwnd, "같은 형식의 사본에서 글상자 변경을 확인할 수 없습니다.");
        }

        let question: Vec<_> = format!("이 그룹 글상자의 한 줄을 바꿀까요?\n\n기존: {original}\n변경: {replacement}")
            .encode_utf16().chain([0]).collect();
        self.file_prompt.set(true);
        let approved = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("그룹 글상자 편집 확인"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        self.file_prompt.set(false);
        if approved != IDYES {
            return;
        }
        if !is_current() {
            return self.set_notice(hwnd, "원본이나 선택이 바뀌어 편집을 적용하지 않았습니다.");
        }
        let result = self.preview.borrow_mut().replace_group_text_line(
            selected.point, &hit, &original, &replacement, false,
        );
        match result {
            Ok(true) => {
                if let Some(range) = range {
                    self.preview.borrow_mut().set_group_draft_range(range);
                }
                self.clear_group_text_highlight();
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "그룹 글상자에 변경을 적용할 수 없습니다."),
        }
    }

    pub(super) fn edit_selected_text_box(&self, hwnd: HWND) {
        if self.edit_selected_cell_text_box(hwnd) || self.edit_selected_deep_group_text_line(hwnd) {
            return;
        }
        let tab = self.active_document_tab();
        let capture = self.preview.borrow().selected_text_box_for_edit();
        let Ok(capture) = capture else {
            return self.set_notice(hwnd, "편집할 본문 글상자를 선택하세요.");
        };
        let owner = self.preview.borrow().story_view_owner();
        let can_restore = self.preview.borrow().saved_text_box_view_matches(&capture);
        let opened = can_restore.then(|| self.open_text_box_view(capture.owner(), &capture.original)).flatten();
        let initial_range = opened.as_ref().and_then(|view| view.range)
            .or_else(|| self.preview.borrow().draft_text_box_range(&capture));
        let (edited, range) = match crate::story_dialog::edit_text_box(
            hwnd, &capture.original, initial_range, can_restore,
        ) {
            Ok(result) => result,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if tab != self.active_document_tab() || !Arc::ptr_eq(&owner, &self.preview.borrow().story_view_owner()) {
            return self.set_notice(hwnd, "선택한 문서 탭이 바뀌어 글상자 편집을 적용하지 않았습니다.");
        }
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(edited) = edited else { return };
        if edited == capture.original
            && let (Some(opened), Some(range)) = (opened, range)
            && self.preview.borrow().saved_text_box_view_matches(&capture)
        {
            self.persist_text_box_view(opened, capture.owner(), &capture.original, range);
        }
        let box_owner = capture.owner();
        let result = self.preview.borrow_mut().apply_selected_text_box_text(capture, &edited);
        // The block the box held stays for 편집 > 글자 바꾸기, as Hangul converts in a text box.
        if let (Ok(_), Some((text, units))) = (&result, crate::edit_box_conversion::take_block()) {
            self.preview.borrow_mut().remember_story_block(crate::preview::StoryBlockOwner::TextBox(box_owner), &text, units);
        }
        match result {
            Ok(true) => {
                let mut preview = self.preview.borrow_mut();
                if can_restore && let Some(range) = range {
                    preview.remember_draft_text_box(box_owner, range);
                }
                self.sync_active_tsf(&mut preview);
                drop(preview);
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "선택한 글상자에 변경을 적용할 수 없습니다."),
        }
    }
}
