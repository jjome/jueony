//! 문자열을 표로. Hangul 2024 (private COM instance, 12-13) splits each selected paragraph into
//! the cells of one row by the chosen 분리 방법, pads short rows with empty cells, and puts the
//! table in the first selected paragraph with no empty paragraph after it. That paragraph takes
//! 바탕글 (style 0, paraPrIDRef 0, charPrIDRef 0) whatever the text's style; the cells keep each
//! paragraph's own style and shapes. The table is the one 표 만들기 makes (cells of 282, CENTER),
//! saved with `numberingType="TABLE"`, `pageBreak="CELL"`, `repeatHeader="1"`,
//! `flowWithText="1"` and `horzRelTo="COLUMN"`.
//!
//! A block may start or end inside a paragraph (12-14): the text before it stays in its
//! paragraph, which keeps its own style and shapes and holds the table after that text, and the
//! text after the block follows the table in the same paragraph with its own character shapes.
//! A cell keeps every character shape run of its text. 선 그리기 문자 makes the table of a
//! Hangul 97 box drawn with ─│┌┐└┘├┤┬┴┼, one cell paragraph per text line of a box row, and
//! leaves the box's other lines as empty paragraphs.
use ::rhwp::document_core::{DocumentCore, TableColumnWidths, TableCreationOptions};
use ::rhwp::model::page::ColumnDirection;
use ::rhwp::model::paragraph::{CharShapeRef, Paragraph};
use ::rhwp::model::shape::{HorzRelTo, ObjectNumberingType};
use ::rhwp::model::table::Table;

use super::{
    body_paragraph, body_table, editable_paragraph, has_unmapped_annotations, preservation, replace_body_scalars,
    require_body_text, ColumnBreakType, Control, EngineDocument,
};
use crate::{AppliedEdit, BodyParagraph, CellParagraph, CellTextRange, EditDocumentError, TableAddress, TableDelimiter, TextPosition};

/// The most columns a table has (the engine's 표 만들기 bound).
const MAX_COLUMNS: usize = 256;
/// A new table's left and right outer margins (283 each), in HWPUNIT.
const OUTER_MARGINS: u32 = 283 * 2;

/// One cell paragraph's text with its character shape runs (character index in the text, shape).
struct CellText {
    text: String,
    runs: Vec<(usize, u32)>,
    para_shape: u16,
    style: u8,
}

/// One selected paragraph: the characters of the block in it and its cells.
struct Row {
    from: usize,
    scalars: usize,
    cells: Vec<CellText>,
}

/// The character shape of a paragraph's character `index` (or of its end).
fn shape_at(paragraph: &Paragraph, index: usize) -> u32 {
    let position = paragraph.char_offsets.get(index).copied().unwrap_or(u32::MAX);
    paragraph.char_shapes.iter().take_while(|shape| shape.start_pos <= position).last()
        .or(paragraph.char_shapes.first()).map_or(0, |shape| shape.char_shape_id)
}

/// The text of `count` characters of `paragraph` from character `from`, with their shape runs.
fn cell_text(paragraph: &Paragraph, from: usize, count: usize) -> CellText {
    let text: String = paragraph.text.chars().skip(from).take(count).collect();
    let mut runs = vec![(0, shape_at(paragraph, from))];
    for index in from + 1..from + count {
        let shape = shape_at(paragraph, index);
        if runs.last().is_some_and(|run| run.1 != shape) {
            runs.push((index - from, shape));
        }
    }
    CellText { text, runs, para_shape: paragraph.para_shape_id, style: paragraph.style_id }
}

/// A paragraph 문자열을 표로 can take text from: plain text with tabs, no field or numbering
/// restart, and (unless it is the first, which may hold the section's definitions) no objects
/// or breaks.
fn convertible(source: &Paragraph, first: bool) -> bool {
    !has_unmapped_annotations(source) && source.text.len() <= 4096
        && !source.text.chars().any(|ch| (ch.is_control() && ch != '\t') || ch == '\u{fffc}')
        && source.char_offsets.len() == source.text.chars().count()
        && source.numbering_restart.is_none()
        && (first || source.controls.is_empty() && source.column_type == ColumnBreakType::None && source.raw_break_type == 0)
}

/// Whether a paragraph holds only the section's own definitions (or nothing) as objects.
fn only_definitions(paragraph: &Paragraph) -> bool {
    paragraph.controls.iter().all(|control| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_)))
}

/// The paragraph `index` of cell `cell` of the table at `table`.
fn cell_paragraph_mut(core: &mut DocumentCore, table: TableAddress, cell: usize, index: usize) -> Option<&mut Paragraph> {
    let host = core.document_mut().sections.get_mut(table.anchor.section)?.paragraphs.get_mut(table.anchor.paragraph)?;
    let Some(Control::Table(made)) = host.controls.get_mut(table.control) else { return None };
    made.cells.get_mut(cell)?.paragraphs.get_mut(index)
}

/// Gives a cell paragraph its source paragraph's style and shapes before its text is laid out.
fn shape_cell_paragraph(paragraph: &mut Paragraph, text: &CellText) {
    paragraph.para_shape_id = text.para_shape;
    paragraph.style_id = text.style;
    let first = text.runs.first().map_or(0, |run| run.1);
    for shape in &mut paragraph.char_shapes {
        shape.char_shape_id = first;
    }
    if paragraph.char_shapes.is_empty() {
        paragraph.char_shapes.push(CharShapeRef { start_pos: 0, char_shape_id: first });
    }
}

impl EngineDocument {
    /// Writes `text` into the (shaped, empty) paragraph `index` of a new table's cell and gives
    /// its characters their runs' shapes.
    fn fill_cell_paragraph(
        core: &mut DocumentCore, table: TableAddress, columns: u16, cell: usize, index: usize, text: &CellText,
    ) -> Result<(), EditDocumentError> {
        let columns = usize::from(columns);
        let address = CellParagraph { table, row: (cell / columns) as u16, column: (cell % columns) as u16, paragraph: index };
        if text.text.is_empty() {
            // An empty cell is laid out again in its row's shapes, as typing would.
            Self::replace_cell_text_in(core, CellTextRange { paragraph: address, bytes: 0..0 }, " ")?;
            Self::replace_cell_text_in(core, CellTextRange { paragraph: address, bytes: 0..1 }, "")?;
            return Ok(());
        }
        Self::replace_cell_text_in(core, CellTextRange { paragraph: address, bytes: 0..0 }, &text.text)?;
        let count = text.text.chars().count();
        for (position, &(from, shape)) in text.runs.iter().enumerate().skip(1) {
            let to = text.runs.get(position + 1).map_or(count, |next| next.0);
            core.set_char_shape_id_in_cell_native(
                table.anchor.section, table.anchor.paragraph, table.control, cell, index, from, to, shape,
            ).map_err(|_| EditDocumentError::EditFailed)?;
        }
        Ok(())
    }

    /// The checks every 문자열을 표로 makes of the document. Hangul 2024 (12-16) converted in any
    /// section and page of a document and in a body of several columns.
    fn text_table_document_supported(&self, section: usize) -> bool {
        let document = self.core.document();
        let Some(body) = document.sections.get(section) else { return false };
        body.section_def.text_direction == 0
            && preservation::raw_section_can_rebuild(body, &preservation::copy_section_model(body))
            && preservation::doc_info_can_rebuild(document)
    }

    /// The column widths of a 문자열을 표로 table at `at` in a body of several columns: Hangul 2024
    /// (12-16) made the table of a 2-column body (gap 2268) as wide as its column less the table's
    /// outer margins (20126 → 19560), its cells sharing that evenly, in either column. `None` in
    /// one column, where 표 만들기's page-wide table is the one Hangul makes.
    fn text_table_widths(&self, at: TextPosition, columns: u16) -> Result<Option<Vec<u32>>, EditDocumentError> {
        use EditDocumentError::{InvalidTableSize, UnsupportedContent};
        let section = &self.core.document().sections[at.paragraph.section];
        let definition = section.paragraphs.iter().take(at.paragraph.paragraph + 1)
            .flat_map(|paragraph| &paragraph.controls)
            .filter_map(|control| match control { Control::ColumnDef(definition) => Some(definition), _ => None })
            .last();
        let Some(definition) = definition.filter(|definition| definition.column_count > 1) else { return Ok(None) };
        let frames = self.column_widths_under(at.paragraph.section, definition).map_err(|_| UnsupportedContent)?;
        let first = frames.first().ok_or(UnsupportedContent)?.0 .0;
        let width = if frames.iter().all(|frame| frame.0 .0 == first) {
            first
        } else {
            // Columns of their own widths: the one the block starts in (left to right only).
            if definition.direction != ColumnDirection::LeftToRight {
                return Err(UnsupportedContent);
            }
            let setup = self.section_page_setup(at.paragraph.section).map_err(|_| UnsupportedContent)?;
            let x = self.caret_rect(at).map_err(|_| UnsupportedContent)?.x * 75.0;
            let mut left = f64::from(setup.margins.left.0 + setup.margins.gutter.0);
            let mut found = 0;
            for (index, (width, gap)) in frames.iter().enumerate() {
                if x + 75.0 >= left {
                    found = index;
                }
                left += f64::from(width.0 + gap.0);
            }
            // Hangul 2024 (12-16) cut a column kept as a share of 32768 down to whole HWPUNITs
            // for the table: shares 9248/1748/21772 of a 42520 body made tables of 12000 and
            // 28251 (28251.97) less the outer margins.
            if definition.proportional_widths {
                let share = |value: i16| u64::from(value as u16);
                let total: u64 = definition.widths.iter().take(frames.len()).map(|width| share(*width)).sum::<u64>()
                    + definition.gaps.iter().take(frames.len()).map(|gap| share(*gap)).sum::<u64>();
                let body = u64::from(self.column_body_width(at.paragraph.section).map_err(|_| UnsupportedContent)?);
                let width = definition.widths.get(found).map(|width| share(*width)).ok_or(UnsupportedContent)?;
                u32::try_from(width * body / total.max(1)).map_err(|_| UnsupportedContent)?
            } else {
                frames[found].0 .0
            }
        };
        let width = width.checked_sub(OUTER_MARGINS).filter(|width| width / u32::from(columns) > 0).ok_or(InvalidTableSize)?;
        Ok(Some(vec![width / u32::from(columns); usize::from(columns)]))
    }

    /// Clears the whole paragraphs `rows` (holding `scalars` characters each) from `host` on,
    /// makes a `row_count` × `column_count` table in `host` (of `widths`, or page wide) and gives
    /// it Hangul's 문자열을 표로 attributes and 바탕글 to its paragraph. With `join`, the rows are
    /// joined into the host first; otherwise they stay as empty paragraphs. Returns the table's
    /// address.
    fn make_text_table(
        core: &mut DocumentCore, host: BodyParagraph, scalars: &[usize], join: bool, row_count: u16, column_count: u16,
        widths: Option<&[u32]>,
    ) -> Result<TableAddress, EditDocumentError> {
        // The host keeps its break (a section's first paragraph, a page break before it).
        let broken = body_paragraph(core, host).ok_or(EditDocumentError::EditFailed)?.column_type;
        for (offset, count) in scalars.iter().enumerate() {
            let target = BodyParagraph { paragraph: host.paragraph + offset, ..host };
            if *count > 0 {
                replace_body_scalars(core, target, 0..*count, "")?;
            }
            require_body_text(core, target, "")?;
        }
        if join {
            for _ in 1..scalars.len() {
                core.merge_paragraph_native(host.section, host.paragraph + 1).map_err(|_| EditDocumentError::EditFailed)?;
            }
        }
        let paragraph_count = core.document().sections[host.section].paragraphs.len();
        let options = TableCreationOptions {
            column_widths: widths.map(|widths| TableColumnWidths::Absolute(widths.to_vec())),
            ..TableCreationOptions::default()
        };
        core.create_table_with_options_native(host.section, host.paragraph, 0, row_count, column_count, &options)
            .map_err(|_| EditDocumentError::EditFailed)?;
        let paragraph = body_paragraph(core, host).ok_or(EditDocumentError::EditFailed)?;
        let control = paragraph.controls.iter().position(|control| matches!(control, Control::Table(_)))
            .ok_or(EditDocumentError::EditFailed)?;
        let table = TableAddress { anchor: host, control };
        let created = body_table(core, table).ok_or(EditDocumentError::EditFailed)?;
        // Native table insertion leaves a new empty paragraph below the table.
        if (created.row_count, created.col_count) != (row_count, column_count)
            || core.document().sections[host.section].paragraphs.len() != paragraph_count + 1
        {
            return Err(EditDocumentError::EditFailed);
        }
        let (normal_para, normal_char) = core.document().new_cell_shapes();
        {
            let paragraphs = &mut core.document_mut().sections[host.section].paragraphs;
            // The table's paragraph and the empty one about to join it take 바탕글.
            for paragraph in &mut paragraphs[host.paragraph..=host.paragraph + 1] {
                paragraph.para_shape_id = normal_para;
                paragraph.style_id = 0;
                for shape in &mut paragraph.char_shapes {
                    shape.char_shape_id = normal_char;
                }
            }
            let Some(Control::Table(made)) = paragraphs[host.paragraph].controls.get_mut(control) else {
                return Err(EditDocumentError::EditFailed);
            };
            like_hanguls_text_table(made);
        }
        // Hangul adds no paragraph after the table: the next paragraph follows it directly.
        core.merge_paragraph_native(host.section, host.paragraph + 1).map_err(|_| EditDocumentError::EditFailed)?;
        if let Some(paragraph) = core.document_mut().sections[host.section].paragraphs.get_mut(host.paragraph) {
            paragraph.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: normal_char }];
            paragraph.column_type = broken;
        }
        Ok(table)
    }

    pub(super) fn convert_tabular_text(
        &mut self, start: TextPosition, end: TextPosition, delimiter: &TableDelimiter, keep: bool,
    ) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, InvalidTableSize, UnsupportedContent};
        let first = start.paragraph;
        let mut end = end;
        // A block ending at the start of a paragraph ends with the paragraph before it.
        if end.byte == 0 && end.paragraph.section == first.section && end.paragraph.paragraph > first.paragraph {
            let previous = BodyParagraph { paragraph: end.paragraph.paragraph - 1, ..end.paragraph };
            end = TextPosition { paragraph: previous, byte: editable_paragraph(&self.core, previous)?.text.len() };
        }
        let last = end.paragraph;
        if first.section != last.section || first.paragraph > last.paragraph || first == last && start.byte >= end.byte
            || matches!(delimiter, TableDelimiter::Text(text) if !crate::usable_delimiter_text(text))
        {
            return Err(UnsupportedContent);
        }
        let first_source = editable_paragraph(&self.core, first)?;
        let last_source = editable_paragraph(&self.core, last)?;
        if !first_source.text.is_char_boundary(start.byte) || !last_source.text.is_char_boundary(end.byte) {
            return Err(InvalidRange);
        }
        let prefix = start.byte > 0;
        let suffix = end.byte < last_source.text.len();
        if matches!(delimiter, TableDelimiter::LineDrawing) {
            return self.convert_box_drawing(start, end);
        }
        // Text before the block keeps the paragraph's objects; they must lie before the block.
        if !self.text_table_document_supported(first.section) || prefix && !only_definitions(first_source) {
            return Err(UnsupportedContent);
        }
        let mut rows = Vec::new();
        for paragraph in first.paragraph..=last.paragraph {
            let source = editable_paragraph(&self.core, BodyParagraph { paragraph, ..first })?;
            if !convertible(source, paragraph == first.paragraph) {
                return Err(UnsupportedContent);
            }
            let from = if paragraph == first.paragraph { start.byte } else { 0 };
            let to = if paragraph == last.paragraph { end.byte } else { source.text.len() };
            let block = &source.text[from..to];
            let base = source.text[..from].chars().count();
            // Each cell keeps the character shapes of its text (Hangul: "가나다" with a bold
            // "나" became a cell of plain "가", bold "나" and plain "다").
            let cells = delimiter.split_cells(block, keep).into_iter()
                .map(|range| cell_text(source, base + block[..range.start].chars().count(), block[range].chars().count()))
                .collect();
            rows.push(Row { from: base, scalars: block.chars().count(), cells });
        }
        let column_count = rows.iter().map(|row| row.cells.len()).max().ok_or(InvalidTableSize)?;
        if column_count > MAX_COLUMNS || rows.len() > usize::from(u16::MAX) {
            return Err(InvalidTableSize);
        }
        let (row_count, column_count) = (rows.len() as u16, column_count as u16);
        let widths = self.text_table_widths(start, column_count)?;
        let paragraph_count = self.core.document().sections[first.section].paragraphs.len();
        self.atomic_edit(|core| {
            let section = first.section;
            // Split off the text after and before the block so that the block is whole paragraphs.
            if let (true, Some(row)) = (suffix, rows.last()) {
                core.split_paragraph_native(section, last.paragraph, row.from + row.scalars, None).map_err(|_| EditFailed)?;
            }
            let host = BodyParagraph { paragraph: first.paragraph + usize::from(prefix), ..first };
            if prefix {
                core.split_paragraph_native(section, first.paragraph, rows[0].from, None).map_err(|_| EditFailed)?;
            }
            let scalars: Vec<usize> = rows.iter().map(|row| row.scalars).collect();
            let table = Self::make_text_table(core, host, &scalars, true, row_count, column_count, widths.as_deref())?;
            // 표 만들기 gives new cells 바탕글's shapes; 문자열을 표로 keeps each paragraph's own.
            for (row_index, row) in rows.iter().enumerate() {
                for (column, cell) in row.cells.iter().enumerate() {
                    let index = row_index * usize::from(column_count) + column;
                    shape_cell_paragraph(cell_paragraph_mut(core, table, index, 0).ok_or(EditFailed)?, cell);
                    Self::fill_cell_paragraph(core, table, column_count, index, 0, cell)?;
                }
            }
            // The text after the block follows the table; the text before it holds the table.
            if suffix {
                core.merge_paragraph_native(section, host.paragraph + 1).map_err(|_| EditFailed)?;
            }
            if prefix {
                core.merge_paragraph_native(section, host.paragraph).map_err(|_| EditFailed)?;
            }
            if core.document().sections[section].paragraphs.len() != paragraph_count + 1 - rows.len() {
                return Err(UnsupportedContent);
            }
            fit_table_height(core, table_in(core, first)?)
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: Some(start) })
    }
}

impl EngineDocument {
    /// 선 그리기 문자: Hangul 2024 (12-14) turned a box of whole paragraphs, "┌─┬─┐", "│가│나│",
    /// "├─┼─┤", "│다│라│", "└─┴─┘", into a 2 × 2 table in the first paragraph (바탕글) and left the
    /// other four lines as empty paragraphs with their own shapes. The text lines of one box row
    /// became the paragraphs of its cells, spaces kept, each with its line's style and shapes.
    /// It refused a box with merged cells.
    ///
    /// The block may hold more than the box (12-16): Hangul converted the first whole box in it
    /// and left the paragraphs after the box as they were, even those in the block ("앞", box,
    /// "뒤" → table, empty lines, "뒤"; a second box after "중간" stayed text). The paragraphs before
    /// the box lost their text, and the table went where the block starts: text before the block
    /// stayed ("xy앞" from "앞" → "xy" and the table). From each later line up to the box's bottom
    /// it deleted the characters from the edge nearest the block's start (in x) on: with the block
    /// starting after "xy" or in an indented 본문 line, each 5-character box line kept its first one
    /// or two characters (box drawing characters are as wide as Hangul syllables). A block without
    /// a whole box was refused.
    fn convert_box_drawing(&mut self, start: TextPosition, end: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidTableSize, UnsupportedContent};
        let (first, last) = (start.paragraph, end.paragraph);
        if !self.text_table_document_supported(first.section) {
            return Err(UnsupportedContent);
        }
        let mut lines = Vec::new();
        for paragraph in first.paragraph..=last.paragraph {
            lines.push(editable_paragraph(&self.core, BodyParagraph { paragraph, ..first })?);
        }
        let top = lines.iter().position(|line| rule_junctions(&line.text, '┌', '┬', '┐').is_some()).ok_or(UnsupportedContent)?;
        let bottom = top + lines[top..].iter().position(|line| rule_junctions(&line.text, '└', '┴', '┘').is_some())
            .ok_or(UnsupportedContent)?;
        // The box's own lines are whole in the block.
        if top == 0 && start.byte > 0 || bottom == lines.len() - 1 && end.byte < lines[bottom].text.len() {
            return Err(UnsupportedContent);
        }
        let prefix = start.byte > 0;
        if prefix && !only_definitions(lines[0])
            || lines[..=bottom].iter().enumerate().any(|(index, line)| !convertible(line, index == 0))
        {
            return Err(UnsupportedContent);
        }
        let (rows, columns) = box_rows(&lines[top..=bottom]).ok_or(UnsupportedContent)?;
        if columns > MAX_COLUMNS || rows.len() > usize::from(u16::MAX) {
            return Err(InvalidTableSize);
        }
        // Where each later line up to the box's bottom loses its text: the caret moving down from
        // the block's start lands at the nearest character edge, so the first character whose
        // middle lies right of the start goes. Hangul 2024 (12-16) kept "┌" of a box line under a
        // block starting after "xy" (1090 wide, box characters 1000) and "┌─" under one starting
        // in 본문 (1500 in).
        let left = self.caret_rect(start).map_err(|_| UnsupportedContent)?.x + 0.01;
        let mut cuts = Vec::new();
        for (offset, line) in lines[1..=bottom].iter().enumerate() {
            let paragraph = BodyParagraph { paragraph: first.paragraph + 1 + offset, ..first };
            let count = line.text.chars().count();
            let x_at = |byte| self.caret_rect(TextPosition { paragraph, byte }).map(|rect| rect.x).map_err(|_| UnsupportedContent);
            let mut cut = count;
            for (index, (byte, ch)) in line.text.char_indices().enumerate() {
                if (x_at(byte)? + x_at(byte + ch.len_utf8())?) / 2.0 > left {
                    cut = index;
                    break;
                }
            }
            cuts.push((cut, count));
        }
        let before = lines[0].text[..start.byte].chars().count();
        let host_scalars = lines[0].text.chars().count() - before;
        let widths = self.text_table_widths(start, columns as u16)?;
        let paragraph_count = self.core.document().sections[first.section].paragraphs.len();
        self.atomic_edit(|core| {
            let section = first.section;
            for (offset, &(cut, count)) in cuts.iter().enumerate() {
                if cut < count {
                    replace_body_scalars(core, BodyParagraph { paragraph: first.paragraph + 1 + offset, ..first }, cut..count, "")?;
                }
            }
            let host = BodyParagraph { paragraph: first.paragraph + usize::from(prefix), ..first };
            if prefix {
                core.split_paragraph_native(section, first.paragraph, before, None).map_err(|_| EditFailed)?;
            }
            let table = Self::make_text_table(core, host, &[host_scalars], false, rows.len() as u16, columns as u16, widths.as_deref())?;
            for (row_index, row) in rows.iter().enumerate() {
                for column in 0..columns {
                    let index = row_index * columns + column;
                    for (line, cells) in row.iter().enumerate() {
                        if line > 0 {
                            let previous = row[line - 1][column].text.chars().count();
                            core.split_paragraph_in_cell_native(section, host.paragraph, table.control, index, line - 1, previous, None)
                                .map_err(|_| EditFailed)?;
                        }
                        shape_cell_paragraph(cell_paragraph_mut(core, table, index, line).ok_or(EditFailed)?, &cells[column]);
                        Self::fill_cell_paragraph(core, table, columns as u16, index, line, &cells[column])?;
                    }
                }
            }
            // The text before the block holds the table.
            if prefix {
                core.merge_paragraph_native(section, host.paragraph).map_err(|_| EditFailed)?;
            }
            if core.document().sections[section].paragraphs.len() != paragraph_count {
                return Err(UnsupportedContent);
            }
            fit_table_height(core, table_in(core, first)?)
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: Some(start) })
    }
}

/// Whether `line` is a box rule: `left`, then only `─` and `junction`, then `right`.
fn rule_junctions(line: &str, left: char, junction: char, right: char) -> Option<usize> {
    let inner = line.strip_prefix(left)?.strip_suffix(right)?;
    inner.chars().all(|ch| ch == '─' || ch == junction).then(|| inner.chars().filter(|ch| *ch == junction).count())
}

/// The rows of a Hangul 97 box (each row's text lines, each line's cells) and its column count,
/// or `None` when the lines are not one box of unmerged cells.
fn box_rows(lines: &[&Paragraph]) -> Option<(Vec<Vec<Vec<CellText>>>, usize)> {
    let (top, rest) = lines.split_first()?;
    let (bottom, middle) = rest.split_last()?;
    let columns = rule_junctions(&top.text, '┌', '┬', '┐')? + 1;
    if rule_junctions(&bottom.text, '└', '┴', '┘')? + 1 != columns {
        return None;
    }
    let mut rows = Vec::new();
    let mut row: Vec<Vec<CellText>> = Vec::new();
    for line in middle {
        if let Some(junctions) = rule_junctions(&line.text, '├', '┼', '┤') {
            if junctions + 1 != columns || row.is_empty() {
                return None;
            }
            rows.push(std::mem::take(&mut row));
            continue;
        }
        let bars: Vec<usize> = line.text.chars().enumerate().filter(|(_, ch)| *ch == '│').map(|(index, _)| index).collect();
        let length = line.text.chars().count();
        if bars.len() != columns + 1 || bars.first() != Some(&0) || bars.last() != Some(&(length - 1)) {
            return None;
        }
        row.push(bars.windows(2).map(|pair| cell_text(line, pair[0] + 1, pair[1] - pair[0] - 1)).collect());
    }
    if row.is_empty() {
        return None;
    }
    rows.push(row);
    Some((rows, columns))
}

/// The (only) table in body paragraph `paragraph`, where 문자열을 표로 leaves its new table.
fn table_in(core: &DocumentCore, paragraph: BodyParagraph) -> Result<TableAddress, EditDocumentError> {
    let host = body_paragraph(core, paragraph).ok_or(EditDocumentError::EditFailed)?;
    let control = host.controls.iter().position(|control| matches!(control, Control::Table(_))).ok_or(EditDocumentError::EditFailed)?;
    Ok(TableAddress { anchor: paragraph, control })
}

/// Gives the new table at `table` the height its rows take, as Hangul saves it: each row is as
/// tall as its tallest cell's padding and lines (a box row of two lines made Hangul's 2 × 2 table
/// 2882 + 1282 tall, 12-14). Of a table running over pages Hangul 2024 (12-16) saved the height
/// of the rows on its first page only: 64100 (50 rows of 1282) for 60 or 120 rows from the top
/// of an A4 page, 56408 (44 rows) for 60 rows after five lines.
pub(super) fn fit_table_height(core: &mut DocumentCore, table: TableAddress) -> Result<(), EditDocumentError> {
    let first_page_rows = first_page_rows(core, table);
    let host = core.document_mut().sections.get_mut(table.anchor.section)
        .and_then(|section| section.paragraphs.get_mut(table.anchor.paragraph)).ok_or(EditDocumentError::EditFailed)?;
    let Some(Control::Table(made)) = host.controls.get_mut(table.control) else { return Err(EditDocumentError::EditFailed) };
    let rows = first_page_rows.filter(|&rows| rows > 0).map_or(made.row_count, |rows| rows.min(made.row_count));
    // A row is as tall as its own cells; a cell spanning rows does not make the row it starts
    // on taller (Hangul 2024, 12-17: 60×2 and 90×3 tables over pages with three or ten rows of
    // the first column merged, inside the first page or across its cut, stored 61536 and 56408
    // as the tables without the merge).
    let mut heights = made.get_raw_row_heights();
    heights.resize(usize::from(made.row_count), 0);
    for cell in made.cells.iter().filter(|cell| cell.row_span == 1) {
        if let Some(height) = heights.get_mut(usize::from(cell.row)) {
            *height = (*height).max(cell_laid_out_height(cell));
        }
    }
    let total: u32 = heights[..usize::from(rows)].iter().sum();
    made.common.height = total;
    if let Some(bytes) = made.raw_ctrl_data.get_mut(16..20) {
        bytes.copy_from_slice(&total.to_le_bytes());
    }
    // Hangul writes the line of a paragraph holding only such a table 0 wide (12-16, 60×1 표 만들기);
    // read back with the line as wide as the body, the table was laid out on one page.
    let split = rows < made.row_count;
    if split && host.text.is_empty() {
        for line in &mut host.line_segs {
            line.segment_width = 0;
        }
    }
    Ok(())
}

/// The height a cell is laid out with: its stored height or, when taller, its padding and the
/// lines of its paragraphs (a nested table counts as its paragraph's line).
pub(super) fn cell_laid_out_height(cell: &::rhwp::model::table::Cell) -> u32 {
    let lines: Vec<_> = cell.paragraphs.iter().flat_map(|paragraph| &paragraph.line_segs).collect();
    let content: i32 = lines.iter().map(|line| line.line_height).sum::<i32>()
        + lines.iter().rev().skip(1).map(|line| line.line_spacing).sum::<i32>();
    let height = i32::from(cell.padding.top) + content + i32::from(cell.padding.bottom);
    u32::try_from(height).unwrap_or(0).max(cell.height)
}

/// How many whole rows of the table at `table` its first part holds (the page it starts on, or
/// in columns the column it starts in), as laid out now, or `None` when it cannot be told. A row
/// that goes on in the next part is not whole. Hangul 2024 stores the first part's height in
/// columns too (12-17: 20 rows after 30 lines in two 신문 or 평행 columns → 16666, 13 rows).
fn first_page_rows(core: &mut DocumentCore, table: TableAddress) -> Option<u16> {
    let row_count = match body_table(core, table) { Some(made) => made.row_count, None => return None };
    let pages = core.pages_covering_paragraphs(&[(table.anchor.section, table.anchor.paragraph)])?;
    // The rows of each drawn part on a page, in drawing order (column by column).
    let parts_on = |core: &DocumentCore, page: u32| -> Option<Vec<Vec<u16>>> {
        let tree = core.build_page_render_tree(page).ok()?;
        let mut fragments = Vec::new();
        super::table_pagination::collect_direct_table_nodes(&tree.root, table, &mut fragments);
        // A cell spanning rows over the cut shows on both pages: only cells of one row tell it.
        Some(fragments.into_iter().map(|fragment| {
            let mut rows = Vec::new();
            collect_single_row_cells(fragment, &mut rows);
            rows
        }).filter(|rows| !rows.is_empty()).collect())
    };
    let mut pages = pages.into_iter();
    let (parts, page) = loop {
        let page = pages.next()?;
        let parts = parts_on(core, page)?;
        if !parts.is_empty() {
            break (parts, page);
        }
    };
    let last = *parts[0].iter().max()?;
    if last + 1 >= row_count {
        return Some(row_count);
    }
    // A row cut at the part's end shows again in the next part.
    let next = match parts.get(1) {
        Some(rows) => rows.clone(),
        None if page + 1 < core.page_count() => parts_on(core, page + 1)?.into_iter().next().unwrap_or_default(),
        None => Vec::new(),
    };
    Some(if next.contains(&last) { last } else { last + 1 })
}

/// Whether the table at `table` is laid out on two or more pages with every row painted, each
/// page going on from the row the page before ended with (or cut at its bottom).
pub(super) fn laid_out_over_pages(core: &DocumentCore, table: TableAddress) -> bool {
    let Some(row_count) = body_table(core, table).map(|made| made.row_count) else { return false };
    let mut next = 0u16;
    let mut pages = 0;
    for page in 0..core.page_count() {
        let Ok(tree) = core.build_page_render_tree(page) else { return false };
        let mut fragments = Vec::new();
        super::table_pagination::collect_direct_table_nodes(&tree.root, table, &mut fragments);
        let mut rows = Vec::new();
        for fragment in fragments {
            collect_cell_rows(fragment, &mut rows);
        }
        let (Some(&first), Some(&last)) = (rows.iter().min(), rows.iter().max()) else { continue };
        if !(first == next || first + 1 == next) || last < first {
            return false;
        }
        pages += 1;
        next = last + 1;
    }
    pages >= 2 && next == row_count
}

/// The rows of the cells under a table's render node, not those of tables nested in them.
fn collect_cell_rows(node: &super::RenderNode, rows: &mut Vec<u16>) {
    for child in &node.children {
        match &child.node_type {
            super::RenderNodeType::TableCell(cell) => rows.push(cell.row),
            super::RenderNodeType::Table(_) => {}
            _ => collect_cell_rows(child, rows),
        }
    }
}

/// The rows of the cells under a table's render node that span one row only, or of all its
/// cells when none does.
fn collect_single_row_cells(node: &super::RenderNode, rows: &mut Vec<u16>) {
    fn walk(node: &super::RenderNode, rows: &mut Vec<u16>) {
        for child in &node.children {
            match &child.node_type {
                super::RenderNodeType::TableCell(cell) if cell.row_span <= 1 => rows.push(cell.row),
                super::RenderNodeType::TableCell(_) | super::RenderNodeType::Table(_) => {}
                _ => walk(child, rows),
            }
        }
    }
    let before = rows.len();
    walk(node, rows);
    if rows.len() == before {
        collect_cell_rows(node, rows);
    }
}

/// The table attributes Hangul 2024 saves on a table 문자열을 표로 made: numbered as a table,
/// placed from the column, kept in the page, and split at the page edge repeating title rows.
fn like_hanguls_text_table(table: &mut Table) {
    super::table_creation::split_at_page_edge_like_hangul(table);
    table.common.numbering_type = ObjectNumberingType::Table;
    table.common.horz_rel_to = HorzRelTo::Column;
    table.common.flow_with_text = true;
    // HWP object attributes: bits 8-9 horizontal base (2 = column), bit 13 keep in page, bits
    // 26-28 numbering kind (2 = table). The HWP writer reuses the control's stored first four bytes.
    let attr = (table.common.attr & !(0x03 << 8) & !(0x07 << 26)) | (2 << 8) | (1 << 13) | (2 << 26);
    table.common.attr = attr;
    table.attr = attr;
    if let Some(flags) = table.raw_ctrl_data.get_mut(0..4) {
        flags.copy_from_slice(&attr.to_le_bytes());
    }
}

/// Gives a table that 표 만들기, 줄 추가 or 표 붙이기 left running over pages the height Hangul 2024 saves for it,
/// that of its rows on the first page (12-16: 64100 for 60 rows from the top of a page, 56408
/// for 90 rows after five lines). Since 12-17 (engine patch `-zzi`) a table after text read back
/// with that height keeps its last first-page row whole, in HWP as in HWPX, so it is stored
/// wherever the table starts; also with cells spanning rows, whose rows count as the rest
/// (Hangul 12-17: 61536 and 56408 with or without a merge, inside the first page or over its cut).
pub(super) fn fit_split_table_height(core: &mut DocumentCore, table: TableAddress) -> Result<(), EditDocumentError> {
    let Some(made) = body_table(core, table) else { return Err(EditDocumentError::EditFailed) };
    let row_count = made.row_count;
    if first_page_rows(core, table).is_none_or(|rows| rows == 0 || rows >= row_count) {
        return Ok(());
    }
    fit_table_height(core, table)
}
