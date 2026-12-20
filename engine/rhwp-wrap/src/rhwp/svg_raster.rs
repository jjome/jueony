//! SVG pictures drawn to pixels or to plain outlines, with the renderer already in the lock file.
//!
//! A picture's SVG never reads other files: only data inside it is drawn. GIF and WebP pictures
//! are decoded the same way, as the one picture of an SVG.

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

use resvg::tiny_skia::{PathSegment, Pixmap, Transform};
use resvg::usvg;

/// The longest side of a drawn picture, in pixels.
const MAX_SIDE: u32 = 4096;
/// How many drawn pictures are kept, so typing beside one does not draw it again.
const MEMO_ENTRIES: usize = 16;

thread_local! {
    static MEMO: RefCell<Vec<(u64, Option<Vec<u8>>)>> = const { RefCell::new(Vec::new()) };
}

fn fonts() -> Arc<usvg::fontdb::Database> {
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut fonts = usvg::fontdb::Database::new();
        fonts.load_system_fonts();
        Arc::new(fonts)
    }).clone()
}

fn tree(svg: &[u8]) -> Option<usvg::Tree> {
    let options = usvg::Options {
        font_family: "Malgun Gothic".to_owned(),
        fontdb: fonts(),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: usvg::ImageHrefResolver::default_data_resolver(),
            // No picture file beside the SVG is opened.
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    usvg::Tree::from_data(svg, &options).ok()
}

/// The size an SVG gives itself, in pixels at 96 dots an inch.
pub(crate) fn svg_size(svg: &[u8]) -> Option<(u32, u32)> {
    let size = tree(svg)?.size();
    let side = |value: f32| value.is_finite().then(|| value.round().clamp(1.0, 100_000.0) as u32);
    Some((side(size.width())?, side(size.height())?))
}

fn pixmap_png(pixmap: &Pixmap) -> Option<Vec<u8>> {
    let mut rgba = Vec::with_capacity(pixmap.data().len());
    for pixel in pixmap.pixels() {
        let color = pixel.demultiply();
        rgba.extend_from_slice(&[color.red(), color.green(), color.blue(), color.alpha()]);
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, pixmap.width(), pixmap.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&rgba).ok()?;
    drop(writer);
    Some(bytes)
}

/// The equation of `script` in black on white with letters `size` pixels high, as the page draws it:
/// an SVG and its size in pixels. None when there is nothing to draw.
pub fn equation_svg(script: &str, size: f64) -> Option<(String, (u32, u32))> {
    use ::rhwp::renderer::equation::{layout::EqLayout, parser::EqParser, svg_render::{eq_color_to_svg, render_equation_svg}, tokenizer::tokenize};
    let layout = EqLayout::new(size).layout(&EqParser::new(tokenize(script)).parse());
    if !(layout.width > 0.0 && layout.height > 0.0 && layout.width < 8192.0 && layout.height < 8192.0) {
        return None;
    }
    let (width, height) = (layout.width.ceil() as u32 + 2, layout.height.ceil() as u32 + 2);
    let drawn = render_equation_svg(&layout, &eq_color_to_svg(0), size);
    Some((format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\"><rect width=\"{width}\" height=\"{height}\" fill=\"#fff\"/><g transform=\"translate(1 1)\">{drawn}</g></svg>"
    ), (width, height)))
}

/// `svg` drawn at `width`×`height` pixels (no side longer than 4096) on nothing, as a PNG.
pub fn svg_to_png(svg: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let tree = tree(svg)?;
    let scale = (f64::from(MAX_SIDE) / f64::from(width.max(height).max(1))).min(1.0);
    let side = |value: u32| ((f64::from(value) * scale).round() as u32).max(1);
    let (width, height) = (side(width), side(height));
    let mut pixmap = Pixmap::new(width, height)?;
    let size = tree.size();
    let transform = Transform::from_scale(width as f32 / size.width(), height as f32 / size.height());
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    pixmap_png(&pixmap)
}

/// A GIF's first frame or a WebP picture, `width`×`height` pixels, as a PNG.
fn encoded_to_png(mime: &str, bytes: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{width}\" height=\"{height}\"><image width=\"{width}\" height=\"{height}\" xlink:href=\"data:{mime};base64,{}\"/></svg>",
        base64(bytes),
    );
    svg_to_png(svg.as_bytes(), width, height)
}

/// The PNG drawn for an SVG, GIF or WebP picture of its own size; kept for the next drawing.
pub(crate) fn picture_png(mime: &str, bytes: &[u8], (width, height): (u32, u32)) -> Option<Vec<u8>> {
    let mut hasher = DefaultHasher::new();
    (mime, width, height).hash(&mut hasher);
    bytes.hash(&mut hasher);
    let key = hasher.finish();
    if let Some(hit) = MEMO.with(|memo| memo.borrow().iter().find(|(known, _)| *known == key).map(|(_, png)| png.clone())) {
        return hit;
    }
    let png = if mime == "image/svg+xml" {
        // Drawn finer than its own size, so a small SVG stays sharp on the page.
        let finer = (2048 / width.max(height).max(1)).clamp(1, 4);
        svg_to_png(bytes, width.saturating_mul(finer), height.saturating_mul(finer))
    } else {
        encoded_to_png(mime, bytes, width, height)
    };
    MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        if memo.len() >= MEMO_ENTRIES {
            memo.remove(0);
        }
        memo.push((key, png.clone()));
    });
    png
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let word = u32::from(chunk[0]) << 16 | u32::from(*chunk.get(1).unwrap_or(&0)) << 8 | u32::from(*chunk.get(2).unwrap_or(&0));
        for index in 0..4 {
            if index <= chunk.len() {
                out.push(char::from(LETTERS[(word >> (18 - 6 * index)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// One step of an SVG as plain outlines, in its own pixels, for a metafile.
#[derive(Debug, Clone, PartialEq)]
pub enum OutlineStep {
    Path {
        segments: Vec<OutlineSegment>,
        /// Colour, and whether overlapping parts are left empty (even-odd).
        fill: Option<([u8; 3], bool)>,
        stroke: Option<([u8; 3], f32)>,
    },
    /// A picture inside the SVG, as a PNG.
    Image { x: f32, y: f32, width: f32, height: f32, png: Vec<u8> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutlineSegment {
    Move(f32, f32),
    Line(f32, f32),
    Curve([(f32, f32); 3]),
    Close,
}

/// The SVG's outlines in drawing order, its letters as outlines too, and its size.
pub fn svg_outlines(svg: &[u8]) -> Option<((f32, f32), Vec<OutlineStep>)> {
    let tree = tree(svg)?;
    let mut steps = Vec::new();
    collect(tree.root(), &mut steps);
    Some(((tree.size().width(), tree.size().height()), steps))
}

fn paint_color(paint: &usvg::Paint) -> [u8; 3] {
    let color = match paint {
        usvg::Paint::Color(color) => Some(*color),
        // A metafile pen and brush have one colour: a gradient gives its middle one.
        usvg::Paint::LinearGradient(gradient) => gradient.stops().get(gradient.stops().len() / 2).map(|stop| stop.color()),
        usvg::Paint::RadialGradient(gradient) => gradient.stops().get(gradient.stops().len() / 2).map(|stop| stop.color()),
        usvg::Paint::Pattern(_) => None,
    };
    color.map_or([128, 128, 128], |color| [color.red, color.green, color.blue])
}

fn collect(group: &usvg::Group, steps: &mut Vec<OutlineStep>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(child) => collect(child, steps),
            usvg::Node::Text(text) => collect(text.flattened(), steps),
            usvg::Node::Path(path) => {
                if !path.is_visible() {
                    continue;
                }
                let transform = path.abs_transform();
                let Some(data) = path.data().clone().transform(transform) else { continue };
                let mut segments = Vec::new();
                let mut last = (0.0, 0.0);
                for segment in data.segments() {
                    match segment {
                        PathSegment::MoveTo(to) => {
                            segments.push(OutlineSegment::Move(to.x, to.y));
                            last = (to.x, to.y);
                        }
                        PathSegment::LineTo(to) => {
                            segments.push(OutlineSegment::Line(to.x, to.y));
                            last = (to.x, to.y);
                        }
                        PathSegment::QuadTo(control, to) => {
                            let toward = |from: f32, control: f32| from + (control - from) * 2.0 / 3.0;
                            segments.push(OutlineSegment::Curve([
                                (toward(last.0, control.x), toward(last.1, control.y)),
                                (toward(to.x, control.x), toward(to.y, control.y)),
                                (to.x, to.y),
                            ]));
                            last = (to.x, to.y);
                        }
                        PathSegment::CubicTo(first, second, to) => {
                            segments.push(OutlineSegment::Curve([(first.x, first.y), (second.x, second.y), (to.x, to.y)]));
                            last = (to.x, to.y);
                        }
                        PathSegment::Close => segments.push(OutlineSegment::Close),
                    }
                }
                let fill = path.fill().filter(|fill| fill.opacity().get() > 0.02)
                    .map(|fill| (paint_color(fill.paint()), fill.rule() == usvg::FillRule::EvenOdd));
                let scale = (transform.sx.hypot(transform.ky) + transform.sy.hypot(transform.kx)) / 2.0;
                let stroke = path.stroke().filter(|stroke| stroke.opacity().get() > 0.02)
                    .map(|stroke| (paint_color(stroke.paint()), stroke.width().get() * scale));
                if fill.is_some() || stroke.is_some() {
                    steps.push(OutlineStep::Path { segments, fill, stroke });
                }
            }
            usvg::Node::Image(_) => {
                let Some(bounds) = node.abs_layer_bounding_box() else { continue };
                let finer = (2048.0 / bounds.width().max(bounds.height())).clamp(0.1, 3.0);
                let side = |value: f32| ((value * finer).ceil() as u32).clamp(1, MAX_SIDE);
                let Some(mut pixmap) = Pixmap::new(side(bounds.width()), side(bounds.height())) else { continue };
                if resvg::render_node(node, Transform::from_scale(finer, finer), &mut pixmap.as_mut()).is_none() {
                    continue;
                }
                if let Some(png) = pixmap_png(&pixmap) {
                    steps.push(OutlineStep::Image { x: bounds.x(), y: bounds.y(), width: bounds.width(), height: bounds.height(), png });
                }
            }
        }
    }
}
