//! Test support for the `<id>_agent_` tests of NR-17: the model step runs the same job or wire
//! contract the window runs, over an injected port; the session then stages the reviewed
//! proposal, records the user's approval and applies it once, as the window does.

use std::{cell::RefCell, collections::VecDeque, sync::{Arc, Mutex}, time::Duration};

use jueony_editor_native::model_runtime::{
    ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection, NetworkConsent,
    OPENAI_BOOKMARK_MODEL, OpenAiResponses, REPLACE_BODY_TOOL, StrictTool, StrictToolPort,
};

use super::Preview;
use crate::agent_edit_controller::{ReviewApplication, ReviewDecision};
use crate::agent_review::section_tabs::SectionTabsTarget;
use crate::model_job::{ModelJob, ModelOutput, OpenAiEditRequest};
use crate::model_session::ModelSession;

/// The document tab the reviews are captured and applied in.
pub(super) const TAB: Option<u64> = Some(1);

/// A strict tool port that records each call and answers from a script, as a provider would.
pub(super) struct ScriptedPort {
    calls: Mutex<Vec<(String, String)>>,
    replies: Mutex<VecDeque<Result<String, ModelFailure>>>,
}

impl ScriptedPort {
    pub(super) fn replying(replies: &[&str]) -> Arc<Self> {
        Arc::new(Self {
            calls: Mutex::new(Vec::new()),
            replies: Mutex::new(replies.iter().map(|reply| Ok((*reply).to_owned())).collect()),
        })
    }

    pub(super) fn failing(failure: ModelFailure) -> Arc<Self> {
        Arc::new(Self { calls: Mutex::new(Vec::new()), replies: Mutex::new(VecDeque::from([Err(failure)])) })
    }

    /// The prompt and tool name of every call so far.
    pub(super) fn calls(&self) -> Vec<(String, String)> {
        self.calls.lock().unwrap().clone()
    }
}

impl StrictToolPort for ScriptedPort {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        assert!(references.is_none());
        assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
        assert!(!cancellation.is_cancelled() && timeout > Duration::ZERO);
        self.calls.lock().unwrap().push((request.prompt.to_owned(), tool.name.to_owned()));
        self.replies.lock().unwrap().pop_front().expect("unscripted strict tool call")
    }
}

/// The model step of the section tab command: the job the window starts, sent through `port`.
pub(super) fn propose_section_tabs(
    port: &Arc<ScriptedPort>, target: SectionTabsTarget,
) -> Result<SectionTabsTarget, ModelFailure> {
    let model = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
    let consent = NetworkConsent::from_user_approval(&model);
    let key = Arc::new(ApiKey::new("synthetic-key".into()).unwrap());
    let request = OpenAiEditRequest::SectionTabs(target);
    let prompt = request.prompt().to_owned();
    let job = ModelJob::spawn_openai_edit_with(port.clone(), request, model, prompt, consent, key, None).unwrap();
    match job.finish().expect("the model job panicked") {
        Ok(ModelOutput::OpenAiSectionTabs(target)) => Ok(target),
        Ok(_) => panic!("the section tab job returned another output"),
        Err(failure) => Err(failure),
    }
}

/// Stages a proposed section tab change for review, records the approval and applies it.
pub(super) fn approve_section_tabs(
    session: &ModelSession, preview: &RefCell<Preview>, target: SectionTabsTarget,
) -> ReviewApplication {
    let (id, comparison) = session.prepare_section_tabs(&preview.borrow(), TAB, target).expect("the review is staged");
    assert_eq!(comparison.changed, 1);
    approve_staged(session, preview, id)
}

/// Records the approval of a staged review and applies it once.
pub(super) fn approve_staged(session: &ModelSession, preview: &RefCell<Preview>, id: usize) -> ReviewApplication {
    assert!(matches!(session.resolve_document_review(id, Ok(true)), ReviewDecision::Queue));
    let applied = session.apply_document_review(
        id, preview, TAB, || false, || Err("no rewrite scope".to_owned()), || Ok(None),
    );
    // A review is consumed by its one application.
    assert!(matches!(session.apply_document_review(
        id, preview, TAB, || false, || Err("no rewrite scope".to_owned()), || Ok(None),
    ), ReviewApplication::Ignored));
    applied
}

/// The body replacement model step over an injected wire: the request carries exactly the
/// selected text, and the reply proposes `replacement` for slot 0.
pub(super) fn body_reply(selected: &str, replacement: &str) -> Vec<u8> {
    let model = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
    let consent = NetworkConsent::from_user_approval(&model);
    let request = GenerationRequest { selection: &model, prompt: selected, consent: Some(&consent) };
    OpenAiResponses::new().generate_body_tools_with(request, &Cancellation::default(), |wire| {
        let sent: serde_json::Value = serde_json::from_slice(&wire).unwrap();
        assert_eq!(sent["input"], selected);
        Ok(serde_json::to_vec(&serde_json::json!({"status": "completed", "output": [{
            "type": "function_call", "status": "completed", "name": REPLACE_BODY_TOOL, "call_id": "synthetic",
            "arguments": serde_json::json!({"slot": 0, "replacement": replacement}).to_string(),
        }]})).unwrap())
    }).unwrap()
}

/// Selects `needle` in the body, sends the selection to the model step and stages its reply.
pub(super) fn stage_body_replacement(
    session: &ModelSession, preview: &RefCell<Preview>, needle: &str, replacement: &str,
) -> Result<usize, String> {
    assert!(preview.borrow_mut().find_body(needle, crate::find_dialog::FindDirection::Forward).is_some());
    let review = preview.borrow().capture_agent_tool_review(None).map_err(|error| error.to_string())?;
    assert_eq!(review.selected_text(), needle);
    let reply = body_reply(needle, replacement);
    let cancel = Cancellation::default();
    let preview = preview.borrow();
    session.prepare_document_review(&preview, review, |review| review.receive_openai_response(&reply, &cancel))
        .map(|(id, comparison)| {
            assert_eq!(comparison.changed, 1);
            id
        })
}
