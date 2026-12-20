use crate::agent_review::{AgentEditError, paragraph_decoration::{ParagraphDecoration, ParagraphDecorationReview}};
use jueony_editor_native::{DocumentFormat, Jueony, TextPosition};

#[test]
fn a016_paragraph_decoration_requires_one_review_and_round_trips() {
    for kind in [ParagraphDecoration::Background, ParagraphDecoration::Border] {
        exercise(kind);
    }
}

fn exercise(kind: ParagraphDecoration) {
    use crate::{document_tabs::DocumentTabId, model_session::{ModelSession, PendingDocumentEdit}};
    use jueony_editor_native::{DocumentError, Paragraph, ParagraphAlignment, open};
    use std::fs;

    let first = Paragraph { section: 0, index: 0 };
    let neighbor = Paragraph { index: 1, ..first };
    let caret = TextPosition { paragraph: first, byte: 0 };
    let scope = (DocumentTabId::new(1), None);
    let other_tab = (DocumentTabId::new(2), None);
    let wanted = [0x12, 0x34, 0x56];
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let fixture = seed.paste_body(blank, caret, caret, "첫 문단🙂\n이웃 문단").unwrap().version;
    let fixture = seed.set_paragraph_alignment(fixture, first, ParagraphAlignment::Center).unwrap();
    let preserved = [22, 48, 80];
    let is_border = matches!(kind, ParagraphDecoration::Border);
    let fixture = if is_border {
        seed.set_paragraph_solid_background(fixture, first, preserved).unwrap()
    } else {
        seed.set_paragraph_solid_border(fixture, first, preserved).unwrap()
    };
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("original.{extension}"));
        let source_bytes = seed.encode_document(fixture, format).unwrap();
        fs::write(&source, &source_bytes).unwrap();
        let mut editor = open();
        let initial = editor.open_file(source.clone()).unwrap();
        let original_background = kind.read(&editor, initial, first).unwrap();
        let neighbor_background = kind.read(&editor, initial, neighbor).unwrap();
        let prepare = |editor: &Jueony, version| {
            ParagraphDecorationReview::prepare(editor, version, caret, scope, format, kind, wanted).unwrap()
        };
        let session = ModelSession::default();

        // Modal or IME state can change after the user has already confirmed.
        let mut live_preview = crate::preview::Preview::new().unwrap();
        live_preview.open_file(source.clone()).unwrap();
        let live_preview = std::cell::RefCell::new(live_preview);
        let live_version = live_preview.borrow().document_version();
        let (blocked, _) = session.prepare_paragraph_decoration(&live_preview.borrow(), scope, kind, wanted).unwrap();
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
        let stage = || session.prepare_paragraph_decoration(&live_preview.borrow(), scope, kind, wanted).unwrap().0;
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
        assert_eq!(kind.read(&live_readback, saved, first), Ok(Some(wanted)));
        live_preview.borrow_mut().restore_history(false);
        assert_eq!(live_preview.borrow().paragraph_decoration_target(is_border).unwrap().1, original_background);

        let cancelled = prepare(&editor, initial);
        let comparison = cancelled.comparison();
        assert!(comparison.before.contains("구역 1 · 문단 1 · 리비전 0"));
        assert!(comparison.after.contains("#123456"));
        let id = session.stage_review(PendingDocumentEdit::ParagraphDecoration(cancelled)).unwrap();
        assert!(session.take_review(id).is_none());
        session.cancel_review();
        assert!(session.confirm_review(id).is_none());
        assert_eq!(prepare(&editor, initial).approve().apply(&mut editor, initial, caret, other_tab),
            Err(AgentEditError::ChangedContext));

        assert_eq!(prepare(&editor, initial).approve().apply(&mut editor, initial,
            TextPosition { paragraph: neighbor, byte: 0 }, scope), Err(AgentEditError::ChangedContext));
        let mut unsupported = open();
        let reopened = unsupported.open_document(&source_bytes).unwrap();
        let container = unsupported.insert_table(reopened, caret, 2, 2).unwrap();
        let host = (0..4).map(|index| Paragraph { index, ..first }).find(|&paragraph|
            unsupported.tables(container, paragraph).is_ok_and(|tables| !tables.is_empty())).unwrap();
        // A table's paragraph is decorated as any other, and keeps its table (12-20).
        let beside = TextPosition { paragraph: host, byte: 0 };
        let review = ParagraphDecorationReview::prepare(&unsupported, container, beside, scope, format, kind, wanted).unwrap();
        let decorated = review.approve().apply(&mut unsupported, container, beside, scope).unwrap();
        assert_eq!(kind.read(&unsupported, decorated, host), Ok(Some(wanted)));
        assert_eq!(unsupported.tables(decorated, host).unwrap().len(), 1);

        let late = prepare(&editor, initial);
        fs::write(&source, b"external replacement").unwrap();
        assert_eq!(late.approve().apply(&mut editor, initial, caret, scope), Err(AgentEditError::SourceChanged));
        assert_eq!(fs::read(&source).unwrap(), b"external replacement");
        fs::write(&source, &source_bytes).unwrap();
        assert_eq!(editor.undo(initial), Err(DocumentError::HistoryUnavailable));

        let stale = prepare(&editor, initial);
        let id = session.stage_review(PendingDocumentEdit::ParagraphDecoration(prepare(&editor, initial))).unwrap();
        session.confirm_review(id).unwrap().unwrap();
        let Some(PendingDocumentEdit::ParagraphDecoration(approved)) = session.take_review(id) else {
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
        assert_eq!(kind.read(&copy, readback, first), Ok(Some(wanted)));
        assert_eq!(kind.other().read(&copy, readback, first), Ok(Some(preserved)));
        assert_eq!(kind.read(&copy, readback, neighbor), Ok(neighbor_background));
        assert_eq!(copy.paragraph(readback, first), Ok("첫 문단🙂"));
        assert_eq!(copy.paragraph(readback, neighbor), Ok("이웃 문단"));
        assert_eq!(copy.paragraph_alignment(readback, first), Ok(ParagraphAlignment::Center));
        let undo = editor.undo(next).unwrap();
        assert_eq!(kind.read(&editor, undo, first), Ok(original_background));
        assert_eq!(editor.undo(undo), Err(DocumentError::HistoryUnavailable));
        assert_eq!(fs::read(source).unwrap(), source_bytes);
        println!("{extension}: local review, stale guards, exact background and border readback, and one Undo");
    }
}

/// A016 through the model path: the strict `set_body_paragraph_format` request, then
/// removing the background and then the border of a paragraph that has both. Each
/// removal is staged, approved under the same tab, applied once with the other
/// decoration kept, saved, and undone once.
#[test]
fn a016_agent_clears_background_and_border_over_an_injected_strict_port() {
    use crate::agent_edit_controller::{ReviewApplication, ReviewDecision, strict_port_tests::single_slot_contract};
    use crate::{document_tabs::DocumentTabId, model_session::ModelSession, preview::Preview};
    use jueony_editor_native::{Paragraph, model_runtime::OpenAiResponses, open};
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
    let background = [0x12, 0x34, 0x56];
    let border = [22, 48, 80];
    let kinds = [ParagraphDecoration::Background, ParagraphDecoration::Border];
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let fixture = seed.paste_body(blank, caret, caret, "첫 문단🙂\n이웃 문단").unwrap().version;
    let fixture = seed.set_paragraph_solid_background(fixture, first, background).unwrap();
    let fixture = seed.set_paragraph_solid_border(fixture, first, border).unwrap();
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("original.{extension}"));
        let source_bytes = seed.encode_document(fixture, format).unwrap();
        fs::write(&source, &source_bytes).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(source.clone()).unwrap();
        let live = RefCell::new(preview);
        let session = ModelSession::default();
        let apply = |id, active| session.apply_document_review(id, &live, Some(1), || false, || Ok(active), || Ok(None));
        // Saves the live document and reads background and border of both paragraphs back.
        let readback = |label: &str| {
            let output = scratch.path().join(format!("{label}.{extension}"));
            live.borrow_mut().save_new_file(output.clone()).unwrap();
            let mut copy = open();
            let saved = copy.open_file(output).unwrap();
            assert_eq!(copy.paragraph(saved, first), Ok("첫 문단🙂"));
            [first, neighbor].map(|paragraph| kinds.map(|kind| kind.read(&copy, saved, paragraph).unwrap()))
        };
        let bare = [None, None];
        assert_eq!(readback("initial"), [[Some(background), Some(border)], bare]);

        for (step, kind) in kinds.into_iter().enumerate() {
            let before = live.borrow().document_version();
            let stale = live.borrow().prepare_paragraph_decoration_clear_review(scope, kind).unwrap();
            let review = live.borrow().prepare_paragraph_decoration_clear_review(scope, kind).unwrap();
            let (id, comparison) = session.prepare_model_paragraph_decoration(&live.borrow(), scope, review).unwrap();
            assert!(comparison.after.contains("없음"), "{extension}: {}", comparison.after);
            // Approval under another tab is refused and leaves the document unchanged.
            assert!(matches!(session.resolve_document_review(id, Ok(true)), ReviewDecision::Queue));
            assert!(matches!(apply(id, other_tab), ReviewApplication::Notice(_)));
            assert_eq!(live.borrow().document_version(), before);

            let review = live.borrow().prepare_paragraph_decoration_clear_review(scope, kind).unwrap();
            let (id, _) = session.prepare_model_paragraph_decoration(&live.borrow(), scope, review).unwrap();
            assert!(matches!(session.resolve_document_review(id, Ok(true)), ReviewDecision::Queue));
            assert!(matches!(apply(id, scope), ReviewApplication::Changed));
            assert!(matches!(apply(id, scope), ReviewApplication::Ignored));
            assert_eq!(live.borrow().document_version().revision, before.revision + 1, "{extension} step {step}");
            // A review captured before the edit is stale, and nothing is left to remove.
            assert!(session.prepare_model_paragraph_decoration(&live.borrow(), scope, stale).is_err());
            assert!(matches!(live.borrow().prepare_paragraph_decoration_clear_review(scope, kind),
                Err(AgentEditError::InvalidRange)));
            let expected = [[[None, Some(border)], bare], [bare, bare]][step];
            assert_eq!(readback(&format!("cleared-{step}")), expected, "{extension} step {step}");
        }

        // Each approved removal is one Undo step.
        live.borrow_mut().restore_history(false);
        assert_eq!(readback("undone-border"), [[None, Some(border)], bare]);
        live.borrow_mut().restore_history(false);
        assert_eq!(readback("undone-background"), [[Some(background), Some(border)], bare]);
        assert_eq!(fs::read(source).unwrap(), source_bytes);
        println!("{extension}: model-path background and border removal, approved once, saved and undone");
    }
}
