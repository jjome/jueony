//! What makes a header, footer or root footnote the same story when a saved
//! selection is applied again: its logical owner, the text around that owner,
//! and the text and formats of each story paragraph.
//!
//! Paragraph record identities are not part of that. A writer assigns them
//! again when a document is saved, so they are carried as typed provenance and
//! have no path into [`StoryEvidence::fingerprint`].

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    HeaderFooterAddress, HeaderFooterKind, HeaderFooterPages,
    note_editing::{BodyNoteAddress, BodyNoteKind},
};

const DOMAIN: &[u8] = b"Jueony.StoryEvidence.v1\0";
pub const MAX_STORY_PARAGRAPHS: usize = 8;

/// How the stored file identifies one paragraph record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParagraphRecordIdentity {
    /// The record has no instance number; only its meaning identifies it.
    Semantic,
    /// A number the writer assigned. Another save may assign a different one.
    Instance(u32),
}

/// Record identities of a story's paragraphs and of the body paragraph that
/// owns it, as read from the opened file.
///
/// This is provenance: it tells where evidence was read, and two readings of
/// the same story may differ here. It is never compared when a selection is
/// restored and never stored with one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GeneratedParagraphIdentities {
    story: Vec<ParagraphRecordIdentity>,
    host: ParagraphRecordIdentity,
}

impl GeneratedParagraphIdentities {
    pub fn story(&self) -> &[ParagraphRecordIdentity] {
        &self.story
    }

    pub fn host(&self) -> ParagraphRecordIdentity {
        self.host
    }
}

/// The logical owner of a story in the current body structure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoryOwner {
    HeaderFooter(HeaderFooterAddress),
    RootFootnote(BodyNoteAddress),
}

/// Digest of a story's owner, context, text and formats.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StoryEvidenceFingerprint([u8; 32]);

/// Evidence read from the opened document for one story.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoryEvidence {
    owner: StoryOwner,
    host_text: String,
    styles: Vec<[u8; 32]>,
    provenance: GeneratedParagraphIdentities,
}

impl StoryEvidence {
    /// Accepts evidence only when every story paragraph has a format digest and
    /// a record identity, so a partial reading cannot stand in for a story.
    pub fn new(
        owner: StoryOwner, host_text: String, styles: Vec<[u8; 32]>,
        story: Vec<ParagraphRecordIdentity>, host: ParagraphRecordIdentity,
    ) -> Option<Self> {
        let supported_owner = match owner {
            StoryOwner::HeaderFooter(_) => true,
            StoryOwner::RootFootnote(address) => address.kind == BodyNoteKind::Footnote && address.paragraph == 0,
        };
        if !supported_owner || styles.is_empty() || styles.len() > MAX_STORY_PARAGRAPHS || story.len() != styles.len() {
            return None;
        }
        Some(Self { owner, host_text, styles, provenance: GeneratedParagraphIdentities { story, host } })
    }

    /// Converts the engine's reading, keeping its record identities as provenance.
    pub(crate) fn from_engine(owner: StoryOwner, formats: rhwp_wrap::StoryFormatEvidence) -> Option<Self> {
        let identity = |value: rhwp_wrap::ParagraphRecordIdentity| match value {
            rhwp_wrap::ParagraphRecordIdentity::Semantic => ParagraphRecordIdentity::Semantic,
            rhwp_wrap::ParagraphRecordIdentity::Instance(instance) => ParagraphRecordIdentity::Instance(instance),
        };
        let story = formats.generated_identities.into_iter().map(identity).collect();
        Self::new(owner, formats.host_text, formats.styles, story, identity(formats.host_identity))
    }

    pub fn owner(&self) -> StoryOwner {
        self.owner
    }

    pub fn paragraphs(&self) -> usize {
        self.styles.len()
    }

    /// Format digest of each story paragraph, in story order.
    pub fn styles(&self) -> &[[u8; 32]] {
        &self.styles
    }

    pub fn provenance(&self) -> &GeneratedParagraphIdentities {
        &self.provenance
    }

    /// Digests the story for a saved selection. `text` is the story as the
    /// selection addresses it: its paragraphs joined by CRLF.
    ///
    /// Returns `None` when the text does not have one part per paragraph.
    pub fn fingerprint(&self, text: &str) -> Option<StoryEvidenceFingerprint> {
        let paragraphs: Vec<&str> = text.split("\r\n").collect();
        if paragraphs.len() != self.styles.len() {
            return None;
        }
        let mut hash = Sha256::new();
        hash.update(DOMAIN);
        let number = |hash: &mut Sha256, value: usize| hash.update((value as u64).to_le_bytes());
        match self.owner {
            StoryOwner::HeaderFooter(address) => {
                hash.update([match address.kind {
                    HeaderFooterKind::Header => 1u8,
                    HeaderFooterKind::Footer => 2,
                }]);
                hash.update([match address.pages {
                    HeaderFooterPages::All => 0u8,
                    HeaderFooterPages::Even => 1,
                    HeaderFooterPages::Odd => 2,
                }]);
                for value in [address.anchor.section, address.anchor.index, address.control] {
                    number(&mut hash, value);
                }
            }
            StoryOwner::RootFootnote(address) => {
                hash.update([3u8]);
                for value in [address.anchor.section, address.anchor.index, address.control] {
                    number(&mut hash, value);
                }
            }
        }
        number(&mut hash, self.host_text.len());
        hash.update(self.host_text.as_bytes());
        number(&mut hash, paragraphs.len());
        for (paragraph, style) in paragraphs.iter().zip(&self.styles) {
            number(&mut hash, paragraph.len());
            hash.update(paragraph.as_bytes());
            hash.update(style);
        }
        Some(StoryEvidenceFingerprint(hash.finalize().into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Paragraph;

    fn footnote() -> StoryOwner {
        StoryOwner::RootFootnote(BodyNoteAddress {
            anchor: Paragraph { section: 0, index: 2 }, control: 1, paragraph: 0, kind: BodyNoteKind::Footnote,
        })
    }

    fn header(pages: HeaderFooterPages) -> StoryOwner {
        StoryOwner::HeaderFooter(HeaderFooterAddress {
            anchor: Paragraph { section: 1, index: 0 }, control: 3, kind: HeaderFooterKind::Header, pages,
        })
    }

    fn evidence(owner: StoryOwner, styles: &[[u8; 32]], identities: &[ParagraphRecordIdentity]) -> StoryEvidence {
        StoryEvidence::new(owner, "본문 각주 자리".to_owned(), styles.to_vec(), identities.to_vec(),
            ParagraphRecordIdentity::Semantic).unwrap()
    }

    #[test]
    fn g099_regenerated_paragraph_identities_do_not_change_the_story_fingerprint() {
        use ParagraphRecordIdentity::{Instance, Semantic};
        let styles = [[1; 32], [2; 32]];
        let text = " 첫 문단 🙂\r\n둘째 문단";
        let first = evidence(footnote(), &styles, &[Instance(7), Instance(8)]);
        let renumbered = evidence(footnote(), &styles, &[Instance(2_000_000_001), Semantic]);
        let rehosted = StoryEvidence::new(footnote(), "본문 각주 자리".to_owned(), styles.to_vec(),
            vec![Instance(7), Instance(8)], Instance(99)).unwrap();
        assert_ne!(first, renumbered);
        assert_ne!(first.provenance(), renumbered.provenance());
        assert_eq!(first.provenance().story(), [Instance(7), Instance(8)]);
        assert_eq!(rehosted.provenance().host(), Instance(99));
        let fingerprint = first.fingerprint(text).unwrap();
        assert_eq!(renumbered.fingerprint(text), Some(fingerprint));
        assert_eq!(rehosted.fingerprint(text), Some(fingerprint));
    }

    #[test]
    fn g099_owner_context_text_and_each_paragraph_format_change_the_story_fingerprint() {
        use ParagraphRecordIdentity::Semantic;
        let styles = [[1; 32], [2; 32]];
        let text = " 첫 문단\r\n둘째 문단";
        let base = evidence(footnote(), &styles, &[Semantic; 2]).fingerprint(text).unwrap();
        let other = |owner, host: &str, styles: &[[u8; 32]], text: &str| {
            StoryEvidence::new(owner, host.to_owned(), styles.to_vec(), vec![Semantic; styles.len()], Semantic)
                .unwrap().fingerprint(text)
        };
        let host = "본문 각주 자리";
        assert_eq!(other(footnote(), host, &styles, text), Some(base));
        // A format change in either paragraph, with identical text, is a different story.
        assert_ne!(other(footnote(), host, &[[9; 32], [2; 32]], text), Some(base));
        assert_ne!(other(footnote(), host, &[[1; 32], [9; 32]], text), Some(base));
        assert_ne!(other(footnote(), host, &[[2; 32], [1; 32]], text), Some(base));
        // Text moved across the paragraph boundary keeps the joined bytes but not the story.
        assert_ne!(other(footnote(), host, &styles, " 첫 문단둘째\r\n 문단"), Some(base));
        assert_ne!(other(footnote(), "다른 본문 문단", &styles, text), Some(base));
        let moved = StoryOwner::RootFootnote(BodyNoteAddress {
            anchor: Paragraph { section: 0, index: 2 }, control: 2, paragraph: 0, kind: BodyNoteKind::Footnote,
        });
        assert_ne!(other(moved, host, &styles, text), Some(base));
        // The same address as a header, and the odd and even declarations, stay apart.
        let all = other(header(HeaderFooterPages::All), host, &styles, text).unwrap();
        assert_ne!(all, base);
        assert_ne!(other(header(HeaderFooterPages::Odd), host, &styles, text), Some(all));
        assert_ne!(other(header(HeaderFooterPages::Even), host, &styles, text),
            other(header(HeaderFooterPages::Odd), host, &styles, text));
    }

    #[test]
    fn g099_incomplete_story_evidence_is_not_accepted() {
        use ParagraphRecordIdentity::Semantic;
        let new = |owner, styles: usize, identities: usize| {
            StoryEvidence::new(owner, String::new(), vec![[0; 32]; styles], vec![Semantic; identities], Semantic)
        };
        assert!(new(footnote(), 0, 0).is_none());
        assert!(new(footnote(), 2, 1).is_none());
        assert!(new(footnote(), MAX_STORY_PARAGRAPHS + 1, MAX_STORY_PARAGRAPHS + 1).is_none());
        assert!(new(footnote(), MAX_STORY_PARAGRAPHS, MAX_STORY_PARAGRAPHS).is_some());
        let endnote = StoryOwner::RootFootnote(BodyNoteAddress {
            anchor: Paragraph { section: 0, index: 0 }, control: 0, paragraph: 0, kind: BodyNoteKind::Endnote,
        });
        assert!(new(endnote, 1, 1).is_none());
        let later_paragraph = StoryOwner::RootFootnote(BodyNoteAddress {
            anchor: Paragraph { section: 0, index: 0 }, control: 0, paragraph: 1, kind: BodyNoteKind::Footnote,
        });
        assert!(new(later_paragraph, 1, 1).is_none());

        let two = new(footnote(), 2, 2).unwrap();
        assert_eq!(two.paragraphs(), 2);
        assert!(two.fingerprint("한 문단").is_none());
        assert!(two.fingerprint("하나\r\n둘\r\n셋").is_none());
        assert!(two.fingerprint("하나\r\n둘").is_some());

        let stored = serde_json::to_string(&two.fingerprint("하나\r\n둘").unwrap()).unwrap();
        assert!(stored.starts_with('[') && !stored.contains("Instance") && !stored.contains("instance"));
        let reread: StoryEvidenceFingerprint = serde_json::from_str(&stored).unwrap();
        assert_eq!(Some(reread), two.fingerprint("하나\r\n둘"));
    }
}
