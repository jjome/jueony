//! N014·G091: a one-paragraph text box with a caption. The engine reports it through
//! `captioned_story_paragraphs == Some(1)` and leaves the plain flags unset, so the F2 caret
//! and TSF input keep away from it. The edit dialog keeps its saved selection and the unsaved
//! draft range uses the one-paragraph record, which readers before this change reject.
use super::{Preview, SelectedCaptionEdit};
use jueony_editor_native::BodyObjectAddress;

impl Preview {
    /// The displayed page shows `owner` once, as a one-paragraph captioned text box.
    pub(super) fn page_has_unique_captioned_single(&self, owner: BodyObjectAddress) -> bool {
        self.page().is_some_and(|page| {
            let mut matching = page.text_boxes.iter().filter(|item| item.owner == owner);
            matches!((matching.next(), matching.next()),
                (Some(item), None) if item.captioned_story_paragraphs == Some(1))
        })
    }

    /// Whether the edit dialog may offer and keep the saved selection of this captioned line.
    pub(super) fn captioned_single_view_matches(&self, captured: &SelectedCaptionEdit) -> bool {
        captured.paragraph == 0 && self.page_has_unique_captioned_single(captured.owner)
            && self.selected_text_box_for_edit().is_ok_and(|current| current == *captured)
    }
}
