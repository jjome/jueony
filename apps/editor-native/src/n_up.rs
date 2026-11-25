use std::fmt;

use jueony_editor_native::{PageOrientation, PageRect};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NUpMode {
    One,
    Two,
    Four,
}

impl NUpMode {
    pub const fn pages_per_sheet(self) -> u32 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Four => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NUpSize {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NUpPage {
    /// Original zero-based document page. The input slice controls output order.
    pub page_index: u32,
    pub size: NUpSize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NUpPlacement {
    pub page_index: u32,
    pub slot: PageRect,
    /// The source page fitted uniformly and centered within the slot.
    pub target: PageRect,
    /// Limits page drawing to the fitted source page, including letterboxed slots.
    pub clip: PageRect,
    /// Destination units per source page unit.
    pub scale: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NUpSheet {
    pub bounds: PageRect,
    /// Occupied slots in row-major order. Unused slots on the final sheet remain blank.
    pub placements: Vec<NUpPlacement>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NUpError {
    InvalidViewport,
    InvalidStock,
    InvalidGutter,
    InvalidMargin,
    SheetOutOfRange,
    SlotOutOfRange,
    InvalidPage { page_index: u32 },
    UnrepresentableGeometry,
}

impl fmt::Display for NUpError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidViewport => "The preview bounds must have finite, positive dimensions",
            Self::InvalidStock => "The portrait paper stock must have finite, positive dimensions",
            Self::InvalidGutter => "The gutter must leave room for each page slot",
            Self::InvalidMargin => "The outer margin must leave room for each page slot",
            Self::SheetOutOfRange => "The requested sheet is outside the selected pages",
            Self::SlotOutOfRange => "The requested slot is outside the print sheet",
            Self::InvalidPage { page_index } => {
                return write!(output, "Source page {page_index} has invalid dimensions");
            }
            Self::UnrepresentableGeometry => "The layout cannot be represented in the preview bounds",
        })
    }
}

impl std::error::Error for NUpError {}

#[derive(Clone, Debug)]
pub struct NUpLayout {
    bounds: PageRect,
    slots: Vec<PageRect>,
}

impl NUpLayout {
    /// Fits the physical sheet into `viewport`, preserving its aspect ratio. The
    /// stock dimensions are supplied in portrait order, with width no greater
    /// than height. The inner gutter is expressed in those same physical units.
    pub fn new(
        viewport: PageRect,
        portrait_stock: NUpSize,
        orientation: PageOrientation,
        mode: NUpMode,
        gutter: f64,
    ) -> Result<Self, NUpError> {
        Self::with_outer_margin(viewport, portrait_stock, orientation, mode, gutter, 0.0)
    }

    /// Fits the full paper in the viewport, then insets the slots by a margin
    /// measured in the same physical units as the portrait stock and gutter.
    pub fn with_outer_margin(
        viewport: PageRect,
        portrait_stock: NUpSize,
        orientation: PageOrientation,
        mode: NUpMode,
        gutter: f64,
        margin: f64,
    ) -> Result<Self, NUpError> {
        if !valid_rect(viewport) {
            return Err(NUpError::InvalidViewport);
        }
        if !valid_size(portrait_stock) || portrait_stock.width > portrait_stock.height {
            return Err(NUpError::InvalidStock);
        }
        if !gutter.is_finite() || gutter < 0.0 {
            return Err(NUpError::InvalidGutter);
        }
        let paper = match orientation {
            PageOrientation::Portrait => portrait_stock,
            PageOrientation::Landscape => NUpSize {
                width: portrait_stock.height,
                height: portrait_stock.width,
            },
        };
        let (columns, rows) = grid(mode, orientation);
        if (columns == 2 && gutter >= paper.width) || (rows == 2 && gutter >= paper.height) {
            return Err(NUpError::InvalidGutter);
        }
        let (bounds, scale) = fit(viewport, paper)?;
        let gap = if mode == NUpMode::One { 0.0 } else { gutter * scale };
        if mode != NUpMode::One && gutter > 0.0 && gap == 0.0 {
            return Err(NUpError::UnrepresentableGeometry);
        }
        if margin == 0.0 {
            return Self::divide(bounds, columns, rows, gap);
        }
        let minimum_width = if columns == 2 { gutter } else { 0.0 };
        let minimum_height = if rows == 2 { gutter } else { 0.0 };
        if !margin.is_finite() || margin < 0.0
            || paper.width - 2.0 * margin <= minimum_width || paper.height - 2.0 * margin <= minimum_height
        {
            return Err(NUpError::InvalidMargin);
        }
        let inset = margin * scale;
        let content = PageRect {
            x: bounds.x + inset, y: bounds.y + inset,
            width: bounds.width - 2.0 * inset, height: bounds.height - 2.0 * inset,
        };
        if inset == 0.0 || !valid_rect(content) {
            return Err(NUpError::UnrepresentableGeometry);
        }
        let mut layout = Self::divide(content, columns, rows, gap)?;
        layout.bounds = bounds;
        Ok(layout)
    }

    /// Divides the device's printable area directly. All coordinates, page sizes,
    /// and the gutter share one physical unit on both axes.
    pub fn for_printable_area(
        bounds: PageRect,
        orientation: PageOrientation,
        mode: NUpMode,
        gutter: f64,
    ) -> Result<Self, NUpError> {
        if !valid_rect(bounds) {
            return Err(NUpError::InvalidViewport);
        }
        let (columns, rows) = grid(mode, orientation);
        if !gutter.is_finite() || gutter < 0.0
            || (columns == 2 && gutter >= bounds.width) || (rows == 2 && gutter >= bounds.height)
        {
            return Err(NUpError::InvalidGutter);
        }
        Self::divide(bounds, columns, rows, if mode == NUpMode::One { 0.0 } else { gutter })
    }

    fn divide(bounds: PageRect, columns: usize, rows: usize, gap: f64) -> Result<Self, NUpError> {
        let x_slots = split_axis(bounds.x, bounds.width, columns, gap)?;
        let y_slots = split_axis(bounds.y, bounds.height, rows, gap)?;
        let mut slots = Vec::with_capacity(columns * rows);
        for &(y, height) in &y_slots[..rows] {
            for &(x, width) in &x_slots[..columns] {
                let slot = PageRect { x, y, width, height };
                if !valid_rect(slot) {
                    return Err(NUpError::UnrepresentableGeometry);
                }
                slots.push(slot);
            }
        }
        Ok(Self { bounds, slots })
    }

    pub fn pages_per_sheet(&self) -> usize {
        self.slots.len()
    }

    pub fn sheet_count(&self, page_count: usize) -> usize {
        page_count.div_ceil(self.pages_per_sheet())
    }

    /// Fits one streamed source page into the requested zero-based sheet slot.
    pub fn place_page(&self, slot_index: usize, page: NUpPage) -> Result<NUpPlacement, NUpError> {
        let slot = *self.slots.get(slot_index).ok_or(NUpError::SlotOutOfRange)?;
        if !valid_size(page.size) {
            return Err(NUpError::InvalidPage { page_index: page.page_index });
        }
        let (target, scale) = fit(slot, page.size)?;
        Ok(NUpPlacement { page_index: page.page_index, slot, target, clip: target, scale })
    }

    /// Computes one zero-based sheet from the caller's ordered page list.
    /// Only this sheet's source dimensions are read.
    pub fn layout_sheet(
        &self,
        sheet_index: usize,
        pages: &[NUpPage],
    ) -> Result<NUpSheet, NUpError> {
        if sheet_index >= self.sheet_count(pages.len()) {
            return Err(NUpError::SheetOutOfRange);
        }
        let start = sheet_index * self.pages_per_sheet();
        let placements = pages[start..]
            .iter()
            .take(self.pages_per_sheet())
            .enumerate()
            .map(|(slot, &page)| self.place_page(slot, page))
            .collect::<Result<_, _>>()?;
        Ok(NUpSheet { bounds: self.bounds, placements })
    }
}

fn grid(mode: NUpMode, orientation: PageOrientation) -> (usize, usize) {
    match (mode, orientation) {
        (NUpMode::One, _) => (1, 1),
        (NUpMode::Two, PageOrientation::Portrait) => (1, 2),
        (NUpMode::Two, PageOrientation::Landscape) => (2, 1),
        (NUpMode::Four, _) => (2, 2),
    }
}

fn valid_size(size: NUpSize) -> bool {
    size.width.is_finite() && size.width > 0.0 && size.height.is_finite() && size.height > 0.0
}

fn valid_rect(rect: PageRect) -> bool {
    let (right, bottom) = (rect.x + rect.width, rect.y + rect.height);
    valid_size(NUpSize { width: rect.width, height: rect.height })
        && rect.x.is_finite() && rect.y.is_finite()
        && right.is_finite() && bottom.is_finite()
        && right > rect.x && bottom > rect.y
}

fn fit(space: PageRect, source: NUpSize) -> Result<(PageRect, f64), NUpError> {
    let scale = (space.width / source.width).min(space.height / source.height);
    if !scale.is_finite() || scale <= 0.0 {
        return Err(NUpError::UnrepresentableGeometry);
    }
    let width = (source.width * scale).min(space.width);
    let height = (source.height * scale).min(space.height);
    let left = space.x + (space.width - width) / 2.0;
    let top = space.y + (space.height - height) / 2.0;
    let fitted = PageRect {
        x: left,
        y: top,
        width: width.min(bounded_extent(left, space.x + space.width)),
        height: height.min(bounded_extent(top, space.y + space.height)),
    };
    if valid_rect(fitted) { Ok((fitted, scale)) } else { Err(NUpError::UnrepresentableGeometry) }
}

fn split_axis(origin: f64, extent: f64, slots: usize, gap: f64) -> Result<[(f64, f64); 2], NUpError> {
    if slots == 1 {
        return Ok([(origin, extent); 2]);
    }
    let end = origin + extent;
    let length = (extent - gap) / 2.0;
    let gap_start = origin + length;
    let gap_end = origin + (length + gap);
    if !(origin < gap_start && gap_start <= gap_end && gap_end < end)
        || (gap > 0.0 && gap_start == gap_end)
    {
        return Err(NUpError::UnrepresentableGeometry);
    }
    Ok([(origin, bounded_extent(origin, gap_start)), (gap_end, bounded_extent(gap_end, end))])
}

fn bounded_extent(start: f64, end: f64) -> f64 {
    let extent = end - start;
    // Re-adding a rounded width must never move the rectangle beyond its clip edge.
    if start + extent > end { extent.next_down() } else { extent }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A4: NUpSize = NUpSize { width: 210.0, height: 297.0 };

    fn rect(x: f64, y: f64, width: f64, height: f64) -> PageRect {
        PageRect { x, y, width, height }
    }

    fn page(page_index: u32, width: f64, height: f64) -> NUpPage {
        NUpPage { page_index, size: NUpSize { width, height } }
    }

    fn check_fitted(source: NUpPage, placement: NUpPlacement) {
        let NUpPlacement { target, slot, clip, scale, .. } = placement;
        assert_eq!(clip, target);
        assert_eq!(source.page_index, placement.page_index);
        assert!(target.x >= slot.x && target.y >= slot.y);
        assert!(target.x + target.width <= slot.x + slot.width);
        assert!(target.y + target.height <= slot.y + slot.height);
        assert!((target.width - source.size.width * scale).abs() < 1e-10);
        assert!((target.height - source.size.height * scale).abs() < 1e-10);
        assert!((target.x - slot.x - (slot.width - target.width) / 2.0).abs() < 1e-10);
        assert!((target.y - slot.y - (slot.height - target.height) / 2.0).abs() < 1e-10);
    }

    #[test]
    fn two_up_splits_on_the_long_axis_and_scales_the_physical_gutter() {
        let pages = [page(6, 90.0, 160.0), page(7, 800.0, 600.0)];
        for (orientation, viewport, slots) in [
            (PageOrientation::Portrait, rect(30.0, -20.0, 210.0, 297.0),
                [rect(30.0, -20.0, 210.0, 145.0), rect(30.0, 132.0, 210.0, 145.0)]),
            (PageOrientation::Landscape, rect(-90.0, 20.0, 594.0, 420.0),
                [rect(-90.0, 20.0, 290.0, 420.0), rect(214.0, 20.0, 290.0, 420.0)]),
        ] {
            let layout = NUpLayout::new(viewport, A4, orientation, NUpMode::Two, 7.0).unwrap();
            assert_eq!(layout.pages_per_sheet(), 2);
            assert_eq!(layout.sheet_count(pages.len()), 1);
            let sheet = layout.layout_sheet(0, &pages).unwrap();
            assert_eq!(sheet.bounds, viewport);
            for ((&source, placement), slot) in pages.iter().zip(sheet.placements).zip(slots) {
                assert_eq!(placement.slot, slot);
                check_fitted(source, placement);
            }
        }
    }

    #[test]
    fn printable_area_keeps_exact_bounds_and_streams_into_a_selected_slot() {
        let viewport = rect(11.0, 6.5, 100.0, 108.0);
        let layout = NUpLayout::for_printable_area(viewport, PageOrientation::Landscape, NUpMode::Two, 6.0).unwrap();
        let sources = [page(7, 10.0, 10.0), page(8, 10.0, 14.0)];
        let sheet = layout.layout_sheet(0, &sources).unwrap();
        assert_eq!(sheet.bounds, viewport);
        assert_eq!(sheet.placements[0].slot, rect(11.0, 6.5, 47.0, 108.0));
        assert_eq!(sheet.placements[1].slot, rect(64.0, 6.5, 47.0, 108.0));
        assert_eq!(layout.place_page(1, sources[1]).unwrap(), sheet.placements[1]);
        assert_eq!(layout.place_page(2, sources[0]), Err(NUpError::SlotOutOfRange));
        assert!(matches!(NUpLayout::for_printable_area(viewport, PageOrientation::Landscape, NUpMode::Two, 100.0),
            Err(NUpError::InvalidGutter)));
    }

    #[test]
    fn four_up_places_mixed_sizes_in_selected_order_and_keeps_last_sheet_slots() {
        let pages = [page(5, 90.0, 160.0), page(1, 400.0, 500.0), page(8, 60.0, 30.0),
            page(3, 1.0, 14.0), page(11, 6.0, 4.0)];
        let viewport = rect(-500.0, -300.0, 400.0, 420.0);
        let layout = NUpLayout::new(viewport, A4, PageOrientation::Portrait, NUpMode::Four, 6.0).unwrap();
        assert_eq!(layout.pages_per_sheet(), 4);
        assert_eq!(layout.sheet_count(pages.len()), 2);
        assert_eq!(layout.sheet_count(usize::MAX), usize::MAX / 4 + 1);
        let first = layout.layout_sheet(0, &pages).unwrap();
        let second = layout.layout_sheet(1, &pages).unwrap();
        assert_eq!(first.bounds, second.bounds);
        assert!(first.bounds.x > viewport.x && first.bounds.y == viewport.y);
        assert!((first.bounds.width / first.bounds.height - A4.width / A4.height).abs() < 1e-12);
        assert_eq!(first.placements.iter().map(|p| p.page_index).collect::<Vec<_>>(), [5, 1, 8, 3]);
        let [a, b, c, d] = first.placements.as_slice() else { panic!("the first sheet needs four slots") };
        assert_eq!(a.slot.y, b.slot.y);
        assert_eq!(c.slot.y, d.slot.y);
        assert_eq!(a.slot.x, c.slot.x);
        assert_eq!(b.slot.x, d.slot.x);
        assert!(a.slot.x + a.slot.width < b.slot.x && a.slot.y + a.slot.height < c.slot.y);
        assert_eq!(second.placements.len(), 1);
        assert_eq!(second.placements[0].slot, a.slot);
        for (&source, placement) in pages.iter().zip(first.placements.into_iter().chain(second.placements)) {
            check_fitted(source, placement);
        }
    }

    #[test]
    fn one_page_centers_the_oriented_sheet_and_keeps_the_full_slot() {
        let preview = rect(-11.0, -80.0, 400.0, 700.0);
        let layout = NUpLayout::new(preview, A4, PageOrientation::Landscape, NUpMode::One, 24.0).unwrap();
        let pages = [page(99, 612.0, 792.0), page(6, 400.0, 100.0)];
        assert_eq!(layout.pages_per_sheet(), 1);
        assert_eq!(layout.sheet_count(pages.len()), 2);
        let sheet = layout.layout_sheet(1, &pages).unwrap();
        assert_eq!(sheet.bounds.x, preview.x);
        assert_eq!(sheet.bounds.width, preview.width);
        assert!(sheet.bounds.y > preview.y);
        assert_eq!(sheet.placements[0].slot, sheet.bounds);
        check_fitted(pages[1], sheet.placements[0]);
    }

    #[test]
    fn zero_gutter_keeps_touching_cells_disjoint_and_clip_inside_each_page() {
        let viewport = rect(-19.25, 61.75, 391.1234, 188.8579);
        let layout = NUpLayout::new(viewport, A4, PageOrientation::Landscape, NUpMode::Four, 0.0).unwrap();
        let pages = [page(4, 20.0, 31.0); 4];
        let sheet = layout.layout_sheet(0, &pages).unwrap();
        let [a, b, c, d] = sheet.placements.as_slice() else { panic!("expected four slots") };
        assert!(a.slot.x + a.slot.width <= b.slot.x && c.slot.x + c.slot.width <= d.slot.x);
        assert!(a.slot.y + a.slot.height <= c.slot.y && b.slot.y + b.slot.height <= d.slot.y);
        for (&source, placement) in pages.iter().zip(sheet.placements) {
            check_fitted(source, placement);
        }
    }

    #[test]
    fn outer_margin_preserves_paper_and_insets_both_grids() {
        let viewport = rect(10.0, 20.0, 528.0, 408.0);
        let letter = NUpSize { width: 816.0, height: 1056.0 };
        for mode in [NUpMode::Two, NUpMode::Four] {
            let layout = NUpLayout::with_outer_margin(
                viewport, letter, PageOrientation::Landscape, mode, 16.0, 96.0,
            ).unwrap();
            assert_eq!(layout.bounds, viewport);
            let first = layout.place_page(0, page(4, 1.0, 1.0)).unwrap().slot;
            assert_eq!(first, rect(58.0, 68.0, 212.0, if mode == NUpMode::Two { 312.0 } else { 152.0 }));
            let last = layout.place_page(layout.pages_per_sheet() - 1, page(0, 1.0, 1.0)).unwrap().slot;
            assert_eq!(last.x + last.width, 490.0);
            assert_eq!(last.y + last.height, 380.0);
        }
        for margin in [-1.0, f64::NAN, f64::INFINITY, 400.0, 408.0] {
            assert_eq!(
                NUpLayout::with_outer_margin(viewport, letter, PageOrientation::Landscape, NUpMode::Four, 16.0, margin)
                    .unwrap_err(),
                NUpError::InvalidMargin,
            );
        }
    }

    #[test]
    fn invalid_and_unrepresentable_inputs_fail_without_partial_layout() {
        let viewport = rect(0.0, 0.0, 100.0, 100.0);
        let create = |viewport, stock, gutter| {
            NUpLayout::new(viewport, stock, PageOrientation::Portrait, NUpMode::Four, gutter)
        };
        for invalid in [rect(1e100, 0.0, 1.0, 1.0), rect(f64::MAX, 0.0, f64::MAX, 1.0),
            rect(0.0, 0.0, 0.0, 1.0), rect(0.0, f64::NAN, 1.0, 1.0)]
        {
            assert!(matches!(create(invalid, A4, 0.0), Err(NUpError::InvalidViewport)));
        }
        for invalid in [NUpSize { width: 297.0, height: 210.0 }, NUpSize { width: f64::INFINITY, height: 2.0 }] {
            assert!(matches!(create(viewport, invalid, 0.0), Err(NUpError::InvalidStock)));
        }
        for gutter in [-1.0, 210.0, f64::NAN, f64::INFINITY] {
            assert!(matches!(create(viewport, A4, gutter), Err(NUpError::InvalidGutter)));
        }
        assert!(matches!(create(viewport, A4, 1.0e-300), Err(NUpError::UnrepresentableGeometry)));
        let layout = create(viewport, A4, 0.0).unwrap();
        assert_eq!(layout.sheet_count(0), 0);
        assert_eq!(layout.layout_sheet(0, &[]), Err(NUpError::SheetOutOfRange));
        let pages = [page(48, 1.0, 1.0), page(21, 0.0, 2.0)];
        assert_eq!(layout.layout_sheet(usize::MAX, &pages), Err(NUpError::SheetOutOfRange));
        assert_eq!(layout.layout_sheet(0, &pages), Err(NUpError::InvalidPage { page_index: 21 }));
        let unrepresentable = [page(12, f64::MIN_POSITIVE, f64::MAX)];
        assert_eq!(layout.layout_sheet(0, &unrepresentable), Err(NUpError::UnrepresentableGeometry));
    }
}
