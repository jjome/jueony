use std::ops::Range;

pub(super) const MIN_RIGHT_DIP: i32 = 200;
pub(super) const MAX_RIGHT_DIP: i32 = 720;
const MIN_DOCUMENT_DIP: i32 = 320;
const LEFT_DIP: i32 = 240;
const RIGHT_HANDLE_DIP: i32 = 28;

pub(super) struct WorkspaceLayout {
    pub(super) left: Range<i32>,
    pub(super) document: Range<i32>,
    pub(super) right_handle: Range<i32>,
    pub(super) right: Range<i32>,
    pub(super) right_limit_dip: Option<i32>,
}

/// Empty ranges indicate folded or width-suppressed panes. The caller retains
/// requested visibility, so widening the window restores suppressed panes.
pub(super) fn workspace_layout(
    width_px: i32, dpi: u32, left_requested: bool, right_width_dip: Option<i32>, document_focus: bool,
) -> WorkspaceLayout {
    let width = width_px.max(0);
    let minimum = scale(MIN_DOCUMENT_DIP, dpi);
    let left_width = scale(LEFT_DIP, dpi);
    let left_end = if left_requested && !document_focus && width - minimum >= left_width {
        left_width
    } else {
        0
    };
    let handle = scale(RIGHT_HANDLE_DIP, dpi);
    let available = width - left_end - minimum - handle;
    let right_limit_dip = right_width_dip
        .filter(|_| !document_focus && available >= scale(MIN_RIGHT_DIP, dpi))
        .map(|_| {
            // Invert scale's pixel rounding so even an exact pixel fit is admitted.
            let limit = (i64::from(available) * 96 + 47) / i64::from(dpi.max(1));
            limit.min(i64::from(MAX_RIGHT_DIP)) as i32
        });
    let right_width = right_width_dip.zip(right_limit_dip)
        .map_or(0, |(requested, limit)| scale(requested.clamp(MIN_RIGHT_DIP, limit), dpi));
    let right_start = width - right_width;
    let document_end = if right_width == 0 { width } else { right_start - handle };
    WorkspaceLayout {
        left: 0..left_end,
        document: left_end..document_end,
        right_handle: document_end..right_start,
        right: right_start..width,
        right_limit_dip,
    }
}

/// Divide the space below the left-pane buttons without clipping either list.
pub(super) fn reference_pane_height(available: i32, dpi: u32) -> i32 {
    let minimum = scale(60, dpi);
    if available < minimum * 2 {
        return 0;
    }
    (available / 3).max(minimum)
}

pub(in crate::window) fn scale(dip: i32, dpi: u32) -> i32 {
    ((i64::from(dip) * i64::from(dpi.max(1)) + 48) / 96) as i32
}

pub(super) fn unscale(pixels: i32, dpi: u32) -> i32 {
    (i64::from(pixels) * 96 / i64::from(dpi.max(1))) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn n023_fractional_dpi_keeps_chat_pane_at_exact_pixel_fit() {
        let below = workspace_layout(1025, 125, true, Some(360), false);
        assert_eq!(below.document, 313..1025);
        assert!(below.right_handle.is_empty() && below.right.is_empty());
        assert_eq!(below.right_limit_dip, None);

        let exact = workspace_layout(1026, 125, true, Some(360), false);
        assert_eq!(exact.left, 0..313);
        assert_eq!(exact.document, 313..730);
        assert_eq!(exact.right_handle, 730..766);
        assert_eq!(exact.right, 766..1026);
        assert_eq!(exact.right_limit_dip, Some(200));
    }

    #[test]
    fn partitions_client_pixels_and_preserves_document_width_at_supported_dpis() {
        for dpi in [96, 120, 144, 168, 192] {
            for dip in [0, 319, 320, 548, 560, 788, 1100, 1600] {
                let width = scale(dip, dpi);
                let layout = workspace_layout(width, dpi, true, Some(360), false);
                assert_eq!(layout.left.start, 0);
                assert_eq!(layout.left.end, layout.document.start);
                assert_eq!(layout.document.end, layout.right_handle.start);
                assert_eq!(layout.right_handle.end, layout.right.start);
                assert_eq!(layout.right.end, width);
                assert!(layout.document.len() >= width.min(scale(MIN_DOCUMENT_DIP, dpi)) as usize);
            }
        }
    }

    #[test]
    fn folds_each_side_independently_and_restores_after_narrow_or_focus_layout() {
        let right = Some(360);
        let wide = workspace_layout(1100, 96, true, right, false);
        assert_eq!(wide.left, 0..240);
        assert_eq!(wide.right, 740..1100);
        assert!(workspace_layout(1100, 96, false, right, false).left.is_empty());
        assert!(workspace_layout(1100, 96, true, None, false).right.is_empty());
        assert!(workspace_layout(700, 96, true, right, false).right.is_empty());
        assert!(workspace_layout(400, 96, true, right, false).left.is_empty());
        assert_eq!(workspace_layout(1100, 96, true, right, true).document, 0..1100);
        assert_eq!(workspace_layout(1100, 96, true, right, false).document, wide.document);
    }

    #[test]
    fn compact_workspace_keeps_both_lists_visible_when_they_fit() {
        for dpi in [96, 125, 144, 192] {
            let minimum = scale(60, dpi);
            assert_eq!(reference_pane_height(minimum * 2 - 1, dpi), 0);
            assert_eq!(reference_pane_height(minimum * 2, dpi), minimum);
            assert!(minimum > scale(20, dpi));
            assert_eq!(reference_pane_height(minimum * 4, dpi), minimum * 4 / 3);
        }
    }

    #[test]
    fn projects_visible_page_points_inside_the_split_document_body() {
        use crate::{page::{Sheet, View}, pointer::ClientPoint};

        for dpi in [96, 144, 192] {
            for width_dip in [788, 549, 360] {
                let layout = workspace_layout(scale(width_dip, dpi), dpi, true, Some(200), false);
                let size = (layout.document.len() as u32, scale(330, dpi) as u32);
                let mut view = View::fit();
                view.actual_size();
                view.change_zoom(1.0, size.0 as f32 * 96.0 / dpi as f32, 330.0, Sheet::A4);
                let source = (120.0, 140.0);
                let point = ClientPoint::visible_page_point(size, dpi, view, Sheet::A4, source).unwrap();
                assert!(layout.document.contains(&(layout.document.start + point.x)));
                let roundtrip = point.on_page(size, dpi, view, Sheet::A4).unwrap();
                assert!((roundtrip.0 - source.0).abs() < 1.0 && (roundtrip.1 - source.1).abs() < 1.0);
                assert!(ClientPoint::visible_page_point(size, dpi, view, Sheet::A4, (700.0, 900.0)).is_none());
                assert!(ClientPoint::visible_page_point((size.0, 1), dpi, view, Sheet::A4, source).is_none());
            }
        }
    }
}
