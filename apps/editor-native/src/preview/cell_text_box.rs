//! N014: a text box in a direct table cell is selected by its own bounds, read through its
//! cell path, shown in the read-only story view and edited in its last paragraph.
//! G091: the range left by that edit is published with unsaved recovery drafts.
use super::Preview;
use jueony_editor_native::{
    CellTextBoxAddress, DocumentError, DocumentVersion, DraftTextBoxSelection, PageCellTextBox, PageRect,
};

/// The last paragraph of the selected cell text box as the edit dialog shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CellTextBoxEdit {
    pub(crate) version: DocumentVersion,
    pub(crate) owner: CellTextBoxAddress,
    pub(crate) paragraph: usize,
    pub(crate) original: String,
    story: Vec<String>,
}

impl CellTextBoxEdit {
    fn story_refs(&self) -> Vec<&str> {
        self.story.iter().map(String::as_str).collect()
    }

    /// Bytes before the last paragraph in the CR LF joined story of the read-only view.
    pub(crate) fn view_prefix(&self) -> usize {
        self.story.iter().map(|paragraph| paragraph.len() + 2).sum::<usize>() - self.original.len() - 2
    }
}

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

impl Preview {
    /// The last paragraph of the selected cell text box when its whole story is supported.
    pub(crate) fn selected_cell_text_box_for_edit(&self) -> Option<CellTextBoxEdit> {
        let item = self.selected_cell_text_box()?;
        let story = self.cell_text_box_story(item.owner).filter(|story| item.story_paragraphs == Some(story.len()))?;
        Some(CellTextBoxEdit {
            version: self.version, owner: item.owner, paragraph: story.len() - 1,
            original: story.last()?.clone(), story,
        })
    }

    /// Replaces the last paragraph through the cell path; the cell box stays selected when the
    /// updated page still shows it.
    pub(crate) fn apply_selected_cell_text_box_text(
        &mut self, capture: &CellTextBoxEdit, edited: &str,
    ) -> Result<bool, DocumentError> {
        if self.content_read_only() {
            return Err(DocumentError::Unsupported);
        }
        if self.selected_cell_text_box_for_edit().as_ref() != Some(capture) {
            return Err(DocumentError::StaleVersion);
        }
        if edited == capture.original {
            return Ok(false);
        }
        let _source = self.hold_text_box_edit_source(capture.version)?;
        let (bytes, replacement) = super::story_difference(&capture.original, edited);
        let updated = self.editor.replace_cell_text_box_text(
            capture.version, capture.owner, capture.paragraph, bytes, replacement,
        )?;
        self.refresh_story_page(updated);
        self.cell_text_box_focus = self.page()
            .filter(|page| page.cell_text_boxes.iter().any(|item| item.owner == capture.owner))
            .map(|page| (updated, page.index, capture.owner));
        Ok(updated != capture.version)
    }

    /// Records `range` in the last paragraph of the selected cell text box after an edit.
    pub(crate) fn remember_cell_text_box_draft(&mut self, owner: CellTextBoxAddress, range: (usize, usize)) {
        self.cell_text_box_draft = self.selected_cell_text_box_for_edit().filter(|current| current.owner == owner)
            .and_then(|current| DraftTextBoxSelection::capture_cell(owner, &current.story_refs(), range))
            .and_then(|selection| Some((self.version, self.page()?.index, owner, selection)));
    }

    /// The draft range for the edit dialog while the same unsaved story is shown.
    pub(crate) fn cell_text_box_draft_range(&self, capture: &CellTextBoxEdit) -> Option<(usize, usize)> {
        let (version, page, owner, selection) = self.cell_text_box_draft?;
        (self.has_unsaved_changes() && version == capture.version && owner == capture.owner
            && self.page()?.index == page)
            .then(|| selection.restore_cell(owner, &capture.story_refs())).flatten()
    }

    /// The cell text box selection a recovery snapshot of `version` may carry.
    pub(super) fn cell_text_box_draft_selection(&self, version: DocumentVersion) -> Option<DraftTextBoxSelection> {
        let (captured, _, owner, selection) = self.cell_text_box_draft?;
        let current = self.selected_cell_text_box_for_edit().filter(|current| current.owner == owner)?;
        (captured == version && self.version == version && current.version == version && self.has_unsaved_changes())
            .then(|| selection.restore_cell(owner, &current.story_refs())).flatten().map(|_| selection)
    }

    /// Finds the recorded cell text box on the recovered pages and selects it with its range.
    pub(super) fn restore_cell_text_box_draft(&mut self, version: DocumentVersion, selection: DraftTextBoxSelection) -> bool {
        for index in self.draft_page_indexes(version) {
            let Some(page) = self.draft_page(version, index) else { return false };
            let found = page.cell_text_boxes.iter().filter(|item| item.owner.table == selection.owner())
                .find(|item| self.cell_text_box_story(item.owner).is_some_and(|story| {
                    let story: Vec<&str> = story.iter().map(String::as_str).collect();
                    item.story_paragraphs == Some(story.len()) && selection.restore_cell(item.owner, &story).is_some()
                }))
                .map(|item| item.owner);
            let Some(owner) = found else { continue };
            if !self.show_draft_page(version, page, owner.table.anchor) {
                return false;
            }
            self.cell_text_box_focus = Some((version, index, owner));
            self.cell_text_box_draft = Some((version, index, owner, selection));
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, DraftRecovery, DraftSnapshot};

    #[test]
    fn g091_cell_text_box_edit_range_is_recovered_after_an_unsaved_restart_in_both_formats() {
        let fixture = include_bytes!("../../tests/fixtures/cell-text-box.hwpx");
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("cell-text-box.{extension}"));
            let drafts = scratch.path().join("drafts");
            std::fs::create_dir(&drafts).unwrap();
            let mut writer = jueony_editor_native::open();
            let seed = writer.open_document(fixture).unwrap();
            let bytes = writer.encode_document(seed, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(source.clone()).unwrap();
            let item = {
                let [item] = preview.page().unwrap().cell_text_boxes.as_slice() else { panic!("{format:?}: one cell box") };
                *item
            };
            let center = (item.bounds.x + item.bounds.width / 2.0, item.bounds.y + item.bounds.height / 2.0);
            assert!(preview.begin_text_drag(center.0, center.1).is_some(), "{format:?}");
            let capture = preview.selected_cell_text_box_for_edit().expect("cell text box edit capture");
            assert_eq!(capture.owner, item.owner);
            assert_eq!(capture.paragraph + 1, item.story_paragraphs.unwrap(), "{format:?}");
            assert_eq!(capture.view_prefix() + capture.original.len(),
                preview.selected_cell_text_box_view().unwrap().1.len(), "{format:?}");
            let edited = format!("{}!", capture.original);
            assert_eq!(preview.apply_selected_cell_text_box_text(&capture, &capture.original), Ok(false));
            assert_eq!(preview.apply_selected_cell_text_box_text(&capture, &edited), Ok(true), "{format:?}");
            assert_eq!(preview.apply_selected_cell_text_box_text(&capture, &edited), Err(DocumentError::StaleVersion));
            let range = (0, edited.len());
            preview.remember_cell_text_box_draft(item.owner, range);
            let current = preview.selected_cell_text_box_for_edit().expect("still selected after the edit");
            assert_eq!(current.original, edited, "{format:?}");
            assert_eq!(preview.cell_text_box_draft_range(&current), Some(range), "{format:?}");
            let snapshot = preview.recovery_snapshot(preview.version).unwrap();
            let recorded = snapshot.text_box_selection().expect("cell draft selection");
            assert_eq!(recorded.owner(), item.owner.table);
            assert!(recorded.restore(item.owner.table, &edited).is_none(), "{format:?}: not a body text box record");

            let store = DraftRecovery::open(&drafts).unwrap();
            let id = store.publish(None, &snapshot).unwrap();
            let read = DraftRecovery::open(&drafts).unwrap().read(&id).unwrap().unwrap();
            let mut restored = Preview::new().unwrap();
            restored.restore_untitled(&read).unwrap();
            let capture = restored.selected_cell_text_box_for_edit().expect("restored cell selection");
            assert_eq!((capture.owner, capture.original.as_str()), (item.owner, edited.as_str()), "{format:?}");
            assert_eq!(restored.cell_text_box_draft_range(&capture), Some(range), "{format:?}");
            assert_eq!(restored.selected_cell_text_box_bounds(), Some(item.bounds), "{format:?}");

            // Another cell paragraph or a body text box digest over the same line is not applied.
            let story: Vec<&str> = vec![edited.as_str()];
            for forged in [
                DraftTextBoxSelection::capture_cell(CellTextBoxAddress { paragraph: item.owner.paragraph + 1, ..item.owner },
                    &story, range).unwrap(),
                DraftTextBoxSelection::capture(item.owner.table, &edited, range).unwrap(),
            ] {
                let forged = DraftSnapshot::capture(&restored.editor, restored.version, format).unwrap()
                    .with_text_box_selection(Some(forged));
                let forged_id = store.publish(None, &forged).unwrap();
                let mut rejected = Preview::new().unwrap();
                rejected.restore_untitled(&store.read(&forged_id).unwrap().unwrap()).unwrap();
                assert!(rejected.selected_cell_text_box_for_edit().is_none(), "{format:?}");
            }
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{format:?}");
        }
    }
}
