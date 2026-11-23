use jueony_editor_native::{DocumentPage, PageRect, PageTextRun};

use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D_SIZE_U, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES, D2D1CreateFactory,
    ID2D1Factory, ID2D1HwndRenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_LINE_METRICS, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection,
    IDWriteTextFormat, IDWriteTextLayout,
};
use windows::core::{PCWSTR, Result, w};
use windows_numerics::Vector2;

use crate::page::{Page, STATUS_HEIGHT, Sheet, View};

pub struct Frame<'a> {
    pub view: View,
    pub sheet: Sheet,
    pub document_page: Option<&'a DocumentPage>,
    pub notice: Option<&'static str>,
    pub focused: bool,
}

pub struct Renderer {
    factory: ID2D1Factory,
    write: IDWriteFactory,
    status_format: IDWriteTextFormat,
    surface: Option<Surface>,
}

impl Renderer {
    pub fn new() -> Result<Self> {
        // These factories are created and used on the window thread.
        unsafe {
            let factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let status_format = write.CreateTextFormat(
                w!("Segoe UI"),
                None::<&IDWriteFontCollection>,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                12.0,
                w!("ko-KR"),
            )?;
            status_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(Self {
                factory,
                write,
                status_format,
                surface: None,
            })
        }
    }

    pub fn draw(&mut self, hwnd: HWND, size: D2D_SIZE_U, dpi: u32, frame: &Frame<'_>) -> Result<()> {
        match self.draw_once(hwnd, size, dpi, frame) {
            Err(error) if error.code() == D2DERR_RECREATE_TARGET => {
                self.surface = None;
                self.draw_once(hwnd, size, dpi, frame)
            }
            result => result,
        }
    }

    fn draw_once(&mut self, hwnd: HWND, size: D2D_SIZE_U, dpi: u32, frame: &Frame<'_>) -> Result<()> {
        if self.surface.is_none() {
            self.surface = Some(Surface::new(&self.factory, hwnd, size, dpi)?);
        }
        let surface = self.surface.as_mut().expect("surface initialized");
        surface.resize(size, dpi)?;
        surface.paint(&self.write, &self.status_format, frame)
    }
}

struct Surface {
    paper: ID2D1SolidColorBrush,
    outline: ID2D1SolidColorBrush,
    focus: ID2D1SolidColorBrush,
    shadow: ID2D1SolidColorBrush,
    status: ID2D1SolidColorBrush,
    text: ID2D1SolidColorBrush,
    target: ID2D1HwndRenderTarget,
    size: D2D_SIZE_U,
    dpi: u32,
}

impl Surface {
    fn new(factory: &ID2D1Factory, hwnd: HWND, size: D2D_SIZE_U, dpi: u32) -> Result<Self> {
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            dpiX: dpi as f32,
            dpiY: dpi as f32,
            ..Default::default()
        };
        let hwnd_properties = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: size,
            ..Default::default()
        };
        unsafe {
            let target = factory.CreateHwndRenderTarget(&properties, &hwnd_properties)?;
            Ok(Self {
                paper: target.CreateSolidColorBrush(&rgb(255, 255, 255), None)?,
                outline: target.CreateSolidColorBrush(&rgb(159, 171, 185), None)?,
                focus: target.CreateSolidColorBrush(&rgb(70, 109, 157), None)?,
                shadow: target.CreateSolidColorBrush(&rgb(196, 205, 215), None)?,
                status: target.CreateSolidColorBrush(&rgb(247, 249, 251), None)?,
                text: target.CreateSolidColorBrush(&rgb(29, 49, 69), None)?,
                target,
                size,
                dpi,
            })
        }
    }

    fn resize(&mut self, size: D2D_SIZE_U, dpi: u32) -> Result<()> {
        unsafe {
            if self.size != size {
                self.target.Resize(&size)?;
                self.size = size;
            }
            if self.dpi != dpi {
                self.target.SetDpi(dpi as f32, dpi as f32);
                self.dpi = dpi;
            }
        }
        Ok(())
    }

    fn paint(
        &self,
        write: &IDWriteFactory,
        status_format: &IDWriteTextFormat,
        frame: &Frame<'_>,
    ) -> Result<()> {
        unsafe {
            let size = self.target.GetSize();
            let page = frame.view.page(size.width, size.height, frame.sheet);
            let paper = page_rect(&page);
            let spans = frame.document_page.map_or_else(
                || Ok(Vec::new()),
                |document| document.text.iter().filter(|run| !run.text.is_empty())
                    .map(|run| TextSpan::new(write, run, &page)).collect::<Result<Vec<_>>>(),
            )?;
            let shadow = D2D_RECT_F {
                left: paper.left + 3.0,
                top: paper.top + 4.0,
                right: paper.right + 3.0,
                bottom: paper.bottom + 4.0,
            };
            let status = D2D_RECT_F {
                left: 0.0,
                top: (size.height - STATUS_HEIGHT).max(0.0),
                right: size.width,
                bottom: size.height,
            };
            let mode = if page.fit { "쪽 맞춤 " } else { "" };
            let label: Vec<_> = match frame.notice {
                Some(notice) => notice.encode_utf16().collect(),
                None => format!("A4  ·  {mode}{:.0}%", page.zoom * 100.0).encode_utf16().collect(),
            };
            self.target.BeginDraw();
            self.target.Clear(Some(&rgb(227, 233, 240)));
            self.target.FillRectangle(&shadow, &self.shadow);
            self.target.FillRectangle(&paper, &self.paper);
            self.target.DrawRectangle(
                &paper,
                if frame.focused { &self.focus } else { &self.outline },
                1.0,
                None::<&ID2D1StrokeStyle>,
            );
            self.target.PushAxisAlignedClip(&paper, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            for span in spans {
                self.target.DrawTextLayout(
                    span.origin,
                    &span.layout,
                    &self.text,
                    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                );
            }
            if let Some(document) = frame.document_page {
                for bounds in &document.tables {
                    self.target.DrawRectangle(
                        &document_rect(*bounds, &page),
                        &self.text,
                        1.0,
                        None::<&ID2D1StrokeStyle>,
                    );
                }
            }
            self.target.PopAxisAlignedClip();
            self.target.FillRectangle(&status, &self.status);
            self.target.DrawText(
                &label,
                status_format,
                &D2D_RECT_F { left: 14.0, ..status },
                &self.text,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
            self.target.EndDraw(None, None)
        }
    }
}

struct TextSpan {
    layout: IDWriteTextLayout,
    origin: Vector2,
}

impl TextSpan {
    fn new(write: &IDWriteFactory, run: &PageTextRun, page: &Page) -> Result<Self> {
        let family = if run.font_family.is_empty() { "Segoe UI" } else { &run.font_family };
        let family: Vec<_> = family.encode_utf16().chain(std::iter::once(0)).collect();
        let text: Vec<_> = run.text.encode_utf16().collect();
        let size = (run.font_size as f32 * page.zoom).max(1.0);
        unsafe {
            let format = write.CreateTextFormat(
                PCWSTR(family.as_ptr()),
                None::<&IDWriteFontCollection>,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("ko-KR"),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let layout = write.CreateTextLayout(
                &text,
                &format,
                (page.right - page.left).max(1.0),
                (page.bottom - page.top).max(1.0),
            )?;
            let mut line = [DWRITE_LINE_METRICS::default()];
            let mut line_count = 0;
            layout.GetLineMetrics(Some(&mut line), &mut line_count)?;
            let origin = Vector2::new(
                page.left + run.bounds.x as f32 * page.zoom,
                page.top + run.baseline_y as f32 * page.zoom - line[0].baseline,
            );
            Ok(Self { layout, origin })
        }
    }
}

fn document_rect(bounds: PageRect, page: &Page) -> D2D_RECT_F {
    let left = page.left + bounds.x as f32 * page.zoom;
    let top = page.top + bounds.y as f32 * page.zoom;
    D2D_RECT_F {
        left,
        top,
        right: left + bounds.width as f32 * page.zoom,
        bottom: top + bounds.height as f32 * page.zoom,
    }
}

fn page_rect(page: &Page) -> D2D_RECT_F {
    D2D_RECT_F {
        left: page.left,
        top: page.top,
        right: page.right,
        bottom: page.bottom,
    }
}

const fn rgb(red: u8, green: u8, blue: u8) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: red as f32 / 255.0,
        g: green as f32 / 255.0,
        b: blue as f32 / 255.0,
        a: 1.0,
    }
}
