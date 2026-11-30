//! Password-protected HWP and HWPX format bytes.
//!
//! Every call here works in memory on bytes it is handed: it authenticates, projects or
//! re-encodes them and never opens, identifies or writes a file. The Windows file adapter
//! owns the binding, the verified publication with its readback, and the recovery lifetime
//! around these values. Wrapper values and wrapper errors end at this boundary.

use crate::contracts::{DocumentError, DocumentFormat};

fn engine_format(format: DocumentFormat) -> rhwp_wrap::DocumentFormat {
    match format {
        DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
        DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
    }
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
}
