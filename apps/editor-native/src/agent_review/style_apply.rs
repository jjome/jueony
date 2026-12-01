use super::{
    AgentEditError, AgentReviewText, DocumentFormat, DocumentVersion, Jueony, document_error,
    next_paragraph_style::NextStyleScope, preflight_document, verify_bound_source, verify_copy,
    style_create::{StyleCreationSelection, catalog},
};
use std::sync::Arc;

pub(crate) fn unique_name(names: &[(u8, String)], id: u8) -> Result<&str, AgentEditError> {
    let name = names.iter().find(|entry| entry.0 == id).map(|entry| entry.1.as_str())
        .ok_or(AgentEditError::OutsideScope)?;
    if name.trim().is_empty() || names.iter().filter(|entry| entry.1.trim().eq_ignore_ascii_case(name.trim())).count() != 1 {
        return Err(AgentEditError::OutsideScope);
    }
    Ok(name)
}
pub(crate) struct ApplyStyleReview {
    owner: Arc<()>,
    version: DocumentVersion,
    selection: StyleCreationSelection,
    scope: NextStyleScope,
    format: DocumentFormat,
    before: u8,
    after: u8,
}

impl ApplyStyleReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, selection: StyleCreationSelection,
        after: u8, format: DocumentFormat, scope: NextStyleScope,
    ) -> Result<Self, AgentEditError> {
        if scope.0.is_none() {
            return Err(AgentEditError::ChangedContext);
        }
        let at = selection.caret;
        if let Some(anchor) = selection.anchor {
            if anchor.paragraph != at.paragraph {
                return Err(AgentEditError::OutsideScope);
            }
            editor.check_body_format_source(version, anchor).map_err(document_error)?;
        }
        editor.check_body_format_source(version, at).map_err(document_error)?;
        let before = editor.paragraph_style(version, at.paragraph).map_err(document_error)?;
        if before == after {
            return Err(AgentEditError::OutsideScope);
        }
        let review = Self { owner: editor.review_identity(), version, selection, scope, format, before, after };
        review.comparison(editor)?;
        verify_bound_source(editor, version)?;
        Ok(review)
    }

    pub(crate) fn check(
        &self, editor: &Jueony, version: DocumentVersion, selection: StyleCreationSelection, scope: NextStyleScope,
    ) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) || self.version.document != version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.version != version {
            return Err(AgentEditError::StaleRevision);
        }
        if self.scope != scope || self.selection != selection {
            return Err(AgentEditError::ChangedContext);
        }
        editor.check_body_format_source(version, selection.caret).map_err(document_error)?;
        verify_bound_source(editor, version)
    }

    pub(crate) fn comparison(&self, editor: &Jueony) -> Result<AgentReviewText, AgentEditError> {
        let names = editor.paragraph_style_declarations(self.version).map_err(document_error)?;
        let describe = |id| unique_name(&names, id).map(|name| format!("{name} (#{id})"));
        let text = self.structured(&describe(self.before)?, &describe(self.after)?);
        Ok(AgentReviewText { before: text.before, after: text.after, changed: 1 })
    }

    /// The paragraph style of one body paragraph, by style number, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        // Without an editor the styles are named by number. The unit starts the text either way.
        self.structured(&format!("#{}", self.before), &format!("#{}", self.after)).units
    }

    /// Writes the approval text for the two style labels and places its unit from them.
    fn structured(&self, before: &str, after: &str) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let paragraph = self.selection.caret.paragraph;
        let location = format!("구역 {} · 문단 {}", paragraph.section + 1, paragraph.index + 1);
        let (before, after) = (format!("문단 스타일 {before}"), format!("문단 스타일 {after}"));
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::replace(StructureKind::Style, &location, &before, &after))
            .both(&location).both("\n").sides(&before, &after);
        text.finish()
    }

    pub(crate) fn preflight(&self, editor: &Jueony) -> Result<(), AgentEditError> {
        let paragraph = self.selection.caret.paragraph;
        let styles = catalog(editor, self.version)?;
        let check = |copy: &Jueony, version, expected| {
            if catalog(copy, version)? != styles
                || copy.paragraph_style(version, paragraph).map_err(document_error)? != expected
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        };
        preflight_document(editor, self.version, self.format, |copy, before| {
            check(copy, before, self.before)?;
            let after = copy.set_paragraph_style(before, paragraph, self.after).map_err(document_error)?;
            verify_copy(editor, self.version, copy, after)?;
            check(copy, after, self.after)?;
            Ok(after)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, version, after, reopened| {
            verify_copy(before, version, after, reopened)?;
            check(after, reopened, before.paragraph_style(version, paragraph).map_err(document_error)?)
        })
    }

    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, selection: StyleCreationSelection, scope: NextStyleScope,
    ) -> Result<DocumentVersion, AgentEditError> {
        self.check(editor, version, selection, scope)?;
        self.preflight(editor)?;
        editor.set_paragraph_style(version, selection.caret.paragraph, self.after).map_err(document_error)
    }
}
