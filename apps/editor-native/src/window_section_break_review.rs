use super::*;
use jueony_editor_native::{PageBorderInclusion, SectionBreakSettings};
use windows::Win32::UI::WindowsAndMessaging::{IDNO, IDYES, MB_YESNOCANCEL};

impl WindowState {
    pub(super) fn capture_agent_section_break_request(&self, hwnd: HWND)
        -> std::result::Result<Option<crate::agent_review::SectionBreakTarget>, &'static str>
    {
        let tab = self.active_document_tab().map(|id| id.get());
        let target = self.preview.borrow().capture_agent_section_break(tab)
            .map_err(|_| "지원되는 한 단 본문 문단 안에 선택 없이 캐럿을 놓으세요.")?;
        let message = format!("{}\n\n이 캐럿을 구역 나누기 제안 대상으로 확인할까요?", target.text.before);
        let message: Vec<_> = message.encode_utf16().chain([0]).collect();
        if unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("구역 나누기 대상 확인"),
                MB_YESNO | MB_DEFBUTTON2)
        } != IDYES {
            return Ok(None);
        }
        let choice = unsafe {
            MessageBoxW(Some(hwnd), w!("새 구역의 용지·여백·쪽 테두리 포함을 직접 선택할까요?\n아니요를 선택하면 현재 설정을 상속합니다."),
                w!("새 구역 설정 방식"), MB_YESNOCANCEL | MB_DEFBUTTON2)
        };
        let settings = match choice {
            IDNO => SectionBreakSettings::default(),
            IDYES => {
                let Some(settings) = self.choose_agent_section_break_settings(hwnd, &target)? else {
                    return Ok(None);
                };
                settings
            }
            _ => return Ok(None),
        };
        self.preview.borrow().prepare_agent_section_break(
            self.active_document_tab().map(|id| id.get()), target, settings,
        ).map(Some).map_err(|_| "확인한 대상이 바뀌었거나 새 구역 설정을 안전하게 적용할 수 없습니다.")
    }

    fn choose_agent_section_break_settings(
        &self, hwnd: HWND, target: &crate::agent_review::SectionBreakTarget,
    ) -> std::result::Result<Option<SectionBreakSettings>, &'static str> {
        let current = {
            let preview = self.preview.borrow();
            preview.check_agent_section_break(self.active_document_tab().map(|id| id.get()), target)
                .map_err(|_| "확인한 구역이나 캐럿이 바뀌었습니다.")?;
            preview.current_page_setup().map_err(|_| "현재 구역의 용지를 읽을 수 없습니다.")?.2
        };
        let Some(paper) = crate::page_setup_dialog::edit_page_setup_with_title(hwnd, current, "새 구역 용지 설정")
            .map_err(|_| "새 구역 용지 설정 창을 열 수 없습니다.")?
        else { return Ok(None) };
        let Some(border) = crate::story_dialog::edit_single_line(
            hwnd, "새 구역 쪽 테두리 포함",
            "공통·홀수·짝수에 적용 (빈칸: 상속 / 0: 모두 제외 / 1: 머리말 / 2: 꼬리말 / 3: 모두 포함)", "",
        ).map_err(|_| "새 구역 쪽 테두리 설정 창을 열 수 없습니다.")?
        else { return Ok(None) };
        let border_inclusion = match border.trim() {
            "" => None,
            "0" => Some(PageBorderInclusion { header: false, footer: false }),
            "1" => Some(PageBorderInclusion { header: true, footer: false }),
            "2" => Some(PageBorderInclusion { header: false, footer: true }),
            "3" => Some(PageBorderInclusion { header: true, footer: true }),
            _ => return Err("새 구역 쪽 테두리 포함 값은 빈칸 또는 0에서 3까지입니다."),
        };
        Ok(Some(SectionBreakSettings { paper: Some(paper), border_inclusion }))
    }
}
