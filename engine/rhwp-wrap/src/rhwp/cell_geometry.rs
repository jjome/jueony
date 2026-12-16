use ::rhwp::DocumentCore;

use super::sources::{supports_cell_paragraph_source, supports_cell_source, supports_ruby_cell_paragraph, supports_table_sources};
use super::{body_paragraph, body_table, cell_fields, parse_body_caret_rect, resolve_typing_cell_paragraph,
    scalar_json_field, EngineDocument, ResolvedCellParagraph};
use crate::{BodyParagraph, CaretRect, CellGeometryError, CellParagraph, CellTextPosition,
    EditDocumentError, Page, Rect, TableCellRegion};

impl EngineDocument {
    pub(crate) fn cell_caret_rect(&self, position: CellTextPosition) -> Result<CaretRect, CellGeometryError> {
        let address = position.paragraph;
        let cell = ordinary_cell_paragraph(&self.core, address)?;
        let offset = cell.paragraph.text.get(..position.byte)
            .ok_or(CellGeometryError::InvalidPosition)?.chars().count();
        // A 글자 겹치기 takes one caret position of the core's, as in the body.
        let offset = offset + super::char_overlap::overlaps_through(cell.paragraph, offset);
        let anchor = address.table.anchor;
        let unavailable = CellGeometryError::GeometryUnavailable;
        let encoded = self.core.get_cursor_rect_in_cell_native(
            anchor.section, anchor.paragraph, address.table.control, cell.index, address.paragraph, offset,
        ).map_err(|_| unavailable)?;
        let caret = parse_cell_caret(&encoded).ok_or(unavailable)?;
        let page = self.cell_geometry_page(caret.page_index).map_err(|_| unavailable)?;
        let matching = page.table_cells.iter().filter(|region| {
            region.table == address.table && region.row == address.row && region.column == address.column
                && caret_in_region(caret, region.bounds)
        }).count();
        if matching != 1 {
            return Err(unavailable);
        }
        Ok(caret)
    }

    pub(crate) fn hit_test_cell(&self, page_index: u32, x: f64, y: f64) -> Result<Option<CellTextPosition>, CellGeometryError> {
        if page_index >= self.core.page_count() {
            return Err(CellGeometryError::PageOutOfRange);
        }
        if !x.is_finite() || !y.is_finite() {
            return Err(CellGeometryError::InvalidPoint);
        }
        let page = self.cell_geometry_page(page_index)?;
        let mut regions = page.table_cells.iter().filter(|region| contains_point(region.bounds, x, y));
        let Some(region) = regions.next() else { return Ok(None) };
        if regions.next().is_some() {
            return Ok(None);
        }
        let address = region_address(region);
        if let Err(error) = ordinary_cell_paragraph(&self.core, address) {
            return match error {
                CellGeometryError::UnsupportedContent => Ok(None),
                error => Err(error),
            };
        }
        let unavailable = CellGeometryError::GeometryUnavailable;
        let encoded = self.core.hit_test_native(page_index, x, y).map_err(|_| unavailable)?;
        let Some(hit) = parse_direct_cell_hit(&encoded) else { return Ok(None) };
        // The hit names the paragraph of the cell it landed in.
        let address = CellParagraph { paragraph: hit.paragraph, ..address };
        let cell = match ordinary_cell_paragraph(&self.core, address) {
            Ok(cell) => cell,
            Err(CellGeometryError::UnsupportedContent | CellGeometryError::ParagraphNotFound) => return Ok(None),
            Err(error) => return Err(error),
        };
        if hit.anchor != address.table.anchor || hit.control != address.table.control || hit.cell != cell.index
            || hit.paragraph != address.paragraph || hit.caret.page_index != page_index
            || !caret_in_region(hit.caret, region.bounds)
        {
            return Ok(None);
        }
        let text = &cell.paragraph.text;
        let mut scalar = super::char_overlap::text_scalar(cell.paragraph, hit.scalar).min(text.chars().count());
        // The caret has no place inside a 상호 참조 or another field it steps over (Hangul 2024,
        // 12-17): a click there goes to its nearer edge.
        if let Some(span) = cell_fields::field_spans(cell.paragraph).unwrap_or_default().into_iter()
            .find(|span| span.whole() && span.start < scalar && scalar < span.end)
        {
            scalar = if scalar - span.start <= span.end - scalar { span.start } else { span.end };
        }
        let byte = text.char_indices().map(|(byte, _)| byte).chain([text.len()]).nth(scalar).ok_or(unavailable)?;
        Ok(Some(CellTextPosition { paragraph: address, byte }))
    }

    fn cell_geometry_page(&self, page: u32) -> Result<Page, CellGeometryError> {
        if page >= self.core.page_count() {
            return Err(CellGeometryError::PageOutOfRange);
        }
        self.project_page(page, false).map_err(|_| CellGeometryError::GeometryUnavailable)
    }
}

/// A complete direct cell can own focus on its source page. A repeated
/// heading can be drawn again without creating a second editable owner.
pub(super) fn is_direct_cell_owner_on_page(
    core: &DocumentCore, table: crate::TableAddress, model: &::rhwp::model::table::Table,
    index: usize, page: u32,
) -> bool {
    let Some(cell) = model.cells.get(index) else { return false };
    if !is_repeating_heading(model, cell) {
        return true;
    }
    core.get_cursor_rect_in_cell_native(
        table.anchor.section, table.anchor.paragraph, table.control, index, 0, 0,
    ).ok().and_then(|encoded| parse_cell_caret(&encoded)).is_some_and(|caret| caret.page_index == page)
}

pub(super) fn is_repeating_heading(model: &::rhwp::model::table::Table, cell: &::rhwp::model::table::Cell) -> bool {
    model.repeat_header && cell.is_header && model.leading_header_rows().contains(&usize::from(cell.row))
}

fn ordinary_cell_paragraph(core: &DocumentCore, target: CellParagraph) -> Result<ResolvedCellParagraph<'_>, CellGeometryError> {
    let missing = CellGeometryError::ParagraphNotFound;
    let unsupported = CellGeometryError::UnsupportedContent;
    let host = body_paragraph(core, target.table.anchor).ok_or(missing)?;
    let model = body_table(core, target.table).ok_or(missing)?;
    if !supports_table_sources(host) || model.common.locked {
        return Err(unsupported);
    }
    let resolved = resolve_typing_cell_paragraph(core, target).map_err(|error| match error {
        EditDocumentError::ParagraphNotFound => missing,
        _ => unsupported,
    })?;
    // A cell of several paragraphs takes the caret in each, as in Hangul (12-16), when every one
    // of them is text (with 덧말, or with fields such as a 상호 참조, 12-17); a cell that also
    // holds a table or other object keeps its block selection.
    let text_paragraph = |paragraph| supports_cell_paragraph_source(paragraph) || supports_ruby_cell_paragraph(paragraph)
        || cell_fields::is_field_paragraph(paragraph);
    if !supports_cell_source(resolved.cell) || !resolved.cell.paragraphs.iter().all(text_paragraph) {
        return Err(unsupported);
    }
    Ok(resolved)
}

fn region_address(region: &TableCellRegion) -> CellParagraph {
    CellParagraph { table: region.table, row: region.row, column: region.column, paragraph: 0 }
}

fn contains_point(bounds: Rect, x: f64, y: f64) -> bool {
    x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
}

pub(super) fn caret_in_region(caret: CaretRect, bounds: Rect) -> bool {
    // The native response rounds each coordinate independently to 0.1 DIP.
    let tolerance = 0.11;
    caret.x >= bounds.x - tolerance && caret.x <= bounds.x + bounds.width + tolerance
        && caret.y >= bounds.y - tolerance && caret.y + caret.height <= bounds.y + bounds.height + tolerance
}

pub(super) fn parse_cell_caret(encoded: &str) -> Option<CaretRect> {
    // The cell query may attach its native clamp bounds to the four caret
    // fields. Expose only the caret and fail on a native overflow signal.
    let Some((caret, tail)) = encoded.trim().split_once(",\"cellBounds\":{") else {
        return parse_body_caret_rect(encoded);
    };
    let (bounds, tail) = tail.split_once("},")?;
    let mut bounds = bounds.split(',');
    let x: f64 = scalar_json_field(bounds.next()?, "\"x\"")?;
    let y: f64 = scalar_json_field(bounds.next()?, "\"y\"")?;
    let width: f64 = scalar_json_field(bounds.next()?, "\"w\"")?;
    let height: f64 = scalar_json_field(bounds.next()?, "\"h\"")?;
    if bounds.next().is_some() || ![x, y, width, height].into_iter().all(f64::is_finite)
        || width <= 0.0 || height <= 0.0 || tail.trim() != "\"cellOverflowed\":false}"
    {
        return None;
    }
    parse_body_caret_rect(&format!("{caret}}}"))
}

struct DirectCellHit {
    anchor: BodyParagraph,
    control: usize,
    cell: usize,
    paragraph: usize,
    scalar: usize,
    caret: CaretRect,
}

fn parse_direct_cell_hit(encoded: &str) -> Option<DirectCellHit> {
    let mut fields = encoded.trim().strip_prefix('{')?.strip_suffix('}')?.splitn(8, ',');
    let section = scalar_json_field(fields.next()?, "\"sectionIndex\"")?;
    let _: usize = scalar_json_field(fields.next()?, "\"paragraphIndex\"")?;
    let scalar = scalar_json_field(fields.next()?, "\"charOffset\"")?;
    let parent = scalar_json_field(fields.next()?, "\"parentParaIndex\"")?;
    let control = scalar_json_field(fields.next()?, "\"controlIndex\"")?;
    let cell = scalar_json_field(fields.next()?, "\"cellIndex\"")?;
    let paragraph = scalar_json_field(fields.next()?, "\"cellParaIndex\"")?;
    let (path, caret) = fields.next()?.split_once("],")?;
    let (key, path) = path.split_once(':')?;
    if key.trim() != "\"cellPath\"" {
        return None;
    }
    let mut path = path.trim().strip_prefix("[{")?.strip_suffix('}')?.split(',');
    let path_control: usize = scalar_json_field(path.next()?, "\"controlIndex\"")?;
    let path_cell: usize = scalar_json_field(path.next()?, "\"cellIndex\"")?;
    let path_paragraph: usize = scalar_json_field(path.next()?, "\"cellParaIndex\"")?;
    if path.next().is_some() || (control, cell, paragraph) != (path_control, path_cell, path_paragraph) {
        return None;
    }
    let (key, caret) = caret.split_once(':')?;
    if key.trim() != "\"cursorRect\"" {
        return None;
    }
    let caret = parse_body_caret_rect(caret)?;
    Some(DirectCellHit { anchor: BodyParagraph { section, paragraph: parent }, control, cell, paragraph, scalar, caret })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument, PageRange};

    #[test]
    fn merged_and_protected_cells_do_not_expose_text_geometry() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        document.inner.core.create_table_native(0, 0, 0, 3, 3).unwrap();
        let control = document.tables_in_paragraph(anchor).unwrap()[0].control;
        let core = &mut document.inner.core;
        core.insert_text_in_cell_native(0, 0, control, 2, 0, 0, "보호").unwrap();
        core.set_cell_properties_native(0, 0, control, 2, r#"{"cellProtect":true}"#).unwrap();
        core.insert_text_in_cell_native(0, 0, control, 4, 0, 0, "두문단").unwrap();
        core.split_paragraph_in_cell_native(0, 0, control, 4, 0, 1, None).unwrap();
        core.merge_table_cells_native(0, 0, control, 0, 0, 0, 1).unwrap();

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = document.encode(format).unwrap();
            let opened = open_document(&bytes).unwrap();
            let before = opened.encode(format).unwrap();
            let table = opened.tables_in_paragraph(anchor).unwrap()[0];
            let page = &opened.layout(PageRange(0..1)).unwrap().pages[0];
            // The cell of two text paragraphs takes the caret in each since 12-16, as in Hangul.
            for paragraph in [0, 1] {
                let two = CellParagraph { table, row: 1, column: 1, paragraph };
                assert!(opened.cell_caret_rect(CellTextPosition { paragraph: two, byte: 0 }).is_ok(), "{format:?}");
            }
            for (row, column) in [(0, 0), (0, 1), (0, 2)] {
                let paragraph = CellParagraph { table, row, column, paragraph: 0 };
                assert_eq!(opened.cell_caret_rect(CellTextPosition { paragraph, byte: 0 }),
                    Err(CellGeometryError::UnsupportedContent));
                let region = page.table_cells.iter().find(|region| region_address(region) == paragraph);
                if column < 2 && row == 0 {
                    assert!(region.is_none());
                    continue;
                }
                let bounds = region.unwrap().bounds;
                assert_eq!(opened.hit_test_cell(0, bounds.x + bounds.width / 2.0,
                    bounds.y + bounds.height / 2.0), Ok(None));
            }
            assert_eq!(opened.encode(format).unwrap(), before);
        }
    }
}
