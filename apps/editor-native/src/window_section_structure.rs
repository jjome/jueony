use super::*;

impl WindowState {
    pub(super) fn insert_section_break(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 구역을 나누세요.");
        }
        self.cancel_text_drag(hwnd);
        self.run_edit_key(hwnd, |preview| {
            if preview.insert_section_break() {
                let mut view = self.view.get();
                view.reset_scroll();
                self.view.set(view);
            }
        });
    }

    pub(super) fn merge_body_section(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 구역을 합치세요.");
        }
        self.cancel_text_drag(hwnd);
        self.run_edit_key(hwnd, |preview| {
            if preview.merge_current_body_section() {
                let mut view = self.view.get();
                view.reset_scroll();
                self.view.set(view);
            }
        });
    }

    /// 구역 설정 (Ctrl+N,G): 한글처럼 캐럿 구역의 시작 번호·감추기·간격을 한 창에서 고치고,
    /// 적용 범위에 따라 현재 구역, 문서 전체, 캐럿에서 나눈 새 구역, 블록만의 새 구역(선택된
    /// 문자열) 또는 블록이 걸친 구역들(선택된 구역)에 쓴다.
    pub(super) fn open_section_settings(&self, hwnd: HWND) {
        use crate::section_settings_dialog::{Scope, Values, covered_sections, offered_scopes};
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let captured = self.preview.borrow().current_section_settings();
        let Ok((version, section, settings, tabs)) = captured else {
            return self.set_notice(hwnd, "구역 설정을 읽을 수 없습니다. 본문에 캐럿을 놓고 다시 여세요.");
        };
        let block = self.preview.borrow().section_scope_selection();
        let covered = block.map(|(start, end)| covered_sections(start, end));
        let offered = offered_scopes(covered.as_ref().map(|sections| sections.clone().count()), block.is_none());
        self.cancel_text_drag(hwnd);
        self.file_prompt.set(true);
        let chosen = crate::section_settings_dialog::show(hwnd, Values { settings, tabs }, offered);
        self.end_file_prompt(hwnd);
        let Some((values, scope)) = chosen else { return };
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에서는 구역 설정을 바꿀 수 없습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            let still = preview.current_section_settings().is_ok_and(|(now, at, _, _)| (now, at) == (version, section));
            if !still || preview.section_scope_selection() != block {
                return preview.show_notice("구역 설정을 연 뒤 문서나 캐럿이 바뀌었습니다.");
            }
            let applied = match (scope, block, covered.clone()) {
                (Scope::SelectedText, Some(block), _) => {
                    Some(preview.apply_selected_text_section_settings((version, section), block, values.settings, values.tabs).map(|()| true))
                }
                (Scope::SelectedSections, _, Some(sections)) => {
                    Some(preview.apply_selected_sections_settings((version, section), sections, values.settings, values.tabs))
                }
                _ => None,
            };
            if let Some(applied) = applied {
                match applied {
                    Ok(_) => {}
                    Err(DocumentError::StaleVersion) => preview.show_notice("구역 설정을 연 뒤 문서나 캐럿이 바뀌었습니다."),
                    Err(DocumentError::Unsupported | DocumentError::InvalidRange) => {
                        preview.show_notice("이 블록에는 구역 설정을 적용할 수 없습니다. 표나 개체가 없는 본문 문단을 고르세요.");
                    }
                    Err(_) => preview.show_notice("구역 설정을 적용하지 못했습니다."),
                }
                return;
            }
            let target = if scope == Scope::NewSection {
                // 새 구역으로: 캐럿에서 구역을 나누고 뒤 구역에 쓴다. 나누기와 설정은 두 단계다.
                if !preview.insert_section_break() {
                    return;
                }
                match preview.current_section_settings() {
                    Ok((now, at, _, _)) if at != section => (now, at),
                    _ => return preview.show_notice("나눈 새 구역을 찾지 못해 구역 설정을 적용하지 않았습니다."),
                }
            } else {
                (version, section)
            };
            match preview.apply_section_settings(target, values.settings, values.tabs, scope == Scope::Document) {
                Ok(_) => {}
                Err(DocumentError::StaleVersion) => preview.show_notice("구역 설정을 연 뒤 문서나 캐럿이 바뀌었습니다."),
                Err(DocumentError::Unsupported) => preview.show_notice("이 구역의 설정은 바꿀 수 없습니다."),
                Err(_) => preview.show_notice("구역 설정을 적용하지 못했습니다."),
            }
        });
    }

    pub(super) fn apply_section_columns(&self, hwnd: HWND, count: u8, gap: jueony_editor_native::PageLength) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 단을 설정하세요.");
        }
        self.cancel_text_drag(hwnd);
        self.run_edit_key(hwnd, |preview| preview.apply_section_columns(count, gap));
    }
}
