use super::Preview;
use jueony_editor_native::{BodyScript, DocumentError, DocumentVersion, TextPosition, TextRange};

impl Preview {
    pub(crate) fn adjust_selected_body_size(&mut self, delta: i32) {
        if self.change_caret_shape(|shape| shape.size = (shape.size + delta).clamp(100, 20_000)) {
            return;
        }
        match self.edit_selected_body_size(delta) {
            Ok(version) if version != self.version => self.refresh_formatted_body(version),
            Ok(_) => {}
            // Several shapes, several paragraphs or a story: each run steps from its own size.
            Err(_) => self.step_story_size(delta),
        }
    }

    fn edit_selected_body_size(&mut self, delta: i32) -> Result<DocumentVersion, DocumentError> {
        let range = self.single_body_shape_selection()?;
        let at = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
        let size = self.editor.body_font_size_at(self.version, at)?;
        if !(100..=20_000).contains(&size) {
            return Err(DocumentError::Unsupported);
        }
        let next = (size + delta).clamp(100, 20_000);
        if next == size {
            return Ok(self.version);
        }
        self.editor.set_body_font_size(self.version, range, next)
    }

    pub(crate) fn cycle_selected_body_script(&mut self) {
        self.change_selected_body_script(None);
    }

    pub(crate) fn change_selected_body_script(&mut self, requested: Option<BodyScript>) {
        let handled = self.change_caret_shape(|shape| {
            shape.script = match (requested, shape.script) {
                (Some(target), current) if target == current => BodyScript::Normal,
                (Some(target), _) => target,
                (None, BodyScript::Normal) => BodyScript::Superscript,
                (None, BodyScript::Superscript) => BodyScript::Subscript,
                (None, BodyScript::Subscript) => BodyScript::Normal,
            };
        });
        if handled {
            return;
        }
        match self.edit_selected_body_script(requested) {
            Ok(version) => self.refresh_formatted_body(version),
            Err(_) => self.toggle_script(requested.unwrap_or(BodyScript::Superscript)),
        }
    }

    fn edit_selected_body_script(&mut self, requested: Option<BodyScript>) -> Result<DocumentVersion, DocumentError> {
        let range = self.single_body_shape_selection()?;
        let at = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
        let current = self.editor.body_script_at(self.version, at)?;
        let next = match (requested, current) {
            (Some(target), current) if target == current => BodyScript::Normal,
            (Some(target), _) => target,
            (None, BodyScript::Normal) => BodyScript::Superscript,
            (None, BodyScript::Superscript) => BodyScript::Subscript,
            (None, BodyScript::Subscript) => BodyScript::Normal,
        };
        self.editor.set_body_script(self.version, range, next)
    }

    pub(crate) fn move_selected_body_font(&mut self, forward: bool) {
        // Hangul 2024 (12-22): the installed font after (before) the block's 한글 font, on every
        // language slot (함초롬바탕 goes to 함초롬바탕 확장, back to 함초롬돋움 확장).
        if let Some(name) = self.adjacent_installed_font(forward) {
            if self.apply_installed_font(0, &name).is_ok() {
                return;
            }
        }
        match self.edit_selected_body_font(forward) {
            Ok(version) if version != self.version => self.refresh_formatted_body(version),
            Ok(_) => {}
            // Several shapes or paragraphs, a block over tables, or a story.
            Err(_) => if !self.step_story_font(0, |declarations, current| adjacent_declaration(declarations, current, forward)).unwrap_or(false) {
                self.show_notice("바꿀 다른 글꼴이 문서에 없거나 이 글자의 글꼴은 바꿀 수 없습니다.");
            },
        }
    }

    /// The installed font next to the block's 한글 font in the font list's order.
    fn adjacent_installed_font(&self, forward: bool) -> Option<String> {
        let look = self.format_look().ok()?;
        let current = self.editor.font_declarations(self.version, 0).ok()?
            .into_iter().find(|(id, _)| *id == look.fonts[0])?.1;
        let names: Vec<String> = crate::font_check::installed_font_details().into_iter().map(|font| font.name).collect();
        adjacent_name(&names, &current, forward)
    }

    fn edit_selected_body_font(&mut self, forward: bool) -> Result<DocumentVersion, DocumentError> {
        let range = self.single_body_shape_selection()?;
        let text = self.editor.paragraph(self.version, range.paragraph)?;
        let language = font_cycle_language(&text[range.bytes.clone()]).ok_or(DocumentError::Unsupported)?;
        let at = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
        let mut ids = self.editor.body_font_ids_at(self.version, at)?;
        let declarations = self.editor.font_declarations(self.version, language)?;
        ids[language] = adjacent_declaration(&declarations, ids[language], forward).ok_or(DocumentError::Unsupported)?;
        self.editor.set_body_font_ids(self.version, range, ids)
    }

    fn single_body_shape_selection(&self) -> Result<TextRange, DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.block_selection_active()
            || self.has_picture_focus() || self.has_rectangle_focus()
            || self.equation_focus.is_some() || self.text_box_focus.is_some() || self.merged_cell.is_some()
            || self.pending_high_surrogate.is_some()
        {
            return Err(DocumentError::Unsupported);
        }
        let bytes = self.selected_bytes()?.ok_or(DocumentError::InvalidRange)?;
        let range = TextRange { paragraph: self.caret.paragraph, bytes };
        if !self.editor.body_range_has_single_character_shape(self.version, range.clone())? {
            return Err(DocumentError::Unsupported);
        }
        Ok(range)
    }
}

fn font_cycle_language(text: &str) -> Option<usize> {
    let mut language = None;
    for character in text.chars() {
        let slot = match character {
            '가'..='힣' => 0,
            'a'..='z' | 'A'..='Z' | '0'..='9' => 1,
            ' ' => continue,
            _ => return None,
        };
        if language.is_some_and(|current| current != slot) {
            return None;
        }
        language = Some(slot);
    }
    language
}

/// The name after (before) `current` in the sorted `names`, wrapping round; a name not installed
/// stands where it would sort.
fn adjacent_name(names: &[String], current: &str, forward: bool) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let count = names.len();
    let next = match (names.binary_search_by(|name| name.as_str().cmp(current)), forward) {
        (Ok(at), true) => at + 1,
        (Err(at), true) => at,
        (Ok(at) | Err(at), false) => at + count - 1,
    } % count;
    Some(names[next].clone())
}

fn adjacent_declaration(declarations: &[(u16, String)], current: u16, forward: bool) -> Option<u16> {
    let ids: Vec<_> = declarations.iter().filter(|(_, name)| !name.trim().is_empty()).map(|(id, _)| *id).collect();
    let index = ids.iter().position(|&id| id == current)?;
    let next = if forward { (index + 1) % ids.len() } else if index == 0 { ids.len() - 1 } else { index - 1 };
    Some(ids[next])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_cycle_wraps_and_requires_the_current_declaration() {
        let declarations = [(2, "First".into()), (9, String::new()), (12, "Last".into())];
        assert_eq!(adjacent_declaration(&declarations, 2, false), Some(12));
        assert_eq!(adjacent_declaration(&declarations, 12, true), Some(2));
        assert_eq!(adjacent_declaration(&declarations, 9, true), None);
        assert_eq!(adjacent_declaration(&declarations, 3, false), None);
        assert_eq!(font_cycle_language("한글"), Some(0));
        assert_eq!(font_cycle_language("Ab12"), Some(1));
        assert_eq!(font_cycle_language("한A"), None);
    }

    /// Hangul 2024 (12-22): 함초롬바탕 steps on to 함초롬바탕 확장 and back to 함초롬돋움 확장.
    #[test]
    fn installed_fonts_step_in_the_list_order() {
        let names: Vec<String> = ["함초롬돋움", "함초롬돋움 확장", "함초롬바탕", "함초롬바탕 확장"].map(String::from).to_vec();
        assert_eq!(adjacent_name(&names, "함초롬바탕", true).as_deref(), Some("함초롬바탕 확장"));
        assert_eq!(adjacent_name(&names, "함초롬바탕", false).as_deref(), Some("함초롬돋움 확장"));
        assert_eq!(adjacent_name(&names, "함초롬바탕 확장", true).as_deref(), Some("함초롬돋움"));
        assert_eq!(adjacent_name(&names, "함초롬돋움", false).as_deref(), Some("함초롬바탕 확장"));
        // Not installed: it stands where it would sort.
        assert_eq!(adjacent_name(&names, "함초롬돋움 굵게", true).as_deref(), Some("함초롬돋움 확장"));
        assert_eq!(adjacent_name(&names, "함초롬돋움 굵게", false).as_deref(), Some("함초롬돋움"));
    }
}
