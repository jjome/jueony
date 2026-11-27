use std::{fmt, ops::Range};

use crate::{DocumentError, DocumentPage, DocumentVersion, Jueony, PageRect, TableAddress};

const MAX_PAGES: u32 = 32;
const MAX_ISSUES: usize = 128;
const MAX_OVERLAP_CELLS_PER_PAGE: usize = 1024;
const MAX_CELL_PAIR_CHECKS: usize = 16_384;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LayoutAuditError {
    InvalidPageRange,
    TooManyPages,
    Document(DocumentError),
}

impl fmt::Display for LayoutAuditError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPageRange => output.write_str("검사할 실제 문서 쪽 범위를 지정하세요."),
            Self::TooManyPages => write!(output, "한 번에 최대 {MAX_PAGES}쪽을 검사할 수 있습니다."),
            Self::Document(error) => write!(output, "현재 문서의 쪽 배치를 읽을 수 없습니다. ({error:?})"),
        }
    }
}

impl std::error::Error for LayoutAuditError {}

/// Identity within the requested version and page projection. Indices start at zero.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LayoutSubject {
    Page,
    TextRun { index: usize },
    Table { index: usize },
    TableCell { index: usize, table: TableAddress, row: u16, column: u16 },
    Picture { index: usize },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LayoutIssueKind {
    InvalidBounds,
    OutsidePage,
    InvalidBaseline,
    EmptyFontFamily,
    InvalidFontSize,
    OverlappingCell { index: usize, row: u16, column: u16, bounds: PageRect },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutIssue {
    pub page_index: u32,
    pub subject: LayoutSubject,
    /// Raw page-local DIP coordinates from the selected projection.
    pub bounds: PageRect,
    pub kind: LayoutIssueKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutAuditReport {
    pub version: DocumentVersion,
    pub pages: Range<u32>,
    pub issues: Vec<LayoutIssue>,
    /// At least one additional finding exceeded the output limit.
    pub truncated: bool,
    /// The cell region or pair budget limited overlap checks within the visible,
    /// direct, unmerged body cells supplied by the page projection.
    pub overlap_scan_limited: bool,
}

/// Inspects explicitly selected, zero-based pages of the current document version.
/// Reports observations in the existing page projection without changing the document.
pub fn audit_layout(
    editor: &Jueony,
    version: DocumentVersion,
    pages: Range<u32>,
) -> Result<LayoutAuditReport, LayoutAuditError> {
    if pages.start >= pages.end {
        return Err(LayoutAuditError::InvalidPageRange);
    }
    if pages.end - pages.start > MAX_PAGES {
        return Err(LayoutAuditError::TooManyPages);
    }
    let count = editor.page_layout(version, 0..0).map_err(LayoutAuditError::Document)?.total_pages;
    if pages.end > count {
        return Err(LayoutAuditError::InvalidPageRange);
    }
    let mut report = LayoutAuditReport::new(version, pages.clone());
    let mut remaining_pairs = MAX_CELL_PAIR_CHECKS;
    for index in pages {
        let layout = editor.page_layout(version, index..index + 1).map_err(LayoutAuditError::Document)?;
        match layout.pages.as_slice() {
            [page] if page.index == index && layout.total_pages == count => {
                audit_page(&mut report, page, &mut remaining_pairs);
            }
            _ => return Err(LayoutAuditError::Document(DocumentError::EngineFailure)),
        }
    }
    Ok(report)
}

impl LayoutAuditReport {
    fn new(version: DocumentVersion, pages: Range<u32>) -> Self {
        Self { version, pages, issues: Vec::new(), truncated: false, overlap_scan_limited: false }
    }

    fn add(&mut self, page_index: u32, subject: LayoutSubject, bounds: PageRect, kind: LayoutIssueKind) {
        if self.issues.len() == MAX_ISSUES {
            self.truncated = true;
            return;
        }
        self.issues.push(LayoutIssue { page_index, subject, bounds, kind });
    }

    fn inspect_bounds(
        &mut self, page_index: u32, paper: Option<Edges>, subject: LayoutSubject, bounds: PageRect,
    ) -> Option<Edges> {
        let checked = Edges::from_rect(bounds);
        match checked {
            None => self.add(page_index, subject, bounds, LayoutIssueKind::InvalidBounds),
            Some(edges) if paper.is_some_and(|paper| !paper.contains(edges)) => {
                self.add(page_index, subject, bounds, LayoutIssueKind::OutsidePage);
            }
            _ => {}
        }
        checked
    }
}

fn audit_page(report: &mut LayoutAuditReport, page: &DocumentPage, remaining_pairs: &mut usize) {
    let index = page.index;
    let paper = report.inspect_bounds(index, None, LayoutSubject::Page, page.size);
    for (run_index, run) in page.text.iter().enumerate() {
        let subject = LayoutSubject::TextRun { index: run_index };
        report.inspect_bounds(index, paper, subject, run.bounds);
        if !run.baseline_y.is_finite() {
            report.add(index, subject, run.bounds, LayoutIssueKind::InvalidBaseline);
        }
        if !run.font_size.is_finite() || run.font_size <= 0.0 {
            report.add(index, subject, run.bounds, LayoutIssueKind::InvalidFontSize);
        }
        if run.font_family.trim().is_empty() {
            report.add(index, subject, run.bounds, LayoutIssueKind::EmptyFontFamily);
        }
    }

    for (table_index, bounds) in page.tables.iter().copied().enumerate() {
        report.inspect_bounds(index, paper, LayoutSubject::Table { index: table_index }, bounds);
    }

    let mut cells = Vec::new();
    for (cell_index, cell) in page.table_cells.iter().enumerate() {
        let subject = LayoutSubject::TableCell {
            index: cell_index, table: cell.table, row: cell.row, column: cell.column,
        };
        if let Some(edges) = report.inspect_bounds(index, paper, subject, cell.bounds) {
            if cells.len() < MAX_OVERLAP_CELLS_PER_PAGE {
                cells.push((cell_index, cell, edges));
            } else {
                report.overlap_scan_limited = true;
            }
        }
    }
    for (picture_index, picture) in page.pictures.iter().enumerate() {
        report.inspect_bounds(index, paper, LayoutSubject::Picture { index: picture_index }, picture.bounds);
    }

    cells.sort_unstable_by_key(|(index, cell, _)| {
        let table = cell.table;
        (table.anchor.section, table.anchor.index, table.control, *index)
    });
    for group in cells.chunk_by(|a, b| a.1.table == b.1.table) {
        for (offset, &(cell_index, cell, edges)) in group.iter().enumerate() {
            for &(other_index, other, other_edges) in &group[offset + 1..] {
                if *remaining_pairs == 0 {
                    report.overlap_scan_limited = true;
                    return;
                }
                *remaining_pairs -= 1;
                if edges.overlaps(other_edges) {
                    report.add(index, LayoutSubject::TableCell {
                        index: cell_index, table: cell.table, row: cell.row, column: cell.column,
                    }, cell.bounds, LayoutIssueKind::OverlappingCell {
                        index: other_index, row: other.row, column: other.column, bounds: other.bounds,
                    });
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Edges {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Edges {
    fn from_rect(rect: PageRect) -> Option<Self> {
        let right = rect.x + rect.width;
        let bottom = rect.y + rect.height;
        if ![rect.x, rect.y, right, bottom].into_iter().all(f64::is_finite)
            || right <= rect.x || bottom <= rect.y
        {
            return None;
        }
        Some(Self { left: rect.x, top: rect.y, right, bottom })
    }

    fn contains(self, other: Self) -> bool {
        self.left <= other.left && self.top <= other.top && self.right >= other.right && self.bottom >= other.bottom
    }

    fn overlaps(self, other: Self) -> bool {
        self.left < other.right && other.left < self.right && self.top < other.bottom && other.top < self.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyUnderline, DocumentFormat, FontSlant, FontWeight, PageLength, PagePicture,
        PageTextRun, Paragraph, ReplaceText, TableCellRegion, TextPosition, TextRange, open};
    use std::fs;

    const BODY: Paragraph = Paragraph { section: 0, index: 0 };
    const TABLE: TableAddress = TableAddress { anchor: BODY, control: 3 };
    const TEXT: &str = "쪽 검사 🙂";
    const PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13,
        73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2,
        0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
        120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17,
        101, 144, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    #[test]
    fn reopens_native_text_cells_and_picture_and_preserves_both_file_formats() {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let text = write_body(&mut editor, blank);
        let insertion = TextPosition { paragraph: BODY, byte: TEXT.len() };
        let split = editor.split_paragraph(text, insertion).unwrap();
        let table = editor.insert_table(split.version, split.caret, 2, 2).unwrap();
        let authored = editor.insert_inline_png(table, insertion, PageLength(1800), PageLength(1200), PNG).unwrap();
        let scratch = tempfile::tempdir().unwrap();

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(authored, format).unwrap();
            let path = scratch.path().join(format!("합성 검사.{extension}"));
            fs::write(&path, &bytes).unwrap();
            let mut reader = open();
            let version = reader.open_file(path.clone()).unwrap();
            let before = reader.encode_document(version, format).unwrap();
            let layout = reader.page_layout(version, 0..1).unwrap();
            let page = &layout.pages[0];
            assert!(page.text.iter().any(|run| run.text.contains('쪽')));
            assert_eq!(page.table_cells.len(), 4);
            assert_eq!(page.pictures.len(), 1);

            let observed = audit_layout(&reader, version, 0..1).unwrap();
            assert_eq!(observed, audit_layout(&reader, version, 0..1).unwrap());
            assert_eq!((observed.version, observed.pages), (version, 0..1));
            assert!(!observed.truncated && !observed.overlap_scan_limited);
            assert!(observed.issues.is_empty(), "{format:?}: {:?}", observed.issues);
            assert_eq!(reader.encode_document(version, format).unwrap(), before);
            assert_eq!(fs::read(path).unwrap(), bytes);
        }
    }

    #[test]
    fn range_limit_and_stale_versions_remain_typed() {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        for range in [0..0, Range { start: 2, end: 1 }, 1..2] {
            assert_eq!(audit_layout(&editor, blank, range), Err(LayoutAuditError::InvalidPageRange));
        }
        assert_eq!(audit_layout(&editor, blank, 0..MAX_PAGES + 1), Err(LayoutAuditError::TooManyPages));
        let current = write_body(&mut editor, blank);
        assert_eq!(audit_layout(&editor, blank, 0..1), Err(LayoutAuditError::Document(DocumentError::StaleVersion)));
        assert_eq!(editor.paragraph(current, BODY).unwrap(), TEXT);
    }

    #[test]
    fn reports_invalid_projected_font_size_and_table_outside_the_paper() {
        let mut page = empty_page();
        let bounds = rect(10.0, 10.0, 20.0, 8.0);
        page.text = vec![run(bounds, 16.0, "Known family"); 4];
        page.text[0].font_size = f64::NAN;
        page.text[1].font_size = 0.0;
        page.text[2].font_size = -1.0;
        page.tables = vec![rect(90.0, 20.0, 15.0, 20.0), rect(10.0, 10.0, 20.0, 20.0)];

        let report = inspect(&page);
        assert_eq!(report.issues.len(), 4);
        for (index, issue) in report.issues[..3].iter().enumerate() {
            assert_eq!(issue.subject, LayoutSubject::TextRun { index });
            assert_eq!(issue.kind, LayoutIssueKind::InvalidFontSize);
        }
        assert_eq!(report.issues[3].subject, LayoutSubject::Table { index: 0 });
        assert_eq!(report.issues[3].kind, LayoutIssueKind::OutsidePage);
        assert_eq!(report.issues[3].bounds, page.tables[0]);
    }

    #[test]
    fn findings_preserve_page_addresses_and_do_not_compare_touching_or_unrelated_cells() {
        let mut page = empty_page();
        let first_run = run(rect(-1.0, 2.0, 20.0, 8.0), f64::NAN, " ");
        let invalid_run = run(rect(f64::NAN, 2.0, 20.0, 8.0), 4.0, "Known family");
        page.text = vec![first_run, invalid_run];
        page.table_cells = vec![
            cell(TABLE, 0, rect(90.0, 25.0, 10.0, 10.0)),
            cell(TABLE, 1, rect(95.0, 25.0, 10.0, 10.0)),
            cell(TABLE, 2, rect(80.0, 25.0, 10.0, 10.0)),
            cell(TableAddress { control: 4, ..TABLE }, 0, rect(90.0, 25.0, 10.0, 10.0)),
        ];
        page.pictures = vec![
            picture(rect(12.0, 98.0, 4.0, 4.0)),
            picture(rect(f64::MAX, 12.0, f64::MAX, 4.0)),
            picture(rect(20.0, 20.0, 0.0, 1.0)),
        ];

        let report = inspect(&page);
        assert_eq!(report.issues.iter().map(|issue| issue.kind).collect::<Vec<_>>(), [
            LayoutIssueKind::OutsidePage, LayoutIssueKind::InvalidBaseline, LayoutIssueKind::EmptyFontFamily,
            LayoutIssueKind::InvalidBounds, LayoutIssueKind::OutsidePage, LayoutIssueKind::OutsidePage,
            LayoutIssueKind::InvalidBounds, LayoutIssueKind::InvalidBounds,
            LayoutIssueKind::OverlappingCell { index: 1, row: 0, column: 1, bounds: page.table_cells[1].bounds },
        ]);
        assert!(report.issues.iter().all(|issue| issue.page_index == page.index));
        assert_eq!(report.issues[0].subject, LayoutSubject::TextRun { index: 0 });
        assert_eq!(report.issues[0].bounds, page.text[0].bounds);
        assert!(report.issues[3].bounds.x.is_nan());
        assert_eq!(report.issues[5].subject, LayoutSubject::Picture { index: 0 });
        assert_eq!(report.issues.last().unwrap().subject, LayoutSubject::TableCell { index: 0, table: TABLE, row: 0, column: 0 });
        assert!(!format!("{report:?}").contains("private test payload"));
    }

    #[test]
    fn invalid_paper_geometry_leaves_its_boundary_undefined() {
        let mut page = empty_page();
        page.size.height = -1.0;
        page.text.push(run(rect(100.0, 200.0, 20.0, 10.0), 210.0, "Observed family"));
        let report = inspect(&page);
        assert_eq!(report.issues, [LayoutIssue {
            page_index: page.index, subject: LayoutSubject::Page, bounds: page.size, kind: LayoutIssueKind::InvalidBounds,
        }]);
    }

    #[test]
    fn findings_and_overlap_work_have_independent_limits() {
        let mut page = empty_page();
        page.pictures = (0..MAX_ISSUES + 1).map(|_| picture(rect(120.0, 2.0, 1.0, 1.0))).collect();
        page.table_cells = (0..200).map(|column| cell(TABLE, column, rect(f64::from(column) * 0.4, 20.0, 0.25, 4.0))).collect();
        let report = inspect(&page);
        assert!(report.truncated && report.overlap_scan_limited);
        assert_eq!(report.issues.len(), MAX_ISSUES);
        assert_eq!(report.issues.last().unwrap().subject, LayoutSubject::Picture { index: MAX_ISSUES - 1 });

        page.pictures.clear();
        page.table_cells = (0..MAX_OVERLAP_CELLS_PER_PAGE + 1).map(|control| {
            cell(TableAddress { control, ..TABLE }, 0, rect(3.0, 3.0, 1.0, 1.0))
        }).collect();
        let report = inspect(&page);
        assert!(report.issues.is_empty() && !report.truncated && report.overlap_scan_limited);
    }

    fn write_body(editor: &mut Jueony, version: DocumentVersion) -> DocumentVersion {
        editor.replace_text(ReplaceText {
            version, replacement: TEXT, range: TextRange { paragraph: BODY, bytes: 0..0 },
        }).unwrap()
    }

    fn rect(x: f64, y: f64, width: f64, height: f64) -> PageRect { PageRect { x, y, width, height } }

    fn empty_page() -> DocumentPage {
        DocumentPage { index: 7, solid_background: None, gradient_background: None, png_background: None, basic_rectangle: None, basic_rectangle_pair: None, basic_rectangle_triple: None, cell_backgrounds: Vec::new(), paragraph_backgrounds: Vec::new(), paragraph_borders: Vec::new(), size: rect(0.0, 0.0, 100.0, 100.0), text: Vec::new(), tables: Vec::new(),
            table_cells: Vec::new(), merged_cells: Vec::new(), pictures: Vec::new(), equations: Vec::new(), text_boxes: Vec::new() }
    }

    fn run(bounds: PageRect, baseline_y: f64, font_family: &str) -> PageTextRun {
        PageTextRun { text: "private test payload".into(), bounds, baseline_y, font_family: font_family.into(),
            font_size: 12.0, font_weight: FontWeight::Regular, font_slant: FontSlant::Upright, underline: BodyUnderline::Off }
    }

    fn cell(table: TableAddress, column: u16, bounds: PageRect) -> TableCellRegion {
        TableCellRegion { table, row: 0, column, bounds }
    }

    fn picture(bounds: PageRect) -> PagePicture { PagePicture { owner: None, inline: true, bounds, png: PNG.into() } }

    fn inspect(page: &DocumentPage) -> LayoutAuditReport {
        let mut editor = open();
        let version = editor.create_document().unwrap();
        let mut report = LayoutAuditReport::new(version, page.index..page.index + 1);
        let mut remaining_pairs = MAX_CELL_PAIR_CHECKS;
        audit_page(&mut report, page, &mut remaining_pairs);
        report
    }
}

/// Supplemental findings for runs with a verified table and cell owner.
/// Legacy layout findings retain their existing coordinates and cell indices.
pub mod projected_cells {
    use crate::adapters::page_rect;
    use super::{DocumentError, Edges, Jueony, LayoutAuditReport, MAX_PAGES,
        MAX_CELL_PAIR_CHECKS, MAX_ISSUES, MAX_OVERLAP_CELLS_PER_PAGE, PageRect};
    use rhwp_wrap::{ProjectedTableCell, Rect, TableCellPage};
    use std::{collections::HashSet, ops::Range};

    const EDGE_TOLERANCE: f64 = 0.01;
    const MAX_RUN_CHECKS: usize = 16_384;

    /// An outer-to-inner step in the projected table's model ownership.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct TableOwnerStep {
        pub control: usize,
        pub cell: usize,
        pub paragraph: usize,
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct TableOwner {
        pub anchor: crate::Paragraph,
        pub ancestors: Vec<TableOwnerStep>,
        pub control: usize,
    }

    impl TableOwner {
        fn from_projection(anchor: rhwp_wrap::BodyParagraph, ancestors: &[rhwp_wrap::TableOwnerStep], control: usize) -> Self {
            Self {
                anchor: crate::Paragraph { section: anchor.section, index: anchor.paragraph },
                ancestors: ancestors.iter().map(|step| TableOwnerStep {
                    control: step.control, cell: step.cell, paragraph: step.paragraph,
                }).collect(),
                control,
            }
        }
    }

    #[derive(Debug, PartialEq)]
    pub struct Cell {
        pub owner: TableOwner,
        pub model_cell: usize,
        pub rows: Range<u32>,
        pub columns: Range<u32>,
        pub bounds: PageRect,
    }

    impl Cell {
        fn from_projection(cell: &ProjectedTableCell) -> Self {
            Self {
                owner: TableOwner::from_projection(cell.owner.anchor, &cell.owner.ancestors, cell.owner.control),
                model_cell: cell.model_cell,
                rows: cell.rows.clone(), columns: cell.columns.clone(), bounds: page_rect(cell.bounds),
            }
        }

        #[cfg(windows)]
        fn matches_projection(&self, cell: &ProjectedTableCell) -> bool {
            let owner = &cell.owner;
            self.owner.anchor.section == owner.anchor.section
                && self.owner.anchor.index == owner.anchor.paragraph
                && self.owner.control == owner.control
                && self.owner.ancestors.iter().map(|step| (step.control, step.cell, step.paragraph))
                    .eq(owner.ancestors.iter().map(|step| (step.control, step.cell, step.paragraph)))
                && self.model_cell == cell.model_cell && self.rows == cell.rows
                && self.columns == cell.columns && self.bounds == page_rect(cell.bounds)
        }
    }

    #[derive(Debug, PartialEq)]
    pub enum Kind {
        Overlap { other: Cell },
        RepeatedTitleOutside { bounds: PageRect },
        TextOutside { paragraph: usize, characters: Range<usize>, bounds: PageRect },
    }

    #[derive(Debug, PartialEq)]
    pub struct Issue {
        pub page_index: u32,
        pub cell: Cell,
        pub kind: Kind,
    }

    #[derive(Debug, PartialEq)]
    pub struct RightCaption {
        pub owner: TableOwner,
        pub bounds: PageRect,
    }

    #[derive(Debug, PartialEq)]
    pub struct RightTextBox {
        pub owner: crate::BodyObjectAddress,
        pub bounds: PageRect,
    }

    #[derive(Default, Debug, PartialEq)]
    pub struct Report {
        pub right_text_boxes: Vec<(u32, RightTextBox)>,
        pub right_captions: Vec<(u32, RightCaption)>,
        pub issues: Vec<Issue>,
        pub limited: bool,
    }

    impl Report {
        fn push(&mut self, page_index: u32, cell: &ProjectedTableCell, kind: Kind) {
            if self.issues.len() + self.right_captions.len() + self.right_text_boxes.len() >= MAX_ISSUES {
                self.limited = true;
            } else {
                self.issues.push(Issue { page_index, cell: Cell::from_projection(cell), kind });
            }
        }
    }

    /// Uses the same document version and the page range validated by audit_layout.
    pub fn audit(
        editor: &Jueony, checked: &LayoutAuditReport,
    ) -> Result<Report, DocumentError> {
        if checked.pages.is_empty() || checked.pages.end - checked.pages.start > MAX_PAGES {
            return Err(DocumentError::InvalidPageRange);
        }
        let mut result = Report::default();
        let mut pairs = MAX_CELL_PAIR_CHECKS;
        let mut runs = MAX_RUN_CHECKS;
        // Avoid retaining all page trees and projected runs simultaneously.
        for index in checked.pages.clone() {
            let pages = editor.project_table_cells(checked.version, index..index + 1)?;
            match pages.as_slice() {
                [page] if page.index == index => {
                    inspect(page, &mut result, &mut pairs, &mut runs);
                    for caption in &page.right_captions {
                        if page.right_captions.iter().filter(|other|
                            other.anchor == caption.anchor && other.ancestors == caption.ancestors && other.control == caption.control).count() != 1
                        {
                            continue;
                        }
                        if result.issues.len() + result.right_captions.len() + result.right_text_boxes.len() >= MAX_ISSUES {
                            result.limited = true;
                            break;
                        }
                        result.right_captions.push((index, RightCaption {
                            owner: TableOwner::from_projection(caption.anchor, &caption.ancestors, caption.control),
                            bounds: page_rect(caption.bounds),
                        }));
                    }
                    for text_box in &page.right_text_boxes {
                        if result.issues.len() + result.right_captions.len() + result.right_text_boxes.len() >= MAX_ISSUES {
                            result.limited = true;
                            break;
                        }
                        let anchor = text_box.owner.anchor;
                        result.right_text_boxes.push((index, RightTextBox {
                            owner: crate::BodyObjectAddress {
                                anchor: crate::Paragraph { section: anchor.section, index: anchor.paragraph },
                                control: text_box.owner.control,
                            },
                            bounds: page_rect(text_box.bounds),
                        }));
                    }
                }
                _ => return Err(DocumentError::EngineFailure),
            }
        }
        Ok(result)
    }

    /// Resolves an audit finding against the exact audited revision and visible page.
    #[cfg(windows)]
    pub fn caret_target(
        editor: &Jueony, checked: &LayoutAuditReport, issue: &Issue,
    ) -> Result<Option<(crate::view_preferences::CellTablePath, crate::view_preferences::CellViewLocation,
                        crate::PageCaretRect)>, DocumentError> {
        use crate::{Paragraph, TableAddress, view_preferences::{
            CellCoordinate, CellTablePath, CellViewLocation, NestedTableOwner,
        }};

        if !checked.pages.contains(&issue.page_index) {
            return Ok(None);
        }
        let pages = editor.project_table_cells(checked.version, issue.page_index..issue.page_index + 1)?;
        let resolver = editor.cell_view_resolver(checked.version)?;
        let resolve = || {
            let page = pages.first().filter(|page| page.index == issue.page_index)?;
            let cell = page.cells.iter().find(|cell| issue.cell.matches_projection(cell))?;
            let owner = &cell.owner;
            let root = TableAddress {
                anchor: Paragraph { section: owner.anchor.section, index: owner.anchor.paragraph },
                control: owner.ancestors.first().map_or(owner.control, |step| step.control),
            };
            let coordinates = |cell: &ProjectedTableCell| Some(CellCoordinate {
                row: cell.rows.start.try_into().ok()?, column: cell.columns.start.try_into().ok()?,
            });
            let mut owners = Vec::new();
            for (index, step) in owner.ancestors.iter().enumerate() {
                let mut parents = page.cells.iter().filter(|parent| {
                    parent.owner.anchor == owner.anchor && parent.owner.control == step.control
                        && parent.owner.ancestors == owner.ancestors[..index] && parent.model_cell == step.cell
                });
                let parent = coordinates(parents.next()?)?;
                if !parents.all(|candidate| coordinates(candidate) == Some(parent)) {
                    return None;
                }
                let next = owner.ancestors.get(index + 1).map_or(owner.control, |next| next.control);
                owners.push(NestedTableOwner {
                    cell: parent, paragraph: step.paragraph.try_into().ok()?, control: next.try_into().ok()?,
                });
            }
            let path = CellTablePath::new(root, &owners).ok()?;
            let coordinate = coordinates(cell)?;
            let (paragraph, byte, run_bounds) = match &issue.kind {
                Kind::TextOutside { paragraph, characters, bounds } => {
                    if !extended(cell) && (cell.page_fragment
                        || page.cells.iter().filter(|candidate| same_direct_cell(candidate, cell)).count() != 1
                        || contains(edges(cell.bounds)?, Edges::from_rect(*bounds)?))
                    {
                        return None;
                    }
                    let run = cell.text.iter().find(|run| run.paragraph == *paragraph
                        && run.characters == *characters && page_rect(run.bounds) == *bounds)?;
                    ((*paragraph).try_into().ok()?, run.byte_start.try_into().ok()?, Some(run.bounds))
                }
                Kind::Overlap { .. } => (0, 0, None),
                Kind::RepeatedTitleOutside { .. } => return None,
            };
            let location = CellViewLocation::Caret { cell: coordinate, paragraph, byte };
            let caret = resolver.caret(&path, location).or_else(|| {
                let bounds = run_bounds?;
                let _ = edges(bounds)?;
                Some(crate::PageCaretRect {
                    page_index: issue.page_index, x: bounds.x, y: bounds.y, height: bounds.height,
                })
            })?;
            (caret.page_index == issue.page_index).then_some((path, location, caret))
        };
        Ok(resolve())
    }

    fn key(cell: &ProjectedTableCell) -> (usize, usize, &[rhwp_wrap::TableOwnerStep], usize) {
        let owner = &cell.owner;
        (owner.anchor.section, owner.anchor.paragraph, &owner.ancestors, owner.control)
    }

    fn extended(cell: &ProjectedTableCell) -> bool {
        !cell.owner.ancestors.is_empty() || cell.rows.len() > 1 || cell.columns.len() > 1
    }

    #[cfg(windows)]
    fn same_direct_cell(first: &ProjectedTableCell, second: &ProjectedTableCell) -> bool {
        first.owner == second.owner && (first.model_cell == second.model_cell
            || (first.rows == second.rows && first.columns == second.columns))
    }

    fn inspect(page: &TableCellPage, report: &mut Report, pairs: &mut usize, runs: &mut usize) {
        report.limited |= page.cells.len() > MAX_OVERLAP_CELLS_PER_PAGE;
        let mut cells: Vec<_> = page.cells.iter().take(MAX_OVERLAP_CELLS_PER_PAGE)
            .filter_map(|cell| edges(cell.bounds).map(|bounds| (cell, bounds))).collect();
        let mut owners = HashSet::new();
        let mut coordinates = HashSet::new();
        let mut ambiguous_owners = HashSet::new();
        let mut ambiguous_coordinates = HashSet::new();
        let complete_scan = page.cells.len() <= MAX_OVERLAP_CELLS_PER_PAGE;
        let direct_key = |cell: &ProjectedTableCell| (cell.owner.anchor.section, cell.owner.anchor.paragraph, cell.owner.control);
        for cell in page.cells.iter().take(MAX_OVERLAP_CELLS_PER_PAGE).filter(|cell| !extended(cell)) {
            let owner = (direct_key(cell), cell.model_cell);
            let coordinate = (direct_key(cell), cell.rows.start, cell.columns.start);
            if !owners.insert(owner) { ambiguous_owners.insert(owner); }
            if !coordinates.insert(coordinate) { ambiguous_coordinates.insert(coordinate); }
        }
        cells.sort_by(|(a, _), (b, _)| key(a).cmp(&key(b)));
        for group in cells.chunk_by(|a, b| a.0.owner == b.0.owner) {
            let check_pairs = group.iter().any(|(cell, _)| extended(cell));
            for (offset, &(cell, bounds)) in group.iter().enumerate() {
                // A page fragment has a page-cut boundary, which need not enclose the entire run.
                if !cell.page_fragment && (extended(cell) || (complete_scan
                    && !ambiguous_owners.contains(&(direct_key(cell), cell.model_cell))
                    && !ambiguous_coordinates.contains(&(direct_key(cell), cell.rows.start, cell.columns.start))))
                {
                    if let Some(run_bounds) = cell.repeated_title {
                        if let Some(line) = edges(run_bounds) {
                            if line.left >= bounds.left && line.left < bounds.right
                                && line.top >= bounds.top && line.bottom <= bounds.bottom + EDGE_TOLERANCE
                                && line.right > bounds.right + EDGE_TOLERANCE
                                && !page.cells.iter().any(|other| other.owner != cell.owner
                                    && edges(other.bounds).is_some_and(|other|
                                        line.left >= other.left && line.left < other.right
                                        && line.top >= other.top && line.top < other.bottom))
                            {
                                report.push(page.index, cell, Kind::RepeatedTitleOutside { bounds: page_rect(run_bounds) });
                            }
                        }
                    }
                    for run in &cell.text {
                        if *runs == 0 {
                            report.limited = true;
                            break;
                        }
                        *runs -= 1;
                        if edges(run.bounds).is_some_and(|line| !contains(bounds, line)) {
                            report.push(page.index, cell, Kind::TextOutside {
                                paragraph: run.paragraph, characters: run.characters.clone(), bounds: page_rect(run.bounds),
                            });
                        }
                    }
                }
                if !check_pairs { continue; }
                for &(other, other_bounds) in &group[offset + 1..] {
                    if *pairs == 0 {
                        report.limited = true;
                        break;
                    }
                    *pairs -= 1;
                    if cell.model_cell != other.model_cell && (extended(cell) || extended(other))
                        && overlaps(bounds, other_bounds)
                    {
                        report.push(page.index, cell, Kind::Overlap { other: Cell::from_projection(other) });
                    }
                }
            }
        }
    }

    fn edges(bounds: Rect) -> Option<Edges> {
        Edges::from_rect(page_rect(bounds))
    }

    fn contains(cell: Edges, line: Edges) -> bool {
        cell.left - EDGE_TOLERANCE <= line.left && cell.top - EDGE_TOLERANCE <= line.top
            && cell.right + EDGE_TOLERANCE >= line.right && cell.bottom + EDGE_TOLERANCE >= line.bottom
    }

    fn overlaps(a: Edges, b: Edges) -> bool {
        a.right.min(b.right) - a.left.max(b.left) > EDGE_TOLERANCE
            && a.bottom.min(b.bottom) - a.top.max(b.top) > EDGE_TOLERANCE
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use rhwp_wrap::{BodyParagraph, ProjectedCellText, ProjectedTableOwner, TableOwnerStep};

        fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
            Rect { x, y, width, height }
        }

        fn cell(ancestors: &[TableOwnerStep], model_cell: usize, bounds: Rect) -> ProjectedTableCell {
            ProjectedTableCell {
                owner: ProjectedTableOwner {
                    anchor: BodyParagraph { section: 0, paragraph: 4 },
                    ancestors: ancestors.to_vec(), control: 0,
                },
                model_cell, rows: model_cell as u32..model_cell as u32 + 1, columns: 0..1,
                bounds, page_fragment: false, text: Vec::new(), repeated_title: None,
            }
        }

        #[cfg(windows)]
        #[test]
        fn audit_location_resolves_nested_cell_in_both_native_formats() {
            use crate::DocumentFormat;
            let mut editor = crate::open();
            let input = include_bytes!("../tests/fixtures/nested-cell-state.hwpx");
            let version = editor.open_document(input).unwrap();
            let binary = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
            for source in [input.as_slice(), binary.as_slice()] {
                let version = editor.open_document(source).unwrap();
                let checked = super::super::audit_layout(&editor, version, 0..1).unwrap();
                let projection = editor.project_table_cells(version, 0..1).unwrap();
                let cell = projection[0].cells.iter().find(|cell| cell.owner.ancestors.len() == 2
                    && !cell.text.is_empty()).unwrap();
                let run = &cell.text[0];
                let issue = Issue {
                    page_index: 0, cell: Cell::from_projection(cell),
                    kind: Kind::TextOutside { paragraph: run.paragraph, characters: run.characters.clone(), bounds: page_rect(run.bounds) },
                };
                let (path, _, caret) = caret_target(&editor, &checked, &issue).unwrap().unwrap();
                assert_eq!(path.owners().len(), 2);
                assert_eq!(caret.page_index, 0);
                let altered = Issue { page_index: 1, cell: Cell::from_projection(cell), kind: Kind::TextOutside {
                    paragraph: run.paragraph, characters: run.characters.clone(), bounds: page_rect(run.bounds),
                } };
                assert!(caret_target(&editor, &checked, &altered).unwrap().is_none());
                editor.close_document(version).unwrap();
                assert!(caret_target(&editor, &checked, &issue).is_err());
            }
        }

        #[test]
        fn g125_audit_matches_overflow_to_the_physical_page_and_table() {
            use crate::DocumentFormat;
            mod fixture {
                use crate as api;
                include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/layout_audit_fixture.rs"));
            }

            let mut editor = crate::open();
            let (seed, tables) = fixture::two_page_seed();
            for ordinal in 0..2 {
                let hwpx = fixture::narrow_one_table(&seed, ordinal);
                let opened = editor.open_document(&hwpx).unwrap();
                let hwp = editor.encode_document(opened, DocumentFormat::Hwp).unwrap();
                for (format, input) in [(DocumentFormat::Hwpx, hwpx.as_slice()), (DocumentFormat::Hwp, hwp.as_slice())] {
                    let current = editor.open_document(input).unwrap();
                    let before = editor.encode_document(current, format).unwrap();
                    let checked = super::super::audit_layout(&editor, current, 0..2).unwrap();
                    let projected = editor.project_table_cells(current, 0..2).unwrap();
                    assert_eq!(projected.len(), 2);
                    for (index, (page, expected)) in projected.iter().zip(&tables).enumerate() {
                        assert_eq!(page.index, index as u32);
                        assert_eq!(page.cells.len(), 1);
                        let cell = &page.cells[0];
                        assert_eq!(cell.owner.anchor.section, expected.anchor.section);
                        assert_eq!(cell.owner.anchor.paragraph, expected.anchor.index);
                        assert_eq!(cell.owner.control, expected.control);
                        assert_eq!(cell.text.len(), 1);
                        assert!(!cell.page_fragment);
                        assert_eq!(
                            contains(edges(cell.bounds).unwrap(), edges(cell.text[0].bounds).unwrap()),
                            index != ordinal, "{format:?} sample {ordinal}, page {index}: {cell:?}",
                        );
                    }
                    let report = audit(&editor, &checked).unwrap();
                    assert!(!report.limited);
                    assert_eq!(report.issues.len(), 1, "{format:?}, {ordinal}: {report:?}");
                    let issue = &report.issues[0];
                    assert_eq!(issue.page_index, ordinal as u32);
                    assert_eq!(issue.cell, Cell::from_projection(&projected[ordinal].cells[0]));
                    assert_eq!((issue.cell.model_cell, &issue.cell.rows, &issue.cell.columns), (0, &(0..1), &(0..2)));
                    assert!(matches!(&issue.kind, Kind::TextOutside { paragraph: 0, characters, .. }
                        if characters == &(0..1)));
                    let clean_page = (1 - ordinal) as u32;
                    let clean = super::super::audit_layout(&editor, current, clean_page..clean_page + 1).unwrap();
                    assert!(audit(&editor, &clean).unwrap().issues.is_empty());
                    #[cfg(windows)]
                    {
                        let (_, _, caret) = caret_target(&editor, &checked, issue).unwrap().unwrap();
                        assert_eq!(caret.page_index, ordinal as u32);
                    }
                    assert_eq!(editor.encode_document(current, format).unwrap(), before);
                    assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable));
                    println!("{format:?}: overflow on page {}, owner {:?}, clean page {}",
                        ordinal + 1, issue.cell.owner, clean_page + 1);
                }
            }
        }

        #[test]
        fn g125_ordinary_cell_overflow_matches_exact_owner() {
            use crate::DocumentFormat;
            mod fixture {
                use crate as api;
                include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/layout_audit_fixture.rs"));
            }
            let mut editor = crate::open();
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                for narrow in 0..2 {
                    let (bytes, tables) = fixture::ordinary_two_page_seed(narrow, format);
                    let version = editor.open_document(&bytes).unwrap();
                    let before = editor.encode_document(version, format).unwrap();
                    let checked = super::super::audit_layout(&editor, version, 0..2).unwrap();
                    let report = audit(&editor, &checked).unwrap();
                    let [issue] = report.issues.as_slice() else { panic!("{format:?}/{narrow}: {report:?}") };
                    assert_eq!(issue.page_index, narrow as u32);
                    assert_eq!(issue.cell.owner.anchor.index, tables[narrow].anchor.index);
                    assert_eq!(issue.cell.owner.control, tables[narrow].control);
                    assert!(issue.cell.owner.ancestors.is_empty());
                    assert_eq!((issue.cell.model_cell, &issue.cell.rows, &issue.cell.columns), (0, &(0..1), &(0..1)));
                    assert!(matches!(&issue.kind, Kind::TextOutside { paragraph: 0, characters, .. } if characters == &(0..1)));
                    #[cfg(windows)]
                    {
                        let (path, _, caret) = caret_target(&editor, &checked, issue).unwrap().unwrap();
                        assert_eq!(path.root(), tables[narrow]);
                        assert_eq!(caret.page_index, narrow as u32);
                    }
                    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
                    assert_eq!(editor.encode_document(version, format).unwrap(), before);
                    println!("{format:?}: only page {} reports ordinary cell {path:?}", narrow + 1, path = tables[narrow]);
                }
            }
        }

        #[test]
        fn g125_right_caption_paper_boundary() {
            mod fixture {
                include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/right_caption_audit_fixture.rs"));
            }
            use crate::{DocumentFormat, Paragraph};
            let mut editor = crate::open();
            let cut = editor.open_document(&fixture::right_caption_with_page_cut()).unwrap();
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let bytes = editor.encode_document(cut, format).unwrap();
                let version = editor.open_document(&bytes).unwrap();
                let pages = editor.page_layout(version, 0..0).unwrap().total_pages;
                let checked = super::super::audit_layout(&editor, version, 0..pages.min(4)).unwrap();
                assert!(audit(&editor, &checked).unwrap().right_captions.is_empty());
                assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            }
            for (gap, expected) in [(850, 0), (3500, 1)] {
                let seed = editor.open_document(&fixture::right_caption(gap)).unwrap();
                for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                    let bytes = editor.encode_document(seed, format).unwrap();
                    let version = editor.open_document(&bytes).unwrap();
                    let before = editor.encode_document(version, format).unwrap();
                    let checked = super::super::audit_layout(&editor, version, 0..1).unwrap();
                    let report = audit(&editor, &checked).unwrap();
                    assert_eq!(report.right_captions.len(), expected, "{format:?}/{gap}: {report:?}");
                    if let [(page, caption)] = report.right_captions.as_slice() {
                        let table = editor.tables(version, Paragraph { section: 0, index: 1 }).unwrap()[0];
                        assert_eq!((*page, caption.owner.anchor.index, caption.owner.control), (0, table.anchor.index, table.control));
                    }
                    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
                    assert!(editor.encode_document(version, format).unwrap() == before, "audit changed the in-memory document");
                    println!("{format:?}/{gap}: right caption warnings {expected}");
                }
            }
        }

        #[test]
        fn ordinary_runs_reject_duplicate_addresses_and_fragments() {
            let mut original = cell(&[], 0, rect(0.0, 0.0, 10.0, 10.0));
            original.text.push(ProjectedCellText {
                paragraph: 0, characters: 0..1, byte_start: 0, bounds: rect(9.0, 2.0, 3.0, 4.0),
            });
            let mut duplicate = original.clone();
            duplicate.model_cell = 1;
            let mut fragment = original.clone();
            fragment.owner.control = 1;
            fragment.page_fragment = true;
            let mut other = original.clone();
            other.owner.anchor.paragraph = 5;
            let page = TableCellPage { index: 1, right_captions: Vec::new(), right_text_boxes: Vec::new(), cells: vec![original, duplicate, fragment, other] };
            let mut result = Report::default();
            let (mut pairs, mut runs) = (MAX_CELL_PAIR_CHECKS, MAX_RUN_CHECKS);
            inspect(&page, &mut result, &mut pairs, &mut runs);
            assert_eq!(result.issues.len(), 1);
            assert_eq!(result.issues[0].cell.owner.anchor.index, 5);
        }

        #[test]
        fn outside_table_stories_are_not_projected_as_cell_runs() {
            use crate::{BodyObjectAddress, BodyObjectStory, DocumentFormat, HeaderFooterKind, HeaderFooterPages, Paragraph, ReplaceHeaderFooterText};
            let mut editor = crate::open();
            let source = editor.open_document(include_bytes!("../tests/fixtures/object-stories.hwpx")).unwrap();
            let table = editor.tables(source, Paragraph { section: 0, index: 1 }).unwrap()[0];
            let caption = editor.body_object_text(source, BodyObjectAddress {
                anchor: table.anchor, control: table.control,
            }, BodyObjectStory::Caption, 1).unwrap().to_owned();
            let header_source = editor.create_document().unwrap();
            let created = editor.create_header_footer(header_source, 0, HeaderFooterKind::Header, HeaderFooterPages::All).unwrap();
            let header = editor.replace_header_footer_text(ReplaceHeaderFooterText {
                version: created.version, address: created.address, bytes: 0..0, replacement: "감사 머리말 표식",
            }).unwrap();
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                for (version, marker) in [(source, caption.as_str()), (header, "감사 머리말 표식")] {
                    let bytes = editor.encode_document(version, format).unwrap();
                    let opened = editor.open_document(&bytes).unwrap();
                    let count = editor.page_layout(opened, 0..0).unwrap().total_pages;
                    let layout = editor.page_layout(opened, 0..count).unwrap();
                    let projections = editor.project_table_cells(opened, 0..count).unwrap();
                    let mut marker_seen = false;
                    for (page, projected) in layout.pages.iter().zip(projections) {
                        for run in page.text.iter().filter(|run| run.text == marker) {
                            marker_seen = true;
                            assert!(!projected.cells.iter().flat_map(|cell| &cell.text).any(|cell_run|
                                cell_run.bounds == rect(run.bounds.x, run.bounds.y, run.bounds.width, run.bounds.height)));
                        }
                    }
                    assert!(marker_seen, "{format:?}: {marker:?} must render for the negative check");
                }
            }
        }

        #[test]
        fn compares_full_table_ownership_and_reports_verified_text_overflow() {
            let left = [TableOwnerStep { control: 0, cell: 0, paragraph: 1 }];
            let right = [TableOwnerStep { control: 0, cell: 1, paragraph: 1 }];
            let mut merged = cell(&[], 0, rect(0.0, 0.0, 20.0, 10.0));
            merged.columns = 0..2;
            merged.text.push(ProjectedCellText {
                paragraph: 2, characters: 3..8, byte_start: 3, bounds: rect(1.0, 8.0, 10.0, 3.0),
            });
            let mut fragment = cell(&right, 0, rect(0.0, 0.0, 10.0, 5.0));
            fragment.page_fragment = true;
            fragment.text = merged.text.clone();
            let page = TableCellPage { index: 3, right_captions: Vec::new(), right_text_boxes: Vec::new(), cells: vec![
                merged, cell(&left, 0, rect(0.0, 0.0, 10.0, 5.0)),
                cell(&left, 1, rect(0.0, 4.0, 10.0, 4.0)), fragment,
                cell(&[], 1, rect(0.0, 10.0, 20.0, 8.0)),
                cell(&[], 2, rect(0.0, 9.5, 20.0, 5.0)),
            ] };
            let mut report = Report::default();
            let mut pairs = MAX_CELL_PAIR_CHECKS;
            let mut runs = MAX_RUN_CHECKS;
            inspect(&page, &mut report, &mut pairs, &mut runs);
            assert!(!report.limited);
            assert_eq!(report.issues.len(), 3);
            assert!(report.issues.iter().all(|issue| issue.page_index == 3));
            assert!(matches!(&report.issues[0].kind, Kind::TextOutside {
                paragraph: 2, characters, ..
            } if characters == &(3..8)));
            assert!(matches!(&report.issues[1].kind, Kind::Overlap { other }
                if other.model_cell == 2 && other.owner == report.issues[1].cell.owner));
            let expected_owner_path = left.map(|step| super::TableOwnerStep {
                control: step.control, cell: step.cell, paragraph: step.paragraph,
            });
            assert!(matches!(&report.issues[2].kind, Kind::Overlap { other }
                if other.model_cell == 1 && other.owner.ancestors == expected_owner_path));
        }
    }

}
