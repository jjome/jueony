use std::{mem::size_of, ops::Range, os::windows::ffi::OsStrExt, path::Path};

use jueony_editor_native::{PageOrientation, PageRect};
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

use crate::{n_up::{NUpLayout, NUpMode, NUpPage, NUpSize}, print_raster::PrintRasterPage};

const DIPS_PER_INCH: f64 = 96.0;
const N_UP_GUTTER_DIPS: f64 = 6.0 * DIPS_PER_INCH / 25.4;

#[derive(Clone, Copy)]
pub(crate) enum PrintScale {
    ActualSize,
    Fit,
    /// 확대/축소: 가로 and 세로 in percent of the actual size, centred on the paper.
    Percent { across: u16, down: u16 },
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
    /// Imposed sides in the spool job before driver copies or duplexing.
    pub(crate) sheets: u32,
    pub(crate) clipped_pages: u32,
}

pub(crate) struct GdiPrintJob {
    dc: HDC,
    caps: PrinterCaps,
    layout: SheetLayout,
    sequence: PageSequence,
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
        unsafe { Self::begin_with_layout(dc, name, scale, requested, NUpMode::One) }
    }

    /// Begins a job with application-side imposition on an exclusive printer DC.
    ///
    /// # Safety
    /// The worker retains, owns, and exclusively uses the printer DC until the
    /// job has finished or been dropped. Driver imposition is disabled for Two/Four.
    pub(crate) unsafe fn begin_with_layout(
        dc: HDC,
        name: &str,
        scale: PrintScale,
        requested: Range<u32>,
        mode: NUpMode,
    ) -> Result<Self, PrintSinkError> {
        unsafe { Self::begin_sequence(dc, name, scale, requested.collect(), mode, None) }
    }

    /// Uses PDF page indices in output order on an exclusive, live printer DC.
    pub(crate) unsafe fn begin_sequence(
        dc: HDC,
        name: &str,
        scale: PrintScale,
        requested: Vec<u32>,
        mode: NUpMode,
        output: Option<&Path>,
    ) -> Result<Self, PrintSinkError> {
        if name.trim().is_empty() || name.contains('\0') || requested.is_empty() {
            return Err(PrintSinkError::InvalidRequest);
        }
        let caps = PrinterCaps::inspect(dc)?;
        let layout = SheetLayout::new(caps, scale, mode)?;
        let sequence = PageSequence::new(requested, mode);
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let output = output.map(|path| path.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>());
        let info = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: PCWSTR(name.as_ptr()),
            lpszOutput: output.as_ref().map_or(PCWSTR::null(), |path| PCWSTR(path.as_ptr())),
            ..Default::default()
        };
        let id = unsafe { StartDocW(dc, &info) };
        if id <= 0 {
            return Err(PrintSinkError::driver("StartDocW"));
        }
        Ok(Self {
            dc,
            caps,
            layout,
            sequence,
            queued: QueuedPrintJob { id: id as u32, pages: 0, sheets: 0, clipped_pages: 0 },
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
        let step = self.sequence.position(page.index)?;
        let bitmap = RasterView::new(page)?;
        let placement = self.layout.placement(self.caps, page, step.slot)?;
        if step.slot == 0 && unsafe { StartPage(self.dc) } <= 0 {
            return Err(PrintSinkError::driver("StartPage"));
        }
        draw_raster(self.dc, &bitmap, placement, self.caps)?;
        if step.ends_sheet && unsafe { EndPage(self.dc) } <= 0 {
            return Err(PrintSinkError::driver("EndPage"));
        }
        self.sequence.advance();
        self.queued.pages += 1;
        self.queued.sheets += u32::from(step.ends_sheet);
        self.queued.clipped_pages += u32::from(placement.clipped);
        Ok(())
    }

    pub(crate) fn finish(mut self) -> Result<QueuedPrintJob, PrintSinkError> {
        if !self.active {
            return Err(PrintSinkError::InactiveJob);
        }
        if !self.sequence.is_complete() {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SheetStep {
    slot: usize,
    ends_sheet: bool,
}

struct PageSequence {
    requested: Vec<u32>,
    next: usize,
    per_sheet: usize,
}

impl PageSequence {
    fn new(requested: impl IntoIterator<Item = u32>, mode: NUpMode) -> Self {
        Self { next: 0, requested: requested.into_iter().collect(), per_sheet: mode.pages_per_sheet() as usize }
    }

    fn position(&self, index: u32) -> Result<SheetStep, PrintSinkError> {
        let expected = *self.requested.get(self.next).ok_or(PrintSinkError::InvalidRequest)?;
        if index != expected {
            return Err(PrintSinkError::WrongPage { expected, actual: index });
        }
        let slot = self.next % self.per_sheet;
        let ends_sheet = slot + 1 == self.per_sheet || self.next + 1 == self.requested.len();
        Ok(SheetStep { slot, ends_sheet })
    }

    fn advance(&mut self) {
        self.next += 1;
    }

    fn is_complete(&self) -> bool {
        self.next == self.requested.len()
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

pub(crate) fn matches_preview_stock(dc: HDC, (width, height): (f32, f32)) -> Result<bool, PrintSinkError> {
    let caps = PrinterCaps::inspect(dc)?;
    let dips = |pixels, dpi| f64::from(pixels) * DIPS_PER_INCH / f64::from(dpi);
    Ok((dips(caps.paper_width, caps.dpi_x) - f64::from(width)).abs() <= 1.0
        && (dips(caps.paper_height, caps.dpi_y) - f64::from(height)).abs() <= 1.0)
}

fn valid_axis(paper: i32, offset: i32, printable: i32) -> bool {
    paper > 0 && offset >= 0 && printable > 0
        && offset.checked_add(printable).is_some_and(|end| end <= paper)
}

enum SheetLayout {
    Single(PrintScale),
    Multiple(NUpLayout),
}

impl SheetLayout {
    fn new(caps: PrinterCaps, scale: PrintScale, mode: NUpMode) -> Result<Self, PrintSinkError> {
        caps.validate()?;
        if mode == NUpMode::One {
            return Ok(Self::Single(scale));
        }
        // The selected DEVMODE is already applied to the DC. Compare physical
        // dimensions when horizontal and vertical device pixels have different sizes.
        let orientation = if i64::from(caps.paper_width) * i64::from(caps.dpi_y)
            > i64::from(caps.paper_height) * i64::from(caps.dpi_x)
        {
            PageOrientation::Landscape
        } else {
            PageOrientation::Portrait
        };
        let dips = |pixels: i32, dpi: i32| f64::from(pixels) * DIPS_PER_INCH / f64::from(dpi);
        let printable = PageRect {
            x: dips(caps.offset_x, caps.dpi_x),
            y: dips(caps.offset_y, caps.dpi_y),
            width: dips(caps.printable_width, caps.dpi_x),
            height: dips(caps.printable_height, caps.dpi_y),
        };
        NUpLayout::for_printable_area(printable, orientation, mode, N_UP_GUTTER_DIPS)
            .map(Self::Multiple).map_err(|_| PrintSinkError::InvalidGeometry)
    }

    fn placement(&self, caps: PrinterCaps, page: &PrintRasterPage, slot: usize) -> Result<Placement, PrintSinkError> {
        let layout = match self {
            Self::Single(scale) => return place_page(caps, page.source_width_dips, page.source_height_dips, *scale),
            Self::Multiple(layout) => layout,
        };
        let fitted = layout.place_page(slot, NUpPage {
            page_index: page.index,
            size: NUpSize { width: f64::from(page.source_width_dips), height: f64::from(page.source_height_dips) },
        }).map_err(|_| PrintSinkError::InvalidGeometry)?;
        let rect = fitted.target;
        let (x, width) = printable_axis(rect.x, rect.width, caps.dpi_x, caps.offset_x, caps.printable_width)?;
        let (y, height) = printable_axis(rect.y, rect.height, caps.dpi_y, caps.offset_y, caps.printable_height)?;
        Ok(Placement { x, y, width, height, clipped: false })
    }
}

fn printable_axis(
    origin: f64, extent: f64, dpi: i32, physical_offset: i32, printable: i32,
) -> Result<(i32, i32), PrintSinkError> {
    let device = |dips| dips * f64::from(dpi) / DIPS_PER_INCH - f64::from(physical_offset);
    // Round inward so even adjacent slots cannot write into the physical gutter.
    let start = device(origin).ceil().clamp(0.0, f64::from(printable)) as i32;
    let end = device(origin + extent).floor().clamp(0.0, f64::from(printable)) as i32;
    if end <= start {
        return Err(PrintSinkError::InvalidGeometry);
    }
    Ok((start, end - start))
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
    let (scale_x, scale_y, area_width, area_height, offset_x, offset_y) = match mode {
        PrintScale::ActualSize => (1.0, 1.0, caps.paper_width, caps.paper_height, caps.offset_x, caps.offset_y),
        PrintScale::Percent { across, down } => (
            f64::from(across.clamp(10, 400)) / 100.0, f64::from(down.clamp(10, 400)) / 100.0,
            caps.paper_width, caps.paper_height, caps.offset_x, caps.offset_y,
        ),
        PrintScale::Fit => {
            let scale = (f64::from(caps.printable_width) / native_width)
                .min(f64::from(caps.printable_height) / native_height);
            (scale, scale, caps.printable_width, caps.printable_height, 0, 0)
        }
    };
    let width = rounded_extent(native_width * scale_x)?;
    let height = rounded_extent(native_height * scale_y)?;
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
    use crate::print_raster::render_page_sequence;
    use std::{ffi::c_void, ops::ControlFlow, ptr};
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

    // The pixel dimensions look portrait, while the physical stock is landscape.
    // The printable dimensions intentionally have a different aspect from the stock.
    const LANDSCAPE: PrinterCaps = PrinterCaps {
        dpi_x: 96, dpi_y: 192, paper_width: 150, paper_height: 240,
        offset_x: 11, offset_y: 13, printable_width: 100, printable_height: 216,
    };
    const PORTRAIT: PrinterCaps = PrinterCaps {
        dpi_x: 192, dpi_y: 96, paper_width: 240, paper_height: 150,
        offset_x: 13, offset_y: 11, printable_width: 216, printable_height: 100,
    };

    #[test]
    fn geometry_respects_asymmetric_dpi_and_physical_offsets() {
        let actual = place_page(PRINTER, 816.0, 1056.0, PrintScale::ActualSize).unwrap();
        assert_eq!(actual, Placement { x: -100, y: -200, width: 2550, height: 6600, clipped: true });
        let fit = place_page(PRINTER, 816.0, 1056.0, PrintScale::Fit).unwrap();
        assert_eq!(fit, Placement { x: 0, y: 123, width: 2300, height: 5953, clipped: false });
        let small = place_page(PRINTER, 408.0, 528.0, PrintScale::ActualSize).unwrap();
        assert_eq!(small, Placement { x: 537, y: 1450, width: 1275, height: 3300, clipped: false });
        // 확대/축소 50% 가로 and 세로 is the half-size page, centred like the actual size.
        let half = place_page(PRINTER, 816.0, 1056.0, PrintScale::Percent { across: 50, down: 50 }).unwrap();
        assert_eq!(half, small);
        let squeezed = place_page(PRINTER, 816.0, 1056.0, PrintScale::Percent { across: 50, down: 100 }).unwrap();
        assert_eq!((squeezed.width, squeezed.height), (1275, 6600));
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

    #[test]
    fn two_up_selects_the_physical_stock_axis_without_losing_printable_area() {
        let square = PrintRasterPage {
            source_width_dips: 96.0, source_height_dips: 96.0, ..sample_page()
        };
        for (caps, landscape) in [(LANDSCAPE, true), (PORTRAIT, false)] {
            let layout = SheetLayout::new(caps, PrintScale::ActualSize, NUpMode::Two).unwrap();
            let first = layout.placement(caps, &square, 0).unwrap();
            let second = layout.placement(caps, &square, 1).unwrap();
            let (gap, dpi) = if landscape {
                assert_eq!(first.y, second.y);
                assert!(first.x <= 1 && second.x + second.width >= caps.printable_width - 1);
                (second.x - first.x - first.width, caps.dpi_x)
            } else {
                assert_eq!(first.x, second.x);
                assert!(first.y <= 1 && second.y + second.height >= caps.printable_height - 1);
                (second.y - first.y - first.height, caps.dpi_y)
            };
            let required_gap = N_UP_GUTTER_DIPS * f64::from(dpi) / DIPS_PER_INCH;
            assert!((required_gap..required_gap + 2.0).contains(&f64::from(gap)));
            let square_error = (f64::from(first.width) / f64::from(caps.dpi_x)
                - f64::from(first.height) / f64::from(caps.dpi_y)).abs();
            assert!(square_error <= 2.0 / f64::from(caps.dpi_x.min(caps.dpi_y)));
            assert!(!first.clipped && !second.clipped);
            assert!(matches!(layout.placement(caps, &square, 2), Err(PrintSinkError::InvalidGeometry)));
        }
    }

    #[test]
    fn sheet_sequence_rejects_wrong_indices_and_flushes_only_complete_or_final_sides() {
        for (mode, expected) in [
            (NUpMode::One, &[(0, true), (0, true), (0, true), (0, true), (0, true)][..]),
            (NUpMode::Two, &[(0, false), (1, true), (0, false), (1, true), (0, true)][..]),
            (NUpMode::Four, &[(0, false), (1, false), (2, false), (3, true), (0, true)][..]),
        ] {
            let mut sequence = PageSequence::new(9..14, mode);
            assert!(matches!(sequence.position(8), Err(PrintSinkError::WrongPage { expected: 9, actual: 8 })));
            for (index, &(slot, ends_sheet)) in (9..14).zip(expected) {
                assert!(!sequence.is_complete());
                assert_eq!(sequence.position(index).unwrap(), SheetStep { slot, ends_sheet });
                sequence.advance();
            }
            assert!(sequence.is_complete());
            assert!(matches!(sequence.position(14), Err(PrintSinkError::InvalidRequest)));
        }
    }

    #[test]
    fn winrt_color_pages_stream_in_selected_order_through_memory_dc_without_spooling() {
        use crate::print_workflow::{PageOrder, PageParity, subset_pages};

        let pdf = imposition_fixture();
        let caps = LANDSCAPE;
        let colors = [[0, 0, 255], [0, 255, 0], [255, 0, 0], [0, 255, 255], [255, 0, 255]];
        // The PDF fixture retains the first page, unlike the approved subset passed to the worker.
        let reverse_even: Vec<_> = subset_pages(1..6, PageOrder { parity: PageParity::Even, reverse: true })
            .unwrap().into_iter().map(|offset| offset + 1).collect();
        for (mode, indices, count) in [
            (NUpMode::Two, &[1, 2, 3, 4, 5][..], 3),
            (NUpMode::Four, &[1, 2, 3, 4, 5][..], 2),
            (NUpMode::Two, reverse_even.as_slice(), 2),
            (NUpMode::Four, reverse_even.as_slice(), 1),
        ] {
            let layout = SheetLayout::new(caps, PrintScale::ActualSize, mode).unwrap();
            let mut sequence = PageSequence::new(indices.iter().copied(), mode);
            let mut side = None;
            let mut drawn = Vec::new();
            let mut sheets = 0;
            render_page_sequence(&pdf, indices.iter().copied(), 96, |page| {
                let step = sequence.position(page.index).unwrap();
                if step.slot == 0 {
                    assert!(side.is_none());
                    side = Some(MemoryDc::with_dimensions(104, 220));
                }
                let memory = side.as_ref().unwrap();
                let placement = layout.placement(caps, &page, step.slot).unwrap();
                draw_raster(memory.dc, &RasterView::new(&page).unwrap(), placement, caps).unwrap();
                drawn.push((placement, colors[page.index as usize - 1]));
                if step.ends_sheet {
                    assert!(unsafe { GdiFlush() }.as_bool());
                    for &(rect, color) in &drawn {
                        assert_eq!(at_center(memory, rect), color);
                    }
                    for unused in drawn.len()..mode.pages_per_sheet() as usize {
                        let rect = layout.placement(caps, &page, unused).unwrap();
                        assert_eq!(at_center(memory, rect), [255; 3]);
                    }
                    assert_eq!(memory.color(50, 108), [255; 3]); // The vertical gutter.
                    assert_eq!(memory.color(100, 50), [255; 3]); // Beyond the printable edge.
                    assert_eq!(memory.color(50, 216), [255; 3]);
                    sheets += 1;
                    drawn.clear();
                    drop(side.take());
                }
                sequence.advance();
                ControlFlow::Continue(())
            }).unwrap();
            assert!(sequence.is_complete() && side.is_none());
            assert_eq!(sheets, count);
        }
    }

    #[test]
    #[ignore = "writes synthetic G127 verification artifacts; set JUEONY_G127_OUTPUT"]
    fn native_g127_sources_and_memory_sheets() {
        use crate::print_workflow::{PageOrder, PageParity, subset_pages};
        use jueony_editor_native::{DocumentFormat, PageLength, Paragraph, TextPosition, open};
        use jueony_editor_native::PageOrientation as SourceOrientation;
        use std::{fs, path::PathBuf};

        let out = PathBuf::from(std::env::var_os("JUEONY_G127_OUTPUT").unwrap());
        fs::create_dir(&out).unwrap();
        for (stock, width, height, orientation, paper) in [
            ("a4-portrait", 59528, 84186, SourceOrientation::Portrait, (794, 1123)),
            ("a4-landscape", 59528, 84186, SourceOrientation::Landscape, (1123, 794)),
            ("letter-portrait", 61200, 79200, SourceOrientation::Portrait, (816, 1056)),
            ("letter-landscape", 61200, 79200, SourceOrientation::Landscape, (1056, 816)),
        ] {
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let mut setup = editor.section_page_setup(blank, 0).unwrap();
            setup.paper_width = PageLength(width);
            setup.paper_height = PageLength(height);
            setup.orientation = orientation;
            let expected_margins = setup.margins;
            let mut version = editor.set_section_page_setup(blank, 0, setup).unwrap();
            let mut at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
            for page in 1..=5 {
                let line = format!("G127 PAGE {page} {}", "X".repeat(page * 4));
                let edit = editor.paste_body(version, at, at, &line).unwrap();
                version = edit.version;
                at = edit.caret;
                if page < 5 {
                    let next = editor.insert_page_break(version, at).unwrap();
                    version = next.version;
                    at = next.caret;
                }
            }
            assert_eq!(editor.page_layout(version, 0..5).unwrap().total_pages, 5);
            for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
                let source = out.join(format!("{stock}.{ext}"));
                let original = editor.encode_document(version, format).unwrap();
                fs::write(&source, &original).unwrap();
                let reopened = editor.open_file(source.clone()).unwrap();
                assert_eq!(editor.section_page_setup(reopened, 0).unwrap().margins, expected_margins);
                let output = out.join(format!("{stock}-{ext}.pdf"));
                editor.export_new_pdf(reopened, 0..5, output.clone()).unwrap();
                editor.export_new_pdf(reopened, 2..4, out.join(format!("{stock}-{ext}-preview.pdf"))).unwrap();
                let pdf = fs::read(output).unwrap();
                let caps = PrinterCaps {
                    dpi_x: 96, dpi_y: 96, paper_width: paper.0, paper_height: paper.1,
                    offset_x: 24, offset_y: 32,
                    printable_width: paper.0 - 24 - 47, printable_height: paper.1 - 32 - 53,
                };
                for (parity, expected) in [(PageParity::Odd, &[4, 2, 0][..]), (PageParity::Even, &[3, 1][..])] {
                    let order = subset_pages(0..5, PageOrder { parity, reverse: true }).unwrap();
                    assert_eq!(order, expected);
                    for mode in [NUpMode::Two, NUpMode::Four] {
                        let layout = SheetLayout::new(caps, PrintScale::Fit, mode).unwrap();
                        let slots = mode.pages_per_sheet() as usize;
                        let mut sequence = PageSequence::new(order.iter().copied(), mode);
                        let mut side = None;
                        let mut printed = Vec::new();
                        let mut sheets = 0;
                        render_page_sequence(&pdf, order.iter().copied(), 96, |page| {
                            let step = sequence.position(page.index).unwrap();
                            assert_eq!(page.index, order[sheets * slots + step.slot]);
                            if step.slot == 0 { side = Some(MemoryDc::with_dimensions(paper.0, paper.1)); }
                            let dc = side.as_ref().unwrap();
                            let rect = layout.placement(caps, &page, step.slot).unwrap();
                            draw_raster(dc.dc, &RasterView::new(&page).unwrap(), rect, caps).unwrap();
                            printed.push(rect);
                            if step.ends_sheet {
                                assert!(unsafe { GdiFlush() }.as_bool());
                                for (slot, rect) in printed.iter().enumerate() {
                                    assert!(rect.x >= 0 && rect.y >= 0 && !rect.clipped);
                                    assert!(rect.x + rect.width <= caps.printable_width);
                                    assert!(rect.y + rect.height <= caps.printable_height);
                                    assert!(has_ink(dc, *rect), "{stock} {ext}: occupied slot {slot}");
                                    if slot > 0 {
                                        let prior = printed[slot - 1];
                                        assert!(rect.y > prior.y || (rect.y == prior.y && rect.x > prior.x));
                                    }
                                }
                                for slot in printed.len()..slots {
                                    assert!(!has_ink(dc, layout.placement(caps, &page, slot).unwrap()));
                                }
                                assert!(!has_ink(dc, Placement { x: caps.printable_width, y: 0,
                                    width: paper.0 - caps.printable_width, height: paper.1, clipped: false }));
                                assert!(!has_ink(dc, Placement { x: 0, y: caps.printable_height,
                                    width: caps.printable_width, height: paper.1 - caps.printable_height, clipped: false }));
                                sheets += 1;
                                printed.clear();
                                side.take();
                            }
                            sequence.advance();
                            ControlFlow::Continue(())
                        }).unwrap();
                        assert!(sequence.is_complete());
                        assert_eq!(sheets, order.len().div_ceil(slots));
                        println!("{stock} {ext}: offsets {order:?}, {slots}-up, {sheets} sheets, {} blank slots",
                            sheets * slots - order.len());
                    }
                }
                assert_eq!(fs::read(source).unwrap(), original);
            }
        }
    }

    fn has_ink(dc: &MemoryDc, rect: Placement) -> bool {
        (rect.y..rect.y + rect.height).any(|y| {
            (rect.x..rect.x + rect.width).any(|x| dc.color(x as usize, y as usize).iter().any(|&c| c < 224))
        })
    }

    #[test]
    fn invalid_pdf_offset_stops_before_any_raster_reaches_the_sink() {
        let pdf = imposition_fixture();
        let mut consumed = 0;
        let result = render_page_sequence(&pdf, [5, 1, 6].into_iter(), 96, |_| {
            consumed += 1;
            ControlFlow::Continue(())
        });
        assert!(matches!(result, Err(crate::print_raster::PrintRasterError::InvalidPageRange)));
        assert_eq!(consumed, 0);
    }

    fn at_center(memory: &MemoryDc, rect: Placement) -> [u8; 3] {
        memory.color((rect.x + rect.width / 2) as usize, (rect.y + rect.height / 2) as usize)
    }

    fn imposition_fixture() -> Vec<u8> {
        let pages = [
            (88, 110, "0 1 1"), // The excluded cyan page.
            (72, 144, "1 0 0"), (144, 72, "0 1 0"), (90, 100, "0 0 1"),
            (190, 54, "1 1 0"), (60, 60, "1 0 1"),
        ];
        let kids: Vec<String> = (3..3 + pages.len()).map(|index| format!("{index} 0 R")).collect();
        let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_owned(), format!(
            "<< /Type /Pages /Count {} /Kids [{}] >>", pages.len(), kids.join(" "),
        )];
        for (index, &(width, height, _)) in pages.iter().enumerate() {
            let stream = index + 3 + pages.len();
            objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Resources << >> /Contents {stream} 0 R >>"));
        }
        for (width, height, color) in pages {
            let stream = format!("{color} rg 0 0 {width} {height} re f\n");
            objects.push(format!("<< /Length {} >>\nstream\n{stream}endstream", stream.len()));
        }
        let mut bytes = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", index + 1).as_bytes());
        }
        let start = bytes.len();
        bytes.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n", objects.len() + 1).as_bytes());
        bytes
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
        width: usize,
        height: usize,
    }

    impl MemoryDc {
        fn new() -> Self {
            Self::with_dimensions(6, 6)
        }

        fn with_dimensions(width: i32, height: i32) -> Self {
            let dc = unsafe { CreateCompatibleDC(None) };
            assert!(!dc.is_invalid());
            let mut pixels = ptr::null_mut::<c_void>();
            let bitmap = unsafe { CreateDIBSection(Some(dc), &bitmap_info(width, height), DIB_RGB_COLORS, &mut pixels, None, 0) }.unwrap();
            let memory = Self {
                dc, bitmap, previous: unsafe { SelectObject(dc, HGDIOBJ(bitmap.0)) },
                pixels: pixels.cast(), width: width as usize, height: height as usize,
            };
            assert!(!memory.previous.is_invalid() && !memory.pixels.is_null());
            unsafe { memory.pixels.write_bytes(255, memory.width * memory.height * 4) };
            memory
        }

        fn color(&self, x: usize, y: usize) -> [u8; 3] {
            assert!(x < self.width && y < self.height);
            let pixel = unsafe { self.pixels.add((y * self.width + x) * 4) };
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
