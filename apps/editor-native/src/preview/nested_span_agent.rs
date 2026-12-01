//! G132: the AI merge of one row range, or split of one merged cell, in a table nested one level deep.
//!
//! The flow matches the other NR-12 agent edits:
//!
//! 1. The window seals the selected nested cells (the same selection the manual merge and split
//!    menus use) and proves the edit on a disposable copy saved and reopened in the same format.
//! 2. The model only confirms slot 0 through one strict tool. The cells and the edit stay local.
//! 3. The review queue shows one table cell unit. Approval rechecks the editor, scope, revision,
//!    selection, painted page and source file, and that the engine still accepts the edit.
//! 4. One undoable edit applies it after the same copy proof. A stale or changed context, a
//!    read-only source or a failed proof leaves the document and the source file unchanged.

use std::{path::PathBuf, sync::Arc};

use jueony_editor_native::{DocumentFormat, EditReceipt, FileError, Jueony, PageLayout, TableSpanEdit, TextPosition,
    view_preferences::{CellCoordinate, CellTablePath, CellViewLocation, DocumentContentFingerprint}};

use crate::agent_review::{AgentEditError, AgentReviewText, document_error,
    next_paragraph_style::NextStyleScope, preflight_document, verify_bound_source, verify_copy};

use super::{DocumentVersion, Preview};

/// A nested span edit proven on a copy. The model confirms it before the review queue shows it.
pub(crate) struct NestedSpanReview {
    scope: NextStyleScope,
    owner: Arc<()>,
    version: DocumentVersion,
    format: DocumentFormat,
    page: u32,
    path: CellTablePath,
    edit: TableSpanEdit,
    file: (PathBuf, DocumentContentFingerprint),
    layout: PageLayout,
}

impl NestedSpanReview {
    /// True for the split of one merged cell, false for the merge of one row range.
    pub(crate) fn splits(&self) -> bool {
        matches!(self.edit, TableSpanEdit::Split { .. })
    }

    #[cfg(test)]
    pub(crate) fn edit(&self) -> TableSpanEdit { self.edit }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The merged or split nested cells, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    fn location(&self) -> String {
        let root = self.path.root();
        let mut parts = vec![format!("{}쪽 · 구역 {} · 본문 문단 {}의 표", u64::from(self.page) + 1,
            root.anchor.section + 1, root.anchor.index + 1)];
        for owner in self.path.owners() {
            parts.push(format!("부모 셀 {}행 {}열 · 문단 {} · 중첩 표 컨트롤 {}", u32::from(owner.cell.row) + 1,
                u32::from(owner.cell.column) + 1, owner.paragraph + 1, owner.control + 1));
        }
        parts.join(" › ")
    }

    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let location = self.location();
        let (before, after) = match self.edit {
            TableSpanEdit::Merge { start: (row, first), end: (_, last) } => (
                format!("{}행 {}–{}열 셀 {}개", u32::from(row) + 1, u32::from(first) + 1, u32::from(last) + 1,
                    u32::from(last) - u32::from(first) + 1),
                format!("{}행 {}–{}열 병합 셀 1개 · 첫 셀에 문단 유지", u32::from(row) + 1,
                    u32::from(first) + 1, u32::from(last) + 1),
            ),
            TableSpanEdit::Split { cell: (row, column) } => (
                format!("{}행 {}열 병합 셀", u32::from(row) + 1, u32::from(column) + 1),
                "기존 격자로 분할 · 첫 셀에 문단 유지".to_owned(),
            ),
        };
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::replace(StructureKind::TableCell, &location, &before, &after))
            .both(&location).both("\r\n").sides(&before, &after);
        text.finish()
    }

    /// Edits a disposable copy, saves it with `save` and proves that the reopened copy lays out
    /// every page the same and, like the edited copy, refuses the same edit again.
    fn prove_on_copy(
        &self, editor: &Jueony, save: impl FnOnce(&mut Jueony, DocumentVersion, PathBuf) -> Result<(), AgentEditError>,
    ) -> Result<(), AgentEditError> {
        let (path, edit) = (&self.path, self.edit);
        preflight_document(editor, self.version, self.format, |copy, version| {
            let edited = copy.edit_nested_table_span(version, path, edit).map_err(document_error)?;
            // A merged range or a split cell cannot take the same edit again.
            if copy.can_edit_nested_table_span(edited, path, edit) {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(edited)
        }, save, |before, version, after, reopened| {
            // Runs on the unedited shadow and on the saved copy, so compare both sides.
            verify_copy(before, version, after, reopened)?;
            if before.can_edit_nested_table_span(version, path, edit) != after.can_edit_nested_table_span(reopened, path, edit) {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })
    }
}

fn save_copy(copy: &mut Jueony, version: DocumentVersion, path: PathBuf) -> Result<(), AgentEditError> {
    copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
}

impl Preview {
    /// Seals the nested span edit that the manual merge or split menu would make now.
    pub(crate) fn capture_agent_nested_span(&self, scope: NextStyleScope, split: bool)
        -> Result<NestedSpanReview, AgentEditError>
    {
        if scope.0.is_none() {
            return Err(AgentEditError::ChangedContext);
        }
        let format = self.preferred_format();
        if !matches!(format, DocumentFormat::Hwp | DocumentFormat::Hwpx) {
            return Err(AgentEditError::ProtectedRange);
        }
        let page = self.active_cell_view().ok_or(AgentEditError::ProtectedRange)?.page;
        let (path, edit) = self.nested_table_span_request(split).ok_or(AgentEditError::ProtectedRange)?;
        let path = path.clone();
        if !self.editor.can_edit_nested_table_span(self.version, &path, edit) {
            return Err(AgentEditError::ProtectedRange);
        }
        self.editor.check_document_edit_policy(self.version).map_err(document_error)?;
        verify_bound_source(&self.editor, self.version)?;
        let file = self.view_source().map_err(|_| AgentEditError::SourceUnavailable)?;
        let metadata = std::fs::metadata(&file.0).map_err(|_| AgentEditError::SourceUnavailable)?;
        if metadata.permissions().readonly() {
            return Err(AgentEditError::ProtectedRange);
        }
        Ok(NestedSpanReview {
            scope, owner: self.editor.review_identity(), version: self.version, format, page, path, edit, file,
            layout: self.editor.page_layout(self.version, page..page + 1).map_err(document_error)?,
        })
    }

    /// Seals the selected nested span edit and proves it on a saved and reopened copy.
    pub(crate) fn prepare_agent_nested_span(&self, scope: NextStyleScope, split: bool)
        -> Result<NestedSpanReview, AgentEditError>
    {
        let review = self.capture_agent_nested_span(scope, split)?;
        review.prove_on_copy(&self.editor, save_copy)?;
        Ok(review)
    }

    /// Rechecks the editor, scope, revision, format, selection, edit, painted page and source.
    pub(crate) fn check_agent_nested_span(&self, scope: NextStyleScope, review: &NestedSpanReview)
        -> Result<(), AgentEditError>
    {
        if scope != review.scope || self.version != review.version || self.preferred_format() != review.format
            || !Arc::ptr_eq(&self.editor.review_identity(), &review.owner)
        {
            return Err(AgentEditError::ChangedContext);
        }
        let current = self.capture_agent_nested_span(scope, review.splits())?;
        if current.page != review.page || current.path != review.path || current.edit != review.edit
            || current.layout != review.layout || current.file != review.file
        {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(())
    }

    /// Applies an approved review as one undoable edit after the copy proof.
    pub(crate) fn apply_agent_nested_span(&mut self, scope: NextStyleScope, review: NestedSpanReview)
        -> Result<bool, AgentEditError>
    {
        self.apply_agent_nested_span_with_save(scope, review, save_copy)
    }

    pub(crate) fn apply_agent_nested_span_with_save(
        &mut self, scope: NextStyleScope, review: NestedSpanReview,
        save: impl FnOnce(&mut Jueony, DocumentVersion, PathBuf) -> Result<(), AgentEditError>,
    ) -> Result<bool, AgentEditError> {
        self.check_agent_nested_span(scope, &review)?;
        review.prove_on_copy(&self.editor, save)?;
        // The source can change while the copy is proven, so check it again and keep it open.
        self.check_agent_nested_span(scope, &review)?;
        let source = self.editor.hold_verified_source(review.version).map_err(|error| match error {
            FileError::ExternalChange | FileError::NotFound => AgentEditError::SourceChanged,
            _ => AgentEditError::SourceUnavailable,
        })?;
        if source.metadata().map_err(|_| AgentEditError::SourceUnavailable)?.permissions().readonly() {
            return Err(AgentEditError::ProtectedRange);
        }
        let version = self.editor.edit_nested_table_span(review.version, &review.path, review.edit)
            .map_err(document_error)?;
        drop(source);
        let (row, column) = match review.edit {
            TableSpanEdit::Merge { start, .. } => start,
            TableSpanEdit::Split { cell } => cell,
        };
        let caret = TextPosition { paragraph: review.path.root().anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        // Keep the edited cell selected, as the manual menu does.
        let cell = CellCoordinate { row, column };
        self.set_cell_view(review.path, CellViewLocation::Block { anchor: cell, focus: cell });
        Ok(version != review.version)
    }
}

#[cfg(test)]
#[path = "nested_span_agent_test.rs"]
mod tests;
