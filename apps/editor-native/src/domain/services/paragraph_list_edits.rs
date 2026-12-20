//! 문단 번호, 글머리표 and 개요 over a block, made as one edit: Hangul undoes a list command on
//! many paragraphs in one step.

use super::{Editing, EngineDocument};
use crate::contracts::{DocumentEngine, DocumentError};
use crate::model::{
    BulletChoice, DocumentVersion, NumberingChoice, Paragraph, ParagraphListChange, ParagraphListEdit, ParagraphNumbering,
};

impl<E: DocumentEngine> Editing<E> {
    /// Applies `edit` as one undoable edit. Nothing changes when any paragraph refuses it; an edit
    /// that changes nothing keeps the revision.
    pub(crate) fn apply_paragraph_lists(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, edit: &ParagraphListEdit,
    ) -> Result<DocumentVersion, DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        if edit.paragraphs.is_empty() {
            return Ok(version);
        }
        let next = version.next().ok_or(DocumentError::RevisionExhausted)?;
        #[cfg(windows)]
        let _policy = document.hold_edit_policy()?;
        let previous = self.engine.checkpoint(&mut document.document)?;
        match apply(&self.engine, &mut document.document, edit) {
            Ok(true) => {
                self.engine.record_tracked_edit(&mut document.document, &previous)?;
                document.history.record_edit(previous);
                document.version = next;
                Ok(next)
            }
            Ok(false) => Ok(version),
            Err(error) => {
                self.engine.restore(&mut document.document, &previous)?;
                Err(error)
            }
        }
    }
}

/// Removes from `paragraph` each list kind asked for that it has.
fn remove<E: DocumentEngine>(
    engine: &E, document: &mut E::Document, paragraph: Paragraph, numbering: bool, bullet: bool, outline: bool,
) -> Result<bool, DocumentError> {
    let mut changed = false;
    if numbering && engine.paragraph_numbering(document, paragraph).ok().flatten().is_some() {
        changed |= engine.set_paragraph_numbering(document, paragraph, None)?;
    }
    if bullet && engine.paragraph_bullet(document, paragraph).ok().flatten().is_some() {
        changed |= engine.set_paragraph_bullet(document, paragraph, None)?;
    }
    if outline && engine.paragraph_outline(document, paragraph).is_ok_and(|outline| outline.level.is_some()) {
        changed |= engine.set_paragraph_outline(document, paragraph, None)?;
    }
    Ok(changed)
}

fn apply<E: DocumentEngine>(engine: &E, document: &mut E::Document, edit: &ParagraphListEdit) -> Result<bool, DocumentError> {
    let mut changed = false;
    // Each paragraph first loses the lists the new one replaces, then takes the style.
    let (numbering, bullet, outline) = match edit.list {
        ParagraphListChange::Remove { numbering, bullet, outline } => (numbering, bullet, outline),
        ParagraphListChange::Numbering(_) => (true, true, true),
        ParagraphListChange::Bullet(_) => (true, false, true),
        ParagraphListChange::Outline(_) => (true, true, false),
    };
    for &paragraph in &edit.paragraphs {
        changed |= remove(engine, document, paragraph, numbering, bullet, outline)?;
        if let Some(style) = edit.style.filter(|&style| engine.paragraph_style(document, paragraph).ok() != Some(style)) {
            changed |= engine.set_paragraph_style(document, paragraph, style)?;
        }
    }
    let first = edit.paragraphs[0];
    match edit.list {
        ParagraphListChange::Remove { .. } => {}
        ParagraphListChange::Numbering(choice) => {
            let numbering = match choice {
                NumberingChoice::Existing(numbering) => numbering,
                NumberingChoice::New { level } => {
                    changed = true;
                    ParagraphNumbering { definition_id: engine.create_default_numbering(document, first, level)?, level }
                }
                NumberingChoice::Restart { source, level } => {
                    changed = true;
                    ParagraphNumbering { definition_id: engine.restart_numbering(document, first, source, level)?, level }
                }
            };
            for &paragraph in &edit.paragraphs {
                if engine.paragraph_numbering(document, paragraph).ok().flatten() != Some(numbering) {
                    changed |= engine.set_paragraph_numbering(document, paragraph, Some(numbering))?;
                }
            }
        }
        ParagraphListChange::Bullet(choice) => {
            let id = match choice {
                BulletChoice::Existing(id) => id,
                BulletChoice::New(mark) => {
                    changed = true;
                    engine.create_basic_bullet(document, first, mark)?
                }
            };
            for &paragraph in &edit.paragraphs {
                if engine.paragraph_bullet(document, paragraph).ok().flatten() != Some(id) {
                    changed |= engine.set_paragraph_bullet(document, paragraph, Some(id))?;
                }
            }
        }
        ParagraphListChange::Outline(level) => {
            for &paragraph in &edit.paragraphs {
                changed |= engine.set_paragraph_outline(document, paragraph, Some(level))?;
            }
        }
    }
    Ok(changed)
}
