use std::sync::Arc;

use jueony_editor_native::{DocumentFormat, DocumentVersion, Jueony, ParagraphTabs, TextPosition};

use super::{
    AgentEditError, AgentReviewText, document_error, next_paragraph_style::NextStyleScope,
    preflight_document, verify_bound_source, verify_copy,
};

pub(crate) struct ParagraphTabsReview {
    owner: Arc<()>,
    version: DocumentVersion,
    caret: TextPosition,
    scope: NextStyleScope,
    format: DocumentFormat,
    before: ParagraphTabs,
    after: ParagraphTabs,
}

pub(crate) struct ApprovedParagraphTabs(ParagraphTabsReview);

impl ParagraphTabsReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, caret: TextPosition, scope: NextStyleScope,
        format: DocumentFormat, after: ParagraphTabs,
    ) -> Result<Self, AgentEditError> {
        if scope.0.is_none() {
            return Err(AgentEditError::ChangedContext);
        }
        editor.check_body_format_source(version, caret).map_err(document_error)?;
        let before = editor.paragraph_tabs(version, caret.paragraph).map_err(document_error)?;
        if before == after {
            return Err(AgentEditError::InvalidRange);
        }
        verify_bound_source(editor, version)?;
        Ok(Self { owner: editor.review_identity(), version, caret, scope, format, before, after })
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// Each tab setting of one body paragraph that changes, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text and places a unit at the line of each changed setting.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let paragraph = self.caret.paragraph;
        let location = format!("구역 {} · 문단 {}", paragraph.section + 1, paragraph.index + 1);
        let (old, new) = (&self.before, &self.after);
        let mut text = ReviewTextBuilder::default();
        text.both(&format!("{location} · 리비전 {}\n", self.version.revision));
        let flag = |name: &str, enabled: bool| format!("{name} {}", if enabled { "켬" } else { "끔" });
        for (name, before, after) in [("자동 왼쪽 탭", old.auto_left, new.auto_left), ("자동 오른쪽 탭", old.auto_right, new.auto_right)] {
            if before != after {
                text.unit(StructureUnit::replace(StructureKind::Paragraph, &location, &flag(name, before), &flag(name, after)));
            }
        }
        let automatic = |tabs: &ParagraphTabs| format!("자동 왼쪽 {} · 자동 오른쪽 {}",
            u8::from(tabs.auto_left), u8::from(tabs.auto_right));
        text.sides(&automatic(old), &automatic(new));
        if old.stops != new.stops {
            let listed = |tabs: &ParagraphTabs| match tabs.stops.len() {
                0 => "사용자 탭 없음".to_owned(),
                _ => tabs.stops.iter()
                    .map(|stop| format!("{} HWPUNIT · 정렬 {} · 채움 {}", stop.position, stop.alignment, stop.leader))
                    .collect::<Vec<_>>().join("\n"),
            };
            let summary = |tabs: &ParagraphTabs| match tabs.stops.len() {
                0 => "사용자 탭 없음".to_owned(),
                count => format!("사용자 탭 {count}개 · {}", tabs.stops.iter()
                    .map(|stop| stop.position.to_string()).collect::<Vec<_>>().join(", ")),
            };
            text.both("\n")
                .unit(StructureUnit::replace(StructureKind::Paragraph, &location, &summary(old), &summary(new)))
                .sides(&listed(old), &listed(new));
        }
        text.finish()
    }

    pub(crate) fn approve(self) -> ApprovedParagraphTabs {
        ApprovedParagraphTabs(self)
    }
    pub(crate) fn check(
        &self, editor: &Jueony, version: DocumentVersion, caret: TextPosition, scope: NextStyleScope,
    ) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) || version.document != self.version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if version != self.version {
            return Err(AgentEditError::StaleRevision);
        }
        if scope != self.scope || caret != self.caret {
            return Err(AgentEditError::ChangedContext);
        }
        editor.check_body_format_source(version, caret).map_err(document_error)?;
        if editor.paragraph_tabs(version, caret.paragraph).map_err(document_error)? != self.before {
            return Err(AgentEditError::ChangedContext);
        }
        verify_bound_source(editor, version)
    }
}

impl ApprovedParagraphTabs {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, caret: TextPosition, scope: NextStyleScope,
    ) -> Result<DocumentVersion, AgentEditError> {
        let Self(review) = self;
        review.check(editor, version, caret, scope)?;
        let paragraph = caret.paragraph;
        preflight_document(editor, version, review.format, |copy, old| {
            copy.set_paragraph_tabs(old, paragraph, review.after.clone()).map_err(document_error)
        }, |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, old, after, reopened| {
            verify_copy(before, old, after, reopened)?;
            if before.paragraph_tabs(old, paragraph).map_err(document_error)?
                != after.paragraph_tabs(reopened, paragraph).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        editor.set_paragraph_tabs(version, paragraph, review.after).map_err(document_error)
    }
}
