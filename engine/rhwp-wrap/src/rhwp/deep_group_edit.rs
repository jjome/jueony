//! N014: replace the single line of a text box three or more group levels below a root body
//! group. It follows the direct and two-level group edits: equal UTF-16 length, the same
//! rendered page apart from the edited run, a template path with one `GroupChild` step per
//! level, and a same-format readback that preserves every other model record.
use ::rhwp::model::{
    control::Control, document::Section, paragraph::Paragraph, raw_provenance::section_model_digest, shape::ShapeObject,
};

use super::objects::plain_text_box_paragraph;
use super::preservation::{character_shapes, copy_section_model, document_resource_state, raw_section_can_rebuild};
use super::EngineDocument;
use crate::{DeepGroupTextHit, EditDocumentError};

fn deep_line<'a>(section: &'a mut Section, hit: &DeepGroupTextHit) -> Option<&'a mut Paragraph> {
    let host = section.paragraphs.get_mut(hit.group.anchor.paragraph)?;
    let Control::Shape(shape) = host.controls.get_mut(hit.group.control)? else { return None };
    let mut current: &mut ShapeObject = shape.as_mut();
    for &index in &hit.path {
        let ShapeObject::Group(group) = current else { return None };
        current = group.children.get_mut(index)?;
    }
    let ShapeObject::Rectangle(leaf) = current else { return None };
    let [line] = leaf.drawing.text_box.as_mut()?.paragraphs.as_mut_slice() else { return None };
    Some(line)
}

/// Everything in `after` equals `before` except the deep line, which holds `replacement`
/// with the same paragraph, style and character shapes.
fn deep_line_edit_preserves_model(before: &Section, after: &Section, hit: &DeepGroupTextHit, replacement: &str) -> bool {
    let mut baseline = copy_section_model(before);
    let mut actual = copy_section_model(after);
    let (Some(original), Some(edited)) = (deep_line(&mut baseline, hit), deep_line(&mut actual, hit)) else {
        return false;
    };
    if edited.text != replacement || !plain_text_box_paragraph(edited) || original.para_shape_id != edited.para_shape_id
        || original.style_id != edited.style_id || character_shapes(original) != character_shapes(edited)
    {
        return false;
    }
    *edited = original.clone();
    section_model_digest(&baseline) == section_model_digest(&actual)
}

impl EngineDocument {
    pub(crate) fn replace_deep_group_text_line(
        &mut self, format: crate::DocumentFormat, point: (f64, f64), hit: &DeepGroupTextHit,
        original: &str, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        use ::rhwp::document_core::{FillTemplateRequest, ParagraphBlockPathStep as Step, TemplateBinding, TemplateFillTarget, TemplateScope};
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let shows = |view: Option<(DeepGroupTextHit, String)>, text: &str| {
            view.as_ref().is_some_and(|(current, line)| current == hit && line == text)
        };
        if self.core.page_count() != 1 || self.core.document().sections.len() != 1
            || hit.group.anchor.section != 0 || hit.path.len() < 3
            || replacement.is_empty() || replacement.len() > 256
            || replacement.chars().any(char::is_control)
            || !original.chars().map(char::len_utf16).eq(replacement.chars().map(char::len_utf16))
            || !shows(self.deep_group_text_view(0, point.0, point.1), original)
        {
            return Err(unsupported);
        }
        if original == replacement {
            return Ok(false);
        }
        let host = hit.group.anchor.paragraph;
        let expected_layout = |document: &Self| {
            let mut layout = document.layout(crate::PageRange(0..1)).map_err(|_| failed)?;
            let [page] = layout.pages.as_mut_slice() else { return Err(failed) };
            let mut runs = page.text.iter_mut().filter(|run| run.bounds == hit.bounds && run.text == original);
            let run = runs.next().ok_or(failed)?;
            if runs.next().is_some() {
                return Err(failed);
            }
            run.text = replacement.to_owned();
            Ok(layout)
        };
        let before = crate::open_document(&self.encode(format).map_err(|_| failed)?).map_err(|_| failed)?;
        let live_layout = expected_layout(self)?;
        let saved_layout = expected_layout(&before.inner)?;
        if live_layout != saved_layout || before.inner.core.document().sections.len() != 1 {
            return Err(unsupported);
        }
        // The two-level edit's steps, with one `GroupChild` step for every level of the path.
        let mut path = vec![Step::Paragraph(0), Step::Control(hit.group.control), Step::Shape];
        path.extend(hit.path.iter().map(|&index| Step::GroupChild(index)));
        path.extend([Step::TextBox, Step::Paragraph(0)]);
        let request = FillTemplateRequest {
            scope: TemplateScope {
                section_index: 0, start: host, end: host.checked_add(1).ok_or(unsupported)?, limits: Default::default(),
            },
            bindings: vec![TemplateBinding {
                key: "text".into(),
                target: TemplateFillTarget::TextRange { path, start: 0, end: original.chars().count() },
            }],
            record: [("text".into(), replacement.to_owned())].into(),
        };
        self.core.preview_fill_template_native(&request).map_err(|_| unsupported)?;
        let checkpoint = self.checkpoint().map_err(|_| failed)?;
        let result = (|| {
            let baseline = self.core.document();
            let expected = copy_section_model(&baseline.sections[0]);
            if !raw_section_can_rebuild(&baseline.sections[0], &expected) {
                return Err(unsupported);
            }
            let resources = document_resource_state(baseline);
            let result = self.core.fill_template_native(&request).map_err(|_| failed)?;
            if result.section_index != 0 || result.paragraphs.as_slice() != [host] || result.target_count != 1
                || self.core.document().sections.len() != 1
                || !deep_line_edit_preserves_model(&expected, &self.core.document().sections[0], hit, replacement)
                || document_resource_state(self.core.document()) != resources
                || self.layout(crate::PageRange(0..1)).map_err(|_| failed)? != live_layout
                || !shows(self.deep_group_text_view(0, point.0, point.1), replacement)
            {
                return Err(failed);
            }
            let reopened = crate::open_document(&self.encode(format).map_err(|_| failed)?).map_err(|_| failed)?;
            if reopened.inner.core.document().sections.len() != 1 || !deep_line_edit_preserves_model(
                &before.inner.core.document().sections[0], &reopened.inner.core.document().sections[0], hit, replacement,
            ) || document_resource_state(before.inner.core.document()) != document_resource_state(reopened.inner.core.document())
                || reopened.inner.layout(crate::PageRange(0..1)).map_err(|_| failed)? != saved_layout
                || !shows(reopened.inner.deep_group_text_view(0, point.0, point.1), replacement)
            {
                return Err(failed);
            }
            Ok(true)
        })();
        let restored = result.is_ok() || self.restore_checkpoint(&checkpoint).is_ok();
        let _ = self.discard_checkpoint(&checkpoint);
        if restored { result } else { Err(EditDocumentError::RecoveryFailed) }
    }
}
