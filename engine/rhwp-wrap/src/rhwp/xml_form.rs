//! XML 문서: the document side of an XML form. Each bound element is a 누름틀 whose 필드 이름 names
//! it; the schema, its mapping and its name are the three `/XMLTemplate` streams Hangul keeps in
//! an XML form document (HWPX carries them in one auxiliary entry). This module reads both and
//! applies a list of form edits as one change: fields put in, filled, renamed and taken out, and
//! repeated parts (table rows, or whole paragraphs outside a table) copied and deleted. What the
//! elements mean is the caller's.
use std::collections::{BTreeMap, BTreeSet};

use ::rhwp::model::control::{Control, Field, FieldType};
use ::rhwp::model::document::Document as Model;
use ::rhwp::model::paragraph::{ColumnBreakType, Paragraph};
use ::rhwp::model::table::{Cell, Table};
use ::rhwp::model::xml_template::STREAMS;

use super::EngineDocument;
use crate::{
    AppliedEdit, BodyParagraph, CellParagraph, CellTextRange, DocumentEdit, DocumentFormat, EditDocumentError, TextPosition, TextRange,
};

/// The raw `Schema`, `Instance` and `_SchemaName` streams; an absent one is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct XmlFormStreams {
    pub schema: Vec<u8>,
    pub mapping: Vec<u8>,
    pub name: Vec<u8>,
}

/// One step from a body paragraph into what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XmlFormStep {
    Cell { control: usize, cell: usize, row: u16, column: u16, paragraph: usize },
    TextBox { control: usize, paragraph: usize },
}

impl XmlFormStep {
    fn paragraph(self) -> usize {
        match self {
            Self::Cell { paragraph, .. } | Self::TextBox { paragraph, .. } => paragraph,
        }
    }
}

/// A 누름틀 of the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlFormField {
    /// Its field ID, made unique in document order when the file repeats one.
    pub key: u32,
    pub name: String,
    pub guide: String,
    pub memo: String,
    pub value: String,
    pub root: BodyParagraph,
    pub steps: Vec<XmlFormStep>,
    /// Where its text starts in its paragraph.
    pub byte: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlFieldSpec {
    /// The key the new field gets; no field of the document may have it.
    pub key: u32,
    pub name: String,
    pub guide: String,
    pub memo: String,
    pub value: String,
}

/// A caret in the body or in a cell of a body table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XmlFormPlace {
    Body(TextPosition),
    Cell { paragraph: CellParagraph, byte: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XmlFormPart {
    /// A line of text.
    Heading(String),
    /// A label and a field after it.
    Line { label: String, field: XmlFieldSpec },
    /// A heading row and one row of fields.
    Table { columns: Vec<(String, XmlFieldSpec)> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XmlFormEdit {
    /// Keeps the form in the document; `None` takes it away (the fields stay).
    SetTemplate(Option<XmlFormStreams>),
    InsertField { at: XmlFormPlace, field: XmlFieldSpec },
    SetValue { key: u32, value: String },
    /// Gives a field another name, 안내문 and 메모.
    SetSpec { key: u32, name: String, guide: String, memo: String },
    RemoveField { key: u32 },
    /// Copies the rows (or paragraphs) holding `keys` once per entry of `copies`, right after
    /// them; the copied fields take the entry's keys, in the order of `keys`, and are empty.
    Duplicate { keys: Vec<u32>, copies: Vec<Vec<u32>> },
    /// Deletes the rows (or paragraphs) holding `keys`. The last rows of a table and the paragraph
    /// that holds the section's settings stay, with their fields emptied.
    DeleteUnit { keys: Vec<u32> },
    /// Writes a form after a body paragraph.
    Append { after: BodyParagraph, parts: Vec<XmlFormPart> },
}

impl XmlFormEdit {
    fn keys(&self) -> Vec<u32> {
        match self {
            Self::InsertField { field, .. } => vec![field.key],
            Self::Duplicate { copies, .. } => copies.iter().flatten().copied().collect(),
            Self::Append { parts, .. } => parts.iter().flat_map(|part| match part {
                XmlFormPart::Heading(_) => Vec::new(),
                XmlFormPart::Line { field, .. } => vec![field.key],
                XmlFormPart::Table { columns } => columns.iter().map(|(_, field)| field.key).collect(),
            }).collect(),
            _ => Vec::new(),
        }
    }
}

/// The rows of a table or the paragraphs of a list that a set of fields stands in.
enum Unit {
    Rows { root: BodyParagraph, prefix: Vec<XmlFormStep>, control: usize, first: u16, last: u16 },
    Paragraphs { root: BodyParagraph, prefix: Vec<XmlFormStep>, first: usize, last: usize },
}

/// The paragraphs `paragraph` holds in its tables and text boxes, in document order.
fn inner(paragraph: &Paragraph) -> Vec<(XmlFormStep, &Paragraph)> {
    let mut found = Vec::new();
    for (control, item) in paragraph.controls.iter().enumerate() {
        match item {
            Control::Table(table) => {
                for (index, cell) in table.cells.iter().enumerate() {
                    found.extend(cell.paragraphs.iter().enumerate().map(|(paragraph, inside)| {
                        (XmlFormStep::Cell { control, cell: index, row: cell.row, column: cell.col, paragraph }, inside)
                    }));
                }
            }
            Control::Shape(shape) => {
                if let Some(text) = shape.drawing().and_then(|drawing| drawing.text_box.as_ref()) {
                    found.extend(text.paragraphs.iter().enumerate()
                        .map(|(paragraph, inside)| (XmlFormStep::TextBox { control, paragraph }, inside)));
                }
            }
            _ => {}
        }
    }
    found
}

fn visit(paragraph: &Paragraph, steps: &mut Vec<XmlFormStep>, found: &mut dyn FnMut(&Paragraph, &[XmlFormStep])) {
    found(paragraph, steps);
    for (step, inside) in inner(paragraph) {
        steps.push(step);
        visit(inside, steps, found);
        steps.pop();
    }
}

/// The same walk as [`visit`], changing what it meets.
fn visit_mut(paragraph: &mut Paragraph, change: &mut dyn FnMut(&mut Paragraph)) {
    change(paragraph);
    for item in &mut paragraph.controls {
        match item {
            Control::Table(table) => {
                for inside in table.cells.iter_mut().flat_map(|cell| &mut cell.paragraphs) {
                    visit_mut(inside, change);
                }
            }
            Control::Shape(shape) => {
                if let Some(text) = shape.drawing_mut().and_then(|drawing| drawing.text_box.as_mut()) {
                    for inside in &mut text.paragraphs {
                        visit_mut(inside, change);
                    }
                }
            }
            _ => {}
        }
    }
}

fn click_here(control: &Control) -> Option<&Field> {
    match control {
        Control::Field(field) if field.field_type == FieldType::ClickHere => Some(field),
        _ => None,
    }
}

/// The stored IDs of every 누름틀 in document order, and the highest ID of any field.
fn stored_keys(model: &Model) -> (Vec<u32>, u32) {
    let mut stored = Vec::new();
    let mut highest = 0;
    for paragraph in model.sections.iter().flat_map(|section| &section.paragraphs) {
        visit(paragraph, &mut Vec::new(), &mut |paragraph, _| {
            for control in &paragraph.controls {
                if let Control::Field(field) = control {
                    highest = highest.max(field.field_id);
                }
                stored.extend(click_here(control).map(|field| field.field_id));
            }
        });
    }
    (stored, highest)
}

/// Every 누름틀's ID in document order, a repeated or zero one replaced by the next unused number.
fn unique_keys(model: &Model) -> Vec<u32> {
    let (mut stored, mut highest) = stored_keys(model);
    let mut seen = BTreeSet::new();
    for key in &mut stored {
        if *key == 0 || !seen.insert(*key) {
            highest = highest.wrapping_add(1).max(1);
            *key = highest;
            seen.insert(*key);
        }
    }
    stored
}

fn byte_at(text: &str, scalar: usize) -> usize {
    text.char_indices().nth(scalar).map_or(text.len(), |(byte, _)| byte)
}

fn paragraph_at<'a>(model: &'a Model, root: BodyParagraph, steps: &[XmlFormStep]) -> Option<&'a Paragraph> {
    let mut paragraph = model.sections.get(root.section)?.paragraphs.get(root.paragraph)?;
    for step in steps {
        paragraph = match *step {
            XmlFormStep::Cell { control, cell, paragraph: index, .. } => match paragraph.controls.get(control)? {
                Control::Table(table) => table.cells.get(cell)?.paragraphs.get(index)?,
                _ => return None,
            },
            XmlFormStep::TextBox { control, paragraph: index } => match paragraph.controls.get(control)? {
                Control::Shape(shape) => shape.drawing()?.text_box.as_ref()?.paragraphs.get(index)?,
                _ => return None,
            },
        };
    }
    Some(paragraph)
}

/// The paragraph list that holds the paragraph `steps` leads to: the section's own, or a cell's
/// or text box's.
fn list_mut<'a>(model: &'a mut Model, root: BodyParagraph, steps: &[XmlFormStep]) -> Option<&'a mut Vec<Paragraph>> {
    let mut list = &mut model.sections.get_mut(root.section)?.paragraphs;
    let mut paragraph = root.paragraph;
    for step in steps {
        let host = list.get_mut(paragraph)?;
        list = match *step {
            XmlFormStep::Cell { control, cell, .. } => match host.controls.get_mut(control)? {
                Control::Table(table) => &mut table.cells.get_mut(cell)?.paragraphs,
                _ => return None,
            },
            XmlFormStep::TextBox { control, .. } => match host.controls.get_mut(control)? {
                Control::Shape(shape) => &mut shape.drawing_mut()?.text_box.as_mut()?.paragraphs,
                _ => return None,
            },
        };
        paragraph = step.paragraph();
    }
    Some(list)
}

fn paragraph_mut<'a>(model: &'a mut Model, root: BodyParagraph, steps: &[XmlFormStep]) -> Option<&'a mut Paragraph> {
    let index = steps.last().map_or(root.paragraph, |step| step.paragraph());
    list_mut(model, root, steps)?.get_mut(index)
}

fn table_mut<'a>(model: &'a mut Model, root: BodyParagraph, prefix: &[XmlFormStep], control: usize) -> Option<&'a mut Table> {
    match paragraph_mut(model, root, prefix)?.controls.get_mut(control)? {
        Control::Table(table) => Some(&mut **table),
        _ => None,
    }
}

fn last_row(cell: &Cell) -> u16 {
    cell.row.saturating_add(cell.row_span.max(1) - 1)
}

/// Whether a merged cell reaches from inside rows `first..=last` to outside them.
fn rows_cross(table: &Table, first: u16, last: u16) -> bool {
    table.cells.iter().any(|cell| (cell.row < first && last_row(cell) >= first) || (cell.row <= last && last_row(cell) > last))
}

/// The CTRL_DATA record Hangul keeps a 누름틀's name in (as the engine writes it).
fn name_record(old: Option<&Vec<u8>>, name: &str) -> Vec<u8> {
    let mut data = match old {
        Some(existing) if existing.len() >= 12 => existing[..10].to_vec(),
        _ => vec![0x1B, 0x02, 0x01, 0x00, 0x00, 0x00, 0x00, 0x40, 0x01, 0x00],
    };
    let units: Vec<u16> = name.encode_utf16().collect();
    data.extend((units.len() as u16).to_le_bytes());
    data.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
    data
}

/// Takes the controls that belong to the section or page, which stand before the text, out of a
/// copied paragraph. Returns false when one stands elsewhere.
fn drop_section_controls(paragraph: &mut Paragraph) -> bool {
    fn owned(control: &Control) -> bool {
        matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::Header(_) | Control::Footer(_)
            | Control::PageNumberPos(_) | Control::NewNumber(_) | Control::PageHide(_) | Control::PageNumCtrl(_))
    }
    while paragraph.controls.first().is_some_and(owned) {
        if paragraph.control_text_positions().first() != Some(&0) {
            return false;
        }
        paragraph.controls.remove(0);
        if !paragraph.ctrl_data_records.is_empty() {
            paragraph.ctrl_data_records.remove(0);
        }
        for offset in &mut paragraph.char_offsets {
            *offset = offset.saturating_sub(8);
        }
        for shape in &mut paragraph.char_shapes {
            shape.start_pos = shape.start_pos.saturating_sub(8);
        }
        for tag in &mut paragraph.range_tags {
            tag.start = tag.start.saturating_sub(8);
            tag.end = tag.end.saturating_sub(8);
        }
        for range in &mut paragraph.field_ranges {
            range.control_idx = range.control_idx.saturating_sub(1);
        }
        paragraph.char_count = paragraph.char_count.saturating_sub(8).max(1);
    }
    paragraph.column_type = ColumnBreakType::None;
    paragraph.raw_break_type = 0;
    !paragraph.controls.iter().any(owned)
}

/// Gives the 누름틀 of a copied paragraph their new keys and every other field an unused ID.
fn renumber(paragraph: &mut Paragraph, keys: &BTreeMap<u32, u32>, next: &mut u32) {
    visit_mut(paragraph, &mut |paragraph| {
        for control in &mut paragraph.controls {
            if let Control::Field(field) = control {
                field.field_id = keys.get(&field.field_id).copied().unwrap_or_else(|| {
                    *next += 1;
                    *next
                });
            }
        }
    });
}

impl EngineDocument {
    /// The XML form the document carries, if any.
    pub(crate) fn xml_form_streams(&self) -> Option<XmlFormStreams> {
        let streams = &self.core.document().extra_streams;
        let find = |path: &str| streams.iter().find(|(name, _)| name == path).map(|(_, data)| data.clone());
        let [schema, mapping, name] = STREAMS.map(find);
        schema.map(|schema| XmlFormStreams { schema, mapping: mapping.unwrap_or_default(), name: name.unwrap_or_default() })
    }

    /// Every 누름틀 in the body, its tables and its text boxes, in document order.
    pub(crate) fn xml_form_fields(&self) -> Vec<XmlFormField> {
        let model = self.core.document();
        let mut keys = unique_keys(model).into_iter();
        let mut fields = Vec::new();
        for (section, body) in model.sections.iter().enumerate() {
            for (index, paragraph) in body.paragraphs.iter().enumerate() {
                let root = BodyParagraph { section, paragraph: index };
                visit(paragraph, &mut Vec::new(), &mut |paragraph, steps| {
                    for (control, item) in paragraph.controls.iter().enumerate() {
                        let Some(field) = click_here(item) else { continue };
                        let Some(key) = keys.next() else { continue };
                        let Some(range) = paragraph.field_ranges.iter().find(|range| range.control_idx == control) else { continue };
                        let count = range.end_char_idx.saturating_sub(range.start_char_idx);
                        fields.push(XmlFormField {
                            key,
                            name: field.ctrl_data_name.clone().filter(|name| !name.is_empty())
                                .or_else(|| field.extract_wstring_value("Name:").map(str::to_owned)).unwrap_or_default(),
                            guide: field.guide_text().unwrap_or_default().to_owned(),
                            memo: field.memo_text().unwrap_or_default().to_owned(),
                            value: paragraph.text.chars().skip(range.start_char_idx).take(count).collect(),
                            root,
                            steps: steps.to_vec(),
                            byte: byte_at(&paragraph.text, range.start_char_idx),
                        });
                    }
                });
            }
        }
        fields
    }

    /// Applies `edits` in order as one change that survives HWP and HWPX saves, or nothing.
    pub(crate) fn edit_xml_form(&mut self, edits: &[XmlFormEdit]) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, RecoveryFailed};
        let first = BodyParagraph { section: 0, paragraph: 0 };
        if edits.is_empty() {
            return Ok(AppliedEdit { changed: false, affected_from: first, insertion_end: None });
        }
        let before = (self.xml_form_streams(), self.xml_form_fields());
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| {
            self.settle_keys();
            let mut next = edits.iter().flat_map(XmlFormEdit::keys).fold(stored_keys(self.core.document()).1, u32::max);
            for edit in edits {
                self.one_xml_form_edit(edit, &mut next)?;
            }
            let shown = |document: &EngineDocument| {
                let fields: Vec<(String, String)> = document.xml_form_fields().into_iter().map(|field| (field.name, field.value)).collect();
                (document.xml_form_streams(), fields)
            };
            let expected = shown(self);
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let saved = EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
                if shown(&saved) != expected {
                    return Err(EditFailed);
                }
            }
            Ok((self.xml_form_streams(), self.xml_form_fields()) != before)
        })();
        if !matches!(result, Ok(true)) && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result.map(|changed| AppliedEdit { changed, affected_from: first, insertion_end: None })
    }

    /// Stores the keys [`Self::xml_form_fields`] reports where the file repeats an ID.
    fn settle_keys(&mut self) {
        let model = self.core.document();
        let keys = unique_keys(model);
        if stored_keys(model).0 == keys {
            return;
        }
        let mut keys = keys.into_iter();
        let mut staged = model.clone();
        for section in &mut staged.sections {
            for paragraph in &mut section.paragraphs {
                visit_mut(paragraph, &mut |paragraph| {
                    for control in &mut paragraph.controls {
                        if let Control::Field(field) = control {
                            if field.field_type == FieldType::ClickHere {
                                field.field_id = keys.next().unwrap_or(field.field_id);
                            }
                        }
                    }
                });
            }
            section.raw_stream = None;
        }
        self.core.set_document(staged);
    }

    fn field_by_key(&self, key: u32) -> Result<XmlFormField, EditDocumentError> {
        self.xml_form_fields().into_iter().find(|field| field.key == key).ok_or(EditDocumentError::InvalidRange)
    }

    fn one_xml_form_edit(&mut self, edit: &XmlFormEdit, next: &mut u32) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        match edit {
            XmlFormEdit::SetTemplate(streams) => {
                let document = self.core.document_mut();
                document.extra_streams.retain(|(path, _)| !STREAMS.contains(&path.as_str()));
                if let Some(XmlFormStreams { schema, mapping, name }) = streams {
                    for (path, data) in STREAMS.iter().zip([schema, mapping, name]) {
                        document.extra_streams.push(((*path).to_owned(), data.clone()));
                    }
                }
                Ok(())
            }
            XmlFormEdit::InsertField { at, field } => self.insert_xml_field(*at, field),
            XmlFormEdit::SetValue { key, value } => self.set_xml_value(*key, value),
            XmlFormEdit::SetSpec { key, name, guide, memo } => {
                let target = self.field_by_key(*key)?;
                let mut staged = self.core.document().clone();
                let paragraph = paragraph_mut(&mut staged, target.root, &target.steps).ok_or(EditFailed)?;
                let control = paragraph.controls.iter()
                    .position(|item| click_here(item).is_some_and(|field| field.field_id == *key)).ok_or(EditFailed)?;
                if paragraph.ctrl_data_records.len() <= control {
                    paragraph.ctrl_data_records.resize(control + 1, None);
                }
                let record = name_record(paragraph.ctrl_data_records[control].as_ref(), name);
                paragraph.ctrl_data_records[control] = Some(record);
                let Some(Control::Field(field)) = paragraph.controls.get_mut(control) else { return Err(EditFailed) };
                field.command = Field::build_clickhere_command(guide, memo);
                field.ctrl_data_name = Some(name.clone());
                field.parameters = Default::default();
                field.raw_parameters_xml = None;
                field.guide_residue = None;
                staged.sections[target.root.section].raw_stream = None;
                self.core.set_document(staged);
                Ok(())
            }
            XmlFormEdit::RemoveField { key } => {
                let target = self.field_by_key(*key)?;
                let count = self.xml_form_fields().len();
                let start = paragraph_at(self.core.document(), target.root, &target.steps)
                    .and_then(|paragraph| paragraph.text.get(..target.byte)).ok_or(EditFailed)?.chars().count();
                let BodyParagraph { section, paragraph } = target.root;
                self.atomic_edit(|core| match target.steps.as_slice() {
                    [] => core.remove_field_at(section, paragraph, start).map(|_| ()).map_err(|_| UnsupportedContent),
                    [XmlFormStep::Cell { control, cell, paragraph: inside, .. }] => {
                        core.remove_field_at_in_cell(section, paragraph, *control, *cell, *inside, start, false)
                            .map(|_| ()).map_err(|_| UnsupportedContent)
                    }
                    [XmlFormStep::TextBox { control, paragraph: inside }] => {
                        core.remove_field_at_in_cell(section, paragraph, *control, 0, *inside, start, true)
                            .map(|_| ()).map_err(|_| UnsupportedContent)
                    }
                    _ => Err(UnsupportedContent),
                })?;
                let left = self.xml_form_fields();
                (left.len() + 1 == count && left.iter().all(|field| field.key != *key)).then_some(()).ok_or(EditFailed)
            }
            XmlFormEdit::Duplicate { keys, copies } => {
                if copies.iter().any(|copy| copy.len() != keys.len()) {
                    return Err(InvalidRange);
                }
                self.duplicate_unit(keys, copies, next)
            }
            XmlFormEdit::DeleteUnit { keys } => self.delete_unit(keys),
            XmlFormEdit::Append { after, parts } => self.append_form(*after, parts),
        }
    }

    fn set_xml_value(&mut self, key: u32, value: &str) -> Result<(), EditDocumentError> {
        let value = value.replace("\r\n", "\n").replace('\r', "\n");
        if self.field_by_key(key)?.value == value {
            return Ok(());
        }
        if value.chars().any(|ch| ch.is_control() && !matches!(ch, '\n' | '\t')) {
            return Err(EditDocumentError::InvalidRange);
        }
        self.atomic_edit(|core| core.set_field_value_by_id(key, &value).map(|_| ()).map_err(|_| EditDocumentError::UnsupportedContent))
    }

    fn insert_xml_field(&mut self, at: XmlFormPlace, field: &XmlFieldSpec) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound, UnsupportedContent};
        let XmlFieldSpec { key, name, guide, memo, value } = field;
        if *key == 0 || name.trim().is_empty() || self.xml_form_fields().iter().any(|field| field.key == *key) {
            return Err(InvalidRange);
        }
        let (reply, section) = match at {
            XmlFormPlace::Body(at) => {
                let BodyParagraph { section, paragraph } = at.paragraph;
                let text = &self.core.document().sections.get(section).ok_or(InvalidRange)?.paragraphs.get(paragraph).ok_or(InvalidRange)?.text;
                let offset = text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
                let reply = self.atomic_edit(|core| {
                    core.insert_click_here_field_at(section, paragraph, offset, guide, memo, name, true).map_err(|_| UnsupportedContent)
                })?;
                (reply, section)
            }
            XmlFormPlace::Cell { paragraph: at, byte } => {
                let (cell, offset) = {
                    let table = super::body_table(&self.core, at.table).ok_or(ParagraphNotFound)?;
                    let (index, cell) = table.cells.iter().enumerate()
                        .find(|(_, cell)| cell.row == at.row && cell.col == at.column).ok_or(ParagraphNotFound)?;
                    let text = &cell.paragraphs.get(at.paragraph).ok_or(ParagraphNotFound)?.text;
                    (index, text.get(..byte).ok_or(InvalidRange)?.chars().count())
                };
                let anchor = at.table.anchor;
                let reply = self.atomic_edit(|core| {
                    core.insert_click_here_field_at_in_cell(
                        anchor.section, anchor.paragraph, at.table.control, cell, at.paragraph, offset, false, guide, memo, name, true,
                    ).map_err(|_| UnsupportedContent)
                })?;
                (reply, anchor.section)
            }
        };
        let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
        let stored = reply["fieldId"].as_u64().and_then(|id| u32::try_from(id).ok()).ok_or(EditFailed)?;
        if stored != *key {
            let body = self.core.document_mut().sections.get_mut(section).ok_or(EditFailed)?;
            for paragraph in &mut body.paragraphs {
                visit_mut(paragraph, &mut |paragraph| {
                    for control in &mut paragraph.controls {
                        if let Control::Field(field) = control {
                            if field.field_id == stored {
                                field.field_id = *key;
                            }
                        }
                    }
                });
            }
        }
        if value.is_empty() { Ok(()) } else { self.set_xml_value(*key, value) }
    }

    /// Where the fields `keys` stand together: rows of the innermost table all of them are in, or
    /// the paragraphs of one list.
    fn unit_of(&self, keys: &[u32]) -> Result<Unit, EditDocumentError> {
        let fields = self.xml_form_fields();
        let found: Option<Vec<&XmlFormField>> = keys.iter().map(|key| fields.iter().find(|field| field.key == *key)).collect();
        let found = found.filter(|found| !found.is_empty()).ok_or(EditDocumentError::InvalidRange)?;
        let first = found[0];
        for depth in (0..first.steps.len()).rev() {
            let XmlFormStep::Cell { control, .. } = first.steps[depth] else { continue };
            let prefix = &first.steps[..depth];
            let rows: Option<Vec<(u16, usize)>> = found.iter().map(|field| match field.steps.get(depth) {
                Some(XmlFormStep::Cell { control: other, row, cell, .. })
                    if field.root == first.root && field.steps[..depth] == *prefix && *other == control => Some((*row, *cell)),
                _ => None,
            }).collect();
            let Some(rows) = rows else { continue };
            let host = paragraph_at(self.core.document(), first.root, prefix).ok_or(EditDocumentError::EditFailed)?;
            let Some(Control::Table(table)) = host.controls.get(control) else { return Err(EditDocumentError::EditFailed) };
            let top = rows.iter().map(|(row, _)| *row).min().unwrap_or(0);
            let bottom = rows.iter().filter_map(|(_, cell)| table.cells.get(*cell).map(last_row)).max().unwrap_or(top);
            return Ok(Unit::Rows { root: first.root, prefix: prefix.to_vec(), control, first: top, last: bottom });
        }
        // Outside a table every step is a text box, so equal boxes mean the same list.
        let depth = first.steps.len();
        let boxes = |field: &XmlFormField| field.steps.iter().enumerate().map(|(index, step)| match *step {
            XmlFormStep::TextBox { control, paragraph } => (control, if index + 1 == depth { 0 } else { paragraph }),
            XmlFormStep::Cell { .. } => (usize::MAX, 0),
        }).collect::<Vec<_>>();
        let same = found.iter().all(|field| {
            field.root.section == first.root.section && (depth == 0 || field.root == first.root) && boxes(field) == boxes(first)
        });
        if !same {
            // Lines and tables together: the body paragraphs that hold them all.
            if found.iter().any(|field| field.root.section != first.root.section) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            let roots = || found.iter().map(|field| field.root.paragraph);
            return Ok(Unit::Paragraphs {
                root: first.root, prefix: Vec::new(), first: roots().min().unwrap_or(0), last: roots().max().unwrap_or(0),
            });
        }
        let places = || found.iter().map(|field| field.steps.last().map_or(field.root.paragraph, |step| step.paragraph()));
        Ok(Unit::Paragraphs {
            root: first.root,
            prefix: first.steps.clone(),
            first: places().min().unwrap_or(0),
            last: places().max().unwrap_or(0),
        })
    }

    fn duplicate_unit(&mut self, keys: &[u32], copies: &[Vec<u32>], next: &mut u32) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        if copies.is_empty() {
            return Ok(());
        }
        let unit = self.unit_of(keys)?;
        let mut staged = self.core.document().clone();
        let maps: Vec<BTreeMap<u32, u32>> = copies.iter().map(|copy| keys.iter().copied().zip(copy.iter().copied()).collect()).collect();
        let section = match unit {
            Unit::Rows { root, prefix, control, first, last } => {
                let table = table_mut(&mut staged, root, &prefix, control).ok_or(EditFailed)?;
                if rows_cross(table, first, last) {
                    return Err(UnsupportedContent);
                }
                let source: Vec<Cell> = table.cells.iter().filter(|cell| (first..=last).contains(&cell.row)).cloned().collect();
                let height = last - first + 1;
                for (index, map) in maps.iter().enumerate() {
                    let offset = u16::try_from(index).ok().and_then(|index| index.checked_mul(height)).ok_or(UnsupportedContent)?;
                    let bottom = last.checked_add(offset).ok_or(UnsupportedContent)?;
                    for row in 0..height {
                        table.insert_row(bottom + row, true).map_err(|_| UnsupportedContent)?;
                    }
                    let top = bottom + 1;
                    table.cells.retain(|cell| !(top..top + height).contains(&cell.row));
                    for cell in &source {
                        let mut cell = cell.clone();
                        cell.row = cell.row - first + top;
                        for paragraph in &mut cell.paragraphs {
                            renumber(paragraph, map, next);
                        }
                        table.cells.push(cell);
                    }
                    table.cells.sort_by_key(|cell| (cell.row, cell.col));
                    table.rebuild_grid();
                }
                table.cells.sort_by_key(|cell| (cell.row, cell.col));
                let mut sizes = vec![0; usize::from(table.row_count)];
                for cell in &table.cells {
                    if let Some(size) = sizes.get_mut(usize::from(cell.row)) {
                        *size += 1;
                    }
                }
                table.row_sizes = sizes;
                table.rebuild_grid();
                root.section
            }
            Unit::Paragraphs { root, prefix, first, last } => {
                let list = list_mut(&mut staged, root, &prefix).ok_or(EditFailed)?;
                let mut source = list.get(first..=last).ok_or(EditFailed)?.to_vec();
                for paragraph in &mut source {
                    if !drop_section_controls(paragraph) {
                        return Err(UnsupportedContent);
                    }
                }
                let mut added = Vec::new();
                for map in &maps {
                    for paragraph in &source {
                        let mut paragraph = paragraph.clone();
                        renumber(&mut paragraph, map, next);
                        added.push(paragraph);
                    }
                }
                list.splice(last + 1..last + 1, added);
                root.section
            }
        };
        staged.sections[section].raw_stream = None;
        self.core.set_document(staged);
        self.core.relayout_section_body_native(section);
        for key in copies.iter().flatten() {
            self.set_xml_value(*key, "")?;
        }
        Ok(())
    }

    fn delete_unit(&mut self, keys: &[u32]) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        let unit = self.unit_of(keys)?;
        let mut staged = self.core.document().clone();
        let section = match unit {
            Unit::Rows { root, prefix, control, first, last } => {
                let table = table_mut(&mut staged, root, &prefix, control).ok_or(EditFailed)?;
                if rows_cross(table, first, last) {
                    return Err(UnsupportedContent);
                }
                if last - first + 1 >= table.row_count {
                    return keys.iter().try_for_each(|key| self.set_xml_value(*key, ""));
                }
                for _ in first..=last {
                    table.delete_row(first).map_err(|_| UnsupportedContent)?;
                }
                root.section
            }
            Unit::Paragraphs { root, prefix, first, last } => {
                let list = list_mut(&mut staged, root, &prefix).ok_or(EditFailed)?;
                let owned = list.get(first..=last).ok_or(EditFailed)?.iter()
                    .any(|paragraph| paragraph.controls.iter().any(|control| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_))));
                if owned || last - first + 1 >= list.len() {
                    return keys.iter().try_for_each(|key| self.set_xml_value(*key, ""));
                }
                list.drain(first..=last);
                root.section
            }
        };
        staged.sections[section].raw_stream = None;
        self.core.set_document(staged);
        self.core.relayout_section_body_native(section);
        Ok(())
    }

    /// Writes the labels first, one paragraph each, then the tables and fields from the last to
    /// the first, so that what goes in never moves a place still to be used.
    fn append_form(&mut self, after: BodyParagraph, parts: &[XmlFormPart]) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        let host = self.core.document().sections.get(after.section)
            .and_then(|section| section.paragraphs.get(after.paragraph)).ok_or(InvalidRange)?;
        let at = |offset: usize| BodyParagraph { section: after.section, paragraph: after.paragraph + offset };
        // An empty paragraph takes the first line itself.
        let blank = host.text.is_empty() && host.controls.iter().all(|control| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_)));
        let skip = usize::from(!blank);
        let mut end = host.text.len();
        for index in 0..parts.len() + skip {
            self.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: at(index), byte: end } })?;
            end = 0;
            let Some(part) = index.checked_sub(skip).and_then(|index| parts.get(index)) else { continue };
            let label = match part {
                XmlFormPart::Heading(text) => text.as_str(),
                XmlFormPart::Line { label, .. } => label.as_str(),
                XmlFormPart::Table { .. } => "",
            };
            if !label.is_empty() {
                self.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: at(index), bytes: 0..0 }, replacement: label })?;
            }
        }
        for (index, part) in parts.iter().enumerate().rev() {
            let here = at(index + skip);
            match part {
                XmlFormPart::Heading(_) => {}
                XmlFormPart::Line { label, field } => {
                    self.insert_xml_field(XmlFormPlace::Body(TextPosition { paragraph: here, byte: label.len() }), field)?;
                }
                XmlFormPart::Table { columns } => {
                    let count = u16::try_from(columns.len()).map_err(|_| InvalidRange)?;
                    let paragraphs = |document: &EngineDocument| document.core.document().sections[after.section].paragraphs.len();
                    let before = paragraphs(self);
                    self.apply(DocumentEdit::InsertTable { at: TextPosition { paragraph: here, byte: 0 }, rows: 2, columns: count })?;
                    let grown = paragraphs(self).saturating_sub(before);
                    let table = (0..=grown).find_map(|offset| {
                        self.tables_in_paragraph(BodyParagraph { section: here.section, paragraph: here.paragraph + offset }).ok()?.first().copied()
                    }).ok_or(EditFailed)?;
                    for (column, (label, field)) in columns.iter().enumerate() {
                        let cell = |row| CellParagraph { table, row, column: column as u16, paragraph: 0 };
                        self.replace_cell_text(CellTextRange { paragraph: cell(0), bytes: 0..0 }, label)?;
                        self.insert_xml_field(XmlFormPlace::Cell { paragraph: cell(1), byte: 0 }, field)?;
                    }
                }
            }
        }
        Ok(())
    }
}
