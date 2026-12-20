//! 차트 종류, 레이아웃, 색 and 스타일 that the chart dialog and commands offer, and the elements of a
//! chart whose 서식 changes one by one. The colours and styles are Jueony's own.
use jueony_editor_native::chart_spec::{
    ChartAxis, ChartKind, ChartSeries, ChartSpec, Font, LegendPlace, Look, Mark, Paint, Rgb, SecondPlot, Stacking, Stroke,
};

/// What sets a row of 차트 종류 apart from the others of its kind.
#[derive(Clone, Copy, PartialEq)]
enum Own {
    Flat,
    /// 3차원.
    Solid,
    Second(SecondPlot),
    /// 혼합형, its lines by the 보조 축 or not.
    Mixed(bool),
    /// 주식형 of so many series, the first of them 거래량 or not.
    Stock(usize, bool),
    /// 표면형: 3차원 or 등고선, and 철사 or not.
    Surface(bool, bool),
}

/// A row of 차트 종류: its name and what it makes of a chart.
pub(crate) struct KindChoice {
    pub(crate) name: &'static str,
    kind: ChartKind,
    stacking: Stacking,
    markers: bool,
    /// Joined points of a 분산형, or a filled 방사형.
    joined: bool,
    smooth: bool,
    own: Own,
}

const fn row(name: &'static str, kind: ChartKind, stacking: Stacking) -> KindChoice {
    KindChoice { name, kind, stacking, markers: false, joined: false, smooth: false, own: Own::Flat }
}

const fn solid(name: &'static str, kind: ChartKind, stacking: Stacking) -> KindChoice {
    KindChoice { own: Own::Solid, ..row(name, kind, stacking) }
}

const fn own(name: &'static str, kind: ChartKind, own: Own) -> KindChoice {
    KindChoice { own, ..row(name, kind, Stacking::None) }
}

const fn drawn(name: &'static str, kind: ChartKind, markers: bool, joined: bool, smooth: bool) -> KindChoice {
    KindChoice { name, kind, stacking: Stacking::None, markers, joined, smooth, own: Own::Flat }
}

pub(crate) const KINDS: [KindChoice; 47] = [
    row("묶은 세로 막대형", ChartKind::Column, Stacking::None),
    row("누적 세로 막대형", ChartKind::Column, Stacking::Stacked),
    row("100% 기준 누적 세로 막대형", ChartKind::Column, Stacking::Percent),
    solid("3차원 묶은 세로 막대형", ChartKind::Column, Stacking::None),
    solid("3차원 누적 세로 막대형", ChartKind::Column, Stacking::Stacked),
    solid("3차원 100% 기준 누적 세로 막대형", ChartKind::Column, Stacking::Percent),
    row("묶은 가로 막대형", ChartKind::Bar, Stacking::None),
    row("누적 가로 막대형", ChartKind::Bar, Stacking::Stacked),
    row("100% 기준 누적 가로 막대형", ChartKind::Bar, Stacking::Percent),
    solid("3차원 묶은 가로 막대형", ChartKind::Bar, Stacking::None),
    solid("3차원 누적 가로 막대형", ChartKind::Bar, Stacking::Stacked),
    solid("3차원 100% 기준 누적 가로 막대형", ChartKind::Bar, Stacking::Percent),
    row("꺾은선형", ChartKind::Line, Stacking::None),
    drawn("표식이 있는 꺾은선형", ChartKind::Line, true, false, false),
    drawn("곡선이 있는 꺾은선형", ChartKind::Line, false, false, true),
    row("누적 꺾은선형", ChartKind::Line, Stacking::Stacked),
    row("100% 기준 누적 꺾은선형", ChartKind::Line, Stacking::Percent),
    solid("3차원 꺾은선형", ChartKind::Line, Stacking::None),
    row("원형", ChartKind::Pie, Stacking::None),
    own("원형 대 원형", ChartKind::Pie, Own::Second(SecondPlot::Pie)),
    own("원형 대 가로 막대형", ChartKind::Pie, Own::Second(SecondPlot::Bar)),
    solid("3차원 원형", ChartKind::Pie, Stacking::None),
    row("도넛형", ChartKind::Doughnut, Stacking::None),
    row("영역형", ChartKind::Area, Stacking::None),
    row("누적 영역형", ChartKind::Area, Stacking::Stacked),
    row("100% 기준 누적 영역형", ChartKind::Area, Stacking::Percent),
    solid("3차원 영역형", ChartKind::Area, Stacking::None),
    solid("3차원 누적 영역형", ChartKind::Area, Stacking::Stacked),
    solid("3차원 100% 기준 누적 영역형", ChartKind::Area, Stacking::Percent),
    own("혼합형(막대와 꺾은선)", ChartKind::Combo, Own::Mixed(false)),
    own("혼합형(막대와 보조 축 꺾은선)", ChartKind::Combo, Own::Mixed(true)),
    drawn("표식만 있는 분산형", ChartKind::Scatter, true, false, false),
    drawn("직선 및 표식이 있는 분산형", ChartKind::Scatter, true, true, false),
    drawn("곡선 및 표식이 있는 분산형", ChartKind::Scatter, true, true, true),
    drawn("직선이 있는 분산형", ChartKind::Scatter, false, true, false),
    own("거품형", ChartKind::Bubble, Own::Flat),
    own("주식형(고가-저가-종가)", ChartKind::Stock, Own::Stock(3, false)),
    own("주식형(시가-고가-저가-종가)", ChartKind::Stock, Own::Stock(4, false)),
    own("주식형(거래량-고가-저가-종가)", ChartKind::Stock, Own::Stock(4, true)),
    own("주식형(거래량-시가-고가-저가-종가)", ChartKind::Stock, Own::Stock(5, true)),
    own("3차원 표면형", ChartKind::Surface, Own::Surface(true, false)),
    own("3차원 표면형 철사", ChartKind::Surface, Own::Surface(true, true)),
    own("표면형 등고선", ChartKind::Surface, Own::Surface(false, false)),
    own("등고선 철사", ChartKind::Surface, Own::Surface(false, true)),
    row("방사형", ChartKind::Radar, Stacking::None),
    drawn("표식이 있는 방사형", ChartKind::Radar, true, false, false),
    drawn("채워진 방사형", ChartKind::Radar, false, true, false),
];

/// The row of [`KINDS`] `spec` is; none for a kind the list does not have.
pub(crate) fn kind_of(spec: &ChartSpec) -> Option<usize> {
    let same = |choice: &KindChoice| match choice.own {
        Own::Flat => !spec.solid && spec.second_plot == SecondPlot::None,
        Own::Solid => spec.solid,
        Own::Second(second) => spec.second_plot == second,
        Own::Mixed(second) => spec.series.iter().any(|series| series.second) == second,
        Own::Stock(count, volume) => {
            let prices = |count: usize, volume: bool| count.saturating_sub(usize::from(volume));
            spec.volume == volume && (prices(spec.series.len(), spec.volume) >= 4) == (prices(count, volume) >= 4)
        }
        Own::Surface(solid, wireframe) => (spec.solid, spec.wireframe) == (solid, wireframe),
    };
    KINDS.iter().position(|choice| {
        choice.kind == spec.kind && same(choice) && (!spec.kind.stacks() || choice.stacking == spec.stacking) && match spec.kind {
            ChartKind::Line => spec.solid || spec.stacking != Stacking::None || (choice.markers, choice.smooth) == (spec.markers && !spec.smooth, spec.smooth),
            ChartKind::Scatter => (choice.markers, choice.joined, choice.smooth) == (spec.markers || !spec.lines, spec.lines, spec.lines && spec.smooth),
            ChartKind::Radar => (choice.markers, choice.joined) == (spec.markers && !spec.filled, spec.filled),
            _ => true,
        }
    }).or_else(|| KINDS.iter().position(|choice| choice.kind == spec.kind))
}

/// Gives a 주식형 its 거래량 (when `volume`), 시가, 고가, 저가 and 종가, `count` series in all: what
/// is missing is made from what is there.
fn fit_stock(spec: &mut ChartSpec, count: usize, volume: bool) -> Result<(), &'static str> {
    let mut list = spec.series.clone();
    let was = (spec.kind == ChartKind::Stock).then_some(spec.volume);
    let prices = count - usize::from(volume);
    // 거래량 is the first series: the one the chart has, or the first of more than the prices.
    let mut traded = if was == Some(true) && !list.is_empty() { Some(list.remove(0)) } else { None };
    if volume && traded.is_none() && list.len() > prices {
        traded = Some(list.remove(0));
    }
    if was.is_some() && prices == 3 && list.len() == 4 {
        list.remove(0);
    }
    if list.len() > prices {
        return Err(match (prices, volume) {
            (4, true) => "이 주식형에는 거래량, 시가, 고가, 저가, 종가의 계열 5개가 필요합니다. 데이터에서 나머지 계열을 지우세요.",
            (_, true) => "이 주식형에는 거래량, 고가, 저가, 종가의 계열 4개가 필요합니다. 데이터에서 나머지 계열을 지우세요.",
            (4, false) => "이 주식형에는 시가, 고가, 저가, 종가의 계열 4개가 필요합니다. 데이터에서 나머지 계열을 지우세요.",
            _ => "이 주식형에는 고가, 저가, 종가의 계열 3개가 필요합니다. 데이터에서 나머지 계열을 지우세요.",
        });
    }
    while list.len() < prices {
        let missing = prices - list.len();
        let have = list.clone();
        let row = |row: usize| have.iter().filter_map(move |series| series.values.get(row).copied().flatten());
        let rows = 0..spec.categories.len();
        let (at, name, values): (usize, &str, Vec<Option<f64>>) = match (prices, missing) {
            // 시가 is where the day before closed.
            (4, 1) => (0, "시가", rows.map(|at| have.last()?.values.get(at.saturating_sub(1)).copied().flatten()).collect()),
            (_, 1) | (4, 2) => (have.len().saturating_sub(1), "저가", rows.map(|at| row(at).reduce(f64::min)).collect()),
            _ => (0, "고가", rows.map(|at| row(at).reduce(f64::max)).collect()),
        };
        list.insert(at, series(name, values));
    }
    if volume {
        // Without one, the 거래량 stands for how far 종가 is from nothing.
        let made = || {
            let close: Vec<Option<f64>> =
                list.last().map(|close| close.values.iter().map(|value| value.map(f64::abs)).collect()).unwrap_or_default();
            series("거래량", close)
        };
        let traded = traded.unwrap_or_else(made);
        list.insert(0, traded);
    }
    spec.series = list;
    Ok(())
}

/// Makes `spec` the kind of row `index`; why not, when its series do not suit it.
pub(crate) fn apply_kind(spec: &mut ChartSpec, index: usize) -> Result<(), &'static str> {
    let Some(choice) = KINDS.get(index) else { return Ok(()) };
    match choice.own {
        Own::Stock(count, volume) => fit_stock(spec, count, volume)?,
        Own::Mixed(_) if spec.series.len() < 2 => return Err("혼합형에는 계열이 2개 이상 필요합니다."),
        _ => {}
    }
    let was = spec.kind;
    spec.set_kind(choice.kind);
    spec.solid = matches!(choice.own, Own::Solid | Own::Surface(true, _));
    spec.wireframe = matches!(choice.own, Own::Surface(_, true));
    spec.volume = matches!(choice.own, Own::Stock(_, true));
    spec.second_plot = if let Own::Second(second) = choice.own { second } else { SecondPlot::None };
    if let Own::Mixed(second) = choice.own {
        for series in &mut spec.series {
            series.second = second && series.drawn == Mark::Line;
        }
    }
    set_second_axis(spec);
    if (was == ChartKind::Stock) != (choice.kind == ChartKind::Stock) {
        // A 주식형 shows its lines from 고가 to 저가, not those of its series.
        let paint = if choice.kind == ChartKind::Stock { Paint::None } else { Paint::Auto };
        for series in &mut spec.series {
            series.look.line.paint = paint.clone();
        }
    }
    spec.stacking = choice.stacking;
    spec.markers = choice.markers || choice.kind == ChartKind::Combo;
    spec.smooth = choice.smooth;
    spec.lines = choice.kind == ChartKind::Scatter && choice.joined;
    spec.filled = choice.kind == ChartKind::Radar && choice.joined;
    if choice.kind.measured() && spec.categories.iter().any(|text| text.trim().parse::<f64>().is_err()) {
        // 분산형 and 거품형 take numbers along the bottom.
        spec.categories = (1..=spec.categories.len()).map(|row| row.to_string()).collect();
    }
    Ok(())
}

pub(crate) fn has_second_axis(spec: &ChartSpec) -> bool {
    match spec.kind {
        ChartKind::Combo => spec.series.iter().any(|series| series.second),
        ChartKind::Stock => spec.volume,
        _ => false,
    }
}

/// The 보조 값 축 comes with the first series drawn by it, and goes with the last; the prices of a
/// 주식형 with 거래량 go by it.
pub(crate) fn set_second_axis(spec: &mut ChartSpec) {
    if !has_second_axis(spec) {
        spec.second_axis = ChartAxis::default();
    } else if !spec.second_axis.shown {
        spec.second_axis = ChartAxis { shown: true, ..ChartAxis::default() };
    }
}

/// The data a new chart opens with.
pub(crate) fn new_chart() -> ChartSpec {
    let rows: [&[f64]; 3] = [&[4.0, 2.6, 3.4, 4.8], &[2.4, 4.2, 1.8, 2.8], &[2.0, 2.2, 3.0, 4.6]];
    let mut spec = ChartSpec::new(ChartKind::Column);
    spec.categories = (1..=4).map(|row| format!("항목 {row}")).collect();
    spec.series = rows.iter().enumerate().map(|(index, values)| series(&format!("계열 {}", index + 1), values.iter().map(|value| Some(*value)).collect())).collect();
    spec
}

fn series(name: &str, values: Vec<Option<f64>>) -> ChartSeries {
    ChartSeries { name: name.to_owned(), values, ..ChartSeries::default() }
}

/// A number as people type it in a table: 1,234, 12.5%, (300), 1,200원.
pub(crate) fn typed_number(text: &str) -> Option<f64> {
    let text = text.trim();
    let (text, negative) = match text.strip_prefix('(').and_then(|text| text.strip_suffix(')')) {
        Some(text) => (text, true),
        None => (text, false),
    };
    let plain: String = text.chars().filter(|ch| !matches!(ch, ',' | ' ' | '\u{a0}')).collect();
    let plain = plain.trim_start_matches(['₩', '$', '+', '△', '▲']);
    let minus = text.trim_start().starts_with('△');
    let end = plain.find(|ch: char| !(ch.is_ascii_digit() || matches!(ch, '.' | '-' | 'e' | 'E'))).unwrap_or(plain.len());
    let (digits, unit) = plain.split_at(end);
    // 1월 or 2분기 is a name.
    const UNITS: [&str; 19] = [
        "", "%", "원", "명", "개", "건", "점", "대", "배", "천원", "만원", "억원", "달러", "kg", "g", "km", "m", "cm", "mm",
    ];
    if !UNITS.contains(&unit) {
        return None;
    }
    let value: f64 = digits.parse().ok().filter(|value: &f64| value.is_finite())?;
    let value = if unit.starts_with('%') { value / 100.0 } else { value };
    Some(if negative || minus { -value } else { value })
}

/// A chart of the cells `rows`: a first row of names and a first column of 항목, where they are
/// not numbers. `None` without a number.
pub(crate) fn chart_of_cells(rows: &[Vec<String>]) -> Option<ChartSpec> {
    let width = rows.iter().map(Vec::len).max()?;
    let cell = |row: usize, column: usize| rows.get(row).and_then(|cells| cells.get(column)).map_or("", |text| text.trim());
    let number = |row: usize, column: usize| typed_number(cell(row, column));
    let named_columns = rows.len() > 1
        && ((width > 1 && cell(0, 0).is_empty()) || (1.min(width - 1)..width).all(|column| number(0, column).is_none()));
    let top = usize::from(named_columns);
    let named_rows = width > 1 && ((top..rows.len()).any(|row| !cell(row, 0).is_empty() && number(row, 0).is_none()) || (named_columns && cell(0, 0).is_empty()));
    let left = usize::from(named_rows);
    if top >= rows.len() || left >= width {
        return None;
    }
    let mut spec = ChartSpec::new(ChartKind::Column);
    spec.categories = (top..rows.len()).map(|row| {
        if named_rows && !cell(row, 0).is_empty() { cell(row, 0).to_owned() } else { format!("항목 {}", row - top + 1) }
    }).collect();
    spec.series = (left..width).map(|column| {
        let name = if named_columns && !cell(0, column).is_empty() { cell(0, column).to_owned() } else { format!("계열 {}", column - left + 1) };
        series(&name, (top..rows.len()).map(|row| number(row, column)).collect())
    }).filter(|series| series.values.iter().any(Option::is_some)).collect();
    (!spec.series.is_empty() && spec.valid()).then_some(spec)
}

/// 레이아웃: what is shown and where.
pub(crate) const LAYOUTS: [&str; 8] = [
    "제목, 오른쪽 범례", "제목, 아래쪽 범례", "제목, 위쪽 범례, 값", "제목과 축 제목, 오른쪽 범례", "축 제목, 아래쪽 범례", "제목과 값만", "범례만",
    "차트만",
];

pub(crate) fn apply_layout(spec: &mut ChartSpec, index: usize) {
    let (title, legend, labels, axes, grid) = match index {
        0 => (true, Some(LegendPlace::Right), false, false, true),
        1 => (true, Some(LegendPlace::Bottom), false, false, true),
        2 => (true, Some(LegendPlace::Top), true, false, false),
        3 => (true, Some(LegendPlace::Right), false, true, true),
        4 => (false, Some(LegendPlace::Bottom), false, true, true),
        5 => (true, None, true, false, false),
        6 => (false, Some(LegendPlace::Right), false, false, true),
        _ => (false, None, false, false, false),
    };
    spec.title.shown = title;
    spec.legend = legend;
    let round = spec.kind.round();
    // A 표면형 shows its values by colour.
    let labels = labels && spec.kind != ChartKind::Surface;
    (spec.labels.value, spec.labels.percent) = (labels && !round, labels && round);
    (spec.labels.category, spec.labels.series) = (false, false);
    if !round {
        spec.x_axis.title.shown = axes;
        spec.y_axis.title.shown = axes;
        spec.second_axis.title.shown = axes && has_second_axis(spec);
        (spec.x_axis.shown, spec.y_axis.shown) = (true, index != 5);
        (spec.y_axis.grid, spec.y_axis.minor_grid) = (grid, false);
        (spec.x_axis.grid, spec.x_axis.minor_grid) = (false, false);
    }
}

const fn rgb(value: u32) -> Rgb {
    [(value >> 16) as u8, (value >> 8) as u8, value as u8]
}

/// 색: the first is the chart's own colours.
pub(crate) const COLOUR_SETS: [(&str, [Rgb; 6]); 9] = [
    ("기본", [rgb(0x6183D7), rgb(0xFF813B), rgb(0xB0B0B0), rgb(0xFCD801), rgb(0x27A172), rgb(0x5B9BD5)]),
    ("바다", [rgb(0x0B4F6C), rgb(0x1F8A9E), rgb(0x5CBFC2), rgb(0xA3D9D3), rgb(0x2D6CA2), rgb(0x8AB6D6)]),
    ("숲", [rgb(0x2F5D3A), rgb(0x5B8C4A), rgb(0x98B85C), rgb(0xD3C869), rgb(0x8A6A3B), rgb(0xC39A5B)]),
    ("노을", [rgb(0x7A2E4D), rgb(0xC2453F), rgb(0xE97E3C), rgb(0xF5B64A), rgb(0x9C5A7C), rgb(0xF2D388)]),
    ("들꽃", [rgb(0x6C5BA8), rgb(0xC76B98), rgb(0xE8A64C), rgb(0x64A38B), rgb(0x9AA5D9), rgb(0xD9869A)]),
    ("먹", [rgb(0x262626), rgb(0x595959), rgb(0x8C8C8C), rgb(0xBFBFBF), rgb(0x404040), rgb(0xA6A6A6)]),
    ("파랑 단계", [rgb(0x17375E), rgb(0x2A5C94), rgb(0x4A86C5), rgb(0x86B2DE), rgb(0xB9D3EC), rgb(0x3A70AE)]),
    ("초록 단계", [rgb(0x1C4A35), rgb(0x2E7553), rgb(0x55A37C), rgb(0x8FC7AC), rgb(0xC0E0D1), rgb(0x418C68)]),
    ("사탕", [rgb(0xE4572E), rgb(0x17A398), rgb(0xFFC914), rgb(0x2E86DE), rgb(0x9B5DE5), rgb(0x76B041)]),
];

pub(crate) fn apply_colours(spec: &mut ChartSpec, index: usize) {
    let Some((_, colours)) = COLOUR_SETS.get(index) else { return };
    let paint = |at: usize| if index == 0 { Paint::Auto } else { Paint::Solid(colours[at % colours.len()]) };
    let rows = spec.categories.len();
    let round = spec.kind.round();
    for (at, series) in spec.series.iter_mut().enumerate() {
        series.look.fill = if round { Paint::Auto } else { paint(at) };
        series.points = if round && index != 0 { (0..rows).map(paint).collect() } else { vec![Paint::Auto; series.points.len()] };
    }
}

/// 스타일: the ground, lines and letters around the data.
pub(crate) const STYLES: [&str; 8] = ["기본", "깔끔하게", "회색 바탕", "어두운 바탕", "종이", "점선 눈금", "옅은 파랑", "굵은 글자"];

pub(crate) fn apply_style(spec: &mut ChartSpec, index: usize) {
    struct Style {
        area: Paint,
        edge: Paint,
        plot: Paint,
        grid: Stroke,
        axis: Stroke,
        ink: Option<Rgb>,
        bold: bool,
    }
    let line = |color: u32, width: f64, dash: u8| Stroke { paint: Paint::Solid(rgb(color)), width, dash };
    let plain = Style {
        area: Paint::Auto, edge: Paint::Auto, plot: Paint::Auto, grid: Stroke::default(), axis: Stroke::default(), ink: None, bold: false,
    };
    let style = match index {
        1 => Style { edge: Paint::None, grid: line(0xE3E3E3, 0.75, 0), axis: line(0xBDBDBD, 0.75, 0), ink: Some(rgb(0x404040)), ..plain },
        2 => Style { area: Paint::Solid(rgb(0xF0F0F0)), edge: Paint::None, plot: Paint::Solid(rgb(0xFFFFFF)), grid: line(0xD9D9D9, 0.75, 0), ..plain },
        3 => Style {
            area: Paint::Solid(rgb(0x2B2F36)), edge: Paint::None, plot: Paint::Solid(rgb(0x2B2F36)), grid: line(0x555B66, 0.75, 0),
            axis: line(0x8A909C, 0.75, 0), ink: Some(rgb(0xF2F2F2)), ..plain
        },
        4 => Style {
            area: Paint::Solid(rgb(0xFBF6EA)), edge: line(0xD8C9A3, 1.0, 0).paint, plot: Paint::None, grid: line(0xE2D6B8, 0.75, 0),
            axis: line(0xA08F62, 0.75, 0), ink: Some(rgb(0x4B4130)), ..plain
        },
        5 => Style { grid: line(0xA6A6A6, 0.75, 2), axis: line(0x595959, 1.0, 0), ..plain },
        6 => Style {
            area: Paint::Gradient(rgb(0xFFFFFF), rgb(0xDCE8F6), 90.0), edge: line(0xB4C9E4, 1.0, 0).paint, plot: Paint::None,
            grid: line(0xC5D5EA, 0.75, 0), axis: line(0x7F9CC0, 0.75, 0), ink: Some(rgb(0x24405F)), ..plain
        },
        7 => Style { grid: line(0xD0D0D0, 0.75, 0), axis: line(0x262626, 1.5, 0), ink: Some(rgb(0x1A1A1A)), bold: true, ..plain },
        _ => plain,
    };
    spec.area.fill = style.area;
    spec.area.line = Stroke { paint: style.edge, ..Stroke::default() };
    spec.area.font.color = style.ink;
    spec.plot.fill = style.plot;
    spec.plot.line = Stroke::default();
    spec.title.look.font.bold = style.bold;
    spec.title.look.font.color = None;
    let second = has_second_axis(spec).then_some(&mut spec.second_axis);
    for axis in [&mut spec.x_axis, &mut spec.y_axis].into_iter().chain(second) {
        axis.grid_look.line = style.grid.clone();
        axis.look.line = style.axis.clone();
        axis.look.font.color = None;
        axis.title.look.font.bold = style.bold;
        axis.title.look.font.color = None;
    }
    spec.legend_look = Look { font: Font { color: None, ..spec.legend_look.font.clone() }, ..Look::default() };
}

/// 요소 고르기: a part of the chart with a 서식 of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Element {
    Area,
    Plot,
    Title,
    Legend,
    XAxis,
    YAxis,
    SecondAxis,
    SecondTitle,
    XTitle,
    YTitle,
    XGrid,
    YGrid,
    Labels,
    Series(usize),
    Trend(usize),
    Errors(usize),
    /// A slice of a 원형, or of the ring of one series.
    Point(usize, usize),
}

/// The parts `spec` shows, named as the list shows them.
pub(crate) fn elements(spec: &ChartSpec) -> Vec<(Element, String)> {
    let mut list = vec![(Element::Area, "차트 영역".to_owned()), (Element::Plot, "그림 영역".to_owned())];
    let mut add = |shown: bool, element: Element, name: &str| {
        if shown {
            list.push((element, name.to_owned()));
        }
    };
    let axes = !spec.kind.round();
    add(spec.title.shown, Element::Title, "차트 제목");
    add(spec.legend.is_some(), Element::Legend, "범례");
    add(axes && spec.x_axis.shown, Element::XAxis, "항목 축");
    add(axes && spec.y_axis.shown, Element::YAxis, "값 축");
    add(axes && spec.x_axis.title.shown, Element::XTitle, "항목 축 제목");
    add(axes && spec.y_axis.title.shown, Element::YTitle, "값 축 제목");
    let second = has_second_axis(spec) && spec.second_axis.shown;
    add(second, Element::SecondAxis, "보조 값 축");
    add(second && spec.second_axis.title.shown, Element::SecondTitle, "보조 값 축 제목");
    add(axes && spec.y_axis.grid, Element::YGrid, "값 축 주 눈금선");
    add(axes && spec.x_axis.grid, Element::XGrid, "항목 축 주 눈금선");
    add(spec.labels.shown(), Element::Labels, "데이터 레이블");
    for (index, series) in spec.series.iter().enumerate() {
        list.push((Element::Series(index), format!("계열 \"{}\"", series.name)));
        if series.trend.is_some() && spec.takes_trends() {
            list.push((Element::Trend(index), format!("계열 \"{}\" 추세선", series.name)));
        }
        if series.errors.is_some() && spec.takes_errors() {
            list.push((Element::Errors(index), format!("계열 \"{}\" 오차 막대", series.name)));
        }
    }
    if spec.kind.round() {
        let rings = if spec.kind == ChartKind::Pie { 1 } else { spec.series.len() };
        for ring in 0..rings {
            for (row, name) in spec.categories.iter().enumerate().take(50) {
                let name = if rings > 1 { format!("조각 \"{}\" ({})", name, spec.series[ring].name) } else { format!("조각 \"{name}\"") };
                list.push((Element::Point(ring, row), name));
            }
        }
    }
    list
}

impl Element {
    pub(crate) fn has_fill(self) -> bool {
        !matches!(self, Self::XAxis | Self::YAxis | Self::SecondAxis | Self::XGrid | Self::YGrid | Self::Trend(_) | Self::Errors(_))
    }

    pub(crate) fn has_line(self) -> bool {
        !matches!(self, Self::Point(..))
    }

    pub(crate) fn has_font(self) -> bool {
        !matches!(self, Self::Plot | Self::XGrid | Self::YGrid | Self::Series(_) | Self::Trend(_) | Self::Errors(_) | Self::Point(..))
    }

    pub(crate) fn axis(self, spec: &mut ChartSpec) -> Option<&mut ChartAxis> {
        match self {
            Self::XAxis => Some(&mut spec.x_axis),
            Self::YAxis => Some(&mut spec.y_axis),
            Self::SecondAxis => Some(&mut spec.second_axis),
            _ => None,
        }
    }

    pub(crate) fn look(self, spec: &ChartSpec) -> Look {
        let only = |line: Option<&Stroke>| Look { line: line.cloned().unwrap_or_default(), ..Look::default() };
        match self {
            Self::SecondAxis => spec.second_axis.look.clone(),
            Self::SecondTitle => spec.second_axis.title.look.clone(),
            Self::Trend(index) => only(spec.series.get(index).and_then(|series| series.trend.as_ref()).map(|trend| &trend.line)),
            Self::Errors(index) => only(spec.series.get(index).and_then(|series| series.errors.as_ref()).map(|errors| &errors.line)),
            Self::Area => spec.area.clone(),
            Self::Plot => spec.plot.clone(),
            Self::Title => spec.title.look.clone(),
            Self::Legend => spec.legend_look.clone(),
            Self::XAxis => spec.x_axis.look.clone(),
            Self::YAxis => spec.y_axis.look.clone(),
            Self::XTitle => spec.x_axis.title.look.clone(),
            Self::YTitle => spec.y_axis.title.look.clone(),
            Self::XGrid => spec.x_axis.grid_look.clone(),
            Self::YGrid => spec.y_axis.grid_look.clone(),
            Self::Labels => spec.labels.look.clone(),
            Self::Series(index) => spec.series.get(index).map(|series| series.look.clone()).unwrap_or_default(),
            Self::Point(ring, row) => Look {
                fill: spec.series.get(ring).and_then(|series| series.points.get(row)).cloned().unwrap_or_default(), ..Look::default()
            },
        }
    }

    pub(crate) fn set_look(self, spec: &mut ChartSpec, look: Look) {
        let place = match self {
            Self::SecondAxis => &mut spec.second_axis.look,
            Self::SecondTitle => &mut spec.second_axis.title.look,
            Self::Trend(index) => {
                if let Some(trend) = spec.series.get_mut(index).and_then(|series| series.trend.as_mut()) {
                    trend.line = look.line;
                }
                return;
            }
            Self::Errors(index) => {
                if let Some(errors) = spec.series.get_mut(index).and_then(|series| series.errors.as_mut()) {
                    errors.line = look.line;
                }
                return;
            }
            Self::Area => &mut spec.area,
            Self::Plot => &mut spec.plot,
            Self::Title => &mut spec.title.look,
            Self::Legend => &mut spec.legend_look,
            Self::XAxis => &mut spec.x_axis.look,
            Self::YAxis => &mut spec.y_axis.look,
            Self::XTitle => &mut spec.x_axis.title.look,
            Self::YTitle => &mut spec.y_axis.title.look,
            Self::XGrid => &mut spec.x_axis.grid_look,
            Self::YGrid => &mut spec.y_axis.grid_look,
            Self::Labels => &mut spec.labels.look,
            Self::Series(index) => match spec.series.get_mut(index) {
                Some(series) => &mut series.look,
                None => return,
            },
            Self::Point(ring, row) => {
                if let Some(series) = spec.series.get_mut(ring) {
                    if series.points.len() <= row {
                        series.points.resize(row + 1, Paint::Auto);
                    }
                    series.points[row] = look.fill;
                }
                return;
            }
        };
        *place = look;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_become_names_and_numbers() {
        let rows = |rows: &[&[&str]]| rows.iter().map(|row| row.iter().map(|text| (*text).to_owned()).collect()).collect::<Vec<Vec<String>>>();
        let spec = chart_of_cells(&rows(&[&["", "서울", "부산"], &["1월", "1,200", "30%"], &["2월", "(15)", ""]])).unwrap();
        assert_eq!(spec.categories, ["1월", "2월"]);
        assert_eq!(spec.series[0].values, [Some(1200.0), Some(-15.0)]);
        assert_eq!((spec.series[1].name.as_str(), spec.series[1].values.as_slice()), ("부산", &[Some(0.3), None][..]));
        assert!(chart_of_cells(&rows(&[&["가", "나"]])).is_none());
    }

    #[test]
    fn every_kind_is_found_again() {
        for index in 0..KINDS.len() {
            let mut spec = new_chart();
            apply_kind(&mut spec, index).unwrap();
            assert_eq!(kind_of(&spec), Some(index), "{}", KINDS[index].name);
            assert!(spec.valid(), "{}", KINDS[index].name);
        }
    }

    #[test]
    fn a_stock_chart_gets_the_series_it_needs() {
        let index = |name: &str| KINDS.iter().position(|choice| choice.name.contains(name)).unwrap();
        let mut spec = new_chart();
        spec.series.truncate(1);
        apply_kind(&mut spec, index("시가-고가-저가-종가")).unwrap();
        let names: Vec<&str> = spec.series.iter().map(|series| series.name.as_str()).collect();
        assert_eq!(names, ["시가", "고가", "저가", "계열 1"]);
        assert_eq!(spec.series[0].values[1], spec.series[3].values[0]);
        apply_kind(&mut spec, index("(고가-저가-종가")).unwrap();
        assert_eq!((spec.series.len(), spec.series[0].name.as_str()), (3, "고가"));
        let mut spec = new_chart();
        for _ in 0..2 {
            let more = spec.series[0].clone();
            spec.series.push(more);
        }
        assert!(apply_kind(&mut spec, index("시가-고가")).is_err());
        assert_eq!((spec.kind, spec.series.len()), (ChartKind::Column, 5));
    }

    #[test]
    fn the_volume_comes_first_and_goes_with_its_kind() {
        let index = |name: &str| KINDS.iter().position(|choice| choice.name == name).unwrap();
        let mut spec = new_chart();
        apply_kind(&mut spec, index("주식형(거래량-시가-고가-저가-종가)")).unwrap();
        let names: Vec<&str> = spec.series.iter().map(|series| series.name.as_str()).collect();
        assert_eq!(names, ["거래량", "시가", "계열 1", "계열 2", "계열 3"]);
        assert_eq!(spec.series[0].values[0], spec.series[4].values[0].map(f64::abs));
        assert!(spec.volume && spec.second_axis.shown && elements(&spec).iter().any(|(element, _)| *element == Element::SecondAxis));
        apply_kind(&mut spec, index("주식형(거래량-고가-저가-종가)")).unwrap();
        let names: Vec<&str> = spec.series.iter().map(|series| series.name.as_str()).collect();
        assert_eq!(names, ["거래량", "계열 1", "계열 2", "계열 3"]);
        apply_kind(&mut spec, index("주식형(고가-저가-종가)")).unwrap();
        assert!(!spec.volume && spec.series.len() == 3 && !spec.second_axis.shown);
        // Five series of their own: the first is the volume.
        let mut spec = new_chart();
        spec.series.extend(spec.series[..2].to_vec());
        apply_kind(&mut spec, index("주식형(거래량-시가-고가-저가-종가)")).unwrap();
        assert_eq!((spec.series.len(), spec.series[0].name.as_str()), (5, "계열 1"));
        spec.series.push(spec.series[1].clone());
        assert!(apply_kind(&mut spec, index("주식형(거래량-시가-고가-저가-종가)")).is_err());
        assert_eq!(spec.series.len(), 6);
    }

    #[test]
    fn a_surface_has_no_labels_and_its_own_forms() {
        let mut spec = new_chart();
        apply_layout(&mut spec, 2);
        for name in ["3차원 표면형", "3차원 표면형 철사", "표면형 등고선", "등고선 철사"] {
            let index = KINDS.iter().position(|choice| choice.name == name).unwrap();
            apply_kind(&mut spec, index).unwrap();
            assert_eq!(kind_of(&spec), Some(index), "{name}");
            assert!(!spec.labels.shown() && spec.valid(), "{name}");
        }
        apply_layout(&mut spec, 2);
        assert!(!spec.labels.shown());
    }

    #[test]
    fn the_second_axis_comes_and_goes_with_its_series() {
        let mut spec = new_chart();
        let mixed = KINDS.iter().position(|choice| choice.own == Own::Mixed(true)).unwrap();
        apply_kind(&mut spec, mixed).unwrap();
        assert!(spec.second_axis.shown && elements(&spec).iter().any(|(element, _)| *element == Element::SecondAxis));
        apply_kind(&mut spec, mixed - 1).unwrap();
        assert!(!spec.second_axis.shown && !has_second_axis(&spec));
        apply_kind(&mut spec, 0).unwrap();
        assert_eq!(kind_of(&spec), Some(0));
    }
}
