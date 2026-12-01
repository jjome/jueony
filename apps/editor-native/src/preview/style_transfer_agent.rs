//! N011 and N013 Agent paths: the live-document side of a paragraph style import, of an
//! institution style gallery import (with its optional direct application) and of a paragraph
//! style order move. The reviews, preflights and applies come from `agent_review::style_import`,
//! `agent_review::gallery_import` and `agent_review::style_order`.

use super::Preview;
use crate::agent_review::{
    AgentEditError, AgentReviewText,
    gallery_import::{ApprovedGalleryImport, GalleryImportCall, GalleryImportReview, GalleryImportSource},
    next_paragraph_style::NextStyleScope,
    style_import::{ApprovedStyleImport, StyleImportCall, StyleImportReview, StyleImportSource},
    style_order::{ApprovedStyleOrder, StyleOrderCall, StyleOrderReview, movable_styles},
};

impl Preview {
    pub(crate) fn review_style_import(
        &self, scope: NextStyleScope, source: StyleImportSource, call: &StyleImportCall,
    ) -> Result<(StyleImportReview, AgentReviewText), AgentEditError> {
        if self.cell_view_active() {
            return Err(AgentEditError::ProtectedRange);
        }
        StyleImportReview::capture(&self.editor, self.version, scope, self.preferred_format(), source, call)
    }

    pub(crate) fn apply_style_import(
        &mut self, approval: ApprovedStyleImport, scope: NextStyleScope,
    ) -> Result<(), AgentEditError> {
        let version = approval.apply(&mut self.editor, self.version, scope)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    /// N013: a saved document must be unchanged since its save, and the caret in a plain body
    /// paragraph, as for the gallery import menu.
    fn gallery_import_ready(&self) -> Result<bool, AgentEditError> {
        let before_first_save = self.gallery_import_before_first_save();
        if self.cell_view_active() || (!before_first_save && self.has_unsaved_changes())
            || self.gallery_paragraph_style().is_err()
        {
            return Err(AgentEditError::ProtectedRange);
        }
        Ok(!before_first_save)
    }

    pub(crate) fn review_gallery_import(
        &self, scope: NextStyleScope, source: GalleryImportSource, call: &GalleryImportCall,
    ) -> Result<(GalleryImportReview, AgentReviewText), AgentEditError> {
        let bound = self.gallery_import_ready()?;
        GalleryImportReview::capture(
            &self.editor, self.version, scope, self.preferred_format(), bound, self.caret.paragraph, source, call,
        )
    }

    pub(crate) fn apply_gallery_import(
        &mut self, approval: ApprovedGalleryImport, scope: NextStyleScope,
    ) -> Result<(), AgentEditError> {
        self.gallery_import_ready()?;
        // A failed direct application still leaves the import, which is shown before the error.
        let applied = approval.apply(&mut self.editor, self.version, scope)?;
        self.refresh_formatted_body(applied.version);
        applied.application
    }

    /// N013: the paragraph style names a style order request may move, read from this revision.
    pub(crate) fn movable_paragraph_styles(&self) -> Result<Vec<String>, jueony_editor_native::DocumentError> {
        Ok(movable_styles(&self.editor.paragraph_style_declarations(self.version)?))
    }

    pub(crate) fn review_style_order(
        &self, scope: NextStyleScope, call: &StyleOrderCall,
    ) -> Result<(StyleOrderReview, AgentReviewText), AgentEditError> {
        if self.cell_view_active() {
            return Err(AgentEditError::ProtectedRange);
        }
        StyleOrderReview::capture(&self.editor, self.version, scope, self.preferred_format(), call)
    }

    pub(crate) fn apply_style_order(
        &mut self, approval: ApprovedStyleOrder, scope: NextStyleScope,
    ) -> Result<(), AgentEditError> {
        let version = approval.apply(&mut self.editor, self.version, scope)?;
        self.refresh_formatted_body(version);
        Ok(())
    }
}
