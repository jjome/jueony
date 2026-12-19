//! 글자 방향: 가로쓰기 and 세로쓰기 (영문 눕힘, 영문 세움) of sections, table cells and text boxes.

use ::rhwp::document_core::DocumentCore;
use ::rhwp::model::control::Control;

use super::{EngineDocument, body_paragraph, caret_cell};
use crate::{
    BodyParagraph, CellPathStep, DocumentFormat, EditDocumentError, NestedCellAddress, SectionDirectionScope, TextDirection,
    TextPosition,
};

type NativePath = Vec<(usize, usize, usize)>;

impl TextDirection {
    fn code(self) -> u8 {
        match self {
            TextDirection::Horizontal => 0,
            TextDirection::RotatedLatin => 1,
            TextDirection::UprightLatin => 2,
        }
    }

    fn from_code(code: u8) -> Self {
        match code {
            0 => TextDirection::Horizontal,
            1 => TextDirection::RotatedLatin,
            _ => TextDirection::UprightLatin,
        }
    }
}

fn cell_path(core: &DocumentCore, address: &NestedCellAddress) -> Result<NativePath, EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    let mut host = body_paragraph(core, address.anchor).ok_or(missing)?;
    let mut path = Vec::with_capacity(address.path.len());
    for &CellPathStep { control, row, column, paragraph } in &address.path {
        let Some(Control::Table(table)) = host.controls.get(control) else { return Err(missing) };
        let (index, cell) = caret_cell(table, row, column)?;
        if table.common.locked || cell.cell_protect() {
            return Err(EditDocumentError::UnsupportedContent);
        }
        host = cell.paragraphs.get(paragraph).ok_or(missing)?;
        path.push((control, index, paragraph));
    }
    if path.is_empty() { Err(EditDocumentError::InvalidRange) } else { Ok(path) }
}

fn check_text_box(core: &DocumentCore, anchor: BodyParagraph, path: &[(usize, usize, usize)]) -> Result<(), EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    let (&(control, _, _), outer) = path.split_last().ok_or(missing)?;
    let mut host = body_paragraph(core, anchor).ok_or(missing)?;
    for &(control, cell, paragraph) in outer {
        let Some(Control::Table(table)) = host.controls.get(control) else { return Err(missing) };
        host = table.cells.get(cell).and_then(|cell| cell.paragraphs.get(paragraph)).ok_or(missing)?;
    }
    match host.controls.get(control) {
        Some(Control::Shape(shape)) if shape.drawing().is_some_and(|drawing| drawing.text_box.is_some()) => {
            if shape.common().locked { Err(EditDocumentError::UnsupportedContent) } else { Ok(()) }
        }
        Some(Control::Shape(_)) => Err(EditDocumentError::UnsupportedContent),
        _ => Err(missing),
    }
}

impl EngineDocument {
    pub(crate) fn section_text_direction(&self, section: usize) -> Option<(TextDirection, bool)> {
        self.core.section_text_direction(section).map(|(direction, headers)| (TextDirection::from_code(direction), headers))
    }

    /// Writes the sections `scope` names in `direction`; nothing changes when any of it fails.
    /// Returns whether anything changed and, when a new section was made, its start.
    pub(crate) fn set_sections_text_direction(
        &mut self, scope: SectionDirectionScope, direction: TextDirection, vertical_headers: bool,
    ) -> Result<(bool, Option<TextPosition>), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        // The HWP binary keeps no place for 머리말/꼬리말에 세로쓰기 적용 that is known.
        let vertical_headers = vertical_headers && direction != TextDirection::Horizontal;
        if vertical_headers && self.opened_format == Some(DocumentFormat::Hwp) {
            return Err(UnsupportedContent);
        }
        let count = self.core.document().sections.len();
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<(bool, Option<TextPosition>), EditDocumentError> {
            let (sections, caret) = match scope {
                SectionDirectionScope::Sections(first, last) if first <= last && last < count => (first..=last, None),
                SectionDirectionScope::Sections(..) => return Err(InvalidRange),
                SectionDirectionScope::Document => (0..=count.saturating_sub(1), None),
                SectionDirectionScope::NewSection(at) => {
                    if at.paragraph.paragraph == 0 && at.byte == 0 {
                        (at.paragraph.section..=at.paragraph.section, None)
                    } else {
                        self.insert_section_break(at)?;
                        let section = at.paragraph.section + 1;
                        (section..=section, Some(TextPosition { paragraph: BodyParagraph { section, paragraph: 0 }, byte: 0 }))
                    }
                }
                SectionDirectionScope::SelectedText(start, end) => {
                    let settings = self.section_settings(start.paragraph.section).map_err(|_| UnsupportedContent)?;
                    let at = self.set_selected_text_section_settings(start, end, settings)?;
                    (at.paragraph.section..=at.paragraph.section, Some(at))
                }
            };
            let mut changed = caret.is_some();
            for section in sections {
                if self.section_text_direction(section) == Some((direction, vertical_headers)) {
                    continue;
                }
                let before: Vec<String> = self.core.document().sections[section].paragraphs.iter()
                    .map(|paragraph| paragraph.text.clone()).collect();
                self.core.set_section_text_direction_native(section, direction.code(), vertical_headers).map_err(|_| EditFailed)?;
                let kept = self.core.document().sections[section].paragraphs.iter().map(|paragraph| &paragraph.text).eq(&before);
                if !kept || self.section_text_direction(section) != Some((direction, vertical_headers)) {
                    return Err(EditFailed);
                }
                changed = true;
            }
            Ok((changed, caret))
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }

    pub(crate) fn cell_text_direction(&self, address: &NestedCellAddress) -> Result<TextDirection, EditDocumentError> {
        let path = cell_path(&self.core, address)?;
        Ok(TextDirection::from_code(self.core.story_text_direction(address.anchor.section, address.anchor.paragraph, &path)))
    }

    /// 셀 글자 방향 for every cell named; `Ok(false)` when all were in `direction` already.
    pub(crate) fn set_cells_text_direction(
        &mut self, cells: &[NestedCellAddress], direction: TextDirection,
    ) -> Result<bool, EditDocumentError> {
        let mut targets: Vec<(BodyParagraph, NativePath)> = Vec::new();
        for address in cells {
            let mut path = cell_path(&self.core, address)?;
            if let Some(last) = path.last_mut() {
                last.2 = 0;
            }
            let target = (address.anchor, path);
            if !targets.contains(&target) {
                targets.push(target);
            }
        }
        if targets.is_empty() {
            return Err(EditDocumentError::InvalidRange);
        }
        targets.retain(|(anchor, path)| self.core.story_text_direction(anchor.section, anchor.paragraph, path) != direction.code());
        if targets.is_empty() {
            return Ok(false);
        }
        self.atomic_edit(|core| {
            for (anchor, path) in &targets {
                core.set_story_text_direction_native(anchor.section, anchor.paragraph, path, direction.code())
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            Ok(true)
        })
    }

    pub(crate) fn text_box_text_direction(
        &self, anchor: BodyParagraph, path: &[(usize, usize, usize)],
    ) -> Result<TextDirection, EditDocumentError> {
        check_text_box(&self.core, anchor, path)?;
        Ok(TextDirection::from_code(self.core.story_text_direction(anchor.section, anchor.paragraph, path)))
    }

    /// 글상자 글자 방향; `Ok(false)` when the box was in `direction` already.
    pub(crate) fn set_text_box_text_direction(
        &mut self, anchor: BodyParagraph, path: &[(usize, usize, usize)], direction: TextDirection,
    ) -> Result<bool, EditDocumentError> {
        if self.text_box_text_direction(anchor, path)? == direction {
            return Ok(false);
        }
        self.atomic_edit(|core| {
            core.set_story_text_direction_native(anchor.section, anchor.paragraph, path, direction.code())
                .map_err(|_| EditDocumentError::EditFailed)?;
            Ok(true)
        })
    }
}
