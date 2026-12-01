use crate::agent_review::{AgentEditError, paragraph_tabs::ParagraphTabsReview};
use jueony_editor_native::{DocumentFormat, Jueony, ParagraphTabs, TextPosition};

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

/// A017 through the model path: the strict `set_body_paragraph_format` request, then a
/// local tab list with several aligned and filled stops, and a cleared list, each
/// staged, approved under the same tab and workspace, applied once and undone once.
#[test]
fn a017_agent_tab_lists_and_clearing_over_an_injected_strict_port() {
    use crate::agent_edit_controller::{ReviewApplication, ReviewDecision, strict_port_tests::single_slot_contract};
    use crate::{document_tabs::DocumentTabId, model_session::ModelSession, preview::Preview};
    use jueony_editor_native::{Paragraph, ParagraphTabStop, model_runtime::OpenAiResponses, open};
    use std::{cell::RefCell, fs};

    let (tool, _) = single_slot_contract(
        OpenAiResponses::generate_body_paragraph_format, OpenAiResponses::BODY_PARAGRAPH_FORMAT_PROMPT,
    );
    assert_eq!(tool, "set_body_paragraph_format");

    let first = Paragraph { section: 0, index: 0 };
    let neighbor = Paragraph { index: 1, ..first };
    let caret = TextPosition { paragraph: first, byte: 0 };
    let scope = (DocumentTabId::new(1), None);
    let other_tab = (DocumentTabId::new(2), None);
    let listed = ParagraphTabs {
        stops: vec![
            ParagraphTabStop { position: 7200, alignment: 0, leader: 0 },
            ParagraphTabStop { position: 14400, alignment: 1, leader: 1 },
            ParagraphTabStop { position: 21600, alignment: 2, leader: 0 },
        ],
        auto_left: false,
        auto_right: true,
    };
    let cleared = ParagraphTabs::default();
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let fixture = seed.paste_body(blank, caret, caret, "첫 문단🙂\n이웃 문단").unwrap().version;
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("original.{extension}"));
        let source_bytes = seed.encode_document(fixture, format).unwrap();
        fs::write(&source, &source_bytes).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(source.clone()).unwrap();
        let live = RefCell::new(preview);
        let original = live.borrow().current_paragraph_tabs().unwrap().2;
        let session = ModelSession::default();
        let apply = |id, active| session.apply_document_review(id, &live, Some(1), || false, || Ok(active), || Ok(None));

        for (step, wanted) in [listed.clone(), cleared.clone()].into_iter().enumerate() {
            let before = live.borrow().document_version();
            let review = live.borrow().prepare_paragraph_tabs_review(scope, wanted.clone()).unwrap();
            let stale = live.borrow().prepare_paragraph_tabs_review(scope, wanted.clone()).unwrap();
            let (id, comparison) = session.prepare_model_paragraph_tabs(&live.borrow(), scope, review).unwrap();
            assert!(comparison.before.contains(&format!("리비전 {}", before.revision)), "{extension}: {}", comparison.before);
            // Approval under another tab is refused and leaves the document unchanged.
            assert!(matches!(session.resolve_document_review(id, Ok(true)), ReviewDecision::Queue));
            assert!(matches!(apply(id, other_tab), ReviewApplication::Notice(_)));
            assert_eq!(live.borrow().document_version(), before);

            let (id, _) = session.prepare_model_paragraph_tabs(
                &live.borrow(), scope, live.borrow().prepare_paragraph_tabs_review(scope, wanted.clone()).unwrap(),
            ).unwrap();
            assert!(matches!(session.resolve_document_review(id, Ok(true)), ReviewDecision::Queue));
            assert!(matches!(apply(id, scope), ReviewApplication::Changed));
            assert!(matches!(apply(id, scope), ReviewApplication::Ignored));
            let after = live.borrow().document_version();
            assert_eq!(after.revision, before.revision + 1, "{extension} step {step}");
            assert_eq!(live.borrow().current_paragraph_tabs().unwrap().2, wanted);
            // A review captured before the edit is stale now.
            assert!(session.prepare_model_paragraph_tabs(&live.borrow(), scope, stale).is_err());

            let output = scratch.path().join(format!("step-{step}.{extension}"));
            live.borrow_mut().save_new_file(output.clone()).unwrap();
            let mut copy = open();
            let readback = copy.open_file(output).unwrap();
            assert_eq!(copy.paragraph_tabs(readback, first), Ok(wanted.clone()), "{extension} step {step}");
            assert_eq!(copy.paragraph(readback, first), Ok("첫 문단🙂"));
            assert_eq!(copy.paragraph(readback, neighbor), Ok("이웃 문단"));
        }

        // Each approved proposal is one Undo step.
        live.borrow_mut().restore_history(false);
        assert_eq!(live.borrow().current_paragraph_tabs().unwrap().2, listed);
        live.borrow_mut().restore_history(false);
        assert_eq!(live.borrow().current_paragraph_tabs().unwrap().2, original);
        assert_eq!(fs::read(source).unwrap(), source_bytes);
        println!("{extension}: model-path tab list and clearing, approved once, saved and undone");
    }
}
