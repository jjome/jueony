//! 표/셀 속성's 테두리 tab on a chosen table: the table's own border, which shows around the cells
//! once the table has 셀 간격. One line kind, width and colour goes on all four sides.
use ::rhwp::model::control::Control;
use ::rhwp::model::style::{BorderLine, BorderLineType};
use ::rhwp::serializer::doc_info::serialize_border_fill;

use super::preservation::{copy_section_model, doc_info_can_rebuild, raw_section_can_rebuild};
use super::{EngineDocument, body_table};
use crate::{DocumentFormat, EditDocumentError, TableAddress};

/// Hangul's 종류 list for a border line, in its order.
pub(super) const KINDS: [BorderLineType; 18] = [
    BorderLineType::None, BorderLineType::Solid, BorderLineType::Dash, BorderLineType::Dot, BorderLineType::DashDot,
    BorderLineType::DashDotDot, BorderLineType::LongDash, BorderLineType::Circle, BorderLineType::Double,
    BorderLineType::ThinThickDouble, BorderLineType::ThickThinDouble, BorderLineType::ThinThickThinTriple,
    BorderLineType::Wave, BorderLineType::DoubleWave, BorderLineType::Thick3D, BorderLineType::Thick3DReverse,
    BorderLineType::Thin3D, BorderLineType::Thin3DReverse,
];

/// A table's own border: `kind` indexes Hangul's 종류 list (0 없음, 1 실선, 2 파선…), `width` its
/// 굵기 list (0 = 0.1 mm … 15 = 5 mm).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableBorder {
    pub kind: u8,
    pub width: u8,
    pub color: [u8; 3],
}

impl EngineDocument {
    /// The table's own border, read from its left side; sides that differ read as the left one.
    pub(crate) fn table_border(&self, address: TableAddress) -> Result<TableBorder, EditDocumentError> {
        let table = body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?;
        let Some(fill) = table.border_fill_id.checked_sub(1).and_then(|id| self.core.document().doc_info.border_fills.get(usize::from(id))) else {
            return Ok(TableBorder::default());
        };
        let line = fill.borders[0];
        let kind = KINDS.iter().position(|kind| *kind == line.line_type).ok_or(EditDocumentError::UnsupportedContent)?;
        let [r, g, b, _] = line.color.to_le_bytes();
        Ok(TableBorder { kind: kind as u8, width: line.width, color: [r, g, b] })
    }

    /// Gives a table's own border one line on all four sides; it survives HWP and HWPX saves.
    /// False when the table already had it.
    pub(crate) fn set_table_border(&mut self, address: TableAddress, wanted: TableBorder) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let kind = *KINDS.get(usize::from(wanted.kind)).ok_or(InvalidRange)?;
        if wanted.width > 15 {
            return Err(InvalidRange);
        }
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        let current = table.border_fill_id.checked_sub(1)
            .and_then(|id| self.core.document().doc_info.border_fills.get(usize::from(id))).cloned();
        if current.as_ref().is_some_and(|fill| fill.borders.iter().all(|line| self.line_reads(line) == Some(wanted))) {
            return Ok(false);
        }
        let document = self.core.document();
        let section = &document.sections[address.anchor.section];
        if !raw_section_can_rebuild(section, &copy_section_model(section)) || table.common.locked {
            return Err(UnsupportedContent);
        }
        let mut desired = current.unwrap_or_default();
        if desired.raw_data.as_ref().is_some_and(|raw| *raw != serialize_border_fill(&desired)) {
            return Err(UnsupportedContent);
        }
        desired.raw_data = None;
        let [r, g, b] = wanted.color;
        let line = BorderLine { line_type: kind, width: wanted.width, color: u32::from_le_bytes([r, g, b, 0]) };
        for side in &mut desired.borders {
            *side = line;
        }
        let mut staged = document.clone();
        let existing = staged.doc_info.border_fills.iter().position(|fill| {
            let mut fill = fill.clone();
            if fill.raw_data.as_ref().is_some_and(|raw| *raw != serialize_border_fill(&fill)) {
                return false;
            }
            fill.raw_data = None;
            fill == desired
        });
        let index = match existing {
            Some(index) => index,
            None => {
                if !doc_info_can_rebuild(document) {
                    return Err(UnsupportedContent);
                }
                staged.doc_info.border_fills.push(desired);
                staged.doc_info.raw_stream_dirty = true;
                staged.doc_info.border_fills.len() - 1
            }
        };
        let id = u16::try_from(index + 1).ok().filter(|&id| id < u16::MAX).ok_or(UnsupportedContent)?;
        let Some(Control::Table(table)) = staged.sections[address.anchor.section].paragraphs.get_mut(address.anchor.paragraph)
            .and_then(|paragraph| paragraph.controls.get_mut(address.control))
        else { return Err(InvalidRange) };
        table.border_fill_id = id;
        staged.sections[address.anchor.section].raw_stream = None;
        let texts: Vec<String> = section.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
        let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
            let same_text = candidate.core.document().sections.get(address.anchor.section)
                .is_some_and(|section| section.paragraphs.iter().map(|paragraph| &paragraph.text).eq(texts.iter()));
            (candidate.table_border(address)? == wanted && same_text).then_some(()).ok_or(EditFailed)
        };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        self.core.set_document(staged);
        let verified = check(self).and_then(|()| {
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            Ok(())
        });
        if verified.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        verified.map(|()| true)
    }

    fn line_reads(&self, line: &BorderLine) -> Option<TableBorder> {
        let kind = KINDS.iter().position(|kind| *kind == line.line_type)?;
        let [r, g, b, _] = line.color.to_le_bytes();
        Some(TableBorder { kind: kind as u8, width: line.width, color: [r, g, b] })
    }
}

#[cfg(test)]
mod tests {
    use super::TableBorder;
    use crate::{BodyParagraph, DocumentFormat, NewDocument, PageLength, TextPosition, new_document, open_document};

    #[test]
    fn a_tables_own_border_survives_both_formats() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(20000)).unwrap().table;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            let border = TableBorder { kind: 2, width: 3, color: [200, 30, 30] };
            assert_eq!(copy.inner.set_table_border(table, border), Ok(true), "{format:?}");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.inner.table_border(table), Ok(border), "{format:?}");
            assert_eq!(copy.inner.set_table_border(table, border), Ok(false));
        }
    }
}
