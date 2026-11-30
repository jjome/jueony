use std::fs::OpenOptions;
use std::io::{Cursor, Read};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use jueony_editor_native::{DocumentError, PageLength, PageOrientation, SectionPageSetup};

pub(crate) const MAX_PNG_BYTES: u64 = 16 * 1024 * 1024;
const MAX_SIDE: u32 = 4096;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
const UNITS_PER_DIP: u32 = 75;

pub(crate) fn read_png(path: &Path) -> Result<Vec<u8>, DocumentError> {
    let file = OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path).map_err(|_| DocumentError::InvalidImage)?;
    let metadata = file.metadata().map_err(|_| DocumentError::InvalidImage)?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(DocumentError::InvalidImage);
    }
    if metadata.len() > MAX_PNG_BYTES {
        return Err(DocumentError::ImageLimit);
    }
    let mut png = Vec::with_capacity(metadata.len() as usize);
    file.take(MAX_PNG_BYTES + 1).read_to_end(&mut png).map_err(|_| DocumentError::InvalidImage)?;
    if png.len() as u64 > MAX_PNG_BYTES {
        return Err(DocumentError::ImageLimit);
    }
    Ok(png)
}

pub(crate) fn inline_dimensions(png: &[u8], setup: SectionPageSetup) -> Result<(PageLength, PageLength), DocumentError> {
    let mut decoder = png::Decoder::new(Cursor::new(png));
    let info = decoder.read_header_info().map_err(|_| DocumentError::InvalidImage)?;
    pixel_dimensions(info.width, info.height, setup)
}

/// NR-23 4차: the inserted size of a PNG, JPEG, BMP or TIFF picture, measured with the
/// checks the inline picture insertion uses.
pub(crate) fn picture_dimensions(bytes: &[u8], setup: SectionPageSetup) -> Result<(PageLength, PageLength), DocumentError> {
    let (width, height) = jueony_editor_native::Jueony::inline_picture_pixels(bytes)?;
    pixel_dimensions(width, height, setup)
}

fn pixel_dimensions(width: u32, height: u32, setup: SectionPageSetup) -> Result<(PageLength, PageLength), DocumentError> {
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(DocumentError::ImageLimit);
    }
    if width == 0 || height == 0 {
        return Err(DocumentError::InvalidImage);
    }
    let (paper_width, paper_height) = match setup.orientation {
        PageOrientation::Portrait => (setup.paper_width.0, setup.paper_height.0),
        PageOrientation::Landscape => (setup.paper_height.0, setup.paper_width.0),
    };
    let margins = setup.margins;
    let free = |stock: u32, margin: &[PageLength]| {
        margin.iter().try_fold(stock, |space, length| space.checked_sub(length.0))
            .filter(|&space| space > 0).ok_or(DocumentError::InvalidPageGeometry)
    };
    let available_width = free(paper_width, &[margins.left, margins.right, margins.gutter])?;
    let available_height = free(paper_height, &[margins.top, margins.bottom, margins.header, margins.footer])?;
    let natural_width = width * UNITS_PER_DIP;
    let natural_height = height * UNITS_PER_DIP;
    let width_scale = f64::from(available_width) * 0.75 / f64::from(natural_width);
    let height_scale = f64::from(available_height) * 0.5 / f64::from(natural_height);
    let scale = width_scale.min(height_scale).min(1.0);
    let length = |value| PageLength((f64::from(value) * scale).floor().max(1.0) as u32);
    Ok((length(natural_width), length(natural_height)))
}

/// Accept only fixed-drive regular files; reject links before opening and
/// compare the opened handle to the selected path before reading any bytes.
pub(crate) fn read_local_background_png(path: &Path) -> Result<Vec<u8>, DocumentError> {
    use std::os::windows::io::AsRawHandle;
    use std::path::{Component, Prefix};
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::HANDLE;

    const MAX_BYTES: u64 = 1024 * 1024;
    const DRIVE_FIXED: u32 = 3;
    windows::core::link!("kernel32.dll" "system" fn GetDriveTypeW(root: PCWSTR) -> u32);
    windows::core::link!("kernel32.dll" "system" fn GetFinalPathNameByHandleW(file: HANDLE, buffer: PWSTR, len: u32, flags: u32) -> u32);
    let invalid = DocumentError::InvalidImage;
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else { return Err(invalid) };
    let Prefix::Disk(letter) = prefix.kind() else { return Err(invalid) };
    if parts.next() != Some(Component::RootDir) || !parts.all(|part| {
        matches!(part, Component::Normal(name) if name.to_str().is_some_and(|name| !name.contains(':')))
    }) {
        return Err(invalid);
    }
    let drive = [u16::from(letter), b':' as u16, b'\\' as u16, 0];
    if unsafe { GetDriveTypeW(PCWSTR(drive.as_ptr())) } != DRIVE_FIXED {
        return Err(invalid);
    }
    let ancestors: Vec<_> = path.ancestors().collect();
    for ancestor in ancestors.into_iter().rev() {
        let stat = std::fs::symlink_metadata(ancestor).map_err(|_| invalid)?;
        if stat.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(invalid);
        }
    }
    let file = OpenOptions::new().read(true).share_mode(1).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path).map_err(|_| invalid)?;
    let stat = file.metadata().map_err(|_| invalid)?;
    if !stat.is_file() || stat.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid);
    }
    let mut actual = vec![0u16; 32768];
    let size = unsafe {
        GetFinalPathNameByHandleW(HANDLE(file.as_raw_handle()), PWSTR(actual.as_mut_ptr()), actual.len() as u32, 0)
    } as usize;
    if size == 0 || size >= actual.len() {
        return Err(invalid);
    }
    let actual = String::from_utf16(&actual[..size]).map_err(|_| invalid)?;
    let exact = actual.strip_prefix(r"\\?\").zip(path.to_str())
        .is_some_and(|(actual, requested)| actual.eq_ignore_ascii_case(&requested.replace('/', r"\")));
    if !exact {
        return Err(invalid);
    }
    if stat.len() > MAX_BYTES {
        return Err(DocumentError::ImageLimit);
    }
    let mut bytes = Vec::with_capacity(stat.len() as usize);
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|_| invalid)?;
    if bytes.len() as u64 != stat.len() {
        return Err(invalid);
    }
    Ok(bytes)
}
