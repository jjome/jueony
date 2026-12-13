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
        // A title row repeated over pages is refused; 제목 줄 자동 반복 with no title cell (Hangul 2024's
        // Ctrl+N,T table, 12-13) repeats nothing, and the view stays on a one-page document.
        if table.common.locked || (table.repeat_header && table.cells.iter().any(|cell| cell.is_header)) {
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

#[cfg(test)]
mod tests {
    use ::rhwp::model::{control::Control, table::TablePageBreak};
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
    use ::rhwp::serializer::{serialize_hwp, serialize_hwpx};
    use ::rhwp::DocumentCore;

    use crate::{BodyNoteKind, BodyParagraph, CellParagraph, DocumentFormat, NewDocument, PageLength, TextPosition, new_document, open_document};

    const NOTE: &str = "같은미주";

    fn note_points(node: &RenderNode, found: &mut Vec<(f64, f64)>) {
        if !node.visible || node.editor_only { return; }
        if let RenderNodeType::TextRun(run) = &node.node_type {
            if run.text.contains(NOTE) {
                found.push((node.bbox.x + node.bbox.width / 2.0, node.bbox.y + node.bbox.height / 2.0));
            }
        }
        for child in &node.children {
            note_points(child, found);
        }
    }

    /// 칸 미주 보기 in a body table made by Ctrl+N,T, which splits at a page edge with 제목 줄
    /// 자동 반복 and no title cell as Hangul 2024's does (12-13): each cell's endnote reads as in
    /// the same table set not to split, in both formats.
    #[test]
    fn cell_endnotes_read_in_a_table_split_like_hanguls() {
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let position = TextPosition { paragraph: body, byte: 0 };
        let seed = new_document(NewDocument::default()).unwrap().encode(DocumentFormat::Hwp).unwrap();
        let mut authored = DocumentCore::from_bytes(&seed).unwrap();
        authored.insert_text_native(0, 0, 0, "표식").unwrap();
        authored.split_paragraph_native(0, 0, 2, None).unwrap();
        authored.insert_text_native(0, 1, 0, NOTE).unwrap();
        let mut noted = open_document(&serialize_hwp(authored.document()).unwrap()).unwrap();
        let address = noted.add_body_note(position, BodyNoteKind::Endnote).unwrap();
        let noted = DocumentCore::from_bytes(&noted.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let paragraphs = &noted.document().sections[0].paragraphs;
        let mut note = paragraphs[0].controls[address.control].clone();
        let Control::Endnote(control) = &mut note else { panic!("endnote") };
        control.paragraphs = vec![paragraphs[1].clone()];

        let mut document = open_document(&seed).unwrap();
        let table = document.insert_table_with_width(position, 1, 2, PageLength(20_000)).unwrap().table;
        let mut model = DocumentCore::from_bytes(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap().document().clone();
        let Control::Table(made) = &mut model.sections[0].paragraphs[0].controls[table.control] else { panic!("table") };
        assert_eq!((made.page_break, made.repeat_header), (TablePageBreak::RowBreak, true));
        for cell in &mut made.cells {
            let host = &mut cell.paragraphs[0];
            host.controls.push(note.clone());
            host.ctrl_data_records.push(None);
            host.char_count += 8;
            host.control_mask |= 1 << 0x11;
            host.has_para_text = true;
        }
        let mut unbroken = model.clone();
        let Control::Table(plain) = &mut unbroken.sections[0].paragraphs[0].controls[table.control] else { panic!("table") };
        plain.page_break = TablePageBreak::None;
        plain.repeat_header = false;
        plain.raw_table_record_attr &= !0x07;

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let read = |model: &::rhwp::model::document::Document| {
                let saved = match format {
                    DocumentFormat::Hwp => serialize_hwp(model).unwrap(),
                    DocumentFormat::Hwpx => serialize_hwpx(model).unwrap(),
                };
                let wrapped = open_document(&open_document(&saved).unwrap().encode(format).unwrap()).unwrap();
                let mut points = Vec::new();
                note_points(&wrapped.inner.core.build_page_render_tree(0).unwrap().root, &mut points);
                let owners: Vec<(u16, f64, f64)> = points.into_iter().map(|(x, y)| {
                    let owners: Vec<u16> = (0..2).filter(|&column| {
                        wrapped.view_direct_cell_endnote(0, x, y, CellParagraph { table, row: 0, column, paragraph: 0 }) == Some(NOTE)
                    }).collect();
                    let [owner] = owners.as_slice() else { panic!("{format:?}: one owner expected, got {owners:?}") };
                    (*owner, x, y)
                }).collect();
                let kept = crate::rhwp::body_table(&wrapped.inner.core, table).map(|table| (table.page_break, table.repeat_header));
                (owners, kept, wrapped.layout(crate::PageRange(0..1)).unwrap())
            };
            let (owners, kept, layout) = read(&model);
            assert_eq!(owners.iter().map(|owner| owner.0).collect::<Vec<_>>(), [0, 1], "{format:?}");
            assert_eq!(kept, Some((TablePageBreak::RowBreak, true)), "{format:?}");
            let (plain_owners, _, plain_layout) = read(&unbroken);
            assert_eq!(owners, plain_owners, "{format:?}");
            assert_eq!(layout, plain_layout, "{format:?}");
        }
    }
}
