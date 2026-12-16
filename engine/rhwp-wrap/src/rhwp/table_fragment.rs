use super::preservation::{copy_section_model, document_resource_state, raw_section_can_rebuild, resource_state};
use super::table_rows::complete_grid_on_one_page;
use ::rhwp::model::raw_provenance::section_model_digest;
use super::{EngineDocument, body_table, supports_plain_body_edit, table_rows::{simple_table_anchor, supports_unbroken_simple_table}};
use crate::{
    BodyParagraph, CellParagraph, CellTextRange, CellVerticalAlignment, Document, EditDocumentError,
    DocumentFormat, NewDocument, PageLength, PageRange, ParagraphAlignment, TableAddress,
    TextPosition, new_document, open_document,
};
use serde_json::Value;

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const START: TextPosition = TextPosition { paragraph: FIRST, byte: 0 };
const SLOTS: [(u16, u16); 4] = [(0, 0), (0, 1), (1, 0), (1, 1)];
const V1: u8 = 1;

/// A bounded, same-format editable table fragment. Decoded data is a
/// candidate until the insertion port verifies its model and resources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlainTableFragment {
    format: DocumentFormat,
    seal: [u8; 32],
    grid: Grid,
}

/// A verified same-format replacement for one bound, saved HWPX table cut.
pub struct PreparedHwpxTableCut {
    address: TableAddress,
    fragment: PlainTableFragment,
    source_section: [u8; 32],
    staged: Document,
}

impl PreparedHwpxTableCut {
    pub fn fragment(&self) -> &PlainTableFragment { &self.fragment }

    pub fn encode(&self) -> Result<Vec<u8>, crate::EncodeDocumentError> {
        self.staged.encode(DocumentFormat::Hwpx)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Grid {
    version: u8,
    width: PageLength,
    cells: [PlainCell; 4],
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PlainCell {
    text: String,
    size: (PageLength, PageLength),
    alignment: ParagraphAlignment,
    vertical: CellVerticalAlignment,
    bold: bool,
    fill: Option<[u8; 3]>,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct WireFragment {
    version: u8,
    format: u8,
    seal: [u8; 32],
    width: u32,
    cells: [WireCell; 4],
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCell {
    text: String,
    size: [u32; 2],
    alignment: u8,
    vertical: u8,
    bold: bool,
    fill: Option<[u8; 3]>,
}

const ALIGNMENTS: [ParagraphAlignment; 6] = [ParagraphAlignment::Justify, ParagraphAlignment::Left,
    ParagraphAlignment::Right, ParagraphAlignment::Center, ParagraphAlignment::Distribute, ParagraphAlignment::Split];
const VERTICAL: [CellVerticalAlignment; 3] = [CellVerticalAlignment::Top, CellVerticalAlignment::Center, CellVerticalAlignment::Bottom];

impl PlainTableFragment {
    pub const MAX_WIRE_BYTES: usize = 8192;

    /// Encode the bounded, versioned clipboard representation.
    pub fn encode_clipboard(&self) -> Result<Vec<u8>, EditDocumentError> {
        self.grid.validate()?;
        let wire = WireFragment {
            version: self.grid.version,
            format: match self.format { DocumentFormat::Hwp => 0, DocumentFormat::Hwpx => 1 },
            seal: self.seal,
            width: self.grid.width.0,
            cells: std::array::from_fn(|index| {
                let cell = &self.grid.cells[index];
                WireCell {
                    text: cell.text.clone(), size: [cell.size.0.0, cell.size.1.0],
                    alignment: ALIGNMENTS.iter().position(|&value| value == cell.alignment).unwrap() as u8,
                    vertical: VERTICAL.iter().position(|&value| value == cell.vertical).unwrap() as u8,
                    bold: cell.bold, fill: cell.fill,
                }
            }),
        };
        let bytes = serde_json::to_vec(&wire).map_err(unsupported)?;
        if bytes.len() > Self::MAX_WIRE_BYTES { return Err(EditDocumentError::InvalidRange); }
        Ok(bytes)
    }

    /// Parse clipboard data as untrusted input. Insertion still verifies the
    /// sealed model and resources against a freshly rebuilt, reopened copy.
    pub fn decode_clipboard(bytes: &[u8]) -> Result<Self, EditDocumentError> {
        use EditDocumentError::InvalidRange;
        if bytes.len() > Self::MAX_WIRE_BYTES { return Err(InvalidRange); }
        let wire: WireFragment = serde_json::from_slice(bytes).map_err(|_| InvalidRange)?;
        let format = match wire.format { 0 => DocumentFormat::Hwp, 1 => DocumentFormat::Hwpx, _ => return Err(InvalidRange) };
        let mut cells = Vec::with_capacity(4);
        for cell in wire.cells {
            cells.push(PlainCell {
                text: cell.text, size: (PageLength(cell.size[0]), PageLength(cell.size[1])),
                alignment: *ALIGNMENTS.get(usize::from(cell.alignment)).ok_or(InvalidRange)?,
                vertical: *VERTICAL.get(usize::from(cell.vertical)).ok_or(InvalidRange)?,
                bold: cell.bold, fill: cell.fill,
            });
        }
        let grid = Grid { version: wire.version, width: PageLength(wire.width), cells: cells.try_into().unwrap() };
        let fragment = Self { format, seal: wire.seal, grid };
        if fragment.encode_clipboard()? != bytes { return Err(InvalidRange); }
        Ok(fragment)
    }
}
fn cell(table: TableAddress, (row, column): (u16, u16)) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

fn extract(source: &Document, address: TableAddress) -> Result<Grid, EditDocumentError> {
    let core = &source.inner.core;
    let table = body_table(core, address).ok_or(EditDocumentError::InvalidRange)?;
    // A copied fragment becomes a new table, which splits at a page edge with 제목 줄 자동 반복
    // and no title cell as Hangul's Ctrl+N,T table does (the seal then requires the source to be
    // made so too). One with a title row stays out rather than losing it, and a table that
    // splits at a page edge is copied only while it lies on one page.
    if !simple_table_anchor(core, address) || !supports_unbroken_simple_table(table)
        || source.flat_source_table_size(address, 4) != Some((2, 2))
        || (table.page_break != ::rhwp::model::table::TablePageBreak::None
            && !complete_grid_on_one_page(core, address, 2, 2, &SLOTS)?)
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let mut cells = Vec::with_capacity(4);
    for slot in SLOTS {
        let target = cell(address, slot);
        // A cell whose text holds a field (a 상호 참조 put in it) is not plain text to copy.
        if !source.cell_fields(target).is_ok_and(|fields| fields.is_empty()) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        cells.push(PlainCell {
            text: source.cell_paragraph_text(target).map_err(unsupported)?.into(),
            size: source.table_cell_size(address, slot).map_err(unsupported)?,
            alignment: source.cell_alignment(target).map_err(unsupported)?,
            vertical: source.cell_vertical_alignment(target).map_err(unsupported)?,
            bold: source.cell_bold(target)?,
            fill: source.cell_fill(target)?,
        });
    }
    let fragment = Grid { version: V1, width: PageLength(table.common.width), cells: cells.try_into().unwrap() };
    fragment.validate()?;
    Ok(fragment)
}

impl Grid {
    fn validate(&self) -> Result<(), EditDocumentError> {
        if self.version != V1 || !(2500..=32_000).contains(&self.width.0)
            || self.cells.iter().any(|cell| cell.text.is_empty() || cell.text.len() > 256
                || cell.text.chars().any(|ch| ch.is_control() || ch == '\u{fffc}')
                || !(1021..=32_000).contains(&cell.size.0.0) || !(100..=10_000).contains(&cell.size.1.0))
            || self.cells[0].size.0 != self.cells[2].size.0 || self.cells[1].size.0 != self.cells[3].size.0
            || self.cells[0].size.1 != self.cells[1].size.1 || self.cells[2].size.1 != self.cells[3].size.1
            || self.cells[0].size.0.0 + self.cells[1].size.0.0 != self.width.0
        {
            return Err(EditDocumentError::InvalidRange);
        }
        Ok(())
    }
}

fn restore_on_copy(destination: &Document, at: TextPosition, format: DocumentFormat, fragment: &Grid)
    -> Result<(Document, TableAddress), EditDocumentError>
{
    fragment.validate()?;
    if at.byte != 0 || !destination.paragraph_text(at.paragraph).map_err(unsupported)?.is_empty()
        || !destination.tables_in_paragraph(at.paragraph).map_err(unsupported)?.is_empty()
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let mut copy = canonical_blank(format)?;
    copy.inner.core.set_document(destination.inner.core.document().clone());
    let table = copy.insert_table_with_width(at, 2, 2, fragment.width).map_err(unsupported)?.table;
    for (slot, value) in SLOTS.into_iter().zip(&fragment.cells) {
        let paragraph = cell(table, slot);
        copy.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, &value.text).map_err(unsupported)?;
        if copy.table_cell_size(table, slot).map_err(unsupported)? != value.size {
            copy.set_table_cell_size(table, slot, value.size).map_err(unsupported)?;
        }
        if copy.cell_alignment(paragraph).map_err(unsupported)? != value.alignment {
            copy.set_cell_alignment(paragraph, value.alignment).map_err(unsupported)?;
        }
        copy.set_cell_vertical_alignment(paragraph, value.vertical).map_err(unsupported)?;
        copy.set_cell_bold(paragraph, value.bold)?;
        copy.set_cell_fill(paragraph, value.fill)?;
    }
    if extract(&copy, table)? != *fragment {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok((copy, table))
}

fn unsupported<E>(_: E) -> EditDocumentError { EditDocumentError::UnsupportedContent }

fn canonical_blank(format: DocumentFormat) -> Result<Document, EditDocumentError> {
    let blank = new_document(NewDocument::default()).map_err(unsupported)?;
    open_document(&blank.encode(format).map_err(unsupported)?).map_err(unsupported)
}

// Read-only comparison of the entire modeled table, independent of the four
// fields in the transport schema. Runtime ownership and physical record bytes
// are intentionally excluded; this probe never writes any raw record.
fn table_model(document: &Document, address: TableAddress) -> Result<Value, EditDocumentError> {
    fn normalize(value: &mut Value) {
        match value {
            Value::Object(fields) => {
                fields.retain(|key, _| key != "instance_id" && (!key.starts_with("raw_")
                    || matches!(key.as_str(), "raw_table_record_extra" | "raw_list_extra" | "raw_extra")));
                fields.values_mut().for_each(normalize);
            }
            Value::Array(values) => values.iter_mut().for_each(normalize),
            _ => {}
        }
    }
    let core = &document.inner.core;
    let resources = &core.document().doc_info;
    let mut value = serde_json::json!({
        "table": body_table(core, address).ok_or(EditDocumentError::InvalidRange)?,
        "fonts": resources.font_faces,
        "characters": resources.char_shapes,
        "paragraphs": resources.para_shapes,
        "borders": resources.border_fills,
        "styles": resources.styles,
    });
    normalize(&mut value);
    Ok(value)
}

fn seal(document: &Document, address: TableAddress) -> Result<[u8; 32], EditDocumentError> {
    Ok(::rhwp::model::raw_provenance::record_digest(&table_model(document, address)?))
}

fn verify_saved(document: &Document, address: TableAddress, fragment: &PlainTableFragment) -> Result<(), EditDocumentError> {
    let saved = document.encode(fragment.format).map_err(unsupported)?;
    let reopened = open_document(&saved).map_err(unsupported)?;
    if extract(&reopened, address)? != fragment.grid || seal(&reopened, address)? != fragment.seal {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let before = document.layout(PageRange(0..1)).map_err(unsupported)?;
    let after = reopened.layout(PageRange(0..1)).map_err(unsupported)?;
    if before.total_pages != 1 || after.total_pages != 1
        || before.pages.first().map(|page| (&page.table_cells, &page.cell_backgrounds))
            != after.pages.first().map(|page| (&page.table_cells, &page.cell_backgrounds))
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(())
}

fn stage_hwp_table_removal(source: &Document, address: TableAddress) -> Result<Document, EditDocumentError> {
    let core = &source.inner.core;
    let original = core.document();
    let [section] = original.sections.as_slice() else {
        return Err(EditDocumentError::UnsupportedContent);
    };
    if source.inner.opened_format != Some(DocumentFormat::Hwp)
        || core.page_count() != 1 || address.anchor.section != 0
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let mut expected = copy_section_model(section);
    if !raw_section_can_rebuild(section, &expected)
        || !complete_grid_on_one_page(core, address, 2, 2, &SLOTS)?
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let host = expected.paragraphs.get_mut(address.anchor.paragraph)
        .ok_or(EditDocumentError::InvalidRange)?;
    if address.control != 0 || host.controls.len() != 1 || host.char_count < 8
        || !host.text.is_empty() || !host.char_offsets.is_empty()
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    host.controls.clear();
    host.ctrl_data_records.clear();
    host.char_count -= 8;
    host.control_mask &= !0x800;
    host.has_para_text = false;

    let mut staged = canonical_blank(DocumentFormat::Hwp)?;
    staged.inner.core.set_document(original.clone());
    staged.inner.core.delete_table_control_native(0, address.anchor.paragraph, address.control)
        .map_err(unsupported)?;
    let host = &mut staged.inner.core.document_mut().sections[0].paragraphs[address.anchor.paragraph];
    host.control_mask &= !0x800;
    host.has_para_text = false;
    let reopened = open_document(&staged.encode(DocumentFormat::Hwp).map_err(unsupported)?)
        .map_err(unsupported)?;
    let actual = reopened.inner.core.document();
    let [reopened_section] = actual.sections.as_slice() else {
        return Err(EditDocumentError::EditFailed);
    };
    for (before, after) in expected.paragraphs.iter_mut().zip(&reopened_section.paragraphs) {
        before.line_segs.clone_from(&after.line_segs);
        before.layout_only_fill_lines = after.layout_only_fill_lines;
        before.hwpx_axis_shift = after.hwpx_axis_shift;
    }
    if section_model_digest(&expected) != section_model_digest(reopened_section)
        || document_resource_state(original) != document_resource_state(actual)
        || reopened.inner.core.page_count() != 1
    {
        return Err(EditDocumentError::EditFailed);
    }
    Ok(staged)
}

fn body_ids_match(section: &::rhwp::model::document::Section, ids: &[u32]) -> bool {
    (2..=3).contains(&ids.len()) && section.paragraphs.len() == ids.len()
        && section.paragraphs.iter().zip(ids).all(|(paragraph, id)| {
            paragraph.raw_header_extra.get(6..10) == Some(id.to_le_bytes().as_slice())
        })
}

impl EngineDocument {
    pub(super) fn bound_hwpx_table_cut_ids_for_export(&self) -> Option<&[u32]> {
        let ids = self.bound_hwpx_body_ids.as_deref()?;
        let [section] = self.core.document().sections.as_slice() else { return None };
        (body_ids_match(section, ids) && section.paragraphs.iter().all(supports_plain_body_edit)).then_some(ids)
    }
}

impl Document {
    /// Extracts a simple 2×2 body table after proving that its modeled contents
    /// and resources round-trip through the canonical same-format template.
    pub fn extract_plain_table_fragment(&self, address: TableAddress) -> Result<PlainTableFragment, EditDocumentError> {
        let format = self.inner.opened_format.ok_or(EditDocumentError::UnsupportedContent)?;
        let grid = extract(self, address)?;
        let fragment = PlainTableFragment { format, seal: seal(self, address)?, grid };
        let blank = canonical_blank(format)?;
        let (copy, address) = restore_on_copy(&blank, START, format, &fragment.grid)?;
        verify_saved(&copy, address, &fragment)?;
        Ok(fragment)
    }

    /// Verifies that a supported HWP table can be removed before publication.
    pub fn prepare_plain_table_cut(&self, address: TableAddress) -> Result<PlainTableFragment, EditDocumentError> {
        if self.inner.opened_format != Some(DocumentFormat::Hwp) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let fragment = self.extract_plain_table_fragment(address)?;
        stage_hwp_table_removal(self, address)?;
        Ok(fragment)
    }

    /// Stages a single clean, bound HWPX table, preserving all surviving paragraph IDs.
    pub fn prepare_bound_hwpx_table_cut(&self, original: &[u8], address: TableAddress, ids: &[u32])
        -> Result<PreparedHwpxTableCut, EditDocumentError>
    {
        let unsupported = EditDocumentError::UnsupportedContent;
        if self.inner.opened_format != Some(DocumentFormat::Hwpx)
            || address.anchor != (BodyParagraph { section: 0, paragraph: 1 }) || address.control != 0
        {
            return Err(unsupported);
        }
        let live = self.inner.core.document();
        let [live_section] = live.sections.as_slice() else { return Err(unsupported) };
        let source_section = section_model_digest(live_section);
        let source_resources = document_resource_state(live);
        let mut staged = open_document(original).map_err(|_| unsupported)?;
        let opened = staged.inner.core.document();
        let [source] = opened.sections.as_slice() else { return Err(unsupported) };
        let mut expected = copy_section_model(source);
        // The original table prevents caret restoration. The plain result must
        // read the same saved caret after the two eight-unit structural slots.
        let mut expected_properties = opened.doc_properties.clone();
        expected_properties.caret_list_id = 0;
        expected_properties.caret_para_id = 0;
        expected_properties.caret_char_pos = 16;
        let saved_resources = resource_state(opened, &opened.doc_info, &expected_properties);
        if staged.inner.opened_format != Some(DocumentFormat::Hwpx) || self.inner.core.page_count() != 1
            || !body_ids_match(source, ids) || section_model_digest(source) != source_section
            || source_resources != document_resource_state(opened) || !raw_section_can_rebuild(source, &expected)
            || !complete_grid_on_one_page(&staged.inner.core, address, 2, 2, &SLOTS)?
            || source.paragraphs.iter().enumerate().any(|(index, paragraph)| {
                index != address.anchor.paragraph && !supports_plain_body_edit(paragraph)
            })
        {
            return Err(unsupported);
        }
        let fragment = staged.extract_plain_table_fragment(address)?;
        let host = &mut expected.paragraphs[1];
        if host.controls.len() != 1 || host.char_count != 9 || !host.text.is_empty() || !host.char_offsets.is_empty() {
            return Err(unsupported);
        }
        host.controls.clear();
        host.ctrl_data_records.clear();
        host.char_count -= 8;
        host.control_mask &= !0x800;
        host.has_para_text = false;

        staged.inner.core.delete_table_control_native(0, 1, 0).map_err(|_| unsupported)?;
        let host = &mut staged.inner.core.document_mut().sections[0].paragraphs[1];
        host.control_mask &= !0x800;
        host.has_para_text = false;
        staged.inner.bound_hwpx_body_ids = Some(ids.to_vec());
        let bytes = staged.encode(DocumentFormat::Hwpx).map_err(|_| unsupported)?;
        let reopened = open_document(&bytes).map_err(|_| unsupported)?;
        let actual = reopened.inner.core.document();
        let [saved] = actual.sections.as_slice() else { return Err(unsupported) };
        for (expected, saved) in expected.paragraphs.iter_mut().zip(&saved.paragraphs) {
            expected.line_segs.clone_from(&saved.line_segs);
            expected.layout_only_fill_lines = saved.layout_only_fill_lines;
            expected.hwpx_axis_shift = saved.hwpx_axis_shift;
        }
        if !body_ids_match(saved, ids) || section_model_digest(&expected) != section_model_digest(saved)
            || saved_resources != document_resource_state(actual) || reopened.inner.core.page_count() != 1
            || staged.layout(PageRange(0..1)).map_err(|_| unsupported)? != reopened.layout(PageRange(0..1)).map_err(|_| unsupported)?
        {
            return Err(EditDocumentError::EditFailed);
        }
        Ok(PreparedHwpxTableCut { address, fragment, source_section, staged })
    }

    /// Commits only the same HWPX fragment that was published and reverified.
    pub fn commit_bound_hwpx_table_cut(&mut self, cut: PreparedHwpxTableCut, published: &PlainTableFragment)
        -> Result<TextPosition, EditDocumentError>
    {
        let unsupported = EditDocumentError::UnsupportedContent;
        let [section] = self.inner.core.document().sections.as_slice() else { return Err(unsupported) };
        if self.inner.opened_format != Some(DocumentFormat::Hwpx) || published != &cut.fragment
            || section_model_digest(section) != cut.source_section
            || extract(self, cut.address)? != published.grid || seal(self, cut.address)? != published.seal
        {
            return Err(unsupported);
        }
        let ids = cut.staged.inner.bound_hwpx_body_ids.as_ref().ok_or(unsupported)?.clone();
        self.inner.atomic_edit(|core| {
            core.set_document(cut.staged.inner.core.document().clone());
            Ok(())
        })?;
        self.inner.bound_hwpx_body_ids = Some(ids);
        Ok(TextPosition { paragraph: cut.address.anchor, byte: 0 })
    }

    /// Removes only the table matching the fragment that was published.
    pub fn remove_plain_table_for_cut(&mut self, address: TableAddress, published: &PlainTableFragment)
        -> Result<TextPosition, EditDocumentError>
    {
        if self.inner.opened_format != Some(DocumentFormat::Hwp)
            || published.format != DocumentFormat::Hwp
            || extract(self, address)? != published.grid || seal(self, address)? != published.seal
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let staged = stage_hwp_table_removal(self, address)?;
        self.inner.atomic_edit(|core| {
            core.set_document(staged.inner.core.document().clone());
            Ok(TextPosition { paragraph: address.anchor, byte: 0 })
        })
    }

    /// Inserts a verified fragment into an empty body paragraph of a compatible
    /// document. Validation runs on a scratch model before the live commit.
    pub fn insert_plain_table_fragment(&mut self, at: TextPosition, fragment: &PlainTableFragment)
        -> Result<TableAddress, EditDocumentError>
    {
        if self.inner.opened_format != Some(fragment.format) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let (copy, address) = restore_on_copy(self, at, fragment.format, &fragment.grid)?;
        verify_saved(&copy, address, fragment)?;
        // Publish only the already verified staged model. Existing checkpoint
        // handles stay owned by the live core, as in portable PNG insertion.
        self.inner.atomic_edit(|core| {
            core.set_document(copy.inner.core.document().clone());
            Ok(address)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CellCharacterFormat, DocumentEdit, TablePageBreak, TextRange};
    const WIDTH: PageLength = PageLength(21_500);

    fn g114_table_cut_fixture(format: DocumentFormat) -> (Document, TableAddress) {
        let mut baseline = canonical_blank(format).unwrap();
        let mut at = START;
        for (index, text) in ["앞 문단🙂", "", "뒤 문단"].into_iter().enumerate() {
            baseline.apply(DocumentEdit::ReplaceText {
                range: TextRange { paragraph: at.paragraph, bytes: 0..0 },
                replacement: text,
            }).unwrap();
            if index < 2 {
                at = baseline.apply(DocumentEdit::SplitParagraph {
                    at: TextPosition { paragraph: at.paragraph, byte: text.len() },
                }).unwrap().insertion_end.unwrap();
            }
        }
        let blank = TextPosition { paragraph: BodyParagraph { paragraph: 1, ..FIRST }, byte: 0 };
        let mut source = open_document(&baseline.encode(format).unwrap()).unwrap();
        let table = source.insert_table_with_width(blank, 2, 2, WIDTH).unwrap().table;
        for (slot, text) in SLOTS.into_iter().zip(["한🙂", "둘", "셋", "넷"]) {
            source.replace_cell_text(CellTextRange {
                paragraph: cell(table, slot), bytes: 0..0,
            }, text).unwrap();
        }
        (source, table)
    }

    #[test]
    fn g114_hwpx_table_cut_preserves_early_explicit_paragraph_reference_in_scratch() {
        check_hwpx_table_cut_reference("앞 문단🙂", true);
    }

    /// HWPX saving keeps each body paragraph's stored `p@id` (engine patch `-vu`, as Hangul's
    /// outline links need), so a paragraph after the removed table keeps its ID too.
    #[test]
    fn g114_hwpx_table_cut_keeps_later_explicit_paragraph_reference_in_scratch() {
        check_hwpx_table_cut_reference("뒤 문단", true);
    }

    fn check_hwpx_table_cut_reference(text: &str, same_id: bool) {
        use ::rhwp::model::document::Document as EngineModel;
        // The synthetic extension explicitly references XML p@id, unlike the
        // standard settings.xml caret, whose paraIDRef is a body-list ordinal.
        const PART: &str = "Scripts/g114-paragraph-reference.xml";
        let format = DocumentFormat::Hwpx;
        let paragraphs = |model: &EngineModel| {
            model.sections[0].paragraphs.iter().map(|paragraph| {
                let raw_id = paragraph.raw_header_extra[6..10].try_into().unwrap();
                (u32::from_le_bytes(raw_id), paragraph.text.clone())
            }).collect::<Vec<_>>()
        };
        let id_of = |body: &[(u32, String)]| {
            let ids: Vec<_> = body.iter().filter_map(|(id, value)| (value == text).then_some(*id)).collect();
            let [id] = ids.as_slice() else { panic!("expected one explicit reference target") };
            *id
        };
        let (seed, table) = g114_table_cut_fixture(format);
        let mut seed = open_document(&seed.encode(format).unwrap()).unwrap();
        let id = id_of(&paragraphs(seed.inner.core.document()));
        let reference = format!(r#"<g:reference xmlns:g="urn:jueony:test:g114" paragraphId="{id}"/>"#).into_bytes();
        seed.inner.core.document_mut().hwpx_aux_entries.push((PART.to_owned(), reference.clone()));
        let input = seed.encode(format).unwrap();
        let mut source = open_document(&input).unwrap();
        let before = source.encode(format).unwrap();
        let before_model = source.inner.core.document();
        let before_paragraphs = paragraphs(before_model);
        assert_eq!(id_of(&before_paragraphs), id);
        assert_eq!(before_paragraphs.iter().filter(|(value, _)| *value == id).count(), 1);
        assert_eq!(before_model.hwpx_aux_entry(PART), Some(reference.as_slice()));
        let fragment = source.extract_plain_table_fragment(table).unwrap();
        assert!(source.prepare_plain_table_cut(table).is_err());
        assert!(source.remove_plain_table_for_cut(table, &fragment).is_err());
        assert_eq!(source.encode(format).unwrap(), before);

        let mut scratch = open_document(&input).unwrap();
        scratch.inner.core.delete_table_control_native(
            table.anchor.section, table.anchor.paragraph, table.control,
        ).unwrap();
        scratch.inner.core.document_mut().sections[0].paragraphs[table.anchor.paragraph]
            .control_mask &= !0x800;
        let reopened = open_document(&scratch.encode(format).unwrap()).unwrap();
        let after_model = reopened.inner.core.document();
        let after_paragraphs = paragraphs(after_model);
        assert_eq!(after_model.hwpx_aux_entry(PART), Some(reference.as_slice()));
        assert_eq!(after_paragraphs.iter().map(|(_, text)| text).collect::<Vec<_>>(),
            before_paragraphs.iter().map(|(_, text)| text).collect::<Vec<_>>());
        assert!(reopened.tables_in_paragraph(table.anchor).unwrap().is_empty());
        let new_id = id_of(&after_paragraphs);
        let resolves = after_paragraphs.iter().filter(|(value, _)| *value == id).collect::<Vec<_>>();
        if same_id {
            assert_eq!(new_id, id);
            assert_eq!(resolves.len(), 1);
            assert_eq!(resolves[0].1, text);
        } else {
            assert_ne!(new_id, id);
            assert!(resolves.iter().all(|(_, value)| value != text));
        }
        println!("explicit XML paragraph reference {id} -> {new_id}; preserved target={same_id}");
        assert_eq!(source.encode(format).unwrap(), before);
    }

    #[test]
    fn g114_native_table_removal_preservation_probe() {
        use crate::rhwp::preservation::{copy_section_model, document_resource_state, other_section_state};
        use ::rhwp::model::raw_provenance::section_model_digest;

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let (source, table) = g114_table_cut_fixture(format);
            let blank = TextPosition { paragraph: table.anchor, byte: 0 };
            let source_bytes = source.encode(format).unwrap();
            let source = open_document(&source_bytes).unwrap();
            let fragment = source.extract_plain_table_fragment(table).unwrap();
            let mut checked = open_document(&source_bytes).unwrap();
            let before_checked = checked.encode(format).unwrap();
            if format == DocumentFormat::Hwp {
                assert_eq!(checked.prepare_plain_table_cut(table), Ok(fragment.clone()));
                let mut stale = fragment.clone();
                stale.seal = [0; 32];
                assert!(checked.remove_plain_table_for_cut(table, &stale).is_err());
                assert_eq!(checked.encode(format).unwrap(), before_checked);
                let checkpoint = checked.checkpoint().unwrap();
                assert_eq!(checked.remove_plain_table_for_cut(table, &fragment), Ok(blank));
                let removed = checked.encode(format).unwrap();
                assert!(open_document(&removed).unwrap().tables_in_paragraph(blank.paragraph).unwrap().is_empty());
                assert!(checked.remove_plain_table_for_cut(table, &fragment).is_err());
                assert_eq!(checked.encode(format).unwrap(), removed);
                checked.restore_checkpoint(&checkpoint).unwrap();
                assert_eq!(checked.encode(format).unwrap(), before_checked);
            } else {
                assert!(checked.prepare_plain_table_cut(table).is_err());
                assert!(checked.remove_plain_table_for_cut(table, &fragment).is_err());
                assert_eq!(checked.encode(format).unwrap(), before_checked);
            }
            let mut scratch = open_document(&source_bytes).unwrap();
            scratch.inner.core.delete_table_control_native(
                table.anchor.section, table.anchor.paragraph, table.control,
            ).unwrap();
            // Match the typed host-mask repair already used by table-to-text.
            scratch.inner.core.document_mut().sections[0].paragraphs[table.anchor.paragraph]
                .control_mask &= !0x800;
            let reopened = open_document(&scratch.encode(format).unwrap()).unwrap();
            let actual = reopened.inner.core.document();
            let before = source.inner.core.document();
            let mut expected = copy_section_model(&before.sections[0]);
            let host = &mut expected.paragraphs[table.anchor.paragraph];
            host.controls.remove(table.control);
            if table.control < host.ctrl_data_records.len() { host.ctrl_data_records.remove(table.control); }
            host.char_count -= 8;
            host.control_mask &= !0x800;
            // A host with neither text nor controls no longer has a text record.
            host.has_para_text = false;
            for (expected, actual) in expected.paragraphs.iter_mut().zip(&actual.sections[0].paragraphs) {
                expected.line_segs.clone_from(&actual.line_segs);
                expected.layout_only_fill_lines = actual.layout_only_fill_lines;
                expected.hwpx_axis_shift = actual.hwpx_axis_shift;
            }
            assert!(reopened.tables_in_paragraph(blank.paragraph).unwrap().is_empty());
            assert_eq!(reopened.paragraph_text(FIRST), Ok("앞 문단🙂"));
            assert_eq!(reopened.paragraph_text(blank.paragraph), Ok(""));
            let texts = |section: &::rhwp::model::document::Section| {
                section.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect::<Vec<_>>()
            };
            assert_eq!(texts(&actual.sections[0]), texts(&before.sections[0]));
            assert!(texts(&actual.sections[0]).iter().any(|text| text == "뒤 문단"));
            assert!(other_section_state(actual, 0) == other_section_state(before, 0));
            assert!(document_resource_state(actual) == document_resource_state(before));
            assert_eq!(source.extract_plain_table_fragment(table), Ok(fragment));
            let mut changed_fields = Vec::new();
            for (index, (before, after)) in expected.paragraphs.iter().zip(&actual.sections[0].paragraphs).enumerate() {
                let before = serde_json::to_value(before).unwrap();
                let after = serde_json::to_value(after).unwrap();
                for (key, value) in before.as_object().unwrap() {
                    if after.get(key) != Some(value) {
                        changed_fields.push((index, key.clone()));
                    }
                }
            }
            let matches = section_model_digest(&actual.sections[0]) == section_model_digest(&expected);
            println!("{format:?}: section matches={matches}, changed fields={changed_fields:?}");
            // HWPX keeps the stored paragraph IDs now (engine patch `-vu`), as HWP always did.
            assert!(matches, "{format:?}: {changed_fields:?}");
        }
    }

    #[test]
    fn g114_typed_table_fragment_rebuilds_into_a_separate_blank_paragraph() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let blank = new_document(NewDocument::default()).unwrap();
            let mut source = open_document(&blank.encode(format).unwrap()).unwrap();
            let table = source.insert_table_with_width(START, 2, 2, WIDTH).unwrap().table;
            for (slot, text) in SLOTS.into_iter().zip(["한🙂", "둘", "셋", "넷"]) {
                source.replace_cell_text(CellTextRange { paragraph: cell(table, slot), bytes: 0..0 }, text).unwrap();
            }
            let (width, height) = source.table_cell_size(table, (0, 0)).unwrap();
            source.set_table_cell_size(table, (0, 0), (width, PageLength(height.0 + 300))).unwrap();
            source.set_cell_alignment(cell(table, (0, 0)), ParagraphAlignment::Center).unwrap();
            source.set_cell_vertical_alignment(cell(table, (0, 0)), CellVerticalAlignment::Bottom).unwrap();
            source.set_cell_bold(cell(table, (0, 0)), true).unwrap();
            source.set_cell_fill(cell(table, (1, 1)), Some([31, 76, 122])).unwrap();
            let source_bytes = source.encode(format).unwrap();
            let source = open_document(&source_bytes).unwrap();
            let fragment = source.extract_plain_table_fragment(table).unwrap();
            let wire = fragment.encode_clipboard().unwrap();
            assert_eq!(PlainTableFragment::decode_clipboard(&wire), Ok(fragment.clone()));
            assert!(PlainTableFragment::decode_clipboard(&vec![0; PlainTableFragment::MAX_WIRE_BYTES + 1]).is_err());
            let mut invalid = serde_json::from_slice::<Value>(&wire).unwrap();
            invalid["extra"] = serde_json::json!(true);
            assert!(PlainTableFragment::decode_clipboard(&serde_json::to_vec(&invalid).unwrap()).is_err());
            let mut forged = fragment.clone();
            forged.seal = [0; 32];
            let forged = PlainTableFragment::decode_clipboard(&forged.encode_clipboard().unwrap()).unwrap();

            let mut destination = new_document(NewDocument::default()).unwrap();
            destination.apply(DocumentEdit::ReplaceText {
                range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: "이웃 원문",
            }).unwrap();
            let at = destination.apply(DocumentEdit::SplitParagraph {
                at: TextPosition { paragraph: FIRST, byte: "이웃 원문".len() },
            }).unwrap().insertion_end.unwrap();
            let baseline = destination.encode(format).unwrap();
            let mut destination = open_document(&baseline).unwrap();
            let baseline = destination.encode(format).unwrap();
            let identity = destination.inner.page_hide_identity.clone();
            let checkpoint = destination.checkpoint().unwrap();
            assert!(destination.insert_plain_table_fragment(at, &forged).is_err());
            assert!(destination.encode(format).unwrap() == baseline);
            let address = destination.insert_plain_table_fragment(at, &fragment).unwrap();
            let added = destination.encode(format).unwrap();
            let reopened = open_document(&added).unwrap();
            assert_eq!(extract(&reopened, address), Ok(fragment.grid.clone()));
            destination.restore_checkpoint(&checkpoint).unwrap();
            assert!(destination.encode(format).unwrap() == baseline, "{format:?}: destination bytes changed");
            assert_eq!(reopened.paragraph_text(FIRST), Ok("이웃 원문"));
            assert_eq!(reopened.cell_fill(cell(address, (1, 1))), Ok(Some([31, 76, 122])));
            assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages[0].cell_backgrounds.len(), 1);
            let dimensions = |document: &Document, address| {
                document.layout(PageRange(0..1)).unwrap().pages[0].table_cells.iter()
                    .filter(|cell| cell.table == address)
                    .map(|cell| (cell.row, cell.column, cell.bounds.width, cell.bounds.height)).collect::<Vec<_>>()
            };
            assert_eq!(dimensions(&source, table), dimensions(&reopened, address));
            println!("{format:?}: matching typed cells, complete modeled table, resource definitions and four projected cell bounds.");

            let mut invalid = fragment.grid.clone();
            invalid.version = V1 + 1;
            assert!(restore_on_copy(&destination, at, format, &invalid).is_err());
            invalid.version = V1;
            invalid.cells[0].text = "가".repeat(256);
            assert!(restore_on_copy(&destination, at, format, &invalid).is_err());
            assert!(destination.insert_plain_table_fragment(START, &fragment).is_err());
            assert!(destination.encode(format).unwrap() == baseline, "{format:?}: destination bytes changed");
            assert_eq!(extract(&source, table), Ok(fragment.grid.clone()));
            let mut merged = open_document(&source_bytes).unwrap();
            merged.merge_table_cells(table, (1, 0), (1, 1)).unwrap();
            assert!(extract(&merged, table).is_err());
            let mut guarded = open_document(&source_bytes).unwrap();
            let mut model = guarded.inner.core.document().clone();
            let ::rhwp::model::control::Control::Table(held) =
                &mut model.sections[table.anchor.section].paragraphs[table.anchor.paragraph].controls[table.control]
            else { panic!("table fixture") };
            held.common.locked = true;
            guarded.inner.core.set_document(model);
            assert!(matches!(guarded.extract_plain_table_fragment(table), Err(EditDocumentError::UnsupportedContent)));
            let mut mixed = open_document(&source_bytes).unwrap();
            let mut model = mixed.inner.core.document().clone();
            let ::rhwp::model::control::Control::Table(held) =
                &mut model.sections[table.anchor.section].paragraphs[table.anchor.paragraph].controls[table.control]
            else { panic!("table fixture") };
            let alternative = held.cells[1].paragraphs[0].char_shapes[0].char_shape_id;
            let mut change = held.cells[0].paragraphs[0].char_shapes[0].clone();
            assert_ne!(change.char_shape_id, alternative);
            change.start_pos = 1;
            change.char_shape_id = alternative;
            held.cells[0].paragraphs[0].char_shapes.push(change);
            mixed.inner.core.set_document(model);
            assert!(matches!(mixed.extract_plain_table_fragment(table), Err(EditDocumentError::UnsupportedContent)));
            // A new table splits at a page edge with 제목 줄 반복 like Hangul's and copies; a
            // title row would be lost, and a table that does not split would lose that.
            assert!(extract(&open_document(&source_bytes).unwrap(), table).is_ok());
            let mut pagination = open_document(&source_bytes).unwrap();
            pagination.set_table_pagination(table, crate::TablePagination {
                page_break: TablePageBreak::Row, header_rows: 1, repeat_header: true,
            }).unwrap();
            assert!(extract(&pagination, table).is_err());
            let mut unsplit = open_document(&source_bytes).unwrap();
            unsplit.set_table_pagination(table, crate::TablePagination {
                page_break: TablePageBreak::None, header_rows: 0, repeat_header: false,
            }).unwrap();
            assert!(matches!(unsplit.extract_plain_table_fragment(table), Err(EditDocumentError::UnsupportedContent)));
            let mut unsupported = open_document(&source_bytes).unwrap();
            unsupported.set_cell_character_format(cell(table, (0, 1)), CellCharacterFormat::TextColor([22, 45, 79])).unwrap();
            let unsupported = open_document(&unsupported.encode(format).unwrap()).unwrap();
            assert!(matches!(unsupported.extract_plain_table_fragment(table), Err(EditDocumentError::UnsupportedContent)));
            assert!(destination.encode(format).unwrap() == baseline, "{format:?}: destination bytes changed");
            assert_eq!(source.encode(format).unwrap(), open_document(&source_bytes).unwrap().encode(format).unwrap());
            let mut incompatible = open_document(&baseline).unwrap();
            incompatible.set_body_font_size(TextRange { paragraph: FIRST, bytes: 0.."이웃".len() }, 1700).unwrap();
            let incompatible_bytes = incompatible.encode(format).unwrap();
            assert!(incompatible.insert_plain_table_fragment(at, &fragment).is_err());
            assert!(incompatible.encode(format).unwrap() == incompatible_bytes);
            assert!(destination.insert_plain_table_fragment(TextPosition {
                paragraph: BodyParagraph { paragraph: 200, ..FIRST }, byte: 0,
            }, &fragment).is_err());
            assert!(destination.encode(format).unwrap() == baseline);
            assert!(std::sync::Arc::ptr_eq(&identity, &destination.inner.page_hide_identity));
            destination.restore_checkpoint(&checkpoint).unwrap();
            assert!(destination.encode(format).unwrap() == baseline);
            println!("{format:?}: malformed/occupied/merged/locked/mixed/paginated/unknown style and incompatible resources rejected; checkpoint preserved.");
        }
    }

}
