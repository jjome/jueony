use super::{window_equation_context::choose_canvas_context_command, *};
use crate::preview::{PicturePlacement, PictureResize};
use jueony_editor_native::{BodyObjectAddress, PageRect};

#[derive(Clone, Copy, PartialEq)]
struct PictureContextTarget {
    page: u32,
    owner: BodyObjectAddress,
    bounds: PageRect,
    action: PictureContextAction,
}

#[derive(Clone, Copy, PartialEq)]
enum PictureContextAction {
    Resize(PictureResize),
    Place(PicturePlacement),
}

impl WindowState {
    pub(super) fn delete_selected_picture(&self, hwnd: HWND) {
        if !self.active_document_allows_cell_edit() || self.tsf_is_composing() {
            return self.set_notice(hwnd, "현재 문서의 그림을 삭제할 수 없습니다.");
        }
        let capture = |preview: &Preview| {
            let target = preview.inline_png_deletion_target()?;
            let source = preview.file_path().map(|_| preview.view_source()).transpose().ok()?;
            Some((target, source))
        };
        let Some(captured) = capture(&self.preview.borrow()) else {
            return self.set_notice(hwnd, "삭제할 본문 그림 하나를 선택하세요.");
        };
        let Ok(png) = self.preview.borrow().selected_inline_png_bytes(captured.0) else {
            return self.set_notice(hwnd, "현재 선택한 그림은 삭제할 수 없습니다.");
        };
        let Some(workspace) = self.model_workspace_environment() else {
            return self.set_notice(hwnd, "현재 업무를 확인할 수 없습니다.");
        };
        let tab = self.active_document_tab();
        let epoch = self.manual_model_tab_epoch.get();
        let answer = unsafe {
            MessageBoxW(Some(hwnd), w!("선택한 본문 그림을 삭제할까요?"), w!("그림 삭제 확인"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        if answer != IDYES {
            return;
        }
        if self.active_document_tab() != tab || self.manual_model_tab_epoch.get() != epoch
            || self.model_workspace_environment().as_ref() != Some(&workspace)
            || self.tsf_is_composing() || !self.active_document_allows_cell_edit()
            || capture(&self.preview.borrow()).as_ref() != Some(&captured)
        {
            return self.set_notice(hwnd, "선택한 그림이나 원본이 바뀌어 삭제하지 않았습니다.");
        }
        let result = self.preview.borrow_mut().delete_selected_inline_png(captured.0, &png);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "현재 선택한 그림은 삭제할 수 없습니다."),
        }
    }

    pub(super) fn picture_context_menu(&self, hwnd: HWND, input: WPARAM, position: LPARAM) -> bool {
        let (point, keyboard_target) = if position.0 == -1 {
            let Some((point, resize)) = self.picture_keyboard_context_point(hwnd, input) else { return false };
            (point, Some(PictureContextAction::Resize(resize)))
        } else {
            let Some(point) = self.canvas_context_anchor(hwnd, input, position) else { return false };
            (point, None)
        };
        let Some(target) = self.preview.try_borrow().ok().and_then(|preview| {
            self.visible_context_picture(hwnd, point, &preview, true)
                .filter(|target| keyboard_target.is_none_or(|expected| target.action == expected))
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
        let selected_for_deletion = |preview: &Preview| {
            matches!(target.action, PictureContextAction::Resize(_))
                && preview.inline_png_deletion_target().is_some_and(|(_, owner, bounds)| {
                    owner == target.owner && bounds == target.bounds
                })
        };
        let mut actions = vec![(MenuCommand::ResizePicture, label)];
        if self.preview.try_borrow().is_ok_and(|preview| selected_for_deletion(&preview)) {
            actions.push((MenuCommand::DeletePicture, w!("선택 그림 삭제…")));
        }
        let picture = self.preview.try_borrow().ok()
            .and_then(|preview| preview.document_pictures().into_iter().find(|picture| picture.owner == Some(target.owner)));
        if let Some(picture) = &picture {
            if picture.video.is_some() {
                actions.insert(0, (MenuCommand::PlayVideo, w!("동영상 재생(&P)")));
            }
            actions.push((MenuCommand::ReplacePicture, w!("그림 바꾸기(&R)...")));
            actions.push((MenuCommand::SavePicture, w!("삽입 그림 저장하기(&S)...")));
            actions.push((MenuCommand::ReducePictures, w!("용량 줄이기 설정(&D)...")));
            if picture.link.is_some() {
                actions.push((MenuCommand::EmbedPicture, w!("문서에 포함(&E)")));
            }
            actions.push((MenuCommand::RegisterDrawingPiece, w!("그리기마당에 등록(&G)...")));
            actions.push((MenuCommand::SaveObjectAsPicture, w!("그림 파일로 저장(&V)...")));
        }
        self.file_prompt.set(true);
        match choose_canvas_context_command(hwnd, point, &actions) {
            Ok(Some(command)) if !matches!(command, MenuCommand::ResizePicture | MenuCommand::DeletePicture) => {
                self.end_file_prompt(hwnd);
                let chosen = self.preview.try_borrow_mut().is_ok_and(|mut preview| {
                    let same = current(&preview, false);
                    if same {
                        preview.choose_picture_again(target.owner);
                    }
                    same
                });
                if chosen {
                    self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
                } else {
                    self.set_notice(hwnd, "메뉴를 연 뒤 그림이나 문서 위치가 바뀌었습니다.");
                }
                return true;
            }
            Ok(Some(command)) if self.drain_tsf(hwnd, false)
                && self.preview.try_borrow().is_ok_and(|preview| {
                    current(&preview, true)
                        && (command != MenuCommand::DeletePicture || selected_for_deletion(&preview))
                }) =>
            {
                if command == MenuCommand::DeletePicture {
                    self.delete_selected_picture(hwnd);
                    self.end_file_prompt(hwnd);
                    return true;
                }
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
            Ok(Some(_)) => self.set_notice(hwnd, "메뉴를 연 뒤 그림이나 문서 위치가 바뀌었습니다."),
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "그림 문맥 메뉴를 열 수 없습니다."),
        }
        self.end_file_prompt(hwnd);
        true
    }

    fn picture_keyboard_context_point(&self, hwnd: HWND, input: WPARAM) -> Option<(POINT, PictureResize)> {
        if input.0 != hwnd.0 as usize || self.file_prompt.get() || !self.canvas_context_ready(hwnd) {
            return None;
        }
        let preview = self.preview.try_borrow().ok()?;
        let selected = preview.picture_resize_for_edit().ok()?;
        let bounds = preview.picture_selection_bounds()?;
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
        Some((screen, selected))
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
                .chain(page.basic_rectangle_triple.iter().flatten())
                .chain(page.basic_rectangle_set.iter()).any(|rectangle| rectangle.hits(x, y))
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
        Some(PictureContextTarget { page: page.index, owner, bounds: picture.bounds, action })
    }
}
