//! N013: an Agent-proposed reassignment of one user style number key (Ctrl+1 … Ctrl+0) of this
//! document and workspace.
//!
//! Number keys are not document edits: they live in the window session and, for a clean saved
//! document, in the profile record saved with its content, as the number dialog keeps them. Only
//! this document's numberable paragraph style names, the current assignments and the user's
//! reviewed request are sent. The model names one digit and one style, or null to clear it; a
//! style already on another digit moves, as in the number dialog. The review pins the
//! assignments, the style list, the tab and the revision. The window applies the reviewed changes
//! to a copy of the keys before the review is shown, applies them once after approval only if
//! nothing changed, and the reverse changes restore the assignments and the saved record exactly.

use jueony_editor_native::user_style_shortcuts::{AssignmentChange, StyleChoice};

use super::*;

/// The ten number keys, Ctrl+0 first.
pub(crate) type Slots = [Option<StyleChoice>; 10];

/// Longest style name the Agent path accepts, in characters.
const MAX_NAME_CHARS: usize = 250;

/// A parsed tool call. Nothing is resolved against the keys yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StyleShortcutCall {
    digit: u8,
    style: Option<String>,
}

impl StyleShortcutCall {
    /// Reads `digit` (an integer 0–9) and `style` (a name, or null to clear the key). Both keys
    /// are required, as a strict reply sends them; anything else is refused.
    pub(crate) fn parse(arguments: &serde_json::Value) -> Result<Self, AgentEditError> {
        let invalid = AgentEditError::InvalidReplacement;
        let fields = arguments.as_object().ok_or(invalid)?;
        if fields.len() != 2 || fields.keys().any(|key| key != "digit" && key != "style") {
            return Err(invalid);
        }
        let digit = fields.get("digit").and_then(serde_json::Value::as_u64).filter(|digit| *digit <= 9).ok_or(invalid)?;
        let style = match fields.get("style") {
            Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(name)) => {
                if name.is_empty() || name.trim() != name || name.chars().count() > MAX_NAME_CHARS
                    || name.chars().any(char::is_control)
                {
                    return Err(invalid);
                }
                Some(name.clone())
            }
            _ => return Err(invalid),
        };
        Ok(Self { digit: digit as u8, style })
    }

    pub(crate) fn digit(&self) -> u8 {
        self.digit
    }

    pub(crate) fn style(&self) -> Option<&str> {
        self.style.as_deref()
    }
}

/// What the window read locally for a request: the current keys and the styles they may name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StyleShortcutState {
    pub(crate) slots: Slots,
    pub(crate) choices: Vec<StyleChoice>,
}

impl StyleShortcutState {
    /// The style names a call may assign, in list order.
    pub(crate) fn names(&self) -> Vec<String> {
        self.choices.iter().map(|choice| choice.name.clone()).collect()
    }

    /// The current keys as the prompt lists them, such as "Ctrl+1: 제목, Ctrl+2: (없음)".
    pub(crate) fn listed(&self) -> String {
        (1..=10u8).map(|key| {
            let digit = key % 10;
            let name = self.slots[usize::from(digit)].as_ref().map_or("(없음)", |choice| choice.name.as_str());
            format!("Ctrl+{digit}: {name}")
        }).collect::<Vec<_>>().join(", ")
    }
}

/// How a key reads in the review, as in the number dialog.
fn label(choice: Option<&StyleChoice>) -> String {
    choice.map_or_else(|| "기본 동작".into(), |choice| format!("[{}] {}", choice.id, choice.name))
}

pub(crate) struct StyleShortcutReview {
    tab: u64,
    version: DocumentVersion,
    digit: u8,
    old: Option<StyleChoice>,
    new: Option<StyleChoice>,
    /// The other digit the new style leaves, when it already had one.
    released: Option<u8>,
    before: Slots,
    after: Slots,
}

impl StyleShortcutReview {
    /// Resolves the call against the keys and styles read for `tab` at `version`. A style the
    /// document cannot number, or a change that changes nothing, is refused with its notice.
    pub(crate) fn capture(
        tab: u64, version: DocumentVersion, state: &StyleShortcutState, call: &StyleShortcutCall,
    ) -> Result<(Self, AgentReviewText), &'static str> {
        let index = usize::from(call.digit);
        let before = state.slots.clone();
        let old = before.get(index).ok_or("0~9의 번호 하나를 고르세요.")?.clone();
        let new = match call.style() {
            None => None,
            Some(name) => Some(state.choices.iter().find(|choice| choice.name == name).cloned()
                .ok_or("모델이 고른 스타일은 이 문서에서 번호를 배정할 수 없습니다.")?),
        };
        if old == new {
            return Err("모델이 제안한 번호 배정이 지금과 같습니다.");
        }
        let released = new.as_ref().and_then(|new| before.iter()
            .position(|slot| slot.as_ref().is_some_and(|choice| choice.id == new.id)))
            .filter(|other| *other != index).map(|other| other as u8);
        let mut after = before.clone();
        if let Some(other) = released {
            after[usize::from(other)] = None;
        }
        after[index] = new.clone();
        let review = Self { tab, version, digit: call.digit, old, new, released, before, after };
        let text = review.structured();
        let changed = text.units.len();
        Ok((review, AgentReviewText { before: text.before, after: text.after, changed }))
    }

    pub(crate) fn tab(&self) -> u64 {
        self.tab
    }

    pub(crate) fn version(&self) -> DocumentVersion {
        self.version
    }

    pub(crate) fn before(&self) -> &Slots {
        &self.before
    }

    pub(crate) fn after(&self) -> &Slots {
        &self.after
    }

    /// The changes in the number dialog's form: the moved style's old digit is released first.
    pub(crate) fn changes(&self) -> Vec<AssignmentChange> {
        let mut changes = Vec::new();
        if let (Some(other), Some(new)) = (self.released, &self.new) {
            changes.push(AssignmentChange { digit: other, expected: Some(new.id), replacement: None });
        }
        changes.push(AssignmentChange {
            digit: self.digit, expected: self.old.as_ref().map(|choice| choice.id), replacement: self.new.clone(),
        });
        changes
    }

    /// The changes that take [`Self::after`] back to [`Self::before`].
    pub(crate) fn reverse_changes(&self) -> Vec<AssignmentChange> {
        let mut changes = vec![AssignmentChange {
            digit: self.digit, expected: self.new.as_ref().map(|choice| choice.id), replacement: self.old.clone(),
        }];
        if let (Some(other), Some(new)) = (self.released, &self.new) {
            changes.push(AssignmentChange { digit: other, expected: None, replacement: Some(new.clone()) });
        }
        changes
    }

    /// One line for the notice after the approval.
    pub(crate) fn summary(&self) -> String {
        format!("Ctrl+{}: {} → {}", self.digit, label(self.old.as_ref()), label(self.new.as_ref()))
    }

    /// One unit per key whose style changes, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let mut text = ReviewTextBuilder::default();
        text.both("대상: 현재 문서와 업무의 사용자 스타일 번호 (문서 본문은 바꾸지 않습니다)\n");
        let mut keys = vec![(self.digit, self.old.as_ref(), self.new.as_ref())];
        if let Some(other) = self.released {
            keys.insert(0, (other, self.new.as_ref(), None));
        }
        for (digit, before, after) in keys {
            let location = format!("Ctrl+{digit}");
            let (before, after) = (label(before), label(after));
            text.unit(StructureUnit::replace(StructureKind::Style, &location, &before, &after))
                .both(&location).both(": ").sides(&before, &after).both("\n");
        }
        text.both("승인한 뒤 'AI 스타일 번호키 재할당 되돌리기'로 이전 배정을 되돌릴 수 있습니다.");
        text.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(id: u8, name: &str) -> StyleChoice {
        StyleChoice { id, name: name.to_owned() }
    }

    fn state(slots: Slots) -> StyleShortcutState {
        StyleShortcutState { slots, choices: vec![choice(20, "N013 제목"), choice(21, "N013 본문")] }
    }

    fn call(digit: u64, style: Option<&str>) -> StyleShortcutCall {
        StyleShortcutCall::parse(&serde_json::json!({"digit": digit, "style": style})).unwrap()
    }

    fn version() -> DocumentVersion {
        let mut editor = open();
        editor.create_document().unwrap()
    }

    #[test]
    fn n013_agent_style_shortcut_call_parsing_refuses_other_digits_and_fields() {
        let parse = |value: serde_json::Value| StyleShortcutCall::parse(&value);
        let assign = parse(serde_json::json!({"digit": 1, "style": "N013 제목"})).unwrap();
        assert_eq!((assign.digit(), assign.style()), (1, Some("N013 제목")));
        let clear = parse(serde_json::json!({"digit": 0, "style": null})).unwrap();
        assert_eq!((clear.digit(), clear.style()), (0, None));
        for refused in [
            serde_json::json!({}),
            serde_json::json!({"digit": 1}),
            serde_json::json!({"digit": 10, "style": "N013 제목"}),
            serde_json::json!({"digit": -1, "style": "N013 제목"}),
            serde_json::json!({"digit": 1.5, "style": "N013 제목"}),
            serde_json::json!({"digit": "1", "style": "N013 제목"}),
            serde_json::json!({"digit": 1, "style": ""}),
            serde_json::json!({"digit": 1, "style": " N013 제목"}),
            serde_json::json!({"digit": 1, "style": "N013\n제목"}),
            serde_json::json!({"digit": 1, "style": 20}),
            serde_json::json!({"digit": 1, "style": "N013 제목", "swap": 2}),
            serde_json::json!([1, "N013 제목"]),
        ] {
            assert_eq!(parse(refused.clone()), Err(AgentEditError::InvalidReplacement), "{refused}");
        }
    }

    #[test]
    fn n013_agent_style_shortcut_review_moves_a_style_between_digits_and_reverses_exactly() {
        let version = version();
        let mut slots: Slots = std::array::from_fn(|_| None);
        slots[1] = Some(choice(20, "N013 제목"));
        let current = state(slots.clone());
        assert!(current.listed().starts_with("Ctrl+1: N013 제목, Ctrl+2: (없음)"), "{}", current.listed());
        assert!(current.listed().ends_with("Ctrl+0: (없음)"), "{}", current.listed());

        // A style outside the list and a change that changes nothing are refused.
        assert!(StyleShortcutReview::capture(1, version, &current, &call(2, Some("바탕글"))).is_err());
        assert!(StyleShortcutReview::capture(1, version, &current, &call(1, Some("N013 제목"))).is_err());
        assert!(StyleShortcutReview::capture(1, version, &current, &call(3, None)).is_err());

        // Assigning the style of Ctrl+1 to Ctrl+2 moves it, as the number dialog does.
        let (review, shown) = StyleShortcutReview::capture(1, version, &current, &call(2, Some("N013 제목"))).unwrap();
        assert_eq!(shown.changed, 2);
        assert!(shown.before.contains("Ctrl+1: [20] N013 제목") && shown.after.contains("Ctrl+1: 기본 동작"), "{}", shown.after);
        assert!(shown.after.contains("Ctrl+2: [20] N013 제목"), "{}", shown.after);
        let mut after = slots.clone();
        after[1] = None;
        after[2] = Some(choice(20, "N013 제목"));
        assert_eq!(review.after(), &after);
        assert_eq!(review.before(), &slots);
        assert_eq!(review.changes().len(), 2);
        assert_eq!((review.changes()[0].digit, review.changes()[0].expected, review.changes()[0].replacement.clone()), (1, Some(20), None));
        assert_eq!(review.reverse_changes().len(), 2);
        assert_eq!(review.summary(), "Ctrl+2: 기본 동작 → [20] N013 제목");

        // Replacing and clearing a key are one change each.
        let (replace, shown) = StyleShortcutReview::capture(1, version, &current, &call(1, Some("N013 본문"))).unwrap();
        assert_eq!((shown.changed, replace.changes().len(), replace.reverse_changes().len()), (1, 1, 1));
        let (clear, _) = StyleShortcutReview::capture(1, version, &current, &call(1, None)).unwrap();
        let empty: Slots = std::array::from_fn(|_| None);
        assert_eq!(clear.after(), &empty);
    }

    /// The reviewed changes and their reverse go through the product's own key model: the
    /// forward changes give the reviewed keys and the reverse ones the keys before, and nothing
    /// in the document changes.
    #[cfg(windows)]
    #[test]
    fn n013_agent_style_shortcut_changes_and_reverse_hold_in_the_key_model() {
        use jueony_editor_native::user_style_shortcuts::UserStyleShortcuts;
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let (version, title) = editor.create_paragraph_style(blank, 0, "N013 번호 제목").unwrap();
        let (version, body) = editor.create_paragraph_style(version, 0, "N013 번호 본문").unwrap();
        let bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let mut keys = UserStyleShortcuts::capture(&editor, &mut store, version).unwrap();
        keys.replace(&editor, &mut store, version, AssignmentChange {
            digit: 1, expected: None, replacement: Some(StyleChoice { id: title, name: "N013 번호 제목".into() }),
        }).unwrap();
        let choices = keys.choices(&editor, &mut store, version).unwrap();
        assert!(choices.iter().any(|choice| choice.id == body), "{choices:?}");
        let current = StyleShortcutState { slots: keys.saved_slots(), choices };

        for (digit, style) in [(2, Some("N013 번호 제목")), (1, Some("N013 번호 본문")), (1, None), (0, Some("N013 번호 본문"))] {
            let (review, _) = StyleShortcutReview::capture(1, version, &current, &call(digit, style))
                .unwrap_or_else(|error| panic!("Ctrl+{digit}: {error}"));
            let mut copy = keys.clone();
            for change in review.changes() {
                copy.replace(&editor, &mut store, version, change).unwrap_or_else(|error| panic!("Ctrl+{digit}: {error:?}"));
            }
            assert_eq!(&copy.saved_slots(), review.after(), "Ctrl+{digit}");
            for change in review.reverse_changes() {
                copy.replace(&editor, &mut store, version, change).unwrap_or_else(|error| panic!("Ctrl+{digit} reverse: {error:?}"));
            }
            assert_eq!(&copy.saved_slots(), review.before(), "Ctrl+{digit}: the reverse restores the keys");
            // Applying the forward changes twice is refused: each expects the keys it reviewed.
            let mut twice = keys.clone();
            for change in review.changes() {
                twice.replace(&editor, &mut store, version, change).unwrap();
            }
            assert!(review.changes().into_iter().any(|change| twice.replace(&editor, &mut store, version, change).is_err()), "Ctrl+{digit}");
        }
        assert!(editor.encode_document(version, DocumentFormat::Hwpx).unwrap() == bytes, "number keys are not document edits");
    }
}
