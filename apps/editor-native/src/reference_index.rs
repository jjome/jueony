#[path = "reference_question.rs"]
mod question;
// N036: BM25 and hybrid passage ranking for the reference tool.
#[path = "reference_ranked.rs"]
mod ranked;

use crate::workspaces::WorkspaceId;
use crate::{DocumentError, DocumentSourceLocation, DocumentVersion, Jueony};
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_ATTACHMENTS: usize = 64;
const MAX_INDEX_BYTES: usize = 16 * 1024 * 1024;
const MAX_BLOCKS: usize = 32_768;
pub const MAX_MATCHES: usize = 64;
static NEXT_INDEX: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ReferenceId(u64);

#[derive(Debug, Eq, PartialEq)]
pub enum ReferenceError {
    WrongWorkspace,
    UnknownReference,
    StaleCitation,
    InvalidLabel,
    InvalidQuery,
    LimitReached,
    Document(DocumentError),
}

impl fmt::Display for ReferenceError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::WrongWorkspace => "현재 업무에서 참조한 자료를 선택하세요.",
            Self::UnknownReference => "선택한 참고 자료를 찾을 수 없습니다.",
            Self::StaleCitation => "참고 자료가 바뀌었습니다. 다시 검색하세요.",
            Self::InvalidLabel => "참고 자료 이름을 확인하세요.",
            Self::InvalidQuery => "검색할 내용을 입력하세요.",
            Self::LimitReached => "메모리에서 검색할 참고 자료의 한도에 도달했습니다.",
            Self::Document(_) => "문서의 참고 자료 원문을 읽을 수 없습니다.",
        })
    }
}

impl std::error::Error for ReferenceError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Citation {
    index: u64,
    workspace: WorkspaceId,
    reference: ReferenceId,
    generation: u64,
    block: usize,
    location: DocumentSourceLocation,
    bytes: Range<usize>,
}

impl Citation {
    pub fn reference(&self) -> ReferenceId {
        self.reference
    }

    pub fn same_source(&self, other: &Self) -> bool {
        self.index == other.index && self.workspace == other.workspace && self.reference == other.reference
    }

    pub fn location(&self) -> DocumentSourceLocation {
        self.location
    }

    pub fn bytes(&self) -> Range<usize> {
        self.bytes.clone()
    }
}

pub struct ReferenceMatches {
    pub citations: Vec<Citation>,
    pub has_more: bool,
}

pub struct ReferenceIndex {
    id: u64,
    workspace: WorkspaceId,
    next: u64,
    bytes: usize,
    references: BTreeMap<ReferenceId, AttachedDocument>,
}

struct AttachedDocument {
    label: String,
    generation: u64,
    bytes: usize,
    blocks: Vec<TextBlock>,
}

struct TextBlock {
    location: DocumentSourceLocation,
    text: String,
}

impl ReferenceIndex {
    pub(crate) fn identity(&self) -> u64 {
        self.id
    }

    pub fn new(workspace: WorkspaceId) -> Result<Self, ReferenceError> {
        let id = NEXT_INDEX.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |next| next.checked_add(1))
            .map_err(|_| ReferenceError::LimitReached)?;
        Ok(Self { id, workspace, next: 1, bytes: 0, references: BTreeMap::new() })
    }

    pub fn attach(
        &mut self,
        workspace: WorkspaceId,
        label: String,
        editor: &Jueony,
        document: DocumentVersion,
    ) -> Result<ReferenceId, ReferenceError> {
        self.check_attachment(workspace, &label)?;
        let (blocks, bytes) = collect_document(
            editor, document, MAX_INDEX_BYTES - self.bytes, MAX_BLOCKS - self.block_count(),
        )?;
        self.insert_attachment(label, blocks, bytes)
    }

    pub(crate) fn attach_text(
        &mut self, workspace: WorkspaceId, label: String, text: &str,
    ) -> Result<ReferenceId, ReferenceError> {
        self.check_attachment(workspace, &label)?;
        let block_limit = MAX_BLOCKS - self.block_count();
        let byte_limit = MAX_INDEX_BYTES - self.bytes;
        let mut blocks = Vec::new();
        let mut bytes = 0;
        for (index, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            if blocks.len() == block_limit || line.len() > byte_limit - bytes {
                return Err(ReferenceError::LimitReached);
            }
            bytes += line.len();
            blocks.push(TextBlock {
                location: DocumentSourceLocation::Body(crate::Paragraph { section: 0, index }),
                text: line.to_owned(),
            });
        }
        self.insert_attachment(label, blocks, bytes)
    }

    fn check_attachment(&self, workspace: WorkspaceId, label: &str) -> Result<(), ReferenceError> {
        self.require_workspace(workspace)?;
        if label.trim().is_empty() || label.len() > 512 || label.chars().any(char::is_control) {
            return Err(ReferenceError::InvalidLabel);
        }
        if self.references.len() == MAX_ATTACHMENTS {
            return Err(ReferenceError::LimitReached);
        }
        Ok(())
    }

    fn insert_attachment(
        &mut self, label: String, blocks: Vec<TextBlock>, bytes: usize,
    ) -> Result<ReferenceId, ReferenceError> {
        let id = ReferenceId(self.next);
        self.next = self.next.checked_add(1).ok_or(ReferenceError::LimitReached)?;
        self.bytes += bytes;
        self.references.insert(id, AttachedDocument { label, generation: 1, bytes, blocks });
        Ok(id)
    }

    /// Updates one explicitly selected attachment and expires existing citations to it.
    pub fn refresh(
        &mut self,
        workspace: WorkspaceId,
        reference: ReferenceId,
        editor: &Jueony,
        document: DocumentVersion,
    ) -> Result<(), ReferenceError> {
        self.require_workspace(workspace)?;
        let blocks_used = self.block_count();
        let item = self.references.get_mut(&reference).ok_or(ReferenceError::UnknownReference)?;
        let remaining = MAX_INDEX_BYTES - (self.bytes - item.bytes);
        let available_blocks = MAX_BLOCKS - (blocks_used - item.blocks.len());
        let (blocks, bytes) = collect_document(editor, document, remaining, available_blocks)?;
        let generation = item.generation.checked_add(1).ok_or(ReferenceError::LimitReached)?;
        self.bytes = self.bytes - item.bytes + bytes;
        item.bytes = bytes;
        item.blocks = blocks;
        item.generation = generation;
        Ok(())
    }

    /// Invalidates citations after the caller has verified that the source bytes are unchanged.
    pub fn expire_citations(
        &mut self, workspace: WorkspaceId, reference: ReferenceId,
    ) -> Result<(), ReferenceError> {
        self.require_workspace(workspace)?;
        let item = self.references.get_mut(&reference).ok_or(ReferenceError::UnknownReference)?;
        item.generation = item.generation.checked_add(1).ok_or(ReferenceError::LimitReached)?;
        Ok(())
    }

    pub fn remove(&mut self, workspace: WorkspaceId, reference: ReferenceId) -> Result<(), ReferenceError> {
        self.require_workspace(workspace)?;
        let item = self.references.remove(&reference).ok_or(ReferenceError::UnknownReference)?;
        self.bytes -= item.bytes;
        Ok(())
    }

    /// Finds case-sensitive literal matches only in the explicitly selected attachments.
    /// A bare ASCII numeric query in a table cell must match a complete numeric value.
    pub fn find(
        &self,
        workspace: WorkspaceId,
        selected: &[ReferenceId],
        needle: &str,
    ) -> Result<ReferenceMatches, ReferenceError> {
        self.require_workspace(workspace)?;
        if needle.trim().is_empty() {
            return Err(ReferenceError::InvalidQuery);
        }
        // Validate every requested ID before returning results from any of the attachments.
        let mut seen = HashSet::new();
        let selected = selected.iter().copied().filter(|id| seen.insert(*id)).map(|reference| {
            let item = self.references.get(&reference).ok_or(ReferenceError::UnknownReference)?;
            Ok((reference, item))
        }).collect::<Result<Vec<_>, ReferenceError>>()?;
        let mut citations = Vec::new();
        let unsigned = needle.strip_prefix(['-', '−']).unwrap_or(needle);
        let numeric = unsigned.as_bytes().first().is_some_and(u8::is_ascii_digit)
            && unsigned.as_bytes().last().is_some_and(u8::is_ascii_digit)
            && unsigned.bytes().all(|byte| byte.is_ascii_digit() || matches!(byte, b',' | b'.'));
        for (reference, document) in selected {
            for (block, entry) in document.blocks.iter().enumerate() {
                for (start, found) in entry.text.match_indices(needle) {
                    let end = start + found.len();
                    if numeric && matches!(entry.location, DocumentSourceLocation::Cell(_))
                        && !whole_table_number(entry.text.as_bytes(), start, end)
                    {
                        continue;
                    }
                    if citations.len() == MAX_MATCHES {
                        return Ok(ReferenceMatches { citations, has_more: true });
                    }
                    citations.push(Citation {
                        index: self.id,
                        workspace,
                        reference,
                        generation: document.generation,
                        block,
                        location: entry.location,
                        bytes: start..end,
                    });
                }
            }
        }
        Ok(ReferenceMatches { citations, has_more: false })
    }

    /// Resolves a citation to its display label and exact original match.
    pub fn read(&self, workspace: WorkspaceId, citation: &Citation) -> Result<(&str, &str), ReferenceError> {
        self.citation_text(workspace, citation).map(|(label, _, excerpt)| (label, excerpt))
    }

    pub(crate) fn read_original_location(&self, workspace: WorkspaceId, citation: &Citation) -> Result<&str, ReferenceError> {
        self.citation_text(workspace, citation).map(|(_, original, _)| original)
    }

    fn citation_text(&self, workspace: WorkspaceId, citation: &Citation) -> Result<(&str, &str, &str), ReferenceError> {
        self.require_workspace(workspace)?;
        if citation.workspace != workspace {
            return Err(ReferenceError::WrongWorkspace);
        }
        if citation.index != self.id {
            return Err(ReferenceError::StaleCitation);
        }
        let item = self.references.get(&citation.reference).ok_or(ReferenceError::StaleCitation)?;
        if item.generation != citation.generation {
            return Err(ReferenceError::StaleCitation);
        }
        let entry = item.blocks.get(citation.block).filter(|entry| entry.location == citation.location)
            .ok_or(ReferenceError::StaleCitation)?;
        let text = entry.text.get(citation.bytes.clone()).ok_or(ReferenceError::StaleCitation)?;
        Ok((&item.label, &entry.text, text))
    }

    fn require_workspace(&self, workspace: WorkspaceId) -> Result<(), ReferenceError> {
        if self.workspace == workspace { Ok(()) } else { Err(ReferenceError::WrongWorkspace) }
    }

    fn block_count(&self) -> usize {
        self.references.values().map(|document| document.blocks.len()).sum()
    }
}

// An adjacent digit, or a grouping/decimal mark followed by a digit, extends a cell value.
fn whole_table_number(text: &[u8], start: usize, end: usize) -> bool {
    fn extends_number(mut outward: impl Iterator<Item = u8>) -> bool {
        match outward.next() {
            Some(byte) if byte.is_ascii_digit() => true,
            Some(b',' | b'.') => outward.next().is_some_and(|byte| byte.is_ascii_digit()),
            _ => false,
        }
    }
    !extends_number(text[..start].iter().rev().copied())
        && !extends_number(text[end..].iter().copied())
        && !(text[start].is_ascii_digit()
            && (text[..start].ends_with(b"-") || text[..start].ends_with("−".as_bytes())))
}

#[cfg(test)]
#[test]
fn whole_table_number_distinguishes_adjacent_values_and_unit_suffixes() {
    let number = "47,500";
    for (text, expected) in [
        ("승인 😀 47,500원", true),
        ("47,500. 다음 항목", true),
        ("147,500원", false),
        ("47,500.50원", false),
        ("1,47,500", false),
        ("47,5000원", false),
        ("-47,500원", false),
        ("−47,500원", false),
    ] {
        let start = text.find(number).unwrap();
        assert_eq!(whole_table_number(text.as_bytes(), start, start + number.len()), expected, "{text}");
    }
    for text in ["-47,500원", "−47,500원"] {
        assert!(whole_table_number(text.as_bytes(), 0, text.len() - "원".len()));
    }
}

fn collect_document(
    editor: &Jueony,
    document: DocumentVersion,
    byte_limit: usize,
    block_limit: usize,
) -> Result<(Vec<TextBlock>, usize), ReferenceError> {
    let positions = editor.source_locations(document).map_err(ReferenceError::Document)?;
    let mut bytes = 0;
    let mut blocks = Vec::new();
    for location in positions {
        let text = editor.source_text(document, location).map_err(ReferenceError::Document)?;
        if text.trim().is_empty() {
            continue;
        }
        if blocks.len() == block_limit || text.len() > byte_limit - bytes {
            return Err(ReferenceError::LimitReached);
        }
        blocks.push(TextBlock { location, text: text.to_owned() });
        bytes += text.len();
    }
    Ok((blocks, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};
    use crate::{
        CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText, ReplaceText, TextPosition, TextRange, open,
    };

    const BODY: Paragraph = Paragraph { section: 0, index: 0 };

    fn workspaces() -> (WorkspaceId, WorkspaceId) {
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let mut create = |name| {
            let WorkspaceChange::WorkspaceCreated(id) = store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap()
            else { panic!("expected workspace") };
            id
        };
        (create("업무 하나"), create("업무 둘"))
    }

    fn author(editor: &mut Jueony, text: &str) -> DocumentVersion {
        let blank = editor.create_document().unwrap();
        editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: text,
        }).unwrap()
    }

    #[test]
    fn returns_only_explicitly_selected_body_and_table_citations_in_both_formats() {
        let (office, other) = workspaces();
        let mut editor = open();
        let body = "일정 😀 본문";
        let authored = author(&mut editor, body);
        let table = editor.insert_table(authored, TextPosition { paragraph: BODY, byte: body.len() }, 1, 2).unwrap();
        let anchor = Paragraph { index: 1, ..BODY };
        let cell = CellParagraph { table: editor.tables(table, anchor).unwrap()[0], row: 0, column: 0, paragraph: 0 };
        let written = editor.replace_cell_text(ReplaceCellText {
            version: table,
            range: CellTextRange { paragraph: cell, bytes: 0..0 },
            replacement: "표 일정 😀",
        }).unwrap().version;
        let excluded = author(&mut editor, "일정 😀 다른 파일");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = editor.encode_document(written, format).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            let mut index = ReferenceIndex::new(office).unwrap();
            let approved = index.attach(office, "선택 자료".to_owned(), &editor, reopened).unwrap();
            let second = index.attach(office, "다른 자료".to_owned(), &editor, excluded).unwrap();
            assert!(matches!(index.find(other, &[approved], "일정"), Err(ReferenceError::WrongWorkspace)));
            let matches = index.find(office, &[approved, approved], "일정 😀").unwrap();
            assert_eq!(matches.citations.len(), 2);
            assert!(!matches.has_more);
            assert_eq!(matches.citations[0].location(), DocumentSourceLocation::Body(BODY));
            assert_eq!(matches.citations[1].location(), DocumentSourceLocation::Cell(cell));
            assert!(matches.citations.iter().all(|citation| citation.reference() == approved));
            assert_eq!(index.read(office, &matches.citations[1]).unwrap(), ("선택 자료", "일정 😀"));
            let combined = index.find(office, &[approved, second, approved], "일정 😀").unwrap();
            assert_eq!(combined.citations.len(), 3);
            let second_citation = &combined.citations[2];
            assert_eq!(second_citation.reference(), second);
            assert_eq!(second_citation.location(), DocumentSourceLocation::Body(BODY));
            assert_eq!(second_citation.bytes(), 0.."일정 😀".len());
            assert_eq!(index.read(office, second_citation).unwrap(), ("다른 자료", "일정 😀"));
            assert_eq!(index.read(other, second_citation), Err(ReferenceError::WrongWorkspace));
            index.remove(office, second).unwrap();
            assert_eq!(index.read(office, second_citation), Err(ReferenceError::StaleCitation));
            assert_eq!(index.read(office, &combined.citations[1]).unwrap(), ("선택 자료", "일정 😀"));
            assert!(index.find(office, &[approved], "없는 문구").unwrap().citations.is_empty());
            assert!(index.find(office, &[], "일정").unwrap().citations.is_empty());
        }
    }

    #[test]
    #[cfg(windows)]
    fn native_corpus_preserves_expected_evidence_in_both_formats() {
        use serde_json::Value;
        use std::{fs, path::Path};

        let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rag-evaluation");
        let read_json = |name: &str| -> Value {
            serde_json::from_slice(&fs::read(corpus.join(name)).unwrap()).unwrap()
        };
        let manifest = read_json("manifest.json");
        let evaluation = read_json("evaluation-cases.json");
        let (office, other) = workspaces();
        let mut index = ReferenceIndex::new(office).unwrap();
        let mut other_index = ReferenceIndex::new(other).unwrap();
        let mut cases_checked = 0;
        for case in evaluation["cases"].as_array().unwrap() {
            let mut checked = false;
            for expected in case["expectedDocs"].as_array().unwrap() {
                let document = manifest["documents"].as_array().unwrap().iter()
                    .find(|document| document["id"] == *expected).unwrap();
                let files = document["files"].as_array().unwrap();
                let (workspace, index) = if case["workspace"] == "workspace-other" {
                    (other, &mut other_index)
                } else {
                    (office, &mut index)
                };
                for file in files.iter().filter(|file| matches!(file["format"].as_str(), Some("hwp" | "hwpx"))) {
                    let path = file["path"].as_str().unwrap();
                    let bytes = fs::read(corpus.join(path)).unwrap();
                    let mut editor = open();
                    let version = editor.open_document(&bytes).unwrap_or_else(|error| {
                        panic!("{path}: {error:?}")
                    });
                    let source = index.attach(workspace, path.to_owned(), &editor, version).unwrap();
                    for evidence in case["expectedEvidence"].as_array().unwrap() {
                        let evidence = evidence.as_str().unwrap();
                        let matches = index.find(workspace, &[source], evidence).unwrap();
                        assert!(!matches.citations.is_empty(), "{path}: {evidence}");
                        for citation in matches.citations {
                            assert_eq!(index.read(workspace, &citation).unwrap(), (path, evidence));
                        }
                    }
                    index.remove(workspace, source).unwrap();
                    checked = true;
                }
            }
            cases_checked += usize::from(checked);
        }
        assert_eq!(cases_checked, 9);
    }

    #[test]
    fn old_citations_expire_on_refresh_remove_or_a_new_index() {
        let (office, _) = workspaces();
        let mut editor = open();
        let original = author(&mut editor, &"한".repeat(MAX_MATCHES + 1));
        let mut index = ReferenceIndex::new(office).unwrap();
        let source = index.attach(office, "자료".into(), &editor, original).unwrap();
        let hits = index.find(office, &[source], "한").unwrap();
        assert!(hits.has_more);
        assert_eq!(hits.citations.len(), MAX_MATCHES);
        let first = &hits.citations[0];
        assert_eq!(first.bytes(), 0..3);
        let mut replacement_index = ReferenceIndex::new(office).unwrap();
        let repeated_id = replacement_index.attach(office, "다시 연결".into(), &editor, original).unwrap();
        assert_eq!(source, repeated_id);
        assert_eq!(replacement_index.read(office, first), Err(ReferenceError::StaleCitation));

        let current = editor.replace_text(ReplaceText {
            version: original, range: TextRange { paragraph: BODY, bytes: 0..3 }, replacement: "새",
        }).unwrap();
        assert_eq!(
            index.refresh(office, source, &editor, original),
            Err(ReferenceError::Document(DocumentError::StaleVersion)),
        );
        assert_eq!(index.read(office, first).unwrap().1, "한");
        index.refresh(office, source, &editor, current).unwrap();
        assert_eq!(index.read(office, first), Err(ReferenceError::StaleCitation));
        let found = index.find(office, &[source], "새").unwrap();
        assert_eq!(index.read(office, &found.citations[0]).unwrap().1, "새");
        index.remove(office, source).unwrap();
        assert_eq!(index.read(office, &found.citations[0]), Err(ReferenceError::StaleCitation));
    }
}
