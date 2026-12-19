//! 글자 방향 through the engine wrapper.

use super::{app_position, body_paragraph, edit_error, engine_body_object, engine_nested_cell, engine_position};
use crate::contracts::DocumentError;
use crate::{TextDirection, TextDirectionTarget, TextPosition};
use rhwp_wrap::{Document, SectionDirectionScope};

fn engine(direction: TextDirection) -> rhwp_wrap::TextDirection {
    match direction {
        TextDirection::Horizontal => rhwp_wrap::TextDirection::Horizontal,
        TextDirection::RotatedLatin => rhwp_wrap::TextDirection::RotatedLatin,
        TextDirection::UprightLatin => rhwp_wrap::TextDirection::UprightLatin,
    }
}

fn app(direction: rhwp_wrap::TextDirection) -> TextDirection {
    match direction {
        rhwp_wrap::TextDirection::Horizontal => TextDirection::Horizontal,
        rhwp_wrap::TextDirection::RotatedLatin => TextDirection::RotatedLatin,
        rhwp_wrap::TextDirection::UprightLatin => TextDirection::UprightLatin,
    }
}

/// The body paragraph a text box hangs from and the way to it through tables.
fn text_box_path(target: &TextDirectionTarget) -> Option<(rhwp_wrap::BodyParagraph, Vec<(usize, usize, usize)>)> {
    match target {
        TextDirectionTarget::TextBox(owner) => {
            let owner = engine_body_object(*owner);
            Some((owner.anchor, vec![(owner.control, 0, 0)]))
        }
        TextDirectionTarget::CellTextBox(owner) => Some((
            body_paragraph(owner.table.anchor),
            vec![(owner.table.control, owner.cell, owner.paragraph), (owner.control, 0, 0)],
        )),
        _ => None,
    }
}

pub(super) fn read(document: &Document, target: &TextDirectionTarget) -> Result<(TextDirection, bool), DocumentError> {
    let section = |section| document.section_text_direction(section)
        .map(|(direction, headers)| (app(direction), headers)).ok_or(DocumentError::InvalidRange);
    if let Some((anchor, path)) = text_box_path(target) {
        return document.text_box_text_direction(anchor, &path).map(|direction| (app(direction), false)).map_err(edit_error);
    }
    match target {
        TextDirectionTarget::Sections(first, _) => section(*first),
        TextDirectionTarget::Document => section(0),
        TextDirectionTarget::NewSection(at) | TextDirectionTarget::SelectedText(at, _) => section(at.paragraph.section),
        TextDirectionTarget::Cells(cells) => {
            let first = cells.first().ok_or(DocumentError::InvalidRange)?;
            document.cell_text_direction(&engine_nested_cell(first)).map(|direction| (app(direction), false)).map_err(edit_error)
        }
        TextDirectionTarget::TextBox(_) | TextDirectionTarget::CellTextBox(_) => Err(DocumentError::InvalidRange),
    }
}

pub(super) fn write(
    document: &mut Document, target: &TextDirectionTarget, direction: TextDirection, vertical_headers: bool,
) -> Result<(bool, Option<TextPosition>), DocumentError> {
    let direction = engine(direction);
    if let Some((anchor, path)) = text_box_path(target) {
        return document.set_text_box_text_direction(anchor, &path, direction).map(|changed| (changed, None)).map_err(edit_error);
    }
    let scope = match target {
        TextDirectionTarget::Sections(first, last) => SectionDirectionScope::Sections(*first, *last),
        TextDirectionTarget::Document => SectionDirectionScope::Document,
        TextDirectionTarget::NewSection(at) => SectionDirectionScope::NewSection(engine_position(*at)),
        TextDirectionTarget::SelectedText(start, end) => {
            SectionDirectionScope::SelectedText(engine_position(*start), engine_position(*end))
        }
        TextDirectionTarget::Cells(cells) => {
            let cells: Vec<_> = cells.iter().map(engine_nested_cell).collect();
            return document.set_cells_text_direction(&cells, direction).map(|changed| (changed, None)).map_err(edit_error);
        }
        TextDirectionTarget::TextBox(_) | TextDirectionTarget::CellTextBox(_) => return Err(DocumentError::InvalidRange),
    };
    document.set_sections_text_direction(scope, direction, vertical_headers)
        .map(|(changed, caret)| (changed, caret.map(app_position))).map_err(edit_error)
}
