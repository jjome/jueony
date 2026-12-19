//! Undoable protection of personal details, and the 쓰기 암호 record, which is no edit: undo never
//! brings back a removed password or takes a new one away.
use super::{EngineDocument, Editing};
use crate::contracts::{DocumentError, DocumentSecurityEngine};
use crate::document_security::PrivateDetail;
use crate::model::DocumentVersion;

impl<E: DocumentSecurityEngine> Editing<E> {
    pub(crate) fn protect_private(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, details: &[PrivateDetail],
    ) -> Result<DocumentVersion, DocumentError> {
        self.private_change(document, version, |engine, document| engine.protect_private(document, details))
    }

    pub(crate) fn release_private(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, originals: &[Option<String>],
    ) -> Result<DocumentVersion, DocumentError> {
        self.private_change(document, version, |engine, document| engine.release_private(document, originals))
    }

    pub(crate) fn reseal_private(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, sealed: &[Option<String>],
    ) -> Result<DocumentVersion, DocumentError> {
        self.private_change(document, version, |engine, document| engine.reseal_private(document, sealed))
    }

    fn private_change(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        change: impl FnOnce(&E, &mut E::Document) -> Result<(), DocumentError>,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, change).map(|(version, ())| version)
    }

    pub(crate) fn set_write_protection(&self, document: &mut EngineDocument<E>, record: Option<&str>) {
        self.engine.set_write_protection(&mut document.document, record);
    }
}
