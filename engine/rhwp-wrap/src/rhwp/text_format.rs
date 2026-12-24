//! 글자 모양 and 문단 모양 wherever text stands: the body (a block across paragraphs too), table
//! cells (merged and nested ones, and F5 cell blocks), text boxes, 머리말/꼬리말 and 각주/미주.
//!
//! Hangul 2024 opens 글자 모양 and 문단 모양 in all of these and changes only what the dialog
//! changed, so one request here carries the changed settings alone: every other setting of each
//! run and paragraph stays as it was. The whole request is one edit.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ::rhwp::model::style::{
    Alignment, BorderFill, BorderLine, BorderLineType, CharShape, CharShapeMods, Fill, FillType, HeadType, LineSpacingType,
    ParaShape, ParaShapeMods, SolidFill, TabDef, TabItem, UnderlineType,
};

use super::character_conversion::{block_cells, nested_place, place_paragraph, place_paragraph_mut, relayout_attached, Place};
use super::*;
use crate::{
    BodyCharacterEffects, BodyCharacterMetrics, BodyScript, CellConversionSpan, CharacterFrame, ParagraphAlignment, ParagraphBreaking,
    ParagraphFrame, ParagraphGeometry, ParagraphOptions, ParagraphTabs,
};

/// What a change of shape applies to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatTarget {
    /// A body block; both ends may be the caret. The tables and boxes inside it keep their shapes,
    /// as in Hangul.
    Body { start: TextPosition, end: TextPosition },
    /// A block in a table's cell (an empty one is the caret) or an F5 cell block.
    Cell(CellConversionSpan),
    /// Paragraphs of text boxes, 머리말/꼬리말 or 각주/미주, each with the bytes taken.
    Places(Vec<(crate::ConversionPlace, Range<usize>)>),
}

/// The character settings to change; `None` (and 0 for the steps) leaves a setting alone. A pair
/// is (what the dialog opened with, what it was closed with): only its differing parts change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharacterChange {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub script: Option<BodyScript>,
    /// 기준 크기 in hundredths of a point.
    pub size: Option<i32>,
    pub fonts: [Option<u16>; 7],
    /// Faces named instead: one the document does not declare joins it as a TrueType face.
    pub new_fonts: [Option<String>; 7],
    pub color: Option<[u8; 3]>,
    /// 음영 색; white means none.
    pub shade: Option<[u8; 3]>,
    /// 형광펜 in this colour, as Hangul 2024 keeps it (12-23): marks before and after the text,
    /// not a character shape.
    pub pen: Option<[u8; 3]>,
    pub metrics: Option<(BodyCharacterMetrics, BodyCharacterMetrics)>,
    pub effects: Option<(BodyCharacterEffects, BodyCharacterEffects)>,
    pub frame: Option<CharacterFrame>,
    /// 글자 크기 크게/작게: added to each run's own size (hundredths of a point).
    pub size_step: i32,
    /// 자간 넓게/좁게 and 장평 넓게/좁게: added to each run's own values (percent).
    pub spacing_step: i8,
    pub ratio_step: i8,
}

/// The paragraph settings to change, like [`CharacterChange`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParagraphChange {
    pub alignment: Option<ParagraphAlignment>,
    pub geometry: Option<(ParagraphGeometry, ParagraphGeometry)>,
    /// Added to each paragraph's own left margin, right margin and indent, in paragraph units.
    pub measure_step: (i32, i32, i32),
    /// 줄 간격, 글자에 따라 (%).
    pub line_spacing: Option<i32>,
    pub line_spacing_step: i32,
    pub breaking: Option<(ParagraphBreaking, ParagraphBreaking)>,
    pub options: Option<(ParagraphOptions, ParagraphOptions)>,
    pub frame: Option<ParagraphFrame>,
    pub tabs: Option<ParagraphTabs>,
    /// A paragraph style; a paragraph's direct settings stay, as applying one in the body leaves them.
    pub style: Option<u8>,
    pub head: Option<ParagraphHead>,
}

/// 문단 머리: what a paragraph starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParagraphHead {
    None,
    Outline(u8),
    /// A numbering the document defines (1-based) at a 0-based level.
    Number(u16, u8),
    /// A bullet the document defines (1-based).
    Bullet(u16),
}

/// The character shape of the text at a place.
#[derive(Clone, Debug, PartialEq)]
pub struct CharacterLook {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub script: BodyScript,
    pub size: i32,
    pub fonts: [u16; 7],
    pub color: [u8; 3],
    pub shade: [u8; 3],
    pub metrics: BodyCharacterMetrics,
    pub effects: BodyCharacterEffects,
    pub frame: CharacterFrame,
}

/// The paragraph shape at a place.
#[derive(Clone, Debug, PartialEq)]
pub struct ParagraphLook {
    pub alignment: ParagraphAlignment,
    pub geometry: ParagraphGeometry,
    pub line_spacing: i32,
    pub breaking: ParagraphBreaking,
    pub options: ParagraphOptions,
    pub frame: ParagraphFrame,
    pub tabs: ParagraphTabs,
    pub style: u8,
    pub head: ParagraphHead,
}

fn colour([red, green, blue]: [u8; 3]) -> u32 {
    u32::from_le_bytes([red, green, blue, 0])
}

/// A stored colour; "none" reads as white, as Hangul's colour boxes show it.
fn rgb(colour: u32) -> [u8; 3] {
    let [red, green, blue, high] = colour.to_le_bytes();
    if high == 0 { [red, green, blue] } else { [255, 255, 255] }
}

fn changed<T: PartialEq + Copy>(before: T, after: T) -> Option<T> {
    (before != after).then_some(after)
}

/// The settings of an array that differ between `before` and `after`, put over `own`.
fn merged<T: PartialEq + Copy, const N: usize>(own: [T; N], before: [T; N], after: [T; N]) -> [T; N] {
    std::array::from_fn(|index| if before[index] == after[index] { own[index] } else { after[index] })
}

/// The id (1-based) of the border fill the sides, 면 색 and 무늬 ask for, found or added.
fn border_fill_id(
    core: &mut DocumentCore, sides: [(u8, u8, [u8; 3]); 4], fill: Option<[u8; 3]>, pattern: (u8, [u8; 3]),
) -> Result<u16, EditDocumentError> {
    let mut borders = [BorderLine { line_type: BorderLineType::None, width: 0, color: 0 }; 4];
    for (line, (kind, width, ink)) in borders.iter_mut().zip(sides) {
        let line_type = super::paragraph_alignment::frame_line_kind(kind).filter(|_| width <= 15).ok_or(EditDocumentError::InvalidRange)?;
        if kind != 0 {
            *line = BorderLine { line_type, width, color: colour(ink) };
        }
    }
    if pattern.0 > 6 {
        return Err(EditDocumentError::InvalidRange);
    }
    let fill = if fill.is_none() && pattern.0 == 0 {
        Fill::default()
    } else {
        // 무늬 on no 면 색 keeps no face colour, as Hangul 2024 stores it (faceColor="none", 12-24).
        let pattern_type = if pattern.0 == 0 { -1 } else { i32::from(pattern.0) };
        Fill {
            fill_type: FillType::Solid,
            solid: Some(SolidFill {
                background_color: fill.map_or(0xFFFF_FFFF, colour), pattern_color: colour(pattern.1), pattern_type,
            }),
            ..Fill::default()
        }
    };
    let desired = BorderFill { borders, fill, ..BorderFill::default() };
    let info = &mut core.document_mut().doc_info;
    let same = |entry: &BorderFill| {
        let mut entry = entry.clone();
        entry.raw_data = None;
        entry == desired
    };
    let index = info.border_fills.iter().position(same).unwrap_or(info.border_fills.len());
    let id = u16::try_from(index + 1).map_err(|_| EditDocumentError::UnsupportedContent)?;
    if index == info.border_fills.len() {
        info.border_fills.push(desired);
        info.raw_stream_dirty = true;
    }
    Ok(id)
}

type Sides = [(u8, u8, [u8; 3]); 4];

fn read_fill(border: Option<&BorderFill>) -> (Sides, Option<[u8; 3]>, (u8, [u8; 3])) {
    let Some(border) = border else { return ([(0, 0, [0, 0, 0]); 4], None, (0, [0, 0, 0])) };
    let solid = border.fill.solid.filter(|_| border.fill.fill_type == FillType::Solid);
    let sides = border.borders.map(|line| match super::paragraph_alignment::frame_line_code(line.line_type) {
        Some(kind) if kind != 0 => (kind, line.width.min(15), rgb(line.color)),
        _ => (0, 0, [0, 0, 0]),
    });
    let fill = solid.filter(|solid| solid.background_color <= 0x00ff_ffff).map(|solid| rgb(solid.background_color));
    let pattern = solid.filter(|solid| (1..=6).contains(&solid.pattern_type))
        .map_or((0, [0, 0, 0]), |solid| (solid.pattern_type as u8, rgb(solid.pattern_color)));
    (sides, fill, pattern)
}

impl CharacterChange {
    /// Whether nothing is asked for.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn valid(&self) -> bool {
        let metrics = self.metrics.is_none_or(|(_, after)| {
            after.ratios.iter().all(|value| (50..=200).contains(value))
                && after.spacings.iter().all(|value| (-50..=50).contains(value))
                && after.relative_sizes.iter().all(|value| (10..=250).contains(value))
                && after.offsets.iter().all(|value| (-100..=100).contains(value))
        });
        let effects = self.effects.is_none_or(|(_, after)| {
            after.outline <= 6 && after.shadow <= 2 && after.underline_shape <= 12 && after.strike_shape <= 12
                && after.emphasis <= 6 && !(after.emboss && after.engrave)
        });
        let names = self.new_fonts.iter().flatten()
            .all(|name| !name.trim().is_empty() && name.len() <= 512 && !name.chars().any(char::is_control));
        names && metrics && effects && self.size.is_none_or(|size| (100..=409_600).contains(&size))
    }

    /// Whether the change can move line breaks or line heights.
    fn reflows(&self) -> bool {
        self.size.is_some() || self.fonts.iter().any(Option::is_some) || self.new_fonts.iter().any(Option::is_some) || self.metrics.is_some() || self.script.is_some()
            || self.size_step != 0 || self.spacing_step != 0 || self.ratio_step != 0
    }

    fn mods(&self, own: &CharShape, frame: Option<u16>) -> CharShapeMods {
        let mut mods = CharShapeMods {
            bold: self.bold,
            italic: self.italic,
            strikethrough: self.strike,
            superscript: self.script.map(|script| script == BodyScript::Superscript),
            subscript: self.script.map(|script| script == BodyScript::Subscript),
            text_color: self.color.map(colour),
            // White is how the body edit takes a shade away too; a run that has none stays as it
            // is, so taking 형광펜 off plain text makes no new shape (as in Hangul 2024, 12-23).
            shade_color: self.shade
                .filter(|shade| *shade != [255, 255, 255] || ::rhwp::model::color::char_shade(own.shade_color).is_some())
                .map(colour),
            border_fill_id: frame,
            ..CharShapeMods::default()
        };
        match self.underline {
            Some(true) if own.underline_type == UnderlineType::None => {
                mods.underline_type = Some(UnderlineType::Bottom);
                mods.underline_shape = Some(0);
                mods.underline_color = Some(0);
            }
            Some(false) => mods.underline_type = Some(UnderlineType::None),
            _ => {}
        }
        let size = self.size.unwrap_or(own.base_size).saturating_add(self.size_step).clamp(100, 409_600);
        if self.size.is_some() || self.size_step != 0 {
            mods.base_size = changed(own.base_size, size);
        }
        let fonts: [u16; 7] = std::array::from_fn(|slot| self.fonts[slot].unwrap_or(own.font_ids[slot]));
        mods.font_ids = changed(own.font_ids, fonts);
        let (mut ratios, mut spacings) = (own.ratios, own.spacings);
        if let Some((before, after)) = self.metrics {
            ratios = merged(ratios, before.ratios, after.ratios);
            spacings = merged(spacings, before.spacings, after.spacings);
            mods.relative_sizes = changed(own.relative_sizes, merged(own.relative_sizes, before.relative_sizes, after.relative_sizes));
            mods.char_offsets = changed(own.char_offsets, merged(own.char_offsets, before.offsets, after.offsets));
        }
        if self.ratio_step != 0 {
            ratios = ratios.map(|ratio| (i16::from(ratio) + i16::from(self.ratio_step)).clamp(50, 200) as u8);
        }
        if self.spacing_step != 0 {
            spacings = spacings.map(|spacing| (i16::from(spacing) + i16::from(self.spacing_step)).clamp(-50, 50) as i8);
        }
        mods.ratios = changed(own.ratios, ratios);
        mods.spacings = changed(own.spacings, spacings);
        if let Some((before, after)) = self.effects {
            mods.outline_type = changed(before.outline, after.outline);
            mods.shadow_type = changed(before.shadow, after.shadow);
            mods.shadow_offset_x = changed(before.shadow_x, after.shadow_x);
            mods.shadow_offset_y = changed(before.shadow_y, after.shadow_y);
            mods.shadow_color = changed(before.shadow_color, after.shadow_color).map(colour);
            mods.underline_shape = changed(before.underline_shape, after.underline_shape).or(mods.underline_shape);
            mods.underline_color = changed(before.underline_color, after.underline_color).map(colour).or(mods.underline_color);
            mods.strike_shape = changed(before.strike_shape, after.strike_shape);
            mods.strike_color = changed(before.strike_color, after.strike_color).map(colour);
            mods.emphasis_dot = changed(before.emphasis, after.emphasis);
            mods.kerning = changed(before.kerning, after.kerning);
            mods.emboss = changed(before.emboss, after.emboss);
            mods.engrave = changed(before.engrave, after.engrave);
            // 밑줄 위치: a line that is there, or is being put on, moves above or below the text.
            let lined = self.underline.unwrap_or(own.underline_type != UnderlineType::None);
            if lined && (before.underline_top != after.underline_top || (after.underline_top && self.underline == Some(true))) {
                mods.underline_type = Some(if after.underline_top { UnderlineType::Top } else { UnderlineType::Bottom });
            }
        }
        mods
    }
}

impl ParagraphChange {
    /// Whether nothing is asked for.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn valid(&self) -> bool {
        self.line_spacing.is_none_or(|percent| (0..=500).contains(&percent))
            && self.breaking.is_none_or(|(_, after)| after.english <= 2 && (25..=100).contains(&after.minimum_space))
            && self.options.is_none_or(|(_, after)| after.vertical_align <= 3)
            && self.frame.is_none_or(|frame| frame.spacing.iter().all(|value| *value <= 5669))
            && self.tabs.as_ref().is_none_or(|tabs| {
                tabs.stops.len() <= 32
                    && tabs.stops.iter().all(|stop| (1..=283_465).contains(&stop.position) && stop.alignment <= 3 && stop.leader <= 3)
                    && tabs.stops.windows(2).all(|pair| pair[0].position < pair[1].position)
            })
    }

    /// `own` with the asked settings; `frame` and `tab` are the ids of the 테두리/배경 and tab
    /// definition the request asks for.
    fn apply(&self, own: &ParaShape, frame: Option<u16>, tab: Option<u16>) -> ParaShape {
        let mut mods = ParaShapeMods { tab_def_id: tab, border_fill_id: frame, ..ParaShapeMods::default() };
        mods.alignment = self.alignment.map(native_alignment);
        if let Some((before, after)) = self.geometry {
            mods.margin_left = changed(before.margin_left, after.margin_left);
            mods.margin_right = changed(before.margin_right, after.margin_right);
            mods.indent = changed(before.indent, after.indent);
            mods.spacing_before = changed(before.spacing_before, after.spacing_before);
            mods.spacing_after = changed(before.spacing_after, after.spacing_after);
        }
        const LIMIT: i32 = 999 * 200;
        let (left, right, indent) = self.measure_step;
        if left != 0 {
            mods.margin_left = Some((mods.margin_left.unwrap_or(own.margin_left) + left).clamp(-LIMIT, LIMIT));
        }
        if right != 0 {
            mods.margin_right = Some((mods.margin_right.unwrap_or(own.margin_right) + right).clamp(-LIMIT, LIMIT));
        }
        if indent != 0 {
            mods.indent = Some((mods.indent.unwrap_or(own.indent) + indent).clamp(-LIMIT, LIMIT));
        }
        if let Some(frame) = self.frame {
            mods.border_spacing = Some(frame.spacing.map(|value| value as i16));
            mods.border_connect = Some(frame.connect);
            mods.border_ignore_margin = Some(frame.ignore_margin);
        }
        if let Some((before, after)) = self.options {
            mods.widow_orphan = changed(before.widow_orphan, after.widow_orphan);
            mods.keep_with_next = changed(before.keep_with_next, after.keep_with_next);
            mods.keep_lines = changed(before.keep_lines, after.keep_lines);
            mods.page_break_before = changed(before.page_break_before, after.page_break_before);
            mods.font_line_height = changed(before.font_line_height, after.font_line_height);
            mods.single_line = changed(before.single_line, after.single_line);
            mods.auto_space_kr_en = changed(before.auto_space_korean_english, after.auto_space_korean_english);
            mods.auto_space_kr_num = changed(before.auto_space_korean_number, after.auto_space_korean_number);
            mods.vertical_align = changed(before.vertical_align, after.vertical_align);
        }
        if let Some(head) = self.head {
            let (kind, id, level) = match head {
                ParagraphHead::None => (HeadType::None, 0, 0),
                ParagraphHead::Outline(level) => (HeadType::Outline, 0, level),
                ParagraphHead::Number(id, level) => (HeadType::Number, id, level),
                ParagraphHead::Bullet(id) => (HeadType::Bullet, id, 0),
            };
            mods.head_type = Some(kind);
            mods.numbering_id = Some(id);
            mods.para_level = Some(level);
        }
        let mut shape = mods.apply_to(own);
        let steps = self.line_spacing_step != 0 && own.line_spacing_type == LineSpacingType::Percent;
        if let Some(percent) = self.line_spacing.or(steps.then_some(own.line_spacing)) {
            let percent = (percent + self.line_spacing_step).clamp(0, 500);
            shape.line_spacing = percent;
            shape.line_spacing_v2 = percent as u32;
            shape.line_spacing_type = LineSpacingType::Percent;
            shape.attr1 &= !0x3;
            shape.attr3 &= !0xf;
        }
        if let Some((before, after)) = self.breaking {
            let mut set = |mask: u32, bits: u32| shape.attr1 = (shape.attr1 & !mask) | bits;
            if before.english != after.english {
                set(0x03 << 5, u32::from(after.english) << 5);
            }
            if before.korean_by_word != after.korean_by_word {
                set(1 << 7, u32::from(!after.korean_by_word) << 7);
            }
            if before.grid != after.grid {
                set(1 << 8, u32::from(after.grid) << 8);
            }
            if before.minimum_space != after.minimum_space {
                set(0x7f << 9, u32::from(100 - after.minimum_space) << 9);
            }
            if before.english != after.english && shape.break_latin_word.is_some() {
                shape.break_latin_word = Some(["KEEP_WORD", "HYPHENATION", "BREAK_WORD"][usize::from(after.english)].to_owned());
            }
        }
        shape
    }
}

pub(super) fn native_alignment(alignment: ParagraphAlignment) -> Alignment {
    match alignment {
        ParagraphAlignment::Justify => Alignment::Justify,
        ParagraphAlignment::Left => Alignment::Left,
        ParagraphAlignment::Right => Alignment::Right,
        ParagraphAlignment::Center => Alignment::Center,
        ParagraphAlignment::Distribute => Alignment::Distribute,
        ParagraphAlignment::Split => Alignment::Split,
    }
}

/// Whether going from `before` to `after` can move line breaks, line heights or gaps.
fn paragraph_reflows(before: &ParaShape, after: &ParaShape) -> bool {
    const BREAKING: u32 = (0x03 << 5) | (1 << 7) | (1 << 8) | (0x7f << 9) | (1 << 22) | (0x03 << 20);
    (before.margin_left, before.margin_right, before.indent, before.spacing_before, before.spacing_after)
        != (after.margin_left, after.margin_right, after.indent, after.spacing_before, after.spacing_after)
        || before.line_spacing != after.line_spacing || before.line_spacing_type != after.line_spacing_type
        || (before.attr1 ^ after.attr1) & BREAKING != 0 || (before.attr2 ^ after.attr2) & 0x33 != 0
        || before.break_latin_word != after.break_latin_word || before.tab_def_id != after.tab_def_id
        || before.head_type != after.head_type || before.numbering_id != after.numbering_id || before.para_level != after.para_level
        || before.border_spacing != after.border_spacing || before.border_fill_id != after.border_fill_id
}

/// Character offsets of a byte range.
fn character_range(paragraph: &Paragraph, bytes: &Range<usize>) -> Result<Range<usize>, EditDocumentError> {
    let (Some(before), Some(selected)) = (paragraph.text.get(..bytes.start), paragraph.text.get(bytes.clone())) else {
        return Err(EditDocumentError::InvalidRange);
    };
    let start = before.chars().count();
    Ok(start..start + selected.chars().count())
}

/// Adds every paragraph of `cells` of the table `control` under `holder`, whole.
fn whole_cells(holder: &Place, control: usize, table: &Table, cells: &[usize], out: &mut Vec<(Place, Range<usize>)>) {
    for &cell in cells {
        for (index, paragraph) in table.cells[cell].paragraphs.iter().enumerate() {
            out.push((holder.child((control, cell, index)), 0..paragraph.text.len()));
        }
    }
}

impl EngineDocument {
    fn cell_place(&self, at: crate::CellParagraph) -> Result<Place, EditDocumentError> {
        let missing = EditDocumentError::ParagraphNotFound;
        let table = body_table(&self.core, at.table).ok_or(missing)?;
        let cell = table.cell_index_at(at.row, at.column).ok_or(missing)?;
        Ok(Place::Body(at.table.anchor).child((at.table.control, cell, at.paragraph)))
    }

    /// Every paragraph `target` reaches, with the bytes taken. The tables and boxes a body or cell
    /// block holds are not part of it.
    pub(crate) fn format_places(&self, target: &FormatTarget) -> Result<Vec<(Place, Range<usize>)>, EditDocumentError> {
        let missing = EditDocumentError::ParagraphNotFound;
        let core = &self.core;
        let length = |place: &Place| place_paragraph(core, place).map(|paragraph| paragraph.text.len()).ok_or(missing);
        let mut out = Vec::new();
        match target {
            FormatTarget::Places(places) => {
                for (place, bytes) in places {
                    // A story box counts its 조판 부호 as letters; a range past the text ends with it.
                    let text = &place_paragraph(core, place).ok_or(missing)?.text;
                    let edge = |byte: usize| (0..=byte.min(text.len())).rev().find(|at| text.is_char_boundary(*at)).unwrap_or(0);
                    out.push((place.clone(), edge(bytes.start)..edge(bytes.end)));
                }
            }
            FormatTarget::Body { start, end } => {
                let order = |at: &TextPosition| (at.paragraph.section, at.paragraph.paragraph, at.byte);
                let (start, end) = if order(start) <= order(end) { (start, end) } else { (end, start) };
                for section in start.paragraph.section..=end.paragraph.section {
                    let count = core.document().sections.get(section).ok_or(missing)?.paragraphs.len();
                    let first = if section == start.paragraph.section { start.paragraph.paragraph } else { 0 };
                    let last = if section == end.paragraph.section { end.paragraph.paragraph } else { count.saturating_sub(1) };
                    for paragraph in first..=last {
                        let at = BodyParagraph { section, paragraph };
                        let place = Place::Body(at);
                        let from = if at == start.paragraph { start.byte } else { 0 };
                        let to = if at == end.paragraph { end.byte } else { length(&place)? };
                        // A block ending at a paragraph's start does not reach into it.
                        if to == 0 && at == end.paragraph && at != start.paragraph {
                            continue;
                        }
                        out.push((place, from..to));
                    }
                }
            }
            FormatTarget::Cell(CellConversionSpan::Text(range)) => out.push((self.cell_place(range.paragraph)?, range.bytes.clone())),
            FormatTarget::Cell(CellConversionSpan::Paragraphs { start, end }) => {
                for index in start.paragraph.paragraph..=end.paragraph.paragraph {
                    let place = self.cell_place(crate::CellParagraph { paragraph: index, ..start.paragraph })?;
                    let from = if index == start.paragraph.paragraph { start.byte } else { 0 };
                    let to = if index == end.paragraph.paragraph { end.byte } else { length(&place)? };
                    out.push((place, from..to));
                }
            }
            FormatTarget::Cell(CellConversionSpan::Block { table, first, last }) => {
                let source = body_table(core, *table).ok_or(missing)?;
                whole_cells(&Place::Body(table.anchor), table.control, source, &block_cells(source, *first, *last)?, &mut out);
            }
            FormatTarget::Cell(CellConversionSpan::NestedText(range)) => {
                out.push((nested_place(core, &range.address)?, range.bytes.clone()));
            }
            FormatTarget::Cell(CellConversionSpan::NestedBlock { cell, last }) => {
                let (step, owners) = cell.path.split_last().ok_or(EditDocumentError::InvalidRange)?;
                let holder = nested_place(core, &crate::NestedCellAddress { anchor: cell.anchor, path: owners.to_vec() })?;
                let host = place_paragraph(core, &holder).ok_or(missing)?;
                let Some(Control::Table(source)) = host.controls.get(step.control) else { return Err(missing) };
                whole_cells(&holder, step.control, source, &block_cells(source, (step.row, step.column), *last)?, &mut out);
            }
        }
        if out.is_empty() { Err(EditDocumentError::InvalidRange) } else { Ok(out) }
    }

    /// The character shape where `target` starts: that of the letter there, or of the last one at
    /// a paragraph's end, as the body's reads give it.
    pub(crate) fn character_look(&self, target: &FormatTarget) -> Result<CharacterLook, EditDocumentError> {
        let places = self.format_places(target)?;
        // A block across paragraphs opens on the first text it holds.
        let first = places.iter().position(|(_, bytes)| !bytes.is_empty()).unwrap_or(0);
        let (place, bytes) = places.into_iter().nth(first).ok_or(EditDocumentError::InvalidRange)?;
        let paragraph = place_paragraph(&self.core, &place).ok_or(EditDocumentError::ParagraphNotFound)?;
        let before = paragraph.text.get(..bytes.start).ok_or(EditDocumentError::InvalidRange)?;
        let scalar = before.chars().count().saturating_sub(usize::from(bytes.start == paragraph.text.len()));
        let info = &self.core.document().doc_info;
        let id = paragraph.char_shape_id_at(scalar).unwrap_or(0);
        let shape = info.char_shapes.get(id as usize).ok_or(EditDocumentError::UnsupportedContent)?;
        let border = shape.border_fill_id.checked_sub(1).and_then(|index| info.border_fills.get(usize::from(index)));
        let (sides, fill, pattern) = read_fill(border);
        Ok(CharacterLook {
            bold: shape.bold,
            italic: shape.italic,
            underline: shape.underline_type != UnderlineType::None,
            strike: shape.strikethrough,
            script: if shape.superscript {
                BodyScript::Superscript
            } else if shape.subscript {
                BodyScript::Subscript
            } else {
                BodyScript::Normal
            },
            size: shape.base_size,
            fonts: shape.font_ids,
            color: if shape.text_color >> 24 == 0 { rgb(shape.text_color) } else { [0, 0, 0] },
            shade: rgb(shape.shade_color),
            metrics: BodyCharacterMetrics {
                ratios: shape.ratios, spacings: shape.spacings, relative_sizes: shape.relative_sizes, offsets: shape.char_offsets,
            },
            effects: super::body_effects::read_effects(shape),
            frame: CharacterFrame { sides, fill, pattern },
        })
    }

    /// The paragraph shape where `target` starts.
    pub(crate) fn paragraph_look(&self, target: &FormatTarget) -> Result<ParagraphLook, EditDocumentError> {
        let place = self.format_places(target)?.swap_remove(0).0;
        let paragraph = place_paragraph(&self.core, &place).ok_or(EditDocumentError::ParagraphNotFound)?;
        let info = &self.core.document().doc_info;
        let shape = info.para_shapes.get(usize::from(paragraph.para_shape_id)).ok_or(EditDocumentError::UnsupportedContent)?;
        let bit = |value: u32, index: u32| (value >> index) & 1 == 1;
        let border = shape.border_fill_id.checked_sub(1).and_then(|index| info.border_fills.get(usize::from(index)));
        let (sides, fill, pattern) = read_fill(border);
        let tabs = info.tab_defs.get(usize::from(shape.tab_def_id)).map_or_else(ParagraphTabs::default, |tab| ParagraphTabs {
            stops: tab.tabs.iter().map(|item| crate::ParagraphTabStop {
                position: item.position, alignment: item.tab_type, leader: item.fill_type,
            }).collect(),
            auto_left: tab.auto_tab_left,
            auto_right: tab.auto_tab_right,
        });
        Ok(ParagraphLook {
            alignment: match shape.alignment {
                Alignment::Justify => ParagraphAlignment::Justify,
                Alignment::Left => ParagraphAlignment::Left,
                Alignment::Right => ParagraphAlignment::Right,
                Alignment::Center => ParagraphAlignment::Center,
                Alignment::Distribute => ParagraphAlignment::Distribute,
                Alignment::Split => ParagraphAlignment::Split,
            },
            geometry: ParagraphGeometry {
                margin_left: shape.margin_left, margin_right: shape.margin_right, indent: shape.indent,
                spacing_before: shape.spacing_before, spacing_after: shape.spacing_after,
            },
            line_spacing: if shape.line_spacing_type == LineSpacingType::Percent { shape.line_spacing } else { 160 },
            breaking: ParagraphBreaking {
                korean_by_word: !bit(shape.attr1, 7),
                english: match shape.break_latin_word.as_deref() {
                    Some("HYPHENATION") => 1,
                    Some("BREAK_WORD") => 2,
                    Some(_) => 0,
                    None => ((shape.attr1 >> 5) & 0x03).min(2) as u8,
                },
                minimum_space: 100 - (((shape.attr1 >> 9) & 0x7f).min(75) as u8),
                grid: bit(shape.attr1, 8),
            },
            options: ParagraphOptions {
                kind: ((shape.attr1 >> 23) & 0x03) as u8,
                level: shape.para_level,
                widow_orphan: bit(shape.attr1, 16),
                keep_with_next: bit(shape.attr1, 17),
                keep_lines: bit(shape.attr1, 18),
                page_break_before: bit(shape.attr1, 19),
                vertical_align: ((shape.attr1 >> 20) & 0x03) as u8,
                font_line_height: bit(shape.attr1, 22),
                single_line: shape.attr2 & 0x03 == 1,
                auto_space_korean_english: bit(shape.attr2, 4),
                auto_space_korean_number: bit(shape.attr2, 5),
            },
            frame: ParagraphFrame {
                sides, fill, pattern,
                spacing: shape.border_spacing.map(|value| value.max(0) as u16),
                connect: bit(shape.attr1, 28),
                ignore_margin: bit(shape.attr1, 29),
            },
            tabs,
            style: paragraph.style_id,
            head: match shape.head_type {
                HeadType::None => ParagraphHead::None,
                HeadType::Outline => ParagraphHead::Outline(shape.para_level),
                HeadType::Number => ParagraphHead::Number(shape.numbering_id, shape.para_level),
                HeadType::Bullet => ParagraphHead::Bullet(shape.numbering_id),
            },
        })
    }

    /// Changes the shapes of everything `target` reaches, as one edit; false when nothing was
    /// left to change. A caret changes its paragraph's settings, and the character settings only
    /// of an empty paragraph (the shape its first typing gets).
    pub(crate) fn change_format(
        &mut self, target: &FormatTarget, characters: &CharacterChange, paragraphs: &ParagraphChange,
    ) -> Result<bool, EditDocumentError> {
        self.change_format_with(target, characters, paragraphs, |_| Ok(None))
    }

    /// [`Self::change_format`] after `prepare` added what the request needs to the document (a new
    /// numbering or bullet); the 문단 머리 it returns is put on the paragraphs.
    pub(super) fn change_format_with(
        &mut self, target: &FormatTarget, characters: &CharacterChange, paragraphs: &ParagraphChange,
        prepare: impl FnOnce(&mut DocumentCore) -> Result<Option<ParagraphHead>, EditDocumentError>,
    ) -> Result<bool, EditDocumentError> {
        if !characters.valid() || !paragraphs.valid() {
            return Err(EditDocumentError::InvalidRange);
        }
        let document = self.core.document();
        if document.header.distribution || document.header.encrypted {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let info = &document.doc_info;
        let known_style = |id: u8| info.styles.get(usize::from(id)).is_some_and(|style| {
            style.style_type == 0 && usize::from(style.para_shape_id) < info.para_shapes.len()
                && usize::from(style.char_shape_id) < info.char_shapes.len()
        });
        let known_head = match paragraphs.head {
            Some(ParagraphHead::Number(id, level)) => id.checked_sub(1).and_then(|index| info.numberings.get(usize::from(index)))
                .is_some_and(|definition| definition.level(usize::from(level)).is_some()),
            Some(ParagraphHead::Bullet(id)) => id != 0 && usize::from(id) <= info.bullets.len(),
            Some(ParagraphHead::Outline(level)) => level <= 9,
            Some(ParagraphHead::None) | None => true,
        };
        if !known_head || paragraphs.style.is_some_and(|id| !known_style(id)) {
            return Err(EditDocumentError::InvalidRange);
        }
        let mut ranges = Vec::new();
        for (place, bytes) in self.format_places(target)? {
            let paragraph = place_paragraph(&self.core, &place).ok_or(EditDocumentError::ParagraphNotFound)?;
            let range = character_range(paragraph, &bytes)?;
            ranges.push((place, range, paragraph.text.clone()));
        }
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            let mut paragraphs = paragraphs.clone();
            let characters = &with_declared_fonts(core, characters)?;
            if let Some(head) = prepare(core)? {
                paragraphs.head = Some(head);
            }
            let resources = Resources {
                character_frame: characters.frame.map(|frame| border_fill_id(core, frame.sides, frame.fill, frame.pattern)).transpose()?,
                paragraph_frame: paragraphs.frame.map(|frame| border_fill_id(core, frame.sides, frame.fill, frame.pattern)).transpose()?,
                tab: paragraphs.tabs.as_ref().map(|tabs| tab_definition(core, tabs)),
            };
            let mut body: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
            let mut painted: BTreeSet<usize> = BTreeSet::new();
            let mut stories: Vec<(&Place, bool)> = Vec::new();
            for (place, range, _) in &ranges {
                let (changed, reflows) = change_place(core, place, range.clone(), characters, &paragraphs, &resources)?;
                match place {
                    _ if !changed => {}
                    Place::Body(at) if reflows => {
                        body.entry(at.section).or_default().insert(at.paragraph);
                    }
                    Place::Body(at) => {
                        painted.insert(at.section);
                    }
                    place => stories.push((place, reflows)),
                }
            }
            if body.is_empty() && painted.is_empty() && stories.is_empty() {
                return Ok(false);
            }
            if !stories.is_empty() {
                core.begin_batch_native().map_err(|_| failed)?;
                let update = stories.iter().try_for_each(|(place, reflows)| relayout_story(core, place, *reflows));
                let end = core.end_batch_native().map_err(|_| failed);
                update.and(end.map(|_| ()))?;
            }
            for section in painted.iter().filter(|section| !body.contains_key(section)) {
                // No setting to change: the section is only drawn again with its new shapes.
                core.apply_char_format_native(*section, 0, usize::MAX, usize::MAX, "{}").map_err(|_| failed)?;
            }
            for (section, paragraphs) in &body {
                let paragraphs: Vec<usize> = paragraphs.iter().copied().collect();
                core.relayout_formatted_body_paragraphs_native(*section, &paragraphs);
            }
            for (place, _, text) in &ranges {
                if place_paragraph(core, place).is_none_or(|paragraph| paragraph.text != *text) {
                    return Err(failed);
                }
            }
            Ok(true)
        })
    }
}

/// The ids of the 테두리/배경 and tab definition a request asks for.
struct Resources {
    character_frame: Option<u16>,
    paragraph_frame: Option<u16>,
    tab: Option<u16>,
}

/// `change` with the faces it names as the document's font numbers, each declared where it was not.
fn with_declared_fonts(core: &mut DocumentCore, change: &CharacterChange) -> Result<CharacterChange, EditDocumentError> {
    use ::rhwp::model::style::{Font, FontTypeOrigin};
    let mut change = change.clone();
    for language in 0..7 {
        let Some(name) = change.new_fonts[language].take() else { continue };
        let info = &mut core.document_mut().doc_info;
        let faces = info.font_faces.get_mut(language).ok_or(EditDocumentError::UnsupportedContent)?;
        let index = faces.iter().position(|face| face.name == name).unwrap_or(faces.len());
        if index == faces.len() {
            faces.push(Font { name, alt_type: 1, hwpx_type_origin: Some(FontTypeOrigin::TrueType), ..Font::default() });
            info.raw_stream_dirty = true;
        }
        change.fonts[language] = Some(u16::try_from(index).map_err(|_| EditDocumentError::UnsupportedContent)?);
    }
    Ok(change)
}

fn tab_definition(core: &mut DocumentCore, tabs: &ParagraphTabs) -> u16 {
    core.document_mut().find_or_create_tab_def(TabDef {
        raw_data: None,
        attr: u32::from(tabs.auto_left) | (u32::from(tabs.auto_right) << 1),
        tabs: tabs.stops.iter().map(|stop| TabItem { position: stop.position, tab_type: stop.alignment, fill_type: stop.leader }).collect(),
        auto_tab_left: tabs.auto_left,
        auto_tab_right: tabs.auto_right,
    })
}

/// Puts the asked shapes on one paragraph; whether it changed and whether its lines can move.
fn change_place(
    core: &mut DocumentCore, place: &Place, range: Range<usize>, characters: &CharacterChange, paragraphs: &ParagraphChange,
    resources: &Resources,
) -> Result<(bool, bool), EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    let (mut changed, mut reflows) = (false, false);
    if let Some(id) = paragraphs.style {
        changed = change_style(core, place, id)?;
        reflows = changed;
    }
    let settings = ParagraphChange { style: None, ..paragraphs.clone() };
    if !settings.is_empty() {
        let unsupported = EditDocumentError::UnsupportedContent;
        let id = place_paragraph(core, place).ok_or(missing)?.para_shape_id;
        let own = core.document().doc_info.para_shapes.get(usize::from(id)).ok_or(unsupported)?.clone();
        let mut desired = settings.apply(&own, resources.paragraph_frame, resources.tab);
        desired.raw_data.clone_from(&own.raw_data);
        if desired != own {
            desired.raw_data = None;
            reflows |= paragraph_reflows(&own, &desired);
            let info = &mut core.document_mut().doc_info;
            let index = info.para_shapes.iter().position(|shape| *shape == desired).unwrap_or(info.para_shapes.len());
            let new = u16::try_from(index).map_err(|_| unsupported)?;
            if index == info.para_shapes.len() {
                info.para_shapes.push(desired);
                info.raw_stream_dirty = true;
            }
            place_paragraph_mut(core, place).ok_or(missing)?.para_shape_id = new;
            changed = true;
        }
    }
    if characters.shade == Some([255, 255, 255]) {
        changed |= remove_pen_marks(core, place, &range);
    }
    if let Some(colour) = characters.pen {
        changed |= add_pen_marks(core, place, &range, colour);
    }
    let characters = &CharacterChange { pen: None, ..characters.clone() };
    if !characters.is_empty() && change_characters(core, place, range, characters, resources.character_frame)? {
        changed = true;
        reflows |= characters.reflows();
    }
    Ok((changed, reflows))
}

/// Gives a paragraph style `id`, keeping the direct settings of its paragraph and runs.
fn change_style(core: &mut DocumentCore, place: &Place, id: u8) -> Result<bool, EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    let shapes = |core: &DocumentCore, id: u8| core.document().doc_info.styles.get(usize::from(id))
        .map(|style| (style.para_shape_id, u32::from(style.char_shape_id)));
    let current = place_paragraph(core, place).ok_or(missing)?.style_id;
    if current == id {
        return Ok(false);
    }
    let previous = shapes(core, current);
    let (para_shape, char_shape) = shapes(core, id).ok_or(EditDocumentError::InvalidRange)?;
    let paragraph = place_paragraph_mut(core, place).ok_or(missing)?;
    paragraph.style_id = id;
    match previous {
        Some((old_para, old_char)) => {
            if paragraph.para_shape_id == old_para {
                paragraph.para_shape_id = para_shape;
            }
            paragraph.replace_style_char_shape_preserving_overrides(old_char, char_shape);
        }
        None => {
            paragraph.para_shape_id = para_shape;
            paragraph.set_single_char_shape(char_shape);
        }
    }
    Ok(true)
}

/// Changes each run of `range` from its own shape; an empty paragraph takes the change whole.
fn change_characters(
    core: &mut DocumentCore, place: &Place, range: Range<usize>, characters: &CharacterChange, frame: Option<u16>,
) -> Result<bool, EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    let paragraph = place_paragraph(core, place).ok_or(missing)?;
    let empty = paragraph.text.is_empty();
    if range.is_empty() && !empty {
        return Ok(false);
    }
    let range = if empty { 0..1 } else { range };
    let ids: Vec<u32> = range.clone().map(|at| paragraph.char_shape_id_at(at).unwrap_or(0)).collect();
    let mut mapped: HashMap<u32, u32> = HashMap::new();
    for &id in &ids {
        if mapped.contains_key(&id) {
            continue;
        }
        let own = core.document().doc_info.char_shapes.get(id as usize).ok_or(EditDocumentError::UnsupportedContent)?.clone();
        let mods = characters.mods(&own, frame);
        let mut after = mods.apply_to(&own);
        after.raw_data.clone_from(&own.raw_data);
        let new = if after == own { id } else { core.document_mut().find_or_create_char_shape(id, &mods) };
        mapped.insert(id, new);
    }
    if mapped.iter().all(|(old, new)| old == new) {
        return Ok(false);
    }
    let paragraph = place_paragraph_mut(core, place).ok_or(missing)?;
    let mut from = 0;
    for offset in 0..ids.len() {
        if ids.get(offset + 1) != Some(&ids[offset]) {
            if mapped[&ids[offset]] != ids[offset] {
                paragraph.apply_char_shape_range(range.start + from, range.start + offset + 1, mapped[&ids[offset]]);
            }
            from = offset + 1;
        }
    }
    Ok(true)
}

/// Draws a paragraph outside the body again, and lays it out again when its lines can move.
pub(super) fn relayout_story(core: &mut DocumentCore, place: &Place, reflows: bool) -> Result<(), EditDocumentError> {
    let failed = EditDocumentError::EditFailed;
    let paragraph = place_paragraph(core, place).ok_or(EditDocumentError::ParagraphNotFound)?;
    let (shape, para_shape) = (paragraph.char_shape_id_at(0).unwrap_or(0), paragraph.para_shape_id);
    match place {
        Place::Body(_) => return Err(failed),
        Place::Story { anchor, path } if reflows => {
            if let [(control, cell, index)] = path[..] {
                core.set_cell_para_shape_id_native(anchor.section, anchor.paragraph, control, cell, index, para_shape).map_err(|_| failed)?;
            }
            core.set_char_shape_id_in_cell_by_path(anchor.section, anchor.paragraph, path, 0, 1, shape)
        }
        Place::Story { anchor, path } =>
            core.apply_char_format_in_cell_by_path(anchor.section, anchor.paragraph, path, usize::MAX, usize::MAX, "{}"),
        Place::Attached { anchor, control, paragraph } => relayout_attached(core, *anchor, *control, *paragraph, 0),
    }.map(|_| ()).map_err(|_| failed)
}

/// 형광펜 지우기 on one paragraph: Hangul's own 형광펜 marks (HWP range tags of kind 2, HWPX
/// `hp:markpenBegin`/`End`) that touch `range` go away; a shade goes with the shape change.
/// Puts 형광펜 marks of `colour` around `range`, in place of any that reach into it.
fn add_pen_marks(core: &mut DocumentCore, place: &Place, range: &Range<usize>, colour: [u8; 3]) -> bool {
    use ::rhwp::model::paragraph::MarkpenMark;
    if range.is_empty() {
        return false;
    }
    remove_pen_marks(core, place, range);
    let Some(paragraph) = place_paragraph_mut(core, place) else { return false };
    let [red, green, blue] = colour;
    paragraph.markpen_marks.push(MarkpenMark { char_idx: range.start, color: Some(format!("#{red:02X}{green:02X}{blue:02X}")), utf16_pos: None });
    paragraph.markpen_marks.push(MarkpenMark { char_idx: range.end, color: None, utf16_pos: None });
    // A mark that closes at a place stands before one that opens there.
    paragraph.markpen_marks.sort_by_key(|mark| (mark.char_idx, mark.color.is_some()));
    true
}

fn remove_pen_marks(core: &mut DocumentCore, place: &Place, range: &Range<usize>) -> bool {
    let Some(paragraph) = place_paragraph_mut(core, place) else { return false };
    if paragraph.range_tags.is_empty() && paragraph.markpen_marks.is_empty() {
        return false;
    }
    let units = |scalar: usize| paragraph.char_offsets.get(scalar).copied().unwrap_or(u32::MAX);
    let (from, to) = (units(range.start), units(range.end));
    let before = (paragraph.range_tags.len(), paragraph.markpen_marks.len());
    paragraph.range_tags.retain(|tag| tag.tag >> 24 != 2 || tag.start >= to || tag.end <= from);
    let mut kept = Vec::new();
    let mut marks = std::mem::take(&mut paragraph.markpen_marks).into_iter().peekable();
    while let Some(open) = marks.next() {
        let close = if open.color.is_some() { marks.next_if(|mark| mark.color.is_none()) } else { None };
        let end = close.as_ref().map_or(usize::MAX, |mark| mark.char_idx);
        if open.color.is_none() || open.char_idx >= range.end || end <= range.start {
            kept.push(open);
            kept.extend(close);
        }
    }
    paragraph.markpen_marks = kept;
    before != (paragraph.range_tags.len(), paragraph.markpen_marks.len())
}

impl EngineDocument {
    /// Every run of highlighted text, shaded or under Hangul's 형광펜, in the body and in the cells
    /// of body tables, in text order.
    pub(crate) fn highlighted_runs(&self) -> Vec<(crate::DocumentSourceLocation, Range<usize>)> {
        use crate::DocumentSourceLocation::{Body, Cell};
        let document = self.core.document();
        let shaded: Vec<bool> = document.doc_info.char_shapes.iter()
            .map(|shape| shape.shade_color >> 24 == 0 && shape.shade_color != 0x00ff_ffff).collect();
        let mut out = Vec::new();
        let mut scan = |location: crate::DocumentSourceLocation, paragraph: &Paragraph| {
            let mut open: Option<usize> = None;
            let mut pens: Vec<(usize, usize)> = Vec::new();
            for mark in &paragraph.markpen_marks {
                if mark.color.is_some() {
                    pens.push((mark.char_idx, usize::MAX));
                } else if let Some((_, end)) = pens.last_mut() {
                    *end = mark.char_idx;
                }
            }
            for (scalar, (byte, _)) in paragraph.text.char_indices().enumerate() {
                let unit = paragraph.char_offsets.get(scalar).copied().unwrap_or(u32::MAX);
                let marked = paragraph.char_shape_id_at(scalar).and_then(|id| shaded.get(id as usize)).copied().unwrap_or(false)
                    || pens.iter().any(|(from, to)| (*from..*to).contains(&scalar))
                    || paragraph.range_tags.iter().any(|tag| tag.tag >> 24 == 2 && (tag.start..tag.end).contains(&unit));
                match (marked, open) {
                    (true, None) => open = Some(byte),
                    (false, Some(start)) => {
                        out.push((location, start..byte));
                        open = None;
                    }
                    _ => {}
                }
            }
            if let Some(start) = open {
                out.push((location, start..paragraph.text.len()));
            }
        };
        for (section, body) in document.sections.iter().enumerate() {
            for (index, paragraph) in body.paragraphs.iter().enumerate() {
                let anchor = BodyParagraph { section, paragraph: index };
                scan(Body(anchor), paragraph);
                for (control, owner) in paragraph.controls.iter().enumerate() {
                    let Control::Table(table) = owner else { continue };
                    for cell in &table.cells {
                        for (index, paragraph) in cell.paragraphs.iter().enumerate() {
                            let table = crate::TableAddress { anchor, control };
                            scan(Cell(crate::CellParagraph { table, row: cell.row, column: cell.col, paragraph: index }), paragraph);
                        }
                    }
                }
            }
        }
        out
    }

    /// 탭 넣기 (`add`) puts a tab before the text of every paragraph of `places`, 탭 빼기 takes the one
    /// there away, as one edit; false when nothing changed.
    pub(crate) fn tab_paragraphs(&mut self, places: &[Place], add: bool) -> Result<bool, EditDocumentError> {
        let failed = EditDocumentError::EditFailed;
        let mut targets = Vec::new();
        for place in places {
            let paragraph = place_paragraph(&self.core, place).ok_or(EditDocumentError::ParagraphNotFound)?;
            if add || paragraph.text.starts_with('\t') {
                targets.push(place);
            }
        }
        if targets.is_empty() {
            return Ok(false);
        }
        self.atomic_edit(|core| {
            for place in targets {
                if let Place::Body(at) = place {
                    if add {
                        core.insert_text_native(at.section, at.paragraph, 0, "\t").map_err(|_| failed)?;
                    } else {
                        core.delete_text_native(at.section, at.paragraph, 0, 1).map_err(|_| failed)?;
                    }
                    continue;
                }
                let paragraph = place_paragraph_mut(core, place).ok_or(failed)?;
                if add {
                    paragraph.insert_text_at(0, "\t");
                } else {
                    paragraph.delete_text_at(0, 1);
                }
                relayout_story(core, place, true)?;
            }
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CellParagraph, CellTextRange, DocumentEdit, DocumentFormat, NewDocument};

    #[test]
    fn a_cell_block_takes_character_and_paragraph_settings_and_survives_saving() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::InsertTable { at: TextPosition { paragraph: first, byte: 0 }, rows: 2, columns: 2 }).unwrap();
        let table = document.tables_in_paragraph(first).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
        document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "칸").unwrap();
        let block = FormatTarget::Cell(CellConversionSpan::Block { table, first: (0, 0), last: (0, 1) });
        let characters = CharacterChange { bold: Some(true), size: Some(1500), ..Default::default() };
        let paragraphs = ParagraphChange { alignment: Some(ParagraphAlignment::Center), ..Default::default() };
        assert!(document.change_format(&block, &characters, &paragraphs).unwrap());
        assert!(!document.change_format(&block, &characters, &paragraphs).unwrap());
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            let look = reopened.character_look(&block).unwrap();
            assert!(look.bold && look.size == 1500, "{format:?}");
            assert_eq!(reopened.paragraph_look(&block).unwrap().alignment, ParagraphAlignment::Center);
            let below = FormatTarget::Cell(CellConversionSpan::Block { table, first: (1, 0), last: (1, 1) });
            assert!(!reopened.character_look(&below).unwrap().bold);
        }
    }
}
