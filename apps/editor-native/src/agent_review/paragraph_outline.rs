use super::next_paragraph_style::{NextStyleScope, style_links, unique_style_link};
use super::*;
use jueony_editor_native::ParagraphOutline;

pub(crate) struct OutlineReview {
    owner: Arc<()>,
    version: DocumentVersion,
    at: TextPosition,
    scope: NextStyleScope,
    capture: AgentEditCapture,
    outline: ParagraphOutline,
    level: Option<u8>,
    style: u8,
    name: String,
    format: DocumentFormat,
}

pub(crate) struct ApprovedOutline(OutlineReview);

impl OutlineReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, at: TextPosition, definition: u16,
        level: Option<u8>, format: DocumentFormat, scope: NextStyleScope,
    ) -> Result<Self, AgentEditError> {
        if !matches!(scope.1, Some((Some(_), _))) {
            return Err(AgentEditError::ChangedContext);
        }
        editor.check_body_format_source(version, at).map_err(document_error)?;
        let text = editor.paragraph(version, at.paragraph).map_err(document_error)?;
        let outline = editor.paragraph_outline(version, at.paragraph).map_err(document_error)?;
        // A numbered or bulleted paragraph reads as having no outline level, but a level cannot
        // be set on it, so no review is offered.
        if outline.level.is_none()
            && (editor.paragraph_numbering(version, at.paragraph).map_err(document_error)?.is_some()
                || editor.paragraph_bullet(version, at.paragraph).map_err(document_error)?.is_some())
        {
            return Err(AgentEditError::OutsideScope);
        }
        if text.trim().is_empty() || definition == 0 || definition != outline.definition_id
            || level.is_some() == outline.level.is_some()
            || level.is_some_and(|target| !outline.supports_level(target))
        {
            return Err(AgentEditError::OutsideScope);
        }
        let style = editor.paragraph_style(version, at.paragraph).map_err(document_error)?;
        let name = unique_style_link(&style_links(editor, version)?, style)?.1.clone();
        let capture = AgentEditCapture::capture(editor, version, TextRange {
            paragraph: at.paragraph, bytes: 0..text.len(),
        })?;
        verify_bound_source(editor, version)?;
        Ok(Self { owner: editor.review_identity(), version, at, scope, capture, outline,
            level, style, name, format })
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The outline level of one body paragraph, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text and places its unit from the same values.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureOperation, StructureUnit};
        let heading = format!("업무 {:?} · 문서 {:?} · 구역 {} 문단 {} · 스타일 [{}] {} · 개요 정의 {} · 리비전 {}",
            self.scope.1.and_then(|(id, _)| id).map(|id| id.get()), self.version.document,
            self.at.paragraph.section + 1, self.at.paragraph.index + 1, self.style, self.name,
            self.outline.definition_id, self.version.revision);
        let label = |level: Option<u8>| level.map_or_else(|| "해제".into(), |level| format!("{} 수준", level + 1));
        let (old, new) = (label(self.outline.level), label(self.level));
        let operation = match (self.outline.level, self.level) {
            (None, Some(_)) => StructureOperation::Insert,
            (Some(_), None) => StructureOperation::Delete,
            _ => StructureOperation::Replace,
        };
        let location = format!("구역 {} 문단 {} · 개요", self.at.paragraph.section + 1, self.at.paragraph.index + 1);
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::new(StructureKind::List, operation, &location, &old, &new))
            .both(&heading).both("\n").sides(&old, &new);
        text.finish()
    }

    pub(crate) fn approve(self) -> ApprovedOutline { ApprovedOutline(self) }

    pub(crate) fn preflight(&self, editor: &Jueony) -> Result<(), AgentEditError> {
        let paragraph = self.at.paragraph;
        let check = |before: &Jueony, old, after: &Jueony, new| -> Result<(), AgentEditError> {
            if style_links(before, old)? != style_links(after, new)?
                || before.paragraph(old, paragraph).map_err(document_error)?
                    != after.paragraph(new, paragraph).map_err(document_error)?
                || before.paragraph_style(old, paragraph).map_err(document_error)?
                    != after.paragraph_style(new, paragraph).map_err(document_error)?
                || before.paragraph_numbering_definition_count(old).map_err(document_error)?
                    != after.paragraph_numbering_definition_count(new).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        };
        preflight_document(editor, self.version, self.format, |copy, before| {
            let after = copy.set_paragraph_outline(before, paragraph, self.level).map_err(document_error)?;
            let resolved = copy.paragraph_outline(after, paragraph).map_err(document_error)?;
            if after == before || resolved.definition_id != self.outline.definition_id || resolved.level != self.level
                || (0..7).any(|level| resolved.supports_level(level) != self.outline.supports_level(level))
            {
                return Err(AgentEditError::PreflightReadback);
            }
            check(editor, self.version, copy, after)?;
            Ok(after)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, old, after, new| {
            verify_copy(before, old, after, new)?;
            check(before, old, after, new)?;
            if before.paragraph_outline(old, paragraph).map_err(document_error)?
                != after.paragraph_outline(new, paragraph).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })
    }
}

#[cfg(test)]
#[test]
fn synthetic_a011_outline_approval_roundtrips_and_preserves_other_section() {
    use jueony_editor_native::{Paragraph, ParagraphNumbering, workspaces::{WorkspaceCommand, WorkspaceStore}};

    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let body = Paragraph { section: 0, index: 0 };
    let numbered = Paragraph { section: 0, index: 1 };
    let at = TextPosition { paragraph: body, byte: 0 };
    let content = seed.paste_body(blank, at, at, "개요🙂\n일반 번호이웃 구역").unwrap().version;
    let split = seed.insert_section_break(content, TextPosition { paragraph: numbered, byte: "일반 번호".len() }).unwrap();
    let remote = split.caret.paragraph;
    let (version, style) = seed.create_paragraph_style(split.version, 0, "이웃 스타일").unwrap();
    let version = seed.set_paragraph_style(version, remote, style).unwrap();
    let numbering = Some(ParagraphNumbering { definition_id: 1, level: 0 });
    let version = seed.set_paragraph_numbering(version, numbered, numbering).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        let scope = (None, Some((store.state().active_workspace(), store.state().revision())));
        let bytes = seed.encode_document(version, format).unwrap();
        let mut editor = open();
        let original = editor.open_document(&bytes).unwrap();
        let definition = editor.paragraph_outline(original, body).unwrap().definition_id;
        let review = |editor: &Jueony, version, level| OutlineReview::prepare(editor, version, at, definition, level, format, scope).unwrap();
        assert!(OutlineReview::prepare(&editor, original, at, 0, Some(1), format, scope).is_err());
        assert!(OutlineReview::prepare(&editor, original, TextPosition { paragraph: numbered, byte: 0 },
            definition, Some(1), format, scope).is_err());
        let stale = review(&editor, original, Some(1)).approve();
        assert_eq!(review(&editor, original, Some(1)).approve().apply(&mut editor, original, at, (None, None)),
            Err(AgentEditError::ChangedContext));
        let proposal = review(&editor, original, Some(1));
        assert!(proposal.comparison().after.contains("2 수준"));
        let applied = proposal.approve().apply(&mut editor, original, at, scope).unwrap();
        assert_eq!(applied.revision, original.revision + 1);
        assert_eq!(stale.apply(&mut editor, applied, at, scope), Err(AgentEditError::StaleRevision));
        assert_eq!(editor.paragraph_outline(applied, body).unwrap().level, Some(1));
        let cleared = review(&editor, applied, None).approve().apply(&mut editor, applied, at, scope).unwrap();
        assert_eq!(cleared.revision, applied.revision + 1);
        assert_eq!(editor.paragraph_outline(cleared, body).unwrap().level, None);
        let undone = editor.undo(cleared).unwrap();
        assert_eq!(editor.paragraph_outline(undone, body).unwrap().level, Some(1));
        let undone = editor.undo(undone).unwrap();
        assert_eq!(editor.paragraph_outline(undone, body).unwrap().level, None);
        assert_eq!(editor.paragraph_numbering(undone, numbered), Ok(numbering));
        assert_eq!(editor.paragraph(undone, body), Ok("개요🙂"));
        assert_eq!(editor.paragraph(undone, remote), Ok("이웃 구역"));
        assert_eq!(editor.paragraph_style(undone, remote), Ok(style));
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let blank = editor.create_document().unwrap();
        assert!(OutlineReview::prepare(&editor, blank, at, definition, Some(1), format, scope).is_err());
    }
}

impl OutlineReview {
    pub(crate) fn check(&self, editor: &Jueony, version: DocumentVersion, at: TextPosition, scope: NextStyleScope)
        -> Result<(), AgentEditError>
    {
        let review = self;
        if !Arc::ptr_eq(&review.owner, &editor.review_identity()) || version.document != review.version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if version != review.version { return Err(AgentEditError::StaleRevision); }
        if scope != review.scope { return Err(AgentEditError::ChangedContext); }
        if at != review.at { return Err(AgentEditError::OutsideScope); }
        review.capture.validate_context(editor, version)?;
        verify_bound_source(editor, version)
    }
}

impl ApprovedOutline {
    pub(crate) fn apply(self, editor: &mut Jueony, version: DocumentVersion, at: TextPosition, scope: NextStyleScope)
        -> Result<DocumentVersion, AgentEditError>
    {
        let review = self.0;
        review.check(editor, version, at, scope)?;
        review.preflight(editor)?;
        editor.set_paragraph_outline(version, at.paragraph, review.level).map_err(document_error)
    }
}
