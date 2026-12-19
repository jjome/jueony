//! 개체 묶기·풀기 for objects in a table cell, a text box or a note. The engine groups the objects
//! of body paragraphs, so the chosen ones stand for a moment in the body paragraph their way in
//! starts at; it gets its own lines back before anything is laid out.
use ::rhwp::model::control::Control;
use ::rhwp::DocumentCore;

use super::inner_address::steps_of;
use super::page_objects::{listed, path_paragraph};
use crate::{BodyObjectAddress, EditDocumentError, ObjectPath};

/// Whether the objects are all in the same cell, box or note.
pub(super) fn together(objects: &[BodyObjectAddress]) -> bool {
    let holder = |object: &BodyObjectAddress| {
        let mut path = object.path();
        if let Some(last) = path.steps.last_mut() {
            last.paragraph = 0;
        }
        (path.section, path.paragraph, path.steps)
    };
    objects.windows(2).all(|pair| holder(&pair[0]) == holder(&pair[1]))
}

/// Where the objects stand on the one page that shows them all, with that page's size.
pub(super) fn places(core: &DocumentCore, objects: &[BodyObjectAddress]) -> Option<(Vec<(f64, f64)>, (f64, f64))> {
    (0..core.page_count()).find_map(|page| {
        let tree = core.build_page_render_tree(page).ok()?;
        let shown = listed(core, &tree.root);
        let found: Option<Vec<(f64, f64)>> = objects.iter()
            .map(|object| shown.iter().find(|known| known.owner == *object).map(|known| (known.bounds.x, known.bounds.y))).collect();
        Some((found?, (tree.root.bbox.width, tree.root.bbox.height)))
    })
}

/// Lifts `objects` to the end of their body paragraph, runs `change` on their places there, and
/// puts what it leaves at the places it names back where the first object was. Returns the new
/// addresses.
pub(super) fn lifted(
    core: &mut DocumentCore, objects: &[BodyObjectAddress],
    change: impl FnOnce(&mut DocumentCore, &[(usize, usize)]) -> Result<Vec<usize>, EditDocumentError>,
) -> Result<Vec<BodyObjectAddress>, EditDocumentError> {
    use EditDocumentError::{EditFailed, InvalidRange};
    let paths: Vec<ObjectPath> = objects.iter().map(|object| object.path()).collect();
    let first = paths.first().ok_or(InvalidRange)?.clone();
    let (section, paragraph) = (first.section, first.paragraph);
    let offset = path_paragraph(core, &first).ok_or(InvalidRange)?.control_text_positions().get(first.control).copied().unwrap_or(0);
    let body = core.document().sections.get(section).and_then(|body| body.paragraphs.get(paragraph)).ok_or(InvalidRange)?;
    let (lines, end) = (body.line_segs.clone(), body.text.chars().count());
    let mut taken: Vec<(Control, Option<Vec<u8>>)> = Vec::with_capacity(paths.len());
    let mut hosts: Vec<Vec<(usize, usize, usize)>> = Vec::new();
    for path in paths.iter().rev() {
        let steps = steps_of(path);
        taken.push(core.take_object_native(section, paragraph, &steps, path.control).map_err(|_| EditFailed)?);
        if !hosts.contains(&steps) {
            hosts.push(steps);
        }
    }
    let mut lifted = Vec::with_capacity(taken.len());
    for (control, record) in taken.into_iter().rev() {
        lifted.push((paragraph, core.put_object_native(section, paragraph, &[], end, control, record).map_err(|_| EditFailed)?));
    }
    let left = change(core, &lifted)?;
    let mut back = Vec::with_capacity(left.len());
    for index in left.iter().rev() {
        back.push(core.take_object_native(section, paragraph, &[], *index).map_err(|_| EditFailed)?);
    }
    if let Some(body) = core.document_mut().sections.get_mut(section).and_then(|body| body.paragraphs.get_mut(paragraph)) {
        body.line_segs = lines;
    }
    let home = steps_of(&first);
    let mut made = Vec::with_capacity(back.len());
    for (control, record) in back.into_iter().rev() {
        let control = core.put_object_native(section, paragraph, &home, offset, control, record).map_err(|_| EditFailed)?;
        made.push(ObjectPath { control, ..first.clone() }.address());
    }
    for steps in &hosts {
        core.relayout_inner_paragraph_native(section, paragraph, steps).map_err(|_| EditFailed)?;
    }
    Ok(made)
}
