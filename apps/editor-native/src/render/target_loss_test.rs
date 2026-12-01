use std::ffi::c_void;
use std::ptr::null;

use jueony_editor_native::{PageLength, Paragraph, ReplaceText, TextPosition, TextRange, open};
use windows::Win32::Foundation::{E_FAIL, HANDLE, HINSTANCE, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_IGNORE, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DC_INITIALIZE_MODE_COPY, D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE, ID2D1GdiInteropRenderTarget,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::GetPixel;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetClientRect, SW_SHOWNOACTIVATE, ShowWindow, WINDOW_EX_STYLE, WS_POPUP,
};
use windows::core::{BOOL, Error, HRESULT, Interface};

use super::*;

pub(super) struct TargetProbe {
    pub(super) inject_after_draw: Option<HRESULT>,
    points: Vec<(i32, i32)>,
    pixels: Vec<u32>,
    successful_samples: usize,
}

pub(super) fn sampling_properties(properties: D2D1_RENDER_TARGET_PROPERTIES) -> D2D1_RENDER_TARGET_PROPERTIES {
    D2D1_RENDER_TARGET_PROPERTIES {
        usage: D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE,
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
        ..properties
    }
}

impl TargetProbe {
    pub(super) fn for_points(points: Vec<(i32, i32)>) -> Self {
        Self { inject_after_draw: None, points, pixels: Vec::new(), successful_samples: 0 }
    }

    pub(super) fn pixels(&self) -> &[u32] { &self.pixels }

    pub(super) fn sample(&mut self, target: &ID2D1HwndRenderTarget) -> Result<()> {
        let interop: ID2D1GdiInteropRenderTarget = target.cast()?;
        let dc = unsafe { interop.GetDC(D2D1_DC_INITIALIZE_MODE_COPY)? };
        self.pixels.clear();
        self.pixels.extend(self.points.iter().map(|&(x, y)| unsafe { GetPixel(dc, x, y) }.0));
        // The readback leaves the native target's pixels intact.
        unsafe { interop.ReleaseDC(Some(&RECT::default()))? };
        if self.pixels.contains(&u32::MAX) {
            return Err(Error::new(E_FAIL, "Direct2D HWND render-target pixel readback failed"));
        }
        self.successful_samples += 1;
        Ok(())
    }
}

#[test]
fn d2d_target_loss_recreates_the_window_target_and_repaints_the_same_document() {
    on_test_desktop(check_recreation);
}

fn check_recreation() {
    const BODY: &str = "Recovery sample 한글";
    const DPI: u32 = 144;
    const IMAGE_COLOR: [u8; 4] = [20, 150, 210, 255];
    const TARGET_TAGS: (u64, u64) = (71, 32);

    let window = TestWindow::open().unwrap();
    let size = window.client_size().unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let text_version = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: BODY,
    }).unwrap();
    let position = TextPosition { paragraph, byte: BODY.len() };
    let next_line = editor.split_paragraph(text_version, position).unwrap();
    let png = sample_png(IMAGE_COLOR);
    let version = editor.insert_inline_png(
        next_line.version, next_line.caret, PageLength(7200), PageLength(3600), &png,
    ).unwrap();
    let document = editor.page_layout(version, 0..1).unwrap().pages.remove(0);
    assert_eq!(document.pictures.len(), 1);
    assert_eq!(document.pictures[0].png, png);
    let run = document.text.iter().find(|run| run.text.starts_with("Recovery")).unwrap();
    let source = editor.caret_rect(version, position).unwrap();
    let sheet = Sheet { width: document.size.width as f32, height: document.size.height as f32 };
    let scale = DPI as f32 / 96.0;
    let (width, height) = (size.width as f32 / scale, size.height as f32 / scale);
    let mut view = View::fit();
    view.actual_size();
    view.change_zoom(1.0, width, height, sheet);
    view.scroll(0.5, 0.5, width, height, sheet);
    let page = view.page(width, height, sheet);
    assert!((page.zoom - 1.15).abs() < 0.001 && !page.fit && page.left < 0.0 && page.top < 0.0);
    let painted = std::cell::RefCell::new(super::PaintedObjectOwners::default());
    let frame = Frame {
        view, sheet, document_page: Some(&document), notice: None, focused: true,
        caret: Some(TextCaret { position: BODY.encode_utf16().count() as i32, source }),
        anchor: None, preedit: None, search: &[], cell_block: &[], selected_picture_pair: None, selected_direct_objects: None,
        selected_equation: None, selected_rectangle: None, selected_rectangle_pair: [None; 2], selected_rectangle_triple: [None; 3], selected_rectangle_set: &[], selected_object_bounds: &[],
        selected_text_box: None,
        text_box_caret: None,
        text_box_caret_painted: None,
        painted_object_owners: Some(&painted),
    };

    let pixel = |dip: f32| (dip * scale).floor() as i32;
    let image = document_rect(document.pictures[0].bounds, &page);
    let caret = page_body_caret(&page, document.index, frame.caret.as_ref().unwrap()).unwrap();
    let glyph_start = pixel(page.left + run.bounds.x as f32 * page.zoom);
    let baseline = pixel(page.top + run.baseline_y as f32 * page.zoom);
    let caret_x = pixel(caret.bounds.left);
    let caret_y = pixel((caret.bounds.top + caret.bounds.bottom) * 0.5);
    let mut points = vec![
        (pixel((image.left + image.right) * 0.5), pixel((image.top + image.bottom) * 0.5)),
        (pixel(page.left + 410.0 * page.zoom), pixel(page.top + 48.0 * page.zoom)),
    ];
    let glyph_pixels = points.len()..points.len() + 96 * 30;
    points.extend((baseline - 26..baseline + 4).flat_map(|y| (glyph_start..glyph_start + 96).map(move |x| (x, y))));
    let caret_pixels = points.len()..points.len() + 4 * 5;
    points.extend((caret_y - 2..caret_y + 3).flat_map(|y| (caret_x - 1..caret_x + 3).map(move |x| (x, y))));
    assert!(points.iter().all(|&(x, y)| x >= 0 && y >= 0 && (x as u32) < size.width && (y as u32) < size.height));

    let mut renderer = Renderer::new().unwrap();
    renderer.target_probe = Some(TargetProbe {
        inject_after_draw: None, points, pixels: Vec::new(), successful_samples: 0,
    });
    let first = renderer.draw(window.0, size, DPI, &frame).unwrap();
    let first_picture_owners = painted.borrow().pictures.clone();
    let target = &renderer.surface.as_ref().unwrap().target;
    assert_target(target, &window, size, DPI);
    unsafe { target.SetTags(TARGET_TAGS.0, TARGET_TAGS.1) };
    assert_carets(&first, caret);
    let first_pixels = renderer.target_probe.as_ref().unwrap().pixels.clone();
    assert_eq!(first_pixels[0], 0x00d2_9614, "PNG center pixel");
    assert_eq!(first_pixels[1], 0x00ff_ffff, "paper pixel outside the content");
    assert!(first_pixels[glyph_pixels].iter().copied().any(ink));
    assert!(first_pixels[caret_pixels].iter().copied().any(ink));

    // An unrelated HRESULT completes just one drawing attempt and preserves the target.
    renderer.target_probe.as_mut().unwrap().inject_after_draw = Some(E_FAIL);
    assert_eq!(renderer.draw(window.0, size, DPI, &frame).err().unwrap().code(), E_FAIL);
    assert!(painted.borrow().pictures.is_empty());
    assert_eq!(tags(&renderer.surface.as_ref().unwrap().target), TARGET_TAGS);
    assert_eq!(renderer.target_probe.as_ref().unwrap().successful_samples, 2);

    // Inject the same error seen from native EndDraw, after a successful real draw.
    renderer.target_probe.as_mut().unwrap().inject_after_draw = Some(D2DERR_RECREATE_TARGET);
    let recovered = renderer.draw(window.0, size, DPI, &frame).unwrap();
    assert!(
        painted.borrow().pictures.as_slice() == first_picture_owners.as_slice(),
        "redrawn picture receipts must preserve their order and payloads",
    );
    let rebuilt = &renderer.surface.as_ref().unwrap().target;
    assert_target(rebuilt, &window, size, DPI);
    assert_eq!(tags(rebuilt), (0, 0), "the previous target's native tags did not carry over");
    assert_carets(&recovered, caret);
    let proof = renderer.target_probe.as_ref().unwrap();
    assert_eq!(proof.successful_samples, 4, "one original attempt and one retry");
    assert!(proof.inject_after_draw.is_none());
    assert!(proof.pixels == first_pixels, "recovered HWND target pixels differ");
    assert_eq!(editor.paragraph(version, paragraph).unwrap(), BODY);
    assert!(editor.page_layout(version, 0..1).unwrap().pages[0] == document);
    println!("real HWND target recreated after injected HRESULT 0x{:08x}; {} x {} px, DPI {DPI}, zoom {:.0}%, {} equal pixel samples",
        D2DERR_RECREATE_TARGET.0 as u32, size.width, size.height, page.zoom * 100.0, proof.pixels.len());
}

fn ink(color: u32) -> bool {
    color & 0xff < 140 && (color >> 8) & 0xff < 140 && (color >> 16) & 0xff < 140
}

fn assert_carets(actual: &[DrawnCaret], expected: DrawnCaret) {
    assert_eq!(actual.len(), 1);
    assert_eq!(actual[0].position, expected.position);
    assert_eq!(actual[0].bounds, expected.bounds);
}

fn assert_target(target: &ID2D1HwndRenderTarget, window: &TestWindow, size: D2D_SIZE_U, dpi: u32) {
    unsafe {
        assert_eq!(target.GetHwnd(), window.0);
        assert_eq!(target.GetPixelSize(), size);
        let (mut x, mut y) = (0.0, 0.0);
        target.GetDpi(&mut x, &mut y);
        assert_eq!((x, y), (dpi as f32, dpi as f32));
    }
}

fn tags(target: &ID2D1HwndRenderTarget) -> (u64, u64) {
    let (mut first, mut second) = (0, 0);
    unsafe { target.GetTags(Some(&mut first), Some(&mut second)) };
    (first, second)
}

/// G003 (NR-02): a blank page renders as paper on a real HWND, follows a DPI change on the same target,
/// and repaints the same pixels after the device target is lost.
#[test]
fn g003_blank_page_follows_dpi_change_and_device_loss_in_a_real_window() {
    on_test_desktop(check_blank_page);
}

fn check_blank_page() {
    const PAPER: u32 = 0x00ff_ffff;
    const TARGET_TAGS: (u64, u64) = (3, 7);

    let window = TestWindow::open().unwrap();
    let size = window.client_size().unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let layout = editor.page_layout(blank, 0..1).unwrap();
    assert_eq!(layout.total_pages, 1);
    let document = layout.pages.into_iter().next().unwrap();
    assert!(document.pictures.is_empty());
    assert!(document.text.iter().all(|run| run.text.trim().is_empty()), "a new document has no visible text");
    let sheet = Sheet { width: document.size.width as f32, height: document.size.height as f32 };
    let frame = Frame {
        view: View::fit(), sheet, document_page: Some(&document), notice: None, focused: true,
        caret: None, anchor: None, preedit: None, search: &[], cell_block: &[], selected_picture_pair: None,
        selected_direct_objects: None, selected_equation: None, selected_rectangle: None,
        selected_rectangle_pair: [None; 2], selected_rectangle_triple: [None; 3], selected_rectangle_set: &[],
        selected_object_bounds: &[], selected_text_box: None, text_box_caret: None, text_box_caret_painted: None,
        painted_object_owners: None,
    };
    // Five paper points inside the sheet and one desk point beside it, in device pixels for one DPI.
    let points_at = |dpi: u32| {
        let scale = dpi as f32 / 96.0;
        let page = View::fit().page(size.width as f32 / scale, size.height as f32 / scale, sheet);
        assert!(page.fit && page.left > 4.0, "the blank page must fit inside the window with a visible desk");
        let pixel = |dip: f32| (dip * scale).floor() as i32;
        let (width, height) = (page.right - page.left, page.bottom - page.top);
        let fractions: [(f32, f32); 5] = [(0.5, 0.5), (0.2, 0.2), (0.8, 0.2), (0.2, 0.8), (0.8, 0.8)];
        let mut points: Vec<(i32, i32)> = fractions
            .iter()
            .map(|&(x, y)| (pixel(page.left + width * x), pixel(page.top + height * y)))
            .collect();
        points.push((pixel(page.left * 0.5), pixel(page.top + height * 0.5)));
        assert!(points.iter().all(|&(x, y)| x >= 0 && y >= 0 && (x as u32) < size.width && (y as u32) < size.height));
        points
    };
    let assert_blank_page = |pixels: &[u32], dpi: u32| {
        assert_eq!(pixels.len(), 6);
        assert!(pixels[..5].iter().all(|&pixel| pixel == PAPER), "paper pixels at {dpi} DPI: {pixels:08x?}");
        assert_ne!(pixels[5], PAPER, "the desk beside the page at {dpi} DPI must not be paper");
    };

    let mut renderer = Renderer::new().unwrap();
    renderer.target_probe = Some(TargetProbe::for_points(points_at(96)));
    assert!(renderer.draw(window.0, size, 96, &frame).unwrap().is_empty(), "a frame without a caret draws none");
    assert_target(&renderer.surface.as_ref().unwrap().target, &window, size, 96);
    assert_blank_page(renderer.target_probe.as_ref().unwrap().pixels(), 96);

    // A DPI change keeps the HWND target and redraws the same page at the new scale.
    unsafe { renderer.surface.as_ref().unwrap().target.SetTags(TARGET_TAGS.0, TARGET_TAGS.1) };
    renderer.target_probe.as_mut().unwrap().points = points_at(144);
    assert!(renderer.draw(window.0, size, 144, &frame).unwrap().is_empty());
    let scaled = &renderer.surface.as_ref().unwrap().target;
    assert_target(scaled, &window, size, 144);
    assert_eq!(tags(scaled), TARGET_TAGS, "a DPI change must not recreate the target");
    let at_144 = renderer.target_probe.as_ref().unwrap().pixels().to_vec();
    assert_blank_page(&at_144, 144);

    // A lost device target is recreated and the same blank page is painted again.
    renderer.target_probe.as_mut().unwrap().inject_after_draw = Some(D2DERR_RECREATE_TARGET);
    assert!(renderer.draw(window.0, size, 144, &frame).unwrap().is_empty());
    let rebuilt = &renderer.surface.as_ref().unwrap().target;
    assert_target(rebuilt, &window, size, 144);
    assert_eq!(tags(rebuilt), (0, 0), "the lost target's tags must not carry over");
    let proof = renderer.target_probe.as_ref().unwrap();
    assert_eq!(proof.successful_samples, 4, "96 DPI, 144 DPI, the lost attempt and its retry");
    assert!(proof.inject_after_draw.is_none());
    assert!(proof.pixels() == at_144.as_slice(), "the recreated target painted different pixels");
    assert_eq!(editor.page_layout(blank, 0..1).unwrap().pages[0], document);
    println!("blank page on a real HWND: {} x {} px at 96 and 144 DPI, recreated after 0x{:08x}",
        size.width, size.height, D2DERR_RECREATE_TARGET.0 as u32);
}

fn sample_png(color: [u8; 4]) -> Vec<u8> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 16, 16);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&color.repeat(16 * 16)).unwrap();
    writer.finish().unwrap();
    png
}

struct TestWindow(HWND);

impl TestWindow {
    fn open() -> Result<Self> {
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Direct2D recovery fixture"), WS_POPUP,
                30, 30, 960, 730, None, None, Some(instance), None,
            )?;
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Ok(Self(hwnd))
        }
    }

    fn client_size(&self) -> Result<D2D_SIZE_U> {
        let mut client = RECT::default();
        unsafe { GetClientRect(self.0, &mut client)? };
        Ok(D2D_SIZE_U { width: client.right as u32, height: client.bottom as u32 })
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

fn on_test_desktop(exercise: fn()) {
    windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
        mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
    windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> BOOL);
    // DESKTOP_READOBJECTS | CREATEWINDOW | CREATEMENU | WRITEOBJECTS.
    const ACCESS: u32 = 0x0087;
    let (address, result) = std::thread::spawn(move || {
        let name: Vec<_> = format!("Jueony-D2D-Loss-{}", std::process::id()).encode_utf16().chain([0]).collect();
        let desktop = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), null(), 0, ACCESS, null()) };
        assert!(!desktop.is_invalid(), "{}", Error::from_thread());
        (desktop.0.addr(), std::panic::catch_unwind(exercise))
    }).join().unwrap();
    assert!(unsafe { CloseDesktop(HANDLE(address as *mut c_void)) }.as_bool(), "{}", Error::from_thread());
    result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}
