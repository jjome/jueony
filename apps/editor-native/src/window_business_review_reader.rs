use super::*;

use jueony_editor_native::business_review_bundle::VerifiedBusinessReviewBundle;

impl WindowState {
    pub(super) fn open_business_review_bundle(&self, hwnd: HWND) {
        let result = (|| -> std::result::Result<bool, String> {
            let context = || (
                self.manual_model_tab_epoch.get(),
                self.active_document_tab(),
                self.preview.borrow().document_version(),
            );
            let started = context();
            let check_context = || {
                if context() != started {
                    return Err("검토 중 문서 탭이 바뀌었습니다. 검토 묶음을 다시 선택하세요.".to_owned());
                }
                if !self.tsf.try_borrow().is_ok_and(|session| {
                    session.as_ref().is_none_or(|state| !state.lock_is_active() && state.document_change_ready())
                }) {
                    return Err("진행 중인 입력을 마친 뒤 검토 묶음을 여세요.".to_owned());
                }
                Ok(())
            };
            check_context()?;
            let Some(path) = file_dialog::open_business_review_bundle(hwnd).map_err(|error| error.to_string())?
                else { return Ok(false) };
            check_context()?;
            let verified = VerifiedBusinessReviewBundle::open(path).map_err(|error| error.to_string())?;
            if !crate::model_dialog::confirm_open_business_review_bundle(hwnd, &verified).map_err(|error| error.to_string())? {
                return Ok(false);
            }
            check_context()?;
            verified.open_body(|body, format| self.open_reviewed_document_copy(hwnd, body, format))
                .map_err(|error| error.to_string())
        })();
        match result {
            Ok(true) => self.set_notice(hwnd, "검증한 본문을 제목 없는 새 탭에 열었습니다."),
            Ok(false) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }
}
