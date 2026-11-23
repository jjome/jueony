use std::{mem::size_of, ops::Range};

use windows::{
    Win32::{
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DT_RASPRINTER, GetDeviceCaps,
            HALFTONE, HDC, HORZRES, IntersectClipRect, LOGPIXELSX, LOGPIXELSY, MM_TEXT,
            PHYSICALHEIGHT, PHYSICALOFFSETX, PHYSICALOFFSETY, PHYSICALWIDTH, RASTERCAPS,
            RC_STRETCHDIB, RGN_ERROR, RestoreDC, SRCCOPY, SaveDC, SetBrushOrgEx, SetMapMode,
            SetStretchBltMode, SetViewportOrgEx, SetWindowOrgEx, StretchDIBits, TECHNOLOGY, VERTRES,
        },
        Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage},
    },
    core::{Error, PCWSTR},
};

use crate::print_raster::PrintRasterPage;

const DIPS_PER_INCH: f64 = 96.0;

#[derive(Clone, Copy)]
pub(crate) enum PrintScale {
    ActualSize,
    Fit,
}

#[derive(Debug)]
pub(crate) enum PrintSinkError {
    UnsupportedDevice,
    InvalidGeometry,
    InvalidRaster,
    InvalidRequest,
    WrongPage { expected: u32, actual: u32 },
    IncompleteJob,
    InactiveJob,
    Driver { operation: &'static str, error: Error },
    AbortUnconfirmed { cause: Box<PrintSinkError>, abort_error: Error },
}

impl PrintSinkError {
    fn driver(operation: &'static str) -> Self {
        Self::Driver { operation, error: Error::from_thread() }
    }
}

/// EndDoc accepted the document and its job ID. Physical delivery is independent.
pub(crate) struct QueuedPrintJob {
    pub(crate) id: u32,
    pub(crate) pages: u32,
    pub(crate) clipped_pages: u32,
}

pub(crate) struct GdiPrintJob {
    dc: HDC,
    caps: PrinterCaps,
    scale: PrintScale,
    end_page: u32,
    next_page: u32,
    queued: QueuedPrintJob,
    active: bool,
}

impl GdiPrintJob {
    /// Begins a job on a printer DC selected by the caller.
    ///
    /// # Safety
    /// The caller retains a live, freshly configured printer DC on this worker
    /// thread for the entire job and gives this job exclusive use of that DC.
    pub(crate) unsafe fn begin(
        dc: HDC,
        name: &str,
        scale: PrintScale,
        requested: Range<u32>,
    ) -> Result<Self, PrintSinkError> {
        if name.trim().is_empty() || name.contains('\0') || requested.is_empty() {
            return Err(PrintSinkError::InvalidRequest);
        }
        let caps = PrinterCaps::inspect(dc)?;
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let info = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: PCWSTR(name.as_ptr()),
            ..Default::default()
        };
        let id = unsafe { StartDocW(dc, &info) };
        if id <= 0 {
            return Err(PrintSinkError::driver("StartDocW"));
        }
        Ok(Self {
            dc,
            caps,
            scale,
            next_page: requested.start,
            end_page: requested.end,
            queued: QueuedPrintJob { id: id as u32, pages: 0, clipped_pages: 0 },
            active: true,
        })
    }

    pub(crate) fn push_page(&mut self, page: &PrintRasterPage) -> Result<(), PrintSinkError> {
        if !self.active {
            return Err(PrintSinkError::InactiveJob);
        }
        if let Err(error) = self.write_page(page) {
            return Err(self.abort_after(error));
        }
        Ok(())
    }

    fn write_page(&mut self, page: &PrintRasterPage) -> Result<(), PrintSinkError> {
        if self.next_page != page.index || page.index >= self.end_page {
            return Err(PrintSinkError::WrongPage { expected: self.next_page, actual: page.index });
        }
        let bitmap = RasterView::new(page)?;
        let placement = place_page(self.caps, page.source_width_dips, page.source_height_dips, self.scale)?;
        if unsafe { StartPage(self.dc) } <= 0 {
            return Err(PrintSinkError::driver("StartPage"));
        }
        draw_raster(self.dc, &bitmap, placement, self.caps)?;
        if unsafe { EndPage(self.dc) } <= 0 {
            return Err(PrintSinkError::driver("EndPage"));
        }
        self.next_page += 1;
        self.queued.pages += 1;
        self.queued.clipped_pages += u32::from(placement.clipped);
        Ok(())
    }

    pub(crate) fn finish(mut self) -> Result<QueuedPrintJob, PrintSinkError> {
        if !self.active {
            return Err(PrintSinkError::InactiveJob);
        }
        if self.next_page != self.end_page {
            return Err(self.abort_after(PrintSinkError::IncompleteJob));
        }
        if unsafe { EndDoc(self.dc) } <= 0 {
            return Err(self.abort_after(PrintSinkError::driver("EndDoc")));
        }
        self.active = false;
        Ok(QueuedPrintJob { ..self.queued })
    }

    pub(crate) fn cancel(mut self) -> Result<(), PrintSinkError> {
        if !self.active {
            return Err(PrintSinkError::InactiveJob);
        }
        self.abort().map_err(|error| PrintSinkError::Driver { operation: "AbortDoc", error })
    }

    fn abort_after(&mut self, cause: PrintSinkError) -> PrintSinkError {
        match self.abort() {
            Ok(()) => cause,
            Err(abort_error) => PrintSinkError::AbortUnconfirmed { cause: Box::new(cause), abort_error },
        }
    }

    fn abort(&mut self) -> Result<(), Error> {
        if std::mem::replace(&mut self.active, false) && unsafe { AbortDoc(self.dc) } <= 0 {
            return Err(Error::from_thread());
        }
        Ok(())
    }
}

impl Drop for GdiPrintJob {
    fn drop(&mut self) {
        let _ = self.abort();
    }
}

#[derive(Clone, Copy)]
struct PrinterCaps {
    dpi_x: i32,
    dpi_y: i32,
    paper_width: i32,
    paper_height: i32,
    offset_x: i32,
    offset_y: i32,
    printable_width: i32,
    printable_height: i32,
}

impl PrinterCaps {
    fn inspect(dc: HDC) -> Result<Self, PrintSinkError> {
        let cap = |index| unsafe { GetDeviceCaps(Some(dc), index) };
        if dc.is_invalid() || cap(TECHNOLOGY) != DT_RASPRINTER as i32
            || cap(RASTERCAPS) as u32 & RC_STRETCHDIB == 0
        {
            return Err(PrintSinkError::UnsupportedDevice);
        }
        let caps = Self {
            dpi_x: cap(LOGPIXELSX),
            dpi_y: cap(LOGPIXELSY),
            paper_width: cap(PHYSICALWIDTH),
            paper_height: cap(PHYSICALHEIGHT),
            offset_x: cap(PHYSICALOFFSETX),
            offset_y: cap(PHYSICALOFFSETY),
            printable_width: cap(HORZRES),
            printable_height: cap(VERTRES),
        };
        caps.validate()?;
        Ok(caps)
    }

    fn validate(self) -> Result<(), PrintSinkError> {
        if self.dpi_x <= 0 || self.dpi_y <= 0
            || !valid_axis(self.paper_width, self.offset_x, self.printable_width)
            || !valid_axis(self.paper_height, self.offset_y, self.printable_height)
        {
            return Err(PrintSinkError::InvalidGeometry);
        }
        Ok(())
    }
}

fn valid_axis(paper: i32, offset: i32, printable: i32) -> bool {
    paper > 0 && offset >= 0 && printable > 0
        && offset.checked_add(printable).is_some_and(|end| end <= paper)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Placement {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    clipped: bool,
}

fn place_page(caps: PrinterCaps, width_dips: f32, height_dips: f32, mode: PrintScale) -> Result<Placement, PrintSinkError> {
    caps.validate()?;
    if !width_dips.is_finite() || !height_dips.is_finite() || width_dips <= 0.0 || height_dips <= 0.0 {
        return Err(PrintSinkError::InvalidGeometry);
    }
    let native_width = f64::from(width_dips) * f64::from(caps.dpi_x) / DIPS_PER_INCH;
    let native_height = f64::from(height_dips) * f64::from(caps.dpi_y) / DIPS_PER_INCH;
    let (scale, area_width, area_height, offset_x, offset_y) = match mode {
        PrintScale::ActualSize => (1.0, caps.paper_width, caps.paper_height, caps.offset_x, caps.offset_y),
        PrintScale::Fit => {
            let scale = (f64::from(caps.printable_width) / native_width)
                .min(f64::from(caps.printable_height) / native_height);
            (scale, caps.printable_width, caps.printable_height, 0, 0)
        }
    };
    let width = rounded_extent(native_width * scale)?;
    let height = rounded_extent(native_height * scale)?;
    let x = (i64::from(area_width) - i64::from(width)).div_euclid(2) - i64::from(offset_x);
    let y = (i64::from(area_height) - i64::from(height)).div_euclid(2) - i64::from(offset_y);
    let clipped = x < 0 || y < 0 || x + i64::from(width) > i64::from(caps.printable_width)
        || y + i64::from(height) > i64::from(caps.printable_height);
    Ok(Placement {
        x: i32::try_from(x).map_err(|_| PrintSinkError::InvalidGeometry)?,
        y: i32::try_from(y).map_err(|_| PrintSinkError::InvalidGeometry)?,
        width,
        height,
        clipped,
    })
}

fn rounded_extent(pixels: f64) -> Result<i32, PrintSinkError> {
    let pixels = pixels.round().max(1.0);
    if pixels > f64::from(i32::MAX) {
        return Err(PrintSinkError::InvalidGeometry);
    }
    Ok(pixels as i32)
}

struct RasterView<'a> {
    width: i32,
    height: i32,
    bytes: &'a [u8],
}

impl<'a> RasterView<'a> {
    fn new(page: &'a PrintRasterPage) -> Result<Self, PrintSinkError> {
        let width = i32::try_from(page.width).map_err(|_| PrintSinkError::InvalidRaster)?;
        let height = i32::try_from(page.height).map_err(|_| PrintSinkError::InvalidRaster)?;
        if width == 0 || height == 0
            || (page.width as usize).checked_mul(4) != Some(page.stride)
            || page.stride.checked_mul(page.height as usize) != Some(page.bgrx.len())
        {
            return Err(PrintSinkError::InvalidRaster);
        }
        Ok(Self { width, height, bytes: &page.bgrx })
    }
}

fn bitmap_info(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // Top-down DIB. The raster is provided in visual row order.
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn draw_raster(dc: HDC, bitmap: &RasterView<'_>, placement: Placement, caps: PrinterCaps) -> Result<(), PrintSinkError> {
    let saved = unsafe { SaveDC(dc) };
    if saved == 0 {
        return Err(PrintSinkError::driver("SaveDC"));
    }
    let result = (|| {
        if unsafe { SetMapMode(dc, MM_TEXT) } == 0
            || !unsafe { SetViewportOrgEx(dc, 0, 0, None) }.as_bool()
            || !unsafe { SetWindowOrgEx(dc, 0, 0, None) }.as_bool()
        {
            return Err(PrintSinkError::driver("set device coordinates"));
        }
        if unsafe { IntersectClipRect(dc, 0, 0, caps.printable_width, caps.printable_height) } == RGN_ERROR {
            return Err(PrintSinkError::driver("IntersectClipRect"));
        }
        if unsafe { SetStretchBltMode(dc, HALFTONE) } == 0
            || !unsafe { SetBrushOrgEx(dc, 0, 0, None) }.as_bool()
        {
            return Err(PrintSinkError::driver("set bitmap scaling"));
        }
        let info = bitmap_info(bitmap.width, bitmap.height);
        let written = unsafe {
            StretchDIBits(
                dc, placement.x, placement.y, placement.width, placement.height,
                0, 0, bitmap.width, bitmap.height, Some(bitmap.bytes.as_ptr().cast()),
                &info, DIB_RGB_COLORS, SRCCOPY,
            )
        };
        if written <= 0 {
            return Err(PrintSinkError::driver("StretchDIBits"));
        }
        Ok(())
    })();
    let restored = unsafe { RestoreDC(dc, saved) };
    result?;
    if !restored.as_bool() {
        return Err(PrintSinkError::driver("RestoreDC"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{ffi::c_void, ptr};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, HBITMAP,
        HGDIOBJ, SelectObject,
    };

    const PRINTER: PrinterCaps = PrinterCaps {
        dpi_x: 300,
        dpi_y: 600,
        paper_width: 2550,
        paper_height: 6600,
        offset_x: 100,
        offset_y: 200,
        printable_width: 2300,
        printable_height: 6200,
    };

    #[test]
    fn geometry_respects_asymmetric_dpi_and_physical_offsets() {
        let actual = place_page(PRINTER, 816.0, 1056.0, PrintScale::ActualSize).unwrap();
        assert_eq!(actual, Placement { x: -100, y: -200, width: 2550, height: 6600, clipped: true });
        let fit = place_page(PRINTER, 816.0, 1056.0, PrintScale::Fit).unwrap();
        assert_eq!(fit, Placement { x: 0, y: 123, width: 2300, height: 5953, clipped: false });
        let small = place_page(PRINTER, 408.0, 528.0, PrintScale::ActualSize).unwrap();
        assert_eq!(small, Placement { x: 537, y: 1450, width: 1275, height: 3300, clipped: false });
    }

    #[test]
    fn rejects_inconsistent_printer_caps_and_invalid_page_inputs() {
        let impossible = PrinterCaps { offset_x: 300, ..PRINTER };
        assert!(matches!(place_page(impossible, 816.0, 1056.0, PrintScale::Fit), Err(PrintSinkError::InvalidGeometry)));
        assert!(matches!(place_page(PRINTER, f32::NAN, 1056.0, PrintScale::Fit), Err(PrintSinkError::InvalidGeometry)));
        let mut page = sample_page();
        page.bgrx.pop();
        assert!(matches!(RasterView::new(&page), Err(PrintSinkError::InvalidRaster)));
    }

    #[test]
    fn memory_dc_preserves_top_down_rows_and_clips_to_printable_area() {
        let memory = MemoryDc::new();
        let caps = PrinterCaps {
            dpi_x: 96, dpi_y: 96, paper_width: 6, paper_height: 6,
            offset_x: 1, offset_y: 1, printable_width: 4, printable_height: 4,
        };
        let page = sample_page();
        let bitmap = RasterView::new(&page).unwrap();
        let placement = place_page(caps, 6.0, 6.0, PrintScale::ActualSize).unwrap();
        draw_raster(memory.dc, &bitmap, placement, caps).unwrap();
        assert!(unsafe { GdiFlush() }.as_bool());
        assert_eq!(memory.color(0, 0), [10, 20, 90]);
        assert_eq!(memory.color(3, 3), [40, 80, 90]);
        assert_eq!(memory.color(4, 0), [255, 255, 255]);
        assert_eq!(memory.color(0, 4), [255, 255, 255]);
        // The memory device never reaches StartDocW.
        assert!(matches!(unsafe { GdiPrintJob::begin(memory.dc, "Test", PrintScale::Fit, 0..1) },
            Err(PrintSinkError::UnsupportedDevice)));
    }

    fn sample_page() -> PrintRasterPage {
        let mut bgrx = Vec::new();
        for y in 0..6 {
            for x in 0..6 {
                bgrx.extend([x * 10, y * 20, 90, 0]);
            }
        }
        PrintRasterPage {
            index: 0, width: 6, height: 6, source_width_dips: 6.0,
            source_height_dips: 6.0, stride: 24, bgrx,
        }
    }

    struct MemoryDc {
        dc: HDC,
        bitmap: HBITMAP,
        previous: HGDIOBJ,
        pixels: *mut u8,
    }

    impl MemoryDc {
        fn new() -> Self {
            let dc = unsafe { CreateCompatibleDC(None) };
            assert!(!dc.is_invalid());
            let mut pixels = ptr::null_mut::<c_void>();
            let bitmap = unsafe { CreateDIBSection(Some(dc), &bitmap_info(6, 6), DIB_RGB_COLORS, &mut pixels, None, 0) }.unwrap();
            let memory = Self { dc, bitmap, previous: unsafe { SelectObject(dc, HGDIOBJ(bitmap.0)) }, pixels: pixels.cast() };
            assert!(!memory.previous.is_invalid() && !memory.pixels.is_null());
            unsafe { memory.pixels.write_bytes(255, 6 * 6 * 4) };
            memory
        }

        fn color(&self, x: usize, y: usize) -> [u8; 3] {
            assert!(x < 6 && y < 6);
            let pixel = unsafe { self.pixels.add((y * 6 + x) * 4) };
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
