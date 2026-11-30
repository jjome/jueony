use super::*;

impl WindowState {
    pub(super) fn capture_agent_master_line_request(&self, hwnd: HWND, delete: bool) -> std::result::Result<Option<crate::model_job::OpenAiEditRequest>, String> {
        let tab = self.active_document_tab();
        if delete {
            let target = self.preview.borrow().review_agent_master_line_deletion()
                .map_err(|_| "현재 본문 구역에 삭제할 수 있는 한 줄 바탕쪽 문구가 없습니다.")?;
            return Ok(Some(crate::model_job::OpenAiEditRequest::MasterLine(tab.map(|id| id.get()), target)));
        }
        let original = self.preview.borrow().current_master_line()
            .map_err(|_| "현재 본문 구역의 바탕쪽 문구를 읽을 수 없습니다.")?;
        let input = crate::story_dialog::edit_single_line(hwnd, "AI 한 줄 바탕쪽",
            "모든 쪽에 적용할 한 줄 · 바탕쪽 문구와 원문은 로컬에 유지됩니다.", original.1.as_deref().unwrap_or(""))
            .map_err(|error| error.to_string())?;
        let Some(input) = input else { return Ok(None) };
        let preview = self.preview.borrow();
        if self.active_document_tab() != tab || preview.current_master_line().ok() != Some(original) {
            return Err("확인한 바탕쪽 구역이나 문서가 바뀌었습니다.".into());
        }
        let target = preview.review_agent_master_line(input)
            .map_err(|_| "현재 값과 다른 한 줄 바탕쪽 문구를 입력하세요.")?;
        Ok(Some(crate::model_job::OpenAiEditRequest::MasterLine(tab.map(|id| id.get()), target)))
    }

    pub(super) fn capture_agent_solid_background_request(&self, hwnd: HWND) -> std::result::Result<Option<crate::model_job::OpenAiEditRequest>, String> {
        let original = self.preview.borrow().current_solid_background(None).map_err(|error| format!("{error:?}"))?;
        let tab = self.active_document_tab();
        let initial = original.1.map(|[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}")).unwrap_or_default();
        let input = crate::story_dialog::edit_single_line(hwnd, "AI 구역 단색 배경", "색상 #RRGGBB · 문서와 색상은 로컬에 유지됩니다.", &initial)
            .map_err(|error| error.to_string())?;
        let Some(input) = input else { return Ok(None) };
        let color = parse_solid_background(&input)?.ok_or("색상 #RRGGBB를 지정하세요.")?;
        let preview = self.preview.borrow();
        if self.active_document_tab() != tab || preview.current_solid_background(None).ok() != Some(original) {
            return Err("확인한 구역이나 문서가 바뀌었습니다.".into());
        }
        let target = preview.review_agent_solid_background(color).map_err(|error| format!("{error:?}"))?;
        Ok(Some(crate::model_job::OpenAiEditRequest::SolidBackground(tab.map(|id| id.get()), target)))
    }

    pub(super) fn change_section_tabs(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        self.cancel_text_drag(hwnd);
        let find_closed = self.close_find_dialog();
        self.file_prompt.set(false);
        if !find_closed {
            return self.set_notice(hwnd, "찾기 대화상자를 닫지 못했습니다.");
        }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let Ok(captured) = self.preview.borrow().current_section_tabs() else {
            return self.set_notice(hwnd, "구역 기본 탭 간격을 읽을 수 없습니다.");
        };
        self.file_prompt.set(true);
        let value = crate::story_dialog::edit_single_line(
            hwnd, "구역 기본 탭 간격", "반복 간격 (HWPUNIT, 10–999900)", &captured.2.0.to_string(),
        );
        self.file_prompt.set(false);
        let value = match value {
            Ok(Some(value)) => value,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "구역 기본 탭 간격 창을 열 수 없습니다."),
        };
        let Ok(value) = value.trim().parse::<u32>() else {
            return self.set_notice(hwnd, "탭 간격을 HWPUNIT 정수로 입력하세요.");
        };
        let mut applied = false;
        self.run_formatting_edit(hwnd, scope, |preview| {
            applied = preview.apply_section_tabs(captured, jueony_editor_native::PageLength(value)).is_ok();
            if !applied {
                preview.show_notice("현재 구역에 기본 탭 간격을 적용할 수 없습니다.");
            }
        });
        if applied {
            self.refresh_file_view(hwnd);
        }
    }
}
