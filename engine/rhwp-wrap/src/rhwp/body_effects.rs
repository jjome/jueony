//! 글자 모양's 확장 and 테두리/배경 settings for body text: 그림자, 밑줄 and 취소선 모양, 외곽선, 강조점, 커닝, 양각/음각 and a solid 테두리 and 배경.

use std::collections::HashMap;

use ::rhwp::model::{
    document::Document,
    raw_provenance::{bytes_digest, record_digest, section_model_digest},
    style::{BorderFill, BorderLine, BorderLineType, CharShape, CharShapeMods, Fill, FillType, SolidFill},
};

use super::body_fonts::effective_shape_ids;
use super::preservation::{
    copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild,
};
use super::{character_shapes_match, replacement_source, EngineDocument};
use crate::{AppliedEdit, BodyCharacterEffects, CharacterFormatQueryError, EditDocumentError, TextPosition, TextRange};

/// Whether every value lies in the range Hangul's 글자 모양 accepts.
fn effects_in_range(effects: &BodyCharacterEffects) -> bool {
    effects.outline <= 6 && effects.shadow <= 2 && effects.underline_shape <= 12 && effects.strike_shape <= 12
        && effects.emphasis <= 6 && !(effects.emboss && effects.engrave)
        && (-100..=100).contains(&effects.shadow_x) && (-100..=100).contains(&effects.shadow_y)
}

fn colour([red, green, blue]: [u8; 3]) -> u32 {
    u32::from(red) | (u32::from(green) << 8) | (u32::from(blue) << 16)
}

fn rgb(colour: u32) -> [u8; 3] {
    [colour as u8, (colour >> 8) as u8, (colour >> 16) as u8]
}

fn css([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

pub(super) fn read_effects(shape: &CharShape) -> BodyCharacterEffects {
    BodyCharacterEffects {
        outline: shape.outline_type,
        shadow: shape.shadow_type,
        shadow_x: shape.shadow_offset_x,
        shadow_y: shape.shadow_offset_y,
        shadow_color: rgb(shape.shadow_color),
        underline_top: shape.underline_type == ::rhwp::model::style::UnderlineType::Top,
        underline_shape: shape.underline_shape,
        underline_color: rgb(shape.underline_color),
        strike_shape: shape.strike_shape,
        strike_color: rgb(shape.strike_color),
        emphasis: shape.emphasis_dot,
        kerning: shape.kerning,
        emboss: shape.emboss,
        engrave: shape.engrave,
    }
}

/// The solid 테두리 colour and the 배경 colour a character shape's border fill gives.
fn read_decoration(fills: &[BorderFill], shape: &CharShape) -> (Option<[u8; 3]>, Option<[u8; 3]>) {
    let Some(border) = shape.border_fill_id.checked_sub(1).and_then(|index| fills.get(usize::from(index))) else {
        return (None, None);
    };
    let line = border.borders[0];
    let stroke = (line.line_type == BorderLineType::Solid).then(|| rgb(line.color));
    let fill = border.fill.solid
        .filter(|solid| border.fill.fill_type == FillType::Solid && solid.background_color <= 0x00ff_ffff)
        .map(|solid| rgb(solid.background_color));
    (stroke, fill)
}

/// The 테두리/배경 글자 모양 shows for a shape: lines it cannot list read as none.
fn read_frame(fills: &[BorderFill], shape: &CharShape) -> crate::CharacterFrame {
    let none = crate::CharacterFrame { sides: [(0, 0, [0, 0, 0]); 4], fill: None, pattern: (0, [0, 0, 0]) };
    let Some(border) = shape.border_fill_id.checked_sub(1).and_then(|index| fills.get(usize::from(index))) else {
        return none;
    };
    let solid = border.fill.solid.filter(|_| border.fill.fill_type == FillType::Solid);
    crate::CharacterFrame {
        sides: border.borders.map(|line| match super::paragraph_alignment::frame_line_code(line.line_type) {
            Some(kind) if kind != 0 => (kind, line.width.min(15), rgb(line.color)),
            _ => (0, 0, [0, 0, 0]),
        }),
        fill: solid.filter(|solid| solid.background_color <= 0x00ff_ffff).map(|solid| rgb(solid.background_color)),
        pattern: solid.filter(|solid| (1..=6).contains(&solid.pattern_type))
            .map_or((0, [0, 0, 0]), |solid| (solid.pattern_type as u8, rgb(solid.pattern_color))),
    }
}

/// Whether the engine would reuse `existing` for `wanted`, by its own comparison.
fn same_border_fill(existing: &BorderFill, wanted: &BorderFill) -> bool {
    existing.attr == wanted.attr && existing.center_line == wanted.center_line
        && existing.diagonal.diagonal_type == wanted.diagonal.diagonal_type
        && existing.diagonal.width == wanted.diagonal.width && existing.diagonal.color == wanted.diagonal.color
        && existing.borders.iter().zip(&wanted.borders).all(|(a, b)| {
            a.line_type == b.line_type && a.width == b.width && a.color == b.color
        })
        && existing.fill == wanted.fill
}

impl EngineDocument {
    pub(crate) fn body_character_effects_at(&self, position: TextPosition) -> Result<BodyCharacterEffects, CharacterFormatQueryError> {
        self.body_character_shape_at(position).map(read_effects)
    }

    /// The solid 테두리 colour and the 배경 colour of body text, as 글자 모양's 테두리/배경 shows them.
    pub(crate) fn body_character_decoration_at(
        &self, position: TextPosition,
    ) -> Result<(Option<[u8; 3]>, Option<[u8; 3]>), CharacterFormatQueryError> {
        let fills = &self.core.document().doc_info.border_fills;
        self.body_character_shape_at(position).map(|shape| read_decoration(fills, shape))
    }

    pub(crate) fn set_body_character_effects(
        &mut self, range: TextRange, effects: BodyCharacterEffects,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if !effects_in_range(&effects) {
            return Err(EditDocumentError::InvalidRange);
        }
        let mods = CharShapeMods {
            outline_type: Some(effects.outline),
            shadow_type: Some(effects.shadow),
            shadow_offset_x: Some(effects.shadow_x),
            shadow_offset_y: Some(effects.shadow_y),
            shadow_color: Some(colour(effects.shadow_color)),
            underline_shape: Some(effects.underline_shape),
            underline_color: Some(colour(effects.underline_color)),
            strike_shape: Some(effects.strike_shape),
            strike_color: Some(colour(effects.strike_color)),
            emphasis_dot: Some(effects.emphasis),
            kerning: Some(effects.kerning),
            emboss: Some(effects.emboss),
            engrave: Some(effects.engrave),
            ..CharShapeMods::default()
        };
        let properties = serde_json::json!({
            "outlineType": effects.outline,
            "shadowType": effects.shadow,
            "shadowOffsetX": effects.shadow_x,
            "shadowOffsetY": effects.shadow_y,
            "shadowColor": css(effects.shadow_color),
            "underlineShape": effects.underline_shape,
            "underlineColor": css(effects.underline_color),
            "strikeShape": effects.strike_shape,
            "strikeColor": css(effects.strike_color),
            "emphasisDot": effects.emphasis,
            "kerning": effects.kerning,
            "emboss": effects.emboss,
            "engrave": effects.engrave,
        }).to_string();
        self.apply_character_mods(range, mods, properties, None, &|_, shape| read_effects(shape) == effects)
    }

    /// Gives body text a solid 테두리 on all four sides and a 배경 colour; `None` removes each.
    pub(crate) fn set_body_character_decoration(
        &mut self, range: TextRange, border: Option<[u8; 3]>, fill: Option<[u8; 3]>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let line = match border {
            Some(rgb) => BorderLine { line_type: BorderLineType::Solid, width: 1, color: colour(rgb) },
            None => BorderLine { line_type: BorderLineType::None, width: 0, color: 0 },
        };
        let desired = BorderFill {
            borders: [line; 4],
            fill: match fill {
                Some(rgb) => Fill {
                    fill_type: FillType::Solid,
                    solid: Some(SolidFill { background_color: colour(rgb), pattern_color: 0, pattern_type: -1 }),
                    ..Fill::default()
                },
                None => Fill::default(),
            },
            ..BorderFill::default()
        };
        let mut request = serde_json::json!({});
        for side in ["borderLeft", "borderRight", "borderTop", "borderBottom"] {
            request[side] = serde_json::json!({
                "type": u8::from(border.is_some()), "width": line.width, "color": css(border.unwrap_or([0, 0, 0])),
            });
        }
        match fill {
            Some(rgb) => {
                request["fillType"] = "solid".into();
                request["fillColor"] = css(rgb).into();
                request["patternColor"] = "#000000".into();
                request["patternType"] = (-1).into();
            }
            None => request["fillType"] = "none".into(),
        }
        let document = self.core.document();
        let fills = &document.doc_info.border_fills;
        let existing = fills.iter().position(|entry| same_border_fill(entry, &desired));
        let id = u16::try_from(existing.unwrap_or(fills.len()) + 1).map_err(|_| EditDocumentError::UnsupportedContent)?;
        if existing.is_none() && (document.doc_info.para_shapes.iter().any(|shape| shape.border_fill_id == id)
            || document.doc_info.char_shapes.iter().any(|shape| shape.border_fill_id == id)
            || document.sections.iter().any(|section| {
                let section = &section.section_def;
                std::iter::once(&section.page_border_fill).chain(&section.extra_page_border_fills)
                    .any(|border| border.border_fill_id == id)
            }))
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mods = CharShapeMods { border_fill_id: Some(id), ..CharShapeMods::default() };
        let wanted = (border, fill);
        self.apply_character_mods(range, mods, request.to_string(), existing.is_none().then_some(desired),
            &|fills, shape| read_decoration(fills, shape) == wanted)
    }

    pub(crate) fn body_character_frame_at(&self, position: TextPosition) -> Result<crate::CharacterFrame, CharacterFormatQueryError> {
        let fills = &self.core.document().doc_info.border_fills;
        self.body_character_shape_at(position).map(|shape| read_frame(fills, shape))
    }

    pub(crate) fn set_body_character_frame(
        &mut self, range: TextRange, frame: crate::CharacterFrame,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if !frame.sides.iter().all(|(kind, width, _)| *kind <= 11 && *width <= 15) || frame.pattern.0 > 6 {
            return Err(EditDocumentError::InvalidRange);
        }
        let mut borders = [BorderLine { line_type: BorderLineType::None, width: 0, color: 0 }; 4];
        let mut request = serde_json::json!({});
        for (index, (side, (kind, width, ink))) in ["borderLeft", "borderRight", "borderTop", "borderBottom"].iter().zip(frame.sides).enumerate() {
            let line_type = super::paragraph_alignment::frame_line_kind(kind).ok_or(EditDocumentError::InvalidRange)?;
            if kind != 0 {
                borders[index] = BorderLine { line_type, width, color: colour(ink) };
            }
            request[*side] = serde_json::json!({
                "type": kind, "width": borders[index].width, "color": css(if kind == 0 { [0, 0, 0] } else { ink }),
            });
        }
        let (pattern, ink) = frame.pattern;
        let fill = if frame.fill.is_none() && pattern == 0 {
            request["fillType"] = "none".into();
            Fill::default()
        } else {
            // 무늬 on no 면 색 lies on white, as Hangul shows it.
            let background = frame.fill.unwrap_or([255, 255, 255]);
            let pattern_type = if pattern == 0 { -1 } else { i32::from(pattern) };
            request["fillType"] = "solid".into();
            request["fillColor"] = css(background).into();
            request["patternColor"] = css(ink).into();
            request["patternType"] = pattern_type.into();
            Fill {
                fill_type: FillType::Solid,
                solid: Some(SolidFill { background_color: colour(background), pattern_color: colour(ink), pattern_type }),
                ..Fill::default()
            }
        };
        let desired = BorderFill { borders, fill, ..BorderFill::default() };
        let document = self.core.document();
        let fills = &document.doc_info.border_fills;
        let existing = fills.iter().position(|entry| same_border_fill(entry, &desired));
        let id = u16::try_from(existing.unwrap_or(fills.len()) + 1).map_err(|_| EditDocumentError::UnsupportedContent)?;
        if existing.is_none() && (document.doc_info.para_shapes.iter().any(|shape| shape.border_fill_id == id)
            || document.doc_info.char_shapes.iter().any(|shape| shape.border_fill_id == id)
            || document.sections.iter().any(|section| {
                let section = &section.section_def;
                std::iter::once(&section.page_border_fill).chain(&section.extra_page_border_fills)
                    .any(|border| border.border_fill_id == id)
            }))
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mods = CharShapeMods { border_fill_id: Some(id), ..CharShapeMods::default() };
        let wanted = crate::CharacterFrame {
            pattern: if pattern == 0 { (0, [0, 0, 0]) } else { frame.pattern },
            fill: if frame.fill.is_none() && pattern != 0 { Some([255, 255, 255]) } else { frame.fill },
            sides: frame.sides.map(|side| if side.0 == 0 { (0, 0, [0, 0, 0]) } else { side }),
        };
        self.apply_character_mods(range, mods, request.to_string(), existing.is_none().then_some(desired),
            &|fills, shape| read_frame(fills, shape) == wanted)
    }

    /// Applies `mods` to the range through the engine's `properties` request and checks that
    /// nothing else moved; `appended` is the border fill the request adds, if any.
    fn apply_character_mods(
        &mut self, range: TextRange, mods: CharShapeMods, properties: String, appended: Option<BorderFill>,
        unchanged: &dyn Fn(&[BorderFill], &CharShape) -> bool,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let target = range.paragraph;
        let paragraph = super::formattable_paragraph(&self.core, target)?;
        let (before, selected) = replacement_source(&paragraph.text, &range.bytes, "")?;
        let document = self.core.document();
        let resources = &document.doc_info;
        let mut receipt = AppliedEdit { changed: false, affected_from: target, insertion_end: None };
        let start = before.chars().count();
        let end = start + selected.chars().count();
        if start == end
            || character_shapes_match(&self.core, paragraph, start..end, &|shape| Ok(unchanged(&resources.border_fills, shape)))?
        {
            return Ok(receipt);
        }

        let section = &document.sections[target.section];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mut planned = Document { doc_info: resources.clone(), ..Document::default() };
        let grows = appended.is_some();
        if let Some(fill) = appended {
            planned.doc_info.border_fills.push(fill);
        }
        // Resolve reuse with the same rules as the engine, including style-owned IDs.
        let mut mapped = HashMap::new();
        for id in effective_shape_ids(paragraph).skip(start).take(end - start) {
            if mapped.contains_key(&id) {
                continue;
            }
            let source = resources.char_shapes.get(id as usize).ok_or(EditDocumentError::UnsupportedContent)?;
            let replacement = planned.find_or_create_char_shape(id, &mods);
            let mut actual = planned.doc_info.char_shapes[replacement as usize].clone();
            actual.raw_data = None;
            if record_digest(&actual) != record_digest(&mods.apply_to(source)) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            mapped.insert(id, replacement);
        }
        if (grows || planned.doc_info.char_shapes.len() != resources.char_shapes.len()) && !doc_info_can_rebuild(document) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let expected_resources = document_resource_state_with_doc_info(document, &planned.doc_info);
        drop(planned);
        let other_sections = other_section_state(document, target.section);
        let raw = resources.raw_stream.as_deref().map(bytes_digest);
        let seal = resources.raw_provenance.clone();

        self.atomic_edit(|core| {
            core.apply_char_format_native(target.section, target.paragraph, start, end, &properties)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            let section = &document.sections[target.section];
            let actual = section.paragraphs.get(target.paragraph).ok_or(EditDocumentError::EditFailed)?;
            let expected_paragraph = &mut expected.paragraphs[target.paragraph];
            if !actual.char_shapes.is_sorted_by_key(|shape| shape.start_pos) {
                return Err(EditDocumentError::EditFailed);
            }
            for (offset, (old, new)) in effective_shape_ids(expected_paragraph).zip(effective_shape_ids(actual)).enumerate() {
                let wanted = if (start..end).contains(&offset) { mapped.get(&old).copied() } else { Some(old) };
                if Some(new) != wanted {
                    return Err(EditDocumentError::EditFailed);
                }
            }
            expected_paragraph.char_shapes.clone_from(&actual.char_shapes);
            expected_paragraph.line_segs.clone_from(&actual.line_segs);
            expected_paragraph.layout_only_fill_lines = actual.layout_only_fill_lines;
            expected_paragraph.hwpx_axis_shift = actual.hwpx_axis_shift;
            if section_model_digest(section) != section_model_digest(&expected)
                || other_section_state(document, target.section) != other_sections
                || document_resource_state(document) != expected_resources
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw
                || document.doc_info.raw_provenance != seal
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        })?;
        receipt.changed = true;
        Ok(receipt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, DocumentEdit, DocumentFormat, NewDocument};

    #[test]
    fn character_effects_change_only_the_range_and_survive_saving() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 },
            replacement: "가나다라",
        }).unwrap();
        let at = |byte| TextPosition { paragraph: first, byte };
        let original = document.body_character_effects_at(at(0)).unwrap();
        let wanted = BodyCharacterEffects {
            outline: 1, shadow: 2, shadow_x: 15, shadow_y: -20, shadow_color: [10, 20, 30],
            underline_top: false, underline_shape: 3, underline_color: [200, 0, 0], strike_shape: 2, strike_color: [0, 0, 200],
            emphasis: 1, kerning: true, emboss: true, engrave: false,
        };
        let range = TextRange { paragraph: first, bytes: 3..9 };
        // HWPX stores 취소선 모양 only on text that is struck through.
        document.set_body_strike(range.clone(), true).unwrap();
        assert_eq!(document.set_body_character_effects(range.clone(), BodyCharacterEffects { outline: 9, ..wanted }),
            Err(EditDocumentError::InvalidRange));
        assert!(document.set_body_character_effects(range.clone(), wanted).unwrap().changed);
        assert!(!document.set_body_character_effects(range, wanted).unwrap().changed);
        assert_eq!(document.body_character_effects_at(at(3)).unwrap(), wanted);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_character_effects_at(at(0)).unwrap(), original, "{format:?}");
            assert_eq!(reopened.body_character_effects_at(at(3)).unwrap(), wanted, "{format:?}");
            assert_eq!(reopened.body_character_effects_at(at(9)).unwrap(), original, "{format:?}");
        }
    }

    #[test]
    fn character_decoration_changes_only_the_range_and_survives_saving() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 },
            replacement: "가나다라",
        }).unwrap();
        let at = |byte| TextPosition { paragraph: first, byte };
        assert_eq!(document.body_character_decoration_at(at(3)).unwrap(), (None, None));
        let range = TextRange { paragraph: first, bytes: 3..9 };
        let wanted = (Some([200, 0, 0]), Some([255, 255, 0]));
        assert!(document.set_body_character_decoration(range.clone(), wanted.0, wanted.1).unwrap().changed);
        assert!(!document.set_body_character_decoration(range.clone(), wanted.0, wanted.1).unwrap().changed);
        assert_eq!(document.body_character_decoration_at(at(3)).unwrap(), wanted);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_character_decoration_at(at(0)).unwrap(), (None, None), "{format:?}");
            assert_eq!(reopened.body_character_decoration_at(at(3)).unwrap(), wanted, "{format:?}");
        }
        assert!(document.set_body_character_decoration(range.clone(), None, wanted.1).unwrap().changed);
        assert_eq!(document.body_character_decoration_at(at(3)).unwrap(), (None, wanted.1));
        assert!(document.set_body_character_decoration(range, None, None).unwrap().changed);
        assert_eq!(document.body_character_decoration_at(at(3)).unwrap(), (None, None));
    }

    #[test]
    fn character_frame_sides_kinds_and_pattern_survive_saving_and_reach_the_page() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 },
            replacement: "가나다라",
        }).unwrap();
        let at = |byte| TextPosition { paragraph: first, byte };
        let range = TextRange { paragraph: first, bytes: 3..9 };
        let red = [200, 0, 0];
        let frame = crate::CharacterFrame {
            sides: [(2, 3, red), (2, 3, red), (0, 0, [0, 0, 0]), (8, 1, [0, 0, 200])],
            fill: Some([255, 255, 0]),
            pattern: (6, [0, 128, 0]),
        };
        assert_eq!(document.set_body_character_frame(range.clone(), crate::CharacterFrame { pattern: (7, red), ..frame }),
            Err(EditDocumentError::InvalidRange));
        assert!(document.set_body_character_frame(range.clone(), frame).unwrap().changed);
        assert!(!document.set_body_character_frame(range.clone(), frame).unwrap().changed);
        assert_eq!(document.body_character_frame_at(at(3)).unwrap(), frame);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_character_frame_at(at(0)).unwrap().sides, [(0, 0, [0, 0, 0]); 4], "{format:?}");
            assert_eq!(reopened.body_character_frame_at(at(3)).unwrap(), frame, "{format:?}");
            // The background, its 격자 무늬 and the dashed red sides are painted.
            let page = &reopened.layout(crate::PageRange(0..1)).unwrap().pages[0];
            assert!(page.paragraph_backgrounds.iter().any(|(_, fill)| *fill == [255, 255, 0]), "{format:?}");
            assert_eq!(page.paragraph_patterns.iter().map(|(_, kind, ink)| (*kind, *ink)).collect::<Vec<_>>(), [(6, [0, 128, 0])], "{format:?}");
            assert!(page.rules.iter().any(|rule| rule.color == red && rule.dash == 1), "{format:?} {:?}", page.rules);
        }
        let bare = crate::CharacterFrame { sides: [(0, 0, [0, 0, 0]); 4], fill: None, pattern: (0, [0, 0, 0]) };
        assert!(document.set_body_character_frame(range, bare).unwrap().changed);
        assert_eq!(document.body_character_frame_at(at(3)).unwrap(), bare);
    }

}
