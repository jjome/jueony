use std::{collections::BTreeMap, fmt, fs::File, ops::Range, path::Path};

use serde::{Deserialize, Deserializer, de::{self, MapAccess, Visitor}};
use sha2::{Digest, Sha256};

use crate::{CharacterFormat, DocumentSourceLocation, DocumentVersion, FontSlant, FontWeight, Jueony, Paragraph, TextRange};
use crate::macro_replay::BodySelectionProposal;
use crate::workspaces::LinkedFileIdentity;

use super::{SHARE_DELETE, SHARE_READ, final_two_line::open_exchange_source, read_bounded, valid_name};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyMacro {
    id: String,
    workspace_id: String,
    name: String,
    created_at: u64,
    template: LegacyTemplate,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyTemplate {
    version: u32,
    operations: Vec<LegacyOperation>,
    #[serde(deserialize_with = "bounded_anchors")]
    anchors: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum LegacyOperation {
    CreateDocument { paragraphs: Vec<String> },
    ReplaceBodyText { target: String, start: usize, count: usize, text: String },
    DeleteBodyText { target: String, start: usize, count: usize },
    InsertBodyParagraphs { after: String, paragraphs: Vec<String> },
    FormatCharacters { target: String, properties: LegacyCharacterProperties },
    FormatParagraph { target: String, properties: LegacyParagraphGeometry },
    CreateTable { after: String, #[serde(rename = "resultId")] result_id: String, rows: Vec<Vec<String>> },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyCharacterProperties {
    #[serde(default, deserialize_with = "present_bool")]
    bold: Option<bool>,
    #[serde(default, deserialize_with = "present_bool")]
    italic: Option<bool>,
}

fn present_bool<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<bool>, D::Error> {
    bool::deserialize(deserializer).map(Some)
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegacyParagraphGeometry {
    #[serde(rename = "marginLeftMm", default, deserialize_with = "legacy_margin")]
    pub margin_left: Option<i32>,
    #[serde(rename = "marginRightMm", default, deserialize_with = "legacy_margin")]
    pub margin_right: Option<i32>,
    #[serde(rename = "indentMm", default, deserialize_with = "legacy_indent")]
    pub indent: Option<i32>,
}

fn legacy_margin<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<i32>, D::Error> {
    legacy_geometry_value(deserializer, 0.0)
}

fn legacy_indent<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<i32>, D::Error> {
    legacy_geometry_value(deserializer, -100.0)
}

fn legacy_geometry_value<'de, D: Deserializer<'de>>(deserializer: D, minimum: f64) -> Result<Option<i32>, D::Error> {
    let mm = f64::deserialize(deserializer)?;
    if !(minimum..=100.0).contains(&mm) {
        return Err(de::Error::custom("legacy paragraph distance is out of bounds"));
    }
    // The WebView adapter passed Math.round(mm * 7200 / 25.4) directly to the stored paragraph shape.
    let value = mm * 7200.0 / 25.4;
    let floor = value.floor();
    let rounded = if value - floor >= 0.5 { floor + 1.0 } else { floor };
    Ok(Some(rounded as i32))
}

impl LegacyOperation {
    fn anchor_key(&self) -> Option<&str> {
        match self {
            Self::ReplaceBodyText { target, .. } | Self::DeleteBodyText { target, .. }
            | Self::FormatCharacters { target, .. } | Self::FormatParagraph { target, .. } => Some(target),
            Self::InsertBodyParagraphs { after, .. } | Self::CreateTable { after, .. } => Some(after),
            Self::CreateDocument { .. } => None,
        }
    }

    fn into_change(self, anchor: &str) -> Result<LegacyBodyChange, LegacyBodyReplayError> {
        use LegacyBodyReplayError::InvalidRecord;
        let is_replace = matches!(&self, Self::ReplaceBodyText { .. });
        let (start, count, replacement) = match self {
            Self::CreateDocument { paragraphs } => return Ok(LegacyBodyChange::NewDocument(LegacyDocumentDraft::new(paragraphs)?)),
            Self::ReplaceBodyText { start, count, text, .. } => (start, count, text),
            Self::DeleteBodyText { start, count, .. } => (start, count, String::new()),
            Self::InsertBodyParagraphs { paragraphs, .. } => {
                if !(1..=3).contains(&paragraphs.len()) || paragraphs.iter().any(|text| {
                    text.trim().is_empty() || text.chars().count() > 120 || !plain_literal(text)
                }) {
                    return Err(InvalidRecord);
                }
                return Ok(LegacyBodyChange::Append(paragraphs));
            }
            Self::FormatCharacters { properties, .. } => {
                let weight = properties.bold.map(|bold| if bold { FontWeight::Bold } else { FontWeight::Regular });
                let slant = properties.italic.map(|italic| if italic { FontSlant::Italic } else { FontSlant::Upright });
                if weight.is_none() && slant.is_none() {
                    return Err(InvalidRecord);
                }
                return Ok(LegacyBodyChange::Format(CharacterFormat { weight, slant }));
            }
            Self::FormatParagraph { properties, .. } => {
                if properties.margin_left.is_none() && properties.margin_right.is_none() && properties.indent.is_none() {
                    return Err(InvalidRecord);
                }
                return Ok(LegacyBodyChange::ParagraphGeometry(properties));
            }
            Self::CreateTable { result_id, rows, .. } => {
                let mut id = result_id.bytes();
                if result_id.len() > 40 || !id.next().is_some_and(|byte| byte.is_ascii_alphabetic())
                    || !id.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
                    || !valid_legacy_table_rows(&rows)
                {
                    return Err(InvalidRecord);
                }
                return Ok(LegacyBodyChange::Table(rows));
            }
        };
        if replacement.encode_utf16().count() > 16_000 || !plain_literal(&replacement) {
            return Err(InvalidRecord);
        }
        let mut byte_boundaries = anchor.char_indices().map(|(byte, _)| byte).chain([anchor.len()]);
        let from = byte_boundaries.nth(start).ok_or(InvalidRecord)?;
        let to = if count == 0 { from } else {
            byte_boundaries.nth(count - 1).ok_or(InvalidRecord)?
        };
        if &anchor[from..to] == replacement.as_str() || (is_replace
            && anchor.chars().count() - count + replacement.chars().count() > 4_000)
        {
            return Err(InvalidRecord);
        }
        Ok(LegacyBodyChange::Replace(LegacyTextChange { bytes: from..to, replacement }))
    }
}

struct LegacyTextChange {
    bytes: Range<usize>,
    replacement: String,
}

struct LegacyAnchoredEdit {
    anchor: String,
    change: LegacyTextChange,
}

impl LegacyAnchoredEdit {
    fn read(operation: LegacyOperation, anchors: &mut BTreeMap<String, String>) -> Result<Self, LegacyBodyReplayError> {
        use LegacyBodyReplayError::InvalidRecord;
        if !matches!(&operation, LegacyOperation::ReplaceBodyText { .. } | LegacyOperation::DeleteBodyText { .. }) {
            return Err(InvalidRecord);
        }
        let anchor = take_anchor(anchors, operation.anchor_key().ok_or(InvalidRecord)?)?;
        let LegacyBodyChange::Replace(change) = operation.into_change(&anchor)? else { return Err(InvalidRecord) };
        if !plain_text(&anchor) || change.bytes == (0..anchor.len()) {
            return Err(InvalidRecord);
        }
        Ok(Self { anchor, change })
    }

    fn bind(&self, editor: &Jueony, version: DocumentVersion) -> Result<LegacyBodyPairEdit<'_>, LegacyBodyReplayError> {
        let paragraph = bind_unique_paragraph(editor, version, &self.anchor)?;
        let range = TextRange { paragraph, bytes: self.change.bytes.clone() };
        Ok(LegacyBodyPairEdit { range, before: &self.anchor, replacement: &self.change.replacement })
    }
}

pub struct LegacyBodyPairEdit<'a> {
    pub range: TextRange,
    pub before: &'a str,
    pub replacement: &'a str,
}

enum LegacyBodyChange {
    NewDocument(LegacyDocumentDraft),
    Replace(LegacyTextChange),
    Pair([LegacyAnchoredEdit; 2]),
    Append(Vec<String>),
    Format(CharacterFormat),
    ParagraphGeometry(LegacyParagraphGeometry),
    Table(Vec<Vec<String>>),
}

pub enum LegacyBodyPlan<'a> {
    Replace { proposal: BodySelectionProposal, after: String },
    Append(&'a [String]),
    Format(CharacterFormat),
    ParagraphGeometry(LegacyParagraphGeometry),
    Table(&'a [Vec<String>]),
}

pub struct LegacyDocumentDraft {
    paragraphs: Vec<String>,
    variables: Vec<String>,
}

impl LegacyDocumentDraft {
    fn new(paragraphs: Vec<String>) -> Result<Self, LegacyBodyReplayError> {
        if !valid_draft_paragraphs(&paragraphs) {
            return Err(LegacyBodyReplayError::InvalidRecord);
        }
        let mut variables = Vec::new();
        for (_, name) in paragraphs.iter().flat_map(|text| legacy_variables(text)) {
            if !variables.iter().any(|existing: &String| existing.as_str() == name) {
                variables.push(name.to_owned());
                if variables.len() > 20 {
                    return Err(LegacyBodyReplayError::InvalidRecord);
                }
            }
        }
        Ok(Self { paragraphs, variables })
    }

    pub fn has_variables(&self) -> bool {
        !self.variables.is_empty()
    }

    pub fn variable_lines(&self) -> String {
        self.variables.iter().map(|name| format!("{name}=")).collect::<Vec<_>>().join("\r\n")
    }

    pub fn resolve_input(&self, input: &str) -> Result<Vec<String>, LegacyBodyReplayError> {
        use LegacyBodyReplayError::InvalidVariables;
        let mut values = BTreeMap::new();
        for line in input.lines().filter(|line| !line.is_empty()) {
            let (name, value) = line.split_once('=').ok_or(InvalidVariables)?;
            if value.is_empty() || value.encode_utf16().count() > 4_000 || !plain_text(value)
                || !self.variables.iter().any(|expected| expected.as_str() == name)
                || values.insert(name, value).is_some()
            {
                return Err(InvalidVariables);
            }
        }
        if values.len() != self.variables.len() {
            return Err(InvalidVariables);
        }
        let mut resolved = Vec::with_capacity(self.paragraphs.len());
        for template in &self.paragraphs {
            let mut paragraph = String::new();
            let mut previous = 0;
            for (range, name) in legacy_variables(template) {
                paragraph.push_str(&template[previous..range.start]);
                paragraph.push_str(values.get(name).ok_or(InvalidVariables)?);
                previous = range.end;
            }
            paragraph.push_str(&template[previous..]);
            resolved.push(paragraph);
        }
        if !valid_draft_paragraphs(&resolved) {
            return Err(LegacyBodyReplayError::DraftTooLong);
        }
        Ok(resolved)
    }
}

fn valid_draft_paragraphs(paragraphs: &[String]) -> bool {
    (1..=8).contains(&paragraphs.len()) && paragraphs.iter().any(|text| !text.trim().is_empty())
        && paragraphs.iter().all(|text| text.chars().count() <= 120 && plain_text(text))
}

#[derive(Debug)]
pub enum LegacyBodyReplayError {
    ReadSource,
    InvalidRecord,
    ChangedSource,
    MissingParagraph,
    AmbiguousParagraph,
    AliasedParagraph,
    InvalidVariables,
    DraftTooLong,
}

impl fmt::Display for LegacyBodyReplayError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::ReadSource => "레거시 기록 JSON 파일을 읽을 수 없습니다.",
            Self::InvalidRecord => "지원하는 레거시 v1 새 문서·본문 편집·서식·표 기록 한 건을 선택하세요.",
            Self::ChangedSource => "검토한 레거시 기록 파일이 변경되었습니다. 파일을 다시 선택하세요.",
            Self::MissingParagraph => "기록의 기준과 일치하는 편집 가능한 본문 문단을 찾을 수 없습니다.",
            Self::AmbiguousParagraph => "기록의 기준과 일치하는 본문 문단이 여러 개입니다.",
            Self::AliasedParagraph => "서로 다른 기록 대상이 같은 본문 문단을 가리킵니다.",
            Self::InvalidVariables => "기록된 변수마다 한 줄에 이름=값을 한 번씩 입력하세요.",
            Self::DraftTooLong => "변수 적용 뒤에는 각 문단이 120자 이내이고 문서에 본문이 있어야 합니다.",
        })
    }
}

impl std::error::Error for LegacyBodyReplayError {}

pub struct LegacyBodyReplay {
    identity: LinkedFileIdentity,
    digest: [u8; 32],
    workspace_id: String,
    name: String,
    id: String,
    anchor: Option<String>,
    change: LegacyBodyChange,
}

impl LegacyBodyReplay {
    pub fn read(source: &Path) -> Result<Self, LegacyBodyReplayError> {
        let file = open_exchange_source(source, SHARE_READ | SHARE_DELETE)
            .map_err(|_| LegacyBodyReplayError::ReadSource)?;
        let (identity, bytes) = source_snapshot(&file).ok_or(LegacyBodyReplayError::ReadSource)?;
        use LegacyBodyReplayError::InvalidRecord;
        let LegacyMacro { workspace_id, name, id, created_at, template } = serde_json::from_slice(&bytes).map_err(|_| InvalidRecord)?;
        let LegacyTemplate { version, operations, mut anchors } = template;
        if version != 1 || created_at > 8_640_000_000_000_000
            || !valid_name(&id) || !valid_name(&workspace_id) || !valid_name(&name)
        {
            return Err(InvalidRecord);
        }
        let (anchor, change) = match operations.len() {
            1 => {
                let [operation]: [LegacyOperation; 1] = operations.try_into().map_err(|_| InvalidRecord)?;
                let anchor = operation.anchor_key().map(|key| take_anchor(&mut anchors, key)).transpose()?;
                let change = operation.into_change(anchor.as_deref().unwrap_or_default())?;
                (anchor, change)
            }
            2 => {
                let [first, second]: [LegacyOperation; 2] = operations.try_into().map_err(|_| InvalidRecord)?;
                let pair = [LegacyAnchoredEdit::read(first, &mut anchors)?, LegacyAnchoredEdit::read(second, &mut anchors)?];
                (None, LegacyBodyChange::Pair(pair))
            }
            _ => return Err(InvalidRecord),
        };
        if !anchors.is_empty() {
            return Err(InvalidRecord);
        }
        Ok(Self { identity, digest: Sha256::digest(bytes).into(), workspace_id, name, id, anchor, change })
    }

    pub fn origin(&self) -> (&str, &str, &str) {
        (&self.workspace_id, &self.name, &self.id)
    }

    pub fn new_document_draft(&self) -> Option<&LegacyDocumentDraft> {
        match &self.change {
            LegacyBodyChange::NewDocument(draft) => Some(draft),
            _ => None,
        }
    }

    pub fn review_pair(&self, editor: &Jueony, version: DocumentVersion) -> Result<Option<[LegacyBodyPairEdit<'_>; 2]>, LegacyBodyReplayError> {
        let LegacyBodyChange::Pair([first, second]) = &self.change else { return Ok(None) };
        let first = first.bind(editor, version)?;
        let second = second.bind(editor, version)?;
        if first.range.paragraph == second.range.paragraph {
            return Err(LegacyBodyReplayError::AliasedParagraph);
        }
        Ok(Some([first, second]))
    }

    pub fn review(&self, editor: &Jueony, version: DocumentVersion) -> Result<(Paragraph, &str, LegacyBodyPlan<'_>), LegacyBodyReplayError> {
        let anchor = self.anchor.as_deref().ok_or(LegacyBodyReplayError::InvalidRecord)?;
        let paragraph = bind_unique_paragraph(editor, version, anchor)?;
        let plan = match &self.change {
            LegacyBodyChange::Replace(LegacyTextChange { bytes, replacement }) => {
                let range = TextRange { paragraph, bytes: bytes.clone() };
                let proposal = BodySelectionProposal::preview(editor, version, range, &anchor[bytes.clone()], replacement)
                    .map_err(|_| LegacyBodyReplayError::MissingParagraph)?;
                let mut after = anchor.to_owned();
                after.replace_range(bytes.clone(), replacement);
                LegacyBodyPlan::Replace { proposal, after }
            }
            LegacyBodyChange::Append(paragraphs) => LegacyBodyPlan::Append(paragraphs),
            LegacyBodyChange::Format(format) => LegacyBodyPlan::Format(*format),
            LegacyBodyChange::ParagraphGeometry(geometry) => LegacyBodyPlan::ParagraphGeometry(*geometry),
            LegacyBodyChange::Table(rows) => LegacyBodyPlan::Table(rows),
            LegacyBodyChange::NewDocument(_) | LegacyBodyChange::Pair(_) => return Err(LegacyBodyReplayError::InvalidRecord),
        };
        Ok((paragraph, anchor, plan))
    }

    /// Keep the verified record immutable through the document edit.
    pub fn hold_source(&self, source: &Path) -> Result<File, LegacyBodyReplayError> {
        let file = open_exchange_source(source, SHARE_READ).map_err(|_| LegacyBodyReplayError::ChangedSource)?;
        let (identity, bytes) = source_snapshot(&file).ok_or(LegacyBodyReplayError::ChangedSource)?;
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        if identity != self.identity || digest != self.digest {
            return Err(LegacyBodyReplayError::ChangedSource);
        }
        Ok(file)
    }
}

fn source_snapshot(file: &File) -> Option<(LinkedFileIdentity, Vec<u8>)> {
    Some((LinkedFileIdentity::read(file).ok()?, read_bounded(file).ok()?))
}

fn valid_anchor_key(key: &str) -> bool {
    key.strip_prefix('s').and_then(|key| key.split_once('p')).is_some_and(|(section, paragraph)| {
        [section, paragraph].into_iter().all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
    })
}

fn take_anchor(anchors: &mut BTreeMap<String, String>, key: &str) -> Result<String, LegacyBodyReplayError> {
    anchors.remove(key).filter(|text| valid_anchor_key(key) && !text.is_empty()
        && text.encode_utf16().count() <= 16_000 && !text.chars().any(char::is_control))
        .ok_or(LegacyBodyReplayError::InvalidRecord)
}

fn bind_unique_paragraph(editor: &Jueony, version: DocumentVersion, anchor: &str) -> Result<Paragraph, LegacyBodyReplayError> {
    let mut matches = editor.source_locations(version).map_err(|_| LegacyBodyReplayError::MissingParagraph)?
        .filter_map(|location| match location {
            DocumentSourceLocation::Body(paragraph) if editor.source_text(version, location) == Ok(anchor) => Some(paragraph),
            _ => None,
        });
    let paragraph = matches.next().ok_or(LegacyBodyReplayError::MissingParagraph)?;
    if matches.next().is_some() {
        return Err(LegacyBodyReplayError::AmbiguousParagraph);
    }
    Ok(paragraph)
}

fn legacy_variables(text: &str) -> impl Iterator<Item = (Range<usize>, &str)> {
    let mut search = 0;
    std::iter::from_fn(move || {
        while let Some(relative) = text[search..].find("{{") {
            let start = search + relative;
            search = start + 1;
            let (name, _) = text[start + 2..].split_once("}}")?;
            if (1..=40).contains(&name.chars().count()) && name.chars().all(|ch| {
                ch.is_ascii_alphanumeric() || matches!(ch, '_' | ' ' | '\u{ac00}'..='\u{d7a3}')
            }) {
                search = start + name.len() + 4;
                return Some((start..search, name));
            }
        }
        None
    })
}

fn plain_literal(text: &str) -> bool {
    plain_text(text) && legacy_variables(text).next().is_none()
}

fn plain_text(text: &str) -> bool {
    !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

fn valid_legacy_table_rows(rows: &[Vec<String>]) -> bool {
    (1..=4).contains(&rows.len()) && rows.first().is_some_and(|row| (1..=4).contains(&row.len())
        && rows.iter().all(|cells| cells.len() == row.len() && cells.iter().all(|text| {
            text.chars().count() <= 120 && !text.contains('\u{fffc}') && plain_literal(text)
        })))
}

fn bounded_anchors<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<String, String>, D::Error> {
    struct AnchorMap;
    impl<'de> Visitor<'de> for AnchorMap {
        type Value = BTreeMap<String, String>;

        fn expecting(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
            output.write_str("at most two distinct legacy paragraph anchors")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut anchors: A) -> Result<Self::Value, A::Error> {
            let mut found = BTreeMap::new();
            while let Some((key, text)) = anchors.next_entry()? {
                if found.len() == 2 || found.insert(key, text).is_some() {
                    return Err(de::Error::custom("extra or duplicate anchor"));
                }
            }
            Ok(found)
        }
    }
    deserializer.deserialize_map(AnchorMap)
}
