use std::ops::Range;

use jueony_editor_native::{
    DocumentError, DocumentPage, DocumentVersion, Jueony, Paragraph, ReplaceText, TextRange, open,
};

use crate::page::Sheet;

const FIRST_PARAGRAPH: Paragraph = Paragraph { section: 0, index: 0 };

pub struct Preview {
    editor: Jueony,
    version: DocumentVersion,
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
}
