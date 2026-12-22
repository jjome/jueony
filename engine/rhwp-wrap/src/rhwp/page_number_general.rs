//! 쪽 번호 매기기 for the documents the reviewed path refuses: unsaved, long and multi-section ones.
//! The engine's own command places the number; the change is kept only when the pages stay as many
//! as before and the saved document reads the same number back.

use super::*;

/// OWPML NumberType1 codes 0..=16, as Hangul 2024 stores 쪽 번호 모양 (12-22).
const ANY_SHAPES: u8 = 17;

/// The first page number of the body: its section and a copy of its control.
fn first_number(document: &Document) -> Option<(usize, PageNumberPos)> {
    document.inner.core.document().sections.iter().enumerate().find_map(|(index, section)| {
        section.paragraphs.iter().flat_map(|paragraph| paragraph.controls.iter()).find_map(|control| match control {
            Control::PageNumberPos(value) => Some((index, value.clone())),
            _ => None,
        })
    })
}

impl Document {
    /// The body's page number as (position 1–10, 번호 모양 0–7, 줄표 넣기), in any document.
    pub fn any_page_number(&self) -> Result<Option<(u8, u8, bool)>, EditDocumentError> {
        let Some((_, value)) = first_number(self) else { return Ok(None) };
        if !(1..=10).contains(&value.position) || value.format >= ANY_SHAPES || !matches!(value.dash_char, '-' | '\0') {
            return Err(UNSUPPORTED);
        }
        Ok(Some((value.position, value.format, value.dash_char == '-')))
    }

    /// Puts a page number into `anchor`'s paragraph, or restyles the one the body already has.
    pub fn set_any_page_number(
        &mut self, anchor: BodyParagraph, position: u8, format: u8, dashes: bool,
    ) -> Result<bool, EditDocumentError> {
        if !(1..=10).contains(&position) || format >= ANY_SHAPES {
            return Err(EditDocumentError::InvalidRange);
        }
        let wanted = Ok(Some((position, format, dashes)));
        if self.any_page_number() == wanted {
            return Ok(false);
        }
        let pages = self.inner.core.page_count();
        let mut staged = new_document(NewDocument::default()).map_err(|_| UNSUPPORTED)?;
        staged.inner.core.set_document(self.inner.core.document().clone());
        let section = match first_number(self) {
            Some((section, _)) => section,
            None => {
                let props = serde_json::json!({"format": format, "position": position, "sideChar": "-"}).to_string();
                staged.inner.core.insert_page_number_position_native(anchor.section, anchor.paragraph, &props)
                    .map_err(|_| UNSUPPORTED)?;
                anchor.section
            }
        };
        {
            let core = &mut staged.inner.core;
            let part = core.document_mut().sections.get_mut(section).ok_or(UNSUPPORTED)?;
            let value = part.paragraphs.iter_mut().flat_map(|paragraph| paragraph.controls.iter_mut())
                .find_map(|control| if let Control::PageNumberPos(value) = control { Some(value) } else { None })
                .ok_or(UNSUPPORTED)?;
            value.position = position;
            value.format = format;
            value.dash_char = if dashes { '-' } else { '\0' };
            value.user_symbol = '\0';
            value.prefix_char = '\0';
            value.suffix_char = '\0';
            part.raw_stream = None;
            core.set_section_def_all_native("{}").map_err(|_| UNSUPPORTED)?;
        }
        if staged.any_page_number() != wanted || staged.inner.core.page_count() != pages {
            return Err(UNSUPPORTED);
        }
        let saved = staged.encode(self.inner.opened_format.unwrap_or(DocumentFormat::Hwpx)).map_err(|_| UNSUPPORTED)?;
        let reopened = open_document(&saved).map_err(|_| UNSUPPORTED)?;
        if reopened.any_page_number() != wanted || reopened.inner.core.page_count() != pages {
            return Err(UNSUPPORTED);
        }
        let model = staged.inner.core.document().clone();
        self.inner.atomic_edit(|core| {
            core.set_document(model);
            Ok(true)
        })
    }
    /// 쪽 번호 없음: takes the body's page number away. The text and the page count stay as they were.
    pub fn clear_any_page_number(&mut self) -> Result<bool, EditDocumentError> {
        let Some((section, _)) = first_number(self) else { return Ok(false) };
        let pages = self.inner.core.page_count();
        let texts = |document: &Document| -> Vec<String> {
            document.inner.core.document().sections.iter()
                .flat_map(|section| section.paragraphs.iter().map(|paragraph| paragraph.text.clone())).collect()
        };
        let before = texts(self);
        let mut staged = new_document(NewDocument::default()).map_err(|_| UNSUPPORTED)?;
        staged.inner.core.set_document(self.inner.core.document().clone());
        let (paragraph, control) = staged.inner.core.document().sections.get(section).and_then(|part| {
            part.paragraphs.iter().enumerate().find_map(|(index, paragraph)| {
                paragraph.controls.iter().position(|control| matches!(control, Control::PageNumberPos(_))).map(|at| (index, at))
            })
        }).ok_or(UNSUPPORTED)?;
        staged.inner.core.delete_control_native(section, paragraph, control).map_err(|_| UNSUPPORTED)?;
        staged.inner.core.set_section_def_all_native("{}").map_err(|_| UNSUPPORTED)?;
        if first_number(&staged).is_some() || staged.inner.core.page_count() != pages || texts(&staged) != before {
            return Err(UNSUPPORTED);
        }
        let saved = staged.encode(self.inner.opened_format.unwrap_or(DocumentFormat::Hwpx)).map_err(|_| UNSUPPORTED)?;
        let reopened = open_document(&saved).map_err(|_| UNSUPPORTED)?;
        if first_number(&reopened).is_some() || reopened.inner.core.page_count() != pages || texts(&reopened) != before {
            return Err(UNSUPPORTED);
        }
        let model = staged.inner.core.document().clone();
        self.inner.atomic_edit(|core| {
            core.set_document(model);
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_three_page_document_takes_and_restyles_a_page_number() {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.inner.core.insert_text_native(0, 0, 0, "하나둘셋").unwrap();
        document.inner.core.insert_page_break_native(0, 0, 2).unwrap();
        document.inner.core.insert_page_break_native(0, 0, 1).unwrap();
        assert_eq!(document.inner.core.page_count(), 3);
        assert_eq!(document.any_page_number(), Ok(None));
        let anchor = BodyParagraph { section: 0, paragraph: 0 };

        assert_eq!(document.set_any_page_number(anchor, 5, 0, true), Ok(true));
        assert_eq!(document.any_page_number(), Ok(Some((5, 0, true))));
        assert_eq!(document.set_any_page_number(anchor, 5, 0, true), Ok(false));
        assert_eq!(document.set_any_page_number(anchor, 8, 2, false), Ok(true));
        assert_eq!(document.inner.core.page_count(), 3);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.any_page_number(), Ok(Some((8, 2, false))), "{format:?}");
            assert_eq!(reopened.inner.core.page_count(), 3, "{format:?}");
        }
        assert_eq!(document.set_any_page_number(anchor, 11, 0, true), Err(EditDocumentError::InvalidRange));
        
        // 쪽 번호 없음 takes the number away and leaves the three pages of text alone.
        assert_eq!(document.clear_any_page_number(), Ok(true));
        assert_eq!(document.any_page_number(), Ok(None));
        assert_eq!(document.clear_any_page_number(), Ok(false));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.any_page_number(), Ok(None), "{format:?}");
            assert_eq!(reopened.inner.core.page_count(), 3, "{format:?}");
        }
        assert_eq!(document.set_any_page_number(anchor, 2, 0, true), Ok(true));
        // 가,나,다, 一,二,三, 갑,을,병 and 甲,乙,丙 are kept too, with Hangul 2024's codes (12-22).
        for shape in [8, 13, 15, 16] {
            assert_eq!(document.set_any_page_number(anchor, 2, shape, true), Ok(true));
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.any_page_number(), Ok(Some((2, shape, true))), "{format:?}");
            }
        }
        assert_eq!(document.set_any_page_number(anchor, 1, 17, true), Err(EditDocumentError::InvalidRange));
        // A document without a number takes one of the shapes after 1,2,3 straight away.
        let mut fresh = new_document(NewDocument::default()).unwrap();
        fresh.inner.core.insert_text_native(0, 0, 0, "하나").unwrap();
        assert_eq!(fresh.set_any_page_number(anchor, 5, 15, true), Ok(true));
        assert_eq!(fresh.any_page_number(), Ok(Some((5, 15, true))));
            }
}
