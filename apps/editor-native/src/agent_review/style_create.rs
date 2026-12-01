use super::{AgentEditError, AgentReviewText, DocumentFormat, DocumentVersion, Jueony, document_error,
    preflight_document, verify_bound_source, verify_copy};
use crate::document_tabs::DocumentTabId;
use jueony_editor_native::TextPosition;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct StyleCreationSelection {
    pub(crate) caret: TextPosition,
    pub(crate) anchor: Option<TextPosition>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct StoredStyle {
    id: u8,
    name: String,
    shapes: (u16, u16),
    next: Option<u8>,
}

pub(super) fn catalog(editor: &Jueony, version: DocumentVersion) -> Result<Vec<StoredStyle>, AgentEditError> {
    editor.paragraph_style_declarations(version).map_err(document_error)?.into_iter()
        .map(|(id, name)| Ok(StoredStyle {
            id, name,
            shapes: editor.paragraph_style_shape_ids(version, id).map_err(document_error)?,
            next: editor.next_paragraph_style(version, id).map_err(document_error)?,
        }))
        .collect()
}

pub(crate) struct CreateStyleReview {
    editor: Arc<()>,
    version: DocumentVersion,
    tab: DocumentTabId,
    selection: StyleCreationSelection,
    source: StoredStyle,
    name: String,
}

pub(crate) struct ApprovedCreateStyle(CreateStyleReview);

impl CreateStyleReview {
    pub(crate) fn check(
        &self, editor: &Jueony, version: DocumentVersion, tab: DocumentTabId, selection: StyleCreationSelection,
    ) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&self.editor, &editor.review_identity()) || self.version.document != version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.version != version {
            return Err(AgentEditError::StaleRevision);
        }
        if self.tab != tab || self.selection != selection || !catalog(editor, version)?.contains(&self.source) {
            return Err(AgentEditError::ChangedContext);
        }
        verify_bound_source(editor, version)
    }

    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, tab: DocumentTabId, selection: StyleCreationSelection,
        source: u8, name: &str, format: DocumentFormat,
    ) -> Result<(Self, AgentReviewText), AgentEditError> {
        let original = catalog(editor, version)?;
        let source_style = original.iter().find(|style| style.id == source).ok_or(AgentEditError::OutsideScope)?;
        let mut checked_name = None;
        preflight_document(editor, version, format,
            |copy, before| {
                let (after, id) = copy.create_paragraph_style(before, source, name).map_err(document_error)?;
                verify_copy(editor, version, copy, after)?;
                let edited = catalog(copy, after)?;
                let Some((added, existing)) = edited.split_last() else { return Err(AgentEditError::PreflightReadback) };
                if existing != original || added.id != id || added.next != Some(id) || added.shapes != source_style.shapes {
                    return Err(AgentEditError::PreflightReadback);
                }
                checked_name = Some(added.name.clone());
                Ok(after)
            },
            |copy, revision, path| copy.save_new_file(revision, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, v, after, w| {
                verify_copy(before, v, after, w)?;
                if catalog(before, v)? != catalog(after, w)? {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        )?;
        let name = checked_name.ok_or(AgentEditError::PreflightReadback)?;
        let text = structured(&source_style.name, source, &name);
        let comparison = AgentReviewText { before: text.before, after: text.after, changed: 1 };
        let source = original.into_iter().find(|style| style.id == source).ok_or(AgentEditError::OutsideScope)?;
        Ok((Self { editor: editor.review_identity(), version, tab, selection, source, name }, comparison))
    }

    pub(crate) fn approve(self) -> ApprovedCreateStyle {
        ApprovedCreateStyle(self)
    }

    /// The new paragraph style and the style whose stored shapes it shares, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        structured(&self.source.name, self.source.id, &self.name).units
    }
}

/// Writes the approval text of a new style and places its unit from the same names.
fn structured(source_name: &str, source: u8, name: &str) -> crate::review_structure::BuiltReviewText {
    use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
    let (original, created) = (format!("원본 문단 스타일 {source_name} (#{source})"), format!("새 문단 스타일 {name}"));
    let mut text = ReviewTextBuilder::default();
    text.unit(StructureUnit::insert(StructureKind::Style, &created, &format!("{original}의 모양 공유")))
        .sides(&original, &created).sides("", "\n원본의 저장 문단·글자 모양을 공유합니다.");
    text.finish()
}

impl ApprovedCreateStyle {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, tab: DocumentTabId, selection: StyleCreationSelection,
    ) -> Result<(DocumentVersion, u8), AgentEditError> {
        let review = self.0;
        review.check(editor, version, tab, selection)?;
        editor.create_paragraph_style(version, review.source.id, &review.name).map_err(document_error)
    }
}

#[cfg(test)]
#[path = "style_create_tests.rs"]
mod tests;
