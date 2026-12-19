//! 변경 내용 추적 and the versions kept in a document, as edits with undo.

use super::*;
use crate::tracked_changes::{DocumentDifference, KeptVersion, LineBox, TrackChoice, TrackStatus, TrackView, TrackedChange};

impl<E: DocumentEngine> Editing<E> {
    pub(crate) fn track_status(&self, document: &EngineDocument<E>) -> TrackStatus {
        self.engine.track_status(&document.document)
    }

    pub(crate) fn tracked_changes(&self, document: &EngineDocument<E>) -> Vec<TrackedChange> {
        self.engine.tracked_changes(&document.document)
    }

    pub(crate) fn place_boxes(&self, document: &EngineDocument<E>, place: &[usize], start: usize, end: usize) -> Vec<LineBox> {
        self.engine.place_boxes(&document.document, place, start, end)
    }

    pub(crate) fn past_tracked_deletion(&self, document: &EngineDocument<E>, at: DocumentSourceLocation, byte: usize, back: bool) -> Option<usize> {
        self.engine.past_tracked_deletion(&document.document, at, byte, back)
    }

    pub(crate) fn document_differences(&self, old: &EngineDocument<E>, new: &EngineDocument<E>) -> Vec<DocumentDifference> {
        self.engine.document_differences(&old.document, &new.document)
    }

    /// An edit tracking must not look at: it changes the marks or the versions themselves.
    fn record_marks<Outcome>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        change: impl FnOnce(&E, &mut E::Document) -> Result<(Outcome, bool), DocumentError>,
    ) -> Result<(DocumentVersion, Outcome), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let next = version.next().ok_or(DocumentError::RevisionExhausted)?;
        #[cfg(windows)]
        let _policy = document.hold_edit_policy()?;
        let previous = self.engine.checkpoint(&mut document.document)?;
        match change(&self.engine, &mut document.document) {
            Ok((outcome, changed)) => {
                if changed {
                    document.history.record_edit(previous);
                    document.version = next;
                }
                Ok((document.version(), outcome))
            }
            Err(error) => {
                self.engine.restore(&mut document.document, &previous)?;
                Err(error)
            }
        }
    }

    pub(crate) fn set_tracking(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, on: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.record_marks(document, version, |engine, doc| {
            let changed = engine.track_status(doc).recording != on;
            if changed {
                engine.set_tracking(doc, on)?;
            }
            Ok(((), changed))
        }).map(|(version, ())| version)
    }

    pub(crate) fn set_track_password(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, password: Option<&str>,
    ) -> Result<DocumentVersion, DocumentError> {
        self.record_marks(document, version, |engine, doc| engine.set_track_password(doc, password).map(|()| ((), true)))
            .map(|(version, ())| version)
    }

    pub(crate) fn track_password_matches(&self, document: &EngineDocument<E>, password: &str) -> bool {
        self.engine.track_password_matches(&document.document, password)
    }

    /// Shows the document in another view. The pages change, so the revision does; there is
    /// nothing to undo.
    pub(crate) fn set_track_view(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, view: TrackView,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if self.engine.track_status(&document.document).view == view {
            return Ok(version);
        }
        let next = version.next().ok_or(DocumentError::RevisionExhausted)?;
        // A view that cannot be made leaves every change shown; the pages changed either way.
        let _ = self.engine.set_track_view(&mut document.document, view);
        document.version = next;
        Ok(next)
    }

    pub(crate) fn resolve_tracked(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, choice: &TrackChoice, apply: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.record_marks(document, version, |engine, doc| engine.resolve_tracked(doc, choice, apply).map(|changed| ((), changed)))
            .map(|(version, ())| version)
    }

    pub(crate) fn kept_versions(&self, document: &EngineDocument<E>) -> Vec<KeptVersion> {
        self.engine.kept_versions(&document.document)
    }

    pub(crate) fn keep_version(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, kept: &KeptVersion, format: DocumentFormat,
    ) -> Result<DocumentVersion, DocumentError> {
        self.record_marks(document, version, |engine, doc| engine.keep_version(doc, kept, format).map(|()| ((), true)))
            .map(|(version, ())| version)
    }

    pub(crate) fn remove_version(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, number: u32,
    ) -> Result<DocumentVersion, DocumentError> {
        self.record_marks(document, version, |engine, doc| engine.remove_version(doc, number).map(|changed| ((), changed)))
            .map(|(version, ())| version)
    }

    pub(crate) fn set_version_auto_save(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, on: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.record_marks(document, version, |engine, doc| engine.set_version_auto_save(doc, on).map(|changed| ((), changed)))
            .map(|(version, ())| version)
    }

    pub(crate) fn version_bytes(&self, document: &EngineDocument<E>, number: u32) -> Result<Vec<u8>, DocumentError> {
        self.engine.version_bytes(&document.document, number)
    }
}
