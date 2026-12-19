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
        let decoration = self.preview.try_borrow().ok().and_then(|preview| preview.paragraph_frame_target().ok()).map(|(_, frame)| frame);
        let look = self.preview.try_borrow().ok().filter(|_| target.story).and_then(|preview| preview.format_look().ok());
        let (tabs, decoration) = match &look {
            Some(look) => (Some(look.tabs.clone()), Some(look.paragraph_frame)),
            None => (tabs, decoration),
        };
        // 문단 종류: 없음 and 개요 문단 follow the caret paragraph's 개요 수준.
        let outline = self.preview.try_borrow().ok().and_then(|preview| preview.current_paragraph_outline().ok());
        let story_outline = look.as_ref().map(|look| {
            let level = match look.head {
                jueony_editor_native::text_format::ParagraphHead::Outline(level) => Some(level),
                _ => None,
            };
            // Every document stores the first seven levels.
            (level, std::array::from_fn(|level| level < 7))
        });
        crate::paragraph_shape_dialog::offer_outline(story_outline.or_else(|| outline.map(|(_, outline)| {
            (outline.level, std::array::from_fn(|level| outline.supports_level(level as u8)))
        })));
        let result = crate::paragraph_shape_dialog::edit_paragraph_shape(hwnd, target, tabs, decoration);
        let outline_level = crate::paragraph_shape_dialog::take_outline_choice();
        let outline_choice = outline_level.zip(outline.map(|(paragraph, _)| paragraph));
        self.end_file_prompt(hwnd);
        if let Some((shape, tabs, chosen)) = result {
            if target.story {
                // A cell, text box, 머리말/꼬리말, note or several paragraphs: one undo step for it all.
                return self.run_edit_key(hwnd, |preview| {
                    if preview.format_look().ok() == look {
                        preview.apply_story_paragraph_shape(&target.shape, &shape, tabs, chosen, outline_level);
                    } else {
                        preview.show_notice("문서가 바뀌어 문단 모양을 적용하지 않았습니다.");
                    }
                });
            }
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
                if let Some(frame) = chosen {
                    if preview.store_paragraph_frame(frame).is_err() {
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
