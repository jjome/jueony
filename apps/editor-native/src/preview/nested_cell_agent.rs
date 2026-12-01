//! N006: the AI one-line replacement of a nested table cell paragraph, at any nesting depth.
//!
//! The flow matches the other NR-12 agent edits:
//!
//! 1. The window seals the selected nested cell and the replacement the user typed on this device,
//!    and proves the replacement on a disposable copy saved and reopened in the same format.
//! 2. The model only confirms slot 0 through one strict tool, so neither the cell text nor the
//!    address leaves the device as editable model output.
//! 3. The review queue shows one table cell unit. Approval rechecks the editor, scope, revision,
//!    owner chain, painted page, source file and cell text.
//! 4. One undoable edit applies it after the same copy proof. A stale or changed context, a
//!    read-only source or a failed proof leaves the document and the source file unchanged.

use std::{path::PathBuf, sync::Arc};

use jueony_editor_native::{DocumentFormat, EditReceipt, FileError, Jueony, NestedCellAddress, NestedCellTextMatch,
    PageLayout, TextPosition, view_preferences::DocumentContentFingerprint};

use crate::agent_review::{AgentEditError, AgentReviewText, document_error,
    next_paragraph_style::NextStyleScope, preflight_document, verify_bound_source, verify_copy};

use super::{DocumentVersion, Preview, exact_nested_word_match, nested_word_hwp_readback};

/// The selected nested cell and its current one-line text, sealed for one agent request.
pub(crate) struct NestedCellTextTarget {
    scope: NextStyleScope,
    owner: Arc<()>,
    version: DocumentVersion,
    format: DocumentFormat,
    page: u32,
    address: NestedCellAddress,
    file: (PathBuf, DocumentContentFingerprint),
    layout: PageLayout,
    source: String,
}

/// A replacement proven on a copy. The model confirms it before the review queue shows it.
pub(crate) struct NestedCellTextReview {
    target: NestedCellTextTarget,
    found: NestedCellTextMatch,
    replacement: String,
}

/// The same bound as the manual nested cell commands: letters and digits in words separated by
/// one space, at most 64 characters.
pub(crate) fn is_nested_cell_line(text: &str) -> bool {
    text.chars().take(65).count() <= 64
        && text.split(' ').all(|word| !word.is_empty() && word.chars().all(char::is_alphanumeric))
}

impl NestedCellTextTarget {
    pub(crate) fn source(&self) -> &str { &self.source }

    #[cfg(test)]
    pub(crate) fn address(&self) -> &NestedCellAddress { &self.address }

    /// One line per level, from the body table to the selected cell.
    fn location(&self) -> String {
        let anchor = self.address.anchor;
        let depth = self.address.path.len().saturating_sub(1);
        let mut parts = vec![format!("{}쪽 · 구역 {} · 본문 문단 {} · 중첩 깊이 {depth}",
            u64::from(self.page) + 1, anchor.section + 1, anchor.index + 1)];
        let last = self.address.path.len().saturating_sub(1);
        for (level, step) in self.address.path.iter().enumerate() {
            let owner = if level == 0 { "본문 표".to_owned() } else { format!("{level}단계 중첩 표") };
            let role = if level == last { "선택 셀" } else { "부모 셀" };
            parts.push(format!("{owner} 컨트롤 {} · {role} {}행 {}열 · 문단 {}", step.control + 1,
                u32::from(step.row) + 1, u32::from(step.column) + 1, step.paragraph + 1));
        }
        parts.join(" › ")
    }
}

impl NestedCellTextReview {
    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The selected nested cell paragraph and its replacement, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let location = self.target.location();
        let (before, after) = (self.target.source.as_str(), self.replacement.as_str());
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::replace(StructureKind::TableCell, &location, before, after))
            .both(&location).both("\r\n").sides(before, after);
        text.finish()
    }

    /// Replaces the cell on a disposable copy, saves it with `save` and proves the reopened copy.
    /// HWP accepts the same bounded readback shift as the manual nested cell replacement.
    fn prove_on_copy(
        &self, editor: &Jueony, save: impl FnOnce(&mut Jueony, DocumentVersion, PathBuf) -> Result<(), AgentEditError>,
    ) -> Result<(), AgentEditError> {
        let Self { target, found, replacement } = self;
        let address = &target.address;
        let published = std::cell::Cell::new(false);
        preflight_document(
            editor, target.version, target.format,
            |copy, version| {
                let matches = copy.find_nested_cell_text(version, &target.source).map_err(AgentEditError::Engine)?;
                let candidate = exact_nested_word_match(matches.matches, address, found.bytes())
                    .ok_or(AgentEditError::PreflightReadback)?;
                let edited = copy.replace_nested_cell_match(candidate, &target.source, replacement)
                    .map_err(AgentEditError::Engine)?;
                if edited.replaced != 1 || copy.nested_cell_text(edited.version, address) != Ok(replacement.as_str()) {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(edited.version)
            },
            |copy, version, path| {
                save(copy, version, path)?;
                published.set(true);
                Ok(())
            },
            |copy, version, reopened, saved| {
                let strict = verify_copy(copy, version, reopened, saved);
                if strict.is_err() && published.get() && target.format == DocumentFormat::Hwp {
                    let page = target.page;
                    let before = copy.page_layout(version, page..page + 1).map_err(AgentEditError::Engine)?;
                    let after = reopened.page_layout(saved, page..page + 1).map_err(AgentEditError::Engine)?;
                    if before.total_pages != after.total_pages
                        || !nested_word_hwp_readback::matches(&before.pages[0], &after.pages[0], address)
                    {
                        return strict;
                    }
                    for other in (0..before.total_pages).filter(|&other| other != page) {
                        if copy.page_layout(version, other..other + 1) != reopened.page_layout(saved, other..other + 1) {
                            return strict;
                        }
                    }
                } else {
                    strict?;
                }
                if reopened.nested_cell_text(saved, address) != copy.nested_cell_text(version, address) {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        )
    }
}

fn save_copy(copy: &mut Jueony, version: DocumentVersion, path: PathBuf) -> Result<(), AgentEditError> {
    copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
}

impl Preview {
    /// The selected nested cell, one table deep or deeper, with its painted page.
    fn selected_agent_nested_cell(&self) -> Result<(u32, NestedCellAddress), AgentEditError> {
        let selected = if self.has_deep_nested_selection() {
            self.selected_deep_nested_address()
        } else {
            self.selected_single_nested_read_address()
        };
        selected.map_err(document_error)
    }

    /// Seals the selected nested cell of a saved, writable HWP or HWPX file for an agent request.
    pub(crate) fn capture_agent_nested_cell_text(&self, scope: NextStyleScope)
        -> Result<NestedCellTextTarget, AgentEditError>
    {
        if !matches!(scope, (Some(_), Some((Some(_), _)))) {
            return Err(AgentEditError::ChangedContext);
        }
        let format = self.preferred_format();
        if !matches!(format, DocumentFormat::Hwp | DocumentFormat::Hwpx) {
            return Err(AgentEditError::ProtectedRange);
        }
        let (page, address) = self.selected_agent_nested_cell()?;
        let source = self.editor.nested_cell_text(self.version, &address).map_err(document_error)?;
        if !is_nested_cell_line(source) {
            return Err(AgentEditError::ProtectedRange);
        }
        self.editor.check_document_edit_policy(self.version).map_err(document_error)?;
        verify_bound_source(&self.editor, self.version)?;
        let file = self.view_source().map_err(|_| AgentEditError::SourceUnavailable)?;
        let metadata = std::fs::metadata(&file.0).map_err(|_| AgentEditError::SourceUnavailable)?;
        if metadata.permissions().readonly() {
            return Err(AgentEditError::ProtectedRange);
        }
        Ok(NestedCellTextTarget {
            scope, owner: self.editor.review_identity(), version: self.version, format, page, address, file,
            layout: self.editor.page_layout(self.version, page..page + 1).map_err(document_error)?,
            source: source.to_owned(),
        })
    }

    /// Binds the typed replacement to the sealed cell and proves it on a saved and reopened copy.
    pub(crate) fn prepare_agent_nested_cell_text(
        &self, scope: NextStyleScope, target: NestedCellTextTarget, replacement: String,
    ) -> Result<NestedCellTextReview, AgentEditError> {
        if replacement == target.source || !is_nested_cell_line(&replacement) {
            return Err(AgentEditError::InvalidReplacement);
        }
        let matches = self.editor.find_nested_cell_text(target.version, &target.source).map_err(document_error)?;
        let found = exact_nested_word_match(matches.matches, &target.address, 0..target.source.len())
            .ok_or(AgentEditError::ProtectedRange)?;
        let review = NestedCellTextReview { target, found, replacement };
        self.check_agent_nested_cell_text(scope, &review)?;
        review.prove_on_copy(&self.editor, save_copy)?;
        Ok(review)
    }

    /// Rechecks the editor, scope, revision, format, selection, painted page, source and text.
    pub(crate) fn check_agent_nested_cell_text(&self, scope: NextStyleScope, review: &NestedCellTextReview)
        -> Result<(), AgentEditError>
    {
        let expected = &review.target;
        if scope != expected.scope || self.version != expected.version || self.preferred_format() != expected.format
            || !Arc::ptr_eq(&self.editor.review_identity(), &expected.owner)
        {
            return Err(AgentEditError::ChangedContext);
        }
        let current = self.capture_agent_nested_cell_text(scope)?;
        if current.page != expected.page || current.address != expected.address || current.source != expected.source
            || current.layout != expected.layout || current.file != expected.file
        {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(())
    }

    /// Applies an approved review as one undoable edit after the copy proof.
    pub(crate) fn apply_agent_nested_cell_text(&mut self, scope: NextStyleScope, review: NestedCellTextReview)
        -> Result<bool, AgentEditError>
    {
        self.apply_agent_nested_cell_text_with_save(scope, review, save_copy)
    }

    pub(crate) fn apply_agent_nested_cell_text_with_save(
        &mut self, scope: NextStyleScope, review: NestedCellTextReview,
        save: impl FnOnce(&mut Jueony, DocumentVersion, PathBuf) -> Result<(), AgentEditError>,
    ) -> Result<bool, AgentEditError> {
        self.check_agent_nested_cell_text(scope, &review)?;
        review.prove_on_copy(&self.editor, save)?;
        // The source can change while the copy is proven, so check it again and keep it open.
        self.check_agent_nested_cell_text(scope, &review)?;
        let source = self.editor.hold_verified_source(review.target.version).map_err(|error| match error {
            FileError::ExternalChange | FileError::NotFound => AgentEditError::SourceChanged,
            _ => AgentEditError::SourceUnavailable,
        })?;
        if source.metadata().map_err(|_| AgentEditError::SourceUnavailable)?.permissions().readonly() {
            return Err(AgentEditError::ProtectedRange);
        }
        let NestedCellTextReview { target, found, replacement } = review;
        let receipt = self.editor.replace_nested_cell_match(found, &target.source, &replacement).map_err(document_error)?;
        drop(source);
        let caret = TextPosition { paragraph: target.address.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version: receipt.version, caret }));
        Ok(receipt.version != target.version)
    }
}

#[cfg(test)]
#[path = "nested_cell_agent_test.rs"]
mod tests;
