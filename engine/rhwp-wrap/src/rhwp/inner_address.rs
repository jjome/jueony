//! One address for an object wherever it is. [`BodyObjectAddress`] is small and copied
//! everywhere the object commands go; for an object in a table cell, a text box, a 머리말/꼬리말 or
//! a 각주/미주 its `anchor` is the body paragraph the way in starts at and its `control` stands for
//! the rest of the way, kept once for the whole program. The number means the same way in every
//! document and is never stored.
use std::sync::Mutex;

use ::rhwp::model::control::Control;
use ::rhwp::DocumentCore;

use super::page_objects::path_control;
use crate::{BodyObjectAddress, BodyParagraph, EditDocumentError, ObjectPath, ObjectStep};

/// Controls from here on stand for a way in; no paragraph holds so many.
const INNER: usize = 1 << 40;

static WAYS: Mutex<Vec<(Vec<ObjectStep>, usize)>> = Mutex::new(Vec::new());

impl BodyObjectAddress {
    /// Whether the object is inside a cell, a text box or a story rather than in the body itself.
    pub fn is_inner(self) -> bool {
        self.control >= INNER
    }

    /// The whole way to the object.
    pub fn path(self) -> ObjectPath {
        let BodyParagraph { section, paragraph } = self.anchor;
        let way = self.control.checked_sub(INNER)
            .and_then(|index| WAYS.lock().ok().and_then(|ways| ways.get(index).cloned()));
        let (steps, control) = way.unwrap_or((Vec::new(), self.control));
        ObjectPath { section, paragraph, steps, control }
    }
}

impl ObjectPath {
    pub fn address(&self) -> BodyObjectAddress {
        let anchor = BodyParagraph { section: self.section, paragraph: self.paragraph };
        if self.steps.is_empty() {
            return BodyObjectAddress { anchor, control: self.control };
        }
        // A poisoned list still holds whole entries: they are only ever added.
        let mut ways = WAYS.lock().unwrap_or_else(|broken| broken.into_inner());
        let known = ways.iter().position(|(steps, control)| *control == self.control && *steps == self.steps);
        let index = known.unwrap_or_else(|| {
            ways.push((self.steps.clone(), self.control));
            ways.len() - 1
        });
        BodyObjectAddress { anchor, control: INNER + index }
    }
}

/// The way in as the engine names it.
pub(super) fn steps_of(path: &ObjectPath) -> Vec<(usize, usize, usize)> {
    path.steps.iter().map(|step| (step.control, step.cell, step.paragraph)).collect()
}

/// The control `object` names, in the body or inside it.
pub(super) fn object_control(core: &DocumentCore, object: BodyObjectAddress) -> Option<&Control> {
    if object.is_inner() {
        return path_control(core, &object.path());
    }
    core.document().sections.get(object.anchor.section)?.paragraphs.get(object.anchor.paragraph)?.controls.get(object.control)
}

/// The control to change; its section is then written from the model rather than its stored bytes.
pub(super) fn object_control_mut(core: &mut DocumentCore, object: BodyObjectAddress) -> Option<&mut Control> {
    let path = object.path();
    core.inner_paragraph_mut_native(path.section, path.paragraph, &steps_of(&path))?.controls.get_mut(path.control)
}

/// Lays an inner object out again after its model changed.
pub(super) fn relayout_inner(core: &mut DocumentCore, object: BodyObjectAddress, resized: bool) -> Result<(), EditDocumentError> {
    let path = object.path();
    core.relayout_inner_object_native(path.section, path.paragraph, &steps_of(&path), path.control, resized)
        .map_err(|_| EditDocumentError::EditFailed)
}

impl super::EngineDocument {
    /// Where the caret before `byte` of a paragraph anywhere is drawn.
    pub(crate) fn place_caret_rect(&self, place: &crate::CommentParagraph, byte: usize) -> Option<crate::CaretRect> {
        if let crate::CommentParagraph::Body(paragraph) = place {
            return self.caret_rect(crate::TextPosition { paragraph: *paragraph, byte }).ok();
        }
        let (located, paragraph) = super::story_hidden_comment::locate(&self.core, place).ok()?;
        let scalar = paragraph.text.get(..byte)?.chars().count();
        let reply = self.core.inner_cursor_rect_native(located.section, located.parent, &located.steps, scalar).ok()?;
        caret_of(&reply)
    }
}

/// The caret an engine reply names.
pub(super) fn caret_of(reply: &str) -> Option<crate::CaretRect> {
    let reply: serde_json::Value = serde_json::from_str(reply).ok()?;
    Some(crate::CaretRect {
        page_index: u32::try_from(reply["pageIndex"].as_u64()?).ok()?, x: reply["x"].as_f64()?, y: reply["y"].as_f64()?,
        height: reply["height"].as_f64().filter(|height| *height > 0.0)?, turned: reply["turned"].as_bool().unwrap_or(false),
    })
}

/// Takes the objects out wherever they are, the later ones of a paragraph first, and lays their
/// paragraphs out again. An object inside another chosen one goes with it.
pub(super) fn remove_inner(core: &mut DocumentCore, objects: &[BodyObjectAddress]) -> Result<(), EditDocumentError> {
    use EditDocumentError::{EditFailed, InvalidRange};
    let mut paths: Vec<ObjectPath> = objects.iter().map(|object| object.path()).collect();
    let within = |inner: &ObjectPath, outer: &ObjectPath| {
        (inner.section, inner.paragraph) == (outer.section, outer.paragraph) && inner.steps.len() > outer.steps.len()
            && inner.steps[..outer.steps.len()] == outer.steps[..] && inner.steps[outer.steps.len()].control == outer.control
    };
    let all = paths.clone();
    paths.retain(|path| !all.iter().any(|outer| within(path, outer)));
    let key = |path: &ObjectPath| (path.section, path.paragraph, steps_of(path), path.control);
    paths.sort_by_key(key);
    paths.dedup();
    for path in paths.iter().rev() {
        if !matches!(path_control(core, path), Some(Control::Table(_) | Control::Picture(_) | Control::Shape(_) | Control::Equation(_))) {
            return Err(InvalidRange);
        }
        core.take_object_native(path.section, path.paragraph, &steps_of(path), path.control).map_err(|_| EditFailed)?;
        core.relayout_inner_paragraph_native(path.section, path.paragraph, &steps_of(path)).map_err(|_| EditFailed)?;
    }
    Ok(())
}

/// The address of each picture that stands by itself inside `host`'s controls, cells and boxes at
/// any depth; `path` is the way to `host` and is left as it was.
pub(super) fn inner_pictures<'a>(
    host: &'a ::rhwp::model::paragraph::Paragraph, path: &mut ObjectPath, found: &mut Vec<(&'a ::rhwp::model::image::Picture, BodyObjectAddress)>,
) {
    for (control, item) in host.controls.iter().enumerate() {
        let held: Vec<&[::rhwp::model::paragraph::Paragraph]> = match item {
            Control::Picture(picture) => {
                if !path.steps.is_empty() {
                    let at = ObjectPath { control, ..path.clone() };
                    found.push((picture, at.address()));
                }
                continue;
            }
            Control::Table(table) => table.cells.iter().map(|cell| cell.paragraphs.as_slice()).collect(),
            Control::Shape(shape) => match shape.drawing().and_then(|drawing| drawing.text_box.as_ref()) {
                Some(text_box) => vec![text_box.paragraphs.as_slice()],
                None => continue,
            },
            Control::Header(story) => vec![story.paragraphs.as_slice()],
            Control::Footer(story) => vec![story.paragraphs.as_slice()],
            Control::Footnote(note) => vec![note.paragraphs.as_slice()],
            Control::Endnote(note) => vec![note.paragraphs.as_slice()],
            _ => continue,
        };
        for (cell, paragraphs) in held.into_iter().enumerate() {
            for (paragraph, inner) in paragraphs.iter().enumerate() {
                path.steps.push(ObjectStep { control, cell, paragraph });
                inner_pictures(inner, path, found);
                path.steps.pop();
            }
        }
    }
}
