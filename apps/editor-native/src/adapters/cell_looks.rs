//! The cell and caption edits' values, shared with the engine wrapper as they are, and the calls
//! that carry them there.
use super::{Document, edit_error, engine_body_object, engine_table};
use crate::cell_looks::CellsRange;
use crate::contracts::DocumentError;
use crate::model::{BodyObjectAddress, TableGradient};

pub use rhwp_wrap::{
    CaptionEdit, CaptionPlace, CellDiagonal, CellFill, CellLook, CellSettings, CellsEdit, CellsState, GalleryPart, TableBorder, TableGallery,
    TableMargins,
};

impl From<rhwp_wrap::TableGradient> for TableGradient {
    fn from(gradient: rhwp_wrap::TableGradient) -> Self {
        Self {
            start: gradient.start, end: gradient.end, kind: gradient.kind, angle: gradient.angle, center_x: gradient.center_x,
            center_y: gradient.center_y, blur: gradient.blur, blur_center: gradient.blur_center,
        }
    }
}

impl From<TableGradient> for rhwp_wrap::TableGradient {
    fn from(gradient: TableGradient) -> Self {
        Self {
            start: gradient.start, end: gradient.end, kind: gradient.kind, angle: gradient.angle, center_x: gradient.center_x,
            center_y: gradient.center_y, blur: gradient.blur, blur_center: gradient.blur_center,
        }
    }
}

fn engine_cells(at: &CellsRange) -> rhwp_wrap::CellsAt {
    rhwp_wrap::CellsAt {
        table: engine_table(at.table),
        owners: at.owners.iter().map(|owner| rhwp_wrap::NestedTableOwner {
            row: owner.row, column: owner.column, paragraph: owner.paragraph, control: owner.control,
        }).collect(),
        rows: at.rows,
        columns: at.columns,
    }
}

pub(super) fn cells_text(document: &Document, at: &CellsRange) -> Result<Vec<Vec<String>>, DocumentError> {
    document.cells_text(&engine_cells(at)).map_err(edit_error)
}

pub(super) fn cells_state(document: &Document, at: &CellsRange) -> Result<CellsState, DocumentError> {
    document.cells_state(&engine_cells(at)).map_err(edit_error)
}

pub(super) fn edit_cells(document: &mut Document, at: &CellsRange, edits: &[CellsEdit]) -> Result<bool, DocumentError> {
    document.edit_cells(&engine_cells(at), edits).map_err(edit_error)
}

pub(super) fn caption_state(document: &Document, owner: BodyObjectAddress) -> Result<Option<(CaptionPlace, Vec<String>)>, DocumentError> {
    let owner = engine_body_object(owner);
    let Some(place) = document.caption_place(owner).map_err(edit_error)? else { return Ok(None) };
    document.caption_lines(owner).map(|lines| Some((place, lines))).map_err(edit_error)
}

pub(super) fn edit_caption(document: &mut Document, owner: BodyObjectAddress, edit: &CaptionEdit) -> Result<bool, DocumentError> {
    document.edit_caption(engine_body_object(owner), edit).map_err(edit_error)
}
