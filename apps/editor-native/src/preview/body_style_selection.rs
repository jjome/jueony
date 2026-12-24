use std::sync::Arc;

use jueony_editor_native::{user_style_shortcuts::{AssignmentChange, ShortcutError, StyleChoice, UserStyleShortcuts}, workspaces::WorkspaceStore};

use jueony_editor_native::{
    CellPathStep, CellSearchLocation, CharacterStyleSelection, DocumentError, DocumentSourceLocation,
    DocumentVersion, NestedCellAddress, Paragraph, TextRange,
};
use jueony_editor_native::view_preferences::{CellTablePath, CellViewLocation};
use windows::{Win32::Foundation::HWND, core::Result as WinResult};

use super::{CellViewFocus, Preview};
use super::body_font_menu::choose_declaration;

pub(crate) struct BodyStyleSelection {
    owner: Arc<()>,
    version: DocumentVersion,
    range: TextRange,
    pub(crate) current: u8,
    pub(crate) declarations: Vec<(u8, String)>,
}

impl BodyStyleSelection {
    pub(crate) fn choose(&self, window: HWND, screen_x: i32, screen_y: i32) -> WinResult<Option<u8>> {
        choose_declaration(window, screen_x, screen_y, &self.declarations, Some(u16::from(self.current)))
    }
}

impl Preview {
    pub(crate) fn body_character_style_source(&self) -> Result<TextRange, DocumentError> {
        if self.cell_has_focus() || self.cell_view_active() {
            return Err(DocumentError::InvalidRange);
        }
        let CharacterStyleSelection::Body { anchor, caret } = self.current_character_style_selection()? else {
            return Err(DocumentError::InvalidRange);
        };
        if anchor.paragraph != caret.paragraph {
            return Err(DocumentError::InvalidRange);
        }
        Ok(TextRange { paragraph: caret.paragraph, bytes: anchor.byte.min(caret.byte)..anchor.byte.max(caret.byte) })
    }

    pub(crate) fn create_body_character_style(
        &mut self, range: TextRange, name: &str,
    ) -> Result<(), DocumentError> {
        if self.body_character_style_source()? != range {
            return Err(DocumentError::StaleVersion);
        }
        // N012: the new style gets a shape record of its own and the selection becomes its
        // first linked range in the same undo step, so later definition edits reach it alone.
        let (version, _) = self.editor.create_owned_body_character_style(self.version, range, name, true)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    /// N012: the stored link of a named character style at the current revision.
    pub(crate) fn character_style_link(
        &self, style: u8,
    ) -> Result<(DocumentVersion, jueony_editor_native::CharacterStyleLink), DocumentError> {
        Ok((self.version, self.editor.character_style_link(self.version, style)?))
    }

    /// Gives a shared character style a record of its own as one undo step.
    pub(crate) fn dedicate_character_style(
        &mut self, version: DocumentVersion, style: u8, definition: [u8; 32],
    ) -> Result<(), DocumentError> {
        if self.version != version {
            return Err(DocumentError::StaleVersion);
        }
        let (next, _) = self.editor.dedicate_character_style_shape(version, style, definition)?;
        if next != version {
            self.refresh_formatted_body(next);
        }
        Ok(())
    }

    /// Gives a shared character style a record of its own and moves the picked
    /// linked ranges to it, as one undo step.
    pub(crate) fn separate_character_style_ranges(
        &mut self, version: DocumentVersion, style: u8, definition: [u8; 32], listed: usize, picked: &[usize],
    ) -> Result<(), DocumentError> {
        if self.version != version {
            return Err(DocumentError::StaleVersion);
        }
        let (next, _) = self.editor.separate_character_style_ranges(version, style, definition, listed, picked)?;
        if next != version {
            self.refresh_formatted_body(next);
        }
        Ok(())
    }

    /// Moves a character style's text off the record numbering heads or
    /// bullets also draw with, as one undo step.
    pub(crate) fn separate_character_style_from_resources(
        &mut self, version: DocumentVersion, style: u8, definition: [u8; 32],
    ) -> Result<(), DocumentError> {
        if self.version != version {
            return Err(DocumentError::StaleVersion);
        }
        let (next, _) = self.editor.separate_character_style_from_resources(version, style, definition)?;
        if next != version {
            self.refresh_formatted_body(next);
        }
        Ok(())
    }

    /// Changes an owned character style definition and its linked text as one undo step.
    pub(crate) fn set_character_style_definition(
        &mut self, version: DocumentVersion, style: u8, definition: [u8; 32],
        change: jueony_editor_native::CharacterStyleDefinitionChange,
    ) -> Result<jueony_editor_native::CharacterStyleDefinitionEdit, DocumentError> {
        if self.version != version {
            return Err(DocumentError::StaleVersion);
        }
        let (next, edit) = self.editor.set_character_style_definition(version, style, definition, change)?;
        if next != version {
            self.refresh_formatted_body(next);
        }
        Ok(edit)
    }

    pub(crate) fn capture_character_style_selection(
        &self,
    ) -> Result<(CharacterStyleSelection, Vec<(u8, String)>), DocumentError> {
        let selection = self.current_character_style_selection()?;
        let declarations = self.editor.character_style_declarations(self.version)?;
        if declarations.is_empty() {
            return Err(DocumentError::Unsupported);
        }
        Ok((selection, declarations))
    }

    fn current_character_style_selection(&self) -> Result<CharacterStyleSelection, DocumentError> {
        let selection = if let Some(focus) = self.active_cell_view() {
            let anchor = focus.text_anchor.ok_or(DocumentError::InvalidRange)? as usize;
            let (address, caret) = nested_text_position(&focus.path, focus.location)
                .ok_or(DocumentError::InvalidRange)?;
            let text = self.editor.nested_cell_text(self.version, &address)?;
            let bytes = anchor.min(caret)..anchor.max(caret);
            if text.get(bytes).is_none_or(str::is_empty) {
                return Err(DocumentError::InvalidRange);
            }
            CharacterStyleSelection::NestedCell { address, anchor, caret }
        } else if let Some(focus) = self.cell_focus {
            let (_, range) = self.simple_cell_text_selection().map_err(|_| DocumentError::InvalidRange)?;
            let cell = range.paragraph;
            let address = NestedCellAddress {
                anchor: cell.table.anchor,
                path: vec![CellPathStep {
                    control: cell.table.control, row: cell.row, column: cell.column, paragraph: cell.paragraph,
                }],
            };
            CharacterStyleSelection::NestedCell {
                address, anchor: focus.anchor.ok_or(DocumentError::InvalidRange)?, caret: focus.caret.byte,
            }
        } else {
            let anchor = self.selection.anchor().ok_or(DocumentError::InvalidRange)?;
            let bytes = self.selected_bytes()?.ok_or(DocumentError::InvalidRange)?;
            let text = self.editor.source_text(self.version, DocumentSourceLocation::Body(self.caret.paragraph))?;
            if text.get(bytes).is_none_or(str::is_empty) {
                return Err(DocumentError::InvalidRange);
            }
            CharacterStyleSelection::Body { anchor, caret: self.caret }
        };
        Ok(selection)
    }

    pub(crate) fn apply_character_style_selection(
        &mut self, selection: CharacterStyleSelection, style: u8,
    ) -> Result<(), DocumentError> {
        if self.current_character_style_selection()? != selection {
            return Err(DocumentError::InvalidRange);
        }
        let version = self.editor.apply_character_style(self.version, selection, style)?;
        if version != self.version {
            let nested = self.formatting_cell_view();
            if self.cell_focus.is_some() {
                let focus = self.cell_focus;
                if self.restore_cell_focus(version).is_some() {
                    self.cell_focus = focus;
                    return Ok(());
                }
                self.cell_focus = None;
            }
            self.refresh_formatted_body(version);
            if let Some((path, location, Some(anchor))) = nested {
                self.set_nested_text_selection(path.clone(), location, anchor)
                    .or_else(|| self.set_cell_view(path, location));
            }
        }
        Ok(())
    }

    pub(super) fn set_nested_text_selection(
        &mut self, path: CellTablePath, location: CellViewLocation, anchor: u32,
    ) -> Option<()> {
        let (address, byte) = nested_text_position(&path, location)?;
        let anchor_byte = anchor as usize;
        let bytes = anchor_byte.min(byte)..anchor_byte.max(byte);
        let text = self.editor.nested_cell_text(self.version, &address).ok()?;
        text.get(bytes.clone())?;
        if bytes.is_empty() {
            return self.set_cell_view(path, location);
        }
        let caret = self.editor.cell_view_resolver(self.version).ok()?.caret(&path, location)?;
        let block = self.editor.cell_search_fragments(self.version, CellSearchLocation::Nested(&address), bytes)
            .ok()?.into_iter().filter(|fragment| fragment.page_index == caret.page_index)
            .map(|fragment| fragment.bounds).collect();
        self.publish_cell_view(CellViewFocus {
            version: self.version, path, location, text_anchor: Some(anchor), page: caret.page_index,
            caret: Some(caret), block, input_field: None,
        })
    }

    fn check_body_style_target(&self) -> Result<(), DocumentError> {
        if self.block_selection_active() || self.cell_focus.is_some() || self.cell_view_active()
            || self.has_picture_focus() || self.rectangle_focus.is_some()
            || self.equation_focus.is_some() || self.text_box_focus.is_some()
            || self.merged_cell.is_some() || self.pending_high_surrogate.is_some()
        {
            return Err(DocumentError::Unsupported);
        }
        self.selected_bytes()?;
        Ok(())
    }

    /// One declared paragraph style's stored shapes, for the 스타일 dialog's 정보 sections.
    pub(crate) fn paragraph_style_details(&self, id: u8) -> Option<jueony_editor_native::ParagraphStyleDetails> {
        self.editor.paragraph_style_details(self.version, id).ok()
    }

    pub(crate) fn gallery_paragraph_style(&self) -> Result<jueony_editor_native::ParagraphStyleBasics, DocumentError> {
        self.check_body_style_target()?;
        self.editor.stored_paragraph_style_basics(self.version, self.caret.paragraph)
    }

    pub(crate) fn import_gallery_styles(
        &mut self, store: &mut WorkspaceStore, review: &jueony_editor_native::workspaces::StyleGalleryPreview,
        source: &std::path::Path,
    ) -> Result<Vec<u8>, DocumentError> {
        self.gallery_paragraph_style()?;
        let (version, imported) = if self.file_path().is_none() {
            // N013: a never-saved document must accept the import in both save formats.
            self.editor.import_reviewed_gallery_styles_before_first_save(self.version, store, review, source)?
        } else if self.has_unsaved_changes() {
            return Err(DocumentError::Unsupported);
        } else {
            self.editor.import_reviewed_gallery_styles(self.version, store, review, source)?
        };
        self.refresh_formatted_body(version);
        Ok(imported)
    }

    /// Whether the gallery import targets a never-saved document.
    pub(crate) fn gallery_import_before_first_save(&self) -> bool {
        self.file_path().is_none()
    }

    pub(crate) fn gallery_next_is_self(&self, style: &jueony_editor_native::ParagraphStyleBasics) -> Option<bool> {
        self.editor.next_paragraph_style(self.version, style.id).ok()?.map(|id| id == style.id)
    }

    pub(crate) fn gallery_fonts_match(&self, current: &jueony_editor_native::ParagraphStyleBasics, fonts: &[String; 7]) -> bool {
        self.editor.match_paragraph_style_basics(self.version, current, fonts.each_ref().map(String::as_str)).is_ok()
    }

    pub(crate) fn apply_default_body_style(&mut self, name: &str) -> Result<(), DocumentError> {
        let shared = self.story_format_target().is_some();
        if !shared {
            self.check_body_style_target()?;
        }
        let (_, declarations) = self.stored_body_styles()?;
        let mut matching = declarations.iter().filter(|(_, label)| label == name);
        let Some((id, _)) = matching.next() else { return Err(DocumentError::InvalidRange) };
        if matching.next().is_some() {
            return Err(DocumentError::InvalidRange);
        }
        if shared {
            return self.apply_style_id(*id).map(|_| ());
        }
        let version = self.editor.set_paragraph_style(self.version, self.caret.paragraph, *id)?;
        if version != self.version {
            self.refresh_formatted_body(version);
        }
        Ok(())
    }

    pub(crate) fn user_style_claims(&self, keys: &UserStyleShortcuts, digit: u8) -> bool {
        keys.claims(&self.editor, self.version, digit)
    }

    pub(crate) fn restore_user_style_shortcuts(
        &self, store: &mut WorkspaceStore, slots: &[Option<StyleChoice>; 10],
    ) -> Result<UserStyleShortcuts, ShortcutError> {
        let mut keys = UserStyleShortcuts::capture(&self.editor, store, self.version)?;
        keys.restore_slots(&self.editor, store, self.version, slots)?;
        Ok(keys)
    }

    pub(crate) fn user_style_configuration(
        &self, current: Option<&UserStyleShortcuts>, store: &mut WorkspaceStore, digit: u8,
    ) -> Result<(UserStyleShortcuts, Option<StyleChoice>, Vec<StyleChoice>, bool), ShortcutError> {
        let (keys, old, replaces_scope) = match current {
            Some(keys) => match keys.assignment(&self.editor, store, self.version, digit) {
                Ok(old) => (keys.clone(), old.cloned(), false),
                Err(ShortcutError::ScopeChanged) =>
                    (UserStyleShortcuts::capture(&self.editor, store, self.version)?, None, true),
                Err(error) => return Err(error),
            },
            None => (UserStyleShortcuts::capture(&self.editor, store, self.version)?, None, false),
        };
        let choices = keys.choices(&self.editor, store, self.version)?;
        Ok((keys, old, choices, replaces_scope))
    }

    pub(crate) fn replace_user_style_shortcut(
        &self, keys: &mut UserStyleShortcuts, store: &mut WorkspaceStore, change: AssignmentChange,
    ) -> Result<(), ShortcutError> {
        keys.replace(&self.editor, store, self.version, change)
    }

    /// Resolves the number declarations of a reviewed institution profile for this document.
    pub(crate) fn review_gallery_style_shortcuts(
        &self, store: &mut WorkspaceStore, review: &jueony_editor_native::workspaces::StyleGalleryPreview,
        source: &std::path::Path,
    ) -> Result<Vec<jueony_editor_native::user_style_shortcuts::DeclaredShortcut>, ShortcutError> {
        UserStyleShortcuts::review_declared(&self.editor, store, self.version, review, source)
    }

    pub(crate) fn replace_declared_user_style_shortcuts(
        &self, keys: &mut UserStyleShortcuts, store: &mut WorkspaceStore,
        expected: &[Option<StyleChoice>; 10], declared: &[(u8, StyleChoice)],
    ) -> Result<(), ShortcutError> {
        keys.replace_declared(&self.editor, store, self.version, expected, declared)
    }

    /// Applies a just-imported paragraph style only while the opened file is still the bound source.
    pub(crate) fn apply_imported_body_style_selection(
        &mut self, captured: BodyStyleSelection, style_id: u8,
    ) -> Result<(), DocumentError> {
        // A never-saved document has no source; its revision and selection still bind the edit.
        let _source = match self.file_path() {
            Some(_) => Some(self.editor.hold_verified_source(self.version).map_err(|_| DocumentError::StaleVersion)?),
            None => None,
        };
        self.apply_body_style_selection(captured, style_id)
    }

    pub(crate) fn apply_user_style_shortcut(
        &mut self, keys: &mut UserStyleShortcuts, store: &mut WorkspaceStore, digit: u8,
    ) -> Result<(), ShortcutError> {
        self.check_body_style_target().map_err(ShortcutError::Document)?;
        let next = keys.apply(&mut self.editor, store, self.version, digit, self.caret.paragraph)?;
        if next != self.version {
            self.refresh_formatted_body(next);
        }
        Ok(())
    }

    pub(crate) fn stored_body_styles(
        &self,
    ) -> Result<(DocumentVersion, Vec<(u8, String)>), DocumentError> {
        Ok((self.version, self.editor.paragraph_style_declarations(self.version)?))
    }

    pub(crate) fn delete_unused_character_style(&mut self, id: u8) -> Result<(), DocumentError> {
        let version = self.editor.delete_unused_character_style(self.version, id)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn delete_unused_paragraph_style(&mut self, id: u8) -> Result<(), DocumentError> {
        let version = self.editor.delete_unused_paragraph_style(self.version, id)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn move_body_style(
        &mut self, version: DocumentVersion, from: &(u8, String), to: &(u8, String),
    ) -> Result<(), DocumentError> {
        let (current, declarations) = self.stored_body_styles()?;
        if current != version {
            return Err(DocumentError::StaleVersion);
        }
        if from.0 == 0 || to.0 == 0 || from.0.abs_diff(to.0) != 1
            || !declarations.windows(2).any(|pair| {
                (&pair[0] == from && &pair[1] == to) || (&pair[0] == to && &pair[1] == from)
            })
        {
            return Err(DocumentError::InvalidRange);
        }
        let next = self.editor.move_paragraph_style(version, from.0, to.0)?;
        if next != version {
            self.refresh_formatted_body(next);
        }
        Ok(())
    }

    pub(crate) fn next_body_style_for_rename(&self, version: DocumentVersion, id: u8) -> Result<Option<u8>, DocumentError> {
        self.editor.next_paragraph_style(version, id)
    }

    pub(crate) fn current_style_rename_id(&self) -> Option<u8> {
        self.current_body_style_id().filter(|id| *id != 0)
    }

    pub(crate) fn current_body_style_id(&self) -> Option<u8> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.selected_bytes().is_err() {
            return None;
        }
        self.editor.paragraph_style(self.version, self.caret.paragraph).ok()
    }

    pub(crate) fn prepare_next_style_review(
        &self, source: u8, next: u8, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<crate::agent_review::next_paragraph_style::NextStyleReview, crate::agent_review::AgentEditError> {
        use crate::agent_review::{AgentEditError, next_paragraph_style::NextStyleReview};
        if self.current_style_rename_id() != Some(source) {
            return Err(AgentEditError::OutsideScope);
        }
        let review = NextStyleReview::prepare(&self.editor, self.version, self.caret, source, next,
            self.preferred_format(), scope)?;
        review.preflight(&self.editor, self.version)?;
        Ok(review)
    }

    pub(crate) fn check_next_style_review(
        &self, review: &crate::agent_review::next_paragraph_style::NextStyleReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<crate::agent_review::AgentReviewText, crate::agent_review::AgentEditError> {
        self.current_style_rename_id().ok_or(crate::agent_review::AgentEditError::OutsideScope)?;
        review.check(&self.editor, self.version, self.caret, scope)?;
        review.comparison(&self.editor)
    }

    pub(crate) fn apply_next_style_review(
        &mut self, review: crate::agent_review::next_paragraph_style::NextStyleReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        self.check_next_style_review(&review, scope)?;
        let version = review.approve().apply(&mut self.editor, self.version, self.caret, scope)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn prepare_apply_style_review(
        &self, style: u8, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<crate::agent_review::style_apply::ApplyStyleReview, crate::agent_review::AgentEditError> {
        use crate::agent_review::{document_error, style_apply::ApplyStyleReview};
        self.check_body_style_target().map_err(document_error)?;
        let review = ApplyStyleReview::prepare(&self.editor, self.version, self.style_creation_selection()?,
            style, self.preferred_format(), scope)?;
        review.preflight(&self.editor)?;
        Ok(review)
    }

    pub(crate) fn check_apply_style_review(
        &self, review: &crate::agent_review::style_apply::ApplyStyleReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<crate::agent_review::AgentReviewText, crate::agent_review::AgentEditError> {
        self.check_body_style_target().map_err(crate::agent_review::document_error)?;
        review.check(&self.editor, self.version, self.style_creation_selection()?, scope)?;
        review.comparison(&self.editor)
    }

    pub(crate) fn apply_reviewed_paragraph_style(
        &mut self, review: crate::agent_review::style_apply::ApplyStyleReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        self.check_apply_style_review(&review, scope)?;
        let selection = self.style_creation_selection()?;
        let version = review.apply(&mut self.editor, self.version, selection, scope)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn capture_style_creation(
        &self, tab: crate::document_tabs::DocumentTabId, source: u8, name: &str,
    ) -> Result<(crate::agent_review::style_create::CreateStyleReview, crate::agent_review::AgentReviewText), crate::agent_review::AgentEditError> {
        if self.current_body_style_id() != Some(source) {
            return Err(crate::agent_review::AgentEditError::ChangedContext);
        }
        crate::agent_review::style_create::CreateStyleReview::capture(
            &self.editor, self.version, tab, self.style_creation_selection()?, source, name, self.preferred_format(),
        )
    }

    fn style_creation_selection(&self) -> Result<crate::agent_review::style_create::StyleCreationSelection, crate::agent_review::AgentEditError> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.selected_bytes().is_err() {
            return Err(crate::agent_review::AgentEditError::ChangedContext);
        }
        Ok(crate::agent_review::style_create::StyleCreationSelection {
            caret: self.caret,
            anchor: self.selection.anchor(),
        })
    }

    pub(crate) fn check_style_creation(
        &self, tab: crate::document_tabs::DocumentTabId, review: &crate::agent_review::style_create::CreateStyleReview,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        review.check(&self.editor, self.version, tab, self.style_creation_selection()?)
    }

    pub(crate) fn apply_style_creation(
        &mut self, tab: crate::document_tabs::DocumentTabId, review: crate::agent_review::style_create::CreateStyleReview,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        let selection = self.style_creation_selection()?;
        let (version, _) = review.approve().apply(&mut self.editor, self.version, tab, selection)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn prepare_outline_review(
        &self, definition: u16, level: Option<u8>, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<crate::agent_review::paragraph_outline::OutlineReview, crate::agent_review::AgentEditError> {
        self.current_paragraph_outline().map_err(crate::agent_review::document_error)?;
        let review = crate::agent_review::paragraph_outline::OutlineReview::prepare(
            &self.editor, self.version, self.caret, definition, level, self.preferred_format(), scope,
        )?;
        review.preflight(&self.editor)?;
        Ok(review)
    }

    pub(crate) fn check_outline_review(
        &self, review: &crate::agent_review::paragraph_outline::OutlineReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        self.current_paragraph_outline().map_err(crate::agent_review::document_error)?;
        review.check(&self.editor, self.version, self.caret, scope)
    }

    pub(crate) fn apply_outline_review(
        &mut self, review: crate::agent_review::paragraph_outline::OutlineReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        self.check_outline_review(&review, scope)?;
        let version = review.approve().apply(&mut self.editor, self.version, self.caret, scope)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn prepare_paragraph_decoration_review(
        &self, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        kind: crate::agent_review::paragraph_decoration::ParagraphDecoration, color: [u8; 3],
    ) -> Result<crate::agent_review::paragraph_decoration::ParagraphDecorationReview, crate::agent_review::AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        crate::agent_review::paragraph_decoration::ParagraphDecorationReview::prepare(
            &self.editor, version, caret, scope, self.preferred_format(), kind, color,
        )
    }

    /// A016: proposes removing the current paragraph's background or border.
    pub(crate) fn prepare_paragraph_decoration_clear_review(
        &self, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        kind: crate::agent_review::paragraph_decoration::ParagraphDecoration,
    ) -> Result<crate::agent_review::paragraph_decoration::ParagraphDecorationReview, crate::agent_review::AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        crate::agent_review::paragraph_decoration::ParagraphDecorationReview::prepare_clear(
            &self.editor, version, caret, scope, self.preferred_format(), kind,
        )
    }

    pub(crate) fn check_paragraph_decoration_review(
        &self, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        target: &crate::agent_review::paragraph_decoration::ParagraphDecorationReview,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        target.check(&self.editor, version, caret, scope)
    }

    pub(crate) fn apply_paragraph_decoration_review(
        &mut self, target: crate::agent_review::paragraph_decoration::ParagraphDecorationReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        let next = target.approve().apply(&mut self.editor, version, caret, scope)?;
        self.refresh_formatted_body(next);
        Ok(())
    }

    pub(crate) fn prepare_paragraph_tabs_review(
        &self, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        tabs: jueony_editor_native::ParagraphTabs,
    ) -> Result<crate::agent_review::paragraph_tabs::ParagraphTabsReview, crate::agent_review::AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        crate::agent_review::paragraph_tabs::ParagraphTabsReview::prepare(
            &self.editor, version, caret, scope, self.preferred_format(), tabs,
        )
    }

    pub(crate) fn check_paragraph_tabs_review(
        &self, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        target: &crate::agent_review::paragraph_tabs::ParagraphTabsReview,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        target.check(&self.editor, version, caret, scope)
    }

    pub(crate) fn apply_paragraph_tabs_review(
        &mut self, target: crate::agent_review::paragraph_tabs::ParagraphTabsReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        let next = target.approve().apply(&mut self.editor, version, caret, scope)?;
        self.refresh_formatted_body(next);
        Ok(())
    }

    pub(crate) fn prepare_numbering_clear_review(
        &self, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<crate::agent_review::numbering_clear::NumberingClearReview, crate::agent_review::AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        crate::agent_review::numbering_clear::NumberingClearReview::prepare(
            &self.editor, version, caret, scope, self.preferred_format(),
        )
    }

    pub(crate) fn apply_numbering_clear_review(
        &mut self, target: crate::agent_review::numbering_clear::NumberingClearReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        let next = target.approve().apply(&mut self.editor, version, caret, scope)?;
        self.refresh_formatted_body(next);
        Ok(())
    }

    pub(crate) fn stored_numbering_choices(&self) -> Result<Vec<u16>, DocumentError> {
        self.editor.cloneable_basic_numberings(self.version)
    }

    pub(crate) fn prepare_basic_list_create_review(
        &self, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
        list: crate::agent_review::basic_list_create::BasicListCreation,
    ) -> Result<crate::agent_review::basic_list_create::BasicListCreateReview, crate::agent_review::AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        crate::agent_review::basic_list_create::BasicListCreateReview::prepare(
            &self.editor, version, caret, scope, list, self.preferred_format(),
        )
    }

    pub(crate) fn check_basic_list_create_review(
        &self, target: &crate::agent_review::basic_list_create::BasicListCreateReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        target.check(&self.editor, version, caret, scope)
    }

    pub(crate) fn apply_basic_list_create_review(
        &mut self, target: crate::agent_review::basic_list_create::BasicListCreateReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        let (version, caret) = self.agent_body_insert_position()?;
        let next = target.approve().apply(&mut self.editor, version, caret, scope)?;
        self.refresh_formatted_body(next);
        Ok(())
    }

    pub(crate) fn prepare_numbering_clone_review(
        &self, source: u16, level: u8, scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<crate::agent_review::numbering_clone::NumberingCloneReview, crate::agent_review::AgentEditError> {
        let paragraph = self.basic_numbering_target().ok_or(crate::agent_review::AgentEditError::OutsideScope)?;
        let review = crate::agent_review::numbering_clone::NumberingCloneReview::prepare(
            &self.editor, self.version, paragraph, scope, source, level, self.preferred_format(),
        )?;
        review.preflight(&self.editor)?;
        Ok(review)
    }

    pub(crate) fn check_numbering_clone_review(
        &self, review: &crate::agent_review::numbering_clone::NumberingCloneReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        let paragraph = self.basic_numbering_target().ok_or(crate::agent_review::AgentEditError::OutsideScope)?;
        review.check(&self.editor, self.version, paragraph, scope)
    }

    pub(crate) fn apply_numbering_clone_review(
        &mut self, review: crate::agent_review::numbering_clone::NumberingCloneReview,
        scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        let paragraph = self.basic_numbering_target().ok_or(crate::agent_review::AgentEditError::OutsideScope)?;
        let (version, _) = review.approve().apply(&mut self.editor, self.version, paragraph, scope)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn check_reviewed_style_rename(
        &self, tab: crate::document_tabs::DocumentTabId, review: &crate::agent_review::style_rename::RenameReview,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        review.check(&self.editor, self.version, tab)
    }

    pub(crate) fn review_current_style_rename(
        &self, tab: crate::document_tabs::DocumentTabId, id: u8, name: &str,
    ) -> Result<Option<(crate::agent_review::style_rename::RenameReview, crate::agent_review::AgentReviewText)>,
        crate::agent_review::AgentEditError>
    {
        use crate::agent_review::{AgentEditError, style_rename::RenameReview};
        if self.cell_focus.is_some() || self.cell_view_active() || self.selected_bytes().is_err()
            || self.editor.paragraph_style(self.version, self.caret.paragraph) != Ok(id)
        {
            return Ok(None);
        }
        match self.editor.paragraph_style_owners(self.version, id) {
            Ok(_) => RenameReview::capture(&self.editor, self.version, tab, self.caret.paragraph, name,
                self.preferred_format()).map(Some),
            Err(DocumentError::Unsupported) => Ok(None),
            Err(error) => Err(AgentEditError::Engine(error)),
        }
    }

    pub(crate) fn apply_reviewed_style_rename(
        &mut self, tab: crate::document_tabs::DocumentTabId, approval: crate::agent_review::style_rename::ApprovedRename,
    ) -> Result<(), crate::agent_review::AgentEditError> {
        let version = approval.apply(&mut self.editor, self.version, tab)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    fn check_body_style_alignment_target(&self) -> Result<(), DocumentError> {
        self.check_body_style_target()?;
        if self.has_body_span() || self.selected_bytes()?.is_some() {
            return Err(DocumentError::Unsupported);
        }
        Ok(())
    }

    pub(crate) fn nested_style_alignment(
        &self, version: DocumentVersion, id: u8,
    ) -> Result<(u16, jueony_editor_native::ParagraphAlignment, NestedCellAddress), DocumentError> {
        if self.version != version { return Err(DocumentError::StaleVersion); }
        let focus = self.active_cell_view().ok_or(DocumentError::Unsupported)?;
        if focus.text_anchor.is_some() || focus.input_field.is_some() || focus.caret.is_none() {
            return Err(DocumentError::Unsupported);
        }
        let (address, _) = nested_text_position(&focus.path, focus.location).ok_or(DocumentError::Unsupported)?;
        let (shape, alignment) = self.editor.nested_leaf_style_alignment(version, &address, id)?;
        Ok((shape, alignment, address))
    }

    pub(crate) fn set_nested_style_alignment(
        &mut self, version: DocumentVersion, address: &NestedCellAddress, id: u8, shape: u16,
        alignment: jueony_editor_native::ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        let (current_shape, _, current_address) = self.nested_style_alignment(version, id)?;
        if shape != current_shape || *address != current_address { return Err(DocumentError::StaleVersion); }
        let focus = self.active_cell_view().ok_or(DocumentError::StaleVersion)?;
        let (path, location) = (focus.path.clone(), focus.location);
        let next = self.editor.set_nested_leaf_style_alignment(version, address, id, shape, alignment)?;
        if next == version { return Ok(false); }
        self.refresh_formatted_body(next);
        self.cell_view = None;
        let _ = self.set_cell_view(path, location);
        Ok(true)
    }

    pub(crate) fn plain_body_style_alignment(
        &self, version: DocumentVersion, id: u8,
    ) -> Result<(u16, jueony_editor_native::ParagraphAlignment), DocumentError> {
        if self.version != version {
            return Err(DocumentError::StaleVersion);
        }
        self.check_body_style_alignment_target()?;
        self.editor.plain_body_style_alignment(version, id)
    }

    pub(crate) fn set_plain_body_style_alignment(
        &mut self, version: DocumentVersion, id: u8, shape: u16,
        alignment: jueony_editor_native::ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        if self.version != version {
            return Err(DocumentError::StaleVersion);
        }
        self.check_body_style_alignment_target()?;
        let next = self.editor.set_plain_body_style_alignment(version, id, shape, alignment)?;
        if next == version {
            return Ok(false);
        }
        self.refresh_formatted_body(next);
        Ok(true)
    }

    pub(crate) fn header_style_alignment(
        &self, version: DocumentVersion, id: u8,
    ) -> Result<(u16, jueony_editor_native::ParagraphAlignment, super::HeaderFooterSelection), DocumentError> {
        if self.version != version {
            return Err(DocumentError::StaleVersion);
        }
        self.check_body_style_alignment_target()?;
        let target = self.header_footer_for_deletion(jueony_editor_native::HeaderFooterKind::Header)?
            .ok_or(DocumentError::Unsupported)?;
        let (shape, alignment) = self.editor.direct_odd_header_style_alignment(version, target.address, id)?;
        Ok((shape, alignment, target))
    }

    pub(crate) fn set_header_style_alignment(
        &mut self, version: DocumentVersion, target: super::HeaderFooterSelection, id: u8,
        shape: u16, alignment: jueony_editor_native::ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        self.check_body_style_alignment_target()?;
        self.verify_header_footer_selection(&target, true)?;
        let next = self.editor.set_direct_odd_header_style_alignment(version, target.address, id, shape, alignment)?;
        if next == version {
            return Ok(false);
        }
        self.refresh_formatted_body(next);
        Ok(true)
    }

    pub(crate) fn footnote_style_alignment(
        &self, version: DocumentVersion, id: u8,
    ) -> Result<(u32, jueony_editor_native::note_editing::FootnoteStyleAlignment), DocumentError> {
        if self.version != version { return Err(DocumentError::StaleVersion); }
        self.check_body_style_alignment_target()?;
        let page = self.page().ok_or(DocumentError::InvalidPageRange)?.index;
        Ok((page, self.editor.page_direct_footnote_style_alignment(version, page, id)?))
    }

    pub(crate) fn set_footnote_style_alignment(
        &mut self, version: DocumentVersion, page: u32,
        target: jueony_editor_native::note_editing::FootnoteStyleAlignment,
        alignment: jueony_editor_native::ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        if self.footnote_style_alignment(version, target.style)? != (page, target) {
            return Err(DocumentError::StaleVersion);
        }
        let next = self.editor.set_direct_footnote_style_alignment(version, target, alignment)?;
        if next == version { return Ok(false); }
        self.refresh_formatted_body(next);
        Ok(true)
    }

    pub(crate) fn rename_body_style(&mut self, id: u8, name: &str) -> Result<(), DocumentError> {
        let version = self.editor.rename_paragraph_style(self.version, id, name)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn rename_stored_character_style(&mut self, id: u8, name: &str) -> Result<(), DocumentError> {
        let version = self.editor.rename_character_style(self.version, id, name)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn stored_character_styles(&self) -> Result<Vec<(u8, String)>, DocumentError> {
        self.editor.character_style_declarations(self.version)
    }

    pub(crate) fn export_character_style(
        &self, version: DocumentVersion, id: u8, name: &str, path: std::path::PathBuf,
    ) -> Result<(), jueony_editor_native::FileError> {
        if self.version != version {
            return Err(jueony_editor_native::FileError::Document(DocumentError::StaleVersion));
        }
        self.editor.export_character_style_copy(version, id, name, path)?;
        Ok(())
    }

    pub(crate) fn import_character_style(
        &mut self, version: DocumentVersion, source: &[u8], id: u8, name: &str,
    ) -> Result<(), DocumentError> {
        if self.version != version {
            return Err(DocumentError::StaleVersion);
        }
        // N012: an imported character style owns its record where both formats are known.
        // A target that was never saved has no stored format, so it keeps the shared import.
        let imported = match self.editor.import_owned_character_style(version, source, id, name) {
            Err(DocumentError::Unsupported) if self.file_path().is_none() =>
                self.editor.import_character_style(version, source, id, name),
            result => result,
        };
        let (version, _) = imported?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn export_portable_paragraph_style_roots(
        &self, version: DocumentVersion, roots: &[u8], path: &std::path::Path,
    ) -> Result<(), jueony_editor_native::FileError> {
        if self.version != version {
            return Err(jueony_editor_native::FileError::Document(DocumentError::StaleVersion));
        }
        self.editor.export_portable_paragraph_style_roots(version, roots, path)
    }

    pub(crate) fn export_portable_styles(
        &self, version: DocumentVersion, style: u8, path: &std::path::Path,
    ) -> Result<(), jueony_editor_native::FileError> {
        if self.version != version {
            return Err(jueony_editor_native::FileError::Document(DocumentError::StaleVersion));
        }
        self.editor.export_portable_styles(version, style, path)
    }

    pub(crate) fn export_paragraph_outline_binding(
        &self, version: DocumentVersion, paragraph: Paragraph, path: &std::path::Path,
    ) -> Result<(), jueony_editor_native::FileError> {
        if self.version != version {
            return Err(jueony_editor_native::FileError::Document(DocumentError::StaleVersion));
        }
        self.editor.export_paragraph_outline_binding(version, paragraph, path)
    }

    pub(crate) fn import_paragraph_outline_binding(
        &mut self, version: DocumentVersion, paragraph: Paragraph, path: &std::path::Path,
    ) -> Result<(), DocumentError> {
        if self.version != version {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.import_paragraph_outline_binding(version, paragraph, path)?;
        if updated != version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    pub(crate) fn export_body_style(
        &self, version: DocumentVersion, style: u8, name: &str, path: std::path::PathBuf,
    ) -> Result<(), jueony_editor_native::FileError> {
        if self.version != version {
            return Err(jueony_editor_native::FileError::Document(DocumentError::StaleVersion));
        }
        self.editor.export_paragraph_style_copy(version, style, name, path)?;
        Ok(())
    }

    pub(crate) fn import_portable_styles(
        &mut self, version: DocumentVersion, source: &std::path::Path,
        review: &jueony_editor_native::workspaces::PortableStyleImportReview,
    ) -> Result<(), DocumentError> {
        if self.version != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, _) = self.editor.import_reviewed_portable_styles(version, source, review)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn import_body_style(
        &mut self, version: DocumentVersion, source: &[u8], id: u8, name: &str,
    ) -> Result<(), DocumentError> {
        if self.version != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, _) = self.editor.import_paragraph_style(version, source, id, name)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn capture_body_style_selection(&self) -> Result<BodyStyleSelection, DocumentError> {
        self.capture_body_style_target(false)
    }

    pub(crate) fn capture_body_style_application(&self) -> Result<BodyStyleSelection, DocumentError> {
        self.check_body_style_target()?;
        self.capture_body_style_target(true)
    }

    fn capture_body_style_target(&self, allow_caret: bool) -> Result<BodyStyleSelection, DocumentError> {
        if self.cell_view_active() {
            return Err(DocumentError::Unsupported);
        }
        let bytes = match self.selected_bytes()? {
            Some(range) => range,
            None if allow_caret => self.caret.byte..self.caret.byte,
            None => return Err(DocumentError::InvalidRange),
        };
        let range = TextRange { paragraph: self.caret.paragraph, bytes };
        Ok(BodyStyleSelection {
            owner: self.formatting_owner.clone(),
            version: self.version,
            current: self.editor.paragraph_style(self.version, range.paragraph)?,
            declarations: self.editor.paragraph_style_declarations(self.version)?,
            range,
        })
    }

    pub(crate) fn apply_body_style_selection(
        &mut self, captured: BodyStyleSelection, style_id: u8,
    ) -> Result<(), DocumentError> {
        self.validate_body_style_selection(&captured)?;
        if !captured.declarations.iter().any(|(id, _)| *id == style_id) {
            return Err(DocumentError::InvalidRange);
        }
        let version = self.editor.set_paragraph_style(captured.version, captured.range.paragraph, style_id)?;
        if version != self.version {
            self.refresh_formatted_body(version);
        }
        Ok(())
    }

    pub(crate) fn create_body_style_from_selection(
        &mut self, captured: BodyStyleSelection, name: &str,
    ) -> Result<(), DocumentError> {
        self.validate_body_style_selection(&captured)?;
        let (mut version, added) = self.editor.create_paragraph_style(captured.version, captured.current, name)?;
        // Hangul 2024 puts a style added in its dialog right behind the style it was made from (12-24:
        // made at 바탕글, it is style 1 and the others move down). Where the styles cannot be reordered
        // it stays last.
        let wanted = captured.current.saturating_add(1);
        if wanted < added {
            if let Ok(moved) = self.editor.move_paragraph_style(version, added, wanted) {
                version = moved;
            }
        }
        self.refresh_formatted_body(version);
        Ok(())
    }

    fn validate_body_style_selection(&self, captured: &BodyStyleSelection) -> Result<(), DocumentError> {
        if !Arc::ptr_eq(&self.formatting_owner, &captured.owner) || self.version != captured.version {
            return Err(DocumentError::StaleVersion);
        }
        let current = self.selected_bytes()?;
        let matches_range = if captured.range.bytes.is_empty() {
            self.check_body_style_target()?;
            current.is_none() && self.caret.byte == captured.range.bytes.start
        } else {
            current.as_ref() == Some(&captured.range.bytes)
        };
        if self.cell_view_active() || self.caret.paragraph != captured.range.paragraph || !matches_range {
            return Err(DocumentError::InvalidRange);
        }
        Ok(())
    }
}

pub(super) fn nested_text_position(path: &CellTablePath, location: CellViewLocation) -> Option<(NestedCellAddress, usize)> {
    let CellViewLocation::Caret { cell, paragraph, byte } = location else { return None };
    if path.owners().is_empty() {
        return None;
    }
    let root = path.root();
    let mut control = root.control;
    let mut steps = Vec::with_capacity(path.owners().len() + 1);
    for owner in path.owners() {
        steps.push(CellPathStep {
            control, row: owner.cell.row, column: owner.cell.column, paragraph: owner.paragraph as usize,
        });
        control = owner.control as usize;
    }
    steps.push(CellPathStep { control, row: cell.row, column: cell.column, paragraph: paragraph as usize });
    Some((NestedCellAddress { anchor: root.anchor, path: steps }, byte as usize))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::Direction;
    use jueony_editor_native::{BodyUnderline, ParagraphAlignment, TextPosition};

    #[test]
    fn body_style_selection_preserves_direct_formats_and_roundtrips() {
        let mut preview = Preview::new().unwrap();
        for unit in "앞한📝끝".encode_utf16() {
            preview.committed_unit(unit);
        }
        assert!(matches!(preview.capture_body_style_selection(), Err(DocumentError::InvalidRange)));
        let paragraph = preview.caret.paragraph;
        let at = |byte| TextPosition { paragraph, byte };
        preview.align_body_paragraph(ParagraphAlignment::Center);
        preview.move_horizontal(Direction::Left, false);
        preview.move_horizontal(Direction::Left, true);
        preview.toggle_character_format(super::super::CharacterCommand::Underline);
        preview.move_horizontal(Direction::Left, true);
        assert_eq!(preview.selected_bytes().unwrap(), Some(3..10));
        let caret = preview.caret;
        let anchor = preview.selection.anchor();
        let version = preview.version;
        let capture = preview.capture_body_style_selection().unwrap();
        let original = capture.current;
        let target = capture.declarations.iter().find(|(id, name)| *id != original && name == "본문").unwrap().0;

        let invalid = preview.capture_body_style_selection().unwrap();
        assert_eq!(preview.apply_body_style_selection(invalid, u8::MAX), Err(DocumentError::InvalidRange));
        let wrong_selection = preview.capture_body_style_selection().unwrap();
        preview.move_horizontal(Direction::Right, true);
        assert_eq!(preview.apply_body_style_selection(wrong_selection, target), Err(DocumentError::InvalidRange));
        preview.move_horizontal(Direction::Left, true);
        assert_eq!(preview.version, version);
        let stale = preview.capture_body_style_selection().unwrap();
        preview.apply_body_style_selection(capture, target).unwrap();
        assert_eq!(preview.version.revision, version.revision + 1);
        assert_eq!(preview.caret, caret);
        assert_eq!(preview.selection.anchor(), anchor);
        assert_eq!(preview.selected_bytes().unwrap(), Some(3..10));
        assert_eq!(preview.apply_body_style_selection(stale, original), Err(DocumentError::StaleVersion));
        let styled_version = preview.version;
        let same = preview.capture_body_style_selection().unwrap();
        preview.apply_body_style_selection(same, target).unwrap();
        assert_eq!(preview.version, styled_version);

        let scratch = tempfile::tempdir().unwrap();
        for extension in ["hwp", "hwpx"] {
            let output = scratch.path().join(format!("style.{extension}"));
            preview.save_new_file(output.clone()).unwrap();
            let mut reopened = Preview::new().unwrap();
            reopened.open_file(output).unwrap();
            let current = reopened.version;
            assert_eq!(reopened.editor.paragraph(current, paragraph), Ok("앞한📝끝"));
            assert_eq!(reopened.editor.paragraph_style(current, paragraph), Ok(target));
            assert_eq!(reopened.editor.paragraph_alignment(current, paragraph), Ok(ParagraphAlignment::Center));
            assert_eq!(reopened.editor.body_underline_at(current, at(3)), Ok(BodyUnderline::Off));
            assert_eq!(reopened.editor.body_underline_at(current, at(6)), Ok(BodyUnderline::Single));
            assert_eq!(reopened.editor.body_underline_at(current, at(10)), Ok(BodyUnderline::Off));
        }
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph_style(preview.version, paragraph), Ok(original));
        assert_eq!(preview.editor.body_underline_at(preview.version, at(6)), Ok(BodyUnderline::Single));
        preview.restore_history(true);
        assert_eq!(preview.editor.paragraph_style(preview.version, paragraph), Ok(target));
    }
}
