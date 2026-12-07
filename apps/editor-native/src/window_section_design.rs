use super::*;

impl WindowState {
    pub(super) fn change_page_setup(&self, hwnd: HWND) {
        let captured = self.preview.borrow().current_page_setup();
        let Ok((version, section, original)) = captured else {
            return self.set_notice(hwnd, "현재 구역의 용지 설정을 읽을 수 없습니다.");
        };
        let updated = match edit_page_setup(hwnd, original) {
            Ok(Some(updated)) => updated,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let applied = self.preview.borrow_mut().apply_page_setup(version, section, updated);
        match applied {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.view.set(View::fit());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "현재 구역에 용지 설정을 적용할 수 없습니다."),
        }
    }

    /// 쪽 탭의 세로·가로: Hangul turns the caret's section at once, without the 편집 용지 dialog.
    pub(super) fn set_page_orientation(&self, hwnd: HWND, orientation: jueony_editor_native::PageOrientation) {
        let captured = self.preview.borrow().current_page_setup();
        let Ok((version, section, original)) = captured else {
            return self.set_notice(hwnd, "현재 구역의 용지 설정을 읽을 수 없습니다.");
        };
        if original.orientation == orientation {
            return;
        }
        let updated = jueony_editor_native::SectionPageSetup { orientation, ..original };
        let applied = self.preview.borrow_mut().apply_page_setup(version, section, updated);
        match applied {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.view.set(View::fit());
                self.refresh_file_view(hwnd);
                self.refresh_chrome();
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "현재 구역에 용지 방향을 적용할 수 없습니다."),
        }
    }

    pub(super) fn change_section_columns(&self, hwnd: HWND) {
        let captured = {
            let preview = self.preview.borrow();
            preview.body_insertion().and_then(|target| preview.section_columns_at(target).map(|value| (target, value)))
        };
        let Ok((target, (count, gap))) = captured else {
            return self.set_notice(hwnd, "현재 본문 구역의 단 설정을 읽을 수 없습니다.");
        };
        let value = crate::story_dialog::edit_single_line(
            hwnd, "구역 단 설정", "단 수(1–255), 간격(HWPUNIT, 1단이면 0)", &format!("{count}, {}", gap.0),
        );
        let value = match value {
            Ok(Some(value)) => value,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "구역 단 설정 창을 열 수 없습니다."),
        };
        let Some((count, gap)) = parse_section_columns(&value) else {
            return self.set_notice(hwnd, "단 수와 간격을 쉼표로 구분한 정수로 입력하세요. 1단의 간격은 0입니다.");
        };
        let result = self.preview.borrow_mut().set_captured_section_columns(target, count, gap);
        if result.is_err() {
            self.set_notice(hwnd, "현재 구역의 용지나 본문에 이 단 설정을 적용할 수 없습니다.");
        } else {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
        }
    }

    pub(super) fn change_section_solid_background(&self, hwnd: HWND, parity: Option<jueony_editor_native::BackgroundParity>) {
        let captured = self.preview.borrow().current_solid_background(parity);
        let Ok((target, color)) = captured else {
            return self.set_notice(hwnd, "현재 구역의 단색 배경을 읽을 수 없습니다.");
        };
        let title = match parity {
            Some(jueony_editor_native::BackgroundParity::Odd) => "홀수 쪽 단색 배경",
            Some(jueony_editor_native::BackgroundParity::Even) => "짝수 쪽 단색 배경",
            None => "구역 단색 배경",
        };
        let initial = color.map(|[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}")).unwrap_or_default();
        let input = match crate::story_dialog::edit_single_line(
            hwnd, title, "색상 #RRGGBB (비우면 지우기)", &initial,
        ) {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "배경 설정 창을 열 수 없습니다."),
        };
        let color = match parse_solid_background(&input) {
            Ok(color) => color,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let result = self.preview.borrow_mut().apply_solid_background(target, parity, color);
        if result.is_err() {
            self.set_notice(hwnd, "현재 구역의 단색 배경을 바꿀 수 없습니다.");
        } else {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
        }
    }

    pub(super) fn change_section_master_line(&self, hwnd: HWND) {
        let captured = self.preview.borrow().current_master_line();
        let Ok((target, text)) = captured else {
            return self.set_notice(hwnd, "현재 본문 구역의 바탕쪽 문구를 읽을 수 없습니다.");
        };
        let input = crate::story_dialog::edit_single_line(
            hwnd, "양쪽 공통 바탕쪽 문구", "모든 쪽에 적용되는 한 줄 (비우면 삭제)", text.as_deref().unwrap_or(""),
        );
        let input = match input {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "바탕쪽 문구 편집 창을 열 수 없습니다."),
        };
        let text = (!input.is_empty()).then_some(input.as_str());
        let result = self.preview.borrow_mut().apply_master_line(target, text);
        if result.is_err() {
            self.set_notice(hwnd, "현재 구역의 바탕쪽 문구를 바꿀 수 없습니다.");
        } else {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
        }
    }
}
