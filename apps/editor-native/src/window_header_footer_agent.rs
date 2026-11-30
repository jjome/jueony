use super::*;

impl WindowState {
    pub(super) fn capture_header_footer_alignment_request(&self, hwnd: HWND) -> std::result::Result<Option<crate::model_job::OpenAiEditRequest>, String> {
        let tab = self.active_document_tab().map(|id| id.get());
        let (header, footer) = {
            let preview = self.preview.borrow();
            (preview.review_header_footer_alignment(HeaderFooterKind::Header),
                preview.review_header_footer_alignment(HeaderFooterKind::Footer))
        };
        let Some(target) = self.select_header_footer_review(hwnd, header, footer, w!("AI 가운데 정렬 대상"),
            "현재 구역에 가운데 정렬할 수 있는 기본 머리말·꼬리말이 없습니다.")? else { return Ok(None) };
        if self.active_document_tab().map(|id| id.get()) != tab || self.preview.borrow().check_header_footer_alignment_review(&target).is_err() {
            return Err("확인한 머리말·꼬리말 위치나 문서가 바뀌었습니다.".into());
        }
        Ok(Some(crate::model_job::OpenAiEditRequest::HeaderFooterAlignment(tab, target)))
    }

    pub(super) fn capture_header_footer_bold_request(&self, hwnd: HWND) -> std::result::Result<Option<crate::model_job::OpenAiEditRequest>, String> {
        let tab = self.active_document_tab().ok_or("현재 문서 탭이 없습니다.")?;
        let (header, footer) = {
            let preview = self.preview.borrow();
            (preview.review_header_footer_bold(tab, HeaderFooterKind::Header),
                preview.review_header_footer_bold(tab, HeaderFooterKind::Footer))
        };
        let Some(target) = self.select_header_footer_review(hwnd, header, footer, w!("AI 굵게 적용 대상"),
            "현재 구역에 굵게 바꿀 수 있는 한 줄 머리말·꼬리말이 없습니다.")? else { return Ok(None) };
        self.preview.borrow().check_header_footer_bold_review(self.active_document_tab(), &target)
            .map_err(|_| "확인한 머리말·꼬리말 위치나 문서가 바뀌었습니다.")?;
        Ok(Some(crate::model_job::OpenAiEditRequest::HeaderFooterBold(target)))
    }

    pub(super) fn capture_header_footer_text_request(&self, hwnd: HWND) -> std::result::Result<Option<crate::model_job::OpenAiEditRequest>, String> {
        let tab = self.active_document_tab().ok_or("현재 문서 탭이 없습니다.")?;
        let (header, footer) = {
            let preview = self.preview.borrow();
            (preview.capture_header_footer_text_target(HeaderFooterKind::Header),
                preview.capture_header_footer_text_target(HeaderFooterKind::Footer))
        };
        let Some(target) = self.select_header_footer_review(hwnd, header, footer, w!("AI 한 줄 치환 대상"),
            "현재 구역에 치환할 수 있는 한 줄 머리말·꼬리말이 없습니다.")? else { return Ok(None) };
        let input = crate::story_dialog::edit_single_line(hwnd, "AI 머리말·꼬리말 한 줄 치환",
            "새 한 줄을 입력하세요. 기존 문구와 새 문구는 앱에만 유지됩니다.", target.original_text())
            .map_err(|error| error.to_string())?;
        let Some(input) = input else { return Ok(None) };
        if self.active_document_tab() != Some(tab) {
            return Err("확인한 머리말·꼬리말 탭이 바뀌었습니다.".into());
        }
        let review = self.preview.borrow().prepare_header_footer_text_review(tab, target, input)
            .map_err(|_| "확인한 대상에 적용할 다른 한 줄 문구를 입력하세요.")?;
        Ok(Some(crate::model_job::OpenAiEditRequest::HeaderFooterText(review)))
    }

    pub(super) fn select_header_footer_review<T>(
        &self, hwnd: HWND, header: std::result::Result<T, DocumentError>, footer: std::result::Result<T, DocumentError>,
        title: windows::core::PCWSTR, unavailable: &str,
    ) -> std::result::Result<Option<T>, String> {
        match (header, footer) {
            (Ok(header), Ok(footer)) => Ok(match unsafe {
                MessageBoxW(Some(hwnd), w!("머리말은 ‘예’, 꼬리말은 ‘아니요’를 선택하세요."), title,
                    MB_YESNOCANCEL | MB_DEFBUTTON3)
            } {
                IDYES => Some(header),
                IDNO => Some(footer),
                _ => None,
            }),
            (Ok(target), Err(_)) | (Err(_), Ok(target)) => Ok(Some(target)),
            (Err(_), Err(_)) => Err(unavailable.into()),
        }
    }
}
