use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::{BodyReplacementReceipt, BodyTextMatches, DocumentError, DocumentVersion, Jueony};

const MAX_PAIR_BYTES: usize = 16 * 1024;
const MAX_INSERTED_BYTES: usize = 1024 * 1024;
const MAX_NAME_BYTES: usize = 64;

#[derive(Debug, PartialEq, Eq)]
pub enum MacroRecipeError {
    InvalidTemplate,
    MissingVariable(String),
    InvalidText,
    EmptyNeedle,
    TooLarge,
    TooManyMatches,
    StaleDocument,
    StaleRevision,
    ChangedMatches,
    ChangedSource,
    Document(DocumentError),
}

impl fmt::Display for MacroRecipeError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTemplate => output.write_str("변수 자리표식의 형식을 확인하세요."),
            Self::MissingVariable(name) => write!(output, "{name} 변수의 값을 입력하세요."),
            Self::InvalidText => output.write_str("치환 문구에 지원하지 않는 제어 문자가 있습니다."),
            Self::EmptyNeedle => output.write_str("찾을 문구를 입력하세요."),
            Self::TooLarge => output.write_str("치환 문구 또는 전체 삽입량이 허용 크기를 넘었습니다."),
            Self::TooManyMatches => output.write_str("한 번에 바꿀 수 있는 찾기 결과 수를 넘었습니다."),
            Self::StaleDocument => output.write_str("검토하던 문서 또는 편집기가 변경되었습니다."),
            Self::StaleRevision => output.write_str("검토하는 동안 문서가 편집되었습니다."),
            Self::ChangedSource => output.write_str("검토한 원본 파일을 확인할 수 없습니다. 문서를 다시 여세요."),
            Self::ChangedMatches => output.write_str("검토한 찾기 결과와 현재 본문이 다릅니다."),
            Self::Document(DocumentError::ProtectedDocument) =>
                output.write_str("수정 금지 상태이거나 보호 정책을 확인할 수 없습니다."),
            Self::Document(_) => output.write_str("본문 반복 치환을 처리할 수 없습니다."),
        }
    }
}

impl std::error::Error for MacroRecipeError {}

/// A reusable literal body replacement with explicit `${name}` placeholders.
pub struct BodyReplacementRecipe {
    needle: Template,
    replacement: Template,
}

impl BodyReplacementRecipe {
    pub fn new(needle_template: &str, replacement_template: &str) -> Result<Self, MacroRecipeError> {
        if needle_template.is_empty() {
            return Err(MacroRecipeError::EmptyNeedle);
        }
        check_pair_size(needle_template, replacement_template)?;
        Ok(Self {
            needle: Template::parse(needle_template)?,
            replacement: Template::parse(replacement_template)?,
        })
    }

    /// Resolves the exact literal strings without opening a document or changing its history.
    pub fn resolve(&self, variables: &BTreeMap<String, String>) -> Result<(String, String), MacroRecipeError> {
        let needle = self.needle.render(variables)?;
        if needle.is_empty() {
            return Err(MacroRecipeError::EmptyNeedle);
        }
        let replacement = self.replacement.render(variables)?;
        check_pair_size(&needle, &replacement)?;
        Ok((needle, replacement))
    }

    /// G087: each `${name}` placeholder of both templates once, in order of first use.
    pub fn variable_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for part in self.needle.0.iter().chain(&self.replacement.0) {
            if let TemplatePart::Variable(name) = part {
                if !names.contains(&name.as_str()) {
                    names.push(name);
                }
            }
        }
        names
    }

    #[cfg(windows)]
    pub(crate) fn variables_declared_in<T>(&self, variables: &BTreeMap<String, T>) -> bool {
        self.needle.0.iter().chain(&self.replacement.0).all(|part| match part {
            TemplatePart::Literal(_) => true,
            TemplatePart::Variable(name) => variables.contains_key(name),
        })
    }

    /// Render both templates and capture exact matches from the selected revision.
    pub fn preview(
        &self,
        editor: &Jueony,
        version: DocumentVersion,
        variables: &BTreeMap<String, String>,
    ) -> Result<MacroProposal, MacroRecipeError> {
        let (needle, replacement) = self.resolve(variables)?;
        let found = complete_matches(editor, version, &needle)?;
        let matches = found.ranges.len();
        let replacements = if needle == replacement { 0 } else { matches };
        if replacement.len().saturating_mul(replacements) > MAX_INSERTED_BYTES {
            return Err(MacroRecipeError::TooLarge);
        }
        let context = match_context(editor, &found)?;
        Ok(MacroProposal {
            owner: editor.host_identity(),
            version,
            needle,
            replacement,
            matches,
            replacements,
            context,
        })
    }
}

pub struct MacroProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    needle: String,
    replacement: String,
    matches: usize,
    replacements: usize,
    context: [u8; 32],
}

pub struct MacroPreview<'a> {
    pub version: DocumentVersion,
    pub needle: &'a str,
    pub replacement: &'a str,
    pub matches: usize,
    pub replacements: usize,
}

impl fmt::Debug for MacroProposal {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("MacroProposal")
            .field("version", &self.version)
            .field("matches", &self.matches)
            .field("replacements", &self.replacements)
            .finish_non_exhaustive()
    }
}

impl MacroProposal {
    pub fn review(&self) -> MacroPreview<'_> {
        MacroPreview {
            version: self.version,
            needle: &self.needle,
            replacement: &self.replacement,
            matches: self.matches,
            replacements: self.replacements,
        }
    }

    /// Call after the user has approved these exact strings and counts.
    pub fn approve(self) -> ApprovedMacro {
        ApprovedMacro(self)
    }
}

#[derive(Debug)]
pub struct ApprovedMacro(MacroProposal);

impl ApprovedMacro {
    /// Consume one approval against the same editor and active document revision.
    pub fn apply(
        self,
        editor: &mut Jueony,
        current: DocumentVersion,
    ) -> Result<BodyReplacementReceipt, MacroRecipeError> {
        let proposal = self.0;
        if !Arc::ptr_eq(&proposal.owner, &editor.host_identity()) || proposal.version.document != current.document {
            return Err(MacroRecipeError::StaleDocument);
        }
        if proposal.version != current {
            return Err(MacroRecipeError::StaleRevision);
        }
        let found = complete_matches(editor, current, &proposal.needle)?;
        if found.ranges.len() != proposal.matches || match_context(editor, &found)? != proposal.context {
            return Err(MacroRecipeError::ChangedMatches);
        }
        #[cfg(windows)]
        if proposal.replacements != 0 {
            check_bound_source(editor, current)?;
        }
        editor.replace_all_body_text(current, &proposal.needle, &proposal.replacement).map_err(document_error)
    }
}

#[cfg(windows)]
pub(crate) fn check_bound_source(editor: &Jueony, version: DocumentVersion) -> Result<(), MacroRecipeError> {
    match editor.view_source(version) {
        Ok(_) | Err(crate::FileError::NoFileBinding) => Ok(()),
        Err(_) => Err(MacroRecipeError::ChangedSource),
    }
}

#[cfg(windows)]
pub(crate) fn hold_bound_source(editor: &Jueony, version: DocumentVersion) -> Result<Option<std::fs::File>, MacroRecipeError> {
    match editor.hold_verified_source(version) {
        Ok(file) => Ok(Some(file)),
        Err(crate::FileError::NoFileBinding) => Ok(None),
        Err(_) => Err(MacroRecipeError::ChangedSource),
    }
}

enum TemplatePart {
    Literal(String),
    Variable(String),
}

struct Template(Vec<TemplatePart>);

impl Template {
    fn parse(source: &str) -> Result<Self, MacroRecipeError> {
        check_text(source)?;
        let mut parts = Vec::new();
        let mut literal = String::new();
        let mut rest = source;
        while let Some((prefix, suffix)) = rest.split_once('$') {
            literal.push_str(prefix);
            if let Some(after_escape) = suffix.strip_prefix('$') {
                literal.push('$');
                rest = after_escape;
            } else if let Some(variable) = suffix.strip_prefix('{') {
                let (name, remainder) = variable.split_once('}').ok_or(MacroRecipeError::InvalidTemplate)?;
                if !valid_variable_name(name) {
                    return Err(MacroRecipeError::InvalidTemplate);
                }
                if !literal.is_empty() {
                    parts.push(TemplatePart::Literal(std::mem::take(&mut literal)));
                }
                parts.push(TemplatePart::Variable(name.to_owned()));
                rest = remainder;
            } else {
                literal.push('$');
                rest = suffix;
            }
        }
        literal.push_str(rest);
        if !literal.is_empty() {
            parts.push(TemplatePart::Literal(literal));
        }
        Ok(Self(parts))
    }

    fn render(&self, variables: &BTreeMap<String, String>) -> Result<String, MacroRecipeError> {
        let mut output = String::new();
        for part in &self.0 {
            let text = match part {
                TemplatePart::Literal(literal) => literal,
                TemplatePart::Variable(name) => variables.get(name)
                    .ok_or_else(|| MacroRecipeError::MissingVariable(name.clone()))?,
            };
            check_pair_size(&output, text)?;
            check_text(text)?;
            output.push_str(text);
        }
        Ok(output)
    }
}

pub fn valid_variable_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= MAX_NAME_BYTES
        && bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn check_pair_size(first: &str, second: &str) -> Result<(), MacroRecipeError> {
    if first.len().saturating_add(second.len()) > MAX_PAIR_BYTES {
        return Err(MacroRecipeError::TooLarge);
    }
    Ok(())
}

fn check_text(text: &str) -> Result<(), MacroRecipeError> {
    if text.chars().any(char::is_control) {
        return Err(MacroRecipeError::InvalidText);
    }
    Ok(())
}

fn complete_matches(
    editor: &Jueony,
    version: DocumentVersion,
    needle: &str,
) -> Result<BodyTextMatches, MacroRecipeError> {
    let found = editor.find_body_text(version, needle).map_err(document_error)?;
    if found.has_more {
        return Err(MacroRecipeError::TooManyMatches);
    }
    Ok(found)
}

fn match_context(editor: &Jueony, found: &BodyTextMatches) -> Result<[u8; 32], MacroRecipeError> {
    let mut digest = Sha256::new();
    let mut previous = None;
    for range in &found.ranges {
        // Search returns ranges in body order. Hash each matching paragraph once.
        if previous != Some(range.paragraph) {
            let text = editor.paragraph(found.version, range.paragraph).map_err(document_error)?;
            digest.update(b"P");
            digest.update(range.paragraph.section.to_le_bytes());
            digest.update(range.paragraph.index.to_le_bytes());
            digest.update(text.len().to_le_bytes());
            digest.update(text.as_bytes());
            previous = Some(range.paragraph);
        }
        digest.update(b"R");
        digest.update(range.bytes.start.to_le_bytes());
        digest.update(range.bytes.end.to_le_bytes());
    }
    Ok(digest.finalize().into())
}

pub(crate) fn document_error(error: DocumentError) -> MacroRecipeError {
    match error {
        DocumentError::DocumentNotFound => MacroRecipeError::StaleDocument,
        DocumentError::StaleVersion => MacroRecipeError::StaleRevision,
        DocumentError::TooManyMatches => MacroRecipeError::TooManyMatches,
        error => MacroRecipeError::Document(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{open, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange};

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
    const SECOND: Paragraph = Paragraph { section: 0, index: 1 };
    const NEEDLE: &str = "한📝";
    const FIRST_TEXT: &str = "한📝.*한📝";
    const SECOND_TEXT: &str = "이웃 한📝";

    #[test]
    fn reviewed_values_and_counts_match_one_undoable_native_edit_and_saved_reopen() {
        let recipe = BodyReplacementRecipe::new("${old}", "${new} / $${name}").unwrap();
        let replacement = "새🙂 ${nested} / ${name}";
        let expected_first = FIRST_TEXT.replace(NEEDLE, replacement);
        let expected_second = SECOND_TEXT.replace(NEEDLE, replacement);

        for format in FORMATS {
            let (mut editor, version) = reopened_fixture(format, FIRST_TEXT, SECOND_TEXT);
            let original = editor.encode_document(version, format).unwrap();
            let mut values = variables(&[("old", NEEDLE), ("new", "새🙂 ${nested}")]);
            let proposed = recipe.preview(&editor, version, &values).unwrap();
            let review = proposed.review();
            assert_eq!(review.version, version);
            assert_eq!((review.needle, review.replacement), (NEEDLE, replacement));
            assert_eq!((review.matches, review.replacements), (3, 3));
            assert!(!format!("{proposed:?}").contains(replacement));
            assert_eq!(editor.encode_document(version, format).unwrap(), original);

            values.insert("new".into(), "미리보기 이후 바꾼 값".into());
            let receipt = proposed.approve().apply(&mut editor, version).unwrap();
            assert_eq!(receipt.replaced, 3);
            assert_eq!(receipt.version.revision, version.revision + 1);
            assert_body(&editor, receipt.version, &expected_first, &expected_second);
            let undone = editor.undo(receipt.version).unwrap();
            assert_body(&editor, undone, FIRST_TEXT, SECOND_TEXT);
            assert_eq!(editor.encode_document(undone, format).unwrap(), original);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = editor.redo(undone).unwrap();

            let dir = tempfile::tempdir().unwrap();
            let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
            let path = dir.path().join(format!("macro-output.{extension}"));
            editor.save_new_file(redone, path.clone()).unwrap();
            let mut fresh_editor = open();
            let fresh_version = fresh_editor.open_file(path).unwrap();
            assert_body(&fresh_editor, fresh_version, &expected_first, &expected_second);

            let (mut replay, next) = reopened_fixture(format, NEEDLE, "새 문서");
            let proposed = recipe.preview(&replay, next, &values).unwrap();
            assert_eq!(proposed.review().matches, 1);
            let receipt = proposed.approve().apply(&mut replay, next).unwrap();
            assert_eq!(receipt.replaced, 1);
            assert_body(&replay, receipt.version, "미리보기 이후 바꾼 값 / ${name}", "새 문서");
        }
    }

    #[test]
    fn discarded_noop_and_invalid_inputs_leave_the_original_and_history_unchanged() {
        let malformed = ["${}", "${2x}", "${한}", "${needs space}", "${missing", "${outer${nested}}"];
        for syntax in malformed {
            assert_eq!(BodyReplacementRecipe::new(NEEDLE, syntax).err(), Some(MacroRecipeError::InvalidTemplate));
        }
        assert_eq!(BodyReplacementRecipe::new("", "literal").err(), Some(MacroRecipeError::EmptyNeedle));
        assert_eq!(BodyReplacementRecipe::new(NEEDLE, "둘\n째").err(), Some(MacroRecipeError::InvalidText));

        for format in FORMATS {
            let (mut editor, version) = reopened_fixture(format, FIRST_TEXT, SECOND_TEXT);
            let original = editor.encode_document(version, format).unwrap();
            let proposal = |needle, replacement| BodyReplacementRecipe::new(needle, replacement).unwrap();
            let no_values = BTreeMap::new();
            let cancelled = proposal(NEEDLE, "취소 값").preview(&editor, version, &no_values).unwrap();
            drop(cancelled);

            for (needle, matches) in [(NEEDLE, 3), ("없는 말", 0)] {
                let replacement = if matches == 0 { "새 말" } else { NEEDLE };
                let no_change = proposal(needle, replacement).preview(&editor, version, &no_values).unwrap();
                assert_eq!((no_change.review().matches, no_change.review().replacements), (matches, 0));
                assert_eq!(no_change.approve().apply(&mut editor, version), Ok(BodyReplacementReceipt { version, replaced: 0 }));
            }

            let templated = proposal("${old}", "${new}");
            assert_eq!(templated.preview(&editor, version, &no_values).unwrap_err(),
                MacroRecipeError::MissingVariable("old".into()));
            assert_eq!(templated.preview(&editor, version, &variables(&[("old", ""), ("new", "글")])).unwrap_err(),
                MacroRecipeError::EmptyNeedle);
            assert_eq!(templated.preview(&editor, version, &variables(&[("old", NEEDLE), ("new", "잘못\0된 값")])).unwrap_err(),
                MacroRecipeError::InvalidText);
            let large = "a".repeat(MAX_PAIR_BYTES / 2 + 1);
            assert_eq!(templated.preview(&editor, version, &variables(&[("old", &large), ("new", &large)])).unwrap_err(),
                MacroRecipeError::TooLarge);
            assert_eq!(editor.encode_document(version, format).unwrap(), original);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        }
    }

    #[test]
    fn an_approval_cannot_cross_host_document_or_revision_and_checks_the_exact_context() {
        let recipe = BodyReplacementRecipe::new(NEEDLE, "승인된 문자열").unwrap();
        for format in FORMATS {
            let (mut editor, original) = reopened_fixture(format, FIRST_TEXT, SECOND_TEXT);
            let preview = || recipe.preview(&editor, original, &BTreeMap::new()).unwrap();
            let other_host = preview().approve();
            let other_document = preview().approve();
            let stale = preview().approve();
            let false_current = preview().approve();
            let mut changed = preview();
            changed.context = [0; 32];

            let bytes = editor.encode_document(original, format).unwrap();
            let mut separate = open();
            let same_local_version = separate.open_document(&bytes).unwrap();
            // Document IDs come from one process-wide counter, so another host never reuses this
            // document's ID; the revision is the same, and the approval must still be refused.
            assert_ne!(original.document, same_local_version.document);
            assert_eq!(original.revision, same_local_version.revision);
            assert_eq!(other_host.apply(&mut separate, same_local_version), Err(MacroRecipeError::StaleDocument));
            assert_body(&separate, same_local_version, FIRST_TEXT, SECOND_TEXT);

            let other = editor.open_document(&bytes).unwrap();
            assert_eq!(other_document.apply(&mut editor, other), Err(MacroRecipeError::StaleDocument));
            assert_eq!(changed.approve().apply(&mut editor, original), Err(MacroRecipeError::ChangedMatches));
            assert_eq!(editor.encode_document(original, format).unwrap(), bytes);
            assert_eq!(editor.undo(original), Err(DocumentError::HistoryUnavailable));

            let active = edit(&mut editor, original, SECOND, "바뀐 값 ");
            assert_eq!(stale.apply(&mut editor, active), Err(MacroRecipeError::StaleRevision));
            assert_eq!(false_current.apply(&mut editor, original), Err(MacroRecipeError::StaleRevision));
            assert_body(&editor, active, FIRST_TEXT, &format!("바뀐 값 {SECOND_TEXT}"));
            assert_body(&editor, other, FIRST_TEXT, SECOND_TEXT);
        }
    }

    #[test]
    fn a_complete_preview_rejects_aggregate_size_and_incomplete_match_counts() {
        for (length, expected) in [(256, MacroRecipeError::TooLarge), (4097, MacroRecipeError::TooManyMatches)] {
            let (mut editor, version) = reopened_fixture(DocumentFormat::Hwp, &"a".repeat(length), SECOND_TEXT);
            let large = "나".repeat(2000);
            let recipe = BodyReplacementRecipe::new("a", "${value}").unwrap();
            let input = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
            assert_eq!(recipe.preview(&editor, version, &variables(&[("value", &large)])).unwrap_err(), expected);
            assert_eq!(editor.encode_document(version, DocumentFormat::Hwp).unwrap(), input);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        }
    }

    fn variables(values: &[(&str, &str)]) -> BTreeMap<String, String> {
        values.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()
    }

    fn reopened_fixture(format: DocumentFormat, first: &str, second: &str) -> (Jueony, DocumentVersion) {
        let mut source = open();
        let blank = source.create_document().unwrap();
        let first_version = edit(&mut source, blank, FIRST, first);
        let split = source.split_paragraph(first_version, TextPosition { paragraph: FIRST, byte: first.len() }).unwrap();
        let version = edit(&mut source, split.version, SECOND, second);
        let bytes = source.encode_document(version, format).unwrap();
        let mut editor = open();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_body(&editor, reopened, first, second);
        (editor, reopened)
    }

    fn edit(editor: &mut Jueony, version: DocumentVersion, paragraph: Paragraph, text: &str) -> DocumentVersion {
        editor.replace_text(ReplaceText {
            version,
            range: TextRange { paragraph, bytes: 0..0 },
            replacement: text,
        }).unwrap()
    }

    fn assert_body(editor: &Jueony, version: DocumentVersion, first: &str, second: &str) {
        assert_eq!(editor.paragraph(version, FIRST).unwrap(), first);
        assert_eq!(editor.paragraph(version, SECOND).unwrap(), second);
    }
}
