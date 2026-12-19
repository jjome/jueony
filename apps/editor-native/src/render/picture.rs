use std::cell::OnceCell;
use std::io::Cursor;
use std::mem;

use jueony_editor_native::{BodyObjectAddress, PagePicture, PagePngBackground, PageRect, view_preferences::DocumentContentFingerprint};
use windows::Win32::Foundation::D2DERR_RECREATE_TARGET;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, ID2D1Bitmap, ID2D1RenderTarget,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::Result;

use super::{Page, PaintedPicture, document_rect, page_rect};

// Match the wrapper's static PNG bounds before allocating a pixel buffer.
const MAX_PNG_BYTES: usize = 16 * 1024 * 1024;
const MAX_SIDE: u32 = 4096;
const MAX_IMAGE_BYTES: usize = MAX_SIDE as usize * MAX_SIDE as usize * 4;
const MAX_FRAME_PNG_BYTES: usize = 32 * 1024 * 1024;
const MAX_FRAME_BITMAP_BYTES: usize = 64 * 1024 * 1024;
const MAX_FRAME_DECODE_BYTES: usize = 2 * MAX_FRAME_BITMAP_BYTES;
const MAX_FRAME_PICTURES: usize = 128;

#[derive(Default)]
pub(super) struct PictureCache {
    entries: Vec<CachedBitmap>,
}

struct CachedBitmap {
    source: Vec<u8>,
    payload: OnceCell<DocumentContentFingerprint>,
    bitmap: ID2D1Bitmap,
    bytes: usize,
}

impl CachedBitmap {
    fn draw_picture(&self, destination: D2D_RECT_F, owner: Option<(BodyObjectAddress, bool)>) -> DrawPicture {
        let owner = owner.map(|(owner, inline)| {
            if inline {
                PaintedPictureOwner::Inline(PaintedPicture {
                    owner, payload: *self.payload.get_or_init(|| DocumentContentFingerprint::of(&self.source)),
                })
            } else {
                PaintedPictureOwner::Floating(owner)
            }
        });
        DrawPicture { destination, bitmap: self.bitmap.clone(), owner }
    }
}

#[derive(Clone, Copy)]
pub(super) enum PaintedPictureOwner {
    Inline(PaintedPicture),
    Floating(BodyObjectAddress),
}

pub(super) struct DrawPicture {
    destination: D2D_RECT_F,
    bitmap: ID2D1Bitmap,
    owner: Option<PaintedPictureOwner>,
}

pub(super) struct DrawPageBackground {
    clip: D2D_RECT_F,
    pictures: Vec<DrawPicture>,
}

impl DrawPageBackground {
    pub(super) fn draw(&self, target: &ID2D1RenderTarget) {
        unsafe { target.PushAxisAlignedClip(&self.clip, D2D1_ANTIALIAS_MODE_ALIASED) };
        for picture in &self.pictures {
            picture.draw(target);
        }
        unsafe { target.PopAxisAlignedClip() };
    }
}

impl PictureCache {
    pub(super) fn prepare_background(
        &mut self, target: &ID2D1RenderTarget, page: &Page, viewport: D2D_RECT_F,
        image: Option<&PagePngBackground>,
    ) -> Result<Option<DrawPageBackground>> {
        // A 바둑판식 picture repeats in `repeats`; every place draws the one cached bitmap.
        let pictures = self.prepare_sources(target, page, viewport, image.into_iter().flat_map(|image| {
            std::iter::once(image.bounds).chain(image.repeats.iter().copied()).map(|bounds| (bounds, image.png.as_slice(), None))
        }))?;
        Ok(image.filter(|_| !pictures.is_empty()).map(|image| DrawPageBackground {
            clip: document_rect(image.clip, page), pictures,
        }))
    }

    pub(super) fn prepare(
        &mut self,
        target: &ID2D1RenderTarget,
        page: &Page,
        viewport: D2D_RECT_F,
        pictures: &[PagePicture],
    ) -> Result<Vec<DrawPicture>> {
        self.prepare_sources(target, page, viewport, pictures.iter().map(|picture| {
            (picture.bounds, picture.png.as_slice(), picture.owner.map(|owner| (owner, picture.inline)))
        }))
    }

    pub(super) fn prepare_sources<'a>(
        &mut self, target: &ID2D1RenderTarget, page: &Page, viewport: D2D_RECT_F,
        sources: impl IntoIterator<Item = (PageRect, &'a [u8], Option<(BodyObjectAddress, bool)>)>,
    ) -> Result<Vec<DrawPicture>> {
        let mut previous = mem::take(&mut self.entries);
        let mut drawn = Vec::new();
        let mut png_left = MAX_FRAME_PNG_BYTES;
        let mut bitmap_left = MAX_FRAME_BITMAP_BYTES;
        let mut decode_left = MAX_FRAME_DECODE_BYTES;
        let max_side = unsafe { target.GetMaximumBitmapSize() }.min(MAX_SIDE);
        let visible = sources.into_iter().filter_map(|(bounds, png, owner)| {
            visible_destination(bounds, page, viewport).map(|bounds| (bounds, png, owner))
        });
        for (destination, png, owner) in visible.take(MAX_FRAME_PICTURES) {
            if png.is_empty() || png.len() > MAX_PNG_BYTES || png.len() > png_left {
                continue;
            }
            png_left -= png.len();
            if let Some(entry) = self.entries.iter().find(|entry| &entry.source == png) {
                drawn.push(entry.draw_picture(destination, owner));
                continue;
            }

            let entry = if let Some(index) = previous.iter().position(|entry| &entry.source == png) {
                previous.swap_remove(index)
            } else {
                let Some(decoded) = decode(png, max_side, bitmap_left, &mut decode_left) else {
                    continue;
                };
                let mut source = Vec::new();
                if source.try_reserve_exact(png.len()).is_err() {
                    continue;
                }
                source.extend_from_slice(png);
                let bitmap = match create_bitmap(target, &decoded) {
                    Ok(bitmap) => bitmap,
                    Err(error) if error.code() == D2DERR_RECREATE_TARGET => return Err(error),
                    Err(_) => continue,
                };
                CachedBitmap { source, payload: OnceCell::new(), bitmap, bytes: decoded.bytes.len() }
            };
            let Some(remaining) = bitmap_left.checked_sub(entry.bytes) else {
                continue;
            };
            bitmap_left = remaining;
            drawn.push(entry.draw_picture(destination, owner));
            self.entries.push(entry);
        }
        Ok(drawn)
    }
}

impl DrawPicture {
    /// Where the picture goes on screen, for the empty frame shown while 보기 > 그림 is off.
    pub(super) fn destination(&self) -> D2D_RECT_F {
        self.destination
    }

    pub(super) fn owner(&self) -> Option<BodyObjectAddress> {
        self.owner.map(|owner| match owner {
            PaintedPictureOwner::Inline(picture) => picture.owner,
            PaintedPictureOwner::Floating(owner) => owner,
        })
    }

    pub(super) fn fully_visible_owner(&self, paper: D2D_RECT_F, viewport: D2D_RECT_F) -> Option<PaintedPictureOwner> {
        let bounds = self.destination;
        self.owner.filter(|_| {
            bounds.left >= paper.left.max(viewport.left) && bounds.top >= paper.top.max(viewport.top)
                && bounds.right <= paper.right.min(viewport.right) && bounds.bottom <= paper.bottom.min(viewport.bottom)
        })
    }

    pub(super) fn draw(&self, target: &ID2D1RenderTarget) {
        unsafe {
            target.DrawBitmap(
                &self.bitmap, Some(&self.destination), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None,
            );
        }
    }
}

fn visible_destination(bounds: PageRect, page: &Page, viewport: D2D_RECT_F) -> Option<D2D_RECT_F> {
    let rect = document_rect(bounds, page);
    let paper = page_rect(page);
    let edges = [rect.left, rect.right, rect.top, rect.bottom];
    (edges.into_iter().all(f32::is_finite)
        && rect.right.min(paper.right).min(viewport.right) > rect.left.max(paper.left).max(viewport.left)
        && rect.bottom.min(paper.bottom).min(viewport.bottom) > rect.top.max(paper.top).max(viewport.top))
        .then_some(rect)
}

struct DecodedBitmap {
    size: D2D_SIZE_U,
    bytes: Vec<u8>,
}

fn decode(png: &[u8], max_side: u32, bitmap_left: usize, decode_left: &mut usize) -> Option<DecodedBitmap> {
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(png), png::Limits { bytes: MAX_IMAGE_BYTES });
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let header = decoder.read_header_info().ok()?;
    let (width, height) = (header.width, header.height);
    if width == 0 || height == 0 || width > max_side || height > max_side {
        return None;
    }
    let pixels = width as usize * height as usize;
    let bgra_size = pixels * 4;
    if bgra_size > bitmap_left {
        return None;
    }
    *decode_left = decode_left.checked_sub(bgra_size)?;
    let mut reader = decoder.read_info().ok()?;
    if reader.info().animation_control.is_some() {
        return None;
    }
    let output_size = reader.output_buffer_size()?;
    if output_size > bgra_size {
        return None;
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(bgra_size).ok()?;
    bytes.resize(bgra_size, 0);
    let frame = reader.next_frame(&mut bytes[..output_size]).ok()?;
    reader.finish().ok()?;
    let channels = frame.color_type.samples();
    if (frame.width, frame.height) != (width, height)
        || frame.bit_depth != png::BitDepth::Eight
        || frame.color_type == png::ColorType::Indexed
        || frame.buffer_size() != pixels * channels
        || reader.info().animation_control.is_some()
    {
        return None;
    }
    // Expand from the end so three- and one-channel input still fits in the same buffer.
    for index in (0..pixels).rev() {
        let source = index * channels;
        let (red, green, blue, alpha) = match frame.color_type {
            png::ColorType::Grayscale => (bytes[source], bytes[source], bytes[source], 255),
            png::ColorType::GrayscaleAlpha => (bytes[source], bytes[source], bytes[source], bytes[source + 1]),
            png::ColorType::Rgb => (bytes[source], bytes[source + 1], bytes[source + 2], 255),
            png::ColorType::Rgba => (bytes[source], bytes[source + 1], bytes[source + 2], bytes[source + 3]),
            png::ColorType::Indexed => return None,
        };
        bytes[index * 4..][..4].copy_from_slice(&[
            premultiply(blue, alpha), premultiply(green, alpha), premultiply(red, alpha), alpha,
        ]);
    }
    Some(DecodedBitmap { size: D2D_SIZE_U { width, height }, bytes })
}

fn premultiply(value: u8, alpha: u8) -> u8 {
    ((u16::from(value) * u16::from(alpha) + 127) / 255) as u8
}

/// One PNG for the screen; `None` when it cannot be shown.
pub(super) fn screen_bitmap(target: &ID2D1RenderTarget, png: &[u8]) -> Option<ID2D1Bitmap> {
    let max_side = unsafe { target.GetMaximumBitmapSize() }.min(MAX_SIDE);
    let mut decode_left = MAX_FRAME_DECODE_BYTES;
    create_bitmap(target, &decode(png, max_side, MAX_FRAME_BITMAP_BYTES, &mut decode_left)?).ok()
}

fn create_bitmap(target: &ID2D1RenderTarget, decoded: &DecodedBitmap) -> Result<ID2D1Bitmap> {
    let properties = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    unsafe {
        target.CreateBitmap(
            decoded.size, Some(decoded.bytes.as_ptr().cast()), decoded.size.width * 4, &properties,
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::ffi::c_void;
    use std::ptr;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Direct2D::Common::D2D1_ALPHA_MODE_IGNORE;
    use windows::Win32::Graphics::Direct2D::{
        D2D1_FACTORY_TYPE_SINGLE_THREADED,
        D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1CreateFactory,
        ID2D1Factory,
    };
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GdiFlush, HBITMAP, HDC, HGDIOBJ, SelectObject,
    };

    #[test]
    fn png_converts_alpha_rgb_and_indexed_transparency_to_bgra() {
        let rgba = encode(2, 1, png::ColorType::Rgba, &[255, 160, 32, 128, 100, 80, 60, 0], |_| {});
        let rgb = encode(2, 1, png::ColorType::Rgb, &[255, 160, 32, 100, 80, 60], |_| {});
        let gray = encode(2, 1, png::ColorType::GrayscaleAlpha, &[200, 128, 80, 255], |_| {});
        let indexed = encode(2, 1, png::ColorType::Indexed, &[0b0100_0000], |encoder| {
            encoder.set_depth(png::BitDepth::One);
            encoder.set_palette(vec![1, 2, 3, 20, 30, 40]);
            encoder.set_trns(vec![0, 128]);
        });
        for (image, expected) in [
            (rgba, [16, 80, 128, 128, 0, 0, 0, 0]),
            (rgb, [32, 160, 255, 255, 60, 80, 100, 255]),
            (gray, [100, 100, 100, 128, 80, 80, 80, 255]),
            (indexed, [0, 0, 0, 0, 20, 15, 10, 128]),
        ] {
            let mut budget = 32;
            assert_eq!(decode(&image, MAX_SIDE, 32, &mut budget).unwrap().bytes, expected);
            assert_eq!(budget, 24);
        }
    }

    #[test]
    fn png_rejects_oversized_truncated_and_animated_inputs() {
        let rgb = encode(2, 1, png::ColorType::Rgb, &[255; 6], |_| {});
        let overlong = encode(MAX_SIDE + 1, 1, png::ColorType::Grayscale, &vec![0; MAX_SIDE as usize + 1], |_| {});
        let animated = encode(1, 1, png::ColorType::Rgb, &[0; 3], |encoder| {
            encoder.set_animated(1, 0).unwrap();
        });
        let mut budget = 8;
        assert!(decode(&overlong, MAX_SIDE, MAX_IMAGE_BYTES, &mut budget).is_none());
        assert!(decode(&rgb, MAX_SIDE, 7, &mut budget).is_none());
        assert_eq!(budget, 8);
        assert!(decode(&rgb, MAX_SIDE, 8, &mut 7).is_none());
        assert!(decode(&animated, MAX_SIDE, 8, &mut 8).is_none());
        assert!(decode(b"PNG", MAX_SIDE, 8, &mut 8).is_none());
        assert!(decode(&rgb[..rgb.len() - 12], MAX_SIDE, 8, &mut budget).is_none());
        assert_eq!(budget, 0);
    }

    #[test]
    fn preserves_scaled_destination_for_partial_page_and_viewport_clip() {
        let page = page();
        let partial = PageRect { x: -1.0, y: -1.0, width: 3.0, height: 2.0 };
        let destination = visible_destination(partial, &page, viewport()).unwrap();
        assert_eq!((destination.left, destination.top, destination.right, destination.bottom), (2.0, 2.0, 8.0, 6.0));
        assert!(visible_destination(partial, &page, D2D_RECT_F { bottom: 4.0, ..viewport() }).is_none());
        assert!(visible_destination(PageRect { x: f64::NAN, ..partial }, &page, viewport()).is_none());
        assert!(visible_destination(PageRect { width: 0.0, ..partial }, &page, viewport()).is_none());
    }

    #[test]
    fn direct2d_blends_pixels_with_page_clip_and_rebuilds_target_bitmaps() -> Result<()> {
        let dc = MemoryDc::new();
        let factory: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let paint_page = page();
        let bounds = PageRect { x: -1.0, y: -1.0, width: 3.0, height: 2.0 };
        let png = encode(1, 1, png::ColorType::Rgba, &[255, 0, 32, 128], |_| {});
        let pictures = [PagePicture { owner: None, inline: true, bounds, png: b"bad PNG".to_vec() }, PagePicture { owner: None, inline: true, bounds, png }];
        for _ in 0..2 {
            let target = unsafe { factory.CreateDCRenderTarget(&properties)? };
            let mut cache = PictureCache::default();
            unsafe { target.BindDC(dc.dc, &RECT { left: 0, top: 0, right: 12, bottom: 12 })? };
            let drawn = cache.prepare(&target, &paint_page, viewport(), &pictures)?;
            assert_eq!(drawn.len(), 1);
            let reused = cache.prepare(&target, &paint_page, viewport(), &pictures)?;
            assert_eq!(reused.len(), 1);
            assert_eq!(drawn[0].bitmap, reused[0].bitmap);

            unsafe {
                target.BeginDraw();
                target.Clear(Some(&super::super::rgb(255, 255, 255)));
                target.PushAxisAlignedClip(&page_rect(&paint_page), D2D1_ANTIALIAS_MODE_ALIASED);
                reused[0].draw(&target);
                target.PopAxisAlignedClip();
                target.EndDraw(None, None)?;
                assert!(GdiFlush().as_bool());
            }
            for (value, expected) in dc.color(5, 5).into_iter().zip([143u8, 127, 255]) {
                assert!(value.abs_diff(expected) <= 1, "actual {value}, expected {expected}");
            }
            assert_eq!(dc.color(3, 5), [255; 3]);
            assert_eq!(dc.color(8, 5), [255; 3]);
            assert_eq!(dc.color(5, 3), [255; 3]);
            assert_eq!(dc.color(5, 6), [255; 3]);
            assert!(cache.prepare(&target, &paint_page, viewport(), &[])?.is_empty());
            assert!(cache.entries.is_empty());
        }
        Ok(())
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    pub(crate) fn sample_page_background(document: &jueony_editor_native::DocumentPage) -> Result<[[u8; 3]; 2]> {
        let dc = MemoryDc::new();
        let factory: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let target = unsafe { factory.CreateDCRenderTarget(&properties)? };
        unsafe { target.BindDC(dc.dc, &RECT { left: 0, top: 0, right: 12, bottom: 12 })? };
        let size = document.size;
        let width = size.width as f32 * 0.5;
        let height = size.height as f32 * 0.5;
        let page = Page {
            left: 6.0 - width / 2.0, top: 6.0 - height / 2.0,
            right: 6.0 + width / 2.0, bottom: 6.0 + height / 2.0,
            zoom: 0.5, fit: false,
        };
        let mut cache = PictureCache::default();
        let drawn = cache.prepare_background(&target, &page, viewport(), document.png_background.as_ref())?;
        unsafe {
            target.BeginDraw();
            target.Clear(Some(&super::super::rgb(255, 255, 255)));
            target.PushAxisAlignedClip(&page_rect(&page), D2D1_ANTIALIAS_MODE_ALIASED);
            if let Some(drawn) = drawn {
                drawn.draw(&target);
            }
            target.PopAxisAlignedClip();
            target.EndDraw(None, None)?;
            assert!(GdiFlush().as_bool());
        }
        Ok([dc.color(6, 6), dc.color(1, 1)])
    }

    fn encode(
        width: u32, height: u32, color: png::ColorType, bytes: &[u8],
        configure: impl FnOnce(&mut png::Encoder<'_, &mut Vec<u8>>),
    ) -> Vec<u8> {
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, width, height);
        encoder.set_color(color);
        configure(&mut encoder);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(bytes).unwrap();
        writer.finish().unwrap();
        png
    }

    fn page() -> Page {
        Page { left: 4.0, top: 4.0, right: 10.0, bottom: 10.0, zoom: 2.0, fit: false }
    }

    fn viewport() -> D2D_RECT_F {
        D2D_RECT_F { left: 0.0, top: 0.0, right: 12.0, bottom: 12.0 }
    }

    struct MemoryDc {
        dc: HDC,
        bitmap: HBITMAP,
        previous: HGDIOBJ,
        pixels: *const u8,
    }

    impl MemoryDc {
        fn new() -> Self {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: 12,
                    biHeight: -12,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let dc = unsafe { CreateCompatibleDC(None) };
            assert!(!dc.is_invalid());
            let mut pixels = ptr::null_mut::<c_void>();
            let bitmap = unsafe { CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut pixels, None, 0) }.unwrap();
            let previous = unsafe { SelectObject(dc, HGDIOBJ(bitmap.0)) };
            assert!(!previous.is_invalid() && !pixels.is_null());
            Self { dc, bitmap, previous, pixels: pixels.cast() }
        }

        fn color(&self, x: usize, y: usize) -> [u8; 3] {
            assert!(x < 12 && y < 12);
            let pixel = unsafe { self.pixels.add((y * 12 + x) * 4) };
            unsafe { [*pixel, *pixel.add(1), *pixel.add(2)] }
        }
    }

    impl Drop for MemoryDc {
        fn drop(&mut self) {
            unsafe {
                let _ = SelectObject(self.dc, self.previous);
                let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
                let _ = DeleteDC(self.dc);
            }
        }
    }
}
