//! What protects a document: opening one by its password for normal editing, 배포용 문서, the
//! 쓰기 암호 record, 개인 정보 보호 fields and the scripts a document carries.
//!
//! Jueony's own records, used where Hangul's format is not published:
//! - The 쓰기 암호 record is text the application makes (a salted hash, never a password). HWP keeps
//!   it in the root stream `JueonyWriteProtection`, HWPX in `Scripts/JueonyWriteProtection.txt`.
//! - A protected detail is a PRIVATE_INFO field (`%cpr`), the field Hangul uses for it, showing the
//!   mask. Its command is `JueonyPrivate:1:` and the encrypted original, which only Jueony releases.
use ::rhwp::model::control::{Control, Field, FieldType, Parameter, ParameterList};
use ::rhwp::model::document::Document as Model;
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::serializer::distribution;

use super::{authenticated_document, kept_versions, story_change, EngineDocument};
use super::story_edit::{byte_scalar, scalar_byte, StoryAddress as StoryPlace};
use super::story_flow::{Flow, Item};
use crate::{
    BodyParagraph, CellParagraph, DocumentEdit, DocumentFormat, EditDocumentError, EncodeDocumentError,
    OpenDocumentError, TableAddress, TextRange,
};

const HWP_WRITE_RECORD: &str = "/JueonyWriteProtection";
const HWPX_WRITE_RECORD: &str = "Scripts/JueonyWriteProtection.txt";
const PRIVATE_CTRL_ID: u32 = u32::from_be_bytes(*b"%cpr");
/// How the list of every paragraph names such a field.
const PRIVATE_LABEL: &str = "개인 정보 보호";
const CLICK_HERE_CTRL_ID: u32 = u32::from_be_bytes(*b"%clk");
/// How the command of a detail Jueony protected starts.
pub const PRIVATE_COMMAND: &str = "JueonyPrivate:1:";
const MAX_SCRIPT_BYTES: usize = 4 * 1024 * 1024;

/// What a distribution document forbids besides editing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DistributionLimits {
    pub no_copy: bool,
    pub no_print: bool,
}

/// The limits of the distribution document `bytes`, or None for any other file.
pub fn distribution_limits(bytes: &[u8]) -> Option<DistributionLimits> {
    distribution::distribution_info(bytes).map(|info| DistributionLimits { no_copy: info.no_copy, no_print: info.no_print })
}

/// Opens a distribution document to be shown. Plain `open_document` refuses one, so no feature that
/// takes content out of a file can take it out of a distribution document.
pub fn open_distribution_document(bytes: &[u8]) -> Result<(crate::Document, DistributionLimits), OpenDocumentError> {
    let limits = distribution_limits(bytes).ok_or(OpenDocumentError::ProtectedDocument)?;
    let core = ::rhwp::DocumentCore::from_bytes(bytes).map_err(|_| OpenDocumentError::OpenFailed)?;
    Ok((crate::Document { inner: engine_document(core, DocumentFormat::Hwp) }, limits))
}

/// Makes the distribution document `bytes` an ordinary document again, given its own password.
pub fn release_distribution_document(bytes: &[u8], password: &str) -> Result<crate::Document, OpenDocumentError> {
    let info = distribution::distribution_info(bytes).ok_or(OpenDocumentError::UnsupportedFormat)?;
    if !info.password_matches(password) {
        return Err(OpenDocumentError::ProtectedDocument);
    }
    let mut core = ::rhwp::DocumentCore::from_bytes(bytes).map_err(|_| OpenDocumentError::OpenFailed)?;
    core.convert_to_editable_native().map_err(|_| OpenDocumentError::OpenFailed)?;
    core.document_mut().preview = None;
    let plain = engine_document(core, DocumentFormat::Hwp).encode(DocumentFormat::Hwp).map_err(|_| OpenDocumentError::OpenFailed)?;
    crate::open_document(&plain)
}

/// Opens a document protected by a password for normal editing.
pub fn open_password_document(
    bytes: &[u8], format: DocumentFormat, password: &[u8],
) -> Result<crate::Document, OpenDocumentError> {
    let mut document = authenticated_document(bytes, format, password)?;
    let plain = match format {
        DocumentFormat::Hwpx => ::rhwp::password_crypto::decrypt_hwpx_package(bytes, password)
            .ok().flatten().ok_or(OpenDocumentError::OpenFailed)?,
        DocumentFormat::Hwp => {
            // The preview of a protected file says only that it is protected.
            let model = document.core.document_mut();
            model.preview = None;
            model.extra_streams.retain(|(path, _)| path != "/PrvText" && path != "/PrvImage");
            document.encode(DocumentFormat::Hwp).map_err(|_| OpenDocumentError::OpenFailed)?
        }
    };
    let mut document = crate::open_document(&plain)?;
    if format == DocumentFormat::Hwpx {
        kept_versions::unseal(document.inner.core.document_mut(), password);
    }
    Ok(document)
}

fn engine_document(core: ::rhwp::DocumentCore, format: DocumentFormat) -> EngineDocument {
    EngineDocument {
        core, checkpoints: Vec::new(), field_typing: None, page_hide_identity: std::sync::Arc::new(()), opened_format: Some(format),
        bound_hwpx_body_ids: None, bound_hwpx_column_ids: None, reference_folder: Default::default(), track: Default::default(),
    }
}

/// Where a protected detail is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrivatePlace {
    Body(BodyParagraph),
    Cell(CellParagraph),
    /// Anywhere else: 머리말/꼬리말, 각주/미주, 글상자, captions, 바탕쪽 and tables inside tables.
    Story(StoryPlace),
}

/// A detail to protect: its place and byte range, the encrypted original and the mask it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivateDetail {
    pub place: PrivatePlace,
    pub bytes: std::ops::Range<usize>,
    /// Goes after [`PRIVATE_COMMAND`].
    pub sealed: String,
    pub shown: String,
}

/// A protected detail found in the document. `sealed` is None for one that Hangul protected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivateField {
    pub sealed: Option<String>,
    pub shown: String,
}

/// A script a document carries, as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentScript {
    pub name: String,
    pub source: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Home {
    Body { section: usize, paragraph: usize },
    Cell { section: usize, parent: usize, control: usize, cell: usize, paragraph: usize },
}

impl Home {
    fn section(self) -> usize {
        match self {
            Home::Body { section, .. } | Home::Cell { section, .. } => section,
        }
    }
}

struct Found {
    place: StoryPlace,
    control: usize,
    /// Characters of the paragraph before the field.
    start: usize,
    command: String,
    shown: String,
}

/// The body or body table home `place` names; None for any other.
fn home_of(model: &Model, place: &StoryPlace) -> Option<Home> {
    let section = place.section;
    match (place.master, place.steps.as_slice()) {
        (None, []) => Some(Home::Body { section, paragraph: place.root }),
        (None, &[(control, cell, paragraph)]) => {
            let host = model.sections.get(section)?.paragraphs.get(place.root)?;
            let Some(Control::Table(table)) = host.controls.get(control) else { return None };
            (cell < table.cells.len()).then_some(Home::Cell { section, parent: place.root, control, cell, paragraph })
        }
        _ => None,
    }
}

/// The field that shows `sealed`'s mask.
fn private_field(sealed: &str) -> Field {
    let command = format!("{PRIVATE_COMMAND}{sealed}");
    Field {
        field_type: FieldType::PrivateInfoSecurity, ctrl_id: PRIVATE_CTRL_ID, parameters: command_list(&command), command,
        extra_properties: 0x8, ..Default::default()
    }
}

fn paragraph_at(model: &mut Model, home: Home) -> Option<&mut Paragraph> {
    match home {
        Home::Body { section, paragraph } => model.sections.get_mut(section)?.paragraphs.get_mut(paragraph),
        Home::Cell { section, parent, control, cell, paragraph } => {
            let host = model.sections.get_mut(section)?.paragraphs.get_mut(parent)?;
            let Some(Control::Table(table)) = host.controls.get_mut(control) else { return None };
            table.cells.get_mut(cell)?.paragraphs.get_mut(paragraph)
        }
    }
}

fn command_list(command: &str) -> ParameterList {
    ParameterList {
        name: Some(String::new()),
        items: vec![
            Parameter::Integer { name: Some("Prop".to_owned()), value: 8 },
            Parameter::String { name: Some("Command".to_owned()), value: command.to_owned(), preserve_space: false },
        ],
    }
}

fn plain_line(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(char::is_control)
}

/// Whether a protected original can go back: one line, which may hold tabs and 줄 나눔.
fn original_line(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(|ch| ch.is_control() && ch != '\t' && ch != '\n')
}

/// Takes away the preview text and picture, which would still show what is protected now.
fn forget_preview(model: &mut Model) {
    model.preview = None;
    model.extra_streams.retain(|(path, _)| path != "/PrvText" && path != "/PrvImage");
    model.hwpx_aux_entries.retain(|(path, _)| !path.starts_with("Preview/"));
}

impl EngineDocument {
    /// The stretches of the characters `bytes` at `place` that 선택 글자 보호 can put behind a mask:
    /// what stands between objects, field edges, tabs and 줄 나눔, without what is protected already.
    fn protectable_text(&self, place: &StoryPlace, bytes: &std::ops::Range<usize>) -> Vec<std::ops::Range<usize>> {
        let Some(paragraph) = story_change::paragraph_at(&self.core, place) else { return Vec::new() };
        let text = &paragraph.text;
        let (Some(start), Some(end)) = (byte_scalar(text, bytes.start), byte_scalar(text, bytes.end)) else { return Vec::new() };
        let mut runs: Vec<std::ops::Range<usize>> = Vec::new();
        let mut open = false;
        let mut take = |at: usize, ch: char, plain: bool| {
            let taken = plain && (start..end).contains(&at) && !ch.is_control() && ch != '\u{fffc}';
            if taken {
                if open {
                    runs.last_mut().into_iter().for_each(|run| run.end = at + 1);
                } else {
                    runs.push(at..at + 1);
                }
            }
            open = taken;
        };
        match Flow::read(paragraph) {
            Some(flow) => {
                let mut private: Vec<usize> = Vec::new();
                let mut at = 0;
                for slot in &flow.slots {
                    match &slot.item {
                        Item::Char { ch, .. } => {
                            take(at, *ch, private.is_empty());
                            at += 1;
                        }
                        Item::Control { id, item, blank, .. } => {
                            if matches!(item.as_ref(), Control::Field(field) if field.field_type == FieldType::PrivateInfoSecurity) {
                                private.push(*id);
                            }
                            take(at, '\0', false);
                            at += usize::from(*blank);
                        }
                        other => {
                            if let Item::End { id, .. } = other {
                                private.retain(|field| field != id);
                            }
                            take(at, '\0', false);
                        }
                    }
                }
            }
            None => text.chars().enumerate().for_each(|(at, ch)| take(at, ch, true)),
        }
        runs.into_iter().map(|run| scalar_byte(text, run.start)..scalar_byte(text, run.end))
            .filter(|bytes| !text[bytes.clone()].trim().is_empty()).collect()
    }

    /// The document as a file only its password opens.
    fn encode_protected(&self, format: DocumentFormat, password: &[u8]) -> Result<Vec<u8>, EncodeDocumentError> {
        if password.is_empty() {
            return Err(EncodeDocumentError::SerializationFailed);
        }
        if format == DocumentFormat::Hwp {
            return self.encode_password_protected_copy(format, password);
        }
        // The package is written as an ordinary save writes it and then encrypted, so a document
        // whose stored IDs an ordinary save keeps can be protected too.
        let plain = match kept_versions::sealed(self.whole(), format, password) {
            Some(sealed) => self.holding(&sealed).encode(format)?,
            None => self.encode(format)?,
        };
        let bytes = ::rhwp::password_crypto::encrypt_hwpx_package(&plain, password)
            .map_err(|_| EncodeDocumentError::SerializationFailed)?;
        super::verify_password_protected_copy(&bytes, format, password)
            .map_err(|_| EncodeDocumentError::SerializationFailed)?;
        Ok(bytes)
    }

    fn private_found(&self) -> Vec<Found> {
        let mut found = Vec::new();
        for info in self.listed_story_paragraphs() {
            for control in &info.controls {
                let Some(bytes) = control.text.clone().filter(|_| control.is_field && control.label == PRIVATE_LABEL) else { continue };
                found.push(Found {
                    place: info.place.clone(), control: control.slot, start: info.text[..bytes.start].chars().count(),
                    command: control.command.clone(), shown: info.text.get(bytes).unwrap_or_default().to_owned(),
                });
            }
        }
        found
    }

    /// Runs `edit`; when it fails, or its result would not survive a save in either format, the
    /// document is as it was.
    fn private_edit(
        &mut self, edit: impl FnOnce(&mut Self) -> Result<(), EditDocumentError>,
    ) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, RecoveryFailed};
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = edit(self).and_then(|()| {
            let state = |document: &EngineDocument| document.private_found().into_iter()
                .map(|found| (found.command, found.shown)).collect::<Vec<_>>();
            let expected = state(self);
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                // A document one format cannot hold at all is still checked in its own format.
                let bytes = match self.encode(format) {
                    Ok(bytes) => bytes,
                    Err(_) if self.opened_format.is_some_and(|own| own != format) => continue,
                    Err(_) => return Err(EditFailed),
                };
                let reopened = EngineDocument::open(&bytes).map_err(|_| EditFailed)?;
                if state(&reopened) != expected {
                    return Err(EditFailed);
                }
            }
            Ok(())
        });
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }

    fn place_private(&mut self, detail: &PrivateDetail) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound, UnsupportedContent};
        if !plain_line(&detail.shown) || !plain_line(&detail.sealed) || detail.bytes.is_empty() {
            return Err(InvalidRange);
        }
        let cover = |document: &mut Self, place: &StoryPlace| document.atomic_edit(|core| {
            story_change::cover_with_field(core, place, &detail.bytes, private_field(&detail.sealed), &detail.shown)
        });
        // Beside other controls only the first way keeps every place; the engine's own field
        // commands take the paragraphs it cannot rewrite.
        let place = match &detail.place {
            PrivatePlace::Story(place) => return cover(&mut *self, place),
            &PrivatePlace::Body(at) => Some(StoryPlace { section: at.section, master: None, root: at.paragraph, steps: Vec::new() }),
            &PrivatePlace::Cell(at) => self.cell_story_address(at),
        };
        if let Some(place) = place {
            if cover(&mut *self, &place).is_ok() {
                return Ok(());
            }
        }
        let home = match &detail.place {
            PrivatePlace::Story(_) => return Err(UnsupportedContent),
            &PrivatePlace::Body(at) => Home::Body { section: at.section, paragraph: at.paragraph },
            &PrivatePlace::Cell(at) => {
                let TableAddress { anchor, control } = at.table;
                let table = super::body_table(&self.core, at.table).ok_or(ParagraphNotFound)?;
                let cell = table.cell_index_at(at.row, at.column).ok_or(ParagraphNotFound)?;
                Home::Cell { section: anchor.section, parent: anchor.paragraph, control, cell, paragraph: at.paragraph }
            }
        };
        let start = {
            let mut probe = self.core.document().clone();
            let text = &paragraph_at(&mut probe, home).ok_or(ParagraphNotFound)?.text;
            text.get(detail.bytes.clone()).ok_or(InvalidRange)?;
            text[..detail.bytes.start].chars().count()
        };
        let reply = match (home, &detail.place) {
            (Home::Cell { section, parent, control, cell, paragraph }, &PrivatePlace::Cell(at)) => {
                self.replace_cell_text(crate::CellTextRange { paragraph: at, bytes: detail.bytes.clone() }, "")?;
                self.atomic_edit(|core| {
                    core.insert_click_here_field_at_in_cell(section, parent, control, cell, paragraph, start, false, "", "", "", true)
                        .map_err(|_| UnsupportedContent)
                })?
            }
            (Home::Body { section, paragraph }, &PrivatePlace::Body(at)) => {
                self.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: at, bytes: detail.bytes.clone() }, replacement: "" })?;
                self.atomic_edit(|core| {
                    core.insert_click_here_field_at(section, paragraph, start, "", "", "", true).map_err(|_| UnsupportedContent)
                })?
            }
            _ => return Err(EditFailed),
        };
        let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
        let field_id = reply["fieldId"].as_u64().and_then(|id| u32::try_from(id).ok()).ok_or(EditFailed)?;
        self.atomic_edit(|core| core.set_field_value_by_id(field_id, &detail.shown).map(|_| ()).map_err(|_| UnsupportedContent))?;
        let mut staged = self.core.document().clone();
        let field = paragraph_at(&mut staged, home).ok_or(EditFailed)?.controls.iter_mut().find_map(|item| match item {
            Control::Field(field) if field.field_id == field_id => Some(field),
            _ => None,
        }).ok_or(EditFailed)?;
        let command = format!("{PRIVATE_COMMAND}{}", detail.sealed);
        field.field_type = FieldType::PrivateInfoSecurity;
        field.ctrl_id = PRIVATE_CTRL_ID;
        field.parameters = command_list(&command);
        field.command = command;
        field.properties = 0;
        field.extra_properties = 0x8;
        field.ctrl_data_name = None;
        field.raw_parameters_xml = None;
        staged.sections[home.section()].raw_stream = None;
        self.core.set_document(staged);
        Ok(())
    }

    /// Puts `original` where the protected detail `found` stands, as ordinary text.
    fn release_one(&mut self, found: &Found, original: &str) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        let uncovered = self.atomic_edit(|core| story_change::uncover_field(core, &found.place, found.control, original));
        if uncovered.is_ok() {
            return uncovered;
        }
        let Some(home) = home_of(self.core.document(), &found.place) else { return uncovered };
        // The engine removes only 누름틀 fields, so the field becomes one first.
        let mut staged = self.core.document().clone();
        let paragraph = paragraph_at(&mut staged, home).ok_or(EditFailed)?;
        let Some(Control::Field(field)) = paragraph.controls.get_mut(found.control) else { return Err(EditFailed) };
        field.field_type = FieldType::ClickHere;
        field.ctrl_id = CLICK_HERE_CTRL_ID;
        field.extra_properties = 0x09;
        staged.sections[home.section()].raw_stream = None;
        self.core.set_document(staged);
        let start = found.start;
        match home {
            Home::Body { section, paragraph } => {
                self.atomic_edit(|core| core.remove_field_at(section, paragraph, start).map(|_| ()).map_err(|_| UnsupportedContent))?;
                let text = &self.core.document().sections[section].paragraphs[paragraph].text;
                let byte = text.char_indices().nth(start).map_or(text.len(), |(index, _)| index);
                self.apply(DocumentEdit::ReplaceText {
                    range: TextRange { paragraph: BodyParagraph { section, paragraph }, bytes: byte..byte }, replacement: original,
                }).map(|_| ())
            }
            Home::Cell { section, parent, control, cell, paragraph } => {
                self.atomic_edit(|core| {
                    core.remove_field_at_in_cell(section, parent, control, cell, paragraph, start, false).map(|_| ())
                        .map_err(|_| UnsupportedContent)
                })?;
                self.atomic_edit(|core| {
                    core.insert_text_in_cell_native(section, parent, control, cell, paragraph, start, original).map(|_| ())
                        .map_err(|_| UnsupportedContent)
                })
            }
        }
    }
}

/// The text of a script file: UTF-16 with or without its mark, or UTF-8.
fn script_text(bytes: &[u8]) -> Option<String> {
    let wide = |bytes: &[u8]| {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return Some(wide(rest));
    }
    if bytes.len() >= 2 && bytes.len() % 2 == 0 && bytes.iter().skip(1).step_by(2).filter(|byte| **byte == 0).count() * 4 > bytes.len() {
        return Some(wide(bytes));
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8(bytes.to_vec()).ok()
}

/// The header and source texts of an HWP `DefaultJScript` stream: each is a character count and its
/// UTF-16 text.
fn default_script(stream: &[u8]) -> Vec<DocumentScript> {
    let plain = ::rhwp::parser::cfb_reader::decompress_stream_limited(stream, MAX_SCRIPT_BYTES).unwrap_or_else(|_| stream.to_vec());
    let mut rest = plain.as_slice();
    let mut scripts = Vec::new();
    for name in ["머리 스크립트", "문서 스크립트"] {
        let Some((count, after)) = rest.split_first_chunk::<4>() else { break };
        let Some(length) = (u32::from_le_bytes(*count) as usize).checked_mul(2) else { break };
        let Some(text) = after.get(..length) else { break };
        let units: Vec<u16> = text.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
        scripts.push(DocumentScript { name: name.to_owned(), source: String::from_utf16_lossy(&units) });
        rest = &after[length..];
    }
    scripts.retain(|script| !script.source.trim().is_empty());
    scripts
}

impl crate::Document {
    /// The document as a file only `password` opens, checked by opening it again.
    pub fn encode_protected(&self, format: DocumentFormat, password: &[u8]) -> Result<Vec<u8>, EncodeDocumentError> {
        self.inner.encode_protected(format, password)
    }

    /// The document as a 배포용 문서 (HWP only), checked by opening it again.
    pub fn encode_distribution(&self, password: &str, limits: DistributionLimits) -> Result<Vec<u8>, EncodeDocumentError> {
        let whole = self.inner.whole();
        // A 배포용 문서 protects only the body: the earlier versions, which hold it in the clear,
        // and the 쓰기 암호 of the document it was made from stay out.
        let plain = if whole.history_versions().is_empty() && self.write_protection().is_none() {
            self.encode(DocumentFormat::Hwp)?
        } else {
            let mut copy = whole.without_history();
            copy.extra_streams.retain(|(path, _)| path != HWP_WRITE_RECORD);
            copy.hwpx_aux_entries.retain(|(path, _)| path != HWPX_WRITE_RECORD);
            self.inner.detached(&copy).encode(DocumentFormat::Hwp)?
        };
        distribution::encode_distribution_document(&plain, password, limits.no_copy, limits.no_print)
            .map_err(|_| EncodeDocumentError::SerializationFailed)
    }

    /// The 쓰기 암호 record the document carries.
    pub fn write_protection(&self) -> Option<String> {
        let model = self.inner.core.document();
        model.extra_streams.iter().find(|(path, _)| path == HWP_WRITE_RECORD)
            .or_else(|| model.hwpx_aux_entries.iter().find(|(path, _)| path == HWPX_WRITE_RECORD))
            .and_then(|(_, bytes)| String::from_utf8(bytes.clone()).ok())
    }

    /// Gives the document the 쓰기 암호 record its next save writes, or none.
    pub fn set_write_protection(&mut self, record: Option<&str>) {
        if self.write_protection().as_deref() == record {
            return;
        }
        let model = self.inner.core.document_mut();
        model.extra_streams.retain(|(path, _)| path != HWP_WRITE_RECORD);
        model.hwpx_aux_entries.retain(|(path, _)| path != HWPX_WRITE_RECORD);
        if let Some(record) = record {
            model.extra_streams.push((HWP_WRITE_RECORD.to_owned(), record.as_bytes().to_vec()));
            model.hwpx_aux_entries.push((HWPX_WRITE_RECORD.to_owned(), record.as_bytes().to_vec()));
        }
    }

    /// Every protected detail of the document, in order.
    pub fn private_fields(&self) -> Vec<PrivateField> {
        self.inner.private_found().into_iter().map(|found| PrivateField {
            sealed: found.command.strip_prefix(PRIVATE_COMMAND).map(str::to_owned), shown: found.shown,
        }).collect()
    }

    /// The stretches of the characters `bytes` at `place` that [`Self::protect_private`] takes.
    pub fn protectable_text(&self, place: &crate::StoryAddress, bytes: &std::ops::Range<usize>) -> Vec<std::ops::Range<usize>> {
        self.inner.protectable_text(place, bytes)
    }

    /// Puts each detail behind its mask as one change. `details` may come in any order.
    pub fn protect_private(&mut self, details: &[PrivateDetail]) -> Result<(), EditDocumentError> {
        if details.is_empty() {
            return Err(EditDocumentError::InvalidRange);
        }
        let mut ordered: Vec<&PrivateDetail> = details.iter().collect();
        // What stands deepest first, for a field changes the numbers of the controls after it, and
        // later ranges of one paragraph before earlier ones, so those stay where they are.
        let depth = |place: &PrivatePlace| match place {
            PrivatePlace::Body(_) => 0,
            PrivatePlace::Cell(_) => 1,
            PrivatePlace::Story(place) => place.steps.len(),
        };
        ordered.sort_by_key(|detail| std::cmp::Reverse((depth(&detail.place), detail.bytes.start)));
        self.inner.private_edit(|document| {
            ordered.into_iter().try_for_each(|detail| document.place_private(detail))?;
            forget_preview(document.core.document_mut());
            Ok(())
        })
    }

    /// Puts the originals back: one entry per `private_fields` detail, None keeps it protected.
    pub fn release_private(&mut self, originals: &[Option<String>]) -> Result<(), EditDocumentError> {
        if self.inner.private_found().len() != originals.len() || originals.iter().flatten().any(|text| !original_line(text)) {
            return Err(EditDocumentError::InvalidRange);
        }
        self.inner.private_edit(|document| {
            for (index, original) in originals.iter().enumerate().rev() {
                let Some(original) = original else { continue };
                let found = document.private_found().into_iter().nth(index).ok_or(EditDocumentError::EditFailed)?;
                document.release_one(&found, original)?;
            }
            Ok(())
        })
    }

    /// Replaces the encrypted originals, as after a password change: one entry per detail.
    pub fn reseal_private(&mut self, sealed: &[Option<String>]) -> Result<(), EditDocumentError> {
        let found = self.inner.private_found();
        if found.len() != sealed.len() || sealed.iter().flatten().any(|text| !plain_line(text)) {
            return Err(EditDocumentError::InvalidRange);
        }
        self.inner.private_edit(|document| {
            document.atomic_edit(|core| {
                for (found, sealed) in found.iter().zip(sealed) {
                    let Some(sealed) = sealed else { continue };
                    let paragraph = story_change::story_paragraph_mut(core, &found.place).ok_or(EditDocumentError::EditFailed)?;
                    let Some(Control::Field(field)) = paragraph.controls.get_mut(found.control) else {
                        return Err(EditDocumentError::EditFailed);
                    };
                    let command = format!("{PRIVATE_COMMAND}{sealed}");
                    field.parameters = command_list(&command);
                    field.raw_parameters_xml = None;
                    field.command = command;
                    if let Some(section) = core.document_mut().sections.get_mut(found.place.section) {
                        section.raw_stream = None;
                    }
                }
                Ok(())
            })
        })
    }

    /// The scripts the document carries. They are only read here, never run.
    pub fn document_scripts(&self) -> Vec<DocumentScript> {
        let model = self.inner.core.document();
        let mut scripts: Vec<DocumentScript> = model.extra_streams.iter()
            .filter(|(path, _)| path.trim_start_matches('/') == "Scripts/DefaultJScript")
            .flat_map(|(_, stream)| default_script(stream)).collect();
        for (path, bytes) in &model.hwpx_aux_entries {
            if path == HWPX_WRITE_RECORD || path == kept_versions::SEALED_PARTS || bytes.len() > MAX_SCRIPT_BYTES {
                continue;
            }
            let Some(name) = path.strip_prefix("Scripts/") else { continue };
            if let Some(source) = script_text(bytes).filter(|source| !source.trim().is_empty()) {
                let name = match name {
                    "headerScripts" | "headerScripts.js" => "머리 스크립트",
                    "sourceScripts" | "sourceScripts.js" => "문서 스크립트",
                    other => other,
                };
                scripts.push(DocumentScript { name: name.to_owned(), source });
            }
        }
        scripts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, KeptVersion, NewDocument};

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    fn written(text: &str) -> crate::Document {
        let mut document = new_document(NewDocument::A4Portrait).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: text }).unwrap();
        document
    }

    fn with_version(text: &str) -> crate::Document {
        let mut document = written(text);
        let version = KeptVersion { time: [2026, 12, 0, 21, 9, 0, 0, 0], author: "가온".into(), ..Default::default() };
        document.keep_version(version, DocumentFormat::Hwp).unwrap();
        document
    }

    fn holds(bytes: &[u8], text: &str) -> bool {
        bytes.windows(text.len()).any(|part| part == text.as_bytes())
    }

    #[test]
    fn the_password_of_a_document_covers_its_versions() {
        let document = with_version("첫 판");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = document.encode_protected(format, b"password").unwrap();
            match format {
                DocumentFormat::Hwp => {
                    let mut file = ::rhwp::parser::cfb_reader::CfbReader::open(&bytes).unwrap();
                    let version = file.read_stream_raw("/DocHistory/JueonyVersion1").unwrap();
                    assert!(!version.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]));
                }
                DocumentFormat::Hwpx => assert!(!holds(&bytes, "DocHistory/")),
            }
            assert!(open_password_document(&bytes, format, b"another").is_err());
            let opened = open_password_document(&bytes, format, b"password").unwrap();
            assert_eq!(opened.kept_versions(), document.kept_versions(), "{format:?}");
            assert!(opened.version_bytes(1).is_some(), "{format:?}");
            assert!(opened.document_scripts().is_empty(), "{format:?}");
        }
    }

    #[test]
    fn a_distribution_document_leaves_the_versions_out() {
        let document = with_version("첫 판");
        let limits = DistributionLimits { no_copy: true, no_print: true };
        let bytes = document.encode_distribution("password", limits).unwrap();
        let (opened, read) = open_distribution_document(&bytes).unwrap();
        assert_eq!(read, limits);
        assert!(opened.kept_versions().is_empty());
        assert_eq!(document.kept_versions().len(), 1, "the document itself keeps them");
        assert!(release_distribution_document(&bytes, "another").is_err());
        let released = release_distribution_document(&bytes, "password").unwrap();
        assert_eq!(released.story_paragraphs()[0].text, "첫 판");
    }

    #[test]
    fn what_is_protected_already_is_not_taken_again() {
        let mut document = written("가나 다라");
        let place = StoryPlace { section: 0, master: None, root: 0, steps: Vec::new() };
        assert_eq!(document.protectable_text(&place, &(0..13)), [0..13]);
        document.protect_private(&[PrivateDetail {
            place: PrivatePlace::Story(place.clone()), bytes: 0..6, sealed: "sealed".into(), shown: "**".into(),
        }]).unwrap();
        let text = document.story_paragraphs()[0].text.clone();
        assert_eq!(text, "** 다라");
        assert_eq!(document.protectable_text(&place, &(0..text.len())), [2..9]);
        document.release_private(&[Some("가나".into())]).unwrap();
        assert_eq!(document.story_paragraphs()[0].text, "가나 다라");
        assert!(document.private_fields().is_empty());
    }
}
