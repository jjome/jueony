use super::*;
use jueony_editor_native::{BodyObjectAddress, PageEquation, PageRect};
use windows::Win32::{
    Graphics::Gdi::ScreenToClient,
    UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, MF_STRING, TPM_NONOTIFY, TPM_RETURNCMD,
        TPM_RIGHTBUTTON, TPM_WORKAREA, TrackPopupMenu,
    },
};

struct CanvasPopup(HMENU);

impl Drop for CanvasPopup {
    fn drop(&mut self) {
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

impl WindowState {
    pub(super) fn equation_context_menu(&self, hwnd: HWND, input: WPARAM, position: LPARAM) -> bool {
        let (screen, keyboard_owner) = if position.0 == -1 {
            let Some((point, owner)) = self.equation_keyboard_context_point(hwnd, input) else { return false };
            (point, Some(owner))
        } else {
            let Some(point) = self.canvas_context_anchor(hwnd, input, position) else { return false };
            (point, None)
        };
        let tab = self.active_document_tab();
        let tab_epoch = self.manual_model_tab_epoch.get();
        let capture = self.preview.try_borrow().ok().and_then(|preview| {
            let (page, equation) = self.visible_context_equation(hwnd, screen, &preview)?;
            if keyboard_owner.is_some_and(|owner| owner != equation.owner) { return None; }
            let editable = page == 0 && !preview.has_ordered_object_selection()
                && preview.selected_equation() == Some(equation);
            Some((page, equation.clone(), preview.body_formatting_target(), editable))
        });
        let Some((page, equation, selection, editable)) = capture else { return false };
        let actions = [
            (MenuCommand::InspectEquation, w!("선택 수식 정보")),
            (MenuCommand::EditEquation, w!("선택 수식 편집…")),
            (MenuCommand::DeleteEquation, w!("선택 수식 삭제…")),
        ];
        let actions = if editable && self.active_document_allows_cell_edit() {
            &actions[..]
        } else {
            &actions[..1]
        };

        self.file_prompt.set(true);
        match choose_canvas_context_command(hwnd, screen, actions) {
            Ok(Some(command)) => {
                let changes_equation = matches!(command, MenuCommand::EditEquation | MenuCommand::DeleteEquation);
                let current = (!changes_equation || self.drain_tsf(hwnd, false))
                    && self.canvas_context_ready(hwnd) && self.active_document_tab() == tab
                    && self.manual_model_tab_epoch.get() == tab_epoch
                    && (!changes_equation || self.active_document_allows_cell_edit())
                    && self.preview.try_borrow().is_ok_and(|preview| {
                        preview.matches_body_formatting_target(&selection)
                            && self.visible_context_equation(hwnd, screen, &preview) == Some((page, &equation))
                            && (!changes_equation || (!preview.has_ordered_object_selection()
                                && preview.selected_equation() == Some(&equation)))
                    });
                if !current {
                    self.set_notice(hwnd, "메뉴를 연 뒤 수식이나 문서 위치가 바뀌었습니다.");
                } else if changes_equation {
                    self.change_selected_equation(hwnd, command == MenuCommand::DeleteEquation);
                } else {
                    self.inspect_equation(hwnd, &equation);
                }
            }
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "수식 문맥 메뉴를 열 수 없습니다."),
        }
        self.end_file_prompt(hwnd);
        true
    }

    fn equation_keyboard_context_point(&self, hwnd: HWND, input: WPARAM) -> Option<(POINT, BodyObjectAddress)> {
        if input.0 != hwnd.0 as usize || self.file_prompt.get() || !self.canvas_context_ready(hwnd) {
            return None;
        }
        let preview = self.preview.try_borrow().ok()?;
        let equation = preview.selected_equation()?;
        let bounds = equation.bounds;
        let center = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
        let size = self.document_client_size(hwnd)?;
        let scale = dpi(hwnd);
        let viewport = viewport_in_screen(hwnd, size, scale, self.document_client_left(hwnd))?;
        let tabs = self.tab_height.get();
        let point = ClientPoint::visible_page_point(
            (size.width, size.height.checked_sub(tabs)?), scale, self.view.get(), preview.sheet(), center,
        )?;
        let screen = POINT {
            x: viewport.left.checked_add(point.x)?,
            y: viewport.top.checked_add(i32::try_from(tabs).ok()?)?.checked_add(point.y)?,
        };
        Some((screen, equation.owner))
    }

    pub(super) fn canvas_context_ready(&self, hwnd: HWND) -> bool {
        (unsafe { GetFocus() }) == hwnd
            && !self.tsf_is_composing() && self.text_drag.get().is_none()
            && self.rectangle_caret.get().is_none()
            && self.group_text_highlight.try_borrow().is_ok_and(|highlight| highlight.is_none())
    }

    pub(super) fn canvas_context_anchor(&self, hwnd: HWND, input: WPARAM, position: LPARAM) -> Option<POINT> {
        if input.0 != hwnd.0 as usize || position.0 == -1 || self.file_prompt.get()
            || !self.canvas_context_ready(hwnd)
        {
            return None;
        }
        let anchor = ClientPoint::from_mouse_parameter(position.0);
        Some(POINT { x: anchor.x, y: anchor.y })
    }

    pub(super) fn canvas_context_page_point(&self, hwnd: HWND, mut screen: POINT, preview: &Preview) -> Option<(f64, f64)> {
        if !unsafe { ScreenToClient(hwnd, &mut screen) }.as_bool() {
            return None;
        }
        let size = self.document_client_size(hwnd)?;
        let point = ClientPoint { x: screen.x.checked_sub(self.document_client_left(hwnd))?, y: screen.y };
        point.on_page_below((size.width, size.height), dpi(hwnd), self.view.get(), preview.sheet(), self.tab_height.get())
    }

    fn visible_context_equation<'a>(
        &self, hwnd: HWND, screen: POINT, preview: &'a Preview,
    ) -> Option<(u32, &'a PageEquation)> {
        if preview.cell_has_focus() || preview.cell_view_active() || preview.block_selection_active()
            || preview.has_body_span() || preview.has_read_only_direct_objects() || preview.has_rectangle_focus()
        {
            return None;
        }
        let (x, y) = self.canvas_context_page_point(hwnd, screen, preview)?;
        let (_, page) = preview.page_with_version()?;
        let hits = |bounds: PageRect| {
            x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
        };
        let mut equations = page.equations.iter().filter(|equation| hits(equation.bounds));
        let equation = equations.next()?;
        if equations.next().is_some() || !preview.has_painted_equation(equation.owner)
            || page.pictures.iter().any(|picture| hits(picture.bounds))
            || page.text_boxes.iter().any(|text_box| hits(text_box.bounds))
            || page.basic_rectangle.is_some_and(|rectangle| rectangle.hits(x, y))
            || page.table_cell_at(x, y).is_some() || page.merged_cell_at(x, y).is_some()
        {
            return None;
        }
        Some((page.index, equation))
    }

    pub(super) fn change_selected_equation(&self, hwnd: HWND, delete: bool) {
        let capture = |preview: &Preview| {
            let equation = preview.selected_equation()?;
            if preview.page()?.index != 0 || preview.has_ordered_object_selection()
                || !preview.has_painted_equation(equation.owner)
            {
                return None;
            }
            let source = preview.file_path().map(|_| preview.view_source()).transpose().ok()?;
            Some((preview.document_version(), preview.preferred_format(), equation.clone(), source))
        };
        if !self.active_document_allows_cell_edit() || self.tsf_is_composing() {
            return self.set_notice(hwnd, "현재 문서의 수식을 편집할 수 없습니다.");
        }
        let Some(target) = capture(&self.preview.borrow()) else {
            return self.set_notice(hwnd, "편집할 본문 수식 하나를 선택하세요.");
        };
        let Some(workspace) = self.model_workspace_environment() else {
            return self.set_notice(hwnd, "현재 업무를 확인할 수 없습니다.");
        };
        let tab = self.active_document_tab();
        let epoch = self.manual_model_tab_epoch.get();
        let original = &target.2.script;
        let script = if delete {
            None
        } else {
            match crate::story_dialog::edit_single_line(
                hwnd, "선택 수식 편집", "현재 수식 상자에 들어가는 한 줄 스크립트를 입력하세요.", original,
            ) {
                Ok(Some(script)) if script == *original => return,
                Ok(Some(script)) if !script.trim().is_empty() && script.len() <= 4096
                    && !script.chars().any(char::is_control) => Some(script),
                Ok(Some(_)) => return self.set_notice(hwnd, "비어 있지 않은 한 줄 수식 스크립트를 입력하세요."),
                Ok(None) => return,
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            }
        };
        let is_current = || {
            if unsafe { GetFocus() } != hwnd || self.active_document_tab() != tab
                || self.manual_model_tab_epoch.get() != epoch || self.tsf_is_composing()
                || self.model_workspace_environment().as_ref() != Some(&workspace)
                || !self.active_document_allows_cell_edit()
            {
                return false;
            }
            // A modal focus transition clears the paint receipt. Validate the newly painted owner.
            invalidate(hwnd);
            let _ = unsafe { UpdateWindow(hwnd) };
            self.manual_model_tab_epoch.get() == epoch
                && capture(&self.preview.borrow()).as_ref() == Some(&target)
        };
        if !is_current() {
            return self.set_notice(hwnd, "선택한 수식이나 원본이 바뀌었습니다.");
        }
        let message = match script.as_deref() {
            Some(script) => format!("선택한 수식을 바꿀까요?\n\n기존: {original}\n변경: {script}"),
            None => format!("선택한 수식을 삭제할까요?\n\n{original}"),
        };
        let question: Vec<_> = message.encode_utf16().chain([0]).collect();
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("수식 변경 확인"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        if answer != IDYES {
            return;
        }
        if !is_current() {
            return self.set_notice(hwnd, "선택한 수식이나 원본이 바뀌었습니다.");
        }
        let (version, format, equation, _) = target;
        let result = self.preview.borrow_mut().apply_selected_equation_script(version, format, &equation, script.as_deref());
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "다른 내용과 배치를 보존하는 변경만 적용할 수 있습니다."),
        }
    }

    pub(super) fn insert_equation(&self, hwnd: HWND) {
        if !self.active_document_allows_cell_edit() || self.tsf_is_composing()
            || self.rectangle_caret.get().is_some() || self.group_text_highlight.borrow().is_some()
        {
            return self.set_notice(hwnd, "현재 편집 상태에서는 수식을 넣을 수 없습니다.");
        }
        let capture = |preview: &Preview| {
            let target = preview.equation_menu_insertion().ok()?;
            let source = match preview.file_path() {
                Some(path) if !std::fs::metadata(path).ok()?.permissions().readonly() => {
                    Some(preview.view_source().ok()?)
                }
                Some(_) => return None,
                None => None,
            };
            Some((target, preview.preferred_format(), source))
        };
        let Some(target) = capture(&self.preview.borrow()) else {
            return self.set_notice(hwnd, "편집할 수 있는 본문 문단 끝에 캐럿을 놓으세요.");
        };
        let Some(workspace) = self.model_workspace_environment() else {
            return self.set_notice(hwnd, "현재 업무를 확인할 수 없습니다.");
        };
        let tab = self.active_document_tab();
        let epoch = self.manual_model_tab_epoch.get();
        let script = match crate::story_dialog::edit_single_line(
            hwnd, "수식 넣기", "수식 스크립트를 한 줄로 입력하세요. 예: {a} over {b}", "",
        ) {
            Ok(Some(script)) => script,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if self.active_document_tab() != tab || self.manual_model_tab_epoch.get() != epoch
            || self.model_workspace_environment().as_ref() != Some(&workspace)
            || self.tsf_is_composing() || !self.active_document_allows_cell_edit()
            || capture(&self.preview.borrow()).as_ref() != Some(&target)
        {
            return self.set_notice(hwnd, "수식을 넣을 문서나 위치가 바뀌었습니다.");
        }
        let ((version, at), format, _) = target;
        let result = self.preview.borrow_mut().apply_equation_insertion(version, at, format, &script);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "현재 본문 위치에 이 수식을 넣을 수 없습니다."),
        }
    }

    pub(super) fn inspect_equation(&self, hwnd: HWND, equation: &PageEquation) {
        let bounds = equation.bounds;
        let label = format!("조판 경계 (DIP)  X {:.2}  Y {:.2}\r\n너비 {:.2}  높이 {:.2}",
            bounds.x, bounds.y, bounds.width, bounds.height);
        if let Err(error) = crate::story_dialog::inspect_text(
            hwnd, "선택 수식 정보", &label, &equation.script.replace('\0', "�"),
        ) {
            self.set_notice(hwnd, error.to_string());
        }
    }
}

pub(super) fn choose_canvas_context_action(owner: HWND, point: POINT, command: MenuCommand, label: PCWSTR) -> Result<bool> {
    choose_canvas_context_command(owner, point, &[(command, label)])
        .map(|selected| selected == Some(command))
}

pub(super) fn choose_canvas_context_command(
    owner: HWND, point: POINT, actions: &[(MenuCommand, PCWSTR)],
) -> Result<Option<MenuCommand>> {
    let popup = CanvasPopup(unsafe { CreatePopupMenu()? });
    for &(command, label) in actions {
        unsafe { AppendMenuW(popup.0, MF_STRING, command as usize, label)? };
    }
    let selected = unsafe {
        TrackPopupMenu(popup.0, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_WORKAREA,
            point.x, point.y, None, owner, None)
    };
    Ok(actions.iter().find_map(|&(command, _)| (selected.0 as usize == command as usize).then_some(command)))
}
