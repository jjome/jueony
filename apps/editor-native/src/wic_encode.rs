//! Writes pictures with the Windows Imaging Component: PNG, JPEG, BMP, GIF and TIFF, in colour,
//! grey or black and white, at a stated resolution. 그림으로 저장하기 and PDF's 그림 품질 use it.

use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatBmp, GUID_ContainerFormatGif, GUID_ContainerFormatJpeg,
    GUID_ContainerFormatPng, GUID_ContainerFormatTiff, GUID_WICPixelFormat1bppIndexed, GUID_WICPixelFormat24bppBGR,
    GUID_WICPixelFormat32bppBGR, GUID_WICPixelFormat8bppGray, GUID_WICPixelFormat8bppIndexed, IWICBitmapFrameEncode,
    IWICBitmapSource, IWICImagingFactory, IWICPalette, WICBitmapDitherTypeErrorDiffusion, WICBitmapDitherTypeNone,
    WICBitmapEncoderNoCache, WICBitmapPaletteTypeCustom, WICBitmapPaletteTypeFixedBW,
};
use windows::Win32::System::Com::StructuredStorage::{IPropertyBag2, PROPBAG2};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, STREAM_SEEK_END, STREAM_SEEK_SET,
};
use windows::Win32::System::Variant::{VARIANT, VT_R4};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Error, GUID, PWSTR, Result};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PictureFormat {
    #[default]
    Png,
    Jpeg,
    Bmp,
    Gif,
    Tiff,
}

impl PictureFormat {
    pub(crate) const ALL: [Self; 5] = [Self::Png, Self::Jpeg, Self::Bmp, Self::Gif, Self::Tiff];
    pub(crate) const LABELS: [&str; 5] = ["PNG (*.png)", "JPEG (*.jpg)", "BMP (*.bmp)", "GIF (*.gif)", "TIFF (*.tif)"];

    pub(crate) fn extension(self) -> &'static str {
        match self { Self::Png => "png", Self::Jpeg => "jpg", Self::Bmp => "bmp", Self::Gif => "gif", Self::Tiff => "tif" }
    }

    fn container(self) -> GUID {
        match self {
            Self::Png => GUID_ContainerFormatPng,
            Self::Jpeg => GUID_ContainerFormatJpeg,
            Self::Bmp => GUID_ContainerFormatBmp,
            Self::Gif => GUID_ContainerFormatGif,
            Self::Tiff => GUID_ContainerFormatTiff,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PictureColours {
    #[default]
    Colour,
    Grey,
    BlackAndWhite,
}

impl PictureColours {
    pub(crate) const ALL: [Self; 3] = [Self::Colour, Self::Grey, Self::BlackAndWhite];
    pub(crate) const LABELS: [&str; 3] = ["컬러", "회색조", "흑백"];
}

/// The brightness of a blue, green, red pixel, 0 to 255.
pub(crate) fn luma(pixel: &[u8]) -> u8 {
    ((u32::from(pixel[0]) * 114 + u32::from(pixel[1]) * 587 + u32::from(pixel[2]) * 299 + 500) / 1000) as u8
}

/// Held while WIC is in use; a thread already in another apartment goes on in it.
struct Apartment(bool);

impl Apartment {
    fn enter() -> Self {
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

/// Encodes one picture. `bgrx` is top-down blue, green, red and an unused byte, `width * 4` bytes
/// a row; `quality` (1 to 100) counts for JPEG only.
pub(crate) fn encode(
    format: PictureFormat, colours: PictureColours, width: u32, height: u32, bgrx: &[u8], dpi: f64, quality: u8,
) -> Result<Vec<u8>> {
    let _apartment = Apartment::enter();
    if width == 0 || height == 0 || bgrx.len() != width as usize * height as usize * 4 {
        return Err(Error::from_hresult(windows::Win32::Foundation::E_INVALIDARG));
    }
    let factory: IWICImagingFactory = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? };
    let grey;
    let (pixels, pixel_format, stride): (&[u8], GUID, u32) = match colours {
        PictureColours::Colour => (bgrx, GUID_WICPixelFormat32bppBGR, width * 4),
        _ => {
            let cut = colours == PictureColours::BlackAndWhite;
            grey = bgrx.chunks_exact(4).map(|pixel| {
                let value = luma(pixel);
                if cut { if value < 160 { 0 } else { 255 } } else { value }
            }).collect::<Vec<u8>>();
            (&grey, GUID_WICPixelFormat8bppGray, width)
        }
    };
    let source: IWICBitmapSource = unsafe { factory.CreateBitmapFromMemory(width, height, &pixel_format, stride, pixels)? }.into();
    let none: Option<&IWICPalette> = None;
    // What each container stores: 1, 8 or 24 bits a pixel, with a palette where it needs one.
    let (target, palette) = match (format, colours) {
        (_, PictureColours::Colour) if format != PictureFormat::Gif => (GUID_WICPixelFormat24bppBGR, None),
        (PictureFormat::Jpeg, _) => (GUID_WICPixelFormat8bppGray, None),
        (_, PictureColours::BlackAndWhite) if format != PictureFormat::Gif => {
            let palette = unsafe { factory.CreatePalette()? };
            unsafe { palette.InitializePredefined(WICBitmapPaletteTypeFixedBW, false)? };
            (GUID_WICPixelFormat1bppIndexed, Some(palette))
        }
        (PictureFormat::Png | PictureFormat::Tiff, PictureColours::Grey) => (GUID_WICPixelFormat8bppGray, None),
        _ => {
            let palette = unsafe { factory.CreatePalette()? };
            if colours == PictureColours::Colour {
                unsafe { palette.InitializeFromBitmap(&source, 256, false)? };
            } else {
                let greys: Vec<u32> = (0..256_u32).map(|value| 0xFF00_0000 | value << 16 | value << 8 | value).collect();
                unsafe { palette.InitializeCustom(&greys)? };
            }
            (GUID_WICPixelFormat8bppIndexed, Some(palette))
        }
    };
    let converter = unsafe { factory.CreateFormatConverter()? };
    let dither = if format == PictureFormat::Gif && colours == PictureColours::Colour { WICBitmapDitherTypeErrorDiffusion } else { WICBitmapDitherTypeNone };
    match &palette {
        Some(palette) => unsafe { converter.Initialize(&source, &target, dither, palette, 0.0, WICBitmapPaletteTypeCustom)? },
        None => unsafe { converter.Initialize(&source, &target, dither, none, 0.0, WICBitmapPaletteTypeCustom)? },
    }
    let stream = unsafe { SHCreateMemStream(None) }.ok_or_else(Error::from_thread)?;
    let encoder = unsafe { factory.CreateEncoder(&format.container(), std::ptr::null())? };
    unsafe { encoder.Initialize(&stream, WICBitmapEncoderNoCache)? };
    let mut frame: Option<IWICBitmapFrameEncode> = None;
    let mut options: Option<IPropertyBag2> = None;
    unsafe { encoder.CreateNewFrame(&mut frame, &mut options)? };
    let frame = frame.ok_or_else(Error::from_thread)?;
    if let (PictureFormat::Jpeg, Some(options)) = (format, &options) {
        let mut name: Vec<u16> = "ImageQuality".encode_utf16().chain([0]).collect();
        let property = PROPBAG2 { pstrName: PWSTR(name.as_mut_ptr()), ..Default::default() };
        let mut value = VARIANT::default();
        unsafe {
            let inner = &mut *value.Anonymous.Anonymous;
            inner.vt = VT_R4;
            inner.Anonymous.fltVal = f32::from(quality.clamp(1, 100)) / 100.0;
            options.Write(1, &property, &value)?;
        }
    }
    unsafe {
        frame.Initialize(options.as_ref())?;
        frame.SetSize(width, height)?;
        // GIF has nowhere to keep a resolution.
        if format != PictureFormat::Gif {
            frame.SetResolution(dpi, dpi)?;
        }
        let mut stored = target;
        frame.SetPixelFormat(&mut stored)?;
        if let Some(palette) = &palette {
            frame.SetPalette(palette)?;
        }
        frame.WriteSource(&converter, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()?;
        let mut length = 0_u64;
        stream.Seek(0, STREAM_SEEK_END, Some(&mut length))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut bytes = vec![0_u8; length as usize];
        let mut at = 0;
        while at < bytes.len() {
            let mut read = 0;
            let wanted = (bytes.len() - at).min(1 << 20) as u32;
            stream.Read(bytes[at..].as_mut_ptr().cast(), wanted, Some(&mut read)).ok()?;
            if read == 0 {
                return Err(Error::from_hresult(windows::Win32::Foundation::E_FAIL));
            }
            at += read as usize;
        }
        Ok(bytes)
    }
}

/// A picture file's width, height and top-down blue, green, red, alpha bytes.
pub(crate) fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::Graphics::Imaging::{GUID_WICPixelFormat32bppBGRA, WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand};
    let _apartment = Apartment::enter();
    let factory: IWICImagingFactory = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let stream = unsafe { SHCreateMemStream(Some(bytes)) }?;
    let decoder = unsafe { factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand) }.ok()?;
    let frame = unsafe { decoder.GetFrame(0) }.ok()?;
    let converted = unsafe { WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA, &frame) }.ok()?;
    let (mut width, mut height) = (0_u32, 0_u32);
    unsafe { converted.GetSize(&mut width, &mut height) }.ok()?;
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 100_000_000 {
        return None;
    }
    let mut pixels = vec![0_u8; width as usize * height as usize * 4];
    unsafe { converted.CopyPixels(std::ptr::null(), width * 4, &mut pixels) }.ok()?;
    Some((width, height, pixels))
}
