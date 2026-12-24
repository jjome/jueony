//! 차트 and 글맵시: new ones anywhere text goes, and the content and looks of any chosen one,
//! whatever program made it.
//!
//! A chart is an OLE object whose storage holds the OOXML chart part, as Hangul keeps it in HWP;
//! saved as HWPX it becomes `<hp:chart>` with its own `Chart/chartN.xml` and the OLE object as
//! its stand-in, as Hangul 2024 writes it. The engine unfolds it on saving and folds it on
//! opening (patch `-zzzzzzt`).
use ::rhwp::model::control::Control;
use ::rhwp::model::shape::{
    CommonObjAttr, DrawingObjAttr, HorzRelTo, ObjectNumberingType, OleDrawingAspect, OleObjectType, OleShape, RectangleShape,
    ShapeComponentAttr, ShapeObject, TextWrap, VertRelTo,
};
use ::rhwp::model::style::{Fill, FillType, GradientFill, ShapeBorderLine, SolidFill};
use ::rhwp::model::text_art::TextArt;
use ::rhwp::model::Point;
use ::rhwp::renderer::object_ink;
use ::rhwp::serializer::ole_container::{chart_storage, storage_chart};

use super::ink_metafile::{metafile, presentation};
use super::legacy_chart::legacy_chart_part;
use super::modify_data::{keep_stored_added, stored_before};
use super::page_objects::path_control;
use super::story_hidden_comment::{keep_records, locate};
use super::{control_codes, EngineDocument};
use crate::chart_spec::{ChartSpec, Paint, Rgb, Stroke};
use crate::{BodyParagraph, CommentParagraph, DrawnContent, EditDocumentError, InkCommand, ObjectPath, PageLength, TextArtLook};

const UNITS_PER_PIXEL: f64 = 75.0;
const OLE_ID: u32 = 0x246f_6c65;
const TEXT_ART_ID: u32 = 0x2474_6174;
/// 선 종류 codes of a shape for the places of [`crate::chart_spec::DASHES`].
const DASH_CODES: [u32; 5] = [1, 2, 3, 4, 6];

fn color_ref([r, g, b]: Rgb) -> u32 {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

fn rgb(color: u32) -> Rgb {
    [color as u8, (color >> 8) as u8, (color >> 16) as u8]
}

fn paint_of(fill: &Fill) -> Paint {
    match fill.fill_type {
        FillType::Gradient => match fill.gradient.as_ref().map(|gradient| (gradient, gradient.colors.first(), gradient.colors.last())) {
            Some((gradient, Some(&from), Some(&to))) if gradient.gradient_type == 1 => {
                Paint::Gradient(rgb(from), rgb(to), (90.0 - f64::from(gradient.angle)).rem_euclid(360.0))
            }
            _ => Paint::Auto,
        },
        FillType::Image => Paint::Auto,
        FillType::None | FillType::Solid => match fill.solid {
            Some(solid) if solid.pattern_type > 0 => Paint::Auto,
            Some(solid) if solid.background_color >> 24 == 0 => Paint::Solid(rgb(solid.background_color)),
            _ => Paint::None,
        },
    }
}

fn fill_of(paint: &Paint) -> Fill {
    match paint {
        Paint::Auto | Paint::None => Fill::default(),
        Paint::Solid(color) => Fill {
            fill_type: FillType::Solid,
            solid: Some(SolidFill { background_color: color_ref(*color), pattern_color: 0, pattern_type: -1 }),
            ..Fill::default()
        },
        Paint::Gradient(from, to, angle) => Fill {
            fill_type: FillType::Gradient,
            gradient: Some(GradientFill {
                gradient_type: 1, angle: (90.0 - angle).rem_euclid(360.0).round() as i16, center_x: 0, center_y: 0, blur: 255,
                step_center: 50, colors: vec![color_ref(*from), color_ref(*to)], positions: Vec::new(),
            }),
            ..Fill::default()
        },
    }
}

fn stroke_of(line: &ShapeBorderLine) -> Stroke {
    let kind = line.attr & 0x3F;
    if kind == 0 {
        return Stroke { paint: Paint::None, ..Stroke::default() };
    }
    Stroke {
        paint: Paint::Solid(rgb(line.color)),
        width: f64::from(line.width) / 100.0,
        dash: DASH_CODES.iter().position(|code| *code == kind).unwrap_or(0) as u8,
    }
}

fn line_of(stroke: &Stroke, old: &ShapeBorderLine) -> ShapeBorderLine {
    let other = old.attr & !0x3F;
    match &stroke.paint {
        Paint::Solid(color) | Paint::Gradient(color, ..) => ShapeBorderLine {
            color: color_ref(*color),
            width: (stroke.width * 100.0).round().clamp(1.0, 5_000.0) as i32,
            attr: other | DASH_CODES.get(usize::from(stroke.dash)).copied().unwrap_or(1),
            outline_style: old.outline_style,
        },
        _ => ShapeBorderLine { color: 0, width: 0, attr: other, outline_style: old.outline_style },
    }
}

fn style_name(bold: bool, italic: bool) -> &'static str {
    match (bold, italic) {
        (false, false) => "보통",
        (true, false) => "진하게",
        (false, true) => "기울임",
        (true, true) => "진하게 기울임",
    }
}

fn style_has(style: &str, words: &[&str]) -> bool {
    words.iter().any(|word| style.contains(word))
}

fn look_of(art: &TextArt, drawing: &DrawingObjAttr) -> TextArtLook {
    TextArtLook {
        text: art.text.replace("\r\n", "\n").replace('\r', "\n"),
        font: art.font_name.clone(),
        bold: style_has(&art.font_style, &["굵", "진하", "Bold", "bold"]),
        italic: style_has(&art.font_style, &["기울", "Italic", "italic"]),
        shape: art.shape,
        align: art.align,
        line_spacing: art.line_spacing,
        char_spacing: art.char_spacing,
        fill: paint_of(&drawing.fill),
        line: stroke_of(&drawing.border_line),
        shadow: art.shadow_type.min(2) as u8,
        shadow_color: rgb(art.shadow_color),
        shadow_offset: (art.shadow_offset_x, art.shadow_offset_y),
    }
}

/// Writes what `after` changes of `before` into the object.
fn apply_look(art: &mut TextArt, drawing: &mut DrawingObjAttr, before: &TextArtLook, after: &TextArtLook) {
    if before.text != after.text {
        art.text = after.text.replace('\n', "\r\n");
    }
    if before.font != after.font {
        art.font_name.clone_from(&after.font);
        art.font_type = 1;
    }
    if (before.bold, before.italic) != (after.bold, after.italic) {
        art.font_style = style_name(after.bold, after.italic).to_owned();
    }
    art.shape = after.shape;
    art.align = after.align;
    art.line_spacing = after.line_spacing;
    art.char_spacing = after.char_spacing;
    if before.fill != after.fill {
        drawing.fill = fill_of(&after.fill);
    }
    if before.line != after.line {
        drawing.border_line = line_of(&after.line, &drawing.border_line);
    }
    if before.shadow != after.shadow {
        art.shadow_type = u32::from(after.shadow);
    }
    if before.shadow_color != after.shadow_color {
        art.shadow_color = color_ref(after.shadow_color);
    }
    (art.shadow_offset_x, art.shadow_offset_y) = after.shadow_offset;
}

fn new_text_art(look: &TextArtLook) -> (TextArt, DrawingObjAttr) {
    let mut art = TextArt {
        text: look.text.replace('\n', "\r\n"),
        font_name: look.font.clone(),
        font_style: style_name(look.bold, look.italic).to_owned(),
        font_type: 1,
        shadow_type: u32::from(look.shadow),
        shadow_color: color_ref(look.shadow_color),
        ..TextArt::default()
    };
    let mut drawing = DrawingObjAttr {
        fill: fill_of(&look.fill),
        // Hangul 2024's new 글맵시: round caps, small unfilled ends and an inner outline (12-24).
        border_line: line_of(&look.line, &ShapeBorderLine { color: 0, width: 0, attr: 0, outline_style: 2 }),
        shadow_color: 0x00B2_B2B2,
        ..DrawingObjAttr::default()
    };
    apply_look(&mut art, &mut drawing, look, look);
    (art, drawing)
}

impl TextArtLook {
    fn valid(&self) -> bool {
        !self.text.trim().is_empty() && self.text.chars().count() <= 500 && !self.font.is_empty()
            && self.text.chars().all(|ch| ch == '\n' || !ch.is_control())
            && (self.shape as usize) < ::rhwp::model::text_art::SHAPE_NAMES.len() && self.align <= 4
            && (0..=1000).contains(&self.line_spacing) && (0..=1000).contains(&self.char_spacing)
            && self.shadow <= 2 && self.shadow_offset.0.abs() <= 100 && self.shadow_offset.1.abs() <= 100
    }
}

impl DrawnContent {
    fn valid(&self) -> bool {
        match self {
            Self::Chart { spec, .. } => spec.valid(),
            Self::TextArt(look) => look.valid(),
        }
    }

    /// What it paints in a box of `width`×`height` pixels.
    pub fn ink(&self, width: f64, height: f64) -> Option<Vec<InkCommand>> {
        crate::chart_draw::install();
        match self {
            Self::Chart { spec, source } => {
                let part = spec.write((!source.is_empty()).then_some(source.as_slice()))?;
                object_ink::chart_ink(&part, width, height).map(|ink| crate::ink::commands(&ink))
            }
            Self::TextArt(look) => {
                let (art, drawing) = new_text_art(look);
                // Room for the shadow and the line.
                let reach = |offset: i32| 1.0 + f64::from(offset.abs().min(100)) / 100.0 * f64::from(u8::from(look.shadow > 0));
                let (w, h) = ((width - 8.0) / reach(look.shadow_offset.0), (height - 8.0) / reach(look.shadow_offset.1));
                let start = |offset: i32, side: f64, whole: f64| {
                    if look.shadow > 0 && offset < 0 { whole - 4.0 - side } else { 4.0 }
                };
                let place = (start(look.shadow_offset.0, w, width), start(look.shadow_offset.1, h, height), w.max(1.0), h.max(1.0));
                object_ink::text_art_ink(&art, &drawing, place, (width, height)).map(|ink| crate::ink::commands(&ink))
            }
        }
    }
}

/// The common part of a new object as Hangul 2024 places a chart or 글맵시: 어울림, at the top
/// left of its paragraph's column.
fn placed(width: PageLength, height: PageLength, id: u32, description: &str) -> CommonObjAttr {
    CommonObjAttr {
        ctrl_id: id,
        width: width.0,
        height: height.0,
        vert_rel_to: VertRelTo::Para,
        horz_rel_to: HorzRelTo::Column,
        text_wrap: TextWrap::Square,
        flow_with_text: true,
        numbering_type: ObjectNumberingType::Picture,
        hwp5_gen_shape_attr_bit26: true,
        description: description.to_owned(),
        ..CommonObjAttr::default()
    }
}

fn component(width: PageLength, height: PageLength, id: u32) -> ShapeComponentAttr {
    ShapeComponentAttr {
        ctrl_id: id,
        is_two_ctrl_id: true,
        original_width: width.0,
        original_height: height.0,
        current_width: width.0,
        current_height: height.0,
        local_file_version: 1,
        flip: 0x0008_0000,
        rotate_image: true,
        rotation_center: Point { x: (width.0 / 2) as i32, y: (height.0 / 2) as i32 },
        ..ShapeComponentAttr::default()
    }
}

/// The picture stream of the chart part `xml` at the object's size.
fn chart_picture(xml: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let (w, h) = (f64::from(width) / UNITS_PER_PIXEL, f64::from(height) / UNITS_PER_PIXEL);
    let ink = crate::ink::commands(&object_ink::chart_ink(xml, w, h)?);
    Some(presentation(&metafile(&ink, w, h), w, h))
}

fn steps_of(path: &ObjectPath) -> Vec<(usize, usize, usize)> {
    path.steps.iter().map(|step| (step.control, step.cell, step.paragraph)).collect()
}

impl EngineDocument {
    fn drawn_content_editable(&self) -> Result<(), EditDocumentError> {
        let header = &self.core.document().header;
        if header.encrypted || header.distribution { Err(EditDocumentError::UnsupportedContent) } else { Ok(()) }
    }

    /// A new chart or 글맵시 of `width`×`height` at `byte` of `place`; its control index.
    pub(crate) fn insert_drawn_content(
        &mut self, place: &CommentParagraph, byte: usize, content: &DrawnContent, width: PageLength, height: PageLength,
    ) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        self.drawn_content_editable()?;
        if !content.valid() {
            return Err(UnsupportedContent);
        }
        let side = |length: PageLength| (283..=200_000).contains(&length.0);
        if !side(width) || !side(height) {
            return Err(InvalidRange);
        }
        let (located, paragraph) = locate(&self.core, place)?;
        let offset = paragraph.text.get(..byte).ok_or(InvalidRange)?.chars().count();
        let (text, count) = (paragraph.text.clone(), paragraph.controls.len());
        let body = BodyParagraph { section: located.section, paragraph: located.parent };
        let links = control_codes::field_ids(&self.core, body);
        let kept = stored_before(&self.core, located.section)?;
        let storage = match content {
            DrawnContent::Chart { spec, source } => {
                let part = spec.write((!source.is_empty()).then_some(source.as_slice())).ok_or(UnsupportedContent)?;
                Some(chart_storage(None, &part, chart_picture(&part, width.0, height.0).as_deref()).ok_or(EditFailed)?)
            }
            DrawnContent::TextArt(_) => None,
        };
        self.atomic_edit(|core| {
            let shape = match content {
                DrawnContent::Chart { .. } => {
                    let mut ole = OleShape {
                        common: placed(width, height, OLE_ID, "차트입니다."),
                        drawing: DrawingObjAttr { shape_attr: component(width, height, OLE_ID), ..DrawingObjAttr::default() },
                        extent_x: width.0 as i32,
                        extent_y: height.0 as i32,
                        drawing_aspect: OleDrawingAspect::Content,
                        object_type: OleObjectType::Embedded,
                        bin_data_id: core.add_ole_data(storage.as_deref().ok_or(EditFailed)?),
                        ..OleShape::default()
                    };
                    super::ole_edit::refresh_ole_record(&mut ole);
                    ShapeObject::Ole(Box::new(ole))
                }
                DrawnContent::TextArt(look) => {
                    let (art, mut drawing) = new_text_art(look);
                    drawing.shape_attr = component(width, height, TEXT_ART_ID);
                    let (right, bottom) = (width.0 as i32, height.0 as i32);
                    let drawn = RectangleShape {
                        // Hangul leaves 56 HWPUNIT outside a new 글맵시 on the left and right.
                        common: CommonObjAttr {
                            margin: ::rhwp::model::Padding { left: 56, right: 56, top: 0, bottom: 0 },
                            ..placed(width, height, TEXT_ART_ID, "글맵시입니다.")
                        },
                        drawing,
                        round_rate: 0,
                        x_coords: [0, right, right, 0],
                        y_coords: [0, 0, bottom, bottom],
                        text_art: Some(Box::new(art)),
                    };
                    ShapeObject::Rectangle(TextArt::settled(&drawn).unwrap_or(drawn))
                }
            };
            let control = core.insert_shape_by_path_native(located.section, located.parent, &located.steps, offset, shape)
                .map_err(|_| EditFailed)?;
            if located.steps.is_empty() {
                control_codes::repoint_field_ranges(core, body, &links)?;
                if let Some(before) = &kept {
                    keep_stored_added(core, located.section, before, (located.parent, control));
                }
                // The paragraphs below that stand beside it give way too.
                core.relayout_changed_objects_native(&[(located.section, located.parent, control, true)], true, false).map_err(|_| EditFailed)?;
            } else {
                keep_records(core, located.section, kept.as_ref());
            }
            let (_, paragraph) = locate(core, place).map_err(|_| EditFailed)?;
            let placed = paragraph.text == text && paragraph.controls.len() == count + 1
                && matches!(paragraph.controls.get(control), Some(Control::Shape(_)));
            placed.then_some(control).ok_or(EditFailed)
        })
    }

    /// The chart or 글맵시 at `path`, as its dialog shows it.
    pub(crate) fn drawn_content(&self, path: &ObjectPath) -> Option<DrawnContent> {
        let Control::Shape(shape) = path_control(&self.core, path)? else { return None };
        match shape.as_ref() {
            ShapeObject::Ole(ole) => {
                let stored = self.core.ole_data(ole)?;
                let source = storage_chart(&stored).or_else(|| legacy_chart_part(&stored))?;
                Some(DrawnContent::Chart { spec: Box::new(ChartSpec::read(&source)?), source })
            }
            ShapeObject::Rectangle(rectangle) => {
                Some(DrawnContent::TextArt(Box::new(look_of(rectangle.text_art.as_deref()?, &rectangle.drawing))))
            }
            _ => None,
        }
    }

    /// The chart or 글맵시 at `path` becomes `content`; only what differs is written. False when
    /// nothing does.
    pub(crate) fn set_drawn_content(&mut self, path: &ObjectPath, content: &DrawnContent) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, ParagraphNotFound, UnsupportedContent};
        self.drawn_content_editable()?;
        if !content.valid() {
            return Err(UnsupportedContent);
        }
        let Some(Control::Shape(shape)) = path_control(&self.core, path) else { return Err(ParagraphNotFound) };
        if shape.common().locked {
            return Err(UnsupportedContent);
        }
        let steps = steps_of(path);
        let kept = stored_before(&self.core, path.section)?;
        match (shape.as_ref(), content) {
            (ShapeObject::Ole(ole), DrawnContent::Chart { spec, .. }) => {
                let stored = self.core.ole_data(ole).ok_or(UnsupportedContent)?;
                let today = storage_chart(&stored);
                // An old chart keeps nothing of its own data: the new one stands in its place.
                let base = today.is_some().then_some(stored.as_slice());
                let part = today.or_else(|| legacy_chart_part(&stored)).ok_or(UnsupportedContent)?;
                let made = spec.write(Some(&part)).ok_or(UnsupportedContent)?;
                if made == part {
                    return Ok(false);
                }
                // A chart coloured by its document's own palette shows it only in the stored picture.
                let own_palette = String::from_utf8_lossy(&made).contains("colorIndex=\"-1\"");
                let picture = if own_palette { None } else { chart_picture(&made, ole.common.width, ole.common.height) };
                let storage = chart_storage(base, &made, picture.as_deref()).ok_or(EditFailed)?;
                let id = ole.bin_data_id;
                self.atomic_edit(|core| {
                    if core.ole_data_users(id) > 1 {
                        // A copy of the chart shares the storage: this one takes its own.
                        let own = core.add_ole_data(&storage);
                        core.change_shape_by_path_native(path.section, path.paragraph, &steps, path.control, |shape| {
                            if let ShapeObject::Ole(ole) = shape {
                                ole.bin_data_id = own;
                                super::ole_edit::refresh_ole_record(ole);
                            }
                        }).map_err(|_| EditFailed)?;
                        keep_records(core, path.section, kept.as_ref());
                    } else if !core.replace_ole_data(id, &storage) {
                        return Err(EditFailed);
                    }
                    Ok(true)
                })
            }
            (ShapeObject::Rectangle(rectangle), DrawnContent::TextArt(look)) => {
                let art = rectangle.text_art.as_deref().ok_or(UnsupportedContent)?;
                let before = look_of(art, &rectangle.drawing);
                if before == **look {
                    return Ok(false);
                }
                self.atomic_edit(|core| {
                    core.change_shape_by_path_native(path.section, path.paragraph, &steps, path.control, |shape| {
                        if let ShapeObject::Rectangle(rectangle) = shape {
                            if let Some(art) = rectangle.text_art.as_deref_mut() {
                                apply_look(art, &mut rectangle.drawing, &before, look);
                            }
                        }
                    }).map_err(|_| EditFailed)?;
                    keep_records(core, path.section, kept.as_ref());
                    Ok(true)
                })
            }
            _ => Err(UnsupportedContent),
        }
    }
}

impl EngineDocument {
    /// The text of a rectangle of cells by row and column; a merged cell says it in its first.
    pub(crate) fn cells_text(&self, at: &crate::CellsAt) -> Result<Vec<Vec<String>>, EditDocumentError> {
        use super::cell_properties::{cells_in, extent, find_table};
        let (_, table) = find_table(self.core.document(), at).ok_or(EditDocumentError::InvalidRange)?;
        let cells = cells_in(table, at);
        let (top, left, bottom, right) = extent(table, &cells).ok_or(EditDocumentError::InvalidRange)?;
        let mut rows = vec![vec![String::new(); usize::from(right - left)]; usize::from(bottom - top)];
        for index in cells {
            let cell = &table.cells[index];
            let text: Vec<&str> = cell.paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect();
            rows[usize::from(cell.row - top)][usize::from(cell.col - left)] = text.join(" ").trim().to_owned();
        }
        Ok(rows)
    }
}
