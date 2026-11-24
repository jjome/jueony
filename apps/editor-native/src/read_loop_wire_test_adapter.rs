use std::{ops::Range, sync::atomic::AtomicBool};

use jueony_editor_native::{
    DocumentVersion, Paragraph,
    document_read_loop::{DocumentReadLoop, Observation, PlannerFailure, Progress, ReadAction, ReadLoopError},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::preview::Preview;

const MAX_REPLY_BYTES: usize = 1024;

#[path = "read_loop_consent_test_adapter.rs"]
mod consent;

pub(super) fn verify_consent_ui(owner: windows::Win32::Foundation::HWND, preview: &std::cell::RefCell<Preview>) {
    consent::verify(owner, preview);
}

pub(super) fn verify_selection_command(owner: windows::Win32::Foundation::HWND, invoke: impl Fn()) {
    consent::verify_command(owner, invoke);
}

pub(super) struct ApprovedLocalWire {
    run: DocumentReadLoop,
    paragraph: Paragraph,
    characters: Range<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Reply {
    List { section: usize, offset: usize },
    Read { paragraph: Paragraph, start: usize, count: usize },
    Complete {},
}

impl ApprovedLocalWire {
    pub(super) fn approve(
        preview: &Preview, paragraph: Paragraph, characters: Range<usize>,
        confirm: impl FnOnce(DocumentVersion, Paragraph, &Range<usize>) -> bool,
    ) -> Option<Self> {
        if characters.is_empty() {
            return None;
        }
        let run = preview.approved_test_read_loop(|version| confirm(version, paragraph, &characters))?;
        Some(Self { run, paragraph, characters })
    }

    pub(super) fn step(
        &mut self, preview: &Preview, cancelled: &AtomicBool,
        exchange: impl FnOnce(&[u8]) -> Result<Vec<u8>, PlannerFailure>,
    ) -> Result<Progress, ReadLoopError> {
        let paragraph = self.paragraph;
        let scope = &self.characters;
        preview.step_test_read_loop(&mut self.run, cancelled, |observation| {
            let observed = match observation {
                Observation::Start => json!({"kind":"start"}),
                Observation::Listed(list) => json!({
                    "kind":"list", "paragraphs":list.paragraphs.iter()
                        .filter(|address| **address == paragraph).collect::<Vec<_>>(),
                }),
                Observation::Read { paragraph, text, characters, .. } => json!({
                    "kind":"read","paragraph":paragraph,"text":text,
                    "start":characters.start,"end":characters.end,
                }),
            };
            let request = serde_json::to_vec(&json!({"observation":observed}))
                .map_err(|_| PlannerFailure::InvalidResponse)?;
            let reply = exchange(&request)?;
            if reply.len() > MAX_REPLY_BYTES {
                return Err(PlannerFailure::InvalidResponse);
            }
            let reply = serde_json::from_slice(&reply).map_err(|_| PlannerFailure::InvalidResponse)?;
            match reply {
                Reply::List { section, offset } if section == paragraph.section && offset == 0 =>
                    Ok(ReadAction::List { section, offset }),
                Reply::Read { paragraph: address, start, count }
                    if address == paragraph && count != 0 && start >= scope.start
                        && start.checked_add(count).is_some_and(|end| end <= scope.end) =>
                    Ok(ReadAction::Read { paragraph: address, start, count }),
                Reply::Complete {} => Ok(ReadAction::Confirm),
                _ => Err(PlannerFailure::Refused),
            }
        })
    }
}

pub(super) fn verify(
    preview: &Preview, version: DocumentVersion, paragraph: Paragraph,
) -> ApprovedLocalWire {
    let approve = || ApprovedLocalWire::approve(preview, paragraph, 0..3, |received, target, range| {
        (received, target, range) == (version, paragraph, &(0..3))
    }).unwrap();
    assert!(ApprovedLocalWire::approve(preview, paragraph, 0..3, |_, _, _| false).is_none());
    let cancelled = AtomicBool::new(false);
    let list = br#"{"action":"list","section":0,"offset":0}"#;
    let read = br#"{"action":"read","paragraph":{"section":0,"index":0},"start":0,"count":3}"#;
    let mut run = approve();
    assert_eq!(run.step(preview, &cancelled, |request| {
        assert_eq!(serde_json::from_slice::<Value>(request).unwrap(), json!({"observation":{"kind":"start"}}));
        Ok(list.to_vec())
    }), Ok(Progress::AwaitingAction));
    assert_eq!(run.step(preview, &cancelled, |request| {
        assert_eq!(serde_json::from_slice::<Value>(request).unwrap(), json!({"observation":{
            "kind":"list","paragraphs":[paragraph]
        }}));
        Err(PlannerFailure::TemporarilyUnavailable)
    }), Ok(Progress::RetryPending));
    assert_eq!(run.step(preview, &cancelled, |_| Ok(read.to_vec())), Ok(Progress::AwaitingAction));
    assert_eq!(run.step(preview, &cancelled, |request| {
        assert_eq!(serde_json::from_slice::<Value>(request).unwrap(), json!({"observation":{
            "kind":"read","paragraph":paragraph,"start":0,"end":3,"text":"승인🧩"
        }}));
        Ok(br#"{"action":"complete"}"#.to_vec())
    }), Ok(Progress::Confirmed));

    for (reply, expected) in [
        (br#"{"action":"list","section":0,"offset":0,"path":"extra"}"#.as_slice(), PlannerFailure::InvalidResponse),
        (br#"{"action":"list","section":0,"section":0,"offset":0}"#, PlannerFailure::InvalidResponse),
        (br#"{"action":"write","text":"extra"}"#, PlannerFailure::InvalidResponse),
        (br#"{"action":"complete","text":"extra"}"#, PlannerFailure::InvalidResponse),
        (br#"{"action":"read","paragraph":{"section":0,"index":1},"start":0,"count":3}"#, PlannerFailure::Refused),
        (br#"{"action":"read","paragraph":{"section":0,"index":0},"start":0,"count":4}"#, PlannerFailure::Refused),
    ] {
        let mut run = approve();
        run.step(preview, &cancelled, |_| Ok(list.to_vec())).unwrap();
        assert_eq!(run.step(preview, &cancelled, |_| Ok(reply.to_vec())), Err(ReadLoopError::PlannerFailed(expected)));
        assert_eq!(run.step(preview, &cancelled, |_| panic!("closed")), Err(ReadLoopError::Closed));
    }

    let mut early = approve();
    assert_eq!(early.step(preview, &cancelled, |_| Ok(br#"{"action":"complete"}"#.to_vec())),
        Err(ReadLoopError::InvalidSequence));
    let mut oversized = approve();
    assert_eq!(oversized.step(preview, &cancelled, |_| Ok(vec![b' '; MAX_REPLY_BYTES + 1])),
        Err(ReadLoopError::PlannerFailed(PlannerFailure::InvalidResponse)));
    let mut retry = approve();
    assert_eq!(retry.step(preview, &cancelled, |_| Err(PlannerFailure::TemporarilyUnavailable)), Ok(Progress::RetryPending));
    assert_eq!(retry.step(preview, &cancelled, |_| Err(PlannerFailure::TemporarilyUnavailable)), Err(ReadLoopError::RetryLimit));
    let mut stopped = approve();
    stopped.step(preview, &cancelled, |_| Ok(list.to_vec())).unwrap();
    cancelled.store(true, std::sync::atomic::Ordering::Release);
    assert_eq!(stopped.step(preview, &cancelled, |_| panic!("cancelled request")), Err(ReadLoopError::Cancelled));

    let mut stale = approve();
    let active = AtomicBool::new(false);
    stale.step(preview, &active, |_| Ok(list.to_vec())).unwrap();
    stale
}
