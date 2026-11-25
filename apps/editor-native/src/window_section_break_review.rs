use super::*;

impl WindowState {
    pub(super) fn capture_agent_section_break_request(&self, hwnd: HWND)
        -> std::result::Result<Option<crate::agent_review::SectionBreakTarget>, &'static str>
    {
        let tab = self.active_document_tab().map(|id| id.get());
        let target = self.preview.borrow().capture_agent_section_break(tab)
            .map_err(|_| "지원되는 한 단 본문 문단 안에 선택 없이 캐럿을 놓으세요.")?;
        let message = format!("{}\n\n이 캐럿을 구역 나누기 제안 대상으로 확인할까요?", target.text.before);
        let message: Vec<_> = message.encode_utf16().chain([0]).collect();
        use windows::Win32::UI::WindowsAndMessaging::IDYES;
        if unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("구역 나누기 대상 확인"),
                MB_YESNO | MB_DEFBUTTON2)
        } != IDYES {
            return Ok(None);
        }
        self.preview.borrow().check_agent_section_break(self.active_document_tab().map(|id| id.get()), &target)
            .map_err(|_| "확인한 구역이나 캐럿이 바뀌었습니다.")?;
        Ok(Some(target))
    }
}
