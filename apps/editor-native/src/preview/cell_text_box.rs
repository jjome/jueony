//! N014: a text box in a direct table cell is selected by its own bounds, read through its
//! cell path and shown in the read-only story view.
use super::Preview;
use jueony_editor_native::{CellTextBoxAddress, DocumentError, PageCellTextBox, PageRect};

const MAX_STORY_PARAGRAPHS: usize = 16;

impl Preview {
    /// The selected cell text box when the displayed page still shows it exactly once.
    pub(crate) fn selected_cell_text_box(&self) -> Option<PageCellTextBox> {
        let (version, index, owner) = self.cell_text_box_focus?;
        let page = self.page().filter(|page| page.index == index && self.version == version)?;
        let mut matching = page.cell_text_boxes.iter().filter(|item| item.owner == owner);
        match (matching.next(), matching.next()) {
            (Some(item), None) => Some(*item),
            _ => None,
        }
    }

    pub(crate) fn has_cell_text_box_focus(&self) -> bool {
        self.selected_cell_text_box().is_some()
    }

    fn cell_text_box_story(&self, owner: CellTextBoxAddress) -> Option<Vec<String>> {
        let mut paragraphs = Vec::new();
        loop {
            match self.editor.cell_text_box_text(self.version, owner, paragraphs.len()) {
                Ok(text) if paragraphs.len() < MAX_STORY_PARAGRAPHS => paragraphs.push(text.to_owned()),
                Ok(_) => return None,
                Err(DocumentError::InvalidRange) => break,
                Err(_) => return None,
            }
        }
        (!paragraphs.is_empty()).then_some(paragraphs)
    }

    /// Owner and CR LF joined story of the selected cell text box when its story is supported.
    pub(crate) fn selected_cell_text_box_view(&self) -> Option<(CellTextBoxAddress, String)> {
        let item = self.selected_cell_text_box()?;
        let story = self.cell_text_box_story(item.owner)?;
        (item.story_paragraphs == Some(story.len())).then(|| (item.owner, story.join("\r\n")))
    }

    pub(crate) fn selected_cell_text_box_bounds(&self) -> Option<PageRect> {
        self.selected_cell_text_box().map(|item| item.bounds)
    }
}
