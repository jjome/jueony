//! Opens Hangul's 글자 모양 (Alt+L) and 문단 모양 (Alt+T) dialogs for the body text.

use super::*;

impl WindowState {
    pub(super) fn open_character_shape(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 입력 조합을 마친 뒤 글자 모양을 바꾸세요.");
        }
        let target = match self.preview.try_borrow().map(|preview| preview.character_shape_target()) {
            Ok(Ok(target)) => target,
            _ => return self.set_notice(hwnd, "글자 모양을 바꿀 본문에 캐럿을 놓으세요."),
        };
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        let result = crate::character_shape_dialog::edit_character_shape(hwnd, target.clone());
        self.end_file_prompt(hwnd);
        if let Some(shape) = result {
            self.run_edit_key(hwnd, |preview| preview.apply_character_shape(&target, &shape));
        }
    }

    pub(super) fn open_paragraph_shape(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 입력 조합을 마친 뒤 문단 모양을 바꾸세요.");
        }
        let target = match self.preview.try_borrow().map(|preview| preview.paragraph_shape_target()) {
            Ok(Ok(target)) => target,
            _ => return self.set_notice(hwnd, "문단 모양을 바꿀 본문 문단에 캐럿을 놓으세요."),
        };
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        let tabs = self.preview.try_borrow().ok()
            .and_then(|preview| preview.current_paragraph_tabs().ok()).map(|(_, _, tabs)| tabs);
        let decoration = self.preview.try_borrow().ok().and_then(|preview| {
            let border = preview.paragraph_decoration_target(true).ok()?.1;
            let fill = preview.paragraph_decoration_target(false).ok()?.1;
            Some((border, fill))
        });
        // 문단 종류: 없음 and 개요 문단 follow the caret paragraph's 개요 수준.
        let outline = self.preview.try_borrow().ok().and_then(|preview| preview.current_paragraph_outline().ok());
        crate::paragraph_shape_dialog::offer_outline(outline.map(|(_, outline)| {
            (outline.level, std::array::from_fn(|level| outline.supports_level(level as u8)))
        }));
        let result = crate::paragraph_shape_dialog::edit_paragraph_shape(hwnd, target, tabs, decoration);
        let outline_choice = crate::paragraph_shape_dialog::take_outline_choice().zip(outline.map(|(paragraph, _)| paragraph));
        self.end_file_prompt(hwnd);
        if let Some((shape, tabs, chosen)) = result {
            self.run_edit_key(hwnd, |preview| {
                preview.apply_paragraph_shape(&target, &shape);
                // 탭 설정 is stored after the shape, against the version that edit produced.
                if let Some(tabs) = tabs {
                    let stored = preview.current_paragraph_tabs()
                        .and_then(|(version, paragraph, _)| preview.apply_paragraph_tabs(version, paragraph, tabs));
                    if stored.is_err() {
                        preview.show_notice("현재 문단에 탭 설정을 적용할 수 없습니다.");
                    }
                }
                if let Some((border, fill)) = chosen {
                    let stored = preview.store_paragraph_decoration(border, true)
                        .and_then(|()| preview.store_paragraph_decoration(fill, false));
                    if stored.is_err() {
                        preview.show_notice("현재 문단에 테두리/배경을 적용할 수 없습니다.");
                    }
                }
                if let Some((level, paragraph)) = outline_choice {
                    if preview.apply_paragraph_outline(paragraph, level).is_err() {
                        preview.show_notice("현재 문단의 개요 수준을 바꿀 수 없습니다.");
                    }
                }
            });
        }
    }
}
