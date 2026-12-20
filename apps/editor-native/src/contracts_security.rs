//! Engine contract for protected documents: passwords, 배포용 문서, protected personal details and
//! document scripts. It extends `DocumentEngine` as `contracts_queries.rs` does.
use super::{DocumentEngine, DocumentError, DocumentFormat};
use crate::document_security::{DistributionLimits, DocumentScript, PrivateDetail, PrivateField};

pub(crate) trait DocumentSecurityEngine: DocumentEngine {
    /// Opens a document protected by a password for normal editing.
    fn open_protected(&self, bytes: &[u8], format: DocumentFormat, password: &[u8]) -> Result<Self::Document, DocumentError>;

    /// The document as a file only `password` opens, checked by opening it again.
    fn encode_protected(&self, document: &Self::Document, format: DocumentFormat, password: &[u8]) -> Result<Vec<u8>, DocumentError>;

    /// A 배포용 문서 to show, with its limits; None for any other file.
    fn open_distribution(&self, bytes: &[u8]) -> Result<Option<(Self::Document, DistributionLimits)>, DocumentError>;

    /// The ordinary document in the 배포용 문서 `bytes`, given its password.
    fn release_distribution(&self, bytes: &[u8], password: &str) -> Result<Self::Document, DocumentError>;

    fn encode_distribution(&self, document: &Self::Document, password: &str, limits: DistributionLimits) -> Result<Vec<u8>, DocumentError>;

    fn write_protection(&self, document: &Self::Document) -> Option<String>;
    fn set_write_protection(&self, document: &mut Self::Document, record: Option<&str>);

    fn private_fields(&self, document: &Self::Document) -> Vec<PrivateField>;
    /// The stretches of the characters `bytes` at `place` that can be protected.
    fn protectable_text(
        &self, document: &Self::Document, place: &crate::story_edits::StoryAddress, bytes: &std::ops::Range<usize>,
    ) -> Vec<std::ops::Range<usize>>;
    fn protect_private(&self, document: &mut Self::Document, details: &[PrivateDetail]) -> Result<(), DocumentError>;
    fn release_private(&self, document: &mut Self::Document, originals: &[Option<String>]) -> Result<(), DocumentError>;
    fn reseal_private(&self, document: &mut Self::Document, sealed: &[Option<String>]) -> Result<(), DocumentError>;

    fn document_scripts(&self, document: &Self::Document) -> Vec<DocumentScript>;
}
