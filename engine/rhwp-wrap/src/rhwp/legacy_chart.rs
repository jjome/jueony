//! Old 한글 charts: an OLE object whose storage holds only the chart server's own `Contents`. Its
//! data, title and kind are read into a chart that can be edited; the first edit stores it as a
//! chart of today in the same object.
use ::rhwp::ole_chart::{parse_ole_chart_contents, render_ole_chart_svg_fragment_with_contents, scan_legacy_grid, OleChart, SeriesAxis};
use ::rhwp::parser::ole_container::{parse_ole_container, OleContainer};

use crate::chart_spec::{ChartAxis, ChartKind, ChartSeries, ChartSpec, LegendPlace, Mark, Paint, Rgb};

/// Whether `container` is a chart kept only the old way.
pub(super) fn holds_legacy_chart(container: &OleContainer) -> bool {
    !container.has_ooxml_chart() && container.raw_contents.as_deref().is_some_and(|contents| parse_ole_chart_contents(contents).is_ok())
}

/// The chart part made of the old chart in `storage`, as its first edit stores it.
pub(super) fn legacy_chart_part(storage: &[u8]) -> Option<Vec<u8>> {
    let container = parse_ole_container(storage)?;
    if container.has_ooxml_chart() {
        return None;
    }
    chart_of(container.raw_contents.as_deref()?)?.write(None)
}

/// The chart server's number for the kind of chart. It stands before the class name of the window
/// data that ends the stream.
fn kind_code(contents: &[u8]) -> Option<i16> {
    const WINDOW: &[u8] = b"VtWindow\0";
    let at = contents.windows(WINDOW.len()).rposition(|bytes| bytes == WINDOW)?;
    let start = at.checked_sub(12)?;
    let named = contents.get(at - 2..at)? == (WINDOW.len() as u16).to_le_bytes();
    let last = contents.len() - at - WINDOW.len() <= 64;
    let code = i16::from_le_bytes([contents[start], contents[start + 1]]);
    (named && last).then_some(code)
}

/// The kind a number names, and whether it is 3차원. 혼합형 is known to be 9; the others are in the
/// order the server's documents give them.
fn kind_of(code: Option<i16>) -> (ChartKind, bool) {
    match code {
        Some(0 | 12) => (ChartKind::Column, true),
        Some(2 | 6) => (ChartKind::Line, true),
        Some(3 | 7) => (ChartKind::Line, false),
        Some(4) => (ChartKind::Area, true),
        Some(5) => (ChartKind::Area, false),
        Some(8 | 9) => (ChartKind::Combo, false),
        Some(10) => (ChartKind::Bar, true),
        Some(11 | 21) => (ChartKind::Bar, false),
        Some(13) => (ChartKind::Pie, true),
        Some(14) => (ChartKind::Pie, false),
        Some(15) => (ChartKind::Doughnut, false),
        Some(16) => (ChartKind::Scatter, false),
        Some(17 | 18) => (ChartKind::Radar, false),
        Some(20) => (ChartKind::Stock, false),
        _ => (ChartKind::Column, false),
    }
}

/// The values of series `index`, with the empty cells the engine's chart has as 0.
fn values_of(contents: &[u8], chart: &OleChart, index: usize) -> Vec<Option<f64>> {
    let grid = scan_legacy_grid(contents).ok();
    chart.series[index]
        .values
        .iter()
        .enumerate()
        .map(|(row, value)| {
            let Some(grid) = &grid else { return Some(*value) };
            let (series, category) = (index as u16 + 1, row as u16 + 1);
            let (row, column) = if chart.series_axis == SeriesAxis::Rows { (series, category) } else { (category, series) };
            grid.number(grid.data_row_at(row), grid.data_col_at(column))
        })
        .map(|value| value.filter(|value| value.is_finite()))
        .collect()
}

fn color(text: &str) -> Option<Rgb> {
    let value = u32::from_str_radix(text.get(..6)?, 16).ok()?;
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

/// How each series of a 혼합형 is drawn, and its colour, as the engine draws the old chart: the
/// columns before the lines.
fn mixture(contents: &[u8], chart: &OleChart) -> Option<Vec<(Mark, Rgb)>> {
    let svg = render_ole_chart_svg_fragment_with_contents(chart, contents, [0.0, 0.0, 400.0, 300.0], 0);
    if !svg.contains("legacy-mixed") {
        return None;
    }
    let rows = chart.categories.len().max(1);
    let after = |tag: &str, name: &str| color(tag.split_once(name)?.1);
    let columns = svg.split("<rect ").skip(1).filter_map(|tag| after(tag.split('>').next()?, "fill=\"#")).step_by(rows).map(|color| (Mark::Column, color));
    let lines = svg.split("<path ").skip(1).map(|tag| tag.split('>').next().unwrap_or("")).filter(|tag| tag.contains("stroke-linejoin"));
    let lines = lines.filter_map(|tag| after(tag, "stroke=\"#")).map(|color| (Mark::Line, color));
    let found: Vec<(Mark, Rgb)> = columns.chain(lines).collect();
    (found.len() == chart.series.len()).then_some(found)
}

fn chart_of(contents: &[u8]) -> Option<ChartSpec> {
    let chart = parse_ole_chart_contents(contents).ok()?;
    let (kind, solid) = kind_of(kind_code(contents));
    let mut spec = ChartSpec::new(ChartKind::Column);
    spec.categories = chart.categories.clone();
    spec.series = chart
        .series
        .iter()
        .enumerate()
        .map(|(index, series)| ChartSeries {
            name: series.name.clone().unwrap_or_else(|| format!("계열 {}", index + 1)),
            values: values_of(contents, &chart, index),
            ..ChartSeries::default()
        })
        .collect();
    spec.title.shown = chart.title.is_some();
    spec.title.text = chart.title.clone().unwrap_or_default();
    spec.legend = (spec.series.len() > 1 || kind.round()).then_some(LegendPlace::Right);
    if kind == ChartKind::Scatter {
        // Its columns are pairs of an x and a y; one x for all makes a 분산형 of today.
        let pairs = spec.series.len() / 2;
        let shared = pairs > 0 && spec.series.len() % 2 == 0 && spec.series[0].values.iter().all(Option::is_some)
            && (0..pairs).all(|pair| spec.series[2 * pair].values == spec.series[0].values);
        if !shared {
            spec.set_kind(ChartKind::Line);
            return spec.valid().then_some(spec);
        }
        spec.categories = spec.series[0].values.iter().flatten().map(f64::to_string).collect();
        let mut index = 0;
        spec.series.retain(|_| {
            index += 1;
            index % 2 == 0
        });
    }
    spec.set_kind(kind);
    spec.solid = solid;
    if kind == ChartKind::Combo {
        if let Some(found) = mixture(contents, &chart) {
            for (series, (mark, color)) in spec.series.iter_mut().zip(found) {
                series.look.fill = Paint::Solid(color);
                // The engine reads only old charts whose lines have an axis of their own.
                (series.drawn, series.second) = (mark, mark == Mark::Line);
            }
            spec.second_axis = ChartAxis { shown: true, ..ChartAxis::default() };
        }
    }
    if kind == ChartKind::Stock {
        for series in &mut spec.series {
            series.look.line.paint = Paint::None;
        }
    }
    spec.valid().then_some(spec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CommentParagraph, DrawnContent, NewDocument, ObjectPath, PageLength, PageObjectKind, PageRange};

    /// Writes an old chart's `Contents` as its server does.
    struct Writer {
        out: Vec<u8>,
        types: Vec<&'static str>,
        objects: i32,
    }

    impl Writer {
        fn short(&mut self, value: u16) {
            self.out.extend_from_slice(&value.to_le_bytes());
        }

        fn long(&mut self, value: i32) {
            self.out.extend_from_slice(&value.to_le_bytes());
        }

        fn class(&mut self, name: &'static str) {
            if let Some(at) = self.types.iter().position(|known| *known == name) {
                return self.long(at as i32 + 2);
            }
            self.types.push(name);
            self.long(self.types.len() as i32 + 1);
            self.short(name.len() as u16);
            self.out.extend_from_slice(name.as_bytes());
            self.short(1);
        }

        fn cell(&mut self, text: &str) {
            if text.is_empty() {
                return self.long(-1);
            }
            self.objects += 1;
            self.long(1_000 + self.objects);
            if let Ok(value) = text.parse::<f64>() {
                self.class("VtDouble\0");
                self.out.extend_from_slice(&value.to_le_bytes());
                self.short(u16::MAX);
            } else {
                self.class("VtString\0");
                let mut payload = vec![b'?', 0, 0];
                payload.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
                payload.extend([0, 0]);
                self.short(payload.len() as u16);
                self.out.extend(payload);
                self.out.push(0);
            }
            self.class("VtValue\0");
            self.class("VtObject\0");
        }
    }

    fn contents(rows: &[&[&str]], kind: i16) -> Vec<u8> {
        let mut writer = Writer { out: vec![0; 0x60], types: Vec::new(), objects: 0 };
        for (at, word) in [(0, 0x0001_0000_u32), (4, 0x20), (8, 0x20), (12, 0x60)] {
            writer.out[at..at + 4].copy_from_slice(&word.to_le_bytes());
        }
        let (height, width) = (rows.len() as u16, rows[0].len() as u16);
        writer.class("VtDataGrid\0");
        writer.class("VtMatrix\0");
        writer.class("VtCollection\0");
        writer.short(height * width);
        writer.class("VtObject\0");
        writer.short(height);
        writer.short(width);
        for text in rows.iter().flat_map(|row| row.iter()) {
            writer.cell(text);
        }
        for count in [1, 1, width - 1, height - 1] {
            writer.short(count);
        }
        writer.out.extend_from_slice(b"VtPlot\0");
        writer.short(kind as u16);
        writer.long(0);
        writer.class("VtWindow\0");
        writer.class("VtObject\0");
        writer.short(0);
        writer.out
    }

    const ROWS: &[&[&str]] = &[&["", "봄", "여름", "가을"], &["판매", "4.5", "", "-2"], &["재고", "1", "2", "3"]];

    #[test]
    fn data_and_kind_are_read() {
        let spec = chart_of(&contents(ROWS, 14)).unwrap();
        assert_eq!((spec.kind, spec.solid, spec.title.shown), (ChartKind::Pie, false, false));
        assert_eq!(spec.categories, ["봄", "여름", "가을"]);
        assert_eq!(spec.series[0].values, [Some(4.5), None, Some(-2.0)]);
        assert_eq!((spec.series[1].name.as_str(), spec.series.len()), ("재고", 2));
        for code in -1..30 {
            assert!(chart_of(&contents(ROWS, code)).unwrap().write(None).is_some(), "{code}");
        }
        let shared: &[&[&str]] = &[&["", "하나", "둘"], &["x", "1", "2"], &["y", "5", "6"]];
        let spec = chart_of(&contents(shared, 16)).unwrap();
        assert_eq!((spec.kind, spec.categories, spec.series.len()), (ChartKind::Scatter, vec!["1".to_owned(), "2".to_owned()], 1));
        assert!(chart_of(b"not a chart").is_none());
    }

    #[test]
    fn the_first_edit_makes_it_a_chart_of_today_in_its_place() {
        let mut document = crate::new_document(NewDocument::A4Portrait).unwrap();
        let anchor = crate::BodyParagraph { section: 0, paragraph: 0 };
        let mut spec = ChartSpec::new(ChartKind::Column);
        spec.categories = vec!["하나".into()];
        spec.series = vec![ChartSeries { values: vec![Some(1.0)], ..ChartSeries::default() }];
        let new = DrawnContent::Chart { spec: Box::new(spec), source: Vec::new() };
        let control = document.insert_drawn_content(&CommentParagraph::Body(anchor), 0, &new, PageLength(30_000), PageLength(18_000)).unwrap();
        let path = ObjectPath { section: 0, paragraph: 0, steps: Vec::new(), control };
        let old = contents(ROWS, 3);
        let storage = ::rhwp::serializer::mini_cfb::build_cfb(&[("Contents", old.as_slice())]).unwrap();
        assert!(document.inner.core.replace_ole_data(1, &storage));
        assert!(document.inner.core.ole_data_users(1) == 1);

        let Some(DrawnContent::Chart { mut spec, source }) = document.drawn_content(&path) else { panic!("an old chart is read") };
        assert_eq!((spec.kind, spec.series.len()), (ChartKind::Line, 2));
        assert!(!document.set_drawn_content(&path, &DrawnContent::Chart { spec: spec.clone(), source: source.clone() }).unwrap());
        spec.series[0].values[1] = Some(9.0);
        assert!(document.set_drawn_content(&path, &DrawnContent::Chart { spec: spec.clone(), source }).unwrap());
        let Some(DrawnContent::Chart { spec: kept, .. }) = document.drawn_content(&path) else { panic!("the new chart is read") };
        assert_eq!(kept, spec);
        let page = &document.layout(PageRange(0..1)).unwrap().pages[0];
        assert_eq!(page.drawings.objects[0].kind, PageObjectKind::Chart);
    }
}
