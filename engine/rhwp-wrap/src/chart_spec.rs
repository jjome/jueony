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
    /// Three-dimensional, stock, bubble, mixed or of-pie: its data and looks change, its kind
    /// only by choosing another.
    Other,
}

impl ChartKind {
    /// Drawn round, without axes.
    pub fn round(self) -> bool {
        matches!(self, Self::Pie | Self::Doughnut)
    }

    /// A series is a line whose colour is the line's.
    pub fn lined(self) -> bool {
        matches!(self, Self::Line | Self::Scatter | Self::Radar)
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
        engine::ChartSpec::read(xml).map(Mirror::mirror)
    }

    /// A chart of `kind` with a title, a legend and value grid lines, without data.
    pub fn new(kind: ChartKind) -> Self {
        engine::ChartSpec::new(kind.mirror()).mirror()
    }

    /// Another kind for the same data. Axes come and go with the kind.
    pub fn set_kind(&mut self, kind: ChartKind) {
        let mut spec = self.stored();
        spec.set_kind(kind.mirror());
        *self = spec.mirror();
    }

    /// Whether it can be drawn and stored.
    pub fn valid(&self) -> bool {
        self.stored().valid()
    }

    /// 행/열 전환: rows become series and series rows; the new series take the chart's own colours.
    pub fn transposed(&self) -> Self {
        self.stored().transposed().mirror()
    }

    /// The chart part for this, on top of `stored` (the part it was read from), or a new one.
    pub(crate) fn write(&self, stored: Option<&[u8]>) -> Option<Vec<u8>> {
        self.stored().write(stored)
    }

    fn stored(&self) -> engine::ChartSpec {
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
mirror_struct!(ChartSeries { source, name, values, look, points });
mirror_struct!(ChartTitle { shown, text, look });
mirror_struct!(ChartAxis { shown, title, grid, minor_grid, grid_look, look, min, max, unit, format });
mirror_struct!(ChartLabels { value, percent, category, series, place, format, look });
mirror_struct!(ChartSpec { kind, stacking, markers, lines, smooth, filled, gap, overlap, hole, categories, series, title, x_axis, y_axis, legend, legend_look, labels, area, plot });
mirror_enum!(ChartKind { Column, Bar, Line, Pie, Doughnut, Area, Scatter, Radar, Other });
mirror_enum!(Stacking { None, Stacked, Percent });
mirror_enum!(LegendPlace { Right, Left, Top, Bottom, Corner });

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
    fn the_line_kinds_are_the_engines() {
        assert_eq!(DASHES, engine::DASHES);
    }
}
