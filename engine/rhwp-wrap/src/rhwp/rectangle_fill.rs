//! [NR-23 N038] The plain solid fill of one direct body rectangle.
//!
//! The engine's general shape property write normalizes a rectangle's vertices to its box,
//! so this path uses the dedicated engine port that changes only the fill type and brush.
//! The wrapper predicts the whole section model before the edit, then compares the live
//! model and a same-format reopen against that prediction and restores on any difference.

use ::rhwp::model::{
    control::Control,
    document::{Document as EngineModel, Section},
    paragraph::Paragraph,
    raw_provenance::section_model_digest,
    shape::ShapeObject,
    style::{Fill, FillType, SolidFill},
};

use super::preservation::{
    copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild, Digest, ResourceState,
};
use super::EngineDocument;
use crate::{BodyObjectAddress, DocumentFormat, EditDocumentError};

fn engine_color([r, g, b]: [u8; 3]) -> u32 {
    u32::from_le_bytes([r, g, b, 0])
}

fn rgb(color: u32) -> [u8; 3] {
    let [r, g, b, _] = color.to_le_bytes();
    [r, g, b]
}

/// The same fill write as the engine port, applied to a copied model.
fn write_plain_fill(fill: &mut Fill, color: Option<u32>) {
    match color {
        Some(value) => {
            let pattern_color = fill.solid.as_ref().map_or(0, |solid| solid.pattern_color);
            fill.fill_type = FillType::Solid;
            fill.solid = Some(SolidFill { background_color: value, pattern_color, pattern_type: -1 });
        }
        None => {
            fill.fill_type = FillType::None;
            fill.solid = None;
        }
    }
}

fn rectangle_fill_mut(section: &mut Section, owner: BodyObjectAddress) -> Option<&mut Fill> {
    let paragraph = section.paragraphs.get_mut(owner.anchor.paragraph)?;
    let Some(Control::Shape(shape)) = paragraph.controls.get_mut(owner.control) else { return None; };
    let ShapeObject::Rectangle(rectangle) = shape.as_mut() else { return None; };
    Some(&mut rectangle.drawing.fill)
}

fn rectangle_story(section: &Section, owner: BodyObjectAddress) -> Option<&[Paragraph]> {
    let paragraph = section.paragraphs.get(owner.anchor.paragraph)?;
    let Some(Control::Shape(shape)) = paragraph.controls.get(owner.control) else { return None; };
    let ShapeObject::Rectangle(rectangle) = shape.as_ref() else { return None; };
    rectangle.drawing.text_box.as_ref().map(|story| story.paragraphs.as_slice())
}

fn rectangle_story_mut(section: &mut Section, owner: BodyObjectAddress) -> Option<&mut [Paragraph]> {
    let paragraph = section.paragraphs.get_mut(owner.anchor.paragraph)?;
    let Some(Control::Shape(shape)) = paragraph.controls.get_mut(owner.control) else { return None; };
    let ShapeObject::Rectangle(rectangle) = shape.as_mut() else { return None; };
    rectangle.drawing.text_box.as_mut().map(|story| story.paragraphs.as_mut_slice())
}

/// Recomposition may store new line layout; a fill change must leave every other field.
fn copy_line_layout(predicted: &mut [Paragraph], actual: &[Paragraph]) {
    for (before, after) in predicted.iter_mut().zip(actual) {
        before.line_segs.clone_from(&after.line_segs);
        before.layout_only_fill_lines = after.layout_only_fill_lines;
        before.hwpx_axis_shift = after.hwpx_axis_shift;
    }
}

/// Everything outside the edited section that the fill edit must leave as it was.
#[derive(PartialEq)]
struct FillEditState {
    resources: ResourceState,
    others: Vec<(Digest, Option<Digest>, Option<::rhwp::model::raw_provenance::SectionSeal>)>,
    pages: u32,
}

/// The section model the fill edit must produce, and the state around it.
struct FillPrediction {
    section: Section,
    state: FillEditState,
}

impl EngineDocument {
    pub(crate) fn body_rectangle_fill(&self, owner: BodyObjectAddress) -> Result<Option<[u8; 3]>, EditDocumentError> {
        let BodyObjectAddress { anchor, control } = owner;
        self.core.direct_rectangle_solid_fill_native(anchor.section, anchor.paragraph, control)
            .map(|fill| fill.map(rgb))
            .map_err(|_| EditDocumentError::UnsupportedContent)
    }

    fn fill_edit_state(&self, section: usize) -> FillEditState {
        let document: &EngineModel = self.core.document();
        FillEditState {
            resources: document_resource_state(document),
            others: other_section_state(document, section),
            pages: self.core.page_count(),
        }
    }

    fn predict_rectangle_fill(
        &self, owner: BodyObjectAddress, color: Option<u32>,
    ) -> Result<FillPrediction, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let document: &EngineModel = self.core.document();
        if document.header.encrypted || document.header.distribution || document.provenance.hwp3_lineage {
            return Err(unsupported);
        }
        let section = document.sections.get(owner.anchor.section).ok_or(unsupported)?;
        let mut predicted = copy_section_model(section);
        if !raw_section_can_rebuild(section, &predicted) {
            return Err(unsupported);
        }
        write_plain_fill(rectangle_fill_mut(&mut predicted, owner).ok_or(unsupported)?, color);
        Ok(FillPrediction { section: predicted, state: self.fill_edit_state(owner.anchor.section) })
    }

    /// Whether the current model is the predicted one, apart from recomposed line layout.
    fn matches_fill_prediction(
        &self, owner: BodyObjectAddress, prediction: &FillPrediction,
    ) -> Result<bool, EditDocumentError> {
        let section = self.core.document().sections.get(owner.anchor.section).ok_or(EditDocumentError::EditFailed)?;
        let actual = copy_section_model(section);
        let mut predicted = copy_section_model(&prediction.section);
        copy_line_layout(&mut predicted.paragraphs, &actual.paragraphs);
        if let (Some(story), Some(edited)) = (rectangle_story(&actual, owner), rectangle_story_mut(&mut predicted, owner)) {
            copy_line_layout(edited, story);
        }
        Ok(section_model_digest(&predicted) == section_model_digest(&actual)
            && self.fill_edit_state(owner.anchor.section) == prediction.state)
    }

    /// Set or clear the plain solid fill of one direct body rectangle.
    /// `expected` is the fill the caller inspected and must still be current.
    /// Returns false without editing when the fill is already `fill`.
    pub(crate) fn set_body_rectangle_fill(
        &mut self, format: DocumentFormat, owner: BodyObjectAddress,
        expected: Option<[u8; 3]>, fill: Option<[u8; 3]>,
    ) -> Result<bool, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        if self.body_rectangle_fill(owner)? != expected {
            return Err(unsupported);
        }
        if expected == fill {
            return Ok(false);
        }
        let (old, new) = (expected.map(engine_color), fill.map(engine_color));
        let live_expected = self.predict_rectangle_fill(owner, new)?;

        let reopen = |document: &Self| {
            let bytes = document.encode(format).map_err(|_| failed)?;
            crate::open_document(&bytes).map_err(|_| failed)
        };
        let saved_before = reopen(self)?;
        if saved_before.inner.body_rectangle_fill(owner)? != expected {
            return Err(unsupported);
        }
        let saved_expected = saved_before.inner.predict_rectangle_fill(owner, new)?;

        let checkpoint = self.checkpoint().map_err(|_| failed)?;
        let result = (|| {
            let BodyObjectAddress { anchor, control } = owner;
            let changed = self.core
                .set_direct_rectangle_solid_fill_native(anchor.section, anchor.paragraph, control, old, new)
                .map_err(|_| failed)?;
            if !changed || !self.matches_fill_prediction(owner, &live_expected)?
                || self.body_rectangle_fill(owner) != Ok(fill)
            {
                return Err(failed);
            }
            let saved = reopen(self)?;
            if !saved.inner.matches_fill_prediction(owner, &saved_expected)?
                || saved.inner.body_rectangle_fill(owner) != Ok(fill)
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

impl crate::Document {
    /// The plain fill of one direct body rectangle: `None` is no fill, `Some(rgb)` an opaque
    /// solid color without a pattern. Gradients, images, patterns and translucent fills fail.
    pub fn body_rectangle_fill(&self, owner: BodyObjectAddress) -> Result<Option<[u8; 3]>, EditDocumentError> {
        self.inner.body_rectangle_fill(owner)
    }

    /// Set or clear the plain fill of one direct body rectangle without rewriting its
    /// vertices, size or transform. `expected` must be the current fill.
    pub fn set_body_rectangle_fill(
        &mut self, format: DocumentFormat, owner: BodyObjectAddress,
        expected: Option<[u8; 3]>, fill: Option<[u8; 3]>,
    ) -> Result<bool, EditDocumentError> {
        self.inner.set_body_rectangle_fill(format, owner, expected, fill)
    }
}

#[cfg(test)]
mod tests {
    use crate::{open_document, BodyObjectAddress, DocumentFormat, EditDocumentError, PageRange};

    #[test]
    fn direct_rectangle_fill_changes_only_the_fill_in_both_formats() {
        let seed = open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/basic-rectangle.hwpx"))
            .unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let shape = document.layout(PageRange(0..1)).unwrap().pages[0].basic_rectangle.expect("rectangle");
            let initial = document.body_rectangle_fill(shape.owner).unwrap();
            assert_eq!(initial, shape.fill);
            let target = if initial == Some([0xFF, 0xF2, 0xCC]) { [0xF7, 0xEB, 0xDD] } else { [0xFF, 0xF2, 0xCC] };

            let stale = Some(initial.map_or([1, 2, 3], |[r, g, b]| [r ^ 1, g, b]));
            assert_eq!(document.set_body_rectangle_fill(format, shape.owner, stale, Some(target)),
                Err(EditDocumentError::UnsupportedContent));
            let missing = BodyObjectAddress { control: shape.owner.control + 64, ..shape.owner };
            assert_eq!(document.body_rectangle_fill(missing), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(document.set_body_rectangle_fill(format, shape.owner, initial, initial), Ok(false));
            assert_eq!(document.encode(format).unwrap(), before);

            assert_eq!(document.set_body_rectangle_fill(format, shape.owner, initial, Some(target)), Ok(true));
            let after = document.layout(PageRange(0..1)).unwrap().pages[0].basic_rectangle.expect("rectangle");
            assert_eq!((after.owner, after.bounds, after.stroke, after.fill),
                (shape.owner, shape.bounds, shape.stroke, Some(target)));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_rectangle_fill(shape.owner), Ok(Some(target)));
            let saved = reopened.layout(PageRange(0..1)).unwrap().pages[0].basic_rectangle.expect("rectangle");
            assert_eq!((saved.bounds, saved.stroke, saved.fill), (shape.bounds, shape.stroke, Some(target)));

            assert_eq!(document.set_body_rectangle_fill(format, shape.owner, Some(target), initial), Ok(true));
            assert_eq!(document.body_rectangle_fill(shape.owner), Ok(initial));
        }
    }
}
