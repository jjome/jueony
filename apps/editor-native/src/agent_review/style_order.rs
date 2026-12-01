//! N013: an Agent-proposed move of one paragraph style one place up or down in this document's
//! style list, the order the style manager and the number key list show.
//!
//! Only this document's movable paragraph style names and the user's reviewed request are sent.
//! The model names one style and a direction. The review pins the style, its neighbor, this
//! document's paragraph style list and the tab and workspace scope, exchanges the two adjacent
//! definitions on a same-format copy (references follow the renumbered definitions), saves and
//! reopens it, and moves the style in the live document only after approval and only if nothing
//! changed since. The move is one edit and one Undo step, as in the style manager.

use super::*;
use super::next_paragraph_style::NextStyleScope;

/// Longest style name the Agent path accepts, in characters.
const MAX_NAME_CHARS: usize = 128;

/// Which neighbor the style exchanges places with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StyleOrderDirection {
    Up,
    Down,
}

/// A parsed tool call. Nothing is resolved against a document yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StyleOrderCall {
    style: String,
    direction: StyleOrderDirection,
}

impl StyleOrderCall {
    /// Reads `style` and `direction` ("up" or "down"). Unknown or missing keys, other directions
    /// and names with control characters or outer spaces are refused.
    pub(crate) fn parse(arguments: &serde_json::Value) -> Result<Self, AgentEditError> {
        let invalid = AgentEditError::InvalidReplacement;
        let fields = arguments.as_object().ok_or(invalid)?;
        if fields.len() != 2 || fields.keys().any(|key| key != "style" && key != "direction") {
            return Err(invalid);
        }
        let style = fields.get("style").and_then(serde_json::Value::as_str).ok_or(invalid)?;
        if style.is_empty() || style.trim() != style || style.chars().count() > MAX_NAME_CHARS
            || style.chars().any(char::is_control)
        {
            return Err(invalid);
        }
        let direction = match fields.get("direction").and_then(serde_json::Value::as_str) {
            Some("up") => StyleOrderDirection::Up,
            Some("down") => StyleOrderDirection::Down,
            _ => return Err(invalid),
        };
        Ok(Self { style: style.to_owned(), direction })
    }

    pub(crate) fn style(&self) -> &str {
        &self.style
    }

    pub(crate) fn direction(&self) -> StyleOrderDirection {
        self.direction
    }
}

/// The paragraph style names a call may move: each names exactly one style other than the fixed
/// fallback (ID 0), and has a neighbor it can exchange places with.
pub(crate) fn movable_styles(declarations: &[(u8, String)]) -> Vec<String> {
    declarations.iter().enumerate()
        .filter(|(index, (id, name))| *id != 0 && !name.trim().is_empty()
            && declarations.iter().filter(|(_, other)| other == name).count() == 1
            && [StyleOrderDirection::Up, StyleOrderDirection::Down].into_iter()
                .any(|direction| neighbor(declarations, *index, direction).is_some()))
        .map(|(_, (_, name))| name.clone()).collect()
}

/// The declaration `direction` of position `index` that the style there may exchange with: an
/// adjacent entry whose ID is one apart and is not the fallback, as the style manager requires.
fn neighbor(declarations: &[(u8, String)], index: usize, direction: StyleOrderDirection) -> Option<&(u8, String)> {
    let at = declarations.get(index)?;
    let other = match direction {
        StyleOrderDirection::Up => declarations.get(index.checked_sub(1)?)?,
        StyleOrderDirection::Down => declarations.get(index + 1)?,
    };
    (at.0 != 0 && other.0 != 0 && at.0.abs_diff(other.0) == 1).then_some(other)
}

pub(crate) struct StyleOrderReview {
    editor: Arc<()>,
    version: DocumentVersion,
    scope: NextStyleScope,
    format: DocumentFormat,
    /// This document's paragraph style list at capture.
    catalog: Vec<(u8, String)>,
    /// The style that moves and the neighbor it exchanges places with.
    from: (u8, String),
    to: (u8, String),
    direction: StyleOrderDirection,
}

pub(crate) struct ApprovedStyleOrder(StyleOrderReview);

impl StyleOrderReview {
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, scope: NextStyleScope, format: DocumentFormat, call: &StyleOrderCall,
    ) -> Result<(Self, AgentReviewText), AgentEditError> {
        if scope.0.is_none() {
            return Err(AgentEditError::ChangedContext);
        }
        let catalog = editor.paragraph_style_declarations(version).map_err(document_error)?;
        if !movable_styles(&catalog).iter().any(|name| name == call.style()) {
            return Err(AgentEditError::OutsideScope);
        }
        let index = catalog.iter().position(|(_, name)| name == call.style()).ok_or(AgentEditError::OutsideScope)?;
        let to = neighbor(&catalog, index, call.direction()).cloned().ok_or(AgentEditError::OutsideScope)?;
        let from = catalog[index].clone();
        let review = Self {
            editor: editor.review_identity(), version, scope, format, catalog, from, to, direction: call.direction(),
        };
        review.preflight(editor)?;
        let text = review.structured();
        Ok((review, AgentReviewText { before: text.before, after: text.after, changed: text.units.len() }))
    }

    pub(crate) fn check(&self, editor: &Jueony, version: DocumentVersion, scope: NextStyleScope)
        -> Result<(), AgentEditError>
    {
        if !Arc::ptr_eq(&self.editor, &editor.review_identity()) || self.version.document != version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.version != version {
            return Err(AgentEditError::StaleRevision);
        }
        if self.scope != scope || editor.paragraph_style_declarations(version).map_err(document_error)? != self.catalog {
            return Err(AgentEditError::ChangedContext);
        }
        verify_bound_source(editor, version)
    }

    pub(crate) fn approve(self) -> ApprovedStyleOrder {
        ApprovedStyleOrder(self)
    }

    /// The two styles that exchange places, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// The list after the move: the two definitions exchange IDs, so their names swap places.
    fn moved(&self) -> Vec<(u8, String)> {
        self.catalog.iter().map(|(id, name)| match *id {
            id if id == self.from.0 => (id, self.to.1.clone()),
            id if id == self.to.0 => (id, self.from.1.clone()),
            id => (id, name.clone()),
        }).collect()
    }

    /// Writes the approval text of the move and places one unit per style whose place changes.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let mut text = ReviewTextBuilder::default();
        let direction = match self.direction {
            StyleOrderDirection::Up => "한 칸 위로",
            StyleOrderDirection::Down => "한 칸 아래로",
        };
        text.both(&format!("문단 스타일 {}을 {direction} 옮깁니다.\n", self.from.1));
        for ((before, name), after) in [(&self.from, self.to.0), (&self.to, self.from.0)] {
            let location = format!("문단 스타일 {name}");
            let (before, after) = (format!("순서 #{before}"), format!("순서 #{after}"));
            text.unit(StructureUnit::replace(StructureKind::Style, &location, &before, &after))
                .both(&location).both(": ").sides(&before, &after).both("\n");
        }
        text.both("이 스타일을 쓰는 문단은 바뀐 번호를 따라갑니다.");
        text.finish()
    }

    /// Exchanges the two definitions on a same-format copy, saves and reopens it.
    fn preflight(&self, editor: &Jueony) -> Result<(), AgentEditError> {
        let catalog = |editor: &Jueony, version| editor.paragraph_style_declarations(version).map_err(document_error);
        preflight_document(editor, self.version, self.format,
            |copy, before| {
                if catalog(copy, before)? != self.catalog {
                    return Err(AgentEditError::PreflightReadback);
                }
                let after = copy.move_paragraph_style(before, self.from.0, self.to.0).map_err(document_error)?;
                if after == before || catalog(copy, after)? != self.moved() {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(after)
            },
            |copy, revision, path| copy.save_new_file(revision, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, v, after, w| {
                verify_copy(before, v, after, w)?;
                if catalog(before, v)? != catalog(after, w)? {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        )
    }
}

impl ApprovedStyleOrder {
    pub(crate) fn apply(self, editor: &mut Jueony, version: DocumentVersion, scope: NextStyleScope)
        -> Result<DocumentVersion, AgentEditError>
    {
        let review = self.0;
        review.check(editor, version, scope)?;
        let moved = editor.move_paragraph_style(version, review.from.0, review.to.0).map_err(document_error)?;
        if moved == version {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(moved)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::Path;

    use super::*;
    use crate::document_tabs::DocumentTabId;
    use jueony_editor_native::Paragraph;

    /// The two adjacent user styles of [`order_target`], front first.
    pub(crate) const FRONT: &str = "N013 앞 스타일";
    pub(crate) const BACK: &str = "N013 뒤 스타일";
    pub(crate) const PARAGRAPH: Paragraph = Paragraph { section: 0, index: 0 };

    /// A target document with two adjacent user paragraph styles and one body paragraph in the
    /// front one, opened from a file written as `format`. Returns the two IDs, front first.
    pub(crate) fn order_target(folder: &Path, format: DocumentFormat) -> (Jueony, DocumentVersion, u8, u8) {
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let (version, front) = seed.create_paragraph_style(blank, 0, FRONT).unwrap();
        let (version, back) = seed.create_paragraph_style(version, 0, BACK).unwrap();
        assert_eq!(back, front + 1);
        let typed = seed.replace_text(ReplaceText {
            version, range: TextRange { paragraph: PARAGRAPH, bytes: 0..0 }, replacement: "순서 대상🙂",
        }).unwrap();
        let styled = seed.set_paragraph_style(typed, PARAGRAPH, front).unwrap();
        let path = folder.join(match format { DocumentFormat::Hwp => "order.hwp", DocumentFormat::Hwpx => "order.hwpx" });
        std::fs::write(&path, seed.encode_document(styled, format).unwrap()).unwrap();
        let mut editor = open();
        let version = editor.open_file(path).unwrap();
        (editor, version, front, back)
    }

    pub(crate) fn scope(tab: u64) -> NextStyleScope {
        (DocumentTabId::new(tab), None)
    }

    fn call(style: &str, direction: &str) -> StyleOrderCall {
        StyleOrderCall::parse(&serde_json::json!({"style": style, "direction": direction})).unwrap()
    }

    #[test]
    fn n013_agent_style_order_call_parsing_refuses_unknown_or_padded_fields() {
        let parse = |value: serde_json::Value| StyleOrderCall::parse(&value);
        let down = parse(serde_json::json!({"style": FRONT, "direction": "down"})).unwrap();
        assert_eq!((down.style(), down.direction()), (FRONT, StyleOrderDirection::Down));
        assert_eq!(parse(serde_json::json!({"style": BACK, "direction": "up"})).unwrap().direction(), StyleOrderDirection::Up);
        for refused in [
            serde_json::json!({}),
            serde_json::json!({"style": FRONT}),
            serde_json::json!({"style": FRONT, "direction": "left"}),
            serde_json::json!({"style": FRONT, "direction": "UP"}),
            serde_json::json!({"style": FRONT, "direction": null}),
            serde_json::json!({"style": format!(" {FRONT}"), "direction": "up"}),
            serde_json::json!({"style": "앞\t스타일", "direction": "up"}),
            serde_json::json!({"style": "", "direction": "up"}),
            serde_json::json!({"style": FRONT, "direction": "up", "steps": 2}),
            serde_json::json!([FRONT, "up"]),
        ] {
            assert_eq!(parse(refused.clone()), Err(AgentEditError::InvalidReplacement), "{refused}");
        }
    }

    #[test]
    fn n013_agent_style_order_lists_only_styles_with_a_movable_neighbor() {
        let declarations = vec![
            (0, "바탕글".to_owned()), (1, "본문".to_owned()), (2, "개요 1".to_owned()),
            (3, "같은 이름".to_owned()), (4, "같은 이름".to_owned()), (6, "떨어진 스타일".to_owned()),
        ];
        // The fallback never moves, names used twice are ambiguous, and a style whose only
        // neighbors are the fallback or a gap in the IDs has nowhere to go.
        assert_eq!(movable_styles(&declarations), ["본문", "개요 1"]);
        assert_eq!(neighbor(&declarations, 1, StyleOrderDirection::Up), None, "the fallback is fixed");
        assert_eq!(neighbor(&declarations, 1, StyleOrderDirection::Down), Some(&(2, "개요 1".to_owned())));
        assert_eq!(neighbor(&declarations, 5, StyleOrderDirection::Up), None, "IDs one apart only");
        assert_eq!(neighbor(&declarations, 5, StyleOrderDirection::Down), None);
    }

    #[test]
    fn n013_agent_style_order_is_reviewed_preflighted_applied_once_and_undone_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let (mut editor, opened, front, back) = order_target(scratch.path(), format);
            let before = editor.encode_document(opened, format).unwrap();
            let catalog = editor.paragraph_style_declarations(opened).unwrap();
            assert!(movable_styles(&catalog).iter().any(|name| name == FRONT), "{format:?}: {catalog:?}");

            // A style that is not in the list, the fixed fallback and a missing tab are refused.
            assert!(matches!(StyleOrderReview::capture(&editor, opened, scope(1), format, &call("목록에 없는 스타일", "up")),
                Err(AgentEditError::OutsideScope)), "{format:?}");
            let fallback = catalog.iter().find(|(id, _)| *id == 0).unwrap().1.clone();
            assert!(matches!(StyleOrderReview::capture(&editor, opened, scope(1), format, &call(&fallback, "down")),
                Err(AgentEditError::OutsideScope)), "{format:?}");
            assert!(matches!(StyleOrderReview::capture(&editor, opened, (None, None), format, &call(FRONT, "down")),
                Err(AgentEditError::ChangedContext)), "{format:?}");

            let (review, shown) = StyleOrderReview::capture(&editor, opened, scope(1), format, &call(FRONT, "down"))
                .unwrap_or_else(|error| panic!("{format:?}: {error}"));
            assert_eq!(shown.changed, 2, "{format:?}: {}", shown.after);
            assert!(shown.before.contains(&format!("순서 #{front}")) && shown.after.contains(&format!("순서 #{back}")),
                "{format:?}: {} / {}", shown.before, shown.after);
            assert_eq!(review.structure_units().len(), 2, "{format:?}");
            assert!(editor.encode_document(opened, format).unwrap() == before, "{format:?}: capturing changes nothing");

            // Another tab and a changed document are refused unchanged.
            let other_tab = StyleOrderReview::capture(&editor, opened, scope(1), format, &call(FRONT, "down")).unwrap().0.approve();
            assert_eq!(other_tab.apply(&mut editor, opened, scope(2)), Err(AgentEditError::ChangedContext), "{format:?}");
            assert!(editor.encode_document(opened, format).unwrap() == before, "{format:?}");

            let moved = review.approve().apply(&mut editor, opened, scope(1)).unwrap_or_else(|error| panic!("{format:?}: {error}"));
            assert_eq!(moved.revision, opened.revision + 1, "{format:?}: one edit");
            let names = editor.paragraph_style_declarations(moved).unwrap();
            assert!(names.contains(&(back, FRONT.to_owned())) && names.contains(&(front, BACK.to_owned())), "{format:?}: {names:?}");
            // The paragraph keeps its style, now under the renumbered ID.
            assert_eq!(editor.paragraph_style(moved, PARAGRAPH), Ok(back), "{format:?}");
            assert_eq!(editor.paragraph(moved, PARAGRAPH), Ok("순서 대상🙂"), "{format:?}");
            let reopened = editor.open_document(&editor.encode_document(moved, format).unwrap()).unwrap();
            assert_eq!(editor.paragraph_style_declarations(reopened).unwrap(), names, "{format:?} reopened");
            assert_eq!(editor.paragraph_style(reopened, PARAGRAPH), Ok(back), "{format:?} reopened");

            // A review of the moved revision is stale once it is undone, and one Undo restores the bytes.
            let late = StyleOrderReview::capture(&editor, moved, scope(1), format, &call(FRONT, "up")).unwrap().0.approve();
            let undone = editor.undo(moved).unwrap();
            assert_eq!(late.apply(&mut editor, undone, scope(1)), Err(AgentEditError::StaleRevision), "{format:?}");
            assert!(editor.encode_document(undone, format).unwrap() == before, "{format:?}: one Undo");
        }
    }
}
