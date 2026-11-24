use crate::profile_directory::ProfileDirectory;
use jueony_editor_native::{DocumentError, DocumentVersion, DraftId, DraftRecovery, DraftSnapshot};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const QUIET_PERIOD: Duration = Duration::from_secs(3);
const RETRY_PERIOD: Duration = Duration::from_secs(15);

pub(crate) struct AutoRecovery {
    location: ProfileDirectory,
    observed: Option<(DocumentVersion, Instant)>,
    published: Option<(DocumentVersion, DraftId)>,
    sent: Option<PublishJob>,
    retry_after: Option<Instant>,
}

struct PublishJob {
    version: DocumentVersion,
    worker: JoinHandle<Option<DraftId>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RecoveryUpdate {
    Idle,
    Published,
    Failed,
}

impl AutoRecovery {
    pub(crate) fn location(&self) -> &ProfileDirectory {
        &self.location
    }
    pub(crate) fn new(location: ProfileDirectory) -> Self {
        Self { location, observed: None, published: None, sent: None, retry_after: None }
    }

    pub(crate) fn for_another_document(&self) -> Self {
        Self::new(self.location.clone())
    }

    pub(crate) fn poll(
        &mut self,
        now: Instant,
        dirty: Option<DocumentVersion>,
        capture: impl FnOnce(DocumentVersion) -> Result<DraftSnapshot, DocumentError>,
    ) -> RecoveryUpdate {
        let update = self.finish(now);
        if self.observed.map(|(version, _)| version) != dirty {
            self.observed = dirty.map(|version| (version, now));
            self.retry_after = None;
        }
        let Some((version, observed_at)) = self.observed else { return update };
        if now.saturating_duration_since(observed_at) < QUIET_PERIOD
            || self.sent.is_some()
            || self.retry_after.is_some_and(|retry| now < retry)
            || self.published.as_ref().is_some_and(|(saved, _)| *saved == version)
        {
            return update;
        }

        let Ok(snapshot) = capture(version) else {
            self.retry_after = Some(now + RETRY_PERIOD);
            return RecoveryUpdate::Failed;
        };
        let previous = self.published.as_ref()
            .filter(|(saved, _)| saved.document == version.document)
            .map(|(_, id)| id.clone());
        let location = self.location.clone();
        let worker = thread::Builder::new().name("jueony-auto-recovery".into()).spawn(move || {
            let directory = location.ensure().ok()?;
            let store = DraftRecovery::open(&directory).ok()?;
            match store.publish(previous.as_ref(), &snapshot) {
                Err(error) if error.is_missing_entry() => store.publish(None, &snapshot).ok(),
                result => result.ok(),
            }
        });
        match worker {
            Ok(worker) => {
                self.sent = Some(PublishJob { version, worker });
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
            Ok(Some(id)) => {
                self.published = Some((job.version, id));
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
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange, open};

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
}
