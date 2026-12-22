//! 셀 테두리, 셀 테두리/배경, 셀 정렬, 표/셀 속성's 셀 tab, 셀 여백 and 표마당 on a rectangle of
//! cells. Every edit works on a copy of the one table it names (a body table or a table inside a
//! cell), then puts that table and the shapes it added back in one step, so HWP and HWPX documents
//! take the same path and one undo step takes it away.
use ::rhwp::model::control::Control;
use ::rhwp::model::document::Document as EngineModel;
use ::rhwp::model::raw_provenance::record_digest;
use ::rhwp::model::style::{
    Alignment, BREAK_LINE_FLAG, BorderFill, BorderLine, CenterLine, CharShapeMods, DiagonalLine, Fill, FillType, ImageFill, ParaShapeMods,
    SolidFill,
};
use ::rhwp::model::table::{Table, TableZone, VerticalAlign};
use ::rhwp::model::Padding;

use super::cell_fill::TableGradient;
use super::preservation::{copy_section_model, doc_info_can_rebuild, raw_section_can_rebuild};
use super::table_border::KINDS;
use super::table_picture_fill::{MODES, picture_extension};
use super::EngineDocument;
use crate::{BodyParagraph, DocumentFormat, EditDocumentError, NestedTableOwner, TableAddress, TableBorder};

const MAX_PICTURE_BYTES: usize = 10 * 1024 * 1024;
const MIN_CELL: u32 = 200;
const MAX_LENGTH: i16 = 28_346;
/// 면 색 없음 under a 무늬, as Hangul stores it.
const NO_FACE: u32 = 0xFFFF_FFFF;

/// A rectangle of cells, rows and columns inclusive, in a body table or in a table inside a cell
/// (`owners` lead from the body table to it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellsAt {
    pub table: TableAddress,
    pub owners: Vec<NestedTableOwner>,
    pub rows: (u16, u16),
    pub columns: (u16, u16),
}

/// ＼ and ／ diagonals or 중심선 (0 none, 1 가로, 2 세로, 3 both). A diagonal is 0 none, 1 straight,
/// 2 bent, or a fan (부채꼴): the straight line and more lines from its upper corner to where the
/// cells next to a merged cell are divided, 3 below it, 4 beside it, 5 both; 6, 7 and 8 are the
/// same from the lower corner, to the cells above, on the other side and both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CellDiagonal {
    pub back_slash: u8,
    pub slash: u8,
    pub centre: u8,
    pub line: TableBorder,
}

/// 셀 배경.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CellFill {
    None,
    /// 면 색 (none shows only the 무늬) and 무늬 (모양 1 가로줄 … 6 격자, 무늬 색).
    Colour { face: Option<[u8; 3]>, pattern: Option<(u8, [u8; 3])> },
    Gradient(TableGradient),
    /// A PNG or JPEG picture, or the one the cells show already, placed by 채우기 유형.
    Picture { bytes: Option<Vec<u8>>, mode: u8 },
}

/// 셀 테두리/배경. A `None` part stays as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CellLook {
    /// 왼쪽, 오른쪽, 위, 아래, 안쪽 가로, 안쪽 세로.
    pub lines: [Option<TableBorder>; 6],
    pub diagonal: Option<CellDiagonal>,
    pub fill: Option<CellFill>,
    /// 각 셀마다 적용: the four sides go on every cell. Otherwise (하나의 셀처럼 적용) they go around
    /// the rectangle, and a gradation, picture or diagonal runs across all of it.
    pub each: bool,
}

/// 표/셀 속성's 셀 tab. A `None` part stays as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CellSettings {
    /// 너비 of the columns and 높이 of the rows the cells are in, in HWP units.
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// 안 여백 지정: left, right, top, bottom; `Some(None)` follows the table's own.
    pub padding: Option<Option<[i16; 4]>>,
    /// 세로 정렬: 0 위, 1 가운데, 2 아래.
    pub vertical: Option<u8>,
    /// 가로 정렬 of every paragraph: 0 양쪽, 1 왼쪽, 2 오른쪽, 3 가운데, 4 배분, 5 나눔.
    pub horizontal: Option<u8>,
    pub header: Option<bool>,
    pub protect: Option<bool>,
    pub editable_in_form: Option<bool>,
    pub single_line: Option<bool>,
    pub field_name: Option<String>,
}

/// The table's own 안 여백 and 바깥 여백: left, right, top, bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableMargins {
    pub inner: Option<[i16; 4]>,
    pub outer: Option<[i16; 4]>,
}

/// How one part of a 표마당 design looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GalleryPart {
    pub fill: Option<[u8; 3]>,
    pub text: [u8; 3],
    pub bold: bool,
    /// 가운데 정렬 of the part's paragraphs; 양쪽 otherwise.
    pub centred: bool,
}

/// A 표마당 design with what to apply (적용할 서식) and where (적용 대상).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableGallery {
    pub outer: TableBorder,
    pub horizontal: TableBorder,
    pub vertical: TableBorder,
    /// The line between 제목 줄 and the rest, and over 마지막 줄.
    pub divider: TableBorder,
    pub body: GalleryPart,
    /// The fill of every other body row and column.
    pub band_rows: Option<[u8; 3]>,
    pub band_columns: Option<[u8; 3]>,
    pub header: GalleryPart,
    pub last_row: GalleryPart,
    pub first_column: GalleryPart,
    pub last_column: GalleryPart,
    /// 제목 줄, 마지막 줄, 첫째 칸, 마지막 칸; a part left out keeps its cells as they are.
    pub targets: [bool; 4],
    /// 테두리, 글자/문단 모양, 셀 배경, 회색조.
    pub borders: bool,
    pub shapes: bool,
    pub fills: bool,
    pub grey: bool,
}

/// One edit of the cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CellsEdit {
    Look(CellLook),
    /// 셀 음영 비율 증가 (1) and 감소 (-1).
    Shade(i8),
    Settings(CellSettings),
    Margins(TableMargins),
    Gallery(Box<TableGallery>),
    /// 자동으로 나뉜 표의 경계선 설정, or none of its own.
    BreakLine(Option<TableBorder>),
}

/// What the cells look like now; a part the cells do not share is `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CellsState {
    pub look: CellLook,
    /// 너비, 높이 and the settings of the first cell.
    pub size: (u32, u32),
    pub settings: CellSettings,
    /// The 안 여백 stored with the first cell, and the table's own margins.
    pub stored_padding: [i16; 4],
    pub margins: TableMargins,
    pub dimensions: (u16, u16),
    pub break_line: Option<TableBorder>,
    /// Whether [`CellsEdit::BreakLine`] can be kept in this document.
    pub break_line_known: bool,
    /// Whether the rectangle holds more than one cell.
    pub several: bool,
}

type CellPath = Vec<(usize, usize, usize)>;

fn table_in(control: &Control) -> Option<&Table> {
    match control {
        Control::Table(table) => Some(table),
        _ => None,
    }
}

/// The table `at` names, with the cell path the engine reaches it by.
pub(super) fn find_table<'a>(document: &'a EngineModel, at: &CellsAt) -> Option<(CellPath, &'a Table)> {
    let BodyParagraph { section, paragraph } = at.table.anchor;
    let host = document.sections.get(section)?.paragraphs.get(paragraph)?;
    let mut control = at.table.control;
    let mut table = table_in(host.controls.get(control)?)?;
    let mut path = Vec::with_capacity(at.owners.len() + 1);
    for owner in &at.owners {
        if owner.row >= table.row_count || owner.column >= table.col_count {
            return None;
        }
        let index = table.cell_index_at(owner.row, owner.column)?;
        path.push((control, index, owner.paragraph));
        control = owner.control;
        table = table_in(table.cells.get(index)?.paragraphs.get(owner.paragraph)?.controls.get(control)?)?;
    }
    path.push((control, 0, 0));
    Some((path, table))
}

fn table_mut<'a>(document: &'a mut EngineModel, anchor: BodyParagraph, path: &[(usize, usize, usize)]) -> Option<&'a mut Table> {
    let (last, parents) = path.split_last()?;
    let mut controls = &mut document.sections.get_mut(anchor.section)?.paragraphs.get_mut(anchor.paragraph)?.controls;
    for &(control, cell, paragraph) in parents {
        let Control::Table(table) = controls.get_mut(control)? else { return None };
        controls = &mut table.cells.get_mut(cell)?.paragraphs.get_mut(paragraph)?.controls;
    }
    match controls.get_mut(last.0)? {
        Control::Table(table) => Some(table),
        _ => None,
    }
}

/// The cells touching the rectangle, in table order.
pub(super) fn cells_in(table: &Table, at: &CellsAt) -> Vec<usize> {
    let (top, bottom) = (at.rows.0.min(at.rows.1), at.rows.0.max(at.rows.1));
    let (left, right) = (at.columns.0.min(at.columns.1), at.columns.0.max(at.columns.1));
    table.cells.iter().enumerate().filter(|(_, cell)| {
        cell.row <= bottom && cell.row + cell.row_span.max(1) > top && cell.col <= right && cell.col + cell.col_span.max(1) > left
    }).map(|(index, _)| index).collect()
}

/// Rows and columns the cells cover, end exclusive: top, left, bottom, right.
pub(super) fn extent(table: &Table, cells: &[usize]) -> Option<(u16, u16, u16, u16)> {
    let top = cells.iter().map(|&index| table.cells[index].row).min()?;
    let left = cells.iter().map(|&index| table.cells[index].col).min()?;
    let bottom = cells.iter().map(|&index| table.cells[index].row + table.cells[index].row_span.max(1)).max()?;
    let right = cells.iter().map(|&index| table.cells[index].col + table.cells[index].col_span.max(1)).max()?;
    Some((top, left, bottom, right))
}

fn colour([r, g, b]: [u8; 3]) -> u32 {
    u32::from_le_bytes([r, g, b, 0])
}

fn rgb(colour: u32) -> [u8; 3] {
    let [r, g, b, _] = colour.to_le_bytes();
    [r, g, b]
}

fn no_line() -> BorderLine {
    BorderLine { line_type: KINDS[0], width: 0, color: 0 }
}

fn line(wanted: TableBorder) -> Result<BorderLine, EditDocumentError> {
    let kind = *KINDS.get(usize::from(wanted.kind)).ok_or(EditDocumentError::InvalidRange)?;
    if wanted.width > 15 {
        return Err(EditDocumentError::InvalidRange);
    }
    Ok(BorderLine { line_type: kind, width: wanted.width, color: colour(wanted.color) })
}

fn read_line(line: &BorderLine) -> TableBorder {
    let kind = KINDS.iter().position(|kind| *kind == line.line_type).unwrap_or(1) as u8;
    TableBorder { kind, width: line.width, color: rgb(line.color) }
}

/// The border/fill `id` names, or a plain one without lines.
fn border_fill(document: &EngineModel, id: u16) -> BorderFill {
    let stored = id.checked_sub(1).and_then(|id| document.doc_info.border_fills.get(usize::from(id))).cloned();
    let mut fill = stored.unwrap_or_else(|| BorderFill { borders: [no_line(); 4], ..BorderFill::default() });
    fill.raw_data = None;
    fill
}

/// The id of `wanted`, added to the document when no border/fill is the same.
fn keep_border_fill(document: &mut EngineModel, mut wanted: BorderFill) -> Result<u16, EditDocumentError> {
    wanted.raw_data = None;
    let same = document.doc_info.border_fills.iter().position(|fill| {
        fill.attr == wanted.attr && fill.borders == wanted.borders && fill.diagonal == wanted.diagonal && fill.center_line == wanted.center_line
            && fill.fill == wanted.fill && fill.three_d == wanted.three_d
    });
    let index = match same {
        Some(index) => index,
        None => {
            document.doc_info.border_fills.push(wanted);
            document.doc_info.border_fills.len() - 1
        }
    };
    u16::try_from(index + 1).ok().filter(|&id| id < u16::MAX).ok_or(EditDocumentError::UnsupportedContent)
}

const DIAGONAL_BITS: u16 = (0x07 << 2) | (0x07 << 5) | (0x03 << 8) | (1 << 10) | (1 << 11) | (1 << 12) | (1 << 13);

/// The last kind of ＼ and ／ diagonal of [`CellDiagonal`].
const LAST_DIAGONAL: u8 = 8;

/// The bits of a diagonal, as Hangul 2024 saves them (12-21): its lines from `shape` on, the bent
/// line and the fan from the other corner.
fn diagonal_bits(kind: u8, shape: u16, bent: u16, counter: u16) -> u16 {
    let lines = match kind {
        0 => return 0,
        1 | 2 => 0b010,
        3 | 6 => 0b011,
        4 | 7 => 0b110,
        _ => 0b111,
    };
    lines << shape | u16::from(kind == 2) << bent | u16::from(kind >= 6) << counter
}

fn diagonal_kind(lines: u16, bent: bool, counter: bool) -> u8 {
    match lines & 7 {
        // Without its middle line nothing is drawn.
        lines if lines & 0b010 == 0 => 0,
        _ if bent => 2,
        0b010 => 1,
        lines => (match lines {
            0b011 => 3,
            0b110 => 4,
            _ => 5,
        }) + if counter { 3 } else { 0 },
    }
}

fn put_diagonal(fill: &mut BorderFill, wanted: CellDiagonal) -> Result<(), EditDocumentError> {
    if wanted.back_slash > LAST_DIAGONAL || wanted.slash > LAST_DIAGONAL || wanted.centre > 3 {
        return Err(EditDocumentError::InvalidRange);
    }
    line(wanted.line)?;
    fill.attr &= !DIAGONAL_BITS;
    fill.center_line = CenterLine::None;
    // Hangul 2024 (12-22) keeps a solid 0.1 mm black diagonal line in a fill that draws none.
    fill.diagonal = DiagonalLine { diagonal_type: 1, width: 0, color: 0 };
    if (wanted.back_slash, wanted.slash, wanted.centre) == (0, 0, 0) || wanted.line.kind == 0 {
        return Ok(());
    }
    // The engine names 중심선 by the way Hangul 2024 draws them: VERTICAL is the level one.
    fill.center_line = match wanted.centre {
        1 => CenterLine::Vertical,
        2 => CenterLine::Horizontal,
        3 => CenterLine::Cross,
        _ => CenterLine::None,
    };
    if wanted.centre != 0 {
        fill.attr |= fill.center_line.hwp_attr_bits();
    } else {
        fill.attr |= diagonal_bits(wanted.slash, 2, 8, 11) | diagonal_bits(wanted.back_slash, 5, 9, 12);
    }
    fill.diagonal = DiagonalLine { diagonal_type: wanted.line.kind, width: wanted.line.width, color: colour(wanted.line.color) };
    Ok(())
}

fn read_diagonal(fill: &BorderFill) -> CellDiagonal {
    if fill.diagonal.diagonal_type == 0 {
        return CellDiagonal::default();
    }
    let line = TableBorder { kind: fill.diagonal.diagonal_type.min(17), width: fill.diagonal.width.min(15), color: rgb(fill.diagonal.color) };
    let centre = if fill.center_line != CenterLine::None { fill.center_line } else { CenterLine::from_hwp_attr(fill.attr) };
    if centre != CenterLine::None {
        let centre = match centre {
            CenterLine::Vertical => 1,
            CenterLine::Horizontal => 2,
            _ => 3,
        };
        return CellDiagonal { centre, line, ..CellDiagonal::default() };
    }
    // Jueony used to write the bent ＼ in bit 10; Hangul writes it in bit 9.
    let read = CellDiagonal {
        slash: diagonal_kind(fill.attr >> 2, fill.attr & (1 << 8) != 0, fill.attr & (1 << 11) != 0),
        back_slash: diagonal_kind(fill.attr >> 5, fill.attr & (0b11 << 9) != 0, fill.attr & (1 << 12) != 0), centre: 0, line,
    };
    if (read.slash, read.back_slash) == (0, 0) { CellDiagonal::default() } else { read }
}

/// What a fill puts into a border/fill; `picture` is the document picture a new one became.
fn model_fill(wanted: &CellFill, current: &Fill, picture: Option<u16>) -> Result<Fill, EditDocumentError> {
    use EditDocumentError::InvalidRange;
    Ok(match wanted {
        CellFill::None | CellFill::Colour { face: None, pattern: None } => Fill::default(),
        CellFill::Colour { face, pattern } => {
            if pattern.is_some_and(|(kind, _)| !(1..=6).contains(&kind)) {
                return Err(InvalidRange);
            }
            let (pattern_type, pattern_color) = pattern.map_or((-1, 0), |(kind, shade)| (i32::from(kind), colour(shade)));
            let solid = SolidFill { background_color: face.map_or(NO_FACE, colour), pattern_color, pattern_type };
            Fill { fill_type: FillType::Solid, solid: Some(solid), ..Fill::default() }
        }
        CellFill::Gradient(gradient) => {
            if !gradient.valid() {
                return Err(InvalidRange);
            }
            Fill { fill_type: FillType::Gradient, gradient: Some(gradient.model()), ..Fill::default() }
        }
        CellFill::Picture { mode, .. } => {
            let fill_mode = *MODES.get(usize::from(*mode)).ok_or(InvalidRange)?;
            let image = match (picture, &current.image) {
                (Some(id), _) => ImageFill { bin_data_id: id, fill_mode, brightness: 0, contrast: 0, effect: 0 },
                (None, Some(image)) => ImageFill { fill_mode, ..image.clone() },
                (None, None) => return Err(InvalidRange),
            };
            Fill { fill_type: FillType::Image, image: Some(image), ..Fill::default() }
        }
    })
}

/// A fill as the dialogs show it; `None` for one they cannot.
fn read_fill(fill: &Fill) -> Option<CellFill> {
    match &fill.fill_type {
        FillType::None => Some(CellFill::None),
        FillType::Solid => {
            let solid = fill.solid?;
            let face = (solid.background_color >> 24 == 0).then(|| rgb(solid.background_color));
            let pattern = (1..=6).contains(&solid.pattern_type).then(|| (solid.pattern_type as u8, rgb(solid.pattern_color)));
            Some(if face.is_none() && pattern.is_none() { CellFill::None } else { CellFill::Colour { face, pattern } })
        }
        FillType::Gradient => TableGradient::from_model(fill.gradient.as_ref()?).map(CellFill::Gradient),
        FillType::Image => {
            let image = fill.image.as_ref()?;
            let mode = MODES.iter().position(|mode| *mode == image.fill_mode).unwrap_or(5);
            Some(CellFill::Picture { bytes: None, mode: mode as u8 })
        }
    }
}

/// One value every item shares, or `None`.
fn shared<T: PartialEq>(mut items: impl Iterator<Item = T>) -> Option<T> {
    let first = items.next()?;
    items.all(|item| item == first).then_some(first)
}

const LEFT: usize = 0;
const RIGHT: usize = 1;
const TOP: usize = 2;
const BOTTOM: usize = 3;

/// The cells meeting `index` along its side, and whether each meets it along all of its own.
fn neighbours(table: &Table, index: usize, side: usize) -> Vec<(usize, bool)> {
    let cell = &table.cells[index];
    let (top, bottom) = (cell.row, cell.row + cell.row_span.max(1));
    let (left, right) = (cell.col, cell.col + cell.col_span.max(1));
    table.cells.iter().enumerate().filter_map(|(other_index, other)| {
        let (other_top, other_bottom) = (other.row, other.row + other.row_span.max(1));
        let (other_left, other_right) = (other.col, other.col + other.col_span.max(1));
        let meets = match side {
            LEFT => other_right == left,
            RIGHT => other_left == right,
            TOP => other_bottom == top,
            _ => other_top == bottom,
        };
        let (overlaps, inside) = if side == LEFT || side == RIGHT {
            (other_top < bottom && top < other_bottom, top <= other_top && other_bottom <= bottom)
        } else {
            (other_left < right && left < other_right, left <= other_left && other_right <= right)
        };
        (other_index != index && meets && overlaps).then_some((other_index, inside))
    }).collect()
}

/// Puts the lines `choose(cell, side)` names on the cells' sides, and on the sides of the cells
/// they touch, so a shared edge reads the same from both cells.
fn put_lines(
    table: &Table, fills: &mut [BorderFill], cells: &[usize], choose: &dyn Fn(usize, usize) -> Option<BorderLine>,
) {
    for side in [LEFT, TOP, RIGHT, BOTTOM] {
        let opposite = side ^ 1;
        for &index in cells {
            let Some(wanted) = choose(index, side) else { continue };
            fills[index].borders[side] = wanted;
            for (other, inside) in neighbours(table, index, side) {
                // A longer neighbour changes only when every cell along that edge asks for this line.
                let whole = inside || neighbours(table, other, opposite).iter()
                    .all(|(along, _)| cells.contains(along) && choose(*along, side) == Some(wanted));
                if whole {
                    fills[other].borders[opposite] = wanted;
                }
            }
        }
    }
}

/// Writes the changed border/fills back as ids.
fn store_fills(document: &mut EngineModel, table: &mut Table, before: &[BorderFill], after: Vec<BorderFill>) -> Result<(), EditDocumentError> {
    for (index, (old, new)) in before.iter().zip(after).enumerate() {
        if *old != new {
            table.cells[index].border_fill_id = keep_border_fill(document, new)?;
        }
    }
    Ok(())
}

fn zone_is_empty(zone: &BorderFill) -> bool {
    zone.fill == Fill::default() && zone.borders.iter().all(|side| side.line_type == KINDS[0]) && read_diagonal(zone) == CellDiagonal::default()
}

fn edit_look(document: &mut EngineModel, table: &mut Table, cells: &[usize], look: &CellLook, picture: Option<u16>) -> Result<(), EditDocumentError> {
    use EditDocumentError::InvalidRange;
    let (top, left, bottom, right) = extent(table, cells).ok_or(InvalidRange)?;
    let mut lines = [None; 6];
    for (slot, wanted) in lines.iter_mut().zip(look.lines) {
        *slot = wanted.map(line).transpose()?;
    }
    let before: Vec<BorderFill> = table.cells.iter().map(|cell| border_fill(document, cell.border_fill_id)).collect();
    let mut after = before.clone();
    put_lines(table, &mut after, cells, &|index, side| {
        if look.each {
            return lines[side];
        }
        let cell = &table.cells[index];
        match side {
            LEFT if cell.col > left => lines[5],
            RIGHT if cell.col + cell.col_span.max(1) < right => lines[5],
            TOP if cell.row > top => lines[4],
            BOTTOM if cell.row + cell.row_span.max(1) < bottom => lines[4],
            side => lines[side],
        }
    });
    // 하나의 셀처럼 적용 lays what cannot be cut into cells over the rectangle as one zone, as
    // Hangul does; plain colours look the same cell by cell.
    let across = !look.each && cells.len() > 1;
    let zone_fill = look.fill.as_ref().filter(|fill| across && matches!(fill, CellFill::Gradient(_) | CellFill::Picture { .. }));
    let zone_diagonal = look.diagonal.filter(|diagonal| across && *diagonal != CellDiagonal::default());
    let exact = |zone: &TableZone| (zone.start_row, zone.start_col, zone.end_row + 1, zone.end_col + 1) == (top, left, bottom, right);
    let mut own = table.zones.iter().find(|zone| exact(zone)).map(|zone| border_fill(document, zone.border_fill_id));
    for &index in cells {
        if let Some(fill) = &look.fill {
            let shown = if before[index].fill.image.is_some() { &before[index].fill } else { own.as_ref().map_or(&before[index].fill, |zone| &zone.fill) };
            after[index].fill = if zone_fill.is_some() { Fill::default() } else { model_fill(fill, shown, picture)? };
        }
        if let Some(diagonal) = look.diagonal {
            put_diagonal(&mut after[index], if zone_diagonal.is_some() { CellDiagonal::default() } else { diagonal })?;
        }
    }
    store_fills(document, table, &before, after)?;

    // Zones the rectangle covers give way to what replaces them; the cells carry the lines.
    let lined = lines.iter().any(Option::is_some);
    let covered = |zone: &TableZone| zone.start_row >= top && zone.end_row < bottom && zone.start_col >= left && zone.end_col < right;
    let mut zones = Vec::with_capacity(table.zones.len() + 1);
    for mut zone in std::mem::take(&mut table.zones) {
        if exact(&zone) {
            continue;
        }
        if covered(&zone) {
            let mut kept = border_fill(document, zone.border_fill_id);
            if look.fill.is_some() {
                kept.fill = Fill::default();
            }
            if look.diagonal.is_some() {
                put_diagonal(&mut kept, CellDiagonal::default())?;
            }
            if lined {
                kept.borders = [no_line(); 4];
            }
            if zone_is_empty(&kept) {
                continue;
            }
            zone.border_fill_id = keep_border_fill(document, kept)?;
        }
        zones.push(zone);
    }
    if own.is_none() && (zone_fill.is_some() || zone_diagonal.is_some()) {
        own = Some(border_fill(document, 0));
    }
    if let Some(mut zone) = own {
        if look.fill.is_some() {
            let held = before[cells[0]].fill.clone();
            let shown = if zone.fill.image.is_some() { zone.fill.clone() } else { held };
            zone.fill = zone_fill.map_or(Ok(Fill::default()), |fill| model_fill(fill, &shown, picture))?;
        }
        if look.diagonal.is_some() {
            put_diagonal(&mut zone, zone_diagonal.unwrap_or_default())?;
        }
        if lined {
            zone.borders = [no_line(); 4];
        }
        if !zone_is_empty(&zone) {
            let border_fill_id = keep_border_fill(document, zone)?;
            zones.push(TableZone { start_row: top, start_col: left, end_row: bottom - 1, end_col: right - 1, border_fill_id });
        }
    }
    table.zones = zones;
    Ok(())
}

/// 셀 음영: 면 색 moves 5 % of white towards black (비율 증가) or white (비율 감소).
/// Hangul 2024 (12-22) gives white #F2F2F2, #E5E5E5 and #D8D8D8 after one, two and three steps,
/// #7F7F7F after ten, and #E5E5E5 again one step back from the third: 255 × (1 − 5 % × level),
/// rounded down.
fn shaded(face: [u8; 3], step: i8) -> [u8; 3] {
    face.map(|part| {
        let level = ((255.0 - f64::from(part)) / 12.75).round() as i32;
        let level = (level + i32::from(step)).clamp(0, 20);
        (255 * (20 - level) / 20) as u8
    })
}

fn edit_shade(document: &mut EngineModel, table: &mut Table, cells: &[usize], step: i8) -> Result<(), EditDocumentError> {
    for &index in cells {
        let mut fill = border_fill(document, table.cells[index].border_fill_id);
        let (face, pattern) = match read_fill(&fill.fill) {
            Some(CellFill::None) if step > 0 => ([255; 3], None),
            Some(CellFill::Colour { face, pattern }) => (face.unwrap_or([255; 3]), pattern),
            _ => continue,
        };
        let face = shaded(face, step);
        // A colour lightened to white with no 무늬 is 음영 없음 again.
        let wanted = if step < 0 && face == [255; 3] && pattern.is_none() { CellFill::None } else { CellFill::Colour { face: Some(face), pattern } };
        fill.fill = model_fill(&wanted, &fill.fill, None)?;
        table.cells[index].border_fill_id = keep_border_fill(document, fill)?;
    }
    Ok(())
}

fn align_paragraphs(document: &mut EngineModel, table: &mut Table, index: usize, alignment: Alignment) {
    // Hangul 2024 (12-22): 왼쪽·가운데·오른쪽 정렬 also clear attr1 bit 7, the 한글 줄 나눔
    // 기준 Hangul saves as breakNonLatinWord BREAK_WORD, as the paragraph alignment commands do.
    let korean = matches!(alignment, Alignment::Left | Alignment::Center | Alignment::Right).then_some(0);
    for paragraph in &mut table.cells[index].paragraphs {
        let current = document.doc_info.para_shapes.get(usize::from(paragraph.para_shape_id))
            .map(|shape| (shape.alignment, (shape.attr1 >> 7) & 1));
        if current.is_none_or(|(now, bit)| now != alignment || korean.is_some_and(|wanted| bit != wanted)) {
            let mods = ParaShapeMods { alignment: Some(alignment), korean_break_unit: korean.map(|bit| bit as u8), ..ParaShapeMods::default() };
            paragraph.para_shape_id = document.find_or_create_para_shape(paragraph.para_shape_id, &mods);
        }
    }
}

fn alignment(code: u8) -> Option<Alignment> {
    [Alignment::Justify, Alignment::Left, Alignment::Right, Alignment::Center, Alignment::Distribute, Alignment::Split]
        .get(usize::from(code)).copied()
}

fn valid_lengths(lengths: [i16; 4]) -> bool {
    lengths.iter().all(|length| (0..=MAX_LENGTH).contains(length))
}

/// Sets 너비 of the columns and 높이 of the rows the cells are in, with every cell across them.
/// Returns whether any width changed.
fn edit_size(table: &mut Table, cells: &[usize], width: Option<u32>, height: Option<u32>) -> Result<bool, EditDocumentError> {
    use EditDocumentError::InvalidRange;
    if [width, height].into_iter().flatten().any(|length| !(MIN_CELL..=200_000).contains(&length)) {
        return Err(InvalidRange);
    }
    let mut column_change = vec![0_i64; usize::from(table.col_count)];
    let mut row_change = vec![0_i64; usize::from(table.row_count)];
    for &index in cells {
        let cell = &table.cells[index];
        // A merged cell gives its last column or row the difference.
        let column = usize::from(cell.col + cell.col_span.max(1) - 1);
        let row = usize::from(cell.row + cell.row_span.max(1) - 1);
        if let (Some(width), Some(change)) = (width, column_change.get_mut(column)) {
            if cell.col_span <= 1 || *change == 0 {
                *change = i64::from(width) - i64::from(cell.width);
            }
        }
        if let (Some(height), Some(change)) = (height, row_change.get_mut(row)) {
            if cell.row_span <= 1 || *change == 0 {
                *change = i64::from(height) - i64::from(cell.height);
            }
        }
    }
    for cell in &mut table.cells {
        let columns = usize::from(cell.col)..usize::from(cell.col + cell.col_span.max(1)).min(column_change.len());
        let rows = usize::from(cell.row)..usize::from(cell.row + cell.row_span.max(1)).min(row_change.len());
        let wide = i64::from(cell.width) + column_change.get(columns).map_or(0, |change| change.iter().sum::<i64>());
        let tall = i64::from(cell.height) + row_change.get(rows).map_or(0, |change| change.iter().sum::<i64>());
        cell.width = u32::try_from(wide).ok().filter(|&width| width >= MIN_CELL || width == cell.width).ok_or(InvalidRange)?;
        cell.height = u32::try_from(tall).ok().filter(|&height| height >= MIN_CELL || height == cell.height).ok_or(InvalidRange)?;
    }
    let total = |length: u32, change: &[i64]| {
        u32::try_from(i64::from(length) + change.iter().sum::<i64>()).map_err(|_| InvalidRange)
    };
    table.common.width = total(table.common.width, &column_change)?;
    table.common.height = total(table.common.height, &row_change)?;
    let (stored_width, stored_height) = (table.common.width.to_le_bytes(), table.common.height.to_le_bytes());
    if let Some(bytes) = table.raw_ctrl_data.get_mut(12..20) {
        bytes[..4].copy_from_slice(&stored_width);
        bytes[4..].copy_from_slice(&stored_height);
    }
    Ok(column_change.iter().any(|&change| change != 0))
}

/// Returns the cells whose lines break again.
fn edit_settings(document: &mut EngineModel, table: &mut Table, cells: &[usize], settings: &CellSettings) -> Result<Vec<usize>, EditDocumentError> {
    use EditDocumentError::InvalidRange;
    let mut reflow: Vec<usize> = Vec::new();
    if (settings.width.is_some() || settings.height.is_some()) && edit_size(table, cells, settings.width, settings.height)? {
        reflow.extend(0..table.cells.len());
    }
    let horizontal = settings.horizontal.map(|code| alignment(code).ok_or(InvalidRange)).transpose()?;
    let inner = [table.padding.left, table.padding.right];
    for &index in cells {
        let cell = &mut table.cells[index];
        if let Some(padding) = settings.padding {
            let [left, right] = padding.map_or(inner, |[left, right, ..]| [left, right]);
            if padding.is_some_and(|padding| !valid_lengths(padding)) || i64::from(left) + i64::from(right) >= i64::from(cell.width) {
                return Err(InvalidRange);
            }
            if let Some([left, right, top, bottom]) = padding {
                cell.padding = Padding { left, right, top, bottom };
            }
            cell.set_apply_inner_margin(padding.is_some());
            reflow.push(index);
        }
        if let Some(vertical) = settings.vertical {
            cell.vertical_align = match vertical {
                0 => VerticalAlign::Top,
                1 => VerticalAlign::Center,
                2 => VerticalAlign::Bottom,
                _ => return Err(InvalidRange),
            };
        }
        if let Some(header) = settings.header {
            cell.set_header(header);
        }
        if let Some(protect) = settings.protect {
            cell.set_cell_protect(protect);
        }
        if let Some(editable) = settings.editable_in_form {
            cell.set_editable_in_form(editable);
        }
        if let Some(single) = settings.single_line {
            if single != (cell.line_wrap == 1) {
                cell.line_wrap = u8::from(single);
                reflow.push(index);
            }
        }
        if let Some(name) = &settings.field_name {
            if name.chars().any(char::is_control) || name.encode_utf16().count() > 255 {
                return Err(InvalidRange);
            }
            cell.field_name = (!name.is_empty()).then(|| name.clone());
        }
        if let Some(alignment) = horizontal {
            align_paragraphs(document, table, index, alignment);
        }
    }
    reflow.sort_unstable();
    reflow.dedup();
    Ok(reflow)
}

fn edit_margins(table: &mut Table, margins: TableMargins) -> Result<Vec<usize>, EditDocumentError> {
    let mut reflow = Vec::new();
    if let Some(inner) = margins.inner {
        let [left, right, top, bottom] = inner;
        let room = i64::from(left) + i64::from(right);
        if !valid_lengths(inner) || table.cells.iter().any(|cell| !cell.apply_inner_margin && room >= i64::from(cell.width)) {
            return Err(EditDocumentError::InvalidRange);
        }
        table.padding = Padding { left, right, top, bottom };
        reflow.extend((0..table.cells.len()).filter(|&index| !table.cells[index].apply_inner_margin));
    }
    if let Some(outer) = margins.outer {
        let [left, right, top, bottom] = outer;
        if !valid_lengths(outer) {
            return Err(EditDocumentError::InvalidRange);
        }
        table.outer_margin_left = left;
        table.outer_margin_right = right;
        table.outer_margin_top = top;
        table.outer_margin_bottom = bottom;
        table.common.margin = Padding { left, right, top, bottom };
        if let Some(bytes) = table.raw_ctrl_data.get_mut(24..32) {
            for (slot, length) in bytes.chunks_exact_mut(2).zip(outer) {
                slot.copy_from_slice(&length.to_le_bytes());
            }
        }
    }
    Ok(reflow)
}

/// 회색조: the grey as bright as the colour.
fn greyed([r, g, b]: [u8; 3]) -> [u8; 3] {
    [((u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000) as u8; 3]
}

fn edit_gallery(document: &mut EngineModel, table: &mut Table, gallery: &TableGallery) -> Result<Vec<usize>, EditDocumentError> {
    let tint = |colour: [u8; 3]| if gallery.grey { greyed(colour) } else { colour };
    let pen = |wanted: TableBorder| line(TableBorder { color: tint(wanted.color), ..wanted });
    let (outer, horizontal, vertical, divider) = (pen(gallery.outer)?, pen(gallery.horizontal)?, pen(gallery.vertical)?, pen(gallery.divider)?);
    let (rows, columns) = (table.row_count, table.col_count);
    // The title rows are the ones made of 제목 셀 at the top, or the first row without any.
    let headers = (0..rows).take_while(|&row| {
        table.cells.iter().any(|cell| cell.is_header && cell.row <= row && row < cell.row + cell.row_span.max(1))
    }).count().max(1) as u16;
    let parts: Vec<Option<GalleryPart>> = table.cells.iter().map(|cell| {
        let choose = |target: usize, part: GalleryPart| gallery.targets[target].then_some(part);
        if cell.row < headers {
            choose(0, gallery.header)
        } else if cell.row + cell.row_span.max(1) >= rows {
            choose(1, gallery.last_row)
        } else if cell.col == 0 {
            choose(2, gallery.first_column)
        } else if cell.col + cell.col_span.max(1) >= columns {
            choose(3, gallery.last_column)
        } else {
            let mut body = gallery.body;
            if (cell.row - headers) % 2 == 0 {
                body.fill = gallery.band_rows.or(body.fill);
            }
            if cell.col % 2 == 0 {
                body.fill = gallery.band_columns.or(body.fill);
            }
            Some(body)
        }
    }).collect();
    let chosen: Vec<usize> = (0..parts.len()).filter(|&index| parts[index].is_some()).collect();
    let before: Vec<BorderFill> = table.cells.iter().map(|cell| border_fill(document, cell.border_fill_id)).collect();
    let mut after = before.clone();
    if gallery.borders {
        put_lines(table, &mut after, &chosen, &|index, side| {
            let cell = &table.cells[index];
            let (bottom, right) = (cell.row + cell.row_span.max(1), cell.col + cell.col_span.max(1));
            let level = |edge: u16| match edge {
                0 => outer,
                edge if edge >= rows => outer,
                edge if edge == headers || edge + 1 == rows => divider,
                _ => horizontal,
            };
            Some(match side {
                LEFT if cell.col == 0 => outer,
                RIGHT if right >= columns => outer,
                LEFT | RIGHT => vertical,
                TOP => level(cell.row),
                _ => level(bottom),
            })
        });
    }
    if gallery.fills {
        for &index in &chosen {
            if let Some(part) = parts[index] {
                let wanted = part.fill.map_or(CellFill::None, |face| CellFill::Colour { face: Some(tint(face)), pattern: None });
                after[index].fill = model_fill(&wanted, &before[index].fill, None)?;
            }
        }
    }
    store_fills(document, table, &before, after)?;
    let mut reflow = Vec::new();
    if gallery.shapes {
        for &index in &chosen {
            let Some(part) = parts[index] else { continue };
            align_paragraphs(document, table, index, if part.centred { Alignment::Center } else { Alignment::Justify });
            let mods = CharShapeMods { bold: Some(part.bold), text_color: Some(colour(tint(part.text))), ..CharShapeMods::default() };
            for paragraph in &mut table.cells[index].paragraphs {
                for run in &mut paragraph.char_shapes {
                    run.char_shape_id = document.find_or_create_char_shape(run.char_shape_id, &mods);
                }
            }
            reflow.push(index);
        }
    }
    Ok(reflow)
}

fn edit_break_line(document: &mut EngineModel, table: &mut Table, wanted: Option<TableBorder>) -> Result<(), EditDocumentError> {
    let mut fill = border_fill(document, table.border_fill_id);
    match wanted {
        Some(wanted) => {
            line(wanted)?;
            fill.attr |= BREAK_LINE_FLAG;
            fill.diagonal = DiagonalLine { diagonal_type: wanted.kind, width: wanted.width, color: colour(wanted.color) };
        }
        None => fill.attr &= !BREAK_LINE_FLAG,
    }
    table.border_fill_id = keep_border_fill(document, fill)?;
    Ok(())
}

/// How many border/fills, paragraph shapes and character shapes the document has.
fn shape_counts(document: &EngineModel) -> [usize; 3] {
    let info = &document.doc_info;
    [info.border_fills.len(), info.para_shapes.len(), info.char_shapes.len()]
}

impl EngineDocument {
    /// What the cells at `at` look like and how they are set.
    pub(crate) fn cells_state(&self, at: &CellsAt) -> Result<CellsState, EditDocumentError> {
        use EditDocumentError::InvalidRange;
        let document = self.core.document();
        let (_, table) = find_table(document, at).ok_or(InvalidRange)?;
        let cells = cells_in(table, at);
        let (top, left, bottom, right) = extent(table, &cells).ok_or(InvalidRange)?;
        let fills: Vec<BorderFill> = cells.iter().map(|&index| border_fill(document, table.cells[index].border_fill_id)).collect();
        let side = |side: usize, inner: bool| {
            shared(cells.iter().zip(&fills).filter(|(index, _)| {
                let cell = &table.cells[**index];
                let outer = match side {
                    LEFT => cell.col == left,
                    RIGHT => cell.col + cell.col_span.max(1) == right,
                    TOP => cell.row == top,
                    _ => cell.row + cell.row_span.max(1) == bottom,
                };
                outer != inner
            }).map(|(_, fill)| read_line(&fill.borders[side])))
        };
        let zone = table.zones.iter().find(|zone| (zone.start_row, zone.start_col, zone.end_row + 1, zone.end_col + 1) == (top, left, bottom, right))
            .map(|zone| border_fill(document, zone.border_fill_id));
        let zone_fill = zone.as_ref().and_then(|zone| read_fill(&zone.fill)).filter(|fill| *fill != CellFill::None);
        let zone_diagonal = zone.as_ref().map(read_diagonal).filter(|diagonal| *diagonal != CellDiagonal::default());
        let look = CellLook {
            lines: [side(LEFT, false), side(RIGHT, false), side(TOP, false), side(BOTTOM, false), side(TOP, true), side(LEFT, true)],
            diagonal: zone_diagonal.or_else(|| shared(fills.iter().map(read_diagonal))),
            fill: zone_fill.or_else(|| shared(fills.iter().map(|fill| read_fill(&fill.fill))).flatten()),
            each: false,
        };
        let first = &table.cells[*cells.first().ok_or(InvalidRange)?];
        let padding = [first.padding.left, first.padding.right, first.padding.top, first.padding.bottom];
        let own = border_fill(document, table.border_fill_id);
        let shape = first.paragraphs.first().and_then(|paragraph| document.doc_info.para_shapes.get(usize::from(paragraph.para_shape_id)));
        let horizontal = shape.and_then(|shape| (0..6).find(|&code| alignment(code) == Some(shape.alignment)));
        let vertical = match first.vertical_align {
            VerticalAlign::Top => 0,
            VerticalAlign::Center => 1,
            VerticalAlign::Bottom => 2,
        };
        Ok(CellsState {
            look,
            size: (first.width, first.height),
            settings: CellSettings {
                width: None,
                height: None,
                padding: Some(first.apply_inner_margin.then_some(padding)),
                vertical: Some(vertical),
                horizontal,
                header: Some(first.is_header),
                protect: Some(first.cell_protect()),
                editable_in_form: Some(first.editable_in_form()),
                single_line: Some(first.line_wrap == 1),
                field_name: Some(first.field_name.clone().unwrap_or_default()),
            },
            stored_padding: padding,
            margins: TableMargins {
                inner: Some([table.padding.left, table.padding.right, table.padding.top, table.padding.bottom]),
                outer: Some([table.outer_margin_left, table.outer_margin_right, table.outer_margin_top, table.outer_margin_bottom]),
            },
            dimensions: (table.row_count, table.col_count),
            break_line: (own.attr & BREAK_LINE_FLAG != 0).then(|| TableBorder {
                kind: own.diagonal.diagonal_type.min(17), width: own.diagonal.width.min(15), color: rgb(own.diagonal.color),
            }),
            break_line_known: self.opened_format != Some(DocumentFormat::Hwp),
            several: cells.len() > 1,
        })
    }

    /// Applies one edit to the cells at `at`; false when nothing changed.
    pub(crate) fn edit_cells(&mut self, at: &CellsAt, edit: &CellsEdit) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let anchor = at.table.anchor;
        let document = self.core.document();
        let (path, table) = find_table(document, at).ok_or(InvalidRange)?;
        if table.common.locked {
            return Err(UnsupportedContent);
        }
        if matches!(edit, CellsEdit::BreakLine(Some(_))) && self.opened_format == Some(DocumentFormat::Hwp) {
            return Err(UnsupportedContent);
        }
        let section = &document.sections[anchor.section];
        if !raw_section_can_rebuild(section, &copy_section_model(section)) {
            return Err(UnsupportedContent);
        }
        let picture = match edit {
            CellsEdit::Look(CellLook { fill: Some(CellFill::Picture { bytes: Some(bytes), .. }), .. }) => {
                if bytes.len() > MAX_PICTURE_BYTES {
                    return Err(InvalidRange);
                }
                Some((bytes.clone(), picture_extension(bytes).ok_or(InvalidRange)?))
            }
            _ => None,
        };
        let rebuildable = doc_info_can_rebuild(document);
        if picture.is_some() && !rebuildable {
            return Err(UnsupportedContent);
        }
        self.atomic_edit(|core| {
            let picture = match picture {
                Some((bytes, extension)) => {
                    let registered = core.register_page_background_image_native(&bytes, extension).map_err(|_| UnsupportedContent)?;
                    let response: serde_json::Value = serde_json::from_str(&registered).map_err(|_| EditFailed)?;
                    Some(response["binDataId"].as_u64().and_then(|id| u16::try_from(id).ok()).filter(|id| *id != 0).ok_or(EditFailed)?)
                }
                None => None,
            };
            let document = core.document();
            let (_, live) = find_table(document, at).ok_or(InvalidRange)?;
            let before = record_digest(live);
            let mut table = live.clone();
            // Only the shapes are needed beside the table, so the body is left out of the copy.
            let mut plan = EngineModel { doc_info: document.doc_info.clone(), ..EngineModel::default() };
            let kept = shape_counts(&plan);
            let cells = cells_in(&table, at);
            if cells.is_empty() {
                return Err(InvalidRange);
            }
            let reflow = match edit {
                CellsEdit::Look(look) => edit_look(&mut plan, &mut table, &cells, look, picture).map(|()| Vec::new())?,
                CellsEdit::Shade(step) => edit_shade(&mut plan, &mut table, &cells, *step).map(|()| Vec::new())?,
                CellsEdit::Settings(settings) => edit_settings(&mut plan, &mut table, &cells, settings)?,
                CellsEdit::Margins(margins) => {
                    let reflow = edit_margins(&mut table, *margins)?;
                    // A table as tall as its drawn rows stays so: Hangul 2024 (12-23) stores the new
                    // height when 안 여백 makes the rows taller (3846 becomes 5124 for 1 and 1.5 mm).
                    let section = at.table.anchor.section;
                    let drawn = |table: &Table| core.measure_table_rows_native(section, table).map(|rows| rows.iter().sum::<u32>());
                    if margins.inner.is_some() && drawn(live) == Some(live.common.height) {
                        if let Some(height) = drawn(&table) {
                            table.common.height = height;
                            super::table_shape::store_common(&mut table);
                            if table.raw_ctrl_seal.is_some() {
                                table.raw_ctrl_seal = Some(record_digest(&table.common));
                            }
                        }
                    }
                    reflow
                }
                CellsEdit::Gallery(gallery) => edit_gallery(&mut plan, &mut table, gallery)?,
                CellsEdit::BreakLine(wanted) => edit_break_line(&mut plan, &mut table, *wanted).map(|()| Vec::new())?,
            };
            if record_digest(&table) == before {
                return Ok(false);
            }
            if table.raw_ctrl_seal.is_some() {
                table.raw_ctrl_seal = Some(record_digest(&table.common));
            }
            let added = shape_counts(&plan) != kept;
            if added && !rebuildable {
                return Err(UnsupportedContent);
            }
            let document = core.document_mut();
            if added {
                document.doc_info = plan.doc_info;
                document.doc_info.raw_stream_dirty = true;
            }
            *table_mut(document, anchor, &path).ok_or(EditFailed)? = table;
            let section = &mut document.sections[anchor.section];
            section.raw_stream = None;
            section.raw_provenance = None;
            core.refresh_cells_native(anchor.section, anchor.paragraph, &path, &reflow).map_err(|_| EditFailed)?;
            Ok(true)
        })
    }
}

impl EngineDocument {
    /// Applies edits one after another as one change: when one cannot be applied none of them stays.
    /// False when nothing changed.
    pub(crate) fn edit_cells_together(&mut self, at: &CellsAt, edits: &[CellsEdit]) -> Result<bool, EditDocumentError> {
        if let [edit] = edits {
            return self.edit_cells(at, edit);
        }
        let checkpoint = self.checkpoint().map_err(|_| EditDocumentError::EditFailed)?;
        let result = edits.iter().try_fold(false, |changed, edit| self.edit_cells(at, edit).map(|now| changed | now));
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(EditDocumentError::RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        result
    }
}

#[cfg(test)]
mod diagonal_tests {
    use super::{BorderFill, CellDiagonal, LAST_DIAGONAL, put_diagonal, read_diagonal};
    use crate::TableBorder;

    /// The `attr` words are Hangul 2024's own for the same lines (12-21).
    #[test]
    fn every_diagonal_is_kept_in_hanguls_bits() {
        let line = TableBorder { kind: 1, width: 6, color: [255, 0, 0] };
        let attr = |back_slash: u8, slash: u8| {
            let wanted = CellDiagonal { back_slash, slash, centre: 0, line };
            let mut fill = BorderFill::default();
            put_diagonal(&mut fill, wanted).unwrap();
            assert_eq!(read_diagonal(&fill), wanted);
            fill.attr
        };
        assert_eq!([attr(0, 2), attr(5, 0), attr(0, 5), attr(8, 0), attr(0, 8)], [0x108, 0xe0, 0x1c, 0x10e0, 0x81c]);
        assert_eq!([attr(4, 0), attr(6, 0), attr(7, 0), attr(0, 3), attr(2, 0)], [0xc0, 0x1060, 0x10c0, 0x0c, 0x240]);
        for back_slash in 0..=LAST_DIAGONAL {
            for slash in 0..=LAST_DIAGONAL {
                if (back_slash, slash) != (0, 0) {
                    attr(back_slash, slash);
                }
            }
        }
        let wrong = CellDiagonal { back_slash: LAST_DIAGONAL + 1, slash: 0, centre: 0, line };
        assert!(put_diagonal(&mut BorderFill::default(), wrong).is_err());
    }
}
