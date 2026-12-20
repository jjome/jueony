use std::ops::{ControlFlow, Range};

use windows::{
    Data::Pdf::{PdfDocument, PdfPage, PdfPageRenderOptions},
    Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapPixelFormat, BitmapTransform,
        ColorManagementMode, ExifOrientationMode,
    },
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
    UI::Color,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::Error,
};

const DIPS_PER_INCH: f64 = 96.0;
const BYTES_PER_PIXEL: usize = 4;
const MAX_PAGE_BYTES: usize = 256 * 1024 * 1024;

pub(crate) struct PrintRasterPage {
    pub(crate) index: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) source_width_dips: f32,
    pub(crate) source_height_dips: f32,
    pub(crate) stride: usize,
    /// Tightly packed top-down blue, green, red and unused bytes.
    pub(crate) bgrx: Vec<u8>,
}

#[derive(Debug)]
pub(crate) enum PrintRasterError {
    InvalidDpi,
    InvalidPageRange,
    InvalidPageSize,
    InputTooLarge,
    IncompleteInput,
    RasterTooLarge,
    UnexpectedBitmap,
    Cancelled,
    Windows(Error),
}

impl From<Error> for PrintRasterError {
    fn from(error: Error) -> Self {
        Self::Windows(error)
    }
}

/// Runs on the caller's print worker. Break stops before the next page.
pub(crate) fn render_pages(
    pdf: &[u8],
    pages: Range<u32>,
    dpi: u32,
    consume: impl FnMut(PrintRasterPage) -> ControlFlow<()>,
) -> Result<(), PrintRasterError> {
    render_page_sequence(pdf, pages, dpi, consume)
}

pub(crate) fn render_page_sequence(
    pdf: &[u8],
    pages: impl Iterator<Item = u32> + Clone,
    dpi: u32,
    consume: impl FnMut(PrintRasterPage) -> ControlFlow<()>,
) -> Result<(), PrintRasterError> {
    render_locked_pages(pdf, "", pages, dpi, consume)
}

/// The same from a PDF that opens with `password`; an empty one is none.
pub(crate) fn render_locked_pages(
    pdf: &[u8],
    password: &str,
    pages: impl Iterator<Item = u32> + Clone,
    dpi: u32,
    mut consume: impl FnMut(PrintRasterPage) -> ControlFlow<()>,
) -> Result<(), PrintRasterError> {
    if dpi == 0 {
        return Err(PrintRasterError::InvalidDpi);
    }
    if pages.clone().next().is_none() {
        return Err(PrintRasterError::InvalidPageRange);
    }
    let _apartment = RuntimeApartment::enter()?;
    let input = input_stream(pdf)?;
    let document = if password.is_empty() {
        PdfDocument::LoadFromStreamAsync(&input)?.join()?
    } else {
        PdfDocument::LoadFromStreamWithPasswordAsync(&input, &windows::core::HSTRING::from(password))?.join()?
    };
    let count = document.PageCount()?;
    if pages.clone().any(|index| index >= count) {
        return Err(PrintRasterError::InvalidPageRange);
    }
    let options = PdfPageRenderOptions::new()?;
    options.SetBitmapEncoderId(BitmapEncoder::PngEncoderId()?)?;
    options.SetBackgroundColor(Color { A: 255, R: 255, G: 255, B: 255 })?;
    options.SetIsIgnoringHighContrast(true)?;
    let transform = BitmapTransform::new()?;

    for index in pages {
        let page = document.GetPage(index)?;
        let rendered = render_page(&page, index, dpi, &options, &transform);
        let closed = page.Close();
        let rendered = rendered?;
        closed?;
        if consume(rendered).is_break() {
            return Err(PrintRasterError::Cancelled);
        }
    }
    Ok(())
}

/// A picture file as width, height and top-down blue, green, red, alpha bytes, for 그림
/// 워터마크. Runs on the print worker.
pub(crate) fn decode_picture(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), PrintRasterError> {
    let _apartment = RuntimeApartment::enter()?;
    let input = input_stream(bytes)?;
    let decoder = BitmapDecoder::CreateAsync(&input)?.join()?;
    let (width, height) = (decoder.PixelWidth()?, decoder.PixelHeight()?);
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) * 4 > MAX_PAGE_BYTES as u64 {
        return Err(PrintRasterError::RasterTooLarge);
    }
    let pixels = decoder.GetPixelDataTransformedAsync(
        BitmapPixelFormat::Bgra8,
        BitmapAlphaMode::Straight,
        &BitmapTransform::new()?,
        ExifOrientationMode::RespectExifOrientation,
        ColorManagementMode::ColorManageToSRgb,
    )?.join()?.DetachPixelData()?;
    if pixels.len() != width as usize * height as usize * 4 {
        return Err(PrintRasterError::UnexpectedBitmap);
    }
    Ok((width, height, pixels.to_vec()))
}

fn input_stream(pdf: &[u8]) -> Result<InMemoryRandomAccessStream, PrintRasterError> {
    let count = u32::try_from(pdf.len()).map_err(|_| PrintRasterError::InputTooLarge)?;
    let stream = InMemoryRandomAccessStream::new()?;
    let output = stream.GetOutputStreamAt(0)?;
    let writer = DataWriter::CreateDataWriter(&output)?;
    writer.WriteBytes(pdf)?;
    let stored = writer.StoreAsync()?.join()?;
    if stored != count || !writer.FlushAsync()?.join()? {
        return Err(PrintRasterError::IncompleteInput);
    }
    writer.DetachStream()?;
    stream.Seek(0)?;
    Ok(stream)
}

fn render_page(
    page: &PdfPage,
    index: u32,
    dpi: u32,
    options: &PdfPageRenderOptions,
    transform: &BitmapTransform,
) -> Result<PrintRasterPage, PrintRasterError> {
    let source = page.Size()?;
    let width = pixels_for_print(source.Width, dpi)?;
    let height = pixels_for_print(source.Height, dpi)?;
    let stride = (width as usize).checked_mul(BYTES_PER_PIXEL).ok_or(PrintRasterError::RasterTooLarge)?;
    let expected = stride.checked_mul(height as usize)
        .filter(|bytes| *bytes <= MAX_PAGE_BYTES)
        .ok_or(PrintRasterError::RasterTooLarge)?;

    options.SetDestinationWidth(width)?;
    options.SetDestinationHeight(height)?;
    let output = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&output, options)?.join()?;
    output.Seek(0)?;
    let decoder = BitmapDecoder::CreateAsync(&output)?.join()?;
    if decoder.PixelWidth()? != width || decoder.PixelHeight()? != height {
        return Err(PrintRasterError::UnexpectedBitmap);
    }
    let pixels = decoder.GetPixelDataTransformedAsync(
        BitmapPixelFormat::Bgra8,
        BitmapAlphaMode::Ignore,
        transform,
        ExifOrientationMode::IgnoreExifOrientation,
        ColorManagementMode::ColorManageToSRgb,
    )?.join()?.DetachPixelData()?;
    if pixels.len() != expected {
        return Err(PrintRasterError::UnexpectedBitmap);
    }
    Ok(PrintRasterPage {
        index,
        width,
        height,
        source_width_dips: source.Width,
        source_height_dips: source.Height,
        stride,
        bgrx: pixels.to_vec(),
    })
}

fn pixels_for_print(dips: f32, dpi: u32) -> Result<u32, PrintRasterError> {
    if !dips.is_finite() || dips <= 0.0 {
        return Err(PrintRasterError::InvalidPageSize);
    }
    let pixels = (f64::from(dips) * f64::from(dpi) / DIPS_PER_INCH).round().max(1.0);
    if pixels > f64::from(u32::MAX) {
        return Err(PrintRasterError::RasterTooLarge);
    }
    Ok(pixels as u32)
}

struct RuntimeApartment;

impl RuntimeApartment {
    fn enter() -> Result<Self, Error> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        Ok(Self)
    }
}

impl Drop for RuntimeApartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}
