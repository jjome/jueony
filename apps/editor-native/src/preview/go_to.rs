//! 찾아가기 (Alt+G): moves the caret to the start of a page or a section and shows that page.

use super::*;

/// What a table calculation shortcut works out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CellAggregate {
    Sum,
    Average,
    Product,
}

/// How far a cell stands along the way to the left (`left`) or to the right, for picking the next.
fn beside(region: &jueony_editor_native::TableCellRegion, left: bool) -> f64 {
    if left { -(region.bounds.x + region.bounds.width) } else { region.bounds.x }
}

/// A cell's text as a number, with thousands separators and spaces ignored.
fn cell_number(text: &str) -> Option<f64> {
    let plain: String = text.chars().filter(|ch| !matches!(ch, ',' | ' ' | '\t')).collect();
    plain.parse::<f64>().ok().filter(|value| value.is_finite())
}

/// The value Hangul shows, with thousands separators: an average in its `%.2f,` (two places), a
/// sum or product in its `%g,` (every whole digit and at most six decimals, without trailing
/// zeros: 1,200,030, 3.375, 2.234568). Measured in Hangul 2024 on 2026-12-13.
fn aggregate_text(aggregate: CellAggregate, values: &[f64]) -> String {
    let value = match aggregate {
        CellAggregate::Sum => values.iter().sum(),
        CellAggregate::Average => values.iter().sum::<f64>() / values.len() as f64,
        CellAggregate::Product => values.iter().product(),
    };
    let text = if aggregate == CellAggregate::Average {
        format!("{value:.2}")
    } else {
        let text = format!("{value:.6}");
        let text = text.trim_end_matches('0');
        text.strip_suffix('.').unwrap_or(text).to_owned()
    };
    // A result that rounds to zero is shown without a minus sign.
    let text = match text.strip_prefix('-') {
        Some(digits) if digits.bytes().all(|byte| byte == b'0' || byte == b'.') => digits.to_owned(),
        _ => text,
    };
    let (sign, unsigned) = text.strip_prefix('-').map_or(("", text.as_str()), |digits| ("-", digits));
    let (whole, fraction) = unsigned.split_once('.').map_or((unsigned, None), |(whole, fraction)| (whole, Some(fraction)));
    let mut grouped = sign.to_owned();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if let Some(fraction) = fraction {
        grouped.push('.');
        grouped.push_str(fraction);
    }
    grouped
}

/// The number format Hangul stores with each aggregate's calculation field.
fn aggregate_precision(aggregate: CellAggregate) -> jueony_editor_native::TablePrecision {
    match aggregate {
        CellAggregate::Average => jueony_editor_native::TablePrecision::TwoDecimals,
        CellAggregate::Sum | CellAggregate::Product => jueony_editor_native::TablePrecision::General,
    }
}

impl Preview {
    /// How many sections the body has.
    pub(crate) fn body_section_count(&self) -> usize {
        (0..4096).take_while(|section| self.editor.paragraph(self.version, Paragraph { section: *section, index: 0 }).is_ok()).count()
    }

    /// The first body position of page `index` (0-based): the first body text the page shows,
    /// or the start of the first section for a page without body text.
    pub(crate) fn page_start_position(&self, index: u32) -> Result<TextPosition, DocumentError> {
        let page = document_page(&self.editor, self.version, index)?;
        let mut runs: Vec<_> = page.text.iter().filter(|run| !run.text.is_empty()).collect();
        runs.sort_by(|a, b| a.bounds.y.total_cmp(&b.bounds.y).then(a.bounds.x.total_cmp(&b.bounds.x)));
        for run in runs {
            let (x, y) = (run.bounds.x + run.bounds.width.min(0.5) / 2.0, run.bounds.y + run.bounds.height / 2.0);
            if let Ok(Some(at)) = self.editor.hit_test_body(self.version, index, x, y) {
                let start = TextPosition { paragraph: at.paragraph, byte: 0 };
                // A paragraph that began on an earlier page keeps the caret where this page starts.
                let on_page = self.editor.caret_rect(self.version, start).is_ok_and(|rect| rect.page_index == index);
                return Ok(if on_page { start } else { at });
            }
        }
        if index == 0 {
            return Ok(TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 });
        }
        Err(DocumentError::InvalidPageRange)
    }

    /// The start of section `section` (0-based).
    pub(crate) fn section_start_position(&self, section: usize) -> Result<TextPosition, DocumentError> {
        let paragraph = Paragraph { section, index: 0 };
        self.editor.paragraph(self.version, paragraph)?;
        Ok(TextPosition { paragraph, byte: 0 })
    }

    /// 줄 간격 넓게·좁게 (Alt+Shift+Z / Alt+Shift+A): `delta` percent on the caret's paragraph, or
    /// on each paragraph of a selection, kept between 0% and 500% as in Hangul. Returns whether one changed.
    pub(crate) fn step_body_line_spacing(&mut self, delta: i32) -> Result<bool, DocumentError> {
        if let Some(target) = self.story_format_target() {
            let paragraphs = jueony_editor_native::text_format::ParagraphChange { line_spacing_step: delta, ..Default::default() };
            return self.apply_format(&jueony_editor_native::text_format::FormatRequest::paragraphs(target, paragraphs));
        }
        if self.cell_focus.is_some() || self.cell_view_active() || self.has_picture_focus() || self.has_rectangle_focus()
            || self.equation_focus.is_some() || self.text_box_focus.is_some() || self.has_read_only_body_span()
        {
            return Err(DocumentError::Unsupported);
        }
        let (caret, anchor) = (self.caret, self.selection.anchor().unwrap_or(self.caret));
        let (first, last) = match self.selection.span(self.caret) {
            Ok(Some(span)) if span.start.paragraph.section == span.end.paragraph.section => (span.start.paragraph, span.end.paragraph),
            _ => (caret.paragraph, caret.paragraph),
        };
        let mut version = self.version;
        for index in first.index..=last.index {
            let paragraph = Paragraph { section: first.section, index };
            let current = self.editor.body_percent_line_spacing(version, paragraph)?;
            let next = (current + delta).clamp(0, 500);
            if next != current {
                version = self.editor.set_body_percent_line_spacing(version, paragraph, next)?;
            }
        }
        if version == self.version {
            return Ok(false);
        }
        self.refresh_formatted_body(version);
        self.set_body_selection(caret, anchor, true);
        Ok(true)
    }

    /// The height of the caret's line, in page units.
    pub(crate) fn caret_line_height(&self) -> Option<f64> {
        self.editor.caret_rect(self.version, self.caret).ok().map(|rect| rect.height)
    }

    fn plain_body_caret(&self) -> bool {
        self.cell_focus.is_none() && !self.cell_view_active() && self.merged_cell.is_none() && !self.has_picture_focus()
            && !self.has_rectangle_focus() && self.equation_focus.is_none() && self.text_box_focus.is_none()
            && !self.has_read_only_body_span() && !self.block_selection_active() && self.pending_high_surrogate.is_none()
    }

    /// The body position one visual line above or below `from`, at about the same x, crossing
    /// paragraphs and pages as Hangul's ↑ and ↓ do. None at the first or last line. In vertical
    /// text `x` is the place down the line and the next line stands to the left.
    pub(super) fn body_line_neighbour(&self, from: TextPosition, x: f64, down: bool) -> Option<TextPosition> {
        let rect = self.editor.caret_rect(self.version, from).ok()?;
        let height = if rect.height.is_finite() && rect.height > 0.0 { rect.height } else { 10.0 };
        let different_line = |at: TextPosition| {
            self.editor.caret_rect(self.version, at).ok().is_some_and(|probe| {
                probe.page_index != rect.page_index
                    || if down { probe.line() > rect.line() + height / 2.0 } else { probe.line() < rect.line() - height / 2.0 }
            })
        };
        // Probe below or above the line in half-line steps, so wider line spacing is crossed too.
        for step in 1..=12 {
            let offset = height * (0.5 + f64::from(step) * 0.5);
            let (px, py) = rect.point(x, if down { rect.line() + offset } else { rect.line() + height - offset });
            if px < 0.0 || py < 0.0 {
                break;
            }
            if let Ok(Some(at)) = self.editor.hit_test_body(self.version, rect.page_index, px, py) {
                if different_line(at) {
                    // A probe in the gap between lines can land beside the column; ask again
                    // through the middle of the line it found.
                    let line = self.editor.caret_rect(self.version, at).ok()?;
                    let (px, py) = line.point(x, line.line() + line.height / 2.0);
                    let settled = self.editor.hit_test_body(self.version, line.page_index, px, py).ok().flatten();
                    return Some(settled.filter(|settled| different_line(*settled)).unwrap_or(at));
                }
            }
        }
        // Then the nearest line of the next or previous page.
        let count = self.page_count().ok()?;
        let page_index = if down { rect.page_index.checked_add(1).filter(|page| *page < count)? } else { rect.page_index.checked_sub(1)? };
        let page = document_page(&self.editor, self.version, page_index).ok()?;
        let mut runs: Vec<_> = page.text.iter().filter(|run| !run.text.is_empty()).collect();
        let across = |bounds: &jueony_editor_native::PageRect| if rect.turned { -(bounds.x + bounds.width) } else { bounds.y };
        runs.sort_by(|a, b| across(&a.bounds).total_cmp(&across(&b.bounds)));
        if !down {
            runs.reverse();
        }
        runs.into_iter().find_map(|run| {
            let thickness = if rect.turned { run.bounds.width } else { run.bounds.height };
            let (px, py) = rect.point(x, across(&run.bounds) + thickness / 2.0);
            self.editor.hit_test_body(self.version, page_index, px, py).ok().flatten()
        })
    }

    /// 표 빠져나가기 (Shift+Esc): from a cell or a cell block of a top-level table the caret goes
    /// just after the table, at the end of the paragraph that holds it, as in Hangul.
    pub(crate) fn leave_table(&mut self) -> bool {
        let Some((path, _)) = self.cell_view_location() else { return false };
        if !path.owners().is_empty() {
            return false;
        }
        let anchor = path.root().anchor;
        // Where the holding paragraph takes no caret, the paragraph after the table does.
        let after = anchor.index.checked_add(1).map(|index| TextPosition { paragraph: Paragraph { index, ..anchor }, byte: 0 });
        let end = self.editor.paragraph(self.version, anchor).ok().map(|text| TextPosition { paragraph: anchor, byte: text.len() });
        for target in [end, after].into_iter().flatten() {
            if self.editor.caret_rect(self.version, target).is_ok() && self.set_body_selection(target, target, true).is_some() {
                self.clear_wrapped_line_end();
                return true;
            }
        }
        false
    }

    /// Puts the caret in the cell `region` coming from the right (`left`) or the left of it at the
    /// height `y`.
    fn enter_cell_beside(&mut self, region: &jueony_editor_native::TableCellRegion, y: f64, left: bool) -> Option<BodyCaretRect> {
        let bounds = region.bounds;
        let y = y.clamp(bounds.y + 1.0, (bounds.y + bounds.height - 1.0).max(bounds.y + 1.0));
        let x = if left { bounds.x + bounds.width - 2.0 } else { bounds.x + 2.0 };
        let caret = self.cell_hit(x, y).or_else(|| self.cell_hit(bounds.x + bounds.width / 2.0, y)).unwrap_or(CellTextPosition {
            paragraph: CellParagraph { table: region.table, row: region.row, column: region.column, paragraph: 0 }, byte: 0,
        });
        self.set_cell_selection(caret, caret.byte)?;
        let rect = self.editor.cell_caret_rect(self.version, caret).ok()?;
        Some(BodyCaretRect { page_index: rect.page_index, x: rect.x, y: rect.y, height: rect.height, turned: rect.turned })
    }

    /// Out of the table in paragraph `anchor`: to the start of the paragraph after it or the end of
    /// the one before.
    fn leave_table_for_body(&mut self, anchor: Paragraph, down: bool) -> Option<BodyCaretRect> {
        let index = if down { anchor.index.checked_add(1)? } else { anchor.index.checked_sub(1)? };
        let paragraph = Paragraph { index, ..anchor };
        let text = self.editor.paragraph(self.version, paragraph).ok()?;
        let target = TextPosition { paragraph, byte: if down { 0 } else { text.len() } };
        self.cell_focus = None;
        self.set_body_selection(target, target, true)?;
        self.clear_wrapped_line_end();
        self.editor.caret_rect(self.version, target).ok()
    }

    /// ↑/↓ through a top-level table as Hangul's caret goes: from the body into the cell under the
    /// caret, a line within the cell, then the cell above or below, and out of the table after its
    /// first or last row. In vertical text `down` is to the left, to the next line. None when no
    /// table is involved; the body move handles that.
    pub(crate) fn move_vertical_through_table(&mut self, down: bool) -> Option<BodyCaretRect> {
        let page = self.page.as_ref()?.clone();
        // A merged cell is a cell of the table for ↑/↓ too (12-17).
        let regions: Vec<_> = page.table_cells.iter().chain(&page.merged_cells).cloned().collect();
        let enter = |preview: &mut Self, region: &jueony_editor_native::TableCellRegion, x: f64| -> Option<BodyCaretRect> {
            let bounds = region.bounds;
            let x = x.clamp(bounds.x + 1.0, bounds.x + bounds.width - 1.0);
            let y = if down { bounds.y + 2.0 } else { bounds.y + bounds.height - 2.0 };
            let caret = preview.cell_hit(x, y).or_else(|| preview.cell_hit(x, bounds.y + bounds.height / 2.0))
                .or_else(|| Some(CellTextPosition { paragraph: CellParagraph { table: region.table, row: region.row, column: region.column, paragraph: 0 }, byte: 0 }))?;
            preview.set_cell_selection(caret, caret.byte)?;
            let rect = preview.editor.cell_caret_rect(preview.version, caret).ok()?;
            Some(BodyCaretRect { page_index: rect.page_index, x: rect.x, y: rect.y, height: rect.height, turned: rect.turned })
        };
        if let Some(cell) = self.cell_focus.filter(|_| !self.cell_view_active() && self.merged_cell.is_none()) {
            let caret = cell.caret;
            let rect = self.editor.cell_caret_rect(self.version, caret).ok()?;
            let current = regions.iter().find(|region| {
                region.table == caret.paragraph.table && region.row == caret.paragraph.row && region.column == caret.paragraph.column
            })?.clone();
            // Another line of the same cell first, through all its paragraphs (12-16).
            let bounds = current.bounds;
            if let Some(next) = self.cell_line_neighbour(caret, down) {
                self.set_cell_selection(next, next.byte)?;
                let line = self.editor.cell_caret_rect(self.version, next).ok()?;
                return Some(BodyCaretRect { page_index: line.page_index, x: line.x, y: line.y, height: line.height, turned: line.turned });
            }
            // In vertical cells the next line is to the left: so is the next cell.
            if rect.turned {
                let y = rect.y.clamp(bounds.y, bounds.y + bounds.height - 0.5);
                let neighbour = regions.iter().filter(|region| {
                    region.table == current.table && region.bounds.y <= y && y < region.bounds.y + region.bounds.height
                        && if down { region.bounds.x + region.bounds.width <= bounds.x + 0.5 } else { region.bounds.x >= bounds.x + bounds.width - 0.5 }
                }).min_by(|a, b| beside(a, down).total_cmp(&beside(b, down))).cloned();
                if let Some(region) = neighbour {
                    return self.enter_cell_beside(&region, y, down);
                }
                return self.leave_table_for_body(current.table.anchor, down);
            }
            // Then the cell above or below in the same column.
            let column_x = if rect.turned { bounds.x + bounds.width / 2.0 } else { rect.x };
            let neighbour = regions.iter().filter(|region| {
                region.table == current.table && region.bounds.x <= column_x && column_x < region.bounds.x + region.bounds.width
                    && if down { region.bounds.y >= bounds.y + bounds.height - 0.5 } else { region.bounds.y + region.bounds.height <= bounds.y + 0.5 }
            }).min_by(|a, b| {
                let key = |region: &&jueony_editor_native::TableCellRegion| if down { region.bounds.y } else { -region.bounds.y };
                key(a).total_cmp(&key(b))
            }).cloned();
            if let Some(region) = neighbour {
                return enter(self, &region, column_x);
            }
            // Out of the table: the paragraph after or before the one that holds it.
            return self.leave_table_for_body(current.table.anchor, down);
        }
        if !self.plain_body_caret() || self.selection.anchor().is_some_and(|anchor| anchor != self.caret) {
            return None;
        }
        // From the body: a table row between this line and the next body line takes the caret.
        let rect = self.editor.caret_rect(self.version, self.caret).ok()?;
        if rect.page_index != page.index {
            return None;
        }
        // Vertical text meets a table standing to the left of its line on the way to the next one.
        if rect.turned {
            let next_body = self.body_line_neighbour(self.caret, rect.y, down)
                .and_then(|next| self.editor.caret_rect(self.version, next).ok())
                .filter(|next| next.page_index == page.index);
            let between = |region: &&jueony_editor_native::TableCellRegion| {
                let (left, right) = (region.bounds.x, region.bounds.x + region.bounds.width);
                if down {
                    right <= rect.x + 0.5 && next_body.is_none_or(|next| right > next.x + next.height + 0.5)
                } else {
                    left >= rect.x + rect.height - 0.5 && next_body.is_none_or(|next| left < next.x - 0.5)
                }
            };
            let nearest = regions.iter().filter(between).min_by(|a, b| beside(a, down).total_cmp(&beside(b, down)))?.clone();
            // The cell of that column the caret stands beside, or the nearest one.
            let distance = |region: &jueony_editor_native::TableCellRegion| {
                let (top, bottom) = (region.bounds.y, region.bounds.y + region.bounds.height);
                if rect.y < top { top - rect.y } else if rect.y > bottom { rect.y - bottom } else { 0.0 }
            };
            let cell = regions.iter().filter(|region| region.table == nearest.table && (beside(region, down) - beside(&nearest, down)).abs() < 0.5)
                .min_by(|a, b| distance(a).total_cmp(&distance(b)))?.clone();
            return self.enter_cell_beside(&cell, rect.y, down);
        }
        let x = rect.x;
        let next_body = self.body_line_neighbour(self.caret, x, down)
            .and_then(|next| self.editor.caret_rect(self.version, next).ok())
            .filter(|next| next.page_index == page.index);
        let between = |region: &&jueony_editor_native::TableCellRegion| {
            let bounds = region.bounds;
            let beyond = if down { bounds.y >= rect.y + rect.height - 0.5 } else { bounds.y + bounds.height <= rect.y + 0.5 };
            let before_next = next_body.is_none_or(|next| if down { bounds.y < next.y } else { bounds.y + bounds.height > next.y + next.height });
            beyond && before_next && bounds.x <= x.max(bounds.x) && x.min(bounds.x + bounds.width - 1.0) < bounds.x + bounds.width
        };
        let row = regions.iter().filter(between).min_by(|a, b| {
            let key = |region: &&jueony_editor_native::TableCellRegion| if down { region.bounds.y } else { -(region.bounds.y + region.bounds.height) };
            key(a).total_cmp(&key(b))
        })?.clone();
        // The cell of that row under the caret, or the nearest one.
        let in_row = regions.iter().filter(|region| region.table == row.table && (region.bounds.y - row.bounds.y).abs() < 0.5);
        let cell = in_row.min_by(|a, b| {
            let distance = |region: &&jueony_editor_native::TableCellRegion| {
                if x < region.bounds.x { region.bounds.x - x } else if x > region.bounds.x + region.bounds.width { x - region.bounds.x - region.bounds.width } else { 0.0 }
            };
            distance(a).total_cmp(&distance(b))
        })?.clone();
        enter(self, &cell, x)
    }

    /// 한 줄 위·아래로 (↑/↓), or `lines` of them for 한 화면 앞·뒤로 (PageUp/PageDown). Shift keeps
    /// the anchor and extends the block. Returns where the caret went, or None when it stays.
    pub(crate) fn move_body_visual_lines(&mut self, down: bool, extend: bool, lines: usize) -> Option<BodyCaretRect> {
        if !self.plain_body_caret() || self.has_ordered_object_selection() {
            return None;
        }
        let anchor = if extend { self.selection.anchor().unwrap_or(self.caret) } else { self.caret };
        // A hair left of the caret, so a column exactly on a character edge keeps the left side
        // of that edge as Hangul does.
        let x = self.editor.caret_rect(self.version, self.caret).ok()?.along() - 0.25;
        let mut target = self.caret;
        for _ in 0..lines.max(1) {
            match self.body_line_neighbour(target, x, down) {
                Some(next) => target = next,
                None => break,
            }
        }
        if target == self.caret {
            // At the first or last line Hangul goes to the line's start or end.
            let edge = if down {
                let text = self.editor.paragraph(self.version, target.paragraph).ok()?;
                TextPosition { byte: text.len(), ..target }
            } else {
                TextPosition { byte: 0, ..target }
            };
            if lines > 1 && edge != target {
                target = edge;
            } else {
                return None;
            }
        }
        let destination = self.editor.caret_rect(self.version, target).ok()?;
        let page = document_page(&self.editor, self.version, destination.page_index).ok()?;
        self.set_body_selection(target, if extend { anchor } else { target }, true)?;
        self.clear_wrapped_line_end();
        self.page = Some(page);
        Some(destination)
    }

    /// 한 단어 왼쪽·오른쪽으로, 문단 나눔 포함 (Alt+Shift+← / Alt+Shift+→): Ctrl+←/→ that also steps
    /// over a paragraph break to the next paragraph's start or the previous one's end.
    pub(crate) fn move_body_word_across(&mut self, forward: bool) -> Option<BodyCaretRect> {
        let before = self.caret;
        if let Some(rect) = self.move_body_word(forward) {
            if self.caret != before {
                return Some(rect);
            }
        }
        if !self.allows_body_line_caret_move() {
            return None;
        }
        let paragraph = self.adjacent_editable_body_paragraph(forward)?;
        let byte = if forward { 0 } else { self.editor.paragraph(self.version, paragraph).ok()?.len() };
        let target = TextPosition { paragraph, byte };
        let rect = self.editor.caret_rect(self.version, target).ok()?;
        self.set_body_selection(target, target, true)?;
        self.clear_wrapped_line_end();
        Some(rect)
    }

    /// 문단 위·아래로 이동 (Alt+Shift+↑ / Alt+Shift+↓): the caret's paragraph changes places with the
    /// one above or below, its letters, character shapes and paragraph shape going with it as in
    /// Hangul 2024 (12-22: a 170% paragraph moved under a 160% one keeps its 170%), and is left
    /// selected in its new place as Hangul leaves it. Returns false at the first or last paragraph.
    pub(crate) fn move_body_paragraph_text(&mut self, down: bool) -> Result<bool, DocumentError> {
        use jueony_editor_native::clip_model::{ClipContent, ClipEdit, ClipPlace, ClipRead, ClipSource, ClipSpot, ShapeCopyParts};
        if !self.plain_body_caret() || self.has_body_span() || self.has_ordered_object_selection() {
            return Err(DocumentError::Unsupported);
        }
        let current = self.caret.paragraph;
        let Some(other) = self.adjacent_editable_body_paragraph(down) else { return Ok(false) };
        if other.section != current.section {
            return Err(DocumentError::Unsupported);
        }
        let moving = self.editor.paragraph(self.version, current)?.to_owned();
        self.editor.check_document_edit_policy(self.version)?;
        let (upper, lower) = if down { (current, other) } else { (other, current) };
        let at = |paragraph: Paragraph, byte: usize| ClipSpot { anchor: paragraph, path: Vec::new(), byte };
        let below = |paragraph: Paragraph, by: usize| Paragraph { section: paragraph.section, index: paragraph.index + by };
        let mut version = self.version;
        // Each paragraph's 문단 모양, to put back where the paragraph lands: a piece pasted
        // at a paragraph's start takes that paragraph's shape.
        let sample = |version, paragraph| self.editor.clip_read(version, ClipRead::Shapes { at: &at(paragraph, 0), cell: false })
            .map(|piece| piece.document);
        let (upper_shape, lower_shape) = (sample(version, upper)?, sample(version, lower)?);
        // The lower paragraph with its break goes above the upper one; a last paragraph is given a
        // break for the move, which goes again after it.
        let last = self.editor.paragraph(version, below(lower, 1)).is_err();
        if last {
            let end = self.editor.paragraph(version, lower)?.len();
            version = self.editor.split_paragraph(version, TextPosition { paragraph: lower, byte: end })?.version;
        }
        let source = ClipSource::Text { start: at(lower, 0), end: at(below(lower, 1), 0) };
        let piece = self.editor.clip_read(version, ClipRead::Piece(&source))?;
        version = self.editor.clip_edit(version, ClipEdit::Delete(&source))?.0;
        let place = ClipPlace::Text { start: at(upper, 0), end: at(upper, 0) };
        version = self.editor.clip_edit(version, ClipEdit::Paste { content: ClipContent::Piece(&piece.document), place: &place })?.0;
        if last {
            let moved_down = below(upper, 1);
            let end = self.editor.paragraph(version, moved_down)?.len();
            let extra = ClipSource::Text { start: at(moved_down, end), end: at(below(upper, 2), 0) };
            version = self.editor.clip_edit(version, ClipEdit::Delete(&extra))?.0;
        }
        // Hangul 2024 (12-22) moves a paragraph's shape with it, but a last paragraph moved up
        // leaves its shape on the paragraph that becomes last too.
        let parts = ShapeCopyParts { paragraphs: true, ..ShapeCopyParts::default() };
        let upper_lands = if last && !down { &lower_shape } else { &upper_shape };
        for (paragraph, shape) in [(upper, &lower_shape), (below(upper, 1), upper_lands)] {
            let end = self.editor.paragraph(version, paragraph)?.len();
            let target = ClipSource::Text { start: at(paragraph, 0), end: at(paragraph, end) };
            if let Ok((changed, _)) = self.editor.clip_edit(version, ClipEdit::Shapes { sample: shape, parts, target: &target }) {
                version = changed;
            }
        }
        self.cancel_pending_input();
        let other = if down { below(upper, 1) } else { upper };
        let start = TextPosition { paragraph: other, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret: start }));
        self.set_body_selection(TextPosition { paragraph: other, byte: moving.len() }, start, true);
        Ok(true)
    }

    /// 문서의 처음·끝으로 (Ctrl+PageUp / Ctrl+PageDown).
    pub(crate) fn move_body_document_edge(&mut self, end: bool) -> Option<BodyCaretRect> {
        // From a table cell too: Hangul 2024 (12-23) goes to the document's start or end, not the cell's.
        if !self.plain_body_caret() && !self.block_selection_active() {
            self.leave_table();
        }
        if !self.plain_body_caret() {
            return None;
        }
        let target = if end {
            let section = self.body_section_count().checked_sub(1)?;
            let last = (0..1_000_000)
                .take_while(|index| self.editor.paragraph(self.version, Paragraph { section, index: *index }).is_ok())
                .last()?;
            let paragraph = Paragraph { section, index: last };
            TextPosition { paragraph, byte: self.editor.paragraph(self.version, paragraph).ok()?.len() }
        } else {
            TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 }
        };
        self.go_to_body_position(target).ok()?;
        // A document that begins with a table begins before it, as in Hangul 2024 (12-22).
        if !end && self.table_here() {
            self.set_ruby_side(false);
            return self.ruby_side_caret(0).or_else(|| self.editor.caret_rect(self.version, target).ok());
        }
        self.editor.caret_rect(self.version, target).ok()
    }

    /// 한 쪽 앞·뒤로 (Alt+PageUp / Alt+PageDown): the start of the previous or next page, or of
    /// this one when there is no other.
    pub(crate) fn move_body_page(&mut self, down: bool) -> Option<BodyCaretRect> {
        if !self.plain_body_caret() {
            return None;
        }
        let current = self.editor.caret_rect(self.version, self.caret).ok()?.page_index;
        let count = self.page_count().ok()?;
        let page = if down { (current + 1).min(count.saturating_sub(1)) } else { current.saturating_sub(1) };
        let target = self.page_start_position(page).ok()?;
        self.go_to_body_position(target).ok()?;
        self.editor.caret_rect(self.version, target).ok()
    }

    /// Whether the caret is in a cell (a merged one or one of a table in a cell too), where 표 안에
    /// 표 만들기 puts a table.
    pub(crate) fn can_insert_table_in_cell(&self) -> bool {
        self.body_cell_caret() || self.inserts_in_cell()
    }

    fn body_cell_caret(&self) -> bool {
        self.cell_focus.is_some() && !self.cell_view_active() && self.merged_cell.is_none()
    }

    /// A table at the caret of any cell, at any depth; the caret goes to its first cell.
    fn insert_table_in_any_cell(&mut self, rows: u16, columns: u16) -> Result<(), DocumentError> {
        use jueony_editor_native::view_preferences::NestedTableOwner;
        let (place, byte) = self.cell_insertion_point().ok_or(DocumentError::Unsupported)?;
        let (root, mut owners, cell) = match (self.active_cell_view(), self.cell_focus) {
            (Some(view), _) => match view.location {
                CellViewLocation::Caret { cell, .. } => (view.path.root(), view.path.owners().to_vec(), cell),
                CellViewLocation::Block { .. } => return Err(DocumentError::Unsupported),
            },
            (None, Some(focus)) => {
                let at = focus.caret.paragraph;
                (at.table, Vec::new(), CellCoordinate { row: at.row, column: at.column })
            }
            (None, None) => return Err(DocumentError::Unsupported),
        };
        let object = jueony_editor_native::text_format::StoryObject::Table { rows, columns };
        let (version, paragraph) = self.editor.insert_in_story(self.version, &place, byte, &object)?;
        self.cancel_pending_input();
        owners.push(NestedTableOwner { cell, paragraph: u32::try_from(paragraph).map_err(|_| DocumentError::InvalidRange)?, control: 0 });
        self.cell_view = None;
        self.cell_focus = None;
        self.refresh_story_page(version);
        let path = CellTablePath::new(root, &owners).map_err(|_| DocumentError::InvalidRange)?;
        let first = CellViewLocation::Caret { cell: CellCoordinate { row: 0, column: 0 }, paragraph: 0, byte: 0 };
        if self.set_cell_view(path, first).is_none() {
            self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: root.anchor, byte: 0 } }));
            self.show_notice("표를 만들었지만 새 표로 캐럿을 옮기지 못했습니다.");
        }
        Ok(())
    }

    /// 표 안에 표 만들기 (Ctrl+N,T in a cell): a table in the caret's cell, split at the caret as
    /// Hangul does; the caret goes to the new table's first cell.
    pub(crate) fn insert_table_in_cell(&mut self, rows: u16, columns: u16) -> Result<(), DocumentError> {
        if !self.can_insert_table_in_cell() {
            return Err(DocumentError::Unsupported);
        }
        if !self.body_cell_caret() {
            return self.insert_table_in_any_cell(rows, columns);
        }
        let here = self.cell_focus.ok_or(DocumentError::Unsupported)?.caret.paragraph;
        let at = CellTextPosition { paragraph: here, byte: self.active_byte() };
        let (version, holder) = match self.editor.insert_table_in_cell(self.version, at, rows, columns) {
            // A merged cell, or a paragraph with objects or fields in it.
            Err(DocumentError::Unsupported) => return self.insert_table_in_any_cell(rows, columns),
            made => made?,
        };
        self.cancel_pending_input();
        self.version = version;
        let owner = jueony_editor_native::view_preferences::NestedTableOwner {
            cell: CellCoordinate { row: holder.row, column: holder.column },
            paragraph: u32::try_from(holder.paragraph).map_err(|_| DocumentError::InvalidRange)?,
            control: 0,
        };
        let path = CellTablePath::new(holder.table, &[owner]).map_err(|_| DocumentError::InvalidRange)?;
        let first = CellViewLocation::Caret { cell: CellCoordinate { row: 0, column: 0 }, paragraph: 0, byte: 0 };
        if self.set_cell_view(path, first).is_none() {
            self.cell_focus = None;
            self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: holder.table.anchor, byte: 0 } }));
            self.show_notice("표를 만들었지만 새 표로 캐럿을 옮기지 못했습니다.");
        }
        Ok(())
    }

    /// Typing at the caret of a nested table's cell, as in the table 표 안에 표 만들기 makes. None
    /// when the caret is not in a nested table.
    pub(crate) fn type_in_nested_cell(&mut self, text: &str) -> Option<bool> {
        let focus = self.active_cell_view()?;
        if focus.path.owners().is_empty() {
            return None;
        }
        let CellViewLocation::Caret { cell, paragraph, .. } = focus.location else { return None };
        // After a 각주/미주 mark the text goes after it (12-18, as in a table cell).
        if let Some(typed) = self.type_after_nested_note(text) {
            if typed.is_err() {
                self.show_notice("현재 셀의 입력을 적용할 수 없습니다.");
            }
            return Some(true);
        }
        // In front of a 글자 겹치기 the text goes in front of it (12-17).
        if let Some(typed) = self.type_before_nested_overlap(text) {
            if typed.is_err() {
                self.show_notice("현재 셀의 입력을 적용할 수 없습니다.");
            }
            return Some(true);
        }
        let focus = self.active_cell_view()?;
        let (address, caret) = super::body_style_selection::nested_text_position(&focus.path, focus.location)?;
        let (path, version) = (focus.path.clone(), focus.version);
        let anchor = focus.text_anchor.map(|anchor| anchor as usize);
        let bytes = match anchor {
            Some(anchor) => anchor.min(caret)..anchor.max(caret),
            None => caret..caret,
        };
        // Typed over a block begun on a 각주/미주 mark's back side, the mark stays and the text
        // goes after it (12-18).
        let typed = if anchor.is_some_and(|anchor| anchor != caret && self.nested_block_keeps_mark(anchor, bytes.start)) {
            self.editor.type_nested_cell_text_after_marks(version, &address, bytes, text)
        } else {
            self.editor.type_nested_cell_text(version, &address, bytes, text)
        };
        match typed {
            Ok((version, byte)) => {
                self.version = version;
                self.cell_view = None;
                let location = CellViewLocation::Caret { cell, paragraph, byte: u32::try_from(byte).ok()? };
                if self.set_cell_view(path, location).is_none() {
                    self.show_notice("입력했지만 캐럿 위치를 갱신하지 못했습니다.");
                } else {
                    // Text typed in front of a 각주/미주 mark leaves the caret in front of it.
                    self.set_nested_note_side(false);
                }
            }
            Err(_) => self.show_notice("현재 셀의 입력을 적용할 수 없습니다."),
        }
        Some(true)
    }

    /// 가로·세로 합계, 평균, 곱 (Ctrl+Shift+H·V, J·B, K·N in a cell): the other cells of the caret's
    /// row (`across`) or column, read as numbers, give one value typed at the caret, as Hangul
    /// writes it: a sum or product with thousands separators, an average to two places.
    pub(crate) fn insert_cell_aggregate(&mut self, aggregate: CellAggregate, across: bool) -> Result<String, DocumentError> {
        let cell = self.cell_focus.filter(|_| !self.cell_view_active() && self.merged_cell.is_none()).ok_or(DocumentError::Unsupported)?;
        let here = cell.caret.paragraph;
        let page = self.page.as_ref().ok_or(DocumentError::Unsupported)?;
        // Hangul reads the cells before the caret's (LEFT, ABOVE), or after it (RIGHT, BELOW) when
        // none before hold a number.
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for region in page.table_cells.iter().filter(|region| {
            region.table == here.table
                && if across { region.row == here.row && region.column != here.column } else { region.column == here.column && region.row != here.row }
        }) {
            let address = CellParagraph { table: region.table, row: region.row, column: region.column, paragraph: 0 };
            // A cell holding a calculation field counts with the value it shows.
            let value = self.editor.cell_paragraph(self.version, address).ok().and_then(cell_number)
                .or_else(|| self.editor.stored_formula_parts(self.version, address).and_then(|(_, _, shown)| cell_number(shown)));
            if let Some(value) = value {
                let earlier = if across { region.column < here.column } else { region.row < here.row };
                if earlier { before.push(value) } else { after.push(value) }
            }
        }
        let (values, side) = match (before.is_empty(), across) {
            (false, true) => (before, "LEFT"),
            (false, false) => (before, "ABOVE"),
            (true, true) => (after, "RIGHT"),
            (true, false) => (after, "BELOW"),
        };
        if values.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        let text = aggregate_text(aggregate, &values);
        // In an empty cell the value goes in as Hangul's calculation field, so it follows the cells.
        let single = self.editor.cell_paragraph(self.version, CellParagraph { paragraph: 1, ..here }).is_err();
        let empty_cell = self.editor.cell_paragraph(self.version, here).is_ok_and(str::is_empty) && single;
        let function = match aggregate { CellAggregate::Sum => "SUM", CellAggregate::Average => "AVG", CellAggregate::Product => "PRODUCT" };
        let template = format!("={function}({side})");
        let precision = aggregate_precision(aggregate);
        let no_block = self.active_selection().is_ok_and(|range| range.is_none());
        if empty_cell && here.paragraph == 0 && no_block {
            let request = jueony_editor_native::TableFormulaFill {
                first: here, through: (here.row, here.column), template: &template, precision, group_thousands: true,
            };
            if let Ok(version) = self.editor.fill_table_formulas(self.version, request) {
                self.cancel_pending_input();
                self.publish_cell_caret(version, CellTextPosition { paragraph: here, byte: 0 });
                return Ok(text);
            }
        }
        // In a cell that already has text the field goes in at the caret, keeping the text around it.
        if single && here.paragraph == 0 && no_block && !empty_cell {
            let at = CellTextPosition { paragraph: here, byte: self.active_byte() };
            if let Ok(version) = self.editor.insert_table_formula_at(self.version, at, &template, &text, precision, true) {
                self.cancel_pending_input();
                self.publish_cell_caret(version, at);
                return Ok(text);
            }
        }
        let at = self.active_byte();
        let range = self.active_selection().map_err(|_| DocumentError::InvalidRange)?;
        let start = range.as_ref().map_or(at, |range| range.start);
        self.replace(range.unwrap_or(at..at), &text);
        // Hangul leaves the caret before the value it typed.
        if let Some(cell) = self.cell_focus {
            let caret = CellTextPosition { byte: start, ..cell.caret };
            self.set_cell_selection(caret, start);
        }
        Ok(text)
    }

    /// Where 계산식 (표 > 계산식, Ctrl+N,F) works: the caret in a plain cell of a body table, not in
    /// a cell view or a merged cell. Gives the cell's own 계산식, if it has one, which 고치기 opens.
    pub(crate) fn caret_cell_formula(&self) -> Option<Option<jueony_editor_native::CellFormula>> {
        // A selected merged cell takes one too, as in Hangul 2024 (12-16).
        if self.chosen_merged_cell().is_some() {
            return self.merged_cell_formula_target().map(|(_, found)| found);
        }
        let cell = self.cell_focus.filter(|_| !self.cell_view_active() && self.merged_cell.is_none())?;
        self.editor.cell_formula(self.version, cell.caret.paragraph).ok()
    }

    /// Where 계산식 works in the selected merged cell: the paragraph holding its 계산식 (with it),
    /// or else the end of its last paragraph, where a new one goes.
    fn merged_cell_formula_target(&self) -> Option<(CellTextPosition, Option<jueony_editor_native::CellFormula>)> {
        let first = self.chosen_merged_cell()?;
        let mut last = None;
        for paragraph in 0.. {
            let at = CellParagraph { paragraph, ..first };
            let Ok(text) = self.editor.story_paragraph_text(self.version, jueony_editor_native::StoryParagraph::Cell(at)) else { break };
            let end = CellTextPosition { paragraph: at, byte: text.len() };
            if let Ok(Some(found)) = self.editor.cell_formula(self.version, at) {
                return Some((end, Some(found)));
            }
            last = Some(end);
        }
        last.map(|end| (end, None))
    }

    /// 계산식's 설정: the caret cell's own 계산식 takes `formula` and the stored `format`, or a new one
    /// goes in at the caret, keeping the cell's text, as one edit. The caret stays where it was.
    pub(crate) fn set_caret_cell_formula(&mut self, formula: &str, format: &str) -> Result<(), DocumentError> {
        if let Some(first) = self.chosen_merged_cell() {
            let (at, _) = self.merged_cell_formula_target().ok_or(DocumentError::Unsupported)?;
            let version = self.editor.set_cell_formula(self.version, at, formula, format)?;
            self.cancel_pending_input();
            self.refresh_story_page(version);
            self.merged_cell = Some((version, first));
            return Ok(());
        }
        let cell = self.cell_focus.filter(|_| !self.cell_view_active() && self.merged_cell.is_none()).ok_or(DocumentError::Unsupported)?;
        let at = CellTextPosition { byte: self.active_byte(), ..cell.caret };
        let version = self.editor.set_cell_formula(self.version, at, formula, format)?;
        self.cancel_pending_input();
        // A changed value may be shorter than before: the caret stays inside the cell's text.
        let text = self.editor.cell_paragraph(version, at.paragraph).map(str::to_owned).unwrap_or_default();
        let mut byte = at.byte.min(text.len());
        while !text.is_char_boundary(byte) {
            byte -= 1;
        }
        self.publish_cell_caret(version, CellTextPosition { byte, ..at });
        Ok(())
    }

    /// 문서 끼워 넣기 (Ctrl+O): the file's body, tables and pictures go in at the caret, which then
    /// follows them. The engine refuses what it cannot carry and the document stays as it was.
    pub(crate) fn can_insert_document(&self) -> bool {
        self.plain_body_caret() && !self.has_body_span()
    }

    #[cfg(test)]
    pub(crate) fn insert_document_file(&mut self, bytes: &[u8]) -> Result<(), DocumentError> {
        if !self.can_insert_document() {
            return Err(DocumentError::Unsupported);
        }
        let receipt = self.editor.insert_document(self.version, self.caret, bytes)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    /// 메일 머지 필드 넣기: a field named `name` showing `{{name}}` at the caret, which then
    /// follows it.
    /// Where 메일 머지 필드 넣기 can go: a plain body caret, or a table cell's caret with no block.
    pub(crate) fn can_insert_mail_merge_field(&self) -> bool {
        if self.cell_focus.is_some() {
            self.active_selection().is_ok_and(|range| range.is_none())
        } else {
            self.can_insert_document()
        }
    }

    pub(crate) fn insert_mail_merge_field(&mut self, name: &str) -> Result<(), DocumentError> {
        // In a table cell the field goes in at the cell's caret, as Hangul allows.
        if let Some(cell) = self.cell_focus {
            if !self.active_selection().is_ok_and(|range| range.is_none()) {
                return Err(DocumentError::Unsupported);
            }
            let at = CellTextPosition { byte: self.active_byte(), ..cell.caret };
            let (version, after) = self.editor.insert_mail_merge_field_in_cell(self.version, at, name)?;
            self.cancel_pending_input();
            self.publish_cell_caret(version, after);
            return Ok(());
        }
        if !self.can_insert_document() {
            return Err(DocumentError::Unsupported);
        }
        let receipt = self.editor.insert_mail_merge_field(self.version, self.caret, name)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    /// 필드 입력 (Ctrl+K,E): the chosen field at the caret, which then follows its text.
    pub(crate) fn insert_field_input(&mut self, spec: &jueony_editor_native::FieldInputSpec, editable: bool) -> Result<(), DocumentError> {
        let object = |_: &Self| jueony_editor_native::text_format::StoryObject::Field { spec: spec.clone(), editable };
        if let Some(done) = self.put_in_cell(object) {
            return done;
        }
        if !self.can_insert_document() {
            return Err(DocumentError::Unsupported);
        }
        let receipt = self.editor.insert_field_input(self.version, self.caret, spec, editable)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    /// OLE 개체 삽입: the object goes in at the caret, placed 어울림 as in Hangul, and the caret
    /// follows it.
    pub(crate) fn insert_ole_object(&mut self, storage: &[u8], width: u32, height: u32, icon: bool, link: bool) -> Result<(), DocumentError> {
        if let Some(done) = self.insert_cell_ole(storage, (width, height), icon, link) {
            return done;
        }
        if !self.can_insert_document() {
            return Err(DocumentError::Unsupported);
        }
        let receipt = self.editor.insert_ole_object(self.version, self.caret, storage, width, height, icon, link)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    /// The names of the document's mail merge fields.
    pub(crate) fn mail_merge_fields(&self) -> Vec<String> {
        self.editor.mail_merge_fields(self.version).unwrap_or_default()
    }

    /// 메일 머지 만들기: the merged document as HWPX bytes.
    pub(crate) fn mail_merge(&self, records: &[crate::mail_merge_data::Record], continue_pages: bool) -> Result<Vec<u8>, DocumentError> {
        self.editor.mail_merge(self.version, records, continue_pages)
    }

    /// The paragraphs of another document, for a Hangul mail merge data file.
    pub(crate) fn document_lines(&mut self, bytes: &[u8]) -> Result<Vec<String>, DocumentError> {
        let version = self.editor.open_read_only_document(bytes)?;
        let mut lines = Vec::new();
        for section in 0.. {
            let mut index = 0;
            while let Ok(text) = self.editor.paragraph(version, jueony_editor_native::Paragraph { section, index }) {
                lines.push(text.to_owned());
                index += 1;
            }
            if index == 0 {
                break;
            }
        }
        let _ = self.editor.close_document(version);
        Ok(lines)
    }

    /// Puts the caret at `caret` and shows the page it is on.
    pub(crate) fn go_to_body_position(&mut self, caret: TextPosition) -> Result<(), DocumentError> {
        // A block, even one across paragraphs, gives way to the new caret as in Hangul.
        if !self.plain_body_caret() {
            return Err(DocumentError::Unsupported);
        }
        let index = self.editor.caret_rect(self.version, caret)?.page_index;
        let page = document_page(&self.editor, self.version, index)?;
        self.set_pointer_selection(caret, caret).ok_or(DocumentError::InvalidRange)?;
        self.clear_rectangle_focus();
        self.clear_picture_pair_focus();
        self.page = Some(page);
        Ok(())
    }
}

#[cfg(test)]
mod ole_tests {
    use super::*;

    #[test]
    fn an_embedded_file_goes_in_at_the_caret_and_survives_saving() {
        let folder = std::env::temp_dir().join(format!("jueony-ole-preview-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("embedded.txt");
        std::fs::write(&path, "개체").unwrap();
        let embedded = crate::ole_insert::embed_file(&path, false);
        let _ = std::fs::remove_dir_all(&folder);
        let embedded = embedded.unwrap();
        let mut preview = Preview::new().unwrap();
        for ch in "앞뒤".chars() {
            assert!(preview.insert_character(ch));
        }
        preview.caret.byte = "앞".len();
        assert_eq!(preview.insert_ole_object(&embedded.storage, embedded.width, embedded.height, false, false), Ok(()));
        // The page draws the object by the picture Windows stored with it.
        let page = preview.page.as_ref().expect("a page");
        assert!(page.pictures.iter().any(|picture| picture.owner.is_none() && picture.png.starts_with(&[0x89, b'P', b'N', b'G'])),
            "the object's picture on the page");
        for format in [jueony_editor_native::DocumentFormat::Hwp, jueony_editor_native::DocumentFormat::Hwpx] {
            let bytes = preview.editor.encode_document(preview.version, format).unwrap();
            let reopened = Preview::new_reviewed_document_copy(&bytes, format).unwrap();
            let text = reopened.editor.paragraph(reopened.version, Paragraph { section: 0, index: 0 }).unwrap().to_owned();
            assert_eq!(text, "앞뒤", "{format:?}");
        }
    }
}

#[cfg(test)]
mod mail_merge_tests {
    use super::*;

    #[test]
    fn a_field_and_a_hangul_data_file_make_a_merged_document() {
        let mut data = Preview::new().unwrap();
        for (index, line) in ["1", "김철수", "이영희"].iter().enumerate() {
            if index > 0 {
                assert!(data.committed_unit(13));
            }
            for ch in line.chars() {
                assert!(data.insert_character(ch));
            }
        }
        let bytes = data.editor.encode_document(data.version, jueony_editor_native::DocumentFormat::Hwpx).unwrap();
        let mut preview = Preview::new().unwrap();
        for ch in "님께".chars() {
            assert!(preview.insert_character(ch));
        }
        preview.caret.byte = 0;
        assert_eq!(preview.insert_mail_merge_field("1"), Ok(()), "Hangul data files go by field number");
        assert_eq!(preview.mail_merge_fields(), vec!["1".to_owned()]);
        let lines = preview.document_lines(&bytes).unwrap();
        let records = crate::mail_merge_data::from_lines(&lines).expect("two records");
        assert_eq!(records.len(), 2);
        let merged = preview.mail_merge(&records, true).unwrap();
        let shown = Preview::new_reviewed_document_copy(&merged, jueony_editor_native::DocumentFormat::Hwpx).unwrap();
        let lines: Vec<String> = (0..8).filter_map(|index| shown.editor.paragraph(shown.version, Paragraph { section: 0, index }).ok().map(str::to_owned)).collect();
        assert!(lines.contains(&"김철수님께".to_owned()) && lines.contains(&"이영희님께".to_owned()), "{lines:?}");
    }

    /// A field from 주소록 필드 선택하기 shows its label and is filled by it, as Hangul's WAB field.
    #[test]
    fn an_address_book_field_goes_in_and_is_filled_by_its_label() {
        let mut preview = Preview::new().unwrap();
        for ch in "님께".chars() {
            assert!(preview.insert_character(ch));
        }
        preview.caret.byte = 0;
        let (label, command) = jueony_editor_native::mail_merge_address_fields()[1].clone();
        assert_eq!((label, command.as_str()), ("성", "성\nSURNAME"));
        assert_eq!(preview.insert_mail_merge_field(&command), Ok(()));
        assert_eq!(preview.mail_merge_fields(), vec!["성".to_owned()]);
        let text = preview.editor.paragraph(preview.version, Paragraph { section: 0, index: 0 }).unwrap().to_owned();
        assert_eq!(text, "{{성}}님께");
        let merged = preview.mail_merge(&[vec![("성".to_owned(), "김".to_owned())]], true).unwrap();
        let shown = Preview::new_reviewed_document_copy(&merged, jueony_editor_native::DocumentFormat::Hwpx).unwrap();
        assert_eq!(shown.editor.paragraph(shown.version, Paragraph { section: 0, index: 0 }), Ok("김님께"));
    }

    #[test]
    fn a_field_goes_into_a_table_cell_and_is_filled_there() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
        preview.move_table_cell(false);
        assert!(preview.can_insert_mail_merge_field(), "a cell caret takes a field, as in Hangul");
        assert_eq!(preview.insert_mail_merge_field("주소"), Ok(()));
        assert_eq!(preview.mail_merge_fields(), vec!["주소".to_owned()]);
        assert_eq!(preview.cell_focus.unwrap().caret.byte, "{{주소}}".len(), "the caret follows the field");
        let records = vec![vec![("주소".to_owned(), "서울".to_owned())], vec![("주소".to_owned(), "부산".to_owned())]];
        let merged = preview.mail_merge(&records, true).unwrap();
        let shown = Preview::new_reviewed_document_copy(&merged, jueony_editor_native::DocumentFormat::Hwpx).unwrap();
        assert!(shown.mail_merge_fields().is_empty(), "the cell's field is filled");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hangul 2024 puts a 계산식 in a merged cell too (12-16). With a merged cell chosen (Jueony
    /// gives it no caret) the 계산식 window opens for it: 설정 puts the field at the end of its
    /// text, and 고치기 changes that field.
    #[test]
    fn the_formula_window_works_in_a_chosen_merged_cell() {
        use jueony_editor_native::{DocumentFormat, TableSpanEdit};
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 3 }, None).unwrap();
        let first = preview.cell_focus.expect("the caret is in the first cell").caret.paragraph;
        for unit in "합 ".encode_utf16() {
            preview.committed_unit(unit);
        }
        let version = preview.editor.edit_table_span(preview.version, first.table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
        preview.refresh_story_page(version);
        preview.cell_focus = None;
        preview.merged_cell = Some((version, CellParagraph { paragraph: 0, ..first }));
        assert_eq!(preview.caret_cell_formula(), Some(None), "no 계산식 yet");
        preview.set_caret_cell_formula("=1+2", "%g").unwrap();
        assert_eq!(preview.editor.story_paragraph_text(preview.version, jueony_editor_native::StoryParagraph::Cell(first)).as_deref(), Ok("합 3"));
        assert_eq!(preview.selected_merged_cell(), Some(first), "the cell stays chosen");
        let found = preview.caret_cell_formula().flatten().expect("its 계산식");
        assert_eq!((found.formula.as_str(), found.format.as_str(), found.value.as_str()), ("=1+2", "%g", "3"));
        preview.set_caret_cell_formula("=2*5", "%g").unwrap();
        assert_eq!(preview.editor.story_paragraph_text(preview.version, jueony_editor_native::StoryParagraph::Cell(first)).as_deref(), Ok("합 10"));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut reopened = jueony_editor_native::open();
            let saved = reopened.open_document(&preview.editor.encode_document(preview.version, format).unwrap()).unwrap();
            assert_eq!(reopened.cell_formula(saved, first).unwrap().map(|found| found.value), Some("10".to_owned()), "{format:?}");
        }
        preview.restore_history(false);
        assert_eq!(preview.editor.story_paragraph_text(preview.version, jueony_editor_native::StoryParagraph::Cell(first)).as_deref(), Ok("합 3"));
    }

    #[test]
    fn go_to_finds_page_and_section_starts_in_a_blank_document() {
        let mut preview = Preview::new().unwrap();
        assert_eq!(preview.body_section_count(), 1);
        let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        assert_eq!(preview.page_start_position(0), Ok(start));
        assert_eq!(preview.section_start_position(0), Ok(start));
        assert!(preview.section_start_position(1).is_err());
        assert!(preview.page_start_position(5).is_err());
        assert_eq!(preview.go_to_body_position(start), Ok(()));
        assert_eq!(preview.page().map(|page| page.index), Some(0));
    }

    #[test]
    fn line_spacing_keys_move_ten_percent_within_hangul_limits() {
        let mut preview = Preview::new().unwrap();
        assert!(preview.insert_character('가'));
        let paragraph = preview.caret.paragraph;
        let spacing = |preview: &Preview| preview.editor.body_percent_line_spacing(preview.version, paragraph).unwrap();
        let start = spacing(&preview);
        assert_eq!(preview.step_body_line_spacing(10), Ok(true));
        assert_eq!(spacing(&preview), start + 10);
        assert_eq!(preview.step_body_line_spacing(-10), Ok(true));
        assert_eq!(spacing(&preview), start);
        // Hangul's range is 0–500%; both ends still lay the page out.
        while preview.step_body_line_spacing(-10) == Ok(true) {}
        assert_eq!(spacing(&preview), 0);
        assert_eq!(preview.step_body_line_spacing(-10), Ok(false));
        assert!(preview.editor.caret_rect(preview.version, preview.caret).is_ok());
        while preview.step_body_line_spacing(10) == Ok(true) {}
        assert_eq!(spacing(&preview), 500);
        assert!(preview.editor.caret_rect(preview.version, preview.caret).is_ok());
        assert!(preview.page_count().is_ok_and(|count| count >= 1));
    }

    fn three_paragraphs() -> Preview {
        let mut preview = Preview::new().unwrap();
        for (index, text) in ["가나다 라마바", "사아자 차카타", "파하"].iter().enumerate() {
            if index > 0 {
                assert!(preview.committed_unit(13));
            }
            for character in text.chars() {
                assert!(preview.insert_character(character));
            }
        }
        preview
    }

    fn at(section_index: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: Paragraph { section: 0, index: section_index }, byte }
    }

    #[test]
    fn arrow_and_page_keys_move_the_caret_like_hangul() {
        let mut preview = three_paragraphs();
        // Ctrl+PageUp and Ctrl+PageDown: the document's start and end.
        assert!(preview.move_body_document_edge(false).is_some());
        assert_eq!(preview.caret, at(0, 0));
        assert!(preview.move_body_document_edge(true).is_some());
        assert_eq!(preview.caret, at(2, "파하".len()));
        // ↑ from the last line reaches the line above; ↓ comes back down.
        assert!(preview.move_body_visual_lines(false, false, 1).is_some());
        assert_eq!(preview.caret.paragraph.index, 1);
        assert!(preview.move_body_visual_lines(true, false, 1).is_some());
        assert_eq!(preview.caret.paragraph.index, 2);
        // Shift+↑ keeps the anchor and extends the block across paragraphs.
        assert!(preview.move_body_visual_lines(false, true, 1).is_some());
        assert_eq!(preview.selection.anchor().map(|anchor| anchor.paragraph.index), Some(2));
        assert_eq!(preview.caret.paragraph.index, 1);
        // PageUp from the first line goes to its start.
        assert!(preview.move_body_document_edge(false).is_some());
        assert!(preview.go_to_body_position(at(0, "가나".len())).is_ok());
        assert!(preview.move_body_visual_lines(false, false, 20).is_some());
        assert_eq!(preview.caret, at(0, 0));
        // Alt+PageDown on a one-page document goes to this page's start.
        assert!(preview.move_body_page(true).is_some());
        assert_eq!(preview.caret, at(0, 0));
    }

    #[test]
    fn cell_aggregates_read_like_hanguls() {
        assert_eq!(aggregate_text(CellAggregate::Sum, &[22.0, 33.0]), "55");
        assert_eq!(aggregate_text(CellAggregate::Average, &[22.0, 33.0]), "27.50");
        assert_eq!(aggregate_text(CellAggregate::Product, &[44.0, 77.0]), "3,388");
        assert_eq!(aggregate_text(CellAggregate::Sum, &[1_234_567.0]), "1,234,567");
        assert_eq!(aggregate_text(CellAggregate::Sum, &[1.5, 1.25]), "2.75");
        // What Hangul 2024 showed for the two numbers before the caret (2026-12-13).
        for (aggregate, values, hangul) in [
            (CellAggregate::Sum, [1_200_000.0, 30.0], "1,200,030"), (CellAggregate::Sum, [1.2345678, 1.0], "2.234568"),
            (CellAggregate::Sum, [0.00001, 0.00002], "0.00003"), (CellAggregate::Sum, [123_456.0, 0.5], "123,456.5"),
            (CellAggregate::Sum, [-4.0, 2.5], "-1.5"), (CellAggregate::Sum, [0.1, 0.2], "0.3"),
            (CellAggregate::Sum, [999_999.0, 1.0], "1,000,000"), (CellAggregate::Sum, [123_456_789.0, 1000.0], "123,457,789"),
            (CellAggregate::Product, [1.5, 2.25], "3.375"), (CellAggregate::Product, [0.00001, 0.00002], "0"),
            (CellAggregate::Product, [123_456_789.0, 1000.0], "123,456,789,000"), (CellAggregate::Product, [-4.0, 2.5], "-10"),
            (CellAggregate::Product, [1.2345678, 1.0], "1.234568"), (CellAggregate::Product, [123_456.0, 0.5], "61,728"),
            (CellAggregate::Average, [1_200_000.0, 30.0], "600,015.00"), (CellAggregate::Average, [-4.0, 2.5], "-0.75"),
            (CellAggregate::Average, [0.00001, 0.00002], "0.00"), (CellAggregate::Average, [1.5, 2.25], "1.88"),
            (CellAggregate::Average, [123_456_789.0, 1000.0], "61,728,894.50"), (CellAggregate::Average, [1.2345678, 1.0], "1.12"),
        ] {
            assert_eq!(aggregate_text(aggregate, &values), hangul, "{aggregate:?} {values:?}");
        }
        assert_eq!(cell_number(" 1,000 "), Some(1000.0));
        assert_eq!(cell_number("가"), None);

        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 3 }, None).unwrap();
        preview.move_table_cell(false);
        for character in "22".chars() {
            assert!(preview.insert_character(character));
        }
        preview.move_table_cell(false);
        for character in "33".chars() {
            assert!(preview.insert_character(character));
        }
        preview.move_table_cell(true);
        preview.move_table_cell(true);
        assert_eq!(preview.insert_cell_aggregate(CellAggregate::Sum, true), Ok("55".to_owned()));
        let first = preview.cell_focus.unwrap().caret.paragraph;
        let (expression, format, shown) = preview.editor.stored_formula_parts(preview.version, first).expect("a calculation field, as Hangul's");
        assert_eq!((expression, format, shown), ("=SUM(RIGHT)", "%g,", "55"));
        assert_eq!(preview.cell_focus.unwrap().caret.byte, 0, "the caret stays before the value");
        assert_eq!(preview.insert_cell_aggregate(CellAggregate::Sum, false), Err(DocumentError::InvalidRange), "no other row");
        // In a cell that already holds text a calculation field goes in before the text, as in Hangul.
        preview.move_table_cell(false);
        preview.move_table_cell(false);
        assert_eq!(preview.insert_cell_aggregate(CellAggregate::Average, true), Ok("38.50".to_owned()), "LEFT: 55 and 22");
        let last = preview.cell_focus.unwrap().caret.paragraph;
        let read = preview.editor.cell_paragraph(preview.version, last);
        assert_eq!(read, Ok("38.5033"), "the cell reads with the field's value, as typing sees it");
        assert!(saved_section(&preview).contains("=AVG(LEFT)??%.2f,;;38.50"), "a field, not typed text");
    }

    /// Hangul 2024 (12-22): in a document that begins with a table, Ctrl+PageUp puts the caret
    /// before the table, and text typed there goes above it in the table's paragraph.
    #[test]
    fn typing_at_the_start_of_a_document_that_begins_with_a_table_goes_before_it() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let begins_with_table = preview.editor.paragraph_starts_with_table(preview.version, first);
        assert!(preview.leave_table(), "out of the new table");
        assert!(preview.move_body_document_edge(false).is_some());
        assert!(begins_with_table, "a new table at the start begins its paragraph");
        assert!(preview.table_here(), "the caret is at the start of the table's paragraph");
        assert_eq!(preview.caret_ruby_side(), Some(false), "before the table");
        assert!(preview.committed_unit(u16::from(b'X')));
        assert_eq!(preview.editor.paragraph(preview.version, first), Ok("X"));
        assert!(!preview.editor.paragraph_starts_with_table(preview.version, first), "the text now comes first");
        assert_eq!(preview.caret, TextPosition { paragraph: first, byte: 1 });
        // Typing goes on in front of the table, and Backspace takes the text back.
        assert!(preview.committed_unit(u16::from(b'Y')));
        assert_eq!(preview.editor.paragraph(preview.version, first), Ok("XY"));
        assert!(preview.committed_unit(8));
        assert_eq!(preview.editor.paragraph(preview.version, first), Ok("X"));
        assert!(preview.editor.tables(preview.version, first).is_ok_and(|tables| tables.len() == 1), "the table stays");
    }

    /// A sum asked for at the end of a cell's text keeps every letter of that text (12-22: "80"
    /// lost its 0).
    #[test]
    fn a_cell_aggregate_after_a_cells_text_keeps_the_text() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 3 }, None).unwrap();
        for (index, text) in ["600", "7", "80"].iter().enumerate() {
            if index > 0 {
                preview.move_table_cell(false);
            }
            for character in text.chars() {
                assert!(preview.insert_character(character));
            }
        }
        assert_eq!(preview.insert_cell_aggregate(CellAggregate::Sum, true), Ok("607".to_owned()));
        let cell = preview.cell_focus.unwrap().caret.paragraph;
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("80607"));
    }

    /// The saved HWPX section of the preview's document.
    fn saved_section(preview: &Preview) -> String {
        section_xml(preview.editor.encode_document(preview.version, jueony_editor_native::DocumentFormat::Hwpx).unwrap())
    }

    fn section_xml(hwpx: Vec<u8>) -> String {
        use std::io::Read;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(hwpx)).unwrap();
        let mut xml = String::new();
        zip.by_name("Contents/section0.xml").unwrap().read_to_string(&mut xml).unwrap();
        xml
    }

    /// Ctrl+Shift+H·V·J·B·K·N after 1200 and 30, in an empty cell and among a cell's text: the
    /// command Hangul 2024 stored for each, the same in its HWP and HWPX (measured 2026-12-13).
    #[test]
    fn each_aggregate_key_stores_hanguls_number_format() {
        use jueony_editor_native::DocumentFormat;
        for (aggregate, across, hangul) in [
            (CellAggregate::Sum, true, "=SUM(LEFT)??%g,;;1,230"), (CellAggregate::Sum, false, "=SUM(ABOVE)??%g,;;1,230"),
            (CellAggregate::Average, true, "=AVG(LEFT)??%.2f,;;615.00"), (CellAggregate::Average, false, "=AVG(ABOVE)??%.2f,;;615.00"),
            (CellAggregate::Product, true, "=PRODUCT(LEFT)??%g,;;36,000"), (CellAggregate::Product, false, "=PRODUCT(ABOVE)??%g,;;36,000"),
        ] {
            for text in ["", "T: x"] {
                let mut preview = Preview::new().unwrap();
                let base = preview.body_insertion().unwrap();
                let (rows, columns) = if across { (1, 3) } else { (3, 1) };
                preview.insert_table(base, jueony_editor_native::TableDimensions { rows, columns }, None).unwrap();
                for (index, value) in ["1200", "30", text].iter().enumerate() {
                    if index > 0 {
                        preview.move_table_cell(false);
                    }
                    for character in value.chars() {
                        assert!(preview.insert_character(character));
                    }
                }
                preview.cell_focus.as_mut().unwrap().caret.byte = if text.is_empty() { 0 } else { "T: ".len() };
                let shown = hangul.rsplit(";;").next().unwrap();
                assert_eq!(preview.insert_cell_aggregate(aggregate, across), Ok(shown.to_owned()), "{hangul} {text:?}");
                let cell = preview.cell_focus.unwrap().caret.paragraph;
                if text.is_empty() {
                    let (_, format, value) = preview.editor.stored_formula_parts(preview.version, cell).expect("a whole-cell field");
                    assert_eq!((format, value), (hangul.split("??").nth(1).unwrap().split(";;").next().unwrap(), shown), "{hangul}");
                } else {
                    let wanted = format!("T: {shown}x");
                    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok(wanted.as_str()), "{hangul} {text:?}");
                }
                assert!(saved_section(&preview).contains(&format!(">{hangul}<")), "{hangul} {text:?}");
                let hwp = preview.editor.encode_document(preview.version, DocumentFormat::Hwp).unwrap();
                let reopened = preview.editor.open_document(&hwp).unwrap();
                let again = section_xml(preview.editor.encode_document(reopened, DocumentFormat::Hwpx).unwrap());
                assert!(again.contains(&format!(">{hangul}<")), "{hangul} {text:?} through HWP");
            }
        }
    }

    /// 계산식's 설정 (Hangul 2024, 12-15): in a cell with text the field goes in at the caret
    /// (`합계: 1,236.50원`), 고치기 then changes it in place, and each is one undo step.
    #[test]
    fn the_formula_window_puts_in_and_changes_a_cells_formula() {
        use jueony_editor_native::DocumentFormat;
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 3 }, None).unwrap();
        for (index, value) in ["1234.5", "2", "합계: 원"].iter().enumerate() {
            if index > 0 {
                preview.move_table_cell(false);
            }
            for character in value.chars() {
                assert!(preview.insert_character(character));
            }
        }
        preview.cell_focus.as_mut().unwrap().caret.byte = "합계: ".len();
        assert_eq!(preview.caret_cell_formula(), Some(None), "a plain cell takes a new 계산식");
        assert_eq!(preview.set_caret_cell_formula("=SUM(LEFT)", "%.2f,"), Ok(()));
        let cell = preview.cell_focus.unwrap().caret.paragraph;
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("합계: 1,236.50원"));
        let found = preview.caret_cell_formula().flatten().expect("the cell's 계산식");
        assert_eq!((found.formula.as_str(), found.format.as_str(), found.value.as_str()), ("=SUM(LEFT)", "%.2f,", "1,236.50"));
        assert!(saved_section(&preview).contains(">=SUM(LEFT)??%.2f,;;1,236.50<"));
        // 고치기 from the cell's start.
        preview.cell_focus.as_mut().unwrap().caret.byte = 0;
        assert_eq!(preview.set_caret_cell_formula("=PRODUCT(LEFT)", "%g"), Ok(()));
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("합계: 2469원"));
        let hwp = preview.editor.encode_document(preview.version, DocumentFormat::Hwp).unwrap();
        let reopened = preview.editor.open_document(&hwp).unwrap();
        assert!(section_xml(preview.editor.encode_document(reopened, DocumentFormat::Hwpx).unwrap()).contains(">=PRODUCT(LEFT)??%g;;2469<"));
        assert!(preview.set_caret_cell_formula("=SUM(LEFT)??", "%g").is_err(), "not a formula a field can hold");
        let undone = preview.editor.undo(preview.version).unwrap();
        assert_eq!(preview.editor.cell_paragraph(undone, cell), Ok("합계: 1,236.50원"), "고치기 is one step");
    }

    /// Hangul 2024 (12-15, 12-16) puts in a 계산식 it cannot calculate and shows 잘못된 계산식
    /// (`합계: 잘못된 계산식원`); 고치기 with a right formula calculates again, each as one step.
    #[test]
    fn the_formula_window_puts_in_a_formula_it_cannot_calculate() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 3 }, None).unwrap();
        for (index, value) in ["5", "7", "합계: 원"].iter().enumerate() {
            if index > 0 {
                preview.move_table_cell(false);
            }
            for character in value.chars() {
                assert!(preview.insert_character(character));
            }
        }
        preview.cell_focus.as_mut().unwrap().caret.byte = "합계: ".len();
        let cell = preview.cell_focus.unwrap().caret.paragraph;
        for formula in ["=", "=SUM(", "=INT(-2.5", "=NOPE(1)", "=SUM(RIGHT)", "=1/0"] {
            assert_eq!(preview.set_caret_cell_formula(formula, "%g"), Ok(()), "{formula}");
            assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("합계: 잘못된 계산식원"), "{formula}");
            let found = preview.caret_cell_formula().flatten().expect("the cell's 계산식");
            assert_eq!((found.formula.as_str(), found.value.as_str()), (formula, "잘못된 계산식"), "고치기 opens with it");
            preview.cell_focus.as_mut().unwrap().caret.byte = 0;
        }
        assert!(saved_section(&preview).contains(">=1/0??%g;;잘못된 계산식<"));
        assert_eq!(preview.set_caret_cell_formula("=INT(-2.5)+SUM(LEFT)", "%g"), Ok(()));
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("합계: 9원"), "INT goes down, as in Hangul");
        let undone = preview.editor.undo(preview.version).unwrap();
        assert_eq!(preview.editor.cell_paragraph(undone, cell), Ok("합계: 잘못된 계산식원"), "one step");
    }

    /// Hangul 2024 (12-16) puts a 계산식 in any paragraph of a cell of several (`x` and then
    /// `=B1*2` showing 20) and reads such a cell for the first number of its text (`abc¶5` is 5).
    #[test]
    fn the_formula_window_works_in_a_cell_of_several_paragraphs() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 3 }, None).unwrap();
        for character in "abc".chars() {
            assert!(preview.insert_character(character));
        }
        preview.split_focused_cell_paragraph();
        assert!(preview.insert_character('5'));
        preview.move_table_cell(false);
        assert!(preview.insert_character('x'));
        preview.split_focused_cell_paragraph();
        assert_eq!(preview.caret_cell_formula(), Some(None), "the second paragraph takes a new 계산식");
        assert_eq!(preview.set_caret_cell_formula("=A1*2", "%g"), Ok(()));
        let cell = preview.cell_focus.unwrap().caret.paragraph;
        assert_eq!(cell.paragraph, 1);
        let found = preview.caret_cell_formula().flatten().expect("the paragraph's 계산식");
        assert_eq!((found.formula.as_str(), found.value.as_str()), ("=A1*2", "10"));
        preview.move_table_cell(false);
        assert_eq!(preview.set_caret_cell_formula("=A1+B1", "%g"), Ok(()));
        let sum = preview.cell_focus.unwrap().caret.paragraph;
        let value = |preview: &Preview, version, at| preview.editor.cell_formula(version, at).ok().flatten().map(|found| found.value);
        assert_eq!(value(&preview, preview.version, sum).as_deref(), Some("15"));
        assert!(saved_section(&preview).contains(">=A1*2??%g;;10<"));
        let undone = preview.editor.undo(preview.version).unwrap();
        assert_eq!(value(&preview, undone, sum), None, "one step");
        assert_eq!(value(&preview, undone, cell).as_deref(), Some("10"));
    }

    /// The paragraphs of the first table's first cell as the Hangul comparison reads them: runs
    /// split at field markers with '/', a nested table as `[TBL rows x columns: its texts]`.
    fn first_cell_paragraphs(xml: &str) -> Vec<String> {
        let start = xml.find("<hp:tc ").unwrap();
        let mut rest = &xml[start + 1..];
        let (mut depth, mut paragraphs, mut current, mut runs) = (0, Vec::new(), String::new(), Vec::<String>::new());
        while let Some(at) = rest.find('<') {
            rest = &rest[at..];
            let end = rest.find('>').unwrap() + 1;
            let tag = &rest[..end];
            if tag.starts_with("<hp:tbl ") {
                let count = |name: &str| tag.split(&format!("{name}=\"")).nth(1).unwrap().split('"').next().unwrap().to_owned();
                if depth == 0 { current.push_str(&format!("[TBL {}x{}:", count("rowCnt"), count("colCnt"))); }
                depth += 1;
            } else if tag == "</hp:tbl>" {
                depth -= 1;
                if depth == 0 { current.push(']'); }
            } else if tag.starts_with("<hp:t>") {
                let text = rest[end..].split("</hp:t>").next().unwrap();
                // Inside a nested table only text counts: Hangul writes an empty cell as an
                // empty run where Jueony writes an empty text.
                if depth == 0 { runs.push(text.to_owned()) } else if !text.is_empty() { current.push(' '); current.push_str(text) }
            } else if tag == "</hp:p>" && depth == 0 {
                current.push_str(&runs.join("/"));
                paragraphs.push(std::mem::take(&mut current));
                runs.clear();
            } else if tag == "</hp:subList>" && depth == 0 {
                break;
            }
            rest = &rest[end..];
        }
        paragraphs
    }

    /// Hangul's comparison table: 3 × 3 cells holding 11 … 99, the caret at the start of the first.
    fn comparison_table() -> Preview {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 3, columns: 3 }, None).unwrap();
        for (index, text) in ["11", "22", "33", "44", "55", "66", "77", "88", "99"].iter().enumerate() {
            if index > 0 {
                preview.move_table_cell(false);
            }
            for character in text.chars() {
                assert!(preview.insert_character(character));
            }
        }
        for _ in 0..8 {
            preview.move_table_cell(true);
        }
        preview.cell_focus.as_mut().unwrap().caret.byte = 0;
        preview
    }

    /// Ctrl+Shift+H·V·J·B·K·N at the start of "11", then ◆ typed: the saved first cell as Hangul
    /// 2024 saved it (key comparison, 12-11). Hangul types into the calculation field.
    #[test]
    fn typing_after_an_in_cell_aggregate_goes_into_the_field_as_in_hangul() {
        for (aggregate, across, hangul) in [
            (CellAggregate::Sum, true, "◆55/11"), (CellAggregate::Sum, false, "◆121/11"),
            (CellAggregate::Average, true, "◆27.50/11"), (CellAggregate::Average, false, "◆60.50/11"),
            (CellAggregate::Product, true, "◆726/11"), (CellAggregate::Product, false, "◆3,388/11"),
        ] {
            let mut preview = comparison_table();
            assert!(preview.insert_cell_aggregate(aggregate, across).is_ok(), "{hangul}");
            assert!(preview.insert_character('◆'), "{hangul}");
            assert_eq!(preview.notice(), None, "{hangul}");
            assert_eq!(first_cell_paragraphs(&saved_section(&preview)), [hangul]);
        }
    }

    /// Hangul recalculates a calculation field when a cell it reads changes; typing does it in the
    /// same edit, so one undo takes back both.
    #[test]
    fn typing_in_a_cell_recalculates_the_fields_that_read_it() {
        let mut preview = comparison_table();
        assert_eq!(preview.insert_cell_aggregate(CellAggregate::Sum, true), Ok("55".to_owned()));
        preview.move_table_cell(false);
        preview.cell_focus.as_mut().unwrap().caret.byte = 2;
        assert!(preview.insert_character('0'));
        let typed = preview.cell_focus.unwrap().caret.paragraph;
        assert_eq!((preview.editor.cell_paragraph(preview.version, typed), preview.notice()), (Ok("220"), None));
        assert_eq!(first_cell_paragraphs(&saved_section(&preview)), ["253/11"], "22 → 220 and 33");
        preview.restore_history(false);
        assert_eq!(first_cell_paragraphs(&saved_section(&preview)), ["55/11"], "one undo step");
    }

    /// F5, Shift+Esc, then ◆: Hangul 2024 saved ◆ in the table's own paragraph, just after the table
    /// (`{TABLE}◆`, key comparison 12-11).
    #[test]
    fn leaving_a_cell_block_types_after_the_table_as_in_hangul() {
        let mut preview = comparison_table();
        assert!(preview.toggle_cell_block());
        assert!(preview.leave_table());
        assert!(preview.insert_character('◆'));
        let xml = saved_section(&preview);
        let after = &xml[xml.rfind("</hp:tbl>").unwrap()..];
        let paragraph = &after[..after.find("</hp:p>").unwrap()];
        let texts: Vec<&str> = paragraph.split("<hp:t>").skip(1).map(|run| run.split("</hp:t>").next().unwrap()).collect();
        assert_eq!(texts.concat(), "◆", "{paragraph}");
    }

    /// Ctrl+N,T at the start of "11", then ◆: Hangul 2024 splits the cell paragraph at the caret,
    /// puts the table between the halves and the caret in its first cell (measured through COM).
    #[test]
    fn a_table_in_a_cell_goes_where_hanguls_does() {
        let mut preview = comparison_table();
        assert!(preview.can_insert_table_in_cell());
        assert_eq!(preview.insert_table_in_cell(1, 3), Ok(()));
        assert!(preview.cell_view_active(), "the caret is in the new table");
        assert!(preview.insert_character('◆'));
        assert_eq!(first_cell_paragraphs(&saved_section(&preview)), ["", "[TBL 1x3: ◆]", "11"]);
        // An empty cell: the table first, then an empty paragraph.
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
        assert_eq!(preview.insert_table_in_cell(2, 2), Ok(()));
        let xml = saved_section(&preview);
        assert_eq!(first_cell_paragraphs(&xml), ["[TBL 2x2:]", ""]);
        // Hangul's table in a cell splits cell by cell at a page edge and repeats title rows; the
        // empty paragraph after it, like the outer table's other new cell, is as wide as Hangul
        // stores it (20977 − 1020, rounded down to 4), and so are the 2×2 table's new cells
        // ((20977 − 1020 − 566) / 2 = 9695 − 1020, rounded down to 4).
        assert_eq!(xml.matches(r#"pageBreak="CELL" repeatHeader="1""#).count(), 2, "the table in the cell and the body table");
        assert_eq!(xml.matches(r#"horzsize="19956""#).count(), 2, "{xml}");
        assert_eq!(xml.matches(r#"horzsize="8672""#).count(), 4, "{xml}");
        preview.restore_history(false);
        assert_eq!(first_cell_paragraphs(&saved_section(&preview)), [""], "one undo step");
    }

    /// Ctrl+N,A in the third row of a 4×2 table in a cell: Hangul 2024 (12-17) puts the rows from
    /// there on in a new table in the next cell paragraph and the caret in its first cell; one
    /// undo step brings the table back.
    #[test]
    fn a_table_in_a_cell_splits_like_hanguls() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
        assert_eq!(preview.insert_table_in_cell(4, 2), Ok(()));
        assert!(preview.manual_table_row_split_target().is_none(), "the first row does not split");
        let path = preview.active_cell_view().unwrap().path.clone();
        let third = CellViewLocation::Caret { cell: CellCoordinate { row: 2, column: 1 }, paragraph: 0, byte: 0 };
        assert!(preview.set_cell_view(path, third).is_some());
        let target = preview.manual_table_row_split_target().unwrap();
        assert!(matches!(target, super::super::table_cell_size::ManualRowSplitTarget::Nested { row: 2, .. }));
        assert_eq!(preview.split_manually_selected_table_at_row(target), Ok(()));
        assert!(preview.insert_character('◆'));
        assert_eq!(first_cell_paragraphs(&saved_section(&preview)), ["[TBL 2x2:]", "[TBL 2x2: ◆]", ""]);
        preview.restore_history(false);
        preview.restore_history(false);
        assert_eq!(first_cell_paragraphs(&saved_section(&preview)), ["[TBL 4x2:]", ""], "one undo step each");
    }

    /// Ctrl+N,A in the third row of a table in a cell that has a caption or holds a table in its
    /// last row (Hangul's own files, 12-18): Hangul 2024 splits both, the caption staying with the
    /// first table and the inner table going with its row, and leaves the caret in the second
    /// table's first cell. Jueony used to refuse both.
    #[test]
    fn a_table_in_a_cell_with_a_caption_or_a_table_splits_like_hanguls() {
        use jueony_editor_native::view_preferences::{CellTablePath, NestedTableOwner};
        let fixtures: [(&str, &[u8]); 2] = [
            ("caption", include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-table-split-nested-caption-at-three-before.hwp")),
            ("table", include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-table-split-nested-holding-a-table-at-three-before.hwp")),
        ];
        for (label, fixture) in fixtures {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join("nested.hwp");
            std::fs::write(&source, fixture).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(source).unwrap();
            let table = preview.editor.source_locations(preview.version).unwrap().find_map(|location| match location {
                DocumentSourceLocation::Cell(cell) => Some(cell.table),
                _ => None,
            }).expect("the table");
            let owner = NestedTableOwner { cell: CellCoordinate { row: 1, column: 0 }, paragraph: 0, control: 0 };
            let path = CellTablePath::new(table, &[owner]).unwrap();
            let third = CellViewLocation::Caret { cell: CellCoordinate { row: 2, column: 0 }, paragraph: 0, byte: 0 };
            assert!(preview.set_cell_view(path, third).is_some(), "{label}");
            let target = preview.manual_table_row_split_target().unwrap();
            assert_eq!(preview.split_manually_selected_table_at_row(target), Ok(()), "{label}");
            assert!(preview.insert_character('◆'), "{label}");
            let xml = saved_section(&preview);
            assert!(xml.contains("◆n3"), "{label}: the caret in the second table's first cell: {xml}");
            assert_eq!(xml.matches("<hp:caption").count(), usize::from(label == "caption"), "{label}");
            assert_eq!(xml.matches(r#"rowCnt="2" colCnt="2""#).count(), if label == "table" { 3 } else { 2 }, "{label}");
        }
    }

    /// Ctrl+N,A in the third row of a 4×2 table in a cell of a 3×2 table in a cell (Hangul's own
    /// file, 12-18): Hangul 2024 splits it into the next paragraph of the middle cell and leaves
    /// the caret in the second table's first cell. Jueony used to take one level only.
    #[test]
    fn a_table_two_levels_deep_splits_like_hanguls() {
        use jueony_editor_native::view_preferences::{CellTablePath, NestedTableOwner};
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join("deep.hwp");
        std::fs::write(&source, include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-table-split-deep-at-three-before.hwp")).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(source).unwrap();
        let table = preview.editor.source_locations(preview.version).unwrap().find_map(|location| match location {
            DocumentSourceLocation::Cell(cell) => Some(cell.table),
            _ => None,
        }).expect("the table");
        let owner = NestedTableOwner { cell: CellCoordinate { row: 1, column: 0 }, paragraph: 0, control: 0 };
        let path = CellTablePath::new(table, &[owner, owner]).unwrap();
        let (holder, control) = super::super::table_cell_size::nested_split_holder(&path);
        assert_eq!((holder.path.len(), control), (2, 0));
        let third = CellViewLocation::Caret { cell: CellCoordinate { row: 2, column: 0 }, paragraph: 0, byte: 0 };
        assert!(preview.set_cell_view(path, third).is_some());
        let target = preview.manual_table_row_split_target().unwrap();
        assert!(matches!(target, super::super::table_cell_size::ManualRowSplitTarget::Nested { row: 2, .. }));
        assert_eq!(preview.split_manually_selected_table_at_row(target), Ok(()));
        assert!(preview.insert_character('◆'));
        let xml = saved_section(&preview);
        assert!(xml.contains("◆n3"), "the caret in the second table's first cell: {xml}");
        assert_eq!(xml.matches(r#"rowCnt="2" colCnt="2""#).count(), 2, "{xml}");
        preview.restore_history(false);
        preview.restore_history(false);
        assert_eq!(saved_section(&preview).matches(r#"rowCnt="4" colCnt="2""#).count(), 2, "one undo step each");
    }

    /// Ctrl+N,T in the body: Hangul 2024 stores each new cell's line as wide as the cell less its
    /// inner margins, rounded down to 4 (13984 → 12964 in a 3-column table, measured 12-13).
    #[test]
    fn a_new_body_table_stores_hanguls_cell_line_width() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 3 }, None).unwrap();
        let xml = saved_section(&preview);
        assert_eq!(xml.matches(r#"horzsize="12964""#).count(), 6, "{xml}");
    }

    /// Ctrl+N,T with 단에 맞춤 at the end of a paragraph with a left margin and an indent:
    /// Hangul 2024 makes the table from the column (measured 12-13 with left margin 2000 and
    /// indent 1000 among others: `flowWithText="1"`, `horzRelTo="COLUMN"`, `numberingType="TABLE"`,
    /// 41954 wide at the column's left edge plus its 1 mm outer margin). Jueony used to refuse it
    /// because the engine placed the table from the paragraph, moved right by the margin out of
    /// the body; it now makes Hangul's table, which splits at a page edge, and undoes in one step.
    #[test]
    fn ctrl_n_t_in_a_margin_paragraph_places_the_table_from_the_column() {
        use jueony_editor_native::ParagraphGeometry;
        for (margin_left, indent) in [(0, 0), (2000, 0), (2000, 1000), (0, 1000), (4000, -2000)] {
            let mut preview = Preview::new().unwrap();
            for character in "AB".chars() {
                assert!(preview.insert_character(character));
            }
            let paragraph = preview.caret.paragraph;
            let geometry = preview.editor.paragraph_geometry(preview.version, paragraph).unwrap();
            if (geometry.margin_left, geometry.indent) != (margin_left, indent) {
                let version = preview.editor.set_paragraph_geometry(preview.version, paragraph, ParagraphGeometry { margin_left, indent, ..geometry }).unwrap();
                preview.refresh_formatted_body(version);
            }
            let base = preview.body_insertion().unwrap();
            assert_eq!(preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None), Ok(()),
                "{margin_left} {indent}");
            assert!(preview.cell_focus.is_some(), "{margin_left} {indent}: the caret goes into the first cell");
            let xml = saved_section(&preview);
            assert_eq!(xml.matches(r#"flowWithText="1" allowOverlap="0" holdAnchorAndSO="0" vertRelTo="PARA" horzRelTo="COLUMN" vertAlign="TOP" horzAlign="LEFT" vertOffset="0" horzOffset="0""#).count(), 1,
                "{margin_left} {indent}: {xml}");
            assert_eq!(xml.matches(r#"numberingType="TABLE""#).count(), 1, "{margin_left} {indent}");
            assert_eq!(xml.matches(r#"pageBreak="CELL" repeatHeader="1""#).count(), 1, "{margin_left} {indent}");
            assert_eq!(xml.matches(r#"<hp:sz width="41954""#).count(), 1, "{margin_left} {indent}");
            preview.restore_history(false);
            assert!(!saved_section(&preview).contains("<hp:tbl"), "{margin_left} {indent}: one undo step");
        }
    }

    #[test]
    fn deleting_a_cell_block_empties_its_cells() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 3 }, None).unwrap();
        let table = preview.cell_focus.unwrap().caret.paragraph.table;
        for text in ["11", "22", "33"] {
            for character in text.chars() {
                assert!(preview.insert_character(character));
            }
            preview.move_table_cell(false);
        }
        preview.move_table_cell(true);
        preview.move_table_cell(true);
        assert!(preview.toggle_cell_block());
        preview.extend_cell_view(1, 0);
        assert_eq!(preview.clear_cell_block(), Ok(true));
        let text = |preview: &Preview, column| preview.editor.cell_paragraph(preview.version, CellParagraph { table, row: 0, column, paragraph: 0 }).unwrap().to_owned();
        assert_eq!((text(&preview, 0), text(&preview, 1), text(&preview, 2)), (String::new(), String::new(), "33".to_owned()));
        assert!(preview.cell_view_active(), "the block stays");
    }

    /// A drag from a cell into another one chooses the cells between and back again, as in Hangul;
    /// one that stays in the cell chooses its text.
    #[test]
    fn a_drag_across_cells_chooses_a_cell_block() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 3, columns: 3 }, None).unwrap();
        for character in "1234".chars() {
            assert!(preview.insert_character(character));
        }
        let cells = preview.page().unwrap().table_cells.clone();
        let inside = |row: u16, column: u16, at: f64| {
            let bounds = cells.iter().find(|cell| (cell.row, cell.column) == (row, column)).unwrap().bounds;
            (bounds.x + bounds.width * at, bounds.y + bounds.height / 2.0)
        };
        let block = |preview: &Preview| match preview.cell_view_location().unwrap().1 {
            CellViewLocation::Block { anchor, focus } => Some(((anchor.row, anchor.column), (focus.row, focus.column))),
            CellViewLocation::Caret { .. } => None,
        };
        for (row, column) in [(0, 0), (1, 1)] {
            let (x, y) = inside(row, column, 0.05);
            let drag = preview.begin_text_drag(x, y).unwrap();
            let (x, y) = inside(row, column, 0.9);
            preview.extend_text_drag(drag, x, y);
            assert_eq!(block(&preview), None, "still in the cell");
            for (to, changed) in [((2, 2), true), ((2, 2), false), ((1, 2), true), ((row, column), true)] {
                let (x, y) = inside(to.0, to.1, 0.5);
                assert_eq!(preview.extend_text_drag(drag, x, y), changed, "{to:?}");
                assert_eq!(block(&preview), Some(((row, column), to)));
            }
        }
    }

    #[test]
    fn cell_block_rows_and_leaving_the_table_follow_hangul() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        for character in "11".chars() {
            assert!(preview.insert_character(character));
        }
        let rows = |preview: &Preview| {
            let table = preview.cell_view_location().unwrap().0.root();
            (0..5).take_while(|&row| preview.editor.cell_paragraph(preview.version, CellParagraph { table, row, column: 0, paragraph: 0 }).is_ok()).count()
        };
        assert!(preview.toggle_cell_block());
        assert!(preview.insert_row_below_cell_block());
        assert_eq!(rows(&preview), 3);
        assert!(preview.cell_view_active(), "the block stays after Ctrl+Enter");
        assert!(preview.delete_cell_block_rows());
        assert_eq!(rows(&preview), 2);
        let caret = preview.cell_focus.unwrap().caret;
        assert_eq!((caret.paragraph.row, caret.paragraph.column), (0, 0));
        assert_eq!(preview.editor.cell_paragraph(preview.version, caret.paragraph), Ok(""), "the new row moved up");
        let anchor = caret.paragraph.table.anchor;
        assert!(preview.leave_table());
        assert!(preview.cell_focus.is_none() && !preview.cell_view_active());
        let end = preview.editor.paragraph(preview.version, anchor).unwrap().len();
        assert_eq!(preview.caret, TextPosition { paragraph: anchor, byte: end }, "as in Hangul, just after the table in its own paragraph");
        assert!(preview.insert_character('◆'));
        assert!(preview.editor.paragraph(preview.version, anchor).unwrap().ends_with('◆'), "typing goes after the table");
        assert!(preview.page().unwrap().table_cells.len() >= 4, "the table stays");
    }

    #[test]
    fn a_chosen_table_takes_hanguls_first_cell_and_erase_keys() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        let choose = |preview: &mut Preview| {
            let cells = preview.page().unwrap().table_cells.clone();
            let left = cells.iter().map(|cell| cell.bounds.x).fold(f64::MAX, f64::min) - 2.0;
            let top = cells.iter().map(|cell| cell.bounds.y).fold(f64::MAX, f64::min) - 2.0;
            let right = cells.iter().map(|cell| cell.bounds.x + cell.bounds.width).fold(f64::MIN, f64::max) + 2.0;
            let bottom = cells.iter().map(|cell| cell.bounds.y + cell.bounds.height).fold(f64::MIN, f64::max) + 2.0;
            assert_eq!(preview.select_objects_in_box((left, top), (right, bottom), false), 1);
        };
        choose(&mut preview);
        let table = preview.boxed_table().expect("the table is chosen");
        assert!(preview.select_boxed_table_first_cell());
        assert!(preview.cell_view_active() && preview.boxed_table().is_none(), "F5 takes the first cell as a block");
        let (path, location) = preview.cell_view_location().unwrap();
        assert_eq!(path.root(), table);
        assert!(matches!(location, CellViewLocation::Block { anchor, focus } if (anchor.row, anchor.column, focus.row, focus.column) == (0, 0, 0, 0)));
        preview.leave_table();
        choose(&mut preview);
        assert_eq!(preview.insert_caption(), Ok(()), "Ctrl+N,C puts a caption under the chosen table");
        assert!(preview.insert_caption().is_err(), "a table takes one caption");
        choose(&mut preview);
        assert_eq!(preview.place_chosen_table(2), Ok(true), "Shift+Home puts the table in front of the text");
        assert!(preview.boxed_table().is_some(), "and it stays chosen");
        assert_eq!(preview.table_properties().unwrap().1.placement, Some((false, 2)));
        assert_eq!(preview.place_chosen_table(2), Ok(false));
        assert_eq!(preview.move_chosen_table_to_edge(true), Ok(false), "the only object is already in front");
        choose(&mut preview);
        preview.erase_selection();
        assert!(preview.page().unwrap().table_cells.is_empty(), "Ctrl+E takes the chosen table away");
    }

    #[test]
    fn ctrl_o_puts_another_documents_text_in_at_the_caret() {
        let mut source = Preview::new().unwrap();
        for character in "끼워 넣을 글".chars() {
            assert!(source.insert_character(character));
        }
        let bytes = source.editor.encode_document(source.version, jueony_editor_native::DocumentFormat::Hwpx).unwrap();
        let mut preview = Preview::new().unwrap();
        for character in "앞뒤".chars() {
            assert!(preview.insert_character(character));
        }
        preview.move_horizontal(crate::selection::Direction::Left, false);
        assert!(preview.can_insert_document());
        assert_eq!(preview.insert_document_file(&bytes), Ok(()));
        let all: String = (0..6).filter_map(|index| preview.editor.paragraph(preview.version, Paragraph { section: 0, index }).ok().map(str::to_owned))
            .collect::<Vec<_>>().join("|");
        assert!(all.contains("끼워 넣을 글") && all.starts_with('앞'), "{all}");
        let unchanged = preview.version;
        assert!(preview.insert_document_file(b"not a document").is_err());
        assert_eq!(preview.version, unchanged, "a bad file changes nothing");
    }

    #[test]
    fn arrows_go_into_through_and_out_of_a_table_like_hangul() {
        let mut preview = Preview::new().unwrap();
        for character in "앞 문단".chars() {
            assert!(preview.insert_character(character));
        }
        assert!(preview.committed_unit(13));
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        let cell = |preview: &Preview| preview.cell_focus.map(|focus| (focus.caret.paragraph.row, focus.caret.paragraph.column));
        assert_eq!(cell(&preview), Some((0, 0)), "a new table takes the caret");
        assert!(preview.move_vertical_through_table(true).is_some());
        assert_eq!(cell(&preview), Some((1, 0)), "↓ goes to the cell below");
        assert!(preview.move_vertical_through_table(false).is_some());
        assert_eq!(cell(&preview), Some((0, 0)), "↑ comes back");
        assert!(preview.move_vertical_through_table(false).is_some());
        assert_eq!(cell(&preview), None, "↑ from the first row leaves the table");
        assert_eq!(preview.caret.paragraph.index, 0);
        assert!(preview.move_vertical_through_table(true).is_some());
        assert_eq!(cell(&preview), Some((0, 0)), "↓ from the line above enters the table");
    }

    #[test]
    fn f3_starts_a_block_then_takes_word_paragraph_and_document_like_hangul() {
        let mut preview = three_paragraphs();
        assert!(preview.go_to_body_position(at(0, "가".len())).is_ok());
        let selection = |preview: &Preview| (preview.selection.anchor(), preview.caret);
        preview.expand_block_selection();
        assert!(preview.block_selection_active());
        assert_eq!(selection(&preview).1, at(0, "가".len()));
        assert!(selection(&preview).0.is_none_or(|anchor| anchor == preview.caret), "the first press selects nothing");
        preview.expand_block_selection();
        assert_eq!(selection(&preview), (Some(at(0, 0)), at(0, "가나다 ".len())), "the word with the space after it, as Hangul takes it");
        preview.expand_block_selection();
        assert_eq!(selection(&preview), (Some(at(0, 0)), at(1, 0)), "the paragraph with its end, up to the next paragraph");
        preview.expand_block_selection();
        assert!(preview.has_body_span(), "the fourth press takes the whole document");
    }

    #[test]
    fn alt_shift_words_cross_paragraphs_and_paragraphs_move_selected() {
        let mut preview = three_paragraphs();
        // From the end of the first paragraph, Alt+Shift+→ goes on into the second.
        assert!(preview.go_to_body_position(at(0, "가나다 라마바".len())).is_ok());
        assert!(preview.move_body_word_across(true).is_some());
        assert_eq!(preview.caret, at(1, 0));
        assert!(preview.move_body_word_across(false).is_some());
        assert_eq!(preview.caret, at(0, "가나다 라마바".len()));
        // Alt+Shift+↓ moves the first paragraph below the second and leaves it selected.
        assert_eq!(preview.move_body_paragraph_text(true), Ok(true));
        let text = |preview: &Preview, index| preview.editor.paragraph(preview.version, Paragraph { section: 0, index }).unwrap().to_owned();
        assert_eq!((text(&preview, 0), text(&preview, 1)), ("사아자 차카타".to_owned(), "가나다 라마바".to_owned()));
        assert_eq!(preview.selection.anchor(), Some(at(1, 0)));
        assert_eq!(preview.caret, at(1, "가나다 라마바".len()));
        // At the last paragraph there is nowhere to go.
        assert!(preview.go_to_body_position(at(2, 0)).is_ok());
        assert_eq!(preview.move_body_paragraph_text(true), Ok(false));
        // Alt+Shift+↑ takes the last paragraph above the one before it, and no paragraph is
        // added or lost on the way.
        let last = text(&preview, 2);
        assert_eq!(preview.move_body_paragraph_text(false), Ok(true));
        assert_eq!((text(&preview, 1), text(&preview, 2)), (last.clone(), "가나다 라마바".to_owned()));
        assert!(preview.editor.paragraph(preview.version, Paragraph { section: 0, index: 3 }).is_err());
        assert_eq!(preview.caret, at(1, last.len()));
    }

    /// Hangul 2024 (12-22): ← at the start of a paragraph reached with Ctrl+↓ goes to the end of
    /// the one before.
    #[test]
    fn left_after_ctrl_down_goes_back_over_the_paragraph_break() {
        let mut preview = three_paragraphs();
        assert!(preview.go_to_body_position(at(0, 0)).is_ok());
        assert!(preview.move_body_adjacent_paragraph(true).is_some());
        assert_eq!(preview.caret, at(1, 0));
        preview.move_horizontal(Direction::Left, false);
        assert_eq!(preview.caret, at(0, "가나다 라마바".len()));
    }

    /// Hangul 2024 (12-22): Ctrl+Shift+↓ takes the block on to the next paragraph's start, and
    /// Ctrl+Shift+↑ inside a paragraph back to its own start.
    #[test]
    fn ctrl_shift_up_and_down_block_to_paragraph_starts() {
        let mut preview = three_paragraphs();
        let inside = at(0, "가나다 ".len());
        assert!(preview.go_to_body_position(inside).is_ok());
        assert!(preview.extend_body_adjacent_paragraph(true).is_some());
        assert_eq!((preview.selection.anchor(), preview.caret), (Some(inside), at(1, 0)));
        let inside = at(1, "사아자 ".len());
        assert!(preview.go_to_body_position(inside).is_ok());
        assert!(preview.extend_body_adjacent_paragraph(false).is_some());
        assert_eq!((preview.selection.anchor(), preview.caret), (Some(inside), at(1, 0)));
        // Typing over a block that ends at the next paragraph's start takes the break with it.
        let inside = at(0, "가나다 ".len());
        assert!(preview.go_to_body_position(inside).is_ok());
        assert!(preview.extend_body_adjacent_paragraph(true).is_some());
        assert!(preview.committed_unit(u16::from(b'X')));
        let text = |preview: &Preview, index| preview.editor.paragraph(preview.version, Paragraph { section: 0, index }).unwrap().to_owned();
        assert_eq!(text(&preview, 0), "가나다 X사아자 차카타");
        // The same from a paragraph of several lines.
        let mut preview = Preview::new().unwrap();
        let long = "가나다 ".repeat(26);
        for (index, text) in [long.trim_end(), "second"].iter().enumerate() {
            if index > 0 {
                assert!(preview.committed_unit(13));
            }
            for character in text.chars() {
                assert!(preview.insert_character(character));
            }
        }
        let inside = at(0, "가나다 가나다 ".len());
        assert!(preview.go_to_body_position(inside).is_ok());
        assert!(preview.extend_body_adjacent_paragraph(true).is_some());
        assert_eq!((preview.selection.anchor(), preview.caret), (Some(inside), at(1, 0)));
        assert!(preview.committed_unit(u16::from(b'X')));
        assert_eq!(text(&preview, 0), "가나다 가나다 Xsecond");
    }

    /// Hangul 2024 (12-25): Alt+Shift+End blocks from the caret to the paragraph's end and
    /// Alt+Shift+Home to its start; typing replaces just that part.
    #[test]
    fn alt_shift_home_and_end_block_to_the_paragraph_edges() {
        let text = |preview: &Preview, index| preview.editor.paragraph(preview.version, Paragraph { section: 0, index }).unwrap().to_owned();
        let mut preview = three_paragraphs();
        let inside = at(0, "가나다 ".len());
        assert!(preview.go_to_body_position(inside).is_ok());
        assert!(preview.extend_body_paragraph_edge(true).is_some());
        assert_eq!((preview.selection.anchor(), preview.caret), (Some(inside), at(0, "가나다 라마바".len())));
        assert!(preview.committed_unit(u16::from(b'X')));
        assert_eq!((text(&preview, 0), text(&preview, 1)), ("가나다 X".to_owned(), "사아자 차카타".to_owned()));
        let inside = at(1, "사아자 ".len());
        assert!(preview.go_to_body_position(inside).is_ok());
        assert!(preview.extend_body_paragraph_edge(false).is_some());
        assert_eq!((preview.selection.anchor(), preview.caret), (Some(inside), at(1, 0)));
        assert!(preview.committed_unit(u16::from(b'Y')));
        assert_eq!((text(&preview, 0), text(&preview, 1)), ("가나다 X".to_owned(), "Y차카타".to_owned()));
    }

    #[test]
    fn alt_y_deletes_to_the_line_end_and_typing_replaces_a_select_all() {
        let mut preview = three_paragraphs();
        assert!(preview.go_to_body_position(at(0, "가나다 ".len())).is_ok());
        preview.delete_to_line_end();
        assert_eq!(preview.editor.paragraph(preview.version, Paragraph { section: 0, index: 0 }), Ok("가나다 "));
        assert_eq!(preview.editor.paragraph(preview.version, Paragraph { section: 0, index: 1 }), Ok("사아자 차카타"));
        assert!(preview.select_all_body());
        assert!(preview.committed_unit(u16::from(b'X')));
        assert_eq!(preview.editor.paragraph(preview.version, Paragraph { section: 0, index: 0 }), Ok("X"));
        assert!(preview.editor.paragraph(preview.version, Paragraph { section: 0, index: 1 }).is_err());
    }

    #[test]
    fn shift_enter_breaks_the_line_inside_one_paragraph() {
        let mut preview = Preview::new().unwrap();
        for character in "가나".chars() {
            assert!(preview.insert_character(character));
        }
        assert!(preview.insert_line_break());
        assert!(preview.insert_character('다'));
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "가나\n다");
        assert_eq!(preview.body_section_count(), 1);
        assert!(preview.editor.paragraph(preview.version, Paragraph { section: 0, index: 1 }).is_err(), "still one paragraph");
    }
}

impl Preview {
    /// 감추기 flags of the body paragraph the caret is in (header, footer, master page, border,
    /// fill, page number), for a page the checked middle-page route does not take.
    pub(crate) fn caret_page_hide(&self) -> Option<[bool; 6]> {
        let (version, at) = self.unselected_body_page_insertion().ok()?;
        Some(self.editor.paragraph_page_hide(version, at.paragraph))
    }

    /// Puts 감추기 in the caret's body paragraph, as Hangul does on any page; false when nothing
    /// changes.
    pub(crate) fn set_caret_page_hide(&mut self, flags: [bool; 6]) -> Result<bool, DocumentError> {
        let (version, at) = self.unselected_body_page_insertion()?;
        let next = self.editor.set_paragraph_page_hide(version, at.paragraph, flags)?;
        if next == version {
            return Ok(false);
        }
        self.refresh_formatted_body(next);
        Ok(true)
    }
}

impl Preview {
    /// 색인 표시, kept in the document as Hangul 2024 keeps it (12-22): in front of the word the
    /// caret is in or just after ("xx abc|" and "xx a|bc" both mark before "abc").
    pub(crate) fn add_index_mark_at_caret(&mut self, first: &str, second: &str) -> Result<(), DocumentError> {
        let (version, mut at) = self.body_insertion()?;
        if let Some((_, before)) = self.text_before_caret() {
            let before = before.get(..at.byte.min(before.len())).unwrap_or(&before);
            at.byte = before.rfind(char::is_whitespace).map_or(0, |space| space + before[space..].chars().next().map_or(1, char::len_utf8));
        }
        let next = self.editor.add_body_index_mark(version, at, first, second)?;
        self.refresh_story_page(next);
        Ok(())
    }

    /// Every 색인 표시 the document holds: 첫 번째 낱말 and 두 번째 낱말.
    pub(crate) fn body_index_marks(&self) -> Vec<(String, String)> {
        self.editor.body_index_marks(self.version)
    }

    /// Each 색인 표시 of the body in order: 첫 번째 낱말, 두 번째 낱말 and the page it stands on.
    pub(crate) fn body_index_entries(&self) -> Vec<(String, String, u32)> {
        let infos = self.editor.story_paragraphs(self.version).unwrap_or_default();
        let places = infos.iter().filter(|info| info.kind == jueony_editor_native::story_edits::StoryKind::Body).flat_map(|info| {
            info.controls.iter().filter(|control| control.label == "색인 표시").map(move |control| TextPosition {
                paragraph: Paragraph { section: info.place.section, index: info.place.root }, byte: control.byte,
            })
        });
        self.body_index_marks().into_iter().zip(places).map(|((first, second), at)| {
            let page = self.editor.caret_rect(self.version, at).map_or(1, |rect| rect.page_index + 1);
            (first, second, page)
        }).collect()
    }
}
