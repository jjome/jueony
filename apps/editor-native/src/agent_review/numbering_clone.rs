use super::next_paragraph_style::NextStyleScope;
use super::*;
use jueony_editor_native::{Paragraph, ParagraphNumbering};

pub(crate) struct NumberingCloneReview {
    owner: Arc<()>,
    version: DocumentVersion,
    paragraph: Paragraph,
    scope: NextStyleScope,
    source: u16,
    level: u8,
    format: DocumentFormat,
}

pub(crate) struct ApprovedNumberingClone(NumberingCloneReview);

impl NumberingCloneReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, paragraph: Paragraph, scope: NextStyleScope,
        source: u16, level: u8, format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        if !matches!(scope.1, Some((Some(_), _))) {
            return Err(AgentEditError::ChangedContext);
        }
        if level >= 7
            || !editor.cloneable_basic_numberings(version).map_err(document_error)?.contains(&source)
            || !editor.basic_numbering_is_supported(version, paragraph).map_err(document_error)?
        {
            return Err(AgentEditError::OutsideScope);
        }
        verify_bound_source(editor, version)?;
        Ok(Self { owner: editor.review_identity(), version, paragraph, scope, source, level, format })
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The paragraph number added to one body paragraph, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text and places its unit from the same values.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let location = format!("구역 {} 문단 {}", self.paragraph.section + 1, self.paragraph.index + 1);
        let numbering = format!("번호 정의 {}를 복제해 {} 수준으로 적용", self.source, self.level + 1);
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::insert(StructureKind::List, &location, &numbering))
            .both(&format!("업무 {:?} · 문서 {:?} · 리비전 {} · {location}\n",
                self.scope.1.and_then(|(id, _)| id).map(|id| id.get()), self.version.document, self.version.revision))
            .sides("목록 없음", &numbering);
        text.finish()
    }

    pub(crate) fn approve(self) -> ApprovedNumberingClone { ApprovedNumberingClone(self) }

    pub(crate) fn check(
        &self, editor: &Jueony, version: DocumentVersion, paragraph: Paragraph, scope: NextStyleScope,
    ) -> Result<(), AgentEditError> {
        let review = self;
        if !Arc::ptr_eq(&review.owner, &editor.review_identity()) || version.document != review.version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if version != review.version { return Err(AgentEditError::StaleRevision); }
        if scope != review.scope { return Err(AgentEditError::ChangedContext); }
        if paragraph != review.paragraph { return Err(AgentEditError::OutsideScope); }
        verify_bound_source(editor, version)
    }

    pub(crate) fn preflight(&self, editor: &Jueony) -> Result<(), AgentEditError> {
        let paragraph = self.paragraph;
        preflight_document(editor, self.version, self.format, |copy, before| {
            let count = copy.paragraph_numbering_definition_count(before).map_err(document_error)?;
            let (edited, id) = copy.clone_basic_numbering(before, paragraph, self.source, self.level)
                .map_err(document_error)?;
            if count.checked_add(1) != Some(id)
                || copy.paragraph_numbering_definition_count(edited).map_err(document_error)? != id
                || copy.paragraph_numbering(edited, paragraph).map_err(document_error)?
                    != Some(ParagraphNumbering { definition_id: id, level: self.level })
                || editor.paragraph(self.version, paragraph).map_err(document_error)?
                    != copy.paragraph(edited, paragraph).map_err(document_error)?
                || editor.paragraph_style(self.version, paragraph).map_err(document_error)?
                    != copy.paragraph_style(edited, paragraph).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(edited)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, old, after, new| {
            verify_copy(before, old, after, new)?;
            if before.paragraph_numbering_definition_count(old).map_err(document_error)?
                    != after.paragraph_numbering_definition_count(new).map_err(document_error)?
                || before.paragraph_numbering(old, paragraph).map_err(document_error)?
                    != after.paragraph_numbering(new, paragraph).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })
    }
}

impl ApprovedNumberingClone {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, paragraph: Paragraph, scope: NextStyleScope,
    ) -> Result<(DocumentVersion, u16), AgentEditError> {
        let review = self.0;
        review.check(editor, version, paragraph, scope)?;
        review.preflight(editor)?;
        editor.clone_basic_numbering(version, paragraph, review.source, review.level).map_err(document_error)
    }
}

#[cfg(all(test, windows))]
#[test]
fn synthetic_a013_numbering_clone_approval_roundtrips_and_undoes() {
    use jueony_editor_native::{
        BasicNumbering, BasicNumberingPattern, workspaces::{WorkspaceCommand, WorkspaceStore},
    };

    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
    let scope = (None, Some((store.state().active_workspace(), store.state().revision())));
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let target = Paragraph { section: 0, index: 0 };
    let neighbor = Paragraph { index: 1, ..target };
    let at = TextPosition { paragraph: target, byte: 0 };
    let text = seed.paste_body(blank, at, at, "한🙂글\n원본 번호").unwrap().version;
    let (text, style) = seed.create_paragraph_style(text, 0, "합성 번호 스타일").unwrap();
    let text = seed.set_paragraph_style(text, target, style).unwrap();
    let (fixture, source) = seed.create_basic_numbering(text, neighbor, BasicNumbering {
        pattern: BasicNumberingPattern::Parenthesized, level: 0, start: 23,
    }).unwrap();
    let source_number = Some(ParagraphNumbering { definition_id: source, level: 0 });

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = seed.encode_document(fixture, format).unwrap();
        let input = scratch.path().join(format!("source.{ext}"));
        std::fs::write(&input, &bytes).unwrap();
        let mut editor = open();
        let version = editor.open_file(input.clone()).unwrap();
        let count = editor.paragraph_numbering_definition_count(version).unwrap();
        let links = super::next_paragraph_style::style_links(&editor, version).unwrap();
        let catalog = editor.cloneable_basic_numberings(version).unwrap();
        let unsupported = (1..=count).find(|id| !catalog.contains(id)).expect("fixture has a non-basic definition");
        let prepare = |editor: &Jueony, paragraph, source, level| {
            NumberingCloneReview::prepare(editor, version, paragraph, scope, source, level, format)
        };
        assert!(matches!(prepare(&editor, target, unsupported, 0), Err(AgentEditError::OutsideScope)));
        assert!(matches!(prepare(&editor, target, source, 7), Err(AgentEditError::OutsideScope)));
        assert!(matches!(prepare(&editor, neighbor, source, 0), Err(AgentEditError::OutsideScope)));
        let cancelled = prepare(&editor, target, source, 0).unwrap();
        assert!(cancelled.comparison().after.contains(&format!("번호 정의 {source}")));
        drop(cancelled);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        assert_eq!(prepare(&editor, target, source, 0).unwrap().approve().apply(&mut editor, version, neighbor, scope),
            Err(AgentEditError::OutsideScope));
        assert_eq!(prepare(&editor, target, source, 0).unwrap().approve().apply(&mut editor, version, target, (None, None)),
            Err(AgentEditError::ChangedContext));

        let stale = prepare(&editor, target, source, 0).unwrap().approve();
        let (edited, id) = prepare(&editor, target, source, 0).unwrap().approve()
            .apply(&mut editor, version, target, scope).unwrap();
        assert_eq!(id, count + 1);
        assert_eq!(edited.revision, version.revision + 1);
        assert_eq!(stale.apply(&mut editor, edited, target, scope), Err(AgentEditError::StaleRevision));
        let verify = |editor: &Jueony, version, expected, definitions| {
            assert_eq!(editor.paragraph_numbering(version, target), Ok(expected));
            assert_eq!(editor.paragraph_numbering(version, neighbor), Ok(source_number));
            assert_eq!(editor.paragraph_numbering_definition_count(version), Ok(definitions));
            assert_eq!(editor.paragraph_style(version, target), Ok(style));
            assert_eq!(super::next_paragraph_style::style_links(editor, version).unwrap(), links);
            assert_eq!(editor.paragraph(version, target), Ok("한🙂글"));
            assert_eq!(editor.paragraph(version, neighbor), Ok("원본 번호"));
        };
        let output = scratch.path().join(format!("approved.{ext}"));
        editor.save_new_file(edited, output.clone()).unwrap();
        let mut reopened = open();
        let saved = reopened.open_file(output).unwrap();
        verify(&reopened, saved, Some(ParagraphNumbering { definition_id: id, level: 0 }), count + 1);
        let undone = editor.undo(edited).unwrap();
        verify(&editor, undone, None, count);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(input).unwrap(), bytes);
    }
}
