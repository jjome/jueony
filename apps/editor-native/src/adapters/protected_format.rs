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
}
