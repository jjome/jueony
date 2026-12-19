//! 수식 anywhere text goes: the body, a table cell (a merged one and the cells of a table inside a
//! cell too), a text box, a 머리말/꼬리말 and a 각주/미주. Hangul's 수식 편집기 puts an equation at
//! the caret as one character of the line and opens any chosen one, whatever made it.
use ::rhwp::model::control::Control;
use ::rhwp::DocumentCore;

use super::page_objects::path_control;
use super::story_hidden_comment::{keep_records, locate, Located};
use super::modify_data::stored_before;
use super::{control_codes, EngineDocument};
use crate::{BodyParagraph, CommentParagraph, EditDocumentError, ObjectPath, ObjectStep};

/// 글자 크기 of a new equation, 10 pt.
const FONT_SIZE: u32 = 1_000;

fn valid_script(script: &str) -> bool {
    !script.trim().is_empty() && script.len() <= 16_384 && !script.chars().any(|ch| ch.is_control() && ch != '\n' && ch != '\t')
}

fn object_path(located: &Located, control: usize) -> ObjectPath {
    ObjectPath {
        section: located.section, paragraph: located.parent,
        steps: located.steps.iter().map(|&(control, cell, paragraph)| ObjectStep { control, cell, paragraph }).collect(),
        control,
    }
}

/// The document's encryption and distribution keep it from being edited.
fn editable(core: &DocumentCore) -> Result<(), EditDocumentError> {
    let header = &core.document().header;
    if header.encrypted || header.distribution { Err(EditDocumentError::UnsupportedContent) } else { Ok(()) }
}

impl EngineDocument {
    pub(crate) fn insert_equation_in(&mut self, place: &CommentParagraph, byte: usize, script: &str) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        editable(&self.core)?;
        if !valid_script(script) {
            return Err(UnsupportedContent);
        }
        let (located, paragraph) = locate(&self.core, place)?;
        let offset = paragraph.text.get(..byte).ok_or(InvalidRange)?.chars().count();
        let (text, count) = (paragraph.text.clone(), paragraph.controls.len());
        let body = BodyParagraph { section: located.section, paragraph: located.parent };
        let links = control_codes::field_ids(&self.core, body);
        let kept = stored_before(&self.core, located.section)?;
        self.atomic_edit(|core| {
            let control = core.insert_equation_by_path_native(located.section, located.parent, &located.steps, offset, script, FONT_SIZE, 0)
                .map_err(|_| EditFailed)?;
            if located.steps.is_empty() {
                control_codes::repoint_field_ranges(core, body, &links)?;
            }
            keep_records(core, located.section, kept.as_ref());
            let (_, paragraph) = locate(core, place).map_err(|_| EditFailed)?;
            let placed = paragraph.text == text && paragraph.controls.len() == count + 1
                && matches!(paragraph.controls.get(control), Some(Control::Equation(equation)) if equation.script == script);
            placed.then_some(control).ok_or(EditFailed)
        })
    }

    pub(crate) fn equation_script(&self, path: &ObjectPath) -> Option<&str> {
        match path_control(&self.core, path)? {
            Control::Equation(equation) => Some(&equation.script),
            _ => None,
        }
    }

    pub(crate) fn set_equation_script(&mut self, path: &ObjectPath, script: Option<&str>) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, ParagraphNotFound, UnsupportedContent};
        editable(&self.core)?;
        let Some(Control::Equation(equation)) = path_control(&self.core, path) else { return Err(ParagraphNotFound) };
        if equation.common.locked || script.is_some_and(|script| !valid_script(script)) {
            return Err(UnsupportedContent);
        }
        if script == Some(equation.script.as_str()) {
            return Ok(false);
        }
        let steps: Vec<(usize, usize, usize)> = path.steps.iter().map(|step| (step.control, step.cell, step.paragraph)).collect();
        let body = BodyParagraph { section: path.section, paragraph: path.paragraph };
        let links = control_codes::field_ids(&self.core, body);
        let kept = stored_before(&self.core, path.section)?;
        self.atomic_edit(|core| {
            match script {
                Some(script) => core.set_equation_by_path_native(
                    path.section, path.paragraph, &steps, path.control, &serde_json::json!({ "script": script }).to_string(),
                ),
                None => core.delete_equation_by_path_native(path.section, path.paragraph, &steps, path.control),
            }.map_err(|_| EditFailed)?;
            if steps.is_empty() {
                control_codes::repoint_field_ranges(core, body, &links)?;
            }
            // The stored records of the rest of the section stay as Hangul wrote them.
            match (&kept, script) {
                (Some(before), None) => {
                    let at = steps.is_empty().then_some((path.paragraph, path.control));
                    super::modify_data::keep_stored(core, path.section, before, at);
                }
                (kept, _) => keep_records(core, path.section, kept.as_ref()),
            }
            match (path_control(core, path), script) {
                (Some(Control::Equation(equation)), Some(script)) if equation.script == script => Ok(true),
                (_, None) => Ok(true),
                _ => Err(EditFailed),
            }
        })
    }

    pub(crate) fn equations_at(&self, place: &CommentParagraph, byte: usize) -> Vec<ObjectPath> {
        let Ok((located, paragraph)) = locate(&self.core, place) else { return Vec::new() };
        let Some(before) = paragraph.text.get(..byte) else { return Vec::new() };
        let scalar = before.chars().count();
        paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate()
            .filter(|(_, (control, position))| matches!(control, Control::Equation(_)) && *position == scalar)
            .map(|(control, _)| object_path(&located, control)).collect()
    }
}
