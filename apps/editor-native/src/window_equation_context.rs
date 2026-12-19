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
            let editable = !preview.has_ordered_object_selection()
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
            .map(|at| preview.unturned_point(at))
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
