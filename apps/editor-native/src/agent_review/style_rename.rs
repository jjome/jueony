use super::*;
use jueony_editor_native::{Paragraph, ParagraphStyleOwners};
use crate::document_tabs::DocumentTabId;

pub(crate) struct RenameReview {
    editor: Arc<()>,
    version: DocumentVersion,
    tab: DocumentTabId,
    format: DocumentFormat,
    id: u8,
    name: String,
    owners: ParagraphStyleOwners,
    /// The structure list rows, written with the approval text while the previous name is known.
    units: Vec<crate::review_structure::StructureUnit>,
}

pub(crate) struct ApprovedRename(RenameReview);

impl RenameReview {
    pub(crate) fn check(&self, editor: &Jueony, version: DocumentVersion, tab: DocumentTabId)
        -> Result<(), AgentEditError>
    {
        if !Arc::ptr_eq(&self.editor, &editor.review_identity()) || self.version.document != version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.version != version {
            return Err(AgentEditError::StaleRevision);
        }
        if self.tab != tab || editor.paragraph_style_owners(version, self.id).map_err(document_error)? != self.owners {
            return Err(AgentEditError::ChangedContext);
        }
        verify_bound_source(editor, version)
    }

    pub(crate) fn approve_fixed(self) -> ApprovedRename {
        ApprovedRename(self)
    }

    /// The renamed paragraph style with its previous and new name, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.units.clone()
    }
    pub(crate) fn capture(editor: &Jueony, version: DocumentVersion, tab: DocumentTabId, paragraph: Paragraph, name: &str, format: DocumentFormat)
        -> Result<(Self, AgentReviewText), AgentEditError>
    {
        if name.trim() != name || name.is_empty() || name.chars().any(|c| c.is_control() || matches!(c, ' ' | ' ')) {
            return Err(AgentEditError::InvalidReplacement);
        }
        let id = editor.paragraph_style(version, paragraph).map_err(document_error)?;
        if id == 0 {
            return Err(AgentEditError::ProtectedRange);
        }
        let owners = editor.paragraph_style_owners(version, id).map_err(document_error)?;
        let styles = editor.paragraph_style_declarations(version).map_err(document_error)?;
        if styles.iter().any(|(_, label)| label == name) {
            return Err(AgentEditError::InvalidReplacement);
        }
        let old = &styles.iter().find(|(key, _)| *key == id).ok_or(AgentEditError::OutsideScope)?.1;
        let body = owners.body.iter().map(|at| format!("구역 {} 문단 {}", at.section + 1, at.index + 1))
            .collect::<Vec<_>>().join(", ");
        let links = owners.next_style_sources.iter().map(u8::to_string).collect::<Vec<_>>().join(", ");
        let scope = format!("스타일 ID {id}\n본문: {body}\n다음 스타일 링크의 원본 ID: {links}");
        let (old_name, new_name) = (format!("이름: {old}"), format!("이름: {name}"));
        let mut text = crate::review_structure::ReviewTextBuilder::default();
        text.both(&scope).both("\n")
            .unit(crate::review_structure::StructureUnit::replace(crate::review_structure::StructureKind::Style,
                &format!("스타일 ID {id}"), &old_name, &new_name))
            .sides(&old_name, &new_name);
        let text = text.finish();
        let comparison = AgentReviewText { before: text.before, after: text.after, changed: 1 };
        let review = Self {
            editor: editor.review_identity(), version, tab, format, id, name: name.into(), owners, units: text.units,
        };
        review.preflight(editor, version)?;
        Ok((review, comparison))
    }

    pub(crate) fn approve(self, name: &str) -> Result<ApprovedRename, AgentEditError> {
        if self.name != name {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(ApprovedRename(self))
    }

    fn preflight(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), AgentEditError> {
        let compare = |before: &Jueony, v, after: &Jueony, w| {
            verify_copy(before, v, after, w)?;
            let catalog = |editor: &Jueony, version| editor.paragraph_style_declarations(version).map_err(document_error);
            if catalog(before, v)? != catalog(after, w)?
                || after.paragraph_style_owners(w, self.id).map_err(document_error)? != self.owners
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        };
        preflight_document(editor, version, self.format,
            |copy, before| {
                let after = copy.rename_paragraph_style(before, self.id, &self.name).map_err(document_error)?;
                verify_copy(editor, version, copy, after)?;
                let mut expected = editor.paragraph_style_declarations(version).map_err(document_error)?;
                expected.iter_mut().find(|(id, _)| *id == self.id).ok_or(AgentEditError::OutsideScope)?.1 = self.name.clone();
                if copy.paragraph_style_declarations(after).map_err(document_error)? != expected {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(after)
            },
            |copy, revision, path| copy.save_new_file(revision, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            compare,
        )
    }
}


impl ApprovedRename {
    pub(crate) fn apply(self, editor: &mut Jueony, version: DocumentVersion, tab: DocumentTabId)
        -> Result<DocumentVersion, AgentEditError>
    {
        let review = self.0;
        review.check(editor, version, tab)?;
        editor.rename_paragraph_style(version, review.id, &review.name).map_err(document_error)
    }
}
