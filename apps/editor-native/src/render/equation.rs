use jueony_editor_native::PageEquation;
use roxmltree::Node;
use windows::Win32::Graphics::{
    Direct2D::{Common::D2D_RECT_F, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_DRAW_TEXT_OPTIONS_NONE,
        ID2D1HwndRenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle},
    DirectWrite::{DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_LINE_METRICS, IDWriteTextLayout},
};
use windows_numerics::Vector2;

use super::{Page, TextFormats};

pub(super) struct EquationInk {
    bounds: D2D_RECT_F,
    marks: Marks,
}

enum Marks {
    Fraction { numerator: Digits, denominator: Digits, line: Stroke<2> },
    Radical { digit: Digits, sign: Stroke<5> },
}

struct Stroke<const N: usize> {
    points: [Vector2; N],
    thickness: f32,
}

struct Digits {
    layout: IDWriteTextLayout,
    origin: Vector2,
}

/// Supported engine fragments are unstyled black number fractions and single-digit square roots.
pub(super) fn prepare(formats: &mut TextFormats, page: &Page, equation: &PageEquation) -> Option<EquationInk> {
    let fragment = equation.svg_content.as_deref()?;
    let markup = format!("<equation>{fragment}</equation>");
    let document = roxmltree::Document::parse(&markup).ok()?;
    let children: Vec<_> = document.root_element().children().filter(Node::is_element).collect();
    let bounds = equation.bounds;
    let point = |x: f32, y: f32| Vector2 {
        X: page.left + (bounds.x as f32 + x) * page.zoom,
        Y: page.top + (bounds.y as f32 + y) * page.zoom,
    };
    let mut digits = |node: Node<'_, '_>| {
        if !node.has_tag_name("text") || node.attribute("fill") != Some("#000000")
            || node.attribute("font-style").is_some() || node.attribute("font-weight").is_some()
            || node.attribute("text-anchor").is_some() || node.attribute("transform").is_some()
            || node.children().any(|child| child.is_element())
        {
            return None;
        }
        let text = node.text()?;
        if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let units: Vec<_> = text.encode_utf16().collect();
        let x = number(node, "x", bounds.width as f32)?;
        let y = number(node, "y", bounds.height as f32)?;
        let size = number(node, "font-size", 128.0)? * page.zoom;
        if size == 0.0 {
            return None;
        }
        let layout = formats.layout(&units, "Times New Roman", size,
            (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL), (4096.0, 4096.0)).ok()?;
        let mut line = [DWRITE_LINE_METRICS::default()];
        let mut count = 0;
        unsafe { layout.GetLineMetrics(Some(&mut line), &mut count).ok()?; }
        if count != 1 {
            return None;
        }
        let mut origin = point(x, y);
        origin.Y -= line[0].baseline;
        Some(Digits { layout, origin })
    };
    let marks = match children.as_slice() {
        [numerator, line, denominator] if line.has_tag_name("line") => {
            let thickness = stroke_width(*line)? * page.zoom;
            let x1 = number(*line, "x1", bounds.width as f32)?;
            let x2 = number(*line, "x2", bounds.width as f32)?;
            let y1 = number(*line, "y1", bounds.height as f32)?;
            let y2 = number(*line, "y2", bounds.height as f32)?;
            if x1 >= x2 || y1 != y2 {
                return None;
            }
            Marks::Fraction {
                numerator: digits(*numerator)?,
                denominator: digits(*denominator)?,
                line: Stroke { points: [point(x1, y1), point(x2, y2)], thickness },
            }
        }
        [path, digit] if path.has_tag_name("path") && path.attribute("fill") == Some("none")
            && digit.text().is_some_and(|text| text.len() == 1) =>
        {
            let thickness = stroke_width(*path)? * page.zoom;
            let points = radical_points(path.attribute("d")?, bounds)?;
            Marks::Radical {
                digit: digits(*digit)?,
                sign: Stroke { points: points.map(|(x, y)| point(x, y)), thickness },
            }
        }
        _ => return None,
    };
    Some(EquationInk { bounds: super::document_rect(bounds, page), marks })
}

fn stroke_width(node: Node<'_, '_>) -> Option<f32> {
    if node.attribute("stroke") != Some("#000000") || node.attribute("transform").is_some()
        || node.children().any(|child| child.is_element())
    {
        return None;
    }
    number(node, "stroke-width", 8.0).filter(|&width| width > 0.0)
}

fn radical_points(path: &str, bounds: jueony_editor_native::PageRect) -> Option<[(f32, f32); 5]> {
    let mut segments = path.split_ascii_whitespace();
    let mut points = [(0.0, 0.0); 5];
    for (index, point) in points.iter_mut().enumerate() {
        let (x, y) = segments.next()?.strip_prefix(if index == 0 { 'M' } else { 'L' })?.split_once(',')?;
        let x = x.parse::<f32>().ok()?;
        let y = y.parse::<f32>().ok()?;
        // The engine's initial tick can extend a few pixels left of the layout box.
        if !(-8.0..=bounds.width as f32 + 0.01).contains(&x)
            || !(0.0..=bounds.height as f32 + 0.01).contains(&y)
        {
            return None;
        }
        *point = (x, y);
    }
    let [tick, start, bend, top, end] = points;
    (segments.next().is_none()
        && points.windows(2).all(|pair| pair[0].0 < pair[1].0)
        && top.1 == end.1 && top.1 < tick.1 && tick.1 < start.1 && start.1 < bend.1)
        .then_some(points)
}

fn number(node: Node<'_, '_>, attribute: &str, max: f32) -> Option<f32> {
    let value: f32 = node.attribute(attribute)?.parse().ok()?;
    (value.is_finite() && value >= 0.0 && value <= max).then_some(value)
}

impl EquationInk {
    pub(super) fn draw(&self, target: &ID2D1HwndRenderTarget, ink: &ID2D1SolidColorBrush) {
        unsafe {
            target.PushAxisAlignedClip(&self.bounds, D2D1_ANTIALIAS_MODE_ALIASED);
            match &self.marks {
                Marks::Fraction { numerator, denominator, line } => {
                    numerator.draw(target, ink);
                    line.draw(target, ink);
                    denominator.draw(target, ink);
                }
                Marks::Radical { digit, sign } => {
                    sign.draw(target, ink);
                    digit.draw(target, ink);
                }
            }
            target.PopAxisAlignedClip();
        }
    }
}

impl Digits {
    fn draw(&self, target: &ID2D1HwndRenderTarget, ink: &ID2D1SolidColorBrush) {
        unsafe { target.DrawTextLayout(self.origin, &self.layout, ink, D2D1_DRAW_TEXT_OPTIONS_NONE) };
    }
}

impl<const N: usize> Stroke<N> {
    fn draw(&self, target: &ID2D1HwndRenderTarget, ink: &ID2D1SolidColorBrush) {
        for pair in self.points.windows(2) {
            unsafe { target.DrawLine(pair[0], pair[1], ink, self.thickness, None::<&ID2D1StrokeStyle>) };
        }
    }
}
