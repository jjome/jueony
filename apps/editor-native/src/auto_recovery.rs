use crate::profile_directory::{ProfileArea, ProfileDirectory, ProfileError};
use jueony_editor_native::{DocumentError, DocumentVersion, DraftId, DraftRecovery, DraftSnapshot, RecoveryScopeError, RecoveryScopePin};
use jueony_editor_native::view_preferences::AutoRecoverySchedule;
use jueony_editor_native::workspaces::WorkspaceStore;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

fn log_recovery_error(error: jueony_editor_native::DraftRecoveryError) {
    eprintln!("jueony-auto-recovery {}", error.diagnostic());
}

/// Settles protected conversions that a crash interrupted before any draft is offered, so the
/// plain drafts of an original that is already protected are gone from the start-up choice.
/// Returns a notice when an original could not be identified and its drafts were kept.
pub(crate) fn settle_protected_conversions(location: &ProfileDirectory) -> Option<&'static str> {
    let root = location.recovery_root().existing().ok()??;
    match jueony_editor_native::resume_protected_conversions(&root) {
        Ok(outcomes) if outcomes.iter().any(|outcome| {
            matches!(outcome, jueony_editor_native::ConversionResume::Unresolved { .. })
        }) => Some("암호 원본 전환을 마치지 못한 문서가 있습니다. 원본을 확인할 수 있을 때까지 그 자동 복구본을 그대로 둡니다. \
            파일 > 중단된 암호 전환 기록 정리에서 기록을 버릴 수 있습니다."),
        Ok(_) => None,
        Err(error) => {
            eprintln!("jueony-auto-recovery phase=ConversionResume error={error:?}");
            Some("암호 원본 전환 기록을 확인하지 못했습니다. 자동 복구본은 그대로 둡니다.")
        }
    }
}

#[cfg(test)]
const QUIET_PERIOD: Duration = Duration::from_secs(AutoRecoverySchedule::NATIVE_IDLE_SECONDS as u64);
const RETRY_PERIOD: Duration = Duration::from_secs(15);

pub(crate) struct AutoRecovery {
    location: ProfileDirectory,
    observed: Option<ObservedDraft>,
    published: Option<(DocumentVersion, DraftId)>,
    published_typed: u64,
    sent: Option<PublishJob>,
    retry_after: Option<Instant>,
    activation: Option<(u64, u64)>,
    #[cfg(test)]
    pub(crate) after_v3: Option<Box<dyn FnOnce() + Send>>,
}

#[derive(Clone, Copy)]
struct ObservedDraft {
    version: DocumentVersion,
    /// What is typed outside the document itself (an editing screen or a memo box); 0 for nothing.
    typed: u64,
    first_pending: Instant,
    last_edit: Instant,
}

struct PublishJob {
    version: DocumentVersion,
    typed: u64,
    captured_at: Instant,
    /// `Err(Some(_))` when the original's pinned recovery scope refused the draft.
    worker: JoinHandle<Result<DraftId, Option<RecoveryScopeError>>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RecoveryUpdate {
    Idle,
    Published,
    Failed,
    /// The original's pinned recovery scope refused the draft: another store holds its drafts,
    /// or the original is being or has been converted to a protected file.
    OutOfScope(RecoveryScopeError),
}

impl RecoveryUpdate {
    /// What the window tells the user when the recovery scope refused a draft.
    pub(crate) fn scope_notice(error: RecoveryScopeError) -> &'static str {
        match error {
            RecoveryScopeError::Moved =>
                "이 원본의 자동 복구본은 다른 업무 창에서 저장합니다. 이 창에서는 자동 복구본을 저장하지 않습니다.",
            RecoveryScopeError::Converting | RecoveryScopeError::Protected =>
                "이 원본은 암호 원본으로 바뀌어 평문 자동 복구본을 저장하지 않습니다.",
            RecoveryScopeError::Abandoned =>
                "이 원본의 중단된 암호 전환 기록을 버려, 평문 자동 복구본을 계속 저장하지 않습니다.",
            _ => "이 원본의 자동 복구 범위를 확인하지 못해 자동 복구본을 저장하지 않았습니다.",
        }
    }
}

impl AutoRecovery {
    pub(crate) fn location(&self) -> &ProfileDirectory {
        &self.location
    }
    pub(crate) fn new(location: ProfileDirectory) -> Self {
        let activation = location.recovery_workspace().and_then(|workspace| {
            let path = location.with_area(ProfileArea::Workspaces).existing().ok()??;
            let state = WorkspaceStore::open(&path).ok()?;
            (state.state().active_workspace()?.get() == workspace)
                .then_some((workspace, state.state().revision()))
        });
        Self::with_activation(location, activation)
    }

    fn with_activation(location: ProfileDirectory, activation: Option<(u64, u64)>) -> Self {
        Self { location, observed: None, published: None, published_typed: 0, sent: None, retry_after: None, activation,
            #[cfg(test)]
            after_v3: None,
        }
    }

    /// Removes the draft published for the document, waiting for one still being written. The next
    /// due draft is a new one.
    pub(crate) fn discard_published(&mut self) {
        if let Some(job) = self.sent.take() {
            let version = job.version;
            if let Ok(Ok(id)) = job.worker.join() {
                self.published = Some((version, id));
            }
        }
        let Some((_, id)) = self.published.take() else { return };
        if let Ok(Some(directory)) = self.location.existing() {
            if let Ok(store) = DraftRecovery::open(&directory) {
                let _ = store.discard(&id);
            }
        }
    }

    pub(crate) fn for_another_document(&self) -> Self {
        Self::with_activation(self.location.clone(), self.activation)
    }

    #[cfg(test)]
    pub(crate) fn has_published(&self, version: DocumentVersion) -> bool {
        self.published.as_ref().is_some_and(|(saved, _)| *saved == version)
    }

    #[cfg(test)]
    pub(crate) fn poll(
        &mut self,
        now: Instant,
        dirty: Option<DocumentVersion>,
        capture: impl FnOnce(DocumentVersion) -> Result<DraftSnapshot, DocumentError>,
    ) -> RecoveryUpdate {
        self.poll_with_schedule(now, dirty, AutoRecoverySchedule::DEFAULT, capture)
    }

    pub(crate) fn poll_with_schedule(
        &mut self,
        now: Instant,
        dirty: Option<DocumentVersion>,
        schedule: AutoRecoverySchedule,
        capture: impl FnOnce(DocumentVersion) -> Result<DraftSnapshot, DocumentError>,
    ) -> RecoveryUpdate {
        self.poll_typed(now, dirty, 0, schedule, capture)
    }

    /// [`Self::poll_with_schedule`] with a stamp of what is being typed outside the document itself:
    /// another stamp is another draft of the same version.
    pub(crate) fn poll_typed(
        &mut self, now: Instant, dirty: Option<DocumentVersion>, typed: u64, schedule: AutoRecoverySchedule,
        capture: impl FnOnce(DocumentVersion) -> Result<DraftSnapshot, DocumentError>,
    ) -> RecoveryUpdate {
        let update = self.finish(now);
        if dirty.is_none() && self.published_typed != 0 && self.sent.is_none() {
            // What was typed was taken back or is saved with the document.
            self.discard_published();
            self.published_typed = 0;
        }
        let dirty = dirty.filter(|_| schedule.enabled());
        if self.observed.map(|observed| (observed.version, observed.typed)) != dirty.map(|version| (version, typed)) {
            self.observed = dirty.map(|version| {
                let first_pending = self.observed.filter(|observed| {
                    observed.version.document == version.document
                        && self.published.as_ref().is_none_or(|(saved, _)| *saved != observed.version || self.published_typed != observed.typed)
                }).map_or(now, |observed| observed.first_pending);
                ObservedDraft { version, typed, first_pending, last_edit: now }
            });
            self.retry_after = None;
        }
        let Some(ObservedDraft { version, typed, first_pending, last_edit }) = self.observed else { return update };
        let periodic_due = schedule.periodic_minutes().is_some_and(|minutes| {
            now.saturating_duration_since(first_pending) >= Duration::from_secs(u64::from(minutes) * 60)
        });
        let idle_due = schedule.idle_seconds().is_some_and(|seconds| {
            now.saturating_duration_since(last_edit) >= Duration::from_secs(u64::from(seconds))
        });
        if !(periodic_due || idle_due)
            || self.sent.is_some()
            || self.retry_after.is_some_and(|retry| now < retry)
            || self.published.as_ref().is_some_and(|(saved, _)| *saved == version && self.published_typed == typed)
        {
            return update;
        }

        let Ok(mut snapshot) = capture(version) else {
            self.retry_after = Some(now + RETRY_PERIOD);
            return RecoveryUpdate::Failed;
        };
        if let Some(mut metadata) = snapshot.metadata().cloned() {
            metadata.workspace_id = self.location.recovery_workspace();
            snapshot = snapshot.with_metadata(metadata);
        }
        let previous = self.published.as_ref()
            .filter(|(saved, _)| saved.document == version.document)
            .map(|(_, id)| id.clone());
        // The store never overwrites a version with other bytes: what is typed outside the document
        // goes into a new draft, which then takes the place of the one before it.
        let same_version = self.published.as_ref().is_some_and(|(saved, _)| *saved == version);
        let location = self.location.clone();
        let activation = self.activation;
        #[cfg(test)]
        let after_v3 = self.after_v3.take();
        let worker = thread::Builder::new().name("jueony-auto-recovery".into()).spawn(move || {
            let directory = location.ensure().map_err(|error| {
                let io = match &error {
                    ProfileError::File(error) => Some(error),
                    _ => None,
                };
                eprintln!("jueony-auto-recovery phase=ProfileDirectory io_kind={:?} os_code={:?}",
                    io.map(std::io::Error::kind), io.and_then(std::io::Error::raw_os_error));
            }).map_err(|()| None::<RecoveryScopeError>)?;
            let store = DraftRecovery::open(&directory).map_err(log_recovery_error).map_err(|()| None::<RecoveryScopeError>)?;
            let publish = || match store.publish(previous.as_ref().filter(|_| !same_version), &snapshot) {
                Err(error) if error.is_missing_entry() => store.publish(None, &snapshot),
                Ok(id) if same_version => {
                    if let Some(previous) = &previous {
                        let _ = store.discard(previous);
                    }
                    Ok(id)
                }
                result => result,
            }.map_err(log_recovery_error).map_err(|()| None::<RecoveryScopeError>);
            // A draft of a saved original is published only inside that original's pinned
            // recovery scope, so a protected conversion can see and stop every plain draft of it.
            let id = match snapshot.source_scope() {
                Some(key) => {
                    let root = location.recovery_root().ensure().map_err(|_| None::<RecoveryScopeError>)?;
                    RecoveryScopePin::pin(&root, &directory, key)
                        .and_then(|pin| pin.publish_if_current(publish))
                        .map_err(|error| {
                            eprintln!("jueony-auto-recovery phase=Scope error={error:?}");
                            Some(error)
                        })??
                }
                None => publish()?,
            };
            #[cfg(test)]
            if let Some(after_v3) = after_v3 {
                after_v3();
            }
            if let Some((workspace, generation)) = activation {
                store.publish_prepared_selection(&id, &snapshot, || {
                    let path = location.with_area(ProfileArea::Workspaces).existing().ok()??;
                    WorkspaceStore::open(&path).ok()?.guard_recovery_activation(workspace, generation)
                });
            }
            Ok(id)
        });
        match worker {
            Ok(worker) => {
                self.sent = Some(PublishJob { version, typed, captured_at: now, worker });
                update
            }
            Err(_) => {
                self.retry_after = Some(now + RETRY_PERIOD);
                RecoveryUpdate::Failed
            }
        }
    }

    fn finish(&mut self, now: Instant) -> RecoveryUpdate {
        if !self.sent.as_ref().is_some_and(|job| job.worker.is_finished()) {
            return RecoveryUpdate::Idle;
        }
        let Some(job) = self.sent.take() else { return RecoveryUpdate::Idle };
        match job.worker.join() {
            Ok(Err(Some(scope))) => {
                self.retry_after = Some(now + RETRY_PERIOD);
                RecoveryUpdate::OutOfScope(scope)
            }
            Ok(Ok(id)) => {
                self.published = Some((job.version, id));
                self.published_typed = job.typed;
                if let Some(observed) = self.observed.as_mut()
                    && observed.version.document == job.version.document && (observed.version, observed.typed) != (job.version, job.typed)
                {
                    observed.first_pending = observed.first_pending.max(job.captured_at);
                }
                self.retry_after = None;
                RecoveryUpdate::Published
            }
            _ => {
                self.retry_after = Some(now + RETRY_PERIOD);
                RecoveryUpdate::Failed
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_directory::ProfileArea;
    use jueony_editor_native::{DocumentFormat, DraftRecoveryMetadata, Paragraph, ReplaceText, TextRange, open};

    const BODY: Paragraph = Paragraph { section: 0, index: 0 };

    fn finish(job: &mut AutoRecovery, now: Instant) -> RecoveryUpdate {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            let update = job.finish(now);
            if update != RecoveryUpdate::Idle {
                return update;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("recovery worker did not finish");
    }

    #[test]
    fn published_metadata_uses_the_pinned_recovery_workspace() {
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};

        let base = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(base.path(), ProfileArea::Recovery).unwrap();
        let workspaces = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&workspaces).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무".into() }).unwrap();
        let workspace = store.state().active_workspace().unwrap().get();
        let location = profile.scope_recovery().unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "나중에 선택한 업무".into() }).unwrap();
        assert_ne!(store.state().active_workspace().unwrap().get(), workspace);
        let mut recovery = AutoRecovery::new(location.clone());
        let mut editor = open();
        let version = editor.create_document().unwrap();
        let mut metadata = DraftRecoveryMetadata {
            workspace_id: None, display_name: "합성 초안".into(), dirty: true, captured_at_ms: 42,
        };
        let now = Instant::now();
        recovery.poll(now, Some(version), |_| panic!("captured before quiet period"));
        let later = now + QUIET_PERIOD;
        recovery.poll(later, Some(version), |version| {
            Ok(DraftSnapshot::capture(&editor, version, DocumentFormat::Hwpx)?.with_metadata(metadata.clone()))
        });
        assert_eq!(finish(&mut recovery, later), RecoveryUpdate::Published);
        let recovery = DraftRecovery::open(&location.existing().unwrap().unwrap()).unwrap();
        let drafts = recovery.drafts().unwrap();
        assert_eq!(drafts.len(), 1);
        metadata.workspace_id = Some(workspace);
        assert_eq!(recovery.read(&drafts[0]).unwrap().unwrap().metadata(), Some(&metadata));
    }

    #[test]
    fn quiet_edits_publish_one_reference_and_advance_it_to_the_latest_revision() {
        let base = tempfile::tempdir().unwrap();
        let path = ProfileDirectory::from_local_app_data(base.path(), ProfileArea::Recovery).unwrap();
        let mut recovery = AutoRecovery::new(path.clone());
        let mut editor = open();
        let start = editor.create_document().unwrap();
        let body = editor.replace_text(ReplaceText {
            version: start,
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: "한",
        }).unwrap();
        let now = Instant::now();
        assert_eq!(recovery.poll(now, None, |_| panic!("saved document captured")), RecoveryUpdate::Idle);
        recovery.poll(now, Some(body), |_| panic!("captured without a quiet period"));
        assert!(path.existing().unwrap().is_none());
        let later = now + QUIET_PERIOD;
        recovery.poll(later, Some(body), |version| DraftSnapshot::capture(&editor, version, DocumentFormat::Hwpx));
        assert_eq!(finish(&mut recovery, later), RecoveryUpdate::Published);
        let store = DraftRecovery::open(&path.existing().unwrap().unwrap()).unwrap();
        let existing = store.drafts().unwrap();
        assert_eq!(existing.len(), 1);
        recovery.poll(later + QUIET_PERIOD, Some(body), |_| panic!("same version recaptured"));

        let updated = editor.replace_text(ReplaceText {
            version: body,
            range: TextRange { paragraph: BODY, bytes: 3..3 },
            replacement: "글",
        }).unwrap();
        recovery.poll(later, Some(updated), |_| panic!("new revision captured early"));
        recovery.poll(later + QUIET_PERIOD, Some(updated), |version| DraftSnapshot::capture(&editor, version, DocumentFormat::Hwpx));
        assert_eq!(finish(&mut recovery, later + QUIET_PERIOD), RecoveryUpdate::Published);
        assert_eq!(store.drafts().unwrap(), existing);
        let mut restored_editor = open();
        let restored = store.read(&existing[0]).unwrap().unwrap().restore(&mut restored_editor).unwrap();
        assert_eq!(restored_editor.paragraph(restored, BODY).unwrap(), "한글");

        assert!(store.discard(&existing[0]).unwrap());
        let next = later + 2 * QUIET_PERIOD;
        recovery.poll(next, Some(updated), |_| panic!("discarded revision automatically recreated"));
        assert!(store.drafts().unwrap().is_empty());

        let after_discard = editor.replace_text(ReplaceText {
            version: updated,
            range: TextRange { paragraph: BODY, bytes: 6..6 },
            replacement: " 끝",
        }).unwrap();
        recovery.poll(next, Some(after_discard), |_| panic!("new revision captured early"));
        recovery.poll(next + QUIET_PERIOD, Some(after_discard), |version| {
            DraftSnapshot::capture(&editor, version, DocumentFormat::Hwpx)
        });
        assert_eq!(finish(&mut recovery, next + QUIET_PERIOD), RecoveryUpdate::Published);
        let recreated = store.drafts().unwrap();
        assert_eq!(recreated.len(), 1);
        assert_ne!(recreated, existing);
        let restored = store.read(&recreated[0]).unwrap().unwrap().restore(&mut restored_editor).unwrap();
        assert_eq!(restored_editor.paragraph(restored, BODY).unwrap(), "한글 끝");
    }

    #[cfg(windows)]
    #[test]
    fn a_saved_original_publishes_drafts_only_in_its_pinned_recovery_store() {
        let base = tempfile::tempdir().unwrap();
        let root = ProfileDirectory::from_local_app_data(base.path(), ProfileArea::Recovery).unwrap();
        let workspace = root.for_recovery_workspace(4);
        let mut editor = open();
        let start = editor.create_document().unwrap();
        editor.save_new_file(start, base.path().join("원본.hwpx")).unwrap();
        let body = editor.replace_text(ReplaceText {
            version: start, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: "범위",
        }).unwrap();
        let now = Instant::now();
        let later = now + QUIET_PERIOD;

        let mut pinned_window = AutoRecovery::with_activation(workspace, None);
        pinned_window.poll(now, Some(body), |_| panic!("captured before quiet period"));
        pinned_window.poll(later, Some(body), |version| DraftSnapshot::capture(&editor, version, DocumentFormat::Hwpx));
        assert_eq!(finish(&mut pinned_window, later), RecoveryUpdate::Published);

        // A window scoped to another store may not add plain drafts of the same original.
        let mut other_window = AutoRecovery::with_activation(root.clone(), None);
        other_window.poll(now, Some(body), |_| panic!("captured before quiet period"));
        other_window.poll(later, Some(body), |version| DraftSnapshot::capture(&editor, version, DocumentFormat::Hwpx));
        assert_eq!(finish(&mut other_window, later), RecoveryUpdate::OutOfScope(RecoveryScopeError::Moved));
        let root_store = root.existing().unwrap().unwrap();
        assert!(DraftRecovery::open(&root_store).unwrap().drafts().unwrap().is_empty());
        assert!(RecoveryUpdate::scope_notice(RecoveryScopeError::Moved).contains("다른 업무 창"));
    }

    #[cfg(windows)]
    #[test]
    fn startup_keeps_drafts_and_warns_when_an_interrupted_conversion_cannot_be_settled() {
        let base = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(base.path(), ProfileArea::Recovery).unwrap();
        assert_eq!(settle_protected_conversions(&profile), None);
        let root = profile.ensure().unwrap();
        let mut editor = open();
        let version = editor.create_document().unwrap();
        let original = base.path().join("원본.hwp");
        editor.save_new_file(version, original.clone()).unwrap();
        let key = editor.recovery_scope_key(version).unwrap();
        RecoveryScopePin::pin(&root, &root, key).unwrap().begin_conversion(&original).unwrap();
        assert_eq!(settle_protected_conversions(&profile), None, "a plain original reverts the conversion quietly");
        RecoveryScopePin::pin(&root, &root, key).unwrap().begin_conversion(&original).unwrap();
        std::fs::remove_file(&original).unwrap();
        assert!(settle_protected_conversions(&profile).is_some_and(|notice| notice.contains("암호 원본 전환")));
    }
}

#[cfg(test)]
#[path = "auto_recovery_g035_test.rs"]
mod g035_test;
