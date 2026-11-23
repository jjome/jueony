use std::fmt;

use jueony_editor_native::{
    DocumentError, DocumentVersion, EditReceipt, Jueony, ReplaceText, TextPosition, TextRange,
};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AgentEditError {
    StaleDocument,
    StaleRevision,
    ChangedContext,
    InvalidRange,
    InvalidReplacement,
    ProtectedRange,
    Engine(DocumentError),
}

impl fmt::Display for AgentEditError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::StaleDocument => "변경을 검토하던 문서가 닫혔거나 다른 문서가 열렸습니다.",
            Self::StaleRevision => "변경을 검토하는 동안 문서가 편집되었습니다.",
            Self::ChangedContext => "검토할 때 읽은 본문과 현재 본문이 다릅니다.",
            Self::InvalidRange => "본문 문단 안에서 올바른 글자 범위를 선택하세요.",
            Self::InvalidReplacement => "바꿀 문장에 지원하지 않는 제어 문자가 있습니다.",
            Self::ProtectedRange => "이 본문 위치는 제안한 편집을 지원하지 않습니다.",
            Self::Engine(_) => "선택한 본문 변경을 적용할 수 없습니다.",
        })
    }
}

impl std::error::Error for AgentEditError {}

/// Owns a selection captured from one active editor before asking for a proposal.
pub(crate) struct AgentEditCapture {
    version: DocumentVersion,
    range: TextRange,
    before: String,
    paragraph_digest: [u8; 32],
}

impl AgentEditCapture {
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, range: TextRange,
    ) -> Result<Self, AgentEditError> {
        let paragraph = editor.paragraph(version, range.paragraph).map_err(document_error)?;
        let before = paragraph.get(range.bytes.clone()).ok_or(AgentEditError::InvalidRange)?;
        if before.chars().any(char::is_control) {
            return Err(AgentEditError::ProtectedRange);
        }
        Ok(Self {
            version,
            range,
            before: before.to_owned(),
            paragraph_digest: Sha256::digest(paragraph.as_bytes()).into(),
        })
    }

    pub(crate) fn selected_text(&self) -> &str {
        &self.before
    }

    /// Turns model output into literal replacement text for the already captured range.
    pub(crate) fn propose(self, replacement: String) -> Result<AgentEditProposal, AgentEditError> {
        if replacement.chars().any(char::is_control)
            || self.range.bytes.start.checked_add(replacement.len()).is_none()
        {
            return Err(AgentEditError::InvalidReplacement);
        }
        Ok(AgentEditProposal { capture: self, replacement })
    }
}

impl fmt::Debug for AgentEditCapture {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("AgentEditCapture")
            .field("version", &self.version)
            .field("range", &self.range)
            .finish_non_exhaustive()
    }
}

pub(crate) struct AgentEditProposal {
    capture: AgentEditCapture,
    replacement: String,
}

pub(crate) struct AgentEditPreview<'a> {
    pub(crate) version: DocumentVersion,
    pub(crate) range: &'a TextRange,
    pub(crate) before: &'a str,
    pub(crate) after: &'a str,
}

impl fmt::Debug for AgentEditPreview<'_> {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("AgentEditPreview")
            .field("version", &self.version)
            .field("range", &self.range)
            .finish_non_exhaustive()
    }
}

impl AgentEditProposal {
    pub(crate) fn preview(&self) -> AgentEditPreview<'_> {
        AgentEditPreview {
            version: self.capture.version,
            range: &self.capture.range,
            before: &self.capture.before,
            after: &self.replacement,
        }
    }

    /// Call only for an explicit approval of these exact before and after values.
    pub(crate) fn approve(self) -> ApprovedAgentEdit {
        ApprovedAgentEdit(self)
    }
}

impl fmt::Debug for AgentEditProposal {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("AgentEditProposal").field("capture", &self.capture).finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub(crate) struct ApprovedAgentEdit(AgentEditProposal);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AgentEditOutcome {
    Applied(EditReceipt),
    Unchanged(DocumentVersion),
}

impl ApprovedAgentEdit {
    /// Consumes this approval against the same editor and its current active document version.
    pub(crate) fn apply(
        self, editor: &mut Jueony, current: DocumentVersion,
    ) -> Result<AgentEditOutcome, AgentEditError> {
        let AgentEditProposal { capture, replacement } = self.0;
        if capture.version.document != current.document {
            return Err(AgentEditError::StaleDocument);
        }
        if capture.version != current {
            return Err(AgentEditError::StaleRevision);
        }
        let paragraph = editor.paragraph(current, capture.range.paragraph).map_err(document_error)?;
        let actual: [u8; 32] = Sha256::digest(paragraph.as_bytes()).into();
        if actual != capture.paragraph_digest
            || paragraph.get(capture.range.bytes.clone()) != Some(capture.before.as_str())
        {
            return Err(AgentEditError::ChangedContext);
        }

        let caret = TextPosition {
            paragraph: capture.range.paragraph,
            byte: capture.range.bytes.start + replacement.len(),
        };
        let version = editor.replace_text(ReplaceText {
            version: current,
            range: capture.range,
            replacement: &replacement,
        }).map_err(document_error)?;
        if version == current {
            Ok(AgentEditOutcome::Unchanged(current))
        } else {
            Ok(AgentEditOutcome::Applied(EditReceipt { version, caret }))
        }
    }
}

fn document_error(error: DocumentError) -> AgentEditError {
    match error {
        DocumentError::DocumentNotFound => AgentEditError::StaleDocument,
        DocumentError::StaleVersion => AgentEditError::StaleRevision,
        DocumentError::InvalidRange => AgentEditError::InvalidRange,
        DocumentError::Unsupported | DocumentError::ProtectedDocument => AgentEditError::ProtectedRange,
        error => AgentEditError::Engine(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, Paragraph, open};
    use std::ops::Range;

    const BODY: Paragraph = Paragraph { section: 0, index: 0 };
    const NEIGHBOR: Paragraph = Paragraph { section: 0, index: 1 };
    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    const BODY_TEXT: &str = "왼쪽 📝 e\u{301} 오른쪽";
    const SELECTED: &str = "📝 e\u{301}";
    const NEIGHBOR_TEXT: &str = "이웃 문단과 원래 값";

    #[test]
    fn opens_both_native_formats_and_applies_a_single_undoable_unicode_edit() {
        let replacement = "한글🙂 {\"tool\":\"edit\"}";
        let expected = BODY_TEXT.replace(SELECTED, replacement);
        for format in FORMATS {
            let (mut editor, version) = reopened_fixture(format, BODY_TEXT);
            let capture = AgentEditCapture::capture(&editor, version, selection(BODY_TEXT)).unwrap();
            assert_eq!(capture.selected_text(), SELECTED);
            let proposed = capture.propose(replacement.to_owned()).unwrap();
            let preview = proposed.preview();
            assert_eq!(preview.version, version);
            assert_eq!(*preview.range, selection(BODY_TEXT));
            assert_eq!(preview.before, SELECTED);
            assert_eq!(preview.after, replacement);
            assert!(!format!("{preview:?}").contains(replacement));
            assert!(!format!("{proposed:?}").contains(SELECTED));
            assert!(!format!("{proposed:?}").contains(replacement));

            let approved = proposed.approve();
            assert!(!format!("{approved:?}").contains(SELECTED));
            assert_eq!(editor.paragraph(version, BODY).unwrap(), BODY_TEXT);
            let outcome = approved.apply(&mut editor, version).unwrap();
            let AgentEditOutcome::Applied(receipt) = outcome else { panic!("expected an edit") };
            assert_eq!(receipt.version.document, version.document);
            assert_eq!(receipt.version.revision, version.revision + 1);
            assert_eq!(receipt.caret, TextPosition {
                paragraph: BODY,
                byte: selection(BODY_TEXT).bytes.start + replacement.len(),
            });
            assert_eq!(editor.paragraph(receipt.version, BODY).unwrap(), expected);
            assert_eq!(editor.paragraph(receipt.version, NEIGHBOR).unwrap(), NEIGHBOR_TEXT);

            let output = editor.encode_document(receipt.version, format).unwrap();
            let mut fresh = open();
            let parsed = fresh.open_document(&output).unwrap();
            assert_eq!(fresh.paragraph(parsed, BODY).unwrap(), expected);
            assert_eq!(fresh.paragraph(parsed, NEIGHBOR).unwrap(), NEIGHBOR_TEXT);

            let undone = editor.undo(receipt.version).unwrap();
            assert_eq!(editor.paragraph(undone, BODY).unwrap(), BODY_TEXT);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.paragraph(redone, BODY).unwrap(), expected);
            assert_eq!(editor.paragraph(redone, NEIGHBOR).unwrap(), NEIGHBOR_TEXT);
        }
    }

    #[test]
    fn cancel_and_effective_noop_leave_the_version_and_history_unchanged() {
        for format in FORMATS {
            let (mut editor, version) = reopened_fixture(format, BODY_TEXT);
            let capture = || AgentEditCapture::capture(&editor, version, selection(BODY_TEXT)).unwrap();
            let cancelled = capture().propose("cancelled draft".to_owned()).unwrap();
            drop(cancelled);
            let unchanged = capture().propose(SELECTED.to_owned()).unwrap().approve();
            assert_eq!(unchanged.apply(&mut editor, version), Ok(AgentEditOutcome::Unchanged(version)));
            assert_eq!(editor.paragraph(version, BODY).unwrap(), BODY_TEXT);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        }
    }

    #[test]
    fn changed_active_document_revision_and_paragraph_digest_all_reject() {
        for format in FORMATS {
            let (mut editor, version) = reopened_fixture(format, BODY_TEXT);
            let capture = || AgentEditCapture::capture(&editor, version, selection(BODY_TEXT)).unwrap();
            let wrong_document = capture().propose("nothing applied".to_owned()).unwrap().approve();
            let obsolete_revision = capture().propose("nothing applied".to_owned()).unwrap().approve();
            let false_current = capture().propose("nothing applied".to_owned()).unwrap().approve();
            let wrong_context = capture().propose("nothing applied".to_owned()).unwrap().approve();

            let same_bytes = editor.encode_document(version, format).unwrap();
            let other = editor.open_document(&same_bytes).unwrap();
            assert_eq!(wrong_document.apply(&mut editor, other), Err(AgentEditError::StaleDocument));
            assert_eq!(editor.paragraph(other, BODY).unwrap(), BODY_TEXT);

            let active = edit(&mut editor, version, range(NEIGHBOR, 0..0), "수동 변경 ");
            assert_eq!(obsolete_revision.apply(&mut editor, active), Err(AgentEditError::StaleRevision));
            assert_eq!(false_current.apply(&mut editor, version), Err(AgentEditError::StaleRevision));
            assert_eq!(editor.paragraph(active, BODY).unwrap(), BODY_TEXT);
            assert_eq!(editor.paragraph(active, NEIGHBOR).unwrap(), format!("수동 변경 {NEIGHBOR_TEXT}"));

            let alternate = BODY_TEXT.replace("오른쪽", "달라진 이웃");
            let (mut distinct_editor, equal_local_version) = reopened_fixture(format, &alternate);
            assert_eq!(equal_local_version, version);
            assert_eq!(
                wrong_context.apply(&mut distinct_editor, equal_local_version),
                Err(AgentEditError::ChangedContext)
            );
            assert_eq!(distinct_editor.paragraph(equal_local_version, BODY).unwrap(), alternate);
        }
    }

    #[test]
    fn invalid_scalar_boundaries_and_untrusted_control_text_never_change_documents() {
        for format in FORMATS {
            let (mut editor, version) = reopened_fixture(format, BODY_TEXT);
            let start = selection(BODY_TEXT).bytes.start;
            for bad in [start + 1..start + 2, start + 1..start, 0..BODY_TEXT.len() + 1] {
                assert!(matches!(
                    AgentEditCapture::capture(&editor, version, range(BODY, bad)),
                    Err(AgentEditError::InvalidRange)
                ));
            }
            for replacement in ["첫째 줄\n둘째 줄", "탭\t키", "잘못된\0널", "\u{009b}"] {
                let capture = AgentEditCapture::capture(&editor, version, selection(BODY_TEXT)).unwrap();
                assert!(matches!(capture.propose(replacement.to_owned()), Err(AgentEditError::InvalidReplacement)));
            }
            assert_eq!(editor.paragraph(version, BODY).unwrap(), BODY_TEXT);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        }
    }

    #[test]
    fn the_native_engine_rejects_a_table_anchor_without_mutation_or_history() {
        for format in FORMATS {
            let mut source = open();
            let blank = source.create_document().unwrap();
            let with_table = source.insert_table(blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 2).unwrap();
            let encoded = source.encode_document(with_table, format).unwrap();
            let mut editor = open();
            let version = editor.open_document(&encoded).unwrap();
            let original_tables = editor.tables(version, BODY).unwrap();
            assert_eq!(original_tables.len(), 1);
            let original_text = editor.paragraph(version, BODY).unwrap().to_owned();
            let proposal = AgentEditCapture::capture(&editor, version, range(BODY, 0..0)).unwrap()
                .propose("허용되지 않는 위치".to_owned()).unwrap();
            assert_eq!(proposal.approve().apply(&mut editor, version), Err(AgentEditError::ProtectedRange));
            assert_eq!(editor.paragraph(version, BODY).unwrap(), original_text);
            assert_eq!(editor.tables(version, BODY).unwrap(), original_tables);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        }
    }

    fn reopened_fixture(format: DocumentFormat, text: &str) -> (Jueony, DocumentVersion) {
        let mut source = open();
        let blank = source.create_document().unwrap();
        let first = edit(&mut source, blank, range(BODY, 0..0), text);
        let divided = source.split_paragraph(first, TextPosition { paragraph: BODY, byte: text.len() }).unwrap();
        let author = edit(&mut source, divided.version, range(NEIGHBOR, 0..0), NEIGHBOR_TEXT);
        let encoded = source.encode_document(author, format).unwrap();
        let mut editor = open();
        let version = editor.open_document(&encoded).unwrap();
        assert_eq!(editor.paragraph(version, BODY).unwrap(), text);
        (editor, version)
    }

    fn range(paragraph: Paragraph, bytes: Range<usize>) -> TextRange {
        TextRange { paragraph, bytes }
    }

    fn selection(text: &str) -> TextRange {
        let start = text.find(SELECTED).unwrap();
        range(BODY, start..start + SELECTED.len())
    }

    fn edit(editor: &mut Jueony, version: DocumentVersion, range: TextRange, replacement: &str) -> DocumentVersion {
        editor.replace_text(ReplaceText { version, range, replacement }).unwrap()
    }
}
