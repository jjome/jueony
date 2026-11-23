use std::ops::Range;
use std::path::{Path, PathBuf};

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentPage, DocumentVersion, FileError, Jueony, Paragraph,
    ReplaceText, SaveReceipt, TextRange, open,
};

use crate::file_dialog::document_format;
use crate::page::Sheet;

const FIRST_PARAGRAPH: Paragraph = Paragraph { section: 0, index: 0 };

pub struct Preview {
    editor: Jueony,
    version: DocumentVersion,
    saved_version: DocumentVersion,
    file: Option<PathBuf>,
    page: Option<DocumentPage>,
    notice: Option<&'static str>,
    pending_high_surrogate: Option<u16>,
}

impl Preview {
    pub fn new() -> Result<Self, DocumentError> {
        let mut editor = open();
        let version = editor.create_document()?;
        let page = first_page(&editor, version)?;
        Ok(Self {
            editor,
            version,
            saved_version: version,
            file: None,
            page: Some(page),
            notice: None,
            pending_high_surrogate: None,
        })
    }

    pub fn page(&self) -> Option<&DocumentPage> {
        self.page.as_ref()
    }

    pub fn sheet(&self) -> Sheet {
        self.page.as_ref().map_or(Sheet::A4, |page| Sheet {
            width: page.size.width as f32,
            height: page.size.height as f32,
        })
    }

    pub fn notice(&self) -> Option<&'static str> {
        self.notice
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.version != self.saved_version
    }

    pub fn file_path(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    pub fn preferred_format(&self) -> DocumentFormat {
        self.file_path().and_then(document_format).unwrap_or(DocumentFormat::Hwpx)
    }

    /// The UI asks about unsaved changes before attempting to replace the current view.
    pub fn open_file(&mut self, path: PathBuf) -> Result<(), FileError> {
        let version = self.editor.open_file(path.clone())?;
        let next_page = first_page(&self.editor, version);
        let replace = next_page.and_then(|page| self.editor.close_document(self.version).map(|()| page));
        let page = match replace {
            Ok(page) => page,
            Err(error) => {
                // A candidate that cannot replace the view must not keep an open binding.
                let _ = self.editor.close_document(version);
                return Err(FileError::Document(error));
            }
        };
        self.version = version;
        self.saved_version = version;
        self.file = Some(path);
        self.page = Some(page);
        self.notice = Some("문서를 열었습니다.");
        self.cancel_pending_input();
        Ok(())
    }

    pub fn save_file(&mut self) -> Result<(), FileError> {
        let receipt = self.editor.save_document(self.version)?;
        self.mark_saved(receipt);
        Ok(())
    }

    pub fn save_new_file(&mut self, path: PathBuf) -> Result<(), FileError> {
        let receipt = self.editor.save_new_file(self.version, path)?;
        self.mark_saved(receipt);
        Ok(())
    }

    fn mark_saved(&mut self, receipt: SaveReceipt) {
        self.saved_version = receipt.version;
        self.file = Some(receipt.path);
        self.notice = Some("문서를 저장했습니다.");
    }

    pub fn cancel_pending_input(&mut self) {
        self.pending_high_surrogate = None;
    }

    pub fn committed_unit(&mut self, unit: u16) -> bool {
        if unit == 8 {
            if self.pending_high_surrogate.take().is_some() {
                return false;
            }
            return self.backspace();
        }
        let Some(character) = self.decode_unit(unit).filter(|character| !character.is_control()) else {
            return false;
        };
        match self.editor.paragraph(self.version, FIRST_PARAGRAPH) {
            Ok(text) => {
                let end = text.len();
                self.replace(end..end, character.encode_utf8(&mut [0; 4]));
            }
            Err(_) => self.notice = Some("입력 위치를 읽을 수 없습니다."),
        }
        true
    }

    fn decode_unit(&mut self, unit: u16) -> Option<char> {
        if (0xd800..=0xdbff).contains(&unit) {
            self.pending_high_surrogate = Some(unit);
            return None;
        }
        let previous = self.pending_high_surrogate.take();
        if (0xdc00..=0xdfff).contains(&unit) {
            let first = previous?;
            char::decode_utf16([first, unit]).next()?.ok()
        } else {
            char::from_u32(u32::from(unit))
        }
    }

    fn backspace(&mut self) -> bool {
        match self.editor.paragraph(self.version, FIRST_PARAGRAPH) {
            Ok(text) => {
                let Some((last, _)) = text.char_indices().next_back() else {
                    return false;
                };
                let end = text.len();
                self.replace(last..end, "");
            }
            Err(_) => self.notice = Some("입력 위치를 읽을 수 없습니다."),
        }
        true
    }

    fn replace(&mut self, bytes: Range<usize>, replacement: &str) {
        let request = ReplaceText {
            version: self.version,
            range: TextRange { paragraph: FIRST_PARAGRAPH, bytes },
            replacement,
        };
        match self.editor.replace_text(request) {
            Ok(version) => {
                self.version = version;
                self.page = first_page(&self.editor, version).ok();
                self.notice = self.page.is_none().then_some("쪽 표시를 갱신하지 못했습니다.");
            }
            Err(_) => self.notice = Some("입력 변경을 적용할 수 없습니다."),
        }
    }
}

fn first_page(editor: &Jueony, version: DocumentVersion) -> Result<DocumentPage, DocumentError> {
    let page = editor.page_layout(version, 0..1)?.pages.into_iter().next()
        .ok_or(DocumentError::EngineFailure)?;
    let width = page.size.width as f32;
    let height = page.size.height as f32;
    if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
        Ok(page)
    } else {
        Err(DocumentError::EngineFailure)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commits_hangul_and_a_surrogate_pair_and_erases_a_complete_scalar() {
        let mut preview = Preview::new().unwrap();
        for unit in "한📝글".encode_utf16() {
            preview.committed_unit(unit);
        }
        assert_eq!(preview.editor.paragraph(preview.version, FIRST_PARAGRAPH).unwrap(), "한📝글");
        assert!(preview.notice().is_none());
        let visible: String = preview.page().unwrap().text.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(visible, "한📝글");
        assert!(preview.committed_unit(8));
        assert!(preview.committed_unit(8));
        assert_eq!(preview.editor.paragraph(preview.version, FIRST_PARAGRAPH).unwrap(), "한");
        assert!(!preview.committed_unit(0xd800));
        preview.cancel_pending_input();
        assert!(!preview.committed_unit(0xdc00));
        assert_eq!(preview.editor.paragraph(preview.version, FIRST_PARAGRAPH).unwrap(), "한");
    }

    #[test]
    fn a_failed_open_leaves_the_active_edit_and_binding() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("현재.hwp");
        let broken = directory.path().join("손상.hwpx");
        std::fs::write(&broken, b"invalid file").unwrap();
        let mut preview = Preview::new().unwrap();
        preview.save_new_file(original.clone()).unwrap();
        preview.committed_unit('한' as u16);
        let version = preview.version;
        assert!(preview.open_file(broken).is_err());
        assert_eq!(preview.version, version);
        assert_eq!(preview.file_path(), Some(original.as_path()));
        assert_eq!(preview.editor.paragraph(version, FIRST_PARAGRAPH).unwrap(), "한");
        assert!(preview.has_unsaved_changes());
    }

    #[test]
    fn failed_save_as_preserves_the_dirty_file_binding_and_existing_target() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("현재.hwpx");
        let occupied = directory.path().join("기존.hwp");
        std::fs::write(&occupied, b"unexpected target").unwrap();
        let mut preview = Preview::new().unwrap();
        preview.save_new_file(original.clone()).unwrap();
        preview.committed_unit('한' as u16);
        assert_eq!(preview.save_new_file(occupied.clone()), Err(FileError::TargetExists));
        assert_eq!(preview.file_path(), Some(original.as_path()));
        assert!(preview.has_unsaved_changes());
        assert_eq!(std::fs::read(occupied).unwrap(), b"unexpected target");
        preview.save_file().unwrap();
        assert!(!preview.has_unsaved_changes());
        let mut reopened = Preview::new().unwrap();
        reopened.open_file(original).unwrap();
        assert_eq!(reopened.editor.paragraph(reopened.version, FIRST_PARAGRAPH).unwrap(), "한");
    }
}
