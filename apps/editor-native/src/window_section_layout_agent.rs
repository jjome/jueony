use super::*;
use crate::agent_review::section_layout::{SectionLayoutChange, SectionLayoutKind, SectionLayoutTarget};
use jueony_editor_native::{BackgroundParity, PageBorderInclusion, PageBorderPages};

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
            SectionLayoutKind::Gradient => {
                let (_, current) = self.preview.borrow().current_page_gradient(None)
                    .map_err(|_| "그림이나 복합 배경이 있는 구역에는 두 색 그러데이션을 적용할 수 없습니다.".to_owned())?;
                let color = |[r, g, b]: [u8; 3]| format!("#{r:02X}{g:02X}{b:02X}");
                let initial = current.map(|gradient| format!("0, {}, {}, {}", color(gradient.start), color(gradient.end), gradient.angle))
                    .unwrap_or_else(|| "0, #FFFFFF, #BDD7EE, 90".into());
                let Some(value) = crate::story_dialog::edit_single_line(
                    hwnd, &format!("AI {section}구역 두 색 그러데이션"),
                    "범위(0 양쪽/1 홀수 쪽/2 짝수 쪽), 시작 #RRGGBB, 끝 #RRGGBB, 각도(0–360)",
                    &initial,
                ).map_err(|error| error.to_string())? else { return Ok(None) };
                let parsed = value.split_once(',').and_then(|(scope, rest)| {
                    let parity = match scope.trim() {
                        "0" => None,
                        "1" => Some(BackgroundParity::Odd),
                        "2" => Some(BackgroundParity::Even),
                        _ => return None,
                    };
                    super::window_page_gradient::parse_gradient(rest).map(|gradient| (parity, gradient))
                });
                let (parity, gradient) = parsed
                    .ok_or("범위와 서로 다른 두 #RRGGBB 색, 0–360 각도를 쉼표로 구분해 입력하세요.")?;
                SectionLayoutChange::Gradient(parity, gradient)
            }
            SectionLayoutKind::PaperRange => {
                let Some(value) = crate::story_dialog::edit_single_line(
                    hwnd, "AI 용지 적용 구역 범위", "첫 구역, 끝 구역 (문서 순서, 1부터 시작 · 전체는 1, 마지막 구역)",
                    &format!("{section}, {section}"),
                ).map_err(|error| error.to_string())? else { return Ok(None) };
                let sections = super::window_page_setup_scope::parse_range(&value)
                    .ok_or("첫 구역과 끝 구역을 쉼표로 나누어 오름차순으로 입력하세요.")?;
                let initial = self.preview.borrow().page_setup_for_section_range(version, active, &sections)
                    .map_err(|_| "현재 문서에 있는 구역 범위를 지정하세요.".to_owned())?;
                let title = format!("AI {}–{} 구역 용지 설정", sections.start + 1, sections.end);
                let Some(setup) = crate::page_setup_dialog::edit_page_setup_with_title(hwnd, initial, &title)
                    .map_err(|error| error.to_string())? else { return Ok(None) };
                SectionLayoutChange::PaperRange(sections, setup)
            }
            SectionLayoutKind::MasterPosition => {
                let (_, current) = self.preview.borrow().current_master_position()
                    .map_err(|_| "현재 구역에 편집 가능한 한 줄 바탕쪽 문구를 먼저 만드세요.".to_owned())?;
                let Some(value) = crate::story_dialog::edit_single_line(
                    hwnd, &format!("AI {section}구역 바탕쪽 위치"),
                    "가로 위치 (HWPUNIT 정수) · 바탕쪽 문구와 위치는 로컬에 유지됩니다.",
                    &current.0.to_string(),
                ).map_err(|error| error.to_string())? else { return Ok(None) };
                let position = value.trim().parse::<u32>()
                    .map_err(|_| "가로 위치를 0 이상의 정수로 입력하세요.".to_owned())?;
                SectionLayoutChange::MasterPosition(jueony_editor_native::PageLength(position))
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
