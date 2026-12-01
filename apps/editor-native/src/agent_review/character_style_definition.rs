//! N012: an Agent-proposed change to a named character style definition.
//!
//! The model names the style and the properties to change. The review pins
//! the style ID, its stored link and every linked range across all stories,
//! runs the edit on a same-format copy, saves and reopens it, and applies to
//! the live document only after approval and only if nothing changed since.
//!
//! The model runtime tool registration, model job and approval dialog wiring
//! belong to the Agent loop owner; until then only tests construct reviews.
#![cfg_attr(not(test), allow(dead_code))]

use super::*;
use crate::document_tabs::DocumentTabId;
use jueony_editor_native::{
    CharacterStyleDefinitionChange, CharacterStyleLink, CharacterStyleOwnership, CharacterStyleStory, FontSlant,
    FontWeight,
};

/// Tool schema for the model runtime. The runtime owner registers it.
#[allow(dead_code)]
pub(crate) const CHARACTER_STYLE_DEFINITION_TOOL: &str = r##"{
  "name": "set_character_style_definition",
  "description": "Change the definition of one named character style in the current document. Every text range that uses the style, in the body, tables, headers, footers, notes, text boxes, captions and master pages, follows the new definition. Direct formatting is not changed.",
  "input_schema": {
    "type": "object",
    "additionalProperties": false,
    "required": ["style"],
    "properties": {
      "style": { "type": "string", "description": "Exact name of an existing character style." },
      "bold": { "type": "boolean" },
      "italic": { "type": "boolean" },
      "underline": { "type": "boolean" },
      "strikethrough": { "type": "boolean" },
      "size_pt": { "type": "number", "minimum": 1, "maximum": 200, "multipleOf": 0.5 },
      "color": { "type": "string", "pattern": "^#[0-9A-Fa-f]{6}$" }
    }
  }
}"##;

/// A parsed tool call. Nothing is resolved against a document yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CharacterStyleDefinitionCall {
    style: String,
    change: CharacterStyleDefinitionChange,
}

impl CharacterStyleDefinitionCall {
    /// Reads the tool arguments. Unknown keys, a missing change and values
    /// outside the schema are refused before any document is read.
    pub(crate) fn parse(arguments: &serde_json::Value) -> Result<Self, AgentEditError> {
        let invalid = AgentEditError::InvalidReplacement;
        let fields = arguments.as_object().ok_or(invalid)?;
        const KEYS: [&str; 7] = ["style", "bold", "italic", "underline", "strikethrough", "size_pt", "color"];
        if fields.keys().any(|key| !KEYS.contains(&key.as_str())) {
            return Err(invalid);
        }
        let style = fields.get("style").and_then(serde_json::Value::as_str).ok_or(invalid)?;
        if style.is_empty() || style.trim() != style || style.chars().any(char::is_control) {
            return Err(invalid);
        }
        let flag = |key: &str| match fields.get(key) {
            None => Ok(None),
            Some(value) => value.as_bool().map(Some).ok_or(invalid),
        };
        let size = match fields.get("size_pt") {
            None => None,
            Some(value) => {
                let points = value.as_f64().ok_or(invalid)?;
                // Half-point steps only, as the schema states.
                if !(1.0..=200.0).contains(&points) || (points * 2.0).fract() != 0.0 {
                    return Err(invalid);
                }
                Some((points * 100.0).round() as i32)
            }
        };
        let color = match fields.get("color") {
            None => None,
            Some(value) => {
                let hex = value.as_str().and_then(|text| text.strip_prefix('#')).ok_or(invalid)?;
                if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Err(invalid);
                }
                let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).map_err(|_| invalid);
                Some([channel(0)?, channel(2)?, channel(4)?])
            }
        };
        let change = CharacterStyleDefinitionChange {
            weight: flag("bold")?.map(|bold| if bold { FontWeight::Bold } else { FontWeight::Regular }),
            slant: flag("italic")?.map(|italic| if italic { FontSlant::Italic } else { FontSlant::Upright }),
            underline: flag("underline")?,
            strikethrough: flag("strikethrough")?,
            size,
            text_color: color,
        };
        if change == CharacterStyleDefinitionChange::default() {
            return Err(invalid);
        }
        Ok(Self { style: style.to_owned(), change })
    }
}

pub(crate) struct CharacterStyleDefinitionReview {
    editor: Arc<()>,
    version: DocumentVersion,
    tab: DocumentTabId,
    format: DocumentFormat,
    style: u8,
    name: String,
    link: CharacterStyleLink,
    change: CharacterStyleDefinitionChange,
}

pub(crate) struct ApprovedCharacterStyleDefinition(CharacterStyleDefinitionReview);

impl CharacterStyleDefinitionReview {
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, tab: DocumentTabId, format: DocumentFormat,
        call: &CharacterStyleDefinitionCall,
    ) -> Result<(Self, AgentReviewText), AgentEditError> {
        let styles = editor.character_style_declarations(version).map_err(document_error)?;
        let mut named = styles.iter().filter(|(_, label)| *label == call.style);
        let (style, name) = named.next().ok_or(AgentEditError::OutsideScope)?;
        if named.next().is_some() {
            return Err(AgentEditError::OutsideScope);
        }
        let link = editor.character_style_link(version, *style).map_err(document_error)?;
        // A shared record cannot be edited for one style alone.
        if link.ownership != CharacterStyleOwnership::Owned {
            return Err(AgentEditError::ProtectedRange);
        }
        let text = structured(*style, name, &link, &call.change);
        let comparison = AgentReviewText { before: text.before, after: text.after, changed: link.linked.len().max(1) };
        let review = Self {
            editor: editor.review_identity(), version, tab, format, style: *style, name: name.clone(),
            link, change: call.change,
        };
        review.preflight(editor, version)?;
        Ok((review, comparison))
    }

    pub(crate) fn check(&self, editor: &Jueony, version: DocumentVersion, tab: DocumentTabId)
        -> Result<(), AgentEditError>
    {
        if !Arc::ptr_eq(&self.editor, &editor.review_identity()) || self.version.document != version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.version != version {
            return Err(AgentEditError::StaleRevision);
        }
        let named = editor.character_style_declarations(version).map_err(document_error)?
            .into_iter().any(|(id, label)| id == self.style && label == self.name);
        if self.tab != tab || !named || editor.character_style_link(version, self.style).map_err(document_error)? != self.link {
            return Err(AgentEditError::ChangedContext);
        }
        verify_bound_source(editor, version)
    }

    pub(crate) fn approve(self) -> ApprovedCharacterStyleDefinition {
        ApprovedCharacterStyleDefinition(self)
    }

    /// The edited style with its current record and the change, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        structured(self.style, &self.name, &self.link, &self.change).units
    }

    fn preflight(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), AgentEditError> {
        let compare = |before: &Jueony, v, after: &Jueony, w| {
            verify_copy(before, v, after, w)?;
            let catalog = |editor: &Jueony, version| editor.character_style_declarations(version).map_err(document_error);
            let linked = |editor: &Jueony, version| {
                editor.character_style_link(version, self.style).map(|link| link.linked).map_err(document_error)
            };
            if catalog(before, v)? != catalog(after, w)? || linked(before, v)? != linked(after, w)? {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        };
        preflight_document(editor, version, self.format,
            |copy, before| {
                // The copy is a re-encoding. The definition digest covers the record ID and the
                // whole parsed record, which an in-memory edit of the live document (an earlier
                // apply) need not keep identical through save and reopen. So the copy is edited
                // with its own digest, once its link is shown to be the same owned style with the
                // same linked ranges; the live apply still requires the live digest (`check`).
                let copied = copy.character_style_link(before, self.style).map_err(document_error)?;
                if copied.ownership != CharacterStyleOwnership::Owned || copied.linked != self.link.linked {
                    return Err(AgentEditError::PreflightReadback);
                }
                let (after, edit) = copy.set_character_style_definition(before, self.style, copied.definition, self.change)
                    .map_err(document_error)?;
                if !edit.changed {
                    return Err(AgentEditError::InvalidReplacement);
                }
                let result = copy.character_style_link(after, self.style).map_err(document_error)?;
                if result.linked != self.link.linked || result.ownership != CharacterStyleOwnership::Owned {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(after)
            },
            |copy, revision, path| copy.save_new_file(revision, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            compare,
        )
    }
}

impl ApprovedCharacterStyleDefinition {
    pub(crate) fn apply(self, editor: &mut Jueony, version: DocumentVersion, tab: DocumentTabId)
        -> Result<DocumentVersion, AgentEditError>
    {
        let review = self.0;
        review.check(editor, version, tab)?;
        editor.set_character_style_definition(version, review.style, review.link.definition, review.change)
            .map(|(version, _)| version).map_err(document_error)
    }
}

fn story_name(story: CharacterStyleStory) -> &'static str {
    match story {
        CharacterStyleStory::Body => "본문",
        CharacterStyleStory::Header => "머리말",
        CharacterStyleStory::Footer => "꼬리말",
        CharacterStyleStory::Footnote => "각주",
        CharacterStyleStory::Endnote => "미주",
        CharacterStyleStory::Memo => "메모",
        CharacterStyleStory::TextBox => "글상자",
        CharacterStyleStory::Caption => "캡션",
        CharacterStyleStory::MasterPage => "바탕쪽",
    }
}

/// The style and every range that will follow the new definition.
/// Writes the approval text of a definition edit and places its unit from the same values.
fn structured(
    style: u8, name: &str, link: &CharacterStyleLink, change: &CharacterStyleDefinitionChange,
) -> crate::review_structure::BuiltReviewText {
    use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
    let (before, after) = (format!("정의: 글자 모양 레코드 {}", link.shape), format!("정의 변경: {}", change_text(change)));
    let mut text = ReviewTextBuilder::default();
    text.unit(StructureUnit::replace(StructureKind::Style, &format!("글자 스타일 ID {style}: {name}"), &before, &after))
        .both(&scope_text(style, name, link)).both("\n").sides(&before, &after);
    text.finish()
}

fn scope_text(style: u8, name: &str, link: &CharacterStyleLink) -> String {
    let mut lines = vec![format!("글자 스타일 ID {style}: {name}")];
    if link.linked.is_empty() {
        lines.push("적용된 글자: 없음".to_owned());
    }
    for range in &link.linked {
        let table = if range.in_table { " 표" } else { "" };
        lines.push(format!(
            "{}{table} · 구역 {} 문단 {}: {}",
            story_name(range.story), range.anchor.section + 1, range.anchor.index + 1, range.text,
        ));
    }
    lines.join("\n")
}

fn change_text(change: &CharacterStyleDefinitionChange) -> String {
    let mut parts = Vec::new();
    if let Some(weight) = change.weight {
        parts.push(if weight == FontWeight::Bold { "굵게" } else { "굵게 해제" }.to_owned());
    }
    if let Some(slant) = change.slant {
        parts.push(if slant == FontSlant::Italic { "기울임" } else { "기울임 해제" }.to_owned());
    }
    if let Some(underline) = change.underline {
        parts.push(if underline { "밑줄" } else { "밑줄 해제" }.to_owned());
    }
    if let Some(strike) = change.strikethrough {
        parts.push(if strike { "취소선" } else { "취소선 해제" }.to_owned());
    }
    if let Some(size) = change.size {
        parts.push(format!("크기 {}pt", f64::from(size) / 100.0));
    }
    if let Some([red, green, blue]) = change.text_color {
        parts.push(format!("글자색 #{red:02X}{green:02X}{blue:02X}"));
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::Paragraph;

    const TEXT: &str = "가나다라마";

    fn at(characters: usize) -> usize {
        TEXT.char_indices().nth(characters).map_or(TEXT.len(), |(byte, _)| byte)
    }

    #[test]
    fn n012_agent_call_parsing_refuses_unknown_or_empty_changes() {
        let parse = |value: serde_json::Value| CharacterStyleDefinitionCall::parse(&value);
        let call = parse(serde_json::json!({"style": "강조", "bold": true, "size_pt": 11.5, "color": "#1a2B3c"})).unwrap();
        assert_eq!(call.change.weight, Some(FontWeight::Bold));
        assert_eq!(call.change.size, Some(1150));
        assert_eq!(call.change.text_color, Some([0x1a, 0x2b, 0x3c]));
        for refused in [
            serde_json::json!({"style": "강조"}),
            serde_json::json!({"style": "강조", "bold": "yes"}),
            serde_json::json!({"style": "강조", "size_pt": 0.5}),
            serde_json::json!({"style": "강조", "size_pt": 10.3}),
            serde_json::json!({"style": "강조", "color": "red"}),
            serde_json::json!({"style": " 강조", "bold": true}),
            serde_json::json!({"style": "강조", "bold": true, "font": "바탕"}),
            serde_json::json!(["강조"]),
        ] {
            assert_eq!(parse(refused), Err(AgentEditError::InvalidReplacement));
        }
    }

    #[test]
    fn n012_agent_definition_edit_is_reviewed_preflighted_and_applied_once_in_both_formats() {
        let paragraph = Paragraph { section: 0, index: 0 };
        let tab = DocumentTabId::new(1).unwrap();
        let call = CharacterStyleDefinitionCall::parse(&serde_json::json!({"style": "N012 업무 강조", "bold": true})).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut seed = open();
            let blank = seed.create_document().unwrap();
            let typed = seed.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: TEXT,
            }).unwrap();
            let (with_shared, _) = seed.create_body_character_style(
                typed, TextRange { paragraph, bytes: 0..at(1) }, "N012 공유 정의",
            ).unwrap();
            let (version, _) = seed.create_owned_body_character_style(
                with_shared, TextRange { paragraph, bytes: at(1)..at(3) }, "N012 업무 강조", true,
            ).unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let path = scratch.path().join(match format { DocumentFormat::Hwp => "source.hwp", DocumentFormat::Hwpx => "source.hwpx" });
            std::fs::write(&path, seed.encode_document(version, format).unwrap()).unwrap();

            let mut editor = open();
            let opened = editor.open_file(path).unwrap();
            let before = editor.encode_document(opened, format).unwrap();
            let shared = CharacterStyleDefinitionCall::parse(&serde_json::json!({"style": "N012 공유 정의", "italic": true})).unwrap();
            assert!(matches!(
                CharacterStyleDefinitionReview::capture(&editor, opened, tab, format, &shared),
                Err(AgentEditError::ProtectedRange)
            ));
            let missing = CharacterStyleDefinitionCall::parse(&serde_json::json!({"style": "없는 스타일", "bold": true})).unwrap();
            assert!(matches!(
                CharacterStyleDefinitionReview::capture(&editor, opened, tab, format, &missing),
                Err(AgentEditError::OutsideScope)
            ));

            let (review, shown) = CharacterStyleDefinitionReview::capture(&editor, opened, tab, format, &call)
                .unwrap_or_else(|error| panic!("{format:?}: {error}"));
            assert!(shown.before.contains("본문 · 구역 1 문단 1: 나다"), "{}", shown.before);
            assert!(shown.after.ends_with("정의 변경: 굵게"));
            // Capturing changes nothing in the live document.
            assert!(editor.encode_document(opened, format).unwrap() == before);

            let wrong_tab = CharacterStyleDefinitionReview::capture(&editor, opened, tab, format, &call).unwrap().0.approve();
            assert_eq!(wrong_tab.apply(&mut editor, opened, DocumentTabId::new(2).unwrap()), Err(AgentEditError::ChangedContext));

            let applied = review.approve().apply(&mut editor, opened, tab).unwrap();
            assert_eq!(applied.revision, opened.revision + 1);
            // The same request again changes nothing and is refused in preflight.
            assert!(matches!(
                CharacterStyleDefinitionReview::capture(&editor, applied, tab, format, &call),
                Err(AgentEditError::InvalidReplacement)
            ));
            let italic = CharacterStyleDefinitionCall::parse(&serde_json::json!({"style": "N012 업무 강조", "italic": true})).unwrap();
            let late = CharacterStyleDefinitionReview::capture(&editor, applied, tab, format, &italic).unwrap().0.approve();
            let undone = editor.undo(applied).unwrap();
            assert_eq!(late.apply(&mut editor, undone, tab), Err(AgentEditError::StaleRevision));
            assert!(editor.encode_document(undone, format).unwrap() == before);
        }
    }
}
