//! N012 Agent path: the live-document side of a character style definition change.
//! The review, preflight and single apply come from `agent_review::character_style_definition`.

use super::Preview;
use crate::agent_review::{
    AgentEditError, AgentReviewText,
    character_style_definition::{ApprovedCharacterStyleDefinition, CharacterStyleDefinitionCall, CharacterStyleDefinitionReview},
};
use crate::agent_review::next_paragraph_style::NextStyleScope;
use jueony_editor_native::{CharacterStyleOwnership, DocumentError};

impl Preview {
    /// Names of the character styles that own their shape record, the only ones a definition
    /// change can follow without touching another style.
    pub(crate) fn owned_character_style_names(&self) -> Result<Vec<String>, DocumentError> {
        let styles = self.editor.character_style_declarations(self.version)?;
        Ok(styles.into_iter()
            .filter(|(id, _)| self.editor.character_style_link(self.version, *id)
                .is_ok_and(|link| link.ownership == CharacterStyleOwnership::Owned))
            .map(|(_, name)| name)
            .collect())
    }

    pub(crate) fn review_character_style_definition(
        &self, scope: NextStyleScope, call: &CharacterStyleDefinitionCall,
    ) -> Result<(CharacterStyleDefinitionReview, AgentReviewText), AgentEditError> {
        if self.cell_view_active() {
            return Err(AgentEditError::ProtectedRange);
        }
        CharacterStyleDefinitionReview::capture(&self.editor, self.version, scope, self.preferred_format(), call)
    }

    pub(crate) fn check_character_style_definition(
        &self, scope: NextStyleScope, review: &CharacterStyleDefinitionReview,
    ) -> Result<(), AgentEditError> {
        review.check(&self.editor, self.version, scope)
    }

    pub(crate) fn apply_character_style_definition(
        &mut self, scope: NextStyleScope, approval: ApprovedCharacterStyleDefinition,
    ) -> Result<(), AgentEditError> {
        let version = approval.apply(&mut self.editor, self.version, scope)?;
        self.refresh_formatted_body(version);
        Ok(())
    }
}
