//! 표/셀 속성's 글자처럼 취급 and 본문과의 배치 on an existing body table, and Hangul's 글 앞으로
//! and 글 뒤로 (Shift+Home, Shift+End) on a chosen one.
use ::rhwp::model::{control::Control, raw_provenance::record_digest, shape::TextWrap};

use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::{EngineDocument, body_table};
use crate::{DocumentFormat, EditDocumentError, TableAddress};

/// 본문과의 배치 in Hangul's button order: 어울림, 자리 차지, 글 앞으로, 글 뒤로.
const WRAPS: [(TextWrap, &str); 4] = [
    (TextWrap::Square, "Square"),
    (TextWrap::TopAndBottom, "TopAndBottom"),
    (TextWrap::InFrontOfText, "InFrontOfText"),
    (TextWrap::BehindText, "BehindText"),
];

/// A body table's placement: whether it is 글자처럼 취급, and its 본문과의 배치 as an index into
/// Hangul's four buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TablePlacementState {
    pub treat_as_char: bool,
    pub wrap: u8,
}

fn wrap_index(wrap: TextWrap) -> Option<u8> {
    WRAPS.iter().position(|(known, _)| *known == wrap).and_then(|index| u8::try_from(index).ok())
}

impl EngineDocument {
    pub(crate) fn table_placement(&self, address: TableAddress) -> Result<TablePlacementState, EditDocumentError> {
        let table = body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?;
        let wrap = wrap_index(table.common.text_wrap).ok_or(EditDocumentError::UnsupportedContent)?;
        Ok(TablePlacementState { treat_as_char: table.common.treat_as_char, wrap })
    }

    /// Makes a table 글자처럼 취급, or floats it with `wrap`. The rest of its position stays; the
    /// table round-trips through HWP and HWPX with the new placement. False when nothing changed.
    pub(crate) fn set_table_placement(&mut self, address: TableAddress, wanted: TablePlacementState) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let current = self.table_placement(address)?;
        let (_, name) = *WRAPS.get(usize::from(wanted.wrap)).ok_or(InvalidRange)?;
        if current == wanted || (current.treat_as_char && wanted.treat_as_char) {
            return Ok(false);
        }
        let section_index = address.anchor.section;
        let document = self.core.document();
        let section = &document.sections[section_index];
        if !raw_section_can_rebuild(section, &copy_section_model(section)) {
            return Err(UnsupportedContent);
        }
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        if table.common.locked || table.raw_ctrl_data.get(..4).is_some_and(|flags| flags != table.attr.to_le_bytes()) {
            return Err(UnsupportedContent);
        }
        let texts: Vec<String> = section.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
        let resources = document_resource_state(document);
        let neighbors = other_section_state(document, section_index);
        let request = if wanted.treat_as_char {
            r#"{"treatAsChar":true}"#.to_owned()
        } else {
            format!(r#"{{"treatAsChar":false,"textWrap":"{name}"}}"#)
        };
        let check = move |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
            let placed = candidate.table_placement(address)?;
            let model = candidate.core.document();
            let same_text = model.sections.get(section_index)
                .is_some_and(|section| section.paragraphs.iter().map(|paragraph| &paragraph.text).eq(texts.iter()));
            let right = if wanted.treat_as_char { placed.treat_as_char } else { placed == wanted };
            (right && same_text).then_some(()).ok_or(EditFailed)
        };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let edited = self.atomic_edit(|core| {
            // A table split over pages stores its first part's height (표 만들기, 줄 추가); one
            // treated as a character is never split, and Hangul 2024 stores all its rows' height
            // (12-17: a 20-row table after 30 lines made 글자처럼 취급 → 25640, not 16666).
            if wanted.treat_as_char {
                restore_whole_height(core, address)?;
            }
            core.set_table_properties_native(section_index, address.anchor.paragraph, address.control, &request)
                .map_err(|_| EditFailed)?;
            // The HWP writer reuses the table header's stored bytes; their first four are the flags.
            let Some(Control::Table(live)) = core.document_mut().sections.get_mut(section_index)
                .and_then(|section| section.paragraphs.get_mut(address.anchor.paragraph))
                .and_then(|paragraph| paragraph.controls.get_mut(address.control))
            else { return Err(EditFailed) };
            live.common.attr = live.attr;
            if let Some(flags) = live.raw_ctrl_data.get_mut(..4) {
                flags.copy_from_slice(&live.attr.to_le_bytes());
            }
            if live.raw_ctrl_seal.is_some() {
                live.raw_ctrl_seal = Some(record_digest(&live.common));
            }
            let document = core.document();
            if document_resource_state(document) != resources || other_section_state(document, section_index) != neighbors {
                return Err(EditFailed);
            }
            Ok(())
        });
        let verified = edited.and_then(|()| check(self)).and_then(|()| {
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let saved = self.encode(format).map_err(|_| EditFailed)?;
                check(&EngineDocument::open(&saved).map_err(|_| EditFailed)?)?;
            }
            Ok(())
        });
        // A failed check leaves the document as it was.
        if verified.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(EditDocumentError::RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        verified.map(|()| true)
    }
}

/// Gives the body table at `address` the height of all its rows when it stores less (a table
/// split over pages or columns stores its first part's), for a table without cells spanning rows.
fn restore_whole_height(core: &mut ::rhwp::DocumentCore, address: TableAddress) -> Result<(), EditDocumentError> {
    let Some(Control::Table(table)) = core.document_mut().sections.get_mut(address.anchor.section)
        .and_then(|section| section.paragraphs.get_mut(address.anchor.paragraph))
        .and_then(|paragraph| paragraph.controls.get_mut(address.control))
    else { return Err(EditDocumentError::EditFailed) };
    if table.cells.iter().any(|cell| cell.row_span != 1) {
        return Ok(());
    }
    let whole: u32 = (0..table.row_count).map(|row| {
        table.cells.iter().filter(|cell| cell.row == row).map(super::text_to_table::cell_laid_out_height).max().unwrap_or(0)
    }).sum();
    if table.common.height >= whole {
        return Ok(());
    }
    table.common.height = whole;
    if let Some(bytes) = table.raw_ctrl_data.get_mut(16..20) {
        bytes.copy_from_slice(&whole.to_le_bytes());
    }
    Ok(())
}

/// The z-order of a body control that has one (tables, pictures and shapes).
fn z_order_of(control: &Control) -> Option<i32> {
    match control {
        Control::Table(table) => Some(table.common.z_order),
        Control::Picture(picture) => Some(picture.common.z_order),
        Control::Shape(shape) => Some(shape.z_order()),
        _ => None,
    }
}

/// Bytes 20..24 of the stored HWP object header hold the z-order.
const Z_ORDER_IN_CTRL: std::ops::Range<usize> = 20..24;

impl EngineDocument {
    pub(crate) fn table_z_order(&self, address: TableAddress) -> Result<i32, EditDocumentError> {
        Ok(body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?.common.z_order)
    }

    /// 맨 앞으로 (Shift+PageUp) and 맨 뒤로 (Shift+PageDown) for a body table: it goes above or below
    /// every other table, picture and shape of its section. False when it already was there.
    pub(crate) fn move_table_to_edge(&mut self, address: TableAddress, front: bool) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let document = self.core.document();
        let section = document.sections.get(address.anchor.section).ok_or(InvalidRange)?;
        if !raw_section_can_rebuild(section, &copy_section_model(section)) {
            return Err(UnsupportedContent);
        }
        let current = self.table_z_order(address)?;
        let others: Vec<i32> = section.paragraphs.iter().enumerate().flat_map(|(paragraph, host)| {
            host.controls.iter().enumerate().filter(move |(control, _)| (paragraph, *control) != (address.anchor.paragraph, address.control))
                .filter_map(|(_, control)| z_order_of(control))
        }).collect();
        let wanted = if front {
            match others.iter().max() { Some(&top) if top >= current => top.checked_add(1).ok_or(UnsupportedContent)?, _ => return Ok(false) }
        } else {
            match others.iter().min() { Some(&bottom) if bottom <= current => bottom.checked_sub(1).ok_or(UnsupportedContent)?, _ => return Ok(false) }
        };
        let texts: Vec<String> = section.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
        let mut staged = document.clone();
        let Some(Control::Table(table)) = staged.sections[address.anchor.section].paragraphs.get_mut(address.anchor.paragraph)
            .and_then(|paragraph| paragraph.controls.get_mut(address.control))
        else { return Err(InvalidRange) };
        if table.raw_ctrl_data.get(Z_ORDER_IN_CTRL).is_some_and(|bytes| bytes != current.to_le_bytes()) {
            return Err(UnsupportedContent);
        }
        table.common.z_order = wanted;
        if let Some(bytes) = table.raw_ctrl_data.get_mut(Z_ORDER_IN_CTRL) {
            bytes.copy_from_slice(&wanted.to_le_bytes());
        }
        if table.raw_ctrl_seal.is_some() {
            table.raw_ctrl_seal = Some(record_digest(&table.common));
        }
        staged.sections[address.anchor.section].raw_stream = None;
        let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
            let same_text = candidate.core.document().sections.get(address.anchor.section)
                .is_some_and(|section| section.paragraphs.iter().map(|paragraph| &paragraph.text).eq(texts.iter()));
            (candidate.table_z_order(address)? == wanted && same_text).then_some(()).ok_or(EditFailed)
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
}

impl EngineDocument {
    /// 셀 간격 of a body table in HWP units.
    pub(crate) fn table_cell_spacing(&self, address: TableAddress) -> Result<i16, EditDocumentError> {
        Ok(body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?.cell_spacing)
    }

    /// 표/셀 속성's 셀 간격 (0 to 10 mm); the table keeps it through HWP and HWPX saves. False when
    /// it already had it.
    pub(crate) fn set_table_cell_spacing(&mut self, address: TableAddress, spacing: i16) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        if !(0..=2835).contains(&spacing) {
            return Err(InvalidRange);
        }
        let before = self.table_cell_spacing(address)?;
        if before == spacing {
            return Ok(false);
        }
        let section = &self.core.document().sections[address.anchor.section];
        if !raw_section_can_rebuild(section, &copy_section_model(section)) || body_table(&self.core, address).is_some_and(|table| table.common.locked) {
            return Err(UnsupportedContent);
        }
        let texts: Vec<String> = section.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
        let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
            let same_text = candidate.core.document().sections.get(address.anchor.section)
                .is_some_and(|section| section.paragraphs.iter().map(|paragraph| &paragraph.text).eq(texts.iter()));
            (candidate.table_cell_spacing(address)? == spacing && same_text).then_some(()).ok_or(EditFailed)
        };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let edited = self.atomic_edit(|core| {
            core.set_table_properties_native(address.anchor.section, address.anchor.paragraph, address.control,
                &format!(r#"{{"cellSpacing":{spacing}}}"#)).map_err(|_| EditFailed)?;
            // The gaps add to the table's size, as Hangul 2024 stores it (12-23: 1 mm on a 3x3
            // table adds four gaps each way, 41952 x 3846 to 43084 x 4978).
            let Some(Control::Table(table)) = core.document_mut().sections[address.anchor.section].paragraphs
                .get_mut(address.anchor.paragraph).and_then(|paragraph| paragraph.controls.get_mut(address.control))
            else { return Err(EditFailed) };
            let grow = |size: u32, tracks: u16| {
                let change = i64::from(spacing - before) * (i64::from(tracks) + 1);
                u32::try_from(i64::from(size) + change).map_err(|_| EditFailed)
            };
            table.common.width = grow(table.common.width, table.col_count)?;
            table.common.height = grow(table.common.height, table.row_count)?;
            super::table_shape::store_common(table);
            if table.raw_ctrl_seal.is_some() {
                table.raw_ctrl_seal = Some(record_digest(&table.common));
            }
            Ok(())
        });
        let verified = edited.and_then(|()| check(self)).and_then(|()| {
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
}

/// 표/셀 속성's 위치 of a floating table, as indexes into Hangul's lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TablePosition {
    /// 가로 기준: 0 종이, 1 쪽, 2 단, 3 문단.
    pub horz_relative: u8,
    /// 가로 정렬: 0 왼쪽, 1 가운데, 2 오른쪽, 3 안쪽, 4 바깥쪽.
    pub horz_align: u8,
    /// 가로 기준에서 떨어진 거리, HWP units.
    pub horz_offset: i32,
    /// 세로 기준: 0 종이, 1 쪽, 2 문단.
    pub vert_relative: u8,
    /// 세로 정렬: 0 위, 1 가운데, 2 아래, 3 안쪽, 4 바깥쪽.
    pub vert_align: u8,
    pub vert_offset: i32,
    /// 쪽 영역 안으로 제한.
    pub restrict_in_page: bool,
    /// 서로 겹침 허용.
    pub allow_overlap: bool,
    /// 본문 위치 beside an 어울림 table: 0 양쪽, 1 왼쪽, 2 오른쪽, 3 큰 쪽.
    pub text_flow: u8,
    /// 개체와 조판 부호를 항상 같은 쪽에 놓기.
    pub keep_with_anchor: bool,
}

const HORZ_RELATIVE: [&str; 4] = ["Paper", "Page", "Column", "Para"];
const HORZ_ALIGN: [&str; 5] = ["Left", "Center", "Right", "Inside", "Outside"];
const VERT_RELATIVE: [&str; 3] = ["Paper", "Page", "Para"];
const VERT_ALIGN: [&str; 5] = ["Top", "Center", "Bottom", "Inside", "Outside"];

impl EngineDocument {
    pub(crate) fn table_position(&self, address: TableAddress) -> Result<TablePosition, EditDocumentError> {
        use ::rhwp::model::shape::{HorzAlign, HorzRelTo, VertAlign, VertRelTo};
        let common = &body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?.common;
        Ok(TablePosition {
            horz_relative: match common.horz_rel_to { HorzRelTo::Paper => 0, HorzRelTo::Page => 1, HorzRelTo::Column => 2, HorzRelTo::Para => 3 },
            horz_align: match common.horz_align {
                HorzAlign::Left => 0, HorzAlign::Center => 1, HorzAlign::Right => 2, HorzAlign::Inside => 3, HorzAlign::Outside => 4,
            },
            horz_offset: common.horizontal_offset as i32,
            vert_relative: match common.vert_rel_to { VertRelTo::Paper => 0, VertRelTo::Page => 1, VertRelTo::Para => 2 },
            vert_align: match common.vert_align {
                VertAlign::Top => 0, VertAlign::Center => 1, VertAlign::Bottom => 2, VertAlign::Inside => 3, VertAlign::Outside => 4,
            },
            vert_offset: common.vertical_offset as i32,
            restrict_in_page: common.flow_with_text,
            allow_overlap: common.allow_overlap,
            text_flow: match common.text_flow {
                ::rhwp::model::shape::TextFlow::BothSides => 0, ::rhwp::model::shape::TextFlow::LeftOnly => 1,
                ::rhwp::model::shape::TextFlow::RightOnly => 2, ::rhwp::model::shape::TextFlow::LargestOnly => 3,
            },
            keep_with_anchor: common.prevent_page_break != 0,
        })
    }

    /// Moves a body table to `wanted`; the position survives HWP and HWPX saves. False when the
    /// table already had it.
    pub(crate) fn set_table_position(&mut self, address: TableAddress, wanted: TablePosition) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        if self.table_position(address)? == wanted {
            return Ok(false);
        }
        let names = (
            HORZ_RELATIVE.get(usize::from(wanted.horz_relative)), HORZ_ALIGN.get(usize::from(wanted.horz_align)),
            VERT_RELATIVE.get(usize::from(wanted.vert_relative)), VERT_ALIGN.get(usize::from(wanted.vert_align)),
        );
        let (Some(horz_relative), Some(horz_align), Some(vert_relative), Some(vert_align)) = names else { return Err(InvalidRange) };
        if !(0..=1_000_000).contains(&wanted.horz_offset) || !(0..=1_000_000).contains(&wanted.vert_offset) {
            return Err(InvalidRange);
        }
        let section = &self.core.document().sections[address.anchor.section];
        if !raw_section_can_rebuild(section, &copy_section_model(section)) || body_table(&self.core, address).is_some_and(|table| table.common.locked) {
            return Err(UnsupportedContent);
        }
        let texts: Vec<String> = section.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
        let request = format!(
            r#"{{"horzRelTo":"{horz_relative}","horzAlign":"{horz_align}","horzOffset":{},"vertRelTo":"{vert_relative}","vertAlign":"{vert_align}","vertOffset":{},"restrictInPage":{},"allowOverlap":{},"keepWithAnchor":{}}}"#,
            wanted.horz_offset, wanted.vert_offset, wanted.restrict_in_page, wanted.allow_overlap, wanted.keep_with_anchor,
        );
        let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
            let same_text = candidate.core.document().sections.get(address.anchor.section)
                .is_some_and(|section| section.paragraphs.iter().map(|paragraph| &paragraph.text).eq(texts.iter()));
            (candidate.table_position(address)? == wanted && same_text).then_some(()).ok_or(EditFailed)
        };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let edited = self.atomic_edit(|core| {
            core.set_table_properties_native(address.anchor.section, address.anchor.paragraph, address.control, &request)
                .map_err(|_| EditFailed)?;
            // 본문 위치: the engine's table properties do not take it, so it goes on the model, in
            // the object flags' bits 24-25 that the HWP writer keeps.
            use ::rhwp::model::shape::TextFlow;
            let flow = [TextFlow::BothSides, TextFlow::LeftOnly, TextFlow::RightOnly, TextFlow::LargestOnly]
                .get(usize::from(wanted.text_flow)).copied().ok_or(InvalidRange)?;
            let Some(Control::Table(live)) = core.document_mut().sections.get_mut(address.anchor.section)
                .and_then(|section| section.paragraphs.get_mut(address.anchor.paragraph))
                .and_then(|paragraph| paragraph.controls.get_mut(address.control))
            else { return Err(EditFailed) };
            // A stored HWP header too short to hold 개체와 조판 부호를 항상 같은 쪽에 놓기 gives way to one
            // the writer composes from the model.
            if !live.raw_ctrl_data.is_empty() && live.raw_ctrl_data.len() < 40
                && (live.common.prevent_page_break != 0) == wanted.keep_with_anchor && wanted.keep_with_anchor
            {
                live.raw_ctrl_data.clear();
                live.raw_ctrl_seal = None;
            }
            live.common.text_flow = flow;
            live.attr = (live.attr & !(0x03 << 24)) | (u32::from(wanted.text_flow) << 24);
            live.common.attr = live.attr;
            if let Some(flags) = live.raw_ctrl_data.get_mut(..4) {
                flags.copy_from_slice(&live.attr.to_le_bytes());
            }
            if live.raw_ctrl_seal.is_some() {
                live.raw_ctrl_seal = Some(record_digest(&live.common));
            }
            Ok(())
        });
        let verified = edited.and_then(|()| check(self)).and_then(|()| {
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
}

impl EngineDocument {
    /// 개체 설명문 of a body table.
    pub(crate) fn table_description(&self, address: TableAddress) -> Result<String, EditDocumentError> {
        Ok(body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?.common.description.clone())
    }

    /// Sets 개체 설명문. The HWP object header is composed again from the model with the new
    /// text (HWPX keeps it as `shapeComment`), and every other placement setting must read the
    /// same after HWP and HWPX saves.
    pub(crate) fn set_table_description(&mut self, address: TableAddress, text: &str) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        if text.chars().count() > 1000 || text.trim() != text || text.chars().any(char::is_control) {
            return Err(InvalidRange);
        }
        if self.table_description(address)? == text {
            return Ok(false);
        }
        let document = self.core.document();
        let section = document.sections.get(address.anchor.section).ok_or(InvalidRange)?;
        if !raw_section_can_rebuild(section, &copy_section_model(section)) {
            return Err(UnsupportedContent);
        }
        let kept = (self.table_placement(address)?, self.table_position(address)?, self.table_protection(address)?, self.table_z_order(address)?);
        let mut staged = document.clone();
        let Some(Control::Table(table)) = staged.sections[address.anchor.section].paragraphs.get_mut(address.anchor.paragraph)
            .and_then(|paragraph| paragraph.controls.get_mut(address.control))
        else { return Err(InvalidRange) };
        if table.raw_ctrl_data.get(..4).is_some_and(|flags| flags != table.attr.to_le_bytes()) {
            return Err(UnsupportedContent);
        }
        table.common.description = text.to_owned();
        // The HWP writer composes the header from the model when no stored bytes are left.
        table.raw_ctrl_data.clear();
        table.raw_ctrl_seal = None;
        staged.sections[address.anchor.section].raw_stream = None;
        let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
            let same = (candidate.table_placement(address)?, candidate.table_position(address)?,
                candidate.table_protection(address)?, candidate.table_z_order(address)?) == kept;
            (candidate.table_description(address)? == text && same).then_some(()).ok_or(EditFailed)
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
}

/// The object flag bits of 크기 고정 and 개체 보호하기 in an HWP object header.
const SIZE_PROTECT_BIT: u32 = 1 << 20;
const LOCKED_BIT: u32 = 1 << 30;

impl EngineDocument {
    /// 크기 고정 and 개체 보호하기 of a body table.
    pub(crate) fn table_protection(&self, address: TableAddress) -> Result<(bool, bool), EditDocumentError> {
        let table = body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?;
        Ok((table.common.size_protect, table.common.locked))
    }

    /// Sets 크기 고정 and 개체 보호하기 of a body table, protected or not; both survive HWP and
    /// HWPX saves. False when it already had them.
    pub(crate) fn set_table_protection(&mut self, address: TableAddress, (size_protect, locked): (bool, bool)) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        if self.table_protection(address)? == (size_protect, locked) {
            return Ok(false);
        }
        let document = self.core.document();
        let section = document.sections.get(address.anchor.section).ok_or(InvalidRange)?;
        if !raw_section_can_rebuild(section, &copy_section_model(section)) {
            return Err(UnsupportedContent);
        }
        let texts: Vec<String> = section.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
        let mut staged = document.clone();
        let Some(Control::Table(table)) = staged.sections[address.anchor.section].paragraphs.get_mut(address.anchor.paragraph)
            .and_then(|paragraph| paragraph.controls.get_mut(address.control))
        else { return Err(InvalidRange) };
        if table.raw_ctrl_data.get(..4).is_some_and(|flags| flags != table.attr.to_le_bytes()) {
            return Err(UnsupportedContent);
        }
        let set = |flags: u32| {
            let flags = if size_protect { flags | SIZE_PROTECT_BIT } else { flags & !SIZE_PROTECT_BIT };
            if locked { flags | LOCKED_BIT } else { flags & !LOCKED_BIT }
        };
        // 크기 고정 newly set freezes the rows as drawn: Hangul 2024 (12-22) stores every cell of a
        // table whose rows fit their text (cells 282, rows drawn 1282) with its drawn height.
        if size_protect && !table.common.size_protect
            && table.cells.iter().all(|cell| (cell.row_span, cell.col_span) == (1, 1))
        {
            if let Some(drawn) = self.core.measure_table_rows_native(address.anchor.section, table) {
                for cell in &mut table.cells {
                    if let Some(&height) = drawn.get(usize::from(cell.row)) {
                        cell.height = cell.height.max(height);
                    }
                }
            }
        }
        table.common.size_protect = size_protect;
        table.common.locked = locked;
        table.attr = set(table.attr);
        table.common.attr = set(table.common.attr);
        if let Some(flags) = table.raw_ctrl_data.get_mut(..4) {
            flags.copy_from_slice(&table.attr.to_le_bytes());
        }
        if table.raw_ctrl_seal.is_some() {
            table.raw_ctrl_seal = Some(record_digest(&table.common));
        }
        staged.sections[address.anchor.section].raw_stream = None;
        let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
            let same_text = candidate.core.document().sections.get(address.anchor.section)
                .is_some_and(|section| section.paragraphs.iter().map(|paragraph| &paragraph.text).eq(texts.iter()));
            (candidate.table_protection(address)? == (size_protect, locked) && same_text).then_some(()).ok_or(EditFailed)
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

    /// 번호 종류 of a body table: 0 없음, 1 그림, 2 표, 3 수식 (the caption number it counts with).
    pub(crate) fn table_numbering(&self, address: TableAddress) -> Result<u8, EditDocumentError> {
        use ::rhwp::model::shape::ObjectNumberingType;
        let table = body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?;
        Ok(match table.common.numbering_type {
            ObjectNumberingType::None => 0,
            ObjectNumberingType::Picture => 1,
            ObjectNumberingType::Table => 2,
            ObjectNumberingType::Equation => 3,
        })
    }

    /// Sets 번호 종류 of a body table; it survives HWP and HWPX saves. False when it had it.
    pub(crate) fn set_table_numbering(&mut self, address: TableAddress, kind: u8) -> Result<bool, EditDocumentError> {
        use ::rhwp::model::shape::ObjectNumberingType;
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let numbering = match kind {
            0 => ObjectNumberingType::None,
            1 => ObjectNumberingType::Picture,
            2 => ObjectNumberingType::Table,
            3 => ObjectNumberingType::Equation,
            _ => return Err(InvalidRange),
        };
        if self.table_numbering(address)? == kind {
            return Ok(false);
        }
        let document = self.core.document();
        let section = document.sections.get(address.anchor.section).ok_or(InvalidRange)?;
        if !raw_section_can_rebuild(section, &copy_section_model(section)) {
            return Err(UnsupportedContent);
        }
        let texts: Vec<String> = section.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
        let mut staged = document.clone();
        let Some(Control::Table(table)) = staged.sections[address.anchor.section].paragraphs.get_mut(address.anchor.paragraph)
            .and_then(|paragraph| paragraph.controls.get_mut(address.control))
        else { return Err(InvalidRange) };
        if table.common.locked || table.raw_ctrl_data.get(..4).is_some_and(|flags| flags != table.attr.to_le_bytes()) {
            return Err(UnsupportedContent);
        }
        // Bits 26-28 of the object's attribute hold the numbering kind.
        let set = |flags: u32| (flags & !(0x7 << 26)) | (u32::from(kind) << 26);
        table.common.numbering_type = numbering;
        // The HWP writer rebuilds bits 26 and 28 from these flags and keeps bit 27 as stored.
        table.common.hwp5_gen_shape_attr_bit26 = kind & 1 != 0;
        table.common.hwp5_gen_shape_attr_bit28 = false;
        table.attr = set(table.attr);
        table.common.attr = set(table.common.attr);
        if let Some(flags) = table.raw_ctrl_data.get_mut(..4) {
            flags.copy_from_slice(&table.attr.to_le_bytes());
        }
        if table.raw_ctrl_seal.is_some() {
            table.raw_ctrl_seal = Some(record_digest(&table.common));
        }
        staged.sections[address.anchor.section].raw_stream = None;
        let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
            let same_text = candidate.core.document().sections.get(address.anchor.section)
                .is_some_and(|section| section.paragraphs.iter().map(|paragraph| &paragraph.text).eq(texts.iter()));
            (candidate.table_numbering(address)? == kind && same_text).then_some(()).ok_or(EditFailed)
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
}

#[cfg(test)]
mod numbering_tests {
    use crate::{BodyParagraph, DocumentFormat, EditDocumentError, NewDocument, PageLength, TextPosition, new_document, open_document};

    #[test]
    fn a_tables_numbering_kind_survives_both_formats() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(20000)).unwrap().table;
        assert_eq!(doc.set_table_numbering(table, 4), Err(EditDocumentError::InvalidRange));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            for wanted in [3, 2, 1, 0, 2] {
                let changed = copy.table_numbering(table).unwrap() != wanted;
                assert_eq!(copy.set_table_numbering(table, wanted), Ok(changed), "{format:?} {wanted}");
                for saved in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                    let reopened = open_document(&copy.encode(saved).unwrap()).unwrap();
                    assert_eq!(reopened.table_numbering(table), Ok(wanted), "{format:?} saved as {saved:?}");
                }
                assert_eq!(copy.set_table_numbering(table, wanted), Ok(false));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TablePlacementState;
    use crate::{BodyParagraph, DocumentFormat, NewDocument, PageLength, TextPosition, new_document, open_document};

    #[test]
    fn a_table_floats_in_front_of_text_and_goes_back_into_the_line() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 3, PageLength(24000)).unwrap().table;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            let front = TablePlacementState { treat_as_char: false, wrap: 2 };
            assert_eq!(copy.set_table_placement(table, front), Ok(true), "{format:?}");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.table_placement(table), Ok(front), "{format:?}");
            let inline = TablePlacementState { treat_as_char: true, wrap: 2 };
            assert_eq!(copy.set_table_placement(table, inline), Ok(true), "{format:?}");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert!(reopened.table_placement(table).unwrap().treat_as_char, "{format:?}");
            assert_eq!(copy.set_table_placement(table, inline), Ok(false), "{format:?}: nothing to change");
        }
    }

    #[test]
    fn a_table_goes_above_and_below_the_other_tables() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 1, 2, PageLength(20000)).unwrap();
        let last = doc.inner.core.document().sections[0].paragraphs.len() - 1;
        doc.insert_table_with_width(TextPosition { paragraph: BodyParagraph { section: 0, paragraph: last }, byte: 0 }, 1, 2, PageLength(20000)).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            let tables: Vec<crate::TableAddress> = copy.inner.core.document().sections[0].paragraphs.iter().enumerate().flat_map(|(paragraph, host)| {
                host.controls.iter().enumerate().filter(|(_, control)| matches!(control, rhwp::model::control::Control::Table(_)))
                    .map(move |(control, _)| crate::TableAddress { anchor: BodyParagraph { section: 0, paragraph }, control })
            }).collect();
            assert_eq!(tables.len(), 2, "{format:?}");
            let (address, other) = (tables[0], tables[1]);
            let beside = copy.inner.table_z_order(other).unwrap();
            copy.move_table_to_edge(address, true).unwrap();
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert!(reopened.inner.table_z_order(address).unwrap() > beside, "{format:?}: front");
            assert_eq!(copy.move_table_to_edge(address, true), Ok(false), "{format:?}: already in front");
            assert_eq!(copy.move_table_to_edge(address, false), Ok(true), "{format:?}");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert!(reopened.inner.table_z_order(address).unwrap() < beside, "{format:?}: back");
        }
    }

    #[test]
    fn cell_spacing_survives_both_formats() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(20000)).unwrap().table;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(copy.inner.set_table_cell_spacing(table, 283), Ok(true), "{format:?}");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.inner.table_cell_spacing(table), Ok(283), "{format:?}");
            assert_eq!(copy.inner.set_table_cell_spacing(table, 283), Ok(false));
            assert_eq!(copy.inner.set_table_cell_spacing(table, 9000), Err(crate::EditDocumentError::InvalidRange));
        }
    }

    #[test]
    fn size_and_object_protection_survive_both_formats_and_come_off_again() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(20000)).unwrap().table;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(copy.inner.set_table_protection(table, (true, true)), Ok(true), "{format:?}");
            let mut reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.inner.table_protection(table), Ok((true, true)), "{format:?}");
            assert_eq!(reopened.inner.set_table_protection(table, (false, false)), Ok(true), "{format:?}: protection comes off");
            let again = open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(again.inner.table_protection(table), Ok((false, false)), "{format:?}");
        }
    }

    #[test]
    fn a_floating_table_moves_and_keeps_its_position_in_both_formats() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(20000)).unwrap().table;
        doc.inner.set_table_placement(table, TablePlacementState { treat_as_char: false, wrap: 2 }).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            let wanted = super::TablePosition {
                horz_relative: 1, horz_align: 1, horz_offset: 1000, vert_relative: 1, vert_align: 0, vert_offset: 2000,
                restrict_in_page: true, allow_overlap: true, text_flow: 2, keep_with_anchor: true,
            };
            assert_eq!(copy.inner.set_table_position(table, wanted), Ok(true), "{format:?}");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.inner.table_position(table), Ok(wanted), "{format:?}");
            assert_eq!(copy.inner.set_table_position(table, wanted), Ok(false));
        }
    }


    #[test]
    fn a_description_survives_both_formats_with_the_rest_of_the_placement() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(20000)).unwrap().table;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(copy.inner.set_table_description(table, "분기별 매출 표"), Ok(true), "{format:?}");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.inner.table_description(table).as_deref(), Ok("분기별 매출 표"), "{format:?}");
            assert_eq!(copy.inner.set_table_description(table, "분기별 매출 표"), Ok(false));
            assert_eq!(copy.inner.set_table_description(table, ""), Ok(true), "{format:?}: the description comes off");
        }
    }
}
