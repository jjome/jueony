//! Practice drafts offered beside repeat-work macro definitions.
//!
//! The macro library asks for a kind and the values the user typed. This boundary stages the
//! draft, decides what the reviewer reads, and hands back the copy to save. The macro side does not
//! need to know which paragraph carries the draft body or how the practice notice is written.

use std::collections::BTreeMap;

pub use crate::business_form::BasicDraft;
use crate::Paragraph;
use crate::business_form::{ApprovedForm, FormReview};
use crate::macro_recipe::MacroRecipeError;
use crate::macro_replay::ReplayError;

/// A practice draft staged for review.
pub struct DraftReview {
    review: FormReview,
    text: String,
}

impl DraftReview {
    /// The practice notice and the filled body, one per line, exactly as the copy will contain them.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn approve(self) -> ApprovedForm {
        self.review.approve()
    }
}

/// Stages a practice draft. A missing or invalid required value names its variable.
pub fn review(kind: BasicDraft, values: &BTreeMap<String, String>) -> Result<DraftReview, ReplayError> {
    let review = kind.preview(values)?;
    let notice = review.paragraph(Paragraph { section: 0, index: 0 })
        .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
    let body = review.paragraph(Paragraph { section: 0, index: 1 })
        .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
    if notice != BasicDraft::NOTICE {
        return Err(ReplayError::ChangedText);
    }
    let text = format!("{notice}\n{body}");
    Ok(DraftReview { review, text })
}
