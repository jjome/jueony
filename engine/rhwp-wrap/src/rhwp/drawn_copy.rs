//! A copy of a document whose drawing objects, 글맵시, charts, OLE objects, groups and 양식 개체 are
//! pictures of themselves, for files of other programs, which have nothing like them.
//!
//! Each object is drawn alone, as 그림 파일로 저장 draws it, and its picture takes its place in the
//! text, with its size and position. A 글상자 stays what it is: its text is worth more as text.
use ::rhwp::model::{
    control::Control,
    document::Document as EngineModel,
    image::Picture,
    paragraph::Paragraph,
    shape::{Caption, HorzAlign, ShapeObject, VertAlign},
};
use ::rhwp::DocumentCore;

use super::picture_tools::{add_asset, lone_object_svg, object_common_mut, only_object, show_whole, PictureSource, PLACEHOLDER_PNG};
use super::{document_copies, svg_raster, EngineDocument};

/// What is drawn around an object on each side so half of a thick line is kept: two pixels.
const EDGE: u32 = 150;
/// HWPUNIT in one pixel at 96 dots an inch.
const UNITS_PER_PIXEL: f64 = 75.0;

/// The document in `bytes` as HWPX with its objects as pictures, and how many there were; none
/// when it has none or cannot be read.
pub fn objects_as_pictures(bytes: &[u8]) -> Option<(Vec<u8>, usize)> {
    let core = DocumentCore::from_bytes(bytes).ok()?;
    if core.document().header.encrypted || core.document().header.distribution {
        return None;
    }
    let mut model = core.document().clone();
    drop(core);
    let mut press = Press::new(&model)?;
    let mut sections = std::mem::take(&mut model.sections);
    for section in &mut sections {
        press.paragraphs(&mut model, &mut section.paragraphs);
    }
    model.sections = sections;
    if press.changed == 0 {
        return None;
    }
    document_copies::prepare(&mut model);
    Some((::rhwp::serializer::serialize_hwpx(&model).ok()?, press.changed))
}

/// Draws the objects of one document.
struct Press {
    /// A blank page that knows the document's fonts, borders and pictures.
    carrier: EngineDocument,
    base: EngineModel,
    /// Where on that page an object is put.
    slot: (usize, usize),
    /// A picture as the engine makes one, for what an object does not say.
    template: Picture,
    changed: usize,
}

impl Press {
    fn new(source: &EngineModel) -> Option<Self> {
        let mut carrier = EngineDocument::create(crate::NewDocument::default()).ok()?;
        carrier.core.insert_picture_native(0, 0, 0, &[], PLACEHOLDER_PNG, 7200, 7200, 1, 1, "png", "", None, None).ok()?;
        let mut base = carrier.core.document().clone();
        let slot = only_object(&base)?;
        let Control::Picture(template) = &base.sections.first()?.paragraphs.get(slot.0)?.controls[slot.1] else { return None };
        let template = (**template).clone();
        base.doc_info = source.doc_info.clone();
        base.bin_data_content = source.bin_data_content.clone();
        // The numbers of the blank page's borders mean others in the document.
        base.sections[0].section_def.page_border_fill.border_fill_id = 0;
        base.sections[0].section_def.extra_page_border_fills.clear();
        for control in base.sections[0].paragraphs.iter_mut().flat_map(|paragraph| &mut paragraph.controls) {
            if let Control::SectionDef(definition) = control {
                definition.page_border_fill.border_fill_id = 0;
                definition.extra_page_border_fills.clear();
            }
        }
        Some(Self { carrier, base, slot, template, changed: 0 })
    }

    fn paragraphs(&mut self, model: &mut EngineModel, paragraphs: &mut [Paragraph]) {
        for control in paragraphs.iter_mut().flat_map(|paragraph| &mut paragraph.controls) {
            self.control(model, control);
        }
    }

    fn caption(&mut self, model: &mut EngineModel, caption: &mut Option<Caption>) {
        if let Some(caption) = caption {
            self.paragraphs(model, &mut caption.paragraphs);
        }
    }

    fn control(&mut self, model: &mut EngineModel, control: &mut Control) {
        let drawn = match control {
            Control::Form(_) => true,
            Control::Shape(shape) => !keeps_its_text(shape),
            _ => false,
        };
        if drawn {
            if let Some(picture) = self.picture(model, control) {
                *control = Control::Picture(Box::new(picture));
                self.changed += 1;
            }
            return;
        }
        match control {
            Control::Shape(shape) => {
                if let Some(drawing) = shape.drawing_mut() {
                    if let Some(text) = drawing.text_box.as_mut() {
                        self.paragraphs(model, &mut text.paragraphs);
                    }
                    self.caption(model, &mut drawing.caption);
                }
            }
            Control::Picture(picture) => {
                // A video is shown by its first picture.
                if picture.video.take().is_some() {
                    self.changed += 1;
                }
                self.caption(model, &mut picture.caption);
            }
            Control::Table(table) => {
                for cell in &mut table.cells {
                    self.paragraphs(model, &mut cell.paragraphs);
                }
                self.caption(model, &mut table.caption);
            }
            Control::Header(story) => self.paragraphs(model, &mut story.paragraphs),
            Control::Footer(story) => self.paragraphs(model, &mut story.paragraphs),
            Control::Footnote(note) => self.paragraphs(model, &mut note.paragraphs),
            Control::Endnote(note) => self.paragraphs(model, &mut note.paragraphs),
            _ => {}
        }
    }

    /// `control` drawn, as a picture at its place. Its caption goes on under the picture.
    fn picture(&mut self, model: &mut EngineModel, control: &Control) -> Option<Picture> {
        let mut alone = control.clone();
        let (caption, text) = match &mut alone {
            Control::Shape(shape) => {
                let mut text = String::new();
                shape_text(shape, &mut text);
                (take_caption(shape), text)
            }
            Control::Form(form) => {
                // Some files give a form's size only beside its place.
                form.common.width = form.common.width.max(form.width);
                form.common.height = form.common.height.max(form.height);
                (None, if form.caption.is_empty() { form.text.clone() } else { form.caption.clone() })
            }
            _ => return None,
        };
        let common = object_common_mut(&mut alone)?.clone();
        let mut staged = self.base.clone();
        staged.sections[0].paragraphs[self.slot.0].controls[self.slot.1] = alone;
        let svg = lone_object_svg(&mut self.carrier.core, staged, self.slot).ok()?;
        let (width, height) = (common.width.max(1).checked_add(EDGE * 2)?, common.height.max(1).checked_add(EDGE * 2)?);
        let (across, down) = (f64::from(width) / UNITS_PER_PIXEL, f64::from(height) / UNITS_PER_PIXEL);
        // 288 dots an inch: three times the screen's, as a printed picture needs.
        let finer = (4000.0 / across.max(down)).clamp(0.1, 3.0);
        let side = |length: f64| ((length * finer).round() as u32).max(1);
        let pixels = (side(across), side(down));
        let png = svg_raster::svg_to_png(without_paper(&svg).as_bytes(), pixels.0, pixels.1)?;
        let asset = add_asset(model, &PictureSource { bytes: png, extension: "png".to_owned(), pixels, link: None }).ok()?;

        let mut picture = self.template.clone();
        let kind = picture.common.ctrl_id;
        picture.common = common;
        picture.common.ctrl_id = kind;
        (picture.common.width, picture.common.height) = (width, height);
        if !picture.common.treat_as_char {
            // The room drawn around the object lies outside its place.
            if picture.common.horz_align != HorzAlign::Center {
                picture.common.horizontal_offset = picture.common.horizontal_offset.wrapping_sub(EDGE);
            }
            if picture.common.vert_align != VertAlign::Center {
                picture.common.vertical_offset = picture.common.vertical_offset.wrapping_sub(EDGE);
            }
        }
        let text = text.trim();
        if !text.is_empty() {
            picture.common.description = text.to_owned();
        }
        (picture.shape_attr.original_width, picture.shape_attr.original_height) = (width, height);
        (picture.shape_attr.current_width, picture.shape_attr.current_height) = (width, height);
        // Without corners of its own the picture fills its size.
        (picture.border_x, picture.border_y) = ([0; 4], [0; 4]);
        picture.image_attr.bin_data_id = asset;
        show_whole(&mut picture, pixels);
        picture.caption = caption;
        Some(picture)
    }
}

/// `svg` without the white sheet under the object, so what lies behind the object stays in sight.
fn without_paper(svg: &str) -> String {
    let mut from = 0;
    while let Some(start) = svg[from..].find("<rect x=\"0\" y=\"0\" ").map(|at| from + at) {
        let Some(end) = svg[start..].find("/>").map(|at| start + at + 2) else { break };
        if svg[start..end].to_ascii_lowercase().ends_with("fill=\"#ffffff\"/>") {
            return format!("{}{}", &svg[..start], &svg[end..]);
        }
        from = end;
    }
    svg.to_owned()
}

/// Whether `shape` is a 글상자 with something in it, or a picture by itself.
fn keeps_its_text(shape: &ShapeObject) -> bool {
    match shape {
        ShapeObject::Picture(_) => true,
        ShapeObject::Rectangle(rectangle) => rectangle.text_art.is_none() && rectangle.drawing.text_box.as_ref().is_some_and(|text| {
            text.paragraphs.iter().any(|paragraph| !paragraph.text.trim().is_empty() || !paragraph.controls.is_empty())
        }),
        _ => false,
    }
}

/// What can be read in `shape`, for those who cannot see its picture.
fn shape_text(shape: &ShapeObject, text: &mut String) {
    match shape {
        ShapeObject::Group(group) => group.children.iter().for_each(|child| shape_text(child, text)),
        ShapeObject::Rectangle(rectangle) => {
            if let Some(art) = &rectangle.text_art {
                push_line(text, &art.text);
            }
        }
        _ => {}
    }
    if let Some(inside) = shape.drawing().and_then(|drawing| drawing.text_box.as_ref()) {
        for paragraph in &inside.paragraphs {
            push_line(text, &paragraph.text);
        }
    }
}

fn push_line(text: &mut String, line: &str) {
    if !line.trim().is_empty() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(line.trim());
    }
}

fn take_caption(shape: &mut ShapeObject) -> Option<Caption> {
    let own = match shape {
        ShapeObject::Group(group) => group.caption.take(),
        ShapeObject::Picture(picture) => picture.caption.take(),
        ShapeObject::Chart(chart) => chart.caption.take(),
        ShapeObject::Ole(ole) => ole.caption.take(),
        _ => None,
    };
    let drawn = shape.drawing_mut().and_then(|drawing| drawing.caption.take());
    own.or(drawn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, NewDocument, PageLength, TextPosition};

    #[test]
    fn the_sheet_under_an_object_is_left_out() {
        let sheet = r##"<rect x="0" y="0" width="793.7" height="1122.5" fill="#FFFFFF"/>"##;
        let object = r##"<rect x="10" y="10" width="20" height="20" fill="#ffffff"/>"##;
        let clip = r#"<clipPath id="a"><rect x="0" y="0" width="5" height="5"/></clipPath>"#;
        assert_eq!(without_paper(&format!("{clip}{sheet}{object}")), format!("{clip}{object}"));
        assert_eq!(without_paper(object), object);
    }

    #[test]
    fn objects_become_pictures_and_a_text_box_keeps_its_text() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        assert!(objects_as_pictures(&document.conversion_hwpx().unwrap()).is_none(), "nothing to draw");
        let (size, offset) = ((PageLength(8000), PageLength(4000)), (PageLength(10_000), PageLength(12_000)));
        document.insert_shape(at, 2, size, offset, "").unwrap();
        document.insert_shape(at, 0, size, offset, "글상자의 글").unwrap();
        let (copy, count) = objects_as_pictures(&document.conversion_hwpx().unwrap()).unwrap();
        assert_eq!(count, 1);
        let copy = DocumentCore::from_bytes(&copy).unwrap();
        let controls = &copy.document().sections[0].paragraphs[0].controls;
        let picture = controls.iter().find_map(|control| match control {
            Control::Picture(picture) => Some(picture),
            _ => None,
        }).expect("the ellipse as a picture");
        assert_eq!((picture.common.width, picture.common.height), (8000 + 2 * EDGE, 4000 + 2 * EDGE));
        let data = &copy.document().bin_data_content[usize::from(picture.image_attr.bin_data_id) - 1];
        assert!(data.data.load().starts_with(b"\x89PNG"));
        assert!(controls.iter().any(|control| matches!(control, Control::Shape(shape) if keeps_its_text(shape))));
    }
}
