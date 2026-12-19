//! XML 문서, 점자로 바꾸기 and DAISY로 저장하기 on the open document.

use super::*;

use jueony_editor_native::document_reading::{ReadingContent, ReadingStyle, XmlFieldPlace, XmlFieldSpec, XmlFormEdit, XmlFormField};

use crate::xml_form::XmlForm;

impl Preview {
    /// The XML form the document carries.
    pub(crate) fn xml_form(&self) -> Option<XmlForm> {
        self.editor.xml_form_streams(self.version).ok().flatten().and_then(|streams| XmlForm::from_streams(&streams))
    }

    /// Whether the document carries an XML form, without reading it.
    pub(crate) fn has_xml_form(&self) -> bool {
        self.editor.xml_form_streams(self.version).is_ok_and(|streams| streams.is_some())
    }

    pub(crate) fn xml_form_fields(&self) -> Vec<XmlFormField> {
        self.editor.xml_form_fields(self.version).unwrap_or_default()
    }

    /// Applies form edits as one undo step; true when the document changed. The caret stays where
    /// it was if that place is still there.
    pub(crate) fn edit_xml_form(&mut self, edits: &[XmlFormEdit]) -> Result<bool, DocumentError> {
        let version = self.editor.edit_xml_form(self.version, edits)?;
        if version == self.version {
            return Ok(false);
        }
        self.cancel_pending_input();
        self.adopt_reading_edit(version);
        Ok(true)
    }

    fn adopt_reading_edit(&mut self, version: DocumentVersion) {
        if let Some(cell) = self.cell_focus {
            let there = self.editor.cell_paragraph(version, cell.caret.paragraph).is_ok_and(|text| text.is_char_boundary(cell.caret.byte));
            if there {
                return self.publish_cell_caret(version, cell.caret);
            }
        }
        let there = self.editor.paragraph(version, self.caret.paragraph).is_ok_and(|text| text.is_char_boundary(self.caret.byte));
        let caret = if there { self.caret } else { TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 } };
        self.apply_edit(Ok(EditReceipt { version, caret }));
    }

    /// The edit that puts `field` at the caret, if a field can go there.
    pub(crate) fn xml_field_at_caret(&self, field: XmlFieldSpec) -> Option<XmlFormEdit> {
        if !self.can_insert_mail_merge_field() {
            return None;
        }
        Some(match self.cell_focus {
            Some(cell) => XmlFormEdit::InsertInCell { at: CellTextPosition { byte: self.active_byte(), ..cell.caret }, field },
            None => XmlFormEdit::InsertInBody { at: self.caret, field },
        })
    }

    /// The body paragraph the caret is in, or the one that holds its table.
    pub(crate) fn caret_body_paragraph(&self) -> Paragraph {
        self.cell_focus.map_or(self.caret.paragraph, |cell| cell.caret.paragraph.table.anchor)
    }

    /// The 누름틀 the caret is in or beside; in a table row without one, the row's first.
    pub(crate) fn xml_field_under_caret(&self) -> Option<XmlFormField> {
        let fields = self.xml_form_fields();
        let byte = self.active_byte();
        let cell = self.cell_focus.map(|cell| cell.caret.paragraph);
        let here = |field: &XmlFormField| match (field.place, cell) {
            (XmlFieldPlace::Body(at), None) => (at.paragraph == self.caret.paragraph).then_some(at.byte),
            (XmlFieldPlace::Cell(at), Some(cell)) => (at.paragraph == cell).then_some(at.byte),
            _ => None,
        };
        let inside = fields.iter().find(|field| here(field).is_some_and(|start| (start..=start + field.value.len()).contains(&byte)));
        let found = inside.or_else(|| fields.iter().find(|field| here(field).is_some())).or_else(|| {
            let cell = cell?;
            fields.iter().find(|field| matches!(field.place, XmlFieldPlace::Cell(at) if at.paragraph.table == cell.table && at.paragraph.row == cell.row))
        });
        found.cloned()
    }

    /// Puts the caret in the field `key`.
    pub(crate) fn go_to_xml_field(&mut self, key: u32) -> bool {
        let Some(field) = self.xml_form_fields().into_iter().find(|field| field.key == key) else { return false };
        let target = match field.place {
            XmlFieldPlace::Body(at) => jueony_editor_native::StoryPosition { paragraph: DocumentSourceLocation::Body(at.paragraph), byte: at.byte },
            XmlFieldPlace::Cell(at) => jueony_editor_native::StoryPosition { paragraph: DocumentSourceLocation::Cell(at.paragraph), byte: at.byte },
            XmlFieldPlace::Inside(paragraph) => jueony_editor_native::StoryPosition { paragraph: DocumentSourceLocation::Body(paragraph), byte: 0 },
        };
        let Some(rect) = self.move_caret_to_story(target) else { return false };
        if let Ok(page) = document_page(&self.editor, self.version, rect.page_index) {
            self.page = Some(page);
        }
        true
    }

    pub(crate) fn reading_content(&self) -> Result<ReadingContent, DocumentError> {
        self.editor.reading_content(self.version)
    }

    /// The selected text with a line break between paragraphs; `None` without a selection.
    pub(crate) fn selected_plain_text(&self) -> Option<String> {
        if let Some(text) = self.cell_span_text() {
            return Some(text);
        }
        if self.has_body_span() {
            if self.has_read_only_body_span() {
                return self.current_read_only_body_span().map(|span| span.text.to_string());
            }
            let span = self.selection.span(self.caret).ok().flatten()?;
            return self.editor.body_span_plain_text(self.version, span.start, span.end).ok();
        }
        let snapshot = self.tsf_text_snapshot().ok()?;
        let range = text_span(snapshot.caret, snapshot.anchor, snapshot.text).ok().flatten()?;
        snapshot.text.get(range).filter(|text| !text.is_empty()).map(str::to_owned)
    }

    /// Where every page begins in the body, with its printed number.
    pub(crate) fn reading_pages(&self) -> Vec<crate::daisy::PageStart> {
        let numbers = self.editor.printed_page_numbers(self.version).unwrap_or_default();
        let shown = |page: u32| numbers.get(page as usize).copied().unwrap_or(page + 1);
        let mut starts = Vec::new();
        let mut last = None;
        for section in 0.. {
            let mut index = 0;
            loop {
                let paragraph = Paragraph { section, index };
                let Ok(text) = self.editor.paragraph(self.version, paragraph) else { break };
                let page_at = |byte: usize| self.editor.caret_rect(self.version, TextPosition { paragraph, byte }).ok().map(|rect| rect.page_index);
                if let (Some(first), Some(end)) = (page_at(0), page_at(text.len())) {
                    if last.is_none_or(|last| first > last) {
                        starts.push((paragraph, 0, shown(first)));
                    }
                    let places: Vec<usize> = text.char_indices().map(|(byte, _)| byte).chain([text.len()]).collect();
                    for page in first + 1..=end {
                        let at = places.partition_point(|byte| page_at(*byte).is_none_or(|found| found < page));
                        starts.push((paragraph, at, shown(page)));
                    }
                    last = last.max(Some(end));
                }
                index += 1;
            }
            if index == 0 {
                break;
            }
        }
        starts
    }

    /// DAISY 스타일 가져오기: returns how many styles were added.
    pub(crate) fn add_reading_styles(&mut self, styles: &[ReadingStyle]) -> Result<usize, DocumentError> {
        let (version, added) = self.editor.add_reading_styles(self.version, styles)?;
        if version != self.version {
            self.cancel_pending_input();
            self.adopt_reading_edit(version);
        }
        Ok(added)
    }
}
