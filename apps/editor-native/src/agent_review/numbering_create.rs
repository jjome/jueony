use super::{next_paragraph_style::NextStyleScope, *};
use jueony_editor_native::{BasicNumbering, BasicNumberingPattern, ParagraphNumbering};

pub(crate) struct NumberingCreateReview {
    owner: Arc<()>,
    version: DocumentVersion,
    caret: TextPosition,
    scope: NextStyleScope,
    numbering: BasicNumbering,
    format: DocumentFormat,
}

pub(crate) struct ApprovedNumberingCreate(NumberingCreateReview);

impl NumberingCreateReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, caret: TextPosition,
        scope: NextStyleScope, numbering: BasicNumbering, format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        if scope.0.is_none() {
            return Err(AgentEditError::ChangedContext);
        }
        if numbering.level >= 7 || numbering.start == 0
            || !editor.basic_numbering_is_supported(version, caret.paragraph).map_err(document_error)?
        {
            return Err(AgentEditError::OutsideScope);
        }
        editor.check_body_format_source(version, caret).map_err(document_error)?;
        verify_bound_source(editor, version)?;
        Ok(Self { owner: editor.review_identity(), version, caret, scope, numbering, format })
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let target = format!("구역 {} · 문단 {} · 리비전 {}",
            self.caret.paragraph.section + 1, self.caret.paragraph.index + 1, self.version.revision);
        let start = self.numbering.start;
        let example = match self.numbering.pattern {
            BasicNumberingPattern::Decimal => format!("{start}."),
            BasicNumberingPattern::Parenthesized => format!("({start})"),
            BasicNumberingPattern::ClosingParenthesis => format!("{start})"),
        };
        AgentReviewText {
            before: format!("{target}\n목록 없음"),
            after: format!("{target}\n새 번호 정의를 만들고 {} 수준으로 적용 · 시작 {example}", self.numbering.level + 1),
            changed: 1,
        }
    }

    pub(crate) fn approve(self) -> ApprovedNumberingCreate {
        ApprovedNumberingCreate(self)
    }
}

impl ApprovedNumberingCreate {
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
        let paragraph = caret.paragraph;
        let count = editor.paragraph_numbering_definition_count(version).map_err(document_error)?;
        let definition_id = count.checked_add(1).ok_or(AgentEditError::OutsideScope)?;
        let expected = Some(ParagraphNumbering { definition_id, level: review.numbering.level });
        let text = editor.paragraph(version, paragraph).map_err(document_error)?;
        let style = editor.paragraph_style(version, paragraph).map_err(document_error)?;
        let check = |copy: &Jueony, current, count, reference| {
            if copy.paragraph_numbering_definition_count(current) != Ok(count)
                || copy.paragraph_numbering(current, paragraph) != Ok(reference)
                || copy.paragraph(current, paragraph) != Ok(text)
                || copy.paragraph_style(current, paragraph) != Ok(style)
                || reference.is_some_and(|number: ParagraphNumbering| {
                    !copy.cloneable_basic_numberings(current).is_ok_and(|ids| ids.contains(&number.definition_id))
                })
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        };
        preflight_document(editor, version, review.format, |copy, before| {
            check(copy, before, count, None)?;
            let (version, id) = copy.create_basic_numbering(before, paragraph, review.numbering).map_err(document_error)?;
            if id != definition_id {
                return Err(AgentEditError::PreflightReadback);
            }
            check(copy, version, definition_id, expected)?;
            Ok(version)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, old, after, new| {
            verify_copy(before, old, after, new)?;
            let count = before.paragraph_numbering_definition_count(old).map_err(document_error)?;
            let reference = before.paragraph_numbering(old, paragraph).map_err(document_error)?;
            check(after, new, count, reference)
        })?;
        editor.create_basic_numbering(version, paragraph, review.numbering).map(|(version, _)| version).map_err(document_error)
    }
}

#[cfg(all(test, windows))]
#[test]
fn synthetic_a012_numbering_creation_requires_single_approval() {
    use crate::{document_tabs::DocumentTabId, model_session::{ModelSession, PendingDocumentEdit}};
    use jueony_editor_native::{Paragraph, ParagraphAlignment};

    let tab = |id| (DocumentTabId::new(id), None);
    let paragraph = Paragraph { section: 0, index: 0 };
    let neighbor = Paragraph { index: 1, ..paragraph };
    let caret = TextPosition { paragraph, byte: "한🙂".len() };
    let settings = BasicNumbering { pattern: BasicNumberingPattern::Parenthesized, level: 0, start: 23 };
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let at = TextPosition { byte: 0, ..caret };
    let text = seed.paste_body(blank, at, at, "한🙂글\n이웃 목록").unwrap().version;
    let text = seed.set_paragraph_alignment(text, paragraph, ParagraphAlignment::Center).unwrap();
    let (text, style) = seed.create_paragraph_style(text, 0, "이웃 문단 스타일").unwrap();
    let text = seed.set_paragraph_style(text, neighbor, style).unwrap();
    let (fixture, existing_id) = seed.create_basic_numbering(text, neighbor, settings).unwrap();
    let existing = Some(ParagraphNumbering { definition_id: existing_id, level: 0 });
    let scratch = tempfile::tempdir().unwrap();

    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = seed.encode_document(fixture, format).unwrap();
        let source = scratch.path().join(format!("source.{extension}"));
        std::fs::write(&source, &bytes).unwrap();
        let mut editor = open();
        let version = editor.open_file(source.clone()).unwrap();
        let baseline = editor.encode_document(version, format).unwrap();
        let prepared = |editor: &Jueony| NumberingCreateReview::prepare(editor, version, caret, tab(1), settings, format);
        let session = ModelSession::default();
        assert!(matches!(NumberingCreateReview::prepare(&editor, version, TextPosition { paragraph: neighbor, byte: 0 },
            tab(1), settings, format), Err(AgentEditError::OutsideScope)));
        let canceled = prepared(&editor).unwrap();
        assert!(canceled.comparison().after.contains("(23)"));
        let id = session.stage_review(PendingDocumentEdit::NumberingCreate(canceled)).unwrap();
        assert!(session.take_review(id).is_none());
        session.cancel_review();
        assert!(session.confirm_review(id).is_none());
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

        let review = prepared(&editor).unwrap();
        assert_eq!(review.approve().apply(&mut editor, version, caret, tab(2)), Err(AgentEditError::ChangedContext));
        let review = prepared(&editor).unwrap();
        assert_eq!(review.approve().apply(&mut editor, version, at, tab(1)), Err(AgentEditError::ChangedContext));
        let review = prepared(&editor).unwrap();
        let edited = editor.set_paragraph_alignment(version, paragraph, ParagraphAlignment::Right).unwrap();
        assert_eq!(review.approve().apply(&mut editor, edited, caret, tab(1)), Err(AgentEditError::StaleRevision));
        let version = editor.undo(edited).unwrap();

        let review = NumberingCreateReview::prepare(&editor, version, caret, tab(1), settings, format).unwrap();
        let id = session.stage_review(PendingDocumentEdit::NumberingCreate(review)).unwrap();
        assert!(session.take_review(id).is_none());
        session.confirm_review(id).unwrap().unwrap();
        let Some(PendingDocumentEdit::NumberingCreate(approved)) = session.take_review(id) else { panic!("numbering approval") };
        assert!(session.take_review(id).is_none());
        assert_eq!(editor.encode_document(version, format).unwrap(), baseline);
        let count = editor.paragraph_numbering_definition_count(version).unwrap();
        let next = approved.approve().apply(&mut editor, version, caret, tab(1)).unwrap();
        assert_eq!(next.revision, version.revision + 1);
        let copy = scratch.path().join(format!("copy.{extension}"));
        editor.save_new_file(next, copy.clone()).unwrap();
        let mut reopened = open();
        let saved = reopened.open_file(copy).unwrap();
        let definition_id = count + 1;
        assert_eq!(reopened.paragraph_numbering_definition_count(saved), Ok(definition_id));
        assert_eq!(reopened.paragraph_numbering(saved, paragraph), Ok(Some(ParagraphNumbering { definition_id, level: 0 })));
        assert!(reopened.cloneable_basic_numberings(saved).unwrap().contains(&definition_id));
        assert_eq!(reopened.paragraph_numbering(saved, neighbor), Ok(existing));
        assert_eq!(reopened.paragraph_style(saved, neighbor), Ok(style));
        assert_eq!(reopened.paragraph_alignment(saved, paragraph), Ok(ParagraphAlignment::Center));
        assert_eq!(reopened.paragraph(saved, paragraph), Ok("한🙂글"));
        assert_eq!(reopened.paragraph(saved, neighbor), Ok("이웃 목록"));
        let undone = editor.undo(next).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), baseline);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        println!("{format:?}: local approval, same-format number reference, and one Undo");
    }
}
