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
    /// `style_label` of the source style, its current next style (or `없음`) and the proposed
    /// next style, read at the reviewed version that `check` keeps.
    labels: [String; 3],
}

pub(crate) struct ApprovedNextStyle(NextStyleReview);

/// How the approval text and the structure list name a paragraph style.
fn style_label((id, name, _): &(u8, String, Option<u8>)) -> String {
    format!("{name} (#{id})")
}

/// The source, current next and proposed next style labels.
fn next_style_labels(links: &[(u8, String, Option<u8>)], source: u8, next: u8) -> Result<[String; 3], AgentEditError> {
    let source = unique_style_link(links, source)?;
    let next = unique_style_link(links, next)?;
    let previous = source.2.and_then(|id| links.iter().find(|row| row.0 == id));
    Ok([style_label(source), previous.map_or_else(|| "없음".into(), style_label), style_label(next)])
}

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
        let labels = next_style_labels(&links, source, next)?;
        let text_len = editor.paragraph(version, at.paragraph).map_err(document_error)?.len();
        let capture = AgentEditCapture::capture(editor, version, TextRange {
            paragraph: at.paragraph, bytes: 0..text_len,
        })?;
        let review = Self { editor: editor.review_identity(), version, at, capture, source, next, format, scope, labels };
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
        // The styles must still be uniquely named at the reviewed version.
        if next_style_labels(&style_links(editor, self.version)?, self.source, self.next)? != self.labels {
            return Err(AgentEditError::ChangedContext);
        }
        let usage = editor.paragraph_style_owners(self.version, self.source).map_or_else(
            |_| "현재 이 스타일을 사용하는 본문 문단 수를 확인할 수 없습니다.".to_owned(),
            |owners| format!("현재 이 스타일을 사용하는 본문 문단: {}개", owners.body.len()),
        );
        let text = self.structured(&usage);
        Ok(AgentReviewText { before: text.before, after: text.after, changed: 1 })
    }

    /// The previous and proposed next-Enter style of the source style, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        // The unit starts the text, so the usage line read from the editor does not move it.
        self.structured("").units
    }

    /// Writes the approval text and places its unit from the stored style labels.
    fn structured(&self, usage: &str) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let [source, previous, next] = &self.labels;
        let (before, after) = (format!("다음 스타일: {previous}"), format!("다음 스타일: {next}"));
        let unit = if previous == "없음" {
            StructureUnit::insert(StructureKind::Style, &format!("문단 스타일 {source} · 다음 Enter"), &after)
        } else {
            StructureUnit::replace(StructureKind::Style, &format!("문단 스타일 {source} · 다음 Enter"), &before, &after)
        };
        let mut text = ReviewTextBuilder::default();
        text.unit(unit)
            .both(&format!("문단 스타일 {source} · 이 정의를 쓰는 문단의 다음 Enter\n{usage}\n"))
            .sides(&before, &after);
        text.finish()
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
