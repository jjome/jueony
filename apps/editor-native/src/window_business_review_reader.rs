use super::*;

use jueony_editor_native::business_review_bundle::{ReviewArchiveOutcome, VerifiedBusinessReviewBundle};

impl WindowState {
    pub(super) fn archive_business_review_bundle(&self, hwnd: HWND) {
        let result = (|| -> std::result::Result<Option<ReviewArchiveOutcome>, String> {
            let Some(path) = file_dialog::open_business_review_bundle(hwnd).map_err(|error| error.to_string())?
                else { return Ok(None) };
            let verified = VerifiedBusinessReviewBundle::open(path).map_err(|error| error.to_string())?;
            let Some(folder) = crate::folder_picker::pick_review_archive_folder(hwnd).map_err(|error| error.to_string())?
                else { return Ok(None) };
            let archive = verified.prepare_archive(&folder).map_err(|error| error.to_string())?;
            if !crate::model_dialog::confirm_archive_business_review_bundle(hwnd, &archive).map_err(|error| error.to_string())? {
                return Ok(None);
            }
            let outcome = archive.approve().store().map_err(|error| error.to_string())?;
            Ok(Some(outcome))
        })();
        match result {
            Ok(Some(ReviewArchiveOutcome::Created)) => self.set_notice(hwnd, "문서 검토 묶음을 보관했습니다."),
            Ok(Some(ReviewArchiveOutcome::Existing)) => self.set_notice(hwnd, "같은 내용의 검토 묶음이 이미 보관되어 있습니다."),
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    pub(super) fn open_business_review_bundle(&self, hwnd: HWND, attachment: bool) {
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
            let open = |bytes: &[u8], format| self.open_reviewed_document_copy(hwnd, bytes, format);
            if attachment {
                let available: Vec<_> = verified.attachment_documents().collect();
                if available.is_empty() {
                    return Err("검토 묶음에 열 수 있는 HWP·HWPX 붙임이 없습니다.".into());
                }
                let Some(selected) = crate::model_dialog::choose_review_bundle_attachment(hwnd, &verified, &available)
                    .map_err(|error| error.to_string())? else { return Ok(false) };
                check_context()?;
                verified.open_attachment(selected, open).map_err(|error| error.to_string())
            } else {
                if !crate::model_dialog::confirm_open_business_review_bundle(hwnd, &verified).map_err(|error| error.to_string())? {
                    return Ok(false);
                }
                check_context()?;
                verified.open_body(open).map_err(|error| error.to_string())
            }
        })();
        match result {
            Ok(true) if attachment => self.set_notice(hwnd, "검증한 붙임을 제목 없는 새 탭에 열었습니다."),
            Ok(true) => self.set_notice(hwnd, "검증한 본문을 제목 없는 새 탭에 열었습니다."),
            Ok(false) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }
}
