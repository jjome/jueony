use super::*;
use crate::document_tabs::DocumentTabId;
use jueony_editor_native::workspaces::WorkspaceId;

pub(crate) type NextStyleScope = (Option<DocumentTabId>, Option<(Option<WorkspaceId>, u64)>);

pub(crate) struct NextStyleReview {
    editor: Arc<()>,
    version: DocumentVersion,
    at: TextPosition,
    capture: AgentEditCapture,
    source: u8,
    next: u8,
    format: DocumentFormat,
    scope: NextStyleScope,
}

pub(crate) struct ApprovedNextStyle(NextStyleReview);

pub(super) fn style_links(editor: &Jueony, version: DocumentVersion) -> Result<Vec<(u8, String, Option<u8>)>, AgentEditError> {
    editor.paragraph_style_declarations(version).map_err(document_error)?
        .into_iter().map(|(id, name)| {
            Ok((id, name, editor.next_paragraph_style(version, id).map_err(document_error)?))
        }).collect()
}

pub(super) fn unique_style_link(links: &[(u8, String, Option<u8>)], id: u8)
    -> Result<&(u8, String, Option<u8>), AgentEditError>
{
    let entry = links.iter().find(|entry| entry.0 == id).ok_or(AgentEditError::OutsideScope)?;
    if entry.1.trim().is_empty() || links.iter().filter(|other| other.1 == entry.1).count() != 1 {
        return Err(AgentEditError::OutsideScope);
    }
    Ok(entry)
}

impl NextStyleReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, at: TextPosition,
        source: u8, next: u8, format: DocumentFormat, scope: NextStyleScope,
    ) -> Result<Self, AgentEditError> {
        editor.check_body_format_source(version, at).map_err(document_error)?;
        if source == 0 || editor.paragraph_style(version, at.paragraph).map_err(document_error)? != source {
            return Err(AgentEditError::OutsideScope);
        }
        let links = style_links(editor, version)?;
        let current = unique_style_link(&links, source)?;
        unique_style_link(&links, next)?;
        if current.2 == Some(next) {
            return Err(AgentEditError::OutsideScope);
        }
        let text_len = editor.paragraph(version, at.paragraph).map_err(document_error)?.len();
        let capture = AgentEditCapture::capture(editor, version, TextRange {
            paragraph: at.paragraph, bytes: 0..text_len,
        })?;
        let review = Self { editor: editor.review_identity(), version, at, capture, source, next, format, scope };
        verify_bound_source(editor, version)?;
        Ok(review)
    }

    pub(crate) fn approve(self) -> ApprovedNextStyle {
        ApprovedNextStyle(self)
    }


    pub(crate) fn check(&self, editor: &Jueony, version: DocumentVersion, at: TextPosition, scope: NextStyleScope) -> Result<(), AgentEditError> {

        if !Arc::ptr_eq(&self.editor, &editor.review_identity()) || self.version.document != version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.version != version {
            return Err(AgentEditError::StaleRevision);
        }
        if self.scope != scope {
            return Err(AgentEditError::ChangedContext);
        }
        if self.at != at {
            return Err(AgentEditError::OutsideScope);
        }
        self.capture.validate_context(editor, version)?;
        verify_bound_source(editor, version)
    }

    pub(crate) fn comparison(&self, editor: &Jueony) -> Result<AgentReviewText, AgentEditError> {
        let links = style_links(editor, self.version)?;
        let source = unique_style_link(&links, self.source)?;
        let next = unique_style_link(&links, self.next)?;
        let previous = source.2.and_then(|id| links.iter().find(|row| row.0 == id));
        let prefix = format!("문단 스타일 {} (#{}) · 이 정의를 쓰는 문단의 다음 Enter", source.1, source.0);
        let usage = editor.paragraph_style_owners(self.version, self.source).map_or_else(
            |_| "현재 이 스타일을 사용하는 본문 문단 수를 확인할 수 없습니다.".to_owned(),
            |owners| format!("현재 이 스타일을 사용하는 본문 문단: {}개", owners.body.len()),
        );
        Ok(AgentReviewText {
            before: format!("{prefix}\n{usage}\n다음 스타일: {}", previous.map_or_else(|| "없음".into(), |row| format!("{} (#{})", row.1, row.0))),
            after: format!("{prefix}\n{usage}\n다음 스타일: {} (#{})", next.1, next.0),
            changed: 1,
        })
    }

    /// The next-Enter style of one paragraph style definition, by style number, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        use crate::review_structure::{StructureKind, StructureUnit};
        // The pane names the styles. The list keeps their numbers, which the pane shows as `(#n)`.
        let location = format!("(#{}) · 이 정의를 쓰는 문단의 다음 Enter", self.source);
        vec![StructureUnit::replace(StructureKind::Style, &location, "", &format!("다음 스타일 #{}", self.next))]
    }

    pub(crate) fn preflight(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), AgentEditError> {
        let mut expected = style_links(editor, version)?;
        expected.iter_mut().find(|entry| entry.0 == self.source)
            .ok_or(AgentEditError::OutsideScope)?.2 = Some(self.next);
        preflight_document(editor, version, self.format,
            |copy, before| {
                let after = copy.set_next_paragraph_style(before, self.source, self.next).map_err(document_error)?;
                verify_copy(editor, version, copy, after)?;
                if after == before || style_links(copy, after)? != expected {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(after)
            },
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, version, after, reopened| {
                verify_copy(before, version, after, reopened)?;
                if style_links(before, version)? != style_links(after, reopened)? {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        )
    }
}


impl ApprovedNextStyle {
    pub(crate) fn apply(self, editor: &mut Jueony, version: DocumentVersion, at: TextPosition, scope: NextStyleScope)
        -> Result<DocumentVersion, AgentEditError>
    {
        let review = self.0;
        review.check(editor, version, at, scope)?;
        review.preflight(editor, version)?;
        editor.set_next_paragraph_style(version, review.source, review.next).map_err(document_error)
    }
}
