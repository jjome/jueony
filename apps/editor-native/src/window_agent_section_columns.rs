use super::*;
use crate::preview::SectionColumnsReview;

impl WindowState {
    pub(super) fn capture_agent_section_columns_request(&self, hwnd: HWND)
        -> std::result::Result<Option<SectionColumnsReview>, String>
    {
        let tab = || self.active_document_tab().map(|id| id.get());
        let target = self.preview.borrow().capture_agent_section_columns(tab())
            .map_err(|error| error.to_string())?;
        let (section, (count, gap)) = target.initial();
        let Some(value) = crate::story_dialog::edit_single_line(
            hwnd, "AI 구역 단 설정 대상", &format!("{section}구역 · 동일 너비 단 수(1–255), 간격(HWPUNIT, 1단은 0)"),
            &format!("{count}, {}", gap.0),
        ).map_err(|error| error.to_string())? else { return Ok(None) };
        let next = parse_section_columns(&value)
            .ok_or("단 수와 간격을 쉼표로 구분한 정수로 입력하세요. 1단의 간격은 0입니다.")?;
        self.preview.borrow().review_agent_section_columns(tab(), target, next)
            .map(Some).map_err(|error| error.to_string())
    }
}
