use crate::page::{STATUS_HEIGHT, Sheet, View};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClientPoint {
    pub x: i32,
    pub y: i32,
}

impl ClientPoint {
    pub fn from_mouse_parameter(parameter: isize) -> Self {
        Self {
            x: i32::from(parameter as u16 as i16),
            y: i32::from((parameter >> 16) as u16 as i16),
        }
    }

    pub fn on_page(
        self,
        client_pixels: (u32, u32),
        dpi: u32,
        view: View,
        sheet: Sheet,
    ) -> Option<(f64, f64)> {
        let (width, height) = client_pixels;
        if dpi == 0 || self.x < 0 || self.y < 0 || self.x as u32 >= width || self.y as u32 >= height
            || !sheet.width.is_finite() || !sheet.height.is_finite()
            || sheet.width <= 0.0 || sheet.height <= 0.0
        {
            return None;
        }
        let dip_per_pixel = 96.0 / dpi as f32;
        let height_dip = height as f32 * dip_per_pixel;
        let x = self.x as f32 * dip_per_pixel;
        let y = self.y as f32 * dip_per_pixel;
        if y >= height_dip - STATUS_HEIGHT {
            return None;
        }
        let page = view.page(width as f32 * dip_per_pixel, height_dip, sheet);
        if x < page.left || x >= page.right || y < page.top || y >= page.bottom {
            return None;
        }
        Some((f64::from((x - page.left) / page.zoom), f64::from((y - page.top) / page.zoom)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_signed_mouse_coordinates() {
        let value = ((-28i16 as u16 as isize) << 16) | (-6i16 as u16 as isize);
        assert_eq!(ClientPoint::from_mouse_parameter(value), ClientPoint { x: -6, y: -28 });
    }

    #[test]
    fn maps_a_fitted_page_center_from_a_150_percent_client() {
        let view = View::fit();
        let sheet = Sheet::A4;
        let page = view.page(800.0, 600.0, sheet);
        let client = ClientPoint {
            x: ((page.left + page.right) * 0.75).round() as i32,
            y: ((page.top + page.bottom) * 0.75).round() as i32,
        };
        let (x, y) = client.on_page((1200, 900), 144, view, sheet).unwrap();
        assert!((x - f64::from(sheet.width) / 2.0).abs() < 1.0);
        assert!((y - f64::from(sheet.height) / 2.0).abs() < 1.0);
    }

    #[test]
    fn maps_the_same_document_point_after_zoom_and_scroll_at_150_percent() {
        let mut view = View::fit();
        view.actual_size();
        view.change_zoom(1.0, 800.0, 600.0, Sheet::A4);
        view.scroll(1.0, 2.0, 800.0, 600.0, Sheet::A4);
        let page = view.page(800.0, 600.0, Sheet::A4);
        let client = ClientPoint {
            x: ((page.left + 200.0 * page.zoom) * 1.5).round() as i32,
            y: ((page.top + 220.0 * page.zoom) * 1.5).round() as i32,
        };
        assert!(page.left < 0.0 && page.top < 0.0);
        let (x, y) = client.on_page((1200, 900), 144, view, Sheet::A4).unwrap();
        assert!((x - 200.0).abs() < 1.0);
        assert!((y - 220.0).abs() < 1.0);
    }

    #[test]
    fn excludes_a_window_margin_and_status_area_even_while_zoomed() {
        let mut view = View::fit();
        view.actual_size();
        for point in [
            ClientPoint { x: -7, y: 100 },
            ClientPoint { x: 0, y: 0 },
            ClientPoint { x: 500, y: 582 },
        ] {
            assert!(point.on_page((900, 600), 96, view, Sheet::A4).is_none());
        }
        assert!(ClientPoint { x: 500, y: 500 }.on_page((900, 600), 96, view, Sheet::A4).is_some());
    }
}
