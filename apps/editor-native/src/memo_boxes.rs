//! Memos beside the page as Hangul 2024 shows them: the text a memo is over is shaded, a box of
//! 메모 모양's width, line and colours stands right of the paper with the memo's text, and a
//! guide line joins the two. The memo being worked on takes the 선택 색. Also the frame round
//! chosen 양식 개체, and where everything was painted, for the mouse.

use std::cell::RefCell;

use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DASH_STYLE, D2D1_DASH_STYLE_DASH, D2D1_DASH_STYLE_DASH_DOT, D2D1_DASH_STYLE_DASH_DOT_DOT, D2D1_DASH_STYLE_DOT,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_STROKE_STYLE_PROPERTIES, ID2D1HwndRenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_METRICS,
    DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, IDWriteTextLayout,
};
use windows::core::w;
use windows_numerics::Vector2;

use jueony_editor_native::annotations::{MemoShape, PageBox};

/// A colour as 0xBBGGRR.
type Colour = u32;

/// How a memo is drawn: lengths in DIPs at 100%.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MemoPaint {
    pub(crate) width: f32,
    pub(crate) line: u8,
    pub(crate) weight: f32,
    pub(crate) edge: Colour,
    pub(crate) fill: Colour,
    pub(crate) active: Colour,
}

/// Millimetres of the 굵기 numbers a border line has in HWP.
const WEIGHTS: [f32; 16] = [0.1, 0.12, 0.15, 0.2, 0.25, 0.3, 0.4, 0.5, 0.6, 0.7, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0];

impl MemoPaint {
    pub(crate) fn of_shape(shape: &MemoShape) -> Self {
        let weight = WEIGHTS.get(usize::from(shape.weight)).copied().unwrap_or(0.12) * 96.0 / 25.4;
        Self {
            width: shape.width as f32 / 75.0,
            line: crate::phrases::MEMO_LINE_NAMES.iter().position(|name| *name == shape.line).unwrap_or(0) as u8,
            weight: weight.max(1.0), edge: shape.edge, fill: shape.fill, active: shape.active,
        }
    }

    /// 메모 모양 as chosen here, for memos of a document that gives them none.
    pub(crate) fn chosen() -> Self {
        Self::of_shape(&crate::phrases::memo_look().to_shape())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MemoMark {
    pub(crate) field: u32,
    pub(crate) boxes: Vec<PageBox>,
    /// In the body of a vertical section: where beyond the ends of the columns its guide line goes
    /// across to the margin, in page DIPs ([`margin_level`]).
    pub(crate) level: Option<f32>,
    pub(crate) text: String,
    pub(crate) paint: MemoPaint,
    /// The memo the caret is in, or whose text is being typed.
    pub(crate) chosen: bool,
    /// Its text is being typed in its box, which has room for a few lines then.
    pub(crate) typed: bool,
}

/// Where the guide line of a memo over `word` goes across in vertical text whose columns run from
/// `top` to `bottom`: past the nearer of the two.
pub(crate) fn margin_level([_, y, _, height]: PageBox, (top, bottom): (f32, f32)) -> f32 {
    const CLEAR: f32 = 6.0;
    if y - top <= bottom - (y + height) { top - CLEAR } else { bottom + CLEAR }
}

/// The guide line of a memo, in window DIPs, to `to` on its box. From level text it runs along the
/// bottom of the line. From vertical text it leaves beside the word, runs between the columns past
/// their ends and goes across there, over no letter.
fn guide_path(boxes: &[PageBox], level: Option<f32>, paper: (f32, f32), zoom: f32, edge: f32, to: (f32, f32)) -> Vec<(f32, f32)> {
    let (Some(&first), Some(&last)) = (boxes.first(), boxes.last()) else { return Vec::new() };
    let place = |x: f32, y: f32| (paper.0 + x * zoom, paper.1 + y * zoom);
    let Some(level) = level else {
        let from = place(last[0] + last[2], last[1] + last[3]);
        return vec![from, (edge, from.1), to];
    };
    let (word, y) = if level < first[1] { (first, first[1]) } else { (last, last[1] + last[3]) };
    let x = word[0] + word[2] + 2.0;
    let across = place(x, level);
    vec![place(x, y), across, (edge, across.1), to]
}

/// How tall the box of a memo being typed is at least, at 100%.
pub(crate) const TYPED_HEIGHT: f32 = 72.0;

/// Where the memo boxes and the 변경 안내문 beside a page begin: the memos next to the paper, the
/// notes after them, neither over the other. `memos` and `notes` are how wide each column is, when
/// there is one. With no room up to `view_right` both move in over the paper together, never
/// further left than its own left edge.
pub(crate) fn columns(paper: (f32, f32), zoom: f32, view_right: f32, memos: Option<f32>, notes: Option<f32>) -> (f32, f32) {
    let memo_left = paper.1 + 12.0 * zoom;
    let note_left = memos.map_or(paper.1 + 14.0, |width| memo_left + width + 10.0);
    let end = match (memos, notes) {
        (_, Some(width)) => note_left + width,
        (Some(width), None) => memo_left + width,
        (None, None) => return (memo_left, note_left),
    };
    let first = if memos.is_some() { memo_left } else { note_left };
    let shift = (end + 4.0 - view_right).max(0.0).min((first - paper.0).max(0.0));
    (memo_left - shift, note_left - shift)
}

impl AnnotationMarks {
    /// The width of the memo boxes beside a page at `zoom`; none without any.
    pub(crate) fn column_width(&self, zoom: f32) -> Option<f32> {
        self.memos.iter().filter(|mark| !mark.boxes.is_empty()).map(|mark| mark.paint.width * zoom).reduce(f32::max)
    }
}

/// An empty 누름틀's prompt on a page, in page DIPs: where it starts, its line's baseline, and the
/// look of the text beside it. With `column` it runs down a column of that width: `x` is the
/// column's left side, `baseline` the prompt's top and `right` the cell's bottom.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FieldGuide {
    pub(crate) x: f32,
    pub(crate) baseline: f32,
    pub(crate) size: f32,
    pub(crate) column: Option<f32>,
    /// Where it is cut off: its cell's right edge, if it is in one.
    pub(crate) right: Option<f32>,
    pub(crate) family: String,
    pub(crate) text: String,
}

/// What [`draw`] puts over and beside a page.
#[derive(Clone, Debug, Default)]
pub(crate) struct AnnotationMarks {
    pub(crate) memos: Vec<MemoMark>,
    /// Whether 메모 안내선 is on.
    pub(crate) guides: bool,
    pub(crate) chosen_forms: Vec<PageBox>,
}

/// A rectangle in the window, in DIPs: left, top, right, bottom.
pub(crate) type WindowBox = [f32; 4];

#[derive(Default)]
struct Painted {
    memos: Vec<(u32, WindowBox)>,
    /// The paper's left and top, and the zoom.
    paper: (f32, f32, f32),
}

thread_local! {
    static PAINTED: RefCell<Painted> = RefCell::default();
    static WRITE: RefCell<Option<IDWriteFactory>> = const { RefCell::new(None) };
}

/// The memo whose box is at this window point.
pub(crate) fn memo_at(x: f32, y: f32) -> Option<u32> {
    PAINTED.with_borrow(|painted| painted.memos.iter().rev()
        .find(|(_, [left, top, right, bottom])| (*left..*right).contains(&x) && (*top..*bottom).contains(&y)).map(|(field, _)| *field))
}

pub(crate) fn memo_box(field: u32) -> Option<WindowBox> {
    PAINTED.with_borrow(|painted| painted.memos.iter().find(|(other, _)| *other == field).map(|(_, bounds)| *bounds))
}

/// Where a box of the shown page is in the window, as last painted.
pub(crate) fn window_box([x, y, width, height]: PageBox) -> WindowBox {
    PAINTED.with_borrow(|painted| {
        let (left, top, zoom) = painted.paper;
        [left + x * zoom, top + y * zoom, left + (x + width) * zoom, top + (y + height) * zoom]
    })
}

pub(crate) fn painted_zoom() -> f32 {
    PAINTED.with_borrow(|painted| painted.paper.2)
}

fn colour(value: Colour, alpha: f32) -> D2D1_COLOR_F {
    let part = |shift: u32| (value >> shift & 0xff) as f32 / 255.0;
    D2D1_COLOR_F { r: part(0), g: part(8), b: part(16), a: alpha }
}

fn layout(text: &str, size: f32, width: f32) -> Option<(IDWriteTextLayout, f32)> {
    WRITE.with_borrow_mut(|write| {
        if write.is_none() {
            *write = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.ok();
        }
        let write = write.as_ref()?;
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let format = write.CreateTextFormat(
                w!("맑은 고딕"), None::<&IDWriteFontCollection>, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL, size.max(1.0), w!("ko-KR"),
            ).ok()?;
            let layout = write.CreateTextLayout(&wide, &format, width.max(1.0), 100_000.0).ok()?;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics).ok()?;
            Some((layout, metrics.height))
        }
    })
}

fn stroke(target: &ID2D1HwndRenderTarget, line: u8) -> Option<ID2D1StrokeStyle> {
    let dash: D2D1_DASH_STYLE = match line {
        2 | 7 => D2D1_DASH_STYLE_DOT,
        3 | 6 => D2D1_DASH_STYLE_DASH,
        4 => D2D1_DASH_STYLE_DASH_DOT,
        5 => D2D1_DASH_STYLE_DASH_DOT_DOT,
        _ => return None,
    };
    unsafe {
        target.GetFactory().ok()?.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { dashStyle: dash, ..Default::default() }, None).ok()
    }
}

/// The text each memo is over, shaded: called before the page's own clip ends.
pub(crate) fn shade(target: &ID2D1HwndRenderTarget, brush: &ID2D1SolidColorBrush, marks: &AnnotationMarks, paper: (f32, f32), zoom: f32) {
    let area = |[x, y, width, height]: PageBox| D2D_RECT_F {
        left: paper.0 + x * zoom, top: paper.1 + y * zoom, right: paper.0 + (x + width) * zoom, bottom: paper.1 + (y + height) * zoom,
    };
    unsafe {
        for mark in &marks.memos {
            brush.SetColor(&colour(if mark.chosen { mark.paint.active } else { mark.paint.fill }, 0.55));
            for bounds in &mark.boxes {
                let mut bounds = area(*bounds);
                // A memo at a point shows as a thin mark there.
                bounds.right = bounds.right.max(bounds.left + 2.0);
                target.FillRectangle(&bounds, brush);
            }
        }
        for bounds in &marks.chosen_forms {
            let bounds = area(*bounds);
            brush.SetColor(&colour(0x00D7_7800, 1.0));
            target.DrawRectangle(&bounds, brush, 1.0, None::<&ID2D1StrokeStyle>);
            for (x, y) in [(bounds.left, bounds.top), (bounds.right, bounds.top), (bounds.left, bounds.bottom), (bounds.right, bounds.bottom)] {
                target.FillRectangle(&D2D_RECT_F { left: x - 2.5, top: y - 2.5, right: x + 2.5, bottom: y + 2.5 }, brush);
            }
        }
    }
}

/// The memo boxes and guide lines beside the paper. The boxes begin at `left` ([`columns`]).
/// `origin` is how far the target's drawing is moved right in the window.
pub(crate) fn draw(
    target: &ID2D1HwndRenderTarget, brush: &ID2D1SolidColorBrush, marks: &AnnotationMarks, paper: &D2D_RECT_F, zoom: f32, left: f32,
    origin: f32,
) {
    let mut painted = Painted { memos: Vec::new(), paper: (paper.left + origin, paper.top, zoom) };
    let mut order: Vec<&MemoMark> = marks.memos.iter().filter(|mark| !mark.boxes.is_empty()).collect();
    order.sort_by(|a, b| (a.boxes[0][1], a.boxes[0][0]).partial_cmp(&(b.boxes[0][1], b.boxes[0][0])).unwrap_or(std::cmp::Ordering::Equal));
    let mut next_top = paper.top;
    for mark in order {
        let paint = &mark.paint;
        let width = paint.width * zoom;
        let inset = 5.0 * zoom;
        let Some((text, height)) = layout(&mark.text, 12.0 * zoom, width - inset * 2.0) else { continue };
        let [_, y, _, line] = mark.boxes[0];
        let top = (paper.top + y * zoom).max(next_top);
        let bounds = D2D_RECT_F { left, top, right: left + width, bottom: top + (height.max(16.0 * zoom) + inset * 2.0).max(if mark.typed { TYPED_HEIGHT * zoom } else { 0.0 }) };
        next_top = bounds.bottom + 6.0 * zoom;
        let weight = paint.weight * zoom.clamp(0.5, 2.0);
        let style = stroke(target, paint.line);
        unsafe {
            brush.SetColor(&colour(paint.edge, 1.0));
            if marks.guides && paint.line != 1 {
                let to = (left, top + (line * zoom / 2.0).min((bounds.bottom - top) / 2.0));
                let path = guide_path(&mark.boxes, mark.level, (paper.left, paper.top), zoom, paper.right.min(left), to);
                for pair in path.windows(2) {
                    let [from, to] = [pair[0], pair[1]].map(|(x, y)| Vector2 { X: x, Y: y });
                    target.DrawLine(from, to, brush, weight.max(1.0), style.as_ref());
                }
            }
            brush.SetColor(&colour(if mark.chosen { paint.active } else { paint.fill }, 1.0));
            target.FillRectangle(&bounds, brush);
            if paint.line != 1 {
                brush.SetColor(&colour(paint.edge, 1.0));
                let inner = |by: f32| D2D_RECT_F { left: bounds.left + by, top: bounds.top + by, right: bounds.right - by, bottom: bounds.bottom - by };
                let frames: &[(f32, f32)] = match paint.line {
                    8 => &[(0.0, 1.0), (3.0, 1.0)],
                    9 => &[(0.0, 1.0), (3.0, 2.0)],
                    10 => &[(0.0, 2.0), (4.0, 1.0)],
                    11 => &[(0.0, 1.0), (3.0, 1.6), (6.0, 1.0)],
                    _ => &[(0.0, 1.0)],
                };
                for &(by, times) in frames {
                    target.DrawRectangle(&inner(by * weight.max(1.0)), brush, weight * times, style.as_ref());
                }
            }
            brush.SetColor(&colour(0x0030_3030, 1.0));
            target.DrawTextLayout(Vector2 { X: left + inset, Y: top + inset }, &text, brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
        painted.memos.push((mark.field, [bounds.left + origin, bounds.top, bounds.right + origin, bounds.bottom]));
    }
    unsafe { brush.SetColor(&colour(0x00FF_FFFF, 1.0)) };
    PAINTED.set(painted);
}

/// The letters of a prompt running down a column, each with how far below the top it stands.
pub(crate) fn letters_down(text: &str, size: f32) -> Vec<(char, f32)> {
    let mut down = 0.0;
    text.chars().filter_map(|letter| {
        let at = down;
        down += if letter.is_whitespace() { size / 2.0 } else { size };
        (!letter.is_whitespace()).then_some((letter, at))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::{guide_path, letters_down, margin_level};

    #[test]
    fn a_guide_line_from_vertical_text_goes_round_the_columns() {
        let near_top = [300.0, 120.0, 14.0, 14.0];
        assert_eq!(margin_level(near_top, (100.0, 900.0)), 94.0);
        let near_bottom = [300.0, 800.0, 14.0, 14.0];
        assert_eq!(margin_level(near_bottom, (100.0, 900.0)), 906.0);
        let boxes = [near_top, [300.0, 134.0, 14.0, 14.0]];
        assert_eq!(guide_path(&boxes, Some(94.0), (10.0, 20.0), 1.0, 700.0, (712.0, 150.0)),
            [(326.0, 140.0), (326.0, 114.0), (700.0, 114.0), (712.0, 150.0)]);
        assert_eq!(guide_path(&boxes, Some(906.0), (10.0, 20.0), 1.0, 700.0, (712.0, 150.0)),
            [(326.0, 168.0), (326.0, 926.0), (700.0, 926.0), (712.0, 150.0)]);
        // Level text keeps its line along the bottom.
        assert_eq!(guide_path(&boxes[..1], None, (10.0, 20.0), 1.0, 700.0, (712.0, 150.0)),
            [(324.0, 154.0), (700.0, 154.0), (712.0, 150.0)]);
    }

    #[test]
    fn a_prompt_runs_down_with_half_a_letter_for_a_space() {
        assert_eq!(letters_down("이름 쓰기", 10.0), [('이', 0.0), ('름', 10.0), ('쓰', 25.0), ('기', 35.0)]);
    }
}
