//! The 캡션 of an object edited on a screen of its own, as the text of a 글상자 is
//! (`text_box_screen`): the caption's paragraphs are the body of a document whose paper holds them
//! where they stand beside the object. A [`TextBoxPlace`] made by [`TextBoxPlace::caption`] names
//! it; the search opens it at what it found there.

use ::rhwp::model::control::Control;
use ::rhwp::model::document::Document as Model;
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::{CaptionDirection, CaptionVertAlign};

use super::inner_address::relayout_inner;
use super::object_caption::held_control;
use super::page_objects::{held_paragraphs, listed, path_control};
use super::table_caption_create::{caption_slot, caption_slot_mut};
use super::text_box_screen::{units, BoxArea};
use super::{DocumentCore, EngineDocument};
use crate::{EditDocumentError, ObjectPath, Rect, TextBoxPlace};

fn control_in<'a>(model: &'a Model, path: &ObjectPath) -> Option<&'a Control> {
    let mut host = model.sections.get(path.section)?.paragraphs.get(path.paragraph)?;
    for step in &path.steps {
        host = held_paragraphs(host.controls.get(step.control)?, step.cell)?.get(step.paragraph)?;
    }
    host.controls.get(path.control)
}

pub(super) fn paragraphs<'a>(model: &'a Model, place: &TextBoxPlace) -> Option<&'a Vec<Paragraph>> {
    let (_, caption) = caption_slot(control_in(model, &place.path())?)?;
    caption.map(|caption| &caption.paragraphs)
}

pub(super) fn paragraphs_mut<'a>(model: &'a mut Model, place: &TextBoxPlace) -> Option<&'a mut Vec<Paragraph>> {
    let path = place.path();
    let host = model.sections.get_mut(path.section)?.paragraphs.get_mut(path.paragraph)?;
    let (_, caption) = caption_slot_mut(held_control(host, &path)?)?;
    caption.as_mut().map(|caption| &mut caption.paragraphs)
}

/// After the caption took its paragraphs: their lines at the caption's width, and the text around
/// the object that grew or shrank with it.
pub(super) fn lay_out(core: &mut DocumentCore, place: &TextBoxPlace) -> Result<(), EditDocumentError> {
    let object = place.path().address();
    if object.is_inner() {
        return relayout_inner(core, object, true);
    }
    core.reflow_object_host_native(object.anchor.section, object.anchor.paragraph, object.control).map_err(|_| EditDocumentError::EditFailed)
}

/// The corner of a caption `width` × `height` beside its object, in HWP units.
fn corner(object: [i32; 4], direction: CaptionDirection, align: CaptionVertAlign, gap: i32, (width, height): (i32, i32)) -> (i32, i32) {
    let [left, top, right, bottom] = object;
    let beside = match align {
        CaptionVertAlign::Top => top,
        CaptionVertAlign::Center => top + (bottom - top - height) / 2,
        CaptionVertAlign::Bottom => bottom - height,
    };
    match direction {
        CaptionDirection::Top => (left, top - gap - height),
        CaptionDirection::Bottom => (left, bottom + gap),
        CaptionDirection::Left => (left - gap - width, beside),
        CaptionDirection::Right => (right + gap, beside),
    }
}

impl EngineDocument {
    /// The box of the object whose caption `place` names on page `page`.
    pub(super) fn captioned_object(&self, place: &TextBoxPlace, page: u32) -> Option<Rect> {
        if page >= self.core.page_count() {
            return None;
        }
        let tree = self.core.build_page_render_tree(page).ok()?;
        let path = place.path();
        listed(&self.core, &tree.root).into_iter().find(|object| object.path == path).map(|object| object.bounds)
    }

    /// Where the lines of the caption at `place` run on page `page`.
    pub(super) fn caption_area(&self, place: &TextBoxPlace, page: u32, (paper_width, paper_height): (u32, u32)) -> Option<BoxArea> {
        let bounds = self.captioned_object(place, page)?;
        let (common, caption) = caption_slot(path_control(&self.core, &place.path())?)?;
        let caption = caption?;
        let width = match caption.direction {
            CaptionDirection::Top | CaptionDirection::Bottom => common.width.max(1440),
            CaptionDirection::Left | CaptionDirection::Right => caption.width,
        };
        let height = caption.paragraphs.iter().flat_map(|paragraph| &paragraph.line_segs)
            .map(|line| line.vertical_pos.saturating_add(line.line_height.max(line.text_height))).max().unwrap_or(0).max(1000);
        let object = [units(bounds.x), units(bounds.y), units(bounds.x + bounds.width), units(bounds.y + bounds.height)];
        let (paper_width, paper_height) = (paper_width as i32, paper_height as i32);
        let width = i32::try_from(width).ok()?.clamp(1, paper_width);
        let height = height.clamp(1, paper_height);
        let (left, top) = corner(object, caption.direction, caption.vert_align, i32::from(caption.spacing), (width, height));
        let (left, top) = (left.clamp(0, paper_width - width), top.clamp(0, paper_height - height));
        let frame = [left, top, left + width, top + height];
        Some(BoxArea { area: frame.map(|value| value as u32), frame, turn: 0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_caption_stands_on_its_side_of_the_object() {
        let object = [1000, 2000, 5000, 4000];
        let at = |direction, align| corner(object, direction, align, 100, (800, 500));
        assert_eq!(at(CaptionDirection::Top, CaptionVertAlign::Top), (1000, 1400));
        assert_eq!(at(CaptionDirection::Bottom, CaptionVertAlign::Top), (1000, 4100));
        assert_eq!(at(CaptionDirection::Left, CaptionVertAlign::Center), (100, 2750));
        assert_eq!(at(CaptionDirection::Right, CaptionVertAlign::Bottom), (5100, 3500));
    }
}
