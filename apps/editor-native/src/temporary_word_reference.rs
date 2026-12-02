use std::{io::Cursor, ops::Range};

use super::*;
use crate::{
    model_runtime::ModelReferenceData,
    reference_transfer::{MAX_CITATIONS, MAX_EXCERPT_BYTES, MAX_TEXT_BYTES},
    workspaces::{FolderId, FolderRelativePath},
};

const WORD_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const STRICT_WORD_NS: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";
const MAX_XML_BYTES: u64 = 16 * 1024 * 1024;
const MAX_PARAGRAPHS: usize = 32_768;
const MAX_MATCHES: usize = 64;

/// One explicitly selected DOCX file owned by the active profile, workspace and chat.
pub struct WordReference {
    scope: TemporaryReferences,
    source: Source,
    linked: Option<(FolderId, FolderRelativePath)>,
    label: String,
    paragraphs: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordCitation {
    scope: u64,
    paragraph: usize,
    bytes: Range<usize>,
}

impl WordCitation {
    /// One-based main-document paragraph ordinal in XML order, including table paragraphs.
    pub fn paragraph(&self) -> usize {
        self.paragraph
    }

    pub fn bytes(&self) -> Range<usize> {
        self.bytes.clone()
    }
}

pub struct WordReferenceExcerpt {
    pub label: String,
    pub paragraph: usize,
    pub bytes: Range<usize>,
    pub excerpt: String,
}

pub struct WordReferenceReview {
    model: ModelSelection,
    destination: String,
    workspace_revision: u64,
    selected: Vec<WordCitation>,
    entries: Vec<WordReferenceExcerpt>,
}

impl WordReferenceReview {
    pub fn model(&self) -> &ModelSelection { &self.model }
    pub fn destination(&self) -> &str { &self.destination }
    pub fn entries(&self) -> &[WordReferenceExcerpt] { &self.entries }

    /// Call only after explicit approval of the displayed destination and excerpts.
    pub fn approve(self) -> ApprovedWordReference { ApprovedWordReference(self) }
}

pub struct ApprovedWordReference(WordReferenceReview);
pub(crate) struct ValidatedWordReference(WordReferenceReview);

impl ValidatedWordReference {
    pub(crate) fn into_parts(self) -> (ModelSelection, String, Vec<WordReferenceExcerpt>) {
        let review = self.0;
        (review.model, review.destination, review.entries)
    }
}

impl WordReference {
    pub fn indexed_text_bytes(&self) -> usize {
        self.paragraphs.iter().map(String::len).sum()
    }

    pub fn attach(store: &mut WorkspaceStore, path: &Path) -> Result<Self, TemporaryReferenceError> {
        let scope = TemporaryReferences::new(store)?;
        if !path.is_absolute() {
            return Err(TemporaryReferenceError::InvalidPath);
        }
        let bytes = read_source(path)?;
        Self::from_source(scope, path, &bytes, None)
    }

    pub fn attach_linked(
        store: &mut WorkspaceStore, folder: FolderId, path: &FolderRelativePath,
    ) -> Result<Self, TemporaryReferenceError> {
        let scope = TemporaryReferences::new(store)?;
        let bytes = store.read_linked_document(scope.workspace, folder, path)
            .map_err(TemporaryReferenceError::LinkedRead)?;
        Self::from_source(scope, path.as_path(), &bytes, Some((folder, path.clone())))
    }

    fn from_source(
        scope: TemporaryReferences, path: &Path, bytes: &[u8], linked: Option<(FolderId, FolderRelativePath)>,
    ) -> Result<Self, TemporaryReferenceError> {
        let label = path.file_name().and_then(|name| name.to_str())
            .filter(|label| label.len() <= 512 && !label.chars().any(char::is_control))
            .ok_or(TemporaryReferenceError::InvalidPath)?.to_owned();
        if !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("docx")) {
            return Err(TemporaryReferenceError::InvalidWordDocument);
        }
        let paragraphs = extract_docx_paragraphs(bytes)?;
        let source = Source { path: path.to_owned(), fingerprint: Sha256::digest(bytes).into() };
        Ok(Self { scope, source, linked, label, paragraphs })
    }

    pub fn close(&mut self) {
        self.scope.close();
        self.paragraphs.clear();
    }

    pub fn find(
        &self, store: &mut WorkspaceStore, needle: &str,
    ) -> Result<(Vec<WordCitation>, bool), TemporaryReferenceError> {
        let scope = self.scope.checked_index(store)?.identity();
        if needle.trim().is_empty() {
            return Err(TemporaryReferenceError::Index(ReferenceError::InvalidQuery));
        }
        self.verified_bytes(store)?;
        let mut hits = Vec::new();
        for (position, paragraph) in self.paragraphs.iter().enumerate() {
            for (start, found) in paragraph.match_indices(needle) {
                if hits.len() == MAX_MATCHES {
                    return Ok((hits, true));
                }
                hits.push(WordCitation { scope, paragraph: position + 1, bytes: start..start + found.len() });
            }
        }
        Ok((hits, false))
    }

    pub fn load_citation(
        &self, store: &mut WorkspaceStore, citation: &WordCitation,
    ) -> Result<Vec<u8>, TemporaryReferenceError> {
        let scope = self.scope.checked_index(store)?.identity();
        self.excerpt(scope, citation)?;
        self.verified_bytes(store)
    }

    pub fn read_citation(
        &self, store: &mut WorkspaceStore, citation: &WordCitation,
    ) -> Result<&str, TemporaryReferenceError> {
        let scope = self.scope.checked_index(store)?.identity();
        let excerpt = self.excerpt(scope, citation)?;
        self.verified_bytes(store)?;
        Ok(excerpt)
    }

    /// The surrounding paragraph stays local. Transfers still use the selected byte range.
    pub fn read_original_paragraph(
        &self, store: &mut WorkspaceStore, citation: &WordCitation,
    ) -> Result<&str, TemporaryReferenceError> {
        self.read_citation(store, citation)?;
        self.paragraph_text(citation)
    }

    pub fn capture_review(
        &self, store: &mut WorkspaceStore, model: &ModelSelection, selected: &[WordCitation],
    ) -> Result<WordReferenceReview, TemporaryReferenceError> {
        use ReferenceTransferError::*;
        let scope = self.scope.checked_index(store)?.identity();
        let workspace_revision = store.state().revision();
        if selected.is_empty() {
            return Err(TemporaryReferenceError::Transfer(EmptySelection));
        }
        if selected.len() > MAX_CITATIONS {
            return Err(TemporaryReferenceError::Transfer(LimitReached));
        }
        self.verified_bytes(store)?;
        let mut remaining = MAX_TEXT_BYTES;
        let mut entries = Vec::with_capacity(selected.len());
        for (position, citation) in selected.iter().enumerate() {
            if selected[..position].contains(citation) {
                return Err(TemporaryReferenceError::Transfer(DuplicateCitation));
            }
            let excerpt = self.excerpt(scope, citation)?;
            let bytes = self.label.len() + excerpt.len();
            if excerpt.len() > MAX_EXCERPT_BYTES || bytes > remaining {
                return Err(TemporaryReferenceError::Transfer(LimitReached));
            }
            remaining -= bytes;
            entries.push(WordReferenceExcerpt {
                label: self.label.clone(), paragraph: citation.paragraph, bytes: citation.bytes(), excerpt: excerpt.to_owned(),
            });
        }
        self.scope.checked_approval_index(store, workspace_revision)?;
        Ok(WordReferenceReview {
            model: model.clone(), destination: model.destination(), workspace_revision,
            selected: selected.to_vec(), entries,
        })
    }

    pub fn consume_approval(
        &self, store: &mut WorkspaceStore, model: &ModelSelection, approved: ApprovedWordReference,
    ) -> Result<ModelReferenceData, TemporaryReferenceError> {
        use ReferenceTransferError::*;
        let review = approved.0;
        let scope = self.scope.checked_approval_index(store, review.workspace_revision)?.identity();
        if review.model != *model {
            return Err(TemporaryReferenceError::Transfer(ModelChanged));
        }
        if review.destination != model.destination() {
            return Err(TemporaryReferenceError::Transfer(DestinationChanged));
        }
        self.verified_bytes(store)?;
        for (citation, entry) in review.selected.iter().zip(&review.entries) {
            if self.excerpt(scope, citation)? != entry.excerpt || self.label != entry.label {
                return Err(TemporaryReferenceError::Transfer(ContentChanged));
            }
        }
        self.scope.checked_approval_index(store, review.workspace_revision)?;
        Ok(ModelReferenceData::from_approved_word(ValidatedWordReference(review)))
    }

    fn excerpt(&self, scope: u64, citation: &WordCitation) -> Result<&str, TemporaryReferenceError> {
        let stale = || TemporaryReferenceError::Index(ReferenceError::StaleCitation);
        if citation.scope != scope {
            return Err(stale());
        }
        self.paragraph_text(citation)?.get(citation.bytes.clone()).ok_or_else(stale)
    }

    fn paragraph_text(&self, citation: &WordCitation) -> Result<&str, TemporaryReferenceError> {
        citation.paragraph.checked_sub(1).and_then(|index| self.paragraphs.get(index)).map(String::as_str)
            .ok_or(TemporaryReferenceError::Index(ReferenceError::StaleCitation))
    }

    fn verified_bytes(&self, store: &WorkspaceStore) -> Result<Vec<u8>, TemporaryReferenceError> {
        let Some((folder, path)) = &self.linked else { return verified_source(&self.source) };
        let bytes = store.read_linked_document(self.scope.workspace, *folder, path)
            .map_err(TemporaryReferenceError::LinkedRead)?;
        check_fingerprint(&self.source, &bytes)?;
        Ok(bytes)
    }
}

/// Extracts main-document paragraph text in XML order from a bounded DOCX package.
pub fn extract_docx_paragraphs(bytes: &[u8]) -> Result<Vec<String>, TemporaryReferenceError> {
    with_docx_body(bytes, |body, ns| extract_paragraphs(body, ns))
}

pub(crate) fn with_docx_body<T>(
    bytes: &[u8], visit: impl FnOnce(roxmltree::Node<'_, '_>, &str) -> Result<T, TemporaryReferenceError>,
) -> Result<T, TemporaryReferenceError> {
    use roxmltree::{Document, ParsingOptions};
    use TemporaryReferenceError::InvalidWordDocument;

    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| InvalidWordDocument)?;
    let part = zip.by_name("word/document.xml").map_err(|_| InvalidWordDocument)?;
    let mut xml = String::new();
    part.take(MAX_XML_BYTES + 1).read_to_string(&mut xml).map_err(|_| InvalidWordDocument)?;
    if xml.len() as u64 > MAX_XML_BYTES {
        return Err(InvalidWordDocument);
    }
    let doc = Document::parse_with_options(&xml, ParsingOptions { nodes_limit: 500_000, ..ParsingOptions::default() })
        .map_err(|_| InvalidWordDocument)?;
    if doc.descendants().any(|node| node.ancestors().nth(128).is_some()) {
        return Err(InvalidWordDocument);
    }
    let root = doc.root_element();
    let ns = root.tag_name().namespace().filter(|ns| matches!(*ns, WORD_NS | STRICT_WORD_NS))
        .ok_or(InvalidWordDocument)?;
    if !root.has_tag_name((ns, "document")) {
        return Err(InvalidWordDocument);
    }
    let body = root.children().find(|node| node.has_tag_name((ns, "body"))).ok_or(InvalidWordDocument)?;
    visit(body, ns)
}

pub(crate) fn extract_paragraphs(
    body: roxmltree::Node<'_, '_>, ns: &str,
) -> Result<Vec<String>, TemporaryReferenceError> {
    use TemporaryReferenceError::InvalidWordDocument;
    let excluded = |node: roxmltree::Node<'_, '_>| {
        matches!(node.tag_name().name(), "del" | "moveFrom" | "txbxContent" | "AlternateContent")
    };
    let mut paragraphs = Vec::new();
    for paragraph in body.descendants().filter(|node| node.has_tag_name((ns, "p"))) {
        if paragraph.ancestors().any(excluded) {
            continue;
        }
        if paragraphs.len() == MAX_PARAGRAPHS {
            return Err(InvalidWordDocument);
        }
        let mut text = String::new();
        for run in paragraph.descendants().filter(|node| node.has_tag_name((ns, "r"))) {
            if run.ancestors().take_while(|node| *node != paragraph)
                .any(|node| excluded(node) || node.has_tag_name((ns, "p"))) {
                continue;
            }
            for child in run.children().filter(|node| node.tag_name().namespace() == Some(ns)) {
                match child.tag_name().name() {
                    "t" => {
                        for value in child.children().filter(roxmltree::Node::is_text) {
                            text.push_str(value.text().unwrap_or_default());
                        }
                    }
                    "tab" => text.push('\t'),
                    "br" | "cr" => text.push('\n'),
                    _ => {}
                }
            }
        }
        paragraphs.push(text);
    }
    Ok(paragraphs)
}
