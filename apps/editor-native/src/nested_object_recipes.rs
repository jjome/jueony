//! NR-23 N038 2차: 표 셀 병합·나누기, 중첩 표 셀 문구 치환, 본문 수식 스크립트 바꾸기 반복 작업.
//!
//! 표 명령은 표 주소, 앵커 문단 원문, 시작 셀 원문과 표 격자 지문을 저장한다. 중첩 셀 명령은 셀 경로,
//! 셀 원문 전체와 바꿀 범위를 저장한다. 수식 명령은 쪽, 개체 주소, 앵커 문단과 원래 스크립트를 저장한다.
//! 재생은 같은 값과 지문을 다시 읽고, 검토는 같은 형식 사본에 저장·재열기해 결과를 확인한다.
use super::section_structure_recipes::RecordedTarget;
use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{
    BodyObjectAddress, CellParagraph, CellPathStep, DocumentError, DocumentFormat, DocumentVersion, Jueony,
    NestedCellAddress, Paragraph, TableAddress,
};
use std::sync::Arc;

const MAX_SCRIPT_BYTES: usize = 4096;
const MAX_NESTED_TEXT_BYTES: usize = 16 * 1024;

fn recipe_error(error: DocumentError) -> ReplayError {
    ReplayError::Recipe(document_error(error))
}

fn plain_line(text: &str, limit: usize) -> bool {
    text.len() <= limit && !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

/// A merge of a rectangular cell range, or a split of one merged cell, in a direct body table.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct TableSpanChange {
    table: TableAddress,
    anchor_text: String,
    start_text: String,
    geometry: [u8; 32],
    merge: bool,
    start: (u16, u16),
    end: (u16, u16),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct StoredPathStep {
    control: usize,
    row: u16,
    column: u16,
    paragraph: usize,
}

/// One literal range of a nested-table cell paragraph and its replacement.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct NestedCellTextChange {
    anchor: Paragraph,
    path: Vec<StoredPathStep>,
    anchor_text: String,
    before: String,
    start: usize,
    end: usize,
    after: String,
}

/// The script of one direct inline equation on a recorded page.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct EquationScriptChange {
    page: u32,
    anchor: Paragraph,
    control: usize,
    anchor_text: String,
    hwpx: bool,
    before: String,
    after: String,
}

/// The parent cell, paragraph and control that own the next table of a nested-table path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct StoredOwner {
    row: u16,
    column: u16,
    paragraph: u32,
    control: u32,
}

/// NR-23 3차: a merge or split in one nested table, bound to its path and nested grid fingerprint.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct NestedTableSpanChange {
    root: TableAddress,
    owners: Vec<StoredOwner>,
    anchor_text: String,
    grid: [u8; 32],
    merge: bool,
    start: (u16, u16),
    end: (u16, u16),
}

/// NR-23 3차: the plain fill of one direct body rectangle shown on a recorded page.
/// `None` is no fill; a color is an opaque solid fill without a pattern.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct RectangleFillChange {
    page: u32,
    anchor: Paragraph,
    control: usize,
    anchor_text: String,
    hwpx: bool,
    before: Option<[u8; 3]>,
    after: Option<[u8; 3]>,
}

impl RectangleFillChange {
    fn owner(&self) -> BodyObjectAddress {
        BodyObjectAddress { anchor: self.anchor, control: self.control }
    }

    fn format(&self) -> DocumentFormat {
        if self.hwpx { DocumentFormat::Hwpx } else { DocumentFormat::Hwp }
    }
}

fn fill_text(fill: Option<[u8; 3]>) -> String {
    match fill {
        Some([r, g, b]) => format!("단색 #{r:02X}{g:02X}{b:02X}"),
        None => "채우기 없음".to_owned(),
    }
}

/// Confirms the rectangle is painted on the recorded page as a plain rectangle or a text box.
fn rectangle_on_page(editor: &Jueony, version: DocumentVersion, page: u32, owner: BodyObjectAddress) -> Result<(), ReplayError> {
    let layout = editor.page_layout(version, page..page + 1).map_err(recipe_error)?;
    let page = layout.pages.first().ok_or(ReplayError::ChangedRectangle)?;
    let shown = page.basic_rectangle.iter()
        .chain(page.basic_rectangle_pair.iter().flatten())
        .chain(page.basic_rectangle_triple.iter().flatten())
        .chain(page.basic_rectangle_set.iter())
        .any(|rectangle| rectangle.owner == owner)
        || page.text_boxes.iter().any(|text_box| text_box.owner == owner);
    if shown { Ok(()) } else { Err(ReplayError::ChangedRectangle) }
}

fn rectangle_fill(editor: &Jueony, version: DocumentVersion, owner: BodyObjectAddress) -> Result<Option<[u8; 3]>, ReplayError> {
    editor.body_rectangle_fill(version, owner).map_err(|error| match error {
        DocumentError::Unsupported | DocumentError::InvalidRange => ReplayError::ChangedRectangle,
        error => recipe_error(error),
    })
}

/// Applies the reviewed fill without a recording, as one undoable edit.
fn set_rectangle_fill(editor: &mut Jueony, version: DocumentVersion, change: &RectangleFillChange) -> Result<DocumentVersion, ReplayError> {
    match editor.set_body_rectangle_fill_with_recording(
        version, change.format(), change.owner(), change.before, change.after, || Ok::<(), std::convert::Infallible>(()),
    ) {
        Ok(Ok(version)) => Ok(version),
        Ok(Err(never)) => match never {},
        Err(error) => Err(recipe_error(error)),
    }
}

/// NR-23 3차: the size of one inline PNG, JPEG, BMP or TIFF picture, bound to its stored format and
/// the digest of its embedded bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct InlinePictureResizeChange {
    anchor: Paragraph,
    control: usize,
    anchor_text: String,
    extension: String,
    digest: [u8; 32],
    before: (crate::PageLength, crate::PageLength),
    after: (crate::PageLength, crate::PageLength),
}

impl InlinePictureResizeChange {
    fn owner(&self) -> BodyObjectAddress {
        BodyObjectAddress { anchor: self.anchor, control: self.control }
    }
}

const PICTURE_EXTENSIONS: [&str; 4] = ["png", "jpg", "bmp", "tif"];

fn inline_picture(
    editor: &Jueony, version: DocumentVersion, owner: BodyObjectAddress,
) -> Result<(&'static str, [u8; 32], (crate::PageLength, crate::PageLength)), ReplayError> {
    editor.inline_picture(version, owner).map_err(|error| match error {
        DocumentError::Unsupported | DocumentError::InvalidRange | DocumentError::InvalidImage => ReplayError::ChangedInlinePng,
        error => recipe_error(error),
    })
}

/// Resizes the reviewed picture without a recording, as one undoable edit.
fn resize_picture(editor: &mut Jueony, version: DocumentVersion, change: &InlinePictureResizeChange) -> Result<DocumentVersion, ReplayError> {
    match editor.resize_inline_picture_with_recording(version, change.owner(), change.after, || Ok::<(), std::convert::Infallible>(())) {
        Ok(Ok(version)) => Ok(version),
        Ok(Err(never)) => match never {},
        Err(error) => Err(recipe_error(error)),
    }
}

const MAX_NESTED_GRID: u16 = 32;
const MAX_NESTING: usize = 8;

impl NestedTableSpanChange {
    fn edit(&self) -> crate::TableSpanEdit {
        if self.merge {
            crate::TableSpanEdit::Merge { start: self.start, end: self.end }
        } else {
            crate::TableSpanEdit::Split { cell: self.start }
        }
    }

    fn path(&self) -> Result<crate::view_preferences::CellTablePath, ReplayError> {
        use crate::view_preferences::{CellCoordinate, NestedTableOwner};
        let owners: Vec<_> = self.owners.iter().map(|owner| NestedTableOwner {
            cell: CellCoordinate { row: owner.row, column: owner.column },
            paragraph: owner.paragraph,
            control: owner.control,
        }).collect();
        crate::view_preferences::CellTablePath::new(self.root, &owners).map_err(|_| ReplayError::ChangedTableSpan)
    }
}

/// Fingerprints which coordinates of one nested table hold a cell, and each cell's first paragraph.
#[cfg(windows)]
fn nested_grid(editor: &Jueony, version: DocumentVersion, path: &crate::view_preferences::CellTablePath) -> Result<[u8; 32], ReplayError> {
    use crate::view_preferences::{CellCoordinate, CellViewResolver};
    use sha2::{Digest, Sha256};
    let resolver = editor.cell_view_resolver(version).map_err(recipe_error)?;
    let mut digest = Sha256::new();
    let mut cells = 0usize;
    for row in 0..MAX_NESTED_GRID {
        for column in 0..MAX_NESTED_GRID {
            let cell = CellCoordinate { row, column };
            if !resolver.contains_cell(path, cell) {
                continue;
            }
            cells += 1;
            let text = resolver.cell_paragraph(path, cell, 0).unwrap_or_default();
            digest.update(row.to_le_bytes());
            digest.update(column.to_le_bytes());
            digest.update((text.len() as u64).to_le_bytes());
            digest.update(text.as_bytes());
        }
    }
    if cells == 0 {
        return Err(ReplayError::ChangedTableSpan);
    }
    Ok(digest.finalize().into())
}

#[cfg(not(windows))]
fn nested_grid(_: &Jueony, _: DocumentVersion, _: &crate::view_preferences::CellTablePath) -> Result<[u8; 32], ReplayError> {
    Err(ReplayError::ChangedTableSpan)
}

/// The first paragraph of a span's start cell. The plain cell reader resolves only unmerged
/// cells, so the merged start cell of a split is read as its merged primary.
fn start_cell_text(editor: &Jueony, version: DocumentVersion, cell: CellParagraph) -> Result<String, ReplayError> {
    editor.cell_paragraph(version, cell)
        .or_else(|_| editor.merged_primary_paragraph(version, cell))
        .map(str::to_owned)
        .map_err(recipe_error)
}

/// Pages searched for the start cell of a table merge or split.
const MAX_SPAN_PAGES: u32 = 64;

/// The cell regions of one table on the first page that shows its start cell, merged cells
/// included. The plain cell fingerprint (`cell_geometry`) finds the page through the cell
/// caret, which only ordinary cells have, and reads only unmerged regions, so it cannot see
/// the start cell after a merge or before a split. This one scans the page layouts instead
/// and marks which regions are merged.
fn span_geometry(editor: &Jueony, version: DocumentVersion, target: CellParagraph) -> Result<[u8; 32], ReplayError> {
    use sha2::{Digest, Sha256};
    let total = editor.page_layout(version, 0..1).map_err(recipe_error)?.total_pages;
    for index in 0..total.min(MAX_SPAN_PAGES) {
        let layout = editor.page_layout(version, index..index + 1).map_err(recipe_error)?;
        let Some(page) = layout.pages.first() else { continue };
        let mut regions: Vec<_> = page.table_cells.iter().map(|cell| (cell, false))
            .chain(page.merged_cells.iter().map(|cell| (cell, true)))
            .filter(|(cell, _)| cell.table == target.table)
            .map(|(cell, merged)| (cell.row, cell.column, merged,
                [cell.bounds.x, cell.bounds.y, cell.bounds.width, cell.bounds.height].map(f64::to_bits)))
            .collect();
        if !regions.iter().any(|(row, column, ..)| (*row, *column) == (target.row, target.column)) {
            continue;
        }
        regions.sort_unstable();
        let mut digest = Sha256::new();
        digest.update(index.to_le_bytes());
        for (row, column, merged, bounds) in regions {
            digest.update(row.to_le_bytes());
            digest.update(column.to_le_bytes());
            digest.update([u8::from(merged)]);
            for value in bounds {
                digest.update(value.to_le_bytes());
            }
        }
        return Ok(digest.finalize().into());
    }
    Err(ReplayError::MissingCellGeometry)
}

impl TableSpanChange {
    fn edit(&self) -> crate::TableSpanEdit {
        if self.merge {
            crate::TableSpanEdit::Merge { start: self.start, end: self.end }
        } else {
            crate::TableSpanEdit::Split { cell: self.start }
        }
    }

    fn start_cell(&self) -> CellParagraph {
        CellParagraph { table: self.table, row: self.start.0, column: self.start.1, paragraph: 0 }
    }
}

impl NestedCellTextChange {
    fn address(&self) -> NestedCellAddress {
        NestedCellAddress {
            anchor: self.anchor,
            path: self.path.iter().map(|step| CellPathStep {
                control: step.control, row: step.row, column: step.column, paragraph: step.paragraph,
            }).collect(),
        }
    }

    fn needle(&self) -> &str {
        self.before.get(self.start..self.end).unwrap_or_default()
    }
}

impl EquationScriptChange {
    fn owner(&self) -> BodyObjectAddress {
        BodyObjectAddress { anchor: self.anchor, control: self.control }
    }

    fn format(&self) -> DocumentFormat {
        if self.hwpx { DocumentFormat::Hwpx } else { DocumentFormat::Hwp }
    }
}

/// The value a table, nested-cell or equation command will set on its reviewed target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NestedObjectRequest<'a> {
    TableSpan { table: TableAddress, edit: crate::TableSpanEdit },
    NestedCellText { address: &'a NestedCellAddress, bytes: (usize, usize), replacement: &'a str },
    Equation { page: u32, owner: BodyObjectAddress, script: &'a str },
    NestedTableSpan { path: &'a crate::view_preferences::CellTablePath, edit: crate::TableSpanEdit },
    RectangleFill { page: u32, owner: BodyObjectAddress, fill: Option<[u8; 3]> },
    InlinePicture { owner: BodyObjectAddress, size: (crate::PageLength, crate::PageLength) },
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum NestedObjectChange {
    Span(TableSpanChange),
    Nested(NestedCellTextChange),
    Equation(EquationScriptChange),
    NestedSpan(NestedTableSpanChange),
    RectangleFill(RectangleFillChange),
    Picture(InlinePictureResizeChange),
}

fn equation_script(editor: &Jueony, version: DocumentVersion, page: u32, owner: BodyObjectAddress) -> Result<String, ReplayError> {
    let layout = editor.page_layout(version, page..page + 1).map_err(recipe_error)?;
    let page = layout.pages.first().ok_or(ReplayError::ChangedEquation)?;
    let mut matches = page.equations.iter().filter(|equation| equation.owner == owner);
    let found = matches.next().ok_or(ReplayError::ChangedEquation)?;
    if matches.next().is_some() {
        return Err(ReplayError::ChangedEquation);
    }
    Ok(found.script.clone())
}

#[cfg(windows)]
fn replace_equation(editor: &mut Jueony, version: DocumentVersion, change: &EquationScriptChange) -> Result<DocumentVersion, ReplayError> {
    editor.replace_inline_equation_script(version, change.format(), change.page, change.owner(), &change.before, Some(change.after.as_str()))
        .map_err(recipe_error)
}

#[cfg(not(windows))]
fn replace_equation(_: &mut Jueony, _: DocumentVersion, _: &EquationScriptChange) -> Result<DocumentVersion, ReplayError> {
    Err(ReplayError::ChangedEquation)
}

#[cfg(windows)]
fn record_equation<P>(
    editor: &mut Jueony, version: DocumentVersion, change: &EquationScriptChange, commit: impl FnOnce() -> Result<(), P>,
) -> Result<Result<DocumentVersion, P>, ReplayError> {
    editor.replace_inline_equation_script_with_recording(
        version, change.format(), change.page, change.owner(), &change.before, Some(change.after.as_str()), commit,
    ).map_err(recipe_error)
}

#[cfg(not(windows))]
fn record_equation<P>(
    _: &mut Jueony, _: DocumentVersion, _: &EquationScriptChange, _: impl FnOnce() -> Result<(), P>,
) -> Result<Result<DocumentVersion, P>, ReplayError> {
    Err(ReplayError::ChangedEquation)
}

/// Finds the stored nested match at its exact path and byte range.
fn nested_match(
    editor: &Jueony, version: DocumentVersion, change: &NestedCellTextChange,
) -> Result<crate::NestedCellTextMatch, ReplayError> {
    let address = change.address();
    if editor.nested_cell_text(version, &address).map_err(recipe_error)? != change.before {
        return Err(ReplayError::ChangedNestedCellText);
    }
    let found = editor.find_nested_cell_text(version, change.needle()).map_err(recipe_error)?;
    found.matches.into_iter()
        .find(|candidate| *candidate.address() == address && candidate.bytes() == (change.start..change.end))
        .ok_or(ReplayError::ChangedNestedCellText)
}

impl NestedObjectChange {
    fn from_command(command: &Command) -> Option<Self> {
        Some(match command {
            Command::EditTableSpan(change) => Self::Span(change.clone()),
            Command::ReplaceNestedCellText(change) => Self::Nested(change.clone()),
            Command::ReplaceEquationScript(change) => Self::Equation(change.clone()),
            Command::EditNestedTableSpan(change) => Self::NestedSpan(change.clone()),
            Command::SetRectangleFill(change) => Self::RectangleFill(change.clone()),
            Command::ResizeInlinePicture(change) => Self::Picture(change.clone()),
            _ => return None,
        })
    }

    fn into_command(self) -> Command {
        match self {
            Self::Span(change) => Command::EditTableSpan(change),
            Self::Nested(change) => Command::ReplaceNestedCellText(change),
            Self::Equation(change) => Command::ReplaceEquationScript(change),
            Self::NestedSpan(change) => Command::EditNestedTableSpan(change),
            Self::RectangleFill(change) => Command::SetRectangleFill(change),
            Self::Picture(change) => Command::ResizeInlinePicture(change),
        }
    }

    fn error(&self) -> ReplayError {
        match self {
            Self::Span(_) => ReplayError::ChangedTableSpan,
            Self::Nested(_) => ReplayError::ChangedNestedCellText,
            Self::Equation(_) => ReplayError::ChangedEquation,
            Self::NestedSpan(_) => ReplayError::ChangedTableSpan,
            Self::RectangleFill(_) => ReplayError::ChangedRectangle,
            Self::Picture(_) => ReplayError::ChangedInlinePng,
        }
    }

    fn label(&self) -> &'static str {
        match self {
            Self::Span(change) if change.merge => "표 셀 병합",
            Self::Span(_) => "표 셀 나누기",
            Self::Nested(_) => "중첩 표 셀 문구",
            Self::Equation(_) => "본문 수식 스크립트",
            Self::NestedSpan(change) if change.merge => "중첩 표 셀 병합",
            Self::NestedSpan(_) => "중첩 표 셀 나누기",
            Self::RectangleFill(_) => "사각형 채우기",
            Self::Picture(_) => "인라인 그림 크기",
        }
    }

    fn target(&self) -> RecordedTarget {
        match self {
            Self::Span(change) => RecordedTarget::Table(change.table),
            Self::Nested(change) => RecordedTarget::Paragraph(change.anchor),
            Self::Equation(change) => RecordedTarget::Paragraph(change.anchor),
            Self::NestedSpan(change) => RecordedTarget::Paragraph(change.root.anchor),
            Self::RectangleFill(change) => RecordedTarget::Paragraph(change.anchor),
            Self::Picture(change) => RecordedTarget::Paragraph(change.anchor),
        }
    }

    fn valid(&self) -> bool {
        match self {
            Self::Span(change) => if change.merge {
                change.start.0 <= change.end.0 && change.start.1 <= change.end.1 && change.start != change.end
            } else {
                change.start == change.end
            },
            Self::Nested(change) => !change.path.is_empty() && change.before.len() <= MAX_NESTED_TEXT_BYTES
                && change.start < change.end && change.before.get(change.start..change.end).is_some()
                && change.needle() != change.after && plain_line(&change.after, MAX_NESTED_TEXT_BYTES),
            Self::Equation(change) => !change.after.trim().is_empty() && change.after != change.before
                && plain_line(&change.after, MAX_SCRIPT_BYTES) && change.before.len() <= MAX_SCRIPT_BYTES,
            Self::NestedSpan(change) => !change.owners.is_empty() && change.owners.len() <= MAX_NESTING
                && change.start.0 < MAX_NESTED_GRID && change.start.1 < MAX_NESTED_GRID
                && change.end.0 < MAX_NESTED_GRID && change.end.1 < MAX_NESTED_GRID
                && if change.merge {
                    change.start.0 <= change.end.0 && change.start.1 <= change.end.1 && change.start != change.end
                } else {
                    change.start == change.end
                },
            Self::RectangleFill(change) => change.before != change.after,
            Self::Picture(change) => change.after.0.0 > 0 && change.after.1.0 > 0 && change.before != change.after
                && PICTURE_EXTENSIONS.contains(&change.extension.as_str()),
        }
    }

    fn capture(
        editor: &Jueony, version: DocumentVersion, format: DocumentFormat, request: &NestedObjectRequest<'_>,
    ) -> Result<Self, ReplayError> {
        // The number of an object inside a cell or a box lasts only while the document is open.
        match *request {
            NestedObjectRequest::Equation { owner, .. } if owner.is_inner() => return Err(ReplayError::ChangedEquation),
            NestedObjectRequest::RectangleFill { owner, .. } if owner.is_inner() => return Err(ReplayError::ChangedRectangle),
            NestedObjectRequest::InlinePicture { owner, .. } if owner.is_inner() => return Err(ReplayError::ChangedInlinePng),
            _ => {}
        }
        let change = match *request {
            NestedObjectRequest::TableSpan { table, edit } => {
                let (merge, start, end) = match edit {
                    crate::TableSpanEdit::Merge { start, end } => (true, start, end),
                    crate::TableSpanEdit::Split { cell } => (false, cell, cell),
                };
                let cell = CellParagraph { table, row: start.0, column: start.1, paragraph: 0 };
                if !editor.can_edit_table_span(version, table, edit) {
                    return Err(ReplayError::ChangedTableSpan);
                }
                Self::Span(TableSpanChange {
                    table,
                    anchor_text: editor.paragraph(version, table.anchor).map_err(recipe_error)?.to_owned(),
                    start_text: start_cell_text(editor, version, cell)?,
                    geometry: span_geometry(editor, version, cell)?,
                    merge,
                    start,
                    end,
                })
            }
            NestedObjectRequest::NestedCellText { address, bytes: (start, end), replacement } => {
                Self::Nested(NestedCellTextChange {
                    anchor: address.anchor,
                    path: address.path.iter().map(|step| StoredPathStep {
                        control: step.control, row: step.row, column: step.column, paragraph: step.paragraph,
                    }).collect(),
                    anchor_text: editor.paragraph(version, address.anchor).map_err(recipe_error)?.to_owned(),
                    before: editor.nested_cell_text(version, address).map_err(recipe_error)?.to_owned(),
                    start,
                    end,
                    after: replacement.to_owned(),
                })
            }
            NestedObjectRequest::Equation { page, owner, script } => Self::Equation(EquationScriptChange {
                page,
                anchor: owner.anchor,
                control: owner.control,
                anchor_text: editor.paragraph(version, owner.anchor).map_err(recipe_error)?.to_owned(),
                hwpx: format == DocumentFormat::Hwpx,
                before: equation_script(editor, version, page, owner)?,
                after: script.to_owned(),
            }),
            NestedObjectRequest::NestedTableSpan { path, edit } => {
                let (merge, start, end) = match edit {
                    crate::TableSpanEdit::Merge { start, end } => (true, start, end),
                    crate::TableSpanEdit::Split { cell } => (false, cell, cell),
                };
                if !editor.can_edit_nested_table_span(version, path, edit) {
                    return Err(ReplayError::ChangedTableSpan);
                }
                let root = path.root();
                Self::NestedSpan(NestedTableSpanChange {
                    root,
                    owners: path.owners().iter().map(|owner| StoredOwner {
                        row: owner.cell.row, column: owner.cell.column, paragraph: owner.paragraph, control: owner.control,
                    }).collect(),
                    anchor_text: editor.paragraph(version, root.anchor).map_err(recipe_error)?.to_owned(),
                    grid: nested_grid(editor, version, path)?,
                    merge,
                    start,
                    end,
                })
            }
            NestedObjectRequest::RectangleFill { page, owner, fill } => {
                rectangle_on_page(editor, version, page, owner)?;
                Self::RectangleFill(RectangleFillChange {
                    page,
                    anchor: owner.anchor,
                    control: owner.control,
                    anchor_text: editor.paragraph(version, owner.anchor).map_err(recipe_error)?.to_owned(),
                    hwpx: format == DocumentFormat::Hwpx,
                    before: rectangle_fill(editor, version, owner)?,
                    after: fill,
                })
            }
            NestedObjectRequest::InlinePicture { owner, size } => {
                let (extension, digest, before) = inline_picture(editor, version, owner)?;
                Self::Picture(InlinePictureResizeChange {
                    anchor: owner.anchor,
                    control: owner.control,
                    anchor_text: editor.paragraph(version, owner.anchor).map_err(recipe_error)?.to_owned(),
                    extension: extension.to_owned(),
                    digest,
                    before,
                    after: size,
                })
            }
        };
        if !change.valid() {
            return Err(change.error());
        }
        if let Self::Nested(nested) = &change {
            nested_match(editor, version, nested)?;
        }
        Ok(change)
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion, format: DocumentFormat) -> Result<(), ReplayError> {
        if let Self::Equation(change) = self {
            if change.hwpx != (format == DocumentFormat::Hwpx) {
                return Err(ReplayError::ChangedEquation);
            }
        }
        if let Self::RectangleFill(change) = self {
            if change.hwpx != (format == DocumentFormat::Hwpx) {
                return Err(ReplayError::ChangedRectangle);
            }
        }
        let recaptured = match self {
            Self::Span(change) => Self::capture(editor, version, format, &NestedObjectRequest::TableSpan {
                table: change.table, edit: change.edit(),
            })?,
            Self::Nested(change) => {
                let address = change.address();
                Self::capture(editor, version, format, &NestedObjectRequest::NestedCellText {
                    address: &address, bytes: (change.start, change.end), replacement: &change.after,
                })?
            }
            Self::Equation(change) => Self::capture(editor, version, format, &NestedObjectRequest::Equation {
                page: change.page, owner: change.owner(), script: &change.after,
            })?,
            Self::NestedSpan(change) => {
                let path = change.path()?;
                Self::capture(editor, version, format, &NestedObjectRequest::NestedTableSpan { path: &path, edit: change.edit() })?
            }
            Self::RectangleFill(change) => Self::capture(editor, version, format, &NestedObjectRequest::RectangleFill {
                page: change.page, owner: change.owner(), fill: change.after,
            })?,
            Self::Picture(change) => Self::capture(editor, version, format, &NestedObjectRequest::InlinePicture {
                owner: change.owner(), size: change.after,
            })?,
        };
        if recaptured != *self {
            return Err(self.error());
        }
        Ok(())
    }

    fn readback(&self, editor: &Jueony, version: DocumentVersion) -> Result<String, ReplayError> {
        Ok(match self {
            Self::Span(change) => format!("{:?}", span_geometry(editor, version, change.start_cell())?),
            Self::Nested(change) => editor.nested_cell_text(version, &change.address()).map_err(recipe_error)?.to_owned(),
            Self::Equation(change) => equation_script(editor, version, change.page, change.owner())?,
            Self::NestedSpan(change) => format!("{:?}", nested_grid(editor, version, &change.path()?)?),
            Self::RectangleFill(change) => fill_text(rectangle_fill(editor, version, change.owner())?),
            Self::Picture(change) => format!("{:?}", inline_picture(editor, version, change.owner())?),
        })
    }

    fn edit(&self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        match self {
            Self::NestedSpan(change) => editor.edit_nested_table_span(version, &change.path()?, change.edit())
                .map_err(recipe_error),
            Self::Span(change) => editor.edit_table_span(version, change.table, change.edit()).map_err(recipe_error),
            Self::Nested(change) => {
                let found = nested_match(editor, version, change)?;
                editor.replace_nested_cell_match(found, change.needle(), &change.after)
                    .map(|receipt| receipt.version).map_err(recipe_error)
            }
            Self::Equation(change) => replace_equation(editor, version, change),
            Self::RectangleFill(change) => set_rectangle_fill(editor, version, change),
            Self::Picture(change) => resize_picture(editor, version, change),
        }
    }

    fn apply(&self, editor: &mut Jueony, version: DocumentVersion, format: DocumentFormat) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version, format)?;
        self.edit(editor, version)
    }

    /// Applies the change to a same-format copy and confirms the result survives a save and reopen.
    fn preflight(&self, editor: &Jueony, version: DocumentVersion, format: DocumentFormat) -> Result<(), ReplayError> {
        let bytes = editor.encode_document(version, format).map_err(recipe_error)?;
        let mut copy = crate::open();
        let source = copy.open_document(&bytes).map_err(recipe_error)?;
        let before = self.readback(&copy, source)?;
        let edited = self.edit(&mut copy, source)?;
        let after = self.readback(&copy, edited)?;
        if edited == source || after == before {
            return Err(self.error());
        }
        let saved = copy.encode_document(edited, format).map_err(recipe_error)?;
        let reopened = copy.open_document(&saved).map_err(recipe_error)?;
        if self.readback(&copy, reopened)? != after {
            return Err(self.error());
        }
        let anchor = match self {
            Self::Span(change) => Some((change.table.anchor, &change.anchor_text)),
            Self::NestedSpan(change) => Some((change.root.anchor, &change.anchor_text)),
            Self::RectangleFill(change) => Some((change.anchor, &change.anchor_text)),
            Self::Picture(change) => Some((change.anchor, &change.anchor_text)),
            _ => None,
        };
        if let Some((anchor, text)) = anchor {
            if copy.paragraph(reopened, anchor).map_err(recipe_error)? != text.as_str() {
                return Err(self.error());
            }
        }
        Ok(())
    }

    fn review_text(&self) -> (String, String) {
        match self {
            Self::Span(change) => {
                let table = change.table;
                let label = format!("구역 {} · 문단 {} · 표 {}", table.anchor.section + 1, table.anchor.index + 1, table.control + 1);
                let cell = |(row, column): (u16, u16)| format!("{}행 {}열", u32::from(row) + 1, u32::from(column) + 1);
                if change.merge {
                    (format!("{label}\n{}부터 {}까지 나뉜 셀\n{}", cell(change.start), cell(change.end), change.start_text),
                        format!("{label}\n{}부터 {}까지 한 셀로 병합", cell(change.start), cell(change.end)))
                } else {
                    (format!("{label}\n{}의 병합 셀\n{}", cell(change.start), change.start_text),
                        format!("{label}\n{}의 병합을 나눔", cell(change.start)))
                }
            }
            Self::Nested(change) => {
                let depth = change.path.len();
                let label = format!("구역 {} · 문단 {} · 중첩 깊이 {depth}", change.anchor.section + 1, change.anchor.index + 1);
                let mut after = change.before.clone();
                after.replace_range(change.start..change.end, &change.after);
                (format!("{label}\n{}", change.before), format!("{label}\n{after}"))
            }
            Self::Equation(change) => {
                let kind = if change.hwpx { "HWPX" } else { "HWP" };
                let label = format!("{}쪽 · 구역 {} · 문단 {} · 수식 {} · {kind}",
                    change.page + 1, change.anchor.section + 1, change.anchor.index + 1, change.control + 1);
                (format!("{label}\n{}", change.before), format!("{label}\n{}", change.after))
            }
            Self::NestedSpan(change) => {
                let root = change.root;
                let label = format!("구역 {} · 문단 {} · 표 {} · 중첩 깊이 {}",
                    root.anchor.section + 1, root.anchor.index + 1, root.control + 1, change.owners.len());
                let cell = |(row, column): (u16, u16)| format!("{}행 {}열", u32::from(row) + 1, u32::from(column) + 1);
                if change.merge {
                    (format!("{label}\n중첩 표 {}부터 {}까지 나뉜 셀", cell(change.start), cell(change.end)),
                        format!("{label}\n중첩 표 {}부터 {}까지 한 셀로 병합", cell(change.start), cell(change.end)))
                } else {
                    (format!("{label}\n중첩 표 {}의 병합 셀", cell(change.start)),
                        format!("{label}\n중첩 표 {}의 병합을 나눔", cell(change.start)))
                }
            }
            Self::RectangleFill(change) => {
                let kind = if change.hwpx { "HWPX" } else { "HWP" };
                let label = format!("{}쪽 · 구역 {} · 문단 {} · 사각형 {} · {kind}",
                    change.page + 1, change.anchor.section + 1, change.anchor.index + 1, change.control + 1);
                (format!("{label}\n{}", fill_text(change.before)), format!("{label}\n{}", fill_text(change.after)))
            }
            Self::Picture(change) => {
                let label = format!("구역 {} · 문단 {} · 그림 {} · {}", change.anchor.section + 1, change.anchor.index + 1,
                    change.control + 1, change.extension.to_ascii_uppercase());
                let size = |(width, height): (crate::PageLength, crate::PageLength)|
                    format!("너비 {} · 높이 {} (HWPUNIT)", width.0, height.0);
                (format!("{label}\n{}", size(change.before)), format!("{label}\n{}", size(change.after)))
            }
        }
    }

    fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![self.clone().into_command()] };
        let commit = || publish(&recipe);
        match &self {
            Self::Span(change) => editor.edit_table_span_with_recording(version, change.table, change.edit(), commit)
                .map_err(recipe_error),
            Self::Nested(change) => {
                let found = nested_match(editor, version, change)?;
                editor.replace_nested_cell_match_with_recording(found, change.needle(), &change.after, commit)
                    .map_err(recipe_error)
            }
            Self::Equation(change) => record_equation(editor, version, change, commit),
            Self::NestedSpan(change) => {
                let path = change.path()?;
                editor.edit_nested_table_span_with_recording(version, &path, change.edit(), commit).map_err(recipe_error)
            }
            Self::RectangleFill(change) => editor.set_body_rectangle_fill_with_recording(
                version, change.format(), change.owner(), change.before, change.after, commit,
            ).map_err(recipe_error),
            Self::Picture(change) => editor.resize_inline_picture_with_recording(version, change.owner(), change.after, commit)
                .map_err(recipe_error),
        }
    }
}

pub struct NestedObjectProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    format: DocumentFormat,
    change: NestedObjectChange,
}

impl NestedObjectProposal {
    /// Reviews the request on the current document and on a saved private copy in `format`.
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, format: DocumentFormat, request: NestedObjectRequest<'_>,
    ) -> Result<Self, ReplayError> {
        let change = NestedObjectChange::capture(editor, version, format, &request)?;
        change.preflight(editor, version, format)?;
        Ok(Self { owner: editor.host_identity(), version, format, change })
    }

    pub fn target(&self) -> RecordedTarget {
        self.change.target()
    }

    pub fn label(&self) -> &'static str {
        self.change.label()
    }

    /// The body caret after a nested-table merge or split: the paragraph that anchors the outer table.
    pub fn body_caret(&self) -> Option<crate::TextPosition> {
        match &self.change {
            NestedObjectChange::NestedSpan(change) => Some(crate::TextPosition { paragraph: change.root.anchor, byte: 0 }),
            _ => None,
        }
    }

    /// The first cell of a merge or split, where the caret can stay after the table changes.
    pub fn table_caret(&self) -> Option<crate::CellTextPosition> {
        match &self.change {
            NestedObjectChange::Span(change) => Some(crate::CellTextPosition { paragraph: change.start_cell(), byte: 0 }),
            _ => None,
        }
    }

    pub fn review_text(&self) -> (String, String) {
        self.change.review_text()
    }

    pub fn approve(self) -> ApprovedNestedObjectEdit {
        ApprovedNestedObjectEdit(self)
    }
}

pub struct ApprovedNestedObjectEdit(NestedObjectProposal);

impl ApprovedNestedObjectEdit {
    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        self.0.change.check(editor, version, self.0.format)
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        self.0.change.edit(editor, version)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        self.check(editor, version)?;
        self.0.change.record(editor, version, publish)
    }
}

pub(super) fn valid_command(command: &Command) -> bool {
    NestedObjectChange::from_command(command).is_some_and(|change| change.valid())
}

pub(super) fn exchange_label(command: &Command) -> Option<&'static str> {
    NestedObjectChange::from_command(command).filter(NestedObjectChange::valid).map(|change| change.label())
}

pub(super) fn recorded_target(command: &Command) -> Option<RecordedTarget> {
    NestedObjectChange::from_command(command).map(|change| change.target())
}

/// Replays a stored command in a private copy, such as a reviewed business-form copy.
pub(super) fn apply_command_to_copy(
    command: &Command, editor: &mut Jueony, version: DocumentVersion,
) -> Result<DocumentVersion, ReplayError> {
    let change = NestedObjectChange::from_command(command).ok_or(ReplayError::ChangedTableSpan)?;
    let format = match &change {
        NestedObjectChange::Equation(equation) => equation.format(),
        NestedObjectChange::RectangleFill(fill) => fill.format(),
        _ => DocumentFormat::Hwpx,
    };
    change.apply(editor, version, format)
}

impl DocumentMacro {
    /// The Korean name of a single stored table-span, nested-cell or equation command, when this is one.
    pub fn nested_object_recording_label(&self) -> Option<&'static str> {
        let [command] = self.commands.as_slice() else { return None };
        if !self.variables.is_empty() {
            return None;
        }
        exchange_label(command)
    }

    /// Prepares a fresh approval of the stored command on its recorded target.
    pub fn preview_recorded_nested_object(
        &self, editor: &Jueony, version: DocumentVersion, format: DocumentFormat,
    ) -> Result<NestedObjectProposal, ReplayError> {
        let [command] = self.commands.as_slice() else { return Err(ReplayError::ChangedTableSpan) };
        let stored = NestedObjectChange::from_command(command).ok_or(ReplayError::ChangedTableSpan)?;
        if !self.variables.is_empty() || !stored.valid() {
            return Err(stored.error());
        }
        // Re-read the recorded target and every stored value, then review the edit on a saved copy.
        stored.check(editor, version, format)?;
        stored.preflight(editor, version, format)?;
        Ok(NestedObjectProposal { owner: editor.host_identity(), version, format, change: stored })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CellTextRange, PageLength, ReplaceCellText, TextPosition, open};

    thread_local! {
        /// Why each refused preview in this test was refused, for the "at least one format" message.
        static REFUSALS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn refusals() -> String {
        REFUSALS.with(|list| list.borrow().join("; "))
    }

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    /// Records the request, checks the rollback of a failed publication, one undo step, the stored
    /// schema, a refused second replay and a replay on a separate copy saved and reopened.
    /// Returns `None` when this file format refuses the command before any edit.
    fn record_and_replay(format: DocumentFormat, bytes: &[u8], request: NestedObjectRequest<'_>) -> Option<DocumentMacro> {
        let mut editor = open();
        let version = editor.open_document(bytes).unwrap();
        let pristine = editor.encode_document(version, format).unwrap();
        let proposal = match NestedObjectProposal::preview(&editor, version, format, request) {
            Ok(proposal) => proposal,
            Err(error) => {
                REFUSALS.with(|list| list.borrow_mut().push(format!("{format:?} {request:?}: {error:?}")));
                eprintln!("{format:?}: preview refused: {error:?}");
                assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}: untouched");
                assert_eq!(editor.encode_document(version, format).unwrap(), pristine, "{format:?}: untouched bytes");
                return None;
            }
        };
        let (before, after) = proposal.review_text();
        assert_ne!(before, after, "{format:?}");
        let rejected = proposal.approve().record(&mut editor, version, |_| Err::<(), &str>("publish")).unwrap();
        assert_eq!(rejected, Err("publish"), "{format:?}");
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}: rollback keeps history");
        assert_eq!(editor.encode_document(version, format).unwrap(), pristine, "{format:?}: rollback keeps bytes");

        let mut saved = None;
        let edited = NestedObjectProposal::preview(&editor, version, format, request).unwrap().approve()
            .record(&mut editor, version, |recipe| {
                saved = Some(recipe.clone());
                Ok::<(), ()>(())
            }).unwrap().unwrap();
        let recipe = saved.unwrap();
        assert!(recipe.nested_object_recording_label().is_some(), "{format:?}");
        #[cfg(windows)]
        {
            assert!(recipe.is_valid_recording());
            let nested_span = recipe.nested_object_recording_label().is_some_and(|label| label.starts_with("중첩 표 셀 병합")
                || label.starts_with("중첩 표 셀 나누기"));
            let round_three = matches!(recipe.nested_object_recording_label(), Some("사각형 채우기" | "인라인 그림 크기"));
            assert_eq!(recipe.recording_schema(), if round_three { 43 } else if nested_span { 42 } else { 41 });
            assert!(recipe.manual_exchange_label().is_some());
            let json = serde_json::to_vec(&recipe).unwrap();
            assert_eq!(serde_json::from_slice::<DocumentMacro>(&json).unwrap(), recipe);
        }
        assert!(recipe.preview_recorded_nested_object(&editor, edited, format).is_err(),
            "{format:?}: an already changed target is refused");
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable), "{format:?}: one undo step");
        assert!(recipe.preview_recorded_nested_object(&editor, undone, format).is_ok(),
            "{format:?}: the restored target accepts the recipe again");

        let mut copy = open();
        let source = copy.open_document(bytes).unwrap();
        let stale = recipe.preview_recorded_nested_object(&copy, source, format).unwrap().approve();
        let replayed = recipe.preview_recorded_nested_object(&copy, source, format).unwrap().approve()
            .apply(&mut copy, source).unwrap();
        assert!(stale.apply(&mut copy, replayed).is_err(), "{format:?}: stale approval");
        let reopened = copy.encode_document(replayed, format).unwrap();
        let reopened = copy.open_document(&reopened).unwrap();
        assert!(recipe.preview_recorded_nested_object(&copy, reopened, format).is_err(),
            "{format:?}: the reopened copy keeps the replayed result");
        Some(recipe)
    }

    fn table_fixture(format: DocumentFormat) -> (Vec<u8>, TableAddress) {
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let table = seed.insert_table_with_width(blank, at, 2, 3, PageLength(24000)).unwrap();
        let cell = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
        let version = seed.replace_cell_text(ReplaceCellText {
            version: table.version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "병합 대상",
        }).unwrap().version;
        (seed.encode_document(version, format).unwrap(), table.table)
    }

    #[test]
    fn n038_table_merge_and_split_recipes_record_replay_and_roll_back() {
        let (mut merges, mut splits) = (0, 0);
        for format in FORMATS {
            let (bytes, table) = table_fixture(format);
            let merge = crate::TableSpanEdit::Merge { start: (0, 0), end: (0, 1) };
            let Some(recipe) = record_and_replay(format, &bytes, NestedObjectRequest::TableSpan { table, edit: merge }) else { continue };
            merges += 1;
            assert_eq!(recipe.nested_object_recording_label(), Some("표 셀 병합"));
            assert_eq!(recipe.recorded_extension_target(), Some(RecordedTarget::Table(table)));

            let (staged, staged_version) = recipe.stage(&bytes, &BTreeMap::new()).unwrap();
            let merged = staged.encode_document(staged_version, format).unwrap();
            let split = crate::TableSpanEdit::Split { cell: (0, 0) };
            if let Some(recipe) = record_and_replay(format, &merged, NestedObjectRequest::TableSpan { table, edit: split }) {
                splits += 1;
                assert_eq!(recipe.nested_object_recording_label(), Some("표 셀 나누기"));
            }
            let mut probe = open();
            let version = probe.open_document(&bytes).unwrap();
            let reversed = crate::TableSpanEdit::Merge { start: (0, 1), end: (0, 0) };
            assert!(NestedObjectProposal::preview(&probe, version, format, NestedObjectRequest::TableSpan { table, edit: reversed })
                .is_err(), "{format:?}: a reversed range is refused");
        }
        assert!(merges > 0, "a table merge must be recordable in at least one file format; refused: {}", refusals());
        assert!(splits > 0, "a table split must be recordable in at least one file format; refused: {}", refusals());
    }

    #[test]
    fn n038_nested_cell_text_recipe_records_replays_and_rolls_back() {
        let source = include_bytes!("../tests/fixtures/nested-cell-search.hwpx");
        let mut recorded = 0;
        for format in FORMATS {
            let mut seed = open();
            let version = seed.open_document(source).unwrap();
            let bytes = seed.encode_document(version, format).unwrap();
            let version = seed.open_document(&bytes).unwrap();
            let found = seed.find_nested_cell_text(version, "한").unwrap();
            let first = found.matches.first().expect("fixture has a nested match").clone();
            let address = first.address().clone();
            let range = first.bytes();
            let request = NestedObjectRequest::NestedCellText {
                address: &address, bytes: (range.start, range.end), replacement: "漢",
            };
            let Some(recipe) = record_and_replay(format, &bytes, request) else { continue };
            recorded += 1;
            assert_eq!(recipe.nested_object_recording_label(), Some("중첩 표 셀 문구"));
            assert_eq!(recipe.recorded_extension_target(), Some(RecordedTarget::Paragraph(address.anchor)));
            let empty = NestedObjectRequest::NestedCellText { address: &address, bytes: (range.start, range.start), replacement: "x" };
            assert!(NestedObjectProposal::preview(&seed, version, format, empty).is_err(), "{format:?}: an empty range is refused");
        }
        assert!(recorded > 0, "nested cell text must be recordable in at least one file format; refused: {}", refusals());
    }

    /// Builds the path of the nested table that holds the first nested match of `needle`, and that match's cell.
    #[cfg(windows)]
    fn nested_table_path(
        editor: &Jueony, version: DocumentVersion, needle: &str,
    ) -> Option<(crate::view_preferences::CellTablePath, (u16, u16))> {
        use crate::view_preferences::{CellCoordinate, CellTablePath, NestedTableOwner};
        let found = editor.find_nested_cell_text(version, needle).ok()?;
        let address = found.matches.first()?.address().clone();
        let [outer, inner] = address.path.as_slice() else { return None };
        let owner = NestedTableOwner {
            cell: CellCoordinate { row: outer.row, column: outer.column },
            paragraph: u32::try_from(outer.paragraph).ok()?,
            control: u32::try_from(inner.control).ok()?,
        };
        let root = TableAddress { anchor: address.anchor, control: outer.control };
        Some((CellTablePath::new(root, &[owner]).ok()?, (inner.row, inner.column)))
    }

    #[cfg(windows)]
    #[test]
    fn n038_nested_table_merge_and_split_recipes_record_replay_and_roll_back() {
        use crate::view_preferences::{CellCoordinate, CellViewResolver};
        let fixtures: [(&[u8], &str); 2] = [
            (include_bytes!("../tests/fixtures/g132-nested-span.hwpx"), "왼쪽"),
            (include_bytes!("../tests/fixtures/nested-cell-search.hwpx"), "한"),
        ];
        let (mut merges, mut splits) = (0, 0);
        for (fixture, needle) in fixtures {
            for format in FORMATS {
                let mut seed = open();
                let source = seed.open_document(fixture).unwrap();
                let bytes = seed.encode_document(source, format).unwrap();
                let version = seed.open_document(&bytes).unwrap();
                let Some((path, (row, column))) = nested_table_path(&seed, version, needle) else { continue };
                let edit = {
                    let resolver = seed.cell_view_resolver(version).unwrap();
                    let right = CellCoordinate { row, column: column + 1 };
                    let left = column.checked_sub(1).map(|column| CellCoordinate { row, column });
                    if resolver.contains_cell(&path, right) {
                        crate::TableSpanEdit::Merge { start: (row, column), end: (row, column + 1) }
                    } else if let Some(left) = left.filter(|left| resolver.contains_cell(&path, *left)) {
                        crate::TableSpanEdit::Merge { start: (row, left.column), end: (row, column) }
                    } else {
                        continue;
                    }
                };
                let crate::TableSpanEdit::Merge { start, .. } = edit else { unreachable!() };
                let request = NestedObjectRequest::NestedTableSpan { path: &path, edit };
                let Some(recipe) = record_and_replay(format, &bytes, request) else { continue };
                merges += 1;
                assert_eq!(recipe.nested_object_recording_label(), Some("중첩 표 셀 병합"));
                assert_eq!(recipe.recorded_extension_target(), Some(RecordedTarget::Paragraph(path.root().anchor)));

                // The merged copy changes the nested grid fingerprint, so the merge recipe no longer applies there.
                let (staged, staged_version) = recipe.stage(&bytes, &BTreeMap::new()).unwrap();
                let merged = staged.encode_document(staged_version, format).unwrap();
                let mut probe = open();
                let merged_version = probe.open_document(&merged).unwrap();
                assert!(recipe.preview_recorded_nested_object(&probe, merged_version, format).is_err(), "{format:?}");
                let split = crate::TableSpanEdit::Split { cell: start };
                if let Some(recipe) = record_and_replay(format, &merged, NestedObjectRequest::NestedTableSpan { path: &path, edit: split }) {
                    splits += 1;
                    assert_eq!(recipe.nested_object_recording_label(), Some("중첩 표 셀 나누기"));
                }
            }
        }
        assert!(merges > 0, "a nested-table merge must be recordable in at least one fixture and file format; refused: {}", refusals());
        assert!(splits > 0, "a nested-table split must be recordable in at least one fixture and file format; refused: {}", refusals());
    }

    #[test]
    fn n038_equation_script_recipe_records_replays_and_rolls_back() {
        let source = include_bytes!("../tests/fixtures/equation-inspector.hwpx");
        let mut recorded = 0;
        for format in FORMATS {
            let mut seed = open();
            let version = seed.open_document(source).unwrap();
            let bytes = seed.encode_document(version, format).unwrap();
            let version = seed.open_document(&bytes).unwrap();
            let page = seed.page_layout(version, 0..1).unwrap().pages.remove(0);
            let Some(equation) = page.equations.first() else { panic!("{format:?}: fixture has an equation") };
            // The wrapper keeps the equation box, so the new script must not be wider or taller:
            // swap one digit for another of the same advance instead of appending terms.
            let script = if equation.script.contains('3') {
                equation.script.replacen('3', "2", 1)
            } else if equation.script.contains('2') {
                equation.script.replacen('2', "3", 1)
            } else {
                panic!("{format:?}: the fixture equation has a digit to swap: {:?}", equation.script)
            };
            let request = NestedObjectRequest::Equation { page: 0, owner: equation.owner, script: &script };
            let Some(recipe) = record_and_replay(format, &bytes, request) else { continue };
            recorded += 1;
            assert_eq!(recipe.nested_object_recording_label(), Some("본문 수식 스크립트"));
            let other = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
            assert!(matches!(recipe.preview_recorded_nested_object(&seed, version, other), Err(ReplayError::ChangedEquation)),
                "{format:?}: the other file format needs its own recording");
            let blank = NestedObjectRequest::Equation { page: 0, owner: equation.owner, script: "  " };
            assert!(NestedObjectProposal::preview(&seed, version, format, blank).is_err(), "{format:?}: a blank script is refused");
        }
        if cfg!(windows) {
            assert!(recorded > 0, "an equation script must be recordable in at least one file format; refused: {}", refusals());
        }
    }

    /// NR-23 3차: a plain rectangle's fill is recorded, rolled back on a failed publication,
    /// replayed on a separate copy and kept after a same-format reopen, in both file formats.
    #[test]
    fn n038_rectangle_fill_recipe_records_replays_and_rolls_back() {
        let source = include_bytes!("../tests/fixtures/basic-rectangle.hwpx");
        for format in FORMATS {
            let mut seed = open();
            let version = seed.open_document(source).unwrap();
            let bytes = seed.encode_document(version, format).unwrap();
            let version = seed.open_document(&bytes).unwrap();
            let shape = seed.page_layout(version, 0..1).unwrap().pages[0].basic_rectangle.expect("fixture rectangle");
            let before = seed.body_rectangle_fill(version, shape.owner).unwrap();
            assert_eq!(before, shape.fill, "{format:?}: the model fill is the painted fill");
            let fill = Some(if before == Some([0xFF, 0xF2, 0xCC]) { [0xDD, 0xEB, 0xF7] } else { [0xFF, 0xF2, 0xCC] });
            let request = NestedObjectRequest::RectangleFill { page: 0, owner: shape.owner, fill };
            let recipe = record_and_replay(format, &bytes, request)
                .unwrap_or_else(|| panic!("{format:?}: a plain rectangle fill is recordable; refused: {}", refusals()));
            assert_eq!(recipe.nested_object_recording_label(), Some("사각형 채우기"));
            let other = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
            assert!(matches!(recipe.preview_recorded_nested_object(&seed, version, other), Err(ReplayError::ChangedRectangle)),
                "{format:?}: the other file format needs its own recording");

            let same = NestedObjectRequest::RectangleFill { page: 0, owner: shape.owner, fill: before };
            assert!(NestedObjectProposal::preview(&seed, version, format, same).is_err(), "{format:?}: an unchanged fill is refused");
            let missing = BodyObjectAddress { control: shape.owner.control + 64, ..shape.owner };
            let absent = NestedObjectRequest::RectangleFill { page: 0, owner: missing, fill };
            assert!(NestedObjectProposal::preview(&seed, version, format, absent).is_err(), "{format:?}: a missing rectangle is refused");
            assert_eq!(seed.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}: reviews edit nothing");
        }
    }

    /// A bottom-up 24-bit 2×1 bitmap.
    fn two_by_one_bmp() -> Vec<u8> {
        let mut bytes = b"BM".to_vec();
        bytes.extend_from_slice(&62u32.to_le_bytes());
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend_from_slice(&54u32.to_le_bytes());
        bytes.extend_from_slice(&40u32.to_le_bytes());
        bytes.extend_from_slice(&2i32.to_le_bytes());
        bytes.extend_from_slice(&1i32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&24u16.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&8u32.to_le_bytes());
        bytes.extend_from_slice(&[0; 16]);
        bytes.extend_from_slice(&[255, 64, 8, 184, 12, 7, 0, 0]);
        bytes
    }

    /// NR-23 3차: an inline JPEG or BMP picture's size is recorded, rolled back on a failed
    /// publication, replayed on a separate copy and kept after a reopen, in both file formats.
    #[test]
    fn n038_inline_jpeg_and_bmp_resize_recipes_record_replay_and_roll_back() {
        let jpeg = include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/two-by-one.jpg").to_vec();
        let first = rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 };
        let tiff = include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/two-by-one.tif").to_vec();
        for (picture, extension) in [(jpeg, "jpg"), (two_by_one_bmp(), "bmp"), (tiff, "tif")] {
            let mut seed = rhwp_wrap::new_document(rhwp_wrap::NewDocument::default()).unwrap();
            seed.apply(rhwp_wrap::DocumentEdit::ReplaceText {
                range: rhwp_wrap::TextRange { paragraph: first, bytes: 0..0 },
                replacement: "앞뒤",
            }).unwrap();
            let at = rhwp_wrap::TextPosition { paragraph: first, byte: "앞".len() };
            seed.insert_inline_picture(at, rhwp_wrap::PageLength(1_800), rhwp_wrap::PageLength(1_200), &picture).unwrap();
            for format in FORMATS {
                let stored = match format {
                    DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
                    DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
                };
                let mut editor = open();
                let version = editor.open_document(&seed.encode(stored).unwrap()).unwrap();
                let bytes = editor.encode_document(version, format).unwrap();
                let pictures = editor.body_pictures(version, Paragraph { section: 0, index: 0 }).unwrap();
                let [owner] = pictures.as_slice() else { panic!("{extension} {format:?}: one picture") };
                let owner = *owner;
                let (kind, _, before) = editor.inline_picture(version, owner).unwrap();
                assert_eq!((kind, before), (extension, (PageLength(1_800), PageLength(1_200))), "{format:?}");
                assert_eq!(editor.inline_picture_size(version, owner), Ok(before));

                let size = (PageLength(2_250), PageLength(1_500));
                let request = NestedObjectRequest::InlinePicture { owner, size };
                let recipe = record_and_replay(format, &bytes, request)
                    .unwrap_or_else(|| panic!("{extension} {format:?}: an inline picture resize is recordable; refused: {}", refusals()));
                assert_eq!(recipe.nested_object_recording_label(), Some("인라인 그림 크기"));
                let zero = NestedObjectRequest::InlinePicture { owner, size: (PageLength(0), PageLength(1_500)) };
                assert!(NestedObjectProposal::preview(&editor, version, format, zero).is_err(), "{format:?}: a zero width is refused");
                let same = NestedObjectRequest::InlinePicture { owner, size: before };
                assert!(NestedObjectProposal::preview(&editor, version, format, same).is_err(), "{format:?}: an unchanged size is refused");
            }
        }
    }
}
