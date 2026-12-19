//! Picture files on the way in and out of the document: the formats 그림 넣기 takes, the size a
//! picture gets on the page, 용량 줄이기's fewer pixels, and the file dialogs.

use std::path::{Path, PathBuf};

use jueony_editor_native::picture_edits::{PictureFile, svg_to_png};
use jueony_editor_native::{Jueony, PageLength, SectionPageSetup};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    Common::COMDLG_FILTERSPEC, FOS_ALLOWMULTISELECT, FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR,
    FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FileOpenDialog, FileSaveDialog, IFileDialogCustomize, IFileOpenDialog, IFileSaveDialog,
    SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, Interface, PCWSTR, w};

use crate::file_dialog::{DialogApartment, FileDialogError, selected_filesystem_path};

/// The largest picture or video file put into a document.
pub(crate) const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// The largest picture: what the pages draw.
const MAX_PICTURE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_SIDE: u32 = 4096;
const PICTURE_EXTENSIONS: [&str; 11] = ["png", "jpg", "jpeg", "bmp", "tif", "tiff", "gif", "webp", "svg", "wmf", "emf"];
/// HWPUNIT in one pixel at 96 dots an inch.
const UNITS_PER_PIXEL: u32 = 75;

pub(crate) fn extension(path: &Path) -> String {
    path.extension().map(|extension| extension.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

pub(crate) fn is_picture(path: &Path) -> bool {
    let extension = extension(path);
    PICTURE_EXTENSIONS.contains(&extension.as_str())
}

/// Reads a whole file of at most `limit` bytes.
pub(crate) fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let file = std::fs::File::open(path).map_err(|_| format!("{name} 파일을 열 수 없습니다."))?;
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).map_err(|_| format!("{name} 파일을 읽을 수 없습니다."))?;
    if bytes.len() as u64 > limit {
        return Err(format!("{name} 파일이 {}MB보다 큽니다.", limit / 1024 / 1024));
    }
    if bytes.is_empty() { Err(format!("{name} 파일이 비어 있습니다.")) } else { Ok(bytes) }
}

/// The extension a picture's own bytes call for, whatever its file is named.
fn stored_extension(bytes: &[u8], named: &str) -> String {
    let kind = if bytes.starts_with(b"\x89PNG") { "png" }
        else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) { "jpg" }
        else if bytes.starts_with(b"BM") { "bmp" }
        else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") { "tif" }
        else if bytes.starts_with(b"GIF8") { "gif" }
        else if bytes.get(8..12) == Some(b"WEBP") { "webp" }
        else if bytes.get(40..44) == Some(b" EMF") { "emf" }
        else if matches!(named, "svg" | "wmf") { named }
        else { "" };
    kind.to_owned()
}

/// A picture file ready for the document. A WebP, which other editors may not draw, goes in as a
/// PNG; a picture over 4096 pixels goes in smaller. A `link` keeps the file as it is.
pub(crate) fn load_picture(path: &Path, link: bool) -> Result<PictureFile, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let bytes = read_file(path, MAX_FILE_BYTES)?;
    let file = picture_from_bytes(bytes, &extension(path)).ok_or_else(|| format!("{name}: 그림을 읽을 수 없거나 지원하지 않는 형식입니다."))?;
    if link {
        // The document names the file; what is drawn is held beside it.
        return Ok(PictureFile { link: Some(path.to_string_lossy().into_owned()), extension: extension(path), ..file });
    }
    Ok(file)
}

pub(crate) fn picture_from_bytes(bytes: Vec<u8>, named: &str) -> Option<PictureFile> {
    let kind = stored_extension(&bytes, named);
    if kind == "webp" {
        let (png, width, height) = webp_png(&bytes)?;
        return picture_from_bytes(png, "png").map(|file| PictureFile { pixels: (width.min(file.pixels.0), height.min(file.pixels.1)), ..file });
    }
    if let Ok(pixels) = Jueony::inline_picture_pixels(&bytes) {
        if bytes.len() as u64 <= MAX_PICTURE_BYTES {
            return Some(PictureFile { bytes, extension: kind, pixels, link: None });
        }
    }
    // Too many pixels or bytes, or a kind of PNG or JPEG the pages do not draw: Windows decodes it.
    let picture = Pixels::decode(&bytes)?;
    let scale = (f64::from(MAX_SIDE) / f64::from(picture.width.max(picture.height))).min(1.0);
    let side = |value: u32| ((f64::from(value) * scale).floor() as u32).max(1);
    let picture = if scale < 1.0 { picture.scaled(side(picture.width), side(picture.height))? } else { picture };
    let (bytes, extension) = if kind == "jpg" { (picture.jpeg(0.9)?, "jpg") } else { (picture.png()?, "png") };
    Some(PictureFile { pixels: (picture.width, picture.height), bytes, extension: extension.to_owned(), link: None })
}

/// A WebP as a PNG of its own size, drawn by the SVG renderer as its only picture.
fn webp_png(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let (width, height) = Jueony::inline_picture_pixels(bytes).ok()?;
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{width}\" height=\"{height}\"><image width=\"{width}\" height=\"{height}\" xlink:href=\"data:image/webp;base64,{}\"/></svg>",
        base64(bytes),
    );
    Some((svg_to_png(svg.as_bytes(), width, height)?, width, height))
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes.chunks(3).flat_map(|chunk| {
        let word = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        let length = chunk.len();
        (0..4).map(move |index| if index <= length { char::from(LETTERS[((word >> (18 - 6 * index)) & 63) as usize]) } else { '=' })
    }).collect()
}

/// The size a picture of `pixels` gets on the page: its own at 96 dots an inch, smaller when it
/// would pass the body.
pub(crate) fn page_size(pixels: (u32, u32), setup: &SectionPageSetup) -> (u32, u32) {
    use jueony_editor_native::PageOrientation;
    let (paper_width, paper_height) = match setup.orientation {
        PageOrientation::Portrait => (setup.paper_width.0, setup.paper_height.0),
        PageOrientation::Landscape => (setup.paper_height.0, setup.paper_width.0),
    };
    let margins = &setup.margins;
    let free = |stock: u32, taken: &[PageLength]| taken.iter().fold(stock, |space, length| space.saturating_sub(length.0)).max(2835);
    let width_limit = free(paper_width, &[margins.left, margins.right, margins.gutter]);
    let height_limit = free(paper_height, &[margins.top, margins.bottom, margins.header, margins.footer]);
    let (width, height) = (f64::from(pixels.0.max(1) * UNITS_PER_PIXEL), f64::from(pixels.1.max(1) * UNITS_PER_PIXEL));
    let scale = (f64::from(width_limit) / width).min(f64::from(height_limit) * 0.9 / height).min(1.0);
    (((width * scale) as u32).max(1), ((height * scale) as u32).max(1))
}

/// Plain pixels, blue, green, red, alpha from the top left.
pub(crate) struct Pixels {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) bgra: Vec<u8>,
}

fn with_com<Outcome>(work: impl FnOnce() -> Option<Outcome>) -> Option<Outcome> {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    let entered = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let outcome = work();
    if entered {
        unsafe { CoUninitialize() };
    }
    outcome
}

impl Pixels {
    /// The first picture in `bytes`, by Windows' decoders.
    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        use windows::Win32::Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory, WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand,
        };
        with_com(|| {
            let factory: IWICImagingFactory = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.ok()?;
            let stream = unsafe { factory.CreateStream() }.ok()?;
            unsafe { stream.InitializeFromMemory(bytes) }.ok()?;
            let decoder = unsafe { factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand) }.ok()?;
            let frame = unsafe { decoder.GetFrame(0) }.ok()?;
            let converted = unsafe { WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA, &frame) }.ok()?;
            let (mut width, mut height) = (0_u32, 0_u32);
            unsafe { converted.GetSize(&mut width, &mut height) }.ok()?;
            if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 200_000_000 {
                return None;
            }
            let mut bgra = vec![0_u8; width as usize * height as usize * 4];
            unsafe { converted.CopyPixels(std::ptr::null(), width * 4, &mut bgra) }.ok()?;
            Some(Self { width, height, bgra })
        })
    }

    /// The part from (left, top), no larger than the picture.
    pub(crate) fn cropped(&self, left: u32, top: u32, width: u32, height: u32) -> Option<Self> {
        let (left, top) = (left.min(self.width), top.min(self.height));
        let (width, height) = (width.min(self.width - left), height.min(self.height - top));
        if width == 0 || height == 0 {
            return None;
        }
        let stride = self.width as usize * 4;
        let mut bgra = Vec::with_capacity(width as usize * height as usize * 4);
        for row in self.bgra.chunks_exact(stride).skip(top as usize).take(height as usize) {
            bgra.extend_from_slice(&row[left as usize * 4..][..width as usize * 4]);
        }
        Some(Self { width, height, bgra })
    }

    /// Each new pixel is the mean of the old ones it covers, weighted by how opaque they are.
    pub(crate) fn scaled(&self, width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        let span = |index: u32, new: u32, old: u32| {
            let from = (u64::from(index) * u64::from(old) / u64::from(new)) as u32;
            let to = ((u64::from(index) + 1) * u64::from(old)).div_ceil(u64::from(new)) as u32;
            (from as usize, to.clamp(from + 1, old.max(from + 1)) as usize)
        };
        let columns: Vec<(usize, usize)> = (0..width).map(|x| span(x, width, self.width)).collect();
        let stride = self.width as usize * 4;
        let mut bgra = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            let (top, bottom) = span(y, height, self.height);
            for &(left, right) in &columns {
                let (mut sums, mut alpha, mut count) = ([0_u64; 3], 0_u64, 0_u64);
                for row in top..bottom.min(self.height as usize) {
                    for pixel in self.bgra[row * stride + left * 4..row * stride + right.min(self.width as usize) * 4].chunks_exact(4) {
                        let weight = u64::from(pixel[3]);
                        for (sum, part) in sums.iter_mut().zip(pixel) {
                            *sum += u64::from(*part) * weight;
                        }
                        alpha += weight;
                        count += 1;
                    }
                }
                let mean = |sum: u64| sum.checked_div(alpha).unwrap_or(0) as u8;
                bgra.extend_from_slice(&[mean(sums[0]), mean(sums[1]), mean(sums[2]), alpha.checked_div(count).unwrap_or(0) as u8]);
            }
        }
        Some(Self { width, height, bgra })
    }

    pub(crate) fn png(&self) -> Option<Vec<u8>> {
        let opaque = self.bgra.chunks_exact(4).all(|pixel| pixel[3] == 255);
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.width, self.height);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_color(if opaque { png::ColorType::Rgb } else { png::ColorType::Rgba });
        let data: Vec<u8> = if opaque {
            self.bgra.chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0]]).collect()
        } else {
            self.bgra.chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]]).collect()
        };
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&data).ok()?;
        drop(writer);
        Some(bytes)
    }

    /// Rows over white, for formats without transparency: blue, green, red, each row padded to
    /// `align` bytes.
    fn opaque_rows(&self, align: usize) -> (usize, Vec<Vec<u8>>) {
        let stride = (self.width as usize * 3).div_ceil(align) * align;
        let rows = self.bgra.chunks_exact(self.width as usize * 4).map(|row| {
            let mut line: Vec<u8> = row.chunks_exact(4).flat_map(|pixel| {
                let alpha = u32::from(pixel[3]);
                [0, 1, 2].map(|part| ((u32::from(pixel[part]) * alpha + 255 * (255 - alpha)) / 255) as u8)
            }).collect();
            line.resize(stride, 0);
            line
        }).collect();
        (stride, rows)
    }

    pub(crate) fn bmp(&self) -> Vec<u8> {
        let (stride, rows) = self.opaque_rows(4);
        let size = stride * self.height as usize;
        let mut bytes = Vec::with_capacity(54 + size);
        bytes.extend_from_slice(b"BM");
        for value in [(54 + size) as u32, 0, 54, 40, self.width, self.height] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&[1, 0, 24, 0]);
        for value in [0, size as u32, 3780, 3780, 0, 0] {
            bytes.extend_from_slice(&u32::to_le_bytes(value));
        }
        rows.iter().rev().for_each(|row| bytes.extend_from_slice(row));
        bytes
    }

    /// A JPEG of `quality` (0 to 1), by Windows' encoder.
    pub(crate) fn jpeg(&self, quality: f32) -> Option<Vec<u8>> {
        use windows::Win32::Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR, IWICBitmapFrameEncode, IWICImagingFactory,
            WICBitmapEncoderNoCache,
        };
        use windows::Win32::Foundation::HGLOBAL;
        use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, GetHGlobalFromStream, IPropertyBag2, PROPBAG2};
        use windows::Win32::System::Com::{STATFLAG_NONAME, STATSTG};
        use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
        let (stride, rows) = self.opaque_rows(4);
        with_com(|| {
            let factory: IWICImagingFactory = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.ok()?;
            let output = unsafe { CreateStreamOnHGlobal(HGLOBAL::default(), true) }.ok()?;
            let encoder = unsafe { factory.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null()) }.ok()?;
            unsafe { encoder.Initialize(&output, WICBitmapEncoderNoCache) }.ok()?;
            let (mut frame, mut options): (Option<IWICBitmapFrameEncode>, Option<IPropertyBag2>) = (None, None);
            unsafe { encoder.CreateNewFrame(&mut frame, &mut options) }.ok()?;
            let (frame, options) = (frame?, options?);
            let mut name = "ImageQuality\0".encode_utf16().collect::<Vec<u16>>();
            let property = PROPBAG2 { pstrName: windows::core::PWSTR(name.as_mut_ptr()), ..Default::default() };
            let value = float_variant(quality);
            // Without this setting the encoder uses its own quality.
            let _ = unsafe { options.Write(1, &property, &value) };
            unsafe { frame.Initialize(&options) }.ok()?;
            unsafe { frame.SetSize(self.width, self.height) }.ok()?;
            let mut format = GUID_WICPixelFormat24bppBGR;
            unsafe { frame.SetPixelFormat(&mut format) }.ok()?;
            if format != GUID_WICPixelFormat24bppBGR {
                return None;
            }
            let pixels = rows.concat();
            unsafe { frame.WritePixels(self.height, stride as u32, &pixels) }.ok()?;
            unsafe { frame.Commit() }.ok()?;
            unsafe { encoder.Commit() }.ok()?;
            let mut stat = STATSTG::default();
            unsafe { output.Stat(&mut stat, STATFLAG_NONAME) }.ok()?;
            let memory = unsafe { GetHGlobalFromStream(&output) }.ok()?;
            let data = unsafe { GlobalLock(memory) };
            if data.is_null() {
                return None;
            }
            let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), stat.cbSize as usize) }.to_vec();
            let _ = unsafe { GlobalUnlock(memory) };
            Some(bytes)
        })
    }
}

fn float_variant(value: f32) -> windows::Win32::System::Variant::VARIANT {
    use std::mem::ManuallyDrop;
    use windows::Win32::System::Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_R4};
    VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                vt: VT_R4, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: VARIANT_0_0_0 { fltVal: value },
            }),
        },
    }
}

/// 그림 넣기's choices beside the files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InsertOptions {
    /// 문서에 포함; otherwise the document links to the file.
    pub(crate) embed: bool,
    /// 글자처럼 취급.
    pub(crate) inline: bool,
    /// 마우스로 크기 지정.
    pub(crate) drag: bool,
    /// 파일 이름을 캡션으로.
    pub(crate) caption: bool,
}

thread_local! {
    /// The choices of this run's last 그림 넣기, as Hangul keeps them for the next.
    static LAST: std::cell::Cell<InsertOptions> =
        const { std::cell::Cell::new(InsertOptions { embed: true, inline: true, drag: false, caption: false }) };
}

pub(crate) fn last_insert_options() -> InsertOptions {
    LAST.get()
}

fn item_path(item: &windows::Win32::UI::Shell::IShellItem) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let wide = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }.ok()?;
    let path = PathBuf::from(std::ffi::OsString::from_wide(unsafe { wide.as_wide() }));
    unsafe { CoTaskMemFree(Some(wide.0.cast_const().cast())) };
    Some(path)
}

/// 그림 넣기: the files chosen, in name order as listed, and the options; `None` when cancelled.
pub(crate) fn choose_pictures(owner: HWND) -> Result<Option<(Vec<PathBuf>, InsertOptions)>, FileDialogError> {
    const EMBED: u32 = 1;
    const INLINE: u32 = 2;
    const DRAG: u32 = 3;
    const CAPTION: u32 = 4;
    let _apartment = DialogApartment::enter()?;
    let dialog: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
    let filters = [
        COMDLG_FILTERSPEC {
            pszName: w!("모든 그림 파일"),
            pszSpec: w!("*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.tif;*.tiff;*.webp;*.svg;*.wmf;*.emf"),
        },
        COMDLG_FILTERSPEC { pszName: w!("PNG (*.png)"), pszSpec: w!("*.png") },
        COMDLG_FILTERSPEC { pszName: w!("JPG (*.jpg;*.jpeg)"), pszSpec: w!("*.jpg;*.jpeg") },
        COMDLG_FILTERSPEC { pszName: w!("BMP (*.bmp)"), pszSpec: w!("*.bmp") },
        COMDLG_FILTERSPEC { pszName: w!("GIF (*.gif)"), pszSpec: w!("*.gif") },
        COMDLG_FILTERSPEC { pszName: w!("TIFF (*.tif;*.tiff)"), pszSpec: w!("*.tif;*.tiff") },
        COMDLG_FILTERSPEC { pszName: w!("WebP (*.webp)"), pszSpec: w!("*.webp") },
        COMDLG_FILTERSPEC { pszName: w!("SVG (*.svg)"), pszSpec: w!("*.svg") },
        COMDLG_FILTERSPEC { pszName: w!("메타파일 (*.wmf;*.emf)"), pszSpec: w!("*.wmf;*.emf") },
    ];
    let last = LAST.get();
    let custom: IFileDialogCustomize = dialog.cast()?;
    unsafe {
        dialog.SetOptions(dialog.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_FILEMUSTEXIST
            | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT)?;
        dialog.SetFileTypes(&filters)?;
        dialog.SetTitle(w!("그림 넣기"))?;
        dialog.SetOkButtonLabel(w!("열기"))?;
        custom.AddCheckButton(EMBED, w!("문서에 포함(&E)"), last.embed)?;
        custom.AddCheckButton(INLINE, w!("글자처럼 취급(&C)"), last.inline)?;
        custom.AddCheckButton(DRAG, w!("마우스로 크기 지정(&R)"), last.drag)?;
        custom.AddCheckButton(CAPTION, w!("파일 이름을 캡션으로 넣기(&F)"), last.caption)?;
    }
    if selected_filesystem_path(&dialog, owner)?.is_none() {
        return Ok(None);
    }
    let checked = |id: u32, kept: bool| unsafe { custom.GetCheckButtonState(id) }.map_or(kept, |state| state.as_bool());
    let options = InsertOptions {
        embed: checked(EMBED, last.embed), inline: checked(INLINE, last.inline), drag: checked(DRAG, last.drag), caption: checked(CAPTION, last.caption),
    };
    LAST.set(options);
    let items = unsafe { dialog.GetResults()? };
    let count = unsafe { items.GetCount()? };
    let paths = (0..count).filter_map(|index| item_path(&unsafe { items.GetItemAt(index) }.ok()?)).collect();
    Ok(Some((paths, options)))
}

/// Chooses one existing file; `filters` are (name, patterns).
pub(crate) fn choose_file(owner: HWND, title: &str, filters: &[(&str, &str)]) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
    let texts: Vec<(HSTRING, HSTRING)> = filters.iter().map(|(name, spec)| (HSTRING::from(*name), HSTRING::from(*spec))).collect();
    let specs: Vec<COMDLG_FILTERSPEC> = texts.iter()
        .map(|(name, spec)| COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }).collect();
    unsafe {
        dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_FILEMUSTEXIST | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT)?;
        dialog.SetFileTypes(&specs)?;
        dialog.SetTitle(&HSTRING::from(title))?;
    }
    selected_filesystem_path(&dialog, owner)
}

pub(crate) fn choose_picture(owner: HWND, title: &str) -> Result<Option<PathBuf>, FileDialogError> {
    choose_file(owner, title, &[("모든 그림 파일", "*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.tif;*.tiff;*.webp;*.svg;*.wmf;*.emf")])
}

/// Chooses where to save a file; Windows asks before one is written over. The first filter's
/// extension is the default.
pub(crate) fn choose_save(owner: HWND, title: &str, name: &str, filters: &[(&str, &str)]) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog: IFileSaveDialog = unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)? };
    let texts: Vec<(HSTRING, HSTRING)> = filters.iter().map(|(name, spec)| (HSTRING::from(*name), HSTRING::from(*spec))).collect();
    let specs: Vec<COMDLG_FILTERSPEC> = texts.iter()
        .map(|(name, spec)| COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }).collect();
    let first = filters.first().and_then(|(_, spec)| spec.split(';').next()).unwrap_or("").trim_start_matches("*.").to_owned();
    unsafe {
        dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_OVERWRITEPROMPT | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT)?;
        dialog.SetFileTypes(&specs)?;
        if !first.contains('*') {
            dialog.SetDefaultExtension(&HSTRING::from(first))?;
        }
        dialog.SetTitle(&HSTRING::from(title))?;
        dialog.SetFileName(&HSTRING::from(name))?;
    }
    selected_filesystem_path(&dialog, owner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_crop_scale_and_encode() {
        let picture = Pixels { width: 4, height: 2, bgra: (0..8).flat_map(|index| [index as u8 * 10, 0, 0, 255]).collect() };
        let part = picture.cropped(2, 0, 9, 1).unwrap();
        assert_eq!((part.width, part.height), (2, 1));
        assert_eq!(part.bgra, vec![20, 0, 0, 255, 30, 0, 0, 255]);
        let half = picture.scaled(2, 1).unwrap();
        assert_eq!(half.bgra, vec![25, 0, 0, 255, 45, 0, 0, 255]);
        assert!(half.png().unwrap().starts_with(b"\x89PNG"));
        assert_eq!(half.bmp().len(), 54 + 8);
        assert_eq!(base64(b"ab"), "YWI=");
    }
}
