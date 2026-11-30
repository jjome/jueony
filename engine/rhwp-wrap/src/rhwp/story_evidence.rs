use ::rhwp::model::{control::Control, document::DocInfo, paragraph::Paragraph};

use super::header_footer_view::plain_style;
use crate::{BodyNoteAddress, BodyNoteKind, Document, HeaderFooterAddress, HeaderFooterKind};

const MAX_STORY_PARAGRAPHS: usize = 8;

/// How the stored file identifies one paragraph record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParagraphRecordIdentity {
    /// The record carries no instance number.
    Semantic,
    /// An instance number assigned by the writer. Saving the same content again
    /// may assign a different one, so it never identifies content.
    Instance(u32),
}

impl ParagraphRecordIdentity {
    fn of(paragraph: &Paragraph) -> Self {
        // HWP and HWPX keep the instance number in the same four header bytes.
        match paragraph.raw_header_extra.get(6..10) {
            Some(&[a, b, c, d]) if [a, b, c, d] != [0; 4] => Self::Instance(u32::from_le_bytes([a, b, c, d])),
            _ => Self::Semantic,
        }
    }
}

/// Formats of a story's paragraphs, with regenerated record identities kept apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryFormatEvidence {
    /// One digest per story paragraph over its style, paragraph shape and
    /// character runs. Text and record identities are not part of it.
    pub styles: Vec<[u8; 32]>,
    /// Text of the body paragraph that owns the story control.
    pub host_text: String,
    /// Record identities of the story paragraphs, in story order.
    pub generated_identities: Vec<ParagraphRecordIdentity>,
    /// Record identity of the owning body paragraph.
    pub host_identity: ParagraphRecordIdentity,
}

impl Document {
    /// Reads the formats of every paragraph of a root footnote.
    /// Returns `None` unless each paragraph is plain text with stored runs.
    pub fn root_footnote_format_evidence(&self, address: BodyNoteAddress) -> Option<StoryFormatEvidence> {
        if address.kind != BodyNoteKind::Footnote || address.paragraph != 0 {
            return None;
        }
        let model = self.inner.core.document();
        let host = model.sections.get(address.anchor.section)?.paragraphs.get(address.anchor.paragraph)?;
        let Control::Footnote(note) = host.controls.get(address.control)? else { return None };
        evidence(host, &note.paragraphs, &model.doc_info)
    }

    /// Reads the formats of every paragraph of a declared header or footer.
    /// Returns `None` unless each paragraph is plain text with stored runs.
    pub fn header_footer_format_evidence(&self, address: HeaderFooterAddress) -> Option<StoryFormatEvidence> {
        let model = self.inner.core.document();
        let host = model.sections.get(address.anchor.section)?.paragraphs.get(address.anchor.paragraph)?;
        let paragraphs = match host.controls.get(address.control)? {
            Control::Header(header) if address.kind == HeaderFooterKind::Header => &header.paragraphs,
            Control::Footer(footer) if address.kind == HeaderFooterKind::Footer => &footer.paragraphs,
            _ => return None,
        };
        evidence(host, paragraphs, &model.doc_info)
    }
}

fn evidence(host: &Paragraph, paragraphs: &[Paragraph], info: &DocInfo) -> Option<StoryFormatEvidence> {
    if paragraphs.is_empty() || paragraphs.len() > MAX_STORY_PARAGRAPHS {
        return None;
    }
    let styles = paragraphs.iter().map(|paragraph| plain_style(paragraph, info)).collect::<Option<Vec<_>>>()?;
    Some(StoryFormatEvidence {
        styles,
        host_text: host.text.clone(),
        generated_identities: paragraphs.iter().map(ParagraphRecordIdentity::of).collect(),
        host_identity: ParagraphRecordIdentity::of(host),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, DocumentFormat, NewDocument, new_document, open_document};

    fn sole_footnote(document: &Document) -> BodyNoteAddress {
        (0..16).filter_map(|paragraph| document.body_notes(BodyParagraph { section: 0, paragraph }).ok())
            .flatten()
            .find(|note| note.kind == BodyNoteKind::Footnote && note.paragraph == 0)
            .unwrap()
    }

    /// Reads the two- and four-paragraph fixtures exported by the footnote view tests.
    #[test]
    #[ignore = "set JUEONY_G099_EVIDENCE_FIXTURES to the exported root footnote fixtures"]
    fn g099_root_footnote_formats_survive_reopening_while_record_identities_stay_apart() {
        let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_G099_EVIDENCE_FIXTURES").unwrap());
        for (name, count) in [("root-two-paragraph-note", 2), ("root-four-paragraph-note", 4)] {
            let mut by_format = Vec::new();
            for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
                let bytes = std::fs::read(directory.join(format!("{name}.{extension}"))).unwrap();
                let document = open_document(&bytes).unwrap();
                let address = sole_footnote(&document);
                let first = document.root_footnote_format_evidence(address).unwrap();
                assert_eq!(first.styles.len(), count);
                assert_eq!(first.generated_identities.len(), count);

                // Writing the same content again may renumber records; formats must not move.
                let rewritten = open_document(&document.encode(format).unwrap()).unwrap();
                let second = rewritten.root_footnote_format_evidence(sole_footnote(&rewritten)).unwrap();
                assert_eq!(second.styles, first.styles, "{name}.{extension}");
                assert_eq!(second.host_text, first.host_text);
                by_format.push(first);
            }
            assert_eq!(by_format[0].styles.len(), by_format[1].styles.len());
        }
    }

    #[test]
    fn g099_story_evidence_rejects_other_owners_and_empty_stories() {
        let document = new_document(NewDocument::A4Portrait).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let footnote = BodyNoteAddress { anchor, control: 0, paragraph: 0, kind: BodyNoteKind::Footnote };
        assert!(document.root_footnote_format_evidence(footnote).is_none());
        assert!(document.root_footnote_format_evidence(BodyNoteAddress { kind: BodyNoteKind::Endnote, ..footnote }).is_none());
        assert!(document.root_footnote_format_evidence(BodyNoteAddress { paragraph: 1, ..footnote }).is_none());
        let missing = BodyParagraph { section: 9, paragraph: 0 };
        assert!(document.root_footnote_format_evidence(BodyNoteAddress { anchor: missing, ..footnote }).is_none());
    }
}
