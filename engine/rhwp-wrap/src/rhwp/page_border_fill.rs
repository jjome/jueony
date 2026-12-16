//! 쪽 테두리/배경 (Hangul 2024's 쪽 > 쪽 테두리/배경): a section's three entries — 양쪽, 홀수 쪽 and
//! 짝수 쪽 — each with four border lines, 위치 (종이 or 쪽 기준), 여백, 머리말·꼬리말 포함, a fill
//! (색, 그러데이션 or 그림) and 채울 영역, plus 적용 쪽 for the border and for the fill.
//!
//! Measured in a private Hangul 2024 on 12-16: 설정 writes the entry shown in the dialog and keeps
//! the other two; an even or odd page draws its own entry only when that entry draws something
//! (engine `-ze`), so an untouched 홀수 쪽 or 짝수 쪽 entry falls back to 양쪽. 첫 쪽 제외 is stored as
//! HWP flags bit 3 (border) and 4 (fill), HWPX `visibility border/fill="HIDE_FIRST"`; 첫 쪽만 as bits
//! 8 and 9, `SHOW_FIRST`.
use ::rhwp::model::control::Control;
use ::rhwp::model::page::{PageBorderBasis, PageBorderFill, PageBorderUiBasis};
use ::rhwp::model::style::{BorderFill, BorderLine, Fill, FillType, ImageFill, SolidFill};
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
    /// 그림: 채우기 유형 index (Hangul's list) and the PNG or JPEG bytes, kept in the document.
    Picture { mode: u8, bytes: Vec<u8> },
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
            fill_area: 0,
        }
    }
}

impl PageBorderEntry {
    /// Whether the entry draws a line or a fill.
    pub fn draws(&self) -> bool {
        self.lines.iter().any(|line| line.kind != 0) || self.fill != PageFill::None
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
    fn read_page_fill(&self, fill: &Fill) -> Result<PageFill, EditDocumentError> {
        use EditDocumentError::UnsupportedContent;
        if fill.alpha != 0 {
            return Err(UnsupportedContent);
        }
        match fill.fill_type {
            FillType::None => Ok(PageFill::None),
            FillType::Solid => {
                let solid = fill.solid.ok_or(UnsupportedContent)?;
                let pattern = (solid.pattern_type >= 1).then_some((solid.pattern_type as u8, rgb(solid.pattern_color)));
                if !(-1..=6).contains(&solid.pattern_type) {
                    return Err(UnsupportedContent);
                }
                match ::rhwp::model::color::opaque_rgb(solid.background_color) {
                    Some(face) => Ok(PageFill::Colour { face: rgb(face), pattern }),
                    None if pattern.is_none() => Ok(PageFill::None),
                    None => Err(UnsupportedContent),
                }
            }
            FillType::Gradient => {
                let gradient = fill.gradient.as_ref().ok_or(UnsupportedContent)?;
                TableGradient::from_model(gradient).map(PageFill::Gradient).ok_or(UnsupportedContent)
            }
            FillType::Image => {
                let image = fill.image.as_ref().ok_or(UnsupportedContent)?;
                if image.brightness != 0 || image.contrast != 0 || image.effect != 0 {
                    return Err(UnsupportedContent);
                }
                let mode = MODES.iter().position(|mode| *mode == image.fill_mode).ok_or(UnsupportedContent)?;
                let asset = self.core.document().bin_data_content
                    .get(usize::from(image.bin_data_id.checked_sub(1).ok_or(UnsupportedContent)?)).ok_or(UnsupportedContent)?;
                let bytes = asset.data.load_limited(MAX_PICTURE_BYTES).ok_or(UnsupportedContent)?;
                picture_extension(&bytes).ok_or(UnsupportedContent)?;
                Ok(PageFill::Picture { mode: mode as u8, bytes })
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
        let fill = if entry.border_fill_id == 0 { PageFill::None } else { self.read_page_fill(&border.fill)? };
        Ok(PageBorderEntry {
            lines,
            paper_based: entry.attr & 1 == 0,
            offsets: [entry.spacing_left, entry.spacing_right, entry.spacing_top, entry.spacing_bottom],
            header_inside: entry.attr & 2 != 0,
            footer_inside: entry.attr & 4 != 0,
            fill,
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
                PageFill::Picture { mode, bytes } => {
                    usize::from(*mode) < MODES.len() && bytes.len() <= MAX_PICTURE_BYTES && picture_extension(bytes).is_some()
                }
            };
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
                if let PageFill::Picture { bytes, .. } = &entry.fill {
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
            let (pattern_type, pattern_colour) = pattern.map_or((-1, [0, 0, 0]), |(kind, colour)| (i32::from(kind), colour));
            Fill {
                fill_type: FillType::Solid,
                solid: Some(SolidFill { background_color: colour_ref(*face), pattern_color: colour_ref(pattern_colour), pattern_type }),
                ..Fill::default()
            }
        }
        PageFill::Gradient(gradient) => Fill { fill_type: FillType::Gradient, gradient: Some(gradient.model()), ..Fill::default() },
        PageFill::Picture { mode, bytes } => {
            let id = pictures.iter().find(|(known, _)| known == bytes).map(|(_, id)| *id).ok_or(EditDocumentError::EditFailed)?;
            Fill {
                fill_type: FillType::Image,
                image: Some(ImageFill { bin_data_id: id, fill_mode: MODES[usize::from(*mode)], brightness: 0, contrast: 0, effect: 0 }),
                ..Fill::default()
            }
        }
    };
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
            fill: PageFill::Gradient(FIRST_GRADIENT), fill_area: 1,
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
        setting.entries[2].fill = PageFill::Picture { mode: 5, bytes: PNG.to_vec() };
        setting.entries[2].header_inside = true;
        setting.fill_pages = 2;
        assert_eq!(document.set_page_border_setting(Some(1), &setting).map(|_| ()), Err(EditDocumentError::InvalidRange));
        document.set_page_border_setting(Some(0), &setting).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.page_border_setting(0).unwrap(), setting, "{format:?}");
        }
    }
}
