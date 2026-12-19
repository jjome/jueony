use jueony_editor_native::view_preferences::{DocumentScroll, ViewPreferences, ZoomPercent};

const DIP_PER_MM: f32 = 96.0 / 25.4;
const GUTTER: f32 = 22.0;
/// Extra room Hangul keeps on the left of a horizontally centred page.
const HORIZONTAL_BIAS: f32 = 7.0;
const SCROLL_STEP: f32 = 52.0;
/// The document tab row and status bar below the document.
#[cfg_attr(not(test), allow(dead_code))]
pub const STATUS_HEIGHT: f32 = crate::hangul_chrome::TAB_ROW + crate::hangul_chrome::STATUS_ROW;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PageDirection {
    Previous,
    Next,
}

#[derive(Clone, Copy)]
pub struct Sheet {
    pub width: f32,
    pub height: f32,
}

impl Sheet {
    pub const A4: Self = Self {
        width: 210.0 * DIP_PER_MM,
        height: 297.0 * DIP_PER_MM,
    };
}

#[derive(Clone, Copy, PartialEq)]
pub struct View {
    zoom: Zoom,
    scroll_x: f32,
    scroll_y: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Zoom {
    Fit,
    FitWidth,
    ActualSize,
    Manual(f32),
}

pub struct Page {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub zoom: f32,
    pub fit: bool,
}

impl View {
    pub const fn fit() -> Self {
        Self {
            zoom: Zoom::Fit,
            scroll_x: 0.0,
            scroll_y: 0.0,
        }
    }

    pub fn actual_size(&mut self) {
        *self = Self {
            zoom: Zoom::ActualSize,
            ..Self::fit()
        };
    }

    pub fn from_preference(preference: ViewPreferences) -> Self {
        let zoom = match preference {
            ViewPreferences::FitPage => Zoom::Fit,
            ViewPreferences::FitWidth => Zoom::FitWidth,
            ViewPreferences::ActualSize => Zoom::ActualSize,
            ViewPreferences::Percent(percent) => Zoom::Manual(f32::from(percent.get()) / 100.0),
        };
        Self { zoom, ..Self::fit() }
    }

    pub fn preference(self) -> ViewPreferences {
        match self.zoom {
            Zoom::Fit => ViewPreferences::FitPage,
            Zoom::FitWidth => ViewPreferences::FitWidth,
            Zoom::ActualSize => ViewPreferences::ActualSize,
            Zoom::Manual(zoom) => ViewPreferences::Percent(
                ZoomPercent::new((zoom * 100.0).round() as u16).expect("manual view zoom is within 15% to 300%"),
            ),
        }
    }

    pub fn reset_scroll(&mut self) {
        self.scroll_x = 0.0;
        self.scroll_y = 0.0;
    }

    /// The zoom when `columns` x `rows` pages share the view (쪽 배열).
    fn zoom_for(self, width: f32, content_height: f32, sheet: Sheet, columns: u32, rows: u32) -> f32 {
        let across = |length: f32, count: u32| (length - 2.0 * GUTTER - (count - 1) as f32 * crate::page_arrangement::GAP).max(1.0) / count as f32;
        match self.zoom {
            Zoom::Fit => (across(width, columns) / sheet.width)
                .min(across(content_height, rows) / sheet.height)
                .min(1.0),
            Zoom::FitWidth => (across(width, columns) / sheet.width).min(3.0),
            Zoom::ActualSize => 1.0,
            Zoom::Manual(scale) => scale,
        }
    }

    /// 쪽 배열's cells in this view and the zoom they are shown at.
    pub(crate) fn cells(self, width: f32, height: f32, sheet: Sheet) -> (crate::page_arrangement::Cells, f32) {
        let content_height = (height - crate::hangul_chrome::bottom_height()).max(1.0);
        // 자동 takes as many pages across as fit at the zoom one page has.
        let single = self.zoom_for(width, content_height, sheet, 1, 1);
        let fitting = (width - 2.0 * GUTTER + crate::page_arrangement::GAP) / (sheet.width * single + crate::page_arrangement::GAP);
        let cells = crate::page_arrangement::cells(if fitting.is_finite() { fitting.max(1.0) as u32 } else { 1 });
        let zoom = if crate::page_arrangement::arrangement() == crate::page_arrangement::Arrangement::Auto { single }
            else { self.zoom_for(width, content_height, sheet, cells.columns, cells.rows) };
        (cells, zoom)
    }

    /// Where the page being edited is in the view: the only page, or its cell of 쪽 배열.
    pub fn page(self, width: f32, height: f32, sheet: Sheet) -> Page {
        let content_height = (height - crate::hangul_chrome::bottom_height()).max(1.0);
        let (cells, zoom) = self.cells(width, height, sheet);
        let page_width = sheet.width * zoom;
        let page_height = sheet.height * zoom;
        let gap = crate::page_arrangement::GAP;
        let (all_width, all_height) = (spread(page_width, cells.columns), spread(page_height, cells.rows));
        let (left, _) = position(width, all_width, self.scroll_x);
        // Hangul centres a page that fits with its left gap 7 DIPs wider than the right one.
        let left = if position(width, all_width, 0.0).1 == 0.0 { left + HORIZONTAL_BIAS / 2.0 } else { left };
        let (top, _) = position(content_height, all_height, self.scroll_y);
        let left = left + cells.column as f32 * (page_width + gap);
        let top = top + cells.row as f32 * (page_height + gap);
        Page {
            left,
            top,
            right: left + page_width,
            bottom: top + page_height,
            zoom,
            fit: matches!(self.zoom, Zoom::Fit),
        }
    }

    pub fn change_zoom(&mut self, wheel_steps: f32, width: f32, height: f32, sheet: Sheet) {
        let current = self.page(width, height, sheet).zoom;
        self.zoom = Zoom::Manual((current * 1.15_f32.powf(wheel_steps)).clamp(0.15, 3.0));
        self.scroll(0.0, 0.0, width, height, sheet);
    }

    pub fn set_zoom_percent(&mut self, percent: ZoomPercent, width: f32, height: f32, sheet: Sheet) {
        self.zoom = Zoom::Manual(f32::from(percent.get()) / 100.0);
        self.scroll(0.0, 0.0, width, height, sheet);
    }

    pub(crate) fn scroll_to_vertical_edge(
        &mut self, edge: PageDirection, width: f32, height: f32, sheet: Sheet,
    ) {
        let (max_x, max_y) = self.scroll_limits(width, height, sheet);
        self.scroll_x = self.scroll_x.min(max_x);
        self.scroll_y = match edge {
            PageDirection::Previous => 0.0,
            PageDirection::Next => max_y,
        };
    }

    pub fn scroll(&mut self, steps_x: f32, steps_y: f32, width: f32, height: f32, sheet: Sheet) {
        let (max_x, max_y) = self.scroll_limits(width, height, sheet);
        self.scroll_x = (self.scroll_x + steps_x * SCROLL_STEP).clamp(0.0, max_x);
        self.scroll_y = (self.scroll_y + steps_y * SCROLL_STEP).clamp(0.0, max_y);
    }

    /// Bring a verified page-local point into view without changing the selection.
    pub fn reveal_page_point(&mut self, x: f32, y: f32, width: f32, height: f32, sheet: Sheet) -> bool {
        let page = self.page(width, height, sheet);
        self.scroll(
            (page.left + x * page.zoom - width * 0.5) / SCROLL_STEP,
            (page.top + y * page.zoom - (height - crate::hangul_chrome::bottom_height()) * 0.5) / SCROLL_STEP,
            width, height, sheet,
        );
        let revealed = self.page(width, height, sheet);
        (0.0..width).contains(&(revealed.left + x * revealed.zoom))
            && (0.0..height - crate::hangul_chrome::bottom_height()).contains(&(revealed.top + y * revealed.zoom))
    }

    /// The vertical scroll thumb as (start, length) fractions of the scrollable height.
    pub fn vertical_thumb(self, width: f32, height: f32, sheet: Sheet) -> (f32, f32) {
        let (_, max_y) = self.scroll_limits(width, height, sheet);
        let content = (height - crate::hangul_chrome::bottom_height()).max(1.0);
        let total = content + max_y;
        (self.scroll_y.clamp(0.0, max_y) / total, content / total)
    }

    /// Scrolls so the thumb starts at `fraction` of the scrollable height.
    pub fn set_vertical_fraction(&mut self, fraction: f32, width: f32, height: f32, sheet: Sheet) {
        let (_, max_y) = self.scroll_limits(width, height, sheet);
        let content = (height - crate::hangul_chrome::bottom_height()).max(1.0);
        self.scroll_y = (fraction * (content + max_y)).clamp(0.0, max_y);
    }

    pub fn saved_scroll(self) -> Option<DocumentScroll> {
        DocumentScroll::new(self.scroll_x, self.scroll_y).ok()
    }

    pub fn restore_scroll(&mut self, scroll: DocumentScroll, width: f32, height: f32, sheet: Sheet) {
        let (max_x, max_y) = self.scroll_limits(width, height, sheet);
        if let Ok(maximum) = DocumentScroll::new(max_x, max_y) {
            (self.scroll_x, self.scroll_y) = scroll.clamped(maximum);
        }
    }

    fn scroll_limits(self, width: f32, height: f32, sheet: Sheet) -> (f32, f32) {
        let (cells, zoom) = self.cells(width, height, sheet);
        let content_height = (height - crate::hangul_chrome::bottom_height()).max(1.0);
        (position(width, spread(sheet.width * zoom, cells.columns), 0.0).1,
            position(content_height, spread(sheet.height * zoom, cells.rows), 0.0).1)
    }

    /// The horizontal scroll thumb as (start, length) fractions of the scrollable width.
    pub fn horizontal_thumb(self, width: f32, height: f32, sheet: Sheet) -> (f32, f32) {
        let (max_x, _) = self.scroll_limits(width, height, sheet);
        let total = width.max(1.0) + max_x;
        (self.scroll_x.clamp(0.0, max_x) / total, width.max(1.0) / total)
    }

    /// Scrolls so the horizontal thumb starts at `fraction` of the scrollable width.
    pub fn set_horizontal_fraction(&mut self, fraction: f32, width: f32, height: f32, sheet: Sheet) {
        let (max_x, _) = self.scroll_limits(width, height, sheet);
        self.scroll_x = (fraction * (width.max(1.0) + max_x)).clamp(0.0, max_x);
    }

    /// Whether the view can still move `steps` down (or up when negative).
    pub fn can_scroll_vertically(self, steps: f32, width: f32, height: f32, sheet: Sheet) -> bool {
        let (_, max_y) = self.scroll_limits(width, height, sheet);
        if steps > 0.0 { self.scroll_y < max_y - 0.5 } else { self.scroll_y > 0.5 }
    }
}

/// The length `count` pages of `length` take beside or under each other.
fn spread(length: f32, count: u32) -> f32 {
    length * count as f32 + count.saturating_sub(1) as f32 * crate::page_arrangement::GAP
}

fn position(viewport: f32, page: f32, scroll: f32) -> (f32, f32) {
    let gutter = GUTTER.min((viewport - 1.0).max(0.0) / 2.0);
    let limit = (page + 2.0 * gutter - viewport).max(0.0);
    if limit == 0.0 {
        ((viewport - page) / 2.0, limit)
    } else {
        (gutter - scroll.clamp(0.0, limit), limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fitted_page_preserves_a4_ratio_and_stays_above_the_status_bar() {
        for (width, height) in [(484.0, 360.0), (1080.0, 800.0), (3200.0, 2100.0)] {
            let page = View::fit().page(width, height, Sheet::A4);
            assert!((page.left + page.right - width - HORIZONTAL_BIAS).abs() < 0.01);
            assert!(page.top >= 0.0 && page.bottom <= height - STATUS_HEIGHT);
            let ratio = (page.right - page.left) / (page.bottom - page.top);
            assert!((ratio - 210.0 / 297.0).abs() < 0.001);
        }
    }

    #[test]
    fn explicit_zoom_and_scroll_are_bounded() {
        let mut view = View::fit();
        view.actual_size();
        assert_eq!(view.page(850.0, 500.0, Sheet::A4).zoom, 1.0);
        view.change_zoom(100.0, 850.0, 500.0, Sheet::A4);
        assert_eq!(view.page(850.0, 500.0, Sheet::A4).zoom, 3.0);
        view.scroll(100.0, 100.0, 850.0, 500.0, Sheet::A4);
        let page = view.page(850.0, 500.0, Sheet::A4);
        assert!((page.right + GUTTER - 850.0).abs() < 0.01);
        assert!((page.bottom + GUTTER - (500.0 - STATUS_HEIGHT)).abs() < 0.01);
    }
}
