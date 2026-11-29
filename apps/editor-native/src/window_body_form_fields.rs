use super::*;

use jueony_editor_native::business_form::BusinessFormTemplate;

impl WindowState {
    pub(super) fn fill_body_form_fields(&self, hwnd: HWND) {
        let result = (|| -> std::result::Result<Option<PathBuf>, Box<dyn std::error::Error>> {
            let context = || (
                self.manual_model_tab_epoch.get(), self.active_document_tab(), self.preview.borrow().document_version(),
            );
            let started = context();
            let check_context = || {
                if context() == started {
                    Ok(())
                } else {
                    Err("검토 중 문서 탭이 바뀌었습니다. 양식을 다시 선택하세요.")
                }
            };
            let Some(source) = file_dialog::open_document(hwnd).map_err(|error| error.to_string())? else { return Ok(None) };
            check_context()?;
            let form = BusinessFormTemplate::open(source.clone()).map_err(file_error_message)?.discover_body_fields()?;
            let Some(values) = crate::macro_dialog::read_body_form_values(hwnd, &form)? else { return Ok(None) };
            check_context()?;
            let format = form.format();
            let review = form.preview(&values)?;
            let (before, after) = review.text();
            if !crate::model_dialog::confirm_body_form_copy(hwnd, &source, before, after)? {
                return Ok(None);
            }
            check_context()?;
            let Some(target) = file_dialog::save_new_document(hwnd, format).map_err(|error| error.to_string())?
                else { return Ok(None) };
            check_context()?;
            let saved = review.approve().save_new_file(target).map_err(file_error_message)?;
            Ok(Some(saved.path))
        })();
        match result {
            Ok(Some(path)) => {
                if self.create_document_tab(hwnd, Some(path)) {
                    self.record_recent_document(hwnd);
                    self.set_notice(hwnd, "기관 양식 사본을 저장했습니다.");
                } else {
                    self.set_notice(hwnd, "기관 양식 사본을 저장했습니다. 새 탭에서 열지 못했습니다.");
                }
            }
            Ok(None) => {}
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }
}
