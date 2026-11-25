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
        let describe = |tabs: &ParagraphTabs| {
            let stops = tabs.stops.iter()
                .map(|stop| format!("{} HWPUNIT · 정렬 {} · 채움 {}", stop.position, stop.alignment, stop.leader))
                .collect::<Vec<_>>().join("\n");
            format!("구역 {} · 문단 {} · 리비전 {}\n자동 왼쪽 {} · 자동 오른쪽 {}\n{}",
                self.caret.paragraph.section + 1, self.caret.paragraph.index + 1, self.version.revision,
                u8::from(tabs.auto_left), u8::from(tabs.auto_right),
                if stops.is_empty() { "사용자 탭 없음" } else { &stops })
        };
        AgentReviewText { before: describe(&self.before), after: describe(&self.after), changed: 1 }
    }

    pub(crate) fn approve(self) -> ApprovedParagraphTabs {
        ApprovedParagraphTabs(self)
    }
}

impl ApprovedParagraphTabs {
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
        if editor.paragraph_tabs(version, paragraph).map_err(document_error)? != review.before {
            return Err(AgentEditError::ChangedContext);
        }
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

#[cfg(test)]
#[test]
fn a017_paragraph_tabs_require_one_review_and_round_trip() {
    use crate::{document_tabs::DocumentTabId, model_session::{ModelSession, PendingDocumentEdit}};
    use jueony_editor_native::{DocumentError, Paragraph, ParagraphAlignment, ParagraphTabStop, open};
    use std::fs;

    let first = Paragraph { section: 0, index: 0 };
    let neighbor = Paragraph { index: 1, ..first };
    let caret = TextPosition { paragraph: first, byte: 0 };
    let scope = (DocumentTabId::new(1), None);
    let other_tab = (DocumentTabId::new(2), None);
    let wanted = ParagraphTabs {
        stops: vec![ParagraphTabStop { position: 12000, alignment: 0, leader: 0 }],
        auto_left: true,
        auto_right: true,
    };
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let fixture = seed.paste_body(blank, caret, caret, "첫 문단🙂\n이웃 문단").unwrap().version;
    let fixture = seed.set_paragraph_alignment(fixture, first, ParagraphAlignment::Center).unwrap();
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("original.{extension}"));
        let source_bytes = seed.encode_document(fixture, format).unwrap();
        fs::write(&source, &source_bytes).unwrap();
        let mut editor = open();
        let initial = editor.open_file(source.clone()).unwrap();
        let original_tabs = editor.paragraph_tabs(initial, first).unwrap();
        let neighbor_tabs = editor.paragraph_tabs(initial, neighbor).unwrap();
        let prepare = |editor: &Jueony, version| {
            ParagraphTabsReview::prepare(editor, version, caret, scope, format, wanted.clone()).unwrap()
        };
        let session = ModelSession::default();

        // Modal or IME state can change after the user has already confirmed.
        let mut live_preview = crate::preview::Preview::new().unwrap();
        live_preview.open_file(source.clone()).unwrap();
        let live_preview = std::cell::RefCell::new(live_preview);
        let live_version = live_preview.borrow().document_version();
        let (blocked, _) = session.prepare_paragraph_tabs(&live_preview.borrow(), scope, wanted.clone()).unwrap();
        session.confirm_review(blocked).unwrap().unwrap();
        let apply = |blocked_now| {
            session.apply_document_review(blocked, &live_preview, Some(1), || blocked_now,
                || panic!("blocked application resolved the target"),
                || panic!("blocked application accessed document history"))
        };
        assert!(matches!(apply(true), crate::agent_edit_controller::ReviewApplication::Notice(_)));
        assert!(matches!(apply(false), crate::agent_edit_controller::ReviewApplication::Ignored));
        assert_eq!(live_preview.borrow().document_version(), live_version);

        use crate::agent_edit_controller::{ReviewApplication, ReviewDecision};
        let stage = || session.prepare_paragraph_tabs(&live_preview.borrow(), scope, wanted.clone()).unwrap().0;
        let consume = |id, active| {
            session.apply_document_review(id, &live_preview, Some(1), || false, || Ok(active), || Ok(None))
        };
        let cancelled_id = stage();
        assert!(matches!(session.resolve_document_review(cancelled_id, Ok(false)), ReviewDecision::Notice(_)));
        assert!(matches!(consume(cancelled_id, scope), ReviewApplication::Ignored));
        let wrong_tab = stage();
        assert!(matches!(session.resolve_document_review(wrong_tab, Ok(true)), ReviewDecision::Queue));
        assert!(matches!(consume(wrong_tab, other_tab), ReviewApplication::Notice(_)));
        assert_eq!(live_preview.borrow().document_version(), live_version);

        let confirmed = stage();
        assert!(matches!(session.resolve_document_review(confirmed, Ok(true)), ReviewDecision::Queue));
        assert!(matches!(consume(confirmed, scope), ReviewApplication::Changed));
        assert!(matches!(consume(confirmed, scope), ReviewApplication::Ignored));
        let live_copy = scratch.path().join(format!("controller.{extension}"));
        live_preview.borrow_mut().save_new_file(live_copy.clone()).unwrap();
        let mut live_readback = open();
        let saved = live_readback.open_file(live_copy).unwrap();
        assert_eq!(live_readback.paragraph_tabs(saved, first), Ok(wanted.clone()));
        live_preview.borrow_mut().restore_history(false);
        assert_eq!(live_preview.borrow().current_paragraph_tabs().unwrap().2, original_tabs);

        let cancelled = prepare(&editor, initial);
        let comparison = cancelled.comparison();
        assert!(comparison.before.contains("구역 1 · 문단 1 · 리비전 0"));
        assert!(comparison.after.contains("자동 왼쪽 1 · 자동 오른쪽 1"));
        assert!(comparison.after.contains("12000 HWPUNIT"));
        let id = session.stage_review(PendingDocumentEdit::ParagraphTabs(cancelled)).unwrap();
        assert!(session.take_review(id).is_none());
        session.cancel_review();
        assert!(session.confirm_review(id).is_none());
        assert_eq!(prepare(&editor, initial).approve().apply(&mut editor, initial, caret, other_tab),
            Err(AgentEditError::ChangedContext));

        let late = prepare(&editor, initial);
        fs::write(&source, b"external replacement").unwrap();
        assert_eq!(late.approve().apply(&mut editor, initial, caret, scope), Err(AgentEditError::SourceChanged));
        assert_eq!(fs::read(&source).unwrap(), b"external replacement");
        fs::write(&source, &source_bytes).unwrap();
        assert_eq!(editor.undo(initial), Err(DocumentError::HistoryUnavailable));

        let stale = prepare(&editor, initial);
        let id = session.stage_review(PendingDocumentEdit::ParagraphTabs(prepare(&editor, initial))).unwrap();
        session.confirm_review(id).unwrap().unwrap();
        let Some(PendingDocumentEdit::ParagraphTabs(approved)) = session.take_review(id) else {
            panic!("missing confirmed paragraph-tabs review");
        };
        assert!(session.take_review(id).is_none());
        let next = approved.approve().apply(&mut editor, initial, caret, scope).unwrap();
        assert_eq!(next.revision, initial.revision + 1);
        assert_eq!(stale.approve().apply(&mut editor, next, caret, scope), Err(AgentEditError::StaleRevision));

        let output = scratch.path().join(format!("approved.{extension}"));
        editor.save_new_file(next, output.clone()).unwrap();
        let mut copy = open();
        let readback = copy.open_file(output).unwrap();
        assert_eq!(copy.paragraph_tabs(readback, first), Ok(wanted.clone()));
        assert_eq!(copy.paragraph_tabs(readback, neighbor), Ok(neighbor_tabs));
        assert_eq!(copy.paragraph(readback, first), Ok("첫 문단🙂"));
        assert_eq!(copy.paragraph(readback, neighbor), Ok("이웃 문단"));
        assert_eq!(copy.paragraph_alignment(readback, first), Ok(ParagraphAlignment::Center));
        let undo = editor.undo(next).unwrap();
        assert_eq!(editor.paragraph_tabs(undo, first), Ok(original_tabs));
        assert_eq!(editor.undo(undo), Err(DocumentError::HistoryUnavailable));
        assert_eq!(fs::read(source).unwrap(), source_bytes);
        println!("{extension}: local review, stale guards, exact tab readback, and one Undo");
    }
}
