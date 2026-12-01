use std::sync::Arc;

use jueony_editor_native::{DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph, TextPosition};

use super::{
    AgentEditError, AgentReviewText, document_error, next_paragraph_style::NextStyleScope,
    preflight_document, verify_bound_source, verify_copy,
};

#[derive(Clone, Copy)]
pub(crate) enum ParagraphDecoration {
    Background,
    Border,
}

impl ParagraphDecoration {
    pub(crate) fn read(self, editor: &Jueony, version: DocumentVersion, paragraph: Paragraph)
        -> Result<Option<[u8; 3]>, DocumentError>
    {
        match self {
            Self::Background => editor.paragraph_solid_background(version, paragraph),
            Self::Border => editor.paragraph_solid_border(version, paragraph),
        }
    }

    /// Sets the colour, or removes the decoration when `color` is `None`.
    fn write(self, editor: &mut Jueony, version: DocumentVersion, paragraph: Paragraph, color: Option<[u8; 3]>)
        -> Result<DocumentVersion, DocumentError>
    {
        match (self, color) {
            (Self::Background, Some(color)) => editor.set_paragraph_solid_background(version, paragraph, color),
            (Self::Border, Some(color)) => editor.set_paragraph_solid_border(version, paragraph, color),
            (Self::Background, None) => editor.clear_paragraph_solid_background(version, paragraph),
            (Self::Border, None) => editor.clear_paragraph_solid_border(version, paragraph),
        }
    }

    pub(crate) fn other(self) -> Self {
        match self {
            Self::Background => Self::Border,
            Self::Border => Self::Background,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Background => "배경",
            Self::Border => "실선 테두리",
        }
    }
}

pub(crate) struct ParagraphDecorationReview {
    owner: Arc<()>,
    version: DocumentVersion,
    caret: TextPosition,
    scope: NextStyleScope,
    format: DocumentFormat,
    kind: ParagraphDecoration,
    before: Option<[u8; 3]>,
    /// The new colour, or `None` to remove the decoration (A016).
    after: Option<[u8; 3]>,
}

pub(crate) struct ApprovedParagraphDecoration(ParagraphDecorationReview);

impl ParagraphDecorationReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, caret: TextPosition, scope: NextStyleScope,
        format: DocumentFormat, kind: ParagraphDecoration, after: [u8; 3],
    ) -> Result<Self, AgentEditError> {
        Self::prepare_value(editor, version, caret, scope, format, kind, Some(after))
    }

    /// Proposes removing the background or the border. A paragraph without it is refused.
    pub(crate) fn prepare_clear(
        editor: &Jueony, version: DocumentVersion, caret: TextPosition, scope: NextStyleScope,
        format: DocumentFormat, kind: ParagraphDecoration,
    ) -> Result<Self, AgentEditError> {
        Self::prepare_value(editor, version, caret, scope, format, kind, None)
    }

    fn prepare_value(
        editor: &Jueony, version: DocumentVersion, caret: TextPosition, scope: NextStyleScope,
        format: DocumentFormat, kind: ParagraphDecoration, after: Option<[u8; 3]>,
    ) -> Result<Self, AgentEditError> {
        if scope.0.is_none() {
            return Err(AgentEditError::ChangedContext);
        }
        editor.check_body_format_source(version, caret).map_err(document_error)?;
        let before = kind.read(editor, version, caret.paragraph).map_err(document_error)?;
        if before == after {
            return Err(AgentEditError::InvalidRange);
        }
        verify_bound_source(editor, version)?;
        Ok(Self { owner: editor.review_identity(), version, caret, scope, format, kind, before, after })
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The background or border colour of one body paragraph, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text and places its unit from the same values.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let paragraph = self.caret.paragraph;
        let location = format!("구역 {} · 문단 {}", paragraph.section + 1, paragraph.index + 1);
        let label = self.kind.label();
        let value = |color: Option<[u8; 3]>| color.map_or_else(|| "없음".to_owned(), |[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"));
        let before = format!("문단 {label} {}", value(self.before));
        let after = format!("문단 {label} {}", value(self.after));
        let unit = match (self.before, self.after) {
            (Some(_), Some(_)) => StructureUnit::replace(StructureKind::Paragraph, &location, &before, &after),
            (None, _) => StructureUnit::insert(StructureKind::Paragraph, &location, &after),
            (Some(_), None) => StructureUnit::delete(StructureKind::Paragraph, &location, &before),
        };
        let mut text = ReviewTextBuilder::default();
        text.unit(unit).both(&format!("{location} · 리비전 {}\n", self.version.revision)).sides(&before, &after);
        text.finish()
    }

    pub(crate) fn approve(self) -> ApprovedParagraphDecoration {
        ApprovedParagraphDecoration(self)
    }

    pub(crate) fn check(
        &self, editor: &Jueony, version: DocumentVersion, caret: TextPosition, scope: NextStyleScope,
    ) -> Result<(), AgentEditError> {
        let review = self;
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
        let kind = review.kind;
        if kind.read(editor, version, paragraph).map_err(document_error)? != review.before {
            return Err(AgentEditError::ChangedContext);
        }
        verify_bound_source(editor, version)
    }
}

impl ApprovedParagraphDecoration {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, caret: TextPosition, scope: NextStyleScope,
    ) -> Result<DocumentVersion, AgentEditError> {
        let Self(review) = self;
        review.check(editor, version, caret, scope)?;
        let paragraph = caret.paragraph;
        let kind = review.kind;
        let other = kind.other();
        let preserved = other.read(editor, version, paragraph).map_err(document_error)?;
        preflight_document(editor, version, review.format, |copy, old| {
            let edited = kind.write(copy, old, paragraph, review.after).map_err(document_error)?;
            if kind.read(copy, edited, paragraph).map_err(document_error)? != review.after
                || other.read(copy, edited, paragraph).map_err(document_error)? != preserved
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(edited)
        }, |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, old, after, reopened| {
            verify_copy(before, old, after, reopened)?;
            if kind.read(before, old, paragraph).map_err(document_error)?
                != kind.read(after, reopened, paragraph).map_err(document_error)?
                || other.read(before, old, paragraph).map_err(document_error)?
                    != other.read(after, reopened, paragraph).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        kind.write(editor, version, paragraph, review.after).map_err(document_error)
    }
}
