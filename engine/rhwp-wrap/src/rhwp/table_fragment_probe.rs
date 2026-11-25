use super::{body_table, table_rows::{simple_table_anchor, supports_simple_table}};
use crate::{
    BodyParagraph, CellCharacterFormat, CellParagraph, CellTextRange, CellVerticalAlignment, Document, DocumentEdit,
    DocumentFormat, NewDocument, PageLength, PageRange, ParagraphAlignment, TableAddress,
    TablePageBreak, TextPosition, TextRange, new_document, open_document,
};
use serde_json::Value;

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const START: TextPosition = TextPosition { paragraph: FIRST, byte: 0 };
const SLOTS: [(u16, u16); 4] = [(0, 0), (0, 1), (1, 0), (1, 1)];
const WIDTH: PageLength = PageLength(21_500);
const V1: u8 = 1;

// Test-owned, in-memory schema. A future receiver must not deserialize arbitrary
// table models, raw records or document-local resource IDs into this boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Fragment {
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
}

fn cell(table: TableAddress, (row, column): (u16, u16)) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

fn extract(source: &Document, address: TableAddress) -> Result<Fragment, String> {
    let core = &source.inner.core;
    let table = body_table(core, address).ok_or("missing table")?;
    if !simple_table_anchor(core, address) || !supports_simple_table(table)
        || source.flat_source_table_size(address, 4) != Some((2, 2))
    {
        return Err("unsupported source table".into());
    }
    let mut cells = Vec::with_capacity(4);
    for slot in SLOTS {
        let target = cell(address, slot);
        cells.push(PlainCell {
            text: source.cell_paragraph_text(target).map_err(debug)?.into(),
            size: source.table_cell_size(address, slot).map_err(debug)?,
            alignment: source.cell_alignment(target).map_err(debug)?,
            vertical: source.cell_vertical_alignment(target).map_err(debug)?,
            bold: source.cell_bold(target).map_err(debug)?,
        });
    }
    let fragment = Fragment { version: V1, width: PageLength(table.common.width), cells: cells.try_into().unwrap() };
    fragment.validate()?;
    Ok(fragment)
}

impl Fragment {
    fn validate(&self) -> Result<(), String> {
        if self.version != V1 || !(2500..=32_000).contains(&self.width.0)
            || self.cells.iter().any(|cell| cell.text.is_empty() || cell.text.len() > 256
                || cell.text.chars().any(|ch| ch.is_control() || ch == '\u{fffc}')
                || !(1021..=32_000).contains(&cell.size.0.0) || !(100..=10_000).contains(&cell.size.1.0))
            || self.cells[0].size.0 != self.cells[2].size.0 || self.cells[1].size.0 != self.cells[3].size.0
            || self.cells[0].size.1 != self.cells[1].size.1 || self.cells[2].size.1 != self.cells[3].size.1
            || self.cells[0].size.0.0 + self.cells[1].size.0.0 != self.width.0
        {
            return Err("unsupported fragment version, text or geometry".into());
        }
        Ok(())
    }
}

fn restore_on_copy(destination: &Document, at: TextPosition, format: DocumentFormat, fragment: &Fragment)
    -> Result<(Document, TableAddress), String>
{
    fragment.validate()?;
    if at.byte != 0 || !destination.paragraph_text(at.paragraph).map_err(debug)?.is_empty()
        || !destination.tables_in_paragraph(at.paragraph).map_err(debug)?.is_empty()
    {
        return Err("requires a blank target paragraph".into());
    }
    let mut copy = open_document(&destination.encode(format).map_err(debug)?).map_err(debug)?;
    let table = copy.insert_table_with_width(at, 2, 2, fragment.width).map_err(|error| format!("insert: {error:?}"))?.table;
    for (slot, value) in SLOTS.into_iter().zip(&fragment.cells) {
        let paragraph = cell(table, slot);
        copy.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, &value.text).map_err(|error| format!("text {slot:?}: {error:?}"))?;
        if copy.table_cell_size(table, slot).map_err(debug)? != value.size {
            copy.set_table_cell_size(table, slot, value.size).map_err(|error| format!("size {slot:?}: {error:?}"))?;
        }
        if copy.cell_alignment(paragraph).map_err(debug)? != value.alignment {
            copy.set_cell_alignment(paragraph, value.alignment).map_err(|error| format!("alignment {slot:?}: {error:?}"))?;
        }
        copy.set_cell_vertical_alignment(paragraph, value.vertical).map_err(|error| format!("vertical {slot:?}: {error:?}"))?;
        copy.set_cell_bold(paragraph, value.bold).map_err(|error| format!("bold {slot:?}: {error:?}"))?;
    }
    if extract(&copy, table)? != *fragment {
        return Err("restored properties do not match".into());
    }
    Ok((copy, table))
}

fn debug<T: std::fmt::Debug>(error: T) -> String { format!("{error:?}") }

// Read-only comparison of the entire modeled table, independent of the four
// fields in the transport schema. Runtime ownership and physical record bytes
// are intentionally excluded; this probe never writes any raw record.
fn table_model(document: &Document, address: TableAddress) -> Value {
    fn normalize(value: &mut Value) {
        match value {
            Value::Object(fields) => {
                fields.retain(|key, _| !key.starts_with("raw_") && key != "instance_id");
                fields.values_mut().for_each(normalize);
            }
            Value::Array(values) => values.iter_mut().for_each(normalize),
            _ => {}
        }
    }
    let core = &document.inner.core;
    let resources = &core.document().doc_info;
    let mut value = serde_json::json!({
        "table": body_table(core, address).unwrap(),
        "fonts": resources.font_faces,
        "characters": resources.char_shapes,
        "paragraphs": resources.para_shapes,
        "borders": resources.border_fills,
        "styles": resources.styles,
    });
    normalize(&mut value);
    value
}

fn verified_restore(source: &Document, address: TableAddress, destination: &Document,
    target: TextPosition, format: DocumentFormat,
) -> Result<(Document, TableAddress), String> {
    let fragment = extract(source, address)?;
    let (rebuilt, inserted) = restore_on_copy(destination, target, format, &fragment)?;
    let reopened = open_document(&rebuilt.encode(format).map_err(debug)?).map_err(debug)?;
    if extract(&reopened, inserted)? != fragment || table_model(source, address) != table_model(&reopened, inserted) {
        return Err("typed fragment cannot preserve the complete table and resources".into());
    }
    Ok((reopened, inserted))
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
        let source_bytes = source.encode(format).unwrap();
        let source = open_document(&source_bytes).unwrap();
        let fragment = extract(&source, table).unwrap_or_else(|error| panic!("{format:?} extract: {error}"));

        let mut destination = new_document(NewDocument::default()).unwrap();
        destination.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: "이웃 원문",
        }).unwrap();
        let at = destination.apply(DocumentEdit::SplitParagraph {
            at: TextPosition { paragraph: FIRST, byte: "이웃 원문".len() },
        }).unwrap().insertion_end.unwrap();
        let baseline = destination.encode(format).unwrap();
        let (reopened, address) = verified_restore(&source, table, &destination, at, format)
            .unwrap_or_else(|error| panic!("{format:?} restore: {error}"));
        assert_eq!(extract(&reopened, address), Ok(fragment.clone()));
        assert_eq!(reopened.paragraph_text(FIRST), Ok("이웃 원문"));
        let dimensions = |document: &Document, address| {
            document.layout(PageRange(0..1)).unwrap().pages[0].table_cells.iter()
                .filter(|cell| cell.table == address)
                .map(|cell| (cell.row, cell.column, cell.bounds.width, cell.bounds.height)).collect::<Vec<_>>()
        };
        assert_eq!(dimensions(&source, table), dimensions(&reopened, address));
        println!("{format:?}: matching typed cells, complete modeled table, resource definitions and four projected cell bounds.");

        let mut invalid = fragment.clone();
        invalid.version = V1 + 1;
        assert!(restore_on_copy(&destination, at, format, &invalid).is_err());
        invalid.version = V1;
        invalid.cells[0].text = "가".repeat(256);
        assert!(restore_on_copy(&destination, at, format, &invalid).is_err());
        assert!(restore_on_copy(&destination, START, format, &fragment).is_err());
        assert_eq!(destination.encode(format).unwrap(), baseline);
        assert_eq!(extract(&source, table), Ok(fragment));
        let mut merged = open_document(&source_bytes).unwrap();
        merged.merge_table_cells(table, (1, 0), (1, 1)).unwrap();
        assert!(extract(&merged, table).is_err());
        let mut pagination = open_document(&source_bytes).unwrap();
        pagination.set_table_page_break(table, TablePageBreak::Row).unwrap();
        assert!(extract(&pagination, table).is_err());
        let mut unsupported = open_document(&source_bytes).unwrap();
        unsupported.set_cell_character_format(cell(table, (0, 1)), CellCharacterFormat::TextColor([22, 45, 79])).unwrap();
        let unsupported = open_document(&unsupported.encode(format).unwrap()).unwrap();
        let result = verified_restore(&unsupported, table, &destination, at, format);
        assert_eq!(result.err().as_deref(), Some("typed fragment cannot preserve the complete table and resources"));
        assert_eq!(destination.encode(format).unwrap(), baseline);
        assert_eq!(source.encode(format).unwrap(), open_document(&source_bytes).unwrap().encode(format).unwrap());
        println!("{format:?}: invalid version/size/occupied/merged/paginated rejected; unrepresented color discarded before publication.");
    }
}
