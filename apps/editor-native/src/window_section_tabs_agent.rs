use super::*;

impl WindowState {
    pub(super) fn capture_agent_section_tabs_request(&self, hwnd: HWND)
        -> std::result::Result<Option<crate::agent_review::section_tabs::SectionTabsTarget>, String>
    {
        let (version, section, before) = self.preview.borrow().current_section_tabs()
            .map_err(|_| "현재 본문 구역의 기본 탭 간격을 읽을 수 없습니다.".to_owned())?;
        let active_tab = self.active_document_tab();
        let label = format!("{}구역 · 반복 간격 (HWPUNIT, 10–999900)", section + 1);
        let Some(value) = crate::story_dialog::edit_single_line(
            hwnd, "구역 기본 탭 간격 제안 설정", &label, &before.0.to_string(),
        ).map_err(|_| "구역 기본 탭 간격 창을 열 수 없습니다.".to_owned())? else {
            return Ok(None);
        };
        let value = value.trim().parse::<u32>().ok().filter(|n| (10..=999_900).contains(n) && *n != before.0)
            .ok_or_else(|| "현재 값과 다른 10–999900 HWPUNIT 정수를 입력하세요.".to_owned())?;
        let preview = self.preview.borrow();
        if self.active_document_tab() != active_tab || preview.current_section_tabs() != Ok((version, section, before)) {
            return Err("확인한 구역이나 문서가 바뀌었습니다.".to_owned());
        }
        preview.capture_agent_section_tabs(active_tab.map(|id| id.get()), jueony_editor_native::PageLength(value))
            .map(Some).map_err(|error| error.to_string())
    }
}
