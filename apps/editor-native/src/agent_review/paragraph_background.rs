use std::sync::Arc;

use jueony_editor_native::{DocumentFormat, DocumentVersion, Jueony, TextPosition};

use super::{
    AgentEditError, AgentReviewText, document_error, next_paragraph_style::NextStyleScope,
    preflight_document, verify_bound_source, verify_copy,
};

pub(crate) struct ParagraphBackgroundReview {
    owner: Arc<()>,
    version: DocumentVersion,
    caret: TextPosition,
    scope: NextStyleScope,
    format: DocumentFormat,
    before: Option<[u8; 3]>,
    after: [u8; 3],
}

pub(crate) struct ApprovedParagraphBackground(ParagraphBackgroundReview);

impl ParagraphBackgroundReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, caret: TextPosition, scope: NextStyleScope,
        format: DocumentFormat, after: [u8; 3],
    ) -> Result<Self, AgentEditError> {
        if scope.0.is_none() {
            return Err(AgentEditError::ChangedContext);
        }
        editor.check_body_format_source(version, caret).map_err(document_error)?;
        let before = editor.paragraph_solid_background(version, caret.paragraph).map_err(document_error)?;
        if before == Some(after) {
            return Err(AgentEditError::InvalidRange);
        }
        verify_bound_source(editor, version)?;
        Ok(Self { owner: editor.review_identity(), version, caret, scope, format, before, after })
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let target = format!("구역 {} · 문단 {} · 리비전 {}",
            self.caret.paragraph.section + 1, self.caret.paragraph.index + 1, self.version.revision);
        let before = self.before.map_or_else(|| "배경 없음".to_owned(), |[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"));
        let [r, g, b] = self.after;
        AgentReviewText {
            before: format!("{target}\n문단 배경 {before}"),
            after: format!("{target}\n문단 배경 #{r:02X}{g:02X}{b:02X}"),
            changed: 1,
        }
    }

    pub(crate) fn approve(self) -> ApprovedParagraphBackground {
        ApprovedParagraphBackground(self)
    }
}

impl ApprovedParagraphBackground {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, caret: TextPosition, scope: NextStyleScope,
    ) -> Result<DocumentVersion, AgentEditError> {
        let Self(review) = self;
        if !Arc::ptr_eq(&review.owner, &editor.review_identity()) || version.document != review.version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if version != review.version {
            return Err(AgentEditError::StaleRevision);
        }
        if scope != review.scope || caret != review.caret {
            return Err(AgentEditError::ChangedContext);
        }
        editor.check_body_format_source(version, caret).map_err(document_error)?;
        let paragraph = caret.paragraph;
        if editor.paragraph_solid_background(version, paragraph).map_err(document_error)? != review.before {
            return Err(AgentEditError::ChangedContext);
        }
        let border = editor.paragraph_solid_border(version, paragraph).map_err(document_error)?;
        preflight_document(editor, version, review.format, |copy, old| {
            let edited = copy.set_paragraph_solid_background(old, paragraph, review.after).map_err(document_error)?;
            if copy.paragraph_solid_background(edited, paragraph).map_err(document_error)? != Some(review.after)
                || copy.paragraph_solid_border(edited, paragraph).map_err(document_error)? != border
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(edited)
        }, |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, old, after, reopened| {
            verify_copy(before, old, after, reopened)?;
            if before.paragraph_solid_background(old, paragraph).map_err(document_error)?
                != after.paragraph_solid_background(reopened, paragraph).map_err(document_error)?
                || before.paragraph_solid_border(old, paragraph).map_err(document_error)?
                    != after.paragraph_solid_border(reopened, paragraph).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        editor.set_paragraph_solid_background(version, paragraph, review.after).map_err(document_error)
    }
}
