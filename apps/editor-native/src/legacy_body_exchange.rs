use std::{fmt, fs::File, ops::Range, path::Path};

use serde::{Deserialize, Deserializer, de::{self, MapAccess, Visitor}};
use sha2::{Digest, Sha256};

use crate::{DocumentSourceLocation, DocumentVersion, Jueony, Paragraph, TextRange};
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
    operations: [LegacyOperation; 1],
    #[serde(deserialize_with = "only_anchor")]
    anchors: (String, String),
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum LegacyOperation {
    ReplaceBodyText { target: String, start: usize, count: usize, text: String },
    DeleteBodyText { target: String, start: usize, count: usize },
}

#[derive(Debug)]
pub enum LegacyBodyReplayError {
    ReadSource,
    InvalidRecord,
    ChangedSource,
    MissingParagraph,
    AmbiguousParagraph,
}

impl fmt::Display for LegacyBodyReplayError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::ReadSource => "레거시 기록 JSON 파일을 읽을 수 없습니다.",
            Self::InvalidRecord => "변수 없는 레거시 v1 본문 치환 또는 삭제 기록 한 건을 선택하세요.",
            Self::ChangedSource => "검토한 레거시 기록 파일이 변경되었습니다. 파일을 다시 선택하세요.",
            Self::MissingParagraph => "기록의 기준과 일치하는 편집 가능한 본문 문단을 찾을 수 없습니다.",
            Self::AmbiguousParagraph => "기록의 기준과 일치하는 본문 문단이 여러 개입니다.",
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
    anchor: String,
    bytes: Range<usize>,
    replacement: String,
}

impl LegacyBodyReplay {
    pub fn read(source: &Path) -> Result<Self, LegacyBodyReplayError> {
        let file = open_exchange_source(source, SHARE_READ | SHARE_DELETE)
            .map_err(|_| LegacyBodyReplayError::ReadSource)?;
        let (identity, bytes) = source_snapshot(&file).ok_or(LegacyBodyReplayError::ReadSource)?;
        use LegacyBodyReplayError::InvalidRecord;
        let LegacyMacro { workspace_id, name, id, created_at, template } = serde_json::from_slice(&bytes).map_err(|_| InvalidRecord)?;
        let LegacyTemplate { version, operations: [operation], anchors: (key, anchor) } = template;
        let is_replace = matches!(&operation, LegacyOperation::ReplaceBodyText { .. });
        let (target, start, count, replacement) = match operation {
            LegacyOperation::ReplaceBodyText { target, start, count, text } => (target, start, count, text),
            LegacyOperation::DeleteBodyText { target, start, count } => (target, start, count, String::new()),
        };
        if version != 1 || created_at > 8_640_000_000_000_000
            || !valid_name(&id) || !valid_name(&workspace_id) || !valid_name(&name)
            || target != key || !valid_anchor_key(&key) || anchor.is_empty() || anchor.encode_utf16().count() > 16_000
            || anchor.chars().any(char::is_control) || replacement.encode_utf16().count() > 16_000
            || replacement.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
            || has_legacy_variable(&replacement)
        {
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
        Ok(Self { identity, digest: Sha256::digest(bytes).into(), workspace_id, name, id, anchor, bytes: from..to, replacement })
    }

    pub fn origin(&self) -> (&str, &str, &str) {
        (&self.workspace_id, &self.name, &self.id)
    }

    pub fn review(&self, editor: &Jueony, version: DocumentVersion) -> Result<(BodySelectionProposal, Paragraph, &str, String), LegacyBodyReplayError> {
        let mut matches = editor.source_locations(version).map_err(|_| LegacyBodyReplayError::MissingParagraph)?
            .filter_map(|location| match location {
                DocumentSourceLocation::Body(paragraph) if editor.source_text(version, location) == Ok(self.anchor.as_str()) => Some(paragraph),
                _ => None,
            });
        let paragraph = matches.next().ok_or(LegacyBodyReplayError::MissingParagraph)?;
        if matches.next().is_some() {
            return Err(LegacyBodyReplayError::AmbiguousParagraph);
        }
        let range = TextRange { paragraph, bytes: self.bytes.clone() };
        let proposal = BodySelectionProposal::preview(editor, version, range, &self.anchor[self.bytes.clone()], &self.replacement)
            .map_err(|_| LegacyBodyReplayError::MissingParagraph)?;
        let mut after = self.anchor.clone();
        after.replace_range(self.bytes.clone(), &self.replacement);
        Ok((proposal, paragraph, &self.anchor, after))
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

fn has_legacy_variable(text: &str) -> bool {
    text.match_indices("{{").any(|(index, _)| {
        text[index + 2..].split_once("}}").is_some_and(|(name, _)| {
            (1..=40).contains(&name.chars().count()) && name.chars().all(|ch| {
                ch.is_ascii_alphanumeric() || matches!(ch, '_' | ' ' | '\u{ac00}'..='\u{d7a3}')
            })
        })
    })
}

fn only_anchor<'de, D: Deserializer<'de>>(deserializer: D) -> Result<(String, String), D::Error> {
    struct SingleAnchor;
    impl<'de> Visitor<'de> for SingleAnchor {
        type Value = (String, String);

        fn expecting(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
            output.write_str("exactly one legacy paragraph anchor")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut anchors: A) -> Result<Self::Value, A::Error> {
            let anchor = anchors.next_entry()?.ok_or_else(|| de::Error::custom("missing anchor"))?;
            if anchors.next_key::<de::IgnoredAny>()?.is_some() {
                return Err(de::Error::custom("extra anchor"));
            }
            Ok(anchor)
        }
    }
    deserializer.deserialize_map(SingleAnchor)
}
