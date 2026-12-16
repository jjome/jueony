//! 쪽 테두리/배경 (Hangul 2024's 쪽 > 쪽 테두리/배경): a section's three entries — 양쪽, 홀수 쪽 and
//! 짝수 쪽 — each with four border lines, 위치 (종이 or 쪽 기준), 여백, 머리말·꼬리말 포함, a fill
//! (색, 그러데이션 or 그림) and 채울 영역, plus 적용 쪽 for the border and for the fill.
//!
//! Measured in a private Hangul 2024 on 12-16: 설정 writes the entry shown in the dialog and keeps
//! the other two; an even or odd page draws its own entry only when that entry draws something
//! (engine `-zt`), so an untouched 홀수 쪽 or 짝수 쪽 entry falls back to 양쪽. 첫 쪽 제외 is stored as
//! HWP flags bit 3 (border) and 4 (fill), HWPX `visibility border/fill="HIDE_FIRST"`; 첫 쪽만 as bits
//! 8 and 9, `SHOW_FIRST`.
use ::rhwp::model::control::Control;
use ::rhwp::model::page::{PageBorderBasis, PageBorderFill, PageBorderUiBasis};
use ::rhwp::model::style::{BorderFill, BorderLine, Fill, FillType, ImageFill, ImageFillMode, SolidFill};
use ::rhwp::serializer::doc_info::serialize_border_fill;

use super::paragraph_alignment::{frame_line_code, frame_line_kind};
use super::preservation::{copy_section_model, doc_info_can_rebuild, raw_section_can_rebuild};
use super::table_picture_fill::{MODES, picture_extension};
use super::EngineDocument;
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, TableGradient};

const MAX_PICTURE_BYTES: usize = 10 * 1024 * 1024;

/// One border line of a page: `kind` is Hangul's 종류 list index (0 없음, 1 실선 … 11 얇고 굵고 얇은
/// 삼중선), `width` its 굵기 list index (0 = 0.1 mm … 15 = 5 mm).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageBorderLine {
    pub kind: u8,
    pub width: u8,
    pub color: [u8; 3],
}

/// 채우기 of a 쪽 테두리/배경 entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PageFill {
    /// 색 채우기 없음.
    #[default]
    None,
    /// 색: 면 색 and an optional 무늬 (모양 1 가로줄 … 6 격자, 무늬 색).
    Colour { face: [u8; 3], pattern: Option<(u8, [u8; 3])> },
    /// 그러데이션.
    Gradient(TableGradient),
}

/// 그림 of a 쪽 테두리/배경 entry, drawn over its 색 or 그러데이션: Hangul 2024 lets both be set and
/// stores them in one fill (HWP type bits 1|2 or 4|2, HWPX `winBrush` or `gradation` before
/// `imgBrush`, 12-17).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageFillPicture {
    /// 채우기 유형 index (Hangul's list; 5 크기에 맞추어, HWPX `TOTAL`).
    pub mode: u8,
    /// The PNG or JPEG bytes, kept in the document.
    pub bytes: Vec<u8>,
    /// 그림 효과: 0 효과 없음, 1 회색조, 2 흑백.
    pub effect: u8,
    /// 밝기 and 대비 as the dialog shows them, -100..=100; 워터마크 효과 is 70 and -50.
    pub bright: i8,
    pub contrast: i8,
}

/// One of the three 쪽 테두리/배경 entries of a section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageBorderEntry {
    /// 왼쪽, 오른쪽, 위, 아래.
    pub lines: [PageBorderLine; 4],
    /// 위치 종이 기준 (otherwise 쪽 기준, Hangul's default).
    pub paper_based: bool,
    /// 여백 왼쪽, 오른쪽, 위쪽, 아래쪽 in HWPUNIT.
    pub offsets: [i16; 4],
    pub header_inside: bool,
    pub footer_inside: bool,
    pub fill: PageFill,
    /// 그림, over `fill`.
    pub picture: Option<PageFillPicture>,
    /// 채울 영역: 0 종이, 1 쪽, 2 테두리.
    pub fill_area: u8,
}

impl Default for PageBorderEntry {
    /// What a new Hangul 2024 document holds: no lines, 쪽 기준, 5 mm (1417) on every side.
    fn default() -> Self {
        Self {
            lines: [PageBorderLine::default(); 4],
            paper_based: false,
            offsets: [1417; 4],
            header_inside: false,
            footer_inside: false,
            fill: PageFill::None,
            picture: None,
            fill_area: 0,
        }
    }
}

impl PageBorderEntry {
    /// Whether the entry draws a line, a fill or a picture.
    pub fn draws(&self) -> bool {
        self.lines.iter().any(|line| line.kind != 0) || self.fill != PageFill::None || self.picture.is_some()
    }
}

/// 쪽 테두리/배경 of a section: `entries` are 양쪽, 홀수 쪽 and 짝수 쪽; `border_pages` and
/// `fill_pages` are 적용 쪽 (0 모두, 1 첫 쪽 제외, 2 첫 쪽만).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageBorderSetting {
    pub entries: [PageBorderEntry; 3],
    pub border_pages: u8,
    pub fill_pages: u8,
}

fn rgb(colour: u32) -> [u8; 3] {
    let [r, g, b, _] = colour.to_le_bytes();
    [r, g, b]
}

fn colour_ref([r, g, b]: [u8; 3]) -> u32 {
    u32::from_le_bytes([r, g, b, 0])
}

/// The section's entry for slot 0 양쪽, 1 홀수 쪽 or 2 짝수 쪽 (`extra_page_border_fills` holds 짝수
/// then 홀수); `None` when the section has no such entry.
fn slot(definition: &::rhwp::model::document::SectionDef, slot: usize) -> Option<&PageBorderFill> {
    match slot {
        0 => Some(&definition.page_border_fill),
        1 => definition.extra_page_border_fills.get(1),
        _ => definition.extra_page_border_fills.first(),
    }
}

impl EngineDocument {
    /// A fill as the dialog's 채우기 and 그림: a picture keeps the colour or gradation stored with it.
    fn read_page_fill(&self, fill: &Fill) -> Result<(PageFill, Option<PageFillPicture>), EditDocumentError> {
        use EditDocumentError::UnsupportedContent;
        if fill.alpha != 0 {
            return Err(UnsupportedContent);
        }
        let solid = |solid: SolidFill| -> Result<PageFill, EditDocumentError> {
            let pattern = (solid.pattern_type >= 1).then_some((solid.pattern_type as u8, rgb(solid.pattern_color)));
            if !(-1..=6).contains(&solid.pattern_type) {
                return Err(UnsupportedContent);
            }
            match ::rhwp::model::color::opaque_rgb(solid.background_color) {
                Some(face) => Ok(PageFill::Colour { face: rgb(face), pattern }),
                None if pattern.is_none() => Ok(PageFill::None),
                None => Err(UnsupportedContent),
            }
        };
        let gradient = |gradient: &::rhwp::model::style::GradientFill| {
            TableGradient::from_model(gradient).map(PageFill::Gradient).ok_or(UnsupportedContent)
        };
        match fill.fill_type {
            FillType::None => Ok((PageFill::None, None)),
            FillType::Solid => Ok((solid(fill.solid.ok_or(UnsupportedContent)?)?, None)),
            FillType::Gradient => Ok((gradient(fill.gradient.as_ref().ok_or(UnsupportedContent)?)?, None)),
            FillType::Image => {
                let image = fill.image.as_ref().ok_or(UnsupportedContent)?;
                let (bright, contrast) = image.display_brightness_contrast();
                if image.effect > 2 || !(-100..=100).contains(&bright) || !(-100..=100).contains(&contrast) {
                    return Err(UnsupportedContent);
                }
                // HWPX TOTAL is 크기에 맞추어, as HWP's 5.
                let mode = MODES.iter().position(|mode| *mode == image.fill_mode)
                    .or((image.fill_mode == ImageFillMode::Total).then_some(5)).ok_or(UnsupportedContent)?;
                let asset = self.core.document().bin_data_content
                    .get(usize::from(image.bin_data_id.checked_sub(1).ok_or(UnsupportedContent)?)).ok_or(UnsupportedContent)?;
                let bytes = asset.data.load_limited(MAX_PICTURE_BYTES).ok_or(UnsupportedContent)?;
                picture_extension(&bytes).ok_or(UnsupportedContent)?;
                let under = match (&fill.gradient, fill.solid) {
                    (Some(stored), _) => gradient(stored)?,
                    (None, Some(stored)) => solid(stored)?,
                    (None, None) => PageFill::None,
                };
                Ok((under, Some(PageFillPicture { mode: mode as u8, bytes, effect: image.effect, bright, contrast })))
            }
        }
    }

    fn read_page_border_entry(&self, entry: &PageBorderFill) -> Result<PageBorderEntry, EditDocumentError> {
        use EditDocumentError::UnsupportedContent;
        let fills = &self.core.document().doc_info.border_fills;
        let border = match entry.border_fill_id {
            0 => BorderFill::default(),
            id => fills.get(usize::from(id - 1)).cloned().ok_or(UnsupportedContent)?,
        };
        let mut lines = [PageBorderLine::default(); 4];
        for (line, side) in lines.iter_mut().zip(&border.borders) {
            let kind = frame_line_code(side.line_type).ok_or(UnsupportedContent)?;
            if kind != 0 {
                *line = PageBorderLine { kind, width: side.width.min(15), color: rgb(side.color) };
            }
        }
        if entry.border_fill_id == 0 {
            lines = [PageBorderLine::default(); 4];
        }
        let (fill, picture) = if entry.border_fill_id == 0 { (PageFill::None, None) } else { self.read_page_fill(&border.fill)? };
        Ok(PageBorderEntry {
            lines,
            paper_based: entry.attr & 1 == 0,
            offsets: [entry.spacing_left, entry.spacing_right, entry.spacing_top, entry.spacing_bottom],
            header_inside: entry.attr & 2 != 0,
            footer_inside: entry.attr & 4 != 0,
            fill,
            picture,
            fill_area: ((entry.attr >> 3) & 3).min(2) as u8,
        })
    }

    /// 쪽 테두리/배경 of `section` as Hangul 2024's dialog shows it. A missing 홀수 쪽 or 짝수 쪽 entry
    /// reads as an empty one (it draws as 양쪽).
    pub(crate) fn page_border_setting(&self, section: usize) -> Result<PageBorderSetting, EditDocumentError> {
        let definition = &self.core.document().sections.get(section).ok_or(EditDocumentError::InvalidRange)?.section_def;
        let mut entries: [PageBorderEntry; 3] = Default::default();
        for (index, entry) in entries.iter_mut().enumerate() {
            if let Some(stored) = slot(definition, index) {
                *entry = self.read_page_border_entry(stored)?;
            }
        }
        let pages = |hide: bool, first: bool| match (hide, first) {
            (true, _) => 1,
            (false, true) => 2,
            (false, false) => 0,
        };
        Ok(PageBorderSetting {
            entries,
            border_pages: pages(definition.hide_border, definition.first_page_border),
            fill_pages: pages(definition.hide_fill, definition.first_page_fill),
        })
    }

    /// 쪽 테두리/배경's 설정: `setting` for every section (`None`, 문서 전체) or one, as one edit that
    /// survives HWP and HWPX saves. Border fills that already exist are shared; a new picture is
    /// embedded in the document.
    pub(crate) fn set_page_border_setting(
        &mut self, section: Option<usize>, setting: &PageBorderSetting,
    ) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let count = self.core.document().sections.len();
        let sections: Vec<usize> = match section {
            Some(index) if index < count => vec![index],
            Some(_) => return Err(InvalidRange),
            None => (0..count).collect(),
        };
        if setting.border_pages > 2 || setting.fill_pages > 2 {
            return Err(InvalidRange);
        }
        for entry in &setting.entries {
            let lines_valid = entry.lines.iter().all(|line| frame_line_kind(line.kind).is_some() && line.width <= 15);
            let fill_valid = match &entry.fill {
                PageFill::None => true,
                PageFill::Colour { pattern, .. } => pattern.is_none_or(|(kind, _)| (1..=6).contains(&kind)),
                PageFill::Gradient(gradient) => gradient.valid(),
            } && entry.picture.as_ref().is_none_or(|picture| {
                usize::from(picture.mode) < MODES.len() && picture.bytes.len() <= MAX_PICTURE_BYTES
                    && picture_extension(&picture.bytes).is_some() && picture.effect <= 2
                    && (-100..=100).contains(&picture.bright) && (-100..=100).contains(&picture.contrast)
            });
            if !lines_valid || !fill_valid || entry.fill_area > 2 || entry.offsets.iter().any(|offset| *offset < 0) {
                return Err(InvalidRange);
            }
        }
        let changed: Vec<usize> = sections.iter().copied()
            .filter(|&index| self.page_border_setting(index).ok().as_ref() != Some(setting))
            .collect();
        let first = BodyParagraph { section: changed.first().copied().unwrap_or(0), paragraph: 0 };
        if changed.is_empty() {
            return Ok(AppliedEdit { changed: false, affected_from: first, insertion_end: None });
        }
        let document = self.core.document();
        for &index in &changed {
            let original = &document.sections[index];
            if !raw_section_can_rebuild(original, &copy_section_model(original)) {
                return Err(UnsupportedContent);
            }
        }
        if !doc_info_can_rebuild(document) {
            return Err(UnsupportedContent);
        }
        self.atomic_edit(|core| {
            // Pictures first: each new one becomes a BinData item of the document.
            let mut pictures = Vec::new();
            for entry in &setting.entries {
                if let Some(PageFillPicture { bytes, .. }) = &entry.picture {
                    if !pictures.iter().any(|(known, _): &(Vec<u8>, u16)| known == bytes) {
                        let registered = core.register_page_background_image_native(bytes, picture_extension(bytes).ok_or(InvalidRange)?)
                            .map_err(|_| UnsupportedContent)?;
                        let response: serde_json::Value = serde_json::from_str(&registered).map_err(|_| EditFailed)?;
                        let id = response["binDataId"].as_u64().and_then(|id| u16::try_from(id).ok()).filter(|id| *id != 0)
                            .ok_or(EditFailed)?;
                        pictures.push((bytes.clone(), id));
                    }
                }
            }
            let mut document = core.document().clone();
            for &index in &changed {
                write_section(&mut document, index, setting, &pictures)?;
            }
            document.doc_info.raw_stream_dirty = true;
            core.set_document(document);
            Ok(())
        })?;
        for &index in &changed {
            if self.page_border_setting(index).ok().as_ref() != Some(setting) {
                return Err(EditFailed);
            }
        }
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: None })
    }
}

/// The border fill an entry wants, built on `base` (the fill the entry had) so that what the dialog
/// does not show — 대각선, 3차원, 그림자 — stays.
fn wanted_border_fill(base: &BorderFill, entry: &PageBorderEntry, pictures: &[(Vec<u8>, u16)]) -> Result<BorderFill, EditDocumentError> {
    let mut wanted = base.clone();
    wanted.raw_data = None;
    for (side, line) in wanted.borders.iter_mut().zip(&entry.lines) {
        *side = match line.kind {
            0 => BorderLine { line_type: ::rhwp::model::style::BorderLineType::None, width: 0, color: 0 },
            kind => BorderLine {
                line_type: frame_line_kind(kind).ok_or(EditDocumentError::InvalidRange)?,
                width: line.width,
                color: colour_ref(line.color),
            },
        };
    }
    wanted.fill = match &entry.fill {
        PageFill::None => Fill::default(),
        PageFill::Colour { face, pattern } => {
            // Without a 무늬 Hangul 2024 keeps its default 무늬 색 #999999 (12-16, 12-17 files).
            let (pattern_type, pattern_colour) = pattern.map_or((-1, [0x99, 0x99, 0x99]), |(kind, colour)| (i32::from(kind), colour));
            Fill {
                fill_type: FillType::Solid,
                solid: Some(SolidFill { background_color: colour_ref(*face), pattern_color: colour_ref(pattern_colour), pattern_type }),
                ..Fill::default()
            }
        }
        PageFill::Gradient(gradient) => Fill { fill_type: FillType::Gradient, gradient: Some(gradient.model()), ..Fill::default() },
    };
    if let Some(picture) = &entry.picture {
        let id = pictures.iter().find(|(known, _)| *known == picture.bytes).map(|(_, id)| *id).ok_or(EditDocumentError::EditFailed)?;
        wanted.fill.fill_type = FillType::Image;
        // `ImageFill` keeps HWP's byte order: its `brightness` is the dialog's 대비 (see
        // `ImageFill::display_brightness_contrast`).
        wanted.fill.image = Some(ImageFill {
            bin_data_id: id, fill_mode: MODES[usize::from(picture.mode)], brightness: picture.contrast, contrast: picture.bright,
            effect: picture.effect,
        });
    }
    Ok(wanted)
}

/// The 1-based id of a border fill equal to `wanted`, appending it when the document has none.
fn border_fill_id(fills: &mut Vec<BorderFill>, wanted: BorderFill) -> Result<u16, EditDocumentError> {
    let existing = fills.iter().position(|fill| {
        if fill.raw_data.as_ref().is_some_and(|raw| *raw != serialize_border_fill(fill)) {
            return false;
        }
        let mut fill = fill.clone();
        fill.raw_data = None;
        fill == wanted
    });
    let index = match existing {
        Some(index) => index,
        None => {
            fills.push(wanted);
            fills.len() - 1
        }
    };
    u16::try_from(index + 1).ok().filter(|id| *id < u16::MAX).ok_or(EditDocumentError::UnsupportedContent)
}

fn write_section(
    document: &mut ::rhwp::model::document::Document, index: usize, setting: &PageBorderSetting, pictures: &[(Vec<u8>, u16)],
) -> Result<(), EditDocumentError> {
    let definition = document.sections[index].section_def.clone();
    let both = definition.page_border_fill.clone();
    // 짝수 쪽 and 홀수 쪽 entries are written when the section has them or when they draw.
    let parity = definition.extra_page_border_fills.len() >= 2 || setting.entries[1].draws() || setting.entries[2].draws();
    let mut stored = vec![both.clone()];
    if parity {
        stored.push(definition.extra_page_border_fills.get(1).cloned().unwrap_or_else(|| both.clone()));
        stored.push(definition.extra_page_border_fills.first().cloned().unwrap_or_else(|| both.clone()));
    }
    let mut written = Vec::new();
    for (entry, old) in setting.entries.iter().zip(&stored) {
        let base = old.border_fill_id.checked_sub(1)
            .and_then(|id| document.doc_info.border_fills.get(usize::from(id)).cloned())
            .unwrap_or_default();
        let wanted = wanted_border_fill(&base, entry, pictures)?;
        let id = border_fill_id(&mut document.doc_info.border_fills, wanted)?;
        let mut attr = old.attr & !0x1F;
        attr |= u32::from(!entry.paper_based) | (u32::from(entry.header_inside) << 1) | (u32::from(entry.footer_inside) << 2)
            | (u32::from(entry.fill_area) << 3);
        let [spacing_left, spacing_right, spacing_top, spacing_bottom] = entry.offsets;
        written.push(PageBorderFill {
            attr, spacing_left, spacing_right, spacing_top, spacing_bottom, border_fill_id: id,
            basis: if entry.paper_based { PageBorderBasis::PaperBased } else { PageBorderBasis::BodyBased },
            ui_basis: if entry.paper_based { PageBorderUiBasis::Paper } else { PageBorderUiBasis::Page },
        });
    }
    let section = &mut document.sections[index];
    let target = &mut section.section_def;
    target.page_border_fill = written[0].clone();
    if parity {
        let mut extras = target.extra_page_border_fills.clone();
        extras.resize(extras.len().max(2), written[0].clone());
        extras[0] = written[2].clone();
        extras[1] = written[1].clone();
        target.extra_page_border_fills = extras;
    }
    target.hide_border = setting.border_pages == 1;
    target.first_page_border = setting.border_pages == 2;
    target.hide_fill = setting.fill_pages == 1;
    target.first_page_fill = setting.fill_pages == 2;
    target.flags = (target.flags & !0x0318)
        | (u32::from(target.hide_border) << 3) | (u32::from(target.hide_fill) << 4)
        | (u32::from(target.first_page_border) << 8) | (u32::from(target.first_page_fill) << 9);
    let updated = target.clone();
    for paragraph in &mut section.paragraphs {
        for control in &mut paragraph.controls {
            if let Control::SectionDef(owner) = control {
                owner.page_border_fill = updated.page_border_fill.clone();
                owner.extra_page_border_fills = updated.extra_page_border_fills.clone();
                owner.hide_border = updated.hide_border;
                owner.hide_fill = updated.hide_fill;
                owner.first_page_border = updated.first_page_border;
                owner.first_page_fill = updated.first_page_fill;
                owner.flags = updated.flags;
            }
        }
    }
    section.raw_stream = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::rhwp::renderer::render_tree::RenderNodeType;
    use crate::DocumentFormat;

    const BEFORE: [&[u8]; 2] = [
        include_bytes!("../../tests/fixtures/hangul-page-border-before.hwpx"),
        include_bytes!("../../tests/fixtures/hangul-page-border-before.hwp"),
    ];
    const AFTER: [&[u8]; 2] = [
        include_bytes!("../../tests/fixtures/hangul-page-border-after.hwpx"),
        include_bytes!("../../tests/fixtures/hangul-page-border-after.hwp"),
    ];
    const ODD: [&[u8]; 2] = [
        include_bytes!("../../tests/fixtures/hangul-page-border-odd.hwpx"),
        include_bytes!("../../tests/fixtures/hangul-page-border-odd.hwp"),
    ];

    /// Hangul's first gradient: white to black, 줄무늬 at 90°, 번짐 정도 255 and 번짐 중심 50.
    const FIRST_GRADIENT: TableGradient = TableGradient {
        start: [255, 255, 255], end: [0, 0, 0], kind: 1, angle: 90, center_x: 0, center_y: 0, blur: 255, blur_center: 50,
    };

    /// What was set in Hangul 2024's dialog on 12-16 for `hangul-page-border-after`: 양쪽 실선 0.1 mm
    /// on all four sides, 종이 기준, 왼쪽 여백 10 mm (Hangul stores 2834), 그러데이션 into 쪽, and the
    /// border's 적용 쪽 첫 쪽 제외.
    fn hanguls_setting() -> PageBorderSetting {
        let solid = PageBorderLine { kind: 1, width: 0, color: [0, 0, 0] };
        let mut setting = PageBorderSetting::default();
        setting.entries[0] = PageBorderEntry {
            lines: [solid; 4], paper_based: true, offsets: [2834, 1417, 1417, 1417], header_inside: false, footer_inside: false,
            fill: PageFill::Gradient(FIRST_GRADIENT), picture: None, fill_area: 1,
        };
        setting.border_pages = 1;
        setting
    }

    fn part(bytes: &[u8], name: &str) -> String {
        ::rhwp::parser::hwpx::reader::HwpxReader::open(bytes).unwrap().read_file(name).unwrap()
    }

    /// The elements of `xml` that start with `<{tag}`, up to their end.
    fn elements(xml: &str, tag: &str, end: &str) -> Vec<String> {
        xml.match_indices(&format!("<{tag}")).map(|(at, _)| {
            let rest = &xml[at..];
            rest[..rest.find(end).unwrap() + end.len()].to_owned()
        }).collect()
    }

    #[test]
    fn hanguls_page_border_files_read_as_its_dialog_showed() {
        for bytes in AFTER {
            let document = EngineDocument::open(bytes).unwrap();
            assert_eq!(document.page_border_setting(0).unwrap(), hanguls_setting());
        }
        for bytes in BEFORE {
            let document = EngineDocument::open(bytes).unwrap();
            assert_eq!(document.page_border_setting(0).unwrap(), PageBorderSetting::default(), "a new Hangul document");
        }
        for bytes in ODD {
            let setting = EngineDocument::open(bytes).unwrap().page_border_setting(0).unwrap();
            assert_eq!(setting.entries[0].fill, PageFill::Gradient(FIRST_GRADIENT));
            assert_eq!(setting.entries[0].fill_area, 1);
            assert_eq!((&setting.entries[1].fill, setting.entries[1].fill_area), (&PageFill::Gradient(FIRST_GRADIENT), 0), "홀수 쪽");
            assert!(!setting.entries[2].draws(), "짝수 쪽 stays empty");
        }
    }

    /// Setting in Jueony what was set in Hangul writes the same 쪽 테두리/배경 elements, the same
    /// visibility and the same border fill as Hangul's own file, and survives an HWP save.
    #[test]
    fn applying_hanguls_page_border_writes_what_hangul_writes() {
        let hangul = AFTER[0];
        for before in BEFORE {
            let mut document = EngineDocument::open(before).unwrap();
            let applied = document.set_page_border_setting(None, &hanguls_setting()).unwrap();
            assert!(applied.changed);
            assert!(!document.set_page_border_setting(None, &hanguls_setting()).unwrap().changed, "the same setting is no new edit");
            let ours = document.encode(DocumentFormat::Hwpx).unwrap();
            let (theirs_section, ours_section) = (part(hangul, "Contents/section0.xml"), part(&ours, "Contents/section0.xml"));
            assert_eq!(elements(&ours_section, "hp:pageBorderFill", "</hp:pageBorderFill>"),
                elements(&theirs_section, "hp:pageBorderFill", "</hp:pageBorderFill>"));
            assert_eq!(elements(&ours_section, "hp:visibility", "/>"), elements(&theirs_section, "hp:visibility", "/>"));
            let id = |xml: &str| -> String {
                let element = &elements(xml, "hp:pageBorderFill type=\"BOTH\"", ">")[0];
                element.split("borderFillIDRef=\"").nth(1).unwrap().split('"').next().unwrap().to_owned()
            };
            // The engine leaves out gradation's colorNum, which Hangul writes and does not need on reading.
            let fill = |header: &str, id: &str| elements(&header.replace(" colorNum=\"2\"", ""), &format!("hh:borderFill id=\"{id}\""), "</hh:borderFill>");
            assert_eq!(fill(&part(&ours, "Contents/header.xml"), &id(&ours_section)), fill(&part(hangul, "Contents/header.xml"), &id(&theirs_section)));
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.page_border_setting(0).unwrap(), hanguls_setting(), "{format:?}");
            }
        }
    }

    fn background(document: &EngineDocument, page: u32) -> (f64, f64, bool) {
        let tree = document.core.build_page_render_tree(page).unwrap();
        tree.root.children.iter().find_map(|node| match &node.node_type {
            RenderNodeType::PageBackground(background) => Some((node.bbox.width, node.bbox.height, background.gradient.is_some())),
            _ => None,
        }).unwrap()
    }

    fn lines(document: &EngineDocument, page: u32) -> usize {
        let tree = document.core.build_page_render_tree(page).unwrap();
        tree.root.children.iter().filter(|node| matches!(node.node_type, RenderNodeType::Line(_))).count()
    }

    /// Hangul 2024 drew pages 1 and 3 with the 홀수 쪽 gradient over the whole paper and page 2 with
    /// 양쪽's gradient in the body area, since its 짝수 쪽 entry draws nothing.
    #[test]
    fn an_empty_parity_entry_draws_as_both_pages() {
        for bytes in ODD {
            let document = EngineDocument::open(bytes).unwrap();
            let (odd, even, third) = (background(&document, 0), background(&document, 1), background(&document, 2));
            assert!(odd.2 && even.2 && third.2);
            assert_eq!(odd, third);
            assert!(even.0 < odd.0 && even.1 < odd.1, "page 2 fills only the body: {even:?} {odd:?}");
        }
    }

    /// 첫 쪽 제외 hides the border on the section's first page only (Hangul's HIDE_FIRST).
    #[test]
    fn except_first_hides_the_border_on_the_first_page() {
        let mut document = EngineDocument::open(ODD[0]).unwrap();
        let mut setting = document.page_border_setting(0).unwrap();
        setting.entries[0].lines = [PageBorderLine { kind: 1, width: 3, color: [255, 0, 0] }; 4];
        setting.entries[1].lines = setting.entries[0].lines;
        setting.border_pages = 1;
        document.set_page_border_setting(Some(0), &setting).unwrap();
        assert_eq!((lines(&document, 0), lines(&document, 1)), (0, 4));
        assert!(part(&document.encode(DocumentFormat::Hwpx).unwrap(), "Contents/section0.xml").contains("border=\"HIDE_FIRST\""));
        setting.border_pages = 2;
        document.set_page_border_setting(Some(0), &setting).unwrap();
        assert_eq!((lines(&document, 0), lines(&document, 1)), (4, 0));
    }

    /// A colour with a pattern and a picture are kept through both formats.
    #[test]
    fn colour_and_picture_fills_survive_both_formats() {
        const PNG: &[u8] = &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1,
            0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
            120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0,
            0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        let mut document = EngineDocument::open(BEFORE[0]).unwrap();
        let mut setting = PageBorderSetting::default();
        setting.entries[0].fill = PageFill::Colour { face: [255, 255, 0], pattern: Some((3, [0, 0, 255])) };
        setting.entries[2].picture = Some(PageFillPicture { mode: 5, bytes: PNG.to_vec(), effect: 0, bright: 0, contrast: 0 });
        setting.entries[2].header_inside = true;
        setting.fill_pages = 2;
        assert_eq!(document.set_page_border_setting(Some(1), &setting).map(|_| ()), Err(EditDocumentError::InvalidRange));
        document.set_page_border_setting(Some(0), &setting).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.page_border_setting(0).unwrap(), setting, "{format:?}");
        }
    }

    /// Hangul 2024 resaved on 12-17 (from a 홀수 쪽 entry it was given): `grey` is 그러데이션 with a
    /// 가운데로 picture in 회색조 at 워터마크 효과's 밝기 70 and 대비 -50, `colour` is yellow 색 with a
    /// 흑백 picture at 밝기 -20 and 대비 30, and `total` a picture alone, 크기에 맞추어 (HWPX TOTAL).
    const PICTURE_GREY: [&[u8]; 2] = [
        include_bytes!("../../tests/fixtures/hangul-page-border-picture-grey.hwpx"),
        include_bytes!("../../tests/fixtures/hangul-page-border-picture-grey.hwp"),
    ];
    const PICTURE_COLOUR: [&[u8]; 2] = [
        include_bytes!("../../tests/fixtures/hangul-page-border-picture-colour.hwpx"),
        include_bytes!("../../tests/fixtures/hangul-page-border-picture-colour.hwp"),
    ];
    const PICTURE_TOTAL: [&[u8]; 2] = [
        include_bytes!("../../tests/fixtures/hangul-page-border-picture-total.hwpx"),
        include_bytes!("../../tests/fixtures/hangul-page-border-picture-total.hwp"),
    ];

    fn odd_picture(bytes: &[u8]) -> (PageFill, PageFillPicture) {
        let setting = EngineDocument::open(bytes).unwrap().page_border_setting(0).unwrap();
        (setting.entries[1].fill.clone(), setting.entries[1].picture.clone().expect("홀수 쪽 has a picture"))
    }

    #[test]
    fn hanguls_picture_fills_read_with_their_colour_and_effects() {
        for bytes in PICTURE_GREY {
            let (fill, picture) = odd_picture(bytes);
            assert_eq!(fill, PageFill::Gradient(FIRST_GRADIENT));
            assert_eq!((picture.mode, picture.effect, picture.bright, picture.contrast), (6, 1, 70, -50));
        }
        for bytes in PICTURE_COLOUR {
            let (fill, picture) = odd_picture(bytes);
            assert_eq!(fill, PageFill::Colour { face: [255, 255, 0], pattern: None });
            assert_eq!((picture.mode, picture.effect, picture.bright, picture.contrast), (6, 2, -20, 30));
        }
        for bytes in PICTURE_TOTAL {
            let (fill, picture) = odd_picture(bytes);
            assert_eq!(fill, PageFill::None);
            assert_eq!((picture.mode, picture.effect, picture.bright, picture.contrast), (5, 0, 0, 0), "TOTAL is 크기에 맞추어");
        }
    }

    /// Giving Hangul's 홀수 쪽 setting to the file it started from writes the fill as Hangul wrote it:
    /// the same HWP record and, in HWPX, `winBrush` or `gradation` before `imgBrush` in one fillBrush.
    #[test]
    fn picture_fills_write_what_hangul_writes() {
        for hangul in [PICTURE_GREY, PICTURE_COLOUR, PICTURE_TOTAL] {
            let theirs = EngineDocument::open(hangul[1]).unwrap();
            let wanted = theirs.page_border_setting(0).unwrap();
            let odd_fill = |document: &EngineDocument| {
                let id = document.core.document().sections[0].section_def.extra_page_border_fills[1].border_fill_id;
                document.core.document().doc_info.border_fills[usize::from(id) - 1].clone()
            };
            let hangul_record = odd_fill(&theirs).raw_data.expect("Hangul's record");
            for start in ODD {
                let mut document = EngineDocument::open(start).unwrap();
                document.set_page_border_setting(Some(0), &wanted).unwrap();
                let mut ours = odd_fill(&document);
                ours.raw_data = None;
                assert_eq!(serialize_border_fill(&ours), hangul_record, "HWP record");
                let brush = |xml: &str| -> Vec<String> {
                    elements(&xml.replace(" colorNum=\"2\"", ""), "hc:fillBrush", "</hc:fillBrush>").into_iter()
                        // The picture item's name is the writer's own.
                        .map(|brush| match brush.split_once("binaryItemIDRef=\"") {
                            Some((head, tail)) => format!("{head}{}", &tail[tail.find('"').unwrap()..]),
                            None => brush,
                        })
                        .filter(|brush| brush.contains("imgBrush")).collect()
                };
                let ours_xml = part(&document.encode(DocumentFormat::Hwpx).unwrap(), "Contents/header.xml");
                assert_eq!(brush(&ours_xml), brush(&part(hangul[0], "Contents/header.xml")), "HWPX fillBrush");
                for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                    let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
                    assert_eq!(reopened.page_border_setting(0).unwrap(), wanted, "{format:?}");
                }
            }
        }
    }

    fn pixel(png: &[u8], x: u32, y: u32) -> [u8; 3] {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info().unwrap();
        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut buffer).unwrap();
        let channels = frame.color_type.samples();
        let at = (y * frame.width + x) as usize * channels;
        [buffer[at], buffer[at + 1], buffer[at + 2]]
    }

    /// Hangul 2024 drew the 홀수 쪽 picture on pages 1 and 3 (not only the section's first page),
    /// at its own size in the middle, toned as it drew it (12-17 page images: red 235, blue 212 grey).
    #[test]
    fn page_pictures_draw_on_every_page_toned_as_hangul_draws_them() {
        for bytes in PICTURE_GREY {
            let document = EngineDocument::open(bytes).unwrap();
            let picture = |page: u32| {
                let tree = document.core.build_page_render_tree(page).unwrap();
                document.project_png_background(page, &tree.root)
            };
            let (first, third) = (picture(0).expect("page 1"), picture(2).expect("page 3"));
            assert!(picture(1).is_none(), "page 2 is 양쪽's gradation");
            assert_eq!(first, third);
            assert_eq!((first.bounds.width, first.bounds.height), (240.0, 160.0));
            assert!((first.bounds.x - (first.clip.width - 240.0) / 2.0).abs() < 0.01);
            assert!(first.repeats.is_empty());
            for ((x, y), grey) in [((60, 40), 235), ((60, 120), 212), ((180, 40), 255), ((180, 120), 255)] {
                let [r, g, b] = pixel(&first.png, x, y);
                assert!(r == g && g == b && (i32::from(r) - grey).abs() <= 2, "({x}, {y}): {r} {g} {b}, Hangul {grey}");
            }
        }
    }

    /// 밝기 and 대비 as Hangul 2024 drew them on 12-17 (grey or channel value in, value out).
    #[test]
    fn tone_follows_hanguls_page_images() {
        use super::super::page_background_png::tone_value;
        let cases: [((i8, i8), f64, f64); 14] = [
            ((0, -50), 76.2, 102.0), ((0, -50), 29.1, 78.0),
            ((70, 0), 29.1, 207.0), ((70, 0), 76.2, 254.0),
            ((-30, 0), 149.7, 72.0), ((-30, 0), 128.0, 51.0),
            ((0, 40), 76.2, 41.0), ((0, 40), 149.7, 162.0),
            ((30, 30), 0.0, 38.0), ((30, 30), 128.0, 220.0),
            ((-40, -20), 255.0, 137.0), ((-40, -20), 128.0, 36.0),
            ((70, -50), 76.2, 235.0), ((70, -50), 29.1, 212.0),
        ];
        for ((bright, contrast), input, hangul) in cases {
            let ours = tone_value(input, bright, contrast);
            assert!((ours - hangul).abs() <= 3.0, "밝기 {bright} 대비 {contrast}: {input} -> {ours}, Hangul {hangul}");
        }
    }

    /// 채우기 유형 places: 크기에 맞추어 fills the area, 왼쪽 아래로 sits in its corner at its own size
    /// (as Hangul drew LEFT_BOTTOM), and 바둑판식으로-모두 repeats from the top left.
    #[test]
    fn picture_places_follow_the_fill_mode() {
        use super::super::page_background_png::picture_places;
        let clip = crate::Rect { x: 10.0, y: 20.0, width: 100.0, height: 50.0 };
        assert_eq!(picture_places(ImageFillMode::FitToSize, clip, 30.0, 20.0), vec![clip]);
        assert_eq!(picture_places(ImageFillMode::LeftBottom, clip, 30.0, 20.0), vec![crate::Rect { x: 10.0, y: 50.0, width: 30.0, height: 20.0 }]);
        let tiles = picture_places(ImageFillMode::TileAll, clip, 30.0, 20.0);
        assert_eq!(tiles.len(), 4 * 3);
        assert_eq!((tiles[0].x, tiles[0].y, tiles[11].x, tiles[11].y), (10.0, 20.0, 100.0, 60.0));
        assert_eq!(picture_places(ImageFillMode::TileHorzBottom, clip, 30.0, 20.0).len(), 4);
    }
}
