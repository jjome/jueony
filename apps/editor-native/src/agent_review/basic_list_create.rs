use super::{next_paragraph_style::NextStyleScope, *};
use jueony_editor_native::{BasicNumbering, BasicNumberingPattern, Paragraph, ParagraphNumbering};

#[derive(Clone, Copy)]
pub(crate) enum BasicListCreation {
    Numbering(BasicNumbering),
    Bullet(char),
}

#[derive(PartialEq, Eq)]
enum BasicListState {
    Numbering(u16, Option<ParagraphNumbering>),
    Bullet(Vec<(u16, char)>, Option<u16>),
}

impl BasicListCreation {
    fn supported(self, editor: &Jueony, version: DocumentVersion, paragraph: Paragraph) -> Result<bool, AgentEditError> {
        match self {
            Self::Numbering(plan) => Ok(plan.level < 7 && plan.start != 0
                && editor.basic_numbering_is_supported(version, paragraph).map_err(document_error)?),
            Self::Bullet(character) => Ok(editor.new_basic_bullet_characters(version, paragraph)
                .map_err(document_error)?.contains(&character)),
        }
    }

    fn state(self, editor: &Jueony, version: DocumentVersion, paragraph: Paragraph) -> Result<BasicListState, AgentEditError> {
        Ok(match self {
            Self::Numbering(_) => {
                let reference = editor.paragraph_numbering(version, paragraph).map_err(document_error)?;
                if reference.is_some_and(|number| !editor.cloneable_basic_numberings(version)
                    .is_ok_and(|ids| ids.contains(&number.definition_id)))
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                BasicListState::Numbering(editor.paragraph_numbering_definition_count(version).map_err(document_error)?, reference)
            }
            Self::Bullet(_) => BasicListState::Bullet(
                editor.paragraph_bullet_declarations(version).map_err(document_error)?,
                editor.paragraph_bullet(version, paragraph).map_err(document_error)?,
            ),
        })
    }

    fn expected_state(self, before: BasicListState, id: u16) -> Result<BasicListState, AgentEditError> {
        match (self, before) {
            (Self::Numbering(plan), BasicListState::Numbering(count, None)) if count.checked_add(1) == Some(id) =>
                Ok(BasicListState::Numbering(id, Some(ParagraphNumbering { definition_id: id, level: plan.level }))),
            (Self::Bullet(character), BasicListState::Bullet(mut definitions, None))
                if id != 0 && definitions.last().is_none_or(|&(last, _)| last < id) =>
            {
                definitions.push((id, character));
                Ok(BasicListState::Bullet(definitions, Some(id)))
            }
            _ => Err(AgentEditError::PreflightReadback),
        }
    }

    fn edit(self, editor: &mut Jueony, version: DocumentVersion, paragraph: Paragraph)
        -> Result<(DocumentVersion, u16), AgentEditError>
    {
        match self {
            Self::Numbering(plan) => editor.create_basic_numbering(version, paragraph, plan),
            Self::Bullet(character) => editor.create_basic_bullet(version, paragraph, character),
        }.map_err(document_error)
    }

    fn description(self) -> String {
        match self {
            Self::Numbering(plan) => {
                let start = plan.start;
                let example = match plan.pattern {
                    BasicNumberingPattern::Decimal => format!("{start}."),
                    BasicNumberingPattern::Parenthesized => format!("({start})"),
                    BasicNumberingPattern::ClosingParenthesis => format!("{start})"),
                };
                format!("새 번호 정의를 만들고 {} 수준으로 적용 · 시작 {example}", plan.level + 1)
            }
            Self::Bullet(character) => format!("새 글머리표 정의 ‘{character}’를 만들고 현재 문단에 적용"),
        }
    }
}

pub(crate) struct BasicListCreateReview {
    owner: Arc<()>,
    version: DocumentVersion,
    caret: TextPosition,
    scope: NextStyleScope,
    list: BasicListCreation,
    format: DocumentFormat,
}

pub(crate) struct ApprovedBasicListCreate(BasicListCreateReview);

impl BasicListCreateReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, caret: TextPosition,
        scope: NextStyleScope, list: BasicListCreation, format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        if scope.0.is_none() {
            return Err(AgentEditError::ChangedContext);
        }
        if !list.supported(editor, version, caret.paragraph)? {
            return Err(AgentEditError::OutsideScope);
        }
        editor.check_body_format_source(version, caret).map_err(document_error)?;
        verify_bound_source(editor, version)?;
        Ok(Self { owner: editor.review_identity(), version, caret, scope, list, format })
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let target = format!("구역 {} · 문단 {} · 리비전 {}",
            self.caret.paragraph.section + 1, self.caret.paragraph.index + 1, self.version.revision);
        AgentReviewText {
            before: format!("{target}\n목록 없음"),
            after: format!("{target}\n{}", self.list.description()),
            changed: 1,
        }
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
        if !review.list.supported(editor, version, caret.paragraph)? {
            return Err(AgentEditError::OutsideScope);
        }
        verify_bound_source(editor, version)
    }

    pub(crate) fn approve(self) -> ApprovedBasicListCreate {
        ApprovedBasicListCreate(self)
    }
}

impl ApprovedBasicListCreate {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, caret: TextPosition, scope: NextStyleScope,
    ) -> Result<DocumentVersion, AgentEditError> {
        let review = self.0;
        review.check(editor, version, caret, scope)?;
        let paragraph = caret.paragraph;
        let list = review.list;
        let text = editor.paragraph(version, paragraph).map_err(document_error)?;
        let style = editor.paragraph_style(version, paragraph).map_err(document_error)?;
        let verify = |copy: &Jueony, current, expected| {
            if list.state(copy, current, paragraph)? != expected
                || copy.paragraph(current, paragraph) != Ok(text)
                || copy.paragraph_style(current, paragraph) != Ok(style)
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        };
        let check = |before: &Jueony, old, after: &Jueony, new| {
            verify_copy(before, old, after, new)?;
            verify(after, new, list.state(before, old, paragraph)?)
        };
        preflight_document(editor, version, review.format, |copy, before| {
            let initial = list.state(copy, before, paragraph)?;
            let (version, id) = list.edit(copy, before, paragraph)?;
            verify(copy, version, list.expected_state(initial, id)?)?;
            Ok(version)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, check)?;
        list.edit(editor, version, paragraph).map(|(version, _)| version)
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
        let prepared = |editor: &Jueony| BasicListCreateReview::prepare(editor, version, caret, tab(1), BasicListCreation::Numbering(settings), format);
        let session = ModelSession::default();
        assert!(matches!(BasicListCreateReview::prepare(&editor, version, TextPosition { paragraph: neighbor, byte: 0 },
            tab(1), BasicListCreation::Numbering(settings), format), Err(AgentEditError::OutsideScope)));
        let canceled = prepared(&editor).unwrap();
        assert!(canceled.comparison().after.contains("(23)"));
        let id = session.stage_review(PendingDocumentEdit::BasicListCreate(canceled)).unwrap();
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

        let review = BasicListCreateReview::prepare(&editor, version, caret, tab(1), BasicListCreation::Numbering(settings), format).unwrap();
        let id = session.stage_review(PendingDocumentEdit::BasicListCreate(review)).unwrap();
        assert!(session.take_review(id).is_none());
        session.confirm_review(id).unwrap().unwrap();
        let Some(PendingDocumentEdit::BasicListCreate(approved)) = session.take_review(id) else { panic!("numbering approval") };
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

#[cfg(all(test, windows))]
#[test]
fn synthetic_a014_basic_bullet_creation_requires_single_approval() {
    use crate::{document_tabs::DocumentTabId, model_session::{ModelSession, PendingDocumentEdit}};

    let scope = (DocumentTabId::new(1), None);
    let paragraph = Paragraph { section: 0, index: 0 };
    let neighbor = Paragraph { index: 1, ..paragraph };
    let caret = TextPosition { paragraph, byte: "한🙂".len() };
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let at = TextPosition { byte: 0, ..caret };
    let text = seed.paste_body(blank, at, at, "한🙂글\n이웃 목록").unwrap().version;
    let (text, style) = seed.create_paragraph_style(text, 0, "이웃 문단 스타일").unwrap();
    let text = seed.set_paragraph_style(text, neighbor, style).unwrap();
    let numbering = BasicNumbering { pattern: BasicNumberingPattern::Decimal, level: 0, start: 8 };
    let (fixture, existing_id) = seed.create_basic_numbering(text, neighbor, numbering).unwrap();
    let existing = Some(ParagraphNumbering { definition_id: existing_id, level: 0 });
    let scratch = tempfile::tempdir().unwrap();

    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = seed.encode_document(fixture, format).unwrap();
        let source = scratch.path().join(format!("bullet-source.{extension}"));
        std::fs::write(&source, &bytes).unwrap();
        let mut editor = open();
        let version = editor.open_file(source.clone()).unwrap();
        let original = editor.encode_document(version, format).unwrap();
        let original_bullets = editor.paragraph_bullet_declarations(version).unwrap();
        let character = editor.new_basic_bullet_characters(version, paragraph).unwrap()[0];
        assert!(BasicListCreateReview::prepare(&editor, version, caret, scope,
            BasicListCreation::Bullet('x'), format).is_err());
        let plan = BasicListCreation::Bullet(character);
        let prepare = |editor: &Jueony| BasicListCreateReview::prepare(editor, version, caret, scope, plan, format);
        assert!(BasicListCreateReview::prepare(&editor, version, TextPosition { paragraph: neighbor, byte: 0 },
            scope, plan, format).is_err());
        let session = ModelSession::default();
        let review = prepare(&editor).unwrap();
        assert!(review.comparison().after.contains(character));
        let id = session.stage_review(PendingDocumentEdit::BasicListCreate(review)).unwrap();
        assert!(session.take_review(id).is_none());
        session.cancel_review();
        assert!(session.confirm_review(id).is_none());
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        assert_eq!(prepare(&editor).unwrap().approve().apply(&mut editor, version, at, scope),
            Err(AgentEditError::ChangedContext));
        assert_eq!(prepare(&editor).unwrap().approve().apply(&mut editor, version, caret, (DocumentTabId::new(2), None)),
            Err(AgentEditError::ChangedContext));
        let later = DocumentVersion { revision: version.revision + 1, ..version };
        assert_eq!(prepare(&editor).unwrap().approve().apply(&mut editor, later, caret, scope),
            Err(AgentEditError::StaleRevision));

        let id = session.stage_review(PendingDocumentEdit::BasicListCreate(prepare(&editor).unwrap())).unwrap();
        session.confirm_review(id).unwrap().unwrap();
        let Some(PendingDocumentEdit::BasicListCreate(approved)) = session.take_review(id) else { panic!("bullet approval") };
        assert!(session.take_review(id).is_none());
        assert_eq!(editor.encode_document(version, format).unwrap(), original);
        let next = approved.approve().apply(&mut editor, version, caret, scope).unwrap();
        assert_eq!(next.revision, version.revision + 1);
        let bullet = editor.paragraph_bullet(next, paragraph).unwrap().unwrap();
        let copy = scratch.path().join(format!("bullet-copy.{extension}"));
        editor.save_new_file(next, copy.clone()).unwrap();
        let mut reopened = open();
        let saved = reopened.open_file(copy).unwrap();
        let mut expected_bullets = original_bullets;
        expected_bullets.push((bullet, character));
        assert_eq!(reopened.paragraph_bullet_declarations(saved), Ok(expected_bullets));
        assert_eq!(reopened.paragraph_bullet(saved, paragraph), Ok(Some(bullet)));
        assert_eq!(reopened.paragraph_numbering(saved, neighbor), Ok(existing));
        assert_eq!(reopened.paragraph_style(saved, neighbor), Ok(style));
        assert_eq!(reopened.paragraph(saved, paragraph), Ok("한🙂글"));
        assert_eq!(reopened.paragraph(saved, neighbor), Ok("이웃 목록"));
        let undone = editor.undo(next).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), original);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        println!("{format:?}: bullet {character}, definition {bullet}, one Undo");
    }
}
