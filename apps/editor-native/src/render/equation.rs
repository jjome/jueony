use jueony_editor_native::PageEquation;
use roxmltree::Node;
use windows::Win32::Graphics::{
    Direct2D::{Common::D2D_RECT_F, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_DRAW_TEXT_OPTIONS_NONE,
        ID2D1HwndRenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle},
    DirectWrite::{DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_LINE_METRICS, IDWriteTextLayout},
};
use windows_numerics::Vector2;

use super::{Page, TextFormats};

pub(super) struct Fraction {
    bounds: D2D_RECT_F,
    numerator: Digits,
    denominator: Digits,
    from: Vector2,
    to: Vector2,
    thickness: f32,
}

struct Digits {
    layout: IDWriteTextLayout,
    origin: Vector2,
}

/// Draw only the three primitives emitted for a black fraction of two numbers.
pub(super) fn prepare(formats: &mut TextFormats, page: &Page, equation: &PageEquation) -> Option<Fraction> {
    let fragment = equation.svg_content.as_deref()?;
    let markup = format!("<equation>{fragment}</equation>");
    let document = roxmltree::Document::parse(&markup).ok()?;
    let children: Vec<_> = document.root_element().children().filter(Node::is_element).collect();
    let [numerator, line, denominator] = children.as_slice() else { return None };
    if !line.has_tag_name("line") || line.attribute("stroke") != Some("#000000")
        || line.attribute("transform").is_some() || line.children().any(|child| child.is_element())
    {
        return None;
    }
    let bounds = equation.bounds;
    let point = |x: f32, y: f32| Vector2 {
        X: page.left + (bounds.x as f32 + x) * page.zoom,
        Y: page.top + (bounds.y as f32 + y) * page.zoom,
    };
    let x1 = number(*line, "x1", bounds.width as f32)?;
    let x2 = number(*line, "x2", bounds.width as f32)?;
    let y1 = number(*line, "y1", bounds.height as f32)?;
    let y2 = number(*line, "y2", bounds.height as f32)?;
    let thickness = number(*line, "stroke-width", 8.0)?;
    if x1 >= x2 || y1 != y2 || thickness == 0.0 {
        return None;
    }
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
    Some(Fraction {
        bounds: super::document_rect(bounds, page),
        numerator: digits(*numerator)?,
        denominator: digits(*denominator)?,
        from: point(x1, y1), to: point(x2, y2), thickness: thickness * page.zoom,
    })
}

fn number(node: Node<'_, '_>, attribute: &str, max: f32) -> Option<f32> {
    let value: f32 = node.attribute(attribute)?.parse().ok()?;
    (value.is_finite() && value >= 0.0 && value <= max).then_some(value)
}

impl Fraction {
    pub(super) fn draw(&self, target: &ID2D1HwndRenderTarget, ink: &ID2D1SolidColorBrush) {
        unsafe {
            target.PushAxisAlignedClip(&self.bounds, D2D1_ANTIALIAS_MODE_ALIASED);
            target.DrawTextLayout(self.numerator.origin, &self.numerator.layout, ink, D2D1_DRAW_TEXT_OPTIONS_NONE);
            target.DrawLine(self.from, self.to, ink, self.thickness, None::<&ID2D1StrokeStyle>);
            target.DrawTextLayout(self.denominator.origin, &self.denominator.layout, ink, D2D1_DRAW_TEXT_OPTIONS_NONE);
            target.PopAxisAlignedClip();
        }
    }
}
