//! G091·N014: rotated direct text boxes. They are projected apart from `text_boxes`, so the
//! single-box page rules and the F2 caret path stay for unrotated frames only. A rotated box
//! is selected inside its rotated frame, read and edited through the story dialogs, and its
//! unsaved edit range uses a draft digest that also binds the painted rotation.
use super::{Preview, SelectedCaptionEdit};
use jueony_editor_native::{
    BodyObjectAddress, BodyObjectStory, DocumentError, DocumentVersion, DraftTextBoxSelection, PageRect,
    PageRotatedTextBox,
};

impl Preview {
    /// The rotated box of `owner` when the displayed page shows it exactly once.
    pub(crate) fn displayed_rotated_text_box(&self, owner: BodyObjectAddress) -> Option<PageRotatedTextBox> {
        let page = self.page()?;
        let mut matching = page.rotated_text_boxes.iter().filter(|item| item.owner == owner);
        match (matching.next(), matching.next()) {
            (Some(item), None) => Some(*item),
            _ => None,
        }
    }

    fn rotated_story(&self, version: DocumentVersion, owner: BodyObjectAddress) -> Option<Vec<String>> {
        let mut paragraphs = Vec::new();
        loop {
            match self.editor.body_object_text(version, owner, BodyObjectStory::TextBox, paragraphs.len()) {
                Ok(text) if paragraphs.len() < DraftTextBoxSelection::MAX_STORY_PARAGRAPHS => paragraphs.push(text.to_owned()),
                Ok(_) => return None,
                Err(DocumentError::InvalidRange) => break,
                Err(_) => return None,
            }
        }
        (!paragraphs.is_empty()).then_some(paragraphs)
    }

    /// The displayed rotated box of `owner` with its complete supported story, on any page:
    /// the digest binds the owner, rotation and every paragraph, so no page evidence is needed.
    fn supported_rotated_story(&self, owner: BodyObjectAddress) -> Option<(PageRotatedTextBox, Vec<String>)> {
        let item = self.displayed_rotated_text_box(owner)?;
        let story = self.rotated_story(self.version, owner)?;
        (item.story_paragraphs == Some(story.len())).then_some((item, story))
    }

    pub(super) fn rotated_draft_selection(
        &self, owner: BodyObjectAddress, range: (usize, usize),
    ) -> Option<(DocumentVersion, u32, DraftTextBoxSelection)> {
        let current = self.selected_text_box_for_edit().ok().filter(|current| current.owner == owner)?;
        let (item, story) = self.supported_rotated_story(owner)?;
        if story.len() != current.paragraph.checked_add(1)? || story.last() != Some(&current.original) {
            return None;
        }
        let paragraphs: Vec<&str> = story.iter().map(String::as_str).collect();
        let selection = DraftTextBoxSelection::capture_rotated(owner, item.rotation, &paragraphs, range)?;
        Some((self.version, self.page()?.index, selection))
    }

    pub(super) fn rotated_draft_range(&self, captured: &SelectedCaptionEdit) -> Option<(usize, usize)> {
        let (version, page, selection) = self.draft_text_box?;
        if !self.has_unsaved_changes() || captured.version != version || self.page()?.index != page
            || selection.owner() != captured.owner
        {
            return None;
        }
        let (item, story) = self.supported_rotated_story(captured.owner)?;
        if story.len() != captured.paragraph.checked_add(1)? || story.last() != Some(&captured.original) {
            return None;
        }
        let paragraphs: Vec<&str> = story.iter().map(String::as_str).collect();
        selection.restore_rotated(captured.owner, item.rotation, &paragraphs)
    }

    pub(super) fn holds_rotated_draft(&self, selection: DraftTextBoxSelection) -> bool {
        self.supported_rotated_story(selection.owner()).is_some_and(|(item, story)| {
            let paragraphs: Vec<&str> = story.iter().map(String::as_str).collect();
            selection.restore_rotated(selection.owner(), item.rotation, &paragraphs).is_some()
        })
    }

    /// Reselects a rotated box of a restored draft on the first recovered page that shows it,
    /// when its rotation and complete story still match. The document stays restored either way.
    pub(super) fn restore_rotated_draft(&mut self, version: DocumentVersion, selection: DraftTextBoxSelection) -> bool {
        let owner = selection.owner();
        if self.version != version {
            return false;
        }
        let Some(story) = self.rotated_story(version, owner) else { return false };
        let paragraphs: Vec<&str> = story.iter().map(String::as_str).collect();
        for index in self.draft_page_indexes(version) {
            let Some(page) = self.draft_page(version, index) else { return false };
            let item = {
                let mut matching = page.rotated_text_boxes.iter().filter(|item| item.owner == owner);
                match (matching.next(), matching.next()) {
                    (Some(item), None) => *item,
                    (None, _) => continue,
                    _ => return false,
                }
            };
            if item.story_paragraphs != Some(paragraphs.len())
                || selection.restore_rotated(owner, item.rotation, &paragraphs).is_none()
                || !self.show_draft_page(version, page, owner.anchor)
            {
                return false;
            }
            self.text_box_focus = Some((version, index, owner));
            self.draft_text_box = Some((version, index, selection));
            return true;
        }
        false
    }

    /// N014: the restored caret of a selected one-paragraph rotated box, as its owner and UTF-16
    /// offset. It is drawn on the box's page runs, which the editor paints unrotated like every
    /// page run, and it never enables text input: F2 and TSF stay with unrotated boxes.
    pub(crate) fn rotated_text_box_caret(&self) -> Option<(BodyObjectAddress, u32)> {
        let capture = self.selected_text_box_for_edit().ok()?;
        let story = self.displayed_rotated_text_box(capture.owner)?.story_runs.filter(|_| capture.paragraph == 0)?;
        let (anchor, focus) = self.draft_text_box_range(&capture)?;
        if anchor != focus {
            return None;
        }
        let acp = u32::try_from(capture.original.get(..focus)?.encode_utf16().count()).ok()?;
        crate::render::rectangle_story_caret_run(self.page()?, story, acp).map(|_| (capture.owner, acp))
    }

    /// The caret offset caret mode starts from or moves to on `owner`: the plain box's recorded
    /// caret or, for a rotated one-line box, its shown restored caret.
    pub(crate) fn text_box_caret_acp_for(&self, owner: BodyObjectAddress) -> Option<u32> {
        self.draft_text_box_caret_acp(owner)
            .or_else(|| self.rotated_text_box_caret().filter(|(current, _)| *current == owner).map(|(_, acp)| acp))
    }

    /// Whether `page` of `version` still shows the rotated one-line box `owner` with a caret
    /// run at `acp`, as caret-mode undo requires.
    pub(super) fn rotated_caret_survives(
        &self, page: &jueony_editor_native::DocumentPage, version: DocumentVersion, owner: BodyObjectAddress, acp: u32,
    ) -> bool {
        let mut matching = page.rotated_text_boxes.iter().filter(|item| item.owner == owner);
        let (Some(item), None) = (matching.next(), matching.next()) else { return false };
        item.story_paragraphs == Some(1)
            && item.story_runs.and_then(|runs| crate::render::rectangle_story_caret_run(page, runs, acp)).is_some()
            && self.editor.body_object_text(version, owner, BodyObjectStory::TextBox, 0)
                .is_ok_and(|text| super::text_box_caret_byte(text, acp).is_some())
    }

    /// Outline of the selected rotated box: its rotated frame's axis-aligned bounds.
    pub(crate) fn selected_rotated_text_box_bounds(&self) -> Option<PageRect> {
        let (version, page, owner) = self.text_box_focus?;
        (version == self.version && self.page()?.index == page)
            .then(|| self.displayed_rotated_text_box(owner)).flatten().map(|item| item.bounds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, DraftRecovery, DraftSnapshot};

    /// `object-stories.hwpx` with its text box rotated 15 degrees and `added` paragraphs. With
    /// `second_page` the box moves into a last paragraph that starts a new page.
    fn rotated_fixture(added: &[&str], second_page: bool) -> Vec<u8> {
        use std::io::{Cursor, Read, Write};
        let fixture = include_bytes!("../../tests/fixtures/object-stories.hwpx");
        let mut input = zip::ZipArchive::new(Cursor::new(fixture.as_slice())).unwrap();
        let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..input.len() {
            let mut entry = input.by_index(index).unwrap();
            if entry.name() == "Contents/section0.xml" {
                let mut xml = String::new();
                entry.read_to_string(&mut xml).unwrap();
                assert_eq!(xml.matches("<hp:rotationInfo angle=\"0\"").count(), 1);
                xml = xml.replace("<hp:rotationInfo angle=\"0\"", "<hp:rotationInfo angle=\"15\"");
                let end = {
                    let document = roxmltree::Document::parse(&xml).unwrap();
                    let drawing = document.descendants().find(|node| node.tag_name().name() == "drawText").unwrap();
                    drawing.descendants().find(|node| node.tag_name().name() == "p").unwrap().range().end
                };
                let paragraphs: String = added.iter().map(|text| format!(
                    r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>{text}</hp:t></hp:run></hp:p>"#,
                )).collect();
                xml.insert_str(end, &paragraphs);
                if second_page {
                    let start = xml.find("<hp:rect ").unwrap();
                    let end = xml[start..].find("</hp:rect>").unwrap() + start + "</hp:rect>".len();
                    let rect: String = xml.drain(start..end).collect();
                    let close = xml.rfind("</hs:sec>").unwrap();
                    xml.insert_str(close, &format!(
                        r#"<hp:p id="9" paraPrIDRef="0" styleIDRef="0" pageBreak="1" columnBreak="0" merged="0"><hp:run charPrIDRef="0">{rect}<hp:t>둘째 쪽</hp:t></hp:run></hp:p>"#,
                    ));
                }
                output.start_file(entry.name(), zip::write::SimpleFileOptions::default()).unwrap();
                output.write_all(xml.as_bytes()).unwrap();
            } else {
                output.raw_copy_file(entry).unwrap();
            }
        }
        output.finish().unwrap().into_inner()
    }

    #[test]
    fn rotated_text_box_selects_reads_and_restores_its_draft_in_both_formats() {
        for (added, last) in [(&[][..], "가😀다"), (&["나😀끝"][..], "나😀끝")] {
            let fixture = rotated_fixture(added, false);
            for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let scratch = tempfile::tempdir().unwrap();
                let source = scratch.path().join(format!("rotated.{extension}"));
                let drafts = scratch.path().join("drafts");
                std::fs::create_dir(&drafts).unwrap();
                let mut writer = jueony_editor_native::open();
                let seed = writer.open_document(&fixture).unwrap();
                let bytes = writer.encode_document(seed, format).unwrap();
                std::fs::write(&source, &bytes).unwrap();
                let mut preview = Preview::new().unwrap();
                preview.open_file(source.clone()).unwrap();
                let item = {
                    let page = preview.page().unwrap();
                    assert!(page.text_boxes.is_empty(), "{format:?}: the single-box rules never see rotated boxes");
                    let [item] = page.rotated_text_boxes.as_slice() else { panic!("{format:?}: one rotated box") };
                    *item
                };
                let paragraphs = added.len() + 1;
                assert_eq!(item.story_paragraphs, Some(paragraphs), "{format:?}");
                let center = (item.frame.x + item.frame.width / 2.0, item.frame.y + item.frame.height / 2.0);
                assert!(preview.begin_text_drag(center.0, center.1).is_some(), "{format:?}");
                assert_eq!(preview.selected_rotated_text_box_bounds(), Some(item.bounds));
                assert!(preview.visible_selected_text_box().is_none(), "{format:?}: no F2 caret on a rotated frame");
                let capture = preview.selected_text_box_for_edit().unwrap();
                assert_eq!((capture.owner(), capture.paragraph, capture.original.as_str()), (item.owner, added.len(), last));
                assert!(preview.saved_text_box_view_matches(&capture), "{format:?}");
                if paragraphs > 1 {
                    assert_eq!(preview.selected_text_box_paragraphs().map(|(_, text)| text).as_deref(),
                        Some(format!("가😀다\r\n{last}").as_str()));
                }
                let owner = capture.owner();
                let edited = format!("{last}!");
                assert_eq!(preview.apply_selected_text_box_text(capture, &edited), Ok(true), "{format:?}");
                let range = (0, last.len());
                preview.remember_draft_text_box(owner, range);
                let capture = preview.selected_text_box_for_edit().unwrap();
                assert_eq!(preview.draft_text_box_range(&capture), Some(range), "{format:?}");
                let snapshot = preview.recovery_snapshot(preview.version).unwrap();
                let recorded = snapshot.text_box_selection().expect("rotated draft selection");
                assert!(recorded.restore(owner, &edited).is_none() && recorded.restore_story(owner, &["가😀다", edited.as_str()]).is_none());
                let store = DraftRecovery::open(&drafts).unwrap();
                let id = store.publish(None, &snapshot).unwrap();
                let read = DraftRecovery::open(&drafts).unwrap().read(&id).unwrap().unwrap();
                let mut restored = Preview::new().unwrap();
                restored.restore_untitled(&read).unwrap();
                let capture = restored.selected_text_box_for_edit().unwrap();
                assert_eq!((capture.owner(), capture.original.as_str()), (owner, edited.as_str()), "{format:?}");
                assert_eq!(restored.draft_text_box_range(&capture), Some(range), "{format:?}");

                // The same range recorded with another rotation or as an unrotated digest is not applied.
                for forged in [
                    DraftTextBoxSelection::capture_rotated(owner, item.rotation + 1.0, &story_refs(added, &edited), range).unwrap(),
                    DraftTextBoxSelection::capture(owner, &edited, range).unwrap(),
                ] {
                    let forged = DraftSnapshot::capture(&restored.editor, restored.version, format).unwrap()
                        .with_text_box_selection(Some(forged));
                    let forged_id = store.publish(None, &forged).unwrap();
                    let mut rejected = Preview::new().unwrap();
                    rejected.restore_untitled(&store.read(&forged_id).unwrap().unwrap()).unwrap();
                    assert!(rejected.selected_text_box_for_edit().is_err(), "{format:?}");
                }
                assert_eq!(std::fs::read(&source).unwrap(), bytes, "{format:?}");
            }
        }
    }

    #[test]
    fn g091_rotated_text_box_draft_reopens_on_its_second_page_in_both_formats() {
        let fixture = rotated_fixture(&[], true);
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("rotated-second.{extension}"));
            let drafts = scratch.path().join("drafts");
            std::fs::create_dir(&drafts).unwrap();
            let mut writer = jueony_editor_native::open();
            let seed = writer.open_document(&fixture).unwrap();
            let bytes = writer.encode_document(seed, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(source.clone()).unwrap();
            assert!(preview.page().unwrap().rotated_text_boxes.is_empty(), "{format:?}: the box is on the next page");
            assert!(preview.browse_page(crate::page::PageDirection::Next).unwrap(), "{format:?}");
            let item = {
                let page = preview.page().unwrap();
                assert_eq!(page.index, 1, "{format:?}");
                let [item] = page.rotated_text_boxes.as_slice() else { panic!("{format:?}: one rotated box") };
                *item
            };
            let center = (item.frame.x + item.frame.width / 2.0, item.frame.y + item.frame.height / 2.0);
            assert!(preview.begin_text_drag(center.0, center.1).is_some(), "{format:?}");
            let capture = preview.selected_text_box_for_edit().unwrap();
            let owner = capture.owner();
            assert_eq!((owner, capture.original.as_str()), (item.owner, "가😀다"), "{format:?}");
            let edited = "가😀다!";
            assert_eq!(preview.apply_selected_text_box_text(capture, edited), Ok(true), "{format:?}");
            let range = (0, "가😀".len());
            preview.remember_draft_text_box(owner, range);
            let capture = preview.selected_text_box_for_edit().unwrap();
            assert_eq!(preview.draft_text_box_range(&capture), Some(range), "{format:?}");
            let snapshot = preview.recovery_snapshot(preview.version).unwrap();
            let recorded = snapshot.text_box_selection().expect("rotated draft selection on the second page");
            assert_eq!(recorded.restore_rotated(owner, item.rotation, &[edited]), Some(range), "{format:?}");

            let store = DraftRecovery::open(&drafts).unwrap();
            let id = store.publish(None, &snapshot).unwrap();
            let read = DraftRecovery::open(&drafts).unwrap().read(&id).unwrap().unwrap();
            let mut restored = Preview::new().unwrap();
            restored.restore_untitled(&read).unwrap();
            if restored.page().map(|page| page.index) != Some(1) {
                // Name the failing stage: where the restored copy paints the box, whether the
                // draft was taken, and where the anchor paragraph's start caret lies.
                let boxes: Vec<(u32, Option<usize>)> = (0..restored.page_count().unwrap_or(0)).map(|index| {
                    let count = super::super::document_page(&restored.editor, restored.version, index).ok()
                        .map(|page| page.rotated_text_boxes.iter().filter(|item| item.owner == owner).count());
                    (index, count)
                }).collect();
                let anchor_caret = restored.editor.caret_rect(
                    restored.version, jueony_editor_native::TextPosition { paragraph: owner.anchor, byte: 0 },
                ).ok().map(|rect| rect.page_index);
                panic!(
                    "{format:?}: reopened on page {:?}, not the box's page 1; snapshot {:?}, rotated boxes per page {boxes:?}, \
                     draft kept {}, text box focus {:?}, anchor start caret on page {anchor_caret:?}",
                    restored.page().map(|page| page.index), read.format(), restored.draft_text_box.is_some(),
                    restored.text_box_focus,
                );
            }
            let capture = restored.selected_text_box_for_edit().unwrap();
            assert_eq!((capture.owner(), capture.original.as_str()), (owner, edited), "{format:?}");
            assert_eq!(restored.draft_text_box_range(&capture), Some(range), "{format:?}");
            assert_eq!(restored.selected_rotated_text_box_bounds(), Some(item.bounds), "{format:?}");
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{format:?}");
        }
    }

    #[test]
    fn n014_rotated_one_line_box_shows_its_restored_caret_in_both_formats() {
        let fixture = rotated_fixture(&[], false);
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("rotated-caret.{extension}"));
            let drafts = scratch.path().join("drafts");
            std::fs::create_dir(&drafts).unwrap();
            let mut writer = jueony_editor_native::open();
            let seed = writer.open_document(&fixture).unwrap();
            std::fs::write(&source, writer.encode_document(seed, format).unwrap()).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(source.clone()).unwrap();
            let item = {
                let [item] = preview.page().unwrap().rotated_text_boxes.as_slice() else { panic!("{format:?}: one rotated box") };
                *item
            };
            assert!(item.story_runs.is_some(), "{format:?}: a one-line rotated box proves its runs");
            let center = (item.frame.x + item.frame.width / 2.0, item.frame.y + item.frame.height / 2.0);
            assert!(preview.begin_text_drag(center.0, center.1).is_some(), "{format:?}");
            assert_eq!(preview.rotated_text_box_caret(), None, "{format:?}: no caret before an edit range exists");
            let capture = preview.selected_text_box_for_edit().unwrap();
            let owner = capture.owner();
            let edited = "가😀다!";
            assert_eq!(preview.apply_selected_text_box_text(capture, edited), Ok(true), "{format:?}");
            let caret = "가😀".len();
            preview.remember_draft_text_box(owner, (caret, caret));
            let acp = "가😀".encode_utf16().count() as u32;
            assert_eq!(preview.rotated_text_box_caret(), Some((owner, acp)), "{format:?}");
            assert!(preview.visible_selected_text_box().is_none(), "{format:?}: still no F2 input on a rotated box");

            let snapshot = preview.recovery_snapshot(preview.version).unwrap();
            let store = DraftRecovery::open(&drafts).unwrap();
            let id = store.publish(None, &snapshot).unwrap();
            let mut restored = Preview::new().unwrap();
            restored.restore_untitled(&store.read(&id).unwrap().unwrap()).unwrap();
            assert_eq!(restored.rotated_text_box_caret(), Some((owner, acp)), "{format:?}: the caret returns with the draft");
            // A selection range is not a caret.
            preview.remember_draft_text_box(owner, (0, caret));
            assert_eq!(preview.rotated_text_box_caret(), None, "{format:?}");
        }
    }

    #[test]
    fn n014_rotated_one_line_box_takes_typing_at_its_restored_caret_in_both_formats() {
        let fixture = rotated_fixture(&[], false);
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("rotated-typing.{extension}"));
            let drafts = scratch.path().join("drafts");
            std::fs::create_dir(&drafts).unwrap();
            let mut writer = jueony_editor_native::open();
            let seed = writer.open_document(&fixture).unwrap();
            std::fs::write(&source, writer.encode_document(seed, format).unwrap()).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(source.clone()).unwrap();
            let item = {
                let [item] = preview.page().unwrap().rotated_text_boxes.as_slice() else { panic!("{format:?}: one rotated box") };
                *item
            };
            let center = (item.frame.x + item.frame.width / 2.0, item.frame.y + item.frame.height / 2.0);
            assert!(preview.begin_text_drag(center.0, center.1).is_some(), "{format:?}");
            let capture = preview.selected_text_box_for_edit().unwrap();
            let owner = capture.owner();
            assert_eq!(preview.apply_selected_text_box_text(capture, "가😀다!"), Ok(true), "{format:?}");
            let caret = "가😀".len();
            preview.remember_draft_text_box(owner, (caret, caret));
            let store = DraftRecovery::open(&drafts).unwrap();
            let id = store.publish(None, &preview.recovery_snapshot(preview.version).unwrap()).unwrap();
            let mut restored = Preview::new().unwrap();
            restored.restore_untitled(&store.read(&id).unwrap().unwrap()).unwrap();
            let acp = "가😀".encode_utf16().count() as u32;
            assert_eq!(restored.rotated_text_box_caret(), Some((owner, acp)), "{format:?}: the restored caret");
            assert_eq!(restored.text_box_caret_acp_for(owner), Some(acp), "{format:?}: caret mode starts there");

            // One typed character is one edit, and the shown caret follows it.
            let before = restored.version;
            assert_eq!(restored.insert_at_selected_text_box_caret(owner, acp, 'X'), Ok(true), "{format:?}");
            let applied = restored.version;
            assert_ne!(applied, before, "{format:?}");
            assert_eq!(restored.selected_text_box_for_edit().unwrap().original, "가😀X다!", "{format:?}");
            assert_eq!(restored.rotated_text_box_caret(), Some((owner, acp + 1)), "{format:?}");
            assert_eq!(restored.text_box_caret_acp_for(owner), Some(acp + 1), "{format:?}");
            assert!(restored.visible_selected_text_box().is_none(), "{format:?}: still no plain F2 box");

            // Caret-mode undo takes that one edit back and keeps the caret on the box.
            assert!(matches!(restored.undo_text_box_edit_at_caret(applied, owner, acp), Ok(Some(_))), "{format:?}");
            assert_eq!(restored.selected_text_box_for_edit().unwrap().original, "가😀다!", "{format:?}");
            assert_eq!(restored.rotated_text_box_caret(), Some((owner, acp)), "{format:?}");
        }
    }

    fn story_refs<'a>(added: &[&'a str], last: &'a str) -> Vec<&'a str> {
        let mut story = vec!["가😀다"];
        if !added.is_empty() {
            story.push(last);
        } else {
            story = vec![last];
        }
        story
    }
}
