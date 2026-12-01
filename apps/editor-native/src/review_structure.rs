//! Structure-centred model of a reviewed change (N029).
//!
//! An approval keeps showing the exact before/after text that the user approves. This module
//! reads that text and names the document structures it changes: which paragraph, table cell,
//! header, note, object or section, whether the change adds, removes or replaces, and only the
//! values that actually differ. The approval window lists these units and moves both text panes
//! to the selected one.

use std::fmt::Write;
use std::ops::Range;

/// Units kept for the list. Later units are counted and reported as omitted, never dropped silently.
const MAX_LISTED_UNITS: usize = 256;
const MAX_LOCATION_CHARS: usize = 72;
const MAX_VALUE_CHARS: usize = 28;
const SEGMENT: &str = " · ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StructureKind {
    Paragraph,
    TableCell,
    Table,
    HeaderFooter,
    MasterPage,
    Note,
    Object,
    Field,
    Bookmark,
    Style,
    List,
    Section,
    Page,
    Other,
}

impl StructureKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Paragraph => "본문 문단",
            Self::TableCell => "표 셀",
            Self::Table => "표",
            Self::HeaderFooter => "머리말·꼬리말",
            Self::MasterPage => "바탕쪽",
            Self::Note => "각주·미주",
            Self::Object => "개체",
            Self::Field => "누름틀·필드",
            Self::Bookmark => "책갈피",
            Self::Style => "스타일",
            Self::List => "번호·글머리표",
            Self::Section => "구역",
            Self::Page => "쪽",
            Self::Other => "기타",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StructureOperation {
    Insert,
    Delete,
    Replace,
    Unchanged,
}

impl StructureOperation {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Insert => "추가",
            Self::Delete => "삭제",
            Self::Replace => "변경",
            Self::Unchanged => "미변경",
        }
    }
}

/// One changed document structure and where its text starts in each pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StructureUnit {
    pub(crate) kind: StructureKind,
    pub(crate) operation: StructureOperation,
    /// Single-line address shared by both sides, such as a section, paragraph or cell.
    pub(crate) location: String,
    /// Short single-line previews of the values that differ. Empty when that side has none.
    pub(crate) before: String,
    pub(crate) after: String,
    /// UTF-16 ranges of this unit in the before and after pane text.
    pub(crate) before_at: Range<usize>,
    pub(crate) after_at: Range<usize>,
    /// Whether the positions were taken where the unit's own text was written. Only units that
    /// were not placed are searched for in the panes.
    pub(crate) placed: bool,
}

impl StructureUnit {
    /// A changed value of a structure that exists on both sides.
    pub(crate) fn replace(kind: StructureKind, location: &str, before: &str, after: &str) -> Self {
        Self::new(kind, StructureOperation::Replace, location, before, after)
    }

    /// A structure that only the after side has.
    pub(crate) fn insert(kind: StructureKind, location: &str, after: &str) -> Self {
        Self::new(kind, StructureOperation::Insert, location, "", after)
    }

    /// A structure that only the before side has.
    pub(crate) fn delete(kind: StructureKind, location: &str, before: &str) -> Self {
        Self::new(kind, StructureOperation::Delete, location, before, "")
    }

    /// Builds a unit for a producer that knows the structure. Pane positions are found later.
    pub(crate) fn new(
        kind: StructureKind, operation: StructureOperation, location: &str, before: &str, after: &str,
    ) -> Self {
        Self {
            kind, operation,
            location: single_line(location, MAX_LOCATION_CHARS),
            before: single_line(before, MAX_VALUE_CHARS),
            after: single_line(after, MAX_VALUE_CHARS),
            before_at: 0..0, after_at: 0..0, placed: false,
        }
    }

    /// The list row: order, structure kind, address, operation and the differing values.
    pub(crate) fn row(&self, order: usize) -> String {
        let mut row = format!("{order}. [{}] ", self.kind.label());
        if !self.location.is_empty() {
            row.push_str(&self.location);
            row.push_str(" — ");
        }
        row.push_str(self.operation.label());
        if self.operation != StructureOperation::Unchanged {
            match (self.before.is_empty(), self.after.is_empty()) {
                (false, false) => { let _ = write!(row, ": {} → {}", self.before, self.after); }
                (true, false) => { let _ = write!(row, ": {}", self.after); }
                (false, true) => { let _ = write!(row, ": {}", self.before); }
                (true, true) => {}
            }
        }
        row
    }
}

/// The structures touched by one reviewed change, in the order the approval text shows them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReviewStructure {
    units: Vec<StructureUnit>,
    counts: Vec<(StructureKind, usize)>,
    changed: usize,
    unchanged: usize,
    omitted: usize,
}

impl ReviewStructure {
    /// Reads the structure units out of the exact approval text.
    ///
    /// `hint` is the kind the caller already knows from the edit it staged. Without it the kind
    /// is read from the address and the first differing value. Runs in time linear in the text.
    pub(crate) fn derive(hint: Option<StructureKind>, before: &str, after: &str) -> Self {
        let (old, new) = (split_lines(before), split_lines(after));
        let (old_blocks, new_blocks) = (blocks(&old), blocks(&new));
        let pairs: Vec<(Range<usize>, Range<usize>)> = if old_blocks.len() == new_blocks.len() {
            old_blocks.into_iter().zip(new_blocks).collect()
        } else {
            // The two sides do not share a block layout, so the whole text is one unit.
            vec![(span(&old), span(&new))]
        };
        let total = pairs.len();
        let mut structure = Self::default();
        for (index, (old_range, new_range)) in pairs.into_iter().enumerate() {
            let (old_lines, new_lines) = (&old[old_range], &new[new_range]);
            if old_lines.is_empty() && new_lines.is_empty() {
                continue;
            }
            let same = old_lines.len() == new_lines.len()
                && old_lines.iter().zip(new_lines).all(|(left, right)| left.text == right.text);
            // A leading block repeated on both sides is a shared heading, not a document structure.
            if same && index == 0 && total > 1 {
                continue;
            }
            if !same {
                if let Some(units) = cell_rows(hint, old_lines, new_lines) {
                    units.into_iter().for_each(|unit| structure.push(unit));
                    continue;
                }
            }
            structure.push(unit(hint, old_lines, new_lines, same));
        }
        structure
    }

    /// Builds the structure from units a caller already typed, without pane positions.
    #[allow(dead_code)] // Used by tests and by callers that render their own view.
    pub(crate) fn from_units(units: impl IntoIterator<Item = StructureUnit>) -> Self {
        let mut structure = Self::default();
        for unit in units {
            structure.push(unit);
        }
        structure
    }

    /// Builds the structure from typed units and finds where each starts in the two panes.
    ///
    /// A unit is found by its location, or by its value when the location is empty or absent,
    /// searching forward from the previous unit. A unit that cannot be found keeps the previous
    /// position, so selecting it never moves a pane backwards past text already listed.
    pub(crate) fn anchored(units: impl IntoIterator<Item = StructureUnit>, before: &str, after: &str) -> Self {
        let (mut left, mut right) = (Anchor::new(before), Anchor::new(after));
        let mut structure = Self::default();
        for mut unit in units {
            // A placed unit already points at its own text. Searching could only move it.
            if !unit.placed && structure.units.len() < MAX_LISTED_UNITS {
                unit.before_at = left.find(&[unit.location.as_str(), unit.before.as_str()]);
                unit.after_at = right.find(&[unit.location.as_str(), unit.after.as_str()]);
            }
            structure.push(unit);
        }
        structure
    }

    fn push(&mut self, unit: StructureUnit) {
        if unit.operation == StructureOperation::Unchanged {
            self.unchanged += 1;
        } else {
            self.changed += 1;
            match self.counts.iter_mut().find(|(kind, _)| *kind == unit.kind) {
                Some((_, count)) => *count += 1,
                None => self.counts.push((unit.kind, 1)),
            }
        }
        if self.units.len() < MAX_LISTED_UNITS {
            self.units.push(unit);
        } else {
            self.omitted += 1;
        }
    }

    #[allow(dead_code)] // Read by tests and by typed callers that render their own view.
    pub(crate) fn units(&self) -> &[StructureUnit] {
        &self.units
    }

    /// Number of structures whose content or setting differs, including ones omitted from the list.
    #[allow(dead_code)]
    pub(crate) fn changed(&self) -> usize {
        self.changed
    }

    /// Counts by structure kind in first-appearance order, then unchanged and omitted units.
    pub(crate) fn summary(&self) -> String {
        let mut summary = format!("{}개", self.changed);
        for (kind, count) in &self.counts {
            let _ = write!(summary, "{SEGMENT}{} {count}", kind.label());
        }
        if self.unchanged > 0 {
            let _ = write!(summary, "{SEGMENT}미변경 {}", self.unchanged);
        }
        if self.omitted > 0 {
            let _ = write!(summary, "{SEGMENT}목록 생략 {}", self.omitted);
        }
        summary
    }

    /// One row per listed unit, followed by a notice when later units are not listed.
    pub(crate) fn rows(&self) -> Vec<String> {
        let mut rows: Vec<String> = self.units.iter().enumerate().map(|(index, unit)| unit.row(index + 1)).collect();
        if self.omitted > 0 {
            rows.push(format!(
                "이후 변경 구조 {}개는 목록에서 생략했습니다. 전체 내용은 아래 두 칸에 있습니다.", self.omitted,
            ));
        }
        rows
    }

    /// UTF-16 positions in the before and after pane where the listed row starts.
    pub(crate) fn row_target(&self, row: usize) -> Option<(usize, usize)> {
        self.units.get(row).map(|unit| (unit.before_at.start, unit.after_at.start))
    }
}

/// Where the approval window's structure list comes from.
pub(crate) enum StructureSource {
    /// Read from the approval text, with the kind the caller knows, if any.
    Derived(Option<StructureKind>),
    /// Typed by the producer of the approval text.
    Typed(Vec<StructureUnit>),
}

impl From<Option<StructureKind>> for StructureSource {
    fn from(kind: Option<StructureKind>) -> Self {
        Self::Derived(kind)
    }
}

impl From<StructureKind> for StructureSource {
    fn from(kind: StructureKind) -> Self {
        Self::Derived(Some(kind))
    }
}

impl From<Vec<StructureUnit>> for StructureSource {
    fn from(units: Vec<StructureUnit>) -> Self {
        Self::Typed(units)
    }
}

impl StructureSource {
    pub(crate) fn resolve(self, before: &str, after: &str) -> ReviewStructure {
        match self {
            Self::Derived(kind) => ReviewStructure::derive(kind, before, after),
            // A producer that types no unit leaves the list to the text, so no change goes unlisted.
            Self::Typed(units) if units.is_empty() => ReviewStructure::derive(None, before, after),
            Self::Typed(units) => ReviewStructure::anchored(units, before, after),
        }
    }
}

/// Writes the approval text of both panes and places each structure unit where its own text
/// starts.
///
/// A producer that writes its text here cannot move a unit away from that text when the text
/// format changes: positions are taken while the text is written, and the unit's location and
/// values are the same strings the producer writes.
#[derive(Default)]
pub(crate) struct ReviewTextBuilder {
    before: String,
    after: String,
    before_units: usize,
    after_units: usize,
    units: Vec<StructureUnit>,
}

/// The text of both panes and the units placed in it.
pub(crate) struct BuiltReviewText {
    pub(crate) before: String,
    pub(crate) after: String,
    pub(crate) units: Vec<StructureUnit>,
}

impl BuiltReviewText {
    /// `{location}{separator}{value}` on each side, with `unit` placed where the text starts.
    pub(crate) fn one_line(unit: StructureUnit, location: &str, separator: &str, before: &str, after: &str) -> Self {
        let mut text = ReviewTextBuilder::default();
        text.unit(unit).both(location).both(separator).sides(before, after);
        text.finish()
    }
}

impl ReviewTextBuilder {
    /// Appends the same text to both panes.
    pub(crate) fn both(&mut self, text: &str) -> &mut Self {
        self.sides(text, text)
    }

    /// Appends one text to each pane.
    pub(crate) fn sides(&mut self, before: &str, after: &str) -> &mut Self {
        self.before.push_str(before);
        self.before_units += before.encode_utf16().count();
        self.after.push_str(after);
        self.after_units += after.encode_utf16().count();
        self
    }

    /// Starts a unit at the current end of each pane. The text written next is the unit's own.
    pub(crate) fn unit(&mut self, mut unit: StructureUnit) -> &mut Self {
        unit.before_at = self.before_units..self.before_units;
        unit.after_at = self.after_units..self.after_units;
        unit.placed = true;
        self.units.push(unit);
        self
    }

    pub(crate) fn finish(self) -> BuiltReviewText {
        BuiltReviewText { before: self.before, after: self.after, units: self.units }
    }
}

/// A forward search through one pane that keeps its UTF-16 position.
struct Anchor<'a> {
    text: &'a str,
    byte: usize,
    unit: usize,
}

impl<'a> Anchor<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, byte: 0, unit: 0 }
    }

    fn find(&mut self, needles: &[&str]) -> Range<usize> {
        for needle in needles {
            // A shortened location or value ends with an ellipsis that the pane does not have.
            let needle = needle.trim_end_matches('…').trim();
            if needle.is_empty() || needle.contains('\u{fffd}') {
                continue;
            }
            let found = self.text[self.byte..].find(needle).map(|at| self.byte + at)
                .or_else(|| self.text.find(needle));
            let Some(start) = found else { continue };
            if start < self.byte {
                (self.byte, self.unit) = (0, 0);
            }
            self.unit += self.text[self.byte..start].encode_utf16().count();
            self.byte = start;
            return self.unit..self.unit + needle.encode_utf16().count();
        }
        self.unit..self.unit
    }
}

impl crate::model_session::PendingDocumentEdit {
    /// Units typed by the producer of a staged edit, when it types them.
    #[allow(unreachable_patterns)]
    pub(crate) fn structure_units(&self) -> Option<Vec<StructureUnit>> {
        Some(match self {
            Self::BodyWeight(review) => review.structure_units(),
            Self::Outline(review) => review.structure_units(),
            Self::NumberingClear(review) => review.structure_units(),
            Self::NumberingClone(review) => review.structure_units(),
            Self::ParagraphTabs(review) => review.structure_units(),
            Self::ParagraphDecoration(review) => review.structure_units(),
            Self::BasicListCreate(review) => review.structure_units(),
            Self::ApplyStyle(review) => review.structure_units(),
            Self::BodyParagraphFormat(review) => review.structure_units(),
            Self::NextStyle(review) => review.structure_units(),
            Self::BodyParagraphInsert(_, review) => review.structure_units(),
            Self::StyleCreate(review) => review.structure_units(),
            Self::StyleRename(review) => review.structure_units(),
            Self::CharacterStyleDefinition(review) => review.structure_units(),
            Self::StyleImport(review) => review.structure_units(),
            Self::GalleryImport(review) => review.structure_units(),
            Self::StyleOrder(review) => review.structure_units(),
            Self::StyleShortcut(review) => review.structure_units(),
            Self::PageHide(target) => target.structure_units(),
            Self::LineNumbers(target) => target.structure_units(),
            Self::SectionPaper(target) => target.review.structure_units(),
            Self::SectionLayout(target) => target.review.structure_units(),
            Self::SectionTabs(target) => target.review.structure_units(),
            Self::BlankTable(_, review) => review.structure_units(),
            Self::Bookmark(review) => review.structure_units(),
            Self::DeleteBookmark(review) => review.structure_units(),
            Self::HeaderFooterText(review) => review.structure_units(),
            Self::HeaderFooterBold(review) => review.structure_units(),
            Self::HeaderFooterAlignment(_, review) => review.structure_units(),
            Self::HeaderFooterCreation(review) => review.structure_units(),
            Self::HeaderFooterDeletion(review) => review.structure_units(),
            Self::MasterLine(_, review) => review.structure_units(),
            Self::SolidBackground(_, review) => review.structure_units(),
            Self::SectionColumns(review) => review.structure_units(),
            Self::TableRowSplit(review) => review.structure_units(),
            Self::NestedCellText(review) => review.structure_units(),
            Self::NestedSpan(review) => review.structure_units(),
            Self::StoredSum(review) => review.structure_units(),
            Self::FormulaFill(review) => review.structure_units(),
            Self::MonthFill(target) => target.structure_units(),
            Self::SplitPrimary(review) => review.structure_units(),
            Self::ReplacePrimary(review) => review.structure_units(),
            Self::SimpleCellText(review) => review.structure_units(),
            Self::RectangleMerge(_, review) => review.structure_units(),
            Self::RepeatTitles(_, review) => review.structure_units(),
            Self::TableGeometry(_, review) => review.structure_units(),
            Self::TablePageBreak(_, review) => review.structure_units(),
            Self::JoinTables(review) => review.structure_units(),
            Self::Subdivision(review) => review.structure_units(),
            Self::SectionMerge(_, review) => review.structure_units(),
            Self::PositionedNestedCaption(review) => review.structure_units(),
            Self::SectionBreak(target) => target.structure_units(),
            Self::ReplaceBody(review) => return review.structure_units(),
            _ => return None,
        })
    }

    /// The structure a staged edit changes. New edit kinds fall back to reading the approval text.
    #[allow(unreachable_patterns)]
    pub(crate) fn structure_kind(&self) -> Option<StructureKind> {
        Some(match self {
            Self::ReplaceBody(..) | Self::BodyParagraphInsert(..) | Self::BodyWeight(..)
            | Self::BodyParagraphFormat(..) | Self::ParagraphTabs(..) | Self::ParagraphDecoration(..) => StructureKind::Paragraph,
            Self::Outline(..) | Self::NumberingClear(..) | Self::BasicListCreate(..)
            | Self::NumberingClone(..) => StructureKind::List,
            Self::StyleRename(..) | Self::StyleCreate(..) | Self::NextStyle(..) | Self::ApplyStyle(..)
            | Self::CharacterStyleDefinition(..) | Self::StyleImport(..) | Self::GalleryImport(..) | Self::StyleOrder(..)
            | Self::StyleShortcut(..) => StructureKind::Style,
            Self::Bookmark(..) | Self::DeleteBookmark(..) => StructureKind::Bookmark,
            Self::SplitPrimary(..) | Self::SimpleCellText(..) | Self::ReplacePrimary(..) | Self::RectangleMerge(..)
            | Self::Subdivision(..) | Self::FormulaFill(..) | Self::StoredSum(..) | Self::MonthFill(..)
            | Self::NestedCellText(..) | Self::NestedSpan(..) => StructureKind::TableCell,
            Self::RepeatTitles(..) | Self::TablePageBreak(..) | Self::JoinTables(..) | Self::TableRowSplit(..)
            | Self::BlankTable(..) | Self::TableGeometry(..) => StructureKind::Table,
            Self::PositionedNestedCaption(..) => StructureKind::Object,
            Self::SectionTabs(..) | Self::SectionPaper(..) | Self::SectionMerge(..) | Self::SectionColumns(..)
            | Self::SectionBreak(..) | Self::LineNumbers(..) | Self::SolidBackground(..) => StructureKind::Section,
            Self::PageHide(..) => StructureKind::Page,
            Self::SectionLayout(target) => target.review.structure_kind(),
            Self::MasterLine(..) => StructureKind::MasterPage,
            Self::HeaderFooterAlignment(..) | Self::HeaderFooterBold(..) | Self::HeaderFooterCreation(..)
            | Self::HeaderFooterDeletion(..) | Self::HeaderFooterText(..) => StructureKind::HeaderFooter,
            _ => return None,
        })
    }
}

struct Line<'a> {
    text: &'a str,
    /// UTF-16 range of the line content in its pane, without the line break.
    at: Range<usize>,
}

fn split_lines(text: &str) -> Vec<Line<'_>> {
    let mut offset = 0;
    text.split('\n').map(|raw| {
        let start = offset;
        let units = raw.encode_utf16().count();
        offset += units + 1;
        let content = raw.strip_suffix('\r').unwrap_or(raw);
        Line { text: content, at: start..start + units - (raw.len() - content.len()) }
    }).collect()
}

/// Runs of lines separated by blank lines.
fn blocks(lines: &[Line<'_>]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut start = None;
    for (index, line) in lines.iter().enumerate() {
        match (line.text.trim().is_empty(), start) {
            (true, Some(first)) => {
                found.push(first..index);
                start = None;
            }
            (false, None) => start = Some(index),
            _ => {}
        }
    }
    if let Some(first) = start {
        found.push(first..lines.len());
    }
    found
}

/// From the first to the last line that has content.
fn span(lines: &[Line<'_>]) -> Range<usize> {
    let filled = |line: &Line<'_>| !line.text.trim().is_empty();
    match (lines.iter().position(filled), lines.iter().rposition(filled)) {
        (Some(first), Some(last)) => first..last + 1,
        _ => 0..0,
    }
}

fn unit(hint: Option<StructureKind>, old: &[Line<'_>], new: &[Line<'_>], same: bool) -> StructureUnit {
    let equal = |pair: &(&Line<'_>, &Line<'_>)| pair.0.text == pair.1.text;
    let prefix = old.iter().zip(new).take_while(equal).count();
    let suffix = if same { 0 } else {
        old[prefix..].iter().rev().zip(new[prefix..].iter().rev()).take_while(equal).count()
    };
    let old_values = &old[prefix..old.len() - suffix];
    let new_values = &new[prefix..new.len() - suffix];

    // An unchanged unit is addressed by its first line. Its remaining lines are content, not address.
    let address = if same { prefix.min(1) } else { prefix };
    let mut location = old[..address].iter().map(|line| line.text.trim()).collect::<Vec<_>>().join(SEGMENT);
    let (mut before, mut after) = (value_text(old_values), value_text(new_values));
    if let ([old_line], [new_line]) = (old_values, new_values) {
        // One differing line on each side: keep only the segments that differ.
        let (shared, old_rest, new_rest) = differing_segments(old_line.text, new_line.text);
        if prefix == 0 {
            location = shared;
        }
        (before, after) = (old_rest, new_rest);
    }

    let operation = if same {
        StructureOperation::Unchanged
    } else {
        stated_operation(&location).unwrap_or_else(|| inferred_operation(prefix == 0, &before, &after))
    };
    let kind = hint.unwrap_or_else(|| kind_of(&location, &before, &after));
    let at = |lines: &[Line<'_>]| match (lines.first(), lines.last()) {
        (Some(first), Some(last)) => first.at.start..last.at.end,
        _ => 0..0,
    };
    StructureUnit {
        kind, operation,
        location: single_line(&location, MAX_LOCATION_CHARS),
        before: preview(&before, old_values.len()),
        after: preview(&after, new_values.len()),
        before_at: at(old), after_at: at(new), placed: true,
    }
}

/// Splits a block that lists one table cell per line, such as a formula or date fill, into a
/// unit per cell whose value differs. Lines without a cell address are keyed by their first
/// segment, so a setting shown on one side only is still listed. Cells repeated unchanged on
/// both sides are context and are not listed.
fn cell_rows(hint: Option<StructureKind>, old: &[Line<'_>], new: &[Line<'_>]) -> Option<Vec<StructureUnit>> {
    let (old_rows, new_rows) = (keyed_rows(old), keyed_rows(new));
    let cells = |rows: &[KeyedRow<'_, '_>]| rows.iter().filter(|row| row.cell).count();
    let (old_cells, new_cells) = (cells(&old_rows), cells(&new_rows));
    let listed = old_cells.max(new_cells) >= 2 || (old_cells >= 1 && new_cells >= 1 && old.len() != new.len());
    if !listed {
        return None;
    }
    // Keys in order of first appearance, before side first.
    let mut order: Vec<&str> = Vec::with_capacity(old_rows.len() + new_rows.len());
    let mut seen = std::collections::HashSet::with_capacity(order.capacity());
    for row in old_rows.iter().chain(&new_rows) {
        if seen.insert(row.key) {
            order.push(row.key);
        }
    }
    let old_by_key: std::collections::HashMap<&str, &KeyedRow<'_, '_>> = old_rows.iter().map(|row| (row.key, row)).collect();
    let new_by_key: std::collections::HashMap<&str, &KeyedRow<'_, '_>> = new_rows.iter().map(|row| (row.key, row)).collect();
    if old_by_key.len() != old_rows.len() || new_by_key.len() != new_rows.len() {
        // A repeated key would hide one of its lines, so the block stays one unit.
        return None;
    }
    let block_start = |lines: &[Line<'_>]| lines.first().map_or(0..0, |line| line.at.start..line.at.start);
    let mut units = Vec::new();
    for key in order {
        let (left, right) = (old_by_key.get(key), new_by_key.get(key));
        if let (Some(left), Some(right)) = (left, right) {
            if left.line.text == right.line.text {
                continue;
            }
        }
        let value = |row: Option<&&KeyedRow<'_, '_>>| row.map_or(String::new(), |row| row.value.to_owned());
        let (before, after) = match (left, right) {
            (Some(left), Some(right)) if left.cell && right.cell => {
                let (_, old_rest, new_rest) = differing_segments(left.value, right.value);
                (old_rest, new_rest)
            }
            _ => (value(left), value(right)),
        };
        let cell = left.or(right).is_some_and(|row| row.cell);
        let kind = hint.unwrap_or_else(|| if cell { StructureKind::TableCell } else { kind_of(key, &before, &after) });
        let operation = match (left, right) {
            (None, Some(_)) => StructureOperation::Insert,
            (Some(_), None) => StructureOperation::Delete,
            _ => inferred_operation(false, &before, &after),
        };
        units.push(StructureUnit {
            kind, operation,
            location: single_line(key, MAX_LOCATION_CHARS),
            before: single_line(&before, MAX_VALUE_CHARS),
            after: single_line(&after, MAX_VALUE_CHARS),
            before_at: left.map_or_else(|| block_start(old), |row| row.line.at.clone()),
            after_at: right.map_or_else(|| block_start(new), |row| row.line.at.clone()),
            placed: true,
        });
    }
    // A block whose only differences are outside keyed rows keeps the whole-block unit.
    (!units.is_empty()).then_some(units)
}

struct KeyedRow<'a, 'b> {
    line: &'b Line<'a>,
    /// The cell address, or the first segment of a line without one.
    key: &'a str,
    value: &'a str,
    cell: bool,
}

/// One row per line with content. A cell address is `N행 M열`, alone or after one label segment.
fn keyed_rows<'a, 'b>(lines: &'b [Line<'a>]) -> Vec<KeyedRow<'a, 'b>> {
    lines.iter().filter(|line| !line.text.trim().is_empty()).map(|line| {
        let text = line.text.trim();
        let mut ends = text.match_indices(SEGMENT).map(|(at, _)| at).chain([text.len()]);
        let first = ends.next().unwrap_or(text.len());
        let second = ends.next();
        let split = move |end: usize| (&text[..end], text.get(end + SEGMENT.len()..).unwrap_or(""));
        if is_cell_address(&text[..first]) && first < text.len() {
            let (key, value) = split(first);
            return KeyedRow { line, key, value, cell: true };
        }
        if let Some(second) = second.filter(|&end| end < text.len()) {
            if is_cell_address(&text[first + SEGMENT.len()..second]) {
                let (key, value) = split(second);
                return KeyedRow { line, key, value, cell: true };
            }
        }
        let (key, value) = if first < text.len() { split(first) } else { (text, "") };
        KeyedRow { line, key, value, cell: false }
    }).collect()
}

/// Exactly `N행 M열` with decimal numbers.
fn is_cell_address(segment: &str) -> bool {
    let Some((row, column)) = segment.split_once(' ') else { return false };
    let number = |part: &str, unit: &str| part.strip_suffix(unit)
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()));
    number(row, "행") && number(column, "열")
}

/// The first differing line of one side.
fn value_text(lines: &[Line<'_>]) -> String {
    lines.iter().map(|line| line.text.trim()).find(|text| !text.is_empty()).unwrap_or_default().to_owned()
}

fn preview(value: &str, lines: usize) -> String {
    let mut text = single_line(value, MAX_VALUE_CHARS);
    if lines > 1 && !text.is_empty() {
        let _ = write!(text, " 외 {}줄", lines - 1);
    }
    text
}

/// Splits two differing lines into the shared leading address and the segments that differ.
fn differing_segments(old: &str, new: &str) -> (String, String, String) {
    let (old_parts, new_parts): (Vec<&str>, Vec<&str>) = (old.split(SEGMENT).collect(), new.split(SEGMENT).collect());
    let shared = old_parts.iter().zip(&new_parts).take_while(|(left, right)| left == right).count();
    let location = old_parts[..shared].join(SEGMENT);
    let (old_rest, new_rest) = (&old_parts[shared..], &new_parts[shared..]);
    if old_rest.len() == new_rest.len() {
        let (left, right): (Vec<&str>, Vec<&str>) = old_rest.iter().zip(new_rest)
            .filter(|(left, right)| left != right).map(|(left, right)| (*left, *right)).unzip();
        (location, left.join(SEGMENT), right.join(SEGMENT))
    } else {
        (location, old_rest.join(SEGMENT), new_rest.join(SEGMENT))
    }
}

/// The body tool states its operation in the address line of each target.
fn stated_operation(location: &str) -> Option<StructureOperation> {
    [
        (" · 삽입 (", StructureOperation::Insert),
        (" · 삭제 (", StructureOperation::Delete),
        (" · 교체 (", StructureOperation::Replace),
        (" · 미변경 (", StructureOperation::Unchanged),
    ].into_iter().find(|(token, _)| location.contains(token)).map(|(_, operation)| operation)
}

fn inferred_operation(describes_action: bool, before: &str, after: &str) -> StructureOperation {
    let absent = |value: &str| {
        let value = value.trim();
        value.is_empty() || value.ends_with("없음") || matches!(value, "(빈 내용)" | "(빈 셀)" | "(빈 셀 텍스트)")
    };
    match (absent(before), absent(after)) {
        (true, false) => StructureOperation::Insert,
        (false, true) => StructureOperation::Delete,
        // Without a shared address line the after side describes the action rather than content.
        _ if describes_action && after.contains("삭제") => StructureOperation::Delete,
        _ if describes_action && (after.contains("삽입") || after.contains("추가")) => StructureOperation::Insert,
        _ => StructureOperation::Replace,
    }
}

fn kind_of(location: &str, before: &str, after: &str) -> StructureKind {
    // The body tool addresses a UTF-8 range of one body paragraph. Its values are document text.
    if location.contains("원본 UTF-8") {
        return StructureKind::Paragraph;
    }
    let values = format!("{before}\n{after}");
    specific_kind(location)
        .or_else(|| specific_kind(&values))
        .or_else(|| general_kind(location))
        .or_else(|| general_kind(&values))
        .unwrap_or(StructureKind::Other)
}

/// Structures named by their own word. Checked before the general address words.
fn specific_kind(text: &str) -> Option<StructureKind> {
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
    if has(&["바탕쪽"]) {
        return Some(StructureKind::MasterPage);
    }
    if has(&["머리말", "꼬리말"]) {
        return Some(StructureKind::HeaderFooter);
    }
    if has(&["각주", "미주"]) {
        return Some(StructureKind::Note);
    }
    if has(&["책갈피"]) {
        return Some(StructureKind::Bookmark);
    }
    if has(&["누름틀", "필드"]) {
        return Some(StructureKind::Field);
    }
    if has(&["캡션", "그림", "PNG", "도형", "글상자", "사각형"]) {
        return Some(StructureKind::Object);
    }
    if has(&["셀"]) {
        return Some(StructureKind::TableCell);
    }
    let table_word = has_table_word(text);
    if counted(text, '행') && counted(text, '열') {
        // A bare row and column is a cell address. With table-level words it describes the grid.
        let whole_table = table_word || has(&["제목", "나눔", "빈 행", "빈 열", "×"]);
        return Some(if whole_table { StructureKind::Table } else { StructureKind::TableCell });
    }
    if table_word || has(&["제목 행", "반복 제목", "빈 행", "빈 열"]) {
        return Some(StructureKind::Table);
    }
    if has(&["스타일"]) {
        return Some(StructureKind::Style);
    }
    if has(&["문단 번호", "번호 정의", "글머리표", "개요", "목록"]) {
        return Some(StructureKind::List);
    }
    None
}

/// Address words that most structures carry. They decide the kind only when nothing specific does.
fn general_kind(text: &str) -> Option<StructureKind> {
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
    if has(&["줄 번호", "용지", "다단", "단 간격", "단색 배경", "쪽 테두리", "새 구역", "빈 구역"]) || counted(text, '단') {
        return Some(StructureKind::Section);
    }
    if has(&["감추기", "쪽 번호"]) {
        return Some(StructureKind::Page);
    }
    if has(&["문단", "본문"]) {
        return Some(StructureKind::Paragraph);
    }
    if has(&["구역"]) {
        return Some(StructureKind::Section);
    }
    has(&["쪽"]).then_some(StructureKind::Page)
}

/// `표` as its own word, alone or with one particle. Words such as 표시 or 발표 do not count.
fn has_table_word(text: &str) -> bool {
    text.split(|ch: char| ch.is_whitespace() || matches!(ch, '·' | ',' | '.' | ':' | '(' | ')' | '[' | ']'))
        .any(|token| {
            let mut letters = token.chars();
            letters.next() == Some('표') && match (letters.next(), letters.next()) {
                (None, _) => true,
                (Some(particle), None) => "에의를가는와로도".contains(particle),
                _ => false,
            }
        })
}

/// A count or index written before `unit`, such as `2행` or `3단`.
fn counted(text: &str, unit: char) -> bool {
    let mut previous = ' ';
    text.chars().any(|ch| {
        let found = ch == unit && previous.is_ascii_digit();
        previous = ch;
        found
    })
}

fn single_line(text: &str, limit: usize) -> String {
    let mut line = String::new();
    for (count, ch) in text.trim().chars().enumerate() {
        if count == limit {
            line.push('…');
            break;
        }
        line.push(match ch {
            '\t' => ' ',
            ch if ch.is_control() || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') => '\u{fffd}',
            ch => ch,
        });
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(text: &str, needle: &str) -> usize {
        text[..text.find(needle).unwrap()].encode_utf16().count()
    }

    #[test]
    fn body_batch_lists_each_paragraph_range_with_its_stated_operation() {
        let summary = "검토 대상 3개 · 변경 2개 · 미변경 1개";
        let first = "본문 · 구역 1 · 문단 1 · 원본 UTF-8 0–2 · 교체 (2 → 2자)";
        let second = "본문 · 구역 1 · 문단 1 · 원본 UTF-8 2–4 · 미변경 (2 → 2자)";
        let third = "본문 · 구역 2 · 문단 5 · 원본 UTF-8 9–9 · 삽입 (0 → 4자)";
        let before = format!("{summary}\r\n\r\n{first}\r\nAB\r\n\r\n{second}\r\nCD\r\n\r\n{third}\r\n");
        let after = format!("{summary}\r\n\r\n{first}\r\n한글\r\n\r\n{second}\r\nCD\r\n\r\n{third}\r\n표를 추가");
        let structure = ReviewStructure::derive(None, &before, &after);

        assert_eq!(structure.changed(), 2);
        assert_eq!(structure.summary(), "2개 · 본문 문단 2 · 미변경 1");
        let units = structure.units();
        assert_eq!(units.len(), 3, "the shared summary block is not a structure");
        assert!(units.iter().all(|unit| unit.kind == StructureKind::Paragraph), "document text never decides the kind");
        assert_eq!(units.iter().map(|unit| unit.operation).collect::<Vec<_>>(),
            [StructureOperation::Replace, StructureOperation::Unchanged, StructureOperation::Insert]);
        assert_eq!((units[0].before.as_str(), units[0].after.as_str()), ("AB", "한글"));
        assert_eq!((units[2].before.as_str(), units[2].after.as_str()), ("", "표를 추가"));
        assert_eq!(structure.rows()[1], format!("2. [본문 문단] {second} — 미변경"));
        assert_eq!(structure.row_target(0), Some((utf16(&before, first), utf16(&after, first))));
        assert_eq!(structure.row_target(2), Some((utf16(&before, third), utf16(&after, third))));
        assert_eq!(structure.row_target(3), None);
    }

    #[test]
    fn one_line_settings_keep_the_address_and_show_only_the_differing_value() {
        let structure = ReviewStructure::derive(None, "구역 1 · 전체 쪽 머리말 · 왼쪽 정렬", "구역 1 · 전체 쪽 머리말 · 가운데 정렬");
        assert_eq!(structure.rows(), ["1. [머리말·꼬리말] 구역 1 · 전체 쪽 머리말 — 변경: 왼쪽 정렬 → 가운데 정렬"]);
        assert_eq!(structure.summary(), "1개 · 머리말·꼬리말 1");

        let paper = |left: u32| format!("1구역 · 59528 × 84188 HWPUNIT · 세로\n왼쪽 {left} · 오른쪽 8504 · 위 5668 · 아래 4252\n머리말 4252 · 꼬리말 4252 · 제본 0 HWPUNIT");
        let structure = ReviewStructure::derive(Some(StructureKind::Section), &paper(8504), &paper(5669));
        let unit = &structure.units()[0];
        assert_eq!(unit.kind, StructureKind::Section);
        assert_eq!(unit.location, "1구역 · 59528 × 84188 HWPUNIT · 세로");
        assert_eq!((unit.before.as_str(), unit.after.as_str()), ("왼쪽 8504", "왼쪽 5669"), "unchanged margins are not repeated");
    }

    #[test]
    fn table_cell_object_note_and_master_page_units_are_named_by_structure() {
        for (before, after, kind, operation) in [
            ("1쪽 · 2행 3열\r\n합계", "1쪽 · 2행 3열\r\n총계", StructureKind::TableCell, StructureOperation::Replace),
            ("2행 3열 · 셀 문단 전체 · 굵게", "2행 3열 · 셀 문단 전체 · 보통", StructureKind::TableCell, StructureOperation::Replace),
            ("1쪽 · 2행 3열", "선택한 빈 열 삭제 (3열)", StructureKind::Table, StructureOperation::Delete),
            ("1쪽 · 구역 1 · 문단 1 · 빈 본문 문단", "1쪽 · 구역 1 · 문단 1 · 빈 표 2행 × 2열 · 기본 너비",
                StructureKind::Table, StructureOperation::Replace),
            ("1구역 바탕쪽 · 기준 1쪽 · 본문 1문단\n바탕쪽 문구 없음", "1구역 바탕쪽 · 기준 1쪽 · 본문 1문단\n바탕쪽 문구 1개\n대외비",
                StructureKind::MasterPage, StructureOperation::Insert),
            ("1쪽 · 구역 1 · 본문 문단 2 · 부모 셀 1행 1열 · 중첩 셀 1행 2열 · 아래 캡션\n캡션 문구: 1줄 · 2자\n표 1",
                "1쪽 · 구역 1 · 본문 문단 2 · 부모 셀 1행 1열 · 중첩 셀 1행 2열 · 아래 캡션\n캡션 문구: 1줄 · 4자\n표 1-가",
                StructureKind::Object, StructureOperation::Replace),
            ("1구역 3문단 · 각주 2\n출처 없음", "1구역 3문단 · 각주 2\n출처: 2026년 통계", StructureKind::Note, StructureOperation::Insert),
            ("본문 · 구역 1 · 문단 1 · UTF-8 위치 3", "본문 · 구역 1 · 문단 1 · UTF-8 위치 3\r\n점 책갈피 추가: 결재",
                StructureKind::Bookmark, StructureOperation::Insert),
            ("1구역에 머리말 없음", "1구역의 전체 쪽에 빈 머리말 선언", StructureKind::HeaderFooter, StructureOperation::Insert),
            ("1단", "동일 너비 2단 · 단 간격 8.000 mm", StructureKind::Section, StructureOperation::Replace),
            ("원본 문단 스타일 본문 (#1)", "새 문단 스타일 결재\n원본의 저장 문단·글자 모양을 공유합니다.",
                StructureKind::Style, StructureOperation::Replace),
        ] {
            let structure = ReviewStructure::derive(None, before, after);
            let [unit] = structure.units() else { panic!("{before:?}: one unit expected, got {:?}", structure.units()) };
            assert_eq!((unit.kind, unit.operation), (kind, operation), "{before:?} → {after:?}");
        }
    }

    #[test]
    fn multi_cell_fills_list_each_changed_cell_and_skip_unchanged_context() {
        // The layout of the formula fill review: one line per cell, the template only after.
        let before = "1행 2열 · 10\n2행 2열 · 20\n3행 2열 · 30";
        let after = "원본 수식 · =A1*2\n1행 2열 · =A1*2 → 2\n2행 2열 · 20\n3행 2열 · =A3*2 → 6";
        let structure = ReviewStructure::derive(Some(StructureKind::TableCell), before, after);
        let rows: Vec<_> = structure.units().iter()
            .map(|unit| (unit.location.as_str(), unit.operation, unit.before.as_str(), unit.after.as_str())).collect();
        assert_eq!(rows, [
            ("1행 2열", StructureOperation::Replace, "10", "=A1*2 → 2"),
            ("3행 2열", StructureOperation::Replace, "30", "=A3*2 → 6"),
            ("원본 수식", StructureOperation::Insert, "", "=A1*2"),
        ], "the unchanged 2행 2열 is context, and the template on one side is still listed");
        assert_eq!(structure.summary(), "3개 · 표 셀 3");
        let third = structure.row_target(1).unwrap();
        assert_eq!(third, (utf16(before, "3행 2열"), utf16(after, "3행 2열")));
        // A line only on one side moves the other pane to the start of its block.
        assert_eq!(structure.row_target(2), Some((0, 0)));

        // The layout of the date fill review: shared interval and seed, then the filled cells.
        let side = |second: &str, third: &str| format!(
            "간격 · 한 달\n기준 셀 · 1행 1열 · 2026-01-31\n1행 2열 · {second}\n1행 3열 · {third}");
        let structure = ReviewStructure::derive(None, &side("(빈 셀)", "2026-03-31"), &side("2026-02-28", "2026-03-31"));
        let [unit] = structure.units() else { panic!("{:?}", structure.units()) };
        assert_eq!((unit.kind, unit.operation, unit.location.as_str(), unit.after.as_str()),
            (StructureKind::TableCell, StructureOperation::Insert, "1행 2열", "2026-02-28"));
    }

    #[test]
    fn a_single_cell_or_a_location_line_keeps_the_block_unit() {
        // One addressed value per side with the same layout is one unit, as before.
        let structure = ReviewStructure::derive(None, "2행 3열 · =SUM(A1:A2)\n100", "2행 3열 · =SUM(A1:A2)\n123");
        let [unit] = structure.units() else { panic!("{:?}", structure.units()) };
        assert_eq!((unit.location.as_str(), unit.before.as_str(), unit.after.as_str()), ("2행 3열 · =SUM(A1:A2)", "100", "123"));
        // Repeated keys on one side would hide a line, so the block is not split.
        let structure = ReviewStructure::derive(None, "1행 1열 · 가\n1행 1열 · 나", "1행 1열 · 다\n1행 1열 · 라");
        assert_eq!(structure.units().len(), 1);
        assert!(is_cell_address("12행 3열"));
        assert!(!is_cell_address("시작 위치 1행 1열"));
        assert!(!is_cell_address("1~2행 × 1~2열"));
    }

    #[test]
    fn words_that_only_contain_the_table_letter_are_not_tables() {
        assert!(has_table_word("빈 표 2행 × 2열"));
        assert!(has_table_word("뒤 표의 1행"));
        assert!(!has_table_word("이전 구역의 정의가 표시될 수 있습니다."));
        assert!(!has_table_word("발표 자료와 표준 서식"));
        assert!(counted("동일 너비 2단", '단'));
        assert!(!counted("본문 1문단", '단'));
    }

    #[test]
    fn a_known_hint_overrides_words_inside_the_values() {
        let structure = ReviewStructure::derive(Some(StructureKind::Page),
            "2쪽 · 1구역 · 본문 3문단\n머리말 표시\n쪽 번호 표시", "2쪽 · 1구역 · 본문 3문단\n머리말 감춤\n쪽 번호 감춤");
        let unit = &structure.units()[0];
        assert_eq!(unit.kind, StructureKind::Page);
        assert_eq!(unit.location, "2쪽 · 1구역 · 본문 3문단");
        assert_eq!((unit.before.as_str(), unit.after.as_str()), ("머리말 표시 외 1줄", "머리말 감춤 외 1줄"));
    }

    #[test]
    fn differing_block_layouts_become_one_unit_and_keep_both_sides() {
        let structure = ReviewStructure::derive(None, "1구역 전체 쪽 머리말\r\n첫 줄\r\n\r\n둘째 줄", "1구역 전체 쪽 머리말\r\n한 줄");
        let [unit] = structure.units() else { panic!("{:?}", structure.units()) };
        assert_eq!(unit.kind, StructureKind::HeaderFooter);
        assert_eq!(unit.location, "1구역 전체 쪽 머리말");
        assert_eq!((unit.before.as_str(), unit.after.as_str()), ("첫 줄 외 2줄", "한 줄"));
        assert_eq!(unit.before_at, 0.."1구역 전체 쪽 머리말\r\n첫 줄\r\n\r\n둘째 줄".encode_utf16().count());
    }

    #[test]
    fn large_batches_list_a_bounded_prefix_and_report_the_rest() {
        let count = MAX_LISTED_UNITS + 40;
        let side = |value: &str| (0..count).map(|index| format!("1쪽 · {}행 1열\r\n{value}{index}", index + 1))
            .collect::<Vec<_>>().join("\r\n\r\n");
        let structure = ReviewStructure::derive(None, &side("이전"), &side("이후"));
        assert_eq!(structure.changed(), count);
        assert_eq!(structure.units().len(), MAX_LISTED_UNITS);
        assert_eq!(structure.summary(), format!("{count}개 · 표 셀 {count} · 목록 생략 40"));
        let rows = structure.rows();
        assert_eq!(rows.len(), MAX_LISTED_UNITS + 1);
        assert_eq!(rows[MAX_LISTED_UNITS], "이후 변경 구조 40개는 목록에서 생략했습니다. 전체 내용은 아래 두 칸에 있습니다.");
        assert_eq!(structure.row_target(MAX_LISTED_UNITS), None, "the notice row is not a jump target");
    }

    #[test]
    fn rows_stay_single_line_and_bounded_for_long_or_control_text() {
        let long = "가".repeat(10_000);
        let structure = ReviewStructure::derive(None, "1쪽 · 1행 1열\r\n짧은\t값", &format!("1쪽 · 1행 1열\r\n{long}\u{202e}"));
        let row = &structure.rows()[0];
        assert!(!row.chars().any(|ch| matches!(ch, '\r' | '\n' | '\t' | '\u{202e}')));
        assert!(row.starts_with("1. [표 셀] 1쪽 · 1행 1열 — 변경: 짧은 값 → 가가"));
        assert!(row.chars().count() < 120, "{}", row.chars().count());
        let empty = ReviewStructure::derive(None, "", "");
        assert!(empty.units().is_empty());
        assert!(empty.rows().is_empty());
        assert_eq!(empty.summary(), "0개");
    }

    #[test]
    fn typed_units_are_anchored_forward_by_location_then_value() {
        let before = "요약\r\n\r\n1구역 · 머리말\r\n왼쪽 정렬\r\n\r\n1구역 · 꼬리말\r\n보통";
        let after = "요약\r\n\r\n1구역 · 머리말\r\n가운데 정렬\r\n\r\n1구역 · 꼬리말\r\n굵게";
        let structure = ReviewStructure::anchored([
            StructureUnit::replace(StructureKind::HeaderFooter, "1구역 · 머리말", "왼쪽 정렬", "가운데 정렬"),
            StructureUnit::replace(StructureKind::HeaderFooter, "1구역 · 꼬리말", "보통", "굵게"),
            // No location: found by its value. Not found at all: keeps the previous position.
            StructureUnit::replace(StructureKind::HeaderFooter, "", "보통", "굵게"),
            StructureUnit::insert(StructureKind::Note, "각주 9", "새 각주"),
        ], before, after);
        let at = |text: &str, needle: &str| utf16(text, needle);
        assert_eq!(structure.row_target(0), Some((at(before, "1구역 · 머리말"), at(after, "1구역 · 머리말"))));
        assert_eq!(structure.row_target(1), Some((at(before, "1구역 · 꼬리말"), at(after, "1구역 · 꼬리말"))));
        assert_eq!(structure.row_target(2), Some((at(before, "보통"), at(after, "굵게"))));
        assert_eq!(structure.row_target(3), structure.row_target(2));
        assert_eq!(structure.summary(), "4개 · 머리말·꼬리말 3 · 각주·미주 1");
        let unit = &structure.units()[0];
        assert_eq!(unit.before_at.len(), "1구역 · 머리말".encode_utf16().count());
    }

    #[test]
    fn a_source_without_typed_units_reads_the_text() {
        let (before, after) = ("1쪽 · 2행 3열\r\n합계", "1쪽 · 2행 3열\r\n총계");
        assert_eq!(StructureSource::Typed(Vec::new()).resolve(before, after), ReviewStructure::derive(None, before, after));
        assert_eq!(StructureSource::from(Some(StructureKind::Table)).resolve(before, after).units()[0].kind, StructureKind::Table);
        let typed = StructureSource::from(vec![StructureUnit::replace(StructureKind::TableCell, "1쪽 · 2행 3열", "합계", "총계")])
            .resolve(before, after);
        assert_eq!(typed.rows(), ["1. [표 셀] 1쪽 · 2행 3열 — 변경: 합계 → 총계"]);
        assert_eq!(typed.row_target(0), Some((0, 0)));
    }

    #[test]
    fn typed_units_share_the_same_rows_and_counts() {
        let structure = ReviewStructure::from_units([
            StructureUnit::new(StructureKind::Note, StructureOperation::Delete, "1구역 2문단 · 미주 1", "옛 미주", ""),
            StructureUnit::new(StructureKind::Object, StructureOperation::Replace, "1구역 4문단 · 그림 1", "너비 30 mm", "너비 45 mm"),
        ]);
        assert_eq!(structure.summary(), "2개 · 각주·미주 1 · 개체 1");
        assert_eq!(structure.rows(), [
            "1. [각주·미주] 1구역 2문단 · 미주 1 — 삭제: 옛 미주",
            "2. [개체] 1구역 4문단 · 그림 1 — 변경: 너비 30 mm → 너비 45 mm",
        ]);
        assert_eq!(structure.row_target(1), Some((0, 0)));
    }

    #[test]
    fn written_units_start_where_their_own_text_is_written() {
        let mut text = ReviewTextBuilder::default();
        text.both("요약 🙂\r\n\r\n")
            .unit(StructureUnit::replace(StructureKind::HeaderFooter, "1구역 · 머리말", "왼쪽 정렬", "가운데 정렬"))
            .both("1구역 · 머리말\r\n").sides("왼쪽 정렬", "가운데 정렬").both("\r\n\r\n")
            .unit(StructureUnit::insert(StructureKind::Note, "각주 2", "새 각주"))
            .both("각주 2\r\n").sides("", "새 각주");
        let text = text.finish();
        assert_eq!(text.before, "요약 🙂\r\n\r\n1구역 · 머리말\r\n왼쪽 정렬\r\n\r\n각주 2\r\n");
        assert_eq!(text.after, "요약 🙂\r\n\r\n1구역 · 머리말\r\n가운데 정렬\r\n\r\n각주 2\r\n새 각주");
        let [first, second] = text.units.as_slice() else { panic!("{:?}", text.units) };
        assert!(first.placed && second.placed);
        // Positions are UTF-16 units, so the emoji in the summary counts twice.
        assert_eq!(first.before_at, utf16(&text.before, "1구역")..utf16(&text.before, "1구역"));
        assert_eq!(first.after_at.start, utf16(&text.after, "1구역"));
        assert_eq!((second.before_at.start, second.after_at.start), (utf16(&text.before, "각주 2"), utf16(&text.after, "각주 2")));
        let structure = StructureSource::from(text.units.clone()).resolve(&text.before, &text.after);
        assert_eq!(structure.row_target(0), Some((first.before_at.start, first.after_at.start)));
        assert_eq!(structure.row_target(1), Some((second.before_at.start, second.after_at.start)));
        assert_eq!(structure.summary(), "2개 · 머리말·꼬리말 1 · 각주·미주 1");
    }

    #[test]
    fn a_written_unit_keeps_its_position_when_the_text_format_differs_from_its_location() {
        // The second line is written in a form that holds neither the unit's location nor its
        // values, as after a change of the text format alone. A searched unit falls back to the
        // previous unit's position; a written unit stays at its own text.
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::replace(StructureKind::TableCell, "1쪽 · 1행 1열", "합계", "총계"))
            .both("1쪽 · 1행 1열 · ").sides("합계", "총계").both("\r\n")
            .unit(StructureUnit::replace(StructureKind::TableCell, "1쪽 · 2행 1열", "열 넓이 10", "열 넓이 20"))
            .both("1쪽 | 2행 1열 | 너비 ").sides("10", "20");
        let text = text.finish();
        let written = StructureSource::from(text.units.clone()).resolve(&text.before, &text.after);
        assert_eq!(written.row_target(0), Some((0, 0)));
        assert_eq!(written.row_target(1), Some((utf16(&text.before, "1쪽 | 2행"), utf16(&text.after, "1쪽 | 2행"))));

        let searched: Vec<_> = text.units.iter().cloned()
            .map(|unit| StructureUnit { placed: false, before_at: 0..0, after_at: 0..0, ..unit }).collect();
        let searched = ReviewStructure::anchored(searched, &text.before, &text.after);
        assert_eq!(searched.row_target(1), searched.row_target(0), "the failure the written position prevents");
    }

    #[test]
    fn one_line_text_places_the_unit_at_the_start_of_both_panes() {
        let unit = StructureUnit::replace(StructureKind::TableCell, "2행 3열", "굵게", "보통");
        let text = BuiltReviewText::one_line(unit.clone(), "2행 3열", " · 셀 문단 전체 · ", "굵게", "보통");
        assert_eq!((text.before.as_str(), text.after.as_str()), ("2행 3열 · 셀 문단 전체 · 굵게", "2행 3열 · 셀 문단 전체 · 보통"));
        let [placed] = text.units.as_slice() else { panic!("{:?}", text.units) };
        assert_eq!(*placed, StructureUnit { placed: true, ..unit });
        assert_eq!((placed.before_at.clone(), placed.after_at.clone()), (0..0, 0..0));
    }
}
