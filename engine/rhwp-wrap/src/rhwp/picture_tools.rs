//! 그림 넣기·바꾸기·용량 줄이기, 연결 그림, 동영상, 그리기마당 조각 and 개체를 그림으로.
//!
//! One edit puts in a picture of any supported format: embedded, or linked (the document keeps
//! only the file's path, as `BinDataType::Link`, HWPX `isEmbeded="0"`). A linked picture's bytes
//! are held beside the document only to draw it; a save never writes them. A video is a picture
//! (its poster) that names the video's own file or web tag.

use std::path::Path;

use ::rhwp::model::bin_data::{BinData, BinDataBytes, BinDataCompression, BinDataContent, BinDataStatus, BinDataType};
use ::rhwp::model::control::Control;
use ::rhwp::model::document::Document as EngineModel;
use ::rhwp::model::image::{CropInfo, Picture, PictureVideo};
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::{CommonObjAttr, HorzAlign, HorzRelTo, ObjectNumberingType, ShapeObject, TextWrap, VertAlign, VertRelTo};
use ::rhwp::DocumentCore;

use super::{body_paragraph, control_codes, EngineDocument};
use crate::{BodyObjectAddress, BodyParagraph, DocumentFormat, EditDocumentError, PageLength, PictureImageFormat, TextPosition};

/// The largest file put in or read for a link: pictures and videos alike.
const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;
/// HWPUNIT in one pixel at 96 dots an inch.
const UNITS_PER_PIXEL: u32 = 75;

/// A one-pixel PNG the engine places first; the real picture then takes its slot.
pub(super) const PLACEHOLDER_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1,
    0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
    120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0,
    0, 73, 69, 78, 68, 174, 66, 96, 130,
];

/// A file that goes into the document: its bytes and extension, its pixel size for a picture,
/// and for a linked one the path the document keeps instead of the bytes.
#[derive(Debug, Clone)]
pub struct PictureSource {
    pub bytes: Vec<u8>,
    pub extension: String,
    pub pixels: (u32, u32),
    pub link: Option<String>,
}

/// The video a poster picture plays.
#[derive(Debug, Clone)]
pub enum NewVideo {
    File(PictureSource),
    /// 웹 동영상: the tag the site gives.
    Web(String),
}

/// A picture to put in: its size, whether it sits in the line as a character, else its place on
/// the paper (none: beside the paragraph's text, as Hangul places one), its caption and its video.
#[derive(Debug, Clone)]
pub struct NewPicture {
    pub source: PictureSource,
    pub size: (PageLength, PageLength),
    pub inline: bool,
    pub paper_offset: Option<(PageLength, PageLength)>,
    pub caption: Option<String>,
    pub video: Option<NewVideo>,
}

/// What a document's stored pictures become, each named by its binary item.
#[derive(Debug, Clone)]
pub enum PictureAssetChange {
    /// A linked picture's file goes into the document.
    Embed { asset: u16, bytes: Vec<u8>, extension: String },
    /// The picture becomes, or stays, a link to the file at `path`; `bytes` draw it.
    Link { asset: u16, path: String, bytes: Vec<u8>, extension: String },
    /// 용량 줄이기: fewer pixels; with `cropped` the bytes hold only the part 자르기 left.
    Resample { asset: u16, bytes: Vec<u8>, extension: String, old_pixels: (u32, u32), pixels: (u32, u32), cropped: bool },
}

/// The video behind a poster picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentVideo {
    File { asset: u16, extension: String, link: Option<String> },
    Web(String),
}

/// A picture anywhere in the document, in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentPicture {
    /// Its binary item, 1 for the first.
    pub asset: u16,
    pub extension: String,
    pub bytes: usize,
    /// The file a linked picture names.
    pub link: Option<String>,
    /// The body paragraph it is in or under.
    pub anchor: BodyParagraph,
    /// Its body control, when it is a direct body object.
    pub owner: Option<BodyObjectAddress>,
    pub size: (PageLength, PageLength),
    /// 자르기: the part shown (left, top, right, bottom) and the whole it is measured in; the
    /// whole is (0, 0) when the document does not say and the pixels decide.
    pub crop: Option<([i32; 4], (u32, u32))>,
    pub video: Option<DocumentVideo>,
}

/// A closed outline of the drawing gallery: points from 0 to 1 in its box, its face and line.
#[derive(Debug, Clone)]
pub struct VectorPiece {
    pub points: Vec<(f64, f64)>,
    pub fill: Option<[u8; 3]>,
    pub line: [u8; 3],
    /// HWPUNIT.
    pub line_width: i32,
    pub size: (PageLength, PageLength),
    pub paper_offset: (PageLength, PageLength),
}

/// What a linked picture shows while its file is not found: an empty frame with a cross.
pub(super) fn missing_picture_png() -> Vec<u8> {
    const WIDTH: usize = 96;
    const HEIGHT: usize = 72;
    let mut rgb = vec![0xF4_u8; WIDTH * HEIGHT * 3];
    let mut dot = |x: usize, y: usize, shade: u8| rgb[(y * WIDTH + x) * 3..][..3].fill(shade);
    for x in 0..WIDTH {
        for y in [0, HEIGHT - 1] {
            dot(x, y, 0x90);
        }
        dot(x, x * (HEIGHT - 1) / (WIDTH - 1), 0xB8);
        dot(WIDTH - 1 - x, x * (HEIGHT - 1) / (WIDTH - 1), 0xB8);
    }
    for y in 0..HEIGHT {
        dot(0, y, 0x90);
        dot(WIDTH - 1, y, 0x90);
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, WIDTH as u32, HEIGHT as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    if let Ok(mut writer) = encoder.write_header() {
        let _ = writer.write_image_data(&rgb);
    }
    bytes
}

fn extension_of(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or("");
    name.rsplit_once('.').map_or(String::new(), |(_, extension)| extension.to_ascii_lowercase())
}

/// The document path `address` names, written as a path: an HWPX may hold a file URL.
fn link_path(address: &str) -> String {
    let path = address.strip_prefix("file:///").or_else(|| address.strip_prefix("file://")).unwrap_or(address);
    path.replace('/', "\\")
}

/// Whether `path` is a plain place on one of this computer's drives. A network place is opened
/// only when the person asks (새로 고침), never by opening a document.
fn is_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\'
}

fn read_file(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let info = std::fs::metadata(path).ok().filter(|info| info.is_file() && info.len() <= MAX_FILE_BYTES as u64)?;
    let mut bytes = Vec::with_capacity(info.len() as usize);
    std::fs::File::open(path).ok()?.take(MAX_FILE_BYTES as u64 + 1).read_to_end(&mut bytes).ok()?;
    (!bytes.is_empty() && bytes.len() <= MAX_FILE_BYTES).then_some(bytes)
}

/// 문서 보안 수준 for linked pictures: whether opening a document reads every file its pictures
/// name, and the files the person allowed or chose themself, which are read either way.
static LINK_RULE: std::sync::Mutex<(bool, std::collections::BTreeSet<String>)> =
    std::sync::Mutex::new((true, std::collections::BTreeSet::new()));

fn link_rule() -> std::sync::MutexGuard<'static, (bool, std::collections::BTreeSet<String>)> {
    LINK_RULE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether opening a document reads its linked pictures by itself. With `forget` the files
/// allowed so far are asked about again.
pub fn read_linked_pictures_on_open(free: bool, forget: bool) {
    let mut rule = link_rule();
    rule.0 = free;
    if forget {
        rule.1.clear();
    }
}

/// The person put in, or asked to read, these files.
fn allow_links(paths: impl IntoIterator<Item = String>) {
    link_rule().1.extend(paths);
}

fn link_allowed(path: &str) -> bool {
    let rule = link_rule();
    rule.0 || rule.1.contains(path)
}

/// The bytes that draw a linked picture: a WebP as the PNG every view can draw.
fn shown_bytes(bytes: Vec<u8>, extension: &str) -> (Vec<u8>, String) {
    if matches!(PictureImageFormat::measure(&bytes), Ok((PictureImageFormat::WebP, _, _))) {
        if let Some(png) = super::pictures::preview_png("webp", &bytes) {
            return (png, "png".to_owned());
        }
    }
    (bytes, extension.to_ascii_lowercase())
}

/// The linked items a picture or a video draws from: (position from 0, path).
fn picture_links(document: &EngineModel) -> Vec<(usize, String)> {
    document.doc_info.bin_data_list.iter().enumerate().filter(|(_, item)| item.data_type == BinDataType::Link).filter_map(|(index, item)| {
        let path = item.abs_path.as_deref().filter(|path| !path.is_empty()).or(item.rel_path.as_deref().filter(|path| !path.is_empty()))?;
        Some((index, link_path(path)))
    }).collect()
}

/// Reads the files of linked pictures that are not read yet (all of them with `again`) into
/// their slots: at their path, else by name in `folder`. Returns how many were read and the
/// paths not found.
fn read_links(document: &mut EngineModel, folder: Option<&Path>, again: bool, network: bool) -> (usize, Vec<String>) {
    let (mut read, mut missing) = (0, Vec::new());
    for (index, path) in picture_links(document) {
        // A slot stands at the item's own position, or the link cannot be drawn.
        let Some(slot) = document.bin_data_content.get_mut(index).filter(|slot| slot.is_link_slot()) else { continue };
        let extension = extension_of(&path);
        // A video is played from its file, never held.
        if PictureImageFormat::extension_is_known(&extension).is_none() || (!again && !slot.data.is_empty()) {
            continue;
        }
        // What nobody asked for follows 문서 보안 수준.
        if !again && !link_allowed(&path) {
            missing.push(path);
            continue;
        }
        let name = path.rsplit('\\').next().unwrap_or("");
        let own = (network || is_drive_path(&path)).then(|| read_file(Path::new(&path))).flatten();
        let beside = || folder.filter(|_| !name.is_empty() && !name.contains(':')).and_then(|folder| read_file(&folder.join(name)));
        match own.or_else(beside) {
            Some(bytes) => {
                let (bytes, extension) = shown_bytes(bytes, &extension);
                slot.data = BinDataBytes::from_shared(bytes);
                slot.extension = extension;
                read += 1;
            }
            None => missing.push(path),
        }
    }
    (read, missing)
}

/// After opening: linked pictures on this computer's own drives are read, so the page shows them.
pub(super) fn read_links_on_open(core: &mut DocumentCore) {
    if !picture_links(core.document()).is_empty() {
        read_links(core.document_mut(), None, false, false);
    }
}

/// Adds a binary item and returns its number from 1. It goes where the list and the contents
/// still agree: before the chart parts an HWPX keeps after its pictures.
pub(super) fn add_asset(document: &mut EngineModel, source: &PictureSource) -> Result<u16, EditDocumentError> {
    let number = |item: &BinDataContent| if item.extension == "ooxml_chart" { 0 } else { item.id };
    let storage_id = document.bin_data_content.iter().map(number)
        .chain(document.doc_info.bin_data_list.iter().map(|item| item.storage_id)).max().unwrap_or(0)
        .checked_add(1).filter(|id| *id < 60_000).ok_or(EditDocumentError::UnsupportedContent)?;
    let extension = source.extension.to_ascii_lowercase();
    let linked = source.link.is_some();
    allow_links(source.link.iter().map(|path| link_path(path)));
    let (bytes, shown) = if linked { shown_bytes(source.bytes.clone(), &extension) } else { (source.bytes.clone(), extension.clone()) };
    let index = document.doc_info.bin_data_list.len().min(document.bin_data_content.len());
    let index = if document.bin_data_content.get(index).is_some_and(|item| item.extension != "ooxml_chart") {
        document.bin_data_content.len()
    } else {
        index
    };
    document.bin_data_content.insert(index, BinDataContent {
        id: if linked { 0 } else { storage_id },
        data: BinDataBytes::from_shared(bytes),
        extension: shown,
    });
    document.doc_info.bin_data_list.push(BinData {
        raw_data: None,
        // Bits 0-3 the kind (0 link, 1 embedded), bits 8-9 the state (1 found).
        attr: if linked { 0x0100 } else { 0x0101 },
        data_type: if linked { BinDataType::Link } else { BinDataType::Embedding },
        compression: BinDataCompression::Default,
        status: BinDataStatus::Success,
        abs_path: source.link.clone(),
        rel_path: None,
        storage_id,
        extension: Some(extension),
    });
    document.doc_info.raw_stream = None;
    document.doc_info.raw_stream_dirty = true;
    u16::try_from(index + 1).map_err(|_| EditDocumentError::UnsupportedContent)
}

/// `picture` shows all of a new image of `pixels`; its frame stays.
pub(super) fn show_whole(picture: &mut Picture, pixels: (u32, u32)) {
    let whole = (pixels.0.max(1).saturating_mul(UNITS_PER_PIXEL), pixels.1.max(1).saturating_mul(UNITS_PER_PIXEL));
    picture.crop = CropInfo { left: 0, top: 0, right: whole.0 as i32, bottom: whole.1 as i32 };
    set_image_dimensions(picture, whole);
}

/// The size the crop is measured in, also where an HWP record keeps it.
fn set_image_dimensions(picture: &mut Picture, whole: (u32, u32)) {
    picture.img_dim = whole;
    if picture.raw_picture_extra.len() >= 17 {
        picture.raw_picture_extra[9..13].copy_from_slice(&whole.0.to_le_bytes());
        picture.raw_picture_extra[13..17].copy_from_slice(&whole.1.to_le_bytes());
    }
}

fn visit_shape<'a>(shape: &'a ShapeObject, visit: &mut dyn FnMut(&'a Picture)) {
    match shape {
        ShapeObject::Picture(picture) => visit(picture),
        ShapeObject::Group(group) => group.children.iter().for_each(|child| visit_shape(child, visit)),
        _ => {}
    }
    if let Some(text_box) = shape.drawing().and_then(|drawing| drawing.text_box.as_ref()) {
        visit_paragraphs(&text_box.paragraphs, visit);
    }
}

fn visit_control<'a>(control: &'a Control, visit: &mut dyn FnMut(&'a Picture)) {
    match control {
        Control::Picture(picture) => visit(picture),
        Control::Shape(shape) => visit_shape(shape, visit),
        Control::Table(table) => table.cells.iter().for_each(|cell| visit_paragraphs(&cell.paragraphs, visit)),
        Control::Header(header) => visit_paragraphs(&header.paragraphs, visit),
        Control::Footer(footer) => visit_paragraphs(&footer.paragraphs, visit),
        Control::Footnote(note) => visit_paragraphs(&note.paragraphs, visit),
        Control::Endnote(note) => visit_paragraphs(&note.paragraphs, visit),
        _ => {}
    }
}

fn visit_paragraphs<'a>(paragraphs: &'a [Paragraph], visit: &mut dyn FnMut(&'a Picture)) {
    paragraphs.iter().flat_map(|paragraph| &paragraph.controls).for_each(|control| visit_control(control, visit));
}

fn change_shape(shape: &mut ShapeObject, change: &mut dyn FnMut(&mut Picture)) {
    match shape {
        ShapeObject::Picture(picture) => change(picture),
        ShapeObject::Group(group) => group.children.iter_mut().for_each(|child| change_shape(child, change)),
        _ => {}
    }
    if let Some(text_box) = shape.drawing_mut().and_then(|drawing| drawing.text_box.as_mut()) {
        change_paragraphs(&mut text_box.paragraphs, change);
    }
}

fn change_paragraphs(paragraphs: &mut [Paragraph], change: &mut dyn FnMut(&mut Picture)) {
    for control in paragraphs.iter_mut().flat_map(|paragraph| &mut paragraph.controls) {
        match control {
            Control::Picture(picture) => change(picture),
            Control::Shape(shape) => change_shape(shape, change),
            Control::Table(table) => table.cells.iter_mut().for_each(|cell| change_paragraphs(&mut cell.paragraphs, change)),
            Control::Header(header) => change_paragraphs(&mut header.paragraphs, change),
            Control::Footer(footer) => change_paragraphs(&mut footer.paragraphs, change),
            Control::Footnote(note) => change_paragraphs(&mut note.paragraphs, change),
            Control::Endnote(note) => change_paragraphs(&mut note.paragraphs, change),
            _ => {}
        }
    }
}

fn asset_content(document: &EngineModel, asset: u16) -> Option<&BinDataContent> {
    document.bin_data_content.get(usize::from(asset.checked_sub(1)?))
}

fn asset_link(document: &EngineModel, asset: u16) -> Option<String> {
    let item = document.doc_info.bin_data_list.get(usize::from(asset.checked_sub(1)?))?;
    (item.data_type == BinDataType::Link).then(|| link_path(item.abs_path.as_deref().or(item.rel_path.as_deref()).unwrap_or("")))
}

/// The control's common attributes, for the kinds 그림으로 저장 and 그리기마당에 등록 take.
fn object_common(control: &Control) -> Option<&CommonObjAttr> {
    match control {
        Control::Picture(picture) => Some(&picture.common),
        Control::Shape(shape) => Some(shape.common()),
        Control::Equation(equation) => Some(&equation.common),
        _ => None,
    }
}

pub(super) fn object_common_mut(control: &mut Control) -> Option<&mut CommonObjAttr> {
    match control {
        Control::Picture(picture) => Some(&mut picture.common),
        Control::Shape(shape) => Some(shape.common_mut()),
        Control::Equation(equation) => Some(&mut equation.common),
        Control::Form(form) => Some(&mut form.common),
        _ => None,
    }
}

/// The last object of a document's paragraphs that a piece can be.
pub(super) fn only_object(document: &EngineModel) -> Option<(usize, usize)> {
    document.sections.first()?.paragraphs.iter().enumerate().find_map(|(index, paragraph)| {
        paragraph.controls.iter().rposition(|control| object_common(control).is_some()).map(|control| (index, control))
    })
}

fn color_ref([red, green, blue]: [u8; 3]) -> u32 {
    u32::from(red) | u32::from(green) << 8 | u32::from(blue) << 16
}

impl EngineDocument {
    /// 그림 넣기 and 동영상 넣기: puts `new` in at `at` and returns its control.
    pub(crate) fn insert_picture_object(&mut self, at: TextPosition, new: &NewPicture) -> Result<BodyObjectAddress, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound, UnsupportedContent};
        let BodyParagraph { section, paragraph } = at.paragraph;
        let host = body_paragraph(&self.core, at.paragraph).ok_or(ParagraphNotFound)?;
        let start = host.text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        let (width, height) = (new.size.0.0, new.size.1.0);
        if width == 0 || height == 0 || i32::try_from(width).is_err() || i32::try_from(height).is_err()
            || new.source.bytes.len() > MAX_FILE_BYTES || (new.source.bytes.is_empty() && new.source.link.is_none())
        {
            return Err(InvalidRange);
        }
        let fields = control_codes::field_ids(&self.core, at.paragraph);
        let place = match (new.inline, new.paper_offset) {
            (true, _) => r#"{"treatAsChar":true}"#.to_owned(),
            (false, Some((x, y))) => format!(
                r#"{{"treatAsChar":false,"textWrap":"Square","vertRelTo":"Paper","horzRelTo":"Paper","vertAlign":"Top","horzAlign":"Left","vertOffset":{},"horzOffset":{}}}"#,
                y.0, x.0,
            ),
            // As Hangul places one put in without dragging: 어울림 at the paragraph's corner.
            (false, None) => r#"{"treatAsChar":false,"textWrap":"Square","vertRelTo":"Para","horzRelTo":"Column","vertAlign":"Top","horzAlign":"Left","vertOffset":0,"horzOffset":0}"#.to_owned(),
        };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<BodyObjectAddress, EditDocumentError> {
            let core = &mut self.core;
            let reply = core.insert_picture_native(section, paragraph, start, &[], PLACEHOLDER_PNG, width, height, 1, 1, "png", "", None, None)
                .map_err(|_| EditFailed)?;
            let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
            let control = reply["controlIdx"].as_u64().and_then(|value| usize::try_from(value).ok()).ok_or(EditFailed)?;
            core.set_picture_properties_native(section, paragraph, control, &place).map_err(|_| EditFailed)?;
            control_codes::repoint_field_ranges(core, at.paragraph, &fields)?;
            let mut staged = core.document().clone();
            // The placeholder's own binary item goes; the picture's takes its place.
            staged.bin_data_content.pop().ok_or(EditFailed)?;
            staged.doc_info.bin_data_list.pop().ok_or(EditFailed)?;
            let asset = add_asset(&mut staged, &new.source)?;
            let video = match &new.video {
                None => None,
                Some(NewVideo::Web(tag)) => Some(PictureVideo::Web(tag.clone())),
                Some(NewVideo::File(file)) => Some(PictureVideo::Local(add_asset(&mut staged, file)?)),
            };
            let picture = match staged.sections.get_mut(section).and_then(|body| body.paragraphs.get_mut(paragraph))
                .and_then(|host| host.controls.get_mut(control))
            {
                Some(Control::Picture(picture)) => picture,
                _ => return Err(EditFailed),
            };
            picture.image_attr.bin_data_id = asset;
            picture.image_attr.external_path = new.source.link.clone();
            show_whole(picture, new.source.pixels);
            picture.video = video;
            // Numbered as a picture, so 캡션 넣기 reads 그림 n.
            picture.common.numbering_type = ObjectNumberingType::Picture;
            picture.common.attr = (picture.common.attr & !(0x7 << 26)) | (1 << 26);
            staged.sections[section].raw_stream = None;
            core.set_document(staged);
            let address = BodyObjectAddress { anchor: at.paragraph, control };
            if let Some(caption) = new.caption.as_deref().map(str::trim).filter(|caption| !caption.is_empty()) {
                let caption: String = caption.chars().filter(|ch| !ch.is_control()).take(160).collect();
                self.create_object_caption(address, caption.trim()).map_err(|_| UnsupportedContent)?;
            }
            Ok(address)
        })();
        self.finish_staged(&checkpoint, result)
    }

    /// Keeps the change, or on an error puts the document back.
    fn finish_staged<Outcome>(
        &mut self, checkpoint: &super::EngineCheckpoint, result: Result<Outcome, EditDocumentError>,
    ) -> Result<Outcome, EditDocumentError> {
        if result.is_err() && self.restore_checkpoint(checkpoint).is_err() {
            return Err(EditDocumentError::RecoveryFailed);
        }
        self.discard_checkpoint(checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        result
    }

    /// 그림 바꾸기: the body picture at `picture` shows `source`; its frame, place and properties stay.
    pub(crate) fn replace_picture(&mut self, picture: BodyObjectAddress, source: &PictureSource) -> Result<(), EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        let BodyParagraph { section, paragraph } = picture.anchor;
        if source.bytes.is_empty() || source.bytes.len() > MAX_FILE_BYTES {
            return Err(InvalidRange);
        }
        let mut staged = self.core.document().clone();
        let current = match super::inner_address::object_control(&self.core, picture) {
            Some(Control::Picture(current)) if !current.common.locked => current.image_attr.bin_data_id,
            Some(Control::Picture(_)) => return Err(UnsupportedContent),
            _ => return Err(InvalidRange),
        };
        let mut users = 0;
        for body in &staged.sections {
            visit_paragraphs(&body.paragraphs, &mut |other| users += usize::from(other.image_attr.bin_data_id == current));
        }
        // A binary item of this picture alone is used again, so the old picture does not stay in the file.
        let asset = if users == 1 && asset_is_only_a_picture(&staged, current) {
            set_asset(&mut staged, current, source.link.clone(), &source.bytes, &source.extension)?;
            current
        } else {
            add_asset(&mut staged, source)?
        };
        let Some(Control::Picture(target)) = staged.sections.get_mut(section).and_then(|body| body.paragraphs.get_mut(paragraph))
            .and_then(|host| super::object_caption::held_control(host, &picture.path()))
        else {
            return Err(InvalidRange);
        };
        target.image_attr.bin_data_id = asset;
        target.image_attr.external_path = source.link.clone();
        show_whole(target, source.pixels);
        staged.sections[section].raw_stream = None;
        self.atomic_edit(|core| {
            core.set_document(staged);
            Ok(())
        })
    }

    /// 연결 그림 → 삽입, 삽입 → 연결, 경로 바꾸기 and 용량 줄이기 on any of the document's pictures,
    /// as one edit.
    pub(crate) fn change_picture_assets(&mut self, changes: &[PictureAssetChange]) -> Result<(), EditDocumentError> {
        let mut staged = self.core.document().clone();
        for change in changes {
            let (asset, link) = match change {
                PictureAssetChange::Embed { asset, bytes, extension } => {
                    set_asset(&mut staged, *asset, None, bytes, extension)?;
                    (*asset, None)
                }
                PictureAssetChange::Link { asset, path, bytes, extension } => {
                    allow_links([link_path(path)]);
                    set_asset(&mut staged, *asset, Some(path.clone()), bytes, extension)?;
                    (*asset, Some(path.clone()))
                }
                PictureAssetChange::Resample { asset, bytes, extension, .. } => {
                    set_asset(&mut staged, *asset, None, bytes, extension)?;
                    (*asset, None)
                }
            };
            for body in &mut staged.sections {
                let mut touched = false;
                change_paragraphs(&mut body.paragraphs, &mut |picture| {
                    if picture.image_attr.bin_data_id != asset {
                        return;
                    }
                    touched = true;
                    picture.image_attr.external_path = link.clone();
                    if let PictureAssetChange::Resample { old_pixels, pixels, cropped, .. } = change {
                        if *cropped {
                            show_whole(picture, *pixels);
                        } else if picture.img_dim == (0, 0) {
                            // The crop keeps its measure, which the old pixels gave.
                            set_image_dimensions(picture, (old_pixels.0.saturating_mul(UNITS_PER_PIXEL), old_pixels.1.saturating_mul(UNITS_PER_PIXEL)));
                        }
                    }
                });
                if touched {
                    body.raw_stream = None;
                }
            }
        }
        self.atomic_edit(|core| {
            core.set_document(staged);
            Ok(())
        })
    }

    /// Every picture in the document, in order: body, cells, text boxes, groups, headers and notes.
    pub(crate) fn document_pictures(&self) -> Vec<DocumentPicture> {
        let document = self.core.document();
        let mut found = Vec::new();
        for (section, body) in document.sections.iter().enumerate() {
            for (paragraph, host) in body.paragraphs.iter().enumerate() {
                let anchor = BodyParagraph { section, paragraph };
                let mut inner = Vec::new();
                super::inner_address::inner_pictures(
                    host, &mut crate::ObjectPath { section, paragraph, steps: Vec::new(), control: 0 }, &mut inner,
                );
                for (control, node) in host.controls.iter().enumerate() {
                    let direct = matches!(node, Control::Picture(_));
                    visit_control(node, &mut |picture: &Picture| {
                        let asset = picture.image_attr.bin_data_id;
                        let content = asset_content(document, asset);
                        let crop = &picture.crop;
                        let video = picture.video.as_ref().map(|video| match video {
                            PictureVideo::Web(tag) => DocumentVideo::Web(tag.clone()),
                            PictureVideo::Local(file) => {
                                let link = asset_link(document, *file);
                                let extension = link.as_deref().map(extension_of)
                                    .or_else(|| asset_content(document, *file).map(|item| item.extension.clone())).unwrap_or_default();
                                DocumentVideo::File { asset: *file, extension, link }
                            }
                        });
                        found.push(DocumentPicture {
                            asset,
                            extension: content.map(|item| item.extension.clone()).unwrap_or_default(),
                            bytes: content.map_or(0, |item| item.data.load_limited(MAX_FILE_BYTES).map_or(0, |bytes| bytes.len())),
                            link: picture.image_attr.external_path.as_deref().map(link_path).or_else(|| asset_link(document, asset)),
                            anchor,
                            owner: direct.then_some(BodyObjectAddress { anchor, control })
                                .or_else(|| inner.iter().find(|(known, _)| std::ptr::eq(*known, picture)).map(|(_, owner)| *owner)),
                            size: (PageLength(picture.common.width), PageLength(picture.common.height)),
                            crop: (crop.right > crop.left && crop.bottom > crop.top)
                                .then_some(([crop.left, crop.top, crop.right, crop.bottom], picture.img_dim)),
                            video,
                        });
                    });
                }
            }
        }
        found
    }

    /// The bytes of binary item `asset` (a picture or a video's file).
    pub(crate) fn picture_asset_bytes(&self, asset: u16) -> Option<Vec<u8>> {
        asset_content(self.core.document(), asset)?.data.load_limited(256 * 1024 * 1024).filter(|bytes| !bytes.is_empty())
    }

    /// 연결 그림 새로 고침: reads linked pictures' files, by their paths or in the document's own
    /// folder. It is no edit: the document keeps the same links. Returns the pictures read and the
    /// paths not found.
    pub(crate) fn refresh_linked_pictures(&mut self, folder: Option<&Path>, again: bool) -> (usize, Vec<String>) {
        if picture_links(self.core.document()).is_empty() {
            return (0, Vec::new());
        }
        if again {
            allow_links(picture_links(self.core.document()).into_iter().map(|(_, path)| path));
        }
        let mut staged = self.core.document().clone();
        let (read, missing) = read_links(&mut staged, folder, again, again);
        if read > 0 {
            self.core.set_document(staged);
        }
        (read, missing)
    }

    /// 그리기마당에 등록: the body object at `object` alone in a new document, as HWPX, with only
    /// the pictures and shapes it uses.
    pub(crate) fn object_piece(&self, object: BodyObjectAddress) -> Result<Vec<u8>, EditDocumentError> {
        self.piece_document(object)?.encode(DocumentFormat::Hwpx).map_err(|_| EditDocumentError::EditFailed)
    }

    fn piece_document(&self, object: BodyObjectAddress) -> Result<EngineDocument, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        let source = self.core.document();
        let control = super::inner_address::object_control(&self.core, object)
            .filter(|control| object_common(control).is_some()).ok_or(InvalidRange)?.clone();
        // A blank page with a placeholder where the object goes, then the object with the whole
        // document's tables; pasting that into another blank page keeps only what it uses.
        let blank = || EngineDocument::create(crate::NewDocument::default()).map_err(|_| EditFailed);
        let mut carrier = blank()?;
        carrier.core.insert_picture_native(0, 0, 0, &[], PLACEHOLDER_PNG, 7200, 7200, 1, 1, "png", "", None, None).map_err(|_| EditFailed)?;
        let mut staged = carrier.core.document().clone();
        let (paragraph, slot) = only_object(&staged).ok_or(EditFailed)?;
        staged.doc_info = source.doc_info.clone();
        staged.bin_data_content = source.bin_data_content.clone();
        staged.sections[0].paragraphs[paragraph].controls[slot] = control;
        let mut piece = blank()?;
        piece.core.paste_foreign_document_native(0, 0, 0, staged).map_err(|_| EditFailed)?;
        only_object(piece.core.document()).ok_or(EditFailed)?;
        Ok(piece)
    }

    /// 그리기마당 넣기: a registered piece goes in at `at`, at `paper_offset` when one is given.
    pub(crate) fn insert_piece(
        &mut self, at: TextPosition, bytes: &[u8], paper_offset: Option<(PageLength, PageLength)>,
    ) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound};
        let BodyParagraph { section, paragraph } = at.paragraph;
        let host = body_paragraph(&self.core, at.paragraph).ok_or(ParagraphNotFound)?;
        let start = host.text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        let fresh_id = self.core.document().sections.iter().flat_map(|body| &body.paragraphs).flat_map(|host| &host.controls)
            .filter_map(object_common).map(|common| common.instance_id).max().unwrap_or(0).checked_add(1).unwrap_or(1);
        let piece = EngineDocument::open(bytes).map_err(|_| InvalidRange)?;
        let (piece_paragraph, control) = only_object(piece.core.document()).ok_or(InvalidRange)?;
        let mut foreign = piece.core.document().clone();
        // Only the object itself: never the piece page's other paragraphs.
        foreign.sections.truncate(1);
        let body = &mut foreign.sections[0].paragraphs;
        body.truncate(piece_paragraph + 1);
        body.drain(..piece_paragraph);
        if let Some(common) = object_common_mut(&mut body[0].controls[control]) {
            if let Some((x, y)) = paper_offset {
                place_on_paper(common, (x.0, y.0), TextWrap::InFrontOfText);
            }
            // A copy is an object of its own.
            common.instance_id = fresh_id;
        }
        self.atomic_edit(|core| {
            core.paste_foreign_document_native(section, paragraph, start, foreign).map_err(|_| EditFailed)?;
            let document = core.document_mut();
            document.doc_info.raw_stream = None;
            document.doc_info.raw_stream_dirty = true;
            Ok(())
        })
    }

    /// 그리기마당's own pieces: a closed outline drawn at its size and place.
    pub(crate) fn insert_vector_piece(&mut self, at: TextPosition, piece: &VectorPiece) -> Result<(), EditDocumentError> {
        use ::rhwp::model::style::{Fill, FillType, SolidFill};
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound};
        let target = at.paragraph;
        let host = body_paragraph(&self.core, target).ok_or(ParagraphNotFound)?;
        let start = host.text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        let (width, height) = (piece.size.0.0, piece.size.1.0);
        if width < 283 || height < 283 || piece.points.len() < 3 || piece.points.len() > 2000
            || piece.points.iter().any(|(x, y)| !(0.0..=1.0).contains(x) || !(0.0..=1.0).contains(y))
        {
            return Err(InvalidRange);
        }
        let mut points: Vec<::rhwp::model::Point> = piece.points.iter().map(|(x, y)| ::rhwp::model::Point {
            x: (x * f64::from(width)).round() as i32, y: (y * f64::from(height)).round() as i32,
        }).collect();
        // A closed polygon ends where it began.
        if let Some(first) = points.first().copied().filter(|first| points.last().is_some_and(|last| (last.x, last.y) != (first.x, first.y))) {
            points.push(first);
        }
        let fields = control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            let before = shape_ids(core, target);
            core.create_shape_control_native(
                target.section, target.paragraph, start, width, height, piece.paper_offset.0.0, piece.paper_offset.1.0,
                false, "InFrontOfText", "polygon", false, false, &points,
            ).map_err(|_| EditFailed)?;
            control_codes::repoint_field_ranges(core, target, &fields)?;
            let mut staged = core.document().clone();
            let body = staged.sections.get_mut(target.section).ok_or(EditFailed)?;
            let host = body.paragraphs.get_mut(target.paragraph).ok_or(EditFailed)?;
            let drawing = host.controls.iter_mut().find_map(|control| match control {
                Control::Shape(shape) if !before.contains(&shape.common().instance_id) => shape.drawing_mut(),
                _ => None,
            }).ok_or(EditFailed)?;
            drawing.border_line.color = color_ref(piece.line);
            drawing.border_line.width = piece.line_width.max(0);
            drawing.fill = match piece.fill {
                Some(color) => Fill {
                    fill_type: FillType::Solid,
                    solid: Some(SolidFill { background_color: color_ref(color), pattern_color: 0, pattern_type: -1 }),
                    gradient: None,
                    image: None,
                    alpha: 0,
                },
                None => Fill::default(),
            };
            body.raw_stream = None;
            core.set_document(staged);
            Ok(())
        })
    }

    /// 개체를 그림으로 저장: the body object at `object` drawn alone, as an SVG of its own size.
    pub(crate) fn object_svg(&self, object: BodyObjectAddress) -> Result<String, EditDocumentError> {
        let mut piece = self.piece_document(object)?;
        let staged = piece.core.document().clone();
        let slot = only_object(&staged).ok_or(EditDocumentError::EditFailed)?;
        lone_object_svg(&mut piece.core, staged, slot)
    }
}

/// Draws control `control` of paragraph `paragraph` in the first section of `staged` alone, as an
/// SVG of its own size. `core` is only where it is laid out.
pub(super) fn lone_object_svg(core: &mut DocumentCore, mut staged: EngineModel, (paragraph, control): (usize, usize)) -> Result<String, EditDocumentError> {
    use EditDocumentError::{EditFailed, InvalidRange};
    // The object stands this far from the paper's corner, so its lines are not cut.
    const MARGIN: u32 = 750;
    let section = &mut staged.sections[0];
    let common = object_common_mut(&mut section.paragraphs[paragraph].controls[control]).ok_or(InvalidRange)?;
    let (width, height) = (common.width.max(1), common.height.max(1));
    place_on_paper(common, (MARGIN, MARGIN), TextWrap::InFrontOfText);
    let page = &mut section.section_def.page_def;
    page.landscape = false;
    page.width = page.width.max(width + 2 * MARGIN);
    page.height = page.height.max(height + 2 * MARGIN);
    section.raw_stream = None;
    for control in section.paragraphs.iter_mut().flat_map(|paragraph| &mut paragraph.controls) {
        if let Control::SectionDef(definition) = control {
            definition.page_def = section.section_def.page_def.clone();
        }
    }
    core.set_document(staged);
    let svg = core.render_page_svg_native(0).map_err(|_| EditFailed)?;
    let root = svg.find("<svg").ok_or(EditFailed)?;
    let end = root + svg[root..].find('>').ok_or(EditFailed)?;
    let dips = |units: u32| f64::from(units) / f64::from(UNITS_PER_PIXEL);
    // Two pixels around it hold half of a thick line.
    let (x, y, w, h) = (dips(MARGIN) - 2.0, dips(MARGIN) - 2.0, dips(width) + 4.0, dips(height) + 4.0);
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{w:.2}\" height=\"{h:.2}\" viewBox=\"{x:.2} {y:.2} {w:.2} {h:.2}\">{}",
        &svg[end + 1..],
    ))
}

fn shape_ids(core: &DocumentCore, target: BodyParagraph) -> Vec<u32> {
    body_paragraph(core, target).map(|host| host.controls.iter().filter_map(|control| match control {
        Control::Shape(shape) => Some(shape.common().instance_id),
        _ => None,
    }).collect()).unwrap_or_default()
}

/// Puts an object at `offset` from the paper's corner, off the text line. The packed attribute
/// word keeps step: bit 0 글자처럼, bits 3-4 and 8-9 the 기준, 5-7 and 10-12 the 정렬, 21-23 the 배치.
fn place_on_paper(common: &mut CommonObjAttr, (x, y): (u32, u32), wrap: TextWrap) {
    common.treat_as_char = false;
    common.vert_rel_to = VertRelTo::Paper;
    common.horz_rel_to = HorzRelTo::Paper;
    common.vert_align = VertAlign::Top;
    common.horz_align = HorzAlign::Left;
    common.horizontal_offset = x;
    common.vertical_offset = y;
    let code: u32 = match wrap {
        TextWrap::InFrontOfText => 3,
        TextWrap::BehindText => 2,
        TextWrap::TopAndBottom => 1,
        _ => 0,
    };
    common.text_wrap = wrap;
    common.attr = (common.attr & !(1 | 0x3 << 3 | 0x7 << 5 | 0x3 << 8 | 0x7 << 10 | 0x7 << 21)) | code << 21;
}

/// Whether only pictures use binary item `asset`: no fill, OLE object or video.
fn asset_is_only_a_picture(document: &EngineModel, asset: u16) -> bool {
    if document.doc_info.border_fills.iter().any(|border| border.fill.image.as_ref().is_some_and(|image| image.bin_data_id == asset)) {
        return false;
    }
    let mut other = false;
    for body in &document.sections {
        visit_paragraphs(&body.paragraphs, &mut |picture| other |= picture.video == Some(PictureVideo::Local(asset)));
        for control in body.paragraphs.iter().flat_map(|paragraph| &paragraph.controls) {
            if let Control::Shape(shape) = control {
                other |= shape_uses(shape, asset);
            }
        }
    }
    !other && document.doc_info.bullets.iter().all(|bullet| bullet.image_bullet == 0)
}

fn shape_uses(shape: &ShapeObject, asset: u16) -> bool {
    match shape {
        ShapeObject::Ole(ole) => ole.bin_data_id == u32::from(asset),
        ShapeObject::Group(group) => group.children.iter().any(|child| shape_uses(child, asset)),
        _ => shape.drawing().and_then(|drawing| drawing.fill.image.as_ref()).is_some_and(|image| image.bin_data_id == asset),
    }
}

/// Binary item `asset` holds `bytes`, or links to `link` and is only drawn with them.
fn set_asset(document: &mut EngineModel, asset: u16, link: Option<String>, bytes: &[u8], extension: &str) -> Result<(), EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    if bytes.len() > MAX_FILE_BYTES || (bytes.is_empty() && link.is_none()) {
        return Err(EditDocumentError::InvalidRange);
    }
    let index = usize::from(asset.checked_sub(1).ok_or(unsupported)?);
    let next = document.bin_data_content.iter().filter(|item| item.extension != "ooxml_chart").map(|item| item.id)
        .chain(document.doc_info.bin_data_list.iter().map(|item| item.storage_id)).max().unwrap_or(0).checked_add(1).ok_or(unsupported)?;
    let extension = extension.to_ascii_lowercase();
    let content = document.bin_data_content.get_mut(index).ok_or(unsupported)?;
    let record = document.doc_info.bin_data_list.get_mut(index).ok_or(unsupported)?;
    // The item and its bytes must be the same one, or another picture would change.
    if !content.is_link_slot() && content.id != record.storage_id && content.id != asset {
        return Err(unsupported);
    }
    if record.data_type == BinDataType::Storage || (record.data_type == BinDataType::Link) != content.is_link_slot() {
        return Err(unsupported);
    }
    let linked = link.is_some();
    let (shown, shown_extension) = if linked { shown_bytes(bytes.to_vec(), &extension) } else { (bytes.to_vec(), extension.clone()) };
    if linked {
        content.id = 0;
    } else if content.is_link_slot() {
        let id = if record.storage_id == 0 { next } else { record.storage_id };
        content.id = id;
        record.storage_id = id;
    }
    content.data = BinDataBytes::from_shared(shown);
    content.extension = shown_extension;
    record.raw_data = None;
    record.attr = if linked { 0x0100 } else { 0x0101 };
    record.data_type = if linked { BinDataType::Link } else { BinDataType::Embedding };
    record.compression = BinDataCompression::Default;
    record.status = BinDataStatus::Success;
    record.abs_path = link;
    record.rel_path = None;
    record.extension = Some(extension);
    if linked && record.storage_id == 0 {
        record.storage_id = next;
    }
    document.doc_info.raw_stream = None;
    document.doc_info.raw_stream_dirty = true;
    Ok(())
}

impl crate::Document {
    /// 그림 넣기 and 동영상 넣기: one picture at `at`; returns its control.
    pub fn insert_picture_object(&mut self, at: TextPosition, new: &NewPicture) -> Result<BodyObjectAddress, EditDocumentError> {
        self.inner.insert_picture_object(at, new)
    }

    /// 그림 바꾸기: the body picture shows `source`, keeping its frame and properties.
    pub fn replace_picture(&mut self, picture: BodyObjectAddress, source: &PictureSource) -> Result<(), EditDocumentError> {
        self.inner.replace_picture(picture, source)
    }

    /// Embeds, links or resamples stored pictures as one edit.
    pub fn change_picture_assets(&mut self, changes: &[PictureAssetChange]) -> Result<(), EditDocumentError> {
        self.inner.change_picture_assets(changes)
    }

    /// Every picture in the document, in order.
    pub fn document_pictures(&self) -> Vec<DocumentPicture> {
        self.inner.document_pictures()
    }

    /// The bytes of a binary item a picture or video names.
    pub fn picture_asset_bytes(&self, asset: u16) -> Option<Vec<u8>> {
        self.inner.picture_asset_bytes(asset)
    }

    /// 연결 그림 새로 고침: reads linked files; not an edit.
    pub fn refresh_linked_pictures(&mut self, folder: Option<&Path>, again: bool) -> (usize, Vec<String>) {
        self.inner.refresh_linked_pictures(folder, again)
    }

    /// One body object alone in a new HWPX document.
    pub fn object_piece(&self, object: BodyObjectAddress) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.object_piece(object)
    }

    /// Puts in an object saved by `object_piece`.
    pub fn insert_piece(&mut self, at: TextPosition, bytes: &[u8], paper_offset: Option<(PageLength, PageLength)>) -> Result<(), EditDocumentError> {
        self.inner.insert_piece(at, bytes, paper_offset)
    }

    /// Draws a closed outline as a 다각형.
    pub fn insert_vector_piece(&mut self, at: TextPosition, piece: &VectorPiece) -> Result<(), EditDocumentError> {
        self.inner.insert_vector_piece(at, piece)
    }

    /// One body object drawn as an SVG.
    pub fn object_svg(&self, object: BodyObjectAddress) -> Result<String, EditDocumentError> {
        self.inner.object_svg(object)
    }
}
