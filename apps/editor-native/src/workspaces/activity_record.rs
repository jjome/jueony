use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::store::verify_activity_snapshot;
use super::{LinkedFileIdentity, ThreadId, WorkspaceChange, WorkspaceError, WorkspaceId, WorkspaceStore, WorkspaceStoreError};

pub(super) const MAX_ACTIVITY_PER_THREAD: usize = 128;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct ActivityRunId([u8; 16]);

impl ActivityRunId {
    #[cfg(windows)]
    pub fn new() -> std::io::Result<Self> {
        let guid = unsafe { windows::Win32::System::Com::CoCreateGuid() }.map_err(std::io::Error::other)?;
        let mut bytes = [0; 16];
        bytes[..4].copy_from_slice(&guid.data1.to_be_bytes());
        bytes[4..6].copy_from_slice(&guid.data2.to_be_bytes());
        bytes[6..8].copy_from_slice(&guid.data3.to_be_bytes());
        bytes[8..].copy_from_slice(&guid.data4);
        Ok(Self(bytes))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ActivityUsage {
    Unconfirmed,
    Missing,
    Malformed,
    Reported { input_tokens: u64, output_tokens: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityEnd {
    Completed,
    Converged,
    Cancelled,
    Stale,
    InputLimit,
    TimeLimit,
    InvalidResponse,
    RequestFailed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityEditOutcome {
    NotApplied,
    Applied,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ActivityRecord {
    pub run: ActivityRunId,
    pub limit: u8,
    pub calls: Vec<ActivityUsage>,
    pub end: ActivityEnd,
    pub edit: ActivityEditOutcome,
}

impl ActivityRecord {
    pub(super) fn is_valid(&self) -> bool {
        self.run.0 != [0; 16] && (2..=3).contains(&self.limit)
            && self.calls.len() <= usize::from(self.limit)
            && match self.end {
                ActivityEnd::Completed => self.calls.len() == usize::from(self.limit),
                ActivityEnd::Converged => self.calls.len() == 2,
                _ => self.edit == ActivityEditOutcome::NotApplied,
            }
    }
}

/// Pins the original active chat and file across the execution.
pub struct ActivityRecordScope {
    profile: PathBuf,
    workspace: WorkspaceId,
    thread: ThreadId,
    revision: u64,
    snapshot: (LinkedFileIdentity, [u8; 32]),
}

/// Holds the exact record presented by a separate recording review.
pub struct ActivityRecordReview {
    scope: ActivityRecordScope,
    record: ActivityRecord,
}

pub struct ApprovedActivityRecord(ActivityRecordReview);

impl ActivityRecordReview {
    pub fn record(&self) -> &ActivityRecord { &self.record }

    pub fn verify_current(&self, store: &WorkspaceStore) -> Result<(), WorkspaceStoreError> {
        self.scope.verify_current(store)
    }

    /// Call only in response to the user's separate activity recording decision.
    pub fn approve(self) -> ApprovedActivityRecord { ApprovedActivityRecord(self) }
}

impl WorkspaceStore {
    pub fn capture_activity_scope(
        &self, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<ActivityRecordScope, WorkspaceStoreError> {
        let state = self.state();
        if state.active_workspace() != Some(workspace)
            || state.workspace(workspace).is_none_or(|owner| owner.active_thread() != thread)
        {
            return Err(WorkspaceStoreError::Command(WorkspaceError::InactiveChat));
        }
        Ok(ActivityRecordScope {
            profile: self.directory().to_owned(), workspace, thread, revision: state.revision(),
            snapshot: self.activity_snapshot()?,
        })
    }

    pub fn review_activity_record(
        &self, workspace: WorkspaceId, thread: ThreadId, record: ActivityRecord,
    ) -> Result<ActivityRecordReview, WorkspaceStoreError> {
        self.capture_activity_scope(workspace, thread)?.review(self, record)
    }

    pub fn append_approved_activity(
        &mut self, approved: ApprovedActivityRecord,
    ) -> Result<WorkspaceChange, WorkspaceStoreError> {
        let ActivityRecordReview { scope, record } = approved.0;
        let ActivityRecordScope { profile, workspace, thread, revision, snapshot } = scope;
        if self.directory() != profile {
            return Err(WorkspaceStoreError::StaleState);
        }
        self.update(|next| {
            verify_activity_snapshot(&profile, snapshot)?;
            if next.revision() != revision {
                return Err(WorkspaceStoreError::StaleState);
            }
            let change = next.append_activity(workspace, thread, record).map_err(WorkspaceStoreError::Command)?;
            Ok((change, change != WorkspaceChange::Unchanged))
        })
    }
}

impl ActivityRecordScope {
    pub fn directory(&self) -> &std::path::Path { &self.profile }

    pub fn review(self, store: &WorkspaceStore, record: ActivityRecord)
        -> Result<ActivityRecordReview, WorkspaceStoreError>
    {
        if !record.is_valid() {
            return Err(WorkspaceStoreError::Command(WorkspaceError::InvalidActivity));
        }
        self.verify_current(store)?;
        Ok(ActivityRecordReview { scope: self, record })
    }

    fn verify_current(&self, store: &WorkspaceStore) -> Result<(), WorkspaceStoreError> {
        let current = store.capture_activity_scope(self.workspace, self.thread)?;
        if current.profile != self.profile || current.revision != self.revision || current.snapshot != self.snapshot {
            return Err(WorkspaceStoreError::StaleState);
        }
        Ok(())
    }
}

pub(super) const MAX_AGENT_RUNS_PER_THREAD: usize = 64;

/// R10 — one finished N031 agent run as counts and outcomes, stored in its chat only after a
/// separate recording approval. It holds no instruction, document text, reply, path or model name.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentRunActivity {
    pub run: ActivityRunId,
    pub record: crate::agent_run_record::AgentRunRecord,
}

impl AgentRunActivity {
    pub(super) fn is_valid(&self) -> bool {
        self.run.0 != [0; 16] && self.record.is_consistent()
    }
}

/// Holds the exact agent run record presented by a separate recording review.
pub struct AgentRunActivityReview {
    scope: ActivityRecordScope,
    entry: AgentRunActivity,
}

pub struct ApprovedAgentRunActivity(AgentRunActivityReview);

impl AgentRunActivityReview {
    pub fn entry(&self) -> &AgentRunActivity { &self.entry }

    pub fn verify_current(&self, store: &WorkspaceStore) -> Result<(), WorkspaceStoreError> {
        self.scope.verify_current(store)
    }

    /// Call only in response to the user's separate recording decision.
    pub fn approve(self) -> ApprovedAgentRunActivity { ApprovedAgentRunActivity(self) }
}

impl ActivityRecordScope {
    /// Pins an agent run record to the chat, revision and snapshot this scope captured.
    pub fn review_agent_run(self, store: &WorkspaceStore, entry: AgentRunActivity)
        -> Result<AgentRunActivityReview, WorkspaceStoreError>
    {
        if !entry.is_valid() {
            return Err(WorkspaceStoreError::Command(WorkspaceError::InvalidActivity));
        }
        self.verify_current(store)?;
        Ok(AgentRunActivityReview { scope: self, entry })
    }
}

impl WorkspaceStore {
    pub fn append_approved_agent_run(
        &mut self, approved: ApprovedAgentRunActivity,
    ) -> Result<WorkspaceChange, WorkspaceStoreError> {
        let AgentRunActivityReview { scope, entry } = approved.0;
        let ActivityRecordScope { profile, workspace, thread, revision, snapshot } = scope;
        if self.directory() != profile {
            return Err(WorkspaceStoreError::StaleState);
        }
        self.update(|next| {
            verify_activity_snapshot(&profile, snapshot)?;
            if next.revision() != revision {
                return Err(WorkspaceStoreError::StaleState);
            }
            let change = next.append_agent_run(workspace, thread, entry).map_err(WorkspaceStoreError::Command)?;
            Ok((change, change != WorkspaceChange::Unchanged))
        })
    }
}
