//! G083 — the three public boundaries an agent run crosses.
//!
//! * [`DocumentReadFacade`] answers read-only lookups for one approved document revision.
//! * [`DocumentEditFacade`] routes one proposed edit through local approval and reports what happened.
//! * [`AgentModelPort`] runs one model turn. It receives assembled text and returns reply text.
//!
//! A run owns none of the three. The document side has no provider handle and the provider side
//! has no editor, file path, workspace or window handle.

use std::{ops::Range, path::PathBuf, sync::Arc, time::Duration};

use sha2::{Digest, Sha256};

use crate::{
    DocumentError, DocumentVersion, Jueony, Paragraph, ReplaceText, TextRange,
    document_context::{ApprovedDocumentContext, ContextError, ParagraphList},
    model_runtime::{
        ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelSelection, NetworkConsent,
        OpenAiCompatibleLoopback, ProviderId, ProviderPort, StrictTool, StrictToolPort,
        institutional_policy::check_reviewed_request,
    },
};

/// Text returned by one read, in Unicode scalar offsets of its paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadWindow {
    pub text: String,
    pub characters: Range<usize>,
    pub next_offset: Option<usize>,
}

/// Read-only lookups bound to the revision the user approved.
pub trait DocumentReadFacade {
    /// Fails once the approved editor or revision is no longer the live one.
    fn check_current(&self) -> Result<(), ContextError>;

    /// Returns addresses only. Listing spends no text budget and authorizes no edit.
    fn list(&self, section: usize, offset: usize) -> Result<ParagraphList, ContextError>;

    fn read(&mut self, paragraph: Paragraph, start: usize, count: usize) -> Result<ReadWindow, ContextError>;

    /// Whether `range` lies in the approved edit scope and inside text this run has read.
    fn check_edit(&self, range: &TextRange) -> Result<(), ContextError>;

    /// Unicode scalars spent from the read budget so far.
    fn characters_read(&self) -> usize;
}

/// The read facade over the native engine and one explicit user approval.
pub struct ApprovedReadFacade<'a> {
    editor: &'a Jueony,
    context: &'a mut ApprovedDocumentContext,
}

impl<'a> ApprovedReadFacade<'a> {
    pub fn new(editor: &'a Jueony, context: &'a mut ApprovedDocumentContext) -> Self {
        Self { editor, context }
    }
}

impl DocumentReadFacade for ApprovedReadFacade<'_> {
    fn check_current(&self) -> Result<(), ContextError> {
        self.context.check_current(self.editor)
    }

    fn list(&self, section: usize, offset: usize) -> Result<ParagraphList, ContextError> {
        self.context.check_current(self.editor)?;
        self.context.list(self.editor, section, offset)
    }

    fn read(&mut self, paragraph: Paragraph, start: usize, count: usize) -> Result<ReadWindow, ContextError> {
        self.context.check_current(self.editor)?;
        let window = self.context.read(self.editor, paragraph, start, count)?;
        Ok(ReadWindow { text: window.text.to_owned(), characters: window.characters, next_offset: window.next_offset })
    }

    fn check_edit(&self, range: &TextRange) -> Result<(), ContextError> {
        self.context.check_current(self.editor)?;
        self.context.check_edit(self.editor, range)
    }

    fn characters_read(&self) -> usize {
        self.context.characters_read()
    }
}

/// One literal replacement of a body range, in the UTF-8 coordinates of the approved revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposedEdit {
    pub range: TextRange,
    pub replacement: String,
}

/// Size and digest of a text. It confirms an applied edit without retaining the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextStamp {
    pub bytes: usize,
    pub characters: usize,
    pub sha256: [u8; 32],
}

impl TextStamp {
    pub fn of(text: &str) -> Self {
        Self { bytes: text.len(), characters: text.chars().count(), sha256: Sha256::digest(text.as_bytes()).into() }
    }
}

/// One committed edit and the result of reading it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedEdit {
    pub original: DocumentVersion,
    pub applied: DocumentVersion,
    /// The replaced range in the original revision.
    pub range: TextRange,
    pub before: TextStamp,
    /// Stamp of the replacement the user approved.
    pub approved: TextStamp,
    /// Stamp of the same range read from the applied revision. `None` if it could not be read.
    pub read_back: Option<TextStamp>,
}

impl AppliedEdit {
    /// True only when the applied revision holds exactly the approved replacement.
    pub fn verified(&self) -> bool {
        self.read_back == Some(self.approved)
    }
}

/// What the host learned after routing a proposal through local approval.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditResolution {
    /// The user declined or closed the review. The document is unchanged.
    Declined,
    /// The approval path refused before any change: stale revision, changed text,
    /// protected range, or a failed copy check. The document is unchanged.
    Rejected,
    /// The approved text equals the current text. No revision or undo entry was created.
    Unchanged,
    /// Exactly one undo unit was committed.
    Applied(AppliedEdit),
    /// Several ranges were committed together as exactly one undo unit, in proposal order.
    AppliedBatch(Vec<AppliedEdit>),
}

/// Routes one proposal through local review. Only an explicit approval may change the document,
/// and one approval is at most one undo unit.
pub trait DocumentEditFacade {
    fn resolve(&mut self, edit: &ProposedEdit) -> EditResolution;

    /// Several non-overlapping ranges approved and committed together as one undo unit.
    /// Hosts without batch support refuse anything but a single edit.
    fn resolve_batch(&mut self, edits: &[ProposedEdit]) -> EditResolution {
        match edits {
            [edit] => self.resolve(edit),
            _ => EditResolution::Rejected,
        }
    }
}

/// The exact text a reviewer sees before deciding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditPreview<'a> {
    pub version: DocumentVersion,
    pub range: &'a TextRange,
    pub before: &'a str,
    pub after: &'a str,
}

/// The edit facade for hosts without a review window. `approve` stands in for the reviewer and
/// sees the exact before and after text. The window editor keeps its own approval controller and
/// reports the same [`EditResolution`].
pub struct ApprovedBodyEditFacade<'a, F> {
    editor: &'a mut Jueony,
    identity: Arc<()>,
    version: DocumentVersion,
    scope: Vec<TextRange>,
    approve: F,
    committed: bool,
}

impl<'a, F: FnMut(EditPreview<'_>) -> bool> ApprovedBodyEditFacade<'a, F> {
    /// `scope` lists the ranges the user allowed this run to replace at `version`.
    pub fn new(editor: &'a mut Jueony, version: DocumentVersion, scope: Vec<TextRange>, approve: F) -> Self {
        let identity = editor.review_identity();
        Self { editor, identity, version, scope, approve, committed: false }
    }

    /// The original text, the paragraph digest and the engine replacements of one proposal.
    /// A range may mix stored character shapes: the replacement is written run by run so every
    /// new character keeps the shape of the run it replaces, exactly as the window's review does
    /// (`agent_scope::ShapeRuns::split`). A proposal that cannot keep them is refused before the
    /// reviewer is asked.
    fn capture(&self, edit: &ProposedEdit) -> Result<(String, [u8; 32], Vec<(TextRange, String)>), DocumentError> {
        if !self.scope.contains(&edit.range) {
            return Err(DocumentError::InvalidRange);
        }
        self.editor.check_document_edit_policy(self.version)?;
        if !self.editor.tables(self.version, edit.range.paragraph)?.is_empty() {
            return Err(DocumentError::Unsupported);
        }
        let paragraph = self.editor.paragraph(self.version, edit.range.paragraph)?;
        let before = paragraph.get(edit.range.bytes.clone()).ok_or(DocumentError::InvalidRange)?;
        if before.chars().any(char::is_control) || edit.replacement.chars().any(char::is_control) {
            return Err(DocumentError::Unsupported);
        }
        let runs = crate::agent_scope::ShapeRuns::capture(&*self.editor, self.version, &edit.range)
            .map_err(|_| DocumentError::Unsupported)?;
        let start = edit.range.bytes.start;
        let pieces = runs.split(before, &edit.replacement).map_err(|_| DocumentError::Unsupported)?
            .into_iter().map(|piece| (
                TextRange { paragraph: edit.range.paragraph, bytes: start + piece.bytes.start..start + piece.bytes.end },
                piece.replacement,
            )).collect();
        Ok((before.to_owned(), Sha256::digest(paragraph.as_bytes()).into(), pieces))
    }
}

impl<F: FnMut(EditPreview<'_>) -> bool> DocumentEditFacade for ApprovedBodyEditFacade<'_, F> {
    fn resolve(&mut self, edit: &ProposedEdit) -> EditResolution {
        // One facade serves one approved revision. A second proposal needs a new approval scope.
        if self.committed || !Arc::ptr_eq(&self.identity, &self.editor.review_identity()) {
            return EditResolution::Rejected;
        }
        let Ok((before, digest, pieces)) = self.capture(edit) else { return EditResolution::Rejected };
        let preview = EditPreview { version: self.version, range: &edit.range, before: &before, after: &edit.replacement };
        if !(self.approve)(preview) {
            return EditResolution::Declined;
        }
        // The reviewer may have taken time. Compare the paragraph again before the single commit.
        let unchanged_context = self.editor.paragraph(self.version, edit.range.paragraph).is_ok_and(|paragraph| {
            <[u8; 32]>::from(Sha256::digest(paragraph.as_bytes())) == digest
                && paragraph.get(edit.range.bytes.clone()) == Some(before.as_str())
        });
        if !unchanged_context {
            return EditResolution::Rejected;
        }
        if before == edit.replacement {
            return EditResolution::Unchanged;
        }
        // The pieces are one batch: one revision and one undo unit.
        let requests = pieces.iter().map(|(range, replacement)| ReplaceText {
            version: self.version, range: range.clone(), replacement,
        }).collect();
        let applied = match self.editor.replace_text_batch(self.version, requests) {
            Ok(applied) if applied != self.version => applied,
            Ok(_) => return EditResolution::Unchanged,
            Err(_) => return EditResolution::Rejected,
        };
        self.committed = true;
        let approved = TextStamp::of(&edit.replacement);
        let read_back = edit.range.bytes.start.checked_add(approved.bytes).and_then(|end| {
            self.editor.paragraph(applied, edit.range.paragraph).ok()?.get(edit.range.bytes.start..end)
        }).map(TextStamp::of);
        EditResolution::Applied(AppliedEdit {
            original: self.version, applied, range: edit.range.clone(),
            before: TextStamp::of(&before), approved, read_back,
        })
    }

    fn resolve_batch(&mut self, edits: &[ProposedEdit]) -> EditResolution {
        if let [edit] = edits {
            return self.resolve(edit);
        }
        if self.committed || edits.is_empty() || !Arc::ptr_eq(&self.identity, &self.editor.review_identity()) {
            return EditResolution::Rejected;
        }
        // Ranges may share a paragraph but never overlap or touch the same insertion point.
        for (index, edit) in edits.iter().enumerate() {
            if edits[..index].iter().any(|other| other.range.paragraph == edit.range.paragraph
                && (other.range.bytes.start == edit.range.bytes.start
                    || (other.range.bytes.start < edit.range.bytes.end && edit.range.bytes.start < other.range.bytes.end)))
            {
                return EditResolution::Rejected;
            }
        }
        let mut captured = Vec::with_capacity(edits.len());
        for edit in edits {
            let Ok(capture) = self.capture(edit) else { return EditResolution::Rejected };
            captured.push(capture);
        }
        // The reviewer sees every range. Declining any one declines the batch.
        for (edit, (before, ..)) in edits.iter().zip(&captured) {
            let preview = EditPreview { version: self.version, range: &edit.range, before, after: &edit.replacement };
            if !(self.approve)(preview) {
                return EditResolution::Declined;
            }
        }
        for (edit, (before, digest, _)) in edits.iter().zip(&captured) {
            let unchanged = self.editor.paragraph(self.version, edit.range.paragraph).is_ok_and(|paragraph| {
                <[u8; 32]>::from(Sha256::digest(paragraph.as_bytes())) == *digest
                    && paragraph.get(edit.range.bytes.clone()) == Some(before.as_str())
            });
            if !unchanged {
                return EditResolution::Rejected;
            }
        }
        let requests: Vec<_> = edits.iter().zip(&captured).filter(|(edit, (before, ..))| *before != edit.replacement)
            .flat_map(|(_, (_, _, pieces))| pieces.iter().map(|(range, replacement)| ReplaceText {
                version: self.version, range: range.clone(), replacement,
            }))
            .collect();
        if requests.is_empty() {
            return EditResolution::Unchanged;
        }
        let applied = match self.editor.replace_text_batch(self.version, requests) {
            Ok(applied) if applied != self.version => applied,
            Ok(_) => return EditResolution::Unchanged,
            Err(_) => return EditResolution::Rejected,
        };
        self.committed = true;
        let receipts = edits.iter().zip(&captured).map(|(edit, (before, ..))| {
            // Earlier ranges of the same paragraph shift this one by their change in length.
            let shift = edits.iter().zip(&captured)
                .filter(|(other, _)| other.range.paragraph == edit.range.paragraph && other.range.bytes.start < edit.range.bytes.start)
                .map(|(other, (other_before, ..))| other.replacement.len() as isize - other_before.len() as isize)
                .sum::<isize>();
            let approved = TextStamp::of(&edit.replacement);
            let read_back = edit.range.bytes.start.checked_add_signed(shift).and_then(|start| {
                let end = start.checked_add(approved.bytes)?;
                self.editor.paragraph(applied, edit.range.paragraph).ok()?.get(start..end)
            }).map(TextStamp::of);
            AppliedEdit {
                original: self.version, applied, range: edit.range.clone(),
                before: TextStamp::of(before), approved, read_back,
            }
        }).collect();
        EditResolution::AppliedBatch(receipts)
    }
}

/// Both document facades over one exclusively borrowed editor, for a host that runs a whole
/// agent run on one thread. Reads stop at the approved revision; one approved edit may follow.
pub struct ApprovedDocumentSession<'a, F> {
    edits: ApprovedBodyEditFacade<'a, F>,
    context: ApprovedDocumentContext,
}

impl<'a, F: FnMut(EditPreview<'_>) -> bool> ApprovedDocumentSession<'a, F> {
    pub fn new(
        editor: &'a mut Jueony, version: DocumentVersion, scope: Vec<TextRange>, approve: F,
    ) -> Result<Self, ContextError> {
        let context = ApprovedDocumentContext::from_user_approval(editor, version, scope.clone())?;
        Ok(Self { edits: ApprovedBodyEditFacade::new(editor, version, scope, approve), context })
    }
}

impl<F> DocumentReadFacade for ApprovedDocumentSession<'_, F> {
    fn check_current(&self) -> Result<(), ContextError> {
        self.context.check_current(&*self.edits.editor)
    }

    fn list(&self, section: usize, offset: usize) -> Result<ParagraphList, ContextError> {
        self.context.check_current(&*self.edits.editor)?;
        self.context.list(&*self.edits.editor, section, offset)
    }

    fn read(&mut self, paragraph: Paragraph, start: usize, count: usize) -> Result<ReadWindow, ContextError> {
        self.context.check_current(&*self.edits.editor)?;
        let window = self.context.read(&*self.edits.editor, paragraph, start, count)?;
        Ok(ReadWindow { text: window.text.to_owned(), characters: window.characters, next_offset: window.next_offset })
    }

    fn check_edit(&self, range: &TextRange) -> Result<(), ContextError> {
        self.context.check_current(&*self.edits.editor)?;
        self.context.check_edit(&*self.edits.editor, range)
    }

    fn characters_read(&self) -> usize {
        self.context.characters_read()
    }
}

impl<F: FnMut(EditPreview<'_>) -> bool> DocumentEditFacade for ApprovedDocumentSession<'_, F> {
    fn resolve(&mut self, edit: &ProposedEdit) -> EditResolution {
        self.edits.resolve(edit)
    }

    fn resolve_batch(&mut self, edits: &[ProposedEdit]) -> EditResolution {
        self.edits.resolve_batch(edits)
    }
}

/// One model turn. Implementations send exactly `payload` to the approved destination.
pub trait AgentModelPort {
    fn turn(&self, payload: &str, cancellation: &Cancellation, timeout: Duration) -> Result<String, ModelFailure>;
}

impl<T: AgentModelPort + ?Sized> AgentModelPort for Arc<T> {
    fn turn(&self, payload: &str, cancellation: &Cancellation, timeout: Duration) -> Result<String, ModelFailure> {
        (**self).turn(payload, cancellation, timeout)
    }
}

/// The model, consent and key one run was approved for.
pub struct ApprovedModel {
    selection: ModelSelection,
    consent: NetworkConsent,
    key: Option<Arc<ApiKey>>,
    policy: Option<TurnPolicy>,
}

/// G131: the institution transfer policy a run was reviewed under. Its rules list the allowed
/// model addresses, so every turn is held to them, not only the first.
struct TurnPolicy {
    path: PathBuf,
    digest: [u8; 32],
    includes_selected_body: bool,
}

impl ApprovedModel {
    /// `consent` must come from the user's review of this exact model and destination.
    pub fn new(selection: ModelSelection, consent: NetworkConsent, key: Option<Arc<ApiKey>>) -> Result<Self, ModelFailure> {
        if !consent.permits(&selection) {
            return Err(ModelFailure::ConsentRequired);
        }
        Ok(Self { selection, consent, key, policy: None })
    }

    /// Binds every turn to the policy snapshot captured before the run started. `None` means no
    /// policy was configured. Each turn rereads the file and sends only while its bytes are
    /// unchanged and it still admits this model's address and the data the turn carries.
    pub fn with_transmission_policy(mut self, snapshot: Option<(PathBuf, [u8; 32])>, includes_selected_body: bool) -> Self {
        self.policy = snapshot.map(|(path, digest)| TurnPolicy { path, digest, includes_selected_body });
        self
    }

    /// One turn's request after the allowed-address checks. A refusal happens before any send.
    fn authorized_request<'a>(&'a self, payload: &'a str) -> Result<GenerationRequest<'a>, ModelFailure> {
        let request = self.request(payload);
        if let Some(policy) = &self.policy {
            // One read: the reviewed fingerprint and the verdict come from the same bytes.
            check_reviewed_request(&policy.path, &policy.digest, &request, policy.includes_selected_body, false)
                .map_err(|_| ModelFailure::ConsentRequired)?;
        }
        Ok(request)
    }

    pub fn selection(&self) -> &ModelSelection {
        &self.selection
    }

    /// The request a turn would send. Callers use it for policy checks before a turn starts.
    pub fn request<'a>(&'a self, payload: &'a str) -> GenerationRequest<'a> {
        GenerationRequest { selection: &self.selection, prompt: payload, consent: Some(&self.consent) }
    }

    fn key(&self) -> Result<&ApiKey, ModelFailure> {
        self.key.as_deref().ok_or(ModelFailure::InvalidCredential)
    }
}

/// Runs a turn through any provider that returns text.
pub struct TextTurnPort<P> {
    provider: P,
    model: Arc<ApprovedModel>,
}

impl<P: ProviderPort> TextTurnPort<P> {
    pub fn new(provider: P, model: Arc<ApprovedModel>) -> Self {
        Self { provider, model }
    }
}

impl<P: ProviderPort> AgentModelPort for TextTurnPort<P> {
    fn turn(&self, payload: &str, cancellation: &Cancellation, timeout: Duration) -> Result<String, ModelFailure> {
        let request = self.model.authorized_request(payload)?;
        let outcome = self.provider.generate(request, self.model.key()?, cancellation, timeout)?;
        if &outcome.selection != self.model.selection() {
            return Err(ModelFailure::InvalidResponse);
        }
        Ok(outcome.text)
    }
}

/// A strict tool definition owned by the caller for the life of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnedStrictTool {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// Runs a turn as one strict tool call. The reply is that call's JSON arguments.
pub struct StrictTurnPort<P> {
    provider: P,
    model: Arc<ApprovedModel>,
    tool: OwnedStrictTool,
}

impl<P: StrictToolPort> StrictTurnPort<P> {
    pub fn new(provider: P, model: Arc<ApprovedModel>, tool: OwnedStrictTool) -> Self {
        Self { provider, model, tool }
    }
}

impl<P: StrictToolPort> AgentModelPort for StrictTurnPort<P> {
    fn turn(&self, payload: &str, cancellation: &Cancellation, timeout: Duration) -> Result<String, ModelFailure> {
        // G131: a model without strict tool support is refused before the request is built.
        if !self.provider.supports_strict_tool(self.model.selection()) {
            return Err(ModelFailure::InvalidModel);
        }
        let request = self.model.authorized_request(payload)?;
        let tool = StrictTool {
            name: &self.tool.name, description: &self.tool.description, parameters: self.tool.parameters.clone(),
        };
        self.provider.call_strict_tool(request, None, tool, self.model.key()?, cancellation, timeout)
    }
}

/// Runs a turn through the user's approved OpenAI-compatible model on 127.0.0.1. It takes no key.
pub struct LoopbackTurnPort {
    model: Arc<ApprovedModel>,
}

impl LoopbackTurnPort {
    pub fn new(model: Arc<ApprovedModel>) -> Result<Self, ModelFailure> {
        if !matches!(model.selection().provider(), ProviderId::OpenAiCompatibleLoopback(_)) {
            return Err(ModelFailure::InvalidModel);
        }
        Ok(Self { model })
    }
}

impl AgentModelPort for LoopbackTurnPort {
    fn turn(&self, payload: &str, cancellation: &Cancellation, timeout: Duration) -> Result<String, ModelFailure> {
        let outcome = OpenAiCompatibleLoopback::generate(self.model.authorized_request(payload)?, None, cancellation, timeout)?;
        if &outcome.selection != self.model.selection() {
            return Err(ModelFailure::InvalidResponse);
        }
        Ok(outcome.text)
    }
}

#[cfg(test)]
mod g131_policy_read_tests {
    use super::*;
    use crate::model_runtime::institutional_policy::{AFTER_POLICY_READ, configured_policy_snapshot};

    fn write_policy(path: &std::path::Path, model: &ModelSelection, uploads: &[&str]) {
        std::fs::write(path, serde_json::json!({"version":1,"rules":[{"provider":"anthropic","model":model.name(),
            "destination":model.destination(),"uploads":uploads}]}).to_string()).unwrap();
    }

    #[test]
    fn g131_agent_policy_fingerprint_and_verdict_come_from_one_read_of_the_file() {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("policy.json");
        let model = ModelSelection::anthropic("claude-synthetic".to_owned()).unwrap();
        let approve = |includes_selected_body: bool| {
            let snapshot = configured_policy_snapshot(Some(Some(path.clone().into_os_string()))).unwrap();
            assert!(snapshot.is_some());
            let key = Arc::new(ApiKey::new("synthetic-g131-key".to_owned()).unwrap());
            ApprovedModel::new(model.clone(), NetworkConsent::from_user_approval(&model), Some(key)).unwrap()
                .with_transmission_policy(snapshot, includes_selected_body)
        };
        // Rewrites the file after the turn has read it and before the turn decides.
        let swap_between_read_and_verdict = |uploads: &'static [&'static str]| {
            let (path, model) = (path.clone(), model.clone());
            AFTER_POLICY_READ.with(|hook| *hook.borrow_mut() = Some(Box::new(move || write_policy(&path, &model, uploads))));
        };
        let swapped = || AFTER_POLICY_READ.with(|hook| hook.borrow().is_none());

        // The reviewed bytes allow prompts only. A file that also allows body text, swapped in
        // after the read, does not admit a turn that carries body text.
        write_policy(&path, &model, &["prompt"]);
        let body_run = approve(true);
        swap_between_read_and_verdict(&["prompt", "selected_body"]);
        assert_eq!(body_run.authorized_request("합성 단계").err(), Some(ModelFailure::ConsentRequired));
        assert!(swapped(), "the file changed between the read and the verdict");

        // The reviewed bytes allow body text. A stricter file swapped in after the read leaves
        // this turn decided on the bytes it fingerprinted, and the next turn stops at the change.
        write_policy(&path, &model, &["prompt", "selected_body"]);
        let run = approve(true);
        swap_between_read_and_verdict(&["prompt"]);
        assert!(run.authorized_request("합성 단계").is_ok(), "the verdict uses the reviewed bytes it read");
        assert!(swapped(), "the file changed between the read and the verdict");
        assert_eq!(run.authorized_request("합성 단계").err(), Some(ModelFailure::ConsentRequired), "the next turn");
    }
}

#[cfg(test)]
mod g131_strict_port_default_tests {
    use super::*;
    use crate::model_runtime::{ModelReferenceData, OPENAI_BOOKMARK_MODEL};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A strict tool port that does not say which models it supports.
    struct SilentPort(AtomicUsize);

    impl StrictToolPort for SilentPort {
        fn call_strict_tool(
            &self, _: GenerationRequest<'_>, _: Option<ModelReferenceData>, _: StrictTool<'_>,
            _: &ApiKey, _: &Cancellation, _: Duration,
        ) -> Result<String, ModelFailure> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(r#"{"action":"complete"}"#.to_owned())
        }
    }

    #[test]
    fn g131_agent_strict_port_that_does_not_answer_is_refused_before_any_call() {
        // A tool-capable model, so only the port's silence can refuse the turn.
        let model = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.to_owned()).unwrap();
        let key = Arc::new(ApiKey::new("synthetic-g131-key".to_owned()).unwrap());
        let approved = Arc::new(ApprovedModel::new(model.clone(), NetworkConsent::from_user_approval(&model), Some(key)).unwrap());
        let tool = OwnedStrictTool {
            name: "synthetic_step".to_owned(), description: "합성 단계".to_owned(),
            parameters: serde_json::json!({"type":"object","properties":{},"additionalProperties":false}),
        };
        let port = Arc::new(SilentPort(AtomicUsize::new(0)));
        let turn = StrictTurnPort::new(Arc::clone(&port), approved, tool);
        assert_eq!(turn.turn("합성 단계", &Cancellation::default(), Duration::from_secs(1)), Err(ModelFailure::InvalidModel));
        assert_eq!(port.0.load(Ordering::SeqCst), 0);
    }
}
