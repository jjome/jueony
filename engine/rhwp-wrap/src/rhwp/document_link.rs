//! 문서 연결: the next document a document links to. HWPX keeps it in `<hh:linkinfo path>`;
//! HWP in the `DocOptions/_LinkDoc` stream: the path as 260 UTF-16 units, zero-filled, then a
//! 4-byte flag word (Hangul 2024 writes 1 there for 쪽 번호 잇기). Both are read and written.

use super::EngineDocument;
use crate::{AppliedEdit, BodyParagraph, EditDocumentError};

const LINK_STREAM: &str = "/DocOptions/_LinkDoc";
/// Path units in the HWP stream, the last kept for the terminating zero.
const PATH_UNITS: usize = 260;
const STREAM_LENGTH: usize = PATH_UNITS * 2 + 4;

/// The path in an HWP `_LinkDoc` stream; `None` when it is empty or not that layout.
fn stream_path(data: &[u8]) -> Option<String> {
    if data.len() != STREAM_LENGTH {
        return None;
    }
    let units: Vec<u16> = data[..PATH_UNITS * 2].chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|unit| *unit != 0).collect();
    let path = String::from_utf16(&units).ok()?;
    (!path.trim().is_empty()).then_some(path)
}

/// `previous` (or a fresh stream) naming `path`, its flag word kept.
fn stream_with_path(previous: Option<&[u8]>, path: Option<&str>) -> Vec<u8> {
    let mut data = vec![0u8; STREAM_LENGTH];
    if let Some(previous) = previous.filter(|previous| previous.len() == STREAM_LENGTH) {
        data[PATH_UNITS * 2..].copy_from_slice(&previous[PATH_UNITS * 2..]);
    }
    for (slot, unit) in data.chunks_exact_mut(2).zip(path.unwrap_or_default().encode_utf16().take(PATH_UNITS - 1)) {
        slot.copy_from_slice(&unit.to_le_bytes());
    }
    data
}

impl EngineDocument {
    /// The linked document's path, as written in the file; `None` without a link.
    pub(crate) fn linked_document(&self) -> Option<String> {
        let document = self.core.document();
        document.doc_info.link_path.clone().or_else(|| {
            document.extra_streams.iter().find(|(name, _)| name == LINK_STREAM).and_then(|(_, data)| stream_path(data))
        })
    }

    /// Links the document to `path` (`None` or blank removes the link), as one undo step.
    pub(crate) fn set_linked_document(&mut self, path: Option<&str>) -> Result<AppliedEdit, EditDocumentError> {
        let path = path.map(str::trim).filter(|path| !path.is_empty()).map(str::to_owned);
        // The HWP stream holds 259 units; a longer path could not be kept there.
        if path.as_ref().is_some_and(|path| path.encode_utf16().count() >= PATH_UNITS || path.chars().any(char::is_control)) {
            return Err(EditDocumentError::InvalidRange);
        }
        let first = BodyParagraph { section: 0, paragraph: 0 };
        if self.linked_document() == path {
            return Ok(AppliedEdit { changed: false, affected_from: first, insertion_end: None });
        }
        self.atomic_edit(|core| {
            let document = core.document_mut();
            document.doc_info.link_path = path.clone();
            let index = document.extra_streams.iter().position(|(name, _)| name == LINK_STREAM);
            let data = stream_with_path(index.map(|index| document.extra_streams[index].1.as_slice()), path.as_deref());
            match index {
                Some(index) => document.extra_streams[index].1 = data,
                None => document.extra_streams.push((LINK_STREAM.to_owned(), data)),
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: None })
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextRange};

    #[test]
    fn a_link_is_kept_in_hwpx_changed_and_removed() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫 문서" }).unwrap();
        assert_eq!(document.linked_document(), None);
        assert!(document.set_linked_document(Some("C:\\문서\\둘째 & <다음>.hwpx")).unwrap().changed);
        assert!(!document.set_linked_document(Some("  C:\\문서\\둘째 & <다음>.hwpx ")).unwrap().changed, "same link");
        assert!(document.set_linked_document(Some("bad\npath")).is_err());
        let saved = document.encode(DocumentFormat::Hwpx).unwrap();
        let mut reopened = open_document(&saved).unwrap();
        assert_eq!(reopened.linked_document().as_deref(), Some("C:\\문서\\둘째 & <다음>.hwpx"));
        assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "첫 문서");
        // An opened file rewrites the link inside the head it keeps.
        reopened.set_linked_document(Some("D:\\셋째.hwp")).unwrap();
        let again = open_document(&reopened.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(again.linked_document().as_deref(), Some("D:\\셋째.hwp"));
        reopened.set_linked_document(None).unwrap();
        let cleared = open_document(&reopened.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(cleared.linked_document(), None);
        // Undo takes the link back.
        let mut undone = open_document(&saved).unwrap();
        let checkpoint = undone.checkpoint().unwrap();
        undone.set_linked_document(None).unwrap();
        undone.restore_checkpoint(&checkpoint).unwrap();
        assert!(undone.linked_document().is_some());
        // HWP carries it in its own stream, and an opened HWP changes it there.
        let mut hwp = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert_eq!(hwp.linked_document().as_deref(), Some("C:\\문서\\둘째 & <다음>.hwpx"));
        assert_eq!(hwp.paragraph_text(paragraph).unwrap(), "첫 문서");
        hwp.set_linked_document(Some("E:\\넷째.hwp")).unwrap();
        let hwp_again = open_document(&hwp.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert_eq!(hwp_again.linked_document().as_deref(), Some("E:\\넷째.hwp"));
        hwp.set_linked_document(None).unwrap();
        assert_eq!(open_document(&hwp.encode(DocumentFormat::Hwp).unwrap()).unwrap().linked_document(), None);
        // A path the HWP stream cannot hold is refused.
        assert!(hwp.set_linked_document(Some(&"가".repeat(260))).is_err());
    }

    #[test]
    fn the_hwp_stream_holds_the_path_in_260_units_and_keeps_its_flags() {
        // As Hangul 2024 writes it: the path, zeros, then 1 for 쪽 번호 잇기.
        let mut hangul = vec![0u8; super::STREAM_LENGTH];
        for (slot, unit) in hangul.chunks_exact_mut(2).zip("C:\\LinkTest\\next-doc.hwp".encode_utf16()) {
            slot.copy_from_slice(&unit.to_le_bytes());
        }
        hangul[super::STREAM_LENGTH - 4] = 1;
        assert_eq!(super::stream_path(&hangul).as_deref(), Some("C:\\LinkTest\\next-doc.hwp"));
        let changed = super::stream_with_path(Some(&hangul), Some("D:\\다음.hwp"));
        assert_eq!(super::stream_path(&changed).as_deref(), Some("D:\\다음.hwp"));
        assert_eq!(changed[super::STREAM_LENGTH - 4..], [1, 0, 0, 0], "flags kept");
        assert_eq!(super::stream_path(&super::stream_with_path(Some(&hangul), None)), None);
        assert_eq!(super::stream_path(&[0u8; 10]), None, "another layout is not read");
    }
}
