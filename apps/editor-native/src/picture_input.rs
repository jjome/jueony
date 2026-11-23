use std::fs::OpenOptions;
use std::io::{Cursor, Read};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use jueony_editor_native::{DocumentError, PageLength, PageOrientation, SectionPageSetup};

const MAX_PNG_BYTES: u64 = 16 * 1024 * 1024;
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
    let (width, height) = (info.width, info.height);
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
