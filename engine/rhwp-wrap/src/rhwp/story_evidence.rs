use ::rhwp::model::{control::Control, document::DocInfo, paragraph::Paragraph};

use super::header_footer_view::plain_style;
use crate::{BodyNoteAddress, BodyNoteKind, Document, HeaderFooterAddress, HeaderFooterKind};

const MAX_STORY_PARAGRAPHS: usize = 16;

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

    /// A five-paragraph header is inside both the editable form (up to eight)
    /// and the read-only view (up to sixteen), and both projections agree.
    #[test]
    fn g099_five_paragraph_header_is_viewable_and_editable_through_the_form() {
        use crate::{HeaderFooterAddress, HeaderFooterKind, PageLength};

        let rows = ["첫째 줄", "둘째 🙂", "셋째", "넷째 줄", "다섯째"];
        let mut document = new_document(NewDocument::default()).unwrap();
        let mut setup = document.section_page_setup(0).unwrap();
        setup.margins.header = PageLength(14_000);
        document.set_all_section_page_setup(setup).unwrap();
        let core = &mut document.inner.core;
        core.insert_text_native(0, 0, 0, "본문").unwrap();
        core.create_header_footer_native(0, true, 0).unwrap();
        core.insert_text_in_header_footer_native(0, true, 0, 0, 0, rows[0]).unwrap();
        for index in 1..rows.len() {
            let end = rows[index - 1].chars().count();
            core.split_paragraph_in_header_footer_native(0, true, 0, (index - 1) as _, end as _, None).unwrap();
            core.insert_text_in_header_footer_native(0, true, 0, index as _, 0, rows[index]).unwrap();
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let owner = reopened.direct_page_header_footer(0, HeaderFooterKind::Header).unwrap().unwrap();
            let view = reopened.header_footer_view(0, owner).expect("five rendered header lines");
            assert_eq!(view.text, rows.join("\r\n"));
            assert_eq!(view.style_fingerprints.len(), rows.len());
            assert_eq!(reopened.header_footer_form(0, owner), Some(view.clone()), "{format:?}");
            assert!(reopened.header_footer_view(1, owner).is_none());
            assert!(reopened.header_footer_view(0, HeaderFooterAddress { control: usize::MAX, ..owner }).is_none());
            let evidence = reopened.header_footer_format_evidence(owner).unwrap();
            assert_eq!(evidence.styles, view.style_fingerprints);

            // The fifth paragraph is edited through the form; the others keep text and format.
            // A form edit replaces a non-empty range so the new text takes that run's style.
            let end = rows[4].len();
            let last = end - "째".len();
            assert_eq!(&rows[4][last..], "째");
            reopened.replace_header_footer_form_text(0, owner, 4, last..end, "째 끝").unwrap();
            let edited = reopened.header_footer_form(0, owner).unwrap();
            let mut expected = rows.map(str::to_owned);
            expected[4].push_str(" 끝");
            assert_eq!(edited.text, expected.join("\r\n"));
            assert_eq!(edited.style_fingerprints[..4], view.style_fingerprints[..4]);
            let saved = open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(saved.header_footer_form(0, owner).map(|form| form.text), Some(expected.join("\r\n")));
        }

        let mut pair = new_document(NewDocument::default()).unwrap();
        let mut setup = pair.section_page_setup(0).unwrap();
        setup.margins.header = PageLength(14_000);
        pair.set_all_section_page_setup(setup).unwrap();
        let core = &mut pair.inner.core;
        core.insert_text_native(0, 0, 0, "본문").unwrap();
        core.create_header_footer_native(0, true, 0).unwrap();
        core.insert_text_in_header_footer_native(0, true, 0, 0, 0, rows[0]).unwrap();
        core.split_paragraph_in_header_footer_native(0, true, 0, 0, rows[0].chars().count() as _, None).unwrap();
        core.insert_text_in_header_footer_native(0, true, 0, 1, 0, rows[1]).unwrap();
        let reopened = open_document(&pair.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let owner = reopened.direct_page_header_footer(0, HeaderFooterKind::Header).unwrap().unwrap();
        assert_eq!(reopened.header_footer_view(0, owner), reopened.header_footer_form(0, owner));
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
