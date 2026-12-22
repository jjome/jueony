use ::rhwp::model::{
    control::Control, document::Section, paragraph::Paragraph, raw_provenance::{record_digest, section_model_digest},
    shape::{HorzAlign, RectangleControlKind, ShapeObject, TextWrap, VertAlign}, style::FillType,
};
use ::rhwp::renderer::render_tree::{ControlCode, EquationNode, RectangleNode, RenderNode, RenderNodeType};
use ::rhwp::DocumentCore;
use std::ops::Range;

use super::preservation::{
    character_shapes, copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild,
};
use super::{body_paragraph, has_unmapped_annotations, intersect_rects, page_rect, replacement_source, EngineDocument};
use crate::{BodyObject, BodyObjectAddress, BodyObjectKind, BodyParagraph, EditDocumentError, PageBasicRectangle, PageEquation, PageLength, PageTextBox, Rect, RectangleResizeAxis};

pub(super) const TABLE_CAPTION_CELL: usize = 65_534;

#[cfg(test)]
thread_local! {
    static GROUP_SCREEN_RENDER_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl EngineDocument {
    pub(crate) fn replace_direct_group_text_line(
        &mut self, format: crate::DocumentFormat, point: (f64, f64), hit: &crate::DirectGroupTextHit,
        original: &str, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        use ::rhwp::document_core::{FillTemplateRequest, ParagraphBlockPathStep as Step, TemplateBinding, TemplateFillTarget, TemplateScope};
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        if self.core.page_count() != 1 || self.core.document().sections.len() != 1
            || hit.group.anchor.section != 0 || hit.root_bounds.is_none()
            || replacement.is_empty() || replacement.len() > 256
            || replacement.chars().any(char::is_control)
            || !original.chars().map(char::len_utf16).eq(replacement.chars().map(char::len_utf16))
            || self.direct_group_text_view(0, point.0, point.1).as_ref()
                .is_none_or(|(current, text)| current != hit || text != original)
        {
            return Err(unsupported);
        }
        if original == replacement { return Ok(false); }
        let host = hit.group.anchor.paragraph;
        let control = hit.group.control;
        let child = hit.child;
        let expected_layout = |document: &Self| {
            let mut layout = document.layout(crate::PageRange(0..1)).map_err(|_| failed)?;
            let [page] = layout.pages.as_mut_slice() else { return Err(failed); };
            let mut runs = page.text.iter_mut().filter(|run| run.bounds == hit.bounds && run.text == original);
            let run = runs.next().ok_or(failed)?;
            if runs.next().is_some() { return Err(failed); }
            run.text = replacement.to_owned();
            Ok(layout)
        };
        let before = crate::open_document(&self.encode(format).map_err(|_| failed)?).map_err(|_| failed)?;
        let live_layout = expected_layout(self)?;
        let saved_layout = expected_layout(&before.inner)?;
        if live_layout != saved_layout || before.inner.core.document().sections.len() != 1 {
            return Err(unsupported);
        }
        let request = FillTemplateRequest {
            scope: TemplateScope { section_index: 0, start: host, end: host.checked_add(1).ok_or(unsupported)?,
                limits: Default::default() },
            bindings: vec![TemplateBinding {
                key: "text".into(),
                target: TemplateFillTarget::TextRange {
                    path: vec![Step::Paragraph(0), Step::Control(control), Step::Shape, Step::GroupChild(child),
                        Step::TextBox, Step::Paragraph(0)],
                    start: 0, end: original.chars().count(),
                },
            }],
            record: [("text".into(), replacement.to_owned())].into(),
        };
        self.core.preview_fill_template_native(&request).map_err(|_| unsupported)?;
        let checkpoint = self.checkpoint().map_err(|_| failed)?;
        let result = (|| {
            let baseline = self.core.document();
            let expected = copy_section_model(&baseline.sections[0]);
            if !raw_section_can_rebuild(&baseline.sections[0], &expected) { return Err(unsupported); }
            let resources = document_resource_state(baseline);
            let result = self.core.fill_template_native(&request).map_err(|_| failed)?;
            if result.section_index != 0 || result.paragraphs.as_slice() != [host] || result.target_count != 1
                || self.core.document().sections.len() != 1
                || !group_line_edit_preserves_model(&expected, &self.core.document().sections[0], hit, replacement)
                || document_resource_state(self.core.document()) != resources
                || self.layout(crate::PageRange(0..1)).map_err(|_| failed)? != live_layout
                || self.direct_group_text_view(0, point.0, point.1).as_ref()
                    .is_none_or(|(current, text)| current != hit || text != replacement)
            {
                return Err(failed);
            }
            let reopened = crate::open_document(&self.encode(format).map_err(|_| failed)?).map_err(|_| failed)?;
            if reopened.inner.core.document().sections.len() != 1 || !group_line_edit_preserves_model(
                &before.inner.core.document().sections[0], &reopened.inner.core.document().sections[0], hit, replacement,
            ) || document_resource_state(before.inner.core.document()) != document_resource_state(reopened.inner.core.document())
                || reopened.inner.layout(crate::PageRange(0..1)).map_err(|_| failed)? != saved_layout
                || reopened.direct_group_text_view(0, point.0, point.1).as_ref()
                    .is_none_or(|(current, text)| current != hit || text != replacement)
            {
                return Err(failed);
            }
            Ok(true)
        })();
        let restored = result.is_ok() || self.restore_checkpoint(&checkpoint).is_ok();
        let _ = self.discard_checkpoint(&checkpoint);
        if restored { result } else { Err(EditDocumentError::RecoveryFailed) }
    }

    pub(crate) fn delete_inline_equation(
        &mut self, format: crate::DocumentFormat, page: u32, owner: BodyObjectAddress, original: &str,
    ) -> Result<(), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let BodyObjectAddress { anchor, control } = owner;
        if page != 0 || anchor.section != 0 {
            return Err(unsupported);
        }

        let expected_section = |document: &::rhwp::model::document::Document| {
            let [section] = document.sections.as_slice() else { return Err(unsupported); };
            if document.header.encrypted || document.header.distribution || document.provenance.hwp3_lineage {
                return Err(unsupported);
            }
            let mut expected = copy_section_model(section);
            if !raw_section_can_rebuild(section, &expected) {
                return Err(unsupported);
            }
            let parent = expected.paragraphs.get_mut(anchor.paragraph).ok_or(unsupported)?;
            let Some(Control::Equation(equation)) = parent.controls.get(control) else {
                return Err(unsupported);
            };
            if parent.text.is_empty() || !parent.has_para_text || !parent.field_ranges.is_empty()
                || control != parent.controls.len() - 1
                || parent.control_text_positions().get(control) != Some(&parent.text.chars().count())
                || equation.script != original || !equation.common.treat_as_char || equation.common.locked
                || equation.attr & 1 != 0 || equation.eqedit & 1 != 0
                || parent.ctrl_data_records.get(control).is_some_and(Option::is_some)
            {
                return Err(unsupported);
            }
            parent.char_count = parent.char_count.checked_sub(8).ok_or(unsupported)?;
            parent.controls.pop();
            if control < parent.ctrl_data_records.len() {
                parent.ctrl_data_records.remove(control);
            }
            Ok(expected)
        };
        let matches_section = |mut expected: Section, actual: &Section| {
            let Some(actual_parent) = actual.paragraphs.get(anchor.paragraph) else { return false; };
            let parent = &mut expected.paragraphs[anchor.paragraph];
            // Deleting the final control may rebuild its host's cached line and shape-control bit.
            parent.line_segs.clone_from(&actual_parent.line_segs);
            parent.control_mask = (parent.control_mask & !(1 << 11)) | (actual_parent.control_mask & (1 << 11));
            section_model_digest(&expected) == section_model_digest(actual)
        };
        let layout = |document: &Self, before: bool| {
            let mut projection = document.layout(crate::PageRange(0..1)).map_err(|_| failed)?;
            let [page] = projection.pages.as_mut_slice() else { return Err(failed); };
            if document.core.page_count() != 1 {
                return Err(unsupported);
            }
            let mut matches = page.equations.iter().enumerate().filter(|(_, equation)| equation.owner == owner);
            match matches.next() {
                Some((index, equation)) if before && matches.next().is_none()
                    && equation.script == original && equation.svg_content.is_some() => { page.equations.remove(index); }
                None if !before => {}
                _ => return Err(failed),
            }
            Ok(projection)
        };
        let reopen = |document: &Self| {
            let bytes = document.encode(format).map_err(|_| failed)?;
            crate::open_document(&bytes).map_err(|_| failed)
        };
        let expected_live = expected_section(self.core.document())?;
        let live_layout = layout(self, true)?;
        let live_resources = document_resource_state(self.core.document());
        let saved_before = reopen(self)?;
        let expected_saved = expected_section(saved_before.inner.core.document())?;
        let saved_layout = layout(&saved_before.inner, true)?;
        let saved_resources = document_resource_state(saved_before.inner.core.document());
        let checkpoint = self.checkpoint().map_err(|_| failed)?;
        let result = (|| {
            self.core.delete_equation_control_native(0, anchor.paragraph, control).map_err(|_| failed)?;
            let live = self.core.document();
            let [section] = live.sections.as_slice() else { return Err(failed); };
            if !matches_section(expected_live, section) || document_resource_state(live) != live_resources
                || layout(self, false)? != live_layout
            {
                return Err(failed);
            }
            let saved = reopen(self)?;
            let saved_model = saved.inner.core.document();
            let [section] = saved_model.sections.as_slice() else { return Err(failed); };
            if !matches_section(expected_saved, section) || document_resource_state(saved_model) != saved_resources
                || layout(&saved.inner, false)? != saved_layout
            {
                return Err(failed);
            }
            Ok(())
        })();
        let restored = result.is_ok() || self.restore_checkpoint(&checkpoint).is_ok();
        let _ = self.discard_checkpoint(&checkpoint);
        if restored { result } else { Err(EditDocumentError::RecoveryFailed) }
    }

    pub(crate) fn replace_inline_equation_script(
        &mut self, format: crate::DocumentFormat, page: u32, owner: BodyObjectAddress,
        original: &str, script: &str,
    ) -> Result<bool, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let BodyObjectAddress { anchor, control } = owner;
        if page != 0 || anchor.section != 0 || script.trim().is_empty()
            || script.len() > 4096 || script.chars().any(char::is_control)
        {
            return Err(unsupported);
        }

        let normalized_layout = |document: &Self, expected_script: &str| {
            if document.core.page_count() != 1 {
                return Err(unsupported);
            }
            let mut layout = document.layout(crate::PageRange(0..1)).map_err(|_| failed)?;
            let [page] = layout.pages.as_mut_slice() else { return Err(failed); };
            let mut equations = page.equations.iter_mut().filter(|equation| equation.owner == owner);
            let equation = equations.next().ok_or(unsupported)?;
            if equations.next().is_some() || equation.script != expected_script
                || equation.svg_content.as_ref().is_none_or(String::is_empty)
            {
                return Err(failed);
            }
            equation.script.clear();
            equation.svg_content = None;
            Ok(layout)
        };
        let expected_section = |document: &::rhwp::model::document::Document| {
            let [section] = document.sections.as_slice() else { return Err(unsupported); };
            if document.header.encrypted || document.header.distribution || document.provenance.hwp3_lineage {
                return Err(unsupported);
            }
            let mut expected = copy_section_model(section);
            if !raw_section_can_rebuild(section, &expected) {
                return Err(unsupported);
            }
            let paragraph = expected.paragraphs.get_mut(anchor.paragraph).ok_or(unsupported)?;
            let Some(Control::Equation(equation)) = paragraph.controls.get_mut(control) else {
                return Err(unsupported);
            };
            let common = &equation.common;
            if equation.script != original || !common.treat_as_char || common.locked
                || equation.attr & 1 != 0 || equation.eqedit & 1 != 0
            {
                return Err(unsupported);
            }
            let size = (common.width, common.height);
            let (width, height) = ::rhwp::renderer::equation::intrinsic_size_hwp(script, equation.font_size);
            if width == 0 || height == 0 || width > size.0 || height > size.1 {
                return Err(unsupported);
            }
            equation.script = script.to_owned();
            if equation.raw_ctrl_seal.is_none() {
                equation.raw_ctrl_data.clear();
            }
            Ok((section_model_digest(&expected), size))
        };

        let (expected_live, (width, height)) = expected_section(self.core.document())?;
        let live_layout = normalized_layout(self, original)?;
        if original == script {
            return Ok(false);
        }
        let reopen = |document: &Self| {
            let bytes = document.encode(format).map_err(|_| failed)?;
            crate::open_document(&bytes).map_err(|_| failed)
        };
        let saved_before = reopen(self)?;
        let (expected_saved, _) = expected_section(saved_before.inner.core.document())?;
        let saved_layout = normalized_layout(&saved_before.inner, original)?;
        let live_resources = document_resource_state(self.core.document());
        let saved_resources = document_resource_state(saved_before.inner.core.document());
        let properties = serde_json::json!({ "script": script, "width": width, "height": height }).to_string();

        let checkpoint = self.checkpoint().map_err(|_| failed)?;
        let result = (|| {
            self.core.set_equation_properties_native(0, anchor.paragraph, control, None, None, &properties)
                .map_err(|_| failed)?;
            let live = self.core.document();
            let [live_section] = live.sections.as_slice() else { return Err(failed); };
            if section_model_digest(live_section) != expected_live
                || document_resource_state(live) != live_resources
                || normalized_layout(self, script)? != live_layout
            {
                return Err(failed);
            }
            let saved = reopen(self)?;
            let saved_model = saved.inner.core.document();
            let [saved_section] = saved_model.sections.as_slice() else { return Err(failed); };
            if section_model_digest(saved_section) != expected_saved
                || document_resource_state(saved_model) != saved_resources
                || normalized_layout(&saved.inner, script)? != saved_layout
            {
                return Err(failed);
            }
            Ok(true)
        })();
        let restored = result.is_ok() || self.restore_checkpoint(&checkpoint).is_ok();
        let _ = self.discard_checkpoint(&checkpoint);
        if restored { result } else { Err(EditDocumentError::RecoveryFailed) }
    }

    pub(crate) fn insert_clipboard_equation(
        &mut self, at: crate::TextPosition, format: crate::DocumentFormat, script: &str,
    ) -> Result<(), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        if script.trim().is_empty() || script.len() > 4096 || script.chars().any(char::is_control) {
            return Err(unsupported);
        }
        let parent = super::structurally_editable_paragraph(&self.core, at.paragraph)?;
        // Append at the body paragraph's text end, after existing section controls.
        if at.byte != parent.text.len() { return Err(unsupported); }
        let offset = parent.text.chars().count();
        let control = parent.controls.len();
        let char_count = parent.char_count.checked_add(8).ok_or(unsupported.clone())?;
        let styles = character_shapes(parent).ok_or(unsupported.clone())?;
        let BodyParagraph { section, paragraph } = at.paragraph;
        let document = self.core.document();
        if document.header.encrypted || document.header.distribution || document.provenance.hwp3_lineage {
            return Err(unsupported);
        }
        let original = &document.sections[section];
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) { return Err(unsupported); }
        expected.paragraphs[paragraph].align_ctrl_data_records();
        let resources = document_resource_state(document);
        let neighbors = other_section_state(document, section);
        let verify_equation = |parent: &Paragraph| {
            matches!(parent.controls.get(control), Some(Control::Equation(equation))
                if equation.script == script && equation.common.treat_as_char
                    && equation.common.width > 0 && equation.common.height > 0)
                && parent.control_text_positions().get(control) == Some(&offset)
                && parent.controls.len() == control + 1
        };
        self.atomic_edit(|core| {
            core.insert_equation_native(section, paragraph, offset, script, 1_000, 0).map_err(|_| failed.clone())?;
            let document = core.document();
            let Some(Control::Equation(inserted)) = document.sections[section].paragraphs[paragraph].controls.get(control)
                else { return Err(failed); };
            if document.sections.iter().flat_map(|section| &section.paragraphs)
                .flat_map(|paragraph| &paragraph.controls).filter(|item| {
                    matches!(item, Control::Equation(equation) if equation.common.instance_id == inserted.common.instance_id)
                }).count() != 1
            {
                return Err(failed);
            }
            let mut actual = copy_section_model(&document.sections[section]);
            let parent = &mut actual.paragraphs[paragraph];
            if !verify_equation(parent) || parent.char_count != char_count
                || character_shapes(parent).as_ref() != Some(&styles)
                || parent.ctrl_data_records.get(control).is_none_or(Option::is_some)
            {
                return Err(failed.clone());
            }
            parent.controls.remove(control);
            parent.ctrl_data_records.remove(control);
            let before = &mut expected.paragraphs[paragraph];
            if parent.control_mask != (before.control_mask | (1 << 11)) || !parent.has_para_text {
                return Err(failed.clone());
            }
            before.char_count = parent.char_count;
            before.control_mask = parent.control_mask;
            before.has_para_text = parent.has_para_text;
            before.char_offsets.clone_from(&parent.char_offsets);
            before.char_shapes.clone_from(&parent.char_shapes);
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                before.line_segs.clone_from(&after.line_segs);
                before.layout_only_fill_lines = after.layout_only_fill_lines;
                before.hwpx_axis_shift = after.hwpx_axis_shift;
            }
            if section_model_digest(&actual) != section_model_digest(&expected)
                || document_resource_state(document) != resources || other_section_state(document, section) != neighbors
            {
                return Err(failed.clone());
            }
            let exported = match format {
                crate::DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
                crate::DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
            }.map_err(|_| failed.clone())?;
            if !exported.content_loss().is_empty() { return Err(failed.clone()); }
            let reopened = crate::open_document(&exported.into_bytes()).map_err(|_| failed.clone())?;
            if !body_paragraph(&reopened.inner.core, at.paragraph).is_some_and(|saved| {
                verify_equation(saved) && saved.text == expected.paragraphs[paragraph].text
                    && character_shapes(saved).as_ref() == Some(&styles)
            }) {
                return Err(failed.clone());
            }
            Ok(())
        })
    }

    pub(crate) fn direct_group_text_hit(
        &self, page: u32, x: f64, y: f64,
    ) -> Option<crate::DirectGroupTextHit> {
        self.with_group_run(page, x, y, |node, clip, path| {
            self.direct_group_run(node, clip, path, false).map(|(hit, _)| hit)
        })
    }

    pub(crate) fn direct_group_text_view(&self, page: u32, x: f64, y: f64) -> Option<(crate::DirectGroupTextHit, String)> {
        let model = self.core.document();
        if model.header.encrypted || model.header.distribution || model.provenance.hwp3_lineage {
            return None;
        }
        self.with_group_run(page, x, y, |node, clip, path| {
            self.direct_group_run(node, clip, path, true).map(|(hit, text)| (hit, text.to_owned()))
        })
    }

    pub(crate) fn nested_group_text_hit(&self, page: u32, x: f64, y: f64) -> Option<crate::NestedGroupTextHit> {
        self.with_group_run(page, x, y, |node, clip, path| {
            self.nested_group_run(node, clip, path, false).map(|(hit, _)| hit)
        })
    }

    pub(crate) fn nested_group_text_view(&self, page: u32, x: f64, y: f64)
        -> Option<(crate::NestedGroupTextHit, String)> {
        let model = self.core.document();
        if model.header.encrypted || model.header.distribution || model.provenance.hwp3_lineage {
            return None;
        }
        self.with_group_run(page, x, y, |node, clip, path| {
            self.nested_group_run(node, clip, path, true).map(|(hit, text)| (hit, text.to_owned()))
        })
    }

    pub(crate) fn group_text_hit(&self, page: u32, x: f64, y: f64) -> Option<crate::GroupTextHit> {
        self.with_group_run(page, x, y, |node, clip, path| {
            self.direct_group_run(node, clip, path, false).map(|(hit, _)| crate::GroupTextHit::Direct(hit))
                .or_else(|| self.nested_group_run(node, clip, path, false).map(|(hit, _)| crate::GroupTextHit::Nested(hit)))
        })
    }

    pub(super) fn with_group_run<T>(
        &self, page: u32, x: f64, y: f64,
        resolve: impl FnOnce(&RenderNode, Rect, &[&RenderNode]) -> Option<T>,
    ) -> Option<T> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        #[cfg(test)]
        GROUP_SCREEN_RENDER_COUNT.with(|count| count.set(count.get() + 1));
        let tree = self.core.build_page_render_tree(page).ok()?;
        let mut runs = Vec::new();
        collect_group_hit_runs(&tree.root, page_rect(tree.root.bbox), x, y, &mut Vec::new(), &mut runs);
        let [(node, clip, path)] = runs.as_slice() else { return None; };
        resolve(node, *clip, path)
    }

    fn direct_group_run(
        &self, node: &RenderNode, clip: Rect, path: &[&RenderNode], whole_story: bool,
    ) -> Option<(crate::DirectGroupTextHit, &str)> {
        let (group_node, rectangle, root_float) = direct_group_hit_ancestors(path)?;
        let RenderNodeType::Group(rendered_group) = &group_node.node_type else { return None; };
        let marker = rectangle.direct_group_rectangle_source()?;
        if (rendered_group.section_index, rendered_group.para_index, rendered_group.control_index)
            != (Some(marker.section), Some(marker.paragraph), Some(marker.control))
            || group_node.children.iter().filter(|child|
                child.direct_group_rectangle_source() == Some(marker)).count() != 1
        {
            return None;
        }
        let owner = BodyObjectAddress {
            anchor: BodyParagraph { section: marker.section, paragraph: marker.paragraph },
            control: marker.control,
        };
        let host = body_paragraph(&self.core, owner.anchor)?;
        let Control::Shape(shape) = host.controls.get(owner.control)? else { return None; };
        let ShapeObject::Group(group) = shape.as_ref() else { return None; };
        if root_float && shape.common().treat_as_char {
            return None;
        }
        let ShapeObject::Rectangle(leaf) = group.children.get(marker.child)? else { return None; };
        let [paragraph] = leaf.drawing.text_box.as_ref()?.paragraphs.as_slice() else { return None; };
        let (utf16, bounds) = verified_group_run(paragraph, node, clip, rectangle, owner)?;
        if whole_story {
            let complete = paragraph.text.encode_utf16().take(4097).count();
            if utf16 != (0..complete) || complete > 4096 || !plain_text_box_paragraph(paragraph)
                || group.common.locked || leaf.common.locked || group.caption.is_some() || leaf.drawing.caption.is_some()
                || [&group.shape_attr, &leaf.drawing.shape_attr].iter().any(|shape| {
                    shape.rotation_angle != 0 || shape.horz_flip || shape.vert_flip
                })
            {
                return None;
            }
        }
        let root_bounds = Some(page_rect(group_node.bbox))
            .filter(|root| !group.common.locked && group.caption.is_none()
                && group.shape_attr.rotation_angle == 0 && !group.shape_attr.horz_flip && !group.shape_attr.vert_flip
                && [root.x, root.y, root.width, root.height].into_iter().all(f64::is_finite)
                && root.width > 0.0 && root.height > 0.0
                && root.x <= bounds.x && root.y <= bounds.y
                && bounds.x + bounds.width <= root.x + root.width && bounds.y + bounds.height <= root.y + root.height
                && root.x >= clip.x && root.y >= clip.y
                && root.x + root.width <= clip.x + clip.width && root.y + root.height <= clip.y + clip.height);
        Some((crate::DirectGroupTextHit { group: owner, child: marker.child, utf16, bounds, root_bounds }, &paragraph.text))
    }

    fn nested_group_run(
        &self, node: &RenderNode, clip: Rect, path: &[&RenderNode], whole_story: bool,
    ) -> Option<(crate::NestedGroupTextHit, &str)> {
        let [root, tail @ ..] = path else { return None; };
        if !matches!(&root.node_type, RenderNodeType::Page(_)) {
            return None;
        }
        let (objects, root_float) = match tail {
            [body, column, objects @ ..]
                if matches!(&body.node_type, RenderNodeType::Body { clip_rect: Some(_) })
                    && matches!(&column.node_type, RenderNodeType::Column(_)) => (objects, false),
            _ => (tail, true),
        };
        let [outer, inner, rectangle, story @ ..] = objects else { return None; };
        if !matches!(&rectangle.node_type, RenderNodeType::Rectangle(_))
            || !story.iter().all(|node| matches!(&node.node_type,
                RenderNodeType::TextBox | RenderNodeType::TextLine(_)))
        {
            return None;
        }
        let marker = rectangle.nested_group_rectangle_source()?;
        let address = (Some(marker.section), Some(marker.paragraph), Some(marker.control));
        for group in [outer, inner] {
            let RenderNodeType::Group(rendered) = &group.node_type else { return None; };
            if (rendered.section_index, rendered.para_index, rendered.control_index) != address {
                return None;
            }
        }
        let [only_leaf] = inner.children.as_slice() else { return None; };
        if !std::ptr::eq(only_leaf, *rectangle)
            || outer.children.iter().filter(|group| {
                group.children.iter().any(|leaf| leaf.nested_group_rectangle_source() == Some(marker))
            }).count() != 1
        {
            return None;
        }
        let owner = BodyObjectAddress {
            anchor: BodyParagraph { section: marker.section, paragraph: marker.paragraph },
            control: marker.control,
        };
        let host = body_paragraph(&self.core, owner.anchor)?;
        let Control::Shape(shape) = host.controls.get(owner.control)? else { return None; };
        let ShapeObject::Group(outer) = shape.as_ref() else { return None; };
        if root_float && shape.common().treat_as_char {
            return None;
        }
        let [outer_index, 0] = marker.children else { return None; };
        let ShapeObject::Group(inner) = outer.children.get(outer_index)? else { return None; };
        let [ShapeObject::Rectangle(leaf)] = inner.children.as_slice() else { return None; };
        let [paragraph] = leaf.drawing.text_box.as_ref()?.paragraphs.as_slice() else { return None; };
        let (utf16, bounds) = verified_group_run(paragraph, node, clip, rectangle, owner)?;
        if whole_story {
            let complete = paragraph.text.encode_utf16().take(4097).count();
            if utf16 != (0..complete) || complete > 4096 || !plain_text_box_paragraph(paragraph)
                || outer.common.locked || inner.common.locked || leaf.common.locked
                || outer.caption.is_some() || inner.caption.is_some() || leaf.drawing.caption.is_some()
                || [&outer.shape_attr, &inner.shape_attr, &leaf.drawing.shape_attr].iter().any(|shape| {
                    shape.rotation_angle != 0 || shape.horz_flip || shape.vert_flip
                })
            {
                return None;
            }
        }
        Some((crate::NestedGroupTextHit { group: owner, children: marker.children, utf16, bounds }, &paragraph.text))
    }
}

fn group_line_edit_preserves_model(
    before: &Section, after: &Section,
    hit: &crate::DirectGroupTextHit, replacement: &str,
) -> bool {
    fn line<'a>(section: &'a mut Section, hit: &crate::DirectGroupTextHit) -> Option<&'a mut Paragraph> {
        let Control::Shape(shape) = section.paragraphs.get_mut(hit.group.anchor.paragraph)?.controls.get_mut(hit.group.control)?
            else { return None; };
        let ShapeObject::Group(group) = shape.as_mut() else { return None; };
        let ShapeObject::Rectangle(leaf) = group.children.get_mut(hit.child)? else { return None; };
        let [line] = leaf.drawing.text_box.as_mut()?.paragraphs.as_mut_slice() else { return None; };
        Some(line)
    }
    let mut baseline = copy_section_model(before);
    let mut actual = copy_section_model(after);
    let (Some(original), Some(edited)) = (line(&mut baseline, hit), line(&mut actual, hit)) else { return false; };
    if edited.text != replacement || !plain_text_box_paragraph(edited) || original.para_shape_id != edited.para_shape_id
        || original.style_id != edited.style_id || character_shapes(original) != character_shapes(edited)
    {
        return false;
    }
    *edited = original.clone();
    section_model_digest(&baseline) == section_model_digest(&actual)
}

pub(super) fn verified_group_run(
    paragraph: &Paragraph, node: &RenderNode, clip: Rect, rectangle: &RenderNode, owner: BodyObjectAddress,
) -> Option<(Range<usize>, Rect)> {
    if !paragraph.controls.is_empty() || has_unmapped_annotations(paragraph)
        || paragraph.text.chars().any(char::is_control)
    {
        return None;
    }
    let RenderNodeType::TextRun(run) = &node.node_type else { return None; };
    if run.is_vertical || run.rotation != 0.0 || run.display_text.is_some()
        || run.char_overlap.is_some()
    {
        return None;
    }
    let context = run.cell_context.as_ref()?;
    let [entry] = context.path.as_slice() else { return None; };
    if !context.in_textbox || context.parent_para_index != owner.anchor.paragraph
        || entry.control_index != owner.control || entry.cell_index != 0
        || entry.cell_para_index != 0
    {
        return None;
    }
    let utf16 = verified_group_run_range(&paragraph.text, run.char_start?, &run.text)?;
    let bounds = page_rect(node.bbox);
    let clip = intersect_rects(clip, page_rect(rectangle.bbox))?;
    let contains_run = intersect_rects(clip, bounds).is_some()
        && clip.x <= bounds.x && clip.y <= bounds.y
        && bounds.x + bounds.width <= clip.x + clip.width
        && bounds.y + bounds.height <= clip.y + clip.height;
    contains_run.then_some((utf16, bounds))
}

fn direct_group_hit_ancestors<'a>(
    path: &[&'a RenderNode],
) -> Option<(&'a RenderNode, &'a RenderNode, bool)> {
    let [root, tail @ ..] = path else { return None; };
    if !matches!(&root.node_type, RenderNodeType::Page(_)) {
        return None;
    }
    let (objects, root_float) = match tail {
        [body, column, objects @ ..]
            if matches!(&body.node_type, RenderNodeType::Body { clip_rect: Some(_) })
                && matches!(&column.node_type, RenderNodeType::Column(_)) => (objects, false),
        _ => (tail, true),
    };
    let [group, rectangle, story @ ..] = objects else { return None; };
    if !matches!(&group.node_type, RenderNodeType::Group(_))
        || !matches!(&rectangle.node_type, RenderNodeType::Rectangle(_))
        || !story.iter().all(|node| matches!(&node.node_type,
            RenderNodeType::TextBox | RenderNodeType::TextLine(_)))
    {
        return None;
    }
    Some((*group, *rectangle, root_float))
}

fn verified_group_run_range(source: &str, scalar_start: usize, rendered: &str) -> Option<Range<usize>> {
    if rendered.is_empty() {
        return None;
    }
    let mut chars = source.chars();
    let mut start16 = 0;
    for _ in 0..scalar_start {
        start16 += chars.next()?.len_utf16();
    }
    let mut end16 = start16;
    for scalar in rendered.chars() {
        if chars.next()? != scalar {
            return None;
        }
        end16 += scalar.len_utf16();
    }
    Some(start16..end16)
}

fn collect_group_hit_runs<'a>(
    node: &'a RenderNode, mut clip: Rect, x: f64, y: f64,
    ancestors: &mut Vec<&'a RenderNode>, hits: &mut Vec<(&'a RenderNode, Rect, Vec<&'a RenderNode>)>,
) {
    if !node.visible || node.editor_only || hits.len() > 1 {
        return;
    }
    if let RenderNodeType::Body { clip_rect: Some(body) } = &node.node_type {
        let Some(body_clip) = intersect_rects(clip, page_rect(*body)) else { return; };
        clip = body_clip;
    }
    if let RenderNodeType::TextRun(run) = &node.node_type {
        if !run.display_or_text().is_empty() {
            let contains = |ink: Rect| {
                x >= ink.x && x < ink.x + ink.width && y >= ink.y && y < ink.y + ink.height
            };
            if intersect_rects(clip, page_rect(node.bbox)).is_some_and(contains) {
                hits.push((node, clip, ancestors.clone()));
            }
        }
    }
    ancestors.push(node);
    for child in &node.children {
        collect_group_hit_runs(child, clip, x, y, ancestors, hits);
    }
    ancestors.pop();
}

impl EngineDocument {
    pub(super) fn style_order_direct_rectangle(&self) -> Result<(BodyObjectAddress, u8), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let model = self.core.document();
        let [section] = model.sections.as_slice() else { return Err(unsupported); };
        let plain_section = |def: &::rhwp::model::document::SectionDef| {
            def.master_pages.is_empty() && def.extra_child_records.is_empty()
                && def.raw_ctrl_extra.iter().all(|&byte| byte == 0)
        };
        if self.core.page_count() != 1 || model.header.encrypted || model.header.distribution
            || !plain_section(&section.section_def)
        {
            return Err(unsupported);
        }
        let mut owner = None;
        for (paragraph, host) in section.paragraphs.iter().enumerate() {
            if has_unmapped_annotations(host) || host.text.chars().any(char::is_control)
                || host.ctrl_data_records.iter().any(Option::is_some)
                || usize::from(host.style_id) >= model.doc_info.styles.len()
            {
                return Err(unsupported);
            }
            for (control, node) in host.controls.iter().enumerate() {
                match node {
                    Control::SectionDef(def) if plain_section(def) => {}
                    Control::ColumnDef(def) if def.column_count == 1 => {}
                    Control::Shape(_) if owner.is_none() => {
                        owner = Some(BodyObjectAddress { anchor: BodyParagraph { section: 0, paragraph }, control });
                    }
                    _ => return Err(unsupported),
                }
            }
        }
        let owner = owner.ok_or(unsupported)?;
        let Control::Shape(shape) = &section.paragraphs[owner.anchor.paragraph].controls[owner.control]
        else { return Err(unsupported); };
        let ShapeObject::Rectangle(rectangle) = shape.as_ref() else { return Err(unsupported); };
        let story = rectangle.drawing.text_box.as_ref().ok_or(unsupported)?;
        let [leaf] = story.paragraphs.as_slice() else { return Err(unsupported); };
        if !plain_text_box_paragraph(leaf) || leaf.text.is_empty()
            || leaf.ctrl_data_records.iter().any(Option::is_some)
            || leaf.style_id == 0 || !model.doc_info.styles.get(usize::from(leaf.style_id))
                .is_some_and(|style| style.style_type == 0)
        {
            return Err(unsupported);
        }
        let page = self.project_page(0, true).map_err(|_| EditDocumentError::EditFailed)?;
        let [rendered] = page.text_boxes.as_slice() else { return Err(unsupported); };
        if rendered.owner != owner || !rendered.restorable_selection
            || !rendered.story_runs.is_some_and(|runs| runs.count > 0
                && runs.utf16_len as usize == leaf.text.encode_utf16().count())
        {
            return Err(unsupported);
        }
        Ok((owner, leaf.style_id))
    }
}

pub(super) fn rectangle_style_paragraph_mut(control: &mut Control) -> Option<&mut Paragraph> {
    let Control::Shape(shape) = control else { return None; };
    let ShapeObject::Rectangle(rectangle) = shape.as_mut() else { return None; };
    let [paragraph] = rectangle.drawing.text_box.as_mut()?.paragraphs.as_mut_slice() else { return None; };
    Some(paragraph)
}

#[cfg(test)]
#[path = "rectangle_fragment_probe.rs"]
mod rectangle_fragment_probe;

#[path = "caption_tail.rs"]
mod caption_tail;
pub(super) use caption_tail::style_order_caption_line;

pub(super) enum BasicRectangles {
    Single(PageBasicRectangle),
    Pair([PageBasicRectangle; 2]),
    Triple([PageBasicRectangle; 3]),
    /// Four to thirty-two independently selectable rectangles in address order.
    Set(Vec<PageBasicRectangle>),
}

pub(crate) const MAX_BASIC_RECTANGLE_SET: usize = 32;

pub(super) fn preview_basic_rectangles(
    core: &DocumentCore, root: &RenderNode, page: Rect,
) -> Option<BasicRectangles> {
    let (section, clip, candidates) = basic_rectangle_candidates(root, page)?;
    let project = |node: &RenderNode| project_basic_rectangle(core, root, section, node, clip);
    match candidates.as_slice() {
        [node] => Some(BasicRectangles::Single(project(node)?)),
        [first, second] => {
            let mut pair = [project(first)?, project(second)?];
            match rectangle_key(&pair[0]).cmp(&rectangle_key(&pair[1])) {
                std::cmp::Ordering::Less => {}
                std::cmp::Ordering::Equal => return None,
                std::cmp::Ordering::Greater => pair.swap(0, 1),
            }
            Some(BasicRectangles::Pair(pair))
        }
        [_, _, _] => project_basic_rectangle_triple(core, root, section, clip, &candidates).map(BasicRectangles::Triple),
        many if (4..=MAX_BASIC_RECTANGLE_SET).contains(&many.len()) =>
            project_basic_rectangle_set(core, root, section, clip, many).map(BasicRectangles::Set),
        _ => None,
    }
}

/// Every candidate must pass the single-rectangle projection and stay unlocked,
/// so a page either exposes its complete eligible set or none of it.
fn project_basic_rectangle_set(
    core: &DocumentCore, root: &RenderNode, section: usize, clip: Rect, candidates: &[&RenderNode],
) -> Option<Vec<PageBasicRectangle>> {
    if !(4..=MAX_BASIC_RECTANGLE_SET).contains(&candidates.len()) {
        return None;
    }
    let mut set = Vec::with_capacity(candidates.len());
    for node in candidates {
        let projected = project_basic_rectangle(core, root, section, node, clip)?;
        let host = body_paragraph(core, projected.owner.anchor)?;
        let Control::Shape(shape) = host.controls.get(projected.owner.control)? else { return None };
        if shape.common().locked || shape.common().size_protect {
            return None;
        }
        set.push(projected);
    }
    set.sort_by_key(rectangle_key);
    set.windows(2).all(|pair| pair[0].owner != pair[1].owner).then_some(set)
}

fn rectangle_key(rectangle: &PageBasicRectangle) -> (usize, usize, usize) {
    (rectangle.owner.anchor.section, rectangle.owner.anchor.paragraph, rectangle.owner.control)
}

fn basic_rectangle_candidates(root: &RenderNode, page: Rect) -> Option<(usize, Rect, Vec<&RenderNode>)> {
    let RenderNodeType::Page(info) = &root.node_type else { return None };
    let mut bodies = root.children.iter().filter(|node| matches!(node.node_type, RenderNodeType::Body { .. }));
    let body = bodies.next()?;
    let RenderNodeType::Body { clip_rect } = body.node_type else { return None };
    if bodies.next().is_some() || !body.visible || body.editor_only {
        return None;
    }
    let mut candidates = Vec::new();
    body_rectangles(body, &mut candidates);
    candidates.extend(root.children.iter().filter(|node| {
        node.visible && !node.editor_only && is_independent_rectangle(node)
            && node.layer.is_some_and(|layer| !layer.master_page)
    }));
    let clip = intersect_rects(page_rect(clip_rect.unwrap_or(body.bbox)), page)?;
    Some((info.section_index, clip, candidates))
}

fn preview_basic_rectangle_triple(core: &DocumentCore, root: &RenderNode) -> Option<[PageBasicRectangle; 3]> {
    let (section, clip, candidates) = basic_rectangle_candidates(root, page_rect(root.bbox))?;
    project_basic_rectangle_triple(core, root, section, clip, &candidates)
}

fn project_basic_rectangle_triple(
    core: &DocumentCore, root: &RenderNode, section: usize, clip: Rect, candidates: &[&RenderNode],
) -> Option<[PageBasicRectangle; 3]> {
    let [first, second, third] = candidates else { return None };
    let project = |node: &RenderNode| {
        let projected = project_basic_rectangle(core, root, section, node, clip)?;
        let host = body_paragraph(core, projected.owner.anchor)?;
        let Control::Shape(shape) = host.controls.get(projected.owner.control)? else { return None };
        (!shape.common().locked && !shape.common().size_protect).then_some(projected)
    };
    let mut triple = [project(first)?, project(second)?, project(third)?];
    triple.sort_by_key(rectangle_key);
    (triple[0].owner != triple[1].owner && triple[1].owner != triple[2].owner).then_some(triple)
}

fn project_basic_rectangle(
    core: &DocumentCore, root: &RenderNode, section: usize, node: &RenderNode, clip: Rect,
) -> Option<PageBasicRectangle> {
    let RenderNodeType::Rectangle(rect) = &node.node_type else { return None };
    let anchor = BodyParagraph { section: rect.section_index?, paragraph: rect.para_index? };
    let control = rect.control_index?;
    if anchor.section != section || !node.children.is_empty() || rect.transform.has_transform()
        || rect.corner_radius != 0.0 || rect.cell_index.is_some() || rect.cell_para_index.is_some()
        || rect.outer_table_control_index.is_some()
    {
        return None;
    }
    let Control::Shape(shape) = body_paragraph(core, anchor)?.controls.get(control)? else { return None };
    let ShapeObject::Rectangle(source) = shape.as_ref() else { return None };
    let drawing = &source.drawing;
    let component = &drawing.shape_attr;
    if component.group_level != 0 || component.rotation_angle != 0 || component.horz_flip || component.vert_flip
        || component.render_sx != 1.0 || component.render_sy != 1.0
        || [component.render_tx, component.render_ty, component.render_b, component.render_c] != [0.0; 4]
        || drawing.text_box.is_some() || drawing.caption.is_some()
        || !matches!(source.common.text_wrap, TextWrap::Square | TextWrap::TopAndBottom)
        || !matches!(drawing.fill.fill_type, FillType::None | FillType::Solid)
        || drawing.fill.gradient.is_some() || drawing.fill.image.is_some()
        || drawing.border_line.outline_style != 0 || drawing.border_line.attr & (0xfff << 10) != 0
        || drawing.border_line.attr & 0x3f > 1
        || rect.style.stroke_color.is_some_and(|color| color >> 24 != 0)
        || rect.gradient.is_some() || rect.style.pattern.is_some() || rect.style.shadow.is_some()
        || rect.style.opacity != 1.0
    {
        return None;
    }
    let fill = rect.style.fill_color.map(super::page_background::rgb);
    let stroke = rect.style.stroke_color.map(|color| (super::page_background::rgb(color), rect.style.stroke_width));
    if fill.is_none() && stroke.is_none() {
        return None;
    }
    let pad = stroke.map_or(0.0, |(_, width)| width / 2.0);
    let bounds = page_rect(node.bbox);
    let ink = Rect { x: bounds.x - pad, y: bounds.y - pad, width: bounds.width + 2.0 * pad, height: bounds.height + 2.0 * pad };

    if ![ink.x, ink.y, ink.width, ink.height].into_iter().all(f64::is_finite)
        || bounds.width <= 0.0 || bounds.height <= 0.0
        || ink.x < clip.x || ink.y < clip.y || ink.x + ink.width > clip.x + clip.width
        || ink.y + ink.height > clip.y + clip.height || overlaps_rectangle(root, node.id, ink)
    {
        return None;
    }
    Some(PageBasicRectangle { owner: BodyObjectAddress { anchor, control }, bounds, fill, stroke })
}

fn body_rectangles<'a>(node: &'a RenderNode, candidates: &mut Vec<&'a RenderNode>) {
    if !node.visible || node.editor_only {
        return;
    }
    match node.node_type {
        RenderNodeType::Body { .. } | RenderNodeType::Column(_) | RenderNodeType::TextLine(_) =>
            node.children.iter().for_each(|child| body_rectangles(child, candidates)),
        RenderNodeType::Rectangle(_) if is_independent_rectangle(node) => candidates.push(node),
        _ => {}
    }
}

fn is_independent_rectangle(node: &RenderNode) -> bool {
    matches!(node.node_type, RenderNodeType::Rectangle(_))
        && matches!(node.control_code, ControlCode::Rectangle(RectangleControlKind::Rectangle))
}

fn overlaps_rectangle(node: &RenderNode, owner_node: u32, ink: Rect) -> bool {
    if !node.visible || node.editor_only || node.id == owner_node {
        return false;
    }
    match node.node_type {
        RenderNodeType::PageBackground(_) => false,
        RenderNodeType::Page(_) | RenderNodeType::Body { .. } | RenderNodeType::Column(_) | RenderNodeType::TextLine(_) =>
            node.children.iter().any(|child| overlaps_rectangle(child, owner_node, ink)),
        _ => intersect_rects(page_rect(node.bbox), ink).is_some()
            || node.children.iter().any(|child| overlaps_rectangle(child, owner_node, ink)),
    }
}

pub(super) fn preview_text_box(
    core: &DocumentCore, node: &RenderNode, rectangle: &RectangleNode, clip: Rect,
) -> Option<PageTextBox> {
    if rectangle.transform.has_transform() || rectangle.cell_index.is_some()
        || rectangle.cell_para_index.is_some() || rectangle.outer_table_control_index.is_some()
        || !node.children.iter().any(|child| child.visible && matches!(child.node_type, RenderNodeType::TextBox))
    {
        return None;
    }
    let stroke = rectangle.style.stroke_color.filter(|color| color >> 24 == 0)
        .map(|color| (super::page_background::rgb(color), rectangle.style.stroke_width));
    let anchor = BodyParagraph { section: rectangle.section_index?, paragraph: rectangle.para_index? };
    let control = rectangle.control_index?;
    let host = body_paragraph(core, anchor)?;
    let Control::Shape(shape) = host.controls.get(control)? else { return None };
    let ShapeObject::Rectangle(rectangle) = shape.as_ref() else { return None };
    let drawing = &rectangle.drawing;
    let text_box = drawing.text_box.as_ref()?;
    let component = &drawing.shape_attr;
    let plain_rectangle = matches!(node.control_code, ControlCode::Rectangle(RectangleControlKind::TextBox))
        && !rectangle.common.locked && drawing.caption.is_none()
        && component.group_level == 0 && component.rotation_angle == 0
        && !component.horz_flip && !component.vert_flip
        && component.render_sx == 1.0 && component.render_sy == 1.0
        && [component.render_tx, component.render_ty, component.render_b, component.render_c] == [0.0; 4];
    let restorable_selection = plain_rectangle
        && matches!(text_box.paragraphs.as_slice(), [paragraph] if plain_text_box_paragraph(paragraph) || commented_text_box_paragraph(paragraph));
    // Paragraphs holding 숨은 설명 count as plain ones here too: the comments take no room and
    // the last paragraph takes typing beside them (Hangul 2024 types in a text box of several
    // paragraphs holding comments as in one of one, 12-18).
    let typeable = |paragraph: &Paragraph| plain_text_box_paragraph(paragraph) || commented_text_box_paragraph(paragraph);
    let readable = |paragraph: &Paragraph| (text_box_paragraph_has_plain_content(paragraph)
        || super::story_hidden_comment::comments_only(paragraph)) && character_shapes(paragraph).is_some();
    let restorable_second_paragraph = plain_rectangle
        && matches!(text_box.paragraphs.as_slice(), [first, last]
            if !first.text.is_empty() && typeable(first) && typeable(last));
    // The three-paragraph view reads logical text without editing the middle paragraph's styles.
    let restorable_middle_paragraph = plain_rectangle
        && matches!(text_box.paragraphs.as_slice(), [first, middle, last]
            if !first.text.is_empty() && !last.text.is_empty()
                && typeable(first) && typeable(last) && readable(middle));
    let paragraphs = text_box.paragraphs.as_slice();
    // Four to sixteen paragraphs follow the three-paragraph rule: the first and the last,
    // which is the edit target, keep one character shape; paragraphs between them are only read.
    let restorable_plain_paragraph_count = (plain_rectangle
        && (4..=MAX_TEXT_BOX_STORY_PARAGRAPHS).contains(&paragraphs.len())
        && paragraphs.first().is_some_and(|paragraph| !paragraph.text.is_empty() && typeable(paragraph))
        && paragraphs.last().is_some_and(|paragraph| !paragraph.text.is_empty() && typeable(paragraph))
        && paragraphs[1..paragraphs.len() - 1].iter().all(|paragraph| readable(paragraph))).then_some(paragraphs.len());
    // A captioned rectangle follows the same story rules for one to sixteen paragraphs. The
    // caption is a separate story; only the selection and last-paragraph edit use these flags,
    // so a one-paragraph captioned box keeps the plain F2 and TSF flags unset.
    let captioned_story_paragraphs = (matches!(node.control_code, ControlCode::Rectangle(RectangleControlKind::TextBox))
        && !rectangle.common.locked && drawing.caption.is_some()
        && component.group_level == 0 && component.rotation_angle == 0
        && !component.horz_flip && !component.vert_flip
        && component.render_sx == 1.0 && component.render_sy == 1.0
        && [component.render_tx, component.render_ty, component.render_b, component.render_c] == [0.0; 4]
        && (1..=MAX_TEXT_BOX_STORY_PARAGRAPHS).contains(&paragraphs.len())
        && paragraphs.first().is_some_and(|paragraph| !paragraph.text.is_empty() && plain_text_box_paragraph(paragraph))
        && paragraphs.last().is_some_and(|paragraph| {
            (paragraphs.len() == 2 || !paragraph.text.is_empty()) && plain_text_box_paragraph(paragraph)
        })
        // The paragraphs between the first and the last; none for one or two paragraphs.
        && paragraphs.iter().skip(1).take(paragraphs.len().saturating_sub(2)).all(|paragraph| {
            text_box_paragraph_has_plain_content(paragraph) && character_shapes(paragraph).is_some()
        })).then_some(paragraphs.len());
    let bounds = intersect_rects(page_rect(node.bbox), clip)?;
    Some(PageTextBox {
        owner: BodyObjectAddress { anchor, control }, bounds,
        restorable_selection, restorable_second_paragraph, restorable_middle_paragraph,
        restorable_plain_paragraph_count, captioned_story_paragraphs, story_runs: None, empty_caret: None, stroke,
    })
}

/// A direct text box painted with a pure rotation. Flips, shear or scale in the shape matrix,
/// grouping, captions, locks and cell placement are left out of this projection.
pub(super) fn preview_rotated_text_box(
    core: &DocumentCore, node: &RenderNode, rectangle: &RectangleNode, clip: Rect,
) -> Option<crate::PageRotatedTextBox> {
    let transform = rectangle.transform;
    if transform.horz_flip || transform.vert_flip || !transform.rotation.is_finite()
        || transform.rotation.rem_euclid(360.0) == 0.0
        || rectangle.cell_index.is_some() || rectangle.cell_para_index.is_some()
        || rectangle.outer_table_control_index.is_some()
        || !matches!(node.control_code, ControlCode::Rectangle(RectangleControlKind::TextBox))
        || !node.children.iter().any(|child| child.visible && matches!(child.node_type, RenderNodeType::TextBox))
    {
        return None;
    }
    let anchor = BodyParagraph { section: rectangle.section_index?, paragraph: rectangle.para_index? };
    let control = rectangle.control_index?;
    let Control::Shape(shape) = body_paragraph(core, anchor)?.controls.get(control)? else { return None };
    let ShapeObject::Rectangle(source) = shape.as_ref() else { return None };
    let drawing = &source.drawing;
    let text_box = drawing.text_box.as_ref()?;
    let component = &drawing.shape_attr;
    // The stored matrix may carry the rotation itself, but never a scale or shear.
    let orthonormal = (component.render_sx - component.render_sy).abs() < 1e-6
        && (component.render_b + component.render_c).abs() < 1e-6
        && (component.render_sx * component.render_sx + component.render_b * component.render_b - 1.0).abs() < 1e-6;
    if source.common.locked || drawing.caption.is_some() || component.group_level != 0
        || component.rotation_angle == 0 || component.horz_flip || component.vert_flip || !orthonormal
    {
        return None;
    }
    let frame = page_rect(node.bbox);
    let (sin, cos) = transform.rotation.to_radians().sin_cos();
    let (half_width, half_height) = (
        (frame.width * cos.abs() + frame.height * sin.abs()) / 2.0,
        (frame.width * sin.abs() + frame.height * cos.abs()) / 2.0,
    );
    let (cx, cy) = (frame.x + frame.width / 2.0, frame.y + frame.height / 2.0);
    let outer = Rect { x: cx - half_width, y: cy - half_height, width: half_width * 2.0, height: half_height * 2.0 };
    if ![frame.x, frame.y, frame.width, frame.height, outer.x, outer.y, outer.width, outer.height]
        .into_iter().all(f64::is_finite) || frame.width <= 0.0 || frame.height <= 0.0
    {
        return None;
    }
    let bounds = intersect_rects(outer, clip)?;
    let story_paragraphs = story_paragraph_count(&text_box.paragraphs);
    Some(crate::PageRotatedTextBox {
        owner: BodyObjectAddress { anchor, control }, frame, rotation: transform.rotation, bounds, story_paragraphs,
        story_runs: None,
    })
}

/// Paragraph count of a one- to sixteen-paragraph story whose last paragraph is a supported
/// edit target: the first and last paragraphs keep one character shape and the first is not
/// empty when there are two or more; paragraphs between them are only read.
pub(super) fn story_paragraph_count(paragraphs: &[Paragraph]) -> Option<usize> {
    match paragraphs {
        [only] => plain_text_box_paragraph(only),
        [first, last] => !first.text.is_empty() && plain_text_box_paragraph(first) && plain_text_box_paragraph(last),
        [first, middle @ .., last] => paragraphs.len() <= MAX_TEXT_BOX_STORY_PARAGRAPHS
            && !first.text.is_empty() && !last.text.is_empty()
            && plain_text_box_paragraph(first) && plain_text_box_paragraph(last)
            && middle.iter().all(|paragraph| text_box_paragraph_has_plain_content(paragraph) && character_shapes(paragraph).is_some()),
        [] => false,
    }.then_some(paragraphs.len())
}

/// The most paragraphs of a direct text box story that carry a restorable selection.
pub(crate) const MAX_TEXT_BOX_STORY_PARAGRAPHS: usize = 16;

pub(super) fn plain_text_box_paragraph(paragraph: &Paragraph) -> bool {
    text_box_paragraph_has_plain_content(paragraph)
        && character_shapes(paragraph).is_some_and(|styles| styles.windows(2).all(|pair| pair[0] == pair[1]))
}

/// A one-paragraph text box story holding 숨은 설명 and otherwise plain, in one character shape:
/// the box stays chosen with its caret and takes typing beside them (Hangul 2024, 12-18: after
/// 닫기 the caret stands in the box right after the comment). The comments take no room.
fn commented_text_box_paragraph(paragraph: &Paragraph) -> bool {
    super::story_hidden_comment::comments_only(paragraph)
        && character_shapes(paragraph).is_some_and(|styles| styles.windows(2).all(|pair| pair[0] == pair[1]))
}

fn text_box_paragraph_has_plain_content(paragraph: &Paragraph) -> bool {
    paragraph.controls.is_empty() && !has_unmapped_annotations(paragraph)
        && !paragraph.text.chars().any(char::is_control)
}

pub(super) fn preview_equation(
    core: &DocumentCore, node: &RenderNode, equation: &EquationNode, clip: Rect,
) -> Option<PageEquation> {
    if equation.cell_index.is_some() || equation.cell_para_index.is_some()
        || equation.note_ref.is_some() || equation.svg_content.is_empty()
    {
        return None;
    }
    let anchor = BodyParagraph { section: equation.section_index?, paragraph: equation.para_index? };
    let control = equation.control_index?;
    let host = body_paragraph(core, anchor)?;
    let Control::Equation(source) = host.controls.get(control)? else { return None };
    if source.script.is_empty() || source.script != equation.script {
        return None;
    }
    let frame = page_rect(node.bbox);
    let untouched = frame.x >= clip.x && frame.y >= clip.y
        && frame.x + frame.width <= clip.x + clip.width
        && frame.y + frame.height <= clip.y + clip.height;
    let clipped = intersect_rects(frame, clip)?;
    let bounds = if untouched { frame } else { clipped };
    let svg_content = (untouched && equation.svg_content.len() <= 4096)
        .then(|| equation.svg_content.clone());
    Some(PageEquation {
        owner: BodyObjectAddress { anchor, control }, bounds, script: source.script.clone(), svg_content,
    })
}

#[derive(Clone, Copy)]
enum ObjectStory {
    TextBox,
    Caption,
}

impl EngineDocument {
    pub(crate) fn basic_rectangle_triple(
        &self, page: u32,
    ) -> Result<Option<crate::PageBasicRectangleTriple>, crate::LayoutDocumentError> {
        use crate::LayoutDocumentError::{InvalidPageRange, LayoutFailed};
        if page >= self.core.page_count() {
            return Err(InvalidPageRange);
        }
        let tree = self.core.build_page_render_tree(page).map_err(|_| LayoutFailed)?;
        Ok(preview_basic_rectangle_triple(&self.core, &tree.root)
            .map(|rectangles| crate::PageBasicRectangleTriple { page, rectangles }))
    }

    pub(crate) fn resize_body_rectangle_axis(
        &mut self,
        owner: BodyObjectAddress,
        expected_size: (PageLength, PageLength),
        axis: RectangleResizeAxis,
        extent: PageLength,
    ) -> Result<bool, EditDocumentError> {
        let requested = match axis {
            RectangleResizeAxis::Width => (Some(extent), None),
            RectangleResizeAxis::Height => (None, Some(extent)),
        };
        self.resize_body_rectangle_extents(owner, expected_size, requested)
    }

    pub(crate) fn resize_body_rectangle_extents(
        &mut self,
        owner: BodyObjectAddress,
        expected_size: (PageLength, PageLength),
        requested: (Option<PageLength>, Option<PageLength>),
    ) -> Result<bool, EditDocumentError> {
        let BodyParagraph { section, paragraph } = owner.anchor;
        let document = self.core.document();
        let source = document.sections.get(section).ok_or(EditDocumentError::ParagraphNotFound)?;
        let area = ::rhwp::model::page::PageAreas::from_page_def(&source.section_def.page_def).body_area;
        let invalid = |extent: PageLength, max| extent.0 == 0 || extent.0 > u32::try_from(max).unwrap_or(0);
        if requested.0.is_some_and(|width| invalid(width, area.width()))
            || requested.1.is_some_and(|height| invalid(height, area.height()))
        {
            return Err(EditDocumentError::InvalidRange);
        }
        let mut expected = copy_section_model(source);
        if !raw_section_can_rebuild(source, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let Some(Control::Shape(shape)) = expected.paragraphs.get_mut(paragraph)
            .and_then(|parent| parent.controls.get_mut(owner.control))
        else { return Err(EditDocumentError::UnsupportedContent) };
        let ShapeObject::Rectangle(rectangle) = shape.as_mut()
        else { return Err(EditDocumentError::UnsupportedContent) };
        if rectangle.common.horz_align != HorzAlign::Left || rectangle.common.vert_align != VertAlign::Top {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if let Some(width) = requested.0 {
            rectangle.common.width = width.0;
            rectangle.drawing.shape_attr.current_width = width.0;
        }
        if let Some(height) = requested.1 {
            rectangle.common.height = height.0;
            rectangle.drawing.shape_attr.current_height = height.0;
        }
        let resources = document_resource_state(document);
        let neighbors = other_section_state(document, section);
        self.atomic_edit(|core| {
            let mut size = (expected_size.0.0, expected_size.1.0);
            let mut changed = false;
            for (horizontal, extent) in [(true, requested.0), (false, requested.1)] {
                let Some(extent) = extent else { continue };
                changed |= core.resize_direct_rectangle_axis_native(
                    section, paragraph, owner.control, size, horizontal, extent.0,
                ).map_err(|_| EditDocumentError::UnsupportedContent)?;
                if horizontal {
                    size.0 = extent.0;
                } else {
                    size.1 = extent.0;
                }
            }
            if !changed {
                return Ok(false);
            }
            let actual = core.document();
            if section_model_digest(&expected) != section_model_digest(&copy_section_model(&actual.sections[section]))
                || document_resource_state(actual) != resources
                || other_section_state(actual, section) != neighbors
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(true)
        })
    }


    pub(crate) fn body_text_box_text(
        &self, owner: BodyObjectAddress, paragraph: usize,
    ) -> Result<&str, EditDocumentError> {
        let host = body_paragraph(&self.core, owner.anchor).ok_or(EditDocumentError::ParagraphNotFound)?;
        Ok(&story_paragraph(host, owner.control, ObjectStory::TextBox, paragraph)?.text)
    }

    pub(crate) fn body_caption_text(
        &self, owner: BodyObjectAddress, paragraph: usize,
    ) -> Result<&str, EditDocumentError> {
        let host = body_paragraph(&self.core, owner.anchor).ok_or(EditDocumentError::ParagraphNotFound)?;
        Ok(&story_paragraph(host, owner.control, ObjectStory::Caption, paragraph)?.text)
    }

    pub(crate) fn replace_body_text_box_text(
        &mut self, owner: BodyObjectAddress, paragraph: usize, bytes: Range<usize>, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        self.replace_object_story_text(owner, ObjectStory::TextBox, paragraph, bytes, replacement)
    }

    pub(crate) fn replace_body_caption_text(
        &mut self, owner: BodyObjectAddress, paragraph: usize, bytes: Range<usize>, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        if paragraph == 0 && bytes.start == bytes.end && matches!(replacement.as_bytes(), [digit] if digit.is_ascii_digit())
            && matches!(body_paragraph(&self.core, owner.anchor).and_then(|host| host.controls.get(owner.control)),
                Some(Control::Table(_)))
            && self.body_caption_text(owner, 0)?.len() == bytes.start
        {
            return self.append_first_table_caption_digit(owner, replacement);
        }
        self.replace_object_story_text(owner, ObjectStory::Caption, paragraph, bytes, replacement)
    }

    fn replace_object_story_text(
        &mut self, owner: BodyObjectAddress, story: ObjectStory, paragraph: usize,
        bytes: Range<usize>, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        let BodyParagraph { section, paragraph: host_index } = owner.anchor;
        let host = body_paragraph(&self.core, owner.anchor).ok_or(EditDocumentError::ParagraphNotFound)?;
        let source = story_paragraph(host, owner.control, story, paragraph)?;
        let (locked, cell) = match (&host.controls[owner.control], story) {
            (Control::Shape(shape), ObjectStory::TextBox) => (shape.common().locked, 0),
            (Control::Picture(picture), ObjectStory::Caption) => (picture.common.locked, 0),
            (Control::Table(table), ObjectStory::Caption) => (table.common.locked, TABLE_CAPTION_CELL),
            _ => return Err(EditDocumentError::UnsupportedContent),
        };
        // A 글상자 paragraph with a 상호 참조 (or other fields) in it takes typing around them,
        // as a table cell's does (Hangul 2024, 12-17).
        if matches!(story, ObjectStory::TextBox) && !locked && super::cell_fields::is_field_paragraph(source) {
            let original = &self.core.document().sections[section];
            if !raw_section_can_rebuild(original, &copy_section_model(original)) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            let at = super::cell_fields::StoryAt::text_box(owner, paragraph);
            return self.atomic_edit(|core| super::cell_fields::replace_field_story_text(core, at, bytes, replacement));
        }
        // A 글상자 paragraph holding 숨은 설명 takes typing beside them as a table cell's does
        // (Hangul 2024, 12-18: the caret after 닫기 stands right after the comment in the box).
        if matches!(story, ObjectStory::TextBox) && !locked && super::story_hidden_comment::comments_only(source) {
            let original = &self.core.document().sections[section];
            if !raw_section_can_rebuild(original, &copy_section_model(original)) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            let target = crate::StoryParagraph::TextBox { owner, paragraph };
            return self.atomic_edit(|core| super::story_hidden_comment::type_beside_comments(core, target, bytes, replacement));
        }
        if locked || !source.controls.is_empty()
            || has_unmapped_annotations(source) || source.text.chars().any(char::is_control)
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let (prefix, selected) = replacement_source(&source.text, &bytes, replacement)?;
        if selected == replacement {
            return Ok(false);
        }
        let start = prefix.chars().count();
        let count = selected.chars().count();
        let new_end = start + replacement.chars().count();
        let mut text = source.text.clone();
        text.replace_range(bytes, replacement);
        let mut baseline = source.clone();
        let styles = character_shapes(source).ok_or(EditDocumentError::UnsupportedContent)?;
        let picture_caption = matches!((&host.controls[owner.control], story),
            (Control::Picture(_), ObjectStory::Caption));
        let replaced_style = if !matches!(story, ObjectStory::Caption) || count == 0 || replacement.is_empty() {
            None
        } else {
            let selected_styles = &styles[start..start + count];
            let style = selected_styles[0];
            if selected_styles.iter().any(|&id| id != style) {
                if picture_caption {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                None
            } else {
                Some(style)
            }
        };
        let document = self.core.document();
        let original = &document.sections[section];
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let neighbors = other_section_state(document, section);
        let resources = document_resource_state(document);

        self.atomic_edit(|core| {
            if count != 0 {
                core.delete_text_in_cell_native(section, host_index, owner.control, cell, paragraph, start, count)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            if !replacement.is_empty() {
                core.insert_text_in_cell_native(section, host_index, owner.control, cell, paragraph, start, replacement)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            if let Some(style) = replaced_style {
                let updated = story_paragraph(&core.document().sections[section].paragraphs[host_index],
                    owner.control, story, paragraph)?;
                let updated_styles = character_shapes(updated).ok_or(EditDocumentError::EditFailed)?;
                if updated_styles.get(start..new_end).ok_or(EditDocumentError::EditFailed)?
                    .iter().any(|&id| id != style)
                {
                    #[cfg(test)]
                    println!("caption replacement inherited {:?}; restoring character shape {style}",
                        &updated_styles[start..new_end]);
                    core.set_char_shape_id_in_cell_native(
                        section, host_index, owner.control, cell, paragraph, start, new_end, style,
                    ).map_err(|_| EditDocumentError::EditFailed)?;
                }
            }
            let document = core.document();
            let actual = &document.sections[section];
            let updated = story_paragraph(&actual.paragraphs[host_index], owner.control, story, paragraph)?;
            #[cfg(test)]
            if let Some(expected) = tests::FAIL_AFTER_TEXT_CHANGE.with(|failure| failure.take()) {
                assert_eq!(updated.text, expected);
                return Err(EditDocumentError::EditFailed);
            }
            let updated_styles = character_shapes(updated).ok_or(EditDocumentError::EditFailed)?;
            if updated.text != text || updated_styles.get(..start) != styles.get(..start)
                || updated_styles.get(new_end..) != styles.get(start + count..)
                || replaced_style.is_some_and(|style| {
                    updated_styles[start..new_end].iter().any(|&id| id != style)
                })
            {
                return Err(EditDocumentError::EditFailed);
            }
            baseline.text.clone_from(&updated.text);
            baseline.char_count = updated.char_count;
            baseline.has_para_text = updated.has_para_text;
            baseline.char_offsets.clone_from(&updated.char_offsets);
            baseline.char_shapes.clone_from(&updated.char_shapes);
            baseline.line_segs.clone_from(&updated.line_segs);
            baseline.hwpx_axis_shift = updated.hwpx_axis_shift;
            baseline.layout_only_fill_lines = updated.layout_only_fill_lines;
            if record_digest(&baseline) != record_digest(updated) {
                return Err(EditDocumentError::EditFailed);
            }
            let control = &mut expected.paragraphs[host_index].controls[owner.control];
            let paragraphs = match (control, story) {
                (Control::Shape(shape), ObjectStory::TextBox) => shape.drawing_mut()
                    .and_then(|drawing| drawing.text_box.as_mut()).map(|text_box| &mut text_box.paragraphs),
                (Control::Picture(picture), ObjectStory::Caption) => picture.caption.as_mut()
                    .map(|caption| &mut caption.paragraphs),
                (Control::Table(table), ObjectStory::Caption) => table.caption.as_mut()
                    .map(|caption| &mut caption.paragraphs),
                _ => None,
            };
            paragraphs.ok_or(EditDocumentError::EditFailed)?[paragraph] = baseline;
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                before.line_segs.clone_from(&after.line_segs);
                before.layout_only_fill_lines = after.layout_only_fill_lines;
                before.hwpx_axis_shift = after.hwpx_axis_shift;
            }
            if section_model_digest(&expected) != section_model_digest(actual)
                || resources != document_resource_state(document)
                || neighbors != other_section_state(document, section)
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(true)
        })
    }

    pub(crate) fn body_objects(&self, anchor: BodyParagraph) -> Option<Vec<BodyObject>> {
        let paragraph = body_paragraph(&self.core, anchor)?;
        Some(paragraph.controls.iter().enumerate().filter_map(|(control, object)| {
            let address = BodyObjectAddress { anchor, control };
            describe_object(address, object)
        }).collect())
    }
}

fn story_paragraph(
    host: &Paragraph, control: usize, story: ObjectStory, paragraph: usize,
) -> Result<&Paragraph, EditDocumentError> {
    let paragraphs = match (host.controls.get(control), story) {
        (Some(Control::Shape(shape)), ObjectStory::TextBox)
            if !matches!(shape.as_ref(), ShapeObject::Chart(_) | ShapeObject::Ole(_)) =>
        {
            shape.drawing().and_then(|drawing| drawing.text_box.as_ref()).map(|text_box| &text_box.paragraphs)
        }
        (Some(Control::Picture(picture)), ObjectStory::Caption) => picture.caption.as_ref()
            .map(|caption| &caption.paragraphs),
        (Some(Control::Table(table)), ObjectStory::Caption) => table.caption.as_ref()
            .map(|caption| &caption.paragraphs),
        _ => None,
    };
    paragraphs.ok_or(EditDocumentError::UnsupportedContent)?
        .get(paragraph).ok_or(EditDocumentError::ParagraphNotFound)
}

fn describe_object(address: BodyObjectAddress, object: &Control) -> Option<BodyObject> {
    use BodyObjectKind as Kind;

    let (kind, common, caption, text_box) = match object {
        Control::Table(table) => (Kind::Table, &table.common, table.caption.as_ref(), None),
        Control::Picture(picture) => (Kind::Picture, &picture.common, picture.caption.as_ref(), None),
        Control::Equation(equation) => (Kind::Equation, &equation.common, None, None),
        Control::Shape(shape) => {
            let drawing = shape.drawing();
            let text_box = drawing.and_then(|drawing| drawing.text_box.as_ref());
            let drawing_caption = drawing.and_then(|drawing| drawing.caption.as_ref());
            let (kind, caption) = match shape.as_ref() {
                ShapeObject::Group(group) => (Kind::Group, group.caption.as_ref()),
                ShapeObject::Picture(picture) => (Kind::Picture, picture.caption.as_ref()),
                ShapeObject::Chart(chart) => (Kind::Chart, chart.caption.as_ref()),
                ShapeObject::Ole(ole) => (Kind::Ole, ole.caption.as_ref()),
                _ if text_box.is_some() => (Kind::TextBox, drawing_caption),
                _ => (Kind::Shape, drawing_caption),
            };
            (kind, shape.common(), caption, text_box)
        }
        _ => return None,
    };
    Some(BodyObject {
        address,
        kind,
        width: PageLength(common.width),
        height: PageLength(common.height),
        horizontal_offset: PageLength(common.horizontal_offset),
        vertical_offset: PageLength(common.vertical_offset),
        z_order: common.z_order,
        inline: common.treat_as_char,
        locked: common.locked,
        caption_paragraphs: caption.map(|caption| caption.paragraphs.len()),
        text_box_paragraphs: text_box.map(|text_box| text_box.paragraphs.len()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument};

    thread_local! {
        pub(super) static FAIL_AFTER_TEXT_CHANGE: std::cell::Cell<Option<String>> = const {
            std::cell::Cell::new(None)
        };
    }

    #[test]
    fn exact_three_direct_rectangles_remain_read_only_in_both_formats() {
        use crate::{LayoutDocumentError, PageRange};
        for count in 1..=4 {
            let mut seed = new_document(NewDocument::default()).unwrap();
            for i in 0..count {
                seed.inner.core.create_shape_control_native(
                    0, 0, 0, 6_000, 4_000, 12_000 + i * 8_000, 18_000,
                    false, "Square", "rectangle", false, false, &[],
                ).unwrap();
            }
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let bytes = seed.encode(format).unwrap();
                let document = open_document(&bytes).unwrap();
                let before = document.encode(format).unwrap();
                let projection = document.layout(PageRange(0..1)).unwrap();
                let page = &projection.pages[0];
                assert_eq!(page.basic_rectangle.is_some(), count == 1, "{format:?}/{count}");
                assert_eq!(page.basic_rectangle_pair.is_some(), count == 2, "{format:?}/{count}");
                let triple = document.basic_rectangle_triple(0).unwrap();
                assert_eq!(triple.is_some(), count == 3, "{format:?}/{count}");
                assert_eq!(page.basic_rectangle_triple, triple.map(|result| result.rectangles));
                assert_eq!(document.basic_rectangle_triple(projection.total_pages), Err(LayoutDocumentError::InvalidPageRange));
                assert_eq!(document.encode(format).unwrap(), before);
                let Some(triple) = triple else { continue };
                let owners: Vec<_> = document.body_objects(BodyParagraph { section: 0, paragraph: 0 }).unwrap()
                    .into_iter().filter(|object| object.kind == BodyObjectKind::Shape).map(|object| object.address).collect();
                assert_eq!(triple.page, 0);
                assert_eq!(triple.rectangles.map(|rectangle| rectangle.owner).as_slice(), owners.as_slice());
                assert_eq!(open_document(&before).unwrap().basic_rectangle_triple(0), Ok(Some(triple)));

                let last = triple.rectangles[2].owner;
                for case in ["locked", "size-protected", "rotation", "group", "caption", "clipped", "overlap"] {
                    let mut rejected = open_document(&before).unwrap();
                    let mut model = rejected.inner.core.document().clone();
                    let controls = &mut model.sections[last.anchor.section].paragraphs[last.anchor.paragraph].controls;
                    let Control::Shape(shape) = &mut controls[last.control] else { unreachable!() };
                    let ShapeObject::Rectangle(rectangle) = shape.as_mut() else { unreachable!() };
                    match case {
                        "locked" => rectangle.common.locked = true,
                        "size-protected" => rectangle.common.size_protect = true,
                        "rotation" => rectangle.drawing.shape_attr.rotation_angle = 15,
                        "group" => rectangle.drawing.shape_attr.group_level = 1,
                        "caption" => rectangle.drawing.caption = Some(Default::default()),
                        "clipped" => rectangle.common.horizontal_offset = 5_000,
                        "overlap" => rectangle.common.horizontal_offset = 12_000,
                        _ => unreachable!(),
                    }
                    rejected.inner.core.set_document(model);
                    let unchanged = rejected.encode(format).unwrap();
                    assert_eq!(rejected.basic_rectangle_triple(0), Ok(None), "{format:?}/{case}");
                    assert_eq!(rejected.encode(format).unwrap(), unchanged);
                }
            }
        }
    }

    #[test]
    fn four_or_more_direct_rectangles_project_one_ordered_set_in_both_formats() {
        use crate::PageRange;
        for rows in 1..=2 {
            let mut seed = new_document(NewDocument::default()).unwrap();
            for row in 0..rows {
                for column in 0..4 {
                    seed.inner.core.create_shape_control_native(
                        0, 0, 0, 6_000, 4_000, 12_000 + column * 8_000, 18_000 + row * 8_000,
                        false, "Square", "rectangle", false, false, &[],
                    ).unwrap();
                }
            }
            let expected = rows as usize * 4;
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let bytes = seed.encode(format).unwrap();
                let document = open_document(&bytes).unwrap();
                let before = document.encode(format).unwrap();
                let projection = document.layout(PageRange(0..1)).unwrap();
                let page = &projection.pages[0];
                assert!(page.basic_rectangle.is_none() && page.basic_rectangle_pair.is_none()
                    && page.basic_rectangle_triple.is_none(), "{format:?}/{expected}");
                let set = page.basic_rectangle_set.clone();
                assert_eq!(set.len(), expected, "{format:?}");
                let owners: Vec<_> = document.body_objects(BodyParagraph { section: 0, paragraph: 0 }).unwrap()
                    .into_iter().filter(|object| object.kind == BodyObjectKind::Shape).map(|object| object.address).collect();
                assert_eq!(set.iter().map(|rectangle| rectangle.owner).collect::<Vec<_>>(), owners);
                assert_eq!(document.encode(format).unwrap(), before);
                assert_eq!(open_document(&before).unwrap().layout(PageRange(0..1)).unwrap().pages[0].basic_rectangle_set, set);

                let last = set[expected - 1].owner;
                for case in ["locked", "size-protected", "rotation", "group", "caption", "clipped", "overlap"] {
                    let mut rejected = open_document(&before).unwrap();
                    let mut model = rejected.inner.core.document().clone();
                    let controls = &mut model.sections[last.anchor.section].paragraphs[last.anchor.paragraph].controls;
                    let Control::Shape(shape) = &mut controls[last.control] else { unreachable!() };
                    let ShapeObject::Rectangle(rectangle) = shape.as_mut() else { unreachable!() };
                    match case {
                        "locked" => rectangle.common.locked = true,
                        "size-protected" => rectangle.common.size_protect = true,
                        "rotation" => rectangle.drawing.shape_attr.rotation_angle = 15,
                        "group" => rectangle.drawing.shape_attr.group_level = 1,
                        "caption" => rectangle.drawing.caption = Some(Default::default()),
                        "clipped" => rectangle.common.horizontal_offset = 5_000,
                        "overlap" => rectangle.common.horizontal_offset = 12_000,
                        _ => unreachable!(),
                    }
                    rejected.inner.core.set_document(model);
                    let unchanged = rejected.encode(format).unwrap();
                    let page = rejected.layout(PageRange(0..1)).unwrap().pages.remove(0);
                    assert!(page.basic_rectangle_set.is_empty(), "{format:?}/{expected}/{case}");
                    assert!(page.basic_rectangle.is_none() && page.basic_rectangle_pair.is_none()
                        && page.basic_rectangle_triple.is_none(), "{format:?}/{expected}/{case}");
                    assert_eq!(rejected.encode(format).unwrap(), unchanged);
                }
            }
        }
    }

    #[test]
    fn rotated_frame_hits_follow_the_clockwise_page_rotation() {
        let frame = Rect { x: -50.0, y: -10.0, width: 100.0, height: 20.0 };
        let rotated = |rotation| crate::PageRotatedTextBox {
            owner: BodyObjectAddress { anchor: BodyParagraph { section: 0, paragraph: 0 }, control: 0 },
            frame, rotation, bounds: frame, story_paragraphs: Some(1), story_runs: None,
        };
        // Clockwise on a y-down page turns the right end of a horizontal bar downward.
        assert!(rotated(45.0).hits(30.0, 30.0) && !rotated(45.0).hits(30.0, -30.0));
        assert!(rotated(-45.0).hits(30.0, -30.0) && !rotated(-45.0).hits(30.0, 30.0));
        assert!(rotated(90.0).hits(0.0, 40.0) && !rotated(90.0).hits(40.0, 0.0));
        assert!(rotated(0.0).hits(40.0, 0.0) && !rotated(0.0).hits(0.0, 40.0));
    }

    #[test]
    fn rotated_direct_text_box_is_projected_apart_from_unrotated_boxes_in_both_formats() {
        use crate::PageRange;
        for (format, bytes) in [
            (DocumentFormat::Hwp, include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwp").as_slice()),
            (DocumentFormat::Hwpx, include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwpx").as_slice()),
        ] {
            let plain = open_document(bytes).unwrap();
            let page = plain.layout(PageRange(0..1)).unwrap().pages.remove(0);
            let [item] = page.text_boxes.as_slice() else { panic!("{format:?}: one text box") };
            assert!(page.rotated_text_boxes.is_empty(), "{format:?}");
            let owner = item.owner;
            let rotate = |angle, paragraphs: usize, flip: bool| {
                let mut document = open_document(bytes).unwrap();
                let mut model = document.inner.core.document().clone();
                let controls = &mut model.sections[owner.anchor.section].paragraphs[owner.anchor.paragraph].controls;
                let Control::Shape(shape) = &mut controls[owner.control] else { unreachable!() };
                let ShapeObject::Rectangle(rectangle) = shape.as_mut() else { unreachable!() };
                rectangle.drawing.shape_attr.rotation_angle = angle;
                rectangle.drawing.shape_attr.horz_flip = flip;
                let story = rectangle.drawing.text_box.as_mut().unwrap();
                let first = story.paragraphs[0].clone();
                story.paragraphs = vec![first; paragraphs];
                document.inner.core.set_document(model);
                document.layout(PageRange(0..1)).unwrap().pages.remove(0)
            };
            for paragraphs in [1, 2, 9, MAX_TEXT_BOX_STORY_PARAGRAPHS] {
                let page = rotate(15, paragraphs, false);
                assert!(page.text_boxes.iter().all(|item| item.owner != owner), "{format:?}/{paragraphs}: kept out of text_boxes");
                let [rotated] = page.rotated_text_boxes.as_slice() else { panic!("{format:?}/{paragraphs}: one rotated box") };
                assert_eq!(rotated.owner, owner);
                assert!(rotated.rotation != 0.0 && rotated.story_paragraphs == Some(paragraphs), "{format:?} {rotated:?}");
                let center = (rotated.frame.x + rotated.frame.width / 2.0, rotated.frame.y + rotated.frame.height / 2.0);
                assert!(rotated.hits(center.0, center.1), "{format:?}");
                assert!(!rotated.hits(rotated.bounds.x - 1.0, rotated.bounds.y - 1.0), "{format:?}");
            }
            assert!(rotate(15, MAX_TEXT_BOX_STORY_PARAGRAPHS + 1, false).rotated_text_boxes.iter()
                .all(|rotated| rotated.story_paragraphs.is_none()), "{format:?}");
            assert!(rotate(15, 1, true).rotated_text_boxes.is_empty(), "{format:?}: flipped boxes stay out");
            assert!(rotate(0, 2, false).rotated_text_boxes.is_empty(), "{format:?}");
            assert_eq!(open_document(bytes).unwrap().encode(format).unwrap(), plain.encode(format).unwrap());
        }
    }

    #[test]
    fn captioned_text_box_story_reports_only_its_own_paragraph_count_in_both_formats() {
        use crate::PageRange;
        for (format, bytes) in [
            (DocumentFormat::Hwp, include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwp").as_slice()),
            (DocumentFormat::Hwpx, include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwpx").as_slice()),
        ] {
            let plain = open_document(bytes).unwrap();
            let [item] = plain.layout(PageRange(0..1)).unwrap().pages.remove(0).text_boxes.try_into().unwrap();
            assert!(item.restorable_selection && item.captioned_story_paragraphs.is_none(), "{format:?}");
            let owner = item.owner;
            let edited = |paragraphs: usize, caption: bool, rotation: i16| {
                let mut document = open_document(bytes).unwrap();
                let mut model = document.inner.core.document().clone();
                let controls = &mut model.sections[owner.anchor.section].paragraphs[owner.anchor.paragraph].controls;
                let Control::Shape(shape) = &mut controls[owner.control] else { unreachable!() };
                let ShapeObject::Rectangle(rectangle) = shape.as_mut() else { unreachable!() };
                let story = rectangle.drawing.text_box.as_mut().unwrap();
                let first = story.paragraphs[0].clone();
                story.paragraphs = vec![first; paragraphs];
                if caption {
                    rectangle.drawing.caption = Some(Default::default());
                }
                rectangle.drawing.shape_attr.rotation_angle = rotation as _;
                document.inner.core.set_document(model);
                let page = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
                page.text_boxes.into_iter().find(|item| item.owner == owner)
            };
            for paragraphs in [1, 2, 3, 9, MAX_TEXT_BOX_STORY_PARAGRAPHS] {
                let captioned = edited(paragraphs, true, 0).unwrap_or_else(|| panic!("{format:?}/{paragraphs}: captioned box"));
                assert_eq!(captioned.captioned_story_paragraphs, Some(paragraphs), "{format:?}");
                assert!(!captioned.restorable_selection && !captioned.restorable_second_paragraph
                    && !captioned.restorable_middle_paragraph && captioned.restorable_plain_paragraph_count.is_none(),
                    "{format:?}/{paragraphs}: plain flags stay for uncaptioned boxes");
                let uncaptioned = edited(paragraphs, false, 0).unwrap();
                assert!(uncaptioned.captioned_story_paragraphs.is_none(), "{format:?}/{paragraphs}");
            }
            for (paragraphs, rotation) in [(MAX_TEXT_BOX_STORY_PARAGRAPHS + 1, 0)] {
                let item = edited(paragraphs, true, rotation);
                assert!(item.is_none_or(|item| item.captioned_story_paragraphs.is_none()), "{format:?}/{paragraphs}");
            }
            // A rotated captioned box is not projected as a selectable text box at all.
            assert!(edited(2, true, 30).is_none_or(|item| item.captioned_story_paragraphs.is_none()), "{format:?}");
            assert_eq!(open_document(bytes).unwrap().encode(format).unwrap(), plain.encode(format).unwrap());
        }
    }

    #[test]
    fn direct_rectangle_axis_preserves_owner_and_checkpoint_in_both_formats() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let core = &mut seed.inner.core;
        core.insert_text_native(0, 0, 0, "neighbor").unwrap();
        core.insert_section_break_native(0, 0, "neighbor".len()).unwrap();
        core.insert_text_native(1, 0, 0, "other section").unwrap();
        core.create_shape_control_native(
            0, 0, 0, 9_000, 6_000, 12_000, 18_000, false, "Square", "shape", false, false, &[],
        ).unwrap();
        let control = core.document().sections[0].paragraphs[0].controls.iter()
            .position(|item| matches!(item, Control::Shape(_))).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let owner = BodyObjectAddress { anchor, control };
        let Control::Shape(shape) = &mut core.document_mut().sections[0].paragraphs[0].controls[control]
        else { unreachable!() };
        let ShapeObject::Rectangle(rectangle) = shape.as_mut() else { unreachable!() };
        rectangle.x_coords = [100, 8_900, 8_900, 100];
        rectangle.y_coords = [200, 200, 5_800, 5_800];

        let inspect = |document: &crate::Document| {
            let Control::Shape(shape) = &document.inner.core.document().sections[0].paragraphs[0].controls[control]
            else { unreachable!() };
            let ShapeObject::Rectangle(rectangle) = shape.as_ref() else { unreachable!() };
            rectangle.clone()
        };
        let extent = (PageLength(9_000), PageLength(6_000));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let source = seed.encode(format).unwrap();
            let mut document = open_document(&source).unwrap();
            for (rotation, group_level, duplicate, flip_bits, horz_flip, vert_flip) in [
                (5, 0, false, 0, false, false),
                (0, 1, false, 0, false, false),
                (0, 0, true, 0, false, false),
                (0, 0, false, 1, true, false),
                (0, 0, false, 2, false, true),
                (0, 0, false, 0, true, false),
                (0, 0, false, 0, false, true),
            ] {
                let mut rejected = open_document(&source).unwrap();
                let core = &mut rejected.inner.core;
                let controls = &mut core.document_mut().sections[0].paragraphs[0].controls;
                let Control::Shape(shape) = &mut controls[control] else { unreachable!() };
                let drawing = shape.drawing_mut().unwrap();
                drawing.shape_attr.rotation_angle = rotation;
                drawing.shape_attr.group_level = group_level;
                drawing.shape_attr.flip |= flip_bits;
                drawing.shape_attr.horz_flip = horz_flip;
                drawing.shape_attr.vert_flip = vert_flip;
                if duplicate {
                    controls.push(controls[control].clone());
                }
                assert!(core.resize_direct_rectangle_axis_native(
                    0, 0, control, (9_000, 6_000), true, 10_000,
                ).is_err());
                assert_eq!(inspect(&rejected).common.width, 9_000);
            }
            if format == DocumentFormat::Hwp {
                assert_ne!(inspect(&document).drawing.shape_attr.flip & 0x0008_0000, 0);
            }
            let before = document.encode(format).unwrap();
            for invalid in [
                BodyObjectAddress { anchor: BodyParagraph { section: 2, paragraph: 0 }, control },
                BodyObjectAddress { anchor: BodyParagraph { section: 0, paragraph: 1 }, control },
                BodyObjectAddress { anchor, control: usize::MAX },
            ] {
                assert!(document.resize_body_rectangle_axis(
                    invalid, extent, RectangleResizeAxis::Width, PageLength(10_000),
                ).is_err());
            }
            assert_eq!(
                document.resize_body_rectangle_axis(owner, extent, RectangleResizeAxis::Width, PageLength(0)),
                Err(EditDocumentError::InvalidRange)
            );
            assert!(document.resize_body_rectangle_axis(
                owner, (PageLength(8_000), extent.1), RectangleResizeAxis::Width, PageLength(10_000),
            ).is_err());
            assert_eq!(
                document.resize_body_rectangle_axis(owner, extent, RectangleResizeAxis::Width, extent.0),
                Ok(false)
            );
            assert_eq!(document.encode(format).unwrap(), before);
            let checkpoint = document.checkpoint().unwrap();
            let adjacent = BodyParagraph { section: 1, paragraph: 0 };
            let neighbor = other_section_state(document.inner.core.document(), 0);
            for (axis, length) in [(RectangleResizeAxis::Width, 10_000), (RectangleResizeAxis::Height, 7_000)] {
                let mut expected = inspect(&document);
                match axis {
                    RectangleResizeAxis::Width => {
                        expected.common.width = length;
                        expected.drawing.shape_attr.current_width = length;
                    }
                    RectangleResizeAxis::Height => {
                        expected.common.height = length;
                        expected.drawing.shape_attr.current_height = length;
                    }
                }
                assert_eq!(
                    document.resize_body_rectangle_axis(owner, extent, axis, PageLength(length)),
                    Ok(true), "{format:?} {axis:?}"
                );
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(serde_json::to_value(inspect(&reopened)).unwrap(), serde_json::to_value(expected).unwrap());
                assert_eq!(reopened.paragraph_text(anchor).unwrap(), "neighbor");
                assert_eq!(reopened.paragraph_text(adjacent).unwrap(), "other section");
                assert_eq!(other_section_state(document.inner.core.document(), 0), neighbor);
                assert_eq!(
                    section_model_digest(&copy_section_model(&reopened.inner.core.document().sections[1])),
                    section_model_digest(&copy_section_model(&document.inner.core.document().sections[1])),
                );
                document.restore_checkpoint(&checkpoint).unwrap();
                assert_eq!(document.encode(format).unwrap(), before);
            }
            let next = (PageLength(10_000), PageLength(7_000));
            assert_eq!(
                document.resize_body_rectangle(owner, extent, (next.0, PageLength(0))),
                Err(EditDocumentError::InvalidRange),
            );
            assert!(document.resize_body_rectangle(owner, (extent.0, next.1), next).is_err());
            assert_eq!(document.encode(format).unwrap(), before);
            assert_eq!(document.resize_body_rectangle(owner, extent, extent), Ok(false));

            let mut expected = inspect(&document);
            expected.common.width = next.0.0;
            expected.common.height = next.1.0;
            expected.drawing.shape_attr.current_width = next.0.0;
            expected.drawing.shape_attr.current_height = next.1.0;
            assert_eq!(document.resize_body_rectangle(owner, extent, next), Ok(true), "{format:?}");
            let after = document.encode(format).unwrap();
            let reopened = open_document(&after).unwrap();
            let objects = reopened.body_objects(anchor).unwrap();
            let [object] = objects.as_slice() else { panic!("expected one body rectangle"); };
            assert_eq!((object.address, object.width, object.height), (owner, next.0, next.1));
            assert_eq!(serde_json::to_value(inspect(&reopened)).unwrap(), serde_json::to_value(expected).unwrap());
            assert_eq!(reopened.paragraph_text(anchor).unwrap(), "neighbor");
            assert_eq!(reopened.paragraph_text(adjacent).unwrap(), "other section");
            assert_eq!(other_section_state(document.inner.core.document(), 0), neighbor);
            let edited = document.checkpoint().unwrap();
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), before);
            document.restore_checkpoint(&edited).unwrap();
            assert_eq!(document.encode(format).unwrap(), after);
        }
    }

    #[test]
    fn edits_only_the_plain_caption_of_its_table_or_picture() {
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let mut png = Vec::new();
        let encoder = png::Encoder::new(&mut png, 1, 1);
        {
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[42]).unwrap();
            writer.finish().unwrap();
        }
        for kind in [BodyObjectKind::Table, BodyObjectKind::Picture] {
            let mut seed = new_document(NewDocument::default()).unwrap();
            seed.inner.core.insert_text_native(0, 0, 0, "본문🙂").unwrap();
            let cell = if kind == BodyObjectKind::Table {
                seed.inner.core.create_table_native(0, 0, 0, 1, 1).unwrap();
                TABLE_CAPTION_CELL
            } else {
                seed.insert_inline_png(
                    crate::TextPosition { paragraph: first, byte: 0 }, PageLength(2_250), PageLength(1_500), &png,
                ).unwrap();
                0
            };
            let owner = (0..seed.inner.core.document().sections[0].paragraphs.len())
                .flat_map(|paragraph| seed.body_objects(BodyParagraph { paragraph, ..first }).unwrap())
                .find(|object| object.kind == kind).unwrap().address;
            let anchor = owner.anchor;
            assert_eq!(seed.body_caption_text(owner, 0), Err(EditDocumentError::UnsupportedContent));
            let core = &mut seed.inner.core;
            let props = r#"{"hasCaption":true}"#;
            if kind == BodyObjectKind::Table {
                core.set_table_properties_native(0, anchor.paragraph, owner.control, props).unwrap();
            } else {
                core.set_picture_properties_native(0, 0, owner.control, props).unwrap();
            }
            let control = &mut core.document_mut().sections[0].paragraphs[anchor.paragraph].controls[owner.control];
            let caption = match control {
                Control::Table(table) => table.caption.as_mut().unwrap(),
                Control::Picture(picture) => picture.caption.as_mut().unwrap(),
                _ => unreachable!(),
            };
            caption.paragraphs.push(Paragraph::new_empty());
            core.insert_text_in_cell_native(0, anchor.paragraph, owner.control, cell, 1, 0, "설명🙂").unwrap();
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
                let objects = document.body_objects(anchor).unwrap();
                let caption = objects.iter().find(|object| object.kind == kind).unwrap();
                assert_eq!(caption.caption_paragraphs, Some(2));
                let owner = caption.address;
                let before = document.encode(format).unwrap();
                let body: Vec<_> = document.inner.core.document().sections[0].paragraphs.iter()
                    .map(|paragraph| paragraph.text.clone()).collect();
                let numbered = document.body_caption_text(owner, 0).unwrap().to_owned();
                assert_eq!(document.body_caption_text(owner, 1), Ok("설명🙂"));
                assert_eq!(document.replace_body_caption_text(owner, 0, 0..0, "x"), Err(EditDocumentError::UnsupportedContent));
                FAIL_AFTER_TEXT_CHANGE.with(|failure| failure.set(Some("설명한글𐐷".into())));
                assert_eq!(
                    document.replace_body_caption_text(owner, 1, "설명".len().."설명🙂".len(), "한글𐐷"),
                    Err(EditDocumentError::EditFailed),
                    "{kind:?} {format:?}"
                );
                assert!(FAIL_AFTER_TEXT_CHANGE.with(|failure| failure.take()).is_none());
                assert_eq!(document.encode(format).unwrap(), before);
                assert_eq!(
                    document.replace_body_caption_text(owner, 1, "설명".len().."설명🙂".len(), "한글𐐷"),
                    Ok(true), "{kind:?} {format:?}"
                );
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.body_caption_text(owner, 1), Ok("설명한글𐐷"));
                assert_eq!(reopened.body_caption_text(owner, 0), Ok(numbered.as_str()));
                assert!(reopened.inner.core.document().sections[0].paragraphs.iter()
                    .map(|paragraph| &paragraph.text).eq(&body));
                assert_eq!(reopened.body_objects(anchor).unwrap(), objects);
                if kind == BodyObjectKind::Picture {
                    let address = crate::PictureAddress { anchor, control: owner.control };
                    assert_eq!(reopened.body_png_picture(address).unwrap().png, png);
                }
            }
        }
    }

    #[test]
    fn picture_caption_preserves_a_styled_run_and_rejects_cross_style_replacement() {
        use ::rhwp::model::{paragraph::CharShapeRef, style::CharShapeMods};
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let mut png = Vec::new();
        let mut writer = png::Encoder::new(&mut png, 1, 1).write_header().unwrap();
        writer.write_image_data(&[42]).unwrap();
        writer.finish().unwrap();
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.inner.core.insert_text_native(0, 0, 0, "본문🙂").unwrap();
        let picture = seed.insert_inline_png(
            crate::TextPosition { paragraph: anchor, byte: 0 }, PageLength(2250), PageLength(1500), &png,
        ).unwrap();
        let owner = BodyObjectAddress { anchor, control: picture.control };
        let core = &mut seed.inner.core;
        core.set_picture_properties_native(0, 0, owner.control, r#"{"hasCaption":true}"#).unwrap();
        let bold = core.document_mut().find_or_create_char_shape(0, &CharShapeMods {
            bold: Some(true), ..Default::default()
        });
        let Control::Picture(pic) = &mut core.document_mut().sections[0].paragraphs[0].controls[owner.control]
            else { panic!("picture owner") };
        pic.caption.as_mut().unwrap().paragraphs.push(Paragraph::new_empty());
        core.insert_text_in_cell_native(0, 0, owner.control, 0, 1, 0, "앞굵🙂은뒤").unwrap();
        let Control::Picture(pic) = &mut core.document_mut().sections[0].paragraphs[0].controls[owner.control]
            else { panic!("picture owner") };
        pic.caption.as_mut().unwrap().paragraphs[1].char_shapes = vec![
            CharShapeRef { start_pos: 0, char_shape_id: 0 },
            CharShapeRef { start_pos: 1, char_shape_id: bold },
            CharShapeRef { start_pos: 5, char_shape_id: 0 },
        ];
        let styles = |doc: &crate::Document| {
            let host = body_paragraph(&doc.inner.core, anchor).unwrap();
            let para = story_paragraph(host, owner.control, ObjectStory::Caption, 1).unwrap();
            character_shapes(para).unwrap()
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = open_document(&seed.encode(format).unwrap()).unwrap();
            let before = doc.encode(format).unwrap();
            let checkpoint = doc.checkpoint().unwrap();
            let object = doc.body_objects(anchor).unwrap();
            let numbered = doc.body_caption_text(owner, 0).unwrap().to_owned();
            let original_styles = styles(&doc);
            assert_eq!(original_styles, [0, bold, bold, bold, 0], "{format:?}");
            assert_eq!(doc.replace_body_caption_text(owner, 1, 0.."앞굵🙂".len(), "새"),
                Err(EditDocumentError::UnsupportedContent), "{format:?}");
            assert_eq!(doc.encode(format).unwrap(), before);
            for (range, expected, expected_styles) in [
                ("앞굵".len().."앞굵🙂".len(), "앞굵한𐐷은뒤", vec![0, bold, bold, bold, bold, 0]),
                ("앞".len().."앞굵🙂".len(), "앞한𐐷은뒤", vec![0, bold, bold, bold, 0]),
            ] {
                assert_eq!(doc.replace_body_caption_text(owner, 1, range.clone(), "한𐐷"),
                    Ok(true), "{format:?} {range:?}");
                let saved = open_document(&doc.encode(format).unwrap()).unwrap();
                assert_eq!(saved.body_caption_text(owner, 1), Ok(expected));
                assert_eq!(styles(&saved), expected_styles, "{format:?} {range:?}");
                assert_eq!(saved.body_caption_text(owner, 0), Ok(numbered.as_str()));
                assert_eq!(saved.body_objects(anchor).unwrap(), object);
                assert_eq!(saved.paragraph_text(anchor).unwrap(), "본문🙂");
                assert_eq!(saved.body_png_picture(picture).unwrap().png, png);
                doc.restore_checkpoint(&checkpoint).unwrap();
                assert_eq!(doc.encode(format).unwrap(), before);
            }
        }
    }

    #[test]
    fn table_caption_run_boundary_preserves_style_and_table_cells() {
        use ::rhwp::model::{paragraph::CharShapeRef, style::CharShapeMods};
        let mut seed = new_document(NewDocument::default()).unwrap();
        let core = &mut seed.inner.core;
        core.insert_text_native(0, 0, 0, "본문🙂").unwrap();
        core.create_table_native(0, 0, 0, 1, 1).unwrap();
        let (anchor, control) = core.document().sections[0].paragraphs.iter().enumerate()
            .find_map(|(paragraph, host)| host.controls.iter().position(|control| matches!(control, Control::Table(_)))
                .map(|control| (BodyParagraph { section: 0, paragraph }, control))).unwrap();
        let owner = BodyObjectAddress { anchor, control };
        let table = crate::TableAddress { anchor, control };
        let cell = crate::CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        core.set_table_properties_native(0, anchor.paragraph, control, r#"{"hasCaption":true}"#).unwrap();
        core.insert_text_in_cell_native(0, anchor.paragraph, control, 0, 0, 0, "셀𐐷").unwrap();
        let bold = core.document_mut().find_or_create_char_shape(0, &CharShapeMods {
            bold: Some(true), ..Default::default()
        });
        let Control::Table(table) = &mut core.document_mut().sections[0].paragraphs[anchor.paragraph].controls[control]
            else { panic!("table owner") };
        table.caption.as_mut().unwrap().paragraphs.push(Paragraph::new_empty());
        core.insert_text_in_cell_native(0, anchor.paragraph, control, TABLE_CAPTION_CELL, 1, 0, "앞굵🙂은뒤").unwrap();
        let Control::Table(table) = &mut core.document_mut().sections[0].paragraphs[anchor.paragraph].controls[control]
            else { panic!("table owner") };
        table.caption.as_mut().unwrap().paragraphs[1].char_shapes = vec![
            CharShapeRef { start_pos: 0, char_shape_id: 0 },
            CharShapeRef { start_pos: 1, char_shape_id: bold },
            CharShapeRef { start_pos: 5, char_shape_id: 0 },
        ];

        let styles = |doc: &crate::Document| {
            let host = body_paragraph(&doc.inner.core, anchor).unwrap();
            character_shapes(story_paragraph(host, control, ObjectStory::Caption, 1).unwrap()).unwrap()
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = open_document(&seed.encode(format).unwrap()).unwrap();
            assert_eq!(styles(&doc), [0, bold, bold, bold, 0]);
            let numbered = doc.body_caption_text(owner, 0).unwrap().to_owned();
            let before = doc.encode(format).unwrap();
            let checkpoint = doc.checkpoint().unwrap();
            let wrong = BodyObjectAddress { control: usize::MAX, ..owner };
            assert_eq!(doc.replace_body_caption_text(wrong, 1, 0..0, "오류"),
                Err(EditDocumentError::UnsupportedContent));
            assert_eq!(doc.encode(format).unwrap(), before);
            assert_eq!(doc.replace_body_caption_text(owner, 1, "앞".len().."앞굵🙂".len(), "한𐐷"), Ok(true));
            let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_caption_text(owner, 1), Ok("앞한𐐷은뒤"));
            assert_eq!(styles(&reopened), [0, bold, bold, bold, 0], "{format:?}");
            assert_eq!(reopened.body_caption_text(owner, 0), Ok(numbered.as_str()));
            assert_eq!(reopened.cell_paragraph_text(cell).unwrap(), "셀𐐷");
            // A table made at the start of the text stands above it, as in Hangul 2024 (12-22).
            assert_eq!(reopened.paragraph_text(BodyParagraph { section: 0, paragraph: anchor.paragraph + 1 }).unwrap(), "본문🙂");
            assert_eq!(reopened.body_objects(anchor), doc.body_objects(anchor));
            doc.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(doc.encode(format).unwrap(), before);
        }
    }

    #[test]
    fn b079_first_table_caption_tail_preservation_probe() {
        b079_first_caption_tail_probe(CaptionTailProbe::Direct);
    }

    #[test]
    #[ignore = "staged model-write experiment; product uses the guarded caption transaction"]
    fn b079_staged_first_caption_tail_keeps_saved_second_line() {
        b079_first_caption_tail_probe(CaptionTailProbe::ModelExperiment);
    }

    #[test]
    fn b079_staged_first_caption_digit_append_preserves_saved_neighbor() {
        b079_first_caption_tail_probe(CaptionTailProbe::Guarded);
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum CaptionTailProbe { Direct, ModelExperiment, Guarded }

    fn b079_first_caption_tail_probe(probe: CaptionTailProbe) {
        let staged = probe == CaptionTailProbe::Guarded;
        use ::rhwp::model::{paragraph::CharShapeRef, style::CharShapeMods};
        let source = include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwpx");
        let mut seed = open_document(source).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 1 };
        let mut model = seed.inner.core.document().clone();
        let bold = model.find_or_create_char_shape(0, &CharShapeMods { bold: Some(true), ..Default::default() });
        if staged {
            model.header.compressed = true;
        }
        let section = &mut model.sections[0];
        section.raw_stream = None;
        section.raw_provenance = None;
        let (control, table) = section.paragraphs[anchor.paragraph].controls.iter_mut().enumerate()
            .find_map(|(index, control)| match control { Control::Table(table) => Some((index, table)), _ => None })
            .unwrap();
        let owner = BodyObjectAddress { anchor, control };
        let caption = table.caption.as_mut().unwrap();
        let [first, second] = caption.paragraphs.as_mut_slice() else { panic!("expected two caption paragraphs"); };
        *first = second.clone();
        first.delete_text_at(0, first.text.chars().count());
        first.insert_text_at(0, "A1");
        first.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: bold }];
        first.line_segs[0].vertical_pos = 0;
        if staged {
            second.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: bold }];
        }
        seed.inner.core.set_document(model);

        fn caption_lines(node: &RenderNode, owner: BodyObjectAddress, lines: &mut Vec<Rect>) {
            if !node.visible || node.editor_only { return; }
            if matches!(&node.node_type, RenderNodeType::TextLine(line)
                if line.caption_owner.is_some_and(|tag| tag.sec_idx == owner.anchor.section
                    && tag.para_idx == owner.anchor.paragraph && tag.control_idx == owner.control))
            {
                lines.push(page_rect(node.bbox));
            }
            for child in &node.children { caption_lines(child, owner, lines); }
        }
        let geometry = |doc: &crate::Document| {
            let tree = doc.inner.core.build_page_render_tree(0).unwrap();
            let mut lines = Vec::new();
            caption_lines(&tree.root, owner, &mut lines);
            lines.sort_by(|a, b| a.y.total_cmp(&b.y));
            lines
        };
        let caption_record = |doc: &crate::Document, paragraph| {
            story_paragraph(body_paragraph(&doc.inner.core, anchor).unwrap(), control, ObjectStory::Caption, paragraph)
                .unwrap().clone()
        };
        fn report_delta(label: &str, before: &impl serde::Serialize, after: &impl serde::Serialize) {
            fn walk(path: &str, before: &serde_json::Value, after: &serde_json::Value) {
                use serde_json::Value;
                if before == after { return; }
                match (before, after) {
                    (Value::Object(before), Value::Object(after)) => {
                        for (key, value) in before {
                            walk(&format!("{path}.{key}"), value, after.get(key).unwrap_or(&Value::Null));
                        }
                        for (key, value) in after {
                            if !before.contains_key(key) { walk(&format!("{path}.{key}"), &Value::Null, value); }
                        }
                    }
                    (Value::Array(before), Value::Array(after)) if before.len() == after.len() => {
                        for (index, (before, after)) in before.iter().zip(after).enumerate() {
                            walk(&format!("{path}[{index}]"), before, after);
                        }
                    }
                    _ => println!("{path}: {before} -> {after}"),
                }
            }
            walk(label, &serde_json::to_value(before).unwrap(), &serde_json::to_value(after).unwrap());
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = open_document(&seed.encode(format).unwrap()).unwrap();
            if staged && format == DocumentFormat::Hwp {
                assert!(doc.inner.core.document().header.compressed);
            }
            let before = doc.encode(format).unwrap();
            let old_geometry = geometry(&doc);
            assert_eq!(old_geometry.len(), 2, "{format:?}: {old_geometry:?}");
            let old_second = record_digest(&caption_record(&doc, 1));
            let old_page = doc.layout(crate::PageRange(0..1)).unwrap();
            let checkpoint = doc.checkpoint().unwrap();
            let wrong = BodyObjectAddress { control: usize::MAX, ..owner };
            assert!(doc.replace_body_caption_text(wrong, 0, 2..2, "2").is_err());
            assert_eq!(doc.encode(format).unwrap(), before);
            if probe == CaptionTailProbe::ModelExperiment {
                let mut locked = open_document(&before).unwrap();
                let mut locked_model = locked.inner.core.document().clone();
                let locked_section = &mut locked_model.sections[0];
                locked_section.raw_stream = None;
                locked_section.raw_provenance = None;
                let Control::Table(locked_table) = &mut locked_section.paragraphs[anchor.paragraph].controls[control]
                    else { unreachable!() };
                locked_table.common.locked = true;
                locked.inner.core.set_document(locked_model);
                let locked_bytes = locked.encode(format).unwrap();
                assert_eq!(locked.replace_body_caption_text(owner, 0, 2..2, "2"), Err(EditDocumentError::UnsupportedContent));
                assert_eq!(locked.encode(format).unwrap(), locked_bytes);

                let mut model = doc.inner.core.document().clone();
                let section = &mut model.sections[0];
                assert!(raw_section_can_rebuild(section, &copy_section_model(section)));
                section.raw_stream = None;
                section.raw_provenance = None;
                let Control::Table(table) = &mut section.paragraphs[anchor.paragraph].controls[control]
                    else { unreachable!() };
                assert!(!table.common.locked);
                let paragraphs = &mut table.caption.as_mut().unwrap().paragraphs;
                assert_eq!(paragraphs[0].line_segs.len(), 1);
                assert_eq!(paragraphs[1].line_segs[0].vertical_pos, 2300);
                paragraphs[0].insert_text_at(2, "2");
                let staged_section = section_model_digest(section);
                let resources = document_resource_state(doc.inner.core.document());
                let neighbors = other_section_state(doc.inner.core.document(), 0);

                let mut scratch = open_document(&before).unwrap();
                scratch.inner.core.set_document(model);
                let encoded = scratch.encode(format).unwrap();
                let reopened = open_document(&encoded).unwrap();
                for candidate in [&scratch, &reopened] {
                    let model = candidate.inner.core.document();
                    let section = &model.sections[0];
                    assert_eq!(section_model_digest(section), staged_section, "{format:?}");
                    assert!(raw_section_can_rebuild(section, &copy_section_model(section)));
                    assert!(document_resource_state(model) == resources);
                    assert_eq!(other_section_state(model, 0), neighbors);
                    assert_eq!(candidate.body_caption_text(owner, 0), Ok("A12"));
                    assert_eq!(character_shapes(&caption_record(candidate, 0)).unwrap(), [bold; 3]);
                    assert_eq!(record_digest(&caption_record(candidate, 1)), old_second);
                    let lines = geometry(candidate);
                    assert_eq!(lines.len(), 2, "{format:?}");
                    assert_eq!((lines[0].x, lines[0].y, lines[0].height, lines[1]),
                        (old_geometry[0].x, old_geometry[0].y, old_geometry[0].height, old_geometry[1]));
                    let mut projected = candidate.layout(crate::PageRange(0..1)).unwrap();
                    let paper = projected.pages[0].size;
                    assert!(lines[0].x >= paper.x && lines[0].x + lines[0].width <= paper.x + paper.width);
                    assert!(lines[0].y >= paper.y && lines[0].y + lines[0].height <= lines[1].y);
                    let mut baseline = old_page.clone();
                    let strip_target = |layout: &mut crate::PageLayout, text: &str, line: Rect| {
                        let runs = &mut layout.pages[0].text;
                        let count = runs.len();
                        runs.retain(|run| !(run.text == text && intersect_rects(run.bounds, line).is_some()));
                        assert_eq!(runs.len() + 1, count, "{format:?}: exact target run");
                    };
                    strip_target(&mut baseline, "A1", old_geometry[0]);
                    strip_target(&mut projected, "A12", lines[0]);
                    assert_eq!(projected, baseline, "{format:?}: neighboring layout");
                }
                assert_eq!(reopened.encode(format).unwrap(), encoded);
                assert_eq!(doc.encode(format).unwrap(), before);
                assert_eq!(geometry(&doc), old_geometry);
                continue;
            }
            let result = if staged {
                let result = doc.replace_body_caption_text(owner, 0, 2..2, "2");
                assert_eq!(result, Ok(true), "{format:?}: staged append");
                result
            } else {
                doc.inner.replace_object_story_text(owner, ObjectStory::Caption, 0, 2..2, "2")
            };
            println!("{format:?} first caption tail: {result:?}");
            if result == Err(EditDocumentError::EditFailed) {
                assert_eq!(doc.encode(format).unwrap(), before);
                assert_eq!(geometry(&doc), old_geometry);
                let mut raw = open_document(&before).unwrap();
                raw.inner.core.insert_text_in_cell_native(0, anchor.paragraph, control, TABLE_CAPTION_CELL, 0, 2, "2").unwrap();
                let actual_first = caption_record(&raw, 0);
                assert_eq!(actual_first.text, "A12");
                println!("{format:?} styles after raw insertion: {:?}", character_shapes(&actual_first));
                let mut expected_first = caption_record(&doc, 0);
                expected_first.text.clone_from(&actual_first.text);
                expected_first.char_count = actual_first.char_count;
                expected_first.has_para_text = actual_first.has_para_text;
                expected_first.char_offsets.clone_from(&actual_first.char_offsets);
                expected_first.char_shapes.clone_from(&actual_first.char_shapes);
                expected_first.line_segs.clone_from(&actual_first.line_segs);
                expected_first.hwpx_axis_shift = actual_first.hwpx_axis_shift;
                expected_first.layout_only_fill_lines = actual_first.layout_only_fill_lines;
                report_delta("first", &expected_first, &actual_first);
                assert_eq!(record_digest(&expected_first), record_digest(&actual_first));
                assert_eq!(character_shapes(&actual_first).unwrap(), [bold; 3]);
                let after = &raw.inner.core.document().sections[0];
                let mut expected = copy_section_model(&doc.inner.core.document().sections[0]);
                let Control::Table(table) = &mut expected.paragraphs[anchor.paragraph].controls[control]
                    else { unreachable!() };
                let paragraphs = &mut table.caption.as_mut().unwrap().paragraphs;
                paragraphs[0] = actual_first;
                let actual_second = caption_record(&raw, 1);
                report_delta("second", &paragraphs[1], &actual_second);
                assert_eq!(paragraphs[1].line_segs[0].vertical_pos, 2300);
                assert_eq!(actual_second.line_segs[0].vertical_pos, 1600);
                paragraphs[1].line_segs[0].vertical_pos = 1600;
                assert_eq!(record_digest(&paragraphs[1]), record_digest(&actual_second));
                for (old, new) in expected.paragraphs.iter_mut().zip(&after.paragraphs) {
                    old.line_segs.clone_from(&new.line_segs);
                    old.layout_only_fill_lines = new.layout_only_fill_lines;
                    old.hwpx_axis_shift = new.hwpx_axis_shift;
                }
                report_delta("section definition", &expected.section_def, &after.section_def);
                report_delta("section after isolating both caption paragraphs", &expected.paragraphs, &after.paragraphs);
                assert_eq!(section_model_digest(&expected), section_model_digest(after));
                assert!(document_resource_state(doc.inner.core.document()) == document_resource_state(raw.inner.core.document()));
                assert_eq!(other_section_state(doc.inner.core.document(), 0), other_section_state(raw.inner.core.document(), 0));
                continue;
            }
            assert_eq!(result, Ok(true), "{format:?}");
            let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            for candidate in [&doc, &reopened] {
                assert_eq!(candidate.body_caption_text(owner, 0), Ok("A12"));
                assert_eq!(character_shapes(&caption_record(candidate, 0)).unwrap(), [bold; 3]);
                assert_eq!(record_digest(&caption_record(candidate, 1)), old_second);
                if staged {
                    let second = caption_record(candidate, 1);
                    assert_eq!(second.line_segs[0].vertical_pos, 2300);
                    assert!(character_shapes(&second).unwrap().iter().all(|&id| id == bold));
                    if format == DocumentFormat::Hwp {
                        assert!(candidate.inner.core.document().header.compressed);
                    }
                }
                let lines = geometry(candidate);
                assert_eq!(lines.len(), 2, "{format:?}: {lines:?}");
                assert_eq!((lines[0].y, lines[0].height, lines[1]), (old_geometry[0].y, old_geometry[0].height, old_geometry[1]));
                let page = candidate.layout(crate::PageRange(0..1)).unwrap();
                assert_eq!(page.total_pages, old_page.total_pages);
                assert_eq!(page.pages[0].tables, old_page.pages[0].tables);
                assert!(lines[0].x >= 0.0 && lines[0].x + lines[0].width <= page.pages[0].size.width);
            }
            if staged {
                assert_eq!(reopened.encode(format).unwrap(), doc.encode(format).unwrap());
            }
            doc.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(doc.encode(format).unwrap(), before);
        }
    }

    #[test]
    fn textbox_vertical_alignment_bits_survive_native_save() {
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let mut seed = new_document(NewDocument::default()).unwrap();
        let core = &mut seed.inner.core;
        core.insert_text_native(0, 0, 0, "인접 본문🙂").unwrap();
        core.create_shape_control_native(
            0, 0, 0, 9_000, 6_000, 12_000, 18_000, false, "Square", "textbox", false, false, &[],
        ).unwrap();
        let control = core.document().sections[0].paragraphs[0].controls.iter()
            .position(|item| matches!(item, Control::Shape(_))).unwrap();
        let owner = BodyObjectAddress { anchor, control };
        core.insert_text_in_cell_native(0, 0, control, 0, 0, 0, "상자𐐷").unwrap();

        let inspect = |document: &crate::Document| {
            let core = &document.inner.core;
            let Control::Shape(shape) = &core.document().sections[0].paragraphs[0].controls[control]
                else { panic!("text box owner changed") };
            let box_bits = shape.drawing().unwrap().text_box.as_ref().unwrap().list_attr;
            let properties = core.get_shape_properties_native(0, 0, control).unwrap();
            (box_bits, serde_json::from_str::<serde_json::Value>(&properties).unwrap())
        };
        for (alignment, code) in [("Top", 0), ("Center", 1), ("Bottom", 2)] {
            seed.inner.core.set_shape_properties_native(
                0, 0, control, &format!(r#"{{"tbVerticalAlign":"{alignment}"}}"#),
            ).unwrap();
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let source = seed.encode(format).unwrap();
                let document = open_document(&source).unwrap();
                let (bits, properties) = inspect(&document);
                assert_eq!((bits >> 5) & 3, code);
                assert_eq!(properties["tbVerticalAlign"], alignment);
                assert_eq!(properties["tbVerticalAlignKnown"], true);
                let copy = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(inspect(&copy), (bits, properties));
                assert_eq!(copy.paragraph_text(anchor).unwrap(), "인접 본문🙂");
                assert_eq!(copy.body_text_box_text(owner, 0), Ok("상자𐐷"));
            }
        }

        const OTHER_BIT: u32 = 1 << 16;
        let Control::Shape(shape) = &mut seed.inner.core.document_mut().sections[0].paragraphs[0].controls[control]
            else { panic!("text box owner changed") };
        shape.drawing_mut().unwrap().text_box.as_mut().unwrap().list_attr = OTHER_BIT | (3 << 5);
        let reserved = open_document(&seed.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let (bits, properties) = inspect(&reserved);
        assert_eq!(bits, OTHER_BIT | (3 << 5));
        assert_eq!(properties["tbVerticalAlignKnown"], false);
        assert_eq!(inspect(&open_document(&reserved.encode(DocumentFormat::Hwp).unwrap()).unwrap()), (bits, properties));
        match reserved.encode(DocumentFormat::Hwpx) {
            Ok(bytes) => {
                let (converted_bits, converted) = inspect(&open_document(&bytes).unwrap());
                println!("reserved HWP bits {bits:#x} -> HWPX {converted_bits:#x}, alignment={}, known={}",
                    converted["tbVerticalAlign"], converted["tbVerticalAlignKnown"]);
            }
            Err(error) => println!("reserved HWP to HWPX refused: {error:?}"),
        }
    }

    #[test]
    fn g038_direct_rectangle_style_order_hwp() {
        check_g038_direct_rectangle_order(DocumentFormat::Hwp);
    }

    #[test]
    fn g038_direct_rectangle_style_order_hwpx() {
        check_g038_direct_rectangle_order(DocumentFormat::Hwpx);
    }

    fn g038_direct_rectangle_order_fixture() -> (crate::Document, u8, u8) {
        use ::rhwp::model::paragraph::CharShapeRef;
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let mut seed = new_document(NewDocument::default()).unwrap();
        let object_style = seed.create_paragraph_style(0, "G038 글상자").unwrap();
        let body_style = seed.create_paragraph_style(0, "G038 본문").unwrap();
        seed.set_next_paragraph_style(object_style, body_style).unwrap();
        seed.set_next_paragraph_style(body_style, object_style).unwrap();
        let (_, inherited) = seed.paragraph_style_shape_ids(object_style).unwrap();
        let core = &mut seed.inner.core;
        core.insert_text_native(0, 0, 0, "앞🙂").unwrap();
        core.split_paragraph_native(0, 0, 2, None).unwrap();
        core.insert_text_native(0, 1, 0, "이웃 본문").unwrap();
        core.create_shape_control_native(
            0, 0, 1, 18_000, 3_000, 0, 0, true, "Square", "textbox", false, false, &[],
        ).unwrap();
        let owner = seed.body_objects(anchor).unwrap().into_iter()
            .find(|item| item.kind == BodyObjectKind::TextBox).unwrap().address;
        let core = &mut seed.inner.core;
        core.insert_text_in_cell_native(0, 0, owner.control, 0, 0, 0, "상자🙂").unwrap();
        let model = core.document_mut();
        let direct = (0..model.doc_info.char_shapes.len() as u32)
            .find(|&id| id != u32::from(inherited)).unwrap();
        let section = &mut model.sections[0];
        section.paragraphs[1].style_id = body_style;
        let rectangle = rectangle_style_paragraph_mut(&mut section.paragraphs[0].controls[owner.control]).unwrap();
        rectangle.style_id = object_style;
        rectangle.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: direct }];
        section.raw_stream = None;
        section.raw_provenance = None;
        let canonical = open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        (canonical, object_style, body_style)
    }

    fn protect_g038_rectangle(doc: &mut crate::Document, owner: BodyObjectAddress) {
        let section = &mut doc.inner.core.document_mut().sections[0];
        let Control::Shape(shape) = &mut section.paragraphs[owner.anchor.paragraph].controls[owner.control]
        else { unreachable!() };
        let ShapeObject::Rectangle(rectangle) = shape.as_mut() else { unreachable!() };
        rectangle.common.locked = true;
        section.raw_stream = None;
        section.raw_provenance = None;
    }

    #[test]
    #[ignore = "exports separate G038 Rectangle inputs for the isolated HWND checks"]
    fn g038_export_direct_rectangle_order_fixtures() {
        use std::io::Write;
        let dir = std::path::PathBuf::from(std::env::var_os("JUEONY_G038_RECTANGLE_FIXTURES").unwrap());
        let (canonical, object_style, body_style) = g038_direct_rectangle_order_fixture();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = canonical.encode(format).unwrap();
            let mut document = open_document(&input).unwrap();
            let (owner, id) = document.inner.style_order_direct_rectangle().unwrap();
            assert_eq!(id, object_style);
            assert_eq!(document.move_paragraph_style(object_style, body_style), Ok(true));
            let mut protected = open_document(&input).unwrap();
            protect_g038_rectangle(&mut protected, owner);
            let protected = protected.encode(format).unwrap();
            let mut reopened = open_document(&protected).unwrap();
            assert_eq!(reopened.move_paragraph_style(object_style, body_style), Err(EditDocumentError::UnsupportedContent));
            for (stem, bytes) in [("rectangle-order", input), ("rectangle-order-protected", protected)] {
                let mut file = std::fs::File::create_new(dir.join(format!("{stem}.{ext}"))).unwrap();
                file.write_all(&bytes).unwrap();
                let mut permissions = file.metadata().unwrap().permissions();
                permissions.set_readonly(true);
                file.set_permissions(permissions).unwrap();
            }
        }
    }

    fn check_g038_direct_rectangle_order(format: DocumentFormat) {
        let body = BodyParagraph { section: 0, paragraph: 1 };
        let (canonical, object_style, body_style) = g038_direct_rectangle_order_fixture();
        let original = canonical.encode(format).unwrap();
        let mut doc = open_document(&original).unwrap();
        let before = doc.encode(format).unwrap();
        let (owner, id) = doc.inner.style_order_direct_rectangle().unwrap();
        assert_eq!(id, object_style);
        let layout = doc.inner.layout(crate::PageRange(0..1)).unwrap();
        let host = body_paragraph(&doc.inner.core, owner.anchor).unwrap();
        let mut expected = story_paragraph(host, owner.control, ObjectStory::TextBox, 0).unwrap().clone();
        expected.style_id = body_style;
        let undo = doc.checkpoint().unwrap();
        assert_eq!(doc.move_paragraph_style(object_style, body_style), Ok(true));
        let after = doc.encode(format).unwrap();
        let redo = doc.checkpoint().unwrap();
        let reopened = open_document(&after).unwrap();
        let host = body_paragraph(&reopened.inner.core, owner.anchor).unwrap();
        let leaf = story_paragraph(host, owner.control, ObjectStory::TextBox, 0).unwrap();
        assert_eq!(record_digest(leaf), record_digest(&expected));
        assert_eq!(reopened.inner.style_order_direct_rectangle(), Ok((owner, body_style)));
        assert_eq!(reopened.body_paragraph_style(body), Ok(object_style));
        assert_eq!(reopened.paragraph_text(body), Ok("이웃 본문"));
        assert_eq!(reopened.next_paragraph_style(body_style), Ok(Some(object_style)));
        assert_eq!(reopened.next_paragraph_style(object_style), Ok(Some(body_style)));
        assert_eq!(reopened.inner.layout(crate::PageRange(0..1)).unwrap(), layout);
        assert!(reopened.paragraph_style_declarations().contains(&(body_style, "G038 글상자".into())));
        doc.restore_checkpoint(&undo).unwrap();
        assert_eq!(doc.encode(format).unwrap(), before);
        doc.restore_checkpoint(&redo).unwrap();
        assert_eq!(doc.encode(format).unwrap(), after);
        assert_eq!(doc.move_paragraph_style(body_style, object_style), Ok(true));

        protect_g038_rectangle(&mut doc, owner);
        let mut protected = open_document(&doc.encode(format).unwrap()).unwrap();
        let protected_bytes = protected.encode(format).unwrap();
        assert_eq!(protected.move_paragraph_style(object_style, body_style), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(protected.encode(format).unwrap(), protected_bytes);
        assert_eq!(open_document(&original).unwrap().encode(format).unwrap(), before);
    }

    #[test]
    fn n014_group_leaf_text_cannot_alias_direct_rectangle_hwp() {
        check_n014_group_leaf_provenance(DocumentFormat::Hwp);
    }

    #[test]
    fn n014_group_leaf_text_cannot_alias_direct_rectangle_hwpx() {
        check_n014_group_leaf_provenance(DocumentFormat::Hwpx);
    }

    fn n014_group_rectangle_node(
        root: &RenderNode, owner: BodyObjectAddress, child_index: usize,
    ) -> Option<&RenderNode> {
        use ::rhwp::renderer::render_tree::DirectGroupRectangleSource;
        let expected = DirectGroupRectangleSource {
            section: owner.anchor.section,
            paragraph: owner.anchor.paragraph,
            control: owner.control,
            child: child_index,
        };
        let mut pending = vec![root];
        let mut found = None;
        while let Some(node) = pending.pop() {
            if !node.visible || node.editor_only {
                continue;
            }
            if let RenderNodeType::Group(group) = &node.node_type {
                if (group.section_index, group.para_index, group.control_index)
                    == (Some(expected.section), Some(expected.paragraph), Some(expected.control))
                {
                    for child in &node.children {
                        if child.visible && !child.editor_only
                            && child.direct_group_rectangle_source() == Some(expected)
                            && matches!(&child.node_type, RenderNodeType::Rectangle(_))
                            && found.replace(child).is_some()
                        {
                            return None;
                        }
                    }
                }
                continue;
            }
            if matches!(&node.node_type, RenderNodeType::Page(_)
                | RenderNodeType::Body { .. } | RenderNodeType::Column(_))
            {
                pending.extend(&node.children);
            }
        }
        found
    }

    fn check_n014_group_leaf_provenance(format: DocumentFormat) {
        const TEXT: &str = "그룹 표시";
        let fixture = include_bytes!("../../../../apps/editor-native/tests/fixtures/grouped-textbox.hwpx");
        let mut seed = open_document(fixture).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let existing = seed.body_objects(anchor).unwrap();
        assert_eq!(existing.iter().filter(|item| item.kind == BodyObjectKind::Group).count(), 1);
        let core = &mut seed.inner.core;
        // Keep the existing group intact; place an independent Rectangle well
        // below it with exactly the same leaf text.
        core.create_shape_control_native(
            0, 0, 0, 18_000, 3_000, 9_000, 33_000, false, "InFrontOfText", "textbox", false, false, &[],
        ).unwrap();
        let direct = seed.body_objects(anchor).unwrap().into_iter()
            .find(|item| item.kind == BodyObjectKind::TextBox).unwrap().address;
        seed.inner.core.insert_text_in_cell_native(0, 0, direct.control, 0, 0, 0, TEXT).unwrap();
        let bytes = seed.encode(format).unwrap();
        let document = open_document(&bytes).unwrap();
        let before = document.encode(format).unwrap();
        let inspect = |document: &crate::Document| {
            let objects = document.body_objects(anchor).unwrap();
            let group = objects.iter().find(|item| item.kind == BodyObjectKind::Group).unwrap().address;
            let direct = objects.iter().find(|item| item.kind == BodyObjectKind::TextBox).unwrap().address;
            assert_ne!(group, direct);
            let host = body_paragraph(&document.inner.core, anchor).unwrap();
            let Control::Shape(shape) = &host.controls[group.control] else { panic!("expected Group") };
            let ShapeObject::Group(group_model) = shape.as_ref() else { panic!("expected Group") };
            let children: Vec<_> = group_model.children.iter().enumerate().filter_map(|(index, child)| {
                let ShapeObject::Rectangle(rectangle) = child else { return None; };
                let text = rectangle.drawing.text_box.as_ref()?.paragraphs.first()?.text.as_str();
                Some((index, text))
            }).collect();
            assert_eq!(children.len(), 1);
            assert_eq!(children[0].1, TEXT);
            let child = children[0].0;
            assert_eq!(child, 0);
            let tree = document.inner.core.build_page_render_tree(0).unwrap();
            let leaf = n014_group_rectangle_node(&tree.root, group, child)
                .unwrap_or_else(|| panic!("{format:?}: page 0 missing group Rectangle {group:?}/{child}"));
            assert!(n014_group_rectangle_node(&tree.root, direct, child).is_none());
            assert!(n014_group_rectangle_node(&tree.root, group, child + 1).is_none());
            fn runs(node: &RenderNode, text: &mut String) {
                if !node.visible || node.editor_only {
                    return;
                }
                if let RenderNodeType::TextRun(run) = &node.node_type {
                    assert!(!run.is_vertical && run.rotation == 0.0);
                    text.push_str(run.display_or_text());
                }
                for child in &node.children {
                    runs(child, text);
                }
            }
            let mut rendered = String::new();
            runs(leaf, &mut rendered);
            assert_eq!(rendered, TEXT);
            assert_eq!(rendered.encode_utf16().count(), children[0].1.encode_utf16().count());
            assert_eq!(document.body_text_box_text(group, 0), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(document.body_text_box_text(direct, 0), Ok(TEXT));
            let layout = document.inner.layout(crate::PageRange(0..1)).unwrap();
            let [page] = layout.pages.as_slice() else { panic!("expected one page") };
            assert_eq!(layout.total_pages, 1);
            let [projected] = page.text_boxes.as_slice() else { panic!("only the direct Rectangle is a view owner") };
            assert_eq!(projected.owner, direct);
            assert!(projected.restorable_selection);
            let proof = projected.story_runs.expect("complete direct Rectangle text runs");
            assert_eq!(proof.utf16_len as usize, TEXT.encode_utf16().count());
            let end = proof.first + proof.count;
            let direct_runs = &page.text[proof.first..end];
            assert_eq!(direct_runs.iter().map(|run| run.text.as_str()).collect::<String>(), TEXT);
            let grouped = page.text[..proof.first].iter().chain(&page.text[end..])
                .find(|run| run.text.contains(TEXT)).expect("visible group leaf");
            assert!(intersect_rects(grouped.bounds, projected.bounds).is_none());
            (group, children[0].0, direct, layout)
        };
        let expected = inspect(&document);
        let copy = open_document(&before).unwrap();
        assert_eq!(inspect(&copy), expected);
        assert_eq!(document.encode(format).unwrap(), before);
    }

    #[test]
    fn n014_group_run_ranges_follow_saved_child_order_hwp() {
        check_n014_group_run_ranges(DocumentFormat::Hwp);
    }

    #[test]
    fn n014_group_run_ranges_follow_saved_child_order_hwpx() {
        check_n014_group_run_ranges(DocumentFormat::Hwpx);
    }

    #[test]
    fn n014_nested_group_saved_path_stays_read_only_hwp() {
        check_n014_nested_group_saved_path(DocumentFormat::Hwp);
    }

    #[test]
    fn n014_nested_group_saved_path_stays_read_only_hwpx() {
        check_n014_nested_group_saved_path(DocumentFormat::Hwpx);
    }

    fn check_n014_nested_group_saved_path(format: DocumentFormat) {
        use ::rhwp::model::shape::GroupShape;

        const FIXTURE: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/grouped-textbox.hwpx");
        const TEXT: &str = "그룹🙂 표시";
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        assert!(direct_group_hit_ancestors(&[]).is_none());

        // Separate saved documents. The second moves the same nested group
        // past the original non-text sibling, invalidating the old child path.
        for (outer_index, overlap) in [(0, false), (1, false), (0, true)] {
            let mut seed = open_document(FIXTURE).unwrap();
            let group = seed.body_objects(anchor).unwrap().into_iter()
                .find(|object| object.kind == BodyObjectKind::Group).unwrap().address;
            let section = &mut seed.inner.core.document_mut().sections[0];
            let Control::Shape(shape) = &mut section.paragraphs[0].controls[group.control] else { panic!("group control"); };
            let ShapeObject::Group(outer) = shape.as_mut() else { panic!("root group"); };
            assert_eq!(outer.children.len(), 2);
            let mut leaf = outer.children[0].clone();
            let nested_attr = leaf.shape_attr().clone();
            let ShapeObject::Rectangle(rectangle) = &mut leaf else { panic!("rectangle"); };
            let [paragraph] = rectangle.drawing.text_box.as_mut().unwrap().paragraphs.as_mut_slice()
                else { panic!("one text paragraph"); };
            paragraph.insert_text_at(2, "🙂");
            assert_eq!(paragraph.text, TEXT);
            leaf.shape_attr_mut().group_level = 2;
            let mut inner = GroupShape { shape_attr: nested_attr, ..GroupShape::default() };
            inner.shape_attr.group_level = 1;
            inner.children = if overlap { vec![leaf.clone(), leaf] } else { vec![leaf] };
            outer.children[0] = ShapeObject::Group(inner);
            outer.children.swap(0, outer_index);
            section.raw_stream = None;

            let bytes = seed.encode(format).unwrap();
            let document = open_document(&bytes).unwrap();
            let before = document.encode(format).unwrap();
            let group = document.body_objects(anchor).unwrap().into_iter()
                .find(|object| object.kind == BodyObjectKind::Group).unwrap().address;
            let host = body_paragraph(&document.inner.core, anchor).unwrap();
            let Control::Shape(shape) = &host.controls[group.control] else { panic!("reopened group control"); };
            let ShapeObject::Group(outer) = shape.as_ref() else { panic!("reopened group"); };
            let nested_text = |index: usize| {
                let ShapeObject::Group(inner) = outer.children.get(index)? else { return None; };
                let ShapeObject::Rectangle(leaf) = inner.children.first()? else { return None; };
                Some(leaf.drawing.text_box.as_ref()?.paragraphs.first()?.text.as_str())
            };
            assert_eq!(nested_text(outer_index), Some(TEXT));
            assert_eq!(nested_text(1 - outer_index), None, "other child or stale saved index");
            assert_eq!(document.body_text_box_text(group, 0), Err(EditDocumentError::UnsupportedContent));

            let tree = document.inner.core.build_page_render_tree(0).unwrap();
            let root = &tree.root;
            let page_clip = page_rect(root.bbox);
            let rendered_outer = root.children.iter().find(|node| matches!(&node.node_type,
                RenderNodeType::Group(owner) if (owner.section_index, owner.para_index, owner.control_index)
                    == (Some(0), Some(0), Some(group.control)))).expect("page-direct root group");
            let rendered_inner = rendered_outer.children.iter().find(|node|
                matches!(&node.node_type, RenderNodeType::Group(_))).expect("rendered nested group");
            assert_eq!(rendered_inner.children.len(), if overlap { 2 } else { 1 });
            let mut node = &rendered_inner.children[0];
            assert!(matches!(&node.node_type, RenderNodeType::Rectangle(_)));
            assert!(node.direct_group_rectangle_source().is_none());
            let leaf_clip = intersect_rects(page_clip, page_rect(node.bbox)).expect("visible rectangle");
            while !matches!(&node.node_type, RenderNodeType::TextRun(_)) {
                node = node.children.first().expect("nested run chain");
            }
            let ink = page_rect(node.bbox);
            let visible = intersect_rects(leaf_clip, ink).expect("visible nested ink");
            let (x, y) = (visible.x + visible.width / 2.0, visible.y + visible.height / 2.0);
            let mut hits = Vec::new();
            collect_group_hit_runs(root, page_clip, x, y, &mut Vec::new(), &mut hits);
            assert_eq!(hits.len(), if overlap { 2 } else { 1 });
            for (_, inherited_clip, path) in &hits {
                assert!(path.iter().any(|ancestor| std::ptr::eq(*ancestor, rendered_outer)));
                assert!(path.iter().any(|ancestor| std::ptr::eq(*ancestor, rendered_inner)));
                assert_eq!(*inherited_clip, page_clip);
                assert!(direct_group_hit_ancestors(path).is_none(), "nested ancestry is outside the direct API");
            }
            assert!(document.direct_group_text_hit(0, x, y).is_none());
            let selected = document.nested_group_text_hit(0, x, y);
            let view = document.nested_group_text_view(0, x, y);
            assert_eq!(view, selected.clone().map(|hit| (hit, TEXT.to_owned())));
            assert!(document.direct_group_text_view(0, x, y).is_none());
            assert!(document.nested_group_text_view(u32::MAX, x, y).is_none());
            let render_count = GROUP_SCREEN_RENDER_COUNT.get();
            assert_eq!(document.group_text_hit(0, x, y), selected.clone().map(crate::GroupTextHit::Nested));
            assert_eq!(GROUP_SCREEN_RENDER_COUNT.get(), render_count + 1, "nested or overlapping hit");
            let render_count = GROUP_SCREEN_RENDER_COUNT.get();
            assert!(document.group_text_hit(0, -1.0, y).is_none());
            assert_eq!(GROUP_SCREEN_RENDER_COUNT.get(), render_count + 1, "no hit");
            if overlap {
                assert!(selected.is_none(), "overlapping hits are ambiguous");
            } else {
                let selected = selected.expect("verified nested text run");
                assert_eq!(selected.group, group);
                assert_eq!(selected.children, [outer_index, 0]);
                assert_ne!(selected.children, [1 - outer_index, 0]);
                let RenderNodeType::TextRun(run) = &node.node_type else { unreachable!(); };
                let start = run.char_start.unwrap();
                let end = start + run.text.chars().count();
                let source: Vec<char> = TEXT.chars().collect();
                assert!(source[start..end].iter().copied().eq(run.text.chars()));
                let start16: usize = source[..start].iter().map(|scalar| scalar.len_utf16()).sum();
                assert_eq!(selected.utf16, start16..start16 + run.text.encode_utf16().count());
                assert_eq!(selected.bounds, ink);
            }
            assert!(document.nested_group_text_hit(u32::MAX, x, y).is_none());
            assert!(document.nested_group_text_hit(0, -1.0, y).is_none());
            assert!(document.direct_group_text_hit(0, -1.0, y).is_none());
            let other = rendered_outer.children.iter().find(|node| !std::ptr::eq(*node, rendered_inner))
                .expect("rendered non-text sibling");
            let b = page_rect(other.bbox);
            assert!(document.direct_group_text_hit(0, b.x + b.width / 2.0, b.y + b.height / 2.0).is_none());
            assert!(document.nested_group_text_hit(0, b.x + b.width / 2.0, b.y + b.height / 2.0).is_none());
            assert_eq!(document.encode(format).unwrap(), before);
            if let Some(directory) = std::env::var_os("JUEONY_N014_NESTED_FIXTURE_DIR") {
                use std::io::Write;
                let extension = match format { DocumentFormat::Hwp => "hwp", DocumentFormat::Hwpx => "hwpx" };
                let write = |name: String, data: &[u8]| {
                    let path = std::path::Path::new(&directory).join(name);
                    std::fs::OpenOptions::new().write(true).create_new(true).open(path)
                        .unwrap().write_all(data).unwrap();
                };
                let name = if overlap { "nested-overlap".to_owned() } else { format!("nested-{outer_index}") };
                write(format!("{name}.{extension}"), &bytes);
                if !overlap && outer_index == 0 {
                    let mut deeper = open_document(&bytes).unwrap();
                    let section = &mut deeper.inner.core.document_mut().sections[0];
                    let Control::Shape(root) = &mut section.paragraphs[0].controls[group.control]
                        else { panic!("root shape"); };
                    let ShapeObject::Group(root) = root.as_mut() else { panic!("root group"); };
                    let ShapeObject::Group(inner) = &mut root.children[outer_index]
                        else { panic!("inner group"); };
                    let mut leaf = inner.children[0].clone();
                    let mut shape_attr = leaf.shape_attr().clone();
                    shape_attr.group_level = 2;
                    leaf.shape_attr_mut().group_level = 3;
                    inner.children[0] = ShapeObject::Group(GroupShape {
                        shape_attr, children: vec![leaf], ..GroupShape::default()
                    });
                    section.raw_stream = None;
                    write(format!("nested-deeper.{extension}"), &deeper.encode(format).unwrap());
                }
            }
        }
    }

    fn check_n014_group_run_ranges(format: DocumentFormat) {
        const ORIGINAL: &str = "그룹 표시";
        const TEXT: &str = "그룹🙂 표시";
        assert_eq!(verified_group_run_range(TEXT, 2, "🙂"), Some(2..4));
        assert_eq!(verified_group_run_range(TEXT, 3, " 표시"), Some(4..7));
        assert!(verified_group_run_range(TEXT, 2, "🙃").is_none());
        assert!(verified_group_run_range(TEXT, 3, " 표식").is_none());
        assert!(verified_group_run_range(TEXT, 6, "표").is_none());
        let fixture = include_bytes!("../../../../apps/editor-native/tests/fixtures/grouped-textbox.hwpx");
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        for child_index in [0, 1] {
            let mut seed = open_document(fixture).unwrap();
            let group = seed.body_objects(anchor).unwrap().into_iter()
                .find(|item| item.kind == BodyObjectKind::Group).unwrap().address;
            let section = &mut seed.inner.core.document_mut().sections[0];
            let Control::Shape(shape) = &mut section.paragraphs[0].controls[group.control] else { panic!("Group control") };
            let ShapeObject::Group(group_model) = shape.as_mut() else { panic!("Group shape") };
            assert_eq!(group_model.children.len(), 2);
            let ShapeObject::Rectangle(leaf) = &mut group_model.children[0] else { panic!("Rectangle child") };
            let [paragraph] = leaf.drawing.text_box.as_mut().unwrap().paragraphs.as_mut_slice()
                else { panic!("one text paragraph") };
            assert_eq!(paragraph.text, ORIGINAL);
            paragraph.insert_text_at(2, "🙂");
            assert_eq!(paragraph.text, TEXT);
            group_model.children.swap(0, child_index);
            section.raw_stream = None;
            seed.inner.core.create_shape_control_native(
                0, 0, 0, 18_000, 3_000, 9_000, 33_000, false, "InFrontOfText", "textbox", false, false, &[],
            ).unwrap();
            let direct = seed.body_objects(anchor).unwrap().into_iter()
                .find(|item| item.kind == BodyObjectKind::TextBox).unwrap().address;
            seed.inner.core.insert_text_in_cell_native(0, 0, direct.control, 0, 0, 0, TEXT).unwrap();
            let bytes = seed.encode(format).unwrap();

            let document = open_document(&bytes).unwrap();
            let before = document.encode(format).unwrap();
            let objects = document.body_objects(anchor).unwrap();
            let group = objects.iter().find(|item| item.kind == BodyObjectKind::Group).unwrap().address;
            let direct = objects.iter().find(|item| item.kind == BodyObjectKind::TextBox).unwrap().address;
            let host = body_paragraph(&document.inner.core, anchor).unwrap();
            let Control::Shape(shape) = &host.controls[group.control] else { panic!("reopened Group control") };
            let ShapeObject::Group(model) = shape.as_ref() else { panic!("reopened Group shape") };
            let ShapeObject::Rectangle(leaf) = &model.children[child_index] else { panic!("reopened Rectangle child") };
            assert_eq!(leaf.drawing.text_box.as_ref().unwrap().paragraphs[0].text, TEXT);
            assert_eq!(document.body_text_box_text(group, 0), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(document.body_text_box_text(direct, 0), Ok(TEXT));

            let tree = document.inner.core.build_page_render_tree(0).unwrap();
            let leaf = n014_group_rectangle_node(&tree.root, group, child_index).expect("saved child owner marker");
            assert!(n014_group_rectangle_node(&tree.root, group, 1 - child_index).is_none());
            assert!(n014_group_rectangle_node(&tree.root, direct, child_index).is_none());
            let layout = document.inner.layout(crate::PageRange(0..1)).unwrap();
            let [page] = layout.pages.as_slice() else { panic!("one projected page") };
            let [direct_box] = page.text_boxes.as_slice() else { panic!("only the independent Rectangle is selectable") };
            assert_eq!(direct_box.owner, direct);
            assert!(direct_box.restorable_selection);
            let proof = direct_box.story_runs.unwrap();
            assert_eq!(proof.utf16_len as usize, TEXT.encode_utf16().count());

            fn clip_for(root: &RenderNode, leaf: &RenderNode, mut clip: Rect) -> Option<Rect> {
                if !root.visible || root.editor_only { return None; }
                if let RenderNodeType::Body { clip_rect: Some(body) } = &root.node_type {
                    clip = intersect_rects(clip, page_rect(*body))?;
                }
                if std::ptr::eq(root, leaf) { return intersect_rects(clip, page_rect(root.bbox)); }
                root.children.iter().find_map(|node| clip_for(node, leaf, clip))
            }

            fn verify_runs(
                node: &RenderNode, source: &[char], clip: Rect, direct: Rect,
                scalars: &mut usize, utf16: &mut usize, bounds: &mut Vec<Rect>,
            ) {
                if !node.visible || node.editor_only { return; }
                if let RenderNodeType::TextRun(run) = &node.node_type {
                    let text = run.display_or_text();
                    if !text.is_empty() {
                        assert!(!run.is_vertical && run.rotation == 0.0);
                        assert_eq!(run.char_start, Some(*scalars));
                        let end = *scalars + text.chars().count();
                        assert!(source[*scalars..end].iter().copied().eq(text.chars()));
                        let start16 = source[..*scalars].iter().map(|ch| ch.len_utf16()).sum::<usize>();
                        let end16 = source[..end].iter().map(|ch| ch.len_utf16()).sum::<usize>();
                        assert_eq!(start16..end16, *utf16..*utf16 + text.encode_utf16().count());
                        let ink = page_rect(node.bbox);
                        assert!(intersect_rects(ink, clip).is_some());
                        assert!(clip.x <= ink.x && clip.y <= ink.y
                            && ink.x + ink.width <= clip.x + clip.width
                            && ink.y + ink.height <= clip.y + clip.height);
                        assert!(intersect_rects(ink, direct).is_none());
                        assert!(bounds.iter().all(|previous| intersect_rects(*previous, ink).is_none()));
                        bounds.push(ink);
                        *scalars = end;
                        *utf16 = end16;
                    }
                }
                for child in &node.children {
                    verify_runs(child, source, clip, direct, scalars, utf16, bounds);
                }
            }

            let clip = clip_for(&tree.root, leaf, page.size).expect("visible page/body/Rectangle clip");
            let source: Vec<_> = TEXT.chars().collect();
            let (mut scalars, mut utf16, mut bounds) = (0, 0, Vec::new());
            verify_runs(leaf, &source, clip, direct_box.bounds, &mut scalars, &mut utf16, &mut bounds);
            assert_eq!(scalars, source.len());
            assert_eq!(utf16, TEXT.encode_utf16().count());
            assert!(!bounds.is_empty());
            let mut start16 = 0;
            for ink in bounds {
                let (x, y) = (ink.x + ink.width / 2.0, ink.y + ink.height / 2.0);
                let mut hits = Vec::new();
                let page_clip = page_rect(tree.root.bbox);
                collect_group_hit_runs(&tree.root, page_clip, x, y, &mut Vec::new(), &mut hits);
                let [(node, inherited_clip, path)] = hits.as_slice()
                    else { panic!("{format:?} child {child_index}: unique run required"); };
                let (rendered_group, rectangle, root_float) = direct_group_hit_ancestors(path)
                    .expect("supported group ancestry");
                assert!(root_float, "{format:?} child {child_index}: page-direct float");
                assert!(std::ptr::eq(path[0], &tree.root));
                assert!(std::ptr::eq(path[1], rendered_group));
                assert!(std::ptr::eq(path[2], rectangle));
                assert!(std::ptr::eq(rectangle, leaf));
                assert_eq!(*inherited_clip, page_clip);
                assert_eq!(intersect_rects(*inherited_clip, page_rect(rectangle.bbox)), Some(clip));
                assert_eq!(page_rect(node.bbox), ink);
                let hit = document.direct_group_text_hit(0, x, y).expect("public read-only group hit");
                assert!(document.nested_group_text_hit(0, x, y).is_none());
                assert!(document.nested_group_text_view(0, x, y).is_none());
                let render_count = GROUP_SCREEN_RENDER_COUNT.get();
                assert_eq!(document.group_text_hit(0, x, y), Some(crate::GroupTextHit::Direct(hit.clone())));
                assert_eq!(GROUP_SCREEN_RENDER_COUNT.get(), render_count + 1, "direct hit");
                assert_eq!((hit.group, hit.child, hit.bounds), (group, child_index, ink));
                assert_eq!(hit.utf16.start, start16);
                start16 = hit.utf16.end;
            }
            assert_eq!(start16, TEXT.encode_utf16().count());
            assert!(document.direct_group_text_hit(0, -1.0, -1.0).is_none());
            assert!(document.direct_group_text_hit(u32::MAX, 0.0, 0.0).is_none());
            let direct = direct_box.bounds;
            assert!(document.direct_group_text_hit(0, direct.x + direct.width / 2.0,
                direct.y + direct.height / 2.0).is_none());
            assert_eq!(document.encode(format).unwrap(), before);
        }
    }

    #[test]
    fn edits_only_the_addressed_text_box_in_both_formats() {
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let mut seed = new_document(NewDocument::default()).unwrap();
        let core = &mut seed.inner.core;
        core.insert_text_native(0, 0, 0, "본문🙂").unwrap();
        core.create_shape_control_native(
            0, 0, 1, 9_000, 2_500, 0, 0, true, "Square", "textbox", false, false, &[],
        ).unwrap();
        for x in [1000, 3000, 5000] {
            core.create_shape_control_native(
                0, 0, 2, 1_000, 1_000, x, 1_000, false, "InFrontOfText", "rectangle", false, false, &[],
            ).unwrap();
        }
        let objects = seed.body_objects(anchor).unwrap();
        let shapes: Vec<_> = objects.iter().filter(|item| item.kind == BodyObjectKind::Shape)
            .map(|item| (0, item.address.control)).collect();
        seed.inner.core.group_shapes_native(0, &shapes[..2]).unwrap();
        let owner = seed.body_objects(anchor).unwrap().into_iter()
            .find(|item| item.kind == BodyObjectKind::TextBox).unwrap().address;
        seed.inner.core.insert_text_in_cell_native(0, 0, owner.control, 0, 0, 0, "앞🙂뒤").unwrap();

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let objects = document.body_objects(anchor).unwrap();
            assert!(objects.iter().any(|item| item.kind == BodyObjectKind::Group));
            assert!(objects.iter().any(|item| item.kind == BodyObjectKind::Shape));
            let owner = objects.iter().find(|item| item.kind == BodyObjectKind::TextBox).unwrap().address;
            let before = document.encode(format).unwrap();
            assert_eq!(document.replace_body_text_box_text(owner, 0, 1..2, "x"), Err(EditDocumentError::InvalidRange));
            for kind in [BodyObjectKind::Group, BodyObjectKind::Shape] {
                let wrong = objects.iter().find(|item| item.kind == kind).unwrap().address;
                assert_eq!(document.body_text_box_text(wrong, 0), Err(EditDocumentError::UnsupportedContent));
                assert_eq!(document.replace_body_text_box_text(wrong, 0, 0..0, "x"), Err(EditDocumentError::UnsupportedContent));
            }
            assert_eq!(document.encode(format).unwrap(), before);
            assert_eq!(document.body_text_box_text(owner, 0), Ok("앞🙂뒤"));
            FAIL_AFTER_TEXT_CHANGE.with(|failure| failure.set(Some("앞한글𐐷뒤".into())));
            assert_eq!(
                document.replace_body_text_box_text(owner, 0, "앞".len().."앞🙂".len(), "한글𐐷"),
                Err(EditDocumentError::EditFailed)
            );
            assert!(FAIL_AFTER_TEXT_CHANGE.with(|failure| failure.take()).is_none());
            assert_eq!(document.encode(format).unwrap(), before);
            assert_eq!(document.body_text_box_text(owner, 0), Ok("앞🙂뒤"));
            assert_eq!(document.replace_body_text_box_text(owner, 0, "앞".len().."앞🙂".len(), "한글𐐷"), Ok(true));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_text_box_text(owner, 0), Ok("앞한글𐐷뒤"));
            assert_eq!(reopened.paragraph_text(anchor).unwrap(), "본문🙂");
            assert_eq!(reopened.body_objects(anchor).unwrap(), objects);
        }
    }

    #[test]
    fn textbox_and_equation_are_reported_after_same_format_reopen() {
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let mut document = new_document(NewDocument::default()).unwrap();
        assert_eq!(document.body_objects(anchor), Some(Vec::new()));
        assert_eq!(document.body_objects(BodyParagraph { paragraph: 99, ..anchor }), None);

        let core = &mut document.inner.core;
        core.create_shape_control_native(
            0, 0, 0, 2_250, 1_500, 0, 0, true, "Square", "textbox", false, false, &[],
        ).unwrap();
        core.insert_equation_native(0, 0, 0, "1 over 2", 1_000, 0).unwrap();

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let objects = reopened.body_objects(anchor).unwrap();
            assert_eq!(objects.len(), 2);
            let textbox = objects.iter().find(|object| object.kind == BodyObjectKind::TextBox).unwrap();
            assert_eq!((textbox.width, textbox.height), (PageLength(2_250), PageLength(1_500)));
            assert!(textbox.inline);
            assert_eq!(textbox.text_box_paragraphs, Some(1));
            let equation = objects.iter().find(|object| object.kind == BodyObjectKind::Equation).unwrap();
            assert_eq!(equation.text_box_paragraphs, None);
        }
    }
}
