//! 그림 넣기·바꾸기·용량 줄이기, 연결 그림, 동영상 and 그리기마당 조각 as the editor's edits.

use crate::{BodyObjectAddress, Paragraph, TextPosition};

/// A file put into the document: its bytes and extension, its pixel size for a picture, and the
/// path the document keeps instead of the bytes when it is linked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureFile {
    pub bytes: Vec<u8>,
    pub extension: String,
    pub pixels: (u32, u32),
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PictureVideo {
    File(PictureFile),
    Web(String),
}

/// One picture of 그림 넣기 (or 동영상 넣기's poster). Lengths are HWP units (1/7200 inch).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureInsertion {
    pub file: PictureFile,
    pub size: (u32, u32),
    /// 글자처럼 취급.
    pub inline: bool,
    /// Its place on the paper when it was dragged there.
    pub paper_offset: Option<(u32, u32)>,
    pub caption: Option<String>,
    pub video: Option<PictureVideo>,
}

/// What a stored picture, named by its binary item, becomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PictureStorageChange {
    Embed { asset: u16, bytes: Vec<u8>, extension: String },
    Link { asset: u16, path: String, bytes: Vec<u8>, extension: String },
    Resample { asset: u16, bytes: Vec<u8>, extension: String, old_pixels: (u32, u32), pixels: (u32, u32), cropped: bool },
}

/// A closed outline of 그리기마당, its points from 0 to 1 in its box.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawingPiece {
    pub points: Vec<(f64, f64)>,
    pub fill: Option<[u8; 3]>,
    pub line: [u8; 3],
    pub line_width: i32,
    pub size: (u32, u32),
    pub paper_offset: (u32, u32),
}

/// One undoable edit of pictures and drawing pieces.
#[derive(Clone, Debug, PartialEq)]
pub enum PictureEdit {
    /// Several files go in one after another, as one edit.
    Insert { at: TextPosition, pictures: Vec<PictureInsertion> },
    Replace { owner: BodyObjectAddress, file: PictureFile },
    Storage(Vec<PictureStorageChange>),
    /// A piece registered by the person (an HWPX of that one object).
    Piece { at: TextPosition, bytes: Vec<u8>, paper_offset: Option<(u32, u32)> },
    Drawing { at: TextPosition, piece: DrawingPiece },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PictureVideoInfo {
    File { asset: u16, extension: String, link: Option<String> },
    Web(String),
}

/// A picture anywhere in the document, for 그림 정보, 저장하기 and 용량 줄이기.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentPicture {
    pub asset: u16,
    pub extension: String,
    pub bytes: usize,
    pub link: Option<String>,
    pub anchor: Paragraph,
    /// Its body control, when it is a direct body object.
    pub owner: Option<BodyObjectAddress>,
    pub size: (u32, u32),
    /// 자르기: the part shown and the whole it is measured in ((0, 0): the pixels × 75).
    pub crop: Option<([i32; 4], (u32, u32))>,
    pub video: Option<PictureVideoInfo>,
}

/// What can be read of the document's pictures and objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureQuery {
    /// A binary item's bytes.
    Asset(u16),
    /// One body object alone, as an HWPX document.
    Piece(BodyObjectAddress),
    /// One body object drawn as an SVG.
    Svg(BodyObjectAddress),
}

pub use rhwp_wrap_outlines::{OutlineSegment, OutlineStep, svg_outlines, svg_to_png};

#[path = "adapters/svg_outlines.rs"]
mod rhwp_wrap_outlines;
