//! Reads and writes the chart parts the engine's plain chart does not know: 3차원, 거품형, 주식형
//! (with 거래량 or without), 표면형, 혼합형 and 원형 대 원형, and 추세선, 오차 막대 and 데이터 표 on
//! any kind.
//!
//! The engine edits a plain chart of the same data and looks; what makes the chart its own kind is
//! taken off before and put back after. A 혼합형 is edited as one plain chart for each way its
//! series are drawn. What no edit touches stays as stored.
use ::rhwp::ooxml_chart::spec as engine;
use ::rhwp::ooxml_chart::xml::{Item, Node, Tree};

use crate::chart_spec::{
    ChartKind, ChartSeries, ChartSpec, ChartTable, ErrorAmount, ErrorBars, ErrorSide, Mark, Paint, SecondPlot, Stacking, Stroke, Trend,
    TrendKind, DASHES,
};
use crate::mirror::Mirror;

const CHART: &[&str] = &[
    "title", "autoTitleDeleted", "pivotFmts", "view3D", "floor", "sideWall", "backWall", "plotArea", "legend", "plotVisOnly", "dispBlanksAs",
    "extLst",
];
const GROUP: &[&str] = &[
    "wireframe", "ofPieType", "barDir", "scatterStyle", "radarStyle", "grouping", "varyColors", "ser", "bandFmts", "dLbls", "dropLines",
    "hiLowLines", "upDownBars",
    "gapWidth", "gapDepth", "overlap", "shape", "splitType", "splitPos", "custSplit", "secondPieSize", "serLines", "marker", "smooth", "bubble3D",
    "bubbleScale", "showNegBubbles", "sizeRepresents", "firstSliceAng", "holeSize", "axId", "extLst",
];
const SERIES: &[&str] = &[
    "idx", "order", "tx", "spPr", "invertIfNegative", "pictureOptions", "marker", "explosion", "dPt", "dLbls", "trendline", "errBars", "cat",
    "val", "xVal", "yVal", "smooth", "shape", "bubbleSize", "bubble3D", "extLst",
];
const AXIS: &[&str] = &[
    "axId", "scaling", "delete", "axPos", "majorGridlines", "minorGridlines", "title", "numFmt", "majorTickMark", "minorTickMark", "tickLblPos",
    "spPr", "txPr", "crossAx", "crosses", "crossesAt", "auto", "lblAlgn", "lblOffset", "tickLblSkip", "tickMarkSkip", "noMultiLvlLbl",
    "crossBetween", "majorUnit", "minorUnit", "dispUnits", "extLst",
];
/// What a category axis has and a value axis has not.
const CATEGORY_ONLY: [&str; 9] = [
    "auto", "lblAlgn", "lblOffset", "tickLblSkip", "tickMarkSkip", "noMultiLvlLbl", "baseTimeUnit", "majorTimeUnit", "minorTimeUnit",
];
const TABLE: &[&str] = &["showHorzBorder", "showVertBorder", "showOutline", "showKeys", "spPr", "txPr"];
const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
/// The numbers of the axes added here: the depth axis, and the second category and value axes.
const SERIES_AXIS: &str = "185877094";
const SECOND_AXES: [&str; 2] = ["553805048", "185877095"];

/// What a chart of one group is besides its plain form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shape {
    kind: ChartKind,
    solid: bool,
    second: SecondPlot,
}

impl Shape {
    fn plain(self) -> bool {
        !self.solid && self.second == SecondPlot::None && !matches!(self.kind, ChartKind::Stock | ChartKind::Bubble | ChartKind::Surface)
    }

    /// It has a depth axis and a camera: 3차원, and every 표면형.
    fn deep(self) -> bool {
        self.solid || self.kind == ChartKind::Surface
    }

    /// The name of its group in the part.
    fn group(self) -> &'static str {
        match (self.kind, self.solid) {
            (ChartKind::Pie, _) if self.second != SecondPlot::None => "ofPieChart",
            (ChartKind::Surface, true) => "surface3DChart",
            (ChartKind::Surface, false) => "surfaceChart",
            (ChartKind::Column | ChartKind::Bar, true) => "bar3DChart",
            (ChartKind::Line, true) => "line3DChart",
            (ChartKind::Area, true) => "area3DChart",
            (ChartKind::Pie, true) => "pie3DChart",
            (ChartKind::Stock, _) => "stockChart",
            (ChartKind::Bubble, _) => "bubbleChart",
            (kind, _) => plain_group(kind),
        }
    }
}

/// The group of the plain chart the engine edits in place of `kind`.
fn plain_group(kind: ChartKind) -> &'static str {
    match kind {
        ChartKind::Line | ChartKind::Stock => "lineChart",
        ChartKind::Pie => "pieChart",
        ChartKind::Doughnut => "doughnutChart",
        ChartKind::Area | ChartKind::Bubble | ChartKind::Surface => "areaChart",
        ChartKind::Scatter => "scatterChart",
        ChartKind::Radar => "radarChart",
        ChartKind::Column | ChartKind::Bar | ChartKind::Combo | ChartKind::Other => "barChart",
    }
}

#[derive(Clone, Copy)]
enum Form {
    /// The engine's own.
    Plain,
    Shaped(Shape),
    Mixed,
    /// A 주식형 with 거래량: a bar group of one series and a stockChart.
    Volume,
    /// A mixture that is only kept.
    Unknown,
}

fn is_group(node: &Node) -> bool {
    node.local().ends_with("Chart")
}

fn is_axis(node: &Node) -> bool {
    matches!(node.local(), "catAx" | "dateAx" | "valAx" | "serAx")
}

fn plot_of(root: &Node) -> Option<&Node> {
    root.at(&["chart", "plotArea"])
}

fn plot_mut(root: &mut Node) -> Option<&mut Node> {
    root.child_mut("chart")?.child_mut("plotArea")
}

fn group_mut(plot: &mut Node) -> Option<&mut Node> {
    plot.nodes_mut().find(|node| is_group(node))
}

fn series_nodes(group: &Node) -> impl Iterator<Item = &Node> {
    group.nodes().filter(|node| node.local() == "ser")
}

fn series_mut(group: &mut Node) -> impl Iterator<Item = &mut Node> {
    group.nodes_mut().filter(|node| node.local() == "ser")
}

fn mark_of(group: &Node) -> Option<Mark> {
    match group.local() {
        "barChart" if group.val("barDir").as_deref() != Some("bar") => Some(Mark::Column),
        "lineChart" => Some(Mark::Line),
        "areaChart" => Some(Mark::Area),
        _ => None,
    }
}

fn form_of(plot: &Node) -> Form {
    let groups: Vec<&Node> = plot.nodes().filter(|node| is_group(node)).collect();
    let traded = |group: &&Node| mark_of(group) == Some(Mark::Column) && series_nodes(group).count() == 1;
    if groups.len() == 2 && groups.iter().any(|group| group.local() == "stockChart") && groups.iter().any(traded) {
        return Form::Volume;
    }
    if groups.len() != 1 {
        let mixed = !groups.is_empty() && groups.iter().all(|group| mark_of(group).is_some());
        return if mixed { Form::Mixed } else { Form::Unknown };
    }
    let only = groups[0];
    let shape = |kind: ChartKind, solid: bool| Form::Shaped(Shape { kind, solid, second: SecondPlot::None });
    match only.local() {
        "bar3DChart" => shape(if only.val("barDir").as_deref() == Some("bar") { ChartKind::Bar } else { ChartKind::Column }, true),
        "line3DChart" => shape(ChartKind::Line, true),
        "area3DChart" => shape(ChartKind::Area, true),
        "pie3DChart" => shape(ChartKind::Pie, true),
        "surface3DChart" => shape(ChartKind::Surface, true),
        "surfaceChart" => shape(ChartKind::Surface, false),
        "stockChart" => shape(ChartKind::Stock, false),
        "bubbleChart" => shape(ChartKind::Bubble, false),
        "ofPieChart" => Form::Shaped(Shape {
            kind: ChartKind::Pie,
            solid: false,
            second: if only.val("ofPieType").as_deref() == Some("bar") { SecondPlot::Bar } else { SecondPlot::Pie },
        }),
        "barChart" | "lineChart" | "pieChart" | "doughnutChart" | "areaChart" | "scatterChart" | "radarChart" => Form::Plain,
        _ => Form::Unknown,
    }
}

// ---------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------

fn number(text: Option<String>) -> Option<f64> {
    text?.trim().trim_end_matches('%').parse::<f64>().ok().filter(|value| value.is_finite())
}

fn line_of(holder: &Node) -> Stroke {
    let Some(line) = holder.at(&["spPr", "ln"]) else { return Stroke::default() };
    let color = line.at(&["solidFill", "srgbClr"]).and_then(|color| color.attr("val"));
    let color = color.and_then(|text| u32::from_str_radix(&text, 16).ok());
    Stroke {
        paint: match color {
            Some(color) => Paint::Solid([(color >> 16) as u8, (color >> 8) as u8, color as u8]),
            None if line.child("noFill").is_some() => Paint::None,
            None => Paint::Auto,
        },
        width: number(line.attr("w")).map_or(0.0, |width| width / 12_700.0),
        dash: line.val("prstDash").and_then(|dash| DASHES.iter().position(|known| *known == dash)).unwrap_or(0) as u8,
    }
}

fn trend_of(series: &Node) -> Option<Trend> {
    let node = series.child("trendline")?;
    let whole = |local: &str, most: u8| number(node.val(local)).map_or(2, |value| value.round().clamp(2.0, f64::from(most)) as u8);
    Some(Trend {
        kind: match node.val("trendlineType").as_deref() {
            Some("exp") => TrendKind::Exponential,
            Some("log") => TrendKind::Logarithmic,
            Some("movingAvg") => TrendKind::Moving(whole("period", 255)),
            Some("poly") => TrendKind::Polynomial(whole("order", 6)),
            Some("power") => TrendKind::Power,
            _ => TrendKind::Linear,
        },
        forward: number(node.val("forward")).unwrap_or(0.0).max(0.0),
        backward: number(node.val("backward")).unwrap_or(0.0).max(0.0),
        equation: node.flag("dispEq").unwrap_or(false),
        square: node.flag("dispRSqr").unwrap_or(false),
        line: line_of(node),
    })
}

/// 세로 오차 막대, not the ones along the x axis of a 분산형.
fn upright(node: &Node) -> bool {
    node.local() == "errBars" && node.val("errDir").as_deref() != Some("x")
}

fn errors_of(series: &Node) -> Option<ErrorBars> {
    let node = series.nodes().find(|node| upright(node))?;
    let amount = number(node.val("val")).unwrap_or(1.0);
    Some(ErrorBars {
        amount: match node.val("errValType").as_deref() {
            Some("percentage") => ErrorAmount::Percent(amount),
            Some("stdDev") => ErrorAmount::Deviation(amount),
            Some("stdErr") => ErrorAmount::Standard,
            Some("cust") => return None,
            _ => ErrorAmount::Fixed(amount),
        },
        side: match node.val("errBarType").as_deref() {
            Some("minus") => ErrorSide::Minus,
            Some("plus") => ErrorSide::Plus,
            _ => ErrorSide::Both,
        },
        cap: !node.flag("noEndCap").unwrap_or(false),
        line: line_of(node),
    })
}

fn sizes_of(series: &Node, rows: usize) -> Vec<Option<f64>> {
    let mut sizes = vec![None; rows];
    let Some(source) = series.child("bubbleSize").and_then(|sizes| sizes.nodes().next()) else { return sizes };
    for point in source.child("numCache").unwrap_or(source).nodes().filter(|node| node.local() == "pt") {
        let place = point.attr("idx").and_then(|index| index.parse::<usize>().ok()).filter(|index| *index < rows);
        if let Some(place) = place {
            sizes[place] = number(point.child("v").map(Node::text));
        }
    }
    sizes
}

fn prefix_of(node: &Node) -> String {
    node.name.rfind(':').map_or(String::new(), |at| node.name[..=at].to_owned())
}

/// Renames the parts of a shaped chart to the plain ones the engine knows.
fn flatten(root: &mut Node, shape: Shape) {
    let Some(plot) = plot_mut(root) else { return };
    let prefix = prefix_of(plot);
    let bubble = shape.kind == ChartKind::Bubble;
    for node in plot.nodes_mut() {
        if is_group(node) {
            node.name = format!("{prefix}{}", plain_group(shape.kind));
        } else if bubble && node.local() == "valAx" && matches!(node.val("axPos").as_deref(), Some("b" | "t")) {
            node.name = format!("{prefix}catAx");
        }
    }
}

/// A plain chart with the series of one group of a chart.
struct Part {
    /// How the group is drawn; none for a chart that is only a pattern for new groups.
    mark: Option<Mark>,
    second: bool,
    tree: Tree,
    spec: engine::ChartSpec,
}

struct Stored {
    spec: ChartSpec,
    form: Form,
    /// The groups of a 혼합형, in stored order.
    parts: Vec<Part>,
    /// Where each of its series is: the part and the place there.
    places: Vec<(usize, usize)>,
}

fn ids_of(group: &Node) -> Vec<String> {
    group.nodes().filter(|node| node.local() == "axId").filter_map(|id| id.attr("val")).collect()
}

/// The value axis of `group`: its number, and whether it stands at the right.
fn value_axis(plot: &Node, group: &Node) -> Option<(String, bool)> {
    let ids = ids_of(group);
    plot.nodes().filter(|node| node.local() == "valAx").find_map(|axis| {
        let id = axis.val("axId").filter(|id| ids.contains(id))?;
        Some((id, axis.val("axPos").as_deref() == Some("r")))
    })
}

/// The groups of a 혼합형, each as a plain chart.
fn parts_of(tree: &Tree) -> Option<Vec<Part>> {
    let plot = plot_of(&tree.root)?;
    let groups: Vec<&Node> = plot.nodes().filter(|node| is_group(node)).collect();
    let axes: Vec<Option<(String, bool)>> = groups.iter().map(|group| value_axis(plot, group)).collect();
    let main = axes.iter().flatten().find(|(_, right)| !right).or_else(|| axes.iter().flatten().next()).map(|(id, _)| id.clone());
    let mut parts = Vec::new();
    for (index, group) in groups.iter().enumerate() {
        let mut own = tree.clone();
        let ids = ids_of(group);
        let mut seen = 0;
        plot_mut(&mut own.root)?.items.retain(|item| match item {
            Item::Node(node) if is_group(node) => {
                seen += 1;
                seen == index + 1
            }
            Item::Node(node) if is_axis(node) => ids.is_empty() || node.val("axId").is_some_and(|id| ids.contains(&id)),
            _ => true,
        });
        let second = axes[index].as_ref().is_some_and(|(id, _)| Some(id) != main.as_ref());
        let spec = engine::ChartSpec::read(&own.bytes())?;
        parts.push(Part { mark: mark_of(group), second, tree: own, spec });
    }
    Some(parts)
}

fn mixed(tree: &Tree) -> Option<(ChartSpec, Vec<Part>, Vec<(usize, usize)>)> {
    let parts = parts_of(tree)?;
    let plot = plot_of(&tree.root)?;
    let mut ordered: Vec<(f64, usize, usize)> = Vec::new();
    for (part, group) in plot.nodes().filter(|node| is_group(node)).enumerate() {
        for (place, series) in series_nodes(group).enumerate() {
            let order = number(series.val("order")).unwrap_or(ordered.len() as f64);
            ordered.push((order, part, place));
        }
    }
    ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
    let places: Vec<(usize, usize)> = ordered.into_iter().map(|(_, part, place)| (part, place)).collect();
    let main = parts.iter().position(|part| !part.second).unwrap_or(0);
    let mut spec: ChartSpec = parts.get(main)?.spec.clone().mirror();
    spec.kind = ChartKind::Combo;
    (spec.stacking, spec.markers, spec.smooth) = (Stacking::None, false, false);
    for part in parts.iter().rev() {
        match part.mark {
            Some(Mark::Column) => (spec.stacking, spec.gap, spec.overlap) = (part.spec.stacking.mirror(), part.spec.gap, part.spec.overlap),
            Some(Mark::Line) => (spec.markers, spec.smooth) = (part.spec.markers, part.spec.smooth),
            _ => {}
        }
    }
    if let Some(second) = parts.iter().find(|part| part.second) {
        spec.second_axis = second.spec.y_axis.clone().mirror();
    }
    if let Some(labelled) = parts.iter().find(|part| part.spec.labels.shown()) {
        spec.labels = labelled.spec.labels.clone().mirror();
    }
    if let Some(longest) = parts.iter().max_by_key(|part| part.spec.categories.len()) {
        spec.categories = longest.spec.categories.clone();
    }
    let rows = spec.categories.len();
    spec.series.clear();
    for (index, &(part, place)) in places.iter().enumerate() {
        let part = &parts[part];
        let mut series: ChartSeries = part.spec.series.get(place)?.clone().mirror();
        series.source = Some(index);
        series.values.resize(rows, None);
        series.drawn = part.mark.unwrap_or_default();
        series.second = part.second;
        spec.series.push(series);
    }
    Some((spec, parts, places))
}

/// A 주식형 with 거래량: the bar series by the main axis first, then the prices by the 보조 축,
/// which are read as the engine's line chart as a 주식형 alone is.
fn volume(tree: &Tree) -> Option<(ChartSpec, Vec<Part>, Vec<(usize, usize)>)> {
    let mut parts = parts_of(tree)?;
    let bar = parts.iter().position(|part| part.mark == Some(Mark::Column))?;
    let stock = 1 - bar;
    let prices = parts.get_mut(stock)?;
    flatten(&mut prices.tree.root, Shape { kind: ChartKind::Stock, solid: false, second: SecondPlot::None });
    prices.spec = engine::ChartSpec::read(&prices.tree.bytes())?;
    (parts[bar].second, parts[stock].second) = (false, true);
    let mut spec: ChartSpec = parts[bar].spec.clone().mirror();
    spec.kind = ChartKind::Stock;
    spec.volume = true;
    (spec.stacking, spec.overlap) = (Stacking::None, 0);
    (spec.markers, spec.smooth) = (parts[stock].spec.markers, false);
    spec.second_axis = parts[stock].spec.y_axis.clone().mirror();
    if !spec.labels.shown() {
        spec.labels = parts[stock].spec.labels.clone().mirror();
    }
    if parts[stock].spec.categories.len() > spec.categories.len() {
        spec.categories = parts[stock].spec.categories.clone();
    }
    let places: Vec<(usize, usize)> =
        std::iter::once((bar, 0)).chain((0..parts[stock].spec.series.len()).map(|place| (stock, place))).collect();
    let rows = spec.categories.len();
    spec.series.clear();
    for (index, &(part, place)) in places.iter().enumerate() {
        let mut series: ChartSeries = parts[part].spec.series.get(place)?.clone().mirror();
        series.source = Some(index);
        series.values.resize(rows, None);
        spec.series.push(series);
    }
    Some((spec, parts, places))
}

fn read_tree(tree: &Tree) -> Option<Stored> {
    let plot = plot_of(&tree.root)?;
    let form = form_of(plot);
    let groups: Vec<&Node> = plot.nodes().filter(|node| is_group(node)).collect();
    let mut stored = Stored { spec: ChartSpec::default(), form, parts: Vec::new(), places: Vec::new() };
    let nodes: Vec<&Node> = match form {
        Form::Mixed | Form::Volume => {
            (stored.spec, stored.parts, stored.places) = if matches!(form, Form::Mixed) { mixed(tree)? } else { volume(tree)? };
            stored.places.iter().filter_map(|&(part, place)| series_nodes(groups[part]).nth(place)).collect()
        }
        Form::Shaped(shape) => {
            let mut flat = tree.clone();
            flatten(&mut flat.root, shape);
            let mut spec: ChartSpec = engine::ChartSpec::read(&flat.bytes())?.mirror();
            (spec.kind, spec.solid, spec.second_plot) = (shape.kind, shape.solid, shape.second);
            if shape.second != SecondPlot::None {
                // That is the room between the two plots.
                spec.gap = 150;
            }
            let group = groups[0];
            spec.wireframe = shape.kind == ChartKind::Surface && group.flag("wireframe").unwrap_or(false);
            if matches!(group.val("splitType").as_deref(), None | Some("pos" | "auto")) {
                spec.split = number(group.val("splitPos")).map_or(0, |count| count.round().clamp(0.0, 1_000.0) as usize);
            }
            if shape.kind == ChartKind::Bubble {
                let rows = spec.categories.len();
                for (series, node) in spec.series.iter_mut().zip(series_nodes(group)) {
                    series.sizes = sizes_of(node, rows);
                }
            }
            stored.spec = spec;
            series_nodes(group).collect()
        }
        Form::Plain | Form::Unknown => {
            stored.spec = engine::ChartSpec::read(&tree.bytes())?.mirror();
            let mut all = Vec::new();
            for group in groups {
                all.extend(series_nodes(group));
            }
            all
        }
    };
    for (series, node) in stored.spec.series.iter_mut().zip(nodes) {
        series.trend = trend_of(node);
        series.errors = errors_of(node);
    }
    if let Some(table) = plot.child("dTable") {
        stored.spec.table = ChartTable { shown: true, keys: table.flag("showKeys").unwrap_or(false) };
    }
    Some(stored)
}

pub(crate) fn read(xml: &[u8]) -> Option<ChartSpec> {
    read_tree(&Tree::parse(xml)?).map(|stored| stored.spec)
}

// ---------------------------------------------------------------------------
// Writing
// ---------------------------------------------------------------------------

/// The prefixes of the chart and drawing elements, with their colons.
struct Names {
    chart: String,
    drawing: String,
}

/// A spreadsheet column's letters, from 0.
fn column(mut index: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, (b'A' + (index % 26) as u8) as char);
        if index < 26 {
            return name;
        }
        index = index / 26 - 1;
    }
}

fn insert_after_axes(plot: &mut Node, made: Node) {
    let last = plot.items.iter().rposition(|item| matches!(item, Item::Node(node) if is_axis(node) || is_group(node)));
    plot.items.insert(last.map_or(0, |at| at + 1), Item::Node(made));
}

/// Leaves the first two of a group's axis numbers.
fn two_axes(group: &mut Node) {
    let mut seen = 0;
    group.items.retain(|item| match item {
        Item::Node(node) if node.local() == "axId" => {
            seen += 1;
            seen <= 2
        }
        _ => true,
    });
}

/// Gives the child `from` of `node` another name, where it stands.
fn rename(node: &mut Node, from: &str, to: &str) {
    if let Some(child) = node.child_mut(from) {
        let name = format!("{}{to}", prefix_of(child));
        child.name = name;
    }
}

impl Names {
    fn of(root: &mut Node) -> Self {
        let found = root.attrs.iter().find(|(name, value)| name.starts_with("xmlns:") && value == DRAWING);
        let drawing = found.map(|(name, _)| format!("{}:", &name[6..]));
        if drawing.is_none() {
            root.set("xmlns:a", DRAWING);
        }
        Self { chart: prefix_of(root), drawing: drawing.unwrap_or_else(|| "a:".to_owned()) }
    }

    fn c(&self, local: &str) -> Node {
        Node::new(&format!("{}{local}", self.chart))
    }

    fn a(&self, local: &str) -> Node {
        Node::new(&format!("{}{local}", self.drawing))
    }

    fn val(&self, local: &str, value: impl ToString) -> Node {
        self.c(local).with("val", value)
    }

    /// The `spPr` of something that is only a line; none for the usual one.
    fn line(&self, line: &Stroke) -> Option<Node> {
        if *line == Stroke::default() {
            return None;
        }
        let mut made = self.a("ln");
        if line.width > 0.0 {
            made.set("w", &((line.width * 12_700.0).round() as i64).to_string());
        }
        let mut inner = Vec::new();
        match &line.paint {
            Paint::Auto => {}
            Paint::None => inner.push(self.a("noFill")),
            Paint::Solid([r, g, b]) | Paint::Gradient([r, g, b], ..) => {
                let color = self.a("srgbClr").with("val", format!("{r:02X}{g:02X}{b:02X}"));
                inner.push(self.a("solidFill").holding([color]));
            }
        }
        if line.dash > 0 {
            inner.push(self.a("prstDash").with("val", DASHES.get(usize::from(line.dash)).copied().unwrap_or("solid")));
        }
        Some(self.c("spPr").holding([made.holding(inner)]))
    }

    fn numbers(&self, range: &str, cells: &[Option<f64>]) -> Node {
        let points = cells.iter().enumerate().filter_map(|(index, cell)| {
            let text = (*cell)?.to_string();
            Some(self.c("pt").with("idx", index).holding([self.c("v").saying(&text)]))
        });
        let cache = self.c("numCache").holding([self.c("formatCode").saying("General"), self.val("ptCount", cells.len())]).holding(points);
        self.c("numRef").holding([self.c("f").saying(range), cache])
    }

    /// The camera of a new 3차원 chart; 등고선 look straight down.
    fn view(&self, shape: Shape) -> Node {
        let (up, round, right, perspective) = match shape.kind {
            ChartKind::Pie => (30, 0, 0, Some(30)),
            ChartKind::Column | ChartKind::Bar => (15, 20, 1, None),
            ChartKind::Surface if !shape.solid => (90, 0, 0, Some(0)),
            _ => (15, 20, 0, Some(30)),
        };
        self.c("view3D")
            .holding([self.val("rotX", up), self.val("rotY", round), self.val("rAngAx", right)])
            .holding(perspective.map(|angle| self.val("perspective", angle)))
    }

    fn trend(&self, trend: &Trend) -> Node {
        let (code, own) = match trend.kind {
            TrendKind::Linear => ("linear", None),
            TrendKind::Exponential => ("exp", None),
            TrendKind::Logarithmic => ("log", None),
            TrendKind::Polynomial(order) => ("poly", Some(("order", order.clamp(2, 6)))),
            TrendKind::Power => ("power", None),
            TrendKind::Moving(period) => ("movingAvg", Some(("period", period.max(2)))),
        };
        let mut inner: Vec<Node> = self.line(&trend.line).into_iter().collect();
        inner.push(self.val("trendlineType", code));
        inner.extend(own.map(|(local, value)| self.val(local, value)));
        for (local, reach) in [("forward", trend.forward), ("backward", trend.backward)] {
            if reach > 0.0 && !matches!(trend.kind, TrendKind::Moving(_)) {
                inner.push(self.val(local, reach));
            }
        }
        inner.push(self.val("dispRSqr", u8::from(trend.square)));
        inner.push(self.val("dispEq", u8::from(trend.equation)));
        self.c("trendline").holding(inner)
    }

    /// A `measured` chart has bars along both axes and says which these are.
    fn errors(&self, errors: &ErrorBars, measured: bool) -> Node {
        let (code, amount) = match errors.amount {
            ErrorAmount::Fixed(amount) => ("fixedVal", Some(amount)),
            ErrorAmount::Percent(amount) => ("percentage", Some(amount)),
            ErrorAmount::Deviation(amount) => ("stdDev", Some(amount)),
            ErrorAmount::Standard => ("stdErr", None),
        };
        let side = match errors.side {
            ErrorSide::Both => "both",
            ErrorSide::Minus => "minus",
            ErrorSide::Plus => "plus",
        };
        let mut inner = Vec::new();
        if measured {
            inner.push(self.val("errDir", "y"));
        }
        inner.extend([self.val("errBarType", side), self.val("errValType", code), self.val("noEndCap", u8::from(!errors.cap))]);
        inner.extend(amount.map(|amount| self.val("val", amount)));
        inner.extend(self.line(&errors.line));
        self.c("errBars").holding(inner)
    }

    /// The plain chart in `root`, made from a chart of the shape `from`, becomes `to` with the data
    /// of `spec`. `stored` are the series it was made from, before any edit.
    fn dress(&self, root: &mut Node, from: Shape, to: Shape, spec: &ChartSpec, stored: &[Node]) {
        if from.plain() && to.plain() {
            return;
        }
        let Some(chart) = root.child_mut("chart") else { return };
        if from.kind == ChartKind::Surface && from != to {
            // A 표면형's camera is its own.
            chart.remove("view3D");
        }
        if !to.deep() {
            for local in ["view3D", "floor", "sideWall", "backWall"] {
                chart.remove(local);
            }
        } else if chart.child("view3D").is_none() {
            chart.put(self.view(to), CHART);
        }
        let Some(plot) = chart.child_mut("plotArea") else { return };
        if from.deep() && !to.deep() {
            plot.remove("serAx");
        }
        let mut crossing = None;
        if let Some(group) = group_mut(plot) {
            group.name = format!("{}{}", self.chart, to.group());
            undress(group, from, to);
            if to.kind == ChartKind::Line && group.child("grouping").is_none() {
                group.put(self.val("grouping", "standard"), GROUP);
            }
            if to.kind == ChartKind::Surface {
                crossing = self.surface(group, from, spec);
            } else if to.solid {
                crossing = self.solid(group, from, to, spec);
            } else if to.second != SecondPlot::None {
                self.second_plot(group, from, to, spec);
            } else if to.kind == ChartKind::Stock {
                self.stock(group, from, spec, stored);
            } else if to.kind == ChartKind::Bubble {
                self.bubbles(group, spec, stored);
            }
        }
        if to.kind == ChartKind::Bubble {
            for axis in plot.nodes_mut().filter(|node| matches!(node.local(), "catAx" | "dateAx")) {
                axis.name = format!("{}valAx", self.chart);
                for local in CATEGORY_ONLY {
                    axis.remove(local);
                }
                if axis.child("crossBetween").is_none() {
                    axis.put(self.val("crossBetween", "midCat"), AXIS);
                }
            }
        }
        if from.kind == ChartKind::Bubble && to.kind != ChartKind::Bubble {
            for axis in plot.nodes_mut().filter(|node| node.local() == "catAx") {
                for local in ["crossBetween", "majorUnit", "minorUnit", "dispUnits"] {
                    axis.remove(local);
                }
            }
        }
        if let Some(crossing) = crossing {
            plot.remove("serAx");
            // A 표면형 names its series along the depth.
            let axis = self.c("serAx").holding([
                self.val("axId", SERIES_AXIS),
                self.c("scaling").holding([self.val("orientation", "minMax")]),
                self.val("delete", u8::from(to.kind != ChartKind::Surface)),
                self.val("axPos", "b"),
                self.val("majorTickMark", "out"),
                self.val("minorTickMark", "none"),
                self.val("tickLblPos", "nextTo"),
                self.val("crossAx", crossing),
                self.val("crosses", "autoZero"),
            ]);
            insert_after_axes(plot, axis);
        }
    }

    /// The number of the axis a new depth axis crosses, when the chart needs one.
    fn solid(&self, group: &mut Node, from: Shape, to: Shape, spec: &ChartSpec) -> Option<String> {
        for local in ["overlap", "serLines", "marker", "firstSliceAng"] {
            group.remove(local);
        }
        for series in series_mut(group) {
            series.remove("marker");
        }
        if to.kind == ChartKind::Pie {
            return None;
        }
        // 3차원 bars, lines and areas have no 위치 for their labels.
        if let Some(labels) = group.child_mut("dLbls") {
            labels.remove("dLblPos");
        }
        for series in series_mut(group) {
            if let Some(labels) = series.child_mut("dLbls") {
                labels.remove("dLblPos");
            }
        }
        if matches!(to.kind, ChartKind::Column | ChartKind::Bar) && from != to && group.child("shape").is_none() {
            group.put(self.val("shape", "box"), GROUP);
        }
        let ids = ids_of(group);
        if ids.len() != 2 {
            return None;
        }
        let deep = to.kind == ChartKind::Line || (to.kind == ChartKind::Area && spec.stacking == Stacking::None);
        group.add(self.val("axId", if deep { SERIES_AXIS } else { "0" }), GROUP);
        deep.then(|| ids[0].clone())
    }

    /// A 표면형 has no stacking, labels or marks; 철사 is said first. The number of the axis a new
    /// depth axis crosses, when it needs one: a chart that was another shape gets a new one.
    fn surface(&self, group: &mut Node, from: Shape, spec: &ChartSpec) -> Option<String> {
        for local in ["grouping", "varyColors", "dLbls", "dropLines", "wireframe"] {
            group.remove(local);
        }
        group.add(self.val("wireframe", u8::from(spec.wireframe)), GROUP);
        for series in series_mut(group) {
            for local in [
                "pictureOptions", "dPt", "dLbls", "trendline", "errBars", "invertIfNegative", "marker", "explosion", "smooth", "shape",
                "bubbleSize", "bubble3D",
            ] {
                series.remove(local);
            }
        }
        if from.kind == ChartKind::Surface && ids_of(group).len() == 3 {
            return None;
        }
        two_axes(group);
        let ids = ids_of(group);
        if ids.len() != 2 {
            return None;
        }
        group.add(self.val("axId", SERIES_AXIS), GROUP);
        Some(ids[1].clone())
    }

    fn second_plot(&self, group: &mut Node, from: Shape, to: Shape, spec: &ChartSpec) {
        group.remove("firstSliceAng");
        if from.second != to.second {
            group.put(self.val("ofPieType", if to.second == SecondPlot::Bar { "bar" } else { "pie" }), GROUP);
        }
        if spec.split > 0 && number(group.val("splitPos")) != Some(spec.split as f64) && group.child("custSplit").is_none() {
            group.put(self.val("splitType", "pos"), GROUP);
            group.put(self.val("splitPos", spec.split), GROUP);
        }
        if from.second == SecondPlot::None {
            group.put(self.val("gapWidth", 100), GROUP);
            group.put(self.val("secondPieSize", 75), GROUP);
            group.put(self.c("serLines"), GROUP);
        }
    }

    fn stock(&self, group: &mut Node, from: Shape, spec: &ChartSpec, stored: &[Node]) {
        for local in ["grouping", "varyColors", "marker", "smooth"] {
            group.remove(local);
        }
        let (fresh, count) = (from.kind != ChartKind::Stock, spec.series.len());
        if fresh {
            group.put(self.c("hiLowLines"), GROUP);
        }
        if fresh || (count >= 4) != (stored.len() >= 4) {
            group.remove("upDownBars");
            if count >= 4 {
                let bars = self.c("upDownBars").holding([self.val("gapWidth", 150), self.c("upBars"), self.c("downBars")]);
                group.put(bars, GROUP);
            }
        }
        for (index, node) in series_mut(group).enumerate() {
            let source = spec.series.get(index).and_then(|series| series.source).and_then(|source| stored.get(source));
            node.remove("marker");
            match source.filter(|_| !fresh) {
                // The engine's line chart has one choice for all; a 주식형 marks only its 종가.
                Some(source) => {
                    if let Some(marker) = source.child("marker") {
                        node.put(marker.clone(), SERIES);
                    }
                }
                None => {
                    let close = index + 1 == count && count < 4;
                    let mut marker = self.c("marker").holding([self.val("symbol", if close { "dash" } else { "none" })]);
                    if close {
                        marker = marker.holding([self.val("size", 7)]);
                    }
                    node.put(marker, SERIES);
                }
            }
        }
    }

    fn bubbles(&self, group: &mut Node, spec: &ChartSpec, stored: &[Node]) {
        group.remove("grouping");
        for (local, usual) in [("varyColors", 0), ("bubbleScale", 100), ("showNegBubbles", 0)] {
            if group.child(local).is_none() {
                group.put(self.val(local, usual), GROUP);
            }
        }
        let rows = spec.categories.len();
        let across: Vec<Option<f64>> = spec.categories.iter().map(|text| number(Some(text.clone()))).collect();
        for (index, node) in series_mut(group).enumerate() {
            let Some(series) = spec.series.get(index) else { continue };
            node.remove("marker");
            node.remove("smooth");
            if node.child("cat").is_some() || node.child("xVal").is_none() {
                node.remove("cat");
                let range = format!("Sheet1!$A$2:$A${}", rows + 1);
                node.put(self.c("xVal").holding([self.numbers(&range, &across)]), SERIES);
            }
            if node.child("val").is_some() {
                let letters = column(2 * index + 1);
                node.remove("val");
                let range = format!("Sheet1!${letters}$2:${letters}${}", rows + 1);
                node.put(self.c("yVal").holding([self.numbers(&range, &series.values)]), SERIES);
            }
            let known = series.source.and_then(|source| stored.get(source)).filter(|known| known.child("bubbleSize").is_some());
            if known.is_none_or(|known| sizes_of(known, rows) != series.sizes) {
                let letters = column(2 * index + 2);
                let range = format!("Sheet1!${letters}$2:${letters}${}", rows + 1);
                node.put(self.c("bubbleSize").holding([self.numbers(&range, &series.sizes)]), SERIES);
            }
            if node.child("bubble3D").is_none() {
                node.put(self.val("bubble3D", 0), SERIES);
            }
        }
    }

    /// 추세선, 오차 막대 and 데이터 표; `order` names the series of each `ser` in the part.
    fn marks(&self, root: &mut Node, before: &ChartSpec, spec: &ChartSpec, order: &[usize]) {
        let Some(plot) = plot_mut(root) else { return };
        let table = if spec.takes_table() { spec.table } else { ChartTable::default() };
        if table != before.table {
            let keys = self.val("showKeys", u8::from(table.keys));
            if !table.shown {
                plot.remove("dTable");
            } else if plot.child("dTable").is_none() {
                let lines = ["showHorzBorder", "showVertBorder", "showOutline"].map(|local| self.val(local, 1));
                insert_after_axes(plot, self.c("dTable").holding(lines).holding([keys]));
            } else if let Some(known) = plot.child_mut("dTable") {
                known.put(keys, TABLE);
            }
        }
        let mut places = order.iter();
        for group in plot.nodes_mut().filter(|node| is_group(node)) {
            for node in series_mut(group) {
                let Some(series) = places.next().and_then(|place| spec.series.get(*place)) else { continue };
                let known = series.source.and_then(|source| before.series.get(source));
                let trend = series.trend.as_ref().filter(|_| spec.takes_trends());
                if trend != known.and_then(|known| known.trend.as_ref()) {
                    node.remove("trendline");
                    if let Some(trend) = trend {
                        node.put(self.trend(trend), SERIES);
                    }
                }
                let errors = series.errors.as_ref().filter(|_| spec.takes_errors());
                if errors != known.and_then(|known| known.errors.as_ref()) {
                    node.items.retain(|item| !matches!(item, Item::Node(node) if upright(node)));
                    if let Some(errors) = errors {
                        node.add(self.errors(errors, spec.kind.measured()), SERIES);
                    }
                }
            }
        }
    }
}

/// Takes off a group what only the shape `from` has.
fn undress(group: &mut Node, from: Shape, to: Shape) {
    let mut leave = |gone: bool, locals: &[&str]| {
        for local in locals.iter().filter(|_| gone) {
            group.remove(local);
        }
    };
    leave(from.solid && !to.solid, &["gapDepth", "shape"]);
    leave(from.kind == ChartKind::Stock && to.kind != ChartKind::Stock, &["dropLines", "hiLowLines", "upDownBars"]);
    leave(
        from.second != SecondPlot::None && to.second == SecondPlot::None,
        &["ofPieType", "gapWidth", "splitType", "splitPos", "custSplit", "secondPieSize", "serLines"],
    );
    let burst = from.kind == ChartKind::Bubble && to.kind != ChartKind::Bubble;
    leave(burst, &["bubble3D", "bubbleScale", "showNegBubbles", "sizeRepresents"]);
    leave(from.kind == ChartKind::Surface && to.kind != ChartKind::Surface, &["wireframe", "bandFmts"]);
    if (from.solid && !to.solid) || (from.deep() && !to.deep()) {
        two_axes(group);
    }
    for series in series_mut(group) {
        if from.solid && !to.solid {
            series.remove("shape");
        }
        if burst {
            series.remove("bubbleSize");
            series.remove("bubble3D");
            if to.kind != ChartKind::Scatter {
                rename(series, "xVal", "cat");
                rename(series, "yVal", "val");
            }
        }
    }
}

fn shape_of(stored: &Stored) -> Shape {
    match stored.form {
        Form::Shaped(shape) => shape,
        // Two groups that the engine makes one of: whatever comes of them is new.
        Form::Volume => Shape { kind: ChartKind::Combo, solid: false, second: SecondPlot::None },
        _ => Shape { kind: stored.spec.kind, solid: false, second: SecondPlot::None },
    }
}

/// The series of a chart of one group, as stored.
fn stored_series(tree: &Tree) -> Vec<Node> {
    let group = plot_of(&tree.root).and_then(|plot| plot.nodes().find(|node| is_group(node)));
    group.map(|group| series_nodes(group).cloned().collect()).unwrap_or_default()
}

/// `spec` as a chart of one group.
fn write_single(tree: &Tree, before: &Stored, spec: &ChartSpec) -> Option<(Tree, Vec<usize>)> {
    let from = shape_of(before);
    let to = Shape { kind: spec.kind, solid: spec.solid && spec.kind.has_solid(), second: spec.second_plot };
    let mut base = tree.clone();
    let mut want = spec.stored();
    let mut stored = Vec::new();
    match before.form {
        Form::Mixed | Form::Volume => {
            // The engine counts the series group by group.
            let counts: Vec<usize> = before.parts.iter().map(|part| part.spec.series.len()).collect();
            for series in &mut want.series {
                let place = series.source.and_then(|source| before.places.get(source));
                series.source = place.map(|(part, place)| counts[..*part].iter().sum::<usize>() + place);
            }
        }
        Form::Shaped(shape) => {
            stored = stored_series(tree);
            flatten(&mut base.root, shape);
        }
        Form::Plain | Form::Unknown => {}
    }
    let mut made = Tree::parse(&want.write(Some(&base.bytes()))?)?;
    let names = Names::of(&mut made.root);
    names.dress(&mut made.root, from, to, spec, &stored);
    // Bars standing one behind another keep it: the engine knows only bars side by side.
    if from.solid && from == to && spec.stacking == Stacking::None {
        let old = plot_of(&tree.root).and_then(|plot| plot.nodes().find(|node| is_group(node))).and_then(|group| group.val("grouping"));
        if let Some((old, group)) = old.zip(plot_mut(&mut made.root).and_then(group_mut)) {
            if old == "standard" {
                group.put(names.val("grouping", old), GROUP);
            }
        }
    }
    Some((made, (0..spec.series.len()).collect()))
}

fn mark_kind(mark: Mark) -> engine::ChartKind {
    match mark {
        Mark::Column => engine::ChartKind::Column,
        Mark::Line => engine::ChartKind::Line,
        Mark::Area => engine::ChartKind::Area,
    }
}

/// Gives a group and its axes the numbers `ids`: the category axis' and the value axis'.
fn number_axes(names: &Names, group: &mut Node, axes: &mut [Node], ids: &[String; 2]) {
    group.remove("axId");
    for id in ids {
        group.add(names.val("axId", id), GROUP);
    }
    for axis in axes {
        let (own, other) = if axis.local() == "valAx" { (&ids[1], &ids[0]) } else { (&ids[0], &ids[1]) };
        axis.put(names.val("axId", own), AXIS);
        axis.put(names.val("crossAx", other), AXIS);
    }
}

/// The whole of a chart that is not a 혼합형, without what makes it 3차원 or the like: what the
/// groups of a new 혼합형 are made from.
fn pattern(tree: &Tree, before: &Stored) -> Option<Part> {
    let mut base = tree.clone();
    if let Form::Shaped(shape) = before.form {
        flatten(&mut base.root, shape);
        let names = Names::of(&mut base.root);
        let kind = match shape.kind {
            ChartKind::Stock => ChartKind::Line,
            ChartKind::Bubble | ChartKind::Surface => ChartKind::Area,
            kind => kind,
        };
        names.dress(&mut base.root, shape, Shape { kind, solid: false, second: SecondPlot::None }, &before.spec, &[]);
    }
    let mark = plot_of(&base.root)?.nodes().find(|node| is_group(node)).and_then(mark_of);
    let spec = engine::ChartSpec::read(&base.bytes())?;
    Some(Part { mark, second: false, tree: base, spec })
}

/// One group of a 혼합형 that is being written.
struct Made {
    tree: Tree,
    second: bool,
    /// It is not one of the stored groups.
    fresh: bool,
    /// Its series among all of them.
    members: Vec<usize>,
}

/// The part for the series of `spec` drawn as `mark` by the main or 보조 축.
fn make_part(before: &Stored, spec: &ChartSpec, parts: &[Part], places: &[(usize, usize)], (mark, second): (Mark, bool), members: Vec<usize>) -> Option<Made> {
    let own = parts.iter().position(|part| (part.mark, part.second) == (Some(mark), second));
    let at = own.unwrap_or_else(|| parts.iter().position(|part| !part.second).unwrap_or(0));
    let from = parts.get(at)?;
    let mut want = from.spec.clone();
    if want.kind != mark_kind(mark) {
        want.set_kind(mark_kind(mark));
        want.stacking = engine::Stacking::None;
    }
    want.title = spec.title.clone().mirror();
    want.area = spec.area.clone().mirror();
    want.plot = spec.plot.clone().mirror();
    want.legend = spec.legend.mirror();
    want.legend_look = spec.legend_look.clone().mirror();
    want.categories = spec.categories.clone();
    if own.is_none() || before.spec.labels != spec.labels {
        want.labels = spec.labels.clone().mirror();
    }
    match mark {
        Mark::Column => {
            want.stacking = spec.stacking.mirror();
            (want.gap, want.overlap) = (spec.gap, spec.overlap);
        }
        Mark::Line => (want.markers, want.smooth) = (spec.markers, spec.smooth),
        Mark::Area => {}
    }
    if second {
        want.y_axis = spec.second_axis.clone().mirror();
    } else {
        want.x_axis = spec.x_axis.clone().mirror();
        want.y_axis = spec.y_axis.clone().mirror();
    }
    want.series = members
        .iter()
        .map(|index| {
            let place = spec.series[*index].source.and_then(|source| places.get(source));
            let mut series: engine::ChartSeries = spec.series[*index].clone().mirror();
            series.source = place.filter(|(part, _)| *part == at).map(|(_, place)| *place);
            series
        })
        .collect();
    let tree = Tree::parse(&want.write(Some(&from.tree.bytes()))?)?;
    Some(Made { tree, second, fresh: own.is_none(), members })
}

/// `spec` as a 혼합형: one group for each way its series are drawn, the 보조 축 ones last.
fn write_mixed(tree: &Tree, before: &Stored, spec: &ChartSpec) -> Option<(Tree, Vec<usize>)> {
    let patterns;
    let parts: &[Part];
    let places: Vec<(usize, usize)>;
    if matches!(before.form, Form::Mixed | Form::Volume) {
        parts = &before.parts;
        places = before.places.clone();
    } else {
        patterns = [pattern(tree, before)?];
        parts = &patterns;
        places = (0..before.spec.series.len()).map(|place| (0, place)).collect();
    }
    // Something is always drawn by the main axis.
    let all_second = spec.series.iter().all(|series| series.second);
    let mut made: Vec<Made> = Vec::new();
    for second in [false, true] {
        for mark in [Mark::Area, Mark::Column, Mark::Line] {
            let own = |series: &ChartSeries| (series.drawn, series.second && !all_second) == (mark, second);
            let members: Vec<usize> = (0..spec.series.len()).filter(|index| own(&spec.series[*index])).collect();
            if !members.is_empty() {
                made.push(make_part(before, spec, parts, &places, (mark, second), members)?);
            }
        }
    }
    join(before, spec, &made)
}

/// The groups `made` in one chart: the axes of each side once, those of the 보조 축 at the right,
/// and every series numbered and given its own sheet column as `spec` has them.
fn join(before: &Stored, spec: &ChartSpec, made: &[Made]) -> Option<(Tree, Vec<usize>)> {
    let mut base = made.first()?.tree.clone();
    let names = Names::of(&mut base.root);
    let (mut groups, mut axes) = (Vec::new(), Vec::new());
    let mut known: [Option<[String; 2]>; 2] = [None, None];
    for part in made {
        let plot = plot_of(&part.tree.root)?;
        let mut group = plot.nodes().find(|node| is_group(node))?.clone();
        let side = usize::from(part.second);
        if let Some(ids) = &known[side] {
            number_axes(&names, &mut group, &mut [], ids);
            groups.push(group);
            continue;
        }
        let mut own: Vec<Node> = plot.nodes().filter(|node| is_axis(node)).cloned().collect();
        let id = |value: bool, usual: &str| {
            own.iter().find(|axis| (axis.local() == "valAx") == value).and_then(|axis| axis.val("axId")).unwrap_or_else(|| usual.to_owned())
        };
        let mut ids = [id(false, "553805047"), id(true, "185877093")];
        if part.second && (part.fresh || known[0].as_ref() == Some(&ids)) {
            ids = SECOND_AXES.map(str::to_owned);
            for axis in &mut own {
                if axis.local() == "valAx" {
                    axis.put(names.val("axPos", "r"), AXIS);
                    axis.remove("crossesAt");
                    axis.put(names.val("crosses", "max"), AXIS);
                } else {
                    axis.put(names.val("delete", 1), AXIS);
                    for local in ["title", "majorGridlines", "minorGridlines"] {
                        axis.remove(local);
                    }
                }
            }
        }
        number_axes(&names, &mut group, &mut own, &ids);
        // The second value axis stands before its hidden category axis.
        if part.second {
            own.sort_by_key(|axis| axis.local() != "valAx");
        }
        known[side] = Some(ids);
        groups.push(group);
        axes.extend(own);
    }
    let order: Vec<usize> = made.iter().flat_map(|part| part.members.iter().copied()).collect();
    let moved = spec.series.len() != before.spec.series.len()
        || made.iter().any(|part| part.fresh)
        || spec.series.iter().enumerate().any(|(index, series)| series.source != Some(index));
    let mut places = order.iter();
    for group in &mut groups {
        for node in series_mut(group) {
            let Some(place) = places.next() else { break };
            let series = &spec.series[*place];
            if moved {
                node.put(names.val("idx", place), SERIES);
                node.put(names.val("order", place), SERIES);
            }
            let known = series.source.and_then(|source| before.spec.series.get(source));
            if moved || known.is_none_or(|known| (&known.name, &known.values) != (&series.name, &series.values)) {
                own_column(node, *place);
            }
        }
    }
    let plot = plot_mut(&mut base.root)?;
    let at = plot.items.iter().position(|item| matches!(item, Item::Node(node) if is_group(node))).unwrap_or(0);
    plot.items.retain(|item| !matches!(item, Item::Node(node) if is_group(node) || is_axis(node)));
    for (offset, node) in groups.into_iter().chain(axes).enumerate() {
        let index = (at + offset).min(plot.items.len());
        plot.items.insert(index, Item::Node(node));
    }
    Some((base, order))
}

/// `spec` as a 주식형 with 거래량: its first series as bars by the main axis, the prices as a
/// stockChart by the 보조 축.
fn write_volume(tree: &Tree, before: &Stored, spec: &ChartSpec) -> Option<(Tree, Vec<usize>)> {
    let patterns;
    let parts: &[Part];
    let places: Vec<(usize, usize)>;
    if matches!(before.form, Form::Mixed | Form::Volume) {
        parts = &before.parts;
        places = before.places.clone();
    } else {
        patterns = [pattern(tree, before)?];
        parts = &patterns;
        places = (0..before.spec.series.len()).map(|place| (0, place)).collect();
    }
    let traded = matches!(before.form, Form::Volume);
    let main = parts.iter().position(|part| part.mark == Some(Mark::Column) && !part.second)
        .or_else(|| parts.iter().position(|part| !part.second))
        .unwrap_or(0);
    let second = if traded { parts.iter().position(|part| part.mark.is_none()) } else { parts.iter().position(|part| part.second) };
    let second = second.unwrap_or(main);
    // Series `index` as the part `at` stores it.
    let source = |at: usize, index: usize| {
        let place = spec.series[index].source.and_then(|source| places.get(source));
        place.filter(|(part, _)| *part == at).map(|(_, place)| *place)
    };
    let dress_like = |want: &mut engine::ChartSpec| {
        want.title = spec.title.clone().mirror();
        want.area = spec.area.clone().mirror();
        want.plot = spec.plot.clone().mirror();
        want.legend = spec.legend.mirror();
        want.legend_look = spec.legend_look.clone().mirror();
        want.categories = spec.categories.clone();
        want.labels = spec.labels.clone().mirror();
        want.stacking = engine::Stacking::None;
    };
    let count = spec.series.len();

    let from = parts.get(main)?;
    let mut bars = from.spec.clone();
    if bars.kind != engine::ChartKind::Column {
        bars.set_kind(engine::ChartKind::Column);
    }
    dress_like(&mut bars);
    (bars.gap, bars.overlap) = (spec.gap, spec.overlap);
    bars.x_axis = spec.x_axis.clone().mirror();
    bars.y_axis = spec.y_axis.clone().mirror();
    let mut traded_series: engine::ChartSeries = spec.series.first()?.clone().mirror();
    traded_series.source = source(main, 0);
    bars.series = vec![traded_series];
    let bar_tree = Tree::parse(&bars.write(Some(&from.tree.bytes()))?)?;

    // The prices are written as the engine's line chart, and made a 주식형 after.
    let from = parts.get(second)?;
    let mut lines = from.spec.clone();
    if lines.kind != engine::ChartKind::Line {
        lines.set_kind(engine::ChartKind::Line);
    }
    dress_like(&mut lines);
    (lines.markers, lines.smooth) = (spec.markers, false);
    // Its category axis is hidden and stays as it is.
    lines.y_axis = spec.second_axis.clone().mirror();
    let mut prices = spec.clone();
    prices.series = (1..count).map(|index| ChartSeries { source: source(second, index), ..spec.series[index].clone() }).collect();
    lines.series = prices.series.iter().map(|series| series.clone().mirror()).collect();
    let mut stock_tree = Tree::parse(&lines.write(Some(&from.tree.bytes()))?)?;
    let names = Names::of(&mut stock_tree.root);
    let stored = if traded { stored_series(&from.tree) } else { Vec::new() };
    let shape = Shape { kind: if traded { ChartKind::Stock } else { ChartKind::Line }, solid: false, second: SecondPlot::None };
    if let Some(group) = plot_mut(&mut stock_tree.root).and_then(group_mut) {
        group.name = format!("{}stockChart", names.chart);
        names.stock(group, shape, &prices, &stored);
    }

    let made = [
        Made { tree: bar_tree, second: false, fresh: parts[main].mark != Some(Mark::Column), members: vec![0] },
        Made { tree: stock_tree, second: true, fresh: !traded, members: (1..count).collect() },
    ];
    join(before, spec, &made)
}

/// The name and values of series `place` come from a sheet column of their own, where the engine
/// named the columns.
fn own_column(series: &mut Node, place: usize) {
    let letters = column(place + 1);
    for local in ["tx", "val"] {
        let Some(holder) = series.child_mut(local) else { continue };
        for source in holder.nodes_mut() {
            let Some(range) = source.child_mut("f") else { continue };
            let text = range.text();
            let Some(cells) = text.strip_prefix("Sheet1!") else { continue };
            let cells: Vec<String> = cells
                .split(':')
                .map(|cell| format!("${letters}${}", cell.trim_start_matches(|ch: char| ch == '$' || ch.is_ascii_uppercase())))
                .collect();
            let made = Node::new(&range.name).saying(&format!("Sheet1!{}", cells.join(":")));
            *range = made;
        }
    }
}

/// A chart to start from.
fn seed() -> Option<Vec<u8>> {
    let mut chart = engine::ChartSpec::new(engine::ChartKind::Column);
    chart.categories = vec![String::new()];
    chart.series = vec![engine::ChartSeries { values: vec![None], ..engine::ChartSeries::default() }];
    chart.write(None)
}

/// The chart part for `spec`, on top of `stored` (the part it was read from), or a new one.
pub(crate) fn write(spec: &ChartSpec, stored: Option<&[u8]>) -> Option<Vec<u8>> {
    if !spec.valid() {
        return None;
    }
    let shaped = matches!(spec.kind, ChartKind::Bubble | ChartKind::Stock | ChartKind::Combo | ChartKind::Surface)
        || spec.solid
        || spec.second_plot != SecondPlot::None;
    let marked = spec.table.shown || spec.series.iter().any(|series| series.trend.is_some() || series.errors.is_some());
    if stored.is_none() && !shaped && !marked {
        return spec.stored().write(None);
    }
    let new;
    let bytes = match stored {
        Some(bytes) => bytes,
        None => {
            new = seed()?;
            new.as_slice()
        }
    };
    let tree = Tree::parse(bytes)?;
    let before = read_tree(&tree)?;
    if before.spec == *spec {
        return Some(bytes.to_vec());
    }
    let (mut made, order) = if spec.kind == ChartKind::Combo {
        write_mixed(&tree, &before, spec)?
    } else if spec.volume {
        write_volume(&tree, &before, spec)?
    } else {
        write_single(&tree, &before, spec)?
    };
    let names = Names::of(&mut made.root);
    names.marks(&mut made.root, &before.spec, spec, &order);
    Some(made.bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart_spec::LegendPlace;

    fn spec(kind: ChartKind, count: usize) -> ChartSpec {
        let mut spec = ChartSpec::new(ChartKind::Column);
        spec.categories = vec!["1".into(), "2".into(), "3".into()];
        spec.series = (0..count)
            .map(|index| ChartSeries {
                name: format!("계열 {index}"),
                values: vec![Some(3.0 + index as f64), None, Some(5.5)],
                ..ChartSeries::default()
            })
            .collect();
        // What the kind asks of its series.
        spec.set_kind(kind);
        spec
    }

    /// As a file gives it back: every series has its place.
    fn kept(mut spec: ChartSpec) -> ChartSpec {
        for (index, series) in spec.series.iter_mut().enumerate() {
            series.source = Some(index);
        }
        spec
    }

    fn text(part: &[u8]) -> String {
        String::from_utf8(part.to_vec()).unwrap()
    }

    fn every_kind() -> Vec<(ChartSpec, &'static str)> {
        let solid = |kind: ChartKind, stacking: Stacking| {
            let mut spec = spec(kind, 2);
            (spec.solid, spec.stacking) = (true, stacking);
            spec
        };
        let second = |second_plot: SecondPlot| ChartSpec { second_plot, ..spec(ChartKind::Pie, 1) };
        let mut mixed = spec(ChartKind::Combo, 3);
        mixed.series[2].second = true;
        mixed.second_axis = crate::chart_spec::ChartAxis { shown: true, max: Some(40.0), ..Default::default() };
        let surface = |solid: bool, wireframe: bool| ChartSpec { solid, wireframe, ..spec(ChartKind::Surface, 3) };
        let traded = |count: usize| ChartSpec {
            volume: true,
            second_axis: crate::chart_spec::ChartAxis { shown: true, ..Default::default() },
            ..spec(ChartKind::Stock, count)
        };
        vec![
            (surface(true, false), "surface3DChart"),
            (surface(true, true), "surface3DChart"),
            (surface(false, false), "surfaceChart"),
            (surface(false, true), "surfaceChart"),
            (traded(4), "stockChart"),
            (traded(5), "upDownBars"),
            (solid(ChartKind::Column, Stacking::None), "bar3DChart"),
            (solid(ChartKind::Column, Stacking::Percent), "bar3DChart"),
            (solid(ChartKind::Bar, Stacking::Stacked), "bar3DChart"),
            (solid(ChartKind::Pie, Stacking::None), "pie3DChart"),
            (solid(ChartKind::Line, Stacking::None), "line3DChart"),
            (solid(ChartKind::Area, Stacking::None), "area3DChart"),
            (second(SecondPlot::Pie), "ofPieChart"),
            (second(SecondPlot::Bar), "ofPieChart"),
            (spec(ChartKind::Stock, 3), "stockChart"),
            (spec(ChartKind::Stock, 4), "upDownBars"),
            (spec(ChartKind::Bubble, 2), "bubbleChart"),
            (spec(ChartKind::Combo, 3), "lineChart"),
            (mixed, "lineChart"),
        ]
    }

    #[test]
    fn every_kind_comes_back_as_it_was_written() {
        for (spec, local) in every_kind() {
            let part = spec.write(None).unwrap();
            assert!(text(&part).contains(&format!("<c:{local}>")), "{local}: {}", text(&part));
            let back = ChartSpec::read(&part).unwrap();
            let mut want = kept(spec);
            // A 주식형 line is what its look says.
            want.markers = back.markers;
            assert_eq!(back, want, "{local}");
            assert_eq!(back.write(Some(&part)).unwrap(), part, "{local}: an unchanged chart keeps its bytes");
        }
    }

    #[test]
    fn an_edit_keeps_the_kind_and_what_it_does_not_touch() {
        for (spec, local) in every_kind() {
            let part = text(&spec.write(None).unwrap()).replace("</c:plotArea>", "<c:extLst><c:ext uri=\"kept\"/></c:extLst></c:plotArea>");
            let mut spec = ChartSpec::read(part.as_bytes()).unwrap();
            spec.title.text = "바꾼 제목".into();
            spec.legend = Some(LegendPlace::Top);
            spec.series[0].values[1] = Some(7.0);
            spec.series[0].look.fill = Paint::Solid([1, 2, 3]);
            let made = spec.write(Some(part.as_bytes())).unwrap();
            assert!(text(&made).contains("uri=\"kept\"") && text(&made).contains(&format!("<c:{local}>")), "{local}");
            assert_eq!(ChartSpec::read(&made).unwrap(), spec, "{local}");
        }
    }

    #[test]
    fn any_kind_becomes_any_other() {
        let kinds = [ChartKind::Column, ChartKind::Line, ChartKind::Area, ChartKind::Scatter, ChartKind::Bubble, ChartKind::Stock, ChartKind::Combo];
        for (from, local) in every_kind() {
            let part = from.write(None).unwrap();
            for kind in kinds {
                let mut spec = ChartSpec::read(&part).unwrap();
                spec.set_kind(kind);
                spec.solid = false;
                let made = spec.write(Some(&part)).unwrap();
                let back = ChartSpec::read(&made).unwrap();
                let one = spec.series.len() == 1;
                assert_eq!(back.kind, if kind == ChartKind::Combo && one { ChartKind::Column } else { kind }, "{local} to {kind:?}");
                assert_eq!(back.categories, spec.categories, "{local} to {kind:?}");
                for (index, series) in back.series.iter().enumerate() {
                    assert_eq!(series.values, spec.series[index].values, "{local} to {kind:?}");
                    assert_eq!(series.name, spec.series[index].name, "{local} to {kind:?}");
                }
                let made = text(&made);
                for left in ["view3D", "gapDepth", "serAx", "secondPieSize"] {
                    assert!(!made.contains(left), "{local} to {kind:?} leaves {left}");
                }
                assert!(kind == ChartKind::Bubble || !made.contains("bubble"), "{local} to {kind:?}");
            }
        }
    }

    #[test]
    fn marks_and_the_table_go_with_the_kind() {
        let mut spec = spec(ChartKind::Column, 2);
        spec.table = ChartTable { shown: true, keys: true };
        let line = Stroke { paint: Paint::Solid([200, 0, 0]), width: 1.5, dash: 2 };
        spec.series[0].trend = Some(Trend { kind: TrendKind::Polynomial(3), forward: 1.0, equation: true, line: line.clone(), ..Trend::default() });
        spec.series[1].errors = Some(ErrorBars { amount: ErrorAmount::Deviation(2.0), side: ErrorSide::Plus, cap: false, line });
        let part = spec.write(None).unwrap();
        let mut back = ChartSpec::read(&part).unwrap();
        assert_eq!(back, kept(spec));
        back.series[0].trend = Some(Trend { kind: TrendKind::Moving(2), ..Trend::default() });
        back.series[1].errors = None;
        back.table.keys = false;
        let part = back.write(Some(&part)).unwrap();
        assert_eq!(ChartSpec::read(&part).unwrap(), back);
        back.set_kind(ChartKind::Pie);
        let round = text(&back.write(Some(&part)).unwrap());
        assert!(!round.contains("trendline") && !round.contains("errBars") && !round.contains("dTable"));
    }

    #[test]
    fn a_surface_keeps_its_axes_and_turns_between_its_forms() {
        let part = spec(ChartKind::Surface, 3).write(None).unwrap();
        let made = text(&part);
        // 철사 is said first, and the depth axis names the series.
        assert!(made.contains("<c:surfaceChart><c:wireframe val=\"0\"/><c:ser>"), "{made}");
        assert_eq!(made.matches("<c:axId ").count(), 3 + 3, "{made}");
        assert!(made.contains("<c:serAx>") && made.contains("<c:rotX val=\"90\"/>"), "{made}");
        let mut spec = ChartSpec::read(&part).unwrap();
        (spec.solid, spec.wireframe) = (true, true);
        spec.series[1].values[0] = Some(9.0);
        let part = spec.write(Some(&part)).unwrap();
        let made = text(&part);
        assert!(made.contains("<c:surface3DChart><c:wireframe val=\"1\"/>") && !made.contains("<c:rotX val=\"90\"/>"), "{made}");
        assert_eq!(made.matches("<c:serAx>").count(), 1);
        assert_eq!(ChartSpec::read(&part).unwrap(), spec);
        spec.set_kind(ChartKind::Column);
        spec.solid = false;
        let made = text(&spec.write(Some(&part)).unwrap());
        assert!(!made.contains("wireframe") && !made.contains("serAx") && !made.contains("view3D"), "{made}");
    }

    #[test]
    fn the_volume_goes_by_the_main_axis_and_the_prices_by_the_second() {
        let mut plain = spec(ChartKind::Column, 4);
        plain.series[0].name = "거래량".into();
        let part = plain.write(None).unwrap();
        let mut spec = ChartSpec::read(&part).unwrap();
        spec.set_kind(ChartKind::Stock);
        spec.volume = true;
        spec.second_axis = crate::chart_spec::ChartAxis { shown: true, max: Some(20.0), ..Default::default() };
        let part = spec.write(Some(&part)).unwrap();
        let made = text(&part);
        assert_eq!((made.matches("<c:valAx>").count(), made.matches("<c:barChart>").count()), (2, 1), "{made}");
        assert!(made.contains("<c:hiLowLines/>") && made.contains("<c:axPos val=\"r\"/>") && made.contains("Sheet1!$E$2:$E$4"), "{made}");
        let mut back = ChartSpec::read(&part).unwrap();
        assert!(back.volume && back.kind == ChartKind::Stock && back.series[0].name == "거래량" && back.second_axis.max == Some(20.0));
        // One more price makes 시가 and the 양봉/음봉.
        let open = ChartSeries { source: None, ..back.series[1].clone() };
        back.series.insert(1, open);
        let part = back.write(Some(&part)).unwrap();
        assert!(text(&part).contains("upDownBars"));
        let again = ChartSpec::read(&part).unwrap();
        assert_eq!((again.series.len(), again.volume), (5, true));
        let mut alone = again.clone();
        alone.series.remove(0);
        alone.volume = false;
        let made = text(&alone.write(Some(&part)).unwrap());
        assert!(!made.contains("barChart") && made.matches("<c:valAx>").count() == 1, "{made}");
        assert_eq!(ChartSpec::read(made.as_bytes()).unwrap().series.len(), 4);
    }

    #[test]
    fn a_series_moves_between_bars_lines_and_the_second_axis() {
        let part = spec(ChartKind::Column, 3).write(None).unwrap();
        let mut spec = ChartSpec::read(&part).unwrap();
        spec.set_kind(ChartKind::Combo);
        spec.series[0].drawn = Mark::Line;
        spec.series[0].second = true;
        spec.second_axis.shown = true;
        let part = spec.write(Some(&part)).unwrap();
        let mut back = ChartSpec::read(&part).unwrap();
        assert_eq!(back.series.iter().map(|series| (series.drawn, series.second)).collect::<Vec<_>>(),
            [(Mark::Line, true), (Mark::Column, false), (Mark::Line, false)]);
        let made = text(&part);
        assert_eq!((made.matches("<c:valAx>").count(), made.matches("<c:lineChart>").count()), (2, 2));
        assert!(made.contains("Sheet1!$B$2:$B$4") && made.contains("Sheet1!$C$2:$C$4") && made.contains("Sheet1!$D$2:$D$4"), "{made}");
        back.series[0].second = false;
        back.series[0].drawn = Mark::Column;
        let made = text(&back.write(Some(&part)).unwrap());
        assert_eq!((made.matches("<c:valAx>").count(), made.matches("<c:lineChart>").count()), (1, 1));
    }
}
