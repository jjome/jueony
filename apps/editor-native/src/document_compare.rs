use std::{collections::HashMap, fmt, ops::Range, sync::Arc};

use crate::{
    BodyObjectAddress, CellParagraph, DocumentError, DocumentSourceLocation, DocumentVersion, Jueony, Paragraph,
    FontWeight, HeaderFooterAddress, HeaderFooterKind, PageLength, PageOrientation, ParagraphAlignment, ParagraphTabs,
    SectionPageBorderPolicy, TableAddress, TablePageBreak, TextPosition, TextRange,
    model::ComparisonSourceTable,
};

const MAX_BODY_PARAGRAPHS: usize = 2_048;
const MAX_SOURCE_LOCATIONS: usize = 16_384;
const MAX_TEXT_BYTES: usize = 512 * 1024;
const MAX_ALIGNMENT_CELLS: usize = 1_048_576;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComparisonSide {
    Before,
    After,
}

impl fmt::Display for ComparisonSide {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::Before => "기준 문서",
            Self::After => "비교 문서",
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentCompareError {
    SameDocument,
    WrongHost(ComparisonSide),
    Unreadable { side: ComparisonSide, error: DocumentError },
    TooManyLocations(ComparisonSide),
    TooManyParagraphs(ComparisonSide),
    TextTooLarge(ComparisonSide),
    AlignmentTooLarge,
}

impl fmt::Display for DocumentCompareError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SameDocument => output.write_str("서로 다른 두 열린 문서를 선택하세요."),
            Self::WrongHost(side) => write!(output, "{side}를 비교한 편집기에서 다시 확인하세요."),
            Self::Unreadable { side, error: DocumentError::StaleVersion } => {
                write!(output, "{side}의 내용이 바뀌었습니다. 다시 비교하세요.")
            }
            Self::Unreadable { side, error: DocumentError::DocumentNotFound } => {
                write!(output, "{side}가 열려 있는지 확인하세요.")
            }
            Self::Unreadable { side, .. } => write!(output, "{side}의 지원 본문을 읽을 수 없습니다."),
            Self::TooManyLocations(side) => write!(output, "{side}에서 조회할 문서 위치가 너무 많습니다."),
            Self::TooManyParagraphs(side) => write!(output, "{side}의 비교할 본문 문단이 너무 많습니다."),
            Self::TextTooLarge(side) => write!(output, "{side}의 비교할 원문이 너무 큽니다."),
            Self::AlignmentTooLarge => output.write_str("두 문서의 변경 구간이 비교 한도를 넘었습니다."),
        }
    }
}

impl std::error::Error for DocumentCompareError {}

#[derive(Clone, Eq, PartialEq)]
pub struct ComparedParagraph {
    pub address: Paragraph,
    pub text: String,
}

impl fmt::Debug for ComparedParagraph {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("ComparedParagraph")
            .field("address", &self.address)
            .field("utf8_bytes", &self.text.len())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParagraphChangeKind {
    Equal,
    Insert,
    Delete,
    Replace,
}

/// Half-open Unicode scalar offsets into one original and one replacement paragraph.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParagraphScalarChange {
    pub before: Range<usize>,
    pub after: Range<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParagraphChange {
    pub kind: ParagraphChangeKind,
    /// Half-open ordinal into DocumentComparison::before_paragraphs.
    pub before: Range<usize>,
    /// Half-open ordinal into DocumentComparison::after_paragraphs.
    pub after: Range<usize>,
    pub scalar_change: Option<ParagraphScalarChange>,
}

pub struct DocumentComparison {
    before: Snapshot,
    after: Snapshot,
    hunks: Vec<ParagraphChange>,
    paragraph_alignment_changes: Vec<ParagraphAlignmentChange>,
    paragraph_weight_changes: Vec<ParagraphWeightChange>,
    paragraph_background_changes: Vec<ParagraphColorChange>,
    paragraph_border_changes: Vec<ParagraphColorChange>,
    paragraph_tab_changes: Vec<ParagraphTabsChange>,
    paragraph_spacing_after_changes: Vec<ParagraphSpacingAfterChange>,
    paragraph_margin_changes: Vec<ParagraphMarginChange>,
    first_page_setup_change: Option<FirstPageSetupChange>,
    section_column_changes: Vec<SectionColumnsChange>,
    section_border_policy_changes: Vec<SectionBorderPolicyChange>,
    direct_story_text_changes: Vec<DirectStoryTextChange>,
    inline_png_size_change: Option<InlinePngSizeChange>,
    stored_sum_changes: Vec<StoredSumChange>,
    table: Option<FlatTableComparison>,
}

enum FirstPageSetupChange {
    Margins(Vec<PageMarginChange>),
    Orientation(PageOrientation, PageOrientation),
    PaperSize(PaperSizeChange, Option<PageMarginChange>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PaperSizeChange {
    pub before: (PageLength, PageLength),
    pub after: (PageLength, PageLength),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SectionColumnsChange {
    pub section: usize,
    pub before: (u8, PageLength),
    pub after: (u8, PageLength),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SectionBorderPolicyChange {
    pub section: usize,
    pub before: SectionPageBorderPolicy,
    pub after: SectionPageBorderPolicy,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectStoryTextChange {
    pub owner: HeaderFooterAddress,
    pub before: String,
    pub after: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InlinePngSizeChange {
    pub owner: BodyObjectAddress,
    /// Stored width and height in HWPUNIT.
    pub before: (PageLength, PageLength),
    pub after: (PageLength, PageLength),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredSumChange {
    pub address: CellParagraph,
    pub expression: Option<(String, String)>,
    pub cached_value: Option<(String, String)>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PageMarginSide {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageMarginChange {
    pub side: PageMarginSide,
    pub before: PageLength,
    pub after: PageLength,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParagraphAlignmentChange {
    pub before_address: Paragraph,
    pub after_address: Paragraph,
    pub before_alignment: ParagraphAlignment,
    pub after_alignment: ParagraphAlignment,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParagraphWeightChange {
    pub before_address: Paragraph,
    pub after_address: Paragraph,
    pub before_weight: FontWeight,
    pub after_weight: FontWeight,
}

/// A verified decoration color difference at an unchanged body paragraph.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParagraphColorChange {
    pub address: Paragraph,
    pub before: Option<[u8; 3]>,
    pub after: Option<[u8; 3]>,
}

/// Tab settings read at the same verified body paragraph in both documents.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParagraphTabsChange {
    pub address: Paragraph,
    pub before: ParagraphTabs,
    pub after: ParagraphTabs,
}

/// Body paragraph spacing after, in 200 units per point, for a matched text pair.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParagraphSpacingAfterChange {
    pub before_address: Paragraph,
    pub after_address: Paragraph,
    pub before: i32,
    pub after: i32,
}

/// Horizontal paragraph distances in 200 units per point.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParagraphMargins {
    pub left: i32,
    pub right: i32,
    pub first_line_indent: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParagraphMarginChange {
    pub before_address: Paragraph,
    pub after_address: Paragraph,
    pub before: ParagraphMargins,
    pub after: ParagraphMargins,
}

/// Zero-based indices into the report. A paragraph offset is relative to the
/// selected side of its hunk.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComparisonSelection {
    Body { hunk: usize, paragraph_offset: usize },
    ParagraphAlignment { change: usize },
    ParagraphWeight { change: usize },
    ParagraphSpacingAfter { change: usize },
    ParagraphMargins { change: usize },
    FlatTableCell { change: usize },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComparisonDestination {
    pub side: ComparisonSide,
    pub version: DocumentVersion,
    pub location: DocumentSourceLocation,
}

pub struct ComparedCell {
    pub address: CellParagraph,
    pub span: (u16, u16),
    pub before: String,
    pub after: String,
}

pub enum FlatTableComparison {
    Unavailable,
    TextBudgetExceeded(ComparisonSide),
    SpanChanged(ComparedTableSpan),
    Matched {
        table: TableAddress,
        changes: Vec<ComparedCell>,
        row_heights: Vec<ComparedRowHeight>,
        column_widths: Vec<ComparedColumnWidth>,
        cell_alignments: Vec<ComparedCellAlignment>,
        cell_vertical_alignments: Vec<ComparedCellVerticalAlignment>,
        page_break: Option<(TablePageBreak, TablePageBreak)>,
        header_rows: Option<(u16, u16)>,
        repeat_header: Option<(bool, bool)>,
        default_padding: Option<TableDefaultPaddingChange>,
        outer_margin: Option<TableOuterMarginChange>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComparedTableSpan {
    pub table: TableAddress,
    /// Zero-based start of the changed rectangle.
    pub start: (u16, u16),
    /// Row and column count of the changed rectangle.
    pub span: (u16, u16),
    pub merged_side: ComparisonSide,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComparedRowHeight {
    pub row: u16,
    pub before: crate::PageLength,
    pub after: crate::PageLength,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComparedColumnWidth {
    pub column: u16,
    pub before: crate::PageLength,
    pub after: crate::PageLength,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComparedCellAlignment {
    pub address: CellParagraph,
    pub before: ParagraphAlignment,
    pub after: ParagraphAlignment,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComparedCellVerticalAlignment {
    pub address: CellParagraph,
    pub before: crate::CellVerticalAlignment,
    pub after: crate::CellVerticalAlignment,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TableDefaultPaddingChange {
    /// Left, right, top, and bottom in HWPUNIT.
    pub before: [i16; 4],
    pub after: [i16; 4],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TableOuterMarginChange {
    /// Left, right, top, and bottom in HWPUNIT.
    pub before: [i16; 4],
    pub after: [i16; 4],
}

impl DocumentComparison {
    pub fn before_version(&self) -> DocumentVersion {
        self.before.version
    }

    pub fn after_version(&self) -> DocumentVersion {
        self.after.version
    }

    pub fn before_paragraphs(&self) -> &[ComparedParagraph] {
        &self.before.paragraphs
    }

    pub fn after_paragraphs(&self) -> &[ComparedParagraph] {
        &self.after.paragraphs
    }

    pub fn hunks(&self) -> &[ParagraphChange] {
        &self.hunks
    }

    /// Alignment differences in body paragraphs matched by identical text.
    /// A paragraph whose alignment cannot be read is outside this comparison.
    pub fn paragraph_alignment_changes(&self) -> &[ParagraphAlignmentChange] {
        &self.paragraph_alignment_changes
    }

    /// Weight changes for uniquely matched nonempty paragraphs with one stored shape on each side.
    pub fn paragraph_weight_changes(&self) -> &[ParagraphWeightChange] {
        &self.paragraph_weight_changes
    }

    /// Solid paragraph background changes proven by both opened revisions.
    pub fn paragraph_background_changes(&self) -> &[ParagraphColorChange] {
        &self.paragraph_background_changes
    }

    /// Uniform solid border color changes proven by both opened revisions.
    pub fn paragraph_border_changes(&self) -> &[ParagraphColorChange] {
        &self.paragraph_border_changes
    }

    /// Spacing after matched body paragraphs. When the body text sequence changes,
    /// the matched text must be unique on both sides.
    pub fn paragraph_spacing_after_changes(&self) -> &[ParagraphSpacingAfterChange] {
        &self.paragraph_spacing_after_changes
    }

    /// Left and right margins and first-line indent at matched body paragraphs.
    pub fn paragraph_margin_changes(&self) -> &[ParagraphMarginChange] {
        &self.paragraph_margin_changes
    }

    pub fn paragraph_tab_changes(&self) -> &[ParagraphTabsChange] {
        &self.paragraph_tab_changes
    }

    /// Changed edge margins on the verified first page of a single-section document.
    pub fn first_page_margin_changes(&self) -> &[PageMarginChange] {
        match &self.first_page_setup_change {
            Some(FirstPageSetupChange::Margins(changes)) => changes,
            Some(FirstPageSetupChange::PaperSize(_, Some(top))) => std::slice::from_ref(top),
            _ => &[],
        }
    }

    /// An orientation-only difference supported by both rendered page sizes.
    pub fn first_page_orientation_change(&self) -> Option<(PageOrientation, PageOrientation)> {
        match &self.first_page_setup_change {
            Some(FirstPageSetupChange::Orientation(before, after)) => Some((*before, *after)),
            _ => None,
        }
    }

    /// A paper stock size change corroborated by the rendered first page.
    pub fn first_page_paper_size_change(&self) -> Option<PaperSizeChange> {
        match &self.first_page_setup_change {
            Some(FirstPageSetupChange::PaperSize(change, _)) => Some(*change),
            _ => None,
        }
    }

    /// Equal-width column changes at corresponding section starts with unchanged body text and addresses.
    pub fn section_column_changes(&self) -> &[SectionColumnsChange] {
        &self.section_column_changes
    }

    /// Saved page border settings at unambiguously matching section starts.
    pub fn section_border_policy_changes(&self) -> &[SectionBorderPolicyChange] {
        &self.section_border_policy_changes
    }

    /// Text at matching direct one-page header and footer declarations. These rows have no body destination.
    pub fn direct_story_text_changes(&self) -> &[DirectStoryTextChange] {
        &self.direct_story_text_changes
    }

    pub fn inline_png_size_change(&self) -> Option<InlinePngSizeChange> {
        self.inline_png_size_change
    }

    pub fn stored_sum_changes(&self) -> &[StoredSumChange] {
        &self.stored_sum_changes
    }

    pub fn flat_table(&self) -> Option<&FlatTableComparison> {
        self.table.as_ref()
    }

    /// Validate both source revisions immediately before resolving a position.
    /// A missing row or an empty side of a hunk has no destination.
    pub fn resolve_destination(
        &self, before_editor: &Jueony, after_editor: &Jueony, side: ComparisonSide,
        selection: ComparisonSelection,
    ) -> Result<Option<ComparisonDestination>, DocumentCompareError> {
        self.validate_current(before_editor, after_editor)?;
        let (editor, snapshot) = match side {
            ComparisonSide::Before => (before_editor, &self.before),
            ComparisonSide::After => (after_editor, &self.after),
        };
        let Some(location) = self.selected_location(snapshot, side, selection) else { return Ok(None) };
        // A compared cell was validated as a logical start at these exact revisions.
        // The generic source reader deliberately excludes merged cells.
        if let DocumentSourceLocation::Body(_) = location {
            editor.source_text(snapshot.version, location)
                .map_err(|error| DocumentCompareError::Unreadable { side, error })?;
        }
        Ok(Some(ComparisonDestination { side, version: snapshot.version, location }))
    }

    fn selected_location(
        &self, snapshot: &Snapshot, side: ComparisonSide, selection: ComparisonSelection,
    ) -> Option<DocumentSourceLocation> {
        match selection {
            ComparisonSelection::Body { hunk, paragraph_offset } => {
                let hunk = self.hunks.get(hunk)?;
                let range = match side {
                    ComparisonSide::Before => hunk.before.clone(),
                    ComparisonSide::After => hunk.after.clone(),
                };
                let paragraph = snapshot.paragraphs.get(range)?.get(paragraph_offset)?;
                Some(DocumentSourceLocation::Body(paragraph.address))
            }
            ComparisonSelection::ParagraphAlignment { change } => {
                let change = self.paragraph_alignment_changes.get(change)?;
                Some(DocumentSourceLocation::Body(match side {
                    ComparisonSide::Before => change.before_address,
                    ComparisonSide::After => change.after_address,
                }))
            }
            ComparisonSelection::ParagraphWeight { change } => {
                let change = self.paragraph_weight_changes.get(change)?;
                Some(DocumentSourceLocation::Body(match side {
                    ComparisonSide::Before => change.before_address,
                    ComparisonSide::After => change.after_address,
                }))
            }
            ComparisonSelection::ParagraphSpacingAfter { change } => {
                let change = self.paragraph_spacing_after_changes.get(change)?;
                Some(DocumentSourceLocation::Body(match side {
                    ComparisonSide::Before => change.before_address,
                    ComparisonSide::After => change.after_address,
                }))
            }
            ComparisonSelection::ParagraphMargins { change } => {
                let change = self.paragraph_margin_changes.get(change)?;
                Some(DocumentSourceLocation::Body(match side {
                    ComparisonSide::Before => change.before_address,
                    ComparisonSide::After => change.after_address,
                }))
            }
            ComparisonSelection::FlatTableCell { change } => {
                let FlatTableComparison::Matched { changes, .. } = self.table.as_ref()? else { return None };
                Some(DocumentSourceLocation::Cell(changes.get(change)?.address))
            }
        }
    }

    /// Reject a previously displayed comparison after either source closes or changes.
    pub fn validate_current(&self, before_editor: &Jueony, after_editor: &Jueony) -> Result<(), DocumentCompareError> {
        self.before.validate(before_editor, ComparisonSide::Before)?;
        self.after.validate(after_editor, ComparisonSide::After)
    }
}

impl fmt::Debug for DocumentComparison {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("DocumentComparison")
            .field("before", &self.before.version)
            .field("after", &self.after.version)
            .field("hunks", &self.hunks)
            .finish_non_exhaustive()
    }
}

/// Compare two distinct documents at the exact requested opened revisions.
pub fn compare_documents(
    before_editor: &Jueony,
    before: DocumentVersion,
    after_editor: &Jueony,
    after: DocumentVersion,
) -> Result<DocumentComparison, DocumentCompareError> {
    compare(before_editor, before, after_editor, after, false)
}

/// Also compares a sole non-nested table with a matching grid, including a verified single changed span.
pub fn compare_documents_with_flat_table(
    before_editor: &Jueony, before: DocumentVersion,
    after_editor: &Jueony, after: DocumentVersion,
) -> Result<DocumentComparison, DocumentCompareError> {
    compare(before_editor, before, after_editor, after, true)
}

#[cfg(test)]
#[path = "document_compare_merged_tests.rs"]
mod merged_tests;

fn compare(
    before_editor: &Jueony, before: DocumentVersion,
    after_editor: &Jueony, after: DocumentVersion, include_table: bool,
) -> Result<DocumentComparison, DocumentCompareError> {
    compare_with_text_budget(before_editor, before, after_editor, after, include_table, MAX_TEXT_BYTES)
}

fn compare_with_text_budget(
    before_editor: &Jueony, before: DocumentVersion,
    after_editor: &Jueony, after: DocumentVersion, include_table: bool, text_budget: usize,
) -> Result<DocumentComparison, DocumentCompareError> {
    let before_owner = before_editor.host_identity();
    let after_owner = after_editor.host_identity();
    if Arc::ptr_eq(&before_owner, &after_owner) && before.document == after.document {
        return Err(DocumentCompareError::SameDocument);
    }

    let before = Snapshot::capture(before_editor, before_owner, before, ComparisonSide::Before, text_budget)?;
    let after = Snapshot::capture(after_editor, after_owner, after, ComparisonSide::After, text_budget)?;
    let hunks = compare_paragraphs(&before.paragraphs, &after.paragraphs)?;
    let (paragraph_spacing_after_changes, paragraph_margin_changes) =
        compare_paragraph_geometry(before_editor, &before, after_editor, &after, &hunks);
    let paragraph_alignment_changes = compare_paragraph_alignment(before_editor, &before, after_editor, &after, &hunks);
    let paragraph_weight_changes = compare_paragraph_weight(before_editor, &before, after_editor, &after, &hunks);
    let (paragraph_background_changes, paragraph_border_changes, paragraph_tab_changes) =
        compare_paragraph_decoration(before_editor, &before, after_editor, &after, &hunks);
    let first_page_setup_change = compare_first_page_setup(before_editor, &before, after_editor, &after);
    let section_column_changes = compare_section_columns(before_editor, &before, after_editor, &after);
    let section_border_policy_changes = compare_section_border_policies(before_editor, &before, after_editor, &after);
    let direct_story_text_changes = compare_direct_story_text(before_editor, &before, after_editor, &after).unwrap_or_default();
    let inline_png_size_change = compare_inline_png_size(before_editor, &before, after_editor, &after);
    let table = if include_table {
        Some(compare_flat_table(before_editor, &before, after_editor, &after)?)
    } else {
        None
    };
    let stored_sum_changes = if matches!(&table, Some(FlatTableComparison::Unavailable)) {
        compare_stored_sums(before_editor, &before, after_editor, &after).unwrap_or_default()
    } else {
        Vec::new()
    };
    Ok(DocumentComparison {
        before, after, hunks, paragraph_alignment_changes, paragraph_weight_changes, paragraph_background_changes,
        paragraph_border_changes, paragraph_tab_changes, paragraph_spacing_after_changes, paragraph_margin_changes, first_page_setup_change,
        section_column_changes, section_border_policy_changes, direct_story_text_changes, inline_png_size_change, stored_sum_changes, table,
    })
}

fn compare_stored_sums(
    before_editor: &Jueony, before: &Snapshot, after_editor: &Jueony, after: &Snapshot,
) -> Option<Vec<StoredSumChange>> {
    if before.paragraphs != after.paragraphs {
        return None;
    }
    let left = before_editor.comparison_source_sum_table(before.version, 200)?;
    let right = after_editor.comparison_source_sum_table(after.version, 200)?;
    if left.address != right.address || left.dimensions != right.dimensions || left.cells.len() != right.cells.len() {
        return None;
    }
    let anchor = Paragraph { section: left.address.anchor.section, index: left.address.anchor.paragraph };
    let table = TableAddress { anchor, control: left.address.control };
    let old_anchor = before_editor.paragraph(before.version, anchor).ok()?;
    if old_anchor != after_editor.paragraph(after.version, anchor).ok()? {
        return None;
    }
    let mut old_budget = before.remaining_text_bytes.checked_sub(old_anchor.len())?;
    let mut new_budget = after.remaining_text_bytes.checked_sub(old_anchor.len())?;
    let mut changes = Vec::new();
    for (old, new) in left.cells.into_iter().zip(right.cells) {
        if old.start != new.start { return None; }
        old_budget = remaining_cell_text_budget(&old.paragraphs, old_budget)?;
        new_budget = remaining_cell_text_budget(&new.paragraphs, new_budget)?;
        match (old.stored_sum, new.stored_sum) {
            (None, None) if old.paragraphs == new.paragraphs => {}
            (Some(before), Some(after)) if before.field_id == after.field_id && before.precision == after.precision => {
                old_budget = old_budget.checked_sub(before.expression.len())?;
                new_budget = new_budget.checked_sub(after.expression.len())?;
                if before.expression != after.expression || before.value != after.value {
                    let (row, column) = old.start;
                    let changed = |left: &str, right: &str| (left != right).then(|| (left.to_owned(), right.to_owned()));
                    changes.push(StoredSumChange {
                        address: CellParagraph { table, row, column, paragraph: 0 },
                        expression: changed(before.expression, after.expression),
                        cached_value: changed(before.value, after.value),
                    });
                }
            }
            _ => return None,
        }
    }
    Some(changes)
}

fn compare_inline_png_size(
    before_editor: &Jueony, before: &Snapshot, after_editor: &Jueony, after: &Snapshot,
) -> Option<InlinePngSizeChange> {
    if before.paragraphs != after.paragraphs || before.paragraphs.iter().any(|paragraph| paragraph.address.section != 0) {
        return None;
    }
    // A direct picture host is absent from the plain-body snapshot. Look for exactly
    // one gap before asking for a page projection, including when the picture is last.
    let anchor_index = before.paragraphs.iter().enumerate().position(|(index, paragraph)| paragraph.address.index != index)
        .unwrap_or(before.paragraphs.len());
    if !before.paragraphs[anchor_index..].iter().enumerate().all(|(offset, paragraph)| {
        paragraph.address.index == anchor_index + offset + 1
    }) {
        return None;
    }
    let anchor = Paragraph { section: 0, index: anchor_index };
    let old_anchor = before_editor.paragraph(before.version, anchor).ok()?;
    let new_anchor = after_editor.paragraph(after.version, anchor).ok()?;
    if old_anchor.len() > before.remaining_text_bytes.min(after.remaining_text_bytes) || old_anchor != new_anchor {
        return None;
    }
    let end = Paragraph { section: 0, index: before.paragraphs.len() + 1 };
    let sole_picture = |editor: &Jueony, version| {
        if editor.paragraph(version, end) != Err(DocumentError::InvalidRange)
            || editor.section_page_setup(version, 1) != Err(DocumentError::InvalidRange)
        {
            return None;
        }
        let mut layout = editor.page_layout(version, 0..1).ok()?;
        let [page] = layout.pages.as_mut_slice() else { return None };
        if layout.total_pages != 1 || page.index != 0 || page.pictures.len() != 1 {
            return None;
        }
        let picture = page.pictures.pop()?;
        let owner = picture.owner.filter(|owner| owner.anchor == anchor)?;
        picture.inline.then_some((owner, picture.png))
    };
    if before_editor.section_page_setup(before.version, 0).ok()? != after_editor.section_page_setup(after.version, 0).ok()? {
        return None;
    }
    let (owner, png) = sole_picture(before_editor, before.version)?;
    let (new_owner, new_png) = sole_picture(after_editor, after.version)?;
    let old_size = before_editor.inline_png_size(before.version, owner).ok()?;
    let new_size = after_editor.inline_png_size(after.version, new_owner).ok()?;
    if owner != new_owner || png != new_png || old_size == new_size
        || before_editor.inline_png_for_cut(before.version, owner).ok()? != png
        || after_editor.inline_png_for_cut(after.version, owner).ok()? != png
    {
        return None;
    }
    Some(InlinePngSizeChange { owner, before: old_size, after: new_size })
}

fn compare_direct_story_text(
    before_editor: &Jueony, before: &Snapshot, after_editor: &Jueony, after: &Snapshot,
) -> Option<Vec<DirectStoryTextChange>> {
    if before.paragraphs.is_empty() || before.paragraphs != after.paragraphs
        || before.paragraphs.iter().any(|paragraph| paragraph.address.section != 0)
    {
        return None;
    }
    let left = before_editor.header_footers(before.version, 0).ok()?;
    let right = after_editor.header_footers(after.version, 0).ok()?;
    if left.is_empty() || left != right
        || before_editor.section_page_setup(before.version, 0).ok()? != after_editor.section_page_setup(after.version, 0).ok()?
        || before_editor.section_columns(before.version, 0).ok()? != after_editor.section_columns(after.version, 0).ok()?
        || !before_editor.source_locations(before.version).ok()?.eq(after_editor.source_locations(after.version).ok()?)
    {
        return None;
    }
    let sole_page = |editor: &Jueony, version| {
        if editor.section_page_setup(version, 1) != Err(DocumentError::InvalidRange) { return None; }
        let layout = editor.page_layout(version, 0..1).ok()?;
        let [page] = layout.pages.as_slice() else { return None; };
        (layout.total_pages == 1 && page.index == 0).then_some(page.size)
    };
    if sole_page(before_editor, before.version)? != sole_page(after_editor, after.version)? {
        return None;
    }
    let short_plain = |text: &str| !text.trim().is_empty() && text.chars().take(65).count() <= 64
        && !text.chars().any(|ch| ch.is_control() || matches!(ch,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{fffc}'));
    Some([HeaderFooterKind::Header, HeaderFooterKind::Footer].into_iter().filter_map(|kind| {
        let mut declared = left.iter().filter(|owner| owner.kind == kind);
        let &owner = declared.next()?;
        if declared.next().is_some()
            || before_editor.direct_page_header_footer(before.version, 0, kind).ok().flatten()? != owner
            || after_editor.direct_page_header_footer(after.version, 0, kind).ok().flatten()? != owner
        {
            return None;
        }
        let old = before_editor.header_footer_text(before.version, owner).ok()?;
        let new = after_editor.header_footer_text(after.version, owner).ok()?;
        (old != new && short_plain(old) && short_plain(new)
            && before_editor.header_footer_alignment(before.version, owner).ok()? == after_editor.header_footer_alignment(after.version, owner).ok()?
            && before_editor.header_footer_bold(before.version, owner).ok()? == after_editor.header_footer_bold(after.version, owner).ok()?)
            .then(|| DirectStoryTextChange { owner, before: old.to_owned(), after: new.to_owned() })
    }).collect())
}

fn compare_section_columns(
    before_editor: &Jueony, before: &Snapshot, after_editor: &Jueony, after: &Snapshot,
) -> Vec<SectionColumnsChange> {
    // A section number alone cannot identify a moved section across revisions.
    if before.paragraphs != after.paragraphs {
        return Vec::new();
    }
    before.paragraphs.iter().filter(|paragraph| paragraph.address.index == 0).filter_map(|paragraph| {
        let section = paragraph.address.section;
        let old = before_editor.section_columns(before.version, section).ok()?;
        let new = after_editor.section_columns(after.version, section).ok()?;
        // Single-column settings must have a zero gap.
        (old != new && (old.0 > 1 || old.1 == PageLength(0)) && (new.0 > 1 || new.1 == PageLength(0)))
            .then_some(SectionColumnsChange { section, before: old, after: new })
    }).collect()
}

fn compare_section_border_policies(
    before_editor: &Jueony, before: &Snapshot, after_editor: &Jueony, after: &Snapshot,
) -> Vec<SectionBorderPolicyChange> {
    if before.paragraphs != after.paragraphs {
        return Vec::new();
    }
    let counts = body_text_counts(&before.paragraphs);
    before.paragraphs.iter().filter(|paragraph| {
        paragraph.address.index == 0 && !paragraph.text.is_empty() && counts.get(paragraph.text.as_str()) == Some(&1)
    }).filter_map(|paragraph| {
        let section = paragraph.address.section;
        let old = before_editor.section_page_border_policy(before.version, section).ok()?;
        let new = after_editor.section_page_border_policy(after.version, section).ok()?;
        (old != new).then_some(SectionBorderPolicyChange { section, before: old, after: new })
    }).collect()
}

fn compare_first_page_setup(
    before_editor: &Jueony, before: &Snapshot, after_editor: &Jueony, after: &Snapshot,
) -> Option<FirstPageSetupChange> {
    if before.paragraphs.is_empty() || before.paragraphs != after.paragraphs
        || before.paragraphs.iter().any(|paragraph| paragraph.address.section != 0)
    {
        return None;
    }
    let left = before_editor.section_page_setup(before.version, 0).ok()?;
    let right = after_editor.section_page_setup(after.version, 0).ok()?;
    let margins = crate::PageMargins {
        top: right.margins.top, bottom: right.margins.bottom,
        left: right.margins.left, right: right.margins.right, ..left.margins
    };
    let orientation_only = left.orientation != right.orientation
        && (crate::SectionPageSetup { orientation: right.orientation, ..left }) == right;
    let size_with_optional_top_margin =
        (left.paper_width, left.paper_height) != (right.paper_width, right.paper_height)
        && (crate::SectionPageSetup {
            paper_width: right.paper_width,
            paper_height: right.paper_height,
            margins: crate::PageMargins { top: right.margins.top, ..left.margins },
            ..left
        }) == right;
    if left == right || (!orientation_only && !size_with_optional_top_margin
        && (crate::SectionPageSetup { margins, ..left }) != right)
    {
        return None;
    }
    let rendered_size = |editor: &Jueony, snapshot: &Snapshot, setup: crate::SectionPageSetup| {
        if editor.section_page_setup(snapshot.version, 1) != Err(DocumentError::InvalidRange) {
            return None;
        }
        let layout = editor.page_layout(snapshot.version, 0..1).ok()?;
        let [page] = layout.pages.as_slice() else { return None };
        let margins_dip = |first: PageLength, second: PageLength| {
            (f64::from(first.0) + f64::from(second.0)) * 96.0 / 7200.0
        };
        let margins = setup.margins;
        if layout.total_pages != 1 || page.index != 0
            || !page.size.height.is_finite() || !page.size.width.is_finite()
            || margins_dip(margins.top, margins.bottom) >= page.size.height
            || margins_dip(margins.left, margins.right) >= page.size.width
        {
            return None;
        }
        Some((page.size.width, page.size.height))
    };
    let (left_width, left_height) = rendered_size(before_editor, before, left)?;
    let (right_width, right_height) = rendered_size(after_editor, after, right)?;
    if size_with_optional_top_margin {
        let matches_size = |setup: crate::SectionPageSetup, width: f64, height: f64| {
            let (expected_width, expected_height) = match setup.orientation {
                PageOrientation::Portrait => (setup.paper_width, setup.paper_height),
                PageOrientation::Landscape => (setup.paper_height, setup.paper_width),
            };
            // The renderer uses DIP. Compare at the precision of one persisted HWPUNIT.
            (width * 75.0).round() == f64::from(expected_width.0)
                && (height * 75.0).round() == f64::from(expected_height.0)
        };
        let top = (left.margins.top != right.margins.top).then_some(PageMarginChange {
            side: PageMarginSide::Top, before: left.margins.top, after: right.margins.top,
        });
        return (matches_size(left, left_width, left_height) && matches_size(right, right_width, right_height))
            .then_some(FirstPageSetupChange::PaperSize(PaperSizeChange {
                before: (left.paper_width, left.paper_height),
                after: (right.paper_width, right.paper_height),
            }, top));
    }
    if orientation_only {
        let matches_orientation = |orientation, width, height| match orientation {
            PageOrientation::Portrait => width < height,
            PageOrientation::Landscape => width > height,
        };
        return (left_width == right_height && left_height == right_width
            && matches_orientation(left.orientation, left_width, left_height)
            && matches_orientation(right.orientation, right_width, right_height))
            .then_some(FirstPageSetupChange::Orientation(left.orientation, right.orientation));
    }
    Some(FirstPageSetupChange::Margins([
        (PageMarginSide::Top, left.margins.top, right.margins.top),
        (PageMarginSide::Bottom, left.margins.bottom, right.margins.bottom),
        (PageMarginSide::Left, left.margins.left, right.margins.left),
        (PageMarginSide::Right, left.margins.right, right.margins.right),
    ].into_iter().filter(|&(_, before, after)| before != after)
        .map(|(side, before, after)| PageMarginChange { side, before, after }).collect()))
}

fn body_text_counts(paragraphs: &[ComparedParagraph]) -> HashMap<&str, usize> {
    let mut counts = HashMap::new();
    for paragraph in paragraphs {
        *counts.entry(paragraph.text.as_str()).or_default() += 1;
    }
    counts
}

fn whole_paragraph_weight(editor: &Jueony, version: DocumentVersion, paragraph: &ComparedParagraph) -> Option<FontWeight> {
    let range = TextRange { paragraph: paragraph.address, bytes: 0..paragraph.text.len() };
    if !editor.body_range_has_single_character_shape(version, range).ok()? {
        return None;
    }
    editor.body_character_format_at(version, TextPosition { paragraph: paragraph.address, byte: 0 })
        .ok().map(|format| format.weight)
}

fn compare_paragraph_weight(
    before_editor: &Jueony, before: &Snapshot, after_editor: &Jueony, after: &Snapshot,
    hunks: &[ParagraphChange],
) -> Vec<ParagraphWeightChange> {
    let before_counts = body_text_counts(&before.paragraphs);
    let after_counts = body_text_counts(&after.paragraphs);
    let mut changes = Vec::new();
    for hunk in hunks.iter().filter(|hunk| hunk.kind == ParagraphChangeKind::Equal) {
        for (left, right) in before.paragraphs[hunk.before.clone()].iter().zip(&after.paragraphs[hunk.after.clone()]) {
            let text = left.text.as_str();
            if text.is_empty() || before_counts.get(text) != Some(&1) || after_counts.get(text) != Some(&1) {
                continue;
            }
            let (Some(before_weight), Some(after_weight)) = (
                whole_paragraph_weight(before_editor, before.version, left),
                whole_paragraph_weight(after_editor, after.version, right),
            ) else { continue };
            if before_weight != after_weight {
                changes.push(ParagraphWeightChange {
                    before_address: left.address, after_address: right.address, before_weight, after_weight,
                });
            }
        }
    }
    changes
}

fn compare_paragraph_decoration(
    before_editor: &Jueony, before: &Snapshot, after_editor: &Jueony, after: &Snapshot,
    hunks: &[ParagraphChange],
) -> (Vec<ParagraphColorChange>, Vec<ParagraphColorChange>, Vec<ParagraphTabsChange>) {
    let before_counts = body_text_counts(&before.paragraphs);
    let after_counts = body_text_counts(&after.paragraphs);
    let mut backgrounds = Vec::new();
    let mut borders = Vec::new();
    let mut tabs = Vec::new();
    for hunk in hunks.iter().filter(|hunk| hunk.kind == ParagraphChangeKind::Equal) {
        for (left, right) in before.paragraphs[hunk.before.clone()].iter().zip(&after.paragraphs[hunk.after.clone()]) {
            let text = left.text.as_str();
            let address = left.address;
            if address != right.address || text.is_empty()
                || before_counts.get(text) != Some(&1) || after_counts.get(text) != Some(&1)
            {
                continue;
            }
            for (changes, read) in [
                (&mut backgrounds, Jueony::paragraph_solid_background as fn(&Jueony, DocumentVersion, Paragraph) -> _),
                (&mut borders, Jueony::paragraph_solid_border),
            ] {
                let (Ok(before), Ok(after)) = (
                    read(before_editor, before.version, address),
                    read(after_editor, after.version, address),
                ) else { continue };
                if before != after {
                    changes.push(ParagraphColorChange { address, before, after });
                }
            }
            if let (Ok(before_tabs), Ok(after_tabs)) = (
                before_editor.paragraph_tabs(before.version, address),
                after_editor.paragraph_tabs(after.version, address),
            ) {
                // Use the tab editor's maximum to bound each comparison row.
                if before_tabs.stops.len() <= 32 && after_tabs.stops.len() <= 32 && before_tabs != after_tabs {
                    tabs.push(ParagraphTabsChange { address, before: before_tabs, after: after_tabs });
                }
            }
        }
    }
    (backgrounds, borders, tabs)
}

fn compare_paragraph_geometry(
    before_editor: &Jueony, before: &Snapshot, after_editor: &Jueony, after: &Snapshot,
    hunks: &[ParagraphChange],
) -> (Vec<ParagraphSpacingAfterChange>, Vec<ParagraphMarginChange>) {
    let same_body_sequence = hunks.iter().all(|hunk| hunk.kind == ParagraphChangeKind::Equal);
    let counts = (!same_body_sequence).then(|| (body_text_counts(&before.paragraphs), body_text_counts(&after.paragraphs)));
    let mut spacing_after_changes = Vec::new();
    let mut margin_changes = Vec::new();
    let margins = |geometry: crate::ParagraphGeometry| ParagraphMargins {
        left: geometry.margin_left, right: geometry.margin_right, first_line_indent: geometry.indent,
    };
    for hunk in hunks.iter().filter(|hunk| hunk.kind == ParagraphChangeKind::Equal) {
        for (left, right) in before.paragraphs[hunk.before.clone()].iter().zip(&after.paragraphs[hunk.after.clone()]) {
            if let Some((before_counts, after_counts)) = &counts {
                let text = left.text.as_str();
                if text.is_empty() || before_counts.get(text) != Some(&1) || after_counts.get(text) != Some(&1) {
                    continue;
                }
            } else if left.address != right.address {
                continue;
            }
            let (Ok(old), Ok(new)) = (
                before_editor.paragraph_geometry(before.version, left.address),
                after_editor.paragraph_geometry(after.version, right.address),
            ) else { continue };
            if old.spacing_after != new.spacing_after {
                spacing_after_changes.push(ParagraphSpacingAfterChange {
                    before_address: left.address,
                    after_address: right.address,
                    before: old.spacing_after,
                    after: new.spacing_after,
                });
            }
            let (old, new) = (margins(old), margins(new));
            if old != new {
                margin_changes.push(ParagraphMarginChange {
                    before_address: left.address, after_address: right.address, before: old, after: new,
                });
            }
        }
    }
    (spacing_after_changes, margin_changes)
}

fn compare_paragraph_alignment(
    before_editor: &Jueony, before: &Snapshot, after_editor: &Jueony, after: &Snapshot,
    hunks: &[ParagraphChange],
) -> Vec<ParagraphAlignmentChange> {
    let mut changes = Vec::new();
    for hunk in hunks.iter().filter(|hunk| hunk.kind == ParagraphChangeKind::Equal) {
        for (left, right) in before.paragraphs[hunk.before.clone()].iter().zip(&after.paragraphs[hunk.after.clone()]) {
            let (Ok(before_alignment), Ok(after_alignment)) = (
                before_editor.paragraph_alignment(before.version, left.address),
                after_editor.paragraph_alignment(after.version, right.address),
            ) else { continue };
            if before_alignment != after_alignment {
                changes.push(ParagraphAlignmentChange {
                    before_address: left.address, after_address: right.address,
                    before_alignment, after_alignment,
                });
            }
        }
    }
    changes
}

struct Snapshot {
    owner: Arc<()>,
    version: DocumentVersion,
    paragraphs: Vec<ComparedParagraph>,
    remaining_text_bytes: usize,
}

impl Snapshot {
    fn capture(
        editor: &Jueony, owner: Arc<()>, version: DocumentVersion, side: ComparisonSide, text_budget: usize,
    ) -> Result<Self, DocumentCompareError> {
        let lookup = |error| DocumentCompareError::Unreadable { side, error };
        let locations = editor.source_locations(version).map_err(lookup)?;
        let mut paragraphs = Vec::new();
        let mut remaining = text_budget;
        for (index, location) in locations.enumerate() {
            if index == MAX_SOURCE_LOCATIONS {
                return Err(DocumentCompareError::TooManyLocations(side));
            }
            let DocumentSourceLocation::Body(address) = location else { continue };
            if paragraphs.len() == MAX_BODY_PARAGRAPHS {
                return Err(DocumentCompareError::TooManyParagraphs(side));
            }
            let text = editor.source_text(version, location).map_err(lookup)?;
            if text.len() > remaining {
                return Err(DocumentCompareError::TextTooLarge(side));
            }
            remaining -= text.len();
            paragraphs.push(ComparedParagraph { address, text: text.to_owned() });
        }
        Ok(Self { owner, version, paragraphs, remaining_text_bytes: remaining })
    }

    fn validate(&self, editor: &Jueony, side: ComparisonSide) -> Result<(), DocumentCompareError> {
        if !Arc::ptr_eq(&self.owner, &editor.host_identity()) {
            return Err(DocumentCompareError::WrongHost(side));
        }
        // Creating the iterator checks the open document and its revision before iteration.
        editor.source_locations(self.version).map(|_| ())
            .map_err(|error| DocumentCompareError::Unreadable { side, error })
    }
}

fn compare_flat_table(
    before_editor: &Jueony, before: &Snapshot, after_editor: &Jueony, after: &Snapshot,
) -> Result<FlatTableComparison, DocumentCompareError> {
    use FlatTableComparison::{Matched, Unavailable};
    let left = before_editor.comparison_source_table(before.version, MAX_BODY_PARAGRAPHS)
        .map_err(|error| DocumentCompareError::Unreadable { side: ComparisonSide::Before, error })?;
    let right = after_editor.comparison_source_table(after.version, MAX_BODY_PARAGRAPHS)
        .map_err(|error| DocumentCompareError::Unreadable { side: ComparisonSide::After, error })?;
    let (Some(left), Some(right)) = (left, right) else { return Ok(Unavailable) };
    let shape = |cell: &crate::model::ComparisonSourceCell<'_>| (cell.start, cell.span, cell.paragraphs.len());
    if left.address != right.address || left.dimensions != right.dimensions {
        return Ok(Unavailable);
    }
    if !left.cells.iter().map(shape).eq(right.cells.iter().map(shape)) {
        if before.paragraphs != after.paragraphs {
            return Ok(Unavailable);
        }
        for (table, budget, side) in [
            (&left, before.remaining_text_bytes, ComparisonSide::Before),
            (&right, after.remaining_text_bytes, ComparisonSide::After),
        ] {
            if table.cells.iter().try_fold(budget, |remaining, cell| remaining_cell_text_budget(&cell.paragraphs, remaining)).is_none() {
                return Ok(FlatTableComparison::TextBudgetExceeded(side));
            }
        }
        return Ok(compare_table_span(&left, &right).map_or(Unavailable, FlatTableComparison::SpanChanged));
    }
    let table = left.address;
    let flat = left.cells.iter().all(|cell| cell.span == (1, 1));
    let compare_sizes = left.dimensions == (2, 2) && left.cells.len() == 4 && flat;
    let mut remaining = [before.remaining_text_bytes, after.remaining_text_bytes];
    let mut changes = Vec::new();
    for (left, right) in left.cells.into_iter().zip(right.cells) {
        for (index, (parts, side)) in [(&left.paragraphs, ComparisonSide::Before), (&right.paragraphs, ComparisonSide::After)].into_iter().enumerate() {
            let Some(bytes_left) = remaining_cell_text_budget(parts, remaining[index]) else {
                return Ok(FlatTableComparison::TextBudgetExceeded(side));
            };
            remaining[index] = bytes_left;
        }
        if left.paragraphs != right.paragraphs {
            let (row, column) = left.start;
            let address = CellParagraph { table, row, column, paragraph: 0 };
            changes.push(ComparedCell {
                address, span: left.span, before: left.paragraphs.join("\n"), after: right.paragraphs.join("\n"),
            });
        }
    }
    let mut row_heights = Vec::new();
    let mut column_widths = Vec::new();
    let mut cell_alignments = Vec::new();
    let mut cell_vertical_alignments = Vec::new();
    if compare_sizes {
        let read_sizes = |editor: &Jueony, version| {
            [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(row, column)| {
                editor.table_cell_size(version, CellParagraph { table, row, column, paragraph: 0 }).ok()
            })
        };
        let before_sizes = read_sizes(before_editor, before.version);
        let after_sizes = read_sizes(after_editor, after.version);
        let common = |first: crate::PageLength, second| (first == second && first.0 != 0).then_some(first);
        type GridSizes = [Option<(crate::PageLength, crate::PageLength)>; 4];
        let height = |sizes: &GridSizes, row: usize| {
            let (_, first) = sizes[row * 2]?;
            let (_, second) = sizes[row * 2 + 1]?;
            common(first, second)
        };
        let width = |sizes: &GridSizes, column: usize| {
            let (first, _) = sizes[column]?;
            let (second, _) = sizes[column + 2]?;
            common(first, second)
        };
        for index in 0..2 {
            if let (Some(before), Some(after)) = (height(&before_sizes, index), height(&after_sizes, index))
                && before != after
            {
                row_heights.push(ComparedRowHeight { row: index as u16, before, after });
            }
            if let (Some(before), Some(after)) = (width(&before_sizes, index), width(&after_sizes, index))
                && before != after
            {
                column_widths.push(ComparedColumnWidth { column: index as u16, before, after });
            }
        }
        // Require identical cell content across the matched grid before comparing formatting.
        if changes.is_empty() {
            for (row, column) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let address = CellParagraph { table, row, column, paragraph: 0 };
                if let (Ok(before), Ok(after)) = (
                    before_editor.cell_alignment(before.version, address),
                    after_editor.cell_alignment(after.version, address),
                ) && before != after
                {
                    cell_alignments.push(ComparedCellAlignment { address, before, after });
                }
                if let (Ok(before), Ok(after)) = (
                    before_editor.cell_vertical_alignment(before.version, address),
                    after_editor.cell_vertical_alignment(after.version, address),
                ) && before != after
                {
                    cell_vertical_alignments.push(ComparedCellVerticalAlignment { address, before, after });
                }
            }
        }
    }
    let same_contents = changes.is_empty() && before.paragraphs == after.paragraphs;
    let pagination = if same_contents {
        before_editor.table_pagination(before.version, table).ok()
            .zip(after_editor.table_pagination(after.version, table).ok())
    } else {
        None
    };
    let page_break = pagination.and_then(|(old, new)| {
        (old.page_break != new.page_break).then_some((old.page_break, new.page_break))
    });
    let headings = pagination.filter(|_| flat);
    let header_rows = headings.and_then(|(old, new)| {
        (old.header_rows != new.header_rows).then_some((old.header_rows, new.header_rows))
    });
    let repeat_header = headings.and_then(|(old, new)| {
        (old.repeat_header != new.repeat_header).then_some((old.repeat_header, new.repeat_header))
    });
    let default_padding = if same_contents && flat
        && let (Ok(old), Ok(new)) = (
            before_editor.table_default_padding(before.version, table),
            after_editor.table_default_padding(after.version, table),
        ) && old != new
    {
        Some(TableDefaultPaddingChange { before: old, after: new })
    } else {
        None
    };
    let outer_margin = if same_contents && compare_sizes
        && let (Ok(old), Ok(new)) = (
            before_editor.table_outer_margin(before.version, table),
            after_editor.table_outer_margin(after.version, table),
        ) && old != new
    {
        Some(TableOuterMarginChange { before: old, after: new })
    } else {
        None
    };
    Ok(Matched {
        table, changes, row_heights, column_widths, cell_alignments, cell_vertical_alignments,
        page_break, header_rows, repeat_header, default_padding, outer_margin,
    })
}

fn remaining_cell_text_budget(paragraphs: &[&str], remaining: usize) -> Option<usize> {
    paragraphs.iter().try_fold(remaining.checked_sub(paragraphs.len() - 1)?,
        |remaining, paragraph| remaining.checked_sub(paragraph.len()))
}

fn compare_table_span(before: &ComparisonSourceTable<'_>, after: &ComparisonSourceTable<'_>) -> Option<ComparedTableSpan> {
    let (flat, merged, merged_side) = match before.cells.len().cmp(&after.cells.len()) {
        std::cmp::Ordering::Greater => (before, after, ComparisonSide::After),
        std::cmp::Ordering::Less => (after, before, ComparisonSide::Before),
        std::cmp::Ordering::Equal => return None,
    };
    if flat.cells.iter().any(|cell| cell.span != (1, 1)) {
        return None;
    }
    let mut spans = merged.cells.iter().filter(|cell| cell.span != (1, 1));
    let changed = spans.next()?;
    if spans.next().is_some() {
        return None;
    }
    let (row, column) = changed.start;
    let (rows, columns) = changed.span;
    let in_span = |(r, c)| (row..row + rows).contains(&r) && (column..column + columns).contains(&c);
    if !flat.cells.iter().filter(|cell| !in_span(cell.start)).map(|cell| (cell.start, &cell.paragraphs))
        .eq(merged.cells.iter().filter(|cell| !in_span(cell.start)).map(|cell| (cell.start, &cell.paragraphs)))
    {
        return None;
    }
    // The merged owner retains its paragraphs. An empty member cell contributes none.
    let member_paragraphs = flat.cells.iter().filter(|cell| {
        in_span(cell.start) && (cell.start == changed.start || cell.paragraphs.as_slice() != &[""])
    }).flat_map(|cell| cell.paragraphs.iter().copied());
    member_paragraphs.eq(changed.paragraphs.iter().copied()).then_some(ComparedTableSpan {
        table: merged.address, start: changed.start, span: changed.span, merged_side,
    })
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Step {
    Equal,
    Insert,
    Delete,
}

fn compare_paragraphs(
    before: &[ComparedParagraph], after: &[ComparedParagraph],
) -> Result<Vec<ParagraphChange>, DocumentCompareError> {
    // Exact strings are interned once so the bounded LCS only compares integer IDs.
    let mut ids = HashMap::new();
    let mut tokens = before.iter().chain(after).map(|paragraph| {
        let next = ids.len();
        *ids.entry(paragraph.text.as_str()).or_insert(next)
    });
    let original: Vec<_> = tokens.by_ref().take(before.len()).collect();
    let revised: Vec<_> = tokens.collect();
    let steps = alignment_steps(&original, &revised)?;
    let mut steps = steps.into_iter().peekable();
    let (mut left, mut right) = (0, 0);
    let mut changes = Vec::new();
    while let Some(first) = steps.peek() {
        let equal = *first == Step::Equal;
        let (start_left, start_right) = (left, right);
        while let Some(step) = steps.next_if(|step| (*step == Step::Equal) == equal) {
            left += usize::from(step != Step::Insert);
            right += usize::from(step != Step::Delete);
        }
        let kind = match (equal, start_left == left, start_right == right) {
            (true, _, _) => ParagraphChangeKind::Equal,
            (false, true, _) => ParagraphChangeKind::Insert,
            (false, _, true) => ParagraphChangeKind::Delete,
            _ => ParagraphChangeKind::Replace,
        };
        let scalar_change = (kind == ParagraphChangeKind::Replace && left - start_left == 1 && right - start_right == 1)
            .then(|| scalar_change(&before[start_left].text, &after[start_right].text));
        changes.push(ParagraphChange { kind, before: start_left..left, after: start_right..right, scalar_change });
    }
    Ok(changes)
}

fn alignment_steps(before: &[usize], after: &[usize]) -> Result<Vec<Step>, DocumentCompareError> {
    let prefix = before.iter().zip(after).take_while(|(left, right)| left == right).count();
    let suffix = before[prefix..].iter().rev().zip(after[prefix..].iter().rev())
        .take_while(|(left, right)| left == right).count();
    let mut steps = Vec::with_capacity(before.len() + after.len());
    steps.resize(prefix, Step::Equal);
    let original = &before[prefix..before.len() - suffix];
    let revised = &after[prefix..after.len() - suffix];
    let width = revised.len() + 1;
    let cells = (original.len() + 1).checked_mul(width).ok_or(DocumentCompareError::AlignmentTooLarge)?;
    if cells > MAX_ALIGNMENT_CELLS {
        return Err(DocumentCompareError::AlignmentTooLarge);
    }
    let mut lcs = vec![0u16; cells];
    let offset = |row, column| row * width + column;
    for (row, left) in original.iter().enumerate().rev() {
        for (column, right) in revised.iter().enumerate().rev() {
            lcs[offset(row, column)] = if left == right {
                lcs[offset(row + 1, column + 1)] + 1
            } else {
                lcs[offset(row + 1, column)].max(lcs[offset(row, column + 1)])
            };
        }
    }
    let (mut row, mut column) = (0, 0);
    while row < original.len() || column < revised.len() {
        if row < original.len() && column < revised.len() && original[row] == revised[column] {
            steps.push(Step::Equal);
            row += 1;
            column += 1;
        } else if column < revised.len() && (row == original.len()
            || lcs[offset(row, column + 1)] > lcs[offset(row + 1, column)])
        {
            steps.push(Step::Insert);
            column += 1;
        } else {
            // When alternatives preserve the same number of matches, consume the old paragraph first.
            steps.push(Step::Delete);
            row += 1;
        }
    }
    steps.resize(steps.len() + suffix, Step::Equal);
    Ok(steps)
}

fn scalar_change(before: &str, after: &str) -> ParagraphScalarChange {
    let prefix = before.chars().zip(after.chars()).take_while(|(left, right)| left == right).count();
    let left_count = before.chars().count();
    let right_count = after.chars().count();
    let suffix = before.chars().rev().zip(after.chars().rev()).take(left_count.min(right_count) - prefix)
        .take_while(|(left, right)| left == right).count();
    ParagraphScalarChange { before: prefix..left_count - suffix, after: prefix..right_count - suffix }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CellParagraph, CellTextRange, DocumentFormat, ReplaceCellText, ReplaceText, TextPosition,
        TextRange, open,
    };

    const FIRST: Paragraph = Paragraph { section: 0, index: 0 };

    fn author(editor: &mut Jueony, lines: &[&str]) -> DocumentVersion {
        let mut version = editor.create_document().unwrap();
        for (index, &text) in lines.iter().enumerate() {
            let paragraph = Paragraph { section: 0, index };
            if index > 0 {
                version = editor.split_paragraph(version, TextPosition {
                    paragraph: Paragraph { section: 0, index: index - 1 },
                    byte: lines[index - 1].len(),
                }).unwrap().version;
            }
            version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
            }).unwrap();
        }
        version
    }

    #[test]
    fn compares_whole_paragraph_weight_after_reopening_both_formats() {
        use crate::{CharacterFormat, FormatBodyText};

        let mut editor = open();
        let before = author(&mut editor, &["본문🙂", "같은 굵기", "혼합", "반복", "반복"]);
        let after = author(&mut editor, &["추가", "본문🙂", "같은 굵기", "혼합", "반복", "반복"]);
        let at = |index| Paragraph { section: 0, index };
        let bold = |editor: &mut Jueony, version, index, end| editor.set_body_character_format(FormatBodyText {
            version, range: TextRange { paragraph: at(index), bytes: 0..end },
            format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
        }).unwrap();
        let after = bold(&mut editor, after, 1, "본문🙂".len());
        let after = bold(&mut editor, after, 3, "혼".len());
        let after = bold(&mut editor, after, 4, "반복".len());
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let left = editor.encode_document(before, format).unwrap();
            let right = editor.encode_document(after, format).unwrap();
            let before = editor.open_document(&left).unwrap();
            let after = editor.open_document(&right).unwrap();
            let left_snapshot = editor.encode_document(before, format).unwrap();
            let right_snapshot = editor.encode_document(after, format).unwrap();
            let report = compare_documents_with_flat_table(&editor, before, &editor, after).unwrap();
            assert_eq!(report.paragraph_weight_changes(), &[ParagraphWeightChange {
                before_address: at(0), after_address: at(1),
                before_weight: FontWeight::Regular, after_weight: FontWeight::Bold,
            }]);
            for (side, version, index) in [(ComparisonSide::Before, before, 0), (ComparisonSide::After, after, 1)] {
                assert_eq!(report.resolve_destination(&editor, &editor, side, ComparisonSelection::ParagraphWeight { change: 0 }),
                    Ok(Some(ComparisonDestination { side, version, location: DocumentSourceLocation::Body(at(index)) })));
            }
            assert!(report.paragraph_alignment_changes().is_empty());
            assert_eq!(editor.encode_document(before, format).unwrap(), left_snapshot);
            assert_eq!(editor.encode_document(after, format).unwrap(), right_snapshot);
            assert_eq!(editor.undo(before), Err(DocumentError::HistoryUnavailable));
            assert_eq!(editor.undo(after), Err(DocumentError::HistoryUnavailable));
        }
    }

    #[test]
    fn reports_same_text_body_alignment_changes_in_both_formats() {
        let mut editor = open();
        let seed = author(&mut editor, &["표지", "같은 문장🙂", "끝"]);
        let target = Paragraph { section: 0, index: 1 };
        let original = editor.set_paragraph_alignment(seed, target, ParagraphAlignment::Left).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let before_bytes = editor.encode_document(original, format).unwrap();
            let before = editor.open_document(&before_bytes).unwrap();
            let draft = editor.open_document(&before_bytes).unwrap();
            let edited = editor.set_paragraph_alignment(draft, target, ParagraphAlignment::Right).unwrap();
            let after_bytes = editor.encode_document(edited, format).unwrap();
            let after = editor.open_document(&after_bytes).unwrap();
            let before_snapshot = editor.encode_document(before, format).unwrap();
            let after_snapshot = editor.encode_document(after, format).unwrap();
            let report = compare_documents_with_flat_table(&editor, before, &editor, after).unwrap();
            assert_eq!(report.hunks(), &[ParagraphChange {
                kind: ParagraphChangeKind::Equal, before: 0..3, after: 0..3, scalar_change: None,
            }]);
            assert_eq!(report.paragraph_alignment_changes(), &[ParagraphAlignmentChange {
                before_address: target, after_address: target,
                before_alignment: ParagraphAlignment::Left, after_alignment: ParagraphAlignment::Right,
            }]);
            assert_eq!(report.resolve_destination(&editor, &editor, ComparisonSide::After,
                ComparisonSelection::ParagraphAlignment { change: 0 }), Ok(Some(ComparisonDestination {
                    side: ComparisonSide::After, version: after, location: DocumentSourceLocation::Body(target),
                })));
            assert!(matches!(report.flat_table(), Some(FlatTableComparison::Unavailable)));
            assert_eq!(report.validate_current(&editor, &editor), Ok(()));
            assert!(editor.encode_document(before, format).unwrap() == before_snapshot);
            assert!(editor.encode_document(after, format).unwrap() == after_snapshot);
            assert_eq!(editor.undo(before), Err(DocumentError::HistoryUnavailable));
            assert_eq!(editor.undo(after), Err(DocumentError::HistoryUnavailable));
        }
    }

    #[test]
    fn compares_reopened_hwp_and_hwpx_and_preserves_bytes_and_edit_history() {
        let mut editor = open();
        let a = author(&mut editor, &["표지", "삭제할 문단", "공통 가", "앞😀e\u{301}끝", "공통 나", "마무리"]);
        let b = author(&mut editor, &["표지", "공통 가", "앞😀é끝", "공통 나", "추가 문단", "임시"]);
        let a_file = editor.encode_document(a, DocumentFormat::Hwp).unwrap();
        let b_file = editor.encode_document(b, DocumentFormat::Hwpx).unwrap();
        let before = editor.open_document(&a_file).unwrap();
        let after = editor.open_document(&b_file).unwrap();
        let final_position = Paragraph { section: 0, index: 5 };
        let edited = editor.replace_text(ReplaceText {
            version: after,
            range: TextRange { paragraph: final_position, bytes: 0.."임시".len() },
            replacement: "마무리",
        }).unwrap();
        assert_eq!(before.revision, 0);
        assert_eq!(edited.revision, 1);
        let before_export = editor.encode_document(before, DocumentFormat::Hwp).unwrap();
        let after_export = editor.encode_document(edited, DocumentFormat::Hwpx).unwrap();

        let report = compare_documents(&editor, before, &editor, edited).unwrap();
        assert_eq!(report.before_version(), before);
        assert_eq!(report.after_version(), edited);
        assert_eq!(report.validate_current(&editor, &editor), Ok(()));
        use ParagraphChangeKind::*;
        let positions: Vec<_> = report.hunks().iter().map(|hunk| {
            (hunk.kind, hunk.before.clone(), hunk.after.clone())
        }).collect();
        assert_eq!(positions, [
            (Equal, 0..1, 0..1),
            (Delete, 1..2, 1..1),
            (Equal, 2..3, 1..2),
            (Replace, 3..4, 2..3),
            (Equal, 4..5, 3..4),
            (Insert, 5..5, 4..5),
            (Equal, 5..6, 5..6),
        ]);
        assert_eq!(report.hunks()[3].scalar_change,
            Some(ParagraphScalarChange { before: 2..4, after: 2..3 }));
        assert_eq!(report.before_paragraphs()[3], ComparedParagraph {
            address: Paragraph { section: 0, index: 3 }, text: "앞😀e\u{301}끝".to_owned(),
        });
        assert_eq!(report.after_paragraphs()[2], ComparedParagraph {
            address: Paragraph { section: 0, index: 2 }, text: "앞😀é끝".to_owned(),
        });
        let changed = ComparisonSelection::Body { hunk: 3, paragraph_offset: 0 };
        for (side, version, index) in [(ComparisonSide::Before, before, 3), (ComparisonSide::After, edited, 2)] {
            assert_eq!(report.resolve_destination(&editor, &editor, side, changed), Ok(Some(ComparisonDestination {
                side, version, location: DocumentSourceLocation::Body(Paragraph { section: 0, index }),
            })));
        }
        assert_eq!(report.resolve_destination(&editor, &editor, ComparisonSide::After,
            ComparisonSelection::Body { hunk: 1, paragraph_offset: 0 }), Ok(None));
        assert!(!format!("{report:?} {:?}", report.before_paragraphs()).contains("삭제할 문단"));
        let repeated = compare_documents(&editor, before, &editor, edited).unwrap();
        assert_eq!(repeated.hunks(), report.hunks());
        assert_eq!(repeated.before_paragraphs(), report.before_paragraphs());
        assert_eq!(repeated.after_paragraphs(), report.after_paragraphs());
        assert_eq!(editor.encode_document(before, DocumentFormat::Hwp).unwrap(), before_export);
        assert_eq!(editor.encode_document(edited, DocumentFormat::Hwpx).unwrap(), after_export);

        assert_eq!(editor.undo(before), Err(DocumentError::HistoryUnavailable));
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.paragraph(undone, final_position).unwrap(), "임시");
        assert_eq!(report.validate_current(&editor, &editor), Err(DocumentCompareError::Unreadable {
            side: ComparisonSide::After, error: DocumentError::StaleVersion,
        }));
        assert_eq!(report.resolve_destination(&editor, &editor, ComparisonSide::Before, changed),
            Err(DocumentCompareError::Unreadable { side: ComparisonSide::After, error: DocumentError::StaleVersion }));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.paragraph(redone, final_position).unwrap(), "마무리");
    }

    #[test]
    fn excludes_table_content_and_keeps_the_existing_body_addresses() {
        let mut editor = open();
        let authored = author(&mut editor, &["테이블 앞", "", "테이블 뒤"]);
        let version = editor.insert_table(
            authored, TextPosition { paragraph: FIRST, byte: "테이블 앞".len() }, 1, 1,
        ).unwrap();
        let anchor = Paragraph { section: 0, index: 1 };
        let cell = CellParagraph {
            table: editor.tables(version, anchor).unwrap()[0], row: 0, column: 0, paragraph: 0,
        };
        let original = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "1,200만 원",
        }).unwrap().version;
        let file = editor.encode_document(original, DocumentFormat::Hwp).unwrap();
        let revised = editor.replace_cell_text(ReplaceCellText {
            version: original,
            range: CellTextRange { paragraph: cell, bytes: 0.."1,200만 원".len() },
            replacement: "1,450만 원",
        }).unwrap().version;
        let revised_file = editor.encode_document(revised, DocumentFormat::Hwpx).unwrap();
        let before = editor.open_document(&file).unwrap();
        let after = editor.open_document(&revised_file).unwrap();
        assert_eq!(editor.source_text(before, DocumentSourceLocation::Cell(cell)).unwrap(), "1,200만 원");
        assert_eq!(editor.source_text(after, DocumentSourceLocation::Cell(cell)).unwrap(), "1,450만 원");

        let report = compare_documents(&editor, before, &editor, after).unwrap();
        let body = report.before_paragraphs();
        assert_eq!(body, report.after_paragraphs());
        assert!(body.iter().any(|item| item.text.is_empty()));
        assert_eq!(body.first().unwrap().address, FIRST);
        assert!(body.iter().all(|item| item.address != anchor && !item.text.contains("만 원")));
        assert!(body.iter().any(|item| item.address.index > 1 && item.text == "테이블 뒤"));
        assert_eq!(report.hunks().len(), 1);
        assert_eq!(report.hunks()[0].kind, ParagraphChangeKind::Equal);
        let selected = ComparisonSelection::FlatTableCell { change: 0 };
        assert_eq!(report.resolve_destination(&editor, &editor, ComparisonSide::Before, selected), Ok(None));
        let before_bytes = editor.encode_document(before, DocumentFormat::Hwp).unwrap();
        let after_bytes = editor.encode_document(after, DocumentFormat::Hwpx).unwrap();
        let report = compare_documents_with_flat_table(&editor, before, &editor, after).unwrap();
        for (side, version) in [(ComparisonSide::Before, before), (ComparisonSide::After, after)] {
            assert_eq!(report.resolve_destination(&editor, &editor, side, selected), Ok(Some(ComparisonDestination {
                side, version, location: DocumentSourceLocation::Cell(cell),
            })));
        }
        assert_eq!(report.resolve_destination(&editor, &editor, ComparisonSide::After,
            ComparisonSelection::FlatTableCell { change: 1 }), Ok(None));
        assert!(editor.encode_document(before, DocumentFormat::Hwp).unwrap() == before_bytes);
        assert!(editor.encode_document(after, DocumentFormat::Hwpx).unwrap() == after_bytes);
        editor.close_document(before).unwrap();
        assert_eq!(report.resolve_destination(&editor, &editor, ComparisonSide::After, selected),
            Err(DocumentCompareError::Unreadable { side: ComparisonSide::Before, error: DocumentError::DocumentNotFound }));
    }

    #[test]
    fn optional_table_budget_does_not_discard_body_unicode_hunk() {
        let budget = "앞😀é끝".len();
        let mut original = open();
        let mut revised = open();
        let left = author(&mut original, &["앞😀é끝"]);
        let right = author(&mut revised, &["앞😀나끝"]);
        let at = TextPosition { paragraph: FIRST, byte: 0 };
        let left = original.insert_table(left, at, 1, 1).unwrap();
        let right = revised.insert_table(right, at, 1, 1).unwrap();
        let cell = revised.source_locations(right).unwrap().find_map(|location| match location {
            DocumentSourceLocation::Cell(cell) => Some(cell),
            _ => None,
        }).unwrap();
        let right = revised.replace_cell_text(ReplaceCellText {
            version: right, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "셀",
        }).unwrap().version;
        let budget = budget.max("앞😀나끝".len());
        let body = compare_documents(&original, left, &revised, right).unwrap();
        assert!(body.hunks().iter().any(|hunk| hunk.scalar_change ==
            Some(ParagraphScalarChange { before: 2..3, after: 2..3 })));
        let report = compare_with_text_budget(&original, left, &revised, right, true, budget).unwrap();
        assert!(matches!(report.flat_table(), Some(FlatTableComparison::TextBudgetExceeded(ComparisonSide::After))));
        assert_eq!(report.hunks(), body.hunks());
        assert_eq!(report.before_paragraphs(), body.before_paragraphs());
        assert_eq!(report.after_paragraphs(), body.after_paragraphs());
        assert_eq!(compare_with_text_budget(&original, left, &revised, right, true, budget - 1).unwrap_err(),
            DocumentCompareError::TextTooLarge(ComparisonSide::After));
    }

    #[test]
    fn validity_is_bound_to_each_open_host_with_distinct_ids_and_equal_revisions() {
        let mut a = open();
        let mut b = open();
        let mut unrelated = open();
        let left = author(&mut a, &["기준"]);
        let right = author(&mut b, &["비교"]);
        let foreign = author(&mut unrelated, &["다른 편집기"]);
        assert_ne!(left.document, right.document);
        assert_ne!(left.document, foreign.document);
        assert_ne!(right.document, foreign.document);
        assert_eq!(left.revision, right.revision);
        assert_eq!(left.revision, foreign.revision);
        assert_eq!(compare_documents(&a, left, &a, left).unwrap_err(), DocumentCompareError::SameDocument);
        let report = compare_documents(&a, left, &b, right).unwrap();
        assert_eq!(report.validate_current(&a, &b), Ok(()));
        assert_eq!(report.validate_current(&unrelated, &b), Err(DocumentCompareError::WrongHost(ComparisonSide::Before)));
        assert_eq!(report.validate_current(&a, &unrelated), Err(DocumentCompareError::WrongHost(ComparisonSide::After)));
        a.close_document(left).unwrap();
        assert_eq!(report.validate_current(&a, &b), Err(DocumentCompareError::Unreadable {
            side: ComparisonSide::Before, error: DocumentError::DocumentNotFound,
        }));
    }

    fn comparable(entries: impl IntoIterator<Item = String>) -> Vec<ComparedParagraph> {
        entries.into_iter().enumerate().map(|(index, text)| ComparedParagraph {
            address: Paragraph { section: 0, index }, text,
        }).collect()
    }

    #[test]
    fn alignment_is_deterministic_with_duplicates_and_bounds_large_changed_inputs() {
        let before = comparable(["기준", "같은 문단", "중간", "같은 문단", "끝"].map(str::to_owned));
        let after = comparable(["기준", "같은 문단", "같은 문단", "중간", "끝"].map(str::to_owned));
        let changes = compare_paragraphs(&before, &after).unwrap();
        use ParagraphChangeKind::*;
        let kinds: Vec<_> = changes.iter().map(|change| change.kind).collect();
        assert_eq!(kinds, [Equal, Delete, Equal, Insert, Equal]);
        for _ in 0..8 {
            assert_eq!(compare_paragraphs(&before, &after).unwrap(), changes);
        }

        let before = comparable((0..MAX_BODY_PARAGRAPHS).map(|index| format!("문단 {index}")));
        let mut after = before.clone();
        after[1_023].text = "바뀐 문단".into();
        let changes = compare_paragraphs(&before, &after).unwrap();
        assert_eq!(changes.len(), 3);
        assert_eq!(changes[1].kind, Replace);
        assert_eq!(changes[1].before, 1_023..1_024);
        let changed_completely = comparable((0..MAX_BODY_PARAGRAPHS).map(|index| format!("다른 문단 {index}")));
        assert_eq!(compare_paragraphs(&before, &changed_completely),
            Err(DocumentCompareError::AlignmentTooLarge));
    }
}
