use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType, TextRunNode};
use serde_json::{Value, json};

use super::{Control, EngineDocument, body_table, has_unmapped_annotations, unmerged_cell};
use crate::{CellParagraph, DirectCellEndnoteAddress, DirectCellEndnoteText};

impl EngineDocument {
    pub(crate) fn view_direct_cell_endnote(
        &self, page: u32, x: f64, y: f64, expected: CellParagraph,
    ) -> Option<DirectCellEndnoteText<'_>> {
        if page != 0 || self.core.page_count() != 1 || expected.paragraph != 0
            || !x.is_finite() || !y.is_finite()
        {
            return None;
        }
        let table = body_table(&self.core, expected.table)?;
        if table.common.locked || table.repeat_header {
            return None;
        }
        let (index, cell) = unmerged_cell(table, expected.row, expected.column).ok()?;
        if cell.cell_protect() {
            return None;
        }
        let [host] = cell.paragraphs.as_slice() else { return None };
        let [Control::Endnote(note)] = host.controls.as_slice() else { return None };
        let [note_text] = note.paragraphs.as_slice() else { return None };
        if note_text.text.is_empty() || !note_text.controls.is_empty()
            || has_unmapped_annotations(host) || has_unmapped_annotations(note_text)
        {
            return None;
        }

        let regions = self.view_table_regions(page, expected.table, &[]);
        if regions.iter().filter(|region| region.row == expected.row && region.column == expected.column)
            .count() != 1
        {
            return None;
        }
        let tree = self.core.build_page_render_tree(page).ok()?;
        let mut runs = Vec::new();
        runs_at_point(&tree.root, x, y, &mut runs);
        let [run] = runs.as_slice() else { return None };
        if run.cell_context.is_some() || run.is_vertical || run.rotation != 0.0
            || run.char_start.is_none() || run.display_text.is_some() || run.char_overlap.is_some()
        {
            return None;
        }
        let section = run.section_index?;
        let paragraph = run.para_index?;
        let hit: Value = serde_json::from_str(&self.core.hit_test_native(page, x, y).ok()?).ok()?;
        if hit["sectionIndex"] != json!(section) || hit["paragraphIndex"] != json!(paragraph)
            || hit.get("cellPath").is_some() || hit["cursorRect"]["pageIndex"] != json!(page)
        {
            return None;
        }
        let map = self.core.dump_page_items_json(Some(page));
        let [layout] = map.as_array()?.as_slice() else { return None };
        if layout["pageIndex"].as_u64() != Some(u64::from(page))
            || layout["section"].as_u64()? != u64::try_from(section).ok()?
        {
            return None;
        }
        let mut matching = None;
        for column in layout["columns"].as_array()? {
            for item in column["items"].as_array()? {
                if item["paraIndex"].as_u64() == Some(u64::try_from(paragraph).ok()?) {
                    if matching.replace(item).is_some() {
                        return None;
                    }
                }
            }
        }
        let item = matching?;
        if item["kind"] != "fullParagraph" || item["isEndnote"] != true {
            return None;
        }
        let source = &item["endnoteSource"];
        let anchor = expected.table.anchor;
        if source["section"] != json!(anchor.section) || source["para"] != json!(anchor.paragraph)
            || source["controlIndex"] != 0 || source["noteParaIndex"] != 0
            || source["cellPath"] != json!([[expected.table.control, index, expected.paragraph]])
        {
            return None;
        }
        Some(DirectCellEndnoteText {
            address: DirectCellEndnoteAddress {
                cell: expected,
                control: usize::try_from(source["controlIndex"].as_u64()?).ok()?,
                paragraph: usize::try_from(source["noteParaIndex"].as_u64()?).ok()?,
            },
            text: &note_text.text,
        })
    }
}

fn runs_at_point<'a>(node: &'a RenderNode, x: f64, y: f64, runs: &mut Vec<&'a TextRunNode>) {
    if !node.visible || node.editor_only {
        return;
    }
    if let RenderNodeType::TextRun(run) = &node.node_type {
        let bounds = node.bbox;
        if !run.text.is_empty() && x >= bounds.x && x < bounds.x + bounds.width
            && y >= bounds.y && y < bounds.y + bounds.height
        {
            runs.push(run);
        }
    }
    for child in &node.children {
        runs_at_point(child, x, y, runs);
    }
}
