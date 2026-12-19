//! 표 나누기 (Ctrl+N,A) as Hangul 2024 does it (12-17, private COM instance, files saved as HWPX):
//! the row of the caret starts a second table in a new paragraph right after the first table's
//! (no empty paragraph between them), both tables keep the first table's properties and width,
//! each stores the height of its laid-out rows, and the cells (merged cells, several paragraphs,
//! nested tables) move unchanged. Hangul splits tables of any size, over pages and in columns;
//! it refuses the first row and a row a cell merged down crosses ("이 자리에서는 표를 나눌 수
//! 없습니다"). Title cells stay in the first table (none is copied to the second); a table with
//! a position offset is refused. A table in a cell splits in `split_nested.rs`.

use super::*;
use crate::{BodyParagraph, DocumentFormat};
use ::rhwp::model::paragraph::Paragraph;

/// The rows a page shows of a table: its index and the first and last row painted there.
type PageRows = (u32, u16, u16);

/// [`EditDocumentError::EditFailed`], telling a test run which check refused the split.
fn failed_at(line: u32) -> EditDocumentError {
    #[cfg(test)]
    eprintln!("split refused at split.rs:{line}");
    #[cfg(not(test))]
    let _ = line;
    EditDocumentError::EditFailed
}

impl EngineDocument {
    pub(super) fn split_table_like_hangul(&mut self, address: TableAddress, row: u16) -> Result<TableAddress, EditDocumentError> {
        // The engine lays a table that does not split at a page edge out right below a table without
        // its top outer margin and reads it back with it (HWP), so such a table keeps the empty
        // paragraph Jueony put between the two tables before 12-17 when that is what reads back alike.
        match self.split_table_once(address, row, false) {
            Err(EditDocumentError::EditFailed) => self.split_table_once(address, row, true),
            result => result,
        }
    }

    fn split_table_once(&mut self, address: TableAddress, row: u16, gap: bool) -> Result<TableAddress, EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};

        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        if row == 0 || row >= table.row_count {
            return Err(InvalidRange);
        }
        let format = match self.opened_format {
            Some(format @ (DocumentFormat::Hwp | DocumentFormat::Hwpx)) => format,
            _ => return Err(UnsupportedContent),
        };
        let model = self.core.document();
        let anchor = address.anchor;
        let section = &model.sections[anchor.section];
        let before = copy_section_model(section);
        if !splits_like_hangul(table, row) || !simple_table_anchor(&self.core, address)
            || !raw_section_can_rebuild(section, &before)
        {
            return Err(UnsupportedContent);
        }
        let heights = laid_out_row_heights(table);
        let sum = |rows: &[u32]| rows.iter().map(|&height| u64::from(height)).sum::<u64>();
        let limit = i32::MAX as u64 / 2;
        let front_height = u32::try_from(sum(&heights[..usize::from(row)])).ok().filter(|&height| u64::from(height) <= limit);
        let rear_height = u32::try_from(sum(&heights[usize::from(row)..])).ok().filter(|&height| u64::from(height) <= limit);
        let (Some(front_height), Some(rear_height)) = (front_height, rear_height) else { return Err(UnsupportedContent) };
        let source = table.clone();
        let resources = document_resource_state(model);
        let neighbors = other_section_state(model, anchor.section);
        let in_columns = section.paragraphs.iter().flat_map(|paragraph| paragraph.controls.iter())
            .any(|control| matches!(control, Control::ColumnDef(def) if def.column_count > 1));
        let shift = if gap { 2 } else { 1 };
        let rear = TableAddress { anchor: BodyParagraph { paragraph: anchor.paragraph + shift, ..anchor }, control: 0 };
        self.atomic_edit(|core| {
            core.split_table_native_with_gap(anchor.section, anchor.paragraph, address.control, row, gap,
                Some((front_height, rear_height))).map_err(|_| failed_at(49))?;
            let model = core.document();
            let after = &model.sections[anchor.section];
            if document_resource_state(model) != resources || other_section_state(model, anchor.section) != neighbors
                || record_digest(&before.section_def) != record_digest(&after.section_def)
                || after.paragraphs.len() != before.paragraphs.len() + shift
            {
                return Err(failed_at(56));
            }
            let between = gap.then(|| &after.paragraphs[anchor.paragraph + 1]);
            if between.is_some_and(|paragraph| !paragraph.text.is_empty() || !paragraph.controls.is_empty() || has_unmapped_annotations(paragraph)) {
                return Err(failed_at(59));
            }
            let rear_host = &after.paragraphs[rear.anchor.paragraph];
            if !rear_host.text.is_empty() || rear_host.controls.len() != 1 || has_unmapped_annotations(rear_host) {
                return Err(failed_at(60));
            }
            for (index, original) in before.paragraphs.iter().enumerate() {
                let mut original = original.clone();
                let mut actual = after.paragraphs[index + if index > anchor.paragraph { shift } else { 0 }].clone();
                if index == anchor.paragraph {
                    original.controls.remove(address.control);
                    actual.controls.remove(address.control);
                    original.line_segs.clone_from(&actual.line_segs);
                    // Its lines are laid out again, on the HWP5 text axis: an HWPX section head read with
                    // the 8-unit axis shift (a table in the first paragraph) drops it with them.
                    original.hwpx_axis_shift = actual.hwpx_axis_shift;
                } else {
                    for (old, new) in original.line_segs.iter_mut().zip(&actual.line_segs) {
                        old.vertical_pos = new.vertical_pos;
                    }
                }
                actual.source_line_seg_vertical_pos.clone_from(&original.source_line_seg_vertical_pos);
                if record_digest(&original) != record_digest(&actual) {
                    return Err(failed_at(76));
                }
            }
            let front = body_table(core, address).ok_or_else(|| failed_at(79))?;
            let back = body_table(core, rear).ok_or_else(|| failed_at(80))?;
            if !moved_as(front, &source, 0, row, front_height, false) || !moved_as(back, &source, row, source.row_count, rear_height, true)
                || back.common.instance_id == source.common.instance_id || front.common.instance_id != source.common.instance_id
            {
                return Err(failed_at(84));
            }
            // Hangul stores a second table that starts a page and runs over it as tall as its rows on that page.
            super::super::text_to_table::fit_split_table_height(core, rear)?;
            // So does it a first table that runs over a page (12-17: 60 rows above row 56 → 64100).
            super::super::text_to_table::fit_split_table_height(core, address)?;
            let mut front_pages = painted_rows(core, address).ok_or_else(|| failed_at(88))?;
            let mut rear_pages = painted_rows(core, rear).ok_or_else(|| failed_at(89))?;
            // A first table not kept in the page (쪽 영역 안으로 제한 off) goes on in the last column
            // of the next page; Hangul 2024 starts the second table at the top of the next column
            // of the first table's page and the paragraphs after it below its frame (12-19: 90 rows
            // after five lines in two columns split above row 46 → the second table at 0, the empty
            // paragraph after it at 58256).
            let flowing_on = in_columns && !source.common.flow_with_text && !source.common.treat_as_char && front_pages.len() > 1;
            if flowing_on {
                place_at_next_column_top(core, rear);
                front_pages = painted_rows(core, address).ok_or_else(|| failed_at(117))?;
                rear_pages = painted_rows(core, rear).ok_or_else(|| failed_at(118))?;
            } else if front_pages.len() > 1 && !source.common.treat_as_char {
                place_after_continued_table(core, rear, &source, &heights, &front_pages);
                front_pages = painted_rows(core, address).ok_or_else(|| failed_at(117))?;
                rear_pages = painted_rows(core, rear).ok_or_else(|| failed_at(118))?;
            } else if front_pages.len() == 1 && !source.common.treat_as_char && !gap {
                // A second table not kept in the page that goes on to another page in columns leaves
                // its later parts to the last column of the next pages, and the paragraphs after it
                // start the next column at its top (Hangul 2024, 12-19: 90 rows after five lines in
                // two columns split above row 20 → the empty paragraph after the tables at 0).
                let rear_flows_on = in_columns && !source.common.flow_with_text && rear_pages.len() > 1;
                let rear_part_end = if rear_flows_on {
                    Some(0)
                } else {
                    (rear_pages.len() > 1).then(|| body_table(core, rear).and_then(|table| last_part_end(table, &heights[usize::from(row)..], &rear_pages))).flatten()
                };
                place_below_front_table(core, address, rear, rear_pages.len() == 1, rear_part_end);
                balance_distributed_end(core, anchor.section, rear.anchor.paragraph, None);
                if format == DocumentFormat::Hwp && (source.page_break == TablePageBreak::None || in_columns) {
                    // An edited HWP section lays a table that does not split at a page edge out one
                    // line spacing less its top outer margin higher right below a table than the
                    // same lines read back (and than Hangul draws them, 12-17); take the section as
                    // it reads back.
                    // So does an edited HWP section in columns lay the tables out apart from where
                    // they are read back (12-18, Hangul's 8×3 tables in two columns).
                    adopt_read_back(core, DocumentFormat::Hwp)?;
                } else if taller_merged_cell(&source) {
                    // The section laid out again after the split draws a cell merged over rows
                    // whose lines are taller than them only as tall as its stored rows (the tables
                    // overlap); read back it is as tall as its lines, as Hangul draws it (12-18).
                    adopt_read_back(core, format)?;
                }
                if in_columns && rear_pages.len() == 1 {
                    if let Some(rest) = continue_low_second_table(core, rear, &heights[usize::from(row)..]) {
                        balance_distributed_end(core, anchor.section, rear.anchor.paragraph, Some(rest));
                    }
                }
                front_pages = painted_rows(core, address).ok_or_else(|| failed_at(121))?;
                rear_pages = painted_rows(core, rear).ok_or_else(|| failed_at(122))?;
            }
            // Hangul writes the line of a paragraph holding only a table that is not 글자처럼 취급 0 wide
            // (12-16/12-17); read back with the line as wide as the body, the engine keeps such a table
            // running over pages on one page.
            if !source.common.treat_as_char {
                let over = [(anchor.paragraph, front_pages.len() > 1), (rear.anchor.paragraph, rear_pages.len() > 1)];
                for host in over.into_iter().filter(|over| over.1).map(|over| over.0) {
                    let paragraph = &mut core.document_mut().sections[anchor.section].paragraphs[host];
                    if paragraph.text.is_empty() {
                        for line in &mut paragraph.line_segs {
                            line.segment_width = 0;
                        }
                    }
                }
            }
            match (front_pages.last(), rear_pages.first()) {
                (Some(last), Some(first)) if last.0 <= first.0 => {}
                (Some(_), Some(first)) if flowing_on && front_pages.first().is_some_and(|start| start.0 <= first.0) => {}
                _ => return Err(failed_at(92)),
            }
            verify_split_round_trip(core, format, [(address, front_pages), (rear, rear_pages)])?;
            Ok(rear)
        })
    }
}

/// The number of title rows `table` repeats on the pages it goes on to: its leading rows whose
/// cells are all title cells, when 제목 줄 자동 반복 is on.
fn repeated_title_rows(table: &Table) -> u16 {
    if !table.repeat_header {
        return 0;
    }
    (0..table.row_count).take_while(|&row| {
        let mut cells = table.cells.iter().filter(|cell| cell.row == row).peekable();
        cells.peek().is_some() && cells.all(|cell| cell.is_header && cell.row_span == 1)
    }).count() as u16
}

/// After a first table that goes on to another page, Hangul 2024 writes the second table's line
/// where the first table's last part ends on that page: its rows there, the title rows it repeats
/// and its outer margins (12-17: 5 rows → 6976, with a repeated title row → 8258). The engine lays
/// the second table out without its top outer margin there until the section is laid out again
/// as it is when read back, which this does.
fn place_after_continued_table(core: &mut DocumentCore, rear: TableAddress, source: &Table, heights: &[u32], front: &[PageRows]) {
    let Some(end) = last_part_end(source, heights, front) else { return };
    let row = source.row_count.saturating_sub(body_table(core, rear).map_or(0, |table| table.row_count));
    let rear_pages = painted_rows(core, rear);
    let mut document = core.document().clone();
    let Some(section) = document.sections.get_mut(rear.anchor.section) else { return };
    let body = ::rhwp::model::page::PageAreas::from_page_def(&section.section_def.page_def).body_area;
    let body_height = i64::from(body.bottom - body.top);
    let Some(paragraph) = section.paragraphs.get_mut(rear.anchor.paragraph) else { return };
    if let (Ok(end), Some(line)) = (i32::try_from(end), paragraph.line_segs.first_mut()) {
        line.vertical_pos = end;
    }
    // Hangul 2024 goes on with the paragraphs after the two tables right below the second one
    // (12-18: after a split above row 56 of a 60-row table, "after 1" at 6976 + 283 + 6410 + 283).
    let rear_end = match (paragraph.controls.first(), paragraph.line_segs.as_slice(), rear_pages.as_deref()) {
        (Some(Control::Table(table)), [line], Some([_])) => Some(frame_end(line, table)),
        (Some(Control::Table(table)), [_], Some(pages)) => last_part_end(table, &heights[usize::from(row).min(heights.len())..], pages),
        _ => None,
    };
    if let Some(rear_end) = rear_end {
        follow_second_table(&mut section.paragraphs, rear.anchor.paragraph, rear_end, body_height);
    }
    core.set_document(document);
}

/// Placed below the first table low in a column, the second table whose frame runs past the body
/// goes on to the next column: Hangul 2024 stores its first part, the rows that fit with its outer
/// margins, and writes the paragraphs after it below its last part (12-18: an 8×3 table at 54400
/// in two columns split above row 4, the second table at 58812 stores 4 of its 5 rows, 5128, and
/// "after" is at 1848 = 283 + 1282 + 283 in two 신문 columns; 배분 columns level the last page
/// after it). The engine lays such a second table out whole in the column, so its stored lines
/// decide (`heights` are its rows' laid-out heights).
fn continue_low_second_table(core: &mut DocumentCore, rear: TableAddress, heights: &[u32]) -> Option<i64> {
    let mut document = core.document().clone();
    let Some(section) = document.sections.get_mut(rear.anchor.section) else { return None };
    let body = ::rhwp::model::page::PageAreas::from_page_def(&section.section_def.page_def).body_area;
    let body_height = i64::from(body.bottom - body.top);
    let Some(paragraph) = section.paragraphs.get_mut(rear.anchor.paragraph) else { return None };
    let (Some(Control::Table(table)), [line]) = (paragraph.controls.first_mut(), paragraph.line_segs.as_slice()) else { return None };
    if table.common.treat_as_char || table.caption.is_some() || heights.len() != usize::from(table.row_count) || repeated_title_rows(table) > 0 {
        return None;
    }
    let margins = i64::from(table.outer_margin_top.max(0)) + i64::from(table.outer_margin_bottom.max(0));
    let room = body_height - i64::from(line.vertical_pos) - margins;
    let mut fitting = 0usize;
    let mut used = 0i64;
    for &height in heights {
        if used + i64::from(height) > room {
            break;
        }
        used += i64::from(height);
        fitting += 1;
    }
    if fitting == 0 || fitting == heights.len() {
        return None;
    }
    let Ok(stored) = u32::try_from(used) else { return None };
    table.common.height = stored;
    if let Some(bytes) = table.raw_ctrl_data.get_mut(16..20) {
        bytes.copy_from_slice(&stored.to_le_bytes());
    }
    let rest: i64 = heights[fitting..].iter().map(|&height| i64::from(height)).sum::<i64>() + margins;
    if rest <= body_height {
        follow_second_table(&mut section.paragraphs, rear.anchor.paragraph, rest, body_height);
    }
    core.set_document(document);
    Some(rest)
}

/// Writes the second table's line at the top of a column (0) and the paragraphs after it from its
/// frame on (see `flowing_on` in [`EngineDocument::split_table_once`]).
fn place_at_next_column_top(core: &mut DocumentCore, rear: TableAddress) {
    let mut document = core.document().clone();
    let Some(section) = document.sections.get_mut(rear.anchor.section) else { return };
    let body = ::rhwp::model::page::PageAreas::from_page_def(&section.section_def.page_def).body_area;
    let body_height = i64::from(body.bottom - body.top);
    let Some(paragraph) = section.paragraphs.get_mut(rear.anchor.paragraph) else { return };
    let (Some(Control::Table(table)), [line]) = (paragraph.controls.first(), paragraph.line_segs.as_mut_slice()) else { return };
    line.vertical_pos = 0;
    let rear_end = frame_end(line, table);
    if rear_end <= body_height {
        follow_second_table(&mut section.paragraphs, rear.anchor.paragraph, rear_end, body_height);
    }
    core.set_document(document);
}

/// Where the last part of a table that runs over pages ends on its page: its rows there, the title
/// rows it repeats and its outer margins (`heights` are its rows' laid-out heights).
fn last_part_end(table: &Table, heights: &[u32], pages: &[PageRows]) -> Option<i64> {
    let &(_, first, last) = pages.last()?;
    let titles = repeated_title_rows(table).min(first);
    let rows: u64 = heights.iter().take(usize::from(last) + 1).skip(usize::from(first)).map(|&height| u64::from(height)).sum::<u64>()
        + heights.iter().take(usize::from(titles)).map(|&height| u64::from(height)).sum::<u64>();
    i64::try_from(rows).ok().map(|rows| rows + i64::from(table.outer_margin_top.max(0)) + i64::from(table.outer_margin_bottom.max(0)))
}

/// The end of the frame of a table that is not 글자처럼 취급, placed at `line`: its outer margins,
/// height and caption below the line's position.
fn frame_end(line: &::rhwp::model::paragraph::LineSeg, table: &Table) -> i64 {
    i64::from(line.vertical_pos) + i64::from(table.outer_margin_top) + i64::from(table.common.height)
        + i64::from(table.outer_margin_bottom) + i64::from(caption_extent(table))
}

/// After a first table that ends on its page, Hangul 2024 writes the second table's line right
/// below the first table's frame, its caption included (12-17/12-18: 1600 + 283 + 3846 + 283 =
/// 6012, also for a table that does not split at a page edge; with a one-line bottom caption
/// 7862), and the paragraphs after the second table from its frame on (12988 below a 6410 table
/// at 6012; 14838 below the captioned split). The engine's split leaves a table that does not
/// split at a page edge one line spacing less its top outer margin lower (6329) and the
/// following lines where its text-line recalculation put them; this writes Hangul's lines and
/// lays the section out again as it is read back. The following lines move only up to the next
/// page or column start (a stored line position that goes back) and only while they stay in the
/// body; after a second table that runs over a page they follow its last part (12-17: 16 rows on
/// page 2 → 21078).
fn place_below_front_table(core: &mut DocumentCore, front: TableAddress, rear: TableAddress, rear_on_one_page: bool, rear_part_end: Option<i64>) {
    let mut document = core.document().clone();
    let Some(section) = document.sections.get_mut(rear.anchor.section) else { return };
    let body = ::rhwp::model::page::PageAreas::from_page_def(&section.section_def.page_def).body_area;
    let body_height = i64::from(body.bottom - body.top);
    let paragraphs = &mut section.paragraphs;
    let end = match (paragraphs.get(front.anchor.paragraph), paragraphs.get(rear.anchor.paragraph)) {
        (Some(host), Some(next)) => match (host.controls.get(front.control), host.line_segs.as_slice(), next.line_segs.len()) {
            (Some(Control::Table(table)), [line], 1) => frame_end(line, table),
            _ => return,
        },
        _ => return,
    };
    let Ok(start) = i32::try_from(end) else { return };
    if end >= body_height {
        return;
    }
    let mut changed = paragraphs[rear.anchor.paragraph].line_segs[0].vertical_pos != start;
    paragraphs[rear.anchor.paragraph].line_segs[0].vertical_pos = start;
    let rear_end = match paragraphs[rear.anchor.paragraph].controls.first() {
        Some(Control::Table(table)) if rear_on_one_page => frame_end(&paragraphs[rear.anchor.paragraph].line_segs[0], table),
        _ => rear_part_end.unwrap_or(i64::MAX),
    };
    changed |= follow_second_table(paragraphs, rear.anchor.paragraph, rear_end, body_height);
    if changed {
        core.set_document(document);
    }
}

/// 배분 다단: Hangul 2024 levels the columns of the page a 배분 section ends on, objects included
/// (12-18: an 8×3 table split above row 4 after three lines in two 배분 columns puts the second
/// table at the top of the second column, 0, and "after" below it at 6976; before the split the
/// whole table stays in the first column and "after" starts the second). A column takes the
/// paragraphs in turn until it is as tall as its share of the page's paragraphs (text lines with
/// their spacing, a table its frame), then the next one starts at 0. This writes those line
/// positions on the section's last page when its section is one 배분 zone of text paragraphs and
/// tables that are not 글자처럼 취급, the page starting with a whole paragraph at or before
/// `rear` and its columns fitting the body. With `continued`, the last part of the second table at
/// `rear` (that tall) starts the last page and the paragraphs after it follow (12-18: its last row,
/// 1848, fills the first column and "after" starts the second at 0). Returns whether a line moved.
fn balance_distributed_end(core: &mut DocumentCore, section: usize, rear: usize, continued: Option<i64>) -> bool {
    use ::rhwp::model::page::ColumnType;
    let mut document = core.document().clone();
    let Some(target) = document.sections.get_mut(section) else { return false };
    let mut definitions = target.paragraphs.iter().flat_map(|paragraph| paragraph.controls.iter())
        .filter_map(|control| match control { Control::ColumnDef(def) => Some(def), _ => None });
    let count = match (definitions.next(), definitions.next()) {
        (Some(def), None) if def.column_type == ColumnType::Distribute && def.column_count > 1 => usize::from(def.column_count),
        _ => return false,
    };
    let body = ::rhwp::model::page::PageAreas::from_page_def(&target.section_def.page_def).body_area;
    let body_height = i64::from(body.bottom - body.top);
    let last_page = core.page_count().saturating_sub(1);
    let paragraphs = &mut target.paragraphs;
    // The first paragraph the last page shows, which must start there.
    let mut on_last = |index: usize| core.pages_covering_paragraphs(&[(section, index)]);
    let first = rear + usize::from(continued.is_some());
    if first >= paragraphs.len() || !on_last(first).is_some_and(|pages| pages == [last_page]) {
        return false;
    }
    let mut start = first;
    while start > 0 && continued.is_none() {
        match on_last(start - 1) {
            Some(pages) if pages == [last_page] => start -= 1,
            Some(pages) if !pages.contains(&last_page) => break,
            _ => return false,
        }
    }
    // Each paragraph's extent: text lines with their spacing, a table its frame.
    let mut extents: Vec<i64> = continued.into_iter().collect();
    for paragraph in &paragraphs[start..] {
        let (Some(first), Some(last)) = (paragraph.line_segs.first(), paragraph.line_segs.last()) else { return false };
        if has_unmapped_annotations(paragraph) || paragraph.column_type != ::rhwp::model::paragraph::ColumnBreakType::None && !extents.is_empty() {
            return false;
        }
        let tables: Vec<&Table> = paragraph.controls.iter().filter_map(|control| match control { Control::Table(table) => Some(&**table), _ => None }).collect();
        let others = paragraph.controls.iter().any(|control| !matches!(control, Control::Table(_) | Control::ColumnDef(_) | Control::SectionDef(_)));
        let extent = match tables.as_slice() {
            [] if !others => i64::from(last.vertical_pos) - i64::from(first.vertical_pos) + i64::from(last.line_height) + i64::from(last.line_spacing),
            [table] if !others && !table.common.treat_as_char && paragraph.text.is_empty() && paragraph.line_segs.len() == 1 => frame_end(first, table) - i64::from(first.vertical_pos),
            _ => return false,
        };
        extents.push(extent);
    }
    let total: i64 = extents.iter().sum();
    let share = (total + count as i64 - 1) / count as i64;
    let mut positions = Vec::with_capacity(extents.len());
    let (mut column, mut height) = (0, 0i64);
    for &extent in &extents {
        if column + 1 < count && height > 0 && height >= share {
            column += 1;
            height = 0;
        }
        positions.push(height);
        height += extent;
        if height > body_height {
            return false;
        }
    }
    let mut changed = false;
    for (paragraph, position) in paragraphs[start..].iter_mut().zip(positions.into_iter().skip(usize::from(continued.is_some()))) {
        let delta = position - i64::from(paragraph.line_segs[0].vertical_pos);
        for line in &mut paragraph.line_segs {
            let moved = i64::from(line.vertical_pos) + delta;
            changed |= delta != 0;
            line.vertical_pos = i32::try_from(moved).unwrap_or(line.vertical_pos);
        }
    }
    if changed {
        core.set_document(document);
    }
    changed
}

/// Moves the lines of the paragraphs after the second table (at `rear`) to start at `rear_end`, up
/// to the next stored page or column start, while they stay in the body (`body_height`). Returns
/// whether a line moved.
fn follow_second_table(paragraphs: &mut [Paragraph], rear: usize, rear_end: i64, body_height: i64) -> bool {
    // The paragraphs after the second table, up to the next stored page or column start.
    let from = rear + 1;
    let mut to = from;
    let mut previous: Option<i32> = None;
    while let Some(first) = paragraphs.get(to).and_then(|paragraph| paragraph.line_segs.first()) {
        if previous.is_some_and(|previous| first.vertical_pos < previous) || paragraphs[to].column_type != ::rhwp::model::paragraph::ColumnBreakType::None {
            break;
        }
        previous = paragraphs[to].line_segs.last().map(|line| line.vertical_pos);
        to += 1;
    }
    let Some(first) = paragraphs.get(from).and_then(|paragraph| paragraph.line_segs.first()).map(|line| i64::from(line.vertical_pos)) else {
        return false;
    };
    let delta = if rear_end == i64::MAX { 0 } else { rear_end - first };
    if delta == 0 {
        return false;
    }
    let fits = |line: &::rhwp::model::paragraph::LineSeg, delta: i64| i64::from(line.vertical_pos) + delta + i64::from(line.line_height) <= body_height;
    let overflow = paragraphs[from..to].iter().flat_map(|paragraph| paragraph.line_segs.iter()).position(|line| !fits(line, delta));
    let Some(overflow) = overflow else {
        for line in paragraphs[from..to].iter_mut().flat_map(|paragraph| paragraph.line_segs.iter_mut()) {
            line.vertical_pos = (i64::from(line.vertical_pos) + delta) as i32;
        }
        return true;
    };
    // Lines pushed past the body go on at the top of the next page (Hangul 2024, 12-18: the 33rd
    // line after a 60-row table split above row 56 moves from 63552 on page 2 to 0 on page 3). Only
    // when no stored page start follows, whose lines the moved ones would run into, and when the
    // lines moved to the next page fit there.
    if delta < 0 {
        return false;
    }
    if to != paragraphs.len() {
        return reflow_pages(paragraphs, from, rear_end, body_height);
    }
    let lines: Vec<(i64, i64)> = paragraphs[from..to].iter().flat_map(|paragraph| paragraph.line_segs.iter())
        .map(|line| (i64::from(line.vertical_pos), i64::from(line.line_height))).collect();
    let top = lines[overflow].0;
    if lines[overflow..].iter().any(|&(position, height)| position - top + height > body_height) {
        return false;
    }
    for (index, line) in paragraphs[from..to].iter_mut().flat_map(|paragraph| paragraph.line_segs.iter_mut()).enumerate() {
        let position = i64::from(line.vertical_pos);
        line.vertical_pos = if index < overflow { position + delta } else { position - top } as i32;
    }
    true
}

/// Numbers the lines of the paragraphs from `from` on again from `start`, a line that no longer
/// fits in the body (`body_height`) going on at 0 on the next page, up to a 쪽 나누기 or the
/// section's end: lines pushed onto a page that a stored page start begins push its lines down
/// in turn (Hangul 2024, 12-18). Each line keeps its advance to the next one on its page; the last
/// line of a page advances by its height and spacing. Only for text paragraphs in one column;
/// returns whether it renumbered.
fn reflow_pages(paragraphs: &mut [Paragraph], from: usize, start: i64, body_height: i64) -> bool {
    use ::rhwp::model::paragraph::ColumnBreakType;
    let one_column = paragraphs.iter().flat_map(|paragraph| paragraph.controls.iter())
        .all(|control| !matches!(control, Control::ColumnDef(def) if def.column_count > 1));
    let end = paragraphs.iter().enumerate().skip(from + 1)
        .find(|(_, paragraph)| paragraph.column_type == ColumnBreakType::Page)
        .map_or(paragraphs.len(), |(index, _)| index);
    let region = &mut paragraphs[from..end];
    if !one_column || region.iter().any(|paragraph| !paragraph.controls.is_empty() || paragraph.line_segs.is_empty()
        || paragraph.column_type != ColumnBreakType::None || has_unmapped_annotations(paragraph))
    {
        return false;
    }
    let lines: Vec<(i64, i64, i64)> = region.iter().flat_map(|paragraph| paragraph.line_segs.iter())
        .map(|line| (i64::from(line.vertical_pos), i64::from(line.line_height), i64::from(line.line_spacing))).collect();
    let mut positions = Vec::with_capacity(lines.len());
    let mut position = start;
    for (index, &(stored, height, spacing)) in lines.iter().enumerate() {
        if height > body_height {
            return false;
        }
        if position + height > body_height {
            position = 0;
        }
        positions.push(position);
        let advance = match lines.get(index + 1) {
            Some(&(next, _, _)) if next > stored => next - stored,
            _ => height + spacing,
        };
        position += advance.max(0);
    }
    if positions.iter().any(|&position| i32::try_from(position).is_err()) {
        return false;
    }
    let mut changed = false;
    for (line, position) in region.iter_mut().flat_map(|paragraph| paragraph.line_segs.iter_mut()).zip(positions) {
        changed |= i64::from(line.vertical_pos) != position;
        line.vertical_pos = position as i32;
    }
    changed
}

/// Whether a cell of `table` merged over rows holds lines taller than the rows it spans.
fn taller_merged_cell(table: &Table) -> bool {
    let raw = table.get_raw_row_heights();
    table.cells.iter().filter(|cell| cell.row_span > 1).any(|cell| {
        let spanned: u64 = raw.iter().skip(usize::from(cell.row)).take(usize::from(cell.row_span)).map(|&height| u64::from(height)).sum();
        u64::from(super::super::text_to_table::cell_laid_out_height(cell)) > spanned
    })
}

/// Replaces the document with itself saved as HWP and read back, so it lays out as it will be
/// opened again.
fn adopt_read_back(core: &mut DocumentCore, format: DocumentFormat) -> Result<(), EditDocumentError> {
    let output = match format {
        DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
        _ => core.export_hwpx_native_with_report(),
    }.map_err(|_| failed_at(250))?;
    if !output.content_loss().is_empty() {
        return Err(failed_at(252));
    }
    let saved = EngineDocument::open(&output.into_bytes()).map_err(|_| failed_at(254))?;
    core.set_document(saved.core.document().clone());
    Ok(())
}

/// How far a caption above or below `table` adds to its frame in the flow: the caption's lines
/// and its gap to the table (Hangul 2024, 12-18: a one-line bottom caption 1000 + 850, so the
/// next paragraph after a 3846 table at 1600 is at 7862). A caption beside the table adds none.
pub(super) fn caption_extent(table: &Table) -> i32 {
    use ::rhwp::model::shape::CaptionDirection;
    let Some(caption) = table.caption.as_ref().filter(|caption| matches!(caption.direction, CaptionDirection::Top | CaptionDirection::Bottom)) else {
        return 0;
    };
    let lines = match (caption.paragraphs.first().and_then(|paragraph| paragraph.line_segs.first()),
        caption.paragraphs.last().and_then(|paragraph| paragraph.line_segs.last()))
    {
        (Some(first), Some(last)) => (last.vertical_pos + last.line_height - first.vertical_pos).max(0),
        _ => 0,
    };
    lines + i32::from(caption.spacing)
}

/// Whether 표 나누기 can split `table` above `row` as Hangul does: no cell merged down across the
/// row (Hangul 2024 says "이 자리에서는 표를 나눌 수 없습니다", 12-17), a cell starting in the row, and a
/// table the layout places alike. Title cells stay in the table they are in (Hangul copies none to the second table).
pub(super) fn splits_like_hangul(table: &Table, row: u16) -> bool {
    let rows = u32::from(table.row_count);
    !table.cells.is_empty() && table.col_count > 0 && table.row_count <= 4096
        && table.cells.iter().all(|cell| {
            let end = u32::from(cell.row) + u32::from(cell.row_span);
            cell.row_span > 0 && cell.col_span > 0 && end <= rows
                && !(cell.row < row && end > u32::from(row))
        })
        // A row every cell of which is merged down from the row above (other programs write such
        // rows; Hangul 2024 folds them into one row when merging, 12-18) splits off with those cells.
        && table.cells.iter().any(|cell| cell.row == row)
        && (table.common.treat_as_char || (table.common.horizontal_offset == 0 && table.common.vertical_offset == 0))
        && !table.common.locked && !table.common.size_protect
        && can_preserve_table_header(table)
}

/// The heights the rows of `table` are laid out with: the stored rows (stretched as the layout
/// does when the table stores a greater height) or, when taller, the cells' padding and lines.
pub(super) fn laid_out_row_heights(table: &Table) -> Vec<u32> {
    let raw = table.get_raw_row_heights();
    let target = u64::from(table.common.height);
    // The rows' content first: a row whose cell holds a table needs its height (Hangul 2024 stores
    // such cells 282 tall like the others, 12-18), so stretching the stored rows evenly to the
    // table's height would give the other rows part of it.
    let mut rows = raw;
    for cell in table.cells.iter().filter(|cell| cell.row_span == 1) {
        if let Some(height) = rows.get_mut(usize::from(cell.row)) {
            // A cell holding a table: its stored lines run below the table's frame (12-18: a 2564
            // table's paragraph takes 3130, the empty paragraph after it ends at 4130, the row 4412).
            let ladder = cell.paragraphs.last().and_then(|paragraph| paragraph.line_segs.last())
                .map_or(0, |line| i64::from(line.vertical_pos) + i64::from(line.line_height))
                + i64::from(cell.padding.top) + i64::from(cell.padding.bottom);
            let ladder = u32::try_from(ladder).unwrap_or(0);
            *height = (*height).max(super::super::text_to_table::cell_laid_out_height(cell)).max(ladder);
        }
    }
    // A merged cell whose lines are taller than the rows it spans makes them taller (Hangul 2024,
    // 12-18: six lines in a cell merged over rows 2-3 of a 6×2 table, split above row 5, store the
    // first table 13446 = 1282 + 10882 + 1282). The split never cuts such a cell, so the extra goes
    // to the last row it spans.
    for cell in table.cells.iter().filter(|cell| cell.row_span > 1) {
        let span = usize::from(cell.row)..(usize::from(cell.row) + usize::from(cell.row_span)).min(rows.len());
        if span.is_empty() {
            continue;
        }
        let spanned: u64 = rows[span.clone()].iter().map(|&height| u64::from(height)).sum();
        let content = u64::from(super::super::text_to_table::cell_laid_out_height(cell));
        if content > spanned {
            let last = &mut rows[span.end - 1];
            *last = u32::try_from(u64::from(*last) + content - spanned).unwrap_or(u32::MAX);
        }
    }
    let total: u64 = rows.iter().map(|&height| u64::from(height)).sum();
    if total > 0 && target > total {
        rows = rows.iter().map(|&height| u32::try_from((u64::from(height) * target + total / 2) / total).unwrap_or(u32::MAX)).collect();
    }
    rows
}

/// Whether `table` holds rows `from..to` of `source` unchanged (rows renumbered from 0), as wide as
/// `source`, `height` tall, and with its properties; the rear table has no caption.
fn moved_as(table: &Table, source: &Table, from: u16, to: u16, height: u32, rear: bool) -> bool {
    let cells: Vec<&Cell> = source.cells.iter().filter(|cell| (from..to).contains(&cell.row)).collect();
    let mut metadata = table.clone();
    metadata.common.instance_id = source.common.instance_id;
    if let (Some(actual), Some(original)) = (metadata.raw_ctrl_data.get_mut(32..36), source.raw_ctrl_data.get(32..36)) {
        actual.copy_from_slice(original);
    }
    let mut expected = source.clone();
    if rear {
        expected.caption = None;
    }
    table_metadata(&metadata) == table_metadata(&expected)
        && (table.row_count, table.col_count) == (to - from, source.col_count)
        && (table.common.width, table.common.height) == (source.common.width, height)
        && table.cells.len() == cells.len()
        && table.cells.iter().zip(cells).all(|(actual, original)| {
            let mut wanted = original.clone();
            wanted.row -= from;
            record_digest(actual) == record_digest(&wanted)
        })
}

/// The rows each page shows of the table at `address`, when every row is painted, each page going
/// on from the row the page before ended with (or cut at its bottom). Title rows repeated on the
/// pages after the first do not count.
fn painted_rows(core: &DocumentCore, address: TableAddress) -> Option<Vec<PageRows>> {
    let table = body_table(core, address)?;
    let (row_count, titles) = (table.row_count, repeated_title_rows(table));
    let mut next = 0u16;
    let mut pages = Vec::new();
    for page in 0..core.page_count() {
        let tree = core.build_page_render_tree(page).ok()?;
        let mut fragments = Vec::new();
        super::super::table_pagination::collect_direct_table_nodes(&tree.root, address, &mut fragments);
        let mut spans = Vec::new();
        for fragment in fragments {
            cell_spans(fragment, &mut spans);
        }
        if !pages.is_empty() && next >= titles {
            spans.retain(|span| span.0 >= titles);
        }
        // A cell merged down over the page's cut shows on both pages: the cells of one row tell
        // where the page starts and ends (Hangul 2024 cuts such a table as without the merge, 12-17).
        let merged = spans.clone();
        if spans.iter().any(|span| span.0 == span.1) {
            spans.retain(|span| span.0 == span.1);
        }
        let (Some(first), Some(mut last)) = (spans.iter().map(|span| span.0).min(), spans.iter().map(|span| span.1).max()) else { continue };
        // A row every cell of which is merged down from the row above has no one-row cell: a cell
        // merged over it on this page shows it.
        while last + 1 < row_count && !table.cells.iter().any(|cell| cell.row == last + 1 && cell.row_span == 1)
            && merged.iter().any(|span| span.0 <= last + 1 && span.1 >= last + 1)
        {
            last += 1;
        }
        if !(first == next || first + 1 == next) {
            return None;
        }
        pages.push((page, first, last));
        next = last + 1;
    }
    (next == row_count).then_some(pages)
}

/// The first and last row of each cell under a table's render node, not of tables nested in them.
fn cell_spans(node: &RenderNode, spans: &mut Vec<(u16, u16)>) {
    for child in &node.children {
        match &child.node_type {
            RenderNodeType::TableCell(cell) => spans.push((cell.row, cell.row + cell.row_span.max(1) - 1)),
            RenderNodeType::Table(_) => {}
            _ => cell_spans(child, spans),
        }
    }
}

/// Saves the split document in the format it was opened in, reads it back and requires both tables
/// with the same cells, properties and size, painted on the same pages.
fn verify_split_round_trip(core: &DocumentCore, format: DocumentFormat, tables: [(TableAddress, Vec<PageRows>); 2])
    -> Result<(), EditDocumentError>
{
    let output = match format {
        DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
        _ => core.export_hwpx_native_with_report(),
    }.map_err(|_| failed_at(203))?;
    if !output.content_loss().is_empty() {
        return Err(failed_at(205));
    }
    let saved = EngineDocument::open(&output.into_bytes()).map_err(|_| failed_at(207))?;
    if saved.core.page_count() != core.page_count() {
        return Err(failed_at(211));
    }
    if !pages_read_back_alike(core, &saved) {
        return Err(failed_at(212));
    }
    for (address, pages) in tables {
        let live = body_table(core, address).ok_or_else(|| failed_at(214))?;
        let reopened = body_table(&saved.core, address).ok_or_else(|| failed_at(215))?;
        let mut expected = live.clone();
        let mut reopened = reopened.clone();
        if format == DocumentFormat::Hwp {
            complete_hwp_table_header(&mut expected, &reopened);
        }
        // A caption is compared by its side and text: the writers complete its paragraph records.
        let caption_text = |table: &mut Table| table.caption.take().map(|caption| {
            (format!("{:?}", caption.direction), caption.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect::<Vec<_>>())
        });
        if caption_text(&mut expected) != caption_text(&mut reopened) {
            return Err(failed_at(224));
        }
        if live.caption.is_some() || (live.attr & (1 << 29)) != 0 {
            // The HWP writer rewrites the attributes and stored header of a table with a caption, or
            // of the second table of one (its caption bit, 29, left from the first table).
            expected.attr = reopened.attr;
            expected.common.attr = reopened.common.attr;
            expected.raw_ctrl_data.clone_from(&reopened.raw_ctrl_data);
            expected.raw_ctrl_seal.clone_from(&reopened.raw_ctrl_seal);
        }
        let reopened = &reopened;
        if (expected.row_count, expected.col_count, expected.common.width, expected.common.height)
            != (reopened.row_count, reopened.col_count, reopened.common.width, reopened.common.height)
            || table_metadata(&expected) != table_metadata(reopened)
            || expected.cells.len() != reopened.cells.len()
        {
            return Err(failed_at(228));
        }
        for (wanted, actual) in expected.cells.iter_mut().zip(&reopened.cells) {
            adopt_paragraph_ids(&mut wanted.paragraphs, &actual.paragraphs);
            if record_digest(&*wanted) != record_digest(actual) {
                return Err(failed_at(233));
            }
        }
        if painted_rows(&saved.core, address).as_ref() != Some(&pages) {
            return Err(failed_at(237));
        }
    }
    Ok(())
}

/// Whether every page reads back as it is laid out now (text, tables and cells where they are,
/// to a hundredth of a pixel).
fn pages_read_back_alike(core: &DocumentCore, saved: &EngineDocument) -> bool {
    (0..core.page_count()).all(|index| {
        let (Ok(reopened), Ok(tree)) = (saved.project_page(index, true), core.build_page_render_tree(index)) else { return false };
        let mut projected = reopened.clone();
        projected.size = page_rect(tree.root.bbox);
        projected.text.clear();
        projected.tables.clear();
        projected.table_cells.clear();
        projected.merged_cells.clear();
        projected.cell_backgrounds.clear();
        projected.paragraph_backgrounds.clear();
        projected.paragraph_borders.clear();
        let mut picture_budget = 0;
        let size = projected.size;
        super::super::collect_preview(&tree.root, core, &mut projected, Some(size), true, &mut picture_budget);
        rounded(&projected) == rounded(&reopened)
    })
}

/// The Debug text of `value` with every decimal number rounded to two places.
fn rounded(value: &impl std::fmt::Debug) -> String {
    let text = format!("{value:?}");
    let mut out = String::with_capacity(text.len());
    let mut number = String::new();
    let flush = |number: &mut String, out: &mut String| {
        match number.parse::<f64>() {
            Ok(value) if number.contains('.') => out.push_str(&format!("{value:.2}")),
            _ => out.push_str(number),
        }
        number.clear();
    };
    for ch in text.chars() {
        if ch.is_ascii_digit() || ch == '.' || (ch == '-' && number.is_empty()) {
            number.push(ch);
        } else {
            flush(&mut number, &mut out);
            out.push(ch);
        }
    }
    flush(&mut number, &mut out);
    out
}

/// HWPX gives the paragraphs it writes new document-local XML IDs; takes those read back into the
/// comparison copy, in nested tables and captions too.
fn adopt_paragraph_ids(expected: &mut [Paragraph], saved: &[Paragraph]) {
    for (before, after) in expected.iter_mut().zip(saved) {
        if before.raw_header_extra.len() == 10 && after.raw_header_extra.len() == 10 {
            before.raw_header_extra[6..].copy_from_slice(&after.raw_header_extra[6..]);
        }
        for (old, new) in before.controls.iter_mut().zip(&after.controls) {
            if let (Control::Table(old), Control::Table(new)) = (old, new) {
                for (cell, read) in old.cells.iter_mut().zip(&new.cells) {
                    adopt_paragraph_ids(&mut cell.paragraphs, &read.paragraphs);
                }
                if let (Some(caption), Some(read)) = (old.caption.as_mut(), new.caption.as_ref()) {
                    adopt_paragraph_ids(&mut caption.paragraphs, &read.paragraphs);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, CellParagraph, CellTextPosition, CellTextRange, Document, NewDocument, PageLength, TextPosition};

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    fn table_in(document: &Document, paragraph: usize) -> TableAddress {
        document.tables_in_paragraph(BodyParagraph { section: 0, paragraph }).unwrap()[0]
    }

    fn table(document: &Document, address: TableAddress) -> &Table {
        body_table(&document.inner.core, address).unwrap()
    }

    fn rows(document: &Document, address: TableAddress) -> Vec<PageRows> {
        painted_rows(&document.inner.core, address).unwrap()
    }

    fn paragraphs(document: &Document) -> usize {
        document.inner.core.document().sections[0].paragraphs.len()
    }

    fn texts(cell: &Cell) -> Vec<&str> {
        cell.paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect()
    }

    /// Hangul 2024 (12-16/12-17, private COM instance) split its own 60×2 table from the top of an
    /// A4 page above row 31: the second table in the very next paragraph, the first one 30 rows and
    /// 38460 tall on page 1, the second one starting right below it (its line at 39026) and going
    /// on from page 1 (20 rows) to page 2. Jueony splits Hangul's joined 60×2 table (the same
    /// session's file) into the next paragraph too, live and saved alike, and one undo step brings
    /// the table back. Since 12-17 (-zzt) the second table starts right below the first one's
    /// bottom margin as in Hangul (no line spacing, its line at 39026), page 1 holds 20 of its rows
    /// and it stores them as Hangul does (25640, -zzi). Above row 56 (12-17) Hangul stored the first
    /// table as tall as its 50 rows on page 1 (64100) and the second one 6410, its line at 6976 on
    /// page 2 (the first table's five rows there and its outer margins); Jueony stores and places
    /// both alike, live and saved.
    #[test]
    fn a_table_over_two_pages_splits_into_the_next_paragraph_like_hanguls() {
        let hangul = open_document(include_bytes!("../../../tests/fixtures/hangul-table-split-sixty-at-thirty-one.hwp")).unwrap();
        let (front, rear) = (table_in(&hangul, 0), table_in(&hangul, 1));
        assert_eq!((table(&hangul, front).row_count, table(&hangul, front).common.height), (30, 38_460));
        assert_eq!((table(&hangul, rear).row_count, table(&hangul, rear).common.height), (30, 25_640));
        let hangul_pages = (rows(&hangul, front), rows(&hangul, rear));
        assert_eq!(hangul_pages, (vec![(0, 0, 29)], vec![(0, 0, 19), (1, 20, 29)]));
        let hangul_rects = hangul.layout(crate::PageRange(0..2)).unwrap().pages.iter().map(|page| page.tables.clone()).collect::<Vec<_>>();
        let late = open_document(include_bytes!("../../../tests/fixtures/hangul-table-split-sixty-at-fifty-six.hwp")).unwrap();
        let (late_front, late_rear) = (table_in(&late, 0), table_in(&late, 1));
        assert_eq!((table(&late, late_front).common.height, table(&late, late_rear).common.height), (64_100, 6_410));
        assert_eq!((rows(&late, late_front), rows(&late, late_rear)), (vec![(0, 0, 49), (1, 50, 54)], vec![(1, 0, 4)]));
        assert_eq!(late.inner.core.document().sections[0].paragraphs[1].line_segs[0].vertical_pos, 6_976);
        let late_rects = late.layout(crate::PageRange(0..2)).unwrap().pages.iter().map(|page| page.tables.clone()).collect::<Vec<_>>();
        let joined = include_bytes!("../../../tests/fixtures/hangul-table-join-thirty-thirty.hwp");
        for opened in FORMATS {
            let bytes = open_document(joined).unwrap().encode(opened).unwrap();
            for (row, heights, pages) in [
                // Like Hangul the second table starts right below the first one and stores its part on
                // page 1 (20 rows, 25640).
                (30, (38_460, 25_640), (vec![(0, 0, 29)], vec![(0, 0, 19), (1, 20, 29)])),
                (55, (64_100, 6_410), (vec![(0, 0, 49), (1, 50, 54)], vec![(1, 0, 4)])),
            ] {
                let label = format!("{opened:?} row {row}");
                let mut document = open_document(&bytes).unwrap();
                let front = table_in(&document, 0);
                assert_eq!(table(&document, front).common.height, 64_100, "{label}");
                let (count, original) = (paragraphs(&document), document.encode(opened).unwrap());
                let source = table(&document, front).clone();
                let undo = document.inner.checkpoint().unwrap();
                assert_eq!(document.split_table_at_row(front, 0), Err(EditDocumentError::InvalidRange));
                let split = document.split_table_at_row(front, row);
                let rear = split.unwrap_or_else(|error| panic!("{label}: {error:?}"));
                assert_eq!(rear.anchor.paragraph, front.anchor.paragraph + 1, "{label}");
                assert_eq!(paragraphs(&document), count + 1, "{label}");
                let check = |label: &str, document: &Document| {
                    let (first, second) = (table(document, front), table(document, rear));
                    assert_eq!((first.row_count, second.row_count), (row, 60 - row), "{label}");
                    assert_eq!((first.common.height, second.common.height), heights, "{label}");
                    assert_eq!((first.common.width, second.common.width), (source.common.width, source.common.width), "{label}");
                    assert_eq!((first.page_break, first.repeat_header), (source.page_break, source.repeat_header), "{label}");
                    assert_eq!((second.page_break, second.repeat_header), (source.page_break, source.repeat_header), "{label}");
                    assert_ne!(second.common.instance_id, first.common.instance_id, "{label}");
                    assert_eq!((rows(document, front), rows(document, rear)), pages, "{label}");
                    if row == 30 {
                        let rects = document.layout(crate::PageRange(0..2)).unwrap().pages.iter().map(|page| page.tables.clone()).collect::<Vec<_>>();
                        assert_eq!(rects[0][0], hangul_rects[0][0], "{label}");
                        assert!((rects[0][1].y - hangul_rects[0][1].y).abs() < 0.01, "{label}: {rects:?} {hangul_rects:?}");
                        let host = &document.inner.core.document().sections[0].paragraphs[rear.anchor.paragraph];
                        assert_eq!(host.line_segs[0].vertical_pos, 39_026, "{label}");
                    } else {
                        let rects = document.layout(crate::PageRange(0..2)).unwrap().pages.iter().map(|page| page.tables.clone()).collect::<Vec<_>>();
                        assert_eq!(rects, late_rects, "{label}");
                        assert_eq!(document.inner.core.document().sections[0].paragraphs[1].line_segs[0].vertical_pos, 6_976, "{label}");
                    }
                };
                check(&label, &document);
                for format in FORMATS {
                    check(&format!("{label} saved as {format:?}"), &open_document(&document.encode(format).unwrap()).unwrap());
                }
                document.inner.restore_checkpoint(&undo).unwrap();
                assert_eq!(document.encode(opened).unwrap(), original, "{label}");
            }
        }
    }

    /// Gives the cells of the first `rows` rows of the first table of `bytes` the title cell mark.
    fn with_title_rows(bytes: &[u8], rows: u16, format: DocumentFormat) -> Vec<u8> {
        let mut document = open_document(bytes).unwrap();
        let address = table_in(&document, 0);
        let Control::Table(made) = &mut document.inner.core.document_mut().sections[0].paragraphs[address.anchor.paragraph].controls[address.control] else { panic!() };
        made.repeat_header = true;
        for cell in made.cells.iter_mut().filter(|cell| cell.row < rows) {
            cell.is_header = true;
        }
        // The HWP writer keeps the cell records an HWP file was read with; go through HWPX.
        let hwpx = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        hwpx.encode(format).unwrap()
    }

    /// Hangul 2024 (12-17) split 8×2 tables with one and two title rows above row 6, and a 60×2
    /// table with a title row above row 56: the title cells stay in the first table and the second
    /// table gets none (it keeps 제목 줄 자동 반복); over two pages the first table repeats its
    /// title row on page 2 and the second table's line is at 8258 (6976 and the title row's 1282).
    /// Jueony splits alike and lays the 60-row split out as Hangul's file reads.
    #[test]
    fn title_rows_stay_in_the_first_table_like_hanguls() {
        let hangul = open_document(include_bytes!("../../../tests/fixtures/hangul-table-split-title-rows-at-six.hwp")).unwrap();
        let headers = |document: &Document, address| table(document, address).cells.iter().filter(|cell| cell.is_header).count();
        assert_eq!((headers(&hangul, table_in(&hangul, 0)), headers(&hangul, table_in(&hangul, 1))), (4, 0));
        let late = open_document(include_bytes!("../../../tests/fixtures/hangul-table-split-title-row-sixty-at-fifty-six.hwp")).unwrap();
        let (late_front, late_rear) = (table_in(&late, 0), table_in(&late, 1));
        assert_eq!((rows(&late, late_front), rows(&late, late_rear)), (vec![(0, 0, 49), (1, 50, 54)], vec![(1, 0, 4)]));
        assert_eq!(late.inner.core.document().sections[0].paragraphs[1].line_segs[0].vertical_pos, 8_258);
        let late_rects = late.layout(crate::PageRange(0..2)).unwrap().pages.iter().map(|page| page.tables.clone()).collect::<Vec<_>>();
        for format in FORMATS {
            let mut seed = new_document(NewDocument::default()).unwrap();
            seed.insert_table_with_width(TextPosition { paragraph: FIRST, byte: 0 }, 8, 2, PageLength(41_954)).unwrap();
            let mut document = open_document(&with_title_rows(&seed.encode(format).unwrap(), 2, format)).unwrap();
            let front = table_in(&document, 0);
            assert_eq!(headers(&document, front), 4, "{format:?}");
            let rear = document.split_table_at_row(front, 5).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for (label, document) in [("live", &document), ("saved", &reopened)] {
                assert_eq!((headers(document, front), headers(document, rear)), (4, 0), "{format:?} {label}");
                assert!(table(document, rear).repeat_header, "{format:?} {label}");
            }

            let joined = open_document(include_bytes!("../../../tests/fixtures/hangul-table-join-thirty-thirty.hwp")).unwrap().encode(format).unwrap();
            let mut document = open_document(&with_title_rows(&joined, 1, format)).unwrap();
            let front = table_in(&document, 0);
            let rear = document.split_table_at_row(front, 55).unwrap_or_else(|error| panic!("{format:?} 60 rows: {error:?}"));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for (label, document) in [("live", &document), ("saved", &reopened)] {
                assert_eq!((rows(document, front), rows(document, rear)), (vec![(0, 0, 49), (1, 50, 54)], vec![(1, 0, 4)]), "{format:?} {label}");
                assert_eq!(document.layout(crate::PageRange(0..2)).unwrap().pages.iter().map(|page| page.tables.clone()).collect::<Vec<_>>(),
                    late_rects, "{format:?} {label}");
                assert_eq!(document.inner.core.document().sections[0].paragraphs[1].line_segs[0].vertical_pos, 8_258, "{format:?} {label}");
            }
        }
    }

    /// Hangul 2024 (12-17, private COM instance, `TableSplitTable`) split an 8×3 table between
    /// "before 1" and "after" above row 4, with 쪽 나눔 `CELL` (saved as HWP and HWPX) and with
    /// 나누지 않음 (HWP), and a 60×2 table after five lines above row 21 (HWP): in every file the
    /// second table is in the very next paragraph (no empty paragraph, also in HWP and for a table
    /// that does not split), its line right below the first table's frame (1600 + 283 + 3846 + 283
    /// = 6012; 8000 + 283 + 25640 + 283 = 34206) and drawn there. Jueony joins Hangul's two tables and
    /// splits them again: the same paragraphs, heights, lines and table boxes, live and saved.
    /// Since 12-18 a table that does not split at a page edge stores its line at 6012 too (it was
    /// 6329), and the paragraph after the two tables is at Hangul's line (12988 = 6012 + 283 +
    /// 6410 + 283) instead of where the engine's text-line recalculation left it.
    #[test]
    fn split_tables_stand_where_hanguls_do_without_an_empty_paragraph() {
        let fixtures: [(&str, &[u8], DocumentFormat, u32); 4] = [
            ("cell", include_bytes!("../../../tests/fixtures/hangul-table-split-eight-at-four.hwp"), DocumentFormat::Hwp, 6_012),
            ("cell hwpx", include_bytes!("../../../tests/fixtures/hangul-table-split-eight-at-four.hwpx"), DocumentFormat::Hwpx, 6_012),
            ("no break", include_bytes!("../../../tests/fixtures/hangul-table-split-eight-at-four-nobreak.hwp"), DocumentFormat::Hwp, 6_012),
            ("after five", include_bytes!("../../../tests/fixtures/hangul-table-split-sixty-at-twenty-one-after-five.hwp"), DocumentFormat::Hwp, 34_206),
        ];
        let lines = |document: &Document| document.inner.core.document().sections[0].paragraphs.iter()
            .map(|paragraph| paragraph.line_segs.first().map(|line| line.vertical_pos)).collect::<Vec<_>>();
        let boxes = |document: &Document| document.layout(crate::PageRange(0..document.inner.core.page_count()))
            .unwrap().pages.iter().map(|page| page.tables.clone()).collect::<Vec<_>>();
        let close = |label: &str, actual: &[Vec<crate::Rect>], expected: &[Vec<crate::Rect>]| {
            assert_eq!(actual.len(), expected.len(), "{label}");
            for (page, (actual, expected)) in actual.iter().zip(expected).enumerate() {
                assert_eq!(actual.len(), expected.len(), "{label} page {page}");
                for (a, e) in actual.iter().zip(expected) {
                    assert!((a.x - e.x).abs() < 0.01 && (a.y - e.y).abs() < 0.01 && (a.height - e.height).abs() < 0.01,
                        "{label} page {page}: {actual:?} vs Hangul {expected:?}");
                }
            }
        };
        for (label, bytes, format, line) in fixtures {
            let hangul = open_document(bytes).unwrap();
            let hangul_lines = lines(&hangul);
            let section = &hangul.inner.core.document().sections[0];
            let anchor = section.paragraphs.iter().position(|paragraph| paragraph.controls.iter().any(|control| matches!(control, Control::Table(_)))).unwrap();
            let (front, rear) = (table_in(&hangul, anchor), table_in(&hangul, anchor + 1));
            let row = table(&hangul, front).row_count;
            let heights = (table(&hangul, front).common.height, table(&hangul, rear).common.height);
            assert_eq!(section.paragraphs[anchor + 1].line_segs[0].vertical_pos as u32, line, "{label}");
            let (count, hangul_boxes) = (paragraphs(&hangul), boxes(&hangul));

            let mut document = open_document(bytes).unwrap();
            document.join_table_with_next(front, rear).unwrap_or_else(|error| panic!("{label}: {error:?}"));
            assert_eq!(paragraphs(&document), count - 1, "{label}");
            let split = document.split_table_at_row(front, row).unwrap_or_else(|error| panic!("{label}: {error:?}"));
            assert_eq!(split, rear, "{label}: the second table in the very next paragraph");
            let check = |label: &str, document: &Document| {
                assert_eq!(paragraphs(document), count, "{label}");
                assert_eq!((table(document, front).common.height, table(document, rear).common.height), heights, "{label}");
                let host = &document.inner.core.document().sections[0].paragraphs[rear.anchor.paragraph];
                assert_eq!(host.line_segs[0].vertical_pos as u32, line, "{label}");
                assert_eq!(lines(document), hangul_lines, "{label}: every paragraph's line where Hangul writes it");
                close(label, &boxes(document), &hangul_boxes);
            };
            check(label, &document);
            check(&format!("{label} saved"), &open_document(&document.encode(format).unwrap()).unwrap());
        }
    }

    /// Hangul 2024 (12-18, private COM instance, `TableSplitTable`) split its own tables, saved as
    /// HWP before and after: 8×3 tables with a top, left and right caption above row 4 (the caption
    /// stays with the first table; a top caption adds its line and gap like a bottom one, 7862 and
    /// 14838, one beside the table adds none, 6012 and 12988), a 6×2 table whose cell merged over
    /// rows 2-3 holds seven lines above row 5 (the first table 13446, the merged cell's height
    /// in its rows), and a 60×2 table at the top of the page with three or 33 lines after it above
    /// row 56 (the lines after the two tables from 13952 = 6976 + 283 + 6410 + 283 on; the 33rd
    /// line, pushed past page 2's body, at 0 on page 3). Jueony splits the files Hangul saved before
    /// into the same paragraphs, every line and table height where Hangul writes them, live and
    /// saved as HWP and HWPX.
    /// Since 12-18 also with 70 lines after the 60×2 table (the lines pushed onto page 3, whose
    /// stored start Hangul numbers again: the 33rd line at 0, the 70th at 59200), with 33 lines and
    /// a 쪽 나누기 (the pushed line alone on page 3, the break page after it), and for 8×3 tables in
    /// two 신문 columns (HWP, with and without 나누지 않음).
    #[test]
    fn captions_tall_merged_cells_and_lines_after_a_continued_table_split_like_hanguls() {
        let fixtures: [(&str, &[u8], &[u8]); 10] = [
            ("top caption", include_bytes!("../../../tests/fixtures/hangul-table-split-caption-top-at-four-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-caption-top-at-four.hwp")),
            ("left caption", include_bytes!("../../../tests/fixtures/hangul-table-split-caption-left-at-four-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-caption-left-at-four.hwp")),
            ("right caption", include_bytes!("../../../tests/fixtures/hangul-table-split-caption-right-at-four-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-caption-right-at-four.hwp")),
            ("tall merge", include_bytes!("../../../tests/fixtures/hangul-table-split-tall-merge-at-five-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-tall-merge-at-five.hwp")),
            ("three lines", include_bytes!("../../../tests/fixtures/hangul-table-split-sixty-at-fifty-six-three-lines-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-sixty-at-fifty-six-three-lines.hwp")),
            ("33 lines", include_bytes!("../../../tests/fixtures/hangul-table-split-sixty-at-fifty-six-thirty-three-lines-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-sixty-at-fifty-six-thirty-three-lines.hwp")),
            ("70 lines", include_bytes!("../../../tests/fixtures/hangul-table-split-sixty-at-fifty-six-seventy-lines-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-sixty-at-fifty-six-seventy-lines.hwp")),
            ("page break", include_bytes!("../../../tests/fixtures/hangul-table-split-sixty-at-fifty-six-page-break-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-sixty-at-fifty-six-page-break.hwp")),
            ("columns", include_bytes!("../../../tests/fixtures/hangul-table-split-cols-at-four-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-cols-at-four.hwp")),
            ("columns no break", include_bytes!("../../../tests/fixtures/hangul-table-split-cols-nobreak-at-four-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-cols-nobreak-at-four.hwp")),
        ];
        let lines = |document: &Document| document.inner.core.document().sections[0].paragraphs.iter()
            .map(|paragraph| paragraph.line_segs.iter().map(|line| line.vertical_pos).collect::<Vec<_>>()).collect::<Vec<_>>();
        let heights = |document: &Document| document.inner.core.document().sections[0].paragraphs.iter()
            .flat_map(|paragraph| paragraph.controls.iter()).filter_map(|control| match control {
                Control::Table(table) => Some(table.common.height),
                _ => None,
            }).collect::<Vec<_>>();
        for (label, before, after) in fixtures {
            let hangul = open_document(after).unwrap();
            let anchor = hangul.inner.core.document().sections[0].paragraphs.iter()
                .position(|paragraph| paragraph.controls.iter().any(|control| matches!(control, Control::Table(_)))).unwrap();
            let row = table(&hangul, table_in(&hangul, anchor)).row_count;
            let (hangul_lines, hangul_heights) = (lines(&hangul), heights(&hangul));
            match label {
                "top caption" => assert_eq!((hangul_lines[2][0], hangul_lines[3][0]), (7_862, 14_838)),
                "left caption" | "right caption" => assert_eq!((hangul_lines[2][0], hangul_lines[3][0]), (6_012, 12_988)),
                "tall merge" => assert_eq!(hangul_heights, [13_446, 2_564]),
                "three lines" => assert_eq!(hangul_lines[2..].iter().map(|line| line[0]).collect::<Vec<_>>(), [13_952, 15_552, 17_152]),
                "70 lines" => assert_eq!((hangul_lines[33][0], hangul_lines[34][0], hangul_lines[35][0], hangul_lines[71][0]), (63_552, 0, 1_600, 59_200)),
                "columns" | "columns no break" => {}
                "page break" => assert_eq!((hangul_lines[33][0], hangul_lines[34][0], hangul_lines[35][0], hangul.inner.core.page_count()), (63_552, 0, 0, 4)),
                _ => assert_eq!((hangul_lines[2][0], hangul_lines[33][0], hangul_lines[34][0]), (13_952, 63_552, 0)),
            }
            for format in FORMATS {
                let mut document = open_document(&open_document(before).unwrap().encode(format).unwrap()).unwrap();
                let front = table_in(&document, anchor);
                let rear = document.split_table_at_row(front, row).unwrap_or_else(|error| panic!("{label} {format:?}: {error:?}"));
                assert_eq!(rear.anchor.paragraph, anchor + 1, "{label} {format:?}");
                for (state, document) in [("live", &document), ("saved", &open_document(&document.encode(format).unwrap()).unwrap())] {
                    assert_eq!(heights(document), hangul_heights, "{label} {format:?} {state}");
                    assert_eq!(lines(document), hangul_lines, "{label} {format:?} {state}");
                }
            }
        }
    }

    /// A table whose rows 2-3 are merged down in every column (written by other programs; Hangul
    /// 2024 folds such rows into one when merging, 12-18) splits below the merge, the merged cells
    /// going with the first table, and is still refused across it.
    #[test]
    fn a_row_merged_down_in_every_column_splits_below_the_merge() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let address = seed.insert_table_with_width(TextPosition { paragraph: FIRST, byte: 0 }, 6, 2, PageLength(41_954)).unwrap().table;
        for column in 0..2 {
            seed.inner.core.merge_table_cells_native(0, address.anchor.paragraph, address.control, 1, column, 2, column).unwrap();
        }
        assert!(!table(&seed, address).cells.iter().any(|cell| cell.row == 2), "every cell of row 2 merged from row 1");
        for format in FORMATS {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            assert_eq!(document.split_table_at_row(address, 2), Err(EditDocumentError::UnsupportedContent), "{format:?}");
            let rear = document.split_table_at_row(address, 3).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            for (state, document) in [("live", &document), ("saved", &open_document(&document.encode(format).unwrap()).unwrap())] {
                assert_eq!((table(document, address).row_count, table(document, rear).row_count), (3, 3), "{format:?} {state}");
                assert_eq!(table(document, address).cells.iter().filter(|cell| cell.row_span == 2).count(), 2, "{format:?} {state}");
            }
        }
    }

    /// Typing in a document holding Hangul's two split tables keeps the second table right below
    /// the first one, where Hangul draws it (an edited HWP used to open the first table
    /// paragraph's line spacing, 8 px, between them).
    #[test]
    fn an_edited_document_keeps_hanguls_split_tables_together() {
        for bytes in [&include_bytes!("../../../tests/fixtures/hangul-table-split-eight-at-four.hwp")[..],
            &include_bytes!("../../../tests/fixtures/hangul-table-split-sixty-at-thirty-one.hwp")[..]]
        {
            let mut document = open_document(bytes).unwrap();
            let tops = |document: &Document| document.layout(crate::PageRange(0..1)).unwrap().pages[0].tables.iter().map(|rect| rect.y).collect::<Vec<_>>();
            let before = tops(&document);
            let last = paragraphs(&document) - 1;
            document.apply(crate::DocumentEdit::ReplaceText {
                range: crate::TextRange { paragraph: BodyParagraph { section: 0, paragraph: last }, bytes: 0..0 },
                replacement: "x",
            }).unwrap();
            assert!(document.inner.core.document().layout_profile().session_edited());
            let after = tops(&document);
            assert_eq!(after.len(), before.len());
            assert!(after.iter().zip(&before).all(|(a, b)| (a - b).abs() < 0.01), "{after:?} vs {before:?}");
        }
    }

    /// Hangul 2024 (12-17) split tables with cells merged across (a row of a horizontal merge, a
    /// vertical merge above the row), with cells of several paragraphs and with tables in cells:
    /// the cells go to the tables they belong to unchanged and the caret row starts the second
    /// table. A cell merged down across the row is refused, as Hangul refuses it ("이 자리에서는 표를
    /// 나눌 수 없습니다", 12-17).
    #[test]
    fn merged_cells_paragraphs_and_nested_tables_go_with_their_rows() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let address = seed.insert_table_with_width(TextPosition { paragraph: FIRST, byte: 0 }, 6, 3, PageLength(41_952)).unwrap().table;
        for row in 0..6 {
            seed.replace_cell_text(CellTextRange { paragraph: CellParagraph { table: address, row, column: 0, paragraph: 0 }, bytes: 0..0 },
                &format!("r{row}")).unwrap();
        }
        seed.replace_cell_text(CellTextRange { paragraph: CellParagraph { table: address, row: 4, column: 1, paragraph: 0 }, bytes: 0..0 }, "p1p2").unwrap();
        let control = address.control;
        seed.inner.core.split_paragraph_in_cell_native(0, address.anchor.paragraph, control, 4 * 3 + 1, 0, 2, None).unwrap();
        seed.insert_table_in_cell(CellTextPosition { paragraph: CellParagraph { table: address, row: 5, column: 2, paragraph: 0 }, byte: 0 }, 2, 2).unwrap();
        seed.inner.core.merge_table_cells_native(0, address.anchor.paragraph, control, 1, 0, 2, 0).unwrap();
        seed.inner.core.merge_table_cells_native(0, address.anchor.paragraph, control, 3, 1, 3, 2).unwrap();
        for format in FORMATS {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let source = table(&document, address).clone();
            assert_eq!(document.split_table_at_row(address, 2), Err(EditDocumentError::UnsupportedContent), "{format:?}");
            assert_eq!(document.encode(format).unwrap(), before, "{format:?}");
            let heights = laid_out_row_heights(&source);
            let rear = document.split_table_at_row(address, 3).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for (label, document) in [("live", &document), ("saved", &reopened)] {
                let (first, second) = (table(document, address), table(document, rear));
                assert_eq!((first.row_count, second.row_count), (3, 3), "{format:?} {label}");
                assert_eq!(first.common.height, heights[..3].iter().sum::<u32>(), "{format:?} {label}");
                assert_eq!(second.common.height, heights[3..].iter().sum::<u32>(), "{format:?} {label}");
                let merged = first.cells.iter().find(|cell| (cell.row, cell.col) == (1, 0)).unwrap();
                assert_eq!((merged.row_span, texts(merged)), (2, vec!["r1", "r2"]), "{format:?} {label}");
                let wide = second.cells.iter().find(|cell| (cell.row, cell.col) == (0, 1)).unwrap();
                assert_eq!(wide.col_span, 2, "{format:?} {label}");
                let paragraphs = second.cells.iter().find(|cell| (cell.row, cell.col) == (1, 1)).unwrap();
                assert_eq!(texts(paragraphs), ["p1", "p2"], "{format:?} {label}");
                let nested = second.cells.iter().find(|cell| (cell.row, cell.col) == (2, 2)).unwrap();
                assert!(nested.paragraphs.iter().any(|paragraph| paragraph.controls.iter().any(|control| matches!(control, Control::Table(_)))),
                    "{format:?} {label}");
                assert_eq!(texts(second.cells.iter().find(|cell| (cell.row, cell.col) == (0, 0)).unwrap()), ["r3"], "{format:?} {label}");
            }
        }
    }

    /// A 90-row table after five lines in two columns (Hangul's file, 12-17) splits above row 51:
    /// both tables in their paragraphs, every row painted in order, the second table where the
    /// first one ends, and the same pages read back from either format.
    #[test]
    fn a_table_in_columns_splits_with_every_row_painted() {
        let fixtures: [(DocumentFormat, &[u8]); 2] = [
            (DocumentFormat::Hwp, include_bytes!("../../../../../apps/editor-native/tests/fixtures/long-table-split-2col.hwp")),
            (DocumentFormat::Hwpx, include_bytes!("../../../../../apps/editor-native/tests/fixtures/long-table-split-2col.hwpx")),
        ];
        for (format, bytes) in fixtures {
            let mut document = open_document(bytes).unwrap();
            let section = &document.inner.core.document().sections[0];
            let anchor = section.paragraphs.iter().position(|paragraph| paragraph.controls.iter().any(|control| matches!(control, Control::Table(_)))).unwrap();
            let front = table_in(&document, anchor);
            let rear = document.split_table_at_row(front, 50).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!(rear.anchor.paragraph, anchor + 1);
            let live = (rows(&document, front), rows(&document, rear));
            assert!(live.0.last().unwrap().0 <= live.1.first().unwrap().0, "{format:?}: {live:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!((rows(&reopened, front), rows(&reopened, rear)), live, "{format:?}");
            assert_eq!((table(&reopened, front).row_count, table(&reopened, rear).row_count), (50, 40), "{format:?}");
        }
    }

    /// Hangul's 60×2 table at the top of a page, in the section's first paragraph of its HWPX file
    /// (read with the section head's 8-unit text axis shift), splits like the same table in HWP:
    /// the split lays the paragraph's lines out again, which drops the shift (it was refused).
    #[test]
    fn a_table_in_the_first_paragraph_of_an_hwpx_section_splits() {
        let hangul: [(&[u8], DocumentFormat); 2] = [
            (include_bytes!("../../../tests/fixtures/hangul-table-create-sixty-rows.hwpx"), DocumentFormat::Hwpx),
            (include_bytes!("../../../tests/fixtures/hangul-table-create-sixty-rows.hwp"), DocumentFormat::Hwp),
        ];
        for (bytes, format) in hangul {
            let mut document = open_document(bytes).unwrap();
            let front = table_in(&document, 0);
            let rear = document.split_table_at_row(front, 30).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!(rear.anchor.paragraph, 1, "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for (state, document) in [("live", &document), ("saved", &reopened)] {
                assert_eq!((table(document, front).row_count, table(document, rear).row_count), (30, 30), "{format:?} {state}");
                assert_eq!((rows(document, front), rows(document, rear)), (vec![(0, 0, 29)], vec![(0, 0, 19), (1, 20, 29)]), "{format:?} {state}");
            }
        }
    }

    /// Splits Hangul's file saved before 표 나누기 at the row Hangul split it and compares every
    /// paragraph's lines and every table's height with the file Hangul saved after it, live and
    /// saved in both formats; the second table is in the paragraph right after the first.
    fn splits_like_hanguls_file(label: &str, before: &[u8], after: &[u8], formats: &[DocumentFormat]) {
        let lines = |document: &Document| document.inner.core.document().sections[0].paragraphs.iter()
            .map(|paragraph| paragraph.line_segs.iter().map(|line| line.vertical_pos).collect::<Vec<_>>()).collect::<Vec<_>>();
        let heights = |document: &Document| document.inner.core.document().sections[0].paragraphs.iter()
            .flat_map(|paragraph| paragraph.controls.iter()).filter_map(|control| match control {
                Control::Table(table) => Some(table.common.height),
                _ => None,
            }).collect::<Vec<_>>();
        let hangul = open_document(after).unwrap();
        let anchor = hangul.inner.core.document().sections[0].paragraphs.iter()
            .position(|paragraph| paragraph.controls.iter().any(|control| matches!(control, Control::Table(_)))).unwrap();
        let row = table(&hangul, table_in(&hangul, anchor)).row_count;
        let (hangul_lines, hangul_heights) = (lines(&hangul), heights(&hangul));
        for &format in formats {
            let mut document = open_document(&open_document(before).unwrap().encode(format).unwrap()).unwrap();
            let front = table_in(&document, anchor);
            let rear = document.split_table_at_row(front, row).unwrap_or_else(|error| panic!("{label} {format:?}: {error:?}"));
            assert_eq!(rear.anchor.paragraph, anchor + 1, "{label} {format:?}");
            for (state, document) in [("live", &document), ("saved", &open_document(&document.encode(format).unwrap()).unwrap())] {
                assert_eq!(heights(document), hangul_heights, "{label} {format:?} {state}");
                assert_eq!(lines(document), hangul_lines, "{label} {format:?} {state}");
            }
        }
    }

    /// Hangul 2024 (12-18, private COM instance, `TableSplitTable`, HWP before and after) split
    /// 8×3 tables above row 4: after three lines in two 배분 columns (with and without 나누지 않음)
    /// it levels the columns, the second table at the top of the second column (0) and "after"
    /// below it (6976); after 75 lines in two 신문 or 배분 columns (the first table at 54400) the
    /// second table goes on to the next page and stores its first part, 4 of its 5 rows (5128),
    /// "after" below its last part (신문 1848) or starting the leveled second column (배분 0).
    #[test]
    fn balanced_columns_and_a_second_table_low_in_a_column_split_like_hanguls() {
        let fixtures: [(&str, &[u8], &[u8]); 4] = [
            ("balanced", include_bytes!("../../../tests/fixtures/hangul-table-split-balanced-at-four-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-balanced-at-four.hwp")),
            ("balanced no break", include_bytes!("../../../tests/fixtures/hangul-table-split-balanced-nobreak-at-four-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-balanced-nobreak-at-four.hwp")),
            ("balanced low", include_bytes!("../../../tests/fixtures/hangul-table-split-balanced-low-at-four-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-balanced-low-at-four.hwp")),
            ("columns low", include_bytes!("../../../tests/fixtures/hangul-table-split-cols-low-at-four-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-cols-low-at-four.hwp")),
        ];
        for (label, before, after) in fixtures {
            splits_like_hanguls_file(label, before, after, &FORMATS);
        }
    }

    /// Hangul 2024 (12-19, private COM instance) split a 90×3 table not kept in the page (쪽 영역
    /// 안으로 제한 off) after five lines in two 신문 columns: above row 46 the first table goes on in
    /// the second column of page 2 and the second table starts the second column of page 1 (0, the
    /// empty paragraph after it at 58256); above row 20 the second table follows the first in the
    /// first column (32924), stores the 25 rows that fit there (32050) and the empty paragraph
    /// after it starts the second column (0). Jueony splits the files Hangul saved before alike,
    /// with no empty paragraph between the tables, and so the 12-17 files of such tables.
    #[test]
    fn tables_not_kept_in_the_page_split_in_columns_like_hanguls() {
        tables_not_kept_in_the_page_split_in_columns();
    }

    /// Hangul's own file of the split above row 20 (12-19): a whole 19-row table at 8000 and the
    /// second table at 32924 in the first column, 25 of its rows there. The engine drew both 3000
    /// units higher and so painted 27 rows of the second table in the column.
    #[test]
    fn tables_not_kept_in_the_page_draw_where_their_lines_are_in_columns() {
        use ::rhwp::renderer::render_tree::RenderNodeType;
        let files: [&[u8]; 2] = [
            include_bytes!("../../../tests/fixtures/hangul-table-split-flow-off-cols-at-twenty.hwp"),
            include_bytes!("../../../tests/fixtures/hangul-table-split-flow-off-cols-at-twenty.hwpx"),
        ];
        for (index, bytes) in files.into_iter().enumerate() {
            let document = open_document(bytes).unwrap();
            let core = &document.inner.core;
            let section = &core.document().sections[0];
            let body = ::rhwp::model::page::PageAreas::from_page_def(&section.section_def.page_def).body_area;
            let tree = core.build_page_render_tree(0).unwrap();
            let mut tops = Vec::new();
            let mut stack = vec![&tree.root];
            while let Some(node) = stack.pop() {
                if let RenderNodeType::Table(table) = &node.node_type {
                    if table.cell_context.is_none() {
                        tops.push((table.para_index.unwrap(), (node.bbox.y * 7200.0 / 96.0).round() as i64));
                        continue;
                    }
                }
                stack.extend(node.children.iter());
            }
            tops.sort();
            let expected: Vec<(usize, i64)> = [5usize, 6].into_iter().map(|paragraph| {
                let host = &section.paragraphs[paragraph];
                let Some(Control::Table(table)) = host.controls.first() else { panic!("file {index}: no table in {paragraph}") };
                (paragraph, i64::from(body.top) + i64::from(host.line_segs[0].vertical_pos) + i64::from(table.outer_margin_top))
            }).collect();
            assert_eq!(tops.len(), 2, "file {index}: {tops:?}");
            for (found, wanted) in tops.iter().zip(&expected) {
                assert!(found.0 == wanted.0 && (found.1 - wanted.1).abs() <= 8, "file {index}: {tops:?} != {expected:?}");
            }
            let second = TableAddress { anchor: BodyParagraph { section: 0, paragraph: 6 }, control: 0 };
            assert_eq!(painted_rows(core, second).unwrap(), vec![(0, 0, 24), (1, 25, 70)], "file {index}");
        }
    }

    fn tables_not_kept_in_the_page_split_in_columns() {
        splits_like_hanguls_file("at 46 hwpx", include_bytes!("../../../tests/fixtures/hangul-table-split-flow-off-cols-at-forty-six-before.hwpx"),
            include_bytes!("../../../tests/fixtures/hangul-table-split-flow-off-cols-at-forty-six.hwpx"), &[DocumentFormat::Hwpx]);
        splits_like_hanguls_file("at 46 hwp", include_bytes!("../../../tests/fixtures/hangul-table-split-flow-off-cols-at-forty-six-before.hwp"),
            include_bytes!("../../../tests/fixtures/hangul-table-split-flow-off-cols-at-forty-six.hwp"), &[DocumentFormat::Hwp]);
        splits_like_hanguls_file("at 20 hwpx", include_bytes!("../../../tests/fixtures/hangul-table-split-flow-off-cols-at-twenty-before.hwpx"),
            include_bytes!("../../../tests/fixtures/hangul-table-split-flow-off-cols-at-twenty.hwpx"), &[DocumentFormat::Hwpx]);
        splits_like_hanguls_file("at 20 hwp", include_bytes!("../../../tests/fixtures/hangul-table-split-flow-off-cols-at-twenty-before.hwp"),
            include_bytes!("../../../tests/fixtures/hangul-table-split-flow-off-cols-at-twenty.hwp"), &[DocumentFormat::Hwp]);
        let files: [&[u8]; 5] = [
            include_bytes!("../../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-2col.hwpx"),
            include_bytes!("../../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-2col-last.hwpx"),
            include_bytes!("../../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-header-2col.hwpx"),
            include_bytes!("../../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-table-2col.hwpx"),
            include_bytes!("../../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-header-150rows-2col.hwpx"),
        ];
        for (index, bytes) in files.into_iter().enumerate() {
            let mut document = open_document(bytes).unwrap();
            let anchor = document.inner.core.document().sections[0].paragraphs.iter()
                .position(|paragraph| paragraph.controls.iter().any(|control| matches!(control, Control::Table(_)))).unwrap();
            let front = table_in(&document, anchor);
            let (count, rows) = (paragraphs(&document), table(&document, front).row_count);
            let rear = document.inner.split_table_once(front, rows / 2, false).unwrap_or_else(|error| panic!("file {index}: {error:?}"));
            assert_eq!((rear.anchor.paragraph, paragraphs(&document)), (anchor + 1, count + 1), "file {index}");
        }
    }
}
