use super::*;

use jueony_editor_native::business_review_bundle::BusinessReviewDocument;

impl WindowState {
    pub(super) fn export_business_review_bundle(&self, hwnd: HWND) {
        let result = (|| -> std::result::Result<bool, String> {
            let tab_epoch = self.manual_model_tab_epoch.get();
            let current = || (self.active_document_tab(), self.preview.borrow().document_version());
            let reviewed = current();
            let check_current = || {
                if !self.tsf.try_borrow().is_ok_and(|session| {
                    session.as_ref().is_none_or(|state| !state.lock_is_active() && state.document_change_ready())
                }) {
                    return Err("진행 중인 입력을 마친 뒤 검토 묶음을 만드세요.".to_owned());
                }
                if self.manual_model_tab_epoch.get() != tab_epoch || current() != reviewed {
                    return Err("검토 중 본문 탭이 바뀌었습니다. 문서 검토 묶음을 다시 만드세요.".to_owned());
                }
                let preview = self.preview.borrow();
                if preview.has_unsaved_changes() || preview.file_path().is_none() {
                    return Err("검토 묶음에 담을 본문 문서를 먼저 저장하세요.".to_owned());
                }
                Ok(())
            };
            check_current()?;
            let source = self.preview.borrow().verified_view_source().map_err(file_error_message)?;
            let document = BusinessReviewDocument::capture(&source).map_err(|error| error.to_string())?;
            let choice = unsafe {
                MessageBoxW(Some(hwnd), w!("검토 묶음에 넣을 붙임 파일을 선택할까요? 한 번에 20개까지 선택할 수 있습니다."), w!("검토 묶음 붙임"),
                    MB_YESNOCANCEL | MB_ICONINFORMATION | MB_DEFBUTTON2)
            };
            let paths = match choice {
                IDYES => {
                    let Some(paths) = file_dialog::open_review_attachments(hwnd).map_err(|error| error.to_string())?
                        else { return Ok(false) };
                    paths
                }
                IDNO => Vec::new(),
                _ => return Ok(false),
            };
            let attachments = document.capture_attachments(paths).map_err(|error| error.to_string())?;
            let Some(memo) = crate::story_dialog::edit_single_line(hwnd, "검토 묶음 메모", "검토 메모 (선택)", "")
                .map_err(|error| error.to_string())? else { return Ok(false) };
            check_current()?;
            let review = document.review(attachments, &memo).map_err(|error| error.to_string())?;
            if !crate::model_dialog::confirm_business_review_bundle(hwnd, &review).map_err(|error| error.to_string())? {
                return Ok(false);
            }
            check_current()?;
            let Some(path) = file_dialog::save_new_review_bundle(hwnd).map_err(|error| error.to_string())?
                else { return Ok(false) };
            check_current()?;
            review.approve().save_new_zip(&path).map_err(|error| error.to_string())?;
            Ok(true)
        })();
        match result {
            Ok(true) => self.set_notice(hwnd, "문서 검토 묶음을 저장했습니다."),
            Ok(false) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }
}
