use crate::page::{Sheet, View};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClientPoint {
    pub x: i32,
    pub y: i32,
}

impl ClientPoint {
    /// Project a page point into the visible body, in document-client pixels.
    pub fn visible_page_point(
        (width, height): (u32, u32), dpi: u32, view: View, sheet: Sheet, (x, y): (f64, f64),
    ) -> Option<Self> {
        if dpi == 0 || !x.is_finite() || !y.is_finite()
            || x < 0.0 || y < 0.0 || x >= f64::from(sheet.width) || y >= f64::from(sheet.height)
        {
            return None;
        }
        let scale = dpi as f32 / 96.0;
        let height_dip = height as f32 / scale;
        let page = view.page(width as f32 / scale, height_dip, sheet);
        let x = ((page.left + x as f32 * page.zoom) * scale).round();
        let y = ((page.top + y as f32 * page.zoom) * scale).round();
        let bottom = height.saturating_sub((crate::hangul_chrome::bottom_height() * scale).ceil() as u32);
        if !(0.0..width as f32).contains(&x) || !(0.0..bottom as f32).contains(&y) {
            return None;
        }
        Some(Self { x: x as i32, y: y as i32 })
    }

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
        if y >= height_dip - crate::hangul_chrome::bottom_height() {
            return None;
        }
        let page = view.page(width as f32 * dip_per_pixel, height_dip, sheet);
        if x < page.left || x >= page.right || y < page.top || y >= page.bottom {
            return None;
        }
        Some((f64::from((x - page.left) / page.zoom), f64::from((y - page.top) / page.zoom)))
    }

    pub fn on_page_below(
        self,
        client_pixels: (u32, u32),
        dpi: u32,
        view: View,
        sheet: Sheet,
        top_pixels: u32,
    ) -> Option<(f64, f64)> {
        let (width, height) = client_pixels;
        let body_height = height.checked_sub(top_pixels)?;
        let y = self.y.checked_sub(i32::try_from(top_pixels).ok()?)?;
        Self { y, ..self }.on_page((width, body_height), dpi, view, sheet)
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

    #[test]
    fn maps_scrolled_body_under_an_integer_pixel_header_at_96_and_144_dpi() {
        for (dpi, client, top) in [(96, (800, 600), 38), (144, (1200, 900), 67)] {
            let px_per_dip = dpi as f32 / 96.0;
            let (width, height) = (client.0 as f32 / px_per_dip, (client.1 - top) as f32 / px_per_dip);
            let mut view = View::fit();
            view.actual_size();
            view.change_zoom(1.0, width, height, Sheet::A4);
            view.scroll(1.0, 2.0, width, height, Sheet::A4);
            let page = view.page(width, height, Sheet::A4);
            let point = ClientPoint {
                x: ((page.left + 200.0 * page.zoom) * px_per_dip).round() as i32,
                y: top as i32 + ((page.top + 220.0 * page.zoom) * px_per_dip).round() as i32,
            };
            let (x, y) = point.on_page_below(client, dpi, view, Sheet::A4, top).unwrap();
            assert!((x - 200.0).abs() < 1.0 && (y - 220.0).abs() < 1.0);
            assert!(ClientPoint { y: top as i32 - 1, ..point }
                .on_page_below(client, dpi, view, Sheet::A4, top).is_none());
            assert!(ClientPoint { y: client.1 as i32 - 2, ..point }
                .on_page_below(client, dpi, view, Sheet::A4, top).is_none());
            assert_eq!(point.on_page_below(client, dpi, view, Sheet::A4, 0),
                point.on_page(client, dpi, view, Sheet::A4));
        }
    }

    #[test]
    fn excludes_tiny_clients_whose_header_or_status_occupies_the_body() {
        let point = ClientPoint { x: 10, y: 20 };
        for (height, top) in [(50, 50), (50, 60), (45, 2), (100, u32::MAX)] {
            assert!(point.on_page_below((200, height), 144, View::fit(), Sheet::A4, top).is_none());
        }
    }
}
