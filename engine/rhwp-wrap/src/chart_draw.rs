//! Draws the charts the engine's own drawing leaves out: 거품형, 표면형, 주식형 with 거래량, 3차원
//! 꺾은선 and 영역, and 3차원, 주식형, 혼합형 and 원형 대 원형 with axis titles, labels or looks of their
//! own; and 추세선, 오차 막대 and 데이터 표 on any chart with axes. Proportions and colours are the engine's, measured from
//! Hangul. The engine asks here first for every chart it draws, on the page, in print and in the
//! stored picture.
use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::chart_spec::{
    ChartAxis, ChartKind, ChartSpec, ChartTitle, ErrorAmount, ErrorSide, Font, LegendPlace, Look, Mark, Paint, Rgb, SecondPlot, Stacking,
    Stroke, TrendKind,
};
use crate::chart_trend::{fit, moving};

const PX: f64 = 96.0 / 72.0;
const GRID: Rgb = [0x8c; 3];
const FAINT: Rgb = [0xd9; 3];
const INK: Rgb = [0; 3];
const TITLE_PT: f64 = 14.0;
const LABEL_PT: f64 = 10.0;
const SERIES_LINE_PT: f64 = 2.25;
const TICK_EM: f64 = 0.23;
/// The engine's series colours, in its order.
const PALETTE: [Rgb; 8] = [
    [0x61, 0x83, 0xd7], [0xfe, 0x81, 0x3b], [0xb0, 0xb0, 0xb0], [0xfc, 0xd8, 0x01], [0x27, 0xa1, 0x72], [0x5b, 0x9b, 0xd5],
    [0x90, 0x13, 0xfe], [0x50, 0xe3, 0xc2],
];

/// Has the engine ask here before it draws a chart.
pub(crate) fn install() {
    let _ = ::rhwp::ooxml_chart::draw::PAINTER.set(painted);
}

fn painted(xml: &[u8], x: f64, y: f64, w: f64, h: f64) -> Option<String> {
    let spec = ChartSpec::read(xml)?;
    (spec.valid() && needs_this(&spec)).then(|| draw(&spec, x, y, w, h))
}

fn needs_this(spec: &ChartSpec) -> bool {
    let marked = (spec.takes_table() && spec.table.shown)
        || (spec.takes_trends() && spec.series.iter().any(|series| series.trend.is_some()))
        || (spec.takes_errors() && spec.series.iter().any(|series| series.errors.is_some()));
    match spec.kind {
        ChartKind::Other | ChartKind::Doughnut | ChartKind::Radar => false,
        ChartKind::Bubble | ChartKind::Surface => true,
        ChartKind::Line | ChartKind::Area if spec.solid => true,
        ChartKind::Combo => marked || !usual(spec) || spec.series.iter().any(|series| series.drawn == Mark::Area),
        ChartKind::Stock => spec.volume || marked || !usual(spec),
        _ if spec.solid || spec.second_plot != SecondPlot::None => !usual(spec),
        _ => marked,
    }
}

/// Nothing in it was given a look, place or range of its own: the engine draws it as Hangul does.
fn usual(spec: &ChartSpec) -> bool {
    let bare = |look: &Look| *look == Look::default();
    let bare_axis = |axis: &ChartAxis| {
        let shown = ChartAxis { shown: true, grid: axis.grid, ..ChartAxis::default() };
        *axis == shown
    };
    let axes = spec.kind.round() || (bare_axis(&spec.x_axis) && bare_axis(&spec.y_axis));
    let second = !spec.series.iter().any(|series| series.second) || bare_axis(&spec.second_axis);
    let legend = matches!(spec.legend, Some(LegendPlace::Right | LegendPlace::Bottom)) && bare(&spec.legend_look);
    let title = !spec.title.shown || (bare(&spec.title.look) && !spec.title.text.contains('\n'));
    let base = &spec.area.font;
    let area = spec.area.fill == Paint::Auto && spec.area.line == Stroke::default() && !base.bold && !base.italic && base.color.is_none()
        && matches!(spec.plot.fill, Paint::Auto | Paint::None);
    let series = spec.series.iter().all(|series| {
        let line = &series.look.line;
        matches!(series.look.fill, Paint::Auto | Paint::Solid(_)) && line.dash == 0 && matches!(line.paint, Paint::Auto | Paint::None)
            && series.points.iter().all(|point| *point == Paint::Auto)
            && series.values.iter().all(|value| value.is_some_and(|value| value >= 0.0))
    });
    let drawn = !spec.smooth && (spec.overlap == 0 || spec.stacking != Stacking::None || spec.solid);
    axes && second && legend && title && area && series && drawn && !spec.labels.shown()
}

fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Towards white for a positive `part`, towards black for a negative one.
fn shade(color: Rgb, part: f64) -> Rgb {
    let to = if part >= 0.0 { 255.0 } else { 0.0 };
    color.map(|value| (f64::from(value) + (to - f64::from(value)) * part.abs()).round().clamp(0.0, 255.0) as u8)
}

fn escape(text: &str) -> String {
    text.chars()
        .filter(|ch| matches!(ch, '\t' | '\n' | '\r') || (*ch >= ' ' && !matches!(ch, '\u{FFFE}' | '\u{FFFF}')))
        .map(|ch| match ch {
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            '&' => "&amp;".to_owned(),
            '"' => "&quot;".to_owned(),
            ch => ch.to_string(),
        })
        .collect()
}

fn polyline(points: &[(f64, f64)]) -> String {
    let mut path = String::new();
    for (index, (x, y)) in points.iter().enumerate() {
        path.push_str(&format!("{}{x:.2},{y:.2} ", if index == 0 { 'M' } else { 'L' }));
    }
    path.trim_end().to_owned()
}

/// A curve through the points.
fn curve(points: &[(f64, f64)]) -> String {
    let count = points.len();
    if count < 3 {
        return polyline(points);
    }
    let mut path = format!("M{:.2},{:.2}", points[0].0, points[0].1);
    for index in 0..count - 1 {
        let (before, from, to, after) = (points[index.saturating_sub(1)], points[index], points[index + 1], points[(index + 2).min(count - 1)]);
        path.push_str(&format!(
            " C{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}",
            from.0 + (to.0 - before.0) / 6.0, from.1 + (to.1 - before.1) / 6.0, to.0 - (after.0 - from.0) / 6.0,
            to.1 - (after.1 - from.1) / 6.0, to.0, to.1,
        ));
    }
    path
}

/// The nearest of 1, 2, 5 and 10 times a power of ten.
fn nice_step(raw: f64) -> f64 {
    let size = 10f64.powf(raw.abs().log10().floor());
    let part = raw / size;
    size * if part < 1.5 { 1.0 } else if part < 3.0 { 2.0 } else if part < 7.0 { 5.0 } else { 10.0 }
}

struct Range {
    min: f64,
    max: f64,
    step: f64,
}

impl Range {
    /// `low` and `high` are the data's; the axis' own limits go first.
    fn new(axis: &ChartAxis, low: f64, high: f64, ticks: f64) -> Self {
        let (low, high) = (low.min(0.0), high.max(0.0));
        let high = if high <= low { low + 1.0 } else { high };
        let mut step = nice_step((high - low) / ticks);
        let (mut min, mut max) = ((low / step).floor() * step, (high / step).ceil() * step);
        if (max - high).abs() < step * 1e-6 {
            max += step;
        }
        if axis.min.is_some() || axis.max.is_some() {
            min = axis.min.unwrap_or(min);
            max = axis.max.unwrap_or(max);
            if max <= min {
                max = min + 1.0;
            }
            step = nice_step((max - min) / ticks);
        }
        if let Some(unit) = axis.unit.filter(|unit| *unit > 0.0) {
            step = unit;
            if axis.max.is_none() {
                max = min + ((high - min) / unit).ceil().max(1.0) * unit;
            }
        }
        while step.is_nan() || step <= 0.0 || (max - min) / step > 200.0 {
            step = if step > 0.0 { step * 2.0 } else { (max - min) / ticks };
        }
        Self { min, max, step }
    }

    fn at(&self, value: f64) -> f64 {
        ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    fn ticks(&self) -> Vec<f64> {
        let count = ((self.max - self.min) / self.step + 1e-6).floor() as usize;
        (0..=count).map(|index| self.min + self.step * index as f64).collect()
    }

    /// Where the category axis crosses.
    fn base(&self) -> f64 {
        self.min.max(0.0_f64.min(self.max))
    }
}

/// `value` by a spreadsheet number format.
fn formatted(value: f64, format: &str) -> String {
    let code = format.split(';').next().unwrap_or("");
    if code.is_empty() || code.eq_ignore_ascii_case("general") {
        let text = format!("{value:.4}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        return if text == "-0" { "0".to_owned() } else { text.to_owned() };
    }
    // Literal text in quotes or after a backslash, and the digits' own part.
    let (mut before, mut digits, mut after) = (String::new(), String::new(), String::new());
    let mut quoted = false;
    let mut chars = code.chars();
    while let Some(ch) = chars.next() {
        let literal = match ch {
            '"' => {
                quoted = !quoted;
                continue;
            }
            _ if quoted => Some(ch),
            '\\' => chars.next(),
            '[' => {
                chars.by_ref().find(|ch| *ch == ']');
                continue;
            }
            '_' | '*' => {
                chars.next();
                continue;
            }
            '#' | '0' | '?' | '.' | ',' => None,
            ch => Some(ch),
        };
        match literal {
            None => digits.push(ch),
            Some(ch) if digits.is_empty() => before.push(ch),
            Some(ch) => after.push(ch),
        }
    }
    let value = if before.contains('%') || after.contains('%') { value * 100.0 } else { value };
    let places = digits.split_once('.').map_or(0, |(_, places)| places.chars().filter(|ch| *ch != ',').count()).min(10);
    let text = format!("{:.places$}", value.abs());
    let (whole, rest) = text.split_once('.').unwrap_or((text.as_str(), ""));
    let mut shown = String::new();
    for (index, ch) in whole.chars().enumerate() {
        if index > 0 && digits.contains(',') && (whole.len() - index) % 3 == 0 {
            shown.push(',');
        }
        shown.push(ch);
    }
    if !rest.is_empty() {
        shown.push('.');
        shown.push_str(rest);
    }
    let negative = value < 0.0 && text.chars().any(|ch| matches!(ch, '1'..='9'));
    format!("{}{before}{shown}{after}", if negative { "-" } else { "" })
}

/// A font as it is used: what an element does not say comes from the whole chart's.
struct Letters {
    size: f64,
    name: String,
    bold: bool,
    italic: bool,
    color: String,
}

impl Letters {
    fn width(&self, text: &str) -> f64 {
        let em = |ch: char| if ch == '%' { 1.2 } else if ch.is_ascii() { 0.55 } else { 0.9 };
        text.chars().map(em).sum::<f64>() * self.size * if self.bold { 1.05 } else { 1.0 }
    }

    fn widest<'a>(&self, texts: impl IntoIterator<Item = &'a String>) -> f64 {
        texts.into_iter().map(|text| self.width(text)).fold(0.0, f64::max)
    }
}

#[derive(Clone, Copy)]
struct Area {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Draws {
    Bars,
    Lines,
    Areas,
    Stock,
    Bubbles,
}

/// Series drawn the same way by the same axis.
struct Layer {
    draws: Draws,
    second: bool,
    stacking: Stacking,
    members: Vec<usize>,
}

fn layers(spec: &ChartSpec) -> Vec<Layer> {
    let count = spec.series.len();
    if spec.kind == ChartKind::Stock && spec.volume && count > 1 {
        // 거래량 as bars by the main axis, the prices by the 보조 축.
        return vec![
            Layer { draws: Draws::Bars, second: false, stacking: Stacking::None, members: vec![0] },
            Layer { draws: Draws::Stock, second: true, stacking: Stacking::None, members: (1..count).collect() },
        ];
    }
    if spec.kind != ChartKind::Combo {
        let draws = match spec.kind {
            ChartKind::Column | ChartKind::Bar => Draws::Bars,
            ChartKind::Area => Draws::Areas,
            ChartKind::Stock => Draws::Stock,
            ChartKind::Bubble => Draws::Bubbles,
            _ => Draws::Lines,
        };
        return vec![Layer { draws, second: false, stacking: spec.stacking, members: (0..spec.series.len()).collect() }];
    }
    let mut layers = Vec::new();
    for second in [false, true] {
        for (mark, draws) in [(Mark::Area, Draws::Areas), (Mark::Column, Draws::Bars), (Mark::Line, Draws::Lines)] {
            let own = |index: &usize| spec.series[*index].drawn == mark && spec.series[*index].second == second;
            let members: Vec<usize> = (0..spec.series.len()).filter(own).collect();
            if !members.is_empty() {
                let stacking = if draws == Draws::Bars { spec.stacking } else { Stacking::None };
                layers.push(Layer { draws, second, stacking, members });
            }
        }
    }
    layers
}

/// Where values and categories are on the page.
struct Field {
    /// The plot, its front face for a 3차원 chart.
    plot: Area,
    /// How far back its depth goes, to the right and up.
    depth: (f64, f64),
    /// Bars lie along it.
    level: bool,
    /// The first and last categories are on the edges.
    edge: bool,
    rows: usize,
    /// The values along the bottom of a 분산형 or 거품형, and their range.
    xs: Vec<f64>,
    across: Option<Range>,
    values: [Range; 2],
}

impl Field {
    fn unit(&self, row: usize) -> f64 {
        self.xs.get(row).copied().unwrap_or(row as f64 + 1.0)
    }

    /// The place of a category number (from 1) or x value.
    fn along(&self, unit: f64) -> f64 {
        let share = match &self.across {
            Some(across) => across.at(unit),
            None if self.edge => (unit - 1.0) / (self.rows.max(2) - 1) as f64,
            None => (unit - 0.5) / self.rows.max(1) as f64,
        }.clamp(0.0, 1.0);
        self.share(share)
    }

    /// Whether the plot has room for a category number or x value.
    fn holds(&self, unit: f64) -> bool {
        let (from, to) = match &self.across {
            Some(across) => (across.min, across.max),
            None if self.edge => (1.0, self.rows as f64),
            None => (0.5, self.rows as f64 + 0.5),
        };
        (from - 1e-9..=to + 1e-9).contains(&unit)
    }

    fn share(&self, share: f64) -> f64 {
        if self.level { self.plot.y + self.plot.h * (1.0 - share) } else { self.plot.x + self.plot.w * share }
    }

    fn value_at(&self, second: bool, value: f64) -> f64 {
        let share = self.values[usize::from(second)].at(value);
        if self.level { self.plot.x + self.plot.w * share } else { self.plot.y + self.plot.h * (1.0 - share) }
    }

    fn point(&self, second: bool, unit: f64, value: f64) -> (f64, f64) {
        let (along, value) = (self.along(unit), self.value_at(second, value));
        if self.level { (value, along) } else { (along, value) }
    }

    /// The room of one category.
    fn slot(&self) -> f64 {
        (if self.level { self.plot.h } else { self.plot.w }) / self.rows.max(1) as f64
    }
}

type Spans = [Vec<Option<(f64, f64)>>];

struct Draw<'a> {
    spec: &'a ChartSpec,
    out: String,
    /// Names this chart's gradients apart from another's on the page.
    key: String,
    gradients: usize,
}

/// The chart in the box at (`x`, `y`), in page pixels.
fn draw(spec: &ChartSpec, x: f64, y: f64, w: f64, h: f64) -> String {
    let key = format!("jw{:x}-{:x}-{:x}-{:x}", (x * 16.0) as i64, (y * 16.0) as i64, (w * 16.0) as i64, (h * 16.0) as i64);
    let mut draw = Draw { spec, out: String::from("<g class=\"hwp-ooxml-chart\">\n"), key, gradients: 0 };
    draw.whole(Area { x, y, w: w.max(1.0), h: h.max(1.0) });
    draw.out.push_str("</g>\n");
    draw.out
}

impl Draw<'_> {
    fn letters(&self, own: &Font, usual: f64, inherit_size: bool) -> Letters {
        let base = &self.spec.area.font;
        let size = if own.size > 0.0 { own.size } else if inherit_size && base.size > 0.0 { base.size } else { usual };
        Letters {
            size: size * PX,
            name: if own.name.is_empty() { base.name.clone() } else { own.name.clone() },
            bold: own.bold || base.bold,
            italic: own.italic || base.italic,
            color: hex(own.color.or(base.color).unwrap_or(INK)),
        }
    }

    fn label_letters(&self, own: &Font) -> Letters {
        self.letters(own, LABEL_PT, true)
    }

    /// `anchor` is start, middle or end; `turn` in degrees about the point.
    fn text(&mut self, (x, y): (f64, f64), anchor: &str, letters: &Letters, text: &str, turn: f64) {
        if text.is_empty() {
            return;
        }
        let family = match letters.name.as_str() {
            "" => "sans-serif".to_owned(),
            name => format!("'{}', sans-serif", escape(&name.replace(['"', '\''], ""))),
        };
        let turn = if turn == 0.0 { String::new() } else { format!(" transform=\"rotate({turn:.1} {x:.2} {y:.2})\"") };
        self.out.push_str(&format!(
            "<text x=\"{x:.2}\" y=\"{y:.2}\" font-family=\"{family}\" font-size=\"{:.2}\" font-weight=\"{}\" font-style=\"{}\" fill=\"{}\" text-anchor=\"{anchor}\"{turn}>{}</text>\n",
            letters.size, if letters.bold { 700 } else { 400 }, if letters.italic { "italic" } else { "normal" }, letters.color, escape(text),
        ));
    }

    /// An SVG paint for `paint`, `auto` standing for the chart's own.
    fn paint(&mut self, paint: &Paint, auto: &str) -> String {
        match paint {
            Paint::Auto => auto.to_owned(),
            Paint::None => "none".to_owned(),
            Paint::Solid(color) => hex(*color),
            Paint::Gradient(from, to, angle) => {
                let id = format!("{}-{}", self.key, self.gradients);
                self.gradients += 1;
                let (sin, cos) = angle.to_radians().sin_cos();
                // Edge to edge of the box at this angle.
                let reach = (sin.abs() + cos.abs()) / 2.0;
                self.out.push_str(&format!(
                    "<defs><linearGradient id=\"{id}\" x1=\"{:.4}\" y1=\"{:.4}\" x2=\"{:.4}\" y2=\"{:.4}\"><stop offset=\"0\" stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient></defs>\n",
                    0.5 - cos * reach, 0.5 - sin * reach, 0.5 + cos * reach, 0.5 + sin * reach, hex(*from), hex(*to),
                ));
                format!("url(#{id})")
            }
        }
    }

    /// The stroke attributes of `line`; `auto` and `width` (pixels) stand for the usual ones.
    fn stroke(&mut self, line: &Stroke, auto: &str, width: f64) -> String {
        let paint = self.paint(&line.paint, auto);
        let width = if line.width > 0.0 { line.width * PX } else { width };
        let pieces: &[f64] = match line.dash {
            1 => &[1.0, 1.5],
            2 => &[4.0, 3.0],
            3 => &[5.0, 2.5, 1.0, 2.5],
            4 => &[8.0, 3.0],
            _ => &[],
        };
        let dashes: Vec<String> = pieces.iter().map(|piece| format!("{:.2}", piece * width.max(1.0))).collect();
        let dashes = if dashes.is_empty() { String::new() } else { format!(" stroke-dasharray=\"{}\"", dashes.join(" ")) };
        format!("stroke=\"{paint}\" stroke-width=\"{width:.2}\"{dashes}")
    }

    fn boxed(&mut self, area: Area, look: &Look, fill: &str, line: &str) {
        let fill = self.paint(&look.fill, fill);
        let stroke = self.stroke(&look.line, line, 1.0);
        if fill == "none" && stroke.starts_with("stroke=\"none\"") {
            return;
        }
        self.out.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{fill}\" {stroke}/>\n",
            area.x, area.y, area.w.max(0.0), area.h.max(0.0),
        ));
    }

    fn line(&mut self, from: (f64, f64), to: (f64, f64), stroke: &str) {
        self.out.push_str(&format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" {stroke}/>\n", from.0, from.1, to.0, to.1,
        ));
    }

    fn filled(&mut self, points: &[(f64, f64)], fill: &str, stroke: &str) {
        self.out.push_str(&format!("<path d=\"{} Z\" fill=\"{fill}\" {stroke}/>\n", polyline(points)));
    }

    /// The marks of the engine's lines: ◆, ■, ▲ and ×.
    fn marker(&mut self, index: usize, (x, y): (f64, f64), color: &str) {
        let (r, h) = (3.5, 3.0);
        let points = match index % 4 {
            0 => vec![(x, y - r), (x + r, y), (x, y + r), (x - r, y)],
            1 => vec![(x - h, y - h), (x + h, y - h), (x + h, y + h), (x - h, y + h)],
            2 => vec![(x, y - r), (x + r, y + r * 0.8), (x - r, y + r * 0.8)],
            _ => {
                let stroke = format!("stroke=\"{color}\" stroke-width=\"1.5\"");
                self.line((x - h, y - h), (x + h, y + h), &stroke);
                self.line((x + h, y - h), (x - h, y + h), &stroke);
                return;
            }
        };
        self.filled(&points, color, "stroke=\"#ffffff\" stroke-width=\"1\"");
    }

    /// The paint of series `index`, or of its point `point`, and the chart's own colour for it.
    fn series_paint(&self, index: usize, point: Option<usize>) -> (Paint, Rgb) {
        let by_point = self.spec.kind.round();
        let auto = PALETTE[(if by_point { point.unwrap_or(0) } else { index }) % PALETTE.len()];
        let Some(series) = self.spec.series.get(index) else { return (Paint::Auto, auto) };
        let own = point.and_then(|point| series.points.get(point)).filter(|paint| **paint != Paint::Auto);
        (own.unwrap_or(&series.look.fill).clone(), auto)
    }

    fn series_color(&mut self, index: usize, point: Option<usize>) -> String {
        let (paint, auto) = self.series_paint(index, point);
        self.paint(&paint, &hex(auto))
    }

    /// One plain colour of a series, to shade the sides of a body with.
    fn plain_color(&self, index: usize, point: Option<usize>) -> Option<Rgb> {
        match self.series_paint(index, point) {
            (Paint::Solid(color) | Paint::Gradient(color, ..), _) => Some(color),
            (Paint::Auto, auto) => Some(auto),
            (Paint::None, _) => None,
        }
    }

    fn category(&self, index: usize) -> String {
        match self.spec.categories.get(index).map(String::as_str) {
            Some(text) if !text.is_empty() => text.to_owned(),
            _ => (index + 1).to_string(),
        }
    }

    fn series_name(&self, index: usize) -> String {
        match self.spec.series.get(index).map(|series| series.name.as_str()) {
            Some(name) if !name.is_empty() => name.to_owned(),
            _ => format!("계열 {}", index + 1),
        }
    }

    fn whole(&mut self, frame: Area) {
        let spec = self.spec;
        self.boxed(frame, &spec.area, "#ffffff", &hex(GRID));
        let label = self.label_letters(&Font::default());
        let mut room = Area { x: frame.x + 8.0, y: frame.y + 6.0, w: frame.w - 16.0, h: frame.h - 12.0 };
        if spec.title.shown {
            let letters = self.letters(&spec.title.look.font, TITLE_PT, false);
            let auto = match &spec.series[..] {
                [only] if !only.name.is_empty() => only.name.clone(),
                _ => "차트 제목".to_owned(),
            };
            let lines = title_lines(&spec.title, &auto);
            let (width, step, middle) = (letters.widest(&lines), letters.size * 1.25, frame.x + frame.w / 2.0);
            let (top, height) = (frame.y + letters.size * 0.95, step * lines.len() as f64);
            let around = Area { x: middle - width / 2.0 - 6.0, y: top - 3.0, w: width + 12.0, h: height + 4.0 };
            self.boxed(around, &spec.title.look, "none", "none");
            for (index, line) in lines.iter().enumerate() {
                self.text((middle, top + step * index as f64 + letters.size * 0.95), "middle", &letters, line, 0.0);
            }
            let bottom = top + height + letters.size * 0.6;
            room.h -= bottom - room.y;
            room.y = bottom;
        } else {
            room.y += label.size * 0.5;
            room.h -= label.size * 0.5;
        }
        if let Some(place) = spec.legend {
            room = self.legend(room, place);
        }
        room.w = room.w.max(10.0);
        room.h = room.h.max(10.0);
        match (spec.kind, spec.second_plot) {
            (ChartKind::Pie, SecondPlot::None) => self.solid_pie(room),
            (ChartKind::Pie, second) => self.two_plots(room, second),
            (ChartKind::Surface, _) => self.surface(room),
            _ => self.cartesian(room),
        }
    }

    /// Draws the legend and gives back the room left beside it.
    fn legend(&mut self, room: Area, place: LegendPlace) -> Area {
        let spec = self.spec;
        let letters = self.label_letters(&spec.legend_look.font);
        let round = spec.kind.round();
        let count = if round { spec.categories.len() } else { spec.series.len() };
        let mut items: Vec<(usize, String)> = if spec.kind == ChartKind::Surface {
            // A 표면형 names its bands of values.
            let format = spec.y_axis.format.as_str();
            let ticks = self.bands().ticks();
            ticks.windows(2).enumerate().map(|(index, pair)| (index, format!("{}-{}", formatted(pair[0], format), formatted(pair[1], format)))).collect()
        } else {
            (0..count).map(|index| (index, if round { self.category(index) } else { self.series_name(index) })).collect()
        };
        let (row, swatch) = (letters.size * 1.45, 18.0);
        let widest = letters.widest(items.iter().map(|(_, name)| name));
        let upright = matches!(place, LegendPlace::Left | LegendPlace::Right | LegendPlace::Corner);
        let (area, left, per_row) = if upright {
            if spec.kind == ChartKind::Bar && spec.stacking == Stacking::None {
                items.reverse();
            }
            items.truncate(((room.h / row).floor() as usize).max(1));
            let w = (widest + swatch + 14.0).min(room.w * 0.4);
            let h = (row * items.len() as f64 + 4.0).min(room.h);
            let y = if place == LegendPlace::Corner { room.y } else { room.y + (room.h - h) / 2.0 };
            let left = Area { w: room.w - w - 8.0, ..room };
            if place == LegendPlace::Left {
                (Area { x: room.x, y, w, h }, Area { x: room.x + w + 8.0, ..left }, 1)
            } else {
                (Area { x: room.x + room.w - w, y, w, h }, left, 1)
            }
        } else {
            let item = (widest + swatch + 14.0).min(room.w);
            let per_row = ((room.w / item).floor() as usize).clamp(1, items.len().max(1));
            let rows = items.len().div_ceil(per_row).min(((room.h * 0.4 / row).floor() as usize).max(1));
            items.truncate(rows * per_row);
            let (w, h) = (item * per_row.min(items.len()) as f64, row * rows as f64 + 4.0);
            let x = room.x + (room.w - w) / 2.0;
            let left = Area { h: room.h - h - 6.0, ..room };
            if place == LegendPlace::Top {
                (Area { x, y: room.y, w, h }, Area { y: room.y + h + 6.0, ..left }, per_row)
            } else {
                (Area { x, y: room.y + room.h - h, w, h }, left, per_row)
            }
        };
        self.boxed(area, &spec.legend_look, "none", "none");
        let item = if upright { area.w } else { area.w / per_row.min(items.len()).max(1) as f64 };
        for (slot, (index, name)) in items.iter().enumerate() {
            let x = area.x + 4.0 + item * (slot % per_row) as f64;
            let middle = area.y + 2.0 + row * ((slot / per_row) as f64 + 0.5);
            self.key_sign(*index, (x, middle), round);
            self.text((x + swatch, middle + letters.size * 0.35), "start", &letters, name, 0.0);
        }
        left
    }

    /// 범례 표지 of series `index`, or of slice `index` of a round chart.
    fn key_sign(&mut self, index: usize, (x, middle): (f64, f64), slice: bool) {
        let spec = self.spec;
        if spec.kind == ChartKind::Surface {
            // Band `index` of the values: a line of its colour for 철사.
            let color = hex(band_color(index));
            if spec.wireframe {
                self.line((x, middle), (x + 14.0, middle), &format!("stroke=\"{color}\" stroke-width=\"2\""));
            } else {
                self.boxed(Area { x, y: middle - 5.0, w: 10.0, h: 10.0 }, &Look::default(), &color, "none");
            }
            return;
        }
        let color = if slice { self.series_color(0, Some(index)) } else { self.series_color(index, None) };
        let lined = !spec.solid && match spec.kind {
            ChartKind::Combo => spec.series[index].drawn == Mark::Line,
            ChartKind::Stock if spec.volume && index == 0 => false,
            kind => kind.lined(),
        };
        if spec.kind == ChartKind::Bubble {
            self.out.push_str(&format!("<circle cx=\"{:.2}\" cy=\"{middle:.2}\" r=\"5\" fill=\"{color}\"/>\n", x + 5.0));
        } else if !lined {
            let area = Area { x, y: middle - 5.0, w: 10.0, h: 10.0 };
            self.boxed(area, &Look::default(), &color, "none");
        } else {
            let line = &spec.series[index].look.line;
            if (spec.kind != ChartKind::Scatter || spec.lines) && line.paint != Paint::None {
                let stroke = self.stroke(&Stroke { paint: Paint::Auto, ..line.clone() }, &color, SERIES_LINE_PT * PX);
                self.line((x, middle), (x + 14.0, middle), &stroke);
            }
            if self.marked(index) {
                self.marker(index, (x + 7.0, middle), &color);
            }
        }
    }

    /// Whether the points of a lined series have marks; of a 주식형 only the 종가 has.
    fn marked(&self, index: usize) -> bool {
        if self.spec.kind == ChartKind::Stock { index + 1 == self.spec.series.len() } else { self.spec.markers }
    }

    /// What stands on a point of series `series` at `row`; `share` is its part of the whole.
    fn label_text(&self, series: usize, row: usize, value: f64, share: f64) -> String {
        let labels = &self.spec.labels;
        let mut parts = Vec::new();
        if labels.series {
            parts.push(self.series_name(series));
        }
        if labels.category {
            parts.push(self.category(row));
        }
        let percent = labels.format.contains('%');
        if labels.value {
            parts.push(formatted(value, if percent && labels.percent { "" } else { &labels.format }));
        }
        if labels.percent {
            parts.push(formatted(share, if percent { &labels.format } else { "0%" }));
        }
        parts.join(", ")
    }

    fn data_label(&mut self, (x, y): (f64, f64), anchor: &str, text: &str) {
        let look = &self.spec.labels.look;
        let letters = self.label_letters(&look.font);
        let width = letters.width(text);
        let left = match anchor {
            "start" => x,
            "end" => x - width,
            _ => x - width / 2.0,
        };
        self.boxed(Area { x: left - 2.0, y: y - letters.size * 0.65, w: width + 4.0, h: letters.size * 1.3 }, look, "none", "none");
        self.text((x, y + letters.size * 0.35), anchor, &letters, text, 0.0);
    }

    fn value(&self, index: usize, row: usize) -> Option<f64> {
        self.spec.series.get(index)?.values.get(row).copied().flatten()
    }

    /// What the values of a row come to among `members`.
    fn total(&self, members: &[usize], row: usize) -> f64 {
        members.iter().filter_map(|index| self.value(*index, row)).map(f64::abs).sum()
    }

    fn share(&self, members: &[usize], row: usize, value: f64) -> f64 {
        let total = self.total(members, row);
        if total > 0.0 { value / total } else { 0.0 }
    }

    /// From where to where each value goes on its axis, for every series of the chart.
    fn spans(&self, layers: &[Layer]) -> Vec<Vec<Option<(f64, f64)>>> {
        let rows = self.spec.categories.len();
        let mut spans = vec![vec![None; rows]; self.spec.series.len()];
        for layer in layers {
            let (mut above, mut below) = (vec![0.0_f64; rows], vec![0.0_f64; rows]);
            for index in &layer.members {
                for row in 0..rows {
                    let Some(value) = self.value(*index, row) else { continue };
                    if layer.stacking == Stacking::None {
                        spans[*index][row] = Some((0.0, value));
                        continue;
                    }
                    let value = if layer.stacking == Stacking::Percent { self.share(&layer.members, row, value) } else { value };
                    let base = if value < 0.0 { &mut below[row] } else { &mut above[row] };
                    spans[*index][row] = Some((*base, *base + value));
                    *base += value;
                }
            }
        }
        spans
    }

    /// The middle and half length of each 오차 막대 of series `index`.
    fn error_spans(&self, index: usize) -> Vec<Option<(f64, f64)>> {
        let rows = self.spec.categories.len();
        let Some(errors) = self.spec.series[index].errors.as_ref().filter(|_| self.spec.takes_errors()) else { return vec![None; rows] };
        let values: Vec<f64> = (0..rows).filter_map(|row| self.value(index, row)).collect();
        let count = values.len().max(1) as f64;
        let mean = values.iter().sum::<f64>() / count;
        let spread = (values.iter().map(|value| (value - mean).powi(2)).sum::<f64>() / (count - 1.0).max(1.0)).sqrt();
        (0..rows)
            .map(|row| {
                let value = self.value(index, row)?;
                Some(match errors.amount {
                    ErrorAmount::Fixed(amount) => (value, amount.abs()),
                    ErrorAmount::Percent(amount) => (value, (value * amount / 100.0).abs()),
                    ErrorAmount::Deviation(times) => (mean, spread * times.abs()),
                    ErrorAmount::Standard => (value, spread / count.sqrt()),
                })
            })
            .collect()
    }

    /// The range of the main or 보조 값 축.
    fn value_range(&self, layers: &[Layer], spans: &Spans, second: bool) -> Range {
        let spec = self.spec;
        let axis = if second { &spec.second_axis } else { &spec.y_axis };
        let (mut low, mut high, mut percent) = (0.0_f64, 0.0_f64, false);
        for layer in layers.iter().filter(|layer| layer.second == second) {
            percent |= layer.stacking == Stacking::Percent;
            for index in &layer.members {
                for (from, to) in spans[*index].iter().flatten() {
                    low = low.min(*from).min(*to);
                    high = high.max(*from).max(*to);
                }
                if layer.stacking == Stacking::None {
                    for (middle, reach) in self.error_spans(*index).into_iter().flatten() {
                        low = low.min(middle - reach);
                        high = high.max(middle + reach);
                    }
                }
            }
        }
        if percent && axis.min.is_none() && axis.max.is_none() {
            let step = axis.unit.filter(|unit| *unit >= 0.01).unwrap_or(0.2);
            return Range { min: if low < 0.0 { -1.0 } else { 0.0 }, max: 1.0, step };
        }
        Range::new(axis, low, high, if spec.kind == ChartKind::Bar || spec.kind.measured() { 5.0 } else { 4.0 })
    }

    fn cartesian(&mut self, mut room: Area) {
        let spec = self.spec;
        let rows = spec.categories.len();
        let level = spec.kind == ChartKind::Bar;
        let layers = layers(spec);
        let spans = self.spans(&layers);
        let values = [self.value_range(&layers, &spans, false), self.value_range(&layers, &spans, true)];
        let has_second = layers.iter().any(|layer| layer.second) && spec.second_axis.shown;
        let table = spec.table.shown && spec.takes_table();

        let xs: Vec<f64> = if spec.kind.measured() {
            let own: Option<Vec<f64>> = spec.categories.iter().map(|text| text.trim().parse().ok()).collect();
            own.unwrap_or_else(|| (1..=rows).map(|row| row as f64).collect())
        } else {
            Vec::new()
        };
        let across = spec.kind.measured().then(|| {
            let (low, high) = xs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), x| (low.min(*x), high.max(*x)));
            Range::new(&spec.x_axis, low, high, 5.0)
        });

        let percent = |second: bool| layers.iter().any(|layer| layer.second == second && layer.stacking == Stacking::Percent);
        let tick_texts = |axis: &ChartAxis, second: bool| -> Vec<String> {
            let format = if axis.format.is_empty() && percent(second) { "0%" } else { axis.format.as_str() };
            values[usize::from(second)].ticks().iter().map(|tick| formatted(*tick, format)).collect()
        };
        let value_texts = tick_texts(&spec.y_axis, false);
        let second_texts = tick_texts(&spec.second_axis, true);
        let row_texts: Vec<String> = match &across {
            Some(across) => across.ticks().iter().map(|tick| formatted(*tick, &spec.x_axis.format)).collect(),
            None => (0..rows).map(|row| self.category(row)).collect(),
        };
        let (x_letters, y_letters) = (self.label_letters(&spec.x_axis.look.font), self.label_letters(&spec.y_axis.look.font));
        let second_letters = self.label_letters(&spec.second_axis.look.font);
        let (left_axis, under_axis) = if level { (&spec.x_axis, &spec.y_axis) } else { (&spec.y_axis, &spec.x_axis) };
        let (left_letters, under_letters) = if level { (&x_letters, &y_letters) } else { (&y_letters, &x_letters) };
        let (left_texts, under_texts) = if level { (&row_texts, &value_texts) } else { (&value_texts, &row_texts) };

        if left_axis.title.shown {
            let width = self.side_title(&left_axis.title, room, false);
            room.x += width;
            room.w -= width;
        }
        if has_second && spec.second_axis.title.shown {
            room.w -= self.side_title(&spec.second_axis.title, room, true);
        }
        if under_axis.title.shown {
            let letters = self.label_letters(&under_axis.title.look.font);
            let lines = title_lines(&under_axis.title, "축 제목");
            let height = letters.size * (1.25 * lines.len() as f64 + 0.3);
            for (index, line) in lines.iter().enumerate() {
                let y = room.y + room.h - height + letters.size * (1.1 + 1.25 * index as f64);
                self.text((room.x + room.w / 2.0, y), "middle", &letters, line, 0.0);
            }
            room.h -= height;
        }

        let table_letters = self.label_letters(&spec.x_axis.look.font);
        let table_row = table_letters.size * 1.5;
        let names: Vec<String> = (0..spec.series.len()).map(|index| self.series_name(index)).collect();
        let table_names = if table { table_letters.widest(&names) + if spec.table.keys { 26.0 } else { 10.0 } } else { 0.0 };
        let left_pad = if left_axis.shown { left_letters.widest(left_texts).min(room.w * 0.35) + left_letters.size * 0.9 } else { left_letters.size * 0.4 };
        let left_pad = left_pad.max(table_names.min(room.w * 0.4));
        let under_pad = if table {
            // The categories stand in the table, but a 가로 막대형 has values under it.
            let values = if level { under_letters.size * 2.0 } else { 2.0 };
            (values + table_row * (spec.series.len() + 1) as f64 + 2.0).min(room.h * 0.6)
        } else if under_axis.shown {
            under_letters.size * 2.0
        } else {
            under_letters.size * 0.4
        };
        let ends = if level || across.is_some() { under_texts.last().map_or(0.0, |text| under_letters.width(text) / 2.0) } else { 0.0 };
        let right_pad = if has_second { second_letters.widest(&second_texts) + second_letters.size * 0.9 } else { ends.max(left_letters.size * 0.6) };
        let top_pad = left_letters.size * 0.4;
        let whole = Area {
            x: room.x + left_pad, y: room.y + top_pad, w: (room.w - left_pad - right_pad).max(10.0), h: (room.h - under_pad - top_pad).max(10.0),
        };
        // 3차원 lines and areas stand one behind another, so their room is deeper.
        let lanes = spec.solid && spec.stacking == Stacking::None && matches!(spec.kind, ChartKind::Line | ChartKind::Area);
        let deep = if !spec.solid { 0.0 } else { whole.w.min(whole.h) * if lanes { 0.26 } else { 0.12 } };
        let depth = (deep, deep * 0.75);
        let plot = Area { x: whole.x, y: whole.y + depth.1, w: whole.w - depth.0, h: whole.h - depth.1 };
        let edge = layers.iter().all(|layer| layer.draws == Draws::Areas) && rows > 1 && !table;
        let field = Field { plot, depth, level, edge, rows, xs, across, values };

        self.room(&field);
        let slots = if edge { rows - 1 } else { rows };
        let x_ticks: Vec<f64> = match &field.across {
            Some(across) => across.ticks().iter().map(|tick| field.along(*tick)).collect(),
            None => (0..=slots).map(|row| field.share(row as f64 / slots.max(1) as f64)).collect(),
        };
        let y_ticks: Vec<f64> = field.values[0].ticks().iter().map(|tick| field.value_at(false, *tick)).collect();
        let second_ticks: Vec<f64> = field.values[1].ticks().iter().map(|tick| field.value_at(true, *tick)).collect();
        self.grid(&field, &spec.x_axis, &x_ticks, !level);
        if has_second {
            self.grid(&field, &spec.second_axis, &second_ticks, level);
        }
        self.grid(&field, &spec.y_axis, &y_ticks, level);

        for layer in &layers {
            match layer.draws {
                Draws::Bars => self.bars(&field, layer, &spans),
                Draws::Areas => self.areas(&field, layer, &spans),
                Draws::Lines if spec.solid => self.ribbons(&field, layer, &spans),
                Draws::Lines => self.lines(&field, layer, &spans),
                Draws::Stock => self.stock(&field, layer, &spans),
                Draws::Bubbles => self.bubbles(&field, layer),
            }
        }
        if spec.takes_trends() {
            for layer in layers.iter().filter(|layer| layer.stacking == Stacking::None) {
                for index in &layer.members {
                    self.trend(&field, *index, layer.second);
                }
            }
        }

        // The axes' own lines, ticks and letters over the drawing.
        let zero = field.value_at(false, field.values[0].base());
        if spec.x_axis.shown {
            let stroke = self.stroke(&spec.x_axis.look.line, &hex(GRID), 1.0);
            let tick = x_letters.size * TICK_EM;
            if level {
                self.line((zero, plot.y), (zero, plot.y + plot.h), &stroke);
            } else {
                self.line((plot.x, zero), (plot.x + plot.w, zero), &stroke);
            }
            for at in &x_ticks {
                let (from, to) = if level { ((zero - tick, *at), (zero, *at)) } else { ((*at, zero), (*at, zero + tick)) };
                self.line(from, to, &stroke);
            }
            if level || !table {
                let spots: Vec<f64> = if field.across.is_some() { x_ticks.clone() } else { (0..rows).map(|row| field.along(field.unit(row))).collect() };
                let gap = if spots.len() > 1 { (spots[1] - spots[0]).abs() } else { f64::INFINITY };
                let need = if level { x_letters.size * 1.1 } else { x_letters.widest(&row_texts) + 4.0 };
                let every = ((need / gap.max(0.01)).ceil() as usize).max(1);
                for (text, at) in row_texts.iter().zip(&spots).step_by(every) {
                    if level {
                        self.text((plot.x - x_letters.size * 0.6, at + x_letters.size * 0.35), "end", &x_letters, text, 0.0);
                    } else {
                        self.text((*at, plot.y + plot.h + x_letters.size * 1.5), "middle", &x_letters, text, 0.0);
                    }
                }
            }
        }
        if spec.y_axis.shown {
            let stroke = self.stroke(&spec.y_axis.look.line, &hex(GRID), 1.0);
            let (tick, bottom) = (y_letters.size * TICK_EM, plot.y + plot.h);
            self.line((plot.x, if level { bottom } else { plot.y }), (if level { plot.x + plot.w } else { plot.x }, bottom), &stroke);
            for (text, at) in value_texts.iter().zip(&y_ticks) {
                if level {
                    self.line((*at, bottom), (*at, bottom + tick), &stroke);
                    self.text((*at, bottom + y_letters.size * 1.5), "middle", &y_letters, text, 0.0);
                } else {
                    self.line((plot.x - tick, *at), (plot.x, *at), &stroke);
                    self.text((plot.x - y_letters.size * 0.6, at + y_letters.size * 0.35), "end", &y_letters, text, 0.0);
                }
            }
        }
        if has_second {
            let stroke = self.stroke(&spec.second_axis.look.line, &hex(GRID), 1.0);
            let (tick, right) = (second_letters.size * TICK_EM, plot.x + plot.w);
            self.line((right, plot.y), (right, plot.y + plot.h), &stroke);
            for (text, at) in second_texts.iter().zip(&second_ticks) {
                self.line((right, *at), (right + tick, *at), &stroke);
                self.text((right + second_letters.size * 0.6, at + second_letters.size * 0.35), "start", &second_letters, text, 0.0);
            }
        }
        if table {
            let top = plot.y + plot.h + if level { under_letters.size * 2.0 } else { 2.0 };
            let left = plot.x - table_names.min(room.w * 0.4);
            self.table(Area { x: left, y: top, w: plot.x + plot.w - left, h: table_row }, plot.x - left, &table_letters, &names);
        }
    }

    /// The turned title at the left or right of `room`; the width it takes.
    fn side_title(&mut self, title: &ChartTitle, room: Area, right: bool) -> f64 {
        let letters = self.label_letters(&title.look.font);
        let lines = title_lines(title, "축 제목");
        let width = letters.size * (1.25 * lines.len() as f64 + 0.5);
        let left = if right { room.x + room.w - width + letters.size * 0.4 } else { room.x };
        for (index, line) in lines.iter().enumerate() {
            let x = left + letters.size * (0.9 + 1.25 * index as f64);
            self.text((x, room.y + room.h / 2.0), "middle", &letters, line, -90.0);
        }
        width
    }

    /// 그림 영역, with the side wall and the floor of a 3차원 chart.
    fn room(&mut self, field: &Field) {
        let (plot, (right, up)) = (field.plot, field.depth);
        let back = Area { x: plot.x + right, y: plot.y - up, ..plot };
        let look = self.spec.plot.clone();
        if right > 0.0 {
            let (wall, floor, edge) = (hex([0xf4; 3]), hex([0xea; 3]), format!("stroke=\"{}\" stroke-width=\"0.75\"", hex(FAINT)));
            let bottom = plot.y + plot.h;
            self.filled(&[(plot.x, plot.y), (back.x, back.y), (back.x, bottom - up), (plot.x, bottom)], &wall, &edge);
            self.filled(&[(plot.x, bottom), (back.x, bottom - up), (back.x + plot.w, bottom - up), (plot.x + plot.w, bottom)], &floor, &edge);
            self.boxed(back, &look, "#ffffff", &hex(FAINT));
        } else {
            self.boxed(plot, &look, "#ffffff", "none");
        }
    }

    /// 주 and 보조 눈금선 of `axis` at `ticks`, standing or lying.
    fn grid(&mut self, field: &Field, axis: &ChartAxis, ticks: &[f64], standing: bool) {
        if axis.minor_grid {
            let stroke = format!("stroke=\"{}\" stroke-width=\"0.75\"", hex(FAINT));
            for pair in ticks.windows(2) {
                for part in 1..5 {
                    self.grid_line(field, pair[0] + (pair[1] - pair[0]) * f64::from(part) / 5.0, standing, &stroke);
                }
            }
        }
        if axis.grid {
            let stroke = self.stroke(&axis.grid_look.line, &hex(GRID), 1.0);
            for tick in ticks {
                self.grid_line(field, *tick, standing, &stroke);
            }
        }
    }

    fn grid_line(&mut self, field: &Field, at: f64, standing: bool, stroke: &str) {
        let (plot, (right, up)) = (field.plot, field.depth);
        let bottom = plot.y + plot.h;
        if standing {
            self.line((at + right, plot.y - up), (at + right, bottom - up), stroke);
            if right > 0.0 {
                self.line((at, bottom), (at + right, bottom - up), stroke);
            }
        } else {
            self.line((plot.x + right, at - up), (plot.x + plot.w + right, at - up), stroke);
            if right > 0.0 {
                self.line((plot.x, at), (plot.x + right, at - up), stroke);
            }
        }
    }

    /// A box with a top and a side of its own shades.
    fn body(&mut self, area: Area, (right, up): (f64, f64), color: Rgb) {
        let (x, y, w, h) = (area.x, area.y, area.w, area.h);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let none = "stroke=\"none\"";
        self.filled(&[(x, y), (x + right, y - up), (x + w + right, y - up), (x + w, y)], &hex(shade(color, 0.25)), none);
        self.filled(&[(x + w, y), (x + w + right, y - up), (x + w + right, y + h - up), (x + w, y + h)], &hex(shade(color, -0.25)), none);
    }

    fn bars(&mut self, field: &Field, layer: &Layer, spans: &Spans) {
        let spec = self.spec;
        let (plot, level, slot) = (field.plot, field.level, field.slot());
        let stacked = layer.stacking != Stacking::None;
        let beside = if stacked { 1.0 } else { layer.members.len() as f64 };
        let overlap = if stacked || spec.solid { 0.0 } else { f64::from(spec.overlap.clamp(-100, 100)) / 100.0 };
        let gap = f64::from(spec.gap.clamp(0, 500)) / 100.0;
        // `beside` bars, each lying `overlap` over the one before, and the gap.
        let bar = slot / (1.0 + (beside - 1.0) * (1.0 - overlap) + gap);
        let mut labels = Vec::new();
        // A bar hides the side of the one before it and below it.
        for row in 0..field.rows {
            for (place, index) in layer.members.iter().enumerate() {
                let Some((from, to)) = spans[*index][row] else { continue };
                let (start, end) = (field.value_at(layer.second, from), field.value_at(layer.second, to));
                let along = gap / 2.0 * bar + slot * row as f64 + if stacked { 0.0 } else { bar * (1.0 - overlap) * place as f64 };
                let area = if level {
                    Area { x: start.min(end), y: plot.y + plot.h - along - bar, w: (end - start).abs(), h: bar }
                } else {
                    Area { x: plot.x + along, y: start.min(end), w: bar, h: (end - start).abs() }
                };
                if let Some(color) = self.plain_color(*index, Some(row)).filter(|_| spec.solid) {
                    self.body(area, field.depth, color);
                }
                let (paint, auto) = self.series_paint(*index, Some(row));
                let look = Look { fill: paint, line: spec.series[*index].look.line.clone(), font: Font::default() };
                self.boxed(area, &look, &hex(auto), "none");
                let value = self.value(*index, row).unwrap_or(0.0);
                if spec.labels.shown() && (value != 0.0 || !stacked) {
                    let share = self.share(&layer.members, row, value);
                    labels.push((area, end, end < start, self.label_text(*index, row, value, share)));
                }
            }
        }
        if !stacked {
            for (place, index) in layer.members.iter().enumerate() {
                let middle = |row: usize| gap / 2.0 * bar + slot * row as f64 + bar * ((1.0 - overlap) * place as f64 + 0.5);
                let at = |row: usize| if level { plot.y + plot.h - middle(row) } else { plot.x + middle(row) };
                self.errors(field, *index, layer.second, &at);
            }
        }
        let size = self.label_letters(&spec.labels.look.font).size;
        let usual_place = if stacked { "ctr" } else { "outEnd" };
        let place = if spec.labels.place.is_empty() { usual_place } else { &spec.labels.place };
        for (area, end, backward, text) in labels {
            let (middle_x, middle_y) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
            // Up the page is backward: numbers there grow downwards.
            let out = if backward { -1.0 } else { 1.0 };
            if level {
                let base = if backward { area.x + area.w } else { area.x };
                let (outer, inner) = if backward { ("end", "start") } else { ("start", "end") };
                let (x, anchor) = match place {
                    "ctr" => (middle_x, "middle"),
                    "inEnd" => (end - 4.0 * out, inner),
                    "inBase" => (base + 4.0 * out, outer),
                    _ => (end + 4.0 * out, outer),
                };
                self.data_label((x, middle_y), anchor, &text);
            } else {
                let base = if backward { area.y + area.h } else { area.y };
                let y = match place {
                    "ctr" => middle_y,
                    "inEnd" => end - out * size * 0.75,
                    "inBase" => base + out * size * 0.75,
                    _ => end + out * size * 0.75,
                };
                self.data_label((middle_x, y), "middle", &text);
            }
        }
    }

    /// The points of series `index` as unbroken pieces: an empty cell breaks a line.
    fn pieces(&self, field: &Field, index: usize, second: bool, spans: &Spans) -> Vec<Vec<(f64, f64)>> {
        let mut pieces: Vec<Vec<(f64, f64)>> = vec![Vec::new()];
        for (row, span) in spans[index].iter().enumerate() {
            let Some((_, to)) = span else {
                pieces.push(Vec::new());
                continue;
            };
            if let Some(piece) = pieces.last_mut() {
                piece.push(field.point(second, field.unit(row), *to));
            }
        }
        pieces
    }

    fn lines(&mut self, field: &Field, layer: &Layer, spans: &Spans) {
        let spec = self.spec;
        let joined = spec.kind != ChartKind::Scatter || spec.lines;
        for index in &layer.members {
            let line = &spec.series[*index].look.line;
            let color = self.series_color(*index, None);
            let pieces = self.pieces(field, *index, layer.second, spans);
            if joined && line.paint != Paint::None {
                let stroke = self.stroke(&Stroke { paint: Paint::Auto, ..line.clone() }, &color, SERIES_LINE_PT * PX);
                for piece in pieces.iter().filter(|piece| piece.len() > 1) {
                    let path = if spec.smooth { curve(piece) } else { polyline(piece) };
                    self.out.push_str(&format!("<path d=\"{path}\" fill=\"none\" {stroke} stroke-linejoin=\"round\"/>\n"));
                }
            }
            self.errors(field, *index, layer.second, &|row| field.along(field.unit(row)));
            for piece in pieces.iter().filter(|piece| spec.markers || (joined && piece.len() == 1)) {
                for point in piece {
                    self.marker(*index, *point, &color);
                }
            }
        }
        self.point_labels(field, layer, spans);
    }

    fn areas(&mut self, field: &Field, layer: &Layer, spans: &Spans) {
        let spec = self.spec;
        let stacked = layer.stacking != Stacking::None;
        let solid = spec.solid;
        let lanes = if solid && !stacked { layer.members.len() } else { 1 };
        // The farthest lane first.
        let members: Vec<(usize, usize)> = if lanes > 1 {
            layer.members.iter().copied().enumerate().rev().collect()
        } else {
            layer.members.iter().map(|index| (0, *index)).collect()
        };
        for (lane, index) in members {
            let step = (field.depth.0 / lanes as f64, field.depth.1 / lanes as f64);
            let back = |(x, y): (f64, f64), by: f64| (x + step.0 * by, y - step.1 * by);
            let edge = |upper: bool| -> Vec<(f64, f64)> {
                spans[index].iter().enumerate().map(|(row, span)| {
                    let (from, to) = span.unwrap_or((0.0, 0.0));
                    back(field.point(layer.second, field.unit(row), if upper { to } else { from }), lane as f64)
                }).collect()
            };
            let (upper, lower) = (edge(true), edge(false));
            if let Some(color) = self.plain_color(index, None).filter(|_| solid) {
                let fill = hex(shade(color, 0.25));
                for pair in upper.windows(2) {
                    self.filled(&[pair[0], back(pair[0], 1.0), back(pair[1], 1.0), pair[1]], &fill, &format!("stroke=\"{fill}\" stroke-width=\"0.5\""));
                }
                if let Some((top, bottom)) = upper.last().zip(lower.last()) {
                    self.filled(&[*top, back(*top, 1.0), back(*bottom, 1.0), *bottom], &hex(shade(color, -0.25)), "stroke=\"none\"");
                }
            }
            let mut around = upper;
            around.extend(lower.into_iter().rev());
            let lone = field.rows == 1;
            if lone {
                // One category is an upright line.
                around.push(around[0]);
            }
            let color = self.series_color(index, None);
            let stroke = self.stroke(&spec.series[index].look.line, if lone { &color } else { "none" }, 1.0);
            let sheer = if stacked || solid || layer.members.len() == 1 { "" } else { " fill-opacity=\"0.85\"" };
            self.filled(&around, &color, &format!("{stroke}{sheer}"));
            self.errors(field, index, layer.second, &|row| field.along(field.unit(row)));
        }
        self.point_labels(field, layer, spans);
    }

    /// 3차원 꺾은선형: a ribbon for each series, the first in front.
    fn ribbons(&mut self, field: &Field, layer: &Layer, spans: &Spans) {
        let lanes = (if layer.stacking == Stacking::None { layer.members.len().max(1) } else { 1 }) as f64;
        let step = (field.depth.0 / lanes, field.depth.1 / lanes);
        for (place, index) in layer.members.iter().enumerate().rev() {
            let lane = if lanes > 1.0 { place as f64 } else { 0.0 };
            let Some(color) = self.plain_color(*index, None) else { continue };
            let back = |(x, y): (f64, f64), by: f64| (x + step.0 * (lane + by), y - step.1 * (lane + by));
            for piece in self.pieces(field, *index, layer.second, spans) {
                for pair in piece.windows(2) {
                    // A ribbon seen from above is lighter than one that rises towards the eye.
                    let fill = hex(shade(color, if pair[1].1 < pair[0].1 { -0.15 } else { 0.1 }));
                    let stroke = format!("stroke=\"{}\" stroke-width=\"0.75\"", hex(shade(color, -0.3)));
                    self.filled(&[back(pair[0], 0.1), back(pair[0], 0.9), back(pair[1], 0.9), back(pair[1], 0.1)], &fill, &stroke);
                }
            }
        }
        self.point_labels(field, layer, spans);
    }

    /// 고저선 of each category, and from 시가 to 종가 where there are four prices.
    fn stock(&mut self, field: &Field, layer: &Layer, spans: &Spans) {
        let spec = self.spec;
        let second = layer.second;
        let width = field.slot() / 2.5;
        let (first, last) = (layer.members.first().copied().unwrap_or(0), layer.members.last().copied().unwrap_or(0));
        let opened = layer.members.len() >= 4;
        for row in 0..field.rows {
            let found = layer.members.iter().filter_map(|index| self.value(*index, row));
            let (low, high) = found.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| (low.min(value), high.max(value)));
            if low > high {
                continue;
            }
            let x = field.along(field.unit(row));
            self.line((x, field.value_at(second, high)), (x, field.value_at(second, low)), "stroke=\"#000000\" stroke-width=\"1\"");
            let Some((open, close)) = self.value(first, row).zip(self.value(last, row)).filter(|_| opened) else { continue };
            let (top, bottom) = (field.value_at(second, open.max(close)), field.value_at(second, open.min(close)));
            let area = Area { x: x - width / 2.0, y: top, w: width, h: (bottom - top).max(0.5) };
            if close < open {
                self.boxed(area, &Look::default(), "#404040", "none");
            } else {
                self.boxed(area, &Look::default(), "#ffffff", "#000000");
            }
        }
        for index in &layer.members {
            let line = &spec.series[*index].look.line;
            let color = self.series_color(*index, None);
            let pieces = self.pieces(field, *index, second, spans);
            if line.paint != Paint::None {
                let stroke = self.stroke(&Stroke { paint: Paint::Auto, ..line.clone() }, &color, SERIES_LINE_PT * PX);
                for piece in pieces.iter().filter(|piece| piece.len() > 1) {
                    self.out.push_str(&format!("<path d=\"{}\" fill=\"none\" {stroke}/>\n", polyline(piece)));
                }
            }
            self.errors(field, *index, second, &|row| field.along(field.unit(row)));
            if self.marked(*index) {
                for point in pieces.iter().flatten() {
                    self.marker(*index, *point, &color);
                }
            }
        }
        self.point_labels(field, layer, spans);
    }

    fn bubbles(&mut self, field: &Field, layer: &Layer) {
        let spec = self.spec;
        let size = |index: usize, row: usize| spec.series[index].sizes.get(row).copied().flatten().unwrap_or(0.0).max(0.0);
        let largest = layer.members.iter().flat_map(|index| (0..field.rows).map(move |row| (*index, row))).map(|(index, row)| size(index, row)).fold(0.0, f64::max);
        let most = field.plot.w.min(field.plot.h) / 8.0;
        for index in &layer.members {
            for row in 0..field.rows {
                let Some(value) = self.value(*index, row).filter(|_| size(*index, row) > 0.0) else { continue };
                let radius = most * (size(*index, row) / largest).sqrt();
                let (x, y) = field.point(false, field.unit(row), value);
                let color = self.series_color(*index, Some(row));
                let stroke = self.stroke(&spec.series[*index].look.line, "none", 1.0);
                self.out.push_str(&format!("<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{radius:.2}\" fill=\"{color}\" fill-opacity=\"0.75\" {stroke}/>\n"));
            }
            self.errors(field, *index, false, &|row| field.along(field.unit(row)));
        }
        if spec.labels.shown() {
            for index in &layer.members {
                for row in 0..field.rows {
                    let Some(value) = self.value(*index, row) else { continue };
                    let text = self.label_text(*index, row, value, self.share(&layer.members, row, value));
                    self.data_label(field.point(false, field.unit(row), value), "middle", &text);
                }
            }
        }
    }

    fn point_labels(&mut self, field: &Field, layer: &Layer, spans: &Spans) {
        let spec = self.spec;
        if !spec.labels.shown() {
            return;
        }
        let size = self.label_letters(&spec.labels.look.font).size;
        for index in &layer.members {
            for row in 0..field.rows {
                let Some((from, to)) = spans[*index][row] else { continue };
                let value = self.value(*index, row).unwrap_or(0.0);
                let text = self.label_text(*index, row, value, self.share(&layer.members, row, value));
                let (x, y) = field.point(layer.second, field.unit(row), to);
                let (at, anchor) = match spec.labels.place.as_str() {
                    _ if layer.draws == Draws::Areas => ((x, (field.value_at(layer.second, from) + y) / 2.0), "middle"),
                    "ctr" => ((x, y), "middle"),
                    "b" => ((x, y + size), "middle"),
                    "l" => ((x - 7.0, y), "end"),
                    "r" => ((x + 7.0, y), "start"),
                    _ => ((x, y - size), "middle"),
                };
                self.data_label(at, anchor, &text);
            }
        }
    }

    /// 오차 막대 of series `index`; `at` is the place of a row across the values.
    fn errors(&mut self, field: &Field, index: usize, second: bool, at: &dyn Fn(usize) -> f64) {
        let spec = self.spec;
        let Some(errors) = spec.series[index].errors.as_ref().filter(|_| spec.takes_errors()) else { return };
        let stroke = self.stroke(&errors.line, &hex([0x40; 3]), 1.0);
        for (row, span) in self.error_spans(index).into_iter().enumerate() {
            let Some((middle, reach)) = span else { continue };
            let low = if errors.side == ErrorSide::Plus { middle } else { middle - reach };
            let high = if errors.side == ErrorSide::Minus { middle } else { middle + reach };
            let across = at(row);
            let place = |value: f64, aside: f64| {
                let value = field.value_at(second, value);
                if field.level { (value, across + aside) } else { (across + aside, value) }
            };
            self.line(place(low, 0.0), place(high, 0.0), &stroke);
            for (end, shown) in [(low, errors.side != ErrorSide::Plus), (high, errors.side != ErrorSide::Minus)] {
                if errors.cap && shown {
                    self.line(place(end, -3.5), place(end, 3.5), &stroke);
                }
            }
        }
    }

    /// 추세선 of series `index`, with its equation where it is asked for.
    fn trend(&mut self, field: &Field, index: usize, second: bool) {
        let spec = self.spec;
        let Some(trend) = spec.series[index].trend.as_ref() else { return };
        let mut points: Vec<(f64, f64)> = (0..field.rows).filter_map(|row| Some((field.unit(row), self.value(index, row)?))).collect();
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        let color = self.series_color(index, None);
        let color = if color.starts_with('#') { color } else { hex(PALETTE[index % PALETTE.len()]) };
        let mut text = Vec::new();
        let line: Vec<(f64, f64)> = if let TrendKind::Moving(period) = trend.kind {
            moving(&points, usize::from(period))
        } else {
            let Some(fit) = fit(trend.kind, &points) else { return };
            if trend.equation {
                text.push(fit.equation());
            }
            if trend.square {
                text.push(format!("R² = {}", formatted(fit.square, "")));
            }
            let (Some(first), Some(last)) = (points.first(), points.last()) else { return };
            let (from, to) = (first.0 - trend.backward, last.0 + trend.forward);
            const STEPS: i32 = 80;
            let steps = (0..=STEPS).map(|step| from + (to - from) * f64::from(step) / f64::from(STEPS));
            steps.filter(|x| field.holds(*x)).filter_map(|x| Some((x, fit.at(x)?))).collect()
        };
        let drawn: Vec<(f64, f64)> = line.iter().map(|(x, value)| field.point(second, *x, *value)).collect();
        if drawn.len() < 2 {
            return;
        }
        let stroke = if trend.line == Stroke::default() {
            self.stroke(&Stroke { dash: 1, ..Stroke::default() }, &color, 1.5 * PX)
        } else {
            self.stroke(&trend.line, &color, 1.5 * PX)
        };
        self.out.push_str(&format!("<path d=\"{}\" fill=\"none\" {stroke} stroke-linejoin=\"round\"/>\n", polyline(&drawn)));
        let letters = self.label_letters(&Font::default());
        let (x, y) = drawn[drawn.len() - 1];
        for (line, words) in text.iter().enumerate() {
            let y = (y - letters.size * (0.6 + 1.2 * (text.len() - 1 - line) as f64)).max(field.plot.y + letters.size * (1.0 + 1.2 * line as f64));
            self.text((x.min(field.plot.x + field.plot.w) - 2.0, y), "end", &letters, words, 0.0);
        }
    }

    /// 데이터 표: `head` is its first row with the categories; the names take `names_width` of it.
    fn table(&mut self, head: Area, names_width: f64, letters: &Letters, names: &[String]) {
        let spec = self.spec;
        let rows = spec.categories.len().max(1);
        let edge = format!("stroke=\"{}\" stroke-width=\"0.75\"", hex(FAINT));
        let (left, right, inner) = (head.x, head.x + head.w, head.x + names_width);
        let cell = (right - inner) / rows as f64;
        let bottom = head.y + head.h * (names.len() + 1) as f64;
        for line in 0..=names.len() + 1 {
            let y = head.y + head.h * line as f64;
            self.line((if line == 0 { inner } else { left }, y), (right, y), &edge);
        }
        self.line((left, head.y + head.h), (left, bottom), &edge);
        for column in 0..=rows {
            let x = inner + cell * column as f64;
            self.line((x, head.y), (x, bottom), &edge);
        }
        let fits = |text: String| -> String {
            let mut text = text;
            while text.chars().count() > 1 && letters.width(&text) > cell - 2.0 {
                text.pop();
            }
            text
        };
        let base = |line: usize| head.y + head.h * (line as f64 + 0.5) + letters.size * 0.35;
        for row in 0..spec.categories.len() {
            let middle = inner + cell * (row as f64 + 0.5);
            let text = fits(self.category(row));
            self.text((middle, base(0)), "middle", letters, &text, 0.0);
            for index in 0..names.len() {
                let Some(value) = self.value(index, row) else { continue };
                let text = fits(formatted(value, &spec.y_axis.format));
                self.text((middle, base(index + 1)), "middle", letters, &text, 0.0);
            }
        }
        for (index, name) in names.iter().enumerate() {
            let mut x = left + 5.0;
            if spec.table.keys {
                self.key_sign(index, (x, head.y + head.h * (index as f64 + 1.5)), false);
                x += 17.0;
            }
            self.text((x, base(index + 1)), "start", letters, name, 0.0);
        }
    }

    /// The slices' parts of the whole, all of them above nothing.
    fn slices(&self) -> Option<Vec<f64>> {
        let values: Vec<f64> = self.spec.series.first()?.values.iter().map(|value| value.unwrap_or(0.0).abs()).collect();
        let total: f64 = values.iter().sum();
        (total > 0.0).then(|| values.iter().map(|value| value / total).collect())
    }

    fn slice_label(&mut self, at: (f64, f64), row: usize, share: f64) {
        if self.spec.labels.shown() && share > 0.0 {
            let text = self.label_text(0, row, self.value(0, row).unwrap_or(0.0), share);
            self.data_label(at, "middle", &text);
        }
    }

    /// How far from the middle a slice's label stands, in radii.
    fn label_reach(&self) -> f64 {
        match self.spec.labels.place.as_str() {
            "ctr" => 0.6,
            "inEnd" => 0.82,
            _ => 1.12,
        }
    }

    /// 3차원 원형: the near half of the edge, then the slices on top.
    fn solid_pie(&mut self, room: Area) {
        let spec = self.spec;
        self.boxed(room, &spec.plot, "none", "none");
        let Some(shares) = self.slices() else { return };
        // As the engine's: a camera 30° up, and an edge of a fifth of the radius.
        let (ratio, edge) = (0.483, 0.207);
        let inset = if spec.labels.shown() { 0.8 } else { 0.9 };
        let rx = (room.w / 2.0).min(room.h / (2.0 * ratio + edge)) * inset;
        let (ry, wall) = (rx * ratio, rx * edge);
        let (cx, cy) = (room.x + room.w / 2.0, room.y + (room.h - wall) / 2.0);
        let at = |angle: f64, by: f64| (cx + rx * by * angle.cos(), cy + ry * by * angle.sin());
        let mut start = -FRAC_PI_2;
        for (row, share) in shares.iter().enumerate() {
            let end = start + share * TAU;
            // The slice goes by the near half once; a turn from the top ends before the next.
            let (from, to) = (start.max(0.0), end.min(PI));
            if let Some(color) = self.plain_color(0, Some(row)).filter(|_| to - from > 1e-6) {
                let (a, b) = (at(from, 1.0), at(to, 1.0));
                self.out.push_str(&format!(
                    "<path d=\"M{:.2},{:.2} A{rx:.2},{ry:.2} 0 0 1 {:.2},{:.2} L{:.2},{:.2} A{rx:.2},{ry:.2} 0 0 0 {:.2},{:.2} Z\" fill=\"{}\"/>\n",
                    a.0, a.1, b.0, b.1, b.0, b.1 + wall, a.0, a.1 + wall, hex(shade(color, -0.25)),
                ));
            }
            start = end;
        }
        self.pie_slices((cx, cy), (rx, ry), -FRAC_PI_2, &shares, 0, None);
    }

    /// Slices of the parts `shares` of a turn from `start`; the first is category `first`, and the
    /// last one takes the colour `rest` when there is one.
    fn pie_slices(&mut self, (cx, cy): (f64, f64), (rx, ry): (f64, f64), start: f64, shares: &[f64], first: usize, rest: Option<Rgb>) {
        let line = self.spec.series[0].look.line.clone();
        let reach = self.label_reach();
        let mut from = start;
        let mut labels = Vec::new();
        for (place, share) in shares.iter().enumerate() {
            let sweep = share * TAU;
            if sweep <= 0.0 {
                continue;
            }
            let end = from + sweep.min(TAU - 1e-4);
            let at = |angle: f64, by: f64| (cx + rx * by * angle.cos(), cy + ry * by * angle.sin());
            let (a, b) = (at(from, 1.0), at(end, 1.0));
            let row = first + place;
            let color = match rest.filter(|_| place + 1 == shares.len()) {
                Some(color) => hex(color),
                None => {
                    labels.push((at(from + sweep / 2.0, reach), row));
                    self.series_color(0, Some(row))
                }
            };
            let stroke = self.stroke(&line, "none", 1.0);
            self.out.push_str(&format!(
                "<path d=\"M{cx:.2},{cy:.2} L{:.2},{:.2} A{rx:.2},{ry:.2} 0 {} 1 {:.2},{:.2} Z\" fill=\"{color}\" {stroke}/>\n",
                a.0, a.1, u8::from(sweep > PI), b.0, b.1,
            ));
            from += sweep;
        }
        let whole = self.slices().unwrap_or_default();
        for (at, row) in labels {
            self.slice_label(at, row, whole.get(row).copied().unwrap_or(0.0));
        }
    }

    /// 원형 대 원형 and 원형 대 가로 막대형: the last slices together, and again by themselves.
    fn two_plots(&mut self, room: Area, second: SecondPlot) {
        let spec = self.spec;
        self.boxed(room, &spec.plot, "none", "none");
        let Some(shares) = self.slices() else { return };
        let rows = shares.len();
        let cy = room.y + room.h / 2.0;
        if rows < 3 {
            let radius = room.w.min(room.h) / 2.0 * 0.95;
            return self.pie_slices((room.x + room.w / 2.0, cy), (radius, radius), -FRAC_PI_2, &shares, 0, None);
        }
        let split = if spec.split == 0 { 2 } else { spec.split }.min(rows - 1);
        let rest: f64 = shares[rows - split..].iter().sum();
        let (cx, radius) = if second == SecondPlot::Pie {
            (room.x + room.w * 0.23, (room.w * 0.46).min(room.h * 0.76) / 2.0)
        } else {
            (room.x + room.w * 0.36, (room.w * 0.5).min(room.h * 0.97) / 2.0)
        };
        // The slice of the rest looks to the right.
        let half = rest * PI;
        let mut main = shares[..rows - split].to_vec();
        main.push(rest);
        self.pie_slices((cx, cy), (radius, radius), half - TAU, &main, 0, Some(PALETTE[rows % PALETTE.len()]));
        if rest <= 0.0 {
            return;
        }
        let parts: Vec<f64> = shares[rows - split..].iter().map(|share| share / rest).collect();
        let x = room.x + room.w * 0.8;
        let (left, top, bottom) = if second == SecondPlot::Pie {
            let small = radius * 0.75;
            self.pie_slices((x, cy), (small, small), half, &parts, rows - split, None);
            (x, cy - small, cy + small)
        } else {
            let (width, height) = (room.w * 0.18, room.h * 0.955);
            let mut y = cy - height / 2.0;
            for (place, part) in parts.iter().enumerate() {
                let row = rows - split + place;
                let color = self.series_color(0, Some(row));
                let area = Area { x: x - width / 2.0, y, w: width, h: height * part };
                self.boxed(area, &Look { line: spec.series[0].look.line.clone(), ..Look::default() }, &color, "none");
                self.slice_label((x, y + area.h / 2.0), row, shares[row]);
                y += area.h;
            }
            (x - width / 2.0, cy - height / 2.0, cy + height / 2.0)
        };
        let edge = "stroke=\"#000000\" stroke-width=\"0.75\"";
        self.line((cx + radius * half.cos(), cy - radius * half.sin()), (left, top), edge);
        self.line((cx + radius * half.cos(), cy + radius * half.sin()), (left, bottom), edge);
    }

    /// The bands of values of a 표면형: from one tick of its value axis to the next.
    fn bands(&self) -> Range {
        let values = self.spec.series.iter().flat_map(|series| series.values.iter().flatten());
        let (low, high) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| (low.min(*value), high.max(*value)));
        let (low, high) = if low > high { (0.0, 1.0) } else { (low, high) };
        Range::new(&self.spec.y_axis, low, high, 5.0)
    }

    /// 표면형: a mesh over the categories and the series seen from the front and above, or 등고선
    /// seen from straight above. Each band of values has its colour; 철사 draws only lines.
    fn surface(&mut self, mut room: Area) {
        let spec = self.spec;
        let bands = self.bands();
        let ticks = bands.ticks();
        let (rows, count, solid) = (spec.categories.len().max(1), spec.series.len().max(1), spec.solid);
        let (x_letters, y_letters) = (self.label_letters(&spec.x_axis.look.font), self.label_letters(&spec.y_axis.look.font));
        let values: Vec<String> = ticks.iter().map(|tick| formatted(*tick, &spec.y_axis.format)).collect();
        let names: Vec<String> = (0..spec.series.len()).map(|index| self.series_name(index)).collect();
        let categories: Vec<String> = (0..spec.categories.len()).map(|row| self.category(row)).collect();

        if spec.y_axis.title.shown {
            let width = self.side_title(&spec.y_axis.title, room, false);
            room.x += width;
            room.w -= width;
        }
        if spec.x_axis.title.shown {
            let letters = self.label_letters(&spec.x_axis.title.look.font);
            let lines = title_lines(&spec.x_axis.title, "축 제목");
            let height = letters.size * (1.25 * lines.len() as f64 + 0.3);
            for (index, line) in lines.iter().enumerate() {
                let y = room.y + room.h - height + letters.size * (1.1 + 1.25 * index as f64);
                self.text((room.x + room.w / 2.0, y), "middle", &letters, line, 0.0);
            }
            room.h -= height;
        }
        // The values stand at the left of the mesh and the series' names along its depth; 등고선
        // have the names at the left.
        let named = spec.x_axis.shown;
        let (left_shown, left_texts, left_letters) = if solid { (spec.y_axis.shown, &values, &y_letters) } else { (named, &names, &x_letters) };
        let left_pad = if left_shown { left_letters.widest(left_texts).min(room.w * 0.35) + left_letters.size * 0.9 } else { left_letters.size * 0.4 };
        let right_pad = if solid && named { x_letters.widest(&names).min(room.w * 0.3) + x_letters.size * 0.6 } else { x_letters.size * 0.6 };
        let under_pad = if named { x_letters.size * 2.0 } else { x_letters.size * 0.4 };
        let top_pad = y_letters.size * 0.4;
        let whole = Area {
            x: room.x + left_pad, y: room.y + top_pad, w: (room.w - left_pad - right_pad).max(10.0), h: (room.h - under_pad - top_pad).max(10.0),
        };
        let deep = if solid { whole.w.min(whole.h) * 0.4 } else { 0.0 };
        let depth = (deep, deep * 0.6);
        let plot = Area { x: whole.x, y: whole.y + depth.1, w: whole.w - depth.0, h: whole.h - depth.1 };
        let field = Field { plot, depth, level: false, edge: true, rows, xs: Vec::new(), across: None, values: [self.bands(), self.bands()] };
        self.room(&field);
        if solid {
            let y_ticks: Vec<f64> = ticks.iter().map(|tick| field.value_at(false, *tick)).collect();
            self.grid(&field, &spec.y_axis, &y_ticks, false);
        }

        // The points of the grid: across the categories, back along the series, up by the value.
        let (columns, lanes) = (rows.max(2), count.max(2));
        let grid: Vec<Vec<Option<Point>>> = (0..lanes)
            .map(|lane| {
                (0..columns)
                    .map(|column| {
                        let value = self.value(lane.min(count - 1), column.min(rows - 1))?;
                        Some((column as f64 / (columns - 1) as f64, lane as f64 / (lanes - 1) as f64, value))
                    })
                    .collect()
            })
            .collect();
        let place = |(x, z, value): Point| -> (f64, f64) {
            if solid {
                (plot.x + plot.w * x + depth.0 * z, plot.y + plot.h * (1.0 - bands.at(value)) - depth.1 * z)
            } else {
                (plot.x + plot.w * x, plot.y + plot.h * (1.0 - z))
            }
        };
        let mesh = format!("stroke=\"{}\" stroke-width=\"0.5\"", hex([0x40; 3]));
        // The farthest row first, so that the nearer ones cover it.
        for lane in (0..lanes - 1).rev() {
            for column in 0..columns - 1 {
                let quad = [grid[lane][column], grid[lane][column + 1], grid[lane + 1][column + 1], grid[lane + 1][column]];
                for triangle in [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]] {
                    let Some(triangle) = triangle.into_iter().collect::<Option<Vec<Point>>>() else { continue };
                    if spec.wireframe {
                        if !solid {
                            self.contour_lines(&triangle, &ticks, &place);
                        }
                        continue;
                    }
                    for band in 0..ticks.len().saturating_sub(1) {
                        // Values beyond the axis' ends go with its first and last bands.
                        let low = if band == 0 { f64::NEG_INFINITY } else { ticks[band] };
                        let high = if band + 2 >= ticks.len() { f64::INFINITY } else { ticks[band + 1] };
                        let piece = clip(&clip(&triangle, low, true), high, false);
                        if piece.len() >= 3 {
                            let color = hex(band_color(band));
                            let points: Vec<(f64, f64)> = piece.into_iter().map(&place).collect();
                            self.filled(&points, &color, &format!("stroke=\"{color}\" stroke-width=\"0.5\" stroke-linejoin=\"round\""));
                        }
                    }
                }
                let ring: Option<Vec<Point>> = quad.into_iter().collect();
                let Some(ring) = ring.filter(|_| solid) else { continue };
                for side in 0..4 {
                    let (from, to) = (ring[side], ring[(side + 1) % 4]);
                    if spec.wireframe {
                        self.banded(from, to, &ticks, &place);
                    } else {
                        self.line(place(from), place(to), &mesh);
                    }
                }
            }
        }

        if named {
            let gap = plot.w / (columns - 1) as f64;
            let every = ((x_letters.widest(&categories) + 4.0) / gap.max(0.01)).ceil().max(1.0) as usize;
            for (column, text) in categories.iter().enumerate().step_by(every) {
                self.text((plot.x + gap * column as f64, plot.y + plot.h + x_letters.size * 1.5), "middle", &x_letters, text, 0.0);
            }
            let rise = (if solid { depth.1 } else { plot.h }) / (lanes - 1) as f64;
            let every = ((x_letters.size * 1.1) / rise.max(0.01)).ceil().max(1.0) as usize;
            for (lane, name) in names.iter().enumerate().step_by(every) {
                let z = lane as f64 / (lanes - 1) as f64;
                if solid {
                    let (x, y) = (plot.x + plot.w + depth.0 * z, plot.y + plot.h - depth.1 * z);
                    self.text((x + x_letters.size * 0.4, y + x_letters.size * 0.35), "start", &x_letters, name, 0.0);
                } else {
                    let y = plot.y + plot.h * (1.0 - z);
                    self.text((plot.x - x_letters.size * 0.6, y + x_letters.size * 0.35), "end", &x_letters, name, 0.0);
                }
            }
        }
        if solid && spec.y_axis.shown {
            let stroke = self.stroke(&spec.y_axis.look.line, &hex(GRID), 1.0);
            let tick = y_letters.size * TICK_EM;
            self.line((plot.x, plot.y), (plot.x, plot.y + plot.h), &stroke);
            for (text, at) in values.iter().zip(&ticks) {
                let y = field.value_at(false, *at);
                self.line((plot.x - tick, y), (plot.x, y), &stroke);
                self.text((plot.x - y_letters.size * 0.6, y + y_letters.size * 0.35), "end", &y_letters, text, 0.0);
            }
        }
    }

    /// 등고선 철사: where the values of a triangle of the grid cross each edge of a band, in the
    /// colour of the band above it.
    fn contour_lines(&mut self, triangle: &[Point], ticks: &[f64], place: &dyn Fn(Point) -> (f64, f64)) {
        let last = ticks.len().saturating_sub(2);
        for (band, level) in ticks.iter().enumerate() {
            let mut ends = Vec::new();
            for (index, from) in triangle.iter().enumerate() {
                let to = triangle[(index + 1) % triangle.len()];
                if (from.2 < *level) != (to.2 < *level) {
                    ends.push(place(between(*from, to, (level - from.2) / (to.2 - from.2))));
                }
            }
            if let [from, to] = ends.as_slice() {
                let color = hex(band_color(band.min(last)));
                self.line(*from, *to, &format!("stroke=\"{color}\" stroke-width=\"1.5\""));
            }
        }
    }

    /// A line of the 3차원 철사 mesh, each piece in the colour of its band.
    fn banded(&mut self, from: Point, to: Point, ticks: &[f64], place: &dyn Fn(Point) -> (f64, f64)) {
        let mut cuts: Vec<f64> =
            ticks.iter().filter(|level| (from.2 < **level) != (to.2 < **level)).map(|level| (level - from.2) / (to.2 - from.2)).collect();
        cuts.sort_by(f64::total_cmp);
        cuts.insert(0, 0.0);
        cuts.push(1.0);
        for pair in cuts.windows(2) {
            let middle = between(from, to, (pair[0] + pair[1]) / 2.0).2;
            let stroke = format!("stroke=\"{}\" stroke-width=\"1.25\"", hex(band_color(band_of(middle, ticks))));
            self.line(place(between(from, to, pair[0])), place(between(from, to, pair[1])), &stroke);
        }
    }
}

/// A point of a 표면형's grid: its share across the categories and back along the series, and
/// its value.
type Point = (f64, f64, f64);

fn between(from: Point, to: Point, share: f64) -> Point {
    (from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share, from.2 + (to.2 - from.2) * share)
}

/// What of a flat piece of the grid lies at or above `level`, or at or below it.
fn clip(piece: &[Point], level: f64, above: bool) -> Vec<Point> {
    let inside = |point: &Point| if above { point.2 >= level } else { point.2 <= level };
    let mut kept = Vec::new();
    for (index, point) in piece.iter().enumerate() {
        let next = piece[(index + 1) % piece.len()];
        if inside(point) {
            kept.push(*point);
        }
        if inside(point) != inside(&next) {
            kept.push(between(*point, next, (level - point.2) / (next.2 - point.2)));
        }
    }
    kept
}

/// The colour of band `index` of a 표면형.
fn band_color(index: usize) -> Rgb {
    PALETTE[index % PALETTE.len()]
}

/// The band of `value` among the edges `ticks`; what is beyond them goes with the first or last.
fn band_of(value: f64, ticks: &[f64]) -> usize {
    let bands = ticks.len().saturating_sub(1).max(1);
    ticks.iter().skip(1).take(bands - 1).filter(|level| value >= **level).count()
}

fn title_lines(title: &ChartTitle, auto: &str) -> Vec<String> {
    let text = if title.text.is_empty() { auto } else { &title.text };
    text.split('\n').map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart_spec::{ChartSeries, ChartTable, ErrorBars, Trend};

    fn chart(kind: ChartKind, count: usize) -> ChartSpec {
        let mut spec = ChartSpec::new(ChartKind::Column);
        spec.categories = vec!["1".into(), "2".into(), "3".into(), "4".into()];
        spec.series = (0..count)
            .map(|index| ChartSeries {
                name: format!("계열 {index}"),
                values: [4.0, 2.5, 3.5, 4.5].iter().map(|value| Some(value + index as f64)).collect(),
                ..ChartSeries::default()
            })
            .collect();
        spec.set_kind(kind);
        spec
    }

    fn shown(spec: &ChartSpec) -> String {
        let svg = draw(spec, 10.0, 20.0, 430.0, 250.0);
        assert!(!svg.contains("NaN") && !svg.contains("inf"), "{svg}");
        svg
    }

    #[test]
    fn every_kind_is_drawn() {
        use ChartKind::{Area, Bar, Bubble, Column, Combo, Line, Pie, Stock};
        for (kind, count, solid, second) in [
            (Column, 2, true, SecondPlot::None), (Bar, 2, true, SecondPlot::None), (Line, 2, true, SecondPlot::None), (Area, 2, true, SecondPlot::None),
            (Pie, 1, true, SecondPlot::None), (Pie, 1, false, SecondPlot::Pie), (Pie, 1, false, SecondPlot::Bar), (Bubble, 2, false, SecondPlot::None),
            (Stock, 3, false, SecondPlot::None), (Stock, 4, false, SecondPlot::None), (Combo, 3, false, SecondPlot::None),
        ] {
            let mut spec = chart(kind, count);
            (spec.solid, spec.second_plot) = (solid, second);
            (spec.labels.value, spec.labels.category) = (true, true);
            (spec.x_axis.title.shown, spec.y_axis.title.shown) = (!kind.round(), !kind.round());
            let svg = shown(&spec);
            assert!(svg.contains("차트 제목") || svg.contains("계열 0"), "{kind:?}");
            assert_eq!(svg.contains("축 제목"), !kind.round(), "{kind:?}");
            assert!(svg.contains(&hex(PALETTE[0])), "{kind:?}: {svg}");
            assert!(needs_this(&spec), "{kind:?}");
            let part = spec.write(None).unwrap();
            assert!(painted(&part, 0.0, 0.0, 300.0, 200.0).is_some(), "{kind:?}");
        }
    }

    #[test]
    fn plain_charts_stay_with_the_engine() {
        for kind in [ChartKind::Column, ChartKind::Pie, ChartKind::Radar, ChartKind::Stock, ChartKind::Combo] {
            assert!(!needs_this(&chart(kind, 3)), "{kind:?}");
        }
        let mut solid = chart(ChartKind::Column, 2);
        solid.solid = true;
        assert!(!needs_this(&solid));
    }

    #[test]
    fn the_second_axis_the_table_and_the_marks_are_drawn() {
        let mut spec = chart(ChartKind::Combo, 2);
        spec.series[1].second = true;
        spec.series[1].values = vec![Some(500.0); 4];
        spec.second_axis = ChartAxis { shown: true, ..ChartAxis::default() };
        assert!(shown(&spec).contains(">600<"));
        spec.table = ChartTable { shown: true, keys: true };
        // Four cells of the table, and the axis.
        assert_eq!(shown(&spec).matches(">500<").count(), 5);
        spec.series[0].trend = Some(Trend { equation: true, square: true, ..Trend::default() });
        spec.series[0].errors = Some(ErrorBars::default());
        let svg = shown(&spec);
        assert!(svg.contains("y = ") && svg.contains("R² = "), "{svg}");
    }

    #[test]
    fn a_surface_is_banded_by_its_values() {
        for (solid, wireframe) in [(true, false), (true, true), (false, false), (false, true)] {
            let mut spec = chart(ChartKind::Surface, 3);
            (spec.solid, spec.wireframe) = (solid, wireframe);
            (spec.x_axis.title.shown, spec.y_axis.title.shown) = (true, true);
            assert!(needs_this(&spec));
            let svg = shown(&spec);
            // The legend names the bands, 2 to 3 and on.
            assert!(svg.contains(">2-3<") && svg.contains("축 제목"), "{solid} {wireframe}: {svg}");
            assert!(svg.contains(&hex(band_color(2))), "{solid} {wireframe}");
            // 철사 fills nothing but the legend's signs.
            assert_eq!(svg.contains("fill-opacity") || svg.contains("stroke-linejoin=\"round\""), !wireframe, "{solid} {wireframe}");
            let part = spec.write(None).unwrap();
            assert!(painted(&part, 0.0, 0.0, 300.0, 200.0).is_some());
        }
        let piece = clip(&[(0.0, 0.0, 0.0), (1.0, 0.0, 2.0), (0.0, 1.0, 2.0)], 1.0, true);
        assert_eq!(piece, [(0.5, 0.0, 1.0), (1.0, 0.0, 2.0), (0.0, 1.0, 2.0), (0.0, 0.5, 1.0)]);
        assert_eq!((band_of(-5.0, &[0.0, 1.0, 2.0]), band_of(1.5, &[0.0, 1.0, 2.0]), band_of(9.0, &[0.0, 1.0, 2.0])), (0, 1, 1));
    }

    #[test]
    fn the_volume_stands_under_the_prices() {
        let mut spec = chart(ChartKind::Stock, 5);
        spec.volume = true;
        spec.series[0].values = vec![Some(1000.0); 4];
        spec.second_axis = ChartAxis { shown: true, ..ChartAxis::default() };
        assert!(needs_this(&spec));
        let svg = shown(&spec);
        // The bars' axis reaches the volume, the second one only the prices.
        assert!(svg.contains(">1200<") && svg.contains(">10<") && !svg.contains(">1400<"), "{svg}");
        let part = spec.write(None).unwrap();
        assert!(painted(&part, 0.0, 0.0, 300.0, 200.0).is_some());
    }

    #[test]
    fn numbers_follow_their_format() {
        assert_eq!(formatted(1234.5, "#,##0.0"), "1,234.5");
        assert_eq!(formatted(0.25, "0%"), "25%");
        assert_eq!(formatted(-3.0, "#,##0\"원\""), "-3원");
        assert_eq!(formatted(0.1 + 0.2, ""), "0.3");
    }
}
