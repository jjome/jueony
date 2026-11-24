use super::*;
use jueony_editor_native::PageLength;

impl WindowState {
    pub(super) fn change_section_master_position(&self, hwnd: HWND) {
        let captured = self.preview.borrow().current_master_position();
        let Ok((target, x)) = captured else {
            return self.set_notice(hwnd, "현재 구역에 편집 가능한 한 줄 바탕쪽 문구를 먼저 만드세요.");
        };
        let initial = x.0.to_string();
        let input = match crate::story_dialog::edit_single_line(
            hwnd, "양쪽 공통 바탕쪽 위치", "가로 위치 (HWPUNIT 정수)", &initial,
        ) {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "바탕쪽 위치 창을 열 수 없습니다."),
        };
        let Ok(x) = input.trim().parse::<u32>() else {
            return self.set_notice(hwnd, "가로 위치를 0 이상의 정수로 입력하세요.");
        };
        let applied = self.preview.borrow_mut().apply_master_position(target, PageLength(x));
        match applied {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "현재 구역의 용지 범위 안에서 바탕쪽 위치를 지정하세요."),
        }
    }
}
