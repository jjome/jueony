//! 변경 내용 추적, 문서 비교 and the versions kept in a document, for the windows.

use super::*;
use crate::tracked_changes::{DocumentDifference, KeptVersion, LineBox, TrackChoice, TrackStatus, TrackView, TrackedChange};

impl Jueony {
    pub fn track_status(&self, version: DocumentVersion) -> Result<TrackStatus, DocumentError> {
        let (editing, document) = self.host.tracked_document(version)?;
        Ok(editing.track_status(document))
    }

    pub fn tracked_changes(&self, version: DocumentVersion) -> Result<Vec<TrackedChange>, DocumentError> {
        let (editing, document) = self.host.tracked_document(version)?;
        Ok(editing.tracked_changes(document))
    }

    /// The lines the characters `start..end` of the paragraph at `place` cover.
    pub fn place_boxes(&self, version: DocumentVersion, place: &[usize], start: usize, end: usize) -> Result<Vec<LineBox>, DocumentError> {
        let (editing, document) = self.host.tracked_document(version)?;
        Ok(editing.place_boxes(document, place, start, end))
    }

    /// 변경 내용 추적: records edits from now on, or stops.
    pub fn set_tracking(&mut self, version: DocumentVersion, on: bool) -> Result<DocumentVersion, DocumentError> {
        let (editing, document) = self.host.tracking_document(version)?;
        editing.set_tracking(document, version, on)
    }

    /// Shows the document in another 변경 내용 보기. The pages change; there is nothing to undo.
    pub fn set_track_view(&mut self, version: DocumentVersion, view: TrackView) -> Result<DocumentVersion, DocumentError> {
        let (editing, document) = self.host.tracking_document(version)?;
        editing.set_track_view(document, version, view)
    }

    /// 변경 내용 보호: sets the password, or takes it away.
    pub fn set_track_password(&mut self, version: DocumentVersion, password: Option<&str>) -> Result<DocumentVersion, DocumentError> {
        let (editing, document) = self.host.tracking_document(version)?;
        editing.set_track_password(document, version, password)
    }

    pub fn track_password_matches(&self, version: DocumentVersion, password: &str) -> Result<bool, DocumentError> {
        let (editing, document) = self.host.tracked_document(version)?;
        Ok(editing.track_password_matches(document, password))
    }

    /// 변경 내용 적용 (`apply`) or 적용 안 함. The same version back means nothing was there to change.
    pub fn resolve_tracked(
        &mut self, version: DocumentVersion, choice: &TrackChoice, apply: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let (editing, document) = self.host.tracking_document(version)?;
        editing.resolve_tracked(document, version, choice, apply)
    }

    /// The byte past the shown deletion right behind (`back`) or in front of a caret.
    pub fn past_tracked_deletion(&self, version: DocumentVersion, at: DocumentSourceLocation, byte: usize, back: bool) -> Option<usize> {
        let (editing, document) = self.host.tracked_document(version).ok()?;
        editing.past_tracked_deletion(document, at, byte, back)
    }

    /// 문서 비교: every difference from `old` to `new`, two documents open here.
    pub fn document_differences(&self, old: DocumentVersion, new: DocumentVersion) -> Result<Vec<DocumentDifference>, DocumentError> {
        let (editing, old) = self.host.tracked_document(old)?;
        let (_, new) = self.host.tracked_document(new)?;
        Ok(editing.document_differences(old, new))
    }

    /// 문서 이력 관리: the versions kept inside the document, oldest first.
    pub fn kept_versions(&self, version: DocumentVersion) -> Result<Vec<KeptVersion>, DocumentError> {
        let (editing, document) = self.host.tracked_document(version)?;
        Ok(editing.kept_versions(document))
    }

    pub fn keep_version(
        &mut self, version: DocumentVersion, kept: &KeptVersion, format: DocumentFormat,
    ) -> Result<DocumentVersion, DocumentError> {
        let (editing, document) = self.host.tracking_document(version)?;
        editing.keep_version(document, version, kept, format)
    }

    pub fn remove_version(&mut self, version: DocumentVersion, number: u32) -> Result<DocumentVersion, DocumentError> {
        let (editing, document) = self.host.tracking_document(version)?;
        editing.remove_version(document, version, number)
    }

    pub fn set_version_auto_save(&mut self, version: DocumentVersion, on: bool) -> Result<DocumentVersion, DocumentError> {
        let (editing, document) = self.host.tracking_document(version)?;
        editing.set_version_auto_save(document, version, on)
    }

    /// A kept version as an HWP or HWPX file.
    pub fn version_bytes(&self, version: DocumentVersion, number: u32) -> Result<Vec<u8>, DocumentError> {
        // Like the document itself, a version of a 배포용 문서 becomes no other file.
        self.host.check_export(version)?;
        let (editing, document) = self.host.tracked_document(version)?;
        editing.version_bytes(document, number)
    }
}
