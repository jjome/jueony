//! N014: replace the single line of a text box two group levels below a root body group.
//! It follows the direct group edit: equal UTF-16 length, the same rendered page apart from
//! the edited run, and a same-format readback that preserves every other model record.
use ::rhwp::model::{
    control::Control, document::Section, paragraph::Paragraph, raw_provenance::section_model_digest, shape::ShapeObject,
};

use super::preservation::{character_shapes, copy_section_model, document_resource_state, raw_section_can_rebuild};
use super::{has_unmapped_annotations, EngineDocument};
use crate::{EditDocumentError, NestedGroupTextHit};

fn nested_line<'a>(section: &'a mut Section, hit: &NestedGroupTextHit) -> Option<&'a mut Paragraph> {
    let host = section.paragraphs.get_mut(hit.group.anchor.paragraph)?;
    let Control::Shape(shape) = host.controls.get_mut(hit.group.control)? else { return None };
    let ShapeObject::Group(outer) = shape.as_mut() else { return None };
    let ShapeObject::Group(inner) = outer.children.get_mut(hit.children[0])? else { return None };
    let ShapeObject::Rectangle(leaf) = inner.children.get_mut(hit.children[1])? else { return None };
    let [line] = leaf.drawing.text_box.as_mut()?.paragraphs.as_mut_slice() else { return None };
    Some(line)
}

fn plain_line(paragraph: &Paragraph) -> bool {
    paragraph.controls.is_empty() && !has_unmapped_annotations(paragraph)
        && !paragraph.text.chars().any(char::is_control)
        && character_shapes(paragraph).is_some_and(|styles| styles.windows(2).all(|pair| pair[0] == pair[1]))
}

/// Everything in `after` equals `before` except the nested line, which holds `replacement`
/// with the same paragraph, style and character shapes.
fn nested_line_edit_preserves_model(
    before: &Section, after: &Section, hit: &NestedGroupTextHit, replacement: &str,
) -> bool {
    let mut baseline = copy_section_model(before);
    let mut actual = copy_section_model(after);
    let (Some(original), Some(edited)) = (nested_line(&mut baseline, hit), nested_line(&mut actual, hit)) else {
        return false;
    };
    if edited.text != replacement || !plain_line(edited) || original.para_shape_id != edited.para_shape_id
        || original.style_id != edited.style_id || character_shapes(original) != character_shapes(edited)
    {
        return false;
    }
    *edited = original.clone();
    section_model_digest(&baseline) == section_model_digest(&actual)
}

impl EngineDocument {
    pub(crate) fn replace_nested_group_text_line(
        &mut self, format: crate::DocumentFormat, point: (f64, f64), hit: &NestedGroupTextHit,
        original: &str, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        use ::rhwp::document_core::{FillTemplateRequest, ParagraphBlockPathStep as Step, TemplateBinding, TemplateFillTarget, TemplateScope};
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        if self.core.page_count() != 1 || self.core.document().sections.len() != 1
            || hit.group.anchor.section != 0
            || replacement.is_empty() || replacement.len() > 256
            || replacement.chars().any(char::is_control)
            || !original.chars().map(char::len_utf16).eq(replacement.chars().map(char::len_utf16))
            || self.nested_group_text_view(0, point.0, point.1).as_ref()
                .is_none_or(|(current, text)| current != hit || text != original)
        {
            return Err(unsupported);
        }
        if original == replacement {
            return Ok(false);
        }
        let host = hit.group.anchor.paragraph;
        let [outer, child] = hit.children;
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
        let request = FillTemplateRequest {
            scope: TemplateScope {
                section_index: 0, start: host, end: host.checked_add(1).ok_or(unsupported)?, limits: Default::default(),
            },
            bindings: vec![TemplateBinding {
                key: "text".into(),
                target: TemplateFillTarget::TextRange {
                    path: vec![Step::Paragraph(0), Step::Control(hit.group.control), Step::Shape,
                        Step::GroupChild(outer), Step::GroupChild(child), Step::TextBox, Step::Paragraph(0)],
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
            if !raw_section_can_rebuild(&baseline.sections[0], &expected) {
                return Err(unsupported);
            }
            let resources = document_resource_state(baseline);
            let result = self.core.fill_template_native(&request).map_err(|_| failed)?;
            if result.section_index != 0 || result.paragraphs.as_slice() != [host] || result.target_count != 1
                || self.core.document().sections.len() != 1
                || !nested_line_edit_preserves_model(&expected, &self.core.document().sections[0], hit, replacement)
                || document_resource_state(self.core.document()) != resources
                || self.layout(crate::PageRange(0..1)).map_err(|_| failed)? != live_layout
                || self.nested_group_text_view(0, point.0, point.1).as_ref()
                    .is_none_or(|(current, text)| current != hit || text != replacement)
            {
                return Err(failed);
            }
            let reopened = crate::open_document(&self.encode(format).map_err(|_| failed)?).map_err(|_| failed)?;
            if reopened.inner.core.document().sections.len() != 1 || !nested_line_edit_preserves_model(
                &before.inner.core.document().sections[0], &reopened.inner.core.document().sections[0], hit, replacement,
            ) || document_resource_state(before.inner.core.document()) != document_resource_state(reopened.inner.core.document())
                || reopened.inner.layout(crate::PageRange(0..1)).map_err(|_| failed)? != saved_layout
                || reopened.nested_group_text_view(0, point.0, point.1).as_ref()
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
}

#[cfg(test)]
mod tests {
    use ::rhwp::model::{control::Control, shape::{GroupShape, ShapeObject}};

    use crate::{open_document, BodyObjectKind, BodyParagraph, DocumentFormat, EditDocumentError, PageRange};

    const FIXTURE: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/grouped-textbox.hwpx");
    const TEXT: &str = "그룹🙂 표시";

    /// The grouped fixture with its first text child moved one group level down, saved in `format`.
    /// The fixture with its first paragraph split right before the group, so the group starts a
    /// plain second paragraph. Template fills refuse the first paragraph, which carries the
    /// section and column definitions.
    fn group_in_second_paragraph() -> crate::Document {
        (1..=8).find_map(|offset| {
            let mut seed = open_document(FIXTURE).unwrap();
            seed.inner.core.split_paragraph_native(0, 0, offset, None).ok()?;
            let paragraphs = &seed.inner.core.document().sections[0].paragraphs;
            let is_definition = |control: &Control| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_));
            let is_group = |control: &Control| matches!(control, Control::Shape(shape) if matches!(shape.as_ref(), ShapeObject::Group(_)));
            let first = &paragraphs.first()?.controls;
            let second = &paragraphs.get(1)?.controls;
            (!first.iter().any(is_group) && second.iter().any(is_group) && !second.iter().any(is_definition))
                .then_some(seed)
        }).expect("a split that moves only the group into the second paragraph")
    }

    fn nested_fixture(format: DocumentFormat) -> Vec<u8> {
        let anchor = BodyParagraph { section: 0, paragraph: 1 };
        let mut seed = group_in_second_paragraph();
        let group = seed.body_objects(anchor).unwrap().into_iter()
            .find(|object| object.kind == BodyObjectKind::Group).unwrap().address;
        let section = &mut seed.inner.core.document_mut().sections[0];
        let Control::Shape(shape) = &mut section.paragraphs[anchor.paragraph].controls[group.control] else { panic!("group control"); };
        let ShapeObject::Group(outer) = shape.as_mut() else { panic!("root group"); };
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
        inner.children = vec![leaf];
        outer.children[0] = ShapeObject::Group(inner);
        section.raw_stream = None;
        seed.encode(format).unwrap()
    }

    /// The first stage of [`super::EngineDocument::replace_nested_group_text_line`] that refuses
    /// the edit, so a failing run names it.
    fn refusal(
        document: &crate::Document, format: DocumentFormat, point: (f64, f64), hit: &crate::NestedGroupTextHit,
        original: &str, replacement: &str,
    ) -> String {
        use ::rhwp::document_core::{
            FillTemplateRequest, ParagraphBlockPathStep as Step, TemplateBinding, TemplateFillTarget, TemplateScope,
        };
        let engine = &document.inner;
        if engine.core.page_count() != 1 || engine.core.document().sections.len() != 1 {
            return format!("guard: {} pages, {} sections", engine.core.page_count(), engine.core.document().sections.len());
        }
        match engine.nested_group_text_view(0, point.0, point.1) {
            Some((current, text)) if &current == hit && text == original => {}
            other => return format!("guard: view {other:?}"),
        }
        let before = open_document(&engine.encode(format).unwrap()).unwrap();
        let live = engine.layout(PageRange(0..1)).ok();
        let saved = before.inner.layout(PageRange(0..1)).ok();
        if live != saved {
            let runs = |layout: &Option<crate::PageLayout>| layout.as_ref()
                .map(|layout| layout.pages.iter().map(|page| page.text.len()).collect::<Vec<_>>());
            return format!("layout: live and saved copies differ (text runs {:?} vs {:?})", runs(&live), runs(&saved));
        }
        let host = hit.group.anchor.paragraph;
        let [outer, child] = hit.children;
        let request = FillTemplateRequest {
            scope: TemplateScope { section_index: 0, start: host, end: host + 1, limits: Default::default() },
            bindings: vec![TemplateBinding {
                key: "text".into(),
                target: TemplateFillTarget::TextRange {
                    path: vec![Step::Paragraph(0), Step::Control(hit.group.control), Step::Shape,
                        Step::GroupChild(outer), Step::GroupChild(child), Step::TextBox, Step::Paragraph(0)],
                    start: 0, end: original.chars().count(),
                },
            }],
            record: [("text".into(), replacement.to_owned())].into(),
        };
        if let Err(error) = engine.core.preview_fill_template_native(&request) {
            return format!("preview fill: {error:?}");
        }
        let baseline = engine.core.document();
        let expected = super::super::preservation::copy_section_model(&baseline.sections[0]);
        if !super::super::preservation::raw_section_can_rebuild(&baseline.sections[0], &expected) {
            return "raw section cannot be rebuilt".to_owned();
        }
        "no refusal before the fill; the fill or its readback failed".to_owned()
    }

    fn check_nested_line_edit(format: DocumentFormat) {
        const EDITED: &str = "그룹🙂 변경";
        let mut document = open_document(&nested_fixture(format)).unwrap();
        let layout = document.layout(PageRange(0..1)).unwrap();
        let ink = layout.pages[0].text.iter().find(|run| run.text.contains(TEXT)).expect("visible nested run").bounds;
        let point = (ink.x + ink.width / 2.0, ink.y + ink.height / 2.0);
        let (hit, text) = document.nested_group_text_view(0, point.0, point.1).expect("verified nested line");
        assert_eq!((hit.children, text.as_str()), ([0, 0], TEXT), "{format:?}");
        let before = document.encode(format).unwrap();

        // Other lengths, controls, a stale line and a stale child path are refused before any change.
        for refused in ["", "그룹 변경", "그룹🙂 변경됨", "그룹🙂\n변경"] {
            assert_eq!(document.replace_nested_group_text_line(format, point, &hit, TEXT, refused),
                Err(EditDocumentError::UnsupportedContent), "{format:?} {refused:?}");
        }
        assert_eq!(document.replace_nested_group_text_line(format, point, &hit, EDITED, TEXT),
            Err(EditDocumentError::UnsupportedContent), "{format:?}: stale line");
        let mut moved = hit.clone();
        moved.children = [1, 0];
        assert_eq!(document.replace_nested_group_text_line(format, point, &moved, TEXT, EDITED),
            Err(EditDocumentError::UnsupportedContent), "{format:?}: stale path");
        assert_eq!(document.replace_nested_group_text_line(format, point, &hit, TEXT, TEXT), Ok(false), "{format:?}");
        assert_eq!(document.encode(format).unwrap(), before, "{format:?}: refusals leave the document");

        let stage = refusal(&document, format, point, &hit, TEXT, EDITED);
        assert_eq!(document.replace_nested_group_text_line(format, point, &hit, TEXT, EDITED), Ok(true),
            "{format:?}: {stage}");
        assert_eq!(document.nested_group_text_view(0, point.0, point.1), Some((hit.clone(), EDITED.to_owned())));
        assert!(document.direct_group_text_view(0, point.0, point.1).is_none(), "{format:?}");
        let saved = document.encode(format).unwrap();
        assert_ne!(saved, before, "{format:?}");
        let reopened = open_document(&saved).unwrap();
        assert_eq!(reopened.nested_group_text_view(0, point.0, point.1), Some((hit, EDITED.to_owned())), "{format:?}");
        assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages[0].text.iter()
            .filter(|run| run.text.contains(EDITED)).count(), 1, "{format:?}");
    }

    #[test]
    fn n014_nested_group_line_edit_keeps_the_path_and_reads_back_hwp() {
        check_nested_line_edit(DocumentFormat::Hwp);
    }

    #[test]
    fn n014_nested_group_line_edit_keeps_the_path_and_reads_back_hwpx() {
        check_nested_line_edit(DocumentFormat::Hwpx);
    }
}
