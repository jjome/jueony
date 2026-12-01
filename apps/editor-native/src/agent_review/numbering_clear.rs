use super::{next_paragraph_style::NextStyleScope, *};
use jueony_editor_native::ParagraphNumbering;

pub(crate) struct NumberingClearReview {
    owner: Arc<()>,
    version: DocumentVersion,
    caret: TextPosition,
    scope: NextStyleScope,
    numbering: ParagraphNumbering,
    format: DocumentFormat,
}

pub(crate) struct ApprovedNumberingClear(NumberingClearReview);

impl NumberingClearReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, caret: TextPosition,
        scope: NextStyleScope, format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        if scope.0.is_none() {
            return Err(AgentEditError::ChangedContext);
        }
        editor.check_body_format_source(version, caret).map_err(document_error)?;
        let numbering = editor.paragraph_numbering(version, caret.paragraph)
            .map_err(document_error)?.ok_or(AgentEditError::OutsideScope)?;
        if !editor.cloneable_basic_numberings(version).map_err(document_error)?
            .contains(&numbering.definition_id)
        {
            return Err(AgentEditError::OutsideScope);
        }
        verify_bound_source(editor, version)?;
        Ok(Self { owner: editor.review_identity(), version, caret, scope, numbering, format })
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The paragraph number removed from one body paragraph, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text and places its unit from the same values.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let paragraph = self.caret.paragraph;
        let location = format!("구역 {} · 문단 {}", paragraph.section + 1, paragraph.index + 1);
        let numbering = format!("문단 번호 · 정의 ID {} · 수준 {}", self.numbering.definition_id, self.numbering.level + 1);
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::delete(StructureKind::List, &location, &numbering))
            .both(&format!("{location} · 리비전 {}\n", self.version.revision))
            .sides(&numbering, "이 문단의 번호만 해제");
        text.finish()
    }

    pub(crate) fn approve(self) -> ApprovedNumberingClear {
        ApprovedNumberingClear(self)
    }
}

impl ApprovedNumberingClear {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, caret: TextPosition, scope: NextStyleScope,
    ) -> Result<DocumentVersion, AgentEditError> {
        let review = self.0;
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
        let text = editor.paragraph(version, paragraph).map_err(document_error)?;
        let style = editor.paragraph_style(version, paragraph).map_err(document_error)?;
        let alignment = editor.paragraph_alignment(version, paragraph).map_err(document_error)?;
        let count = editor.paragraph_numbering_definition_count(version).map_err(document_error)?;
        let definitions = editor.cloneable_basic_numberings(version).map_err(document_error)?;
        let verify = |copy: &Jueony, current, numbering| {
            if copy.paragraph_numbering(current, paragraph) != Ok(numbering)
                || copy.paragraph(current, paragraph) != Ok(text)
                || copy.paragraph_style(current, paragraph) != Ok(style)
                || copy.paragraph_alignment(current, paragraph) != Ok(alignment)
                || copy.paragraph_numbering_definition_count(current) != Ok(count)
                || !copy.cloneable_basic_numberings(current).is_ok_and(|ids| ids == definitions)
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        };
        verify(editor, version, Some(review.numbering))?;
        preflight_document(editor, version, review.format, |copy, before| {
            verify(copy, before, Some(review.numbering))?;
            let after = copy.set_paragraph_numbering(before, paragraph, None).map_err(document_error)?;
            verify(copy, after, None)?;
            Ok(after)
        }, |copy, current, path| {
            copy.save_new_file(current, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, old, after, new| {
            verify_copy(before, old, after, new)?;
            verify(after, new, before.paragraph_numbering(old, paragraph).map_err(document_error)?)
        })?;
        editor.set_paragraph_numbering(version, paragraph, None).map_err(document_error)
    }
}

#[cfg(all(test, windows))]
#[test]
fn synthetic_a015_numbering_clear_requires_single_approval() {
    use crate::{document_tabs::DocumentTabId, model_session::{ModelSession, PendingDocumentEdit}};
    use jueony_editor_native::{BasicNumbering, BasicNumberingPattern, Paragraph, ParagraphAlignment};

    let target = Paragraph { section: 0, index: 0 };
    let neighbor = Paragraph { index: 1, ..target };
    let plain = Paragraph { index: 2, ..target };
    let start = TextPosition { paragraph: target, byte: 0 };
    let caret = TextPosition { byte: "한🙂".len(), ..start };
    let scope = (DocumentTabId::new(1), None);

    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let version = seed.paste_body(blank, start, start, "한🙂글\n이웃 번호\n일반 문단").unwrap().version;
    let version = seed.set_paragraph_alignment(version, target, ParagraphAlignment::Center).unwrap();
    let plan = BasicNumbering { pattern: BasicNumberingPattern::Parenthesized, level: 0, start: 23 };
    let (version, definition_id) = seed.create_basic_numbering(version, target, plan).unwrap();
    let numbering = Some(ParagraphNumbering { definition_id, level: 0 });
    let version = seed.set_paragraph_numbering(version, neighbor, numbering).unwrap();
    let scratch = tempfile::tempdir().unwrap();

    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let source = scratch.path().join(format!("source.{extension}"));
        let bytes = seed.encode_document(version, format).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        let mut editor = open();
        let current = editor.open_file(source.clone()).unwrap();
        let baseline = editor.encode_document(current, format).unwrap();
        let count = editor.paragraph_numbering_definition_count(current).unwrap();
        let prepare = |editor: &Jueony, current|
            NumberingClearReview::prepare(editor, current, caret, scope, format);
        let session = ModelSession::default();

        assert!(matches!(NumberingClearReview::prepare(&editor, current,
            TextPosition { paragraph: plain, byte: 0 }, scope, format),
            Err(AgentEditError::OutsideScope)));
        let review = prepare(&editor, current).unwrap();
        assert!(review.comparison().before.contains(&format!("정의 ID {definition_id}")));
        let id = session.stage_review(PendingDocumentEdit::NumberingClear(review)).unwrap();
        assert!(session.take_review(id).is_none());
        session.cancel_review();
        assert!(session.confirm_review(id).is_none());
        assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable));

        let review = prepare(&editor, current).unwrap();
        assert_eq!(review.approve().apply(&mut editor, current, caret, (DocumentTabId::new(2), None)),
            Err(AgentEditError::ChangedContext));
        let review = prepare(&editor, current).unwrap();
        assert_eq!(review.approve().apply(&mut editor, current, start, scope),
            Err(AgentEditError::ChangedContext));
        assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable));

        let review = prepare(&editor, current).unwrap();
        let changed = editor.set_paragraph_alignment(current, target, ParagraphAlignment::Right).unwrap();
        assert_eq!(review.approve().apply(&mut editor, changed, caret, scope),
            Err(AgentEditError::StaleRevision));
        let current = editor.undo(changed).unwrap();
        assert_eq!(editor.encode_document(current, format).unwrap(), baseline);

        let id = session.stage_review(PendingDocumentEdit::NumberingClear(prepare(&editor, current).unwrap())).unwrap();
        session.confirm_review(id).unwrap().unwrap();
        let Some(PendingDocumentEdit::NumberingClear(review)) = session.take_review(id) else {
            panic!("missing confirmed numbering removal");
        };
        assert!(session.take_review(id).is_none());
        let next = review.approve().apply(&mut editor, current, caret, scope).unwrap();
        assert_eq!(next.revision, current.revision + 1);

        let copy = scratch.path().join(format!("copy.{extension}"));
        editor.save_new_file(next, copy.clone()).unwrap();
        let mut reopened = open();
        let saved = reopened.open_file(copy).unwrap();
        assert_eq!(reopened.paragraph_numbering(saved, target), Ok(None));
        assert_eq!(reopened.paragraph_numbering(saved, neighbor), Ok(numbering));
        assert_eq!(reopened.paragraph_numbering_definition_count(saved), Ok(count));
        assert!(reopened.cloneable_basic_numberings(saved).unwrap().contains(&definition_id));
        assert_eq!(reopened.paragraph_alignment(saved, target), Ok(ParagraphAlignment::Center));
        assert_eq!(reopened.paragraph(saved, target), Ok("한🙂글"));
        assert_eq!(reopened.paragraph(saved, neighbor), Ok("이웃 번호"));
        assert_eq!(reopened.paragraph(saved, plain), Ok("일반 문단"));
        let undone = editor.undo(next).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), baseline);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        println!("{format:?}: local numbering removal, intact shared definition, and one Undo");
    }
}
