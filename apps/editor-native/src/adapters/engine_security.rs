//! The rhwp-wrap implementation of the document protection contract.
use super::*;
use crate::contracts::DocumentSecurityEngine;
use crate::document_security::{DistributionLimits, DocumentScript, PrivateDetail, PrivateField, PrivatePlace};

fn engine_format(format: DocumentFormat) -> rhwp_wrap::DocumentFormat {
    match format {
        DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
        DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
    }
}

fn app_limits(limits: rhwp_wrap::DistributionLimits) -> DistributionLimits {
    DistributionLimits { no_copy: limits.no_copy, no_print: limits.no_print }
}

/// As every document Jueony opens, its 날짜/시간 코드 show today.
fn opened(mut document: Document) -> Document {
    if let Some(now) = local_moment() {
        document.refresh_date_codes(now);
    }
    document
}

impl DocumentSecurityEngine for RhwpWrap {
    fn open_protected(&self, bytes: &[u8], format: DocumentFormat, password: &[u8]) -> Result<Document, DocumentError> {
        rhwp_wrap::open_password_document(bytes, engine_format(format), password).map(opened)
            .map_err(|_| DocumentError::ProtectedDocument)
    }

    fn encode_protected(&self, document: &Document, format: DocumentFormat, password: &[u8]) -> Result<Vec<u8>, DocumentError> {
        document.encode_protected(engine_format(format), password).map_err(encode_error)
    }

    fn open_distribution(&self, bytes: &[u8]) -> Result<Option<(Document, DistributionLimits)>, DocumentError> {
        if rhwp_wrap::distribution_limits(bytes).is_none() {
            return Ok(None);
        }
        let (document, limits) = rhwp_wrap::open_distribution_document(bytes).map_err(open_error)?;
        Ok(Some((document, app_limits(limits))))
    }

    fn release_distribution(&self, bytes: &[u8], password: &str) -> Result<Document, DocumentError> {
        rhwp_wrap::release_distribution_document(bytes, password).map(opened).map_err(open_error)
    }

    fn encode_distribution(&self, document: &Document, password: &str, limits: DistributionLimits) -> Result<Vec<u8>, DocumentError> {
        let limits = rhwp_wrap::DistributionLimits { no_copy: limits.no_copy, no_print: limits.no_print };
        document.encode_distribution(password, limits).map_err(encode_error)
    }

    fn write_protection(&self, document: &Document) -> Option<String> {
        document.write_protection()
    }

    fn set_write_protection(&self, document: &mut Document, record: Option<&str>) {
        document.set_write_protection(record);
    }

    fn private_fields(&self, document: &Document) -> Vec<PrivateField> {
        document.private_fields().into_iter().map(|field| PrivateField { sealed: field.sealed, shown: field.shown }).collect()
    }

    fn protectable_text(
        &self, document: &Document, place: &crate::story_edits::StoryAddress, bytes: &std::ops::Range<usize>,
    ) -> Vec<std::ops::Range<usize>> {
        document.protectable_text(place, bytes)
    }

    fn protect_private(&self, document: &mut Document, details: &[PrivateDetail]) -> Result<(), DocumentError> {
        let details: Vec<rhwp_wrap::PrivateDetail> = details.iter().map(|detail| rhwp_wrap::PrivateDetail {
            place: match &detail.place {
                PrivatePlace::Body(paragraph) => rhwp_wrap::PrivatePlace::Body(body_paragraph(*paragraph)),
                PrivatePlace::Cell(paragraph) => rhwp_wrap::PrivatePlace::Cell(engine_cell(*paragraph)),
                PrivatePlace::Story(place) => rhwp_wrap::PrivatePlace::Story(place.clone()),
            },
            bytes: detail.bytes.clone(),
            sealed: detail.sealed.clone(),
            shown: detail.shown.clone(),
        }).collect();
        document.protect_private(&details).map_err(edit_error)
    }

    fn release_private(&self, document: &mut Document, originals: &[Option<String>]) -> Result<(), DocumentError> {
        document.release_private(originals).map_err(edit_error)
    }

    fn reseal_private(&self, document: &mut Document, sealed: &[Option<String>]) -> Result<(), DocumentError> {
        document.reseal_private(sealed).map_err(edit_error)
    }

    fn document_scripts(&self, document: &Document) -> Vec<DocumentScript> {
        document.document_scripts().into_iter().map(|script| DocumentScript { name: script.name, source: script.source }).collect()
    }
}
