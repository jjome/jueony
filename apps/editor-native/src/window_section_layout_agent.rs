use super::*;
use crate::agent_review::section_layout::{SectionLayoutChange, SectionLayoutKind, SectionLayoutTarget};
use jueony_editor_native::{PageBorderInclusion, PageBorderPages};

impl WindowState {
    /// NR-13: asks locally for the exact section layout change a model menu proposes, then
    /// captures it and dry-runs it. Nothing typed here is sent to the model.
    pub(super) fn capture_agent_section_layout_request(&self, hwnd: HWND, kind: SectionLayoutKind)
        -> std::result::Result<Option<SectionLayoutTarget>, String>
    {
        let tab = self.active_document_tab();
        let (version, active, _) = self.preview.borrow().current_page_setup()
            .map_err(|_| "현재 구역을 읽을 수 없습니다.".to_owned())?;
        let section = active + 1;
        let change = match kind {
            SectionLayoutKind::PageBorder => {
                let (_, _, current) = self.preview.borrow().current_section_page_border_policy()
                    .map_err(|_| "현재 구역의 쪽 테두리 정책을 편집할 수 없습니다.".to_owned())?;
                let pages = match current.pages {
                    PageBorderPages::All => 0,
                    PageBorderPages::FirstOnly => 1,
                    PageBorderPages::ExceptFirst => 2,
                };
                let flags = |slot: PageBorderInclusion| u8::from(slot.header) | (u8::from(slot.footer) << 1);
                let initial = format!("{pages}, {}, {}, {}", flags(current.both), flags(current.odd), flags(current.even));
                let Some(value) = crate::story_dialog::edit_single_line(
                    hwnd, &format!("AI {section}구역 쪽 테두리 범위"),
                    "표시(0 모두/1 첫 쪽/2 첫 쪽 제외), 양쪽, 홀수, 짝수(0 제외/1 머리말/2 꼬리말/3 모두)",
                    &initial,
                ).map_err(|error| error.to_string())? else { return Ok(None) };
                SectionLayoutChange::PageBorder(super::window_page_border_policy::parse_policy(&value)
                    .ok_or("표시 범위와 세 포함 값을 쉼표로 구분해 입력하세요.")?)
            }
        };
        let preview = self.preview.borrow();
        if self.active_document_tab() != tab
            || preview.current_page_setup().map(|(current, section, _)| (current, section)) != Ok((version, active))
        {
            return Err("확인한 구역이나 문서가 바뀌었습니다.".into());
        }
        preview.capture_agent_section_layout(tab.map(|id| id.get()), change)
            .map(Some).map_err(|error| error.to_string())
    }
}
