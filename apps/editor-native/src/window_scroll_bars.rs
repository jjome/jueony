//! The horizontal scroll bar, on the right half of the document tab row as Hangul has it. The row
//! itself is drawn with the other bars; this draws the bar for the view it scrolls and moves it.

use super::*;
use crate::hangul_chrome::palette::{BAR, MUTED, SCROLL_THUMB, SCROLL_TRACK};
use crate::hangul_chrome::{Canvas, Rect as BarRect};
use crate::view_layout::Bar;

/// The arrows at both ends, in DIPs.
const ARROW: f32 = 14.0;

thread_local! {
    /// While the thumb is dragged: where in it the pointer holds it, as a part of the track.
    static GRAB: Cell<Option<f32>> = const { Cell::new(None) };
}

/// The bar in a tab row `width` DIPs wide; none when the tab row is hidden or too narrow.
fn bar_in(width: f32) -> Option<BarRect> {
    let bar = BarRect::new(width * 0.48 + 12.0, 8.0, width - 18.0, crate::hangul_chrome::TAB_ROW - 7.0);
    (crate::hangul_chrome::view_flag("문서 탭") && bar.width() > 40.0).then_some(bar)
}

fn track_of(bar: BarRect) -> BarRect {
    BarRect::new(bar.left + ARROW, bar.top + 2.0, bar.right - ARROW, bar.bottom - 2.0)
}

impl WindowState {
    fn horizontal_thumb(&self, owner: HWND) -> Option<(f32, f32)> {
        let (width, height) = self.document_viewport(owner)?;
        let preview = self.preview.try_borrow().ok()?;
        Some(self.view.get().horizontal_thumb(width, height, preview.sheet()))
    }

    pub(super) fn paint_horizontal_scroll(&self, owner: HWND, canvas: &Canvas<'_>) {
        let Some(bar) = bar_in(canvas.width) else { return };
        // The row's own bar does not follow the view.
        canvas.fill(BarRect::new(bar.left - 5.0, 2.0, canvas.width - 2.0, crate::hangul_chrome::TAB_ROW - 1.0), BAR);
        if !crate::view_layout::shown(Bar::HorizontalScroll) {
            return;
        }
        canvas.fill(bar, SCROLL_TRACK);
        let middle = (bar.top + bar.bottom) / 2.0;
        canvas.path(&[(bar.left + 8.0, middle - 4.0), (bar.left + 4.0, middle), (bar.left + 8.0, middle + 4.0)], MUTED, false, false, 1.0);
        canvas.path(&[(bar.right - 8.0, middle - 4.0), (bar.right - 4.0, middle), (bar.right - 8.0, middle + 4.0)], MUTED, false, false, 1.0);
        if let Some((start, length)) = self.horizontal_thumb(owner) {
            let track = track_of(bar);
            let left = track.left + track.width() * start;
            let right = (left + (track.width() * length).max(18.0)).min(track.right);
            canvas.fill(BarRect::new(left.round(), track.top, right.round(), track.bottom), SCROLL_THUMB);
        }
    }

    /// The bar, from the bottom row's width in DIPs.
    fn horizontal_bar(&self, owner: HWND, row: HWND) -> Option<BarRect> {
        let size = client_size(row)?;
        bar_in(size.width as f32 * 96.0 / dpi(owner).max(1) as f32)
    }

    /// A press on the bottom row: true where the horizontal scroll bar is (or was, while hidden).
    pub(super) fn horizontal_scroll_press(&self, owner: HWND, row: HWND, x: f32, y: f32) -> bool {
        let Some(bar) = self.horizontal_bar(owner, row).filter(|bar| bar.contains(x, y)) else { return false };
        if !crate::view_layout::shown(Bar::HorizontalScroll) {
            return true;
        }
        let track = track_of(bar);
        let steps = if x < track.left {
            -1.0
        } else if x >= track.right {
            1.0
        } else {
            let Some((start, length)) = self.horizontal_thumb(owner) else { return true };
            let at = (x - track.left) / track.width().max(1.0);
            if at < start {
                -6.0
            } else if at >= start + length.max(18.0 / track.width().max(1.0)) {
                6.0
            } else {
                GRAB.set(Some(at - start));
                unsafe { SetCapture(row) };
                return true;
            }
        };
        self.change_view(owner, |view, width, height, sheet| view.scroll(steps, 0.0, width, height, sheet));
        self.refresh_chrome();
        true
    }

    pub(super) fn horizontal_scroll_drag(&self, owner: HWND, row: HWND, x: f32) -> bool {
        let Some(grab) = GRAB.get() else { return false };
        if let Some(track) = self.horizontal_bar(owner, row).map(track_of) {
            let at = (x - track.left) / track.width().max(1.0) - grab;
            self.change_view(owner, |view, width, height, sheet| view.set_horizontal_fraction(at.clamp(0.0, 1.0), width, height, sheet));
            self.refresh_chrome();
        }
        true
    }

    pub(super) fn end_horizontal_scroll(&self) -> bool {
        if GRAB.take().is_none() {
            return false;
        }
        let _ = unsafe { ReleaseCapture() };
        true
    }
}
