use jueony_editor_native::{CellParagraph, DocumentFormat, DocumentPage, DocumentVersion, Jueony, PageRect, TableSpanEdit};

use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

const MERGE: TableSpanEdit = TableSpanEdit::Merge { start: (0, 0), end: (1, 1) };
// One HWPUNIT at 96 DPI, rounded up to 0.02 DIP as in the wrapper.
const CELL_GEOMETRY_TOLERANCE_DIP: f64 = 0.02;
const CELLS: [(u16, u16); 4] = [(0, 0), (0, 1), (1, 0), (1, 1)];
const OUTSIDE: [(u16, u16); 5] = [(0, 2), (1, 2), (2, 0), (2, 1), (2, 2)];
const THREE_BY_THREE: [(u16, u16); 9] = [
    (0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1), (2, 2),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct RectangleMergeContext {
    pub(crate) tab: u64,
    pub(crate) version: DocumentVersion,
    pub(crate) owner: CellParagraph,
    pub(crate) end: (u16, u16),
    pub(crate) format: DocumentFormat,
}

pub(crate) struct RectangleMergeTarget {
    seal: SplitPrimaryTarget,
    context: RectangleMergeContext,
    partial: bool,
}

pub(crate) struct RectangleMergeReview(RectangleMergeTarget);
pub(crate) struct ApprovedRectangleMerge(RectangleMergeTarget);

impl RectangleMergeTarget {
    pub(crate) fn capture(editor: &Jueony, context: RectangleMergeContext) -> Result<Self, AgentEditError> {
        let (_, _, partial) = checked_page(editor, context)?;
        let seal = SplitPrimaryTarget::seal(editor, context.version, 0, context.owner, context.format)?;
        if partial { seal.verify_writable_source()?; }
        Ok(Self { seal, context, partial })
    }

    pub(crate) fn verify(&self, editor: &Jueony, context: RectangleMergeContext) -> Result<(), AgentEditError> {
        if context != self.context {
            return Err(AgentEditError::ChangedContext);
        }
        self.seal.verify(editor, context.version, 0, Some(context.owner), context.format)?;
        if self.partial { self.seal.verify_writable_source()?; }
        Ok(())
    }

    pub(crate) fn propose(self, editor: &Jueony, context: RectangleMergeContext)
        -> Result<(RectangleMergeReview, AgentReviewText), AgentEditError>
    {
        self.verify(editor, context)?;
        let (original, bounds, _) = checked_page(editor, context)?;
        let table = context.owner.table;
        let outside_words = |editor: &Jueony, version| -> Result<Vec<String>, AgentEditError> {
            OUTSIDE.iter().map(|&(row, column)| {
                let cell = CellParagraph { row, column, ..context.owner };
                let word = editor.cell_paragraph(version, cell).map_err(document_error)?;
                if editor.cell_paragraph(version, CellParagraph { paragraph: 1, ..cell }).is_ok() {
                    return Err(AgentEditError::ProtectedRange);
                }
                Ok(word.to_owned())
            }).collect()
        };
        let outside = if self.partial { Some(outside_words(editor, context.version)?) } else { None };
        let mut words = Vec::with_capacity(4);
        for (row, column) in CELLS {
            let cell = CellParagraph { row, column, ..context.owner };
            let text = editor.cell_paragraph(context.version, cell).map_err(document_error)?;
            if text.is_empty() || text.chars().count() > 64 || text.chars().any(char::is_control)
                || editor.cell_paragraph(context.version, CellParagraph { paragraph: 1, ..cell }).is_ok()
            {
                return Err(AgentEditError::ProtectedRange);
            }
            words.push(text.to_owned());
        }
        if !visible_words_match(&original, bounds, &words) {
            return Err(AgentEditError::ProtectedRange);
        }
        preflight_document(editor, context.version, context.format,
            |copy, version| {
                let edited = copy.edit_table_span(version, table, MERGE).map_err(document_error)?;
                let layout = copy.page_layout(edited, 0..1).map_err(document_error)?;
                let [changed] = layout.pages.as_slice() else { return Err(AgentEditError::PreflightReadback) };
                if layout.total_pages != 1
                    || !changed.merged_cells.iter().any(|cell| {
                        cell.table == table && (cell.row, cell.column) == (0, 0)
                            && if self.partial { same_cell_bounds(cell.bounds, bounds) } else { cell.bounds == bounds }
                    })
                    || changed.merged_cells.iter().filter(|cell| cell.table == table).count() != 1
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                if !visible_words_match(changed, bounds, &words) {
                    return Err(AgentEditError::PreflightReadback);
                }
                let strip = |mut page: DocumentPage| {
                    page.text.retain(|run| !contains(bounds, run.bounds));
                    page.table_cells.retain(|cell| cell.table != table || !CELLS.contains(&(cell.row, cell.column)));
                    page.merged_cells.retain(|cell| cell.table != table);
                    page
                };
                if strip(original.clone()) != strip(changed.clone()) {
                    return Err(AgentEditError::PreflightReadback);
                }
                if changed.table_cells.iter().any(|cell| cell.table == table && CELLS.contains(&(cell.row, cell.column))) {
                    return Err(AgentEditError::PreflightReadback);
                }
                if let Some(words) = &outside {
                    if outside_words(copy, edited)? != *words {
                        return Err(AgentEditError::PreflightReadback);
                    }
                }
                Ok(edited)
            },
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |copy, version, saved, reopened| {
                verify_copy(copy, version, saved, reopened)?;
                if let Some(words) = &outside {
                    if outside_words(saved, reopened)? != *words {
                        return Err(AgentEditError::PreflightReadback);
                    }
                }
                Ok(())
            },
        )?;
        let text = merge_text(table.anchor, &words);
        Ok((RectangleMergeReview(self), AgentReviewText { before: text.before, after: text.after, changed: 1 }))
    }
}

/// Writes the approval text of the four-cell merge and places its unit before the cell words.
fn merge_text(anchor: jueony_editor_native::Paragraph, words: &[String]) -> crate::review_structure::BuiltReviewText {
    use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
    let location = format!("1쪽 · {}구역 · 본문 {}문단 · 1~2행 × 1~2열", anchor.section + 1, anchor.index + 1);
    let (separate, merged) = ("개별 셀 4개", "병합 셀 1개 · 2행 × 2열을 차지함");
    let mut text = ReviewTextBuilder::default();
    text.unit(StructureUnit::replace(StructureKind::TableCell, &location, separate, merged))
        .both(&location).both("\n").sides(separate, merged)
        .sides(&format!("\n{}", words.join("\n")), "\n시작 위치 1행 1열 · 네 문단의 순서 유지");
    text.finish()
}

impl RectangleMergeReview {
    pub(crate) fn approve(self) -> ApprovedRectangleMerge { ApprovedRectangleMerge(self.0) }

    /// The four cells that become one merged cell, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        // The unit precedes the cell words, so they do not move it.
        merge_text(self.0.context.owner.table.anchor, &[]).units
    }
}

impl ApprovedRectangleMerge {
    pub(crate) fn apply(self, editor: &mut Jueony, live: RectangleMergeContext) -> Result<DocumentVersion, AgentEditError> {
        self.0.verify(editor, live)?;
        editor.edit_table_span(live.version, live.owner.table, MERGE).map_err(document_error)
    }
}

fn visible_words_match(page: &DocumentPage, bounds: PageRect, words: &[String]) -> bool {
    let mut runs: Vec<_> = page.text.iter().filter(|run| contains(bounds, run.bounds)).collect();
    runs.sort_by(|a, b| a.baseline_y.total_cmp(&b.baseline_y).then(a.bounds.x.total_cmp(&b.bounds.x)));
    runs.iter().map(|run| run.text.as_str()).eq(words.iter().map(String::as_str))
}

fn contains(outer: PageRect, inner: PageRect) -> bool {
    let slack = CELL_GEOMETRY_TOLERANCE_DIP;
    inner.x >= outer.x - slack && inner.y >= outer.y - slack
        && inner.x + inner.width <= outer.x + outer.width + slack
        && inner.y + inner.height <= outer.y + outer.height + slack
}

fn same_cell_bounds(actual: PageRect, expected: PageRect) -> bool {
    [actual.x - expected.x, actual.y - expected.y,
        actual.width - expected.width, actual.height - expected.height]
        .into_iter().all(|difference| difference.abs() < CELL_GEOMETRY_TOLERANCE_DIP)
}

fn checked_page(editor: &Jueony, context: RectangleMergeContext) -> Result<(DocumentPage, PageRect, bool), AgentEditError> {
    let table = context.owner.table;
    if (context.owner.row, context.owner.column, context.owner.paragraph, context.end) != (0, 0, 0, (1, 1))
        || !editor.can_edit_table_span(context.version, table, MERGE)
    {
        return Err(AgentEditError::ProtectedRange);
    }
    let layout = editor.page_layout(context.version, 0..1).map_err(document_error)?;
    let [page] = layout.pages.as_slice() else { return Err(AgentEditError::ProtectedRange) };
    let table_cells = || page.table_cells.iter().filter(|cell| cell.table == table);
    let partial = context.format == DocumentFormat::Hwpx
        && table_cells().map(|cell| (cell.row, cell.column)).eq(THREE_BY_THREE);
    if !partial && !table_cells().map(|cell| (cell.row, cell.column)).eq(CELLS) {
        return Err(AgentEditError::ProtectedRange);
    }
    let cells: Vec<_> = table_cells().filter(|cell| CELLS.contains(&(cell.row, cell.column))).collect();
    let [first, _, _, last] = cells.as_slice() else { return Err(AgentEditError::ProtectedRange) };
    if layout.total_pages != 1 || !cells.iter().map(|cell| (cell.row, cell.column)).eq(CELLS)
        || page.merged_cells.iter().any(|cell| cell.table == table)
    {
        return Err(AgentEditError::ProtectedRange);
    }
    let bounds = PageRect { x: first.bounds.x, y: first.bounds.y,
        width: last.bounds.x + last.bounds.width - first.bounds.x,
        height: last.bounds.y + last.bounds.height - first.bounds.y };
    let intersects = |rect: &PageRect| rect.x < bounds.x + bounds.width - 0.02
        && rect.x + rect.width > bounds.x + 0.02 && rect.y < bounds.y + bounds.height - 0.02
        && rect.y + rect.height > bounds.y + 0.02;
    if !page.pictures.is_empty() || !page.equations.is_empty() || !page.text_boxes.is_empty()
        || page.basic_rectangle.is_some() || page.basic_rectangle_pair.is_some() || page.basic_rectangle_triple.is_some()
        || !page.basic_rectangle_set.is_empty()
        || page.tables.iter().filter(|rect| intersects(rect)).count() != 1
        || page.text.iter().any(|run| intersects(&run.bounds) && !contains(bounds, run.bounds))
    {
        return Err(AgentEditError::ProtectedRange);
    }
    if partial && table_cells().any(|cell| OUTSIDE.contains(&(cell.row, cell.column)) && intersects(&cell.bounds)) {
        return Err(AgentEditError::ProtectedRange);
    }
    Ok((page.clone(), bounds, partial))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{CellTextRange, PageLength, Paragraph, ReplaceCellText, TextPosition, open};

    #[test]
    fn a005_internal_rectangle_review_keeps_order_and_rejects_changed_tab() {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let body = editor.paste_body(blank, at, at, "\n후속 본문").unwrap().version;
        let table = editor.insert_table_with_width(body, at, 2, 2, PageLength(24000)).unwrap();
        let mut seed = table.version;
        let owner = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
        for ((row, column), text) in CELLS.into_iter().zip(["AA", "AB", "BA", "BB"]) {
            let cell = CellParagraph { row, column, ..owner };
            seed = editor.replace_cell_text(ReplaceCellText {
                version: seed, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: text,
            }).unwrap().version;
        }
        for row in 0..2 {
            let cell = CellParagraph { row, ..owner };
            let (width, _) = editor.table_cell_size(seed, cell).unwrap();
            seed = editor.set_table_cell_size(seed, cell, (width, PageLength(5000))).unwrap();
        }

        for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
            let version = editor.open_document(&editor.encode_document(seed, format).unwrap()).unwrap();
            let ctx = RectangleMergeContext { tab: 1, version, owner, end: (1, 1), format };
            assert!(RectangleMergeTarget::capture(&editor, RectangleMergeContext { end: (0, 1), ..ctx }).is_err());
            let before = editor.encode_document(version, format).unwrap();
            let propose = |editor: &Jueony| RectangleMergeTarget::capture(editor, ctx).unwrap().propose(editor, ctx).unwrap();
            let (review, text) = propose(&editor);
            let location = format!("1쪽 · {}구역 · 본문 {}문단 · 1~2행 × 1~2열",
                owner.table.anchor.section + 1, owner.table.anchor.index + 1);
            assert_eq!(text.before, format!("{location}\n개별 셀 4개\nAA\nAB\nBA\nBB"));
            assert_eq!(text.after, format!(
                "{location}\n병합 셀 1개 · 2행 × 2열을 차지함\n시작 위치 1행 1열 · 네 문단의 순서 유지"
            ));
            assert_eq!(text.changed, 1);
            assert_eq!(review.approve().apply(&mut editor, RectangleMergeContext { tab: 2, ..ctx }), Err(AgentEditError::ChangedContext));
            assert_eq!(editor.encode_document(version, format).unwrap(), before);
            let (review, _) = propose(&editor);
            let merged = review.approve().apply(&mut editor, ctx).unwrap();
            let page = editor.page_layout(merged, 0..1).unwrap().pages.remove(0);
            let [merged_cell] = page.merged_cells.as_slice() else { panic!("expected one merged cell") };
            assert_eq!((merged_cell.table, merged_cell.row, merged_cell.column), (owner.table, 0, 0));
            assert!(!page.table_cells.iter().any(|cell| cell.table == owner.table));
            assert!(visible_words_match(&page, merged_cell.bounds, &["AA", "AB", "BA", "BB"].map(str::to_owned)));
            assert!(page.text.iter().any(|run| run.text == "후속 본문"));
            assert!(RectangleMergeTarget::capture(&editor, RectangleMergeContext { version: merged, ..ctx }).is_err());
            let restored = editor.undo(merged).unwrap();
            assert_eq!(editor.encode_document(restored, format).unwrap(), before);
        }
    }
}
