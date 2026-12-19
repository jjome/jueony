//! The clipboard calls of the wrapper: copied pieces, and the edits that put them in or take them out.

use super::*;
use crate::clip_model::{ClipContent, ClipEdit, ClipPiece, ClipPlace, ClipRead, ClipSource, ClipSpot, ClipTable};

fn engine_steps(path: &[crate::CellPathStep]) -> Vec<rhwp_wrap::CellPathStep> {
    path.iter().map(|step| rhwp_wrap::CellPathStep {
        control: step.control, row: step.row, column: step.column, paragraph: step.paragraph,
    }).collect()
}

fn engine_spot(spot: &ClipSpot) -> rhwp_wrap::ClipSpot {
    rhwp_wrap::ClipSpot { anchor: body_paragraph(spot.anchor), path: engine_steps(&spot.path), byte: spot.byte }
}

fn app_spot(spot: rhwp_wrap::ClipSpot) -> ClipSpot {
    let path = spot.path.into_iter().map(|step| crate::CellPathStep {
        control: step.control, row: step.row, column: step.column, paragraph: step.paragraph,
    }).collect();
    ClipSpot { anchor: app_paragraph(spot.anchor), path, byte: spot.byte }
}

fn engine_clip_table(table: &ClipTable) -> rhwp_wrap::ClipTable {
    rhwp_wrap::ClipTable { anchor: body_paragraph(table.anchor), path: engine_steps(&table.path), control: table.control }
}

fn engine_source(source: &ClipSource) -> rhwp_wrap::ClipSource {
    match source {
        ClipSource::Text { start, end } => rhwp_wrap::ClipSource::Text { start: engine_spot(start), end: engine_spot(end) },
        ClipSource::Cells { table, rows, columns } => {
            rhwp_wrap::ClipSource::Cells { table: engine_clip_table(table), rows: *rows, columns: *columns }
        }
        ClipSource::Objects(objects) => rhwp_wrap::ClipSource::Objects(objects.iter().map(|object| engine_body_object(*object)).collect()),
        ClipSource::Page(page) => rhwp_wrap::ClipSource::Page(*page),
    }
}

fn engine_place(place: &ClipPlace) -> rhwp_wrap::ClipPlace {
    match place {
        ClipPlace::Text { start, end } => rhwp_wrap::ClipPlace::Text { start: engine_spot(start), end: engine_spot(end) },
        ClipPlace::Cells { table, row, column, content_only } => rhwp_wrap::ClipPlace::Cells {
            table: engine_clip_table(table), row: *row, column: *column, content_only: *content_only,
        },
        ClipPlace::Page(page) => rhwp_wrap::ClipPlace::Page(*page),
    }
}

pub(super) fn read(document: &Document, read: ClipRead<'_>) -> Result<ClipPiece, DocumentError> {
    match read {
        ClipRead::Piece(source) => {
            let rhwp_wrap::ClipPiece { document, html, rtf, text, picture } =
                document.clip_piece(&engine_source(source)).map_err(edit_error)?;
            Ok(ClipPiece { document, html, rtf, text, picture })
        }
        ClipRead::Shapes { at, cell } => {
            let document = document.clip_shape_sample(&engine_spot(at), cell).map_err(edit_error)?;
            Ok(ClipPiece { document, ..ClipPiece::default() })
        }
    }
}

pub(super) fn edit(document: &mut Document, edit: ClipEdit<'_>) -> Result<Option<ClipSpot>, DocumentError> {
    match edit {
        ClipEdit::Paste { content, place } => {
            let content = match content {
                ClipContent::Piece(bytes) => rhwp_wrap::ClipContent::Piece(bytes),
                ClipContent::Document(bytes) => rhwp_wrap::ClipContent::Document(bytes),
                ClipContent::Html(html) => rhwp_wrap::ClipContent::Html(html),
            };
            document.clip_paste(content, &engine_place(place)).map(|spot| Some(app_spot(spot))).map_err(edit_error)
        }
        ClipEdit::Delete(source) => document.clip_delete(&engine_source(source)).map(|spot| Some(app_spot(spot))).map_err(edit_error),
        ClipEdit::Format { start, end, format } => {
            let crate::clip_model::SpanFormat {
                bold, italic, underline, strike, script, size, fonts, color, shade, metrics, alignment,
                margin_left, margin_right, indent, spacing_before, spacing_after, percent_line_spacing,
            } = *format;
            let format = rhwp_wrap::SpanFormat {
                bold, italic, underline, strike, size, fonts, color, shade,
                script: script.map(|script| (script == crate::BodyScript::Superscript, script == crate::BodyScript::Subscript)),
                ratios: metrics.map(|metrics| metrics.ratios),
                spacings: metrics.map(|metrics| metrics.spacings),
                relative_sizes: metrics.map(|metrics| metrics.relative_sizes),
                offsets: metrics.map(|metrics| metrics.offsets),
                alignment: alignment.map(engine_paragraph_alignment),
                margin_left, margin_right, indent, spacing_before, spacing_after, percent_line_spacing,
            };
            document.clip_format(&engine_spot(start), &engine_spot(end), &format).map(|()| None).map_err(edit_error)
        }
        ClipEdit::Shapes { sample, parts, target } => {
            let parts = rhwp_wrap::ShapeCopyParts {
                characters: parts.characters, paragraphs: parts.paragraphs, character_style: parts.character_style,
                paragraph_style: parts.paragraph_style, cell_properties: parts.cell_properties,
                cell_borders: parts.cell_borders, cell_fill: parts.cell_fill,
            };
            document.clip_apply_shapes(sample, parts, &engine_source(target)).map(|_| None).map_err(edit_error)
        }
    }
}
