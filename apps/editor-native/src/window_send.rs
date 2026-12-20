//! 파일 › 보내기: 편지로 보내기, 웹 브라우저로 보내기 and 웹 서버로 올리기.
use super::window_office_formats::{Made, NOT_MADE, convert_apart, losses_notice};
use super::*;
use crate::send_documents::{self as send, SendFormat};
use jueony_editor_native::DocumentFormat;
use jueony_editor_native::office_formats::{self, WebPage};

const NO_FOLDER: &str = "임시 폴더에 사본을 저장하지 못했습니다. 디스크의 빈 자리를 확인하세요.";
const NOT_WRITTEN: &str = "웹 문서를 저장하지 못했습니다. 폴더의 쓰기 권한과 디스크의 빈 자리를 확인하세요.";

/// The folder of a page's pictures, beside the page.
fn pictures_folder(name: &str) -> String {
    format!("{name}_files")
}

/// Writes the pictures and then the page that names them, so a reader never gets a page whose
/// pictures are still missing.
fn write_web_page(folder: &Path, name: &str, page: &WebPage) -> Made<PathBuf> {
    if !page.pictures.is_empty() {
        let pictures = folder.join(pictures_folder(name));
        std::fs::create_dir_all(&pictures).map_err(|_| NOT_WRITTEN)?;
        for (file, bytes) in &page.pictures {
            std::fs::write(pictures.join(file), bytes).map_err(|_| NOT_WRITTEN)?;
        }
    }
    let path = folder.join(format!("{name}.html"));
    std::fs::write(&path, &page.html).map_err(|_| NOT_WRITTEN)?;
    Ok(path)
}

impl WindowState {
    /// The name the document's copies go by.
    fn sent_name(&self) -> String {
        let preview = self.preview.borrow();
        preview.file_path().and_then(Path::file_stem).and_then(|stem| send::typed_name(&stem.to_string_lossy(), "html"))
            .unwrap_or_else(|| "빈 문서".to_owned())
    }

    /// 편지로 보내기: a copy of the document attached to a new letter in the user's mail program.
    pub(super) fn send_as_letter(&self, hwnd: HWND) {
        if self.preview.borrow().protection().distribution.is_some() {
            return self.set_notice(hwnd, "배포용 문서는 다른 파일로 저장할 수 없습니다. 원래 파일을 편지에 직접 첨부하세요.");
        }
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        // A test run opens no window and no mail program.
        if !cfg!(test) {
            self.send_as_letter_now(hwnd);
        }
        self.end_file_prompt(hwnd);
    }

    fn send_as_letter_now(&self, hwnd: HWND) {
        let name = self.sent_name();
        let native = self.preview.borrow().file_path().and_then(file_dialog::document_format);
        let current = if native == Some(DocumentFormat::Hwp) { SendFormat::Hwp } else { SendFormat::Hwpx };
        let Some(choice) = send::choose_letter(hwnd, &name, current) else { return };
        let copy = match self.letter_copy(hwnd, choice.format) {
            Ok(copy) => copy,
            Err(Some(message)) => return show_file_error(hwnd, message),
            Err(None) => return,
        };
        let kept = send::temporary_folder().and_then(|folder| {
            let path = folder.path().join(format!("{}.{}", choice.name, choice.format.extension()));
            std::fs::write(&path, &copy)?;
            // The mail program reads it later: a later start of Jueony removes it.
            let _ = folder.keep();
            Ok(path)
        });
        let Ok(path) = kept else { return show_file_error(hwnd, NO_FOLDER) };
        if !crate::mail_merge_mail::mail_available() {
            return send::offer_copy(hwnd, send::NO_MAIL_PROGRAM, &path);
        }
        if send::open_letter(hwnd, choice.name, path.clone()).is_err() {
            return send::offer_copy(hwnd, "새 편지를 열지 못했습니다.", &path);
        }
        let locked = choice.format != SendFormat::Pdf && self.preview.borrow().protection().open_password;
        self.set_notice(hwnd, format!(
            "메일 프로그램에서 새 편지를 엽니다. 받는 사람을 적고 직접 보내세요.{}",
            if locked { " 첨부한 사본에도 문서 암호가 걸려 있습니다." } else { "" },
        ));
    }

    /// The document as the attached file; Err(None) when the user stopped it.
    fn letter_copy(&self, hwnd: HWND, format: SendFormat) -> std::result::Result<Vec<u8>, Option<&'static str>> {
        const NO_COPY: &str = "문서를 이 형식으로 만들 수 없습니다. 다른 파일 형식을 고르세요.";
        let native = match format {
            SendFormat::Hwp => DocumentFormat::Hwp,
            SendFormat::Hwpx => DocumentFormat::Hwpx,
            SendFormat::Pdf => {
                // A PDF does not carry the document's password.
                if !self.plain_copy_allowed(hwnd) {
                    return Err(None);
                }
                self.refresh_cross_references(hwnd);
                let count = self.preview.borrow().page_count().map_err(|_| Some(NO_COPY))?;
                let pages: Vec<u32> = (0..count).collect();
                let job = self.preview.borrow().pdf_pages_job(&pages).map_err(|_| Some(NO_COPY))?;
                return convert_apart(self, hwnd, "PDF로 만드는 중입니다.", move || job().map_err(|_| NO_COPY));
            }
        };
        self.preview.borrow().protected_copy(native).map_err(|_| Some(NO_COPY))
    }

    /// The document as a web page named `name`; a failure is told here.
    fn web_page(&self, hwnd: HWND, name: &str) -> Option<WebPage> {
        self.refresh_cross_references(hwnd);
        let source = self.preview.borrow().conversion_work();
        let Some((job, title)) = source else {
            show_file_error(hwnd, NOT_MADE);
            return None;
        };
        let folder = pictures_folder(name);
        let made = convert_apart(self, hwnd, "웹 문서로 바꾸는 중입니다.", move || {
            office_formats::web_page(&job().ok_or(NOT_MADE)?, &title, &folder)
        });
        match made {
            Ok(page) => Some(page),
            Err(message) => {
                if let Some(message) = message {
                    show_file_error(hwnd, message);
                }
                None
            }
        }
    }

    /// 웹 브라우저로 보내기: the document as a web page in a temporary folder, shown in the browser.
    pub(super) fn send_to_browser(&self, hwnd: HWND) {
        if !self.plain_copy_allowed(hwnd) || !self.begin_file_prompt(hwnd) {
            return;
        }
        let name = self.sent_name();
        if let Some(page) = self.web_page(hwnd, &name) {
            let written = send::temporary_folder().map_err(|_| NO_FOLDER).and_then(|folder| {
                let path = write_web_page(folder.path(), &name, &page)?;
                // A test leaves nothing behind and opens no browser.
                if !cfg!(test) {
                    let _ = folder.keep();
                }
                Ok(path)
            });
            match written {
                Ok(path) if cfg!(test) || crate::video_insert::open_page(hwnd, &path) => {
                    self.set_notice(hwnd, format!("문서를 웹 브라우저에서 엽니다.{}", losses_notice(&page.losses)));
                }
                Ok(_) => show_file_error(hwnd, "웹 브라우저를 열 수 없습니다."),
                Err(message) => show_file_error(hwnd, message),
            }
        }
        self.end_file_prompt(hwnd);
    }

    /// 웹 서버로 올리기: the web page and its picture files in a folder the user picks.
    pub(super) fn send_to_web_folder(&self, hwnd: HWND) {
        if !self.plain_copy_allowed(hwnd) || !self.begin_file_prompt(hwnd) {
            return;
        }
        // A test run opens no window.
        let chosen = if cfg!(test) { None } else { send::choose_web_folder(hwnd, &self.sent_name()) };
        if let Some((folder, name)) = chosen
            && let Some(page) = self.web_page(hwnd, &name)
        {
            match write_web_page(&folder, &name, &page) {
                Ok(path) => self.set_notice(hwnd, format!(
                    "웹 문서를 저장했습니다: {} (그림 {}개).{}", path.display(), page.pictures.len(), losses_notice(&page.losses),
                )),
                Err(message) => show_file_error(hwnd, message),
            }
        }
        self.end_file_prompt(hwnd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_written_with_its_pictures_beside_it() {
        let folder = tempfile::tempdir().unwrap();
        let page = WebPage { html: b"<html>".to_vec(), pictures: vec![("image1.png".to_owned(), b"PNG".to_vec())], losses: Vec::new() };
        let path = write_web_page(folder.path(), "보고서", &page).unwrap();
        assert_eq!(path, folder.path().join("보고서.html"));
        assert_eq!(std::fs::read(&path).unwrap(), b"<html>");
        assert_eq!(std::fs::read(folder.path().join("보고서_files").join("image1.png")).unwrap(), b"PNG");
        // Again over the first one.
        let again = WebPage { html: b"2".to_vec(), pictures: Vec::new(), losses: Vec::new() };
        assert_eq!(write_web_page(folder.path(), "보고서", &again).unwrap(), path);
        assert_eq!(std::fs::read(&path).unwrap(), b"2");
    }
}
