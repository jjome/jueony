use ::rhwp::model::{Padding, control::Control, page::PageAreas, raw_provenance::{record_digest, section_model_digest}, table::Table};
use super::{DocumentCore, EngineDocument, RenderNode, RenderNodeType, body_table, page_rect};
use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::table_rows::{complete_table_fragment, take_table};
use crate::{DocumentFormat, EditDocumentError, Rect, TableAddress};

// Four i16 values in the pinned HWP CommonObjAttr CTRL header.
const OUTER_MARGINS_IN_CTRL: std::ops::Range<usize> = 24..32;

fn values(table: &Table) -> [i16; 4] {
    [table.outer_margin_left, table.outer_margin_right, table.outer_margin_top, table.outer_margin_bottom]
}

fn cache_agrees(table: &Table, values: [i16; 4]) -> bool {
    let common = &table.common.margin;
    let raw = &table.raw_ctrl_data;
    [common.left, common.right, common.top, common.bottom] == values
        && (raw.is_empty() || raw.get(OUTER_MARGINS_IN_CTRL).is_some_and(|span| {
            span.chunks_exact(2).zip(values).all(|(bytes, value)| bytes == value.to_le_bytes())
        }))
}

impl EngineDocument {
    pub(crate) fn table_outer_margin(&self, address: TableAddress) -> Result<[i16; 4], EditDocumentError> {
        // Any simple body table of an opened or new document whose two stored copies agree.
        let table = self.simple_geometry_table(address)?;
        let section = &self.core.document().sections[address.anchor.section];
        if !raw_section_can_rebuild(section, &copy_section_model(section)) || !cache_agrees(table, values(table)) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok(values(table))
    }

    pub(crate) fn set_table_outer_margin(&mut self, address: TableAddress, margin: [i16; 4]) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let old = self.table_outer_margin(address)?;
        if margin.iter().any(|unit| !(0..=28346).contains(unit)) { return Err(InvalidRange); }
        if old == margin { return Ok(()); }
        // A new document is checked through the format Jueony saves by default.
        let format = self.opened_format.unwrap_or(DocumentFormat::Hwpx);
        let before_projection = table_projection(&self.core, address)?;
        let document = self.core.document();
        let resources = document_resource_state(document);
        let anchor = address.anchor;
        let neighbors = other_section_state(document, anchor.section);
        let mut expected_section = copy_section_model(&document.sections[anchor.section]);
        let mut expected = take_table(&mut expected_section, address).ok_or(EditFailed)?;
        let [left, right, top, bottom] = margin;
        let body = PageAreas::from_page_def(&document.sections[anchor.section].section_def.page_def).body_area;
        if i64::from(expected.common.width) + i64::from(left) + i64::from(right) > i64::from(body.width())
            || i64::from(expected.common.height) + i64::from(top) + i64::from(bottom) > i64::from(body.height())
        {
            return Err(InvalidRange);
        }
        expected.outer_margin_left = left;
        expected.outer_margin_right = right;
        expected.outer_margin_top = top;
        expected.outer_margin_bottom = bottom;
        expected.common.margin = Padding { left, right, top, bottom };
        let request = serde_json::json!({ "outerLeft": left, "outerRight": right, "outerTop": top, "outerBottom": bottom }).to_string();
        self.atomic_edit(|core| {
            core.set_table_properties_native(anchor.section, anchor.paragraph, address.control, &request).map_err(|_| EditFailed)?;
            // The generic setter copies table.attr into common.attr, even
            // for a margin-only edit. Keep each original typed flag field.
            let Control::Table(live) = &mut core.document_mut().sections[anchor.section].paragraphs[anchor.paragraph].controls[address.control] else {
                return Err(EditFailed);
            };
            live.common.attr = expected.common.attr;
            let document = core.document();
            let mut section = copy_section_model(&document.sections[anchor.section]);
            let mut actual = take_table(&mut section, address).ok_or(EditFailed)?;
            if !cache_agrees(&actual, margin) || actual.raw_ctrl_data.len() != expected.raw_ctrl_data.len()
                || actual.raw_ctrl_data.iter().zip(&expected.raw_ctrl_data).enumerate()
                    .any(|(index, (new, old))| !(OUTER_MARGINS_IN_CTRL).contains(&index) && new != old)
            { return Err(UnsupportedContent); }
            // Normalize only the detached comparison copy. The engine owns the live cache.
            actual.raw_ctrl_data.clone_from(&expected.raw_ctrl_data);
            if record_digest(&expected) != record_digest(&actual)
                || section_model_digest(&section) != section_model_digest(&expected_section)
                || document_resource_state(document) != resources
                || other_section_state(document, anchor.section) != neighbors
            { return Err(UnsupportedContent); }
            // On a one-page document the cells keep their sizes and other tables their places.
            if before_projection.is_some() && table_projection(core, address)? != before_projection {
                return Err(UnsupportedContent);
            }
            let saved = match format {
                DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
                DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
            }.map_err(|_| EditFailed)?;
            if !saved.content_loss().is_empty() { return Err(UnsupportedContent); }
            let reopened = EngineDocument::open(&saved.into_bytes()).map_err(|_| EditFailed)?;
            let live = body_table(core, address).ok_or(EditFailed)?;
            let read = body_table(&reopened.core, address).ok_or(EditFailed)?;
            // The cell layout check reads small tables only; where it reads both, they agree.
            let layouts = (
                super::table_cell_padding::hwp_layout(core, address, live, true).ok(),
                super::table_cell_padding::hwp_layout(&reopened.core, address, read, true).ok(),
            );
            if reopened.table_outer_margin(address)? != margin || layouts.0.is_some() != layouts.1.is_some()
                || matches!(&layouts, (Some(before), Some(after)) if before != after)
            { return Err(UnsupportedContent); }
            Ok(())
        })
    }
}

/// The table's cells relative to the table and the other tables' places, when the document is
/// one page that holds the whole table; `None` otherwise.
fn table_projection(core: &DocumentCore, address: TableAddress)
    -> Result<Option<(Vec<[i64; 4]>, Vec<Rect>)>, EditDocumentError>
{
    use EditDocumentError::{EditFailed, InvalidRange};
    if core.page_count() != 1 { return Ok(None); }
    let table = body_table(core, address).ok_or(InvalidRange)?;
    let page = core.build_page_render_tree(0).map_err(|_| EditFailed)?;
    let Ok(Some(target)) = complete_table_fragment(&page.root, address, table.row_count, table.col_count) else { return Ok(None) };
    fn other(node: &RenderNode, target: &RenderNode, output: &mut Vec<Rect>) {
        if !node.visible || node.editor_only || std::ptr::eq(node, target) { return; }
        if matches!(node.node_type, RenderNodeType::Table(_)) { output.push(page_rect(node.bbox)); }
        for child in &node.children { other(child, target, output); }
    }
    let mut adjacent = Vec::new();
    other(&page.root, target, &mut adjacent);
    let origin = page_rect(target.bbox);
    let cells = std::iter::once(target).chain(target.children.iter().filter(|node| matches!(node.node_type, RenderNodeType::TableCell(_))))
        .map(|node| {
            let r = page_rect(node.bbox);
            [r.x - origin.x, r.y - origin.y, r.width, r.height].map(|value| (value * 1e9).round() as i64)
        }).collect();
    Ok(Some((cells, adjacent)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, CellParagraph, CellTextRange, NewDocument, PageLength, PageRange, TextPosition, new_document, open_document};

    #[test]
    fn g073_outer_margin_round_trip_preserves_model() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = seed.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(24000)).unwrap().table;
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        seed.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "한🙂").unwrap();
        let mut seed = open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        seed.set_cell_fill(cell, Some([18, 116, 177])).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = open_document(&seed.encode(format).unwrap()).unwrap();
            let before = doc.encode(format).unwrap();
            let checkpoint = doc.checkpoint().unwrap();
            let initial = doc.table_outer_margin(table).unwrap();
            let original = doc.layout(PageRange(0..1)).unwrap();
            let proposal = [617, 823, 1029, 1237];
            assert_eq!(doc.set_table_outer_margin(table, proposal), Ok(()), "{format:?}");
            let mut saved = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(saved.table_outer_margin(table), Ok(proposal));
            assert_eq!(saved.cell_fill(cell), Ok(Some([18, 116, 177])));
            assert_eq!(saved.cell_paragraph_text(cell), Ok("한🙂"));
            assert_eq!(saved.layout(PageRange(0..1)).unwrap(), doc.layout(PageRange(0..1)).unwrap());
            assert_eq!(saved.set_table_outer_margin(table, initial), Ok(()));
            let restored = open_document(&saved.encode(format).unwrap()).unwrap();
            assert_eq!(restored.table_outer_margin(table), Ok(initial));
            assert_eq!(restored.layout(PageRange(0..1)).unwrap(), original);
            let applied = doc.checkpoint().unwrap();
            doc.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(doc.table_outer_margin(table), Ok(initial));
            assert_eq!(doc.layout(PageRange(0..1)).unwrap(), original);
            assert_eq!(doc.encode(format).unwrap(), before);
            doc.restore_checkpoint(&applied).unwrap();
            assert_eq!(doc.table_outer_margin(table), Ok(proposal));
            let preserved = doc.encode(format).unwrap();
            assert_eq!(doc.set_table_outer_margin(table, [28346; 4]), Err(EditDocumentError::InvalidRange));
            assert_eq!(doc.encode(format).unwrap(), preserved);
        }
        seed.inner.core.set_cell_properties_native(0, 0, table.control, 0, r#"{"cellProtect":true}"#).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = open_document(&seed.encode(format).unwrap()).unwrap();
            let before = doc.encode(format).unwrap();
            assert_eq!(doc.set_table_outer_margin(table, [617, 823, 1029, 1237]), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(doc.encode(format).unwrap(), before);
        }
    }

    #[test]
    fn outer_margin_and_default_padding_change_on_a_larger_table_of_a_new_document() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 3, 4, PageLength(30000)).unwrap().table;
        let margin = [567, 567, 283, 850];
        assert_eq!(doc.set_table_outer_margin(table, margin), Ok(()));
        assert_eq!(doc.set_table_default_padding(table, [283, 283, 141, 141]), Ok(()));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.table_outer_margin(table), Ok(margin), "{format:?}");
            if format == DocumentFormat::Hwpx {
                assert_eq!(reopened.table_default_padding(table), Ok([283, 283, 141, 141]));
            }
        }
    }
}
