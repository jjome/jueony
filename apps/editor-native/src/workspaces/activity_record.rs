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

/// Holds the exact record and active context presented by a separate recording review.
pub struct ActivityRecordReview {
    profile: PathBuf,
    workspace: WorkspaceId,
    thread: ThreadId,
    revision: u64,
    snapshot: (LinkedFileIdentity, [u8; 32]),
    record: ActivityRecord,
}

pub struct ApprovedActivityRecord(ActivityRecordReview);

impl ActivityRecordReview {
    pub fn record(&self) -> &ActivityRecord { &self.record }

    /// Call only in response to the user's separate activity recording decision.
    pub fn approve(self) -> ApprovedActivityRecord { ApprovedActivityRecord(self) }
}

impl WorkspaceStore {
    pub fn review_activity_record(
        &self, workspace: WorkspaceId, thread: ThreadId, record: ActivityRecord,
    ) -> Result<ActivityRecordReview, WorkspaceStoreError> {
        if !record.is_valid() {
            return Err(WorkspaceStoreError::Command(WorkspaceError::InvalidActivity));
        }
        let state = self.state();
        if state.active_workspace() != Some(workspace)
            || state.workspace(workspace).is_none_or(|owner| owner.active_thread() != thread)
        {
            return Err(WorkspaceStoreError::Command(WorkspaceError::InactiveChat));
        }
        Ok(ActivityRecordReview {
            profile: self.directory().to_owned(), workspace, thread, revision: state.revision(),
            snapshot: self.activity_snapshot()?, record,
        })
    }

    pub fn append_approved_activity(
        &mut self, approved: ApprovedActivityRecord,
    ) -> Result<WorkspaceChange, WorkspaceStoreError> {
        let ActivityRecordReview { profile, workspace, thread, revision, snapshot, record } = approved.0;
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
