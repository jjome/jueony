use ::rhwp::model::{
    control::Control,
    document::SectionDef,
    page::{PageBorderBasis, PageBorderFill},
    raw_provenance::record_digest,
    style::FillType,
};

use super::page_setup::matches_updated_section;
use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::{has_unmapped_annotations, EngineDocument};
use crate::{EditDocumentError, PageSetupError};

/// Which pages of the target section display its border.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageBorderPages {
    All,
    FirstOnly,
    ExceptFirst,
}

/// Whether the border includes the header and footer bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageBorderInclusion {
    pub header: bool,
    pub footer: bool,
}

/// Current-section border policy. Page visibility is shared by all parity slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionPageBorderPolicy {
    pub pages: PageBorderPages,
    pub both: PageBorderInclusion,
    pub odd: PageBorderInclusion,
    pub even: PageBorderInclusion,
}

fn slots(definition: &SectionDef) -> [&PageBorderFill; 3] {
    let both = &definition.page_border_fill;
    [both, definition.extra_page_border_fills.first().unwrap_or(both),
        definition.extra_page_border_fills.get(1).unwrap_or(both)]
}

fn inclusion(slot: &PageBorderFill) -> PageBorderInclusion {
    PageBorderInclusion { header: slot.attr & 2 != 0, footer: slot.attr & 4 != 0 }
}

impl EngineDocument {
    pub(crate) fn section_page_border_policy(&self, index: usize) -> Result<SectionPageBorderPolicy, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let document = self.core.document();
        let section = document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let definition = &section.section_def;
        let pages = match (definition.first_page_border, definition.hide_border) {
            (false, false) => PageBorderPages::All,
            (true, false) => PageBorderPages::FirstOnly,
            (false, true) => PageBorderPages::ExceptFirst,
            (true, true) => return Err(unsupported),
        };
        if definition.extra_page_border_fills.len() > 2 || definition.text_direction != 0
            || !definition.extra_child_records.is_empty() || !definition.master_pages.is_empty()
            || section.paragraphs.iter().any(|p| {
                has_unmapped_annotations(p) || !p.field_ranges.is_empty() || p.controls.iter().any(|control| match control {
                    Control::SectionDef(_) | Control::Header(_) | Control::Footer(_) => false,
                    Control::ColumnDef(columns) => columns.column_count != 1,
                    _ => true,
                })
            })
        {
            return Err(unsupported);
        }
        let [both, even, odd] = slots(definition);
        for slot in [both, even, odd] {
            if slot.border_fill_id != 0 {
                let fill = document.doc_info.border_fills.get(usize::from(slot.border_fill_id) - 1).ok_or(unsupported)?;
                if !matches!(fill.fill.fill_type, FillType::None | FillType::Solid) {
                    return Err(unsupported);
                }
            }
        }
        Ok(SectionPageBorderPolicy { pages, both: inclusion(both), odd: inclusion(odd), even: inclusion(even) })
    }

    pub(crate) fn set_section_page_border_policy(
        &mut self, index: usize, policy: SectionPageBorderPolicy,
    ) -> Result<bool, PageSetupError> {
        let previous = self.section_page_border_policy(index)?;
        if previous == policy {
            return Ok(false);
        }
        let unsupported = PageSetupError::UnsupportedContent;
        let document = self.core.document();
        let original = &document.sections[index];
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) {
            return Err(unsupported);
        }
        let mut owners = expected.paragraphs.iter_mut().enumerate().flat_map(|(index, paragraph)| {
            paragraph.controls.iter_mut().filter_map(move |control| match control {
                Control::SectionDef(owner) => Some((index, owner)),
                _ => None,
            })
        });
        let Some((0, owner)) = owners.next() else { return Err(unsupported) };
        if owners.next().is_some() || record_digest(owner.as_ref()) != record_digest(&original.section_def) {
            return Err(unsupported);
        }

        let definition = &mut expected.section_def;
        let [both, even, odd] = slots(definition);
        let mut entries = [both.clone(), even.clone(), odd.clone()];
        let wanted = [policy.both, policy.even, policy.odd];
        for (entry, target) in entries.iter_mut().zip(wanted) {
            if inclusion(entry) != target && entry.basis != PageBorderBasis::BodyBased {
                return Err(unsupported);
            }
            entry.attr = (entry.attr & !6) | (u32::from(target.header) << 1) | (u32::from(target.footer) << 2);
        }
        // If a parity inherits an entry, materialize it only when its effective
        // policy would otherwise change. Preserve each slot's lower definition.
        let [both, even, odd] = entries;
        let old_slots = definition.extra_page_border_fills.len();
        let slot_count = if old_slots == 2 || policy.odd != policy.both {
            2
        } else if old_slots == 1 || policy.even != policy.both {
            1
        } else {
            0
        };
        definition.page_border_fill = both;
        definition.extra_page_border_fills = [even, odd].into_iter().take(slot_count).collect();
        definition.first_page_border = policy.pages == PageBorderPages::FirstOnly;
        definition.hide_border = policy.pages == PageBorderPages::ExceptFirst;
        definition.flags = (definition.flags & !0x0108)
            | (u32::from(definition.first_page_border) << 8) | (u32::from(definition.hide_border) << 3);
        **owner = definition.clone();

        let neighbors = other_section_state(document, index);
        let resources = document_resource_state(document);
        let mut updated = document.clone();
        updated.sections[index].section_def = expected.section_def.clone();
        updated.sections[index].paragraphs.clone_from(&expected.paragraphs);
        updated.sections[index].raw_stream = None;
        self.atomic_edit(|core| {
            core.set_document(updated);
            let actual = core.document();
            if !matches_updated_section(expected, &actual.sections[index], false)
                || other_section_state(actual, index) != neighbors
                || document_resource_state(actual) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => PageSetupError::RecoveryFailed,
            _ => PageSetupError::UpdateFailed,
        })?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::rhwp::renderer::render_tree::RenderNodeType;
    use crate::{DocumentFormat, NewDocument};

    #[test]
    fn rendered_border_obeys_scope_without_rewriting_border_resources() {
        let mut source = EngineDocument::create(NewDocument::default()).unwrap();
        source.core.insert_text_native(0, 0, 0, "앞뒤").unwrap();
        source.core.insert_page_break_native(0, 0, 1).unwrap();
        let paint = |source: &mut EngineDocument, basis| {
            let settings = serde_json::json!({
                "basis": basis, "fillType": "none",
                "borderTop": {"type": 1, "width": 1, "color": "#000000"},
                "borderBottom": {"type": 1, "width": 1, "color": "#000000"},
            });
            source.core.set_page_border_fill_entry_native(0, "both", &settings.to_string()).unwrap();
        };
        paint(&mut source, "page");
        let edges = |doc: &EngineDocument, page| {
            let tree = doc.core.build_page_render_tree(page).unwrap();
            let mut positions: Vec<_> = tree.root.children.iter().filter_map(|node| {
                matches!(node.node_type, RenderNodeType::Line(_)).then_some(node.bbox.y)
            }).collect();
            positions.sort_by(f64::total_cmp);
            positions
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = EngineDocument::open(&source.encode(format).unwrap()).unwrap();
            let old_odd = edges(&doc, 0);
            let old_even = edges(&doc, 1);
            assert_eq!(old_odd.len(), 2);
            assert_eq!(old_even.len(), 2);
            let original = doc.section_page_border_policy(0).unwrap();
            let policy = SectionPageBorderPolicy {
                odd: PageBorderInclusion { header: true, footer: false },
                even: PageBorderInclusion { header: false, footer: true },
                ..original
            };
            let resources = document_resource_state(doc.core.document());
            assert_eq!(doc.set_section_page_border_policy(0, policy), Ok(true));
            assert!(document_resource_state(doc.core.document()) == resources);
            let changed_odd = edges(&doc, 0);
            let changed_even = edges(&doc, 1);
            assert!(changed_odd[0] < old_odd[0]);
            assert_eq!(changed_odd[1], old_odd[1]);
            assert_eq!(changed_even[0], old_even[0]);
            assert!(changed_even[1] > old_even[1]);
            for (pages, shown) in [(PageBorderPages::FirstOnly, [true, false]), (PageBorderPages::ExceptFirst, [false, true])] {
                assert_eq!(doc.set_section_page_border_policy(0, SectionPageBorderPolicy { pages, ..policy }), Ok(true));
                let saved = EngineDocument::open(&doc.encode(format).unwrap()).unwrap();
                assert_eq!([!edges(&saved, 0).is_empty(), !edges(&saved, 1).is_empty()], shown);
            }
        }
        paint(&mut source, "paper");
        let saved = source.encode(DocumentFormat::Hwpx).unwrap();
        let mut reloaded = EngineDocument::open(&saved).unwrap();
        let before = reloaded.encode(DocumentFormat::Hwpx).unwrap();
        let policy = reloaded.section_page_border_policy(0).unwrap();
        let edited = SectionPageBorderPolicy { odd: PageBorderInclusion { header: true, footer: true }, ..policy };
        assert_eq!(reloaded.set_section_page_border_policy(0, edited), Err(PageSetupError::UnsupportedContent));
        assert_eq!(reloaded.encode(DocumentFormat::Hwpx).unwrap(), before);
    }

    /// G053: every page scope keeps its header/footer inclusion and draws the same border lines
    /// after the file is saved and reopened, and again after the reopened file is saved.
    #[test]
    fn g053_reopened_files_draw_the_same_border_lines_for_each_scope_in_both_formats() {
        let mut source = EngineDocument::create(NewDocument::default()).unwrap();
        source.core.insert_text_native(0, 0, 0, "앞뒤").unwrap();
        source.core.insert_page_break_native(0, 0, 1).unwrap();
        let settings = serde_json::json!({
            "basis": "page", "fillType": "none",
            "borderTop": {"type": 1, "width": 1, "color": "#000000"},
            "borderBottom": {"type": 1, "width": 1, "color": "#000000"},
        });
        source.core.set_page_border_fill_entry_native(0, "both", &settings.to_string()).unwrap();
        let edges = |doc: &EngineDocument, page| {
            let tree = doc.core.build_page_render_tree(page).unwrap();
            let mut positions: Vec<f64> = tree.root.children.iter().filter_map(|node| {
                matches!(node.node_type, RenderNodeType::Line(_)).then_some(node.bbox.y)
            }).collect();
            positions.sort_by(f64::total_cmp);
            positions
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = EngineDocument::open(&source.encode(format).unwrap()).unwrap();
            let plain = [edges(&doc, 0), edges(&doc, 1)];
            let original = doc.section_page_border_policy(0).unwrap();
            assert_eq!(original.pages, PageBorderPages::All, "{format:?}");
            let inclusion = SectionPageBorderPolicy {
                odd: PageBorderInclusion { header: true, footer: false },
                even: PageBorderInclusion { header: false, footer: true },
                ..original
            };
            for (pages, shown) in [
                (PageBorderPages::All, [true, true]),
                (PageBorderPages::FirstOnly, [true, false]),
                (PageBorderPages::ExceptFirst, [false, true]),
            ] {
                let policy = SectionPageBorderPolicy { pages, ..inclusion };
                assert_eq!(doc.set_section_page_border_policy(0, policy), Ok(true), "{format:?} {pages:?}");
                let live = [edges(&doc, 0), edges(&doc, 1)];
                assert_eq!([!live[0].is_empty(), !live[1].is_empty()], shown, "{format:?} {pages:?}");
                if shown[0] {
                    // The odd page includes the header, so its top line moves up; the bottom stays.
                    assert!(live[0][0] < plain[0][0], "{format:?} {pages:?}");
                    assert_eq!(live[0][1], plain[0][1], "{format:?} {pages:?}");
                }
                if shown[1] {
                    // The even page includes the footer, so only its bottom line moves down.
                    assert_eq!(live[1][0], plain[1][0], "{format:?} {pages:?}");
                    assert!(live[1][1] > plain[1][1], "{format:?} {pages:?}");
                }
                let saved = doc.encode(format).unwrap();
                let reopened = EngineDocument::open(&saved).unwrap();
                assert_eq!(reopened.section_page_border_policy(0), Ok(policy), "{format:?} {pages:?}");
                assert_eq!([edges(&reopened, 0), edges(&reopened, 1)], live, "{format:?} {pages:?}");
                let again = EngineDocument::open(&reopened.encode(format).unwrap()).unwrap();
                assert_eq!(again.section_page_border_policy(0), Ok(policy), "{format:?} {pages:?}");
                assert_eq!([edges(&again, 0), edges(&again, 1)], live, "{format:?} {pages:?}");
            }
        }
    }
}
