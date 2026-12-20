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
        // A 글자 겹치기 takes one caret position of the core's, as in the body. A 각주/미주 mark takes
        // none in a cell: the caret at its text scalar is drawn in front of it.
        let offset = offset + super::char_overlap::overlaps_through(cell.paragraph, offset);
        let anchor = address.table.anchor;
        let unavailable = CellGeometryError::GeometryUnavailable;
        let encoded = self.core.get_cursor_rect_in_cell_native(
            anchor.section, anchor.paragraph, address.table.control, cell.index, address.paragraph, offset,
        ).map_err(|_| unavailable)?;
        let caret = parse_cell_caret(&encoded).ok_or(unavailable)?;
        let page = self.cell_geometry_page(caret.page_index).map_err(|_| unavailable)?;
        let matching = page.table_cells.iter().chain(&page.merged_cells).filter(|region| {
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
        let mut regions = page.table_cells.iter().chain(&page.merged_cells).filter(|region| contains_point(region.bounds, x, y));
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
    let (right, bottom) = caret.end();
    caret.x >= bounds.x - tolerance && right <= bounds.x + bounds.width + tolerance
        && caret.y >= bounds.y - tolerance && bottom <= bounds.y + bounds.height + tolerance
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
    // On a 누름틀's prompt the core names the field before the caret.
    let caret = match caret.strip_prefix("\"isField\":true,") {
        Some(field) => &field[field.find("\"cursorRect\"")?..],
        None => caret,
    };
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
    fn merged_cells_take_the_caret_and_protected_cells_expose_no_geometry() {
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
            // The merged cell takes the caret as any cell since 12-17 (Hangul 2024), named by its
            // first row and column; the place it covers is no cell of its own.
            let merged = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            let caret = opened.cell_caret_rect(CellTextPosition { paragraph: merged, byte: 0 }).unwrap();
            let region = page.merged_cells.iter().find(|region| region_address(region) == merged).unwrap().bounds;
            assert!(caret_in_region(caret, region), "{format:?}");
            assert_eq!(opened.hit_test_cell(0, region.x + region.width / 2.0, region.y + region.height / 2.0),
                Ok(Some(CellTextPosition { paragraph: merged, byte: 0 })), "{format:?}");
            for (row, column) in [(0, 1), (0, 2)] {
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

    fn merged_table(end: (u16, u16)) -> (crate::Document, CellParagraph) {
        let mut document = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = document.insert_table_with_width(crate::TextPosition { paragraph: body, byte: 0 }, 2, 3, crate::PageLength(41954))
            .unwrap().table;
        document.merge_table_cells(table, (0, 0), end).unwrap();
        (document, CellParagraph { table, row: 0, column: 0, paragraph: 0 })
    }

    /// Hangul 2024 (12-17): a merged cell, over columns or over rows, takes the caret, typing,
    /// 글자 겹치기, 덧말 and fields as any cell: the caret is drawn on each side of a control and
    /// a click inside the cell lands on its text.
    #[test]
    fn a_merged_cell_takes_the_caret_around_its_controls() {
        use crate::{CellTextRange, StoryParagraph};
        for (end, label) in [((0, 1), "columns"), ((1, 0), "rows")] {
            let (mut document, cell) = merged_table(end);
            let at = |byte| CellTextPosition { paragraph: cell, byte };
            let typed = document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "앞뒤").unwrap();
            assert_eq!(typed.caret, at("앞뒤".len()), "{label}");
            assert!(document.cell_paragraph_text(CellParagraph { row: end.0, column: end.1, ..cell }).is_err(), "{label}");
            // 글자 겹치기 after 앞: the caret has two places at it, typing goes after it there.
            let ka = "앞".len();
            let story = StoryParagraph::Cell(cell);
            assert_eq!(document.insert_story_char_overlap(story, ka..ka, "12", 1, -3, false), Ok(ka), "{label}");
            assert_eq!(document.cell_paragraph_text(cell), Ok("앞뒤"), "{label}");
            let drawn = document.cell_caret_rect(at(ka)).unwrap();
            let (before, after) = document.char_overlap_caret_sides(drawn).unwrap_or_else(|| panic!("{label}"));
            assert!(after.x > before.x + 5.0, "{label}: {before:?} {after:?}");
            let region = document.layout(PageRange(0..1)).unwrap().pages[0].merged_cells[0].bounds;
            assert!(caret_in_region(before, region) && caret_in_region(after, region), "{label}");
            // A click on the overlap's right half lands after it.
            let hit = document.hit_test_cell(0, after.x - 1.0, after.y + after.height / 2.0).unwrap();
            assert_eq!(hit, Some(at(ka)), "{label}");
            assert_eq!(document.replace_cell_text(CellTextRange { paragraph: cell, bytes: ka..ka }, "X").unwrap().caret, at(ka + 1), "{label}");
            assert_eq!(document.type_before_story_char_overlap(story, ka, "Y"), Ok(ka + 1), "{label}");
            assert_eq!(document.cell_paragraph_text(cell), Ok("앞YX뒤"), "{label}");
            assert_eq!(document.story_char_overlaps(story).iter().map(|(byte, _)| *byte).collect::<Vec<_>>(), [ka + 1], "{label}");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let opened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(opened.cell_paragraph_text(cell), Ok("앞YX뒤"), "{label} {format:?}");
                assert!(opened.cell_caret_rect(at(ka + 1)).is_ok(), "{label} {format:?}");
            }
            // A 덧말 between 앞 and 뒤 of another merged cell: two caret sides too.
            let (mut document, cell) = merged_table(end);
            document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "앞뒤").unwrap();
            let after_ruby = document.insert_cell_ruby(CellTextRange { paragraph: cell, bytes: ka..ka }, "漢字", "한자", false, 0).unwrap();
            assert_eq!(after_ruby, at(ka), "{label}");
            let (before, after) = document.cell_ruby_caret_sides(after_ruby).unwrap_or_else(|| panic!("{label}"));
            assert!(after.x > before.x + 5.0, "{label}: {before:?} {after:?}");
            assert_eq!(document.type_before_cell_ruby(at(ka), "Q"), Ok(at(ka + 1)), "{label}");
            assert_eq!(document.cell_paragraph_text(cell), Ok("앞Q뒤"), "{label}");
            assert_eq!(document.cell_rubies(cell).iter().map(|ruby| ruby.at).collect::<Vec<_>>(), [at(ka + 1)], "{label}");
        }
    }

    /// A field in a merged cell (12-17): typing goes around a 상호 참조, never into it, and
    /// BackSpace behind it takes it whole.
    #[test]
    fn a_merged_cell_takes_typing_around_a_field() {
        use crate::{CellTextRange, StoryParagraph};
        let (mut document, cell) = merged_table((1, 1));
        let at = |byte| CellTextPosition { paragraph: cell, byte };
        document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "가나").unwrap();
        let ka = "가".len();
        let target = document.cross_reference_targets().into_iter().find(|item| item.kind == 0).expect("the table").target;
        assert_eq!(document.insert_story_cross_reference(StoryParagraph::Cell(cell), ka, 0, 1, &target, "12", false, 0), Ok(ka + 2));
        assert_eq!(document.cell_paragraph_text(cell), Ok("가12나"));
        assert_eq!(document.cell_fields(cell).unwrap().len(), 1);
        for byte in [0, ka, ka + 2, ka + 2 + ka] {
            assert!(document.cell_caret_rect(at(byte)).is_ok(), "{byte}");
        }
        assert_eq!(document.replace_cell_text(CellTextRange { paragraph: cell, bytes: ka + 2..ka + 2 }, "Y").unwrap().caret, at(ka + 3));
        assert!(document.replace_cell_text(CellTextRange { paragraph: cell, bytes: ka + 1..ka + 1 }, "Z").is_err());
        assert_eq!(document.delete_cell_field(at(ka + 2), true), Ok(at(ka)));
        assert_eq!(document.cell_paragraph_text(cell), Ok("가Y나"));
    }

    /// A merged cell of a table split over pages takes the caret on the page where it is drawn.
    #[test]
    fn a_merged_cell_on_a_later_page_of_a_split_table_takes_the_caret() {
        use crate::CellTextRange;
        let mut document = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = document.insert_table_with_width(crate::TextPosition { paragraph: body, byte: 0 }, 60, 2, crate::PageLength(41954))
            .unwrap().table;
        document.inner.core.merge_table_cells_native(0, 0, table.control, 55, 0, 56, 1).unwrap();
        let cell = CellParagraph { table, row: 55, column: 0, paragraph: 0 };
        document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "합친칸").unwrap();
        let caret = document.cell_caret_rect(CellTextPosition { paragraph: cell, byte: "합".len() }).unwrap();
        assert!(caret.page_index > 0, "{caret:?}");
        let page = caret.page_index;
        let layout = document.layout(PageRange(page..page + 1)).unwrap();
        let region = layout.pages[0].merged_cells.iter().find(|region| region_address(region) == cell).expect("drawn there").bounds;
        assert!(caret_in_region(caret, region));
        let hit = document.hit_test_cell(page, region.x + region.width - 2.0, caret.y + caret.height / 2.0).unwrap();
        assert_eq!(hit, Some(CellTextPosition { paragraph: cell, byte: "합친칸".len() }));
    }

    /// A merged cell of a table inside a table cell takes typing, 글자 겹치기 and the view's
    /// caret as any nested cell (12-17).
    #[test]
    fn a_merged_cell_of_a_nested_table_takes_the_caret_and_typing() {
        use crate::{CellPathStep, CellViewPosition, NestedCellAddress, NestedTableOwner};
        let mut document = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = document.insert_table_with_width(crate::TextPosition { paragraph: body, byte: 0 }, 1, 2, crate::PageLength(41954))
            .unwrap().table;
        let first = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let nested = document.insert_table_in_cell(CellTextPosition { paragraph: first, byte: 0 }, 2, 3).unwrap();
        document.merge_nested_table_cells(nested, 0, 0, 1).unwrap();
        let outer = nested.parent;
        let address = NestedCellAddress { anchor: table.anchor, path: vec![
            CellPathStep { control: table.control, row: outer.row, column: outer.column, paragraph: outer.paragraph },
            CellPathStep { control: nested.control, row: 0, column: 0, paragraph: 0 },
        ] };
        assert_eq!(document.nested_cell_text(&address), Ok(""));
        assert_eq!(document.type_nested_cell_text(&address, 0..0, "앞뒤"), Ok("앞뒤".len()));
        let ka = "앞".len();
        assert_eq!(document.insert_nested_cell_char_overlap(&address, ka..ka, "12", 1, -3, false), Ok(ka));
        assert_eq!(document.type_nested_cell_text(&address, ka..ka, "x"), Ok(ka + 1));
        assert_eq!(document.nested_cell_text(&address), Ok("앞x뒤"));
        assert_eq!(document.nested_cell_char_overlaps(&address).len(), 1);
        let owners = vec![NestedTableOwner { row: outer.row, column: outer.column, paragraph: outer.paragraph, control: nested.control }];
        assert_eq!(document.cell_paragraph_text_at(table, &owners, 0, 0, 0), Ok("앞x뒤"));
        assert!(document.cell_paragraph_text_at(table, &owners, 0, 1, 0).is_err(), "the place it covers");
        let position = CellViewPosition { root: table, owners: owners.clone(), row: 0, column: 0, paragraph: 0, byte: "앞x뒤".len() };
        let caret = document.view_cell_caret(&position).expect("the caret is drawn");
        let (hit, _) = document.view_cell_hit(caret.page_index, caret.x - 1.0, caret.y + caret.height / 2.0).expect("a click lands there");
        assert_eq!((hit.owners, hit.row, hit.column), (owners, 0, 0));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let opened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(opened.nested_cell_text(&address), Ok("앞x뒤"), "{format:?}");
        }
    }

    /// Hangul 2024 (12-17): a cell merged over rows 31-51 of a 60-row table, holding 40
    /// paragraphs, runs on from page 1 to page 2, and the caret goes into its paragraphs on page 2.
    /// The part on each page is a merged cell region there, the caret is drawn on the page its
    /// paragraph is on, and a click in the part on page 2 lands on that page's text.
    #[test]
    fn a_merged_cell_split_across_pages_takes_the_caret_on_both_pages() {
        use crate::CellTextRange;
        let mut document = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = document.insert_table_with_width(crate::TextPosition { paragraph: body, byte: 0 }, 60, 2, crate::PageLength(41954))
            .unwrap().table;
        document.inner.core.merge_table_cells_native(0, 0, table.control, 30, 0, 50, 0).unwrap();
        let cell = CellParagraph { table, row: 30, column: 0, paragraph: 0 };
        document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "줄0").unwrap();
        for n in 1..40 {
            let last = CellParagraph { paragraph: n - 1, ..cell };
            let end = document.cell_paragraph_text(last).unwrap().len();
            document.split_cell_paragraph(CellTextPosition { paragraph: last, byte: end }, false).unwrap();
            let next = CellParagraph { paragraph: n, ..cell };
            document.replace_cell_text(CellTextRange { paragraph: next, bytes: 0..0 }, &format!("줄{n}")).unwrap();
        }
        let at = |paragraph, byte| CellTextPosition { paragraph: CellParagraph { paragraph, ..cell }, byte };
        let first = document.cell_caret_rect(at(0, 0)).unwrap();
        let last = document.cell_caret_rect(at(39, 0)).unwrap();
        assert_eq!((first.page_index, last.page_index), (0, 1), "{first:?} {last:?}");
        let regions: Vec<Rect> = (0..2).map(|page| {
            let layout = document.layout(PageRange(page..page + 1)).unwrap();
            let found: Vec<Rect> = layout.pages[0].merged_cells.iter()
                .filter(|region| region_address(region) == cell).map(|region| region.bounds).collect();
            assert_eq!(found.len(), 1, "page {page}");
            found[0]
        }).collect();
        assert!(caret_in_region(first, regions[0]) && caret_in_region(last, regions[1]));
        // Every paragraph's caret is drawn, on page 1 and then on page 2.
        let pages: Vec<u32> = (0..40).map(|paragraph| document.cell_caret_rect(at(paragraph, 0))
            .unwrap_or_else(|error| panic!("paragraph {paragraph}: {error:?}")).page_index).collect();
        assert!(pages.windows(2).all(|pair| pair[0] <= pair[1]), "{pages:?}");
        // Hangul 2024 shows 줄0-줄15 on page 1: the 16th line goes there without its line spacing
        // (-zzzq).
        assert_eq!(pages.iter().filter(|&&page| page == 0).count(), 16, "{pages:?}");
        // A click at the end of a line in either part lands on that line's paragraph.
        let hit = document.hit_test_cell(1, regions[1].x + regions[1].width - 2.0, last.y + last.height / 2.0).unwrap();
        assert_eq!(hit, Some(at(39, "줄39".len())));
        let hit = document.hit_test_cell(0, regions[0].x + regions[0].width - 2.0, first.y + first.height / 2.0).unwrap();
        assert_eq!(hit, Some(at(0, "줄0".len())));
    }
}
