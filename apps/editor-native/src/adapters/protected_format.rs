//! Password-protected HWP and HWPX format bytes.
//!
//! Every call here works in memory on bytes it is handed: it authenticates, projects or
//! re-encodes them and never opens, identifies or writes a file. The Windows file adapter
//! owns the binding, the verified publication with its readback, and the recovery lifetime
//! around these values. Wrapper values and wrapper errors end at this boundary.

use crate::contracts::{DocumentError, DocumentFormat};
use crate::model::{PageRect, PageTextRun, Paragraph, TextRange};

fn engine_format(format: DocumentFormat) -> rhwp_wrap::DocumentFormat {
    match format {
        DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
        DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
    }
}

/// Whether these bytes are a native document that needs a password before it can be opened.
pub(crate) fn is_password_protected(bytes: &[u8]) -> bool {
    rhwp_wrap::is_password_protected(bytes)
}

/// Encodes a separate password-protected copy of an open document and checks that it reopens.
/// The live document is unchanged and nothing is published here.
pub(crate) fn encode_protected_copy(
    document: &rhwp_wrap::Document, format: DocumentFormat, password: &[u8],
) -> Result<Vec<u8>, DocumentError> {
    document.encode_password_protected_copy(engine_format(format), password).map_err(encode_error)
}

/// Authenticates protected bytes without producing an editable document or plaintext.
/// A wrong password and unreadable protected input are the same refusal to the caller.
pub(crate) fn verify_password(bytes: &[u8], format: DocumentFormat, password: &[u8]) -> Result<(), DocumentError> {
    rhwp_wrap::verify_password_protected_copy(bytes, engine_format(format), password)
        .map_err(|_| DocumentError::ProtectedDocument)
}

/// Why replacement cipher bytes were not produced. No bytes exist to publish in either case.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PasswordChangeRefusal {
    InvalidNewPassword,
    Document(DocumentError),
}

/// Re-encodes already protected bytes under a new password and checks the reopened result in memory.
pub(crate) fn change_password(
    bytes: &[u8], format: DocumentFormat, old_password: &[u8], new_password: &[u8],
) -> Result<Vec<u8>, PasswordChangeRefusal> {
    use rhwp_wrap::ChangeDocumentPasswordError;

    rhwp_wrap::change_document_password(bytes, engine_format(format), old_password, new_password)
        .map_err(|error| match error {
            ChangeDocumentPasswordError::InvalidNewPassword => PasswordChangeRefusal::InvalidNewPassword,
            ChangeDocumentPasswordError::AuthenticationFailed => PasswordChangeRefusal::Document(DocumentError::ProtectedDocument),
            ChangeDocumentPasswordError::ContentLoss => PasswordChangeRefusal::Document(DocumentError::ContentLoss),
            ChangeDocumentPasswordError::VerificationFailed => PasswordChangeRefusal::Document(DocumentError::EngineFailure),
        })
}

/// Authenticates protected bytes and returns a same-format plain copy that was reopened in memory.
/// The result is plaintext: the caller decides where it may be published and wipes it afterwards.
pub(crate) fn unprotected_copy(bytes: &[u8], format: DocumentFormat, password: &[u8]) -> Result<Vec<u8>, DocumentError> {
    use rhwp_wrap::UnprotectedCopyEncodingError;

    rhwp_wrap::encode_unprotected_document_copy(bytes, engine_format(format), password)
        .map_err(|error| match error {
            UnprotectedCopyEncodingError::AuthenticationFailed => DocumentError::ProtectedDocument,
            UnprotectedCopyEncodingError::ContentLoss => DocumentError::ContentLoss,
            UnprotectedCopyEncodingError::VerificationFailed => DocumentError::EngineFailure,
        })
}

/// Authenticates protected bytes and reads only their page count.
pub(crate) fn page_count(bytes: &[u8], format: DocumentFormat, password: &[u8]) -> Result<u32, DocumentError> {
    use rhwp_wrap::OpenDocumentError;

    rhwp_wrap::password_protected_page_count(bytes, engine_format(format), password)
        .map_err(|error| match error {
            OpenDocumentError::ProtectedDocument | OpenDocumentError::OpenFailed => DocumentError::ProtectedDocument,
            _ => DocumentError::InvalidDocument,
        })
}

/// One authenticated page reduced to what the read-only preview paints.
/// The runs hold plaintext: the owner wipes them when the preview is dropped.
pub(crate) struct ProtectedPage {
    /// Zero-based page index.
    pub(crate) index: u32,
    pub(crate) size: PageRect,
    pub(crate) text: Vec<PageTextRun>,
}

/// Projects one zero-based page, or None when it lies outside the authenticated document.
pub(crate) fn page(
    bytes: &[u8], format: DocumentFormat, password: &[u8], index: u32,
) -> Result<Option<ProtectedPage>, DocumentError> {
    let page = rhwp_wrap::password_protected_page(bytes, engine_format(format), password, index)
        .map_err(|_| DocumentError::ProtectedDocument)?;
    Ok(page.map(|page| ProtectedPage {
        index: page.index,
        size: super::page_rect(page.size),
        // The run text is moved, so the projection adds no further plaintext copy.
        text: page.text.into_iter().map(|run| PageTextRun {
            text: run.text,
            bounds: super::page_rect(run.bounds),
            baseline_y: run.baseline_y,
            font_family: run.font_family,
            font_size: run.font_size,
            font_weight: super::app_weight(run.font_weight),
            font_slant: super::app_slant(run.font_slant),
            underline: super::app_underline(run.underline),
        }).collect(),
    }))
}

/// An authenticated body kept outside Jueony's document registry, export and recovery ports.
/// It can only report a range, replace confirmed text and re-encode under a password.
pub(crate) struct ProtectedBody(rhwp_wrap::ProtectedBodyDocument);

impl ProtectedBody {
    pub(crate) fn authenticate(bytes: &[u8], format: DocumentFormat, password: &[u8]) -> Result<Self, DocumentError> {
        rhwp_wrap::ProtectedBodyDocument::authenticate(bytes, engine_format(format), password)
            .map(Self)
            .map_err(|_| DocumentError::ProtectedDocument)
    }

    /// Locates the single exact occurrence without returning the authenticated paragraph text.
    pub(crate) fn unique_range(&self, paragraph: Paragraph, expected: &str) -> Option<TextRange> {
        let range = self.0.unique_body_range(super::body_paragraph(paragraph), expected)?;
        Some(TextRange { paragraph, bytes: range.bytes })
    }

    /// Replaces the range only while it still holds the expected text.
    pub(crate) fn replace_confirmed(
        &mut self, range: TextRange, expected: &str, replacement: &str,
    ) -> Result<(), DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: super::body_paragraph(range.paragraph), bytes: range.bytes };
        self.0.replace_confirmed(range, expected, replacement).map_err(|error| match error {
            rhwp_wrap::EditDocumentError::InvalidRange | rhwp_wrap::EditDocumentError::ParagraphNotFound =>
                DocumentError::InvalidRange,
            _ => DocumentError::EngineFailure,
        })
    }

    /// Cipher bytes of the current body in its original format. Publication belongs to the caller.
    pub(crate) fn encode_encrypted(&self, password: &[u8]) -> Result<Vec<u8>, DocumentError> {
        self.0.encode_encrypted(password).map_err(encode_error)
    }
}

fn encode_error(error: rhwp_wrap::EncodeDocumentError) -> DocumentError {
    match error {
        rhwp_wrap::EncodeDocumentError::ContentLoss => DocumentError::ContentLoss,
        rhwp_wrap::EncodeDocumentError::SerializationFailed => DocumentError::EngineFailure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: [u8; 16] = [b'a'; 16];
    const WRONG: [u8; 16] = [b'b'; 16];

    fn cipher(format: DocumentFormat) -> Vec<u8> {
        rhwp_wrap::new_document(rhwp_wrap::NewDocument::A4Portrait).unwrap()
            .encode_password_protected_copy(engine_format(format), &PASSWORD).unwrap()
    }

    #[test]
    fn protection_is_reported_for_cipher_bytes_and_not_for_plain_documents_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let blank = rhwp_wrap::new_document(rhwp_wrap::NewDocument::A4Portrait).unwrap();
            assert!(!is_password_protected(&blank.encode(engine_format(format)).unwrap()));
            let protected = encode_protected_copy(&blank, format, &PASSWORD).unwrap();
            assert!(is_password_protected(&protected));
            assert_eq!(verify_password(&protected, format, &PASSWORD), Ok(()));
        }
        assert!(!is_password_protected(b"not a document"));
    }

    #[test]
    fn verification_accepts_only_the_current_password_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = cipher(format);
            assert_eq!(verify_password(&bytes, format, &PASSWORD), Ok(()));
            assert_eq!(verify_password(&bytes, format, &WRONG), Err(DocumentError::ProtectedDocument));
            assert_eq!(verify_password(b"not a document", format, &PASSWORD), Err(DocumentError::ProtectedDocument));
        }
    }

    #[test]
    fn password_change_returns_new_cipher_bytes_or_a_distinct_refusal_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = cipher(format);
            assert_eq!(change_password(&bytes, format, &PASSWORD, &PASSWORD), Err(PasswordChangeRefusal::InvalidNewPassword));
            assert_eq!(change_password(&bytes, format, &WRONG, &PASSWORD),
                Err(PasswordChangeRefusal::Document(DocumentError::ProtectedDocument)));
            let changed = change_password(&bytes, format, &PASSWORD, &WRONG).unwrap();
            assert_ne!(changed, bytes);
            assert_eq!(verify_password(&changed, format, &WRONG), Ok(()));
            assert_eq!(verify_password(&changed, format, &PASSWORD), Err(DocumentError::ProtectedDocument));
            // The input stays valid under its old password: the caller alone decides what reaches disk.
            assert_eq!(verify_password(&bytes, format, &PASSWORD), Ok(()));
        }
    }

    #[test]
    fn unprotected_copy_is_plain_same_format_bytes_only_after_authentication_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = cipher(format);
            assert_eq!(unprotected_copy(&bytes, format, &WRONG), Err(DocumentError::ProtectedDocument));
            let plain = unprotected_copy(&bytes, format, &PASSWORD).unwrap();
            assert!(!rhwp_wrap::is_password_protected(&plain));
            let reopened = rhwp_wrap::open_document(&plain).unwrap();
            assert!(!reopened.encode(engine_format(format)).unwrap().is_empty());
            assert!(matches!(rhwp_wrap::open_document(&bytes), Err(rhwp_wrap::OpenDocumentError::ProtectedDocument)));
        }
    }

    #[test]
    fn page_projection_authenticates_and_separates_a_missing_page_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = cipher(format);
            assert_eq!(page_count(&bytes, format, &WRONG), Err(DocumentError::ProtectedDocument));
            assert_eq!(page_count(&bytes, format, &PASSWORD), Ok(1));
            assert!(matches!(page(&bytes, format, &WRONG, 0), Err(DocumentError::ProtectedDocument)));
            let first = page(&bytes, format, &PASSWORD, 0).unwrap().expect("first page");
            assert_eq!(first.index, 0);
            assert!(first.size.width > 0.0 && first.size.height > 0.0);
            assert!(first.text.iter().all(|run| run.text.is_empty() || run.font_size > 0.0));
            assert!(page(&bytes, format, &PASSWORD, 1).unwrap().is_none());
        }
    }

    #[test]
    fn protected_body_replaces_only_confirmed_text_and_reencodes_under_the_password_in_both_formats() {
        let first = Paragraph { section: 0, index: 0 };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = cipher(format);
            assert!(matches!(ProtectedBody::authenticate(&bytes, format, &WRONG), Err(DocumentError::ProtectedDocument)));
            let mut body = ProtectedBody::authenticate(&bytes, format, &PASSWORD).unwrap();
            assert_eq!(body.unique_range(first, "없는 문구"), None);
            assert_eq!(body.unique_range(first, ""), None);
            assert_eq!(
                body.replace_confirmed(TextRange { paragraph: first, bytes: 0..0 }, "다른 문구", "거절"),
                Err(DocumentError::InvalidRange),
            );
            assert_eq!(
                body.replace_confirmed(TextRange { paragraph: Paragraph { section: 9, index: 0 }, bytes: 0..0 }, "", "거절"),
                Err(DocumentError::InvalidRange),
            );
            body.replace_confirmed(TextRange { paragraph: first, bytes: 0..0 }, "", "합성 본문").unwrap();
            assert_eq!(body.unique_range(first, "합성 본문"), Some(TextRange { paragraph: first, bytes: 0.."합성 본문".len() }));
            let saved = body.encode_encrypted(&PASSWORD).unwrap();
            assert_eq!(verify_password(&saved, format, &PASSWORD), Ok(()));
            assert_eq!(verify_password(&saved, format, &WRONG), Err(DocumentError::ProtectedDocument));
            let text = page(&saved, format, &PASSWORD, 0).unwrap().expect("first page").text;
            assert_eq!(text.iter().map(|run| run.text.as_str()).collect::<String>(), "합성 본문");
            // The untouched input is still the original protected document.
            let original = page(&bytes, format, &PASSWORD, 0).unwrap().expect("first page").text;
            assert_eq!(original.iter().map(|run| run.text.as_str()).collect::<String>(), "");
        }
    }
}
