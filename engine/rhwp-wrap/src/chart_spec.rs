//! What a chart shows and how, in the wrapper's own types; the engine reads and writes the part.
use ::rhwp::ooxml_chart::spec as engine;

use crate::mirror::Mirror;

pub type Rgb = [u8; 3];

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Paint {
    /// As the chart's own colours have it.
    #[default]
    Auto,
    None,
    Solid(Rgb),
    /// From the first colour to the second, at an angle in degrees (0 right, 90 down).
    Gradient(Rgb, Rgb, f64),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stroke {
    pub paint: Paint,
    /// In points; 0 for the usual width.
    pub width: f64,
    /// A place in [`DASHES`].
    pub dash: u8,
}

/// Line kinds: 실선, 점선, 파선, 일점 쇄선, 긴 파선.
pub const DASHES: [&str; 5] = ["solid", "sysDot", "dash", "dashDot", "lgDash"];

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Font {
    /// Empty for the chart's own.
    pub name: String,
    /// In points; 0 for the chart's own.
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
    pub color: Option<Rgb>,
}

/// 채우기, 선 and 글자 of one element.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Look {
    pub fill: Paint,
    pub line: Stroke,
    pub font: Font,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartKind {
    #[default]
    Column,
    Bar,
    Line,
    Pie,
    Doughnut,
    Area,
    Scatter,
    Radar,
    /// 거품형: each point has a size besides its two numbers.
    Bubble,
    /// 주식형: three series are 고가, 저가, 종가; four have 시가 before them. With
    /// [`ChartSpec::volume`] a 거래량 series comes first.
    Stock,
    /// 혼합형: each series is drawn as its [`Mark`] says.
    Combo,
    /// 표면형: the series are the rows of a grid of heights over the categories, coloured by
    /// value bands; [`ChartSpec::solid`] for the 3차원 mesh, else 등고선 seen from above.
    Surface,
    /// A mixture the list has not: its data and looks change, its kind only by choosing another.
    Other,
}

impl ChartKind {
    /// Drawn round, without axes.
    pub fn round(self) -> bool {
        matches!(self, Self::Pie | Self::Doughnut)
    }

    /// A series is a line whose colour is the line's.
    pub fn lined(self) -> bool {
        matches!(self, Self::Line | Self::Scatter | Self::Radar | Self::Stock)
    }

    /// Has a 3차원 form.
    pub fn has_solid(self) -> bool {
        matches!(self, Self::Column | Self::Bar | Self::Line | Self::Pie | Self::Area | Self::Surface)
    }

    /// Its first column holds numbers, not names.
    pub fn measured(self) -> bool {
        matches!(self, Self::Scatter | Self::Bubble)
    }

    pub fn stacks(self) -> bool {
        matches!(self, Self::Column | Self::Bar | Self::Line | Self::Area)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stacking {
    #[default]
    None,
    Stacked,
    Percent,
}

/// How one series of a 혼합형 is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mark {
    #[default]
    Column,
    Line,
    Area,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrendKind {
    #[default]
    Linear,
    Exponential,
    Logarithmic,
    /// Its 차수, 2 to 6.
    Polynomial(u8),
    Power,
    /// Its 구간, 2 or more.
    Moving(u8),
}

/// 추세선.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Trend {
    pub kind: TrendKind,
    /// 예측: how far it goes on after the last and before the first point, in categories.
    pub forward: f64,
    pub backward: f64,
    /// 수식 and R-제곱 값을 차트에 표시.
    pub equation: bool,
    pub square: bool,
    pub line: Stroke,
}

/// How long the 오차 막대 are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ErrorAmount {
    /// 고정값.
    Fixed(f64),
    /// 백분율 of each value.
    Percent(f64),
    /// So many 표준 편차 about the mean.
    Deviation(f64),
    /// 표준 오차.
    Standard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ErrorSide {
    #[default]
    Both,
    Minus,
    Plus,
}

/// 오차 막대. Bars whose lengths are stored point by point stay in the file and are not read here.
#[derive(Debug, Clone, PartialEq)]
pub struct ErrorBars {
    pub amount: ErrorAmount,
    pub side: ErrorSide,
    /// 끝 스타일: a short line across the ends.
    pub cap: bool,
    pub line: Stroke,
}

impl Default for ErrorBars {
    fn default() -> Self {
        Self { amount: ErrorAmount::Percent(5.0), side: ErrorSide::Both, cap: true, line: Stroke::default() }
    }
}

/// 데이터 표 under the chart, with or without 범례 표지.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChartTable {
    pub shown: bool,
    pub keys: bool,
}

/// The second plot of 원형 대 원형 and 원형 대 가로 막대형.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SecondPlot {
    #[default]
    None,
    Pie,
    Bar,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChartSeries {
    /// Its place among the stored series; `None` for a new one.
    pub source: Option<usize>,
    pub name: String,
    /// One per category; `None` for an empty cell.
    pub values: Vec<Option<f64>>,
    /// `fill` is the series' colour, whether it is drawn as a surface or a line.
    pub look: Look,
    /// The colours of single points (the slices of a 원형).
    pub points: Vec<Paint>,
    /// 거품 크기, one per category; empty for other kinds.
    pub sizes: Vec<Option<f64>>,
    /// How a 혼합형 draws it, and whether by the 보조 축.
    pub drawn: Mark,
    pub second: bool,
    /// 추세선 and 세로 오차 막대.
    pub trend: Option<Trend>,
    pub errors: Option<ErrorBars>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChartTitle {
    pub shown: bool,
    /// Empty for the title the chart makes by itself.
    pub text: String,
    pub look: Look,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChartAxis {
    pub shown: bool,
    pub title: ChartTitle,
    /// 주 눈금선 and 보조 눈금선.
    pub grid: bool,
    pub minor_grid: bool,
    pub grid_look: Look,
    /// The axis line and the axis labels' letters.
    pub look: Look,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub unit: Option<f64>,
    /// 표시 형식; empty for the data's own.
    pub format: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LegendPlace {
    #[default]
    Right,
    Left,
    Top,
    Bottom,
    Corner,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChartLabels {
    pub value: bool,
    pub percent: bool,
    pub category: bool,
    pub series: bool,
    /// `ctr`, `inEnd`, `inBase`, `outEnd`, `t`, `b`, `l`, `r`, `bestFit`; empty for the kind's own.
    pub place: String,
    pub format: String,
    pub look: Look,
}

impl ChartLabels {
    pub fn shown(&self) -> bool {
        self.value || self.percent || self.category || self.series
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChartSpec {
    pub kind: ChartKind,
    /// 3차원, of the kinds [`ChartKind::has_solid`] names.
    pub solid: bool,
    /// Of a 원형, and how many of its last slices it shows (0 for the usual two).
    pub second_plot: SecondPlot,
    pub split: usize,
    /// 철사: a 표면형 of lines only.
    pub wireframe: bool,
    /// A 주식형 whose first series is 거래량, drawn as bars by the main axis; the prices go by
    /// the 보조 축.
    pub volume: bool,
    pub table: ChartTable,
    /// 보조 값 축 of a 혼합형.
    pub second_axis: ChartAxis,
    pub stacking: Stacking,
    /// 표식, of 꺾은선, 분산형 and 방사형.
    pub markers: bool,
    /// 분산형's points are joined.
    pub lines: bool,
    pub smooth: bool,
    /// 채워진 방사형.
    pub filled: bool,
    /// 간격 너비 between bar groups and 겹치기 within one, in percent of a bar.
    pub gap: i32,
    pub overlap: i32,
    /// 도넛 구멍 크기 in percent.
    pub hole: i32,
    /// 항목; the x values of a 분산형.
    pub categories: Vec<String>,
    pub series: Vec<ChartSeries>,
    pub title: ChartTitle,
    pub x_axis: ChartAxis,
    pub y_axis: ChartAxis,
    pub legend: Option<LegendPlace>,
    pub legend_look: Look,
    pub labels: ChartLabels,
    /// 차트 영역; its font is the whole chart's.
    pub area: Look,
    /// 그림 영역.
    pub plot: Look,
}

impl ChartSpec {
    pub(crate) fn read(xml: &[u8]) -> Option<Self> {
        crate::chart_part::read(xml)
    }

    /// A chart of `kind` with a title, a legend and value grid lines, without data.
    pub fn new(kind: ChartKind) -> Self {
        let mut spec: Self = engine::ChartSpec::new(ChartKind::Column.mirror()).mirror();
        spec.set_kind(kind);
        spec
    }

    /// Another kind for the same data. Axes come and go with the kind, and what the new kind has
    /// not (3차원, the second plot) is left behind.
    pub fn set_kind(&mut self, kind: ChartKind) {
        let mut plain = self.stored();
        plain.set_kind(kind.mirror());
        let mut made: Self = plain.mirror();
        made.keep_own(self);
        made.kind = kind;
        made.solid = self.solid && kind.has_solid();
        made.wireframe = self.wireframe && kind == ChartKind::Surface;
        made.volume = self.volume && kind == ChartKind::Stock;
        if kind != ChartKind::Pie {
            made.second_plot = SecondPlot::None;
        }
        if kind == ChartKind::Surface {
            // A surface is coloured by its values: it neither stacks nor has labels.
            made.stacking = Stacking::None;
            made.labels = ChartLabels::default();
        }
        if kind != self.kind {
            made.labels.place.clear();
        }
        let count = made.series.len();
        for (index, (series, old)) in made.series.iter_mut().zip(&self.series).enumerate() {
            series.trend = old.trend.clone();
            series.errors = old.errors.clone();
            if kind == ChartKind::Bubble {
                let usual = || old.values.iter().map(|value| value.map(f64::abs)).collect();
                series.sizes = if old.sizes.len() == old.values.len() { old.sizes.clone() } else { usual() };
            }
            if kind == ChartKind::Combo {
                let last = count > 1 && index + 1 == count;
                (series.drawn, series.second) = match self.kind {
                    ChartKind::Combo => (old.drawn, old.second),
                    _ => (if last { Mark::Line } else { Mark::Column }, false),
                };
            }
        }
        *self = made;
    }

    /// Takes what the engine's plain chart has not from `other`, but for its series.
    fn keep_own(&mut self, other: &Self) {
        self.kind = other.kind;
        self.solid = other.solid;
        self.second_plot = other.second_plot;
        self.split = other.split;
        self.wireframe = other.wireframe;
        self.volume = other.volume;
        self.table = other.table;
        self.second_axis = other.second_axis.clone();
    }

    /// Whether it can be drawn and stored.
    pub fn valid(&self) -> bool {
        let rows = self.categories.len();
        let sized = |series: &ChartSeries| series.sizes.len() == rows && series.sizes.iter().flatten().all(|size| size.is_finite());
        let second = &self.second_axis;
        self.stored().valid()
            && (self.kind != ChartKind::Bubble || self.series.iter().all(sized))
            && second.min.zip(second.max).is_none_or(|(min, max)| min < max)
            && second.unit.is_none_or(|unit| unit > 0.0)
            && (!self.volume || (self.kind == ChartKind::Stock && self.series.len() >= 2))
    }

    /// 행/열 전환: rows become series and series rows; the new series take the chart's own colours.
    pub fn transposed(&self) -> Self {
        let mut made: Self = self.stored().transposed().mirror();
        made.keep_own(self);
        let count = made.series.len();
        for (row, series) in made.series.iter_mut().enumerate() {
            match self.kind {
                ChartKind::Bubble => series.sizes = self.series.iter().map(|old| old.sizes.get(row).copied().flatten()).collect(),
                ChartKind::Combo if count > 1 && row + 1 == count => series.drawn = Mark::Line,
                _ => {}
            }
        }
        made
    }

    /// Whether a 추세선, 오차 막대 or 데이터 표 goes with this kind.
    pub fn takes_trends(&self) -> bool {
        self.takes_errors() && (self.stacking == Stacking::None || self.kind == ChartKind::Combo)
    }

    pub fn takes_errors(&self) -> bool {
        let round = self.kind.round() || matches!(self.kind, ChartKind::Radar | ChartKind::Surface | ChartKind::Other);
        !self.solid && !round
    }

    pub fn takes_table(&self) -> bool {
        use ChartKind::{Area, Bar, Column, Combo, Line, Stock};
        matches!(self.kind, Column | Bar | Line | Area | Stock | Combo)
    }

    /// The chart part for this, on top of `stored` (the part it was read from), or a new one.
    pub(crate) fn write(&self, stored: Option<&[u8]>) -> Option<Vec<u8>> {
        crate::chart_part::write(self, stored)
    }

    /// The engine's plain chart of the same data and looks.
    pub(crate) fn stored(&self) -> engine::ChartSpec {
        self.clone().mirror()
    }
}

/// The most series and categories a chart takes.
pub const MAX_SERIES: usize = engine::MAX_SERIES;
pub const MAX_ROWS: usize = engine::MAX_ROWS;

macro_rules! mirror_struct {
    ($name:ident { $($field:ident),* }) => {
        impl Mirror<engine::$name> for $name {
            fn mirror(self) -> engine::$name {
                engine::$name { $($field: self.$field.mirror()),* }
            }
        }
        impl Mirror<$name> for engine::$name {
            fn mirror(self) -> $name {
                $name { $($field: self.$field.mirror()),* }
            }
        }
    };
}

/// A struct that has more than the engine's: what that does not know is left out, and comes back
/// empty.
macro_rules! mirror_part {
    ($name:ident { $($field:ident),* }) => {
        impl Mirror<engine::$name> for $name {
            fn mirror(self) -> engine::$name {
                engine::$name { $($field: self.$field.mirror()),* }
            }
        }
        impl Mirror<$name> for engine::$name {
            fn mirror(self) -> $name {
                $name { $($field: self.$field.mirror(),)* ..$name::default() }
            }
        }
    };
}

macro_rules! mirror_enum {
    ($name:ident { $($variant:ident),* }) => {
        impl Mirror<engine::$name> for $name {
            fn mirror(self) -> engine::$name {
                match self { $(Self::$variant => engine::$name::$variant),* }
            }
        }
        impl Mirror<$name> for engine::$name {
            fn mirror(self) -> $name {
                match self { $(Self::$variant => $name::$variant),* }
            }
        }
    };
}

mirror_struct!(Stroke { paint, width, dash });
mirror_struct!(Font { name, size, bold, italic, color });
mirror_struct!(Look { fill, line, font });
mirror_part!(ChartSeries { source, name, values, look, points });
mirror_struct!(ChartTitle { shown, text, look });
mirror_struct!(ChartAxis { shown, title, grid, minor_grid, grid_look, look, min, max, unit, format });
mirror_struct!(ChartLabels { value, percent, category, series, place, format, look });
mirror_part!(ChartSpec { kind, stacking, markers, lines, smooth, filled, gap, overlap, hole, categories, series, title, x_axis, y_axis, legend, legend_look, labels, area, plot });
mirror_enum!(Stacking { None, Stacked, Percent });
mirror_enum!(LegendPlace { Right, Left, Top, Bottom, Corner });

impl Mirror<engine::ChartKind> for ChartKind {
    /// The engine's plain kind that keeps the same data and looks.
    fn mirror(self) -> engine::ChartKind {
        match self {
            Self::Column | Self::Combo => engine::ChartKind::Column,
            Self::Bar => engine::ChartKind::Bar,
            Self::Line | Self::Stock => engine::ChartKind::Line,
            Self::Pie => engine::ChartKind::Pie,
            Self::Doughnut => engine::ChartKind::Doughnut,
            Self::Area | Self::Bubble | Self::Surface => engine::ChartKind::Area,
            Self::Scatter => engine::ChartKind::Scatter,
            Self::Radar => engine::ChartKind::Radar,
            Self::Other => engine::ChartKind::Other,
        }
    }
}

impl Mirror<ChartKind> for engine::ChartKind {
    fn mirror(self) -> ChartKind {
        match self {
            Self::Column => ChartKind::Column,
            Self::Bar => ChartKind::Bar,
            Self::Line => ChartKind::Line,
            Self::Pie => ChartKind::Pie,
            Self::Doughnut => ChartKind::Doughnut,
            Self::Area => ChartKind::Area,
            Self::Scatter => ChartKind::Scatter,
            Self::Radar => ChartKind::Radar,
            Self::Other => ChartKind::Other,
        }
    }
}

impl Mirror<engine::Paint> for Paint {
    fn mirror(self) -> engine::Paint {
        match self {
            Self::Auto => engine::Paint::Auto,
            Self::None => engine::Paint::None,
            Self::Solid(color) => engine::Paint::Solid(color),
            Self::Gradient(from, to, angle) => engine::Paint::Gradient(from, to, angle),
        }
    }
}

impl Mirror<Paint> for engine::Paint {
    fn mirror(self) -> Paint {
        match self {
            Self::Auto => Paint::Auto,
            Self::None => Paint::None,
            Self::Solid(color) => Paint::Solid(color),
            Self::Gradient(from, to, angle) => Paint::Gradient(from, to, angle),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chart_keeps_everything_on_its_way_through_the_engine() {
        for kind in [ChartKind::Column, ChartKind::Pie, ChartKind::Scatter] {
            let mut spec = ChartSpec::new(kind);
            spec.categories = vec!["하나".into(), "둘".into()];
            spec.series = vec![ChartSeries {
                name: "값".into(),
                values: vec![Some(1.5), None],
                points: vec![Paint::Gradient([1, 2, 3], [4, 5, 6], 45.0)],
                ..ChartSeries::default()
            }];
            spec.legend = Some(LegendPlace::Corner);
            let back: ChartSpec = spec.stored().mirror();
            assert_eq!(back, spec);
            assert!(spec.valid());
            assert_eq!(spec.transposed().series.len(), 2);
        }
    }

    #[test]
    fn a_kind_brings_what_it_needs_and_drops_what_it_has_not() {
        let mut spec = ChartSpec::new(ChartKind::Column);
        spec.categories = vec!["하나".into(), "둘".into()];
        spec.series = (0..2).map(|index| ChartSeries {
            name: format!("계열 {index}"), values: vec![Some(-3.0), Some(4.0)], ..ChartSeries::default()
        }).collect();
        spec.solid = true;
        spec.table.shown = true;
        spec.set_kind(ChartKind::Bubble);
        assert!(!spec.solid && spec.table.shown && spec.valid());
        assert_eq!(spec.series[0].sizes, [Some(3.0), Some(4.0)]);
        spec.set_kind(ChartKind::Combo);
        assert_eq!((spec.series[0].drawn, spec.series[1].drawn), (Mark::Column, Mark::Line));
        spec.series[1].second = true;
        spec.set_kind(ChartKind::Combo);
        assert!(spec.series[1].second && spec.takes_table());
        spec.set_kind(ChartKind::Pie);
        assert!(!spec.series[1].second && !spec.takes_trends());
    }

    #[test]
    fn a_surface_and_the_volume_go_with_their_kinds() {
        let mut spec = ChartSpec::new(ChartKind::Column);
        spec.categories = vec!["하나".into(), "둘".into()];
        spec.series = (0..3).map(|index| ChartSeries {
            name: format!("계열 {index}"), values: vec![Some(1.0), Some(2.0)], ..ChartSeries::default()
        }).collect();
        (spec.stacking, spec.labels.value, spec.solid) = (Stacking::Stacked, true, true);
        spec.set_kind(ChartKind::Surface);
        assert!(spec.solid && spec.stacking == Stacking::None && !spec.labels.shown() && !spec.takes_errors() && !spec.takes_table());
        spec.wireframe = true;
        spec.set_kind(ChartKind::Stock);
        assert!(!spec.wireframe && !spec.solid);
        spec.volume = true;
        assert!(spec.valid());
        spec.set_kind(ChartKind::Stock);
        assert!(spec.volume);
        spec.series.truncate(1);
        assert!(!spec.valid());
        spec.set_kind(ChartKind::Line);
        assert!(!spec.volume && spec.valid());
    }

    #[test]
    fn the_line_kinds_are_the_engines() {
        assert_eq!(DASHES, engine::DASHES);
    }
}
