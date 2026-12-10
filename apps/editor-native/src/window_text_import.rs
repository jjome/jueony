use super::*;

impl WindowState {
    pub(super) fn import_docx_copy(&self, hwnd: HWND) {
        self.import_docx_copy_from(hwnd, None);
    }

    /// The reviewed DOCX copy, from `picked` when 문서 열기 already chose the file.
    pub(super) fn import_docx_copy_from(&self, hwnd: HWND, picked: Option<PathBuf>) {
        use jueony_editor_native::docx_copy::{self, DocxCopyError, Reviewed};
        let result = (|| -> std::result::Result<Option<PathBuf>, String> {
            let source = match picked {
                Some(source) => source,
                None => match file_dialog::open_docx_import(hwnd).map_err(|error| error.to_string())? {
                    Some(source) => source,
                    None => return Ok(None),
                },
            };
            let review = Reviewed::load(&source).map_err(docx_copy_message)?;
            let Some(target) = file_dialog::save_text_import(hwnd).map_err(|error| error.to_string())? else {
                return Ok(None);
            };
            let losses = review.detailed_losses().join("\n");
            let message = format!(
                "원본: {}\n새 HWPX 사본: {}\n본문 문단: {}\n원본 SHA-256: {}\n\n{}\n\n이 손실을 승인하고 새 사본을 저장하시겠습니까?",
                source.display(), target.display(), review.paragraph_count(), review.source_hash(), losses,
            );
            let approve = || confirm_text_import(hwnd, w!("Word 텍스트 사본 검토"), &message);
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            let approve = || match window_tabs_test::DOCX_APPROVAL.take() {
                Some(decide) => decide(&source, &target, &message),
                None => approve(),
            };
            if !approve() { return Ok(None); }
            docx_copy::save(&source, &target, review.source_hash()).map_err(docx_copy_message)?;
            Ok(Some(target))
        })();
        self.finish_text_import(hwnd, result);

        fn docx_copy_message(error: DocxCopyError) -> String {
            match error {
                DocxCopyError::InvalidSource => "일반 DOCX 파일을 선택하세요.".into(),
                DocxCopyError::InvalidDocumentTarget => "새 HWPX 파일 경로를 선택하세요.".into(),
                DocxCopyError::Import(message) => message.into(),
                DocxCopyError::SourceChanged => "검토 후 원본이 변경되었습니다. 다시 가져오기를 시작하세요.".into(),
                DocxCopyError::Edit(_) => "DOCX 본문을 HWPX 사본으로 옮기지 못했습니다.".into(),
                DocxCopyError::SaveCopy(error) => file_error_message(error).into(),
            }
        }
    }

    pub(super) fn import_pdf_copy(&self, hwnd: HWND) {
        use jueony_editor_native::pdf_copy::{self, PdfCopyError, Reviewed};
        let result = (|| -> std::result::Result<Option<PathBuf>, String> {
            let Some(source) = file_dialog::open_pdf_import(hwnd).map_err(|error| error.to_string())? else {
                return Ok(None);
            };
            let review = Reviewed::load(&source).map_err(pdf_message)?;
            let Some(target) = file_dialog::save_text_import(hwnd).map_err(|error| error.to_string())? else {
                return Ok(None);
            };
            let empty = if review.empty_pages().is_empty() {
                "없음".into()
            } else {
                review.empty_pages().iter().map(usize::to_string).collect::<Vec<_>>().join(", ")
            };
            let message = format!(
                "원본: {}\n새 HWPX 사본: {}\n원본 쪽 수: {}\n추출할 수 있는 텍스트가 없는 쪽: {}\n원본 SHA-256: {}\n추출 계획 SHA-256: {}\n\n텍스트만 Poppler의 추출 순서로 가져옵니다. 원본의 읽기 순서와 다를 수 있습니다.\n배치, 서식, 표, 단, 이미지, 링크, 양식 및 주석은 보존되지 않습니다.\nOCR은 수행하지 않습니다. 텍스트가 없는 쪽은 빈 쪽으로 표시됩니다.\n원본 쪽 시작에 쪽 나눔을 넣으며, 텍스트가 추가 쪽으로 이어질 수 있습니다.\n\n이 손실을 승인하고 새 사본을 저장하시겠습니까?",
                source.display(), target.display(), review.page_count(), empty, review.source_hash(), review.plan_hash(),
            );
            let approve = || confirm_text_import(hwnd, w!("PDF 텍스트 사본 검토"), &message);
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            let approve = || match window_pdf_copy_test::PDF_APPROVAL.take() {
                Some(decide) => decide(&source, &target, &message),
                None => approve(),
            };
            if !approve() { return Ok(None); }
            pdf_copy::save(&source, &target, review.plan_hash()).map_err(pdf_message)?;
            Ok(Some(target))
        })();
        self.finish_text_import(hwnd, result);

        fn pdf_message(error: PdfCopyError) -> String {
            match error {
                PdfCopyError::InvalidSource => "일반 PDF 파일을 선택하세요.".into(),
                PdfCopyError::InvalidDocumentTarget => "새 HWPX 파일 경로를 선택하세요.".into(),
                PdfCopyError::Import(pdf_copy::NO_EXTRACTABLE_TEXT) =>
                    "추출할 텍스트가 없습니다. 파일 메뉴에서 ‘스캔 PDF 한 쪽을 OCR로 가져오기…’를 선택하세요.".into(),
                PdfCopyError::Import(message) => message.into(),
                PdfCopyError::SourceChanged => "검토 후 원본 또는 추출 계획이 변경되었습니다. 다시 가져오기를 시작하세요.".into(),
                PdfCopyError::Edit(_) => "PDF 텍스트를 HWPX 사본으로 옮기지 못했습니다.".into(),
                PdfCopyError::SaveCopy(error) => file_error_message(error).into(),
            }
        }
    }

    pub(super) fn import_pdf_ocr_copy(&self, hwnd: HWND) {
        use crate::pdf_ocr_copy_dialog::{self, ImportError};
        let result = (|| -> std::result::Result<Option<PathBuf>, String> {
            let Some(source) = file_dialog::open_pdf_import(hwnd).map_err(|error| error.to_string())? else {
                return Ok(None);
            };
            let Some(selection) = crate::story_dialog::edit_single_line(
                hwnd, "PDF OCR 쪽과 언어", "쪽 번호와 설치된 OCR 언어를 입력하세요 (예: 1 ko).", "",
            ).map_err(|error| error.to_string())? else {
                return Ok(None);
            };
            let mut fields = selection.split_whitespace();
            let (Some(page), Some(language), None) = (fields.next(), fields.next(), fields.next()) else {
                return Err("쪽 번호와 설치된 OCR 언어 태그를 입력하세요.".into());
            };
            let Some(target) = file_dialog::save_text_import(hwnd).map_err(|error| error.to_string())? else {
                return Ok(None);
            };
            let saved = pdf_ocr_copy_dialog::import(hwnd, &source, &target, page, language)
                .map_err(|error| match error {
                    ImportError::Window(message) => message.into(),
                    ImportError::Worker(message) => format!("PDF OCR: {message}"),
                })?;
            Ok(saved.then_some(target))
        })();
        self.finish_text_import(hwnd, result);
    }

    pub(super) fn finish_text_import(&self, hwnd: HWND, result: std::result::Result<Option<PathBuf>, String>) {
        match result {
            Ok(Some(target)) => {
                if self.create_document_tab(hwnd, Some(target)) {
                    self.record_recent_document(hwnd);
                } else {
                    self.set_notice(hwnd, "HWPX 사본을 저장했지만 새 탭에서 열지 못했습니다.");
                }
            }
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }
}
