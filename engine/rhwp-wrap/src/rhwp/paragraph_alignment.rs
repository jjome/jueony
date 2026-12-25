use ::rhwp::model::{
    control::Control,
    document::{DocInfo, Section},
    paragraph::ColumnBreakType,
    raw_provenance::{bytes_digest, record_digest, section_model_digest},
    style::{Alignment, BorderFill, BorderLine, BorderLineType, Bullet, CharShape, CharShapeMods, Fill, FillType, Font, HeadType, Numbering, NumberingHead, ParaShape, ParaShapeMods, ParagraphTextDirection, SolidFill, Style, TabDef, TabItem},
};
use ::rhwp::serializer::doc_info::{
    serialize_border_fill, serialize_char_shape, serialize_face_name, serialize_para_shape, serialize_style, serialize_tab_def,
};
use ::rhwp::{DocumentCore, model::style::LineSpacingType};

use super::preservation::{
    copy_section_model, doc_info_can_rebuild, document_resource_state, document_resource_state_with_doc_info,
    other_section_state, raw_section_can_rebuild,
};
use super::EngineDocument;
use crate::{
    AppliedEdit, BasicNumbering, BasicNumberingPattern, BodyParagraph, EditDocumentError, ParagraphAlignment, ParagraphBreaking, ParagraphGeometry, ParagraphOptions,
    ParagraphNumbering, ParagraphOutline, ParagraphTabStop, ParagraphTabs,
};

enum AppendedParagraphResource {
    Tab(TabDef),
    Numbering(Box<Numbering>),
    Bullet(Bullet),
    BorderFill(Box<BorderFill>),
}

/// The bullets of Hangul 2024's 글머리표 모양 list, in its order (read 12-23 from the documents Hangul
/// saved after each one was chosen in its own dialog), then the plain shapes Jueony offered before.
const BASIC_BULLET_CHARACTERS: [char; 24] = [
    '\u{F06C}', '\u{F09F}', '\u{F06E}', '\u{F0A7}', '\u{F075}', '\u{F077}', '\u{25B6}', '\u{25EF}', '\u{25A1}', '\u{25C7}', '\u{25B7}', '\u{F0A4}', '\u{F0FE}', '\u{F0FC}', '\u{F0AB}', '\u{F076}', '\u{F046}', '\u{274D}',
    '●', '○', '■', '◆', '★', '☆',
];
/// 문단 테두리 연결 and 문단 여백 무시 in a paragraph shape's first attribute.
const PARAGRAPH_BORDER_CONNECT: u32 = 1 << 28;
const PARAGRAPH_BORDER_IGNORE_MARGIN: u32 = 1 << 29;

/// The line kinds 문단 모양's 테두리 종류 lists, by their HWP code (0 none to 11 삼중선).
const FRAME_LINES: [BorderLineType; 12] = [
    BorderLineType::None, BorderLineType::Solid, BorderLineType::Dash, BorderLineType::Dot,
    BorderLineType::DashDot, BorderLineType::DashDotDot, BorderLineType::LongDash, BorderLineType::Circle,
    BorderLineType::Double, BorderLineType::ThinThickDouble, BorderLineType::ThickThinDouble,
    BorderLineType::ThinThickThinTriple,
];

pub(super) fn frame_line_code(kind: BorderLineType) -> Option<u8> {
    FRAME_LINES.iter().position(|line| *line == kind).map(|code| code as u8)
}

pub(super) fn frame_line_kind(code: u8) -> Option<BorderLineType> {
    FRAME_LINES.get(usize::from(code)).copied()
}

impl EngineDocument {
    fn paragraph_background_source(&self, target: BodyParagraph) -> Result<(u16, BorderFill), EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        let document = self.core.document();
        let resources = &document.doc_info;
        let state: serde_json::Value = serde_json::from_str(
            &self.core.get_agent_paragraph_tabs_native(target.section, target.paragraph)
                .map_err(|_| EditDocumentError::UnsupportedContent)?,
        ).map_err(|_| EditDocumentError::EditFailed)?;
        if state["editable"] != true {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let id = shape.border_fill_id;
        let no_border = BorderLine { line_type: BorderLineType::None, width: 0, color: 0 };
        let mut border = if id == 0 {
            BorderFill { borders: [no_border; 4], ..BorderFill::default() }
        } else {
            resources.border_fills.get(usize::from(id - 1)).ok_or(EditDocumentError::UnsupportedContent)?.clone()
        };
        let plain_fill = match (border.fill.fill_type, border.fill.solid) {
            (FillType::None, None) | (FillType::None, Some(SolidFill { background_color: 0xffffffff, .. })) => true,
            (FillType::Solid, Some(solid)) => solid.pattern_type <= 0
                && (solid.background_color <= 0xffffff || solid.background_color == u32::MAX)
                && solid.pattern_color <= 0xffffff,
            _ => false,
        };
        let first = border.borders[0];
        let plain_line = first.line_type == BorderLineType::Solid && first.width <= 15
            && first.color <= 0xffffff && border.borders == [first; 4];
        if !plain_fill || border.attr != 0 || border.three_d || border.center_line != Default::default()
            || (border.borders != [no_border; 4] && !plain_line)
            || border.fill.gradient.is_some() || border.fill.image.is_some() || border.fill.alpha != 0
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if let Some(raw) = border.raw_data.take() {
            let canonical = serialize_border_fill(&border);
            let legacy_empty = border.fill.fill_type == FillType::None
                && canonical.strip_suffix(&[0, 0, 0, 0]) == Some(raw.as_slice());
            if raw != canonical && !legacy_empty {
                return Err(EditDocumentError::UnsupportedContent);
            }
        }
        Ok((id, border))
    }

    pub(crate) fn body_paragraph_solid_background(&self, target: BodyParagraph) -> Result<Option<[u8; 3]>, EditDocumentError> {
        let (_, border) = self.paragraph_background_source(target)?;
        Ok(border.fill.solid.filter(|solid| border.fill.fill_type == FillType::Solid && solid.background_color != u32::MAX)
            .map(|solid| super::page_background::rgb(solid.background_color)))
    }

    pub(crate) fn set_body_paragraph_solid_background(
        &mut self, target: BodyParagraph, [r, g, b]: [u8; 3],
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (source, mut desired) = self.paragraph_background_source(target)?;
        let color = u32::from_le_bytes([r, g, b, 0]);
        if desired.fill.fill_type == FillType::Solid && desired.fill.solid.is_some_and(|solid| solid.background_color == color) {
            return Ok(applied(target, false));
        }
        let pattern_color = desired.fill.solid.filter(|_| desired.fill.fill_type == FillType::Solid)
            .map_or(0, |solid| solid.pattern_color);
        desired.fill = Fill {
            fill_type: FillType::Solid, solid: Some(SolidFill { background_color: color, pattern_color, pattern_type: -1 }),
            ..Fill::default()
        };
        let [pr, pg, pb] = super::page_background::rgb(pattern_color);
        let mut request = serde_json::json!({
            "borderFillId": source, "fillType": "solid", "fillColor": format!("#{r:02X}{g:02X}{b:02X}"),
            "patternType": -1, "patternColor": format!("#{pr:02X}{pg:02X}{pb:02X}"),
        });
        if source == 0 {
            for side in ["borderLeft", "borderRight", "borderTop", "borderBottom"] {
                request[side] = serde_json::json!({"type": 0, "width": 0, "color": "#000000"});
            }
        }
        self.apply_paragraph_border_fill(target, source, desired, request, ParaShapeMods::default(), true)
    }

    pub(crate) fn body_paragraph_solid_border(&self, target: BodyParagraph) -> Result<Option<[u8; 3]>, EditDocumentError> {
        let (_, border) = self.paragraph_background_source(target)?;
        let line = border.borders[0];
        Ok((line.line_type == BorderLineType::Solid).then(|| super::page_background::rgb(line.color)))
    }

    pub(crate) fn set_body_paragraph_solid_border(
        &mut self, target: BodyParagraph, [r, g, b]: [u8; 3],
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (source, mut desired) = self.paragraph_background_source(target)?;
        let line = BorderLine { line_type: BorderLineType::Solid, width: 8, color: u32::from_le_bytes([r, g, b, 0]) };
        if desired.borders == [line; 4] {
            return Ok(applied(target, false));
        }
        desired.borders = [line; 4];
        let mut request = serde_json::json!({"borderFillId": source});
        for side in ["borderLeft", "borderRight", "borderTop", "borderBottom"] {
            request[side] = serde_json::json!({"type": 1, "width": line.width, "color": format!("#{r:02X}{g:02X}{b:02X}")});
        }
        self.apply_paragraph_border_fill(target, source, desired, request, ParaShapeMods::default(), true)
    }

    /// The border and fill 문단 모양's 테두리/배경 can show: any of its line kinds, widths and
    /// colours on each side, a 면 색 with or without 무늬, and nothing it cannot draw back.
    fn paragraph_frame_source(&self, target: BodyParagraph) -> Result<(u16, BorderFill), EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        let document = self.core.document();
        let state: serde_json::Value = serde_json::from_str(
            &self.core.get_agent_paragraph_tabs_native(target.section, target.paragraph)
                .map_err(|_| EditDocumentError::UnsupportedContent)?,
        ).map_err(|_| EditDocumentError::EditFailed)?;
        if state["editable"] != true {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let id = shape.border_fill_id;
        let no_border = BorderLine { line_type: BorderLineType::None, width: 0, color: 0 };
        let mut border = if id == 0 {
            BorderFill { borders: [no_border; 4], ..BorderFill::default() }
        } else {
            document.doc_info.border_fills.get(usize::from(id - 1)).ok_or(EditDocumentError::UnsupportedContent)?.clone()
        };
        let plain_fill = match (border.fill.fill_type, border.fill.solid) {
            (FillType::None, None) | (FillType::None, Some(SolidFill { background_color: 0xffffffff, .. })) => true,
            (FillType::Solid, Some(solid)) => (-1..=6).contains(&solid.pattern_type)
                && (solid.background_color <= 0xffffff || solid.background_color == u32::MAX)
                && solid.pattern_color <= 0xffffff,
            _ => false,
        };
        let lines = border.borders.iter()
            .all(|line| frame_line_code(line.line_type).is_some() && line.width <= 15 && line.color <= 0xffffff);
        if !plain_fill || !lines || border.attr != 0 || border.three_d || border.center_line != Default::default()
            || border.fill.gradient.is_some() || border.fill.image.is_some() || border.fill.alpha != 0
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if let Some(raw) = border.raw_data.take() {
            let canonical = serialize_border_fill(&border);
            let legacy_empty = border.fill.fill_type == FillType::None
                && canonical.strip_suffix(&[0, 0, 0, 0]) == Some(raw.as_slice());
            if raw != canonical && !legacy_empty {
                return Err(EditDocumentError::UnsupportedContent);
            }
        }
        Ok((id, border))
    }

    pub(crate) fn body_paragraph_frame(&self, target: BodyParagraph) -> Result<crate::ParagraphFrame, EditDocumentError> {
        let (_, border) = self.paragraph_frame_source(target)?;
        let (_, shape) = supported_shape(&self.core, target)?;
        let rgb = super::page_background::rgb;
        let solid = border.fill.solid.filter(|_| border.fill.fill_type == FillType::Solid);
        Ok(crate::ParagraphFrame {
            sides: border.borders.map(|line| match frame_line_code(line.line_type) {
                Some(kind) if kind != 0 => (kind, line.width, rgb(line.color)),
                _ => (0, 0, [0, 0, 0]),
            }),
            fill: solid.filter(|solid| solid.background_color != u32::MAX).map(|solid| rgb(solid.background_color)),
            pattern: solid.filter(|solid| solid.pattern_type > 0)
                .map_or((0, [0, 0, 0]), |solid| (solid.pattern_type as u8, rgb(solid.pattern_color))),
            spacing: shape.border_spacing.map(|value| value.max(0) as u16),
            connect: shape.attr1 & PARAGRAPH_BORDER_CONNECT != 0,
            ignore_margin: shape.attr1 & PARAGRAPH_BORDER_IGNORE_MARGIN != 0,
        })
    }

    pub(crate) fn set_body_paragraph_frame(
        &mut self, target: BodyParagraph, frame: crate::ParagraphFrame,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let valid = frame.sides.iter().all(|(kind, width, _)| *kind <= 11 && *width <= 15)
            && frame.pattern.0 <= 6 && frame.spacing.iter().all(|value| *value <= 5669);
        if !valid {
            return Err(EditDocumentError::InvalidRange);
        }
        let (source, mut desired) = self.paragraph_frame_source(target)?;
        let colour = |[r, g, b]: [u8; 3]| u32::from_le_bytes([r, g, b, 0]);
        let hex = |[r, g, b]: [u8; 3]| format!("#{r:02X}{g:02X}{b:02X}");
        let mut request = serde_json::json!({"borderFillId": source});
        for (index, (side, (kind, width, ink))) in ["borderLeft", "borderRight", "borderTop", "borderBottom"].iter().zip(frame.sides).enumerate() {
            let line_type = frame_line_kind(kind).ok_or(EditDocumentError::InvalidRange)?;
            if kind == 0 {
                desired.borders[index] = BorderLine { line_type, width: 0, color: 0 };
                request[*side] = serde_json::json!({"type": 0, "width": 0, "color": "#000000"});
            } else {
                desired.borders[index] = BorderLine { line_type, width, color: colour(ink) };
                request[*side] = serde_json::json!({"type": kind, "width": width, "color": hex(ink)});
            }
        }
        let (pattern, ink) = frame.pattern;
        if frame.fill.is_none() && pattern == 0 {
            desired.fill = Fill::default();
            request["fillType"] = serde_json::json!("none");
        } else {
            // 무늬 on no 면 색 keeps no face colour, as Hangul 2024 stores it (faceColor="none", 12-24).
            let background = frame.fill;
            let pattern_type = if pattern == 0 { -1 } else { i32::from(pattern) };
            desired.fill = Fill {
                fill_type: FillType::Solid,
                solid: Some(SolidFill { background_color: background.map_or(0xFFFF_FFFF, colour), pattern_color: colour(ink), pattern_type }),
                ..Fill::default()
            };
            request["fillType"] = serde_json::json!("solid");
            request["fillColor"] = serde_json::json!(background.map_or("none".to_string(), hex));
            request["patternType"] = serde_json::json!(pattern_type);
            request["patternColor"] = serde_json::json!(hex(ink));
        }
        let spacing = frame.spacing.map(|value| value as i16);
        request["borderSpacing"] = serde_json::json!(spacing);
        request["borderConnect"] = serde_json::json!(frame.connect);
        request["borderIgnoreMargin"] = serde_json::json!(frame.ignore_margin);
        let extra = ParaShapeMods {
            border_spacing: Some(spacing),
            border_connect: Some(frame.connect),
            border_ignore_margin: Some(frame.ignore_margin),
            ..ParaShapeMods::default()
        };
        self.apply_paragraph_border_fill(target, source, desired, request, extra, false)
    }

    /// A016: removes a body paragraph's solid background and keeps its border.
    pub(crate) fn clear_body_paragraph_solid_background(
        &mut self, target: BodyParagraph,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if self.body_paragraph_solid_background(target)?.is_none() {
            return Ok(applied(target, false));
        }
        let (source, mut desired) = self.paragraph_background_source(target)?;
        // The native request builds "none" as the default fill.
        desired.fill = Fill::default();
        let request = serde_json::json!({"borderFillId": source, "fillType": "none"});
        self.apply_paragraph_border_fill(target, source, desired, request, ParaShapeMods::default(), true)
    }

    /// A016: removes a body paragraph's border on all four sides and keeps its background.
    pub(crate) fn clear_body_paragraph_solid_border(
        &mut self, target: BodyParagraph,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (source, mut desired) = self.paragraph_background_source(target)?;
        let none = BorderLine { line_type: BorderLineType::None, width: 0, color: 0 };
        if desired.borders == [none; 4] {
            return Ok(applied(target, false));
        }
        desired.borders = [none; 4];
        let mut request = serde_json::json!({"borderFillId": source});
        for side in ["borderLeft", "borderRight", "borderTop", "borderBottom"] {
            request[side] = serde_json::json!({"type": 0, "width": 0, "color": "#000000"});
        }
        self.apply_paragraph_border_fill(target, source, desired, request, ParaShapeMods::default(), true)
    }

    /// `extra` carries the 간격 and flags that go with the border; `guard_connected` refuses a
    /// paragraph whose border is joined to a neighbour's (문단 테두리 연결), which a single
    /// solid border or background change would split.
    fn apply_paragraph_border_fill(
        &mut self, target: BodyParagraph, source: u16, desired: BorderFill, request: serde_json::Value,
        extra: ParaShapeMods, guard_connected: bool,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let document = self.core.document();
        let fills = &document.doc_info.border_fills;
        let existing = fills.iter().position(|entry| {
            let mut entry = entry.clone();
            entry.raw_data = None;
            entry == desired
        });
        let id = u16::try_from(existing.unwrap_or(fills.len()) + 1).map_err(|_| EditDocumentError::UnsupportedContent)?;
        let paragraphs = &document.sections[target.section].paragraphs;
        let shape_at = |index| paragraphs.get(index).and_then(|paragraph: &::rhwp::model::paragraph::Paragraph| {
            document.doc_info.para_shapes.get(usize::from(paragraph.para_shape_id))
        });
        const CONNECT_BORDER: u32 = 1 << 28;
        let current = shape_at(target.paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
        let shares_border = |shape: &ParaShape| {
            let Some(border) = shape.border_fill_id.checked_sub(1).and_then(|index| fills.get(usize::from(index))) else {
                return false;
            };
            let original = source.checked_sub(1).and_then(|index| fills.get(usize::from(index)));
            let has_decoration = |border: &BorderFill| border.borders.iter().any(|side| side.line_type != BorderLineType::None)
                || border.fill.solid.is_some_and(|solid| solid.background_color != u32::MAX);
            shape.border_fill_id == id
                || (has_decoration(border) && original.is_some_and(|old| {
                    shape.border_fill_id == source || (old.borders[2].line_type == BorderLineType::Solid && old.borders[2] == border.borders[2])
                }))
                || (desired.borders[2].line_type == BorderLineType::Solid && desired.borders[2] == border.borders[2])
        };
        let previous_connects = target.paragraph.checked_sub(1).and_then(shape_at)
            .is_some_and(|shape| shape.attr1 & CONNECT_BORDER != 0 && shares_border(shape));
        let next_connects = current.attr1 & CONNECT_BORDER != 0
            && shape_at(target.paragraph + 1).is_some_and(shares_border);
        if guard_connected && (previous_connects || next_connects) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if existing.is_none() && (!doc_info_can_rebuild(document)
            || document.doc_info.para_shapes.iter().any(|shape| shape.border_fill_id == id)
            || document.doc_info.char_shapes.iter().any(|shape| shape.border_fill_id == id)
            || document.sections.iter().any(|section| {
                let section = &section.section_def;
                std::iter::once(&section.page_border_fill).chain(&section.extra_page_border_fills)
                    .any(|border| border.border_fill_id == id)
            }))
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let request = request.to_string();
        let mods = ParaShapeMods { border_fill_id: Some(id), ..extra };
        let append = existing.is_none().then(|| AppendedParagraphResource::BorderFill(Box::new(desired)));
        self.apply_body_paragraph_shape_with(target, &mods, append, |core| {
            core.apply_para_format_native(target.section, target.paragraph, &request)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    pub(crate) fn body_paragraph_tabs(&self, target: BodyParagraph) -> Result<ParagraphTabs, EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        let tab = self.core.document().doc_info.tab_defs.get(usize::from(shape.tab_def_id))
            .ok_or(EditDocumentError::UnsupportedContent)?;
        Ok(ParagraphTabs {
            stops: tab.tabs.iter().map(|item| ParagraphTabStop {
                position: item.position, alignment: item.tab_type, leader: item.fill_type,
            }).collect(),
            auto_left: tab.auto_tab_left,
            auto_right: tab.auto_tab_right,
        })
    }

    pub(crate) fn set_body_paragraph_tabs(
        &mut self, target: BodyParagraph, tabs: ParagraphTabs,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if tabs.stops.len() > 32
            || tabs.stops.iter().any(|stop| !(1..=283465).contains(&stop.position) || stop.alignment > 3 || stop.leader > 3)
            || tabs.stops.windows(2).any(|pair| pair[0].position >= pair[1].position)
        {
            return Err(EditDocumentError::InvalidRange);
        }
        let before = self.body_paragraph_tabs(target)?;
        let state: serde_json::Value = serde_json::from_str(
            &self.core.get_agent_paragraph_tabs_native(target.section, target.paragraph)
                .map_err(|_| EditDocumentError::EditFailed)?,
        ).map_err(|_| EditDocumentError::EditFailed)?;
        let token = state.get("token").and_then(serde_json::Value::as_str)
            .ok_or(EditDocumentError::UnsupportedContent)?;
        if before == tabs {
            return Ok(applied(target, false));
        }
        let definition = TabDef {
            raw_data: None,
            attr: u32::from(tabs.auto_left) | (u32::from(tabs.auto_right) << 1),
            tabs: tabs.stops.iter().map(|stop| TabItem {
                position: stop.position, tab_type: stop.alignment, fill_type: stop.leader,
            }).collect(),
            auto_tab_left: tabs.auto_left,
            auto_tab_right: tabs.auto_right,
        };
        let document = self.core.document();
        let definitions = &document.doc_info.tab_defs;
        let existing = definitions.iter().position(|value| value == &definition);
        let id = u16::try_from(existing.unwrap_or(definitions.len()))
            .map_err(|_| EditDocumentError::UnsupportedContent)?;
        let appended = existing.is_none().then_some(definition);
        if appended.is_some() && !doc_info_can_rebuild(document) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let stops: Vec<_> = tabs.stops.iter().map(|stop| serde_json::json!({
            "position": stop.position, "type": stop.alignment, "fill": stop.leader
        })).collect();
        let request = serde_json::json!({
            "token": token, "tabStops": stops, "tabAutoLeft": tabs.auto_left, "tabAutoRight": tabs.auto_right
        }).to_string();
        let mods = ParaShapeMods { tab_def_id: Some(id), ..ParaShapeMods::default() };
        self.apply_body_paragraph_shape_with(target, &mods, appended.map(AppendedParagraphResource::Tab), |core| {
            core.set_agent_paragraph_tabs_native(target.section, target.paragraph, &request)
                .map(|_| ()).map_err(|_| EditDocumentError::UnsupportedContent)
        })
    }

    pub(crate) fn paragraph_numbering_definition_count(&self) -> u16 {
        u16::try_from(self.core.document().doc_info.numberings.len()).unwrap_or(u16::MAX)
    }

    pub(crate) fn basic_numbering_source(&self, target: BodyParagraph) -> Result<(u16, String), EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        let document = self.core.document();
        let resources = &document.doc_info;
        if shape.head_type != HeadType::None || shape.numbering_id != 0 || shape.para_level != 0
            || resources.numberings.len() >= 200 || resources.char_shapes.is_empty() || !doc_info_can_rebuild(document)
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let id = (resources.numberings.len() + 1) as u16;
        // A dangling stored reference must not start resolving to the new definition.
        if document.sections.iter().any(|section| section.section_def.outline_numbering_id == id)
            || resources.para_shapes.iter().any(|shape| {
                matches!(shape.head_type, HeadType::Number | HeadType::Outline) && shape.numbering_id == id
            })
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let state: serde_json::Value = serde_json::from_str(
            &self.core.get_agent_paragraph_list_native(target.section, target.paragraph),
        ).map_err(|_| EditDocumentError::EditFailed)?;
        let token = state["token"].as_str().ok_or(EditDocumentError::UnsupportedContent)?;
        Ok((id, token.to_owned()))
    }

    pub(crate) fn create_basic_numbering(
        &mut self, target: BodyParagraph, plan: BasicNumbering,
    ) -> Result<u16, EditDocumentError> {
        if plan.level > 6 || plan.start == 0 {
            return Err(EditDocumentError::InvalidRange);
        }
        let (id, token) = self.basic_numbering_source(target)?;
        let pattern = match plan.pattern {
            BasicNumberingPattern::Decimal => "decimal",
            BasicNumberingPattern::Parenthesized => "parenthesized",
            BasicNumberingPattern::ClosingParenthesis => "closing_parenthesis",
        };
        let mut definition = Numbering {
            heads: [NumberingHead { attr: 8, width_adjust: 0, text_distance: 50, char_shape_id: 0, number_format: 0 }; 7],
            level_formats: basic_numbering_formats(plan.pattern),
            start_number: if plan.level == 0 { plan.start } else { 1 },
            level_start_numbers: [1; 7],
            ..Numbering::default()
        };
        definition.level_start_numbers[usize::from(plan.level)] = u32::from(plan.start);
        let request = serde_json::json!({
            "token": token, "pattern": pattern, "level": plan.level, "startNumber": plan.start,
        }).to_string();
        self.append_numbering_and_apply(target, id, plan.level, definition, |core| {
            core.set_agent_basic_numbering_native(target.section, target.paragraph, &request)
                .map(|_| ()).map_err(|_| EditDocumentError::UnsupportedContent)
        })
    }

    pub(crate) fn cloneable_basic_numberings(&self) -> Result<Vec<u16>, EditDocumentError> {
        let catalog: Vec<serde_json::Value> = serde_json::from_str(&self.core.get_agent_numbering_definitions_native())
            .map_err(|_| EditDocumentError::EditFailed)?;
        let definitions = &self.core.document().doc_info.numberings;
        Ok(catalog.iter().filter_map(|entry| {
            let id = entry["id"].as_u64().and_then(|id| u16::try_from(id).ok())?;
            let definition = id.checked_sub(1).and_then(|index| definitions.get(usize::from(index)))?;
            (entry["editable"].as_bool() == Some(true) && is_basic_numbering(definition)).then_some(id)
        }).collect())
    }

    pub(crate) fn clone_basic_numbering(
        &mut self, target: BodyParagraph, source: u16, level: u8,
    ) -> Result<u16, EditDocumentError> {
        if level > 6 || source == 0 || source > self.paragraph_numbering_definition_count() {
            return Err(EditDocumentError::InvalidRange);
        }
        let (id, token) = self.basic_numbering_source(target)?;
        if !self.cloneable_basic_numberings()?.contains(&source) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mut definition = self.core.document().doc_info.numberings[usize::from(source - 1)].clone();
        definition.raw_data = None;
        definition.raw_para_heads = None;
        definition.raw_para_heads_namespaces = None;
        let start = definition.level_start_numbers[usize::from(level)];
        let request = serde_json::json!({
            "token": token, "sourceDefinitionId": source, "level": level, "startNumber": start,
            "target": format!("s{}p{}", target.section, target.paragraph),
        }).to_string();
        self.append_numbering_and_apply(target, id, level, definition, |core| {
            core.clone_agent_numbering_native(target.section, target.paragraph, &request)
                .map(|_| ()).map_err(|_| EditDocumentError::UnsupportedContent)
        })
    }

    /// 문단 번호 적용 on a paragraph of a document without one: appends 한글 2024's own new
    /// numbering (1. 가. 1) 가) (1) (가) ① ㉮ and two blank levels) and gives it to `target`.
    pub(crate) fn create_default_numbering(&mut self, target: BodyParagraph, level: u8) -> Result<u16, EditDocumentError> {
        let definition = hangul_default_numbering(self.stores_extended_numbering_levels());
        if definition.level(usize::from(level)).is_none() {
            return Err(EditDocumentError::InvalidRange);
        }
        let (id, _) = self.basic_numbering_source(target)?;
        self.append_stored_numbering(target, id, level, definition)
    }

    /// 문단 번호 새 번호로 시작: appends a copy of numbering `source` that starts again, as Hangul's
    /// copy does (`start` 1), and gives it to `target` at `level`.
    pub(crate) fn restart_numbering(
        &mut self, target: BodyParagraph, source: u16, level: u8,
    ) -> Result<u16, EditDocumentError> {
        if !self.numbering_stores_level(source, level) {
            return Err(EditDocumentError::InvalidRange);
        }
        let (id, _) = self.basic_numbering_source(target)?;
        let mut definition = self.core.document().doc_info.numberings[usize::from(source - 1)].clone();
        definition.raw_data = None;
        definition.start_number = 1;
        self.append_stored_numbering(target, id, level, definition)
    }

    /// Whether numbering definition `id` has `level` (0-based): levels 1 to 7 always, 8 to 10 (Hangul
    /// 2024) when the definition stores them.
    fn numbering_stores_level(&self, id: u16, level: u8) -> bool {
        id.checked_sub(1)
            .and_then(|index| self.core.document().doc_info.numberings.get(usize::from(index)))
            .is_some_and(|definition| definition.level(usize::from(level)).is_some())
    }

    /// HWP before 5.1 has no numbering levels 8 to 10; HWPX always has them.
    pub(super) fn stores_extended_numbering_levels(&self) -> bool {
        let version = &self.core.document().header.version;
        (version.major, version.minor, version.build, version.revision) >= (5, 1, 0, 0)
    }

    fn append_stored_numbering(
        &mut self, target: BodyParagraph, id: u16, level: u8, definition: Numbering,
    ) -> Result<u16, EditDocumentError> {
        let staged = definition.clone();
        let request = serde_json::json!({"headType": "Number", "numberingId": id, "paraLevel": level}).to_string();
        self.append_numbering_and_apply(target, id, level, definition, move |core| {
            let resources = &mut core.document_mut().doc_info;
            resources.numberings.push(staged);
            resources.raw_stream_dirty = true;
            core.apply_para_format_native(target.section, target.paragraph, &request)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    fn append_numbering_and_apply(
        &mut self, target: BodyParagraph, id: u16, level: u8, definition: Numbering,
        apply: impl FnOnce(&mut DocumentCore) -> Result<(), EditDocumentError>,
    ) -> Result<u16, EditDocumentError> {
        let mods = ParaShapeMods {
            head_type: Some(HeadType::Number), numbering_id: Some(id), para_level: Some(level),
            ..ParaShapeMods::default()
        };
        self.apply_body_paragraph_shape_with(
            target, &mods, Some(AppendedParagraphResource::Numbering(Box::new(definition))), apply,
        )?;
        Ok(id)
    }

    pub(crate) fn body_paragraph_numbering(
        &self, target: BodyParagraph,
    ) -> Result<Option<ParagraphNumbering>, EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        match shape.head_type {
            HeadType::None => Ok(None),
            HeadType::Number if self.numbering_stores_level(shape.numbering_id, shape.para_level) =>
                Ok(Some(ParagraphNumbering { definition_id: shape.numbering_id, level: shape.para_level })),
            _ => Err(EditDocumentError::UnsupportedContent),
        }
    }

    pub(crate) fn set_body_paragraph_numbering(
        &mut self, target: BodyParagraph, numbering: Option<ParagraphNumbering>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        // A015: a wrong definition or level is an invalid range whatever list the paragraph has,
        // so the request is checked before the paragraph's current list is read.
        let (head, id, level) = match numbering {
            None => (HeadType::None, 0, 0),
            Some(value) if self.numbering_stores_level(value.definition_id, value.level) =>
                (HeadType::Number, value.definition_id, value.level),
            Some(_) => return Err(EditDocumentError::InvalidRange),
        };
        let before = self.body_paragraph_numbering(target)?;
        self.set_body_paragraph_list(target, head, id, level, before == numbering)
    }

    fn paragraph_outline_state(&self, target: BodyParagraph) -> Result<(ParagraphOutline, String), EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        let level = match shape.head_type {
            HeadType::None if shape.numbering_id == 0 && shape.para_level == 0 => None,
            HeadType::Outline if shape.numbering_id == 0 => Some(shape.para_level),
            _ => return Err(EditDocumentError::UnsupportedContent),
        };
        let state: serde_json::Value = serde_json::from_str(
            &self.core.get_agent_paragraph_outline_native(target.section, target.paragraph),
        ).map_err(|_| EditDocumentError::EditFailed)?;
        let token = state["token"].as_str().ok_or(EditDocumentError::UnsupportedContent)?;
        let definition_id = state["definitionId"].as_u64().and_then(|id| u16::try_from(id).ok())
            .ok_or(EditDocumentError::EditFailed)?;
        // Hangul 2024 steps 개요 through every level the definition stores, ten with its
        // extension, whatever the level's number format (levels 9 and 10 of its default 개요 are
        // empty).
        let count = state["levelCount"].as_u64().filter(|count| (7..=10).contains(count))
            .ok_or(EditDocumentError::EditFailed)?;
        let available_levels = (1_u16 << count) - 1;
        Ok((ParagraphOutline { definition_id, level, available_levels }, token.to_owned()))
    }

    pub(crate) fn body_paragraph_outline(&self, target: BodyParagraph) -> Result<ParagraphOutline, EditDocumentError> {
        // A011: a numbered or bulleted paragraph has no outline level. It reads as such, with
        // the section outline it would use, instead of refusing the read. Setting a level on
        // it stays refused by `paragraph_outline_state`, so the list is never replaced here.
        let (_, shape) = supported_shape(&self.core, target)?;
        if matches!(shape.head_type, HeadType::Number | HeadType::Bullet) {
            let document = self.core.document();
            let section = document.sections.get(target.section).ok_or(EditDocumentError::ParagraphNotFound)?;
            let definition_id = section.section_def.outline_numbering_id;
            let definition = definition_id.checked_sub(1)
                .and_then(|index| document.doc_info.numberings.get(usize::from(index)))
                .ok_or(EditDocumentError::UnsupportedContent)?;
            let count = (0..10).take_while(|level| definition.level(*level).is_some()).count();
            let available_levels = (1_u16 << count) - 1;
            return Ok(ParagraphOutline { definition_id, level: None, available_levels });
        }
        self.paragraph_outline_state(target).map(|(outline, _)| outline)
    }

    pub(crate) fn set_body_paragraph_outline(
        &mut self, target: BodyParagraph, level: Option<u8>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (current, token) = self.paragraph_outline_state(target)?;
        if level.is_some_and(|level| !current.supports_level(level)) {
            return Err(EditDocumentError::InvalidRange);
        }
        if level == current.level {
            return Ok(applied(target, false));
        }
        let enabled = level.is_some();
        let level = level.unwrap_or(0);
        let mods = ParaShapeMods {
            head_type: Some(if enabled { HeadType::Outline } else { HeadType::None }),
            numbering_id: Some(0),
            para_level: Some(level),
            ..ParaShapeMods::default()
        };
        let request = serde_json::json!({"token": token, "enabled": enabled, "level": level}).to_string();
        self.apply_body_paragraph_shape_with(target, &mods, None, |core| {
            core.set_agent_paragraph_outline_native(target.section, target.paragraph, &request)
                .map(|_| ()).map_err(|_| EditDocumentError::UnsupportedContent)
        })
    }

    pub(crate) fn body_paragraph_bullet(&self, target: BodyParagraph) -> Result<Option<u16>, EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        match shape.head_type {
            HeadType::None => Ok(None),
            HeadType::Bullet if shape.para_level == 0 => {
                self.validate_basic_bullet(shape.numbering_id)
                    .map_err(|_| EditDocumentError::UnsupportedContent)?;
                Ok(Some(shape.numbering_id))
            }
            _ => Err(EditDocumentError::UnsupportedContent),
        }
    }

    pub(crate) fn paragraph_bullet_declarations(&self) -> Vec<(u16, char)> {
        self.core.document().doc_info.bullets.iter().take(usize::from(u16::MAX)).enumerate()
            .filter_map(|(index, bullet)| {
                let id = (index + 1) as u16;
                self.validate_basic_bullet(id).ok().map(|()| (id, bullet.bullet_char))
            }).collect()
    }

    pub(crate) fn new_basic_bullet_characters(&self, target: BodyParagraph) -> Result<Vec<char>, EditDocumentError> {
        self.basic_bullet_source(target)?;
        let existing = &self.core.document().doc_info.bullets;
        Ok(BASIC_BULLET_CHARACTERS.into_iter()
            .filter(|character| existing.iter().all(|bullet| bullet.bullet_char != *character))
            .collect())
    }

    fn basic_bullet_source(&self, target: BodyParagraph) -> Result<(u16, String), EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        let document = self.core.document();
        let resources = &document.doc_info;
        if shape.head_type != HeadType::None || shape.numbering_id != 0 || shape.para_level != 0
            || resources.bullets.len() >= 200 || resources.char_shapes.is_empty() || !doc_info_can_rebuild(document)
            || (self.opened_format == Some(crate::DocumentFormat::Hwp)
                && resources.bullet_count as usize != resources.bullets.len())
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let id = (resources.bullets.len() + 1) as u16;
        if resources.para_shapes.iter().any(|shape| shape.head_type == HeadType::Bullet && shape.numbering_id == id) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let state: serde_json::Value = serde_json::from_str(
            &self.core.get_agent_paragraph_list_native(target.section, target.paragraph),
        ).map_err(|_| EditDocumentError::EditFailed)?;
        let token = state["token"].as_str().ok_or(EditDocumentError::UnsupportedContent)?;
        Ok((id, token.to_owned()))
    }

    pub(crate) fn create_basic_bullet(&mut self, target: BodyParagraph, character: char) -> Result<u16, EditDocumentError> {
        let (id, token) = self.basic_bullet_source(target)?;
        if !(BASIC_BULLET_CHARACTERS.contains(&character) || character == Bullet::HANGUL_DEFAULT_CHAR)
            || self.core.document().doc_info.bullets.iter().any(|bullet| bullet.bullet_char == character)
        {
            return Err(EditDocumentError::InvalidRange);
        }
        // Hangul's own default bullet (Wingdings U+F06C) is stored as Hangul stores it.
        let definition = Bullet::basic(character);
        let mods = ParaShapeMods {
            head_type: Some(HeadType::Bullet), numbering_id: Some(id), para_level: Some(0),
            ..ParaShapeMods::default()
        };
        let request = serde_json::json!({"token": token, "character": character.to_string()}).to_string();
        self.apply_body_paragraph_shape_with(target, &mods, Some(AppendedParagraphResource::Bullet(definition)), |core| {
            core.set_agent_basic_bullet_native(target.section, target.paragraph, &request)
                .map_err(|_| EditDocumentError::UnsupportedContent)?;
            core.document_mut().doc_info.bullet_count = u32::from(id);
            Ok(())
        })?;
        Ok(id)
    }

    pub(crate) fn set_body_paragraph_bullet(
        &mut self, target: BodyParagraph, definition: Option<u16>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        // A015: the bullet is checked before the paragraph's current list is read.
        let (head, id) = match definition {
            Some(id) => {
                self.validate_basic_bullet(id)?;
                (HeadType::Bullet, id)
            }
            None => (HeadType::None, 0),
        };
        let before = self.body_paragraph_bullet(target)?;
        self.set_body_paragraph_list(target, head, id, 0, before == definition)
    }

    fn validate_basic_bullet(&self, id: u16) -> Result<(), EditDocumentError> {
        let resources = &self.core.document().doc_info;
        let bullet = id.checked_sub(1).and_then(|index| resources.bullets.get(usize::from(index)))
            .ok_or(EditDocumentError::InvalidRange)?;
        if bullet.image_bullet != 0 || bullet.image_data != [0; 4] || bullet.image_id_high != 0 || bullet.check_bullet_char != '\0'
            || (bullet.char_shape_id != u32::MAX && bullet.char_shape_id as usize >= resources.char_shapes.len())
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok(())
    }

    fn set_body_paragraph_list(
        &mut self, target: BodyParagraph, head: HeadType, id: u16, level: u8, unchanged: bool,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let state: serde_json::Value = serde_json::from_str(
            &self.core.get_agent_paragraph_list_native(target.section, target.paragraph),
        ).map_err(|_| EditDocumentError::EditFailed)?;
        let token = state.get("token").and_then(serde_json::Value::as_str)
            .ok_or(EditDocumentError::UnsupportedContent)?;
        if unchanged {
            return Ok(applied(target, false));
        }
        let mods = ParaShapeMods {
            head_type: Some(head), numbering_id: Some(id), para_level: Some(level),
            ..ParaShapeMods::default()
        };
        let request = serde_json::json!({
            "token": token, "headType": format!("{head:?}"), "numberingId": id, "paraLevel": level
        }).to_string();
        self.apply_body_paragraph_shape_with(target, &mods, None, |core| {
            core.set_agent_paragraph_list_native(target.section, target.paragraph, &request)
                .map(|_| ()).map_err(|_| EditDocumentError::UnsupportedContent)
        })
    }

    pub(crate) fn paragraph_style_declarations(&self) -> Vec<(u8, String)> {
        let resources = &self.core.document().doc_info;
        resources.styles.iter().take(usize::from(u8::MAX) + 1).enumerate()
            .filter(|(_, style)| style.style_type == 0 && style_references_exist(resources, style))
            .map(|(id, style)| {
                let name = if style.local_name.is_empty() { &style.english_name } else { &style.local_name };
                (id as u8, name.clone())
            }).collect()
    }

    pub(super) fn next_body_style_shapes(&self, current: u8) -> Option<(u8, u16, u16)> {
        let resources = &self.core.document().doc_info;
        style_shapes(resources, current).ok()?;
        let next = resources.styles[usize::from(current)].next_style_id;
        if next == current {
            return None;
        }
        let (paragraph, character) = style_shapes(resources, next).ok()?;
        Some((next, paragraph, character))
    }

    pub(crate) fn next_paragraph_style(&self, id: u8) -> Result<Option<u8>, EditDocumentError> {
        let resources = &self.core.document().doc_info;
        style_shapes(resources, id)?;
        let next = resources.styles[usize::from(id)].next_style_id;
        Ok(style_shapes(resources, next).ok().map(|_| next))
    }

    pub(crate) fn set_next_paragraph_style(&mut self, id: u8, next: u8) -> Result<bool, EditDocumentError> {
        let document = self.core.document();
        let resources = &document.doc_info;
        style_shapes(resources, id)?;
        style_shapes(resources, next)?;
        let source = &resources.styles[usize::from(id)];
        let destination = &resources.styles[usize::from(next)];
        if id == 0 {
            return Err(EditDocumentError::UnsupportedContent);
        }
        // A008: re-sending the current link changes nothing, so it is not refused for a
        // locked style or a stored record that a rewrite would not reproduce.
        if source.next_style_id == next {
            return Ok(false);
        }
        if [source, destination].iter().any(|style| {
            style.lock_form || style.raw_data.as_ref().is_some_and(|raw| *raw != serialize_style(style))
        }) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mut updated = source.clone();
        updated.next_style_id = next;
        self.replace_paragraph_style_definition(id, updated)
    }

    fn style_order_flat_table(&self) -> Result<FlatTableStyleOrder, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let document = self.core.document();
        let [section] = document.sections.as_slice() else { return Err(unsupported); };
        let plain_section = |definition: &::rhwp::model::document::SectionDef| {
            definition.master_pages.is_empty()
                && definition.extra_child_records.is_empty()
                && definition.raw_ctrl_extra.iter().all(|&byte| byte == 0)
        };
        if document.header.encrypted || document.header.distribution
            || self.core.page_count() != 1 || !plain_section(&section.section_def)
        {
            return Err(unsupported);
        }
        let count = document.doc_info.styles.len();
        let mut address = None;
        for (paragraph, owner) in section.paragraphs.iter().enumerate() {
            if usize::from(owner.style_id) >= count || super::has_unmapped_annotations(owner)
                || owner.text.chars().any(char::is_control)
                || owner.ctrl_data_records.iter().any(Option::is_some)
            {
                return Err(unsupported);
            }
            for (control, node) in owner.controls.iter().enumerate() {
                match node {
                    Control::SectionDef(definition) if plain_section(definition) => {}
                    Control::ColumnDef(columns) if columns.column_count == 1 => {}
                    Control::Table(table) if address.is_none() && !table.common.locked => {
                        address = Some(crate::TableAddress { anchor: BodyParagraph { section: 0, paragraph }, control });
                    }
                    _ => return Err(unsupported),
                }
            }
        }
        let table = address.ok_or(unsupported)?;
        let model = super::body_table(&self.core, table).ok_or(unsupported)?;
        let (rows, columns) = (model.row_count, model.col_count);
        if rows == 0 || columns == 0 || model.cells.len() != usize::from(rows) * usize::from(columns)
        {
            return Err(unsupported);
        }
        let coordinates: Vec<_> = (0..rows).flat_map(|row| (0..columns).map(move |column| (row, column))).collect();
        let mut styles = Vec::with_capacity(coordinates.len());
        let mut cell_paragraph_counts = Vec::with_capacity(coordinates.len());
        for (expected_index, &(row, column)) in coordinates.iter().enumerate() {
            let target = crate::CellParagraph { table, row, column, paragraph: 0 };
            let resolved = super::resolve_cell_paragraph(&self.core, target).map_err(|_| unsupported)?;
            let cell = resolved.cell;
            if resolved.index != expected_index || !super::sources::supports_cell_source(cell) {
                return Err(unsupported);
            }
            cell_paragraph_counts.push(cell.paragraphs.len());
            for paragraph in &cell.paragraphs {
                if !super::sources::supports_cell_paragraph_source(paragraph)
                    || super::has_unmapped_annotations(paragraph)
                    || paragraph.ctrl_data_records.iter().any(Option::is_some)
                    || usize::from(paragraph.style_id) >= count
                {
                    return Err(unsupported);
                }
                // Empty paragraphs also retain a stored style reference.
                styles.push(paragraph.style_id);
            }
        }
        let caption = if let Some(caption) = &model.caption {
            let [paragraph] = caption.paragraphs.as_slice() else { return Err(unsupported); };
            if paragraph.text.trim().is_empty() || paragraph.line_segs.len() != 1
                || paragraph.line_segs[0].line_height <= 0
                || !super::sources::supports_cell_paragraph_source(paragraph)
                || paragraph.ctrl_data_records.iter().any(Option::is_some)
                || document.doc_info.styles.get(usize::from(paragraph.style_id))
                    .is_none_or(|style| style.style_type != 0)
            {
                return Err(unsupported);
            }
            let root = &self.core.build_page_render_tree(0).map_err(|_| unsupported)?.root;
            let table_node = super::table_rows::complete_table_fragment(root, table, rows, columns)
                .map_err(|_| unsupported)?.ok_or(unsupported)?;
            let bounds = super::objects::style_order_caption_line(
                root, table, super::page_rect(table_node.bbox), caption.direction, &paragraph.text,
            ).ok_or(unsupported)?;
            Some(FlatTableCaptionStyle { style: paragraph.style_id, direction: caption.direction, bounds })
        } else {
            if super::table_rows::complete_grid_page(&self.core, table, rows, columns, &coordinates)? != Some(0) {
                return Err(unsupported);
            }
            None
        };
        Ok(FlatTableStyleOrder { table, cells: styles, cell_paragraph_counts, caption })
    }

    pub(crate) fn move_paragraph_style(&mut self, from: u8, to: u8) -> Result<bool, EditDocumentError> {
        let document = self.core.document();
        let resources = &document.doc_info;
        let from = usize::from(from);
        let to = usize::from(to);
        let count = resources.styles.len();
        if from == 0 || to == 0 || from >= count || to >= count
            || resources.styles[from].style_type != 0 || resources.styles[to].style_type != 0
        {
            return Err(EditDocumentError::InvalidRange);
        }
        if from == to {
            return Ok(false);
        }

        #[derive(Clone, Copy)]
        enum Story {
            Footnote(crate::BodyNoteAddress, crate::TextPosition),
            Endnote(crate::BodyNoteAddress, crate::TextPosition, u32, u64),
            Rectangle(crate::BodyObjectAddress),
        }
        let mut header_footers = None;
        let mut flat_table = None;
        let mut nested_leaves = None;
        let story = match self.check_plain_style_references() {
            Ok(()) => None,
            Err(EditDocumentError::UnsupportedContent) => match self.checked_style_order_header_footers() {
                Ok(owners) => {
                    header_footers = Some(owners);
                    None
                }
                Err(EditDocumentError::UnsupportedContent) => {
                    match self.checked_style_order_footnote() {
                        Ok((address, marker, id)) => Some((Story::Footnote(address, marker), id)),
                        Err(EditDocumentError::UnsupportedContent) => {
                            match self.checked_style_order_endnote() {
                                Ok((address, marker, id, page, virtual_index)) =>
                                    Some((Story::Endnote(address, marker, page, virtual_index), id)),
                                Err(EditDocumentError::UnsupportedContent) => {
                                    self.check_style_reference_resources()?;
                                    match self.style_order_flat_table() {
                                        Ok(table) => {
                                            flat_table = Some(table);
                                            None
                                        }
                                        Err(EditDocumentError::UnsupportedContent) => {
                                            match self.style_order_nested_leaves() {
                                                Ok(leaves) => {
                                                    nested_leaves = Some(leaves);
                                                    None
                                                }
                                                Err(EditDocumentError::UnsupportedContent) => {
                                                    match self.style_order_direct_rectangle() {
                                                        Ok((owner, id)) => Some((Story::Rectangle(owner), id)),
                                                        // G038: captions, text boxes, groups, comments, memos,
                                                        // master pages, ruby and mixed owners together.
                                                        Err(EditDocumentError::UnsupportedContent) => {
                                                            let (from, to) = (from as u8, to as u8);
                                                            return self.move_paragraph_style_everywhere(from, to);
                                                        }
                                                        Err(error) => return Err(error),
                                                    }
                                                }
                                                Err(error) => return Err(error),
                                            }
                                        }
                                        Err(error) => return Err(error),
                                    }
                                }
                                Err(error) => return Err(error),
                            }
                        }
                        Err(error) => return Err(error),
                    }
                }
                Err(error) => return Err(error),
            },
            Err(error) => return Err(error),
        };
        let unsupported = EditDocumentError::UnsupportedContent;

        let mut order: Vec<_> = (0..count).collect();
        let moved = order.remove(from);
        order.insert(to, moved);
        let mut new_ids = [0; 256];
        for (new, &old) in order.iter().enumerate() {
            new_ids[old] = new as u8;
        }
        let mut planned = document.clone();
        let styles = &mut planned.doc_info.styles;
        let moved = styles.remove(from);
        styles.insert(to, moved);
        for style in styles {
            let new_next = new_ids[usize::from(style.next_style_id)];
            if style.next_style_id != new_next {
                style.next_style_id = new_next;
                style.raw_data = if (story.is_some() || header_footers.is_some()
                    || flat_table.is_some() || nested_leaves.is_some())
                    && self.opened_format == Some(crate::DocumentFormat::Hwp) {
                    Some(serialize_style(style))
                } else {
                    None
                };
            }
        }
        planned.doc_info.raw_stream_dirty = true;

        let header_footer_readback = header_footers.as_ref().map(|owners| {
            owners.iter().map(|&(address, id)| (address, new_ids[usize::from(id)])).collect::<Vec<_>>()
        });
        let flat_readback = flat_table.as_ref().map(|flat| FlatTableStyleOrder {
            table: flat.table,
            cells: flat.cells.iter().map(|id| new_ids[usize::from(*id)]).collect(),
            cell_paragraph_counts: flat.cell_paragraph_counts.clone(),
            caption: flat.caption.map(|caption| FlatTableCaptionStyle {
                style: new_ids[usize::from(caption.style)], ..caption
            }),
        });
        let nested_readback = nested_leaves.as_ref().map(|leaves| {
            leaves.iter().map(|(address, path, id)| {
                (address.clone(), path.clone(), new_ids[usize::from(*id)])
            }).collect::<Vec<_>>()
        });
        for section in &mut planned.sections {
            let story_changes = story.is_some_and(|(_, id)| id != new_ids[usize::from(id)]);
            if story_changes || header_footers != header_footer_readback
                || flat_table != flat_readback || nested_leaves != nested_readback
                || section.paragraphs.iter().any(|para| para.style_id != new_ids[usize::from(para.style_id)])
            {
                let model = copy_section_model(section);
                if !raw_section_can_rebuild(section, &model) {
                    return Err(unsupported);
                }
                for paragraph in &mut section.paragraphs {
                    paragraph.style_id = new_ids[usize::from(paragraph.style_id)];
                }
                if let Some(owners) = &header_footer_readback {
                    for &(address, id) in owners {
                        let paragraphs = match (
                            &mut section.paragraphs[address.anchor.paragraph].controls[address.control], address.kind,
                        ) {
                            (Control::Header(header), crate::HeaderFooterKind::Header) => &mut header.paragraphs,
                            (Control::Footer(footer), crate::HeaderFooterKind::Footer) => &mut footer.paragraphs,
                            _ => return Err(unsupported),
                        };
                        let [target] = paragraphs.as_mut_slice() else { return Err(unsupported); };
                        target.style_id = id;
                    }
                }
                if let Some((owner, id)) = story {
                    let target = match owner {
                        Story::Footnote(address, _) => match &mut section.paragraphs[address.anchor.paragraph].controls[address.control] {
                            Control::Footnote(note) => &mut note.paragraphs[0],
                            _ => return Err(unsupported),
                        },
                        Story::Endnote(address, ..) => match &mut section.paragraphs[address.anchor.paragraph].controls[address.control] {
                            Control::Endnote(note) => &mut note.paragraphs[0],
                            _ => return Err(unsupported),
                        },
                        Story::Rectangle(owner) => super::objects::rectangle_style_paragraph_mut(
                            &mut section.paragraphs[owner.anchor.paragraph].controls[owner.control],
                        ).ok_or(unsupported)?,
                    };
                    target.style_id = new_ids[usize::from(id)];
                }
                if let Some(flat) = &flat_readback {
                    let address = flat.table;
                    let Control::Table(table) = &mut section.paragraphs[address.anchor.paragraph].controls[address.control]
                    else { return Err(unsupported); };
                    let paragraphs = table.cells.iter_mut().flat_map(|cell| &mut cell.paragraphs);
                    for (paragraph, &id) in paragraphs.zip(&flat.cells) {
                        paragraph.style_id = id;
                    }
                    if let Some(caption) = flat.caption {
                        let source = table.caption.as_mut().ok_or(unsupported)?;
                        let [paragraph] = source.paragraphs.as_mut_slice() else { return Err(unsupported); };
                        paragraph.style_id = caption.style;
                    }
                }
                if let Some(leaves) = &nested_readback {
                    for (address, path, id) in leaves {
                        let host = &mut section.paragraphs[address.anchor.paragraph];
                        super::nested_cell::style_leaf_mut(host, path).ok_or(unsupported)?.style_id = *id;
                    }
                }
                section.raw_stream = None;
                section.raw_provenance = None;
            }
        }

        let expected_resources = document_resource_state(&planned);
        let expected_sections = other_section_state(&planned, usize::MAX);
        if story.is_some() || header_footer_readback.is_some() || flat_readback.is_some() || nested_readback.is_some() {
            // Every check here runs on staged copies before anything is edited, so
            // a plan that cannot be proven is refused, not reported as a failed
            // edit (G038, like the plain and all-owner paths). A table inserted
            // in memory and moved at once lands here: its staged replacement does
            // not reproduce the live state until the document is saved and reopened.
            let failed = unsupported;
            let format = self.opened_format.ok_or(unsupported)?;
            let pages = 0..self.core.page_count();
            let before = self.layout(crate::PageRange(pages.clone())).map_err(|_| failed)?;
            let nested_projection = nested_readback.as_ref()
                .map(|_| self.project_table_cells(crate::PageRange(pages.clone())))
                .transpose().map_err(|_| failed)?;
            let mut staged = crate::new_document(crate::NewDocument::default()).map_err(|_| failed)?;
            staged.inner.core.set_document(planned.clone());
            let reopened = crate::open_document(&staged.encode(format).map_err(|_| failed)?).map_err(|_| failed)?;
            let mut expected_readback = expected_sections.clone();
            if format == crate::DocumentFormat::Hwp && expected_readback[0].1.is_none() {
                use ::rhwp::model::raw_provenance::SectionSeal;
                use ::rhwp::serializer::body_text::serialize_section;
                // Verify the exact bytes and seal the reader must attach to
                // the changed section; keep the live cache comparison intact.
                let raw = bytes_digest(&serialize_section(&planned.sections[0]));
                let model = expected_readback[0].0;
                expected_readback[0] = (model, Some(raw), Some(SectionSeal { model_digest: model, raw_digest: raw }));
            }
            for (candidate, sections) in [(&staged.inner, &expected_sections), (&reopened.inner, &expected_readback)] {
                if document_resource_state(candidate.core.document()) != expected_resources
                    || other_section_state(candidate.core.document(), usize::MAX) != *sections
                    || candidate.layout(crate::PageRange(pages.clone())).map_err(|_| failed)? != before
                {
                    return Err(failed);
                }
                if let Some(expected) = &flat_readback {
                    if &candidate.style_order_flat_table().map_err(|_| failed)? != expected {
                        return Err(failed);
                    }
                }
                if let Some(expected) = &nested_readback {
                    if &candidate.style_order_nested_leaves().map_err(|_| failed)? != expected
                        || Some(candidate.project_table_cells(crate::PageRange(pages.clone())).map_err(|_| failed)?)
                            != nested_projection
                    {
                        return Err(failed);
                    }
                }
                if let Some(expected) = &header_footer_readback {
                    if &candidate.checked_style_order_header_footers().map_err(|_| failed)? != expected {
                        return Err(failed);
                    }
                }
                match story {
                    Some((Story::Footnote(address, marker), id)) => {
                        if candidate.style_order_footnote_owner().map_err(|_| failed)?
                            != (address, marker, new_ids[usize::from(id)])
                        {
                            return Err(failed);
                        }
                    }
                    Some((Story::Endnote(address, marker, page, virtual_index), id)) => {
                        if candidate.style_order_endnote_owner().map_err(|_| failed)?
                            != (address, marker, new_ids[usize::from(id)], page, virtual_index)
                        {
                            return Err(failed);
                        }
                    }
                    Some((Story::Rectangle(owner), id)) => {
                        if candidate.style_order_direct_rectangle().map_err(|_| failed)?
                            != (owner, new_ids[usize::from(id)])
                        {
                            return Err(failed);
                        }
                    }
                    None => {}
                }
            }
        } else {
            // A plain body move has no format readback. Stage the same
            // replacement first, as the story paths do, so a document whose
            // model the rebuild would change (for example a new document
            // saved straight to HWP) is refused before anything is edited.
            let mut staged = crate::new_document(crate::NewDocument::default()).map_err(|_| unsupported)?;
            staged.inner.core.set_document(planned.clone());
            let staged = staged.inner.core.document();
            if document_resource_state(staged) != expected_resources
                || other_section_state(staged, usize::MAX) != expected_sections
            {
                return Err(unsupported);
            }
        }
        self.atomic_edit(move |core| {
            core.set_document(planned);
            let actual = core.document();
            if document_resource_state(actual) != expected_resources
                || other_section_state(actual, usize::MAX) != expected_sections
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(true)
        })
    }

    pub(crate) fn delete_unused_paragraph_style(&mut self, id: u8) -> Result<(), EditDocumentError> {
        self.delete_unused_style(id, 0)
    }

    pub(crate) fn delete_unused_character_style(&mut self, id: u8) -> Result<(), EditDocumentError> {
        self.delete_unused_style(id, 1)
    }

    fn delete_unused_style(&mut self, id: u8, style_type: u8) -> Result<(), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let format = self.opened_format.ok_or(unsupported)?;
        let document = self.core.document();
        if id == 0 || document.header.encrypted || document.header.distribution
            || document.layout_profile().hwp3_native_layout()
        {
            return Err(unsupported);
        }
        self.check_plain_style_references()?;
        let source = document.doc_info.styles.get(usize::from(id))
            .filter(|style| style.style_type == style_type).ok_or(unsupported)?;
        let shape = u32::from(source.char_shape_id);
        if document.doc_info.styles.iter().enumerate().any(|(index, style)| {
            index != usize::from(id) && style.next_style_id == id
        }) || document.sections.iter().flat_map(|section| &section.paragraphs).any(|paragraph| {
            paragraph.style_id == id || style_type == 1
                && (paragraph.char_shapes.iter().any(|run| run.char_shape_id == shape)
                    || paragraph.char_shapes.is_empty() && shape == 0)
        }) {
            return Err(unsupported);
        }
        let defaults = crate::new_document(crate::NewDocument::default()).map_err(|_| unsupported)?;
        let reserved = &defaults.inner.core.document().doc_info.styles;
        for name in [&source.local_name, &source.english_name].into_iter().filter(|name| !name.is_empty()) {
            let name = normalized_style_name(name)?;
            for default in reserved {
                if normalized_style_name(&default.local_name)? == name
                    || normalized_style_name(&default.english_name)? == name
                {
                    return Err(unsupported);
                }
            }
        }

        let mut planned = document.clone();
        planned.doc_info.styles.remove(usize::from(id));
        planned.doc_info.raw_stream_dirty = true;
        for style in &mut planned.doc_info.styles {
            if style.next_style_id > id {
                style.next_style_id -= 1;
                style.raw_data = (format == crate::DocumentFormat::Hwp).then(|| serialize_style(style));
            }
        }
        for section in &mut planned.sections {
            if !section.paragraphs.iter().any(|paragraph| paragraph.style_id > id) {
                continue;
            }
            if !raw_section_can_rebuild(section, &copy_section_model(section)) {
                return Err(unsupported);
            }
            for paragraph in &mut section.paragraphs {
                if paragraph.style_id > id {
                    paragraph.style_id -= 1;
                }
            }
            section.raw_stream = None;
            section.raw_provenance = None;
        }
        self.install_portable_styles(planned, usize::from(id), format)
    }

    pub(crate) fn paragraph_style_owners(&self, id: u8) -> Result<crate::ParagraphStyleOwners, EditDocumentError> {
        let document = self.core.document();
        style_shapes(&document.doc_info, id)?;
        self.check_plain_style_references()?;
        let body = document.sections.iter().enumerate().flat_map(|(section, model)| {
            model.paragraphs.iter().enumerate().filter_map(move |(paragraph, model)| {
                (model.style_id == id).then_some(BodyParagraph { section, paragraph })
            })
        }).collect();
        let next_style_sources = document.doc_info.styles.iter().enumerate()
            .filter_map(|(source, style)| (style.next_style_id == id).then_some(source as u8))
            .collect();
        Ok(crate::ParagraphStyleOwners { body, next_style_sources })
    }

    pub(super) fn check_style_reference_resources(&self) -> Result<(), EditDocumentError> {
        let document = self.core.document();
        let resources = &document.doc_info;
        let count = resources.styles.len();
        // The narrow native port can prove coverage
        // of plain body paragraphs and the next-style links in DocInfo.
        let unsupported = EditDocumentError::UnsupportedContent;
        use ::rhwp::parser::tags::{
            HWPTAG_COMPATIBLE_DOCUMENT, HWPTAG_DOC_DATA, HWPTAG_FORBIDDEN_CHAR,
            HWPTAG_LAYOUT_COMPATIBILITY, HWPTAG_TRACKCHANGE,
        };
        // Canonical defaults emitted by the pinned HWPX linkinfo parser.
        // An extended track-change payload may itself contain style IDs.
        const DEFAULT_LINK_OPTIONS: &[u8] = &[
            0x1c, 0x02, 1, 0, 0, 0, 7, 2, 0, 0x80, 7, 2, 8, 0, 0, 0,
            0x0a, 0x40, 6, 0, 0, 0, 0, 0, 0x0e, 0x40, 6, 0, 0, 0, 0, 0,
            0x06, 0x40, 6, 0, 0, 0, 0, 0, 0x10, 0x40, 7, 0, 0, 0, 0, 0,
            0x1a, 0x40, 6, 0, 0, 0, 0, 0, 0x1d, 0x40, 6, 0, 0, 0, 0, 0,
            0x1f, 0x40, 7, 0, 100, 0, 0, 0, 0x20, 0x40, 7, 0, 100, 0, 0, 0,
        ];
        let known_doc_records = resources.extra_records.iter().all(|record| {
            match (record.tag_id, record.level, record.data.as_slice()) {
                (HWPTAG_COMPATIBLE_DOCUMENT, 0, data) => data == [0; 4],
                (HWPTAG_FORBIDDEN_CHAR, 1, data) => data == [0; 16],
                (HWPTAG_LAYOUT_COMPATIBILITY, 1, data) => data == [0; 20],
                (HWPTAG_DOC_DATA, 0, data) => data == DEFAULT_LINK_OPTIONS,
                // N013: every document the engine creates starts from its blank
                // template, whose track-change payload is not zeroed. A never-saved
                // document and one saved straight to HWP carry those exact bytes.
                (HWPTAG_TRACKCHANGE, 1, data) if blank_template_track_change().as_deref() == Some(data) => true,
                (HWPTAG_TRACKCHANGE, 1, [56, 0, 0, 0, tail @ ..]) => {
                    tail.len() == 1028 && tail.iter().all(|&byte| byte == 0)
                }
                _ => false,
            }
        });
        if count > 256 || !known_doc_records || !doc_info_can_rebuild(document)
            || resources.styles.iter().any(|style| {
                style.style_type > 1 || style.lock_form || !style_references_exist(resources, style)
                    || usize::from(style.next_style_id) >= count
                    || style.raw_data.as_deref().is_some_and(|raw| raw != serialize_style(style))
            })
        {
            return Err(unsupported);
        }
        Ok(())
    }

    fn check_plain_style_references(&self) -> Result<(), EditDocumentError> {
        self.check_style_reference_resources()?;
        let document = self.core.document();
        let count = document.doc_info.styles.len();
        let unsupported = EditDocumentError::UnsupportedContent;
        let plain_section_def = |definition: &::rhwp::model::document::SectionDef| {
            definition.master_pages.is_empty() && definition.extra_child_records.is_empty()
                && definition.raw_ctrl_extra.iter().all(|&byte| byte == 0)
        };
        for section in &document.sections {
            if !plain_section_def(&section.section_def) || section.paragraphs.iter().any(|paragraph| {
                usize::from(paragraph.style_id) >= count
                    || !super::supports_plain_body_edit(paragraph)
                    || super::has_unmapped_paragraph_metadata(paragraph)
                    || paragraph.controls.iter().any(|control| match control {
                        Control::SectionDef(definition) => !plain_section_def(definition),
                        _ => false,
                    })
            }) {
                return Err(unsupported);
            }
        }

        Ok(())
    }

    pub(crate) fn rename_paragraph_style(&mut self, id: u8, name: &str) -> Result<bool, EditDocumentError> {
        style_shapes(&self.core.document().doc_info, id)?;
        self.rename_style_definition(id, name)
    }

    pub(crate) fn rename_character_style(&mut self, id: u8, name: &str) -> Result<bool, EditDocumentError> {
        if !self.character_style_declarations().iter().any(|(candidate, _)| *candidate == id) {
            return Err(EditDocumentError::InvalidRange);
        }
        self.rename_style_definition(id, name)
    }

    fn rename_style_definition(&mut self, id: u8, name: &str) -> Result<bool, EditDocumentError> {
        let resources = &self.core.document().doc_info;
        let source = resources.styles.get(usize::from(id)).ok_or(EditDocumentError::InvalidRange)?;
        if id == 0 || source.lock_form || !self.core.collect_all_fields().is_empty()
            || source.raw_data.as_ref().is_some_and(|raw| *raw != serialize_style(source))
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let name = normalized_style_name(name)?;
        if !valid_style_name(&name) {
            return Err(EditDocumentError::InvalidRange);
        }
        for style in &resources.styles {
            if normalized_style_name(&style.local_name)? == name || normalized_style_name(&style.english_name)? == name {
                return Err(EditDocumentError::InvalidRange);
            }
        }
        let mut updated = source.clone();
        updated.local_name = name;
        self.replace_paragraph_style_definition(id, updated)
    }

    fn replace_paragraph_style_definition(&mut self, id: u8, mut updated: Style) -> Result<bool, EditDocumentError> {
        let document = self.core.document();
        let resources = &document.doc_info;
        if !doc_info_can_rebuild(document) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        updated.raw_data = None;
        let mut planned = resources.clone();
        planned.styles[usize::from(id)] = updated.clone();
        planned.raw_stream_dirty = true;
        let expected = document_resource_state_with_doc_info(document, &planned);
        let sections = other_section_state(document, usize::MAX);
        let raw = resources.raw_stream.as_deref().map(bytes_digest);
        let seal = resources.raw_provenance.clone();
        self.atomic_edit(|core| {
            let resources = &mut core.document_mut().doc_info;
            resources.styles[usize::from(id)] = updated;
            resources.raw_stream_dirty = true;
            let document = core.document();
            if document_resource_state(document) != expected
                || other_section_state(document, usize::MAX) != sections
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw
                || document.doc_info.raw_provenance != seal
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(true)
        })
    }

    pub(crate) fn plain_body_style_alignment(
        &self, id: u8,
    ) -> Result<(u16, ParagraphAlignment), EditDocumentError> {
        self.check_plain_style_references()?;
        let document = self.core.document();
        let unsupported = EditDocumentError::UnsupportedContent;
        let [section] = document.sections.as_slice() else { return Err(unsupported); };
        if !raw_section_can_rebuild(section, &copy_section_model(section)) {
            return Err(unsupported);
        }
        let style = document.doc_info.styles.get(usize::from(id)).ok_or(unsupported)?;
        if id == 0 || style.style_type != 0 || style.lock_form {
            return Err(unsupported);
        }
        let shape = document.doc_info.para_shapes.get(usize::from(style.para_shape_id)).ok_or(unsupported)?;
        if !raw_shape_can_rebuild(shape)
            || !section.paragraphs.iter().any(|p| p.style_id == id && p.para_shape_id == style.para_shape_id)
        {
            return Err(unsupported);
        }
        Ok((style.para_shape_id, public_alignment(shape.alignment)))
    }

    pub(crate) fn set_plain_body_style_alignment(
        &mut self, id: u8, expected_shape: u16, alignment: ParagraphAlignment,
    ) -> Result<bool, EditDocumentError> {
        self.check_plain_style_references()?;
        let unsupported = EditDocumentError::UnsupportedContent;
        let doc = self.core.document();
        let [section] = doc.sections.as_slice() else { return Err(unsupported); };
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(unsupported);
        }
        let mut resources = doc.doc_info.clone();
        let style = resources.styles.get(usize::from(id)).ok_or(unsupported)?;
        if id == 0 || style.style_type != 0 || style.lock_form || style.para_shape_id != expected_shape {
            return Err(unsupported);
        }
        let original = resources.para_shapes.get(usize::from(expected_shape)).ok_or(unsupported)?;
        let alignment = native_alignment(alignment).0;
        if !matches!(alignment, Alignment::Left | Alignment::Center | Alignment::Right)
            || !raw_shape_can_rebuild(original)
        {
            return Err(unsupported);
        }
        let owners: Vec<_> = expected.paragraphs.iter().enumerate()
            .filter_map(|(index, p)| (p.style_id == id && p.para_shape_id == expected_shape).then_some(index))
            .collect();
        if owners.is_empty() { return Err(unsupported); }
        if original.alignment == alignment { return Ok(false); }
        let desired = ParaShapeMods { alignment: Some(alignment), ..Default::default() }.apply_to(original);
        let index = resources.para_shapes.iter().position(|shape| *shape == desired)
            .unwrap_or(resources.para_shapes.len());
        let replacement = u16::try_from(index).map_err(|_| unsupported)?;
        if index == resources.para_shapes.len() { resources.para_shapes.push(desired); }
        resources.styles[usize::from(id)].para_shape_id = replacement;
        resources.styles[usize::from(id)].raw_data = None;
        resources.raw_stream_dirty = true;
        let expected_resources = document_resource_state_with_doc_info(doc, &resources);
        self.atomic_edit(|core| {
            if !core.set_plain_body_style_alignment_native(id, expected_shape, alignment)
                .map_err(|_| unsupported)?
            {
                return Err(EditDocumentError::EditFailed);
            }
            let actual = core.document();
            for index in owners {
                let old = &mut expected.paragraphs[index];
                let new = &actual.sections[0].paragraphs[index];
                if old.line_segs != new.line_segs {
                    return Err(EditDocumentError::EditFailed);
                }
                old.para_shape_id = replacement;
            }
            if document_resource_state(actual) != expected_resources
                || section_model_digest(&copy_section_model(&actual.sections[0])) != section_model_digest(&expected)
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(true)
        })
    }

    pub(crate) fn create_paragraph_style(&mut self, source: u8, name: &str) -> Result<u8, EditDocumentError> {
        let (para_shape_id, char_shape_id) = style_shapes(&self.core.document().doc_info, source)?;
        if !valid_style_name(name) {
            return Err(EditDocumentError::InvalidRange);
        }
        let name = normalized_style_name(name)?;
        for style in &self.core.document().doc_info.styles {
            if normalized_style_name(&style.local_name)? == name || normalized_style_name(&style.english_name)? == name {
                return Err(EditDocumentError::InvalidRange);
            }
        }
        self.add_style_definition(&name, 0, para_shape_id, char_shape_id, None, None)
    }

    pub(crate) fn export_portable_paragraph_styles(&self, roots: &[u8], pair_only: bool, saved_format: Option<crate::DocumentFormat>,
    ) -> Result<Vec<u8>, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let format = self.opened_format.or(saved_format).ok_or(unsupported)?;
        if self.core.document().layout_profile().hwp3_native_layout() {
            return Err(unsupported);
        }
        self.check_style_reference_resources()?;
        let info = &self.core.document().doc_info;
        let outline = std::cell::OnceCell::new();
        let mut indices = std::collections::HashMap::new();
        let mut local_names = std::collections::HashSet::new();
        let mut english_names = std::collections::HashSet::new();
        let mut styles = Vec::new();
        let limit = if pair_only { 2 } else { 64 };
        if roots.is_empty() || roots.len() > limit || pair_only && roots.len() != 1 {
            return Err(EditDocumentError::InvalidRange);
        }
        for &root in roots {
            let mut current = root;
            while !indices.contains_key(&current) {
                if styles.len() == limit {
                    return Err(unsupported);
                }
                let (para, chars) = style_shapes(info, current)?;
                let style = &info.styles[usize::from(current)];
                if style.lang_id != 1042 || !portable_style_label(&style.local_name, false)
                    || !portable_style_label(&style.english_name, true)
                    || !local_names.insert(normalized_style_name(&style.local_name)?)
                    || !style.english_name.is_empty() && !english_names.insert(normalized_style_name(&style.english_name)?)
                {
                    return Err(unsupported);
                }
                let (para, chars) = portable_paragraph_shapes(&self.core, format, &outline, para, chars)?;
                let index = styles.len();
                indices.insert(current, index);
                current = style.next_style_id;
                let next = indices.get(&current).copied().unwrap_or(index + 1);
                styles.push(serde_json::json!({
                    "name": style.local_name, "englishName": style.english_name, "type": 0,
                    "next": next, "char": chars, "para": para,
                }));
            }
            if pair_only && (styles.len() != 2 || current != root) {
                return Err(unsupported);
            }
        }
        serde_json::to_vec_pretty(&serde_json::json!({
            "format": "jueony-styles", "version": 1, "styles": styles,
        })).map_err(|_| EditDocumentError::EditFailed)
    }

    pub(crate) fn export_portable_styles(&self, id: u8, saved_format: Option<crate::DocumentFormat>) -> Result<Vec<u8>, EditDocumentError> {
        let document = self.core.document();
        let info = &document.doc_info;
        let style = info.styles.get(usize::from(id)).ok_or(EditDocumentError::InvalidRange)?;
        if style.style_type == 0 {
            return self.export_portable_paragraph_styles(&[id], false, saved_format);
        }
        let unsupported = EditDocumentError::UnsupportedContent;
        if self.opened_format.or(saved_format).is_none() || document.layout_profile().hwp3_native_layout()
            || style.style_type != 1 || style.para_shape_id != 0
            || (style.next_style_id != 0 && style.next_style_id != id)
            || style.lang_id != 1042 || !portable_style_label(&style.local_name, false)
            || !portable_style_label(&style.english_name, true)
        {
            return Err(unsupported);
        }
        self.check_style_reference_resources()?;
        let char = portable_character_shape(info, style.char_shape_id)?;
        let para = serde_json::json!({
            "alignment": "justify", "lineSpacingType": "Percent", "lineSpacing": 160,
            "marginLeft": 0, "marginRight": 0, "indent": 0, "spacingBefore": 0, "spacingAfter": 0,
            "widowOrphan": false, "keepWithNext": false, "keepLines": false, "pageBreakBefore": false,
            "verticalAlign": 0, "fontLineHeight": false, "singleLine": false,
            "autoSpaceKrEn": false, "autoSpaceKrNum": false, "englishBreakUnit": 0, "koreanBreakUnit": 0,
            "borderConnect": false, "borderIgnoreMargin": false,
        });
        serde_json::to_vec_pretty(&serde_json::json!({
            "format": "jueony-styles", "version": 1, "styles": [{
                "name": style.local_name, "englishName": style.english_name, "type": 1, "next": 0,
                "char": char, "para": para,
            }],
        })).map_err(|_| EditDocumentError::EditFailed)
    }


    pub(crate) fn import_portable_paragraph_styles(
        &mut self, styles: &[(&crate::PortableParagraphStyleDefinition, usize)],
        saved_format: Option<crate::DocumentFormat>,
    ) -> Result<Vec<u8>, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        if !(1..=64).contains(&styles.len()) || styles.iter().any(|(_, next)| *next >= styles.len()) {
            return Err(unsupported);
        }
        let format = self.opened_format.or(saved_format).ok_or(unsupported)?;
        self.check_style_reference_resources()?;
        let document = self.core.document();
        if document.layout_profile().hwp3_native_layout() {
            return Err(unsupported);
        }
        let info = &document.doc_info;
        let first = info.styles.len();
        let ids = (first..first + styles.len()).map(u8::try_from)
            .collect::<Result<Vec<_>, _>>().map_err(|_| unsupported)?;

        let single = match styles { [(requested, 0)] => Some(*requested), _ => None };
        let mut checked = std::collections::HashSet::new();
        let mut bindings = vec![None; styles.len()];
        let mut paragraph_resources = std::collections::HashSet::new();
        let outline = std::cell::OnceCell::new();
        for style in &info.styles {
            let ids = (style.para_shape_id, style.char_shape_id);
            if style.style_type != 0 || !checked.insert(ids) {
                continue;
            }
            let Ok((para, chars)) = portable_paragraph_shapes(&self.core, format, &outline, ids.0, ids.1) else { continue; };
            if single.is_some_and(|requested| requested.paragraph == para) {
                paragraph_resources.insert(ids.0);
            }
            for (slot, (requested, _)) in styles.iter().enumerate() {
                if requested.paragraph == para && requested.character == chars
                    && bindings[slot].replace(ids).is_some()
                {
                    // The JSON carries portable properties, so it cannot choose
                    // between distinct existing resource IDs with the same projection.
                    return Err(unsupported);
                }
            }
        }
        let (bindings, new_shape) = match bindings.into_iter().collect::<Option<Vec<_>>>() {
            Some(bindings) => (bindings, None),
            None => {
                let requested = single.ok_or(unsupported)?;
                let mut paragraphs = paragraph_resources.into_iter();
                let paragraph = paragraphs.next().ok_or(unsupported)?;
                if paragraphs.next().is_some() {
                    return Err(unsupported);
                }
                let (character, new_shape) = portable_character_binding(info, &requested.character)?;
                (vec![(paragraph, character)], new_shape)
            }
        };

        let mut local_names = info.styles.iter().map(|style| normalized_style_name(&style.local_name))
            .collect::<Result<std::collections::HashSet<_>, _>>()?;
        let mut english_names = info.styles.iter().map(|style| normalized_style_name(&style.english_name))
            .collect::<Result<std::collections::HashSet<_>, _>>()?;
        let mut planned = document.clone();
        if let Some(shape) = new_shape {
            planned.doc_info.char_shapes.push(shape);
        }
        for ((requested, next), (para_shape_id, char_shape_id)) in styles.iter().zip(bindings) {
            planned.doc_info.styles.push(Style {
                raw_data: None,
                local_name: portable_import_name(&requested.name, false, &mut local_names)?,
                english_name: portable_import_name(&requested.english_name, true, &mut english_names)?,
                style_type: 0,
                next_style_id: ids[*next],
                lang_id: 1042,
                para_shape_id,
                char_shape_id,
                lock_form: false,
            });
        }
        planned.doc_info.raw_stream_dirty = true;
        self.install_portable_styles(planned, first, format)?;
        Ok(ids)
    }

    pub(crate) fn import_portable_character_style(
        &mut self, requested: &crate::PortableParagraphStyleDefinition,
        saved_format: Option<crate::DocumentFormat>,
    ) -> Result<u8, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let format = self.opened_format.or(saved_format).ok_or(unsupported)?;
        self.check_style_reference_resources()?;
        let document = self.core.document();
        let info = &document.doc_info;
        if document.layout_profile().hwp3_native_layout() || info.para_shapes.is_empty() {
            return Err(unsupported);
        }
        let first = info.styles.len();
        let id = u8::try_from(first).map_err(|_| unsupported)?;
        let mut checked = std::collections::HashSet::new();
        let mut matching = info.styles.iter().map(|style| style.char_shape_id)
            .filter(|char| checked.insert(*char) && portable_character_shape(info, *char).is_ok_and(|shape| shape == requested.character));
        let existing = matching.next();
        if matching.next().is_some() {
            return Err(unsupported);
        }
        let (char_shape_id, new_shape) = match existing {
            Some(id) => (id, None),
            None => portable_character_binding(info, &requested.character)?,
        };
        let mut local_names = info.styles.iter().map(|style| normalized_style_name(&style.local_name))
            .collect::<Result<std::collections::HashSet<_>, _>>()?;
        let mut english_names = info.styles.iter().map(|style| normalized_style_name(&style.english_name))
            .collect::<Result<std::collections::HashSet<_>, _>>()?;
        let mut planned = document.clone();
        if let Some(shape) = new_shape {
            planned.doc_info.char_shapes.push(shape);
        }
        planned.doc_info.styles.push(Style {
            raw_data: None,
            local_name: portable_import_name(&requested.name, false, &mut local_names)?,
            english_name: portable_import_name(&requested.english_name, true, &mut english_names)?,
            style_type: 1,
            next_style_id: 0,
            lang_id: 1042,
            para_shape_id: 0,
            char_shape_id,
            lock_form: false,
        });
        planned.doc_info.raw_stream_dirty = true;
        self.install_portable_styles(planned, first, format)?;
        Ok(id)
    }

    fn install_portable_styles(
        &mut self, planned: ::rhwp::model::document::Document, first: usize, format: crate::DocumentFormat,
    ) -> Result<(), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let expected = document_resource_state(&planned);
        let sections = other_section_state(&planned, usize::MAX);
        let section_models: Vec<_> = planned.sections.iter().map(section_model_digest).collect();
        let raw = planned.doc_info.raw_stream.as_deref().map(bytes_digest);
        let seal = planned.doc_info.raw_provenance.clone();
        let mut saved_info = planned.doc_info.clone();
        if format == crate::DocumentFormat::Hwp {
            let original_chars = self.core.document().doc_info.char_shapes.len();
            for entry in &mut saved_info.char_shapes[original_chars..] {
                entry.raw_data = Some(serialize_char_shape(entry));
            }
            for entry in &mut saved_info.styles[first..] {
                entry.raw_data = Some(serialize_style(entry));
            }
        }
        let saved_resources = document_resource_state_with_doc_info(&planned, &saved_info);
        let mut staged = crate::new_document(crate::NewDocument::default()).map_err(|_| failed)?;
        staged.inner.core.set_document(planned.clone());
        let saved = crate::open_document(&staged.encode(format).map_err(|_| unsupported)?)
            .map_err(|_| unsupported)?;
        let reopened = saved.inner.core.document();
        let resources_kept = document_resource_state(reopened) == saved_resources;
        let sections_kept = reopened.sections.iter().map(section_model_digest).eq(section_models);
        if !resources_kept || !sections_kept {
            // The mapped error carries no text; say which comparison failed.
            eprintln!(
                "[rhwp-wrap] style import: the {format:?} save and reopen differ from the plan \
                 (DocInfo and streams kept: {resources_kept}, sections kept: {sections_kept})",
            );
            return Err(failed);
        }

        self.atomic_edit(move |core| {
            core.set_document(planned);
            let actual = core.document();
            if document_resource_state(actual) != expected
                || other_section_state(actual, usize::MAX) != sections
                || actual.doc_info.raw_stream.as_deref().map(bytes_digest) != raw
                || actual.doc_info.raw_provenance != seal
            {
                eprintln!("[rhwp-wrap] style import: the installed document differs from the plan");
                return Err(failed);
            }
            Ok(())
        })
    }


    pub(crate) fn import_paragraph_style(
        &mut self, source: &Self, style: u8, name: &str,
    ) -> Result<u8, EditDocumentError> {
        let (para, chars) = self.plan_imported_style_shapes(source, style, true)?;
        let from = &source.core.document().doc_info;
        let next = from.styles[usize::from(style)].next_style_id;
        let next = if next == style {
            None
        } else {
            Some(self.resolve_imported_next_style(source, next)?)
        };
        let verify_format = match &para {
            ImportedParagraphShape::Existing(id)
                if self.core.document().doc_info.para_shapes[usize::from(*id)].head_type == HeadType::Outline => self.opened_format,
            _ => None,
        };
        self.add_style_definition_with_shape(name, 0, para, chars, next, verify_format)
    }

    pub(crate) fn create_body_character_style(
        &mut self, range: crate::TextRange, name: &str,
    ) -> Result<u8, EditDocumentError> {
        let paragraph = super::formattable_paragraph(&self.core, range.paragraph)?;
        let (prefix, selected) = super::replacement_source(&paragraph.text, &range.bytes, "")?;
        if selected.is_empty() {
            return Err(EditDocumentError::InvalidRange);
        }
        if paragraph.char_offsets.len() != paragraph.text.chars().count()
            || paragraph.char_shapes.first().is_none_or(|shape| shape.start_pos > paragraph.char_offsets[0])
            || !paragraph.char_shapes.is_sorted_by_key(|shape| shape.start_pos)
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mut shapes = super::body_fonts::effective_shape_ids(paragraph)
            .skip(prefix.chars().count()).take(selected.chars().count());
        let id = shapes.next().ok_or(EditDocumentError::UnsupportedContent)?;
        let info = &self.core.document().doc_info;
        let char_shape_id = u16::try_from(id).map_err(|_| EditDocumentError::UnsupportedContent)?;
        let shape = info.char_shapes.get(usize::from(char_shape_id)).ok_or(EditDocumentError::UnsupportedContent)?;
        if shapes.any(|shape| shape != id) || info.para_shapes.is_empty()
            || usize::from(shape.border_fill_id) > info.border_fills.len()
            || shape.font_ids.iter().enumerate().any(|(language, &font)| {
                info.font_faces.get(language).and_then(|faces| faces.get(usize::from(font))).is_none()
            })
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        drop(shapes);
        self.add_style_definition(name, 1, 0, char_shape_id, Some(0), None)
    }

    pub(crate) fn import_character_style(&mut self, source: &Self, style: u8, name: &str) -> Result<u8, EditDocumentError> {
        let from = &source.core.document().doc_info;
        let to = &self.core.document().doc_info;
        let declaration = from.styles.get(usize::from(style)).filter(|entry| entry.style_type == 1)
            .ok_or(EditDocumentError::InvalidRange)?;
        if declaration.lock_form || declaration.para_shape_id != 0
            || (declaration.next_style_id != 0 && declaration.next_style_id != style)
            || declaration.raw_data.as_ref().is_some_and(|raw| *raw != serialize_style(declaration))
            || to.para_shapes.is_empty()
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let formats = source.opened_format.zip(self.opened_format);
        let chars = imported_character_shape(from, to, declaration.char_shape_id, formats)?;
        self.add_style_definition(name, 1, 0, chars, Some(0), None)
    }

    fn resolve_imported_next_style(&self, source: &Self, next: u8) -> Result<u8, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let from = &source.core.document().doc_info;
        let style = from.styles.get(usize::from(next)).ok_or(unsupported)?;
        if style.style_type != 0 || style.next_style_id != next || !valid_style_name(&style.local_name)
            || style.lock_form || style.raw_data.as_ref().is_some_and(|raw| *raw != serialize_style(style))
        {
            return Err(unsupported);
        }
        let target = &self.core.document().doc_info;
        let mut candidates = target.styles.iter().enumerate().filter(|(_, candidate)| {
            candidate.local_name == style.local_name || candidate.english_name == style.local_name
        });
        let (id, candidate) = candidates.next().ok_or(unsupported)?;
        let id = u8::try_from(id).map_err(|_| unsupported)?;
        if candidates.next().is_some() || candidate.local_name != style.local_name
            || candidate.style_type != 0 || candidate.next_style_id != id
            || candidate.english_name != style.english_name || candidate.lang_id != style.lang_id
            || candidate.lock_form
            || candidate.raw_data.as_ref().is_some_and(|raw| *raw != serialize_style(candidate))
            || self.imported_style_shapes(source, next)? != (candidate.para_shape_id, candidate.char_shape_id)
        {
            return Err(unsupported);
        }
        Ok(id)
    }

    fn imported_style_shapes(&self, source: &Self, style: u8) -> Result<(u16, u16), EditDocumentError> {
        let (ImportedParagraphShape::Existing(para), chars) = self.plan_imported_style_shapes(source, style, false)?
            else { return Err(EditDocumentError::UnsupportedContent) };
        Ok((para, chars))
    }

    fn plan_imported_style_shapes(
        &self, source: &Self, style: u8, allow_plain_append: bool,
    ) -> Result<(ImportedParagraphShape, u16), EditDocumentError> {
        let from = &source.core.document().doc_info;
        let to = &self.core.document().doc_info;
        let formats = source.opened_format.zip(self.opened_format);
        let cross_format = formats.is_some_and(|(from, to)| from != to);
        let (para, chars) = style_shapes(from, style)?;
        let mut para = from.para_shapes[usize::from(para)].clone();
        let can_rebuild_source = raw_shape_can_rebuild(&para);
        if para.numbering_id != 0 {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let original_border = para.border_fill_id;
        let remapped_border = !matching_border(from, to, original_border, cross_format);
        if remapped_border {
            const CONNECT_BORDER: u32 = 1 << 28;
            // Both file formats must be known: a new unsaved document has no
            // stored border representation to compare against.
            if formats.is_none()
                || para.head_type != HeadType::None || para.attr1 & CONNECT_BORDER != 0
                || !raw_shape_can_rebuild(&para)
            {
                return Err(EditDocumentError::UnsupportedContent);
            }
            para.border_fill_id = remap_basic_border(from, to, original_border, cross_format)?;
            para.raw_data = None;
        }
        match para.head_type {
            HeadType::None => {}
            HeadType::Outline if self.opened_format.is_some()
                && self.opened_format == source.opened_format && para.para_level <= 6 =>
            {
                let (source_id, from) = section_outline_definition(&source.core)?;
                let (target_id, to) = section_outline_definition(&self.core)?;
                certify_section_outline(&source.core, source_id)?;
                certify_section_outline(&self.core, target_id)?;
                // For HWPX the catalog above compares the full raw XML with
                // the native fallback, including the repeated heads 8–10.
                let supported_raw = if self.opened_format == Some(crate::DocumentFormat::Hwpx) {
                    from.raw_para_heads.as_ref().is_some_and(|xml| xml.matches("<hh:paraHead ").count() == 10)
                        && from.raw_para_heads_namespaces.as_ref().is_some_and(|bindings| {
                            bindings.iter().any(|(prefix, uri)| {
                                prefix == "hh" && uri == "http://www.hancom.co.kr/hwpml/2011/head"
                            })
                        })
                } else {
                    from.raw_para_heads.as_ref().is_none_or(|xml| xml.matches("<hh:paraHead ").count() == 7)
                };
                if !supported_raw || !same_outline_definition(from, to)
                {
                    return Err(EditDocumentError::UnsupportedContent);
                }
            }
            _ => return Err(EditDocumentError::UnsupportedContent),
        }
        let source_tab = from.tab_defs.get(usize::from(para.tab_def_id))
            .ok_or(EditDocumentError::UnsupportedContent)?;
        if cross_format {
            if !raw_shape_can_rebuild(&para) { return Err(EditDocumentError::UnsupportedContent); }
            para.raw_data = None;
        }
        para.tab_def_id = existing_shape(&to.tab_defs, source_tab, |tab| {
            if !cross_format || tab.raw_data.as_ref().is_some_and(|raw| *raw == serialize_tab_def(tab)) {
                tab.raw_data = None;
            }
        })?;
        let existing_para = existing_shape(&to.para_shapes, &para, |shape| {
            if (!cross_format && !remapped_border) || raw_shape_can_rebuild(shape) {
                shape.raw_data = None;
            }
            // The HWP writer and HWPX serializer agree on this native default.
            if cross_format && shape.attr1 & (3 << 5) == 0 && shape.break_latin_word.is_none() {
                shape.break_latin_word = Some("KEEP_WORD".to_owned());
            }
        });
        let chars = imported_character_shape(from, to, chars, formats)?;
        let para = match existing_para {
            Ok(id) => ImportedParagraphShape::Existing(id),
            Err(_) if allow_plain_append && self.opened_format.is_some() && self.opened_format == source.opened_format
                && para.head_type == HeadType::None && can_rebuild_source =>
            {
                para.raw_data = None;
                ImportedParagraphShape::Append(para)
            }
            Err(error) => return Err(error),
        };
        Ok((para, chars))
    }

    fn add_style_definition(
        &mut self, name: &str, style_type: u8, para_shape_id: u16, char_shape_id: u16, next: Option<u8>,
        verify_outline_format: Option<crate::DocumentFormat>,
    ) -> Result<u8, EditDocumentError> {
        self.add_style_definition_with_shape(name, style_type, ImportedParagraphShape::Existing(para_shape_id),
            char_shape_id, next, verify_outline_format)
    }

    fn add_style_definition_with_shape(
        &mut self, name: &str, style_type: u8, paragraph_shape: ImportedParagraphShape,
        char_shape_id: u16, next: Option<u8>, verify_outline_format: Option<crate::DocumentFormat>,
    ) -> Result<u8, EditDocumentError> {
        if !valid_style_name(name) {
            return Err(EditDocumentError::InvalidRange);
        }
        let document = self.core.document();
        let resources = &document.doc_info;
        let name_key = normalized_style_name(name)?;
        for style in &resources.styles {
            if normalized_style_name(&style.local_name)? == name_key
                || normalized_style_name(&style.english_name)? == name_key
            {
                return Err(EditDocumentError::InvalidRange);
            }
        }
        if !doc_info_can_rebuild(document) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let (para_shape_id, new_shape) = match paragraph_shape {
            ImportedParagraphShape::Existing(id) => (id, None),
            ImportedParagraphShape::Append(shape) => {
                let id = u16::try_from(resources.para_shapes.len()).map_err(|_| EditDocumentError::UnsupportedContent)?;
                (id, Some(shape))
            }
        };
        let verify_format = verify_outline_format.or_else(|| new_shape.as_ref().and(self.opened_format));
        let id = u8::try_from(resources.styles.len()).map_err(|_| EditDocumentError::UnsupportedContent)?;
        let added = Style {
            raw_data: None,
            local_name: name.to_owned(),
            english_name: String::new(),
            style_type,
            next_style_id: next.unwrap_or(id),
            lang_id: 1042,
            para_shape_id,
            char_shape_id,
            lock_form: false,
        };
        let mut planned = resources.clone();
        if let Some(shape) = &new_shape {
            planned.para_shapes.push(shape.clone());
        }
        planned.styles.push(added.clone());
        planned.raw_stream_dirty = true;
        let expected = document_resource_state_with_doc_info(document, &planned);
        let sections = other_section_state(document, usize::MAX);
        let raw = resources.raw_stream.as_deref().map(bytes_digest);
        let seal = resources.raw_provenance.clone();
        let added_digest = record_digest(&added);
        self.atomic_edit(|core| {
            // An unused definition does not change layout. Applying it later
            // goes through the normal style command and rebuilds that section.
            let resources = &mut core.document_mut().doc_info;
            if let Some(shape) = new_shape {
                resources.para_shapes.push(shape);
            }
            resources.styles.push(added);
            resources.raw_stream_dirty = true;
            let document = core.document();
            if document_resource_state(document) != expected
                || other_section_state(document, usize::MAX) != sections
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw
                || document.doc_info.raw_provenance != seal
            {
                return Err(EditDocumentError::EditFailed);
            }
            if let Some(format) = verify_format {
                let original = document;
                let saved = match format {
                    crate::DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
                    crate::DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
                }.map_err(|_| EditDocumentError::UnsupportedContent)?;
                if !saved.content_loss().is_empty() { return Err(EditDocumentError::UnsupportedContent); }
                let reopened = Self::open(&saved.into_bytes()).map_err(|_| EditDocumentError::UnsupportedContent)?;
                let result = reopened.core.document();
                if verify_outline_format.is_some() {
                    let (old_id, old_outline) = section_outline_definition(core)?;
                    let (new_id, new_outline) = section_outline_definition(&reopened.core)?;
                    if old_id != new_id || !same_outline_definition(old_outline, new_outline) {
                        return Err(EditDocumentError::EditFailed);
                    }
                }
                let declared = result.doc_info.para_shapes
                    .get(usize::from(para_shape_id)).ok_or(EditDocumentError::EditFailed)?;
                let added = result.doc_info.styles.get(usize::from(id)).ok_or(EditDocumentError::EditFailed)?;
                let mut added = added.clone();
                added.raw_data = None;
                let mut expected_shape = original.doc_info.para_shapes[usize::from(para_shape_id)].clone();
                expected_shape.raw_data = None;
                let expected_chars = imported_character_shape(&original.doc_info, &result.doc_info, char_shape_id, None)?;
                if record_digest(&added) != added_digest
                    || !same_target_shape(declared, &expected_shape)
                    || added.char_shape_id != expected_chars
                    || result.sections.len() != original.sections.len()
                    || !result.sections.iter().map(section_model_digest).eq(original.sections.iter().map(section_model_digest))
                {
                    return Err(EditDocumentError::EditFailed);
                }
            }
            Ok(id)
        })
    }

    pub(crate) fn body_paragraph_style(&self, target: BodyParagraph) -> Result<u8, EditDocumentError> {
        supported_shape(&self.core, target)?;
        Ok(super::formattable_paragraph(&self.core, target)?.style_id)
    }

    pub(crate) fn paragraph_style_shape_ids(&self, id: u8) -> Result<(u16, u16), EditDocumentError> {
        style_shapes(&self.core.document().doc_info, id)
    }

    /// What Hangul's 스타일 dialog shows for one paragraph style.
    pub(crate) fn paragraph_style_details(&self, id: u8) -> Result<crate::ParagraphStyleDetails, EditDocumentError> {
        let resources = &self.core.document().doc_info;
        let (para, chars) = style_shapes(resources, id)?;
        let paragraph = &resources.para_shapes[usize::from(para)];
        let character = &resources.char_shapes[usize::from(chars)];
        let style = &resources.styles[usize::from(id)];
        let font = resources.font_faces.first()
            .and_then(|faces| faces.get(usize::from(character.font_ids[0])))
            .map(|face| face.name.clone())
            .unwrap_or_default();
        let next = style_shapes(resources, style.next_style_id).ok()
            .map(|_| resources.styles[usize::from(style.next_style_id)].local_name.clone());
        Ok(crate::ParagraphStyleDetails {
            margin_left: paragraph.margin_left,
            margin_right: paragraph.margin_right,
            indent: paragraph.indent,
            alignment: match paragraph.alignment {
                Alignment::Justify => "양쪽",
                Alignment::Left => "왼쪽",
                Alignment::Right => "오른쪽",
                Alignment::Center => "가운데",
                Alignment::Distribute => "배분",
                Alignment::Split => "나눔",
            },
            line_spacing: paragraph.line_spacing,
            line_spacing_percent: matches!(paragraph.line_spacing_type, ::rhwp::model::style::LineSpacingType::Percent),
            font,
            font_size: character.base_size,
            ratio: character.ratios[0],
            spacing: character.spacings[0],
            next,
            heading: match paragraph.head_type {
                ::rhwp::model::style::HeadType::None => "없음",
                ::rhwp::model::style::HeadType::Outline => "개요",
                ::rhwp::model::style::HeadType::Number => "문단 번호",
                _ => "글머리표",
            },
        })
    }

    pub(crate) fn paragraph_style_basics(&self, id: u8) -> Result<crate::ParagraphStyleBasics, EditDocumentError> {
        let resources = &self.core.document().doc_info;
        let (para, chars) = style_shapes(resources, id)?;
        let shape = &resources.char_shapes[usize::from(chars)];
        let alignment = match resources.para_shapes[usize::from(para)].alignment {
            Alignment::Justify => "justify",
            Alignment::Left => "left",
            Alignment::Right => "right",
            Alignment::Center => "center",
            Alignment::Distribute => "distribute",
            Alignment::Split => "distribute-space",
        };
        Ok(crate::ParagraphStyleBasics {
            id, name: resources.styles[usize::from(id)].local_name.clone(),
            font_size: shape.base_size.into(), bold: shape.bold, italic: shape.italic, alignment,
        })
    }

    pub(crate) fn match_paragraph_style_basics(
        &self, expected: &crate::ParagraphStyleBasics, fonts: [&str; 7],
    ) -> Result<(), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        if self.opened_format.is_none() || expected.font_size <= 0
            || self.paragraph_style_basics(expected.id)? != *expected
        {
            return Err(unsupported);
        }
        let resources = &self.core.document().doc_info;
        let (_, chars) = style_shapes(resources, expected.id)?;
        let shape = &resources.char_shapes[usize::from(chars)];
        for (language, (id, name)) in shape.font_ids.iter().zip(fonts).enumerate() {
            let faces = resources.font_faces.get(language).ok_or(unsupported)?;
            let mut matches = faces.iter().enumerate().filter(|(_, face)| face.name == name);
            let (index, face) = matches.next().ok_or(unsupported)?;
            if index != usize::from(*id) || matches.next().is_some() || face.name.trim().is_empty()
                || face.is_embedded || face.resolved_bin_data_id.is_some()
                || !face.bin_item_id_ref.is_empty() || face.subst_font.is_some()
            {
                return Err(unsupported);
            }
        }
        Ok(())
    }

    pub(crate) fn set_body_paragraph_style(
        &mut self, target: BodyParagraph, style_id: u8,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (shape_id, current_shape) = supported_shape(&self.core, target)?;
        let paragraph = super::formattable_paragraph(&self.core, target)?;
        let document = self.core.document();
        let resources = &document.doc_info;
        let style = resources.styles.get(usize::from(style_id))
            .filter(|style| style.style_type == 0)
            .ok_or(EditDocumentError::InvalidRange)?;
        let previous_style = resources.styles.get(usize::from(paragraph.style_id))
            .filter(|style| style.style_type == 0)
            .ok_or(EditDocumentError::UnsupportedContent)?;
        if !style_references_exist(resources, style) || !style_references_exist(resources, previous_style)
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if paragraph.style_id == style_id {
            return Ok(applied(target, false));
        }
        let declared = &resources.para_shapes[usize::from(style.para_shape_id)];
        // A matching, already declared outline needs no generated ParaShape.
        // The generic engine resolver can rewrite the duplicated heading bits,
        // including the saturated HWP8 legacy field and HWPX parser defaults.
        let outline_level = style.local_name.strip_prefix("개요 ")
            .and_then(|level| level.parse::<u8>().ok())
            .filter(|level| (1..=8).contains(level))
            .map(|level| level - 1);
        let use_declared_outline = shape_id == previous_style.para_shape_id
            && current_shape.head_type == HeadType::None
            && declared.head_type == HeadType::Outline
            && Some(declared.para_level) == outline_level
            && declared.numbering_id == 0;
        let original = &document.sections[target.section];
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let paragraph = &mut expected.paragraphs[target.paragraph];
        paragraph.style_id = style_id;
        if shape_id == previous_style.para_shape_id {
            paragraph.para_shape_id = style.para_shape_id;
        }
        paragraph.replace_style_char_shape_preserving_overrides(
            u32::from(previous_style.char_shape_id), u32::from(style.char_shape_id),
        );
        let other_sections = other_section_state(document, target.section);
        let expected_resources = document_resource_state(document);
        let raw_doc_info = resources.raw_stream.as_deref().map(bytes_digest);
        let original_doc_info_seal = resources.raw_provenance.clone();

        self.atomic_edit(|core| {
            if use_declared_outline {
                let actual = &mut core.document_mut().sections[target.section].paragraphs[target.paragraph];
                let planned = &expected.paragraphs[target.paragraph];
                actual.style_id = planned.style_id;
                actual.char_shapes.clone_from(&planned.char_shapes);
                core.set_para_shape_id_native(target.section, target.paragraph, planned.para_shape_id)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            } else {
                core.apply_style_native(target.section, target.paragraph, usize::from(style_id))
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            let document = core.document();
            supported_shape(core, target).map_err(|_| EditDocumentError::EditFailed)?;
            if !matches_section(&mut expected, &document.sections[target.section], target.paragraph, true)
                || other_section_state(document, target.section) != other_sections
                || document_resource_state(document) != expected_resources
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw_doc_info
                || document.doc_info.raw_provenance != original_doc_info_seal
            {
                return Err(EditDocumentError::UnsupportedContent);
            }
            Ok(())
        })?;
        Ok(applied(target, true))
    }

    pub(crate) fn body_paragraph_alignment(&self, target: BodyParagraph) -> Result<ParagraphAlignment, EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        Ok(match shape.alignment {
            Alignment::Justify => ParagraphAlignment::Justify,
            Alignment::Left => ParagraphAlignment::Left,
            Alignment::Right => ParagraphAlignment::Right,
            Alignment::Center => ParagraphAlignment::Center,
            Alignment::Distribute => ParagraphAlignment::Distribute,
            Alignment::Split => ParagraphAlignment::Split,
        })
    }

    pub(crate) fn set_body_paragraph_alignment(
        &mut self, target: BodyParagraph, alignment: ParagraphAlignment,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        let (native, properties) = native_alignment(alignment);
        if shape.alignment == native {
            return Ok(applied(target, false));
        }
        let mods = ParaShapeMods { alignment: Some(native), ..ParaShapeMods::default() };
        self.apply_body_paragraph_shape_with(target, &mods, None, |core| {
            core.apply_para_format_native(target.section, target.paragraph, properties)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    pub(crate) fn body_paragraph_geometry(&self, target: BodyParagraph) -> Result<ParagraphGeometry, EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        Ok(ParagraphGeometry {
            margin_left: shape.margin_left,
            margin_right: shape.margin_right,
            indent: shape.indent,
            spacing_before: shape.spacing_before,
            spacing_after: shape.spacing_after,
        })
    }

    pub(crate) fn set_body_paragraph_geometry(
        &mut self, target: BodyParagraph, geometry: ParagraphGeometry,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let mods = ParaShapeMods {
            margin_left: Some(geometry.margin_left),
            margin_right: Some(geometry.margin_right),
            indent: Some(geometry.indent),
            spacing_before: Some(geometry.spacing_before),
            spacing_after: Some(geometry.spacing_after),
            ..ParaShapeMods::default()
        };
        let properties = format!(
            r#"{{"marginLeft":{},"marginRight":{},"indent":{},"spacingBefore":{},"spacingAfter":{}}}"#,
            geometry.margin_left, geometry.margin_right, geometry.indent,
            geometry.spacing_before, geometry.spacing_after,
        );
        self.apply_body_paragraph_shape(target, &mods, &properties)
    }

    pub(crate) fn body_percent_line_spacing(&self, target: BodyParagraph) -> Result<i32, EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        if shape.line_spacing_type != LineSpacingType::Percent || shape.attr3 & 0xf != 0
            || !(0..=500).contains(&shape.line_spacing)
            || (shape.line_spacing_v2 != 0 && shape.line_spacing_v2 != shape.line_spacing as u32)
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let document = self.core.document();
        // Reflow only updates the target; following stored anchors can overlap.
        if document.sections.len() != 1 || self.section_columns(target.section).map(|(count, _)| count) != Ok(1)
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok(shape.line_spacing)
    }

    pub(crate) fn set_body_percent_line_spacing(
        &mut self, target: BodyParagraph, percent: i32,
    ) -> Result<AppliedEdit, EditDocumentError> {
        // Hangul accepts 0–500% (문단 모양 › 줄 간격).
        if !(0..=500).contains(&percent) { return Err(EditDocumentError::InvalidRange); }
        self.body_percent_line_spacing(target)?;
        let (_, original) = supported_shape(&self.core, target)?;
        let mods = ParaShapeMods { line_spacing: Some(percent), ..ParaShapeMods::default() };
        let mut desired = mods.apply_to(original);
        desired.line_spacing_v2 = percent as u32;
        if original.line_spacing == percent { return Ok(applied(target, false)); }
        let properties = format!(r#"{{"lineSpacing":{percent}}}"#);
        self.apply_body_paragraph_shape_with(target, &mods, None, |core| {
            // Select the fully synchronized model before invoking the native
            // reflow. Never edit an existing resource shared by other styles.
            let info = &mut core.document_mut().doc_info;
            let index = info.para_shapes.iter().position(|shape| shape == &desired).unwrap_or(info.para_shapes.len());
            let id = u16::try_from(index).map_err(|_| EditDocumentError::UnsupportedContent)?;
            if index == info.para_shapes.len() {
                info.para_shapes.push(desired);
                info.raw_stream_dirty = true;
            }
            core.set_para_shape_id_native(target.section, target.paragraph, id).map_err(|_| EditDocumentError::EditFailed)?;
            core.apply_para_format_native(target.section, target.paragraph, &properties)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    fn apply_body_paragraph_shape(
        &mut self, target: BodyParagraph, mods: &ParaShapeMods, properties: &str,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.apply_body_paragraph_shape_with(target, mods, None, |core| {
            core.apply_para_format_native(target.section, target.paragraph, properties)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    fn apply_body_paragraph_shape_with(
        &mut self, target: BodyParagraph, mods: &ParaShapeMods, appended: Option<AppendedParagraphResource>,
        apply: impl FnOnce(&mut DocumentCore) -> Result<(), EditDocumentError>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (_, current_shape) = supported_shape(&self.core, target)?;
        let mut desired = mods.apply_to(current_shape);
        if let Some(percent) = mods.line_spacing { desired.line_spacing_v2 = percent as u32; }
        let reflows = mods.indent.is_some() || mods.line_spacing.is_some();
        self.apply_desired_paragraph_shape(target, desired, reflows, false, appended, apply)
    }

    /// The 줄 나눔 기준 of a body paragraph: 한글 단위, 영어 단위, 최소 공백 and 줄 격자.
    pub(crate) fn body_paragraph_breaking(&self, target: BodyParagraph) -> Result<ParagraphBreaking, EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        let english = match shape.break_latin_word.as_deref() {
            Some("HYPHENATION") => 1,
            Some("BREAK_WORD") => 2,
            Some(_) => 0,
            None => ((shape.attr1 >> 5) & 0x03).min(2) as u8,
        };
        Ok(ParagraphBreaking {
            korean_by_word: (shape.attr1 >> 7) & 1 == 0,
            english,
            minimum_space: 100 - (((shape.attr1 >> 9) & 0x7f).min(75) as u8),
            grid: (shape.attr1 >> 8) & 1 == 1,
        })
    }

    pub(crate) fn set_body_paragraph_breaking(
        &mut self, target: BodyParagraph, breaking: ParagraphBreaking,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if breaking.english > 2 || !(25..=100).contains(&breaking.minimum_space) {
            return Err(EditDocumentError::InvalidRange);
        }
        if self.body_paragraph_breaking(target)? == breaking {
            return Ok(applied(target, false));
        }
        let (_, current) = supported_shape(&self.core, target)?;
        let mut desired = current.clone();
        desired.raw_data = None;
        let condense = u32::from(100 - breaking.minimum_space);
        desired.attr1 = (desired.attr1 & !((0x03 << 5) | (1 << 7) | (1 << 8) | (0x7f << 9)))
            | (u32::from(breaking.english) << 5)
            | (u32::from(!breaking.korean_by_word) << 7)
            | (u32::from(breaking.grid) << 8)
            | (condense << 9);
        if desired.break_latin_word.is_some() {
            let lexical = ["KEEP_WORD", "HYPHENATION", "BREAK_WORD"][usize::from(breaking.english)];
            desired.break_latin_word = Some(lexical.to_string());
        }
        let staged = desired.clone();
        self.apply_desired_paragraph_shape(target, desired, true, false, None, move |core| {
            let info = &mut core.document_mut().doc_info;
            let index = info.para_shapes.iter().position(|shape| shape == &staged).unwrap_or(info.para_shapes.len());
            let id = u16::try_from(index).map_err(|_| EditDocumentError::UnsupportedContent)?;
            if index == info.para_shapes.len() {
                info.para_shapes.push(staged);
                info.raw_stream_dirty = true;
            }
            core.set_para_shape_id_native(target.section, target.paragraph, id)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    /// Whether a body paragraph is written from right to left.
    pub(crate) fn body_paragraph_rtl(&self, target: BodyParagraph) -> Result<bool, EditDocumentError> {
        directed_shape(&self.core, target).map(|shape| shape.hwpx_text_direction == Some(ParagraphTextDirection::Rtl))
    }

    /// Makes a body paragraph run from right to left, or takes that away again. The direction is kept
    /// in both formats; the lines are still laid out from the left.
    pub(crate) fn set_body_paragraph_rtl(&mut self, target: BodyParagraph, rtl: bool) -> Result<AppliedEdit, EditDocumentError> {
        if self.body_paragraph_rtl(target)? == rtl {
            return Ok(applied(target, false));
        }
        let current = directed_shape(&self.core, target)?;
        let original = &self.core.document().sections[target.section];
        if !raw_shape_can_rebuild(current) || !raw_section_can_rebuild(original, &copy_section_model(original)) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mut desired = current.clone();
        desired.raw_data = None;
        // HWP keeps the direction in two bits of the second attribute; neither is left to right.
        desired.attr2 &= !0x0c;
        desired.hwpx_text_direction = None;
        if rtl {
            let direction = ParagraphTextDirection::Rtl;
            desired.attr2 = direction.encode_attr2(desired.attr2).ok_or(EditDocumentError::UnsupportedContent)?;
            desired.hwpx_text_direction = Some(direction);
        }
        self.atomic_edit(|core| {
            let info = &mut core.document_mut().doc_info;
            let index = info.para_shapes.iter().position(|shape| shape == &desired).unwrap_or(info.para_shapes.len());
            let id = u16::try_from(index).map_err(|_| EditDocumentError::UnsupportedContent)?;
            if index == info.para_shapes.len() {
                info.para_shapes.push(desired);
                info.raw_stream_dirty = true;
            }
            core.set_para_shape_id_native(target.section, target.paragraph, id).map_err(|_| EditDocumentError::EditFailed)?;
            match directed_shape(core, target) {
                Ok(shape) if (shape.hwpx_text_direction == Some(ParagraphTextDirection::Rtl)) == rtl => Ok(()),
                _ => Err(EditDocumentError::EditFailed),
            }
        })?;
        Ok(applied(target, true))
    }

    /// 문단 모양's 확장 settings of a body paragraph.
    pub(crate) fn body_paragraph_options(&self, target: BodyParagraph) -> Result<ParagraphOptions, EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        let bit = |value: u32, index: u32| (value >> index) & 1 == 1;
        Ok(ParagraphOptions {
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
        })
    }

    /// Changes the 확장 settings that 문단 모양 edits. The paragraph kind and level are read-only here.
    pub(crate) fn set_body_paragraph_options(
        &mut self, target: BodyParagraph, options: ParagraphOptions,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if options.vertical_align > 3 {
            return Err(EditDocumentError::InvalidRange);
        }
        let current = self.body_paragraph_options(target)?;
        if options.kind != current.kind || options.level != current.level {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let changed = |wanted: bool, had: bool| (wanted != had).then_some(wanted);
        let mods = ParaShapeMods {
            widow_orphan: changed(options.widow_orphan, current.widow_orphan),
            keep_with_next: changed(options.keep_with_next, current.keep_with_next),
            keep_lines: changed(options.keep_lines, current.keep_lines),
            page_break_before: changed(options.page_break_before, current.page_break_before),
            font_line_height: changed(options.font_line_height, current.font_line_height),
            single_line: changed(options.single_line, current.single_line),
            auto_space_kr_en: changed(options.auto_space_korean_english, current.auto_space_korean_english),
            auto_space_kr_num: changed(options.auto_space_korean_number, current.auto_space_korean_number),
            vertical_align: (options.vertical_align != current.vertical_align).then_some(options.vertical_align),
            ..ParaShapeMods::default()
        };
        let mut properties = serde_json::Map::new();
        let mut put = |key: &str, value: Option<serde_json::Value>| {
            if let Some(value) = value {
                properties.insert(key.to_owned(), value);
            }
        };
        put("widowOrphan", mods.widow_orphan.map(Into::into));
        put("keepWithNext", mods.keep_with_next.map(Into::into));
        put("keepLines", mods.keep_lines.map(Into::into));
        put("pageBreakBefore", mods.page_break_before.map(Into::into));
        put("fontLineHeight", mods.font_line_height.map(Into::into));
        put("singleLine", mods.single_line.map(Into::into));
        put("autoSpaceKrEn", mods.auto_space_kr_en.map(Into::into));
        put("autoSpaceKrNum", mods.auto_space_kr_num.map(Into::into));
        put("verticalAlign", mods.vertical_align.map(Into::into));
        if properties.is_empty() {
            return Ok(applied(target, false));
        }
        let properties = serde_json::Value::Object(properties).to_string();
        let (_, shape) = supported_shape(&self.core, target)?;
        let desired = mods.apply_to(shape);
        self.apply_desired_paragraph_shape(target, desired, true, false, None, |core| {
            core.apply_para_format_native(target.section, target.paragraph, &properties)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    fn apply_desired_paragraph_shape(
        &mut self, target: BodyParagraph, desired: ParaShape, reflows: bool, single_page: bool,
        appended: Option<AppendedParagraphResource>,
        apply: impl FnOnce(&mut DocumentCore) -> Result<(), EditDocumentError>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (source_id, current_shape) = supported_shape(&self.core, target)?;
        if &desired == current_shape {
            return Ok(applied(target, false));
        }
        if !raw_shape_can_rebuild(current_shape) {
            return Err(EditDocumentError::UnsupportedContent);
        }

        let document = self.core.document();
        let original = &document.sections[target.section];
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        // 편집 용지의 줄 격자 사용 changed in a section with a 줄 격자: the engine lays the next
        // paragraph on the grid out again at once and moves the lines after it (Hangul 2024).
        let grid_toggled = original.section_def.line_grid > 0 && (desired.attr1 ^ current_shape.attr1) & (1 << 8) != 0;
        let mut without_after = desired.clone();
        without_after.spacing_after = current_shape.spacing_after;
        let next = target.paragraph + 1;
        let shift_following = desired.spacing_after != current_shape.spacing_after
            && &without_after == current_shape
            && next < original.paragraphs.len();
        let delta = if shift_following {
            // Stored lines keep their page-relative anchors. Shift the following
            // anchors with the spacing change only in a single, plain flow.
            if self.core.page_count() != 1
                || original.paragraphs.iter().enumerate().any(|(index, paragraph)| {
                    !super::supports_plain_body_edit(paragraph)
                        || (index > 0 && paragraph.column_type != ColumnBreakType::None)
                        || paragraph.controls.iter().any(|control| {
                            matches!(control, Control::ColumnDef(column) if column.column_count != 1)
                        })
                })
            {
                return Err(EditDocumentError::UnsupportedContent);
            }
            let difference = desired.spacing_after.checked_sub(current_shape.spacing_after)
                .ok_or(EditDocumentError::InvalidRange)?;
            // Paragraph distances use twice the resolution of stored line positions.
            let delta = difference / 2;
            shift_line_positions(&mut expected, next, delta)?;
            Some(delta)
        } else {
            None
        };
        let resources = &document.doc_info;
        let existing = resources.para_shapes.iter().position(|shape| shape == &desired);
        let expected_id = u16::try_from(existing.unwrap_or(resources.para_shapes.len()))
            .map_err(|_| EditDocumentError::UnsupportedContent)?;
        debug_assert_ne!(source_id, expected_id);
        let expected_resources = if existing.is_some() && appended.is_none() {
            document_resource_state(document)
        } else {
            let mut resources = resources.clone();
            if existing.is_none() {
                resources.para_shapes.push(desired.clone());
            }
            if let Some(resource) = appended {
                match resource {
                    AppendedParagraphResource::Tab(tab) => resources.tab_defs.push(tab),
                    AppendedParagraphResource::Numbering(numbering) => resources.numberings.push(*numbering),
                    AppendedParagraphResource::Bullet(bullet) => {
                        resources.bullets.push(bullet);
                        resources.bullet_count = resources.bullets.len() as u32;
                    }
                    AppendedParagraphResource::BorderFill(border) => resources.border_fills.push(*border),
                }
                resources.raw_stream_dirty = true;
            }
            document_resource_state_with_doc_info(document, &resources)
        };
        expected.paragraphs[target.paragraph].para_shape_id = expected_id;
        let other_sections = other_section_state(document, target.section);
        let raw_doc_info = resources.raw_stream.as_deref().map(bytes_digest);
        let original_doc_info_seal = resources.raw_provenance.clone();

        self.atomic_edit(|core| {
            if let Some(delta) = delta {
                shift_line_positions(&mut core.document_mut().sections[target.section], next, delta)?;
            }
            apply(core)?;
            let document = core.document();
            let (_, shape) = supported_shape(core, target).map_err(|_| EditDocumentError::EditFailed)?;
            if (shift_following && core.page_count() != 1)
                || !same_target_shape(shape, &desired)
                || (single_page && core.page_count() != 1)
                || !matches_section_from(&mut expected, &document.sections[target.section], target.paragraph,
                    reflows, grid_toggled)
                || other_section_state(document, target.section) != other_sections
                || document_resource_state(document) != expected_resources
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw_doc_info
                || document.doc_info.raw_provenance != original_doc_info_seal
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        })?;
        Ok(applied(target, true))
    }
}

fn shift_line_positions(section: &mut Section, first: usize, delta: i32) -> Result<(), EditDocumentError> {
    let shifted = |position: i32| {
        position.checked_add(delta).filter(|&value| value >= 0).ok_or(EditDocumentError::UnsupportedContent)
    };
    for paragraph in &mut section.paragraphs[first..] {
        for row in &mut paragraph.line_segs {
            row.vertical_pos = shifted(row.vertical_pos)?;
        }
        if let Some(positions) = &mut paragraph.source_line_seg_vertical_pos {
            for position in positions {
                *position = shifted(*position)?;
            }
        }
    }
    Ok(())
}

pub(super) fn basic_numbering_formats(pattern: BasicNumberingPattern) -> [String; 7] {
    std::array::from_fn(|index| {
        let slot = index + 1;
        match pattern {
            BasicNumberingPattern::Decimal => format!("^{slot}."),
            BasicNumberingPattern::Parenthesized => format!("(^{slot})"),
            BasicNumberingPattern::ClosingParenthesis => format!("^{slot})"),
        }
    })
}

/// The number kinds of 한글 2024's new 문단 번호, by HWP code, for levels 1 to 10: 1. 가. 1) 가)
/// (1) (가) ① ㉮, and two levels with no text.
const HANGUL_NUMBER_FORMATS: [u8; 10] = [0, 8, 0, 8, 0, 8, 1, 9, 0, 0];
const HANGUL_NUMBER_TEXTS: [&str; 10] = ["^1.", "^2.", "^3)", "^4)", "(^5)", "(^6)", "^7", "^8", "", ""];
/// Left aligned, 번호 너비를 실제 문자열 너비에 따름 and 자동 내어 쓰기, 본문과의 거리 50%.
const HANGUL_NUMBER_HEAD_ATTR: u32 = (1 << 2) | (1 << 3);

/// 한글 2024's new 문단 번호 (measured 2026-12-13: 문단 번호 적용 on a new document, saved as HWP
/// and HWPX). Levels 8 to 10 are stored as the extension the engine writes to both formats; HWP
/// before 5.1 has no room for them.
pub(super) fn hangul_default_numbering(extended: bool) -> Numbering {
    let head = |level: usize| {
        let number_format = HANGUL_NUMBER_FORMATS[level];
        NumberingHead {
            attr: HANGUL_NUMBER_HEAD_ATTR | (u32::from(number_format) << 5),
            width_adjust: 0,
            text_distance: 50,
            char_shape_id: u32::MAX,
            number_format,
        }
    };
    let extension = (0..10).map(|level| {
        let head = head(level);
        let checkable = u8::from(matches!(head.number_format, 1 | 9));
        let format = match head.number_format {
            1 => "CIRCLED_DIGIT",
            8 => "HANGUL_SYLLABLE",
            9 => "CIRCLED_HANGUL_SYLLABLE",
            _ => "DIGIT",
        };
        let attributes = format!(
            "start=\"1\" level=\"{}\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"1\" widthAdjust=\"0\" \
             textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"{format}\" charPrIDRef=\"4294967295\" checkable=\"{checkable}\"",
            level + 1,
        );
        match HANGUL_NUMBER_TEXTS[level] {
            "" => format!("<hh:paraHead {attributes}/>"),
            text => format!("<hh:paraHead {attributes}>{text}</hh:paraHead>"),
        }
    }).collect::<String>();
    Numbering {
        heads: std::array::from_fn(head),
        level_formats: std::array::from_fn(|level| HANGUL_NUMBER_TEXTS[level].to_owned()),
        start_number: 0,
        level_start_numbers: [1; 7],
        raw_para_heads: extended.then_some(extension),
        raw_para_heads_namespaces: extended.then(|| vec![("hh".to_owned(), "http://www.hancom.co.kr/hwpml/2011/head".to_owned())]),
        ..Numbering::default()
    }
}

pub(super) fn is_basic_numbering(definition: &Numbering) -> bool {
    use BasicNumberingPattern::*;
    definition.heads.iter().all(|head| head.number_format == 0)
        && definition.level_start_numbers.iter().all(|start| (1..=65535).contains(start))
        && u32::from(definition.start_number) == definition.level_start_numbers[0]
        && [Decimal, Parenthesized, ClosingParenthesis].into_iter()
            .any(|pattern| definition.level_formats == basic_numbering_formats(pattern))
}

fn valid_style_name(name: &str) -> bool {
    !name.is_empty() && name.trim() == name && name.encode_utf16().count() <= 80
        && !name.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

#[cfg(windows)]
fn normalized_style_name(name: &str) -> Result<String, EditDocumentError> {
    #[link(name = "normaliz")]
    extern "system" {
        fn NormalizeString(form: i32, source: *const u16, length: i32, target: *mut u16, capacity: i32) -> i32;
    }

    const NFC: i32 = 1;
    if name.is_empty() {
        return Ok(String::new());
    }
    let source: Vec<_> = name.encode_utf16().collect();
    let length = i32::try_from(source.len()).map_err(|_| EditDocumentError::InvalidRange)?;
    // Windows reports the NFC output size when called without a destination buffer.
    let capacity = unsafe { NormalizeString(NFC, source.as_ptr(), length, std::ptr::null_mut(), 0) };
    if capacity <= 0 {
        return Err(EditDocumentError::InvalidRange);
    }
    let mut output = vec![0; capacity as usize];
    // Both UTF-16 buffers remain live and the supplied lengths are in code units.
    let written = unsafe { NormalizeString(NFC, source.as_ptr(), length, output.as_mut_ptr(), capacity) };
    if written <= 0 || written > capacity {
        return Err(EditDocumentError::InvalidRange);
    }
    String::from_utf16(&output[..written as usize]).map_err(|_| EditDocumentError::InvalidRange)
}

#[cfg(not(windows))]
fn normalized_style_name(name: &str) -> Result<String, EditDocumentError> {
    Ok(name.to_owned())
}

/// The track-change record of the engine's blank template (`saved/blank2010.hwp`).
/// Hangul saved that template with 1028 non-zeroed bytes after the leading 56, so
/// the exact payload is known content, the same in every document the engine
/// creates; any other non-zero payload stays opaque.
fn blank_template_track_change() -> &'static Option<Vec<u8>> {
    use ::rhwp::parser::tags::HWPTAG_TRACKCHANGE;
    static RECORD: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    RECORD.get_or_init(|| {
        let blank = crate::new_document(crate::NewDocument::default()).ok()?;
        let records = &blank.inner.core.document().doc_info.extra_records;
        let payload = records.iter().find(|record| record.tag_id == HWPTAG_TRACKCHANGE && record.level == 1)
            .map(|record| record.data.clone());
        payload
    })
}

fn style_references_exist(resources: &DocInfo, style: &Style) -> bool {
    usize::from(style.para_shape_id) < resources.para_shapes.len()
        && usize::from(style.char_shape_id) < resources.char_shapes.len()
}

fn portable_style_label(value: &str, empty_allowed: bool) -> bool {
    (empty_allowed || !value.trim().is_empty()) && value.encode_utf16().count() <= 250
        && !value.chars().any(|ch| ch.is_control())
}

fn portable_import_name(
    original: &str, empty_allowed: bool, used: &mut std::collections::HashSet<String>,
) -> Result<String, EditDocumentError> {
    if !portable_style_label(original, empty_allowed) {
        return Err(EditDocumentError::InvalidRange);
    }
    if original.is_empty() || used.insert(normalized_style_name(original)?) {
        return Ok(original.to_owned());
    }
    let prefix: String = original.chars().scan(0, |length, ch| {
        *length += ch.len_utf16();
        (*length <= 225).then_some(ch)
    }).collect();
    for suffix in 1..=256 {
        let candidate = format!("{prefix} (가져옴 {suffix})");
        if used.insert(normalized_style_name(&candidate)?) {
            return Ok(candidate);
        }
    }
    Err(EditDocumentError::InvalidRange)
}


fn portable_empty_border(info: &DocInfo, id: u16) -> bool {
    let Some(index) = id.checked_sub(1) else { return true; };
    info.border_fills.get(usize::from(index)).is_some_and(|border| {
        let fill = &border.fill;
        let transparent = matches!(fill.fill_type, FillType::None | FillType::Solid)
            && fill.alpha == 0 && fill.gradient.is_none() && fill.image.is_none()
            && fill.solid.as_ref().is_none_or(|solid| {
                solid.background_color == u32::MAX && solid.pattern_type == -1
            });
        border.attr == 0 && border.borders.iter().all(|line| {
            line.line_type == BorderLineType::None && line.width == 0 && line.color == 0
        })
            && border.center_line == Default::default()
            && !border.three_d && transparent
            && border.raw_data.as_deref().is_none_or(|raw| raw == serialize_border_fill(border))
    })
}

fn portable_border_decoration(info: &DocInfo, id: u16) -> Result<Option<serde_json::Value>, EditDocumentError> {
    if portable_empty_border(info, id) {
        return Ok(None);
    }
    let unsupported = EditDocumentError::UnsupportedContent;
    let index = usize::from(id.checked_sub(1).ok_or(unsupported)?);
    let border = info.border_fills.get(index).ok_or(unsupported)?;
    let fill = &border.fill;
    let line = border.borders[0];
    let solid = fill.solid.as_ref().filter(|solid| {
        solid.pattern_type == -1 && solid.background_color <= 0x00ff_ffff && solid.pattern_color <= 0x00ff_ffff
    }).ok_or(unsupported)?;
    if border.attr != 0 || border.three_d || border.center_line != Default::default()
        || line.line_type != BorderLineType::Solid || line.width > 15 || line.color > 0x00ff_ffff
        || border.borders != [line; 4] || fill.fill_type != FillType::Solid
        || fill.alpha != 0 || fill.gradient.is_some() || fill.image.is_some()
        || border.raw_data.as_deref().is_some_and(|raw| raw != serialize_border_fill(border))
    {
        return Err(unsupported);
    }
    let side = serde_json::json!({ "type": 1, "width": line.width, "color": portable_rgb(line.color) });
    Ok(Some(serde_json::json!({
        "borderLeft": side, "borderRight": side, "borderTop": side, "borderBottom": side,
        "fillType": "solid", "fillColor": portable_rgb(solid.background_color),
        "patternColor": portable_rgb(solid.pattern_color), "patternType": -1,
    })))
}

fn portable_rgb(bgr: u32) -> String {
    format!("#{:02x}{:02x}{:02x}", bgr as u8, (bgr >> 8) as u8, (bgr >> 16) as u8)
}


fn portable_horizontal_geometry(units: i32) -> Option<serde_json::Value> {
    // Legacy v1 stores one decimal CSS pixel and imports at 150 native units per pixel.
    if !(-150_000..=150_000).contains(&units) || units % 15 != 0 {
        return None;
    }
    Some(if units % 150 == 0 {
        serde_json::json!(units / 150)
    } else {
        serde_json::json!(f64::from(units) / 150.0)
    })
}

fn portable_paragraph_shapes(
    core: &DocumentCore, format: crate::DocumentFormat,
    outline_definition: &std::cell::OnceCell<Result<serde_json::Value, EditDocumentError>>,
    para: u16, chars: u16,
) -> Result<(serde_json::Value, serde_json::Value), EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let info = &core.document().doc_info;
    let para = &info.para_shapes[usize::from(para)];
    let tab = info.tab_defs.get(usize::from(para.tab_def_id)).ok_or(unsupported)?;
    let paragraph_decoration = portable_border_decoration(info, para.border_fill_id)?;
    let margin_left = portable_horizontal_geometry(para.margin_left).ok_or(unsupported)?;
    let margin_right = portable_horizontal_geometry(para.margin_right).ok_or(unsupported)?;
    let indent = portable_horizontal_geometry(para.indent).ok_or(unsupported)?;
    const PARA_BITS: u32 = 0x1ff | (0x7f << 16);
    const OUTLINE_BITS: u32 = 0x1f << 23;
    let outline_bits = para.attr1 & OUTLINE_BITS;
    let outline = match para.head_type {
        HeadType::None if para.para_level == 0 && outline_bits == 0 => None,
        HeadType::Outline if para.para_level <= 6
            && (outline_bits == ((1 << 23) | (u32::from(para.para_level) << 25))
                || para.raw_data.is_none() && outline_bits == 0) =>
        {
            let definition = outline_definition.get_or_init(|| portable_section_outline(core, format))
                .as_ref().map_err(|_| unsupported)?;
            Some(serde_json::json!({ "level": para.para_level, "definition": definition }))
        }
        _ => return Err(unsupported),
    };
    if !raw_shape_can_rebuild(para) || para.attr1 & !(PARA_BITS | OUTLINE_BITS) != 0
        // LTR is what Hangul 2024 writes for an ordinary paragraph; the package leaves it out.
        || para.attr2 & !0x38 != 0 || !matches!(para.hwpx_text_direction, None | Some(ParagraphTextDirection::Ltr))
        || para.suppress_line_numbers || para.numbering_id != 0 || para.line_spacing_type != LineSpacingType::Percent
        || para.attr3 & !3 != 0 || !(0..=1000).contains(&para.line_spacing)
        || para.line_spacing_v2 != 0 && para.line_spacing_v2 != para.line_spacing as u32
        || para.attr1 & (1 << 8) == 0
        || para.spacing_before != 0 || para.spacing_after != 0
        || para.border_spacing != [0; 4]
        || tab.attr & !3 != 0 || tab.tabs.len() > 32
        || tab.tabs.iter().any(|stop| !(1..=283465).contains(&stop.position) || stop.tab_type > 3 || stop.fill_type > 3)
        || tab.tabs.windows(2).any(|pair| pair[0].position >= pair[1].position)
        || tab.raw_data.as_deref().is_some_and(|raw| raw != serialize_tab_def(tab))
    {
        return Err(unsupported);
    }
    let english = (para.attr1 >> 5) & 3;
    if english > 2 || para.break_latin_word.as_deref().is_some_and(|value| value != "KEEP_WORD" || english != 0) {
        return Err(unsupported);
    }
    let alignment = match para.alignment {
        Alignment::Justify => "justify", Alignment::Left => "left", Alignment::Right => "right",
        Alignment::Center => "center", Alignment::Distribute => "distribute", Alignment::Split => "distribute-space",
    };
    let flag = |word: u32, bit: u32| word & (1 << bit) != 0;
    let mut paragraph = serde_json::json!({
        "alignment": alignment, "lineSpacingType": "Percent", "lineSpacing": para.line_spacing,
        "marginLeft": margin_left, "marginRight": margin_right, "indent": indent,
        "spacingBefore": 0, "spacingAfter": 0,
        "widowOrphan": flag(para.attr1, 16), "keepWithNext": flag(para.attr1, 17),
        "keepLines": flag(para.attr1, 18), "pageBreakBefore": flag(para.attr1, 19),
        "verticalAlign": (para.attr1 >> 20) & 3, "fontLineHeight": flag(para.attr1, 22), "singleLine": false,
        "autoSpaceKrEn": flag(para.attr2, 4), "autoSpaceKrNum": flag(para.attr2, 5),
        "englishBreakUnit": english, "koreanBreakUnit": (para.attr1 >> 7) & 1,
        "borderConnect": false, "borderIgnoreMargin": false,
    });
    if let Some(outline) = outline {
        paragraph["outline"] = outline;
    }
    if tab.auto_tab_left || tab.auto_tab_right || !tab.tabs.is_empty() {
        let stops: Vec<_> = tab.tabs.iter().map(|stop| serde_json::json!({
            "position": stop.position, "type": stop.tab_type, "fill": stop.fill_type,
        })).collect();
        paragraph["tabs"] = serde_json::json!({
            "autoLeft": tab.auto_tab_left, "autoRight": tab.auto_tab_right, "stops": stops,
        });
    }
    if let Some(mut decoration) = paragraph_decoration {
        decoration["borderSpacing"] = serde_json::json!([0, 0, 0, 0]);
        paragraph["decoration"] = decoration;
    }
    Ok((paragraph, portable_character_shape(info, chars)?))
}

fn portable_character_shape(info: &DocInfo, id: u16) -> Result<serde_json::Value, EditDocumentError> {
    use ::rhwp::model::style::UnderlineType;
    let unsupported = EditDocumentError::UnsupportedContent;
    let chars = info.char_shapes.get(usize::from(id)).ok_or(unsupported)?;
    let character_decoration = portable_border_decoration(info, chars.border_fill_id)?;
    if chars.raw_data.as_deref().is_some_and(|raw| raw != serialize_char_shape(chars))
        || chars.use_font_space || chars.attr & ((1 << 17) | (1 << 31)) != 0
        || chars.strikethrough && chars.attr & (7 << 18) > (2 << 18)
        || !(100..=20000).contains(&chars.base_size) || chars.ratios.contains(&0) || chars.relative_sizes.contains(&0)
        || chars.shadow_type > 2 || chars.outline_type > 6 || chars.emphasis_dot > 15
        || chars.underline_shape > 16 || chars.strike_shape > 16
        || [chars.underline_color, chars.strike_color, chars.text_color, chars.shadow_color]
            .into_iter().any(|color| color > 0x00ff_ffff)
        || chars.shade_color != u32::MAX && chars.shade_color > 0x00ff_ffff
    {
        return Err(unsupported);
    }
    let fonts = chars.font_ids.iter().enumerate()
        .map(|(language, id)| portable_font_name(info, language, *id).ok_or(unsupported))
        .collect::<Result<Vec<_>, _>>()?;
    let underline = match chars.underline_type {
        UnderlineType::None => "None", UnderlineType::Bottom => "Bottom", UnderlineType::Top => "Top",
    };
    let mut character = serde_json::json!({
        "fontFamilies": fonts, "fontSize": chars.base_size,
        "bold": chars.bold, "italic": chars.italic, "underline": underline != "None", "underlineType": underline,
        "underlineColor": portable_rgb(chars.underline_color), "strikethrough": chars.strikethrough,
        "strikeColor": portable_rgb(chars.strike_color), "textColor": portable_rgb(chars.text_color),
        "shadeColor": portable_rgb(chars.shade_color), "shadowType": chars.shadow_type,
        "shadowColor": portable_rgb(chars.shadow_color),
        "shadowOffsetX": chars.shadow_offset_x, "shadowOffsetY": chars.shadow_offset_y,
        "outlineType": chars.outline_type, "subscript": chars.subscript, "superscript": chars.superscript,
        "emboss": chars.emboss, "engrave": chars.engrave, "emphasisDot": chars.emphasis_dot,
        "underlineShape": chars.underline_shape, "strikeShape": chars.strike_shape, "kerning": chars.kerning,
        "ratios": chars.ratios, "spacings": chars.spacings, "relativeSizes": chars.relative_sizes, "charOffsets": chars.char_offsets,
    });
    if let Some(decoration) = character_decoration {
        character["decoration"] = decoration;
    }
    Ok(character)
}

fn portable_font_name(info: &DocInfo, language: usize, id: u16) -> Option<&str> {
    let faces = info.font_faces.get(language)?;
    let face = faces.get(usize::from(id))?;
    (portable_style_label(&face.name, false) && face.subst_font.is_none()
        && !face.is_embedded && face.resolved_bin_data_id.is_none() && face.bin_item_id_ref.is_empty()
        && faces.iter().filter(|other| other.name == face.name).count() == 1)
        .then_some(face.name.as_str())
}

fn portable_single_font_change(
    info: &DocInfo, source: &CharShape, current: &serde_json::Value, requested: &serde_json::Value,
) -> Option<CharShapeMods> {
    let current = current.as_array()?;
    let requested = requested.as_array()?;
    if current.len() != source.font_ids.len() || requested.len() != source.font_ids.len() {
        return None;
    }
    let mut changes = current.iter().zip(requested).enumerate().filter(|(_, (old, new))| old != new);
    let (language, (_, new)) = changes.next()?;
    if changes.next().is_some() {
        return None;
    }
    let name = new.as_str()?;
    let faces = info.font_faces.get(language)?;
    let id = u16::try_from(faces.iter().position(|face| face.name == name)?).ok()?;
    if portable_font_name(info, language, id) != Some(name) {
        return None;
    }
    let mut font_ids = source.font_ids;
    font_ids[language] = id;
    Some(CharShapeMods { font_ids: Some(font_ids), ..CharShapeMods::default() })
}

fn portable_character_binding(
    info: &DocInfo, requested: &serde_json::Value,
) -> Result<(u16, Option<CharShape>), EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let size = requested["fontSize"].as_i64().and_then(|size| i32::try_from(size).ok())
        .filter(|size| (100..=20000).contains(size)).ok_or(unsupported)?;
    let mut existing = None;
    let mut addition: Option<CharShape> = None;
    let mut ambiguous_addition = false;
    for (index, source) in info.char_shapes.iter().enumerate() {
        let id = u16::try_from(index).map_err(|_| unsupported)?;
        let Ok(mut projection) = portable_character_shape(info, id) else { continue; };
        if projection == *requested {
            // An unreferenced exact resource can be reused, but an alias cannot be chosen.
            if existing.replace(id).is_some() {
                return Err(unsupported);
            }
            continue;
        }
        let mods = if projection["fontFamilies"] == requested["fontFamilies"] {
            projection["fontSize"] = serde_json::json!(size);
            CharShapeMods { base_size: Some(size), ..CharShapeMods::default() }
        } else {
            if source.base_size != size {
                continue;
            }
            let Some(mods) = portable_single_font_change(
                info, source, &projection["fontFamilies"], &requested["fontFamilies"],
            ) else { continue; };
            projection["fontFamilies"] = requested["fontFamilies"].clone();
            mods
        };
        if projection != *requested {
            continue;
        }
        let candidate = mods.apply_to(source);
        if let Some(current) = &addition {
            ambiguous_addition |= record_digest(current) != record_digest(&candidate);
        } else {
            addition = Some(candidate);
        }
    }
    if let Some(id) = existing {
        return Ok((id, None));
    }
    if ambiguous_addition {
        return Err(unsupported);
    }
    let id = u16::try_from(info.char_shapes.len()).map_err(|_| unsupported)?;
    Ok((id, Some(addition.ok_or(unsupported)?)))
}


fn style_shapes(resources: &DocInfo, id: u8) -> Result<(u16, u16), EditDocumentError> {
    let style = resources.styles.get(usize::from(id)).filter(|style| style.style_type == 0)
        .ok_or(EditDocumentError::InvalidRange)?;
    if !style_references_exist(resources, style) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok((style.para_shape_id, style.char_shape_id))
}

#[derive(PartialEq)]
struct FlatTableStyleOrder {
    table: crate::TableAddress,
    // Row-major cell order, with every paragraph in source order.
    cells: Vec<u8>,
    cell_paragraph_counts: Vec<usize>,
    caption: Option<FlatTableCaptionStyle>,
}

#[derive(Clone, Copy, PartialEq)]
struct FlatTableCaptionStyle {
    style: u8,
    direction: ::rhwp::model::shape::CaptionDirection,
    bounds: crate::Rect,
}


enum ImportedParagraphShape {
    Existing(u16),
    Append(ParaShape),
}

fn existing_shape<T: Clone + serde::Serialize>(
    entries: &[T], source: &T, normalize: impl Fn(&mut T),
) -> Result<u16, EditDocumentError> {
    let fingerprint = |entry: &T| {
        let mut entry = entry.clone();
        normalize(&mut entry);
        record_digest(&entry)
    };
    let wanted = fingerprint(source);
    entries.iter().position(|entry| fingerprint(entry) == wanted)
        .and_then(|id| u16::try_from(id).ok())
        .ok_or(EditDocumentError::UnsupportedContent)
}

fn section_outline_definition(core: &DocumentCore) -> Result<(u16, &Numbering), EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let document = core.document();
    let [section] = document.sections.as_slice() else { return Err(unsupported); };
    let id = section.section_def.outline_numbering_id;
    let index = usize::from(id.checked_sub(1).ok_or(unsupported)?);
    let definition = document.doc_info.numberings.get(index).ok_or(unsupported)?;
    if definition.heads.iter().any(|head| head.char_shape_id != u32::MAX
        || head.attr & !0x1ff != 0 || head.attr & 3 == 3 || head.number_format > 14)
        || definition.level_formats.iter().any(|format| format.is_empty()
            || format.chars().count() > 500 || format.chars().any(char::is_control))
    {
        return Err(unsupported);
    }
    Ok((id, definition))
}

fn certify_section_outline(core: &DocumentCore, id: u16) -> Result<(), EditDocumentError> {
    let catalog: Vec<serde_json::Value> = serde_json::from_str(&core.get_agent_numbering_definitions_native())
        .map_err(|_| EditDocumentError::UnsupportedContent)?;
    if !catalog.iter().any(|entry| entry["id"].as_u64() == Some(u64::from(id))
        && entry["editable"].as_bool() == Some(true))
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(())
}

pub(super) fn certified_portable_section_outline(
    core: &DocumentCore, format: crate::DocumentFormat,
) -> Result<(u16, &Numbering, usize), EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let (id, definition) = section_outline_definition(core)?;
    let mut owners = core.document().sections[0].paragraphs.iter().enumerate().flat_map(|(index, paragraph)| {
        paragraph.controls.iter().filter_map(move |control| match control {
            Control::SectionDef(owner) => Some((index, owner.outline_numbering_id)),
            _ => None,
        })
    });
    if owners.next() != Some((0, id)) || owners.next().is_some() {
        return Err(unsupported);
    }
    // The catalog compares the complete original HWP record or HWPX heads
    // to the corresponding canonical writer before a projection is permitted.
    certify_section_outline(core, id)?;
    let count = match format {
        crate::DocumentFormat::Hwp if definition.raw_data.is_some() && definition.raw_para_heads.is_none() => 7,
        crate::DocumentFormat::Hwpx if definition.raw_data.is_none()
            && definition.raw_para_heads.as_ref().is_some_and(|xml| xml.matches("<hh:paraHead ").count() == 10)
            && definition.raw_para_heads_namespaces.as_ref().is_some_and(|bindings| {
                bindings.iter().any(|(prefix, uri)| prefix == "hh" && uri == "http://www.hancom.co.kr/hwpml/2011/head")
            }) => 10,
        _ => return Err(unsupported),
    };
    if definition.heads.iter().any(|head| (head.attr >> 5) & 15 != u32::from(head.number_format))
        || definition.level_formats.iter().flat_map(|value| value.chars()).any(|character| {
            let code = u32::from(character);
            (0xfdd0..=0xfdef).contains(&code) || code & 0xffff >= 0xfffe
        })
    {
        return Err(unsupported);
    }
    Ok((id, definition, count))
}

fn portable_section_outline(
    core: &DocumentCore, format: crate::DocumentFormat,
) -> Result<serde_json::Value, EditDocumentError> {
    let (_, definition, count) = certified_portable_section_outline(core, format)?;
    // Canonical stored HWPX heads 8–10 have passed the byte-exact check
    // against the writer's same repeated seventh-head representation above.
    let levels: Vec<_> = (0..count).map(|level| {
        let index = level.min(6);
        let head = &definition.heads[index];
        serde_json::json!({
            "attributes": head.attr & 31, "numberFormat": head.number_format,
            "widthAdjust": head.width_adjust, "textDistance": head.text_distance, "marker": null,
            "format": definition.level_formats[index], "start": definition.level_start_numbers[index],
        })
    }).collect();
    Ok(serde_json::json!({ "start": definition.start_number, "levels": levels }))
}

fn same_outline_definition(a: &Numbering, b: &Numbering) -> bool {
    record_digest(a) == record_digest(b) && a.raw_data == b.raw_data
        && a.raw_para_heads == b.raw_para_heads && a.raw_para_heads_namespaces == b.raw_para_heads_namespaces
}

fn imported_character_shape(
    from: &DocInfo, to: &DocInfo, shape: u16,
    formats: Option<(crate::DocumentFormat, crate::DocumentFormat)>,
) -> Result<u16, EditDocumentError> {
    let cross_format = formats.is_some_and(|(from, to)| from != to);
    let mut chars = from.char_shapes.get(usize::from(shape)).ok_or(EditDocumentError::UnsupportedContent)?.clone();
    let remap_border = !matching_border(from, to, chars.border_fill_id, cross_format);
    if cross_format || remap_border {
        if chars.raw_data.as_ref().is_some_and(|raw| *raw != serialize_char_shape(&chars)) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        chars.raw_data = None;
    }
    if remap_border {
        if formats.is_none() {
            return Err(EditDocumentError::UnsupportedContent);
        }
        chars.border_fill_id = remap_basic_border(from, to, chars.border_fill_id, cross_format)?;
    }
    for (slot, id) in chars.font_ids.iter_mut().enumerate() {
        let font = from.font_faces.get(slot).and_then(|fonts| fonts.get(usize::from(*id)))
            .ok_or(EditDocumentError::UnsupportedContent)?;
        if font.is_embedded || font.resolved_bin_data_id.is_some() || !font.bin_item_id_ref.is_empty()
            || font.subst_font.as_ref().is_some_and(|substitute| {
                substitute.is_embedded || substitute.resolved_bin_data_id.is_some()
                    || !substitute.bin_item_id_ref.is_empty()
            })
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let fonts = to.font_faces.get(slot).ok_or(EditDocumentError::UnsupportedContent)?;
        *id = existing_shape(fonts, font, |font| {
            if cross_format { normalize_cross_format_font(font); }
        })?;
    }
    existing_shape(&to.char_shapes, &chars, |shape| {
        if (!cross_format && !remap_border) || shape.raw_data.as_ref().is_some_and(|raw| *raw == serialize_char_shape(shape)) {
            shape.raw_data = None;
        }
    })
}

fn normalize_cross_format_font(font: &mut Font) {
    if font.raw_data.as_ref().is_some_and(|raw| *raw == serialize_face_name(font)) {
        font.raw_data = None;
    }
    if font.hwpx_type_origin.as_ref().and_then(|origin| origin.native_type()) == Some(font.alt_type) {
        font.hwpx_type_origin = None;
    }
}

/// HWP records a transparent, unpatterned color as solid; HWPX represents
/// the same sentinel brush with no active fill.
fn transparent_unpatterned_fill(fill: &Fill) -> bool {
    matches!(fill.fill_type, FillType::None | FillType::Solid)
        && fill.alpha == 0 && fill.gradient.is_none() && fill.image.is_none()
        && fill.solid.as_ref().is_some_and(|solid| {
            solid.background_color == u32::MAX && solid.pattern_type == -1
        })
}

fn border_fingerprint(original: &BorderFill, cross_format: bool) -> [u8; 32] {
    let mut border = original.clone();
    if cross_format {
        if border.raw_data.as_ref().is_some_and(|raw| *raw == serialize_border_fill(original)) {
            border.raw_data = None;
        }
        if transparent_unpatterned_fill(&border.fill) {
            border.fill.fill_type = FillType::None;
            border.fill.solid = None;
        }
    }
    record_digest(&border)
}

fn matching_border(from: &DocInfo, to: &DocInfo, id: u16, cross_format: bool) -> bool {
    let Some(index) = id.checked_sub(1).map(usize::from) else { return true };
    from.border_fills.get(index).zip(to.border_fills.get(index)).is_some_and(|(from, to)| {
        from.fill.image.is_none() && from.fill.fill_type != FillType::Image
            && border_fingerprint(from, cross_format) == border_fingerprint(to, cross_format)
    })
}

/// A solid, four-sided line without a brush, diagonal, centre line or 3D flag.
fn basic_line_border(border: &BorderFill, cross_format: bool) -> bool {
    let line = border.borders[0];
    line.line_type == BorderLineType::Solid && line.width <= 15
        && line.color <= 0x00ff_ffff && border.borders == [line; 4]
        && border.attr == 0 && !border.three_d && border.center_line == Default::default()
        && border.diagonal == Default::default()
        && (border.fill == Fill::default() || cross_format && transparent_unpatterned_fill(&border.fill))
        && border.raw_data.as_ref().is_none_or(|raw| *raw == serialize_border_fill(border))
}

fn remap_basic_border(from: &DocInfo, to: &DocInfo, id: u16, cross_format: bool) -> Result<u16, EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let index = usize::from(id.checked_sub(1).ok_or(unsupported)?);
    let border = from.border_fills.get(index).ok_or(unsupported)?;
    if !basic_line_border(border, cross_format) {
        return Err(unsupported);
    }
    // BorderFill equality includes the stored binary record. Only reuse a
    // uniquely matching existing resource when its source ID is unavailable.
    // Between HWP and HWPX the stored record and the empty brush differ in
    // representation only, so the normalized fingerprint decides instead.
    let wanted = border_fingerprint(border, true);
    let mut matches = to.border_fills.iter().enumerate().filter(|(_, candidate)| {
        if cross_format {
            candidate.fill.image.is_none() && candidate.fill.fill_type != FillType::Image
                && border_fingerprint(candidate, true) == wanted
        } else {
            *candidate == border
        }
    });
    let (index, _) = matches.next().ok_or(unsupported)?;
    if matches.next().is_some() {
        return Err(unsupported);
    }
    u16::try_from(index + 1).map_err(|_| unsupported)
}

fn matches_section(expected: &mut Section, actual: &Section, paragraph: usize, allows_reflow: bool) -> bool {
    matches_section_from(expected, actual, paragraph, allows_reflow, false)
}

/// [`matches_section`]; with `later_lines`, the line records of the paragraphs after the target
/// may change too (a paragraph joining or leaving the 줄 격자 moves the next one on the grid
/// and the lines after it at once).
fn matches_section_from(expected: &mut Section, actual: &Section, paragraph: usize, allows_reflow: bool, later_lines: bool) -> bool {
    if allows_reflow {
        let last = if later_lines { actual.paragraphs.len().min(expected.paragraphs.len()) } else { paragraph + 1 };
        for index in paragraph..last.max(paragraph + 1) {
            let Some(after) = actual.paragraphs.get(index) else { return false };
            let Some(before) = expected.paragraphs.get_mut(index) else { return false };
            // The engine may regenerate the target's cached line layout.
            before.line_segs.clone_from(&after.line_segs);
            before.layout_only_fill_lines = after.layout_only_fill_lines;
            before.hwpx_axis_shift = after.hwpx_axis_shift;
        }
    }
    section_model_digest(expected) == section_model_digest(actual)
}

fn supported_shape(core: &DocumentCore, target: BodyParagraph) -> Result<(u16, &ParaShape), EditDocumentError> {
    let paragraph = super::formattable_paragraph(core, target)?;
    let document = core.document();
    let section = &document.sections[target.section];
    let shape = document.doc_info.para_shapes.get(usize::from(paragraph.para_shape_id))
        .ok_or(EditDocumentError::UnsupportedContent)?;
    let unsupported_alignment = shape.raw_data.as_deref().is_some_and(|raw| {
        raw.get(..4).and_then(|flag| <[u8; 4]>::try_from(flag).ok())
            .is_none_or(|flag| (u32::from_le_bytes(flag) >> 2) & 0x07 > 5)
    });
    if document.header.distribution || document.header.encrypted
        || matches!(shape.hwpx_text_direction, Some(ParagraphTextDirection::Rtl | ParagraphTextDirection::Unknown(_)))
        || unsupported_alignment
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok((paragraph.para_shape_id, shape))
}

/// The shape of a paragraph whose direction can be read and changed: [`supported_shape`] refuses one
/// that already runs from right to left.
fn directed_shape(core: &DocumentCore, target: BodyParagraph) -> Result<&ParaShape, EditDocumentError> {
    let paragraph = super::formattable_paragraph(core, target)?;
    let document = core.document();
    let shape = document.doc_info.para_shapes.get(usize::from(paragraph.para_shape_id))
        .ok_or(EditDocumentError::UnsupportedContent)?;
    if document.header.distribution || document.header.encrypted
        || matches!(shape.hwpx_text_direction, Some(ParagraphTextDirection::Unknown(_)))
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(shape)
}

pub(super) fn raw_shape_can_rebuild(shape: &ParaShape) -> bool {
    shape.raw_data.as_deref().is_none_or(|raw| raw == serialize_para_shape(shape))
}

pub(super) fn same_target_shape(actual: &ParaShape, desired: &ParaShape) -> bool {
    if !raw_shape_can_rebuild(actual) {
        return false;
    }
    if actual.raw_data.is_none() {
        return record_digest(actual) == record_digest(desired);
    }
    let mut without_raw = actual.clone();
    without_raw.raw_data = None;
    record_digest(&without_raw) == record_digest(desired)
}

pub(super) fn stage_alignment_shape(
    resources: &mut DocInfo, id: u8, format: crate::DocumentFormat, desired: ParaShape,
) -> Result<u16, EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let failed = EditDocumentError::EditFailed;
    let shape = resources.para_shapes.iter().position(|entry| entry == &desired)
        .unwrap_or(resources.para_shapes.len());
    let replacement = u16::try_from(shape).map_err(|_| unsupported)?;
    if shape == resources.para_shapes.len() {
        let mut desired = desired;
        if format == crate::DocumentFormat::Hwp {
            use ::rhwp::serializer::doc_info::serialize_para_shape;
            // HWP reloads the canonical alignment bits and retains the
            // exact serialized bytes of this newly created record.
            let raw = serialize_para_shape(&desired);
            let attr = u32::from_le_bytes(raw[..4].try_into().map_err(|_| failed)?);
            if (attr ^ desired.attr1) & !(0x07 << 2) != 0 {
                return Err(unsupported);
            }
            desired.attr1 = attr;
            desired.raw_data = Some(raw);
        }
        resources.para_shapes.push(desired);
    }
    let target_style = &mut resources.styles[usize::from(id)];
    target_style.para_shape_id = replacement;
    target_style.raw_data = if format == crate::DocumentFormat::Hwp {
        Some(::rhwp::serializer::doc_info::serialize_style(target_style))
    } else {
        None
    };
    resources.raw_stream_dirty = true;
    Ok(replacement)
}

pub(super) fn public_alignment(alignment: Alignment) -> ParagraphAlignment {
    match alignment {
        Alignment::Justify => ParagraphAlignment::Justify,
        Alignment::Left => ParagraphAlignment::Left,
        Alignment::Right => ParagraphAlignment::Right,
        Alignment::Center => ParagraphAlignment::Center,
        Alignment::Distribute => ParagraphAlignment::Distribute,
        Alignment::Split => ParagraphAlignment::Split,
    }
}

pub(super) fn native_alignment(alignment: ParagraphAlignment) -> (Alignment, &'static str) {
    match alignment {
        ParagraphAlignment::Justify => (Alignment::Justify, r#"{"alignment":"justify"}"#),
        ParagraphAlignment::Left => (Alignment::Left, r#"{"alignment":"left"}"#),
        ParagraphAlignment::Right => (Alignment::Right, r#"{"alignment":"right"}"#),
        ParagraphAlignment::Center => (Alignment::Center, r#"{"alignment":"center"}"#),
        ParagraphAlignment::Distribute => (Alignment::Distribute, r#"{"alignment":"distribute"}"#),
        ParagraphAlignment::Split => (Alignment::Split, r#"{"alignment":"split"}"#),
    }
}

fn applied(target: BodyParagraph, changed: bool) -> AppliedEdit {
    AppliedEdit { changed, affected_from: target, insertion_end: None }
}

// N011: style copies that also append the referenced resources a target lacks.
#[path = "style_resource_copy.rs"]
mod style_resource_copy;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentFormat, NewDocument, PageRange};


    #[test]
    fn g038_style_order_preserves_links_and_remote_body_in_both_formats() {
        use crate::{DocumentEdit, TextPosition, TextRange, new_document, open_document};

        let mut source = new_document(NewDocument::default()).unwrap();
        let builtin = source.paragraph_style_declarations().into_iter()
            .find(|(id, _)| *id != 0).unwrap().0;
        let user = source.create_paragraph_style(builtin, "사용자 G038").unwrap();
        let middle = source.create_paragraph_style(0, "멀리서 참조 G038").unwrap();
        source.set_next_paragraph_style(builtin, user).unwrap();
        source.set_next_paragraph_style(user, builtin).unwrap();
        source.set_next_paragraph_style(middle, builtin).unwrap();
        let first_text = "앞🙂";
        let later_text = "멀리 있는 본문";
        let text = format!("{first_text}{later_text}");
        source.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: &text,
        }).unwrap();
        source.insert_section_break(TextPosition { paragraph: BODY, byte: first_text.len() }).unwrap();
        let remote = BodyParagraph { section: 1, paragraph: 0 };
        source.set_body_paragraph_style(BODY, builtin).unwrap();
        source.set_body_paragraph_style(remote, user).unwrap();
        let source = open_document(&source.encode(DocumentFormat::Hwpx).unwrap()).unwrap();

        for format in FORMATS {
            let bytes = source.encode(format).unwrap();
            let mut doc = open_document(&bytes).unwrap();
            let before = doc.encode(format).unwrap();
            let checkpoint = doc.checkpoint().unwrap();
            let styles = doc.paragraph_style_declarations();
            let owners = doc.paragraph_style_owners(builtin).unwrap();
            assert_eq!(owners.body, [BODY]);
            assert!(owners.next_style_sources.contains(&user));
            assert!(owners.next_style_sources.contains(&middle));
            let remote_owners = doc.paragraph_style_owners(user).unwrap();
            assert_eq!(remote_owners.body, [remote]);
            assert!(remote_owners.next_style_sources.contains(&builtin));
            assert_eq!(doc.encode(format).unwrap(), before);
            let builtin_name = styles.iter().find(|(id, _)| *id == builtin).unwrap().1.clone();
            for (from, to) in [(0, user), (user, 0), (user, u8::MAX)] {
                assert_eq!(doc.move_paragraph_style(from, to), Err(EditDocumentError::InvalidRange));
            }
            assert_eq!(doc.move_paragraph_style(user, user), Ok(false));
            assert_eq!(doc.encode(format).unwrap(), before);
            assert_eq!(doc.move_paragraph_style(user, builtin), Ok(true), "{format:?}");

            let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            let declarations = reopened.paragraph_style_declarations();
            assert!(declarations.contains(&(builtin, "사용자 G038".into())));
            assert!(declarations.contains(&(builtin + 1, builtin_name)));
            assert_eq!(declarations[0], styles[0]);
            assert_eq!(reopened.next_paragraph_style(builtin), Ok(Some(builtin + 1)));
            assert_eq!(reopened.next_paragraph_style(builtin + 1), Ok(Some(builtin)));
            assert_eq!(reopened.next_paragraph_style(middle), Ok(Some(builtin + 1)));
            assert_eq!(reopened.body_paragraph_style(BODY), Ok(builtin + 1));
            assert_eq!(reopened.body_paragraph_style(remote), Ok(builtin));
            assert_eq!(reopened.paragraph_text(BODY), Ok(first_text));
            assert_eq!(reopened.paragraph_text(remote), Ok(later_text));
            doc.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(doc.encode(format).unwrap(), before);
        }
    }

    #[test]
    fn g038_flat_cell_style_order_roundtrips_hwp() {
        check_flat_cell_style_order(DocumentFormat::Hwp, 1);
    }

    #[test]
    fn g038_flat_cell_style_order_roundtrips_hwpx() {
        check_flat_cell_style_order(DocumentFormat::Hwpx, 1);
    }

    #[test]
    fn g038_flat_grid_style_order_roundtrips_hwp() {
        check_flat_cell_style_order(DocumentFormat::Hwp, 2);
    }

    #[test]
    fn g038_flat_grid_style_order_roundtrips_hwpx() {
        check_flat_cell_style_order(DocumentFormat::Hwpx, 2);
    }

    #[test]
    #[ignore = "exports synthetic G038 inputs for the isolated HWND checks"]
    fn g038_export_flat_cell_order_fixtures() {
        export_flat_grid_order_fixtures(1, "flat-cell-order");
    }

    #[test]
    #[ignore = "exports separate 1×2 G038 inputs for the isolated HWND checks"]
    fn g038_export_flat_grid_order_fixtures() {
        export_flat_grid_order_fixtures(2, "flat-grid-order");
    }

    fn export_flat_grid_order_fixtures(columns: u16, name: &str) {
        use std::io::Write;
        let fixture_env = if columns == 1 { "JUEONY_G038_SYNTHETIC_FIXTURES" } else { "JUEONY_G038_GRID_FIXTURES" };
        let dir = std::path::PathBuf::from(std::env::var_os(fixture_env).unwrap());
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let (mut seed, cell_style, body_style) = g038_flat_cell_fixture(columns);
            let input = seed.encode(format).unwrap();
            let mut reopened = crate::open_document(&input).unwrap();
            let address = reopened.inner.style_order_flat_table().unwrap().table;
            let body = BodyParagraph { paragraph: 1, ..BODY };
            assert_eq!(reopened.paragraph_text(body), Ok("독립 본문"));
            assert_eq!(reopened.body_paragraph_style(body), Ok(body_style));
            assert_eq!(reopened.move_paragraph_style(cell_style, body_style), Ok(true));
            let section = &mut seed.inner.core.document_mut().sections[0];
            let Control::Table(table) = &mut section.paragraphs[address.anchor.paragraph]
                .controls[address.control]
            else { unreachable!() };
            if columns == 1 {
                table.common.locked = true;
            } else {
                table.cells[1].set_cell_protect(true);
            }
            section.raw_stream = None;
            section.raw_provenance = None;
            let protected = seed.encode(format).unwrap();
            let mut reopened = crate::open_document(&protected).unwrap();
            assert_eq!(reopened.move_paragraph_style(cell_style, body_style), Err(EditDocumentError::UnsupportedContent));
            for (suffix, bytes) in [("", input), ("-protected", protected)] {
                let path = dir.join(format!("{name}{suffix}.{ext}"));
                let mut file = std::fs::File::create_new(&path).unwrap();
                file.write_all(&bytes).unwrap();
                let mut permissions = file.metadata().unwrap().permissions();
                permissions.set_readonly(true);
                file.set_permissions(permissions).unwrap();
            }
        }
    }

    fn g038_flat_cell_fixture(columns: u16) -> (crate::Document, u8, u8) {
        use crate::{DocumentEdit, TextPosition, new_document, open_document};
        let mut seed = new_document(NewDocument::default()).unwrap();
        let first = seed.create_paragraph_style(0, "G038 셀 스타일").unwrap();
        let second = seed.create_paragraph_style(0, "G038 첫 스타일").unwrap();
        let (_, inherited_char) = seed.paragraph_style_shape_ids(first).unwrap();
        let direct_char = seed.inner.core.document().doc_info.char_shapes.iter().enumerate()
            .find(|(index, _)| *index != usize::from(inherited_char)).unwrap().0 as u32;
        seed.set_next_paragraph_style(first, second).unwrap();
        seed.set_next_paragraph_style(second, first).unwrap();
        seed.apply(DocumentEdit::InsertTable {
            at: TextPosition { paragraph: BODY, byte: 0 }, rows: 1, columns,
        }).unwrap();
        let core = &mut seed.inner.core;
        // Table insertion already splits off a trailing body paragraph.
        assert_eq!(core.document().sections[0].paragraphs.len(), 2);
        core.insert_text_native(0, 1, 0, "독립 본문").unwrap();
        let control = core.document().sections[0].paragraphs[0].controls.iter()
            .position(|node| matches!(node, Control::Table(_))).unwrap();
        let last = usize::from(columns - 1);
        core.insert_text_in_cell_native(0, 0, control, last, 0, 0, "셀🙂직접 서식").unwrap();
        if columns == 2 {
            core.insert_text_in_cell_native(0, 0, control, 0, 0, 0, "첫 셀").unwrap();
        }
        let section = &mut core.document_mut().sections[0];
        section.paragraphs[1].style_id = second;
        let owner = &mut section.paragraphs[0];
        owner.style_id = second;
        let Control::Table(table) = &mut owner.controls[control] else { unreachable!() };
        table.cells[0].paragraphs[0].style_id = second;
        table.cells[last].paragraphs[0].style_id = first;
        table.cells[last].paragraphs[0].char_shapes = vec![::rhwp::model::paragraph::CharShapeRef {
            start_pos: 0, char_shape_id: direct_char,
        }];

        (open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap(), first, second)
    }

    fn check_flat_cell_style_order(format: DocumentFormat, columns: u16) {
        use crate::open_document;
        let (canonical, cell_style, body_style) = g038_flat_cell_fixture(columns);
        let mut doc = open_document(&canonical.encode(format).unwrap()).unwrap();
        let body = BodyParagraph { paragraph: 1, ..BODY };
        assert_eq!(doc.paragraph_text(body), Ok("독립 본문"));
        assert_eq!(doc.body_paragraph_style(body), Ok(body_style));
        let FlatTableStyleOrder { table, cells: styles, .. } = doc.inner.style_order_flat_table().unwrap();
        let target = crate::CellParagraph { table, row: 0, column: columns - 1, paragraph: 0 };
        assert_eq!(styles, if columns == 1 { vec![cell_style] } else { vec![body_style, cell_style] });
        let initial = super::super::resolve_cell_paragraph(&doc.inner.core, target).unwrap();
        let direct = initial.paragraph.char_shapes[0].char_shape_id;
        let before = doc.encode(format).unwrap();
        let layout = doc.inner.layout(crate::PageRange(0..1)).unwrap();
        let undo = doc.checkpoint().unwrap();
        assert_eq!(doc.move_paragraph_style(cell_style, body_style), Ok(true));
        let after = doc.encode(format).unwrap();
        let redo = doc.checkpoint().unwrap();
        let reopened = open_document(&after).unwrap();
        let moved = if columns == 1 { vec![body_style] } else { vec![cell_style, body_style] };
        assert_eq!(reopened.inner.style_order_flat_table().map(|order| (order.table, order.cells)), Ok((table, moved)));
        let cell = super::super::resolve_cell_paragraph(&reopened.inner.core, target).unwrap();
        assert_eq!(cell.paragraph.text, "셀🙂직접 서식");
        assert_eq!(cell.paragraph.char_shapes[0].char_shape_id, direct);
        if columns == 2 {
            let first = crate::CellParagraph { column: 0, ..target };
            assert_eq!(reopened.cell_paragraph_text(first), Ok("첫 셀"));
        }
        assert_eq!(reopened.paragraph_text(body), Ok("독립 본문"));
        assert_eq!(reopened.body_paragraph_style(body), Ok(cell_style));
        assert_eq!(reopened.next_paragraph_style(cell_style), Ok(Some(body_style)));
        assert_eq!(reopened.next_paragraph_style(body_style), Ok(Some(cell_style)));
        assert_eq!(reopened.inner.layout(crate::PageRange(0..1)).unwrap(), layout);
        doc.restore_checkpoint(&undo).unwrap();
        assert_eq!(doc.encode(format).unwrap(), before);
        doc.restore_checkpoint(&redo).unwrap();
        assert_eq!(doc.encode(format).unwrap(), after);
        assert_eq!(doc.move_paragraph_style(body_style, cell_style), Ok(true));
        assert_eq!(doc.inner.style_order_flat_table().map(|order| (order.table, order.cells)), Ok((table, styles)));

        let section = &mut doc.inner.core.document_mut().sections[0];
        let Control::Table(table) = &mut section.paragraphs[target.table.anchor.paragraph]
            .controls[target.table.control]
        else { unreachable!() };
        if columns == 1 {
            table.common.locked = true;
        } else {
            table.cells[1].set_cell_protect(true);
        }
        section.raw_stream = None;
        section.raw_provenance = None;
        let protected = doc.encode(format).unwrap();
        let mut protected = open_document(&protected).unwrap();
        let before = protected.encode(format).unwrap();
        assert_eq!(protected.move_paragraph_style(cell_style, body_style), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(protected.encode(format).unwrap(), before);
    }

    #[test]
    fn g038_refuses_opaque_style_records_and_special_stories() {
        use crate::{DocumentEdit, TextPosition, new_document, open_document};
        let mut seed = new_document(NewDocument::default()).unwrap();
        let user = seed.create_paragraph_style(0, "사용자 G038").unwrap();
        let legacy = seed.encode(DocumentFormat::Hwp).unwrap();
        let mut legacy = open_document(&legacy).unwrap();
        // The blank template's own track-change payload is known content (N013,
        // `n013_new_documents_keep_a_known_track_change_record`). Any other
        // payload keeps DocInfo opaque, and the move is refused.
        let records = &mut legacy.inner.core.document_mut().doc_info.extra_records;
        let track = records.iter_mut()
            .find(|record| record.tag_id == ::rhwp::parser::tags::HWPTAG_TRACKCHANGE)
            .expect("the template track-change record");
        track.data[8] ^= 0xff;
        assert_eq!(legacy.move_paragraph_style(user, 1), Err(EditDocumentError::UnsupportedContent));

        let plain = seed.encode(DocumentFormat::Hwpx).unwrap();
        let mut document = open_document(&plain).unwrap();
        assert_eq!(document.move_paragraph_style(user, 1), Ok(true));
        let mut document = open_document(&plain).unwrap();
        document.apply(DocumentEdit::InsertTable {
            at: TextPosition { paragraph: BODY, byte: 0 },
            rows: 1,
            columns: 1,
        }).unwrap();
        let before = document.encode(DocumentFormat::Hwpx).unwrap();
        assert_eq!(document.paragraph_style_owners(user), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.move_paragraph_style(user, 1), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.encode(DocumentFormat::Hwpx).unwrap(), before);

        let mut document = open_document(&plain).unwrap();
        let resources = &mut document.inner.core.document_mut().doc_info;
        let style = &mut resources.styles[usize::from(user)];
        let mut opaque = serialize_style(style);
        opaque.push(0x7f);
        style.raw_data = Some(opaque);
        let before = document.encode(DocumentFormat::Hwp).unwrap();
        assert_eq!(document.move_paragraph_style(user, 1), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.encode(DocumentFormat::Hwp).unwrap(), before);
    }

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    #[test]
    fn style_details_list_what_the_style_dialog_shows() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let body = document.paragraph_style_details(0).unwrap();
        assert_eq!((body.alignment, body.line_spacing, body.line_spacing_percent), ("양쪽", 160, true));
        assert_eq!((body.margin_left, body.margin_right, body.indent), (0, 0, 0));
        assert_eq!((body.font_size, body.ratio, body.spacing, body.heading), (1000, 100, 0, "없음"));
        assert!(!body.font.is_empty());
        let names = document.paragraph_style_declarations();
        assert_eq!(body.next.as_deref(), names.iter().find(|(id, _)| *id == 0).map(|(_, name)| name.as_str()));
        let outline = names.iter().find(|(_, name)| name == "개요 1").map(|(id, _)| *id).unwrap();
        assert_eq!(document.paragraph_style_details(outline).unwrap().heading, "개요");
        let id = document.create_paragraph_style(0, "합성 정보").unwrap();
        let resources = &mut document.inner.core.document_mut().doc_info;
        let (para, chars) = style_shapes(resources, id).unwrap();
        resources.para_shapes[usize::from(para)].margin_left = 2000;
        resources.para_shapes[usize::from(para)].alignment = Alignment::Center;
        resources.char_shapes[usize::from(chars)].ratios[0] = 90;
        resources.char_shapes[usize::from(chars)].spacings[0] = -5;
        let made = document.paragraph_style_details(id).unwrap();
        assert_eq!((made.margin_left, made.alignment, made.ratio, made.spacing), (2000, "가운데", 90, -5));
        assert_eq!(document.paragraph_style_details(250), Err(EditDocumentError::InvalidRange));
    }

    #[test]
    fn n013_basic_style_match_preserves_resources_and_references_on_reopen() {
        for format in FORMATS {
            let mut source = crate::new_document(NewDocument::default()).unwrap();
            let id = source.create_paragraph_style(0, "합성 기관 정의").unwrap();
            source.set_body_paragraph_style(BODY, id).unwrap();
            let resources = &mut source.inner.core.document_mut().doc_info;
            let (_, chars) = style_shapes(resources, id).unwrap();
            let shape = &mut resources.char_shapes[usize::from(chars)];
            shape.base_size = 1300;
            shape.bold = true;
            shape.italic = true;
            shape.raw_data = None;
            let fonts = std::array::from_fn::<_, 7, _>(|language| format!("Synthetic Language {language}"));
            for (language, font_id) in shape.font_ids.iter().enumerate() {
                let face = &mut resources.font_faces[language][usize::from(*font_id)];
                face.name = fonts[language].clone();
                face.raw_data = None;
            }
            let expected = source.paragraph_style_basics(id).unwrap();
            let original = source.encode(format).unwrap();
            let copy = crate::open_document(&original).unwrap();
            let names = fonts.each_ref().map(String::as_str);
            let before = copy.encode(format).unwrap();
            assert_eq!(copy.match_paragraph_style_basics(&expected, names), Ok(()));
            let mut changed = expected.clone();
            changed.bold = false;
            assert_eq!(copy.match_paragraph_style_basics(&changed, names), Err(EditDocumentError::UnsupportedContent));
            let mut wrong_fonts = names;
            wrong_fonts.swap(0, 1);
            assert_eq!(copy.match_paragraph_style_basics(&expected, wrong_fonts), Err(EditDocumentError::UnsupportedContent));
            assert!(copy.encode(format).unwrap() == before);
            let reopened = crate::open_document(&before).unwrap();
            assert_eq!(reopened.match_paragraph_style_basics(&expected, names), Ok(()));
            assert_eq!(reopened.body_paragraph_style(BODY), Ok(id));
            assert_eq!(reopened.next_paragraph_style(id), copy.next_paragraph_style(id));
            assert_eq!(reopened.paragraph_style_declarations(), copy.paragraph_style_declarations());
        }
    }
    const PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13,
        73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
        8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0,
        12, 73, 68, 65, 84, 120, 156, 99, 48, 41, 155, 2,
        0, 2, 31, 63, 212, 17, 101, 144, 0, 0, 0, 0,
        73, 69, 78, 68, 174, 66, 96, 130,
    ];

    #[test]
    fn n011_probe_hwpx_style_copy_into_hwp_body_style() {
        let mut seed = crate::new_document(NewDocument::A4Portrait).unwrap();
        let style = seed.paragraph_style_declarations().into_iter()
            .find(|(_, name)| name == "본문").unwrap().0;
        seed.apply(crate::DocumentEdit::ReplaceText {
            range: crate::TextRange { paragraph: BODY, bytes: 0..0 }, replacement: "대상 📝",
        }).unwrap();
        let hwp_bytes = seed.encode(DocumentFormat::Hwp).unwrap();
        seed.apply(crate::DocumentEdit::ReplaceText {
            range: crate::TextRange { paragraph: BODY, bytes: 0.."대상 📝".len() },
            replacement: "원본 비공개 문장",
        }).unwrap();
        seed.set_body_paragraph_style(BODY, style).unwrap();
        let source = crate::open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let blank = crate::new_document(NewDocument::A4Portrait).unwrap();
        let mut copy = crate::open_document(&blank.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let copy_id = copy.import_paragraph_style(&source, style, "외부 공유 스타일").unwrap();
        let copy = crate::open_document(&copy.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let mut target = crate::open_document(&hwp_bytes).unwrap();
        let before = target.encode(DocumentFormat::Hwp).unwrap();
        let from = &copy.inner.core.document().doc_info;
        let to = &target.inner.core.document().doc_info;
        let (para, chars) = style_shapes(from, copy_id).unwrap();
        let declaration = &from.styles[usize::from(copy_id)];
        let para_shape = &from.para_shapes[usize::from(para)];
        let char_shape = &from.char_shapes[usize::from(chars)];
        let tab = &from.tab_defs[usize::from(para_shape.tab_def_id)];
        let tab_match = existing_shape(&to.tab_defs, tab, |entry| {
            if entry.raw_data.as_ref().is_some_and(|raw| *raw == serialize_tab_def(entry)) {
                entry.raw_data = None;
            }
        });
        let font_matches = std::array::from_fn::<_, 7, _>(|slot| {
            let id = char_shape.font_ids[slot];
            existing_shape(&to.font_faces[slot], &from.font_faces[slot][usize::from(id)], normalize_cross_format_font)
        });
        eprintln!(
            "N011 HWPX->HWP: paragraph border={} character border={} tab={tab_match:?} font slots={font_matches:?} character={:?} combined={:?} next={:?} target rebuild={}",
            matching_border(from, to, para_shape.border_fill_id, true),
            matching_border(from, to, char_shape.border_fill_id, true),
            imported_character_shape(from, to, chars, Some((DocumentFormat::Hwpx, DocumentFormat::Hwp))),
            target.inner.imported_style_shapes(&copy.inner, copy_id),
            (declaration.next_style_id != copy_id)
                .then(|| target.inner.resolve_imported_next_style(&copy.inner, declaration.next_style_id)),
            doc_info_can_rebuild(target.inner.core.document()),
        );
        let result = target.import_paragraph_style(&copy, copy_id, "다시 가져온 문단 스타일");
        if result.is_err() {
            assert_eq!(target.encode(DocumentFormat::Hwp).unwrap(), before);
        }
        let imported = result.expect("HWPX style copy must reuse exact HWP resources");
        let reopened = crate::open_document(&target.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert_eq!(reopened.paragraph_text(BODY).unwrap(), "대상 📝");
        assert!(reopened.paragraph_style_declarations().contains(&(imported, "다시 가져온 문단 스타일".into())));
    }

    #[test]
    fn n013_saved_terminal_style_proof_rejects_spacing_color_and_next_changes() {
        let mut seed = crate::new_document(NewDocument::default()).unwrap();
        let id = seed.create_paragraph_style(0, "합성 기관 문단").unwrap();
        let other = seed.create_paragraph_style(0, "합성 다음 문단").unwrap();
        for format in FORMATS {
            let bytes = seed.encode(format).unwrap();
            let target = crate::open_document(&bytes).unwrap();
            let same = crate::open_document(&bytes).unwrap();
            let before = target.encode(format).unwrap();
            assert_eq!(target.inner.resolve_imported_next_style(&same.inner, id), Ok(id), "{format:?}");
            for case in ["spacing", "color", "next"] {
                let mut variant = crate::open_document(&bytes).unwrap();
                let info = &mut variant.inner.core.document_mut().doc_info;
                let declaration = &mut info.styles[usize::from(id)];
                declaration.raw_data = None;
                if case == "next" {
                    declaration.next_style_id = other;
                } else {
                    let mut shape = info.char_shapes[usize::from(declaration.char_shape_id)].clone();
                    shape.raw_data = None;
                    if case == "spacing" {
                        shape.spacings[0] = if shape.spacings[0] == 0 { 3 } else { 0 };
                    } else {
                        shape.text_color ^= 0x000100;
                    }
                    declaration.char_shape_id = u16::try_from(info.char_shapes.len()).unwrap();
                    info.char_shapes.push(shape);
                }
                info.raw_stream_dirty = true;
                let variant_bytes = variant.encode(format).unwrap();
                let variant = crate::open_document(&variant_bytes).unwrap();
                let expected = target.inner.paragraph_style_basics(id).unwrap();
                assert_eq!(variant.inner.paragraph_style_basics(id), Ok(expected), "{format:?} {case}");
                assert_eq!(target.inner.resolve_imported_next_style(&variant.inner, id),
                    Err(EditDocumentError::UnsupportedContent), "{format:?} {case}");
                let original = &target.inner.core.document().doc_info;
                let changed = &variant.inner.core.document().doc_info;
                let original_style = &original.styles[usize::from(id)];
                let changed_style = &changed.styles[usize::from(id)];
                let old_shape = &original.char_shapes[usize::from(original_style.char_shape_id)];
                let new_shape = &changed.char_shapes[usize::from(changed_style.char_shape_id)];
                match case {
                    "spacing" => assert_ne!(new_shape.spacings, old_shape.spacings, "{format:?}"),
                    "color" => assert_ne!(new_shape.text_color, old_shape.text_color, "{format:?}"),
                    _ => assert_eq!(changed_style.next_style_id, other, "{format:?}"),
                }
            }
            assert_eq!(target.encode(format).unwrap(), before, "{format:?}");
        }
    }

    #[test]
    fn n011_import_maps_unique_terminal_next_style_from_hwp() {
        let mut seed = crate::new_document(NewDocument::default()).unwrap();
        let a = seed.create_paragraph_style(0, "합성 A").unwrap();
        let b = seed.create_paragraph_style(0, "합성 B").unwrap();
        seed.set_next_paragraph_style(a, b).unwrap();
        let bytes = seed.encode(DocumentFormat::Hwp).unwrap();
        let source = crate::open_document(&bytes).unwrap();
        for format in FORMATS {
            let mut seed = crate::new_document(NewDocument::default()).unwrap();
            let mapped = seed.create_paragraph_style(0, "합성 B").unwrap();
            assert_ne!(mapped, b);
            seed.set_body_paragraph_style(BODY, mapped).unwrap();
            let target_bytes = seed.encode(format).unwrap();
            let mut target = crate::open_document(&target_bytes).unwrap();
            let before = target.encode(format).unwrap();
            let section = section_model_digest(&target.inner.core.document().sections[0]);
            for case in ["cycle", "type", "font", "different"] {
                let mut invalid = crate::open_document(&bytes).unwrap();
                let info = &mut invalid.inner.core.document_mut().doc_info;
                info.styles[usize::from(b)].raw_data = None;
                match case {
                    "cycle" => info.styles[usize::from(b)].next_style_id = a,
                    "type" => info.styles[usize::from(b)].style_type = 1,
                    "font" => {
                        let chars = info.styles[usize::from(b)].char_shape_id;
                        let mut different = info.char_shapes[usize::from(chars)].clone();
                        let mut face = info.font_faces[0][usize::from(different.font_ids[0])].clone();
                        face.name = "Synthetic missing N011 face".into();
                        face.raw_data = None;
                        different.font_ids[0] = info.font_faces[0].len() as u16;
                        different.raw_data = None;
                        info.font_faces[0].push(face);
                        info.styles[usize::from(b)].char_shape_id = info.char_shapes.len() as u16;
                        info.char_shapes.push(different);
                    }
                    _ => {
                        let chars = info.styles[usize::from(b)].char_shape_id;
                        let mut different = info.char_shapes[usize::from(chars)].clone();
                        different.base_size += 100;
                        different.raw_data = None;
                        info.styles[usize::from(b)].char_shape_id = info.char_shapes.len() as u16;
                        info.char_shapes.push(different);
                    }
                }
                assert_eq!(target.import_paragraph_style(&invalid, a, "거절"), Err(EditDocumentError::UnsupportedContent), "{case}");
                assert!(target.encode(format).unwrap() == before);
            }
            let mut ambiguous = crate::open_document(&target_bytes).unwrap();
            let info = &mut ambiguous.inner.core.document_mut().doc_info;
            let duplicate = info.styles[usize::from(mapped)].clone();
            info.styles.push(duplicate);
            assert_eq!(ambiguous.import_paragraph_style(&source, a, "거절"), Err(EditDocumentError::UnsupportedContent));

            let imported = target.import_paragraph_style(&source, a, "가져온 A").unwrap();
            let reopened = crate::open_document(&target.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.next_paragraph_style(imported), Ok(Some(mapped)));
            assert_eq!(reopened.next_paragraph_style(mapped), Ok(Some(mapped)));
            assert_eq!(reopened.body_paragraph_style(BODY), Ok(mapped));
            assert_eq!(section_model_digest(&reopened.inner.core.document().sections[0]), section);
        }
    }

    #[test]
    fn n011_hwp_style_self_link_and_fonts_survive_both_destination_formats() {
        let mut seed = crate::new_document(NewDocument::default()).unwrap();
        let source_id = seed.create_paragraph_style(0, "HWP 합성 원본 스타일").unwrap();
        let source_bytes = seed.encode(DocumentFormat::Hwp).unwrap();
        let source = crate::open_document(&source_bytes).unwrap();
        let source_before = source.encode(DocumentFormat::Hwp).unwrap();
        assert_eq!(source.next_paragraph_style(source_id), Ok(Some(source_id)));
        let source_info = &source.inner.core.document().doc_info;
        let (_, source_chars) = style_shapes(source_info, source_id).unwrap();
        let source_fonts = source_info.char_shapes[usize::from(source_chars)].font_ids;
        let mut target_seed = crate::new_document(NewDocument::default()).unwrap();
        let existing = target_seed.create_paragraph_style(0, "기존 대상 스타일").unwrap();
        target_seed.set_body_paragraph_style(BODY, existing).unwrap();
        for format in FORMATS {
            let target_bytes = target_seed.encode(format).unwrap();
            let mut target = crate::open_document(&target_bytes).unwrap();
            let unchanged = target.encode(format).unwrap();
            let original_catalog = target.paragraph_style_declarations();
            let original_next = target.next_paragraph_style(existing);
            let info = &target.inner.core.document().doc_info;
            let original_faces = record_digest(&info.font_faces);
            let expected_shapes = style_shapes(info, existing).unwrap();

            let mut missing = crate::open_document(&source_bytes).unwrap();
            let missing_face = &mut missing.inner.core.document_mut().doc_info.font_faces[0][usize::from(source_fonts[0])];
            missing_face.name = "Synthetic Missing Font N011".into();
            assert_eq!(target.import_paragraph_style(&missing, source_id, "거절"), Err(EditDocumentError::UnsupportedContent));
            assert!(target.encode(format).unwrap() == unchanged);

            let imported = target.import_paragraph_style(&source, source_id, "HWP에서 가져온 스타일").unwrap();
            let reopened = crate::open_document(&target.encode(format).unwrap()).unwrap();
            let mut expected_catalog = original_catalog;
            expected_catalog.push((imported, "HWP에서 가져온 스타일".into()));
            assert_eq!(reopened.paragraph_style_declarations(), expected_catalog);
            assert_eq!(reopened.next_paragraph_style(imported), Ok(Some(imported)));
            assert_eq!(reopened.next_paragraph_style(existing), original_next);
            assert_eq!(reopened.body_paragraph_style(BODY), Ok(existing));
            let info = &reopened.inner.core.document().doc_info;
            assert_eq!(record_digest(&info.font_faces), original_faces);
            assert_eq!(style_shapes(info, imported), Ok(expected_shapes));
            for (language, source_font) in source_fonts.into_iter().enumerate() {
                let destination_font = info.char_shapes[usize::from(expected_shapes.1)].font_ids[language];
                assert_eq!(info.font_faces[language][usize::from(destination_font)].name,
                    source_info.font_faces[language][usize::from(source_font)].name);
            }
        }
        assert!(source.encode(DocumentFormat::Hwp).unwrap() == source_before);
    }

    #[test]
    fn cross_format_style_reuses_target_resources_without_ignoring_mismatches() {
        for (source_format, target_format) in [
            (DocumentFormat::Hwp, DocumentFormat::Hwpx), (DocumentFormat::Hwpx, DocumentFormat::Hwp),
        ] {
            let blank = EngineDocument::create(NewDocument::default()).unwrap();
            let mut source = EngineDocument::open(&blank.encode(source_format).unwrap()).unwrap();
            let mut target = EngineDocument::open(&blank.encode(target_format).unwrap()).unwrap();
            let (para, chars) = style_shapes(&source.core.document().doc_info, 0).unwrap();
            let resources = &mut source.core.document_mut().doc_info;
            let original_para = resources.para_shapes[usize::from(para)].clone();
            resources.para_shapes[usize::from(para)].break_latin_word = Some("HYPHENATION".into());
            let before = target.encode(target_format).unwrap();
            assert_eq!(target.import_paragraph_style(&source, 0, "거절"), Err(EditDocumentError::UnsupportedContent));
            assert!(target.encode(target_format).unwrap() == before);
            let resources = &mut source.core.document_mut().doc_info;
            resources.para_shapes[usize::from(para)] = original_para;
            let font_id = resources.char_shapes[usize::from(chars)].font_ids[0];
            let font = &mut resources.font_faces[0][usize::from(font_id)];
            let original_font = font.clone();
            font.hwpx_type_origin = Some(::rhwp::model::style::FontTypeOrigin::Unrecognized("UNKNOWN".into()));
            assert_eq!(target.import_paragraph_style(&source, 0, "거절"), Err(EditDocumentError::UnsupportedContent));
            source.core.document_mut().doc_info.font_faces[0][usize::from(font_id)] = original_font;
            let expected = style_shapes(&target.core.document().doc_info, 0).unwrap();
            let id = target.import_paragraph_style(&source, 0, "교차 이식").unwrap();
            let mut reopened = EngineDocument::open(&target.encode(target_format).unwrap()).unwrap();
            assert_eq!(style_shapes(&reopened.core.document().doc_info, id), Ok(expected));
            assert_eq!(reopened.body_paragraph_style(BODY), Ok(0));
            assert!(reopened.set_body_paragraph_style(BODY, id).unwrap().changed);
            let applied = EngineDocument::open(&reopened.encode(target_format).unwrap()).unwrap();
            assert_eq!(applied.body_paragraph_style(BODY), Ok(id));
        }
    }

    #[test]
    fn imported_style_remaps_colliding_font_tab_and_shape_ids() {
        for format in FORMATS {
            let blank = EngineDocument::create(NewDocument::default()).unwrap();
            let mut source = EngineDocument::open(&blank.encode(format).unwrap()).unwrap();
            let style = source.body_paragraph_style(BODY).unwrap();
            let mut target = EngineDocument::create(NewDocument::default()).unwrap();
            target.core.insert_text_native(0, 0, 0, "기존 📝 서식").unwrap();
            let doc = &mut target.core.document_mut().doc_info;
            let (para, chars) = style_shapes(doc, style).unwrap();
            let mut new_para = doc.para_shapes[usize::from(para)].clone();
            let mut new_chars = doc.char_shapes[usize::from(chars)].clone();
            let font = usize::from(new_chars.font_ids[0]);
            new_chars.font_ids[0] = doc.font_faces[0].len() as u16;
            let matching_font = doc.font_faces[0][font].clone();
            doc.font_faces[0].push(matching_font);
            doc.font_faces[0][font].name = "Collision Font".into();
            doc.font_faces[0][font].raw_data = None;
            let tab = usize::from(new_para.tab_def_id);
            new_para.tab_def_id = doc.tab_defs.len() as u16;
            doc.tab_defs.push(doc.tab_defs[tab].clone());
            doc.tab_defs[tab].tabs.push(TabItem { position: 4200, tab_type: 0, fill_type: 0 });
            doc.tab_defs[tab].raw_data = None;
            let target_refs = (doc.para_shapes.len() as u16, doc.char_shapes.len() as u16);
            new_para.raw_data = None;
            new_chars.raw_data = None;
            doc.para_shapes.push(new_para);
            doc.char_shapes.push(new_chars);
            doc.raw_stream_dirty = true;
            let mut target = EngineDocument::open(&target.encode(format).unwrap()).unwrap();
            let section = section_model_digest(&target.core.document().sections[0]);
            let name = "옮긴 스타일";
            let imported = target.import_paragraph_style(&source, style, name).unwrap();
            assert_eq!(section_model_digest(&target.core.document().sections[0]), section);
            let resources = document_resource_state(target.core.document());
            assert_eq!(target.import_paragraph_style(&source, style, name), Err(EditDocumentError::InvalidRange));
            source.core.document_mut().doc_info.font_faces[0][font].name = "Unavailable Font".into();
            assert_eq!(target.import_paragraph_style(&source, style, "거절"), Err(EditDocumentError::UnsupportedContent));
            assert!(document_resource_state(target.core.document()) == resources);
            let mut target = EngineDocument::open(&target.encode(format).unwrap()).unwrap();
            assert_eq!(style_shapes(&target.core.document().doc_info, imported), Ok(target_refs));
            assert_eq!(target.body_paragraph_style(BODY), Ok(style));
            target.set_body_paragraph_style(BODY, imported).unwrap();
            let target = EngineDocument::open(&target.encode(format).unwrap()).unwrap();
            assert_eq!(target.body_paragraph_style(BODY), Ok(imported));
            assert_eq!(style_shapes(&target.core.document().doc_info, imported), Ok(target_refs));
            assert_import_appends_missing_plain_paragraph_shape(format);
        }
    }

    fn assert_import_appends_missing_plain_paragraph_shape(format: DocumentFormat) {
        let blank = EngineDocument::create(NewDocument::default()).unwrap();
        let mut source = EngineDocument::open(&blank.encode(format).unwrap()).unwrap();
        let style = source.body_paragraph_style(BODY).unwrap();
        let info = &mut source.core.document_mut().doc_info;
        let (para, chars) = style_shapes(info, style).unwrap();
        let desired = ParaShapeMods { margin_left: Some(4320), alignment: Some(Alignment::Right), ..Default::default() }
            .apply_to(&info.para_shapes[usize::from(para)]);
        let new_para = u16::try_from(info.para_shapes.len()).unwrap();
        info.para_shapes.push(desired);
        info.raw_stream_dirty = true;
        let id = source.add_style_definition("원본 직접 여백", 0, new_para, chars, None, None).unwrap();
        let source_bytes = source.encode(format).unwrap();
        let source = EngineDocument::open(&source_bytes).unwrap();

        let mut target = EngineDocument::open(&blank.encode(format).unwrap()).unwrap();
        target.core.insert_text_native(0, 0, 0, "대상 본문").unwrap();
        let target_bytes = target.encode(format).unwrap();
        let mut target = EngineDocument::open(&target_bytes).unwrap();
        assert_eq!(target.imported_style_shapes(&source, id), Err(EditDocumentError::UnsupportedContent));
        let before = target.encode(format).unwrap();
        let old_shape_count = target.core.document().doc_info.para_shapes.len();
        let old_sections = other_section_state(target.core.document(), usize::MAX);
        let checkpoint = target.checkpoint().unwrap();
        let imported = target.import_paragraph_style(&source, id, "가져온 직접 여백").unwrap();
        let expected_id = u16::try_from(old_shape_count).unwrap();
        assert_eq!(target.core.document().doc_info.para_shapes.len(), old_shape_count + 1);
        assert_eq!(other_section_state(target.core.document(), usize::MAX), old_sections);
        assert_eq!(target.import_paragraph_style(&source, id, "가져온 직접 여백"), Err(EditDocumentError::InvalidRange));
        assert_eq!(target.core.document().doc_info.para_shapes.len(), old_shape_count + 1);
        let encoded = target.encode(format).unwrap();
        let mut reopened = EngineDocument::open(&encoded).unwrap();
        assert_eq!(reopened.paragraph_style_shape_ids(imported).unwrap().0, expected_id);
        assert_eq!(reopened.next_paragraph_style(imported), Ok(Some(imported)));
        assert_eq!(reopened.paragraph_text(BODY), Ok("대상 본문"));
        reopened.set_body_paragraph_style(BODY, imported).unwrap();
        let applied = EngineDocument::open(&reopened.encode(format).unwrap()).unwrap();
        assert_eq!(applied.body_paragraph_geometry(BODY).unwrap().margin_left, 4320);
        assert_eq!(applied.paragraph_style_basics(imported).unwrap().alignment, "right");
        assert_eq!(applied.paragraph_text(BODY), Ok("대상 본문"));
        assert_eq!(source.encode(format).unwrap(), source_bytes);
        target.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(target.encode(format).unwrap(), before);
    }

    #[test]
    fn n011_hwp_style_reuses_paragraph_border_at_a_different_id() {
        n011_style_reuses_paragraph_border_at_a_different_id(DocumentFormat::Hwp);
    }

    #[test]
    fn n011_hwpx_style_reuses_paragraph_border_at_a_different_id() {
        n011_style_reuses_paragraph_border_at_a_different_id(DocumentFormat::Hwpx);
    }

    fn append_test_borders(info: &mut DocInfo, colors: &[u32], selected: usize) -> u16 {
        let first = info.border_fills.len();
        for &color in colors {
            let line = BorderLine { line_type: BorderLineType::Solid, width: 8, color };
            info.border_fills.push(BorderFill { borders: [line; 4], ..BorderFill::default() });
        }
        u16::try_from(first + selected + 1).unwrap()
    }

    #[test]
    fn n011_styles_reuse_a_uniquely_matching_character_border_in_both_formats() {
        fn fixture(format: DocumentFormat, colors: &[u32], selected: usize) -> (Vec<u8>, u8, u8) {
            let mut seed = crate::new_document(NewDocument::default()).unwrap();
            seed.inner.core.insert_text_native(0, 0, 0, "유🙂지").unwrap();
            let character = seed.create_body_character_style(crate::TextRange {
                paragraph: BODY, bytes: 0.."유".len(),
            }, "기존 글자 모양").unwrap();
            let paragraph = seed.create_paragraph_style(0, "기존 문단 모양").unwrap();
            let info = &mut seed.inner.core.document_mut().doc_info;
            let border = append_test_borders(info, colors, selected);
            let mut shape = info.char_shapes[usize::from(info.styles[usize::from(character)].char_shape_id)].clone();
            shape.raw_data = None;
            shape.border_fill_id = border;
            let shape_id = u16::try_from(info.char_shapes.len()).unwrap();
            info.char_shapes.push(shape);
            for id in [character, paragraph] {
                info.styles[usize::from(id)].char_shape_id = shape_id;
                info.styles[usize::from(id)].raw_data = None;
            }
            info.raw_stream_dirty = true;
            (seed.encode(format).unwrap(), character, paragraph)
        }

        const WANTED: u32 = 0x0012_3456;
        const OTHER: u32 = 0x0065_4321;
        for format in FORMATS {
            let (source_bytes, character, paragraph) = fixture(format, &[WANTED], 0);
            let source = crate::open_document(&source_bytes).unwrap();
            let original_source = source.encode(format).unwrap();
            for colors in [&[OTHER, OTHER][..], &[OTHER, WANTED, WANTED][..]] {
                let (bytes, _, _) = fixture(format, colors, 1);
                let mut target = crate::open_document(&bytes).unwrap();
                let before = target.encode(format).unwrap();
                assert_eq!(target.import_character_style(&source, character, "글자"), Err(EditDocumentError::UnsupportedContent));
                assert_eq!(target.import_paragraph_style(&source, paragraph, "문단"), Err(EditDocumentError::UnsupportedContent));
                assert_eq!(target.encode(format).unwrap(), before);
            }

            let (bytes, existing, _) = fixture(format, &[OTHER, WANTED], 1);
            let mut target = crate::open_document(&bytes).unwrap();
            let before = target.encode(format).unwrap();
            let checkpoint = target.checkpoint().unwrap();
            let info = &target.inner.core.document().doc_info;
            let expected = info.styles[usize::from(existing)].char_shape_id;
            let border = info.char_shapes[usize::from(expected)].border_fill_id;
            let source_info = &source.inner.core.document().doc_info;
            let source_shape = source_info.styles[usize::from(character)].char_shape_id;
            assert_ne!(border, source_info.char_shapes[usize::from(source_shape)].border_fill_id);
            let shapes = record_digest(&(&info.char_shapes, &info.border_fills, &info.font_faces, &info.para_shapes));
            let c = target.import_character_style(&source, character, "글자").unwrap();
            let p = target.import_paragraph_style(&source, paragraph, "문단").unwrap();
            let range = crate::TextRange { paragraph: BODY, bytes: "유".len().."유🙂".len() };
            assert_eq!(target.apply_character_style(crate::CharacterStyleRange::Body(range), c), Ok(true));
            let reopened = crate::open_document(&target.encode(format).unwrap()).unwrap();
            let doc = reopened.inner.core.document();
            let info = &doc.doc_info;
            assert_eq!(record_digest(&(&info.char_shapes, &info.border_fills, &info.font_faces, &info.para_shapes)), shapes);
            assert_eq!(info.styles[usize::from(c)].char_shape_id, expected);
            assert_eq!(info.styles[usize::from(p)].char_shape_id, expected);
            let body = &doc.sections[0].paragraphs[0];
            assert_eq!(body.text, "유🙂지");
            let ids: Vec<_> = super::super::body_fonts::effective_shape_ids(body).collect();
            assert_eq!(ids.len(), 3);
            assert_eq!(ids[1], u32::from(expected));
            assert_eq!(ids[0], ids[2]);
            assert_ne!(ids[0], ids[1]);
            target.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(target.encode(format).unwrap(), before);
            assert_eq!(source.encode(format).unwrap(), original_source);
        }
    }

    fn n011_style_reuses_paragraph_border_at_a_different_id(format: DocumentFormat) {
        fn fixture(format: DocumentFormat, name: &str, colors: &[u32], selected: usize) -> (Vec<u8>, u8, u16, u16) {
            let mut seed = crate::new_document(NewDocument::default()).unwrap();
            seed.inner.core.insert_text_native(0, 0, 0, "기존 본문 📝").unwrap();
            let style = seed.create_paragraph_style(0, name).unwrap();
            let info = &mut seed.inner.core.document_mut().doc_info;
            let border = append_test_borders(info, colors, selected);
            let declaration = &mut info.styles[usize::from(style)];
            let mut shape = info.para_shapes[usize::from(declaration.para_shape_id)].clone();
            shape.border_fill_id = border;
            shape.attr1 &= !(1 << 28);
            shape.raw_data = None;
            let shape_id = u16::try_from(info.para_shapes.len()).unwrap();
            declaration.para_shape_id = shape_id;
            declaration.raw_data = None;
            info.para_shapes.push(shape);
            info.raw_stream_dirty = true;
            (seed.encode(format).unwrap(), style, shape_id, border)
        }

        fn resources(document: &crate::Document) -> [u8; 32] {
            let info = &document.inner.core.document().doc_info;
            record_digest(&(&info.border_fills, &info.para_shapes, &info.char_shapes, &info.font_faces, &info.tab_defs))
        }

        const WANTED: u32 = 0x0012_3456;
        const OTHER: u32 = 0x0065_4321;
        let (source_bytes, source_style, source_shape, source_border) =
            fixture(format, "합성 원본 테두리", &[WANTED], 0);
        let source = crate::open_document(&source_bytes).unwrap();
        let source_before = source.encode(format).unwrap();
        let from = &source.inner.core.document().doc_info;
        assert_eq!(from.para_shapes[usize::from(source_shape)].border_fill_id, source_border);
        assert!(raw_shape_can_rebuild(&from.para_shapes[usize::from(source_shape)]));

        for colors in [&[OTHER, OTHER][..], &[OTHER, WANTED, WANTED][..]] {
            let (bytes, _, _, _) = fixture(format, "실패 대조 대상", colors, 1);
            let mut target = crate::open_document(&bytes).unwrap();
            let before = target.encode(format).unwrap();
            let declarations = target.paragraph_style_declarations();
            assert_eq!(target.import_paragraph_style(&source, source_style, "거절 대상"), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(target.paragraph_style_declarations(), declarations);
            assert!(target.encode(format).unwrap() == before);
        }

        let (target_bytes, target_style, target_shape, target_border) =
            fixture(format, "기존 대상 테두리", &[OTHER, WANTED], 1);
        let mut target = crate::open_document(&target_bytes).unwrap();
        let to = &target.inner.core.document().doc_info;
        assert_ne!(source_border, target_border);
        assert_eq!(to.para_shapes[usize::from(target_shape)].border_fill_id, target_border);
        assert!(!matching_border(from, to, source_border, false));
        assert_eq!(from.border_fills[usize::from(source_border - 1)], to.border_fills[usize::from(target_border - 1)]);
        let expected_shapes = style_shapes(to, target_style).unwrap();
        let before = target.encode(format).unwrap();
        let before_resources = resources(&target);
        let before_section = section_model_digest(&target.inner.core.document().sections[0]);
        let mut declarations = target.paragraph_style_declarations();
        let checkpoint = target.checkpoint().unwrap();

        let name = "다른 ID의 기존 실선 사용";
        let imported = target.import_paragraph_style(&source, source_style, name).unwrap();
        declarations.push((imported, name.into()));
        let saved = target.encode(format).unwrap();
        let reopened = crate::open_document(&saved).unwrap();
        assert_eq!(reopened.paragraph_style_declarations(), declarations);
        assert_eq!(reopened.next_paragraph_style(imported), Ok(Some(imported)));
        assert_eq!(style_shapes(&reopened.inner.core.document().doc_info, imported), Ok(expected_shapes));
        assert_eq!(resources(&reopened), before_resources);
        assert_eq!(section_model_digest(&reopened.inner.core.document().sections[0]), before_section);

        assert_eq!(target.import_paragraph_style(&source, source_style, name), Err(EditDocumentError::InvalidRange));
        assert!(target.encode(format).unwrap() == saved);
        target.restore_checkpoint(&checkpoint).unwrap();
        assert!(target.encode(format).unwrap() == before);
        assert!(source.encode(format).unwrap() == source_before);
    }

    #[test]
    fn end_split_follows_one_style_edge_and_middle_split_keeps_source_style() {
        use crate::TextPosition;
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let defs = document.paragraph_style_declarations();
        let id = |name| defs.iter().find(|(_, entry)| entry == name).unwrap().0;
        let first = id("본문");
        let next = id("머리말");
        let character_only = document.core.document().doc_info.styles.iter()
            .position(|style| style.style_type == 1).unwrap() as u8;
        let other = BodyParagraph { section: 0, paragraph: 1 };
        document.core.insert_text_native(0, 0, 0, "한🙂글").unwrap();
        document.core.split_paragraph_native(0, 0, 3, None).unwrap();
        document.core.insert_text_native(0, 1, 0, "보존").unwrap();
        document.set_body_paragraph_style(BODY, first).unwrap();
        document.set_body_paragraph_alignment(BODY, ParagraphAlignment::Center).unwrap();
        let resources = &mut document.core.document_mut().doc_info;
        resources.styles[usize::from(first)].next_style_id = next;
        resources.styles[usize::from(first)].raw_data = None;
        resources.styles[usize::from(next)].next_style_id = first;
        resources.styles[usize::from(next)].raw_data = None;
        resources.raw_stream_dirty = true;
        for format in FORMATS {
            let bytes = document.encode(format).unwrap();
            let mut middle = EngineDocument::open(&bytes).unwrap();
            middle.split_paragraph(TextPosition { paragraph: BODY, byte: "한🙂".len() }).unwrap();
            assert_eq!(middle.paragraph_text(BODY), Ok("한🙂"));
            assert_eq!(middle.paragraph_text(other), Ok("글"));
            assert_eq!(middle.body_paragraph_style(other), Ok(first));
            let mut end = EngineDocument::open(&bytes).unwrap();
            let checkpoint = end.checkpoint().unwrap();
            let point = TextPosition { paragraph: BODY, byte: "한🙂글".len() };
            assert_eq!(end.split_paragraph(point).unwrap().insertion_end, Some(TextPosition { paragraph: other, byte: 0 }));
            let third = BodyParagraph { section: 0, paragraph: 2 };
            let (para, chars) = style_shapes(&end.core.document().doc_info, next).unwrap();
            let reopened = EngineDocument::open(&end.encode(format).unwrap()).unwrap();
            let section = &reopened.core.document().sections[0];
            assert_eq!(reopened.paragraph_text(BODY), Ok("한🙂글"));
            assert_eq!(reopened.body_paragraph_style(BODY), Ok(first));
            assert_eq!(reopened.body_paragraph_alignment(BODY), Ok(ParagraphAlignment::Center));
            assert_eq!(reopened.body_paragraph_style(other), Ok(next));
            assert_eq!(section.paragraphs[1].para_shape_id, para);
            assert_eq!(section.paragraphs[1].char_shapes[0].char_shape_id, u32::from(chars));
            assert_eq!(reopened.paragraph_text(third), Ok("보존"));
            end.split_paragraph(TextPosition { paragraph: other, byte: 0 }).unwrap();
            assert_eq!(end.body_paragraph_style(third), Ok(first));
            end.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(end.paragraph_text(other), Ok("보존"));
            for invalid in [first, u8::MAX, character_only] {
                let mut source = EngineDocument::open(&bytes).unwrap();
                source.core.document_mut().doc_info.styles[usize::from(first)].next_style_id = invalid;
                source.split_paragraph(point).unwrap();
                assert_eq!(source.body_paragraph_style(other), Ok(first));
            }
            let mut corrupt = EngineDocument::open(&bytes).unwrap();
            corrupt.core.document_mut().doc_info.styles[usize::from(next)].char_shape_id = u16::MAX;
            assert_eq!(corrupt.next_paragraph_style(first), Ok(None));
            corrupt.split_paragraph(point).unwrap();
            assert_eq!(corrupt.body_paragraph_style(other), Ok(first));
        }
    }

    #[test]
    fn basic_numbering_clone_preserves_original_definition_in_both_formats() {
        use crate::{TextPosition, TextRange};
        let mut seed = EngineDocument::create(crate::NewDocument::default()).unwrap();
        seed.replace_text(TextRange { paragraph: BODY, bytes: 0..0 }, "원본대상").unwrap();
        seed.split_paragraph(TextPosition { paragraph: BODY, byte: "원본".len() }).unwrap();
        let target = BodyParagraph { paragraph: 1, ..BODY };
        let source = seed.create_basic_numbering(BODY, BasicNumbering {
            pattern: BasicNumberingPattern::Parenthesized, level: 0, start: 23,
        }).unwrap();
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let mut doc = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            let choices = doc.cloneable_basic_numberings().unwrap();
            assert!(choices.contains(&source), "{format:?}: {choices:?}");
            let count = doc.paragraph_numbering_definition_count();
            let before = record_digest(&&doc.core.document().doc_info.numberings[..usize::from(count)]);
            assert_eq!(doc.clone_basic_numbering(target, 0, 0), Err(EditDocumentError::InvalidRange));
            assert_eq!(doc.clone_basic_numbering(target, source, 7), Err(EditDocumentError::InvalidRange));
            assert_eq!(doc.clone_basic_numbering(BODY, source, 0), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(doc.clone_basic_numbering(target, source, 0), Ok(count + 1));
            let saved = EngineDocument::open(&doc.encode(format).unwrap()).unwrap();
            let definitions = &saved.core.document().doc_info.numberings;
            assert_eq!(record_digest(&&definitions[..usize::from(count)]), before);
            assert_eq!(record_digest(&definitions[usize::from(source - 1)]), record_digest(&definitions[usize::from(count)]));
            assert_eq!(saved.body_paragraph_numbering(BODY), Ok(Some(ParagraphNumbering { definition_id: source, level: 0 })));
            assert_eq!(saved.body_paragraph_numbering(target), Ok(Some(ParagraphNumbering { definition_id: count + 1, level: 0 })));
        }
        seed.core.document_mut().doc_info.numberings[usize::from(source - 1)].level_formats[3] = "복합 ^1.^4".into();
        assert!(!seed.cloneable_basic_numberings().unwrap().contains(&source));
        assert_eq!(seed.clone_basic_numbering(target, source, 0), Err(EditDocumentError::UnsupportedContent));
    }

    #[test]
    fn basic_numbering_creation_round_trips_start_and_decimal_language() {
        let mut seed = EngineDocument::create(crate::NewDocument::default()).unwrap();
        seed.replace_text(crate::TextRange { paragraph: BODY, bytes: 0..0 }, "한🙂글").unwrap();
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let mut doc = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            let count = doc.paragraph_numbering_definition_count();
            let prefix = record_digest(&doc.core.document().doc_info.numberings);
            let style = doc.body_paragraph_style(BODY).unwrap();
            let plan = BasicNumbering { pattern: BasicNumberingPattern::Parenthesized, level: 0, start: 23 };
            assert_eq!(doc.create_basic_numbering(BODY, BasicNumbering { start: 0, ..plan }), Err(EditDocumentError::InvalidRange));
            assert_eq!(doc.create_basic_numbering(BODY, BasicNumbering { level: 7, ..plan }), Err(EditDocumentError::InvalidRange));
            assert_eq!(doc.create_basic_numbering(BODY, plan), Ok(count + 1), "{format:?}");
            assert_eq!(doc.create_basic_numbering(BODY, plan), Err(EditDocumentError::UnsupportedContent));
            let saved = EngineDocument::open(&doc.encode(format).unwrap()).unwrap();
            let definitions = &saved.core.document().doc_info.numberings;
            assert_eq!(definitions.len(), usize::from(count + 1));
            assert_eq!(record_digest(&definitions[..usize::from(count)].to_vec()), prefix);
            let added = &definitions[usize::from(count)];
            assert_eq!(added.start_number, 23);
            assert_eq!(added.level_start_numbers, [23, 1, 1, 1, 1, 1, 1]);
            assert_eq!(added.level_formats[0], "(^1)");
            assert!(added.heads.iter().all(|head| head.number_format == 0));
            assert_eq!(saved.body_paragraph_numbering(BODY), Ok(Some(ParagraphNumbering { definition_id: count + 1, level: 0 })));
            assert_eq!(saved.body_paragraph_style(BODY), Ok(style));
        }
        let next_id = seed.paragraph_numbering_definition_count() + 1;
        seed.core.document_mut().sections[0].section_def.outline_numbering_id = next_id;
        assert_eq!(seed.create_basic_numbering(BODY, BasicNumbering {
            pattern: BasicNumberingPattern::Decimal, level: 0, start: 1,
        }), Err(EditDocumentError::UnsupportedContent));
    }

    /// The levels 한글 2024 stored for its new 문단 번호 (header.xml of a new document after
    /// 문단 번호 적용, 2026-12-13).
    const HANGUL_NEW_NUMBERING_XML: &str = concat!(
        "<hh:paraHead start=\"1\" level=\"1\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"1\" widthAdjust=\"0\" textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"DIGIT\" charPrIDRef=\"4294967295\" checkable=\"0\">^1.</hh:paraHead>",
        "<hh:paraHead start=\"1\" level=\"2\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"1\" widthAdjust=\"0\" textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"HANGUL_SYLLABLE\" charPrIDRef=\"4294967295\" checkable=\"0\">^2.</hh:paraHead>",
        "<hh:paraHead start=\"1\" level=\"3\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"1\" widthAdjust=\"0\" textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"DIGIT\" charPrIDRef=\"4294967295\" checkable=\"0\">^3)</hh:paraHead>",
        "<hh:paraHead start=\"1\" level=\"4\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"1\" widthAdjust=\"0\" textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"HANGUL_SYLLABLE\" charPrIDRef=\"4294967295\" checkable=\"0\">^4)</hh:paraHead>",
        "<hh:paraHead start=\"1\" level=\"5\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"1\" widthAdjust=\"0\" textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"DIGIT\" charPrIDRef=\"4294967295\" checkable=\"0\">(^5)</hh:paraHead>",
        "<hh:paraHead start=\"1\" level=\"6\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"1\" widthAdjust=\"0\" textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"HANGUL_SYLLABLE\" charPrIDRef=\"4294967295\" checkable=\"0\">(^6)</hh:paraHead>",
        "<hh:paraHead start=\"1\" level=\"7\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"1\" widthAdjust=\"0\" textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"CIRCLED_DIGIT\" charPrIDRef=\"4294967295\" checkable=\"1\">^7</hh:paraHead>",
        "<hh:paraHead start=\"1\" level=\"8\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"1\" widthAdjust=\"0\" textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"CIRCLED_HANGUL_SYLLABLE\" charPrIDRef=\"4294967295\" checkable=\"1\">^8</hh:paraHead>",
        "<hh:paraHead start=\"1\" level=\"9\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"1\" widthAdjust=\"0\" textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"DIGIT\" charPrIDRef=\"4294967295\" checkable=\"0\"/>",
        "<hh:paraHead start=\"1\" level=\"10\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"1\" widthAdjust=\"0\" textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"DIGIT\" charPrIDRef=\"4294967295\" checkable=\"0\"/>",
    );

    /// The HWPTAG_NUMBERING record 한글 2024 stored for the same list in HWP: seven heads, start 0,
    /// seven level starts, then levels 8 to 10 and their starts.
    const HANGUL_NEW_NUMBERING_RECORD: &[u8] = &[
        0x0c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff, 0xff, 0xff, 0x03, 0x00, 0x5e, 0x00, 0x31, 0x00, 0x2e, 0x00,
        0x0c, 0x01, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff, 0xff, 0xff, 0x03, 0x00, 0x5e, 0x00, 0x32, 0x00, 0x2e, 0x00,
        0x0c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff, 0xff, 0xff, 0x03, 0x00, 0x5e, 0x00, 0x33, 0x00, 0x29, 0x00,
        0x0c, 0x01, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff, 0xff, 0xff, 0x03, 0x00, 0x5e, 0x00, 0x34, 0x00, 0x29, 0x00,
        0x0c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff, 0xff, 0xff, 0x04, 0x00, 0x28, 0x00, 0x5e, 0x00, 0x35, 0x00,
        0x29, 0x00, 0x0c, 0x01, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff, 0xff, 0xff, 0x04, 0x00, 0x28, 0x00, 0x5e, 0x00,
        0x36, 0x00, 0x29, 0x00, 0x2c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff, 0xff, 0xff, 0x02, 0x00, 0x5e, 0x00,
        0x37, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x2c, 0x01, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00,
        0xff, 0xff, 0xff, 0xff, 0x02, 0x00, 0x5e, 0x00, 0x38, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff,
        0xff, 0xff, 0x00, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x01, 0x00,
        0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
    ];

    #[test]
    fn default_numbering_stores_hangul_2024s_new_list_in_both_formats() {
        let mut seed = EngineDocument::create(crate::NewDocument::default()).unwrap();
        seed.replace_text(crate::TextRange { paragraph: BODY, bytes: 0..0 }, "가나다").unwrap();
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let mut doc = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            assert!(doc.stores_extended_numbering_levels(), "{format:?}: new documents are 5.1");
            let count = doc.paragraph_numbering_definition_count();
            assert_eq!(doc.create_default_numbering(BODY, 10), Err(EditDocumentError::InvalidRange), "ten levels");
            assert_eq!(doc.create_default_numbering(BODY, 0), Ok(count + 1), "{format:?}");
            assert_eq!(doc.create_default_numbering(BODY, 0), Err(EditDocumentError::UnsupportedContent), "already numbered");
            let saved = EngineDocument::open(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(saved.body_paragraph_numbering(BODY), Ok(Some(ParagraphNumbering { definition_id: count + 1, level: 0 })));
            let added = &saved.core.document().doc_info.numberings[usize::from(count)];
            assert_eq!(added.level_formats, ["^1.", "^2.", "^3)", "^4)", "(^5)", "(^6)", "^7"].map(String::from), "{format:?}");
            assert_eq!(added.heads.map(|head| head.number_format), [0, 8, 0, 8, 0, 8, 1]);
            assert!(added.heads.iter().all(|head| head.attr & 0x1f == 0x0c && head.width_adjust == 0
                && head.text_distance == 50 && head.char_shape_id == u32::MAX), "{format:?}: {:?}", added.heads);
            assert_eq!((added.start_number, added.level_start_numbers), (0, [1; 7]));
            if format == crate::DocumentFormat::Hwpx {
                assert_eq!(added.raw_para_heads.as_deref(), Some(HANGUL_NEW_NUMBERING_XML), "HWPX keeps Hangul's ten levels");
            } else {
                assert_eq!(added.raw_data.as_deref(), Some(HANGUL_NEW_NUMBERING_RECORD), "HWP keeps Hangul's record with levels 8 to 10");
            }
            // 새 번호로 시작 copies it as Hangul does: the same levels, `start` 1.
            let mut next = EngineDocument::open(&doc.encode(format).unwrap()).unwrap();
            next.split_paragraph(crate::TextPosition { paragraph: BODY, byte: "가".len() }).unwrap();
            let second = BodyParagraph { paragraph: 1, ..BODY };
            next.set_body_paragraph_numbering(second, None).unwrap();
            assert_eq!(next.restart_numbering(second, count + 2, 0), Err(EditDocumentError::InvalidRange));
            assert_eq!(next.restart_numbering(second, count + 1, 2), Ok(count + 2));
            let restarted = EngineDocument::open(&next.encode(format).unwrap()).unwrap();
            let definitions = &restarted.core.document().doc_info.numberings;
            assert_eq!(definitions[usize::from(count + 1)].start_number, 1);
            assert_eq!(definitions[usize::from(count + 1)].level_formats, definitions[usize::from(count)].level_formats);
            assert_eq!(definitions[usize::from(count + 1)].raw_para_heads, definitions[usize::from(count)].raw_para_heads);
            assert_eq!(restarted.body_paragraph_numbering(second), Ok(Some(ParagraphNumbering { definition_id: count + 2, level: 2 })));
        }
        // Without room for levels 8 to 10 the definition keeps seven.
        let numbering = hangul_default_numbering(false);
        assert!(numbering.raw_para_heads.is_none() && numbering.raw_para_heads_namespaces.is_none());
        assert_eq!(hangul_default_numbering(true).raw_para_heads.as_deref(), Some(HANGUL_NEW_NUMBERING_XML));
    }

    /// The `hh:heading` 한글 2024 wrote for a numbered paragraph at level 9 (eight Ctrl+Num + after
    /// 문단 번호 적용, saved as HWPX 12-13): a 2016 paragraph `hp:switch`, NONE as the fallback.
    fn hangul_extended_heading(id: u16, level: u8) -> String {
        format!(
            "<hp:switch><hp:case hp:required-namespace=\"http://www.hancom.co.kr/hwpml/2016/paragraph\">\
             <hh:heading type=\"NUMBER\" idRef=\"{id}\" level=\"{level}\"/></hp:case><hp:default>\
             <hh:heading type=\"NONE\" idRef=\"0\" level=\"0\"/></hp:default></hp:switch>"
        )
    }

    fn hwpx_header(bytes: &[u8]) -> String {
        ::rhwp::parser::hwpx::reader::HwpxReader::open(bytes).unwrap().read_file("Contents/header.xml").unwrap()
    }

    fn saved_hwp_record(document: &EngineDocument, tag: u16, index: usize) -> Vec<u8> {
        use ::rhwp::parser::record::Record;
        let raw = document.core.document().doc_info.raw_stream.as_deref().expect("an opened HWP keeps its DocInfo");
        Record::read_all(raw).unwrap().into_iter().filter(|record| record.tag_id == tag).nth(index)
            .expect("the record").data
    }

    #[test]
    fn numbering_levels_eight_to_ten_read_store_and_draw_as_hangul_does() {
        use ::rhwp::parser::tags::HWPTAG_PARA_SHAPE;
        // Hangul's own files: a numbered paragraph at level 9 reads as level 9 (0-based 8).
        for bytes in [
            &include_bytes!("../../tests/fixtures/hangul-numbering-level9.hwp")[..],
            &include_bytes!("../../tests/fixtures/hangul-numbering-level9.hwpx")[..],
        ] {
            let hangul = EngineDocument::open(bytes).unwrap();
            assert_eq!(hangul.body_paragraph_numbering(BODY), Ok(Some(ParagraphNumbering { definition_id: 2, level: 8 })));
        }
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.replace_text(crate::TextRange { paragraph: BODY, bytes: 0..0 }, "가나다").unwrap();
        for format in FORMATS {
            let mut doc = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            let id = doc.create_default_numbering(BODY, 0).unwrap();
            for level in 7..=9 {
                let numbering = ParagraphNumbering { definition_id: id, level };
                assert!(doc.set_body_paragraph_numbering(BODY, Some(numbering)).unwrap().changed, "{format:?} {level}");
                assert_eq!(doc.body_paragraph_numbering(BODY), Ok(Some(numbering)));
            }
            let past = ParagraphNumbering { definition_id: id, level: 10 };
            assert_eq!(doc.set_body_paragraph_numbering(BODY, Some(past)), Err(EditDocumentError::InvalidRange), "ten levels");
            // Level 8 is ㉮ in Hangul's new list; levels 9 and 10 have no text, so nothing is drawn.
            doc.set_body_paragraph_numbering(BODY, Some(ParagraphNumbering { definition_id: id, level: 7 })).unwrap();
            assert!(doc.core.render_page_svg_native(0).unwrap().contains('㉮'), "{format:?}: level 8 draws ㉮");
            doc.set_body_paragraph_numbering(BODY, Some(ParagraphNumbering { definition_id: id, level: 8 })).unwrap();
            assert!(!doc.core.render_page_svg_native(0).unwrap().contains('㉮'));
            let bytes = doc.encode(format).unwrap();
            let saved = EngineDocument::open(&bytes).unwrap();
            assert_eq!(saved.body_paragraph_numbering(BODY), Ok(Some(ParagraphNumbering { definition_id: id, level: 8 })), "{format:?}");
            let shape_id = saved.core.document().sections[0].paragraphs[0].para_shape_id;
            if format == DocumentFormat::Hwpx {
                let header = hwpx_header(&bytes);
                assert!(header.contains(&hangul_extended_heading(id, 8)), "{format:?}: Hangul's switch");
                assert!(!header.contains("level=\"8\"/><hh:breakSetting"), "no plain heading past level 7");
            } else {
                // As Hangul stores it: 번호 in the head bits, the three-bit level full at 6, the
                // level itself in the record's last four bytes.
                let record = saved_hwp_record(&saved, HWPTAG_PARA_SHAPE, usize::from(shape_id));
                let attr1 = u32::from_le_bytes(record[0..4].try_into().unwrap());
                assert_eq!(((attr1 >> 23) & 3, (attr1 >> 25) & 7), (2, 6));
                assert_eq!(record[record.len() - 4..], [8, 0, 0, 0]);
            }
            // Back up past the seventh level, and a plain heading again at it.
            let mut back = EngineDocument::open(&bytes).unwrap();
            back.set_body_paragraph_numbering(BODY, Some(ParagraphNumbering { definition_id: id, level: 6 })).unwrap();
            let again = EngineDocument::open(&back.encode(format).unwrap()).unwrap();
            assert_eq!(again.body_paragraph_numbering(BODY), Ok(Some(ParagraphNumbering { definition_id: id, level: 6 })));
            // 새 번호로 시작 keeps a level past the seventh.
            let mut restarted = EngineDocument::open(&bytes).unwrap();
            restarted.split_paragraph(crate::TextPosition { paragraph: BODY, byte: "가".len() }).unwrap();
            let second = BodyParagraph { paragraph: 1, ..BODY };
            restarted.set_body_paragraph_numbering(second, None).unwrap();
            let copy = restarted.restart_numbering(second, id, 9).unwrap();
            assert_eq!(restarted.body_paragraph_numbering(second), Ok(Some(ParagraphNumbering { definition_id: copy, level: 9 })));
        }
    }

    #[test]
    fn a_seven_level_numbering_keeps_its_seven_levels() {
        let mut doc = EngineDocument::create(NewDocument::default()).unwrap();
        doc.replace_text(crate::TextRange { paragraph: BODY, bytes: 0..0 }, "가나다").unwrap();
        let plan = BasicNumbering { pattern: BasicNumberingPattern::Decimal, level: 6, start: 1 };
        let id = doc.create_basic_numbering(BODY, plan).unwrap();
        assert!(!doc.core.document().doc_info.numberings[usize::from(id - 1)].stores_extended_levels());
        let eighth = ParagraphNumbering { definition_id: id, level: 7 };
        assert_eq!(doc.set_body_paragraph_numbering(BODY, Some(eighth)), Err(EditDocumentError::InvalidRange));
        assert_eq!(doc.body_paragraph_numbering(BODY), Ok(Some(ParagraphNumbering { definition_id: id, level: 6 })));
    }

    /// The bullet record 한글 2024 saved for its default bullet (글머리표 적용 on a new document,
    /// HWP 12-13): no image, Wingdings U+F06C, 25 bytes.
    const HANGUL_DEFAULT_BULLET_RECORD: [u8; 25] = [
        0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff, 0xff, 0xff, 0x6c, 0xf0,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x20, 0x00,
    ];
    /// And its HWPX `hh:bullet` children.
    const HANGUL_DEFAULT_BULLET_HEAD: &str = "<hh:paraHead level=\"0\" align=\"LEFT\" useInstWidth=\"0\" autoIndent=\"1\" \
        widthAdjust=\"0\" textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"DIGIT\" charPrIDRef=\"4294967295\" checkable=\"0\"/>";

    #[test]
    fn hangul_default_bullet_is_stored_and_drawn_as_hangul_does() {
        use ::rhwp::parser::tags::HWPTAG_BULLET;
        for bytes in [
            &include_bytes!("../../tests/fixtures/hangul-default-bullet.hwp")[..],
            &include_bytes!("../../tests/fixtures/hangul-default-bullet.hwpx")[..],
        ] {
            let hangul = EngineDocument::open(bytes).unwrap();
            assert_eq!(hangul.body_paragraph_bullet(BODY), Ok(Some(1)), "Hangul's own bullet is a plain bullet");
            assert_eq!(hangul.paragraph_bullet_declarations(), [(1, Bullet::HANGUL_DEFAULT_CHAR)]);
        }
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.replace_text(crate::TextRange { paragraph: BODY, bytes: 0..0 }, "가나다").unwrap();
        for format in FORMATS {
            let mut doc = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            let id = doc.create_basic_bullet(BODY, Bullet::HANGUL_DEFAULT_CHAR).unwrap();
            // Drawn as Hangul draws it: the Wingdings character, not a ● from the text font.
            let svg = doc.core.render_page_svg_native(0).unwrap();
            assert!(svg.contains('\u{F06C}') && svg.contains("Wingdings") && !svg.contains('●'), "{format:?}: {svg}");
            let page = &doc.layout(crate::PageRange(0..1)).unwrap().pages[0];
            assert!(page.text.iter().any(|run| run.text == "\u{F06C}" && run.font_family == "Wingdings"),
                "{format:?}: the view draws the bullet in Wingdings");
            assert_eq!(crate::readable_bullet_char(Bullet::HANGUL_DEFAULT_CHAR), '●', "dialogs read it as a filled circle");
            let bytes = doc.encode(format).unwrap();
            let saved = EngineDocument::open(&bytes).unwrap();
            assert_eq!(saved.body_paragraph_bullet(BODY), Ok(Some(id)), "{format:?}");
            let bullet = &saved.core.document().doc_info.bullets[usize::from(id - 1)];
            assert_eq!((bullet.bullet_char, bullet.attr, bullet.width_adjust, bullet.text_distance, bullet.char_shape_id),
                (Bullet::HANGUL_DEFAULT_CHAR, 8, 0, 50, u32::MAX));
            assert_eq!((bullet.image_bullet, bullet.image_data, bullet.check_bullet_char), (0, [0; 4], '\0'));
            if format == DocumentFormat::Hwpx {
                let expected = format!("<hh:bullet id=\"{id}\" char=\"\u{F06C}\" useImage=\"0\">{HANGUL_DEFAULT_BULLET_HEAD}</hh:bullet>");
                assert!(hwpx_header(&bytes).contains(&expected), "{format:?}: Hangul's bullet");
            } else {
                assert_eq!(saved_hwp_record(&saved, HWPTAG_BULLET, usize::from(id - 1)), HANGUL_DEFAULT_BULLET_RECORD);
            }
        }
    }

    #[test]
    fn hangul_default_bullet_prints_in_wingdings() {
        let mut doc = EngineDocument::create(NewDocument::default()).unwrap();
        doc.replace_text(crate::TextRange { paragraph: BODY, bytes: 0..0 }, "가나다").unwrap();
        doc.create_basic_bullet(BODY, Bullet::HANGUL_DEFAULT_CHAR).unwrap();
        let pdf = doc.export_print_pdf(crate::PageRange(0..1), 0).unwrap();
        assert!(pdf.windows(b"Wingdings".len()).any(|window| window == b"Wingdings"), "the print embeds Wingdings");
    }

    /// The bullet records 한글 2024 saved (an HWPX it was given, resaved as HWP 12-13): an image
    /// bullet whose picture is BinData 257 (ID bytes `01 01`, contrast 20, brightness 10), a check
    /// bullet (Wingdings □ U+F06F, checked ☑ U+F0FE) and a plain one, whose check character Hangul
    /// writes as 0 after reading HWPX.
    const HANGUL_IMAGE_BULLET_RECORD: [u8; 25] = [
        0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff, 0xff, 0xff, 0x6c, 0xf0,
        0x01, 0x00, 0x00, 0x00, 0x14, 0x0a, 0x00, 0x01, 0x01, 0x00, 0x00,
    ];
    const HANGUL_CHECK_BULLET_RECORD: [u8; 25] = [
        0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff, 0xff, 0xff, 0x6f, 0xf0,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xfe, 0xf0,
    ];
    const HANGUL_PLAIN_BULLET_RECORD: [u8; 25] = [
        0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0xff, 0xff, 0xff, 0xff, 0x6c, 0xf0,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];

    #[test]
    fn image_and_check_bullets_keep_hangul_records_through_edits() {
        use ::rhwp::parser::tags::HWPTAG_BULLET;
        let original = EngineDocument::open(include_bytes!("../../tests/fixtures/hangul-image-check-bullets.hwp")).unwrap();
        let records = [HANGUL_IMAGE_BULLET_RECORD, HANGUL_CHECK_BULLET_RECORD, HANGUL_PLAIN_BULLET_RECORD];
        for (index, record) in records.iter().enumerate() {
            assert_eq!(saved_hwp_record(&original, HWPTAG_BULLET, index), record, "the fixture is Hangul's record {index}");
        }
        let bullets = &original.core.document().doc_info.bullets;
        assert_eq!((bullets[0].image_bullet, bullets[0].image_data, bullets[0].image_id_high), (1, [20, 10, 0, 1], 1));
        assert_eq!((bullets[1].bullet_char, bullets[1].check_bullet_char), ('\u{F06F}', '\u{F0FE}'));
        assert_eq!((bullets[2].check_bullet_char, bullets[2].blank_check_char), ('\0', Some(0)));
        // An edit that rebuilds DocInfo (the plain bullet's paragraph loses its bullet) writes
        // every bullet record back as Hangul stored it.
        let mut edited = EngineDocument::open(include_bytes!("../../tests/fixtures/hangul-image-check-bullets.hwp")).unwrap();
        let plain = BodyParagraph { paragraph: 2, ..BODY };
        assert!(edited.set_body_paragraph_bullet(plain, None).unwrap().changed);
        edited.core.document_mut().doc_info.raw_stream_dirty = true;
        let saved = EngineDocument::open(&edited.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert_eq!(saved.body_paragraph_bullet(plain), Ok(None), "the edit was saved");
        for (index, record) in records.iter().enumerate() {
            assert_eq!(saved_hwp_record(&saved, HWPTAG_BULLET, index), record, "bullet {index} after the edit");
        }
        // Image and check bullets stay out of the basic bullet commands.
        assert_eq!(saved.paragraph_bullet_declarations(), [(3, '\u{F06C}')]);
        // Hangul's HWPX keeps the picture reference and the checked character through the edit.
        let mut hwpx_doc = EngineDocument::open(include_bytes!("../../tests/fixtures/hangul-image-check-bullets.hwpx")).unwrap();
        assert!(hwpx_doc.set_body_paragraph_bullet(plain, None).unwrap().changed);
        let header = hwpx_header(&hwpx_doc.encode(DocumentFormat::Hwpx).unwrap());
        assert!(header.contains("checkedChar=\"\u{F0FE}\"")
            && header.contains("<hc:img binaryItemIDRef=\"image1\" bright=\"10\" contrast=\"20\" effect=\"REAL_PIC\" alpha=\"0\"/>"), "{header}");
        // Hangul's own HWPX: a bullet read from HWPX is written to HWP with check character 0, and a
        // check bullet with its checked character, as Hangul writes them.
        let from_hwpx = EngineDocument::open(include_bytes!("../../tests/fixtures/hangul-image-check-bullets.hwpx")).unwrap();
        let converted = EngineDocument::open(&from_hwpx.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert_eq!(saved_hwp_record(&converted, HWPTAG_BULLET, 1), HANGUL_CHECK_BULLET_RECORD);
        assert_eq!(saved_hwp_record(&converted, HWPTAG_BULLET, 2), HANGUL_PLAIN_BULLET_RECORD);
    }

    const HANGUL_IMAGE_BULLETS_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-image-check-bullets.hwp");
    const HANGUL_IMAGE_BULLETS_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-image-check-bullets.hwpx");

    /// Bullet `index`'s picture: its BinData number, the stored bytes it names, and its
    /// (bright, contrast).
    fn bullet_picture(document: &EngineDocument, index: usize) -> (u16, Vec<u8>, (i8, i8)) {
        let model = document.core.document();
        let bullet = &model.doc_info.bullets[index];
        assert_eq!((bullet.image_bullet, bullet.image_data[2]), (1, 0), "a real-picture image bullet");
        let id = bullet.image_bin_id();
        let asset = &model.bin_data_content[usize::from(id) - 1];
        (id, asset.data.load_shared().as_ref().to_vec(), bullet.image_bright_contrast())
    }

    #[test]
    fn image_bullets_keep_their_picture_when_saved_in_the_other_format() {
        use ::rhwp::parser::tags::HWPTAG_BULLET;
        let hangul_hwp = EngineDocument::open(HANGUL_IMAGE_BULLETS_HWP).unwrap();
        let hangul_hwpx = EngineDocument::open(HANGUL_IMAGE_BULLETS_HWPX).unwrap();
        // Hangul numbers the two formats' BinData differently (its HWP BinData 257 is its HWPX
        // image1), but both name the same PNG, at contrast 20 and brightness 10.
        let (hwp_id, picture, tone) = bullet_picture(&hangul_hwp, 0);
        let (hwpx_id, hwpx_picture, hwpx_tone) = bullet_picture(&hangul_hwpx, 0);
        assert_eq!((hwp_id, hwpx_id, tone, hwpx_tone), (257, 1, (10, 20), (10, 20)));
        assert!(picture == hwpx_picture);
        for (name, source) in [("HWP", &hangul_hwp), ("HWPX", &hangul_hwpx)] {
            for (first, second) in [(DocumentFormat::Hwp, DocumentFormat::Hwpx), (DocumentFormat::Hwpx, DocumentFormat::Hwp)] {
                let saved = EngineDocument::open(&source.encode(first).unwrap()).unwrap();
                let again = EngineDocument::open(&saved.encode(second).unwrap()).unwrap();
                for (document, format) in [(&saved, first), (&again, second)] {
                    let (_, bytes, tone) = bullet_picture(document, 0);
                    assert!(bytes == picture, "{name} saved as {format:?} names the same picture");
                    assert_eq!(tone, (10, 20), "{name} saved as {format:?}");
                }
            }
        }
        // HWPX to HWP: Hangul's record, with the BinData number the engine gives every picture
        // (the HWPX manifest position) and check character 0, as Hangul writes after HWPX.
        let converted = EngineDocument::open(&hangul_hwpx.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let mut expected = HANGUL_IMAGE_BULLET_RECORD;
        expected[21..23].copy_from_slice(&1u16.to_le_bytes());
        assert_eq!(saved_hwp_record(&converted, HWPTAG_BULLET, 0), expected);
        // HWP to HWPX: Hangul's `hc:img`, naming the manifest item of BinData 257. Check and plain
        // bullets keep no picture.
        let header = hwpx_header(&hangul_hwp.encode(DocumentFormat::Hwpx).unwrap());
        assert!(header.contains("useImage=\"1\"><hc:img binaryItemIDRef=\"image257\" bright=\"10\" contrast=\"20\" effect=\"REAL_PIC\" alpha=\"0\"/><hh:paraHead "), "{header}");
        assert_eq!(header.matches("<hc:img ").count(), 1, "{header}");
        // HWPX to HWPX keeps Hangul's own element.
        let header = hwpx_header(&hangul_hwpx.encode(DocumentFormat::Hwpx).unwrap());
        assert!(header.contains("<hc:img binaryItemIDRef=\"image1\" bright=\"10\" contrast=\"20\" effect=\"REAL_PIC\" alpha=\"0\"/><hh:paraHead "), "{header}");
    }

    #[test]
    fn image_bullets_draw_their_picture_as_hangul_does() {
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
        fn walk<'a>(node: &'a RenderNode, out: &mut Vec<&'a RenderNode>) {
            out.push(node);
            for child in &node.children {
                walk(child, out);
            }
        }
        for (name, bytes) in [("HWP", HANGUL_IMAGE_BULLETS_HWP), ("HWPX", HANGUL_IMAGE_BULLETS_HWPX)] {
            let document = EngineDocument::open(bytes).unwrap();
            let (id, picture, _) = bullet_picture(&document, 0);
            let tree = document.core.build_page_render_tree(0).unwrap();
            let mut nodes = Vec::new();
            walk(&tree.root, &mut nodes);
            let bullets: Vec<_> = nodes.iter().filter_map(|node| match &node.node_type {
                RenderNodeType::Image(image) if image.bullet => Some((node.bbox, image)),
                _ => None,
            }).collect();
            let [(bbox, image)] = bullets.as_slice() else { panic!("{name}: one bullet picture, got {}", bullets.len()) };
            assert_eq!((image.para_index, image.control_index, image.bin_data_id), (Some(0), None, id), "{name}");
            assert_eq!((image.brightness, image.contrast), (10, 20), "{name}");
            assert!(image.data.as_deref() == Some(picture.as_slice()), "{name}: the stored picture");
            // The character runs: the image paragraph draws no bullet character, the check and
            // plain bullets keep theirs.
            let runs: Vec<_> = nodes.iter().filter_map(|node| match &node.node_type {
                RenderNodeType::TextRun(run) => Some((node.bbox, run)),
                _ => None,
            }).collect();
            let markers: Vec<_> = runs.iter().filter(|(_, run)| run.char_start.is_none() && run.para_index.is_some())
                .map(|(_, run)| (run.para_index.unwrap(), run.text.clone())).collect();
            assert_eq!(markers, [(1, "\u{F06F}".to_owned()), (2, "\u{F06C}".to_owned())], "{name}");
            // As Hangul draws it (measured at 288 dpi): a square of the font size, 0.85em above
            // the baseline, the text starting 1.5em (the square and the 50% distance) after it.
            let (text_box, text) = runs.iter().find(|(_, run)| run.para_index == Some(0) && run.char_start.is_some())
                .unwrap_or_else(|| panic!("{name}: the image paragraph's text"));
            let size = text.style.font_size;
            assert!((bbox.width - size).abs() < 0.01 && (bbox.height - size).abs() < 0.01, "{name}: {bbox:?} for {size}px");
            assert!((bbox.y + 0.85 * size - (text_box.y + text.baseline)).abs() < 0.01, "{name}: {bbox:?} {text_box:?}");
            assert!((text_box.x - (bbox.x + 1.5 * size)).abs() < 0.5, "{name}: {bbox:?} {text_box:?}");
            // The native preview paints it as a toned PNG in the same box.
            let layout = document.layout(PageRange(0..1)).unwrap();
            let [shown] = layout.pages[0].bullet_pictures.as_slice() else { panic!("{name}: the preview shows the bullet picture") };
            assert_eq!(shown.bounds, super::super::page_rect(*bbox), "{name}");
            assert!(shown.png.starts_with(b"\x89PNG") && shown.png != picture, "{name}: toned by contrast 20 and brightness 10");
        }
    }

    /// The `hh:heading` 한글 2024 wrote for a 개요 paragraph at level 9 (eight Ctrl+Num + after 개요
    /// 적용, saved as HWPX 12-13): a 2016 paragraph `hp:switch`, NONE as the fallback.
    const HANGUL_OUTLINE_LEVEL9_HEADING: &str = "<hp:switch><hp:case hp:required-namespace=\"http://www.hancom.co.kr/hwpml/2016/paragraph\">\
        <hh:heading type=\"OUTLINE\" idRef=\"0\" level=\"8\"/></hp:case><hp:default>\
        <hh:heading type=\"NONE\" idRef=\"0\" level=\"0\"/></hp:default></hp:switch>";

    #[test]
    fn outline_levels_eight_to_ten_step_and_store_as_hangul_does() {
        use ::rhwp::parser::tags::HWPTAG_PARA_SHAPE;
        // Hangul's own files: an 개요 paragraph at level 9 reads as level 9 (0-based 8) of a
        // ten-level 개요, whose levels 9 and 10 have no number.
        for bytes in [
            &include_bytes!("../../tests/fixtures/hangul-outline-level9.hwp")[..],
            &include_bytes!("../../tests/fixtures/hangul-outline-level9.hwpx")[..],
        ] {
            let hangul = EngineDocument::open(bytes).unwrap();
            let outline = hangul.body_paragraph_outline(BODY).unwrap();
            assert_eq!((outline.level, outline.level_count()), (Some(8), 10));
            assert!(outline.supports_level(9) && !outline.supports_level(10));
        }
        let hangul_hwp = EngineDocument::open(include_bytes!("../../tests/fixtures/hangul-outline-level9.hwp")).unwrap();
        let hangul_shape = hangul_hwp.core.document().sections[0].paragraphs[0].para_shape_id;
        let hangul_record = saved_hwp_record(&hangul_hwp, HWPTAG_PARA_SHAPE, usize::from(hangul_shape));
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.replace_text(crate::TextRange { paragraph: BODY, bytes: 0..0 }, "가나다").unwrap();
        for format in FORMATS {
            let mut doc = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            assert_eq!(doc.body_paragraph_outline(BODY).unwrap().level_count(), 10, "{format:?}: new documents have Hangul's ten-level 개요");
            assert!(doc.set_body_paragraph_outline(BODY, Some(0)).unwrap().changed);
            for level in 1..=9 {
                assert!(doc.set_body_paragraph_outline(BODY, Some(level)).unwrap().changed, "{format:?} {level}");
                assert_eq!(doc.body_paragraph_outline(BODY).unwrap().level, Some(level));
            }
            assert_eq!(doc.set_body_paragraph_outline(BODY, Some(10)), Err(EditDocumentError::InvalidRange), "ten levels");
            // Level 8 is ㉮ in Hangul's default 개요; levels 9 and 10 draw no number.
            doc.set_body_paragraph_outline(BODY, Some(7)).unwrap();
            assert!(doc.core.render_page_svg_native(0).unwrap().contains('㉮'), "{format:?}: level 8 draws ㉮");
            doc.set_body_paragraph_outline(BODY, Some(8)).unwrap();
            assert!(!doc.core.render_page_svg_native(0).unwrap().contains('㉮'));
            let bytes = doc.encode(format).unwrap();
            let saved = EngineDocument::open(&bytes).unwrap();
            assert_eq!(saved.body_paragraph_outline(BODY).unwrap().level, Some(8), "{format:?}");
            if format == DocumentFormat::Hwpx {
                assert!(hwpx_header(&bytes).contains(HANGUL_OUTLINE_LEVEL9_HEADING), "{format:?}: Hangul's switch");
            } else {
                // As Hangul stores it: 개요 in the head bits, the level bits full at 6, the level
                // itself in the record's last four bytes.
                let shape = saved.core.document().sections[0].paragraphs[0].para_shape_id;
                let record = saved_hwp_record(&saved, HWPTAG_PARA_SHAPE, usize::from(shape));
                let bits = |record: &[u8]| {
                    let attr1 = u32::from_le_bytes(record[0..4].try_into().unwrap());
                    ((attr1 >> 23) & 3, (attr1 >> 25) & 7, record[record.len() - 4..].to_vec())
                };
                assert_eq!(bits(&record), (1, 6, vec![8, 0, 0, 0]));
                assert_eq!(bits(&record), bits(&hangul_record), "the bits Hangul wrote");
            }
            // Back up from the tenth level, and off.
            let mut back = EngineDocument::open(&bytes).unwrap();
            assert!(back.set_body_paragraph_outline(BODY, Some(9)).unwrap().changed);
            assert!(back.set_body_paragraph_outline(BODY, Some(6)).unwrap().changed);
            assert!(back.set_body_paragraph_outline(BODY, None).unwrap().changed);
        }
    }

    #[test]
    fn n011_document_style_import_reuses_exact_marker_free_seven_level_outline() {
        exercise_n011_exact_outline_import(DocumentFormat::Hwp);
    }

    #[test]
    fn n011_document_style_import_reuses_exact_marker_free_seven_level_outline_hwpx() {
        exercise_n011_exact_outline_import(DocumentFormat::Hwpx);
    }

    fn exercise_n011_exact_outline_import(format: DocumentFormat) {
        fn assert_saved_section_owner(section: &Section, format: DocumentFormat, expected: u16) {
            let mut owners = section.paragraphs.iter().enumerate().flat_map(|(index, paragraph)| {
                paragraph.controls.iter().filter_map(move |control| match control {
                    Control::SectionDef(owner) => Some((index, owner.outline_numbering_id)),
                    _ => None,
                })
            });
            assert_eq!(owners.next(), Some((0, expected)), "{format:?}: typed section owner");
            assert!(owners.next().is_none(), "{format:?}: unique section owner");
            assert_eq!(section.section_def.outline_numbering_id, expected);
            if format == DocumentFormat::Hwp {
                use ::rhwp::parser::{record::Record, tags};
                let records = Record::read_all(section.raw_stream.as_deref().unwrap()).unwrap();
                let mut headers = records.iter().filter(|record| {
                    record.tag_id == tags::HWPTAG_CTRL_HEADER
                        && record.data.starts_with(&tags::CTRL_SECTION_DEF.to_le_bytes())
                });
                let header = headers.next().unwrap();
                assert!(headers.next().is_none(), "unique HWP secd header");
                // Four-byte control ID followed by 14 bytes of section fields.
                assert_eq!(u16::from_le_bytes(header.data[18..20].try_into().unwrap()), expected);
            }
        }

        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.replace_text(crate::TextRange { paragraph: BODY, bytes: 0..0 }, "개요 원본🙂").unwrap();
        let pattern = BasicNumberingPattern::Parenthesized;
        let numbering = seed.create_basic_numbering(BODY, BasicNumbering { pattern, level: 6, start: 23 }).unwrap();
        seed.set_body_paragraph_numbering(BODY, None).unwrap();
        // HWP writes the paragraph-owned secd; HWPX writes the section projection.
        let section = &mut seed.core.document_mut().sections[0];
        let mut owners = section.paragraphs[0].controls.iter_mut().filter_map(|control| match control {
            Control::SectionDef(owner) => Some(owner),
            _ => None,
        });
        let owner = owners.next().unwrap();
        assert_eq!(owner.outline_numbering_id, section.section_def.outline_numbering_id);
        owner.outline_numbering_id = numbering;
        assert!(owners.next().is_none());
        section.section_def.outline_numbering_id = numbering;
        seed.set_body_paragraph_outline(BODY, Some(6)).unwrap();
        let document = seed.core.document();
        let para = document.sections[0].paragraphs[0].para_shape_id;
        let chars = document.doc_info.styles[0].char_shape_id;
        let style = seed.add_style_definition("합성 일곱 수준", 0, para, chars, None, None).unwrap();

        {
            let bytes = seed.encode(format).unwrap();
            let source = EngineDocument::open(&bytes).unwrap();
            let mut target = EngineDocument::open(&bytes).unwrap();
            let document = source.core.document();
            let (para, _) = style_shapes(&document.doc_info, style).unwrap();
            let shape = &document.doc_info.para_shapes[usize::from(para)];
            assert_eq!((shape.head_type.clone(), shape.numbering_id, shape.para_level), (HeadType::Outline, 0, 6));
            assert_saved_section_owner(&document.sections[0], format, numbering);
            let definition = &document.doc_info.numberings[usize::from(numbering - 1)];
            assert_eq!(definition.level_formats, basic_numbering_formats(pattern));
            assert_eq!(definition.level_start_numbers, [1, 1, 1, 1, 1, 1, 23]);

            let before = target.encode(format).unwrap();
            let source_before = source.encode(format).unwrap();
            assert_eq!(
                target.import_paragraph_style(&source, style, "가져온 개요"),
                Err(EditDocumentError::UnsupportedContent),
                "{format:?}",
            );
            assert!(source.encode(format).unwrap() == source_before);
            assert!(target.encode(format).unwrap() == before);
        }

        let definition = &mut seed.core.document_mut().doc_info.numberings[usize::from(numbering - 1)];
        for head in &mut definition.heads { head.char_shape_id = u32::MAX; }
        definition.raw_data = None;
        definition.raw_para_heads = None;
        definition.raw_para_heads_namespaces = None;
        {
            let bytes = seed.encode(format).unwrap();
            let source = EngineDocument::open(&bytes).unwrap();
            let mut target = EngineDocument::open(&bytes).unwrap();
            assert_saved_section_owner(&source.core.document().sections[0], format, numbering);
            let source_info = &source.core.document().doc_info;
            let target_info = &target.core.document().doc_info;
            let definition = &source_info.numberings[usize::from(numbering - 1)];
            let (source_para, source_chars) = style_shapes(source_info, style).expect("source style resources");
            let shape = &source_info.para_shapes[usize::from(source_para)];
            assert_eq!((shape.head_type.clone(), shape.numbering_id, shape.para_level), (HeadType::Outline, 0, 6));
            assert_eq!(definition.level_formats, basic_numbering_formats(pattern));
            assert_eq!(definition.level_start_numbers, [1, 1, 1, 1, 1, 1, 23]);
            assert!(definition.heads.iter().all(|head| head.char_shape_id == u32::MAX),
                "{format:?}: marker IDs {:?}", definition.heads.iter().map(|head| head.char_shape_id).collect::<Vec<_>>());
            let xml_heads = definition.raw_para_heads.as_ref().map(|xml| xml.matches("<hh:paraHead ").count());
            let catalog: serde_json::Value = serde_json::from_str(&source.core.get_agent_numbering_definitions_native()).unwrap();
            let entry = &catalog[usize::from(numbering - 1)];
            if format == DocumentFormat::Hwpx {
                assert_eq!(xml_heads, Some(10), "the writer stores all ten XML heads");
                assert_eq!(entry["id"].as_u64(), Some(u64::from(numbering)));
                assert_eq!(entry["startNumbers"], serde_json::json!([1, 1, 1, 1, 1, 1, 23]));
                let bindings = definition.raw_para_heads_namespaces.as_ref().expect("HWPX numbering owner");
                assert!(bindings.len() > 1, "the writer declares inherited header namespaces");
                assert!(bindings.iter().any(|(prefix, uri)| {
                    prefix == "hh" && uri == "http://www.hancom.co.kr/hwpml/2011/head"
                }));
                let mut extended = EngineDocument::open(&bytes).unwrap();
                let raw = &mut extended.core.document_mut().doc_info.numberings[usize::from(numbering - 1)]
                    .raw_para_heads;
                let xml = raw.as_deref().unwrap();
                let changed = xml.replacen("start=\"23\" level=\"8\"", "start=\"31\" level=\"8\"", 1);
                assert_ne!(changed, xml);
                *raw = Some(changed);
                let edited_bytes = extended.encode(format).unwrap();
                let source = EngineDocument::open(&edited_bytes).unwrap();
                let mut target = EngineDocument::open(&edited_bytes).unwrap();
                let extended_outline = &source.core.document().doc_info.numberings[usize::from(numbering - 1)];
                assert_eq!(certify_section_outline(&source.core, numbering), Err(EditDocumentError::UnsupportedContent));
                let source_before = source.encode(format).unwrap();
                let target_before = target.encode(format).unwrap();
                assert_eq!(
                    target.import_paragraph_style(&source, style, "가져온 개요"),
                    Err(EditDocumentError::UnsupportedContent),
                    "identical definitions with a distinct eighth level must still be rejected",
                );
                assert!(source.encode(format).unwrap() == source_before);
                assert!(target.encode(format).unwrap() == target_before);
                let reopened = EngineDocument::open(&target_before).unwrap();
                assert_saved_section_owner(&reopened.core.document().sections[0], format, numbering);
                let saved = &reopened.core.document().doc_info.numberings[usize::from(numbering - 1)];
                assert!(same_outline_definition(extended_outline, saved), "preserve all stored HWPX heads");
            }
            let (source_id, source_outline) = section_outline_definition(&source.core).unwrap_or_else(|error| {
                panic!("{format:?}: source section proof failed: {error:?}; XML heads {xml_heads:?}; catalog {entry}");
            });
            let (target_id, target_outline) = section_outline_definition(&target.core).expect("target section proof");
            assert_eq!(certify_section_outline(&source.core, source_id), Ok(()),
                "{format:?}: engine catalog rejected source {entry}; XML heads {xml_heads:?}");
            assert_eq!(certify_section_outline(&target.core, target_id), Ok(()), "{format:?}: target catalog");
            assert!(same_outline_definition(source_outline, target_outline), "{format:?}: source/target definition");
            eprintln!("{format:?}: outline definition and full namespace ownership match");
            assert!(matching_border(source_info, target_info, shape.border_fill_id, false), "{format:?}: paragraph border");
            let tab = source_info.tab_defs.get(usize::from(shape.tab_def_id)).expect("source tab");
            let mapped_tab = existing_shape(&target_info.tab_defs, tab, |tab| tab.raw_data = None)
                .unwrap_or_else(|error| panic!("{format:?}: target tab mapping: {error:?}"));
            eprintln!("{format:?}: tab mapping {} -> {mapped_tab}", shape.tab_def_id);
            let mut mapped_shape = shape.clone();
            mapped_shape.tab_def_id = mapped_tab;
            let mapped_para = existing_shape(&target_info.para_shapes, &mapped_shape, |shape| shape.raw_data = None)
                .unwrap_or_else(|error| panic!("{format:?}: target paragraph shape after tab mapping: {error:?}"));
            eprintln!("{format:?}: paragraph shape mapping {source_para} -> {mapped_para}");
            assert!(imported_character_shape(source_info, target_info, source_chars, Some((format, format))).is_ok(),
                "{format:?}: style character shape");
            let (actual_para, _) = target.imported_style_shapes(&source, style)
                .unwrap_or_else(|error| panic!("{format:?}: complete import resource check: {error:?}"));
            assert_eq!(actual_para, mapped_para);
            let section_before = section_model_digest(&target.core.document().sections[0]);
            let before = target.encode(format).unwrap();
            assert_eq!(target.import_paragraph_style(&source, style, "합성 일곱 수준"),
                Err(EditDocumentError::InvalidRange), "{format:?}: duplicate after resource preflight");
            assert!(target.encode(format).unwrap() == before);
            let mut wrong = EngineDocument::open(&bytes).unwrap();
            let wrong_definition = &mut wrong.core.document_mut().doc_info.numberings[usize::from(numbering - 1)];
            wrong_definition.level_start_numbers[6] = 24;
            wrong_definition.raw_data = None;
            wrong_definition.raw_para_heads = None;
            wrong_definition.raw_para_heads_namespaces = None;
            assert_eq!(target.import_paragraph_style(&wrong, style, "다른 시작값"), Err(EditDocumentError::UnsupportedContent));
            assert!(target.encode(format).unwrap() == before);
            let added = target.import_paragraph_style(&source, style, "가져온 개요").unwrap_or_else(|error| {
                panic!("{format:?}: positive import failed after exact resource and duplicate checks: {error:?}");
            });
            let reopened = EngineDocument::open(&target.encode(format).unwrap()).unwrap();
            assert_saved_section_owner(&reopened.core.document().sections[0], format, numbering);
            assert_eq!(reopened.paragraph_style_shape_ids(added), source.paragraph_style_shape_ids(style));
            assert_eq!(reopened.next_paragraph_style(added), Ok(Some(added)));
            assert_eq!(section_model_digest(&reopened.core.document().sections[0]), section_before);
            let (source_id, original) = section_outline_definition(&source.core).unwrap();
            let (saved_id, saved) = section_outline_definition(&reopened.core).unwrap();
            assert_eq!(source_id, saved_id);
            assert!(same_outline_definition(original, saved));
            assert_eq!(saved.level_start_numbers[6], 23);
        }
    }

    #[test]
    fn n011_hwpx_roundtrip_preserves_ten_section_outline_heads() {
        let format = DocumentFormat::Hwpx;
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.replace_text(crate::TextRange { paragraph: BODY, bytes: 0..0 }, "저장 개요").unwrap();
        let pattern = BasicNumberingPattern::Parenthesized;
        let numbering = seed.create_basic_numbering(BODY, BasicNumbering { pattern, level: 6, start: 23 }).unwrap();
        seed.set_body_paragraph_numbering(BODY, None).unwrap();
        let section = &mut seed.core.document_mut().sections[0];
        section.section_def.outline_numbering_id = numbering;
        let mut owners = section.paragraphs[0].controls.iter_mut().filter_map(|control| match control {
            Control::SectionDef(owner) => Some(owner),
            _ => None,
        });
        owners.next().unwrap().outline_numbering_id = numbering;
        assert!(owners.next().is_none());
        seed.set_body_paragraph_outline(BODY, Some(6)).unwrap();

        let mut fixture = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
        let index = usize::from(numbering - 1);
        let definition = &mut fixture.core.document_mut().doc_info.numberings[index];
        let raw = definition.raw_para_heads.as_deref().unwrap();
        let heads: Vec<_> = raw.split_inclusive("</hh:paraHead>").collect();
        assert_eq!(heads.len(), 10, "the generated fixture has ten heads");
        let mut expected_raw = heads[..7].concat();
        for (head, (level, start, label)) in heads[7..].iter().zip([
            (8, 31, "제^8항"), (9, 42, "[^9]"), (10, 53, "부록-^10"),
        ]) {
            let (opening, _) = head.split_once('>').unwrap();
            assert!(opening.contains(&format!("level=\"{level}\"")));
            let (prefix, rest) = opening.split_once("start=\"").unwrap();
            let (_, suffix) = rest.split_once('"').unwrap();
            expected_raw.push_str(&format!("{prefix}start=\"{start}\"{suffix}>{label}</hh:paraHead>"));
        }
        let expected_namespaces = definition.raw_para_heads_namespaces.clone();
        assert!(expected_namespaces.as_ref().unwrap().iter().any(|(prefix, uri)| {
            prefix == "hh" && uri == "http://www.hancom.co.kr/hwpml/2011/head"
        }));
        definition.raw_para_heads = Some(expected_raw.clone());
        let input = fixture.encode(format).unwrap();

        let loaded = EngineDocument::open(&input).unwrap();
        let saved = loaded.encode(format).unwrap();
        let reopened = EngineDocument::open(&saved).unwrap();
        for document in [&loaded, &reopened] {
            let model = document.core.document();
            let [section] = model.sections.as_slice() else { panic!("expected one section"); };
            assert_eq!(section.section_def.outline_numbering_id, numbering);
            let mut owners = section.paragraphs.iter().flat_map(|p| &p.controls).filter_map(|control| match control {
                Control::SectionDef(owner) => Some(owner.outline_numbering_id),
                _ => None,
            });
            assert_eq!(owners.next(), Some(numbering));
            assert!(owners.next().is_none());
            let paragraph = &section.paragraphs[0];
            let shape = &model.doc_info.para_shapes[usize::from(paragraph.para_shape_id)];
            assert_eq!(shape.head_type, HeadType::Outline);
            assert_eq!(shape.para_level, 6);
            let definition = &model.doc_info.numberings[index];
            assert_eq!(definition.raw_para_heads.as_deref(), Some(expected_raw.as_str()));
            assert_eq!(definition.raw_para_heads_namespaces, expected_namespaces);
            assert_eq!(definition.level_formats, basic_numbering_formats(pattern));
            assert_eq!(definition.level_start_numbers, [1, 1, 1, 1, 1, 1, 23]);
        }
        let before = &loaded.core.document().doc_info.numberings[index];
        let after = &reopened.core.document().doc_info.numberings[index];
        assert_eq!(record_digest(&before.heads), record_digest(&after.heads));
    }

    #[test]
    fn section_outline_level_keeps_stored_definition_in_both_formats() {
        let mut document = EngineDocument::create(crate::NewDocument::default()).unwrap();
        document.replace_text(crate::TextRange { paragraph: BODY, bytes: 0..0 }, "한🙂글").unwrap();
        let initial = document.body_paragraph_outline(BODY).unwrap();
        assert!(initial.definition_id > 0 && initial.supports_level(1));
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let mut doc = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let before = doc.body_paragraph_outline(BODY).unwrap();
            assert_eq!(before, initial);
            assert_eq!(doc.set_body_paragraph_outline(BODY, Some(10)), Err(EditDocumentError::InvalidRange), "ten levels");
            assert!(doc.set_body_paragraph_outline(BODY, Some(1)).unwrap().changed);
            assert!(!doc.set_body_paragraph_outline(BODY, Some(1)).unwrap().changed);
            let mut again = EngineDocument::open(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(again.body_paragraph_outline(BODY).unwrap().definition_id, before.definition_id);
            assert_eq!(again.body_paragraph_outline(BODY).unwrap().level, Some(1));
            assert!(again.set_body_paragraph_outline(BODY, None).unwrap().changed);
            let mut reopened = EngineDocument::open(&again.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_paragraph_outline(BODY), Ok(before));
            let mut protected = EngineDocument::open(&reopened.encode(format).unwrap()).unwrap();
            protected.core.document_mut().header.distribution = true;
            let preserved = section_model_digest(&protected.core.document().sections[0]);
            assert_eq!(protected.set_body_paragraph_outline(BODY, Some(1)), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(section_model_digest(&protected.core.document().sections[0]), preserved);
            reopened.set_body_paragraph_numbering(BODY, Some(ParagraphNumbering { definition_id: 1, level: 0 })).unwrap();
            assert_eq!(reopened.set_body_paragraph_outline(BODY, Some(1)), Err(EditDocumentError::UnsupportedContent));
        }
        document.core.document_mut().sections[0].section_def.outline_numbering_id = 0;
        assert_eq!(document.set_body_paragraph_outline(BODY, Some(1)), Err(EditDocumentError::UnsupportedContent));
    }

    #[test]
    fn paragraph_style_rename_changes_only_local_name_and_rejects_protected_definitions() {
        let mut document = EngineDocument::create(crate::NewDocument::default()).unwrap();
        let id = document.create_paragraph_style(0, "기존 이름").unwrap();
        document.create_paragraph_style(0, "Café").unwrap();
        let index = usize::from(id);
        let resources = &mut document.core.document_mut().doc_info;
        resources.styles[index].english_name = "Original English".into();
        resources.styles[index].next_style_id = 0;
        resources.styles[index].lang_id = 1033;
        let other = resources.styles.iter().find(|style| !style.english_name.is_empty()
            && style.english_name != "Original English").unwrap().english_name.clone();
        let character_id = resources.styles.iter().position(|style| style.style_type == 1).unwrap() as u8;
        let before = resources.styles[index].clone();
        assert_eq!(document.rename_paragraph_style(id, &other), Err(EditDocumentError::InvalidRange));
        #[cfg(windows)]
        assert_eq!(document.rename_paragraph_style(id, "Cafe\u{301}"), Err(EditDocumentError::InvalidRange));
        assert_eq!(document.rename_paragraph_style(character_id, "새 이름"), Err(EditDocumentError::InvalidRange));
        document.core.document_mut().doc_info.styles[index].lock_form = true;
        assert_eq!(document.rename_paragraph_style(id, "새 이름"), Err(EditDocumentError::UnsupportedContent));
        let style = &mut document.core.document_mut().doc_info.styles[index];
        style.lock_form = false;
        let mut raw = serialize_style(style);
        raw.extend_from_slice(&[0x34, 0x12]);
        style.raw_data = Some(raw);
        assert_eq!(document.rename_paragraph_style(id, "새 이름"), Err(EditDocumentError::UnsupportedContent));
        document.core.document_mut().doc_info.styles[index].raw_data = None;
        assert_eq!(document.rename_paragraph_style(id, "새 이름"), Ok(true));
        let mut expected = before;
        expected.local_name = "새 이름".into();
        assert_eq!(record_digest(&document.core.document().doc_info.styles[index]), record_digest(&expected));
    }

    #[test]
    fn new_paragraph_style_reuses_stored_shapes_in_both_formats() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "앞📝뒤").unwrap();
        document.core.apply_para_format_native(0, 0, r#"{"indent":1200}"#).unwrap();
        let source = document.body_paragraph_style(BODY).unwrap();
        for format in FORMATS {
            let mut document = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let resources = &document.core.document().doc_info;
            let definition = resources.styles[usize::from(source)].clone();
            let counts = (resources.styles.len(), resources.para_shapes.len(), resources.char_shapes.len());
            assert_ne!(document.core.document().sections[0].paragraphs[0].para_shape_id, definition.para_shape_id);
            let original = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            let character = document.character_style_declarations()[0].0;
            assert_eq!(document.create_paragraph_style(character, "글자 정의 원본"), Err(EditDocumentError::InvalidRange));
            assert_eq!(document.create_paragraph_style(source, &definition.local_name), Err(EditDocumentError::InvalidRange));
            if !definition.english_name.is_empty() {
                assert_eq!(document.create_paragraph_style(source, &definition.english_name), Err(EditDocumentError::InvalidRange));
            }
            assert_eq!(document.encode(format).unwrap(), original);
            let id = document.create_paragraph_style(source, "저장 모양 가📝").unwrap();
            let created = document.encode(format).unwrap();
            assert_eq!(document.create_paragraph_style(source, "저장 모양 가📝"), Err(EditDocumentError::InvalidRange));
            #[cfg(windows)]
            assert_eq!(document.create_paragraph_style(source, "저장 모양 \u{1100}\u{1161}📝"), Err(EditDocumentError::InvalidRange));
            assert_eq!(document.encode(format).unwrap(), created);
            let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let resources = &reopened.core.document().doc_info;
            let added = &resources.styles[usize::from(id)];
            assert_eq!(added.local_name, "저장 모양 가📝");
            let old = &resources.styles[usize::from(source)];
            assert_eq!((&old.local_name, &old.english_name, old.next_style_id, old.style_type,
                old.para_shape_id, old.char_shape_id),
                (&definition.local_name, &definition.english_name, definition.next_style_id, definition.style_type,
                definition.para_shape_id, definition.char_shape_id));
            assert_eq!(added.next_style_id, id);
            assert_eq!(added.para_shape_id, definition.para_shape_id);
            assert_eq!(added.char_shape_id, definition.char_shape_id);
            assert_eq!((resources.styles.len(), resources.para_shapes.len(), resources.char_shapes.len()),
                (counts.0 + 1, counts.1, counts.2));
            assert_eq!(reopened.body_paragraph_style(BODY), Ok(source));
            assert_eq!(reopened.body_paragraph_geometry(BODY).unwrap().indent, 1200);
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), original);
        }
    }

    #[test]
    fn g039_plain_style_alignment_hwp() {
        exercise_g039_plain_style_alignment(DocumentFormat::Hwp);
    }

    #[test]
    fn g039_plain_style_alignment_hwpx() {
        exercise_g039_plain_style_alignment(DocumentFormat::Hwpx);
    }

    #[test]
    fn g039_plain_style_alignment_stored_rows_hwp() {
        exercise_g039_stored_rows(DocumentFormat::Hwp);
    }

    #[test]
    fn g039_plain_style_alignment_stored_rows_hwpx() {
        exercise_g039_stored_rows(DocumentFormat::Hwpx);
    }

    #[test]
    #[ignore = "requires an explicit isolated synthetic-fixture directory"]
    fn g039_export_native_style_alignment_fixtures() {
        let directory = std::env::var_os("JUEONY_G039_SYNTHETIC_FIXTURES").unwrap();
        let directory = std::path::PathBuf::from(directory);
        let (seed, _, _, _) = g039_stored_rows_fixture();
        for (format, name) in [(DocumentFormat::Hwp, "source.hwp"), (DocumentFormat::Hwpx, "source.hwpx")] {
            use std::io::Write;
            let mut file = std::fs::File::create_new(directory.join(name)).unwrap();
            file.write_all(&seed.encode(format).unwrap()).unwrap();
        }
    }

    fn g039_stored_rows_fixture() -> (EngineDocument, u8, u8, crate::SectionPageSetup) {
        let (mut seed, style, shared) = g039_style_fixture();
        let mut setup = seed.section_page_setup(0).unwrap();
        setup.margins.left.0 += 1000;
        assert_eq!(seed.set_section_page_setup(0, setup), Ok(true));
        // Author the synthetic fixture's generated geometry as stored rows. The
        // HWPX writer deliberately omits rows flagged as runtime-only reflow.
        for paragraph in &mut seed.core.document_mut().sections[0].paragraphs {
            for row in &mut paragraph.line_segs {
                row.tag &= !::rhwp::model::paragraph::LineSeg::TAG_IMPLEMENTATION_PROPERTY;
            }
        }

        (seed, style, shared, setup)
    }

    fn exercise_g039_stored_rows(format: DocumentFormat) {
        let (seed, style, shared, setup) = g039_stored_rows_fixture();
        let second = BodyParagraph { paragraph: 1, ..BODY };
        let third = BodyParagraph { paragraph: 2, ..BODY };
        let mut doc = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
        let inherited = &doc.core.document().sections[0].paragraphs[0];
        assert!(!inherited.line_segs.is_empty(), "{format:?}: expected saved rows");
        let rows = |doc: &EngineDocument| doc.core.document().sections[0].paragraphs[0]
            .line_segs.iter().map(|row| (row.text_start, row.vertical_pos, row.line_height))
            .collect::<Vec<_>>();
        let other_paragraphs = |doc: &EngineDocument| {
            let paragraphs = &doc.core.document().sections[0].paragraphs;
            [record_digest(&paragraphs[1]), record_digest(&paragraphs[2])]
        };
        let original_rows = rows(&doc);
        let original_others = other_paragraphs(&doc);
        let original_pages = doc.core.page_count();
        let position = crate::TextPosition { paragraph: BODY, byte: 0 };
        let original_caret = doc.caret_rect(position).unwrap();
        let (shape, original_alignment) = doc.plain_body_style_alignment(style).unwrap();
        let requested = if original_alignment == ParagraphAlignment::Center {
            ParagraphAlignment::Left
        } else {
            ParagraphAlignment::Center
        };
        let initial = doc.encode(format).unwrap();
        let checkpoint = doc.checkpoint().unwrap();

        assert_eq!(doc.set_plain_body_style_alignment(style, shape, requested), Ok(true));
        assert_eq!(doc.body_paragraph_alignment(BODY), Ok(requested));
        assert_eq!(rows(&doc), original_rows);
        assert_eq!(other_paragraphs(&doc), original_others);
        let saved = doc.encode(format).unwrap();
        let reopened = EngineDocument::open(&saved).unwrap();
        assert_eq!(reopened.body_paragraph_alignment(BODY), Ok(requested));
        assert_eq!(reopened.body_paragraph_alignment(second), Ok(ParagraphAlignment::Right));
        assert_eq!(reopened.body_paragraph_alignment(third), Ok(original_alignment));
        assert_eq!(reopened.body_paragraph_style(BODY), Ok(style));
        assert_eq!(reopened.body_paragraph_style(second), Ok(style));
        assert_eq!(reopened.body_paragraph_style(third), Ok(shared));
        assert_eq!(reopened.plain_body_style_alignment(shared), Ok((shape, original_alignment)));
        assert_eq!(rows(&reopened), original_rows);
        assert_eq!(reopened.core.page_count(), original_pages);
        let caret = reopened.caret_rect(position).unwrap();
        assert!((caret.x - original_caret.x).abs() > 1.0);
        assert_eq!((caret.page_index, caret.y, caret.height),
            (original_caret.page_index, original_caret.y, original_caret.height));
        assert_eq!(reopened.section_page_setup(0), Ok(setup));
        doc.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(doc.encode(format).unwrap(), initial);
    }

    fn g039_style_fixture() -> (EngineDocument, u8, u8) {
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.core.insert_text_native(0, 0, 0, "첫째둘째셋째").unwrap();
        seed.core.split_paragraph_native(0, 0, 2, None).unwrap();
        seed.core.split_paragraph_native(0, 1, 2, None).unwrap();
        let second = BodyParagraph { paragraph: 1, ..BODY };
        let third = BodyParagraph { paragraph: 2, ..BODY };
        let base_style = seed.body_paragraph_style(BODY).unwrap();
        let style = seed.create_paragraph_style(base_style, "검증 스타일").unwrap();
        let shared = seed.create_paragraph_style(base_style, "공유 스타일").unwrap();
        seed.set_body_paragraph_style(BODY, style).unwrap();
        seed.set_body_paragraph_style(second, style).unwrap();
        seed.set_body_paragraph_style(third, shared).unwrap();
        seed.set_body_paragraph_alignment(second, ParagraphAlignment::Right).unwrap();
        // G038's shared style-owner check uses the same canonical starting point.
        let seed = EngineDocument::open(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        (seed, style, shared)
    }

    fn exercise_g039_plain_style_alignment(format: DocumentFormat) {
        let (seed, style, shared) = g039_style_fixture();
        let second = BodyParagraph { paragraph: 1, ..BODY };
        let third = BodyParagraph { paragraph: 2, ..BODY };
        {
            let bytes = seed.encode(format).unwrap();
            let mut doc = EngineDocument::open(&bytes).unwrap();
            doc.check_plain_style_references().expect("G038 flat style-owner fixture");
            let storage_state = |doc: &EngineDocument| {
                let model = doc.core.document();
                (
                    model.sections[0].raw_stream.clone(),
                    model.doc_info.raw_stream.clone(),
                    model.sections[0].paragraphs.iter()
                        .map(|paragraph| paragraph.line_segs.len())
                        .collect::<Vec<_>>(),
                )
            };
            let storage_before = storage_state(&doc);
            let expected_shape = doc.core.document().doc_info.styles[usize::from(style)].para_shape_id;
            let third_alignment = doc.body_paragraph_alignment(third).unwrap();
            assert!(doc.core.document().sections[0].paragraphs[0].line_segs.is_empty());
            let before = doc.encode(format).unwrap();
            assert_eq!(doc.set_plain_body_style_alignment(style, expected_shape, ParagraphAlignment::Center),
                Err(EditDocumentError::EditFailed), "{format:?}: refuse to materialize missing stored rows");
            assert_eq!(doc.encode(format).unwrap(), before);
            assert_eq!(storage_state(&doc), storage_before);
            assert_eq!(doc.body_paragraph_alignment(second), Ok(ParagraphAlignment::Right));
            assert_eq!(doc.body_paragraph_alignment(third), Ok(third_alignment));
            assert_eq!(doc.body_paragraph_style(second), Ok(style));
            assert_eq!(doc.body_paragraph_style(third), Ok(shared));
            assert_eq!(doc.core.document().doc_info.styles[usize::from(shared)].para_shape_id, expected_shape);
        }
    }

    #[test]
    fn paragraph_geometry_roundtrips_and_restores_checkpoint() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "앞🙂뒤").unwrap();
        document.core.apply_para_format_native(0, 0, r#"{"alignment":"center","lineSpacing":170}"#).unwrap();
        let geometry = ParagraphGeometry {
            margin_left: 2400,
            margin_right: 1200,
            indent: -600,
            spacing_before: 400,
            spacing_after: 800,
        };

        for format in FORMATS {
            let mut document = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let before = document.body_paragraph_geometry(BODY).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            assert!(document.set_body_paragraph_geometry(BODY, geometry).unwrap().changed);
            assert!(!document.set_body_paragraph_geometry(BODY, geometry).unwrap().changed);
            let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_paragraph_geometry(BODY), Ok(geometry));
            assert_eq!(reopened.body_paragraph_alignment(BODY), Ok(ParagraphAlignment::Center));
            assert_eq!(supported_shape(&reopened.core, BODY).unwrap().1.line_spacing, 170);
            assert_eq!(reopened.paragraph_text(BODY), Ok("앞🙂뒤"));
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.body_paragraph_geometry(BODY), Ok(before));
        }
    }

    #[test]
    fn paragraph_style_rejects_missing_definition_resources() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "앞📝뒤").unwrap();
        let original = document.body_paragraph_style(BODY).unwrap();
        let target = document.paragraph_style_declarations().iter()
            .find(|(id, name)| *id != original && name == "본문").unwrap().0;
        document.core.document_mut().doc_info.styles[usize::from(target)].char_shape_id = u16::MAX;
        let resource_state = document_resource_state(document.core.document());
        let section = section_model_digest(&document.core.document().sections[0]);
        assert!(!document.paragraph_style_declarations().iter().any(|(id, _)| *id == target));
        assert_eq!(document.set_body_paragraph_style(BODY, target), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.body_paragraph_style(BODY), Ok(original));
        assert_eq!(section_model_digest(&document.core.document().sections[0]), section);
        assert!(document_resource_state(document.core.document()) == resource_state);
    }

    #[test]
    fn ordinary_paragraph_style_preserves_direct_formatting_and_roundtrips() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "앞🙂뒤").unwrap();
        document.core.apply_para_format_native(0, 0, r#"{"indent":-600}"#).unwrap();
        document.set_body_underline(crate::TextRange { paragraph: BODY, bytes: 3..7 }, true).unwrap();
        let initial_id = document.body_paragraph_style(BODY).unwrap();
        let target_id = document.core.document().doc_info.styles.iter().enumerate()
            .find(|(id, style)| *id != usize::from(initial_id)
                && style.style_type == 0 && style.local_name == "본문")
            .map(|(id, _)| u8::try_from(id).unwrap())
            .expect("the blank template contains the body style");

        for format in FORMATS {
            let mut document = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let geometry = supported_shape(&document.core, BODY).unwrap().1.indent;
            let checkpoint = document.checkpoint().unwrap();
            assert!(document.set_body_paragraph_style(BODY, target_id).unwrap().changed);
            assert!(!document.set_body_paragraph_style(BODY, target_id).unwrap().changed);
            let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_paragraph_style(BODY), Ok(target_id));
            assert_eq!(supported_shape(&reopened.core, BODY).unwrap().1.indent, geometry);
            assert_eq!(reopened.paragraph_text(BODY), Ok("앞🙂뒤"));
            assert_eq!(reopened.body_underline_at(crate::TextPosition { paragraph: BODY, byte: 3 }), Ok(crate::BodyUnderline::Single));
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.body_paragraph_style(BODY), Ok(initial_id));
        }
    }

    #[test]
    fn named_styles_and_other_section_assets_are_preserved() {
        // A minimal embedded asset is owned by the other section.
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "앞🙂뒤편").unwrap();
        document.core.insert_section_break_native(0, 0, "앞🙂".chars().count()).unwrap();
        document.core.apply_para_format_native(0, 0, r#"{"marginLeft":3600,"marginRight":1200,"indent":600,"lineSpacing":170}"#).unwrap();
        document.core.insert_picture_native(
            1, 0, 0, &[], PNG, 1800, 1800, 1, 1, "png", "정렬과 무관한 이미지", None, None,
        ).unwrap();

        for format in FORMATS {
            let mut reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let source = reopened.core.document();
            let styles = record_digest(&source.doc_info.styles);
            let neighbors = other_section_state(source, 0);
            let (_, shape) = supported_shape(&reopened.core, BODY).unwrap();
            let geometry = (shape.margin_left, shape.margin_right, shape.indent, shape.line_spacing);
            let previous = reopened.body_paragraph_alignment(BODY).unwrap();
            let checkpoint = reopened.checkpoint().unwrap();
            let original_file = reopened.encode(format).unwrap();

            assert!(reopened.set_body_paragraph_alignment(BODY, ParagraphAlignment::Right).unwrap().changed);
            assert_eq!(reopened.body_paragraph_alignment(BODY), Ok(ParagraphAlignment::Right));
            assert_eq!(reopened.paragraph_text(BODY), Ok("앞🙂"));
            assert_eq!(other_section_state(reopened.core.document(), 0), neighbors);
            assert_eq!(record_digest(&reopened.core.document().doc_info.styles), styles);
            let (_, shape) = supported_shape(&reopened.core, BODY).unwrap();
            assert_eq!((shape.margin_left, shape.margin_right, shape.indent, shape.line_spacing), geometry);

            let roundtrip = EngineDocument::open(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(roundtrip.body_paragraph_alignment(BODY), Ok(ParagraphAlignment::Right));
            let (_, shape) = supported_shape(&roundtrip.core, BODY).unwrap();
            assert_eq!((shape.margin_left, shape.margin_right, shape.indent, shape.line_spacing), geometry);
            let asset = &roundtrip.core.document().bin_data_content[0];
            assert_eq!(asset.extension, "png");
            assert_eq!(asset.data.load(), PNG);
            reopened.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(reopened.body_paragraph_alignment(BODY), Ok(previous));
            assert_eq!(reopened.encode(format).unwrap(), original_file);
        }
    }

    #[test]
    fn paragraph_solid_border_keeps_fill_and_shared_record_in_both_formats() {
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.core.insert_text_native(0, 0, 0, "대상 이웃").unwrap();
        seed.split_paragraph(crate::TextPosition { paragraph: BODY, byte: "대상 ".len() }).unwrap();
        let neighbor = BodyParagraph { paragraph: 1, ..BODY };
        let fill = [248, 226, 139];
        let stroke = [28, 66, 136];
        seed.set_body_paragraph_solid_background(BODY, fill).unwrap();
        for format in FORMATS {
            let mut doc = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            let shared = doc.core.document().doc_info.border_fills.clone();
            assert!(doc.set_body_paragraph_solid_border(BODY, stroke).unwrap_or_else(|error| panic!("{format:?}: {error:?}")).changed);
            assert!(!doc.set_body_paragraph_solid_border(BODY, stroke).unwrap().changed);
            assert_eq!(&doc.core.document().doc_info.border_fills[..shared.len()], &shared);
            let reopened = EngineDocument::open(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_paragraph_solid_border(BODY), Ok(Some(stroke)));
            assert_eq!(reopened.body_paragraph_solid_background(BODY), Ok(Some(fill)));
            assert_eq!(reopened.body_paragraph_solid_border(neighbor), Ok(None));
            let page = &reopened.layout(crate::PageRange(0..1)).unwrap().pages[0];
            assert_eq!(page.paragraph_borders.iter().map(|(_, c, _)| *c).collect::<Vec<_>>(), [stroke]);
            assert_eq!(page.paragraph_backgrounds.iter().map(|(_, c)| *c).collect::<Vec<_>>(), [fill]);
        }
        let doc = seed.core.document_mut();
        let id = doc.sections[0].paragraphs[0].para_shape_id;
        let fill_id = doc.doc_info.para_shapes[usize::from(id)].border_fill_id;
        doc.doc_info.border_fills[usize::from(fill_id - 1)].borders[0].line_type = BorderLineType::Dash;
        assert_eq!(seed.set_body_paragraph_solid_border(BODY, stroke), Err(EditDocumentError::UnsupportedContent));
    }

    #[test]
    fn paragraph_frame_sides_spacing_and_flags_round_trip_and_reach_the_page() {
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.core.insert_text_native(0, 0, 0, "대상 이웃").unwrap();
        seed.split_paragraph(crate::TextPosition { paragraph: BODY, byte: "대상 ".len() }).unwrap();
        let neighbor = BodyParagraph { paragraph: 1, ..BODY };
        let red = [200, 30, 30];
        let blue = [20, 40, 160];
        let frame = crate::ParagraphFrame {
            // 왼쪽 dashed, 오른쪽 none, 위 double, 아래 thick solid.
            sides: [(2, 3, red), (0, 0, [0, 0, 0]), (8, 1, blue), (1, 10, blue)],
            fill: Some([250, 240, 200]),
            pattern: (0, [0, 0, 0]),
            spacing: [283, 283, 567, 567],
            connect: true,
            ignore_margin: true,
        };
        for format in FORMATS {
            let mut doc = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            let plain = doc.body_paragraph_frame(BODY).unwrap();
            assert_eq!((plain.sides, plain.fill, plain.connect), ([(0, 0, [0, 0, 0]); 4], None, false), "{format:?}");
            assert!(doc.set_body_paragraph_frame(BODY, frame).unwrap_or_else(|error| panic!("{format:?}: {error:?}")).changed);
            assert!(!doc.set_body_paragraph_frame(BODY, frame).unwrap().changed);
            assert_eq!(doc.set_body_paragraph_frame(BODY, crate::ParagraphFrame { pattern: (7, red), ..frame }), Err(EditDocumentError::InvalidRange));
            let reopened = EngineDocument::open(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_paragraph_frame(BODY), Ok(frame), "{format:?}");
            assert_eq!(reopened.body_paragraph_frame(neighbor).unwrap().sides, [(0, 0, [0, 0, 0]); 4]);
            // Sides of their own are painted as rules: a dashed red one down the left.
            let page = &reopened.layout(crate::PageRange(0..1)).unwrap().pages[0];
            assert!(page.rules.iter().any(|rule| rule.color == red && rule.dash == 1 && rule.from.0 == rule.to.0), "{format:?} {:?}", page.rules);
            assert!(page.rules.iter().any(|rule| rule.color == blue && rule.from.1 == rule.to.1), "{format:?} {:?}", page.rules);
            // 간격 왼쪽 moves the box out from the text by 1 mm (283 HWPUNIT, 3.8 px).
            let text_left = page.text.iter().map(|run| run.bounds.x).fold(f64::MAX, f64::min);
            let box_left = page.rules.iter().filter(|rule| rule.color == red).map(|rule| rule.from.0).fold(f64::MAX, f64::min);
            assert!((text_left - box_left - 3.77).abs() < 0.2, "{format:?}: text {text_left} box {box_left}");
            // 무늬 is kept with its colour.
            let mut patterned = reopened;
            let hatched = crate::ParagraphFrame { pattern: (5, red), ..frame };
            assert!(patterned.set_body_paragraph_frame(BODY, hatched).unwrap().changed);
            let again = EngineDocument::open(&patterned.encode(format).unwrap()).unwrap();
            assert_eq!(again.body_paragraph_frame(BODY), Ok(hatched), "{format:?}");
            let page = &again.layout(crate::PageRange(0..1)).unwrap().pages[0];
            assert_eq!(page.paragraph_patterns.iter().map(|(_, kind, ink)| (*kind, *ink)).collect::<Vec<_>>(), [(5, red)], "{format:?}");
            assert_eq!(page.paragraph_backgrounds.iter().map(|(_, fill)| *fill).collect::<Vec<_>>(), [[250, 240, 200]], "{format:?}");
            // Everything off again.
            let bare = crate::ParagraphFrame { sides: [(0, 0, [0, 0, 0]); 4], fill: None, pattern: (0, [0, 0, 0]), spacing: [0; 4], connect: false, ignore_margin: false };
            assert!(patterned.set_body_paragraph_frame(BODY, bare).unwrap().changed);
            assert_eq!(patterned.body_paragraph_frame(BODY), Ok(bare));
        }
    }

    #[test]
    fn paragraph_solid_fill_round_trips_without_mutating_shared_fills() {
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.core.insert_text_native(0, 0, 0, "대상 이웃").unwrap();
        seed.split_paragraph(crate::TextPosition { paragraph: BODY, byte: "대상 ".len() }).unwrap();
        let neighbor = BodyParagraph { paragraph: 1, ..BODY };
        let color = [248, 226, 139];
        for format in FORMATS {
            let mut doc = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            let id = supported_shape(&doc.core, BODY).unwrap().1.border_fill_id;
            assert_eq!(doc.body_paragraph_solid_background(BODY), Ok(None), "{format:?} id {id} {:?} {:?}",
                doc.core.document().doc_info.border_fills.get(usize::from(id.saturating_sub(1))),
                doc.core.get_agent_paragraph_decoration_native(0, 0));
            let fills = doc.core.document().doc_info.border_fills.clone();
            assert!(doc.set_body_paragraph_solid_background(BODY, color).unwrap_or_else(|e| panic!("{format:?}: {e:?}")).changed);
            assert!(!doc.set_body_paragraph_solid_background(BODY, color).unwrap().changed);
            assert_eq!(&doc.core.document().doc_info.border_fills[..fills.len()], &fills);
            let reopened = EngineDocument::open(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_paragraph_solid_background(BODY), Ok(Some(color)));
            assert_eq!(reopened.body_paragraph_solid_background(neighbor), Ok(None));
            assert_eq!(reopened.layout(crate::PageRange(0..1)).unwrap().pages[0].paragraph_backgrounds
                .iter().map(|&(_, color)| color).collect::<Vec<_>>(), [color]);
        }
        let document = seed.core.document_mut();
        let mut complex = BorderFill::default();
        complex.fill.fill_type = FillType::Gradient;
        document.doc_info.border_fills.push(complex);
        let shape = document.sections[0].paragraphs[0].para_shape_id;
        document.doc_info.para_shapes[usize::from(shape)].border_fill_id = document.doc_info.border_fills.len() as u16;
        let resources = document_resource_state(document);
        assert_eq!(seed.set_body_paragraph_solid_background(BODY, color), Err(EditDocumentError::UnsupportedContent));
        assert!(document_resource_state(seed.core.document()) == resources);
    }

    #[test]
    fn new_basic_bullet_round_trips_id_character_and_mapping() {
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.core.insert_text_native(0, 0, 0, "새 글머리표").unwrap();
        for format in FORMATS {
            let mut document = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            let before = document.paragraph_bullet_declarations();
            let character = document.new_basic_bullet_characters(BODY).unwrap()[0];
            let expected = document.core.document().doc_info.bullets.len() as u16 + 1;
            assert_eq!(document.create_basic_bullet(BODY, 'A'), Err(EditDocumentError::InvalidRange));
            assert_eq!(document.create_basic_bullet(BODY, character), Ok(expected));
            let bytes = document.encode(format).unwrap();
            let mut reopened = EngineDocument::open(&bytes).unwrap();
            let info = &reopened.core.document().doc_info;
            assert_eq!(info.bullets.len(), usize::from(expected));
            if format == crate::DocumentFormat::Hwp {
                assert_eq!(info.bullet_count, u32::from(expected));
            }
            assert_eq!(reopened.body_paragraph_bullet(BODY), Ok(Some(expected)));
            let mut declarations = before;
            declarations.push((expected, character));
            assert_eq!(reopened.paragraph_bullet_declarations(), declarations);
            reopened.set_body_paragraph_bullet(BODY, None).unwrap();
            let available = reopened.new_basic_bullet_characters(BODY)
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert!(!available.contains(&character));
            assert_eq!(reopened.create_basic_bullet(BODY, character), Err(EditDocumentError::InvalidRange));
        }
    }

    #[test]
    fn image_check_and_dangling_bullets_are_not_selectable() {
        use ::rhwp::model::style::Bullet;

        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "보호 확인").unwrap();
        let base = Bullet { bullet_char: '●', char_shape_id: 0, ..Bullet::default() };
        let bullets = &mut document.core.document_mut().doc_info.bullets;
        let first = bullets.len() as u16 + 1;
        bullets.extend([
            Bullet { image_bullet: 1, ..base.clone() },
            Bullet { check_bullet_char: '✓', ..base.clone() },
            Bullet { char_shape_id: u32::MAX - 1, ..base },
        ]);
        let before = document_resource_state(document.core.document());
        for id in first..first + 3 {
            assert!(!document.paragraph_bullet_declarations().iter().any(|entry| entry.0 == id));
            assert_eq!(document.set_body_paragraph_bullet(BODY, Some(id)), Err(EditDocumentError::UnsupportedContent));
        }
        assert_eq!(document.body_paragraph_bullet(BODY), Ok(None));
        assert!(document_resource_state(document.core.document()) == before);
    }

    #[test]
    fn basic_character_bullet_applies_clears_and_roundtrips() {
        let mut source = EngineDocument::create(NewDocument::default()).unwrap();
        source.core.insert_text_native(0, 0, 0, "한🙂글").unwrap();
        source.set_body_paragraph_alignment(BODY, ParagraphAlignment::Center).unwrap();
        let resources = &mut source.core.document_mut().doc_info;
        resources.bullets.push(::rhwp::model::style::Bullet {
            bullet_char: '●', char_shape_id: 0, ..Default::default()
        });
        resources.bullet_count = resources.bullets.len() as u32;
        let definition = resources.bullet_count as u16;
        resources.raw_stream_dirty = true;
        for format in FORMATS {
            let mut document = EngineDocument::open(&source.encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let style = document.body_paragraph_style(BODY).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            assert_eq!(document.body_paragraph_bullet(BODY), Ok(None));
            assert_eq!(document.set_body_paragraph_bullet(BODY, Some(u16::MAX)), Err(EditDocumentError::InvalidRange));
            assert!(document.encode(format).unwrap() == before);
            assert!(document.set_body_paragraph_bullet(BODY, Some(definition)).unwrap().changed);
            assert!(!document.set_body_paragraph_bullet(BODY, Some(definition)).unwrap().changed);
            let mut reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_paragraph_bullet(BODY), Ok(Some(definition)));
            assert_eq!(reopened.body_paragraph_style(BODY), Ok(style));
            assert_eq!(reopened.body_paragraph_alignment(BODY), Ok(ParagraphAlignment::Center));
            assert_eq!(reopened.paragraph_text(BODY), Ok("한🙂글"));
            assert_eq!(reopened.set_body_paragraph_numbering(BODY, None), Err(EditDocumentError::UnsupportedContent));
            assert!(reopened.set_body_paragraph_bullet(BODY, None).unwrap().changed);
            let cleared = EngineDocument::open(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(cleared.body_paragraph_bullet(BODY), Ok(None));
            document.restore_checkpoint(&checkpoint).unwrap();
            assert!(document.encode(format).unwrap() == before);
        }
    }

    #[test]
    fn numbering_rolls_back_when_the_native_edit_reuses_an_opaque_shape() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "번호 본문").unwrap();
        let (_, current) = supported_shape(&document.core, BODY).unwrap();
        let mut misleading = ParaShapeMods {
            head_type: Some(HeadType::Number), numbering_id: Some(1), para_level: Some(0),
            ..ParaShapeMods::default()
        }.apply_to(current);
        misleading.hwpx_plain_para_margin = !misleading.hwpx_plain_para_margin;
        let shapes = &mut document.core.document_mut().doc_info.para_shapes;
        if let Some(index) = shapes.iter().position(|shape| shape == &misleading) {
            shapes[index] = misleading;
        } else {
            shapes.push(misleading);
        }
        let before = FORMATS.map(|format| document.encode(format).unwrap());
        let resources = document_resource_state(document.core.document());
        let layout = document.layout(PageRange(0..1)).unwrap();
        let numbering = Some(ParagraphNumbering { definition_id: 1, level: 0 });
        assert_eq!(document.set_body_paragraph_numbering(BODY, numbering), Err(EditDocumentError::EditFailed));
        assert_eq!(document.body_paragraph_numbering(BODY), Ok(None));
        assert!(document_resource_state(document.core.document()) == resources);
        assert_eq!(document.layout(PageRange(0..1)).unwrap(), layout);
        assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
    }

    #[test]
    fn semantically_different_reused_shape_rolls_back_the_native_edit() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "비교할 본문").unwrap();
        let (_, current) = supported_shape(&document.core, BODY).unwrap();
        let mut misleading = ParaShapeMods {
            alignment: Some(Alignment::Center), ..ParaShapeMods::default()
        }.apply_to(current);
        misleading.hwpx_plain_para_margin = !misleading.hwpx_plain_para_margin;
        let shapes = &mut document.core.document_mut().doc_info.para_shapes;
        if let Some(index) = shapes.iter().position(|shape| shape == &misleading) {
            shapes[index] = misleading;
        } else {
            shapes.push(misleading);
        }
        let before = FORMATS.map(|format| document.encode(format).unwrap());
        let layout = document.layout(PageRange(0..1)).unwrap();
        let original = document.body_paragraph_alignment(BODY).unwrap();
        let section = section_model_digest(&document.core.document().sections[0]);
        let resources = document_resource_state(document.core.document());

        assert_eq!(document.set_body_paragraph_alignment(BODY, ParagraphAlignment::Center), Err(EditDocumentError::EditFailed));
        assert_eq!(document.body_paragraph_alignment(BODY), Ok(original));
        assert_eq!(section_model_digest(&document.core.document().sections[0]), section);
        assert!(document_resource_state(document.core.document()) == resources);
        assert_eq!(document.layout(PageRange(0..1)).unwrap(), layout);
        assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
    }

    #[test]
    fn an_opaque_body_stream_and_an_unmodeled_shape_refuse_changes() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let section = &mut document.core.document_mut().sections[0];
        section.raw_stream.as_mut().unwrap().extend_from_slice(&[0x44, 0x51, 0x5a]);
        section.seal_raw_provenance();
        let before = document.encode(DocumentFormat::Hwp).unwrap();
        let mut reopened = EngineDocument::open(&before).unwrap();
        let original = reopened.body_paragraph_alignment(BODY).unwrap();
        assert_eq!(reopened.set_body_paragraph_alignment(BODY, ParagraphAlignment::Right), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(reopened.body_paragraph_alignment(BODY), Ok(original));
        assert_eq!(reopened.encode(DocumentFormat::Hwp).unwrap(), before);

        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let (id, shape) = supported_shape(&document.core, BODY).unwrap();
        let mut raw = serialize_para_shape(shape);
        raw.push(0xff);
        document.core.document_mut().doc_info.para_shapes[usize::from(id)].raw_data = Some(raw);
        let before = FORMATS.map(|format| document.encode(format).unwrap());
        assert_eq!(document.set_body_paragraph_alignment(BODY, ParagraphAlignment::Right), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
    }

    #[test]
    fn a008_resending_the_current_next_style_is_no_change_on_locked_or_raw_styles() {
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        let front = seed.create_paragraph_style(0, "A008 앞").unwrap();
        let back = seed.create_paragraph_style(0, "A008 뒤").unwrap();
        assert_eq!(seed.set_next_paragraph_style(front, back), Ok(true));
        for format in FORMATS {
            let mut document = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            assert_eq!(document.next_paragraph_style(front), Ok(Some(back)));
            let styles = |document: &EngineDocument| record_digest(&document.core.document().doc_info.styles);

            // A locked source style: the current link is no change, another link is refused.
            document.core.document_mut().doc_info.styles[usize::from(front)].lock_form = true;
            let locked = styles(&document);
            assert_eq!(document.set_next_paragraph_style(front, back), Ok(false), "{format:?}");
            assert_eq!(document.set_next_paragraph_style(front, front), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(styles(&document), locked);

            // A stored destination record the serializer would not reproduce: the same.
            let resources = &mut document.core.document_mut().doc_info;
            resources.styles[usize::from(front)].lock_form = false;
            let mut raw = serialize_style(&resources.styles[usize::from(back)]);
            raw.extend_from_slice(&[0x34, 0x12]);
            resources.styles[usize::from(back)].raw_data = Some(raw);
            let raw_mismatch = styles(&document);
            assert_eq!(document.set_next_paragraph_style(front, back), Ok(false), "{format:?}");
            assert_eq!(document.set_next_paragraph_style(back, front), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(styles(&document), raw_mismatch);
            // The base style stays refused whatever its link.
            let base = document.next_paragraph_style(0).unwrap().unwrap_or(0);
            assert_eq!(document.set_next_paragraph_style(0, base), Err(EditDocumentError::UnsupportedContent));
        }
    }
}

#[cfg(test)]
mod breaking_tests {
    use crate::{BodyParagraph, DocumentEdit, DocumentFormat, EditDocumentError, NewDocument, ParagraphBreaking, ParagraphOptions, TextRange};

    #[test]
    fn paragraph_breaking_changes_and_survives_saving() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 },
            replacement: "가나다라 abcdef",
        }).unwrap();
        let original = document.body_paragraph_breaking(first).unwrap();
        let wanted = ParagraphBreaking {
            korean_by_word: !original.korean_by_word,
            english: 2,
            minimum_space: 60,
            grid: !original.grid,
        };
        assert_eq!(document.set_body_paragraph_breaking(first, ParagraphBreaking { minimum_space: 10, ..wanted }),
            Err(EditDocumentError::InvalidRange));
        assert!(document.set_body_paragraph_breaking(first, wanted).unwrap().changed);
        assert_eq!(document.body_paragraph_breaking(first).unwrap(), wanted);
        assert!(!document.set_body_paragraph_breaking(first, wanted).unwrap().changed);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_paragraph_breaking(first).unwrap(), wanted, "{format:?}");
        }
    }

    #[test]
    fn a_paragraph_turns_right_to_left_and_back_and_survives_saving() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 },
            replacement: "\u{05e9}\u{05dc}\u{05d5}\u{05dd} abc",
        }).unwrap();
        assert!(!document.body_paragraph_rtl(first).unwrap());
        assert!(!document.set_body_paragraph_rtl(first, false).unwrap().changed);
        assert!(document.set_body_paragraph_rtl(first, true).unwrap().changed);
        assert!(document.body_paragraph_rtl(first).unwrap());
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert!(reopened.body_paragraph_rtl(first).unwrap(), "{format:?}");
            assert!(reopened.set_body_paragraph_rtl(first, false).unwrap().changed, "{format:?}");
            let plain = crate::open_document(&reopened.encode(format).unwrap()).unwrap();
            assert!(!plain.body_paragraph_rtl(first).unwrap(), "{format:?}");
        }
    }

    #[test]
    fn paragraph_options_change_and_survive_saving() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 },
            replacement: "가나다라 abc 123",
        }).unwrap();
        let original = document.body_paragraph_options(first).unwrap();
        assert_eq!(original.kind, 0);
        let wanted = ParagraphOptions {
            widow_orphan: !original.widow_orphan,
            keep_with_next: !original.keep_with_next,
            keep_lines: !original.keep_lines,
            page_break_before: !original.page_break_before,
            vertical_align: 2,
            font_line_height: !original.font_line_height,
            single_line: !original.single_line,
            auto_space_korean_english: !original.auto_space_korean_english,
            auto_space_korean_number: !original.auto_space_korean_number,
            ..original
        };
        assert_eq!(document.set_body_paragraph_options(first, ParagraphOptions { vertical_align: 4, ..wanted }),
            Err(EditDocumentError::InvalidRange));
        assert_eq!(document.set_body_paragraph_options(first, ParagraphOptions { kind: 2, ..wanted }),
            Err(EditDocumentError::UnsupportedContent));
        assert!(document.set_body_paragraph_options(first, wanted).unwrap().changed);
        assert_eq!(document.body_paragraph_options(first).unwrap(), wanted);
        assert!(!document.set_body_paragraph_options(first, wanted).unwrap().changed);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_paragraph_options(first).unwrap(), wanted, "{format:?}");
        }
    }
}

#[cfg(test)]
mod percent_spacing_tests {
    use crate::{BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextRange};

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    /// (vertpos, vertsize, textheight, baseline, spacing) of every line of the first paragraph.
    fn segs(document: &crate::Document) -> Vec<(i32, i32, i32, i32, i32)> {
        document.inner.core.document().sections[0].paragraphs[0].line_segs.iter()
            .map(|seg| (seg.vertical_pos, seg.line_height, seg.text_height, seg.baseline_distance, seg.line_spacing))
            .collect()
    }

    fn typed(size: i32, percent: i32) -> (crate::Document, usize) {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let text = "가나다라마바사아자차카타파하 ABCDEFG abcdefg 0123456789 ".repeat(4);
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: &text }).unwrap();
        document.set_body_font_size(TextRange { paragraph: FIRST, bytes: 0..text.len() }, size).unwrap();
        document.set_body_percent_line_spacing(FIRST, percent).unwrap();
        (document, text.len())
    }

    /// Hangul 2024 (12-16, private COM instance, 여러 줄 문단을 HWPX 로 저장): a 10.5pt
    /// paragraph at 160% stores 1050/1050/893/628 on every line and the next line 1678 lower —
    /// the spacing is 4 × round(⌊1050/4⌋ × 0.6), not the nearest multiple of 4 to 630 (632).
    /// 200% stores 1048 and 250% 1572. Jueony's own lines are those, and saving as HWP keeps them.
    #[test]
    fn percent_spacing_lines_are_hangul_2024s() {
        for (size, percent, spacing) in [(1050, 160, 628), (1050, 200, 1048), (1050, 250, 1572), (1030, 160, 616), (1450, 160, 868), (900, 150, 452)] {
            let (document, _) = typed(size, percent);
            let lines = segs(&document);
            assert!(lines.len() >= 2, "{size} {percent}%: {lines:?}");
            let baseline = (f64::from(size) * 0.85).round() as i32;
            for (index, line) in lines.iter().enumerate() {
                assert_eq!((line.1, line.4), (size, spacing), "{size} {percent}% line {index}: {lines:?}");
                assert_eq!((line.2, line.3), (size, baseline), "{size} {percent}% line {index}: {lines:?}");
                assert_eq!(line.0, lines[0].0 + index as i32 * (size + spacing), "{size} {percent}% line {index}: {lines:?}");
            }
            // HWP keeps the lines as stored (a new HWPX document is read back without them).
            let reopened = crate::open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
            assert_eq!(segs(&reopened), lines, "{size} {percent}% HWP");
        }
    }

    /// A line holding a larger size spaces by its tallest text (Hangul 2024 12-16: 10.3pt with
    /// 14.5pt words at 160% → that line 1450/868, the others 1030/616).
    #[test]
    fn a_mixed_size_line_spaces_by_its_tallest_text() {
        let (mut document, _) = typed(1030, 160);
        document.set_body_font_size(TextRange { paragraph: FIRST, bytes: 0.."가나".len() }, 1450).unwrap();
        let lines = segs(&document);
        assert_eq!((lines[0].1, lines[0].4), (1450, 868), "{lines:?}");
        assert_eq!((lines[1].1, lines[1].4), (1030, 616), "{lines:?}");
        assert_eq!(lines[1].0 - lines[0].0, 1450 + 868, "{lines:?}");
    }
}
