//! G091: unsaved-restart recovery of the edit selection in the last paragraph of a
//! multi-paragraph direct Rectangle text box. One-paragraph boxes keep the original path.
use super::{Preview, SelectedCaptionEdit, validate_page};
use jueony_editor_native::{
    BodyObjectAddress, BodyObjectStory, DocumentError, DocumentPage, DocumentVersion, DraftTextBoxSelection,
    Jueony, PageTextBox, Paragraph, TextPosition,
};

/// Whether the engine marks the last of `paragraphs` paragraphs as the supported edit target.
fn story_item_supported(item: &PageTextBox, paragraphs: usize) -> bool {
    // Captioned boxes carry their own count; the plain flags stay unset for them.
    if paragraphs >= 2 && item.captioned_story_paragraphs == Some(paragraphs) {
        return true;
    }
    match paragraphs {
        2 => item.restorable_second_paragraph,
        3 => item.restorable_middle_paragraph,
        4..=DraftTextBoxSelection::MAX_STORY_PARAGRAPHS => item.restorable_plain_paragraph_count == Some(paragraphs),
        _ => false,
    }
}

/// Every paragraph of the text box story, or `None` beyond the supported paragraph count.
fn story_paragraphs(editor: &Jueony, version: DocumentVersion, owner: BodyObjectAddress) -> Option<Vec<String>> {
    let mut paragraphs = Vec::new();
    loop {
        match editor.body_object_text(version, owner, BodyObjectStory::TextBox, paragraphs.len()) {
            Ok(text) if paragraphs.len() < DraftTextBoxSelection::MAX_STORY_PARAGRAPHS => paragraphs.push(text.to_owned()),
            Ok(_) => return None,
            Err(DocumentError::InvalidRange) => break,
            Err(_) => return None,
        }
    }
    (paragraphs.len() >= 2).then_some(paragraphs)
}

fn restore_story(
    selection: DraftTextBoxSelection, owner: BodyObjectAddress, paragraphs: &[String],
) -> Option<(usize, usize)> {
    let story: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    selection.restore_story(owner, &story)
}

impl Preview {
    /// A story draft is kept for the first page, or for the second page of a two-page
    /// document whose first page does not show the same owner.
    fn supports_draft_story(&self, owner: BodyObjectAddress, paragraphs: usize) -> bool {
        self.page().is_some_and(|page| match page.index {
            0 => {
                let mut matching = page.text_boxes.iter().filter(|item| item.owner == owner);
                matches!((matching.next(), matching.next()), (Some(item), None) if story_item_supported(item, paragraphs))
            }
            1 => matches!(page.text_boxes.as_slice(), [item]
                if item.owner == owner && story_item_supported(item, paragraphs))
                && self.draft_story_second_page(owner, paragraphs).is_some(),
            _ => false,
        })
    }

    fn draft_story_second_page(
        &self, owner: BodyObjectAddress, paragraphs: usize,
    ) -> Option<(DocumentPage, TextPosition)> {
        let version = self.version;
        let mut layout = self.editor.page_layout(version, 0..2).ok()?;
        if layout.total_pages != 2 || layout.pages.len() != 2 {
            return None;
        }
        let first = layout.pages.remove(0);
        if first.index != 0 || first.text_boxes.iter().any(|item| item.owner == owner) {
            return None;
        }
        let second = validate_page(layout, 1).ok()?;
        if !matches!(second.text_boxes.as_slice(), [item]
            if item.owner == owner && story_item_supported(item, paragraphs))
        {
            return None;
        }
        let following = Paragraph { index: owner.anchor.index.checked_add(1)?, ..owner.anchor };
        let caret = [owner.anchor, following].into_iter()
            .map(|paragraph| TextPosition { paragraph, byte: 0 })
            .find(|&at| self.editor.caret_rect(version, at).is_ok_and(|rect| rect.page_index == second.index))?;
        Some((second, caret))
    }

    /// The range to remember after an edit of the selected box's last paragraph.
    pub(super) fn story_draft_selection(
        &self, owner: BodyObjectAddress, range: (usize, usize),
    ) -> Option<(DocumentVersion, u32, DraftTextBoxSelection)> {
        let current = self.selected_text_box_for_edit().ok()
            .filter(|current| current.owner == owner && current.paragraph > 0)?;
        let count = current.paragraph.checked_add(1)?;
        if !self.supports_draft_story(owner, count) && !self.supports_later_story(owner, count) {
            return None;
        }
        let paragraphs = story_paragraphs(&self.editor, self.version, owner)?;
        if paragraphs.len() != count || paragraphs.last() != Some(&current.original) {
            return None;
        }
        let story: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
        let selection = DraftTextBoxSelection::capture_story(owner, &story, range)?;
        Some((self.version, self.page()?.index, selection))
    }

    /// The remembered range when the draft still describes the displayed story.
    pub(super) fn story_draft_range(&self, captured: &SelectedCaptionEdit) -> Option<(usize, usize)> {
        let (version, page, selection) = self.draft_text_box?;
        if !self.has_unsaved_changes() || captured.version != version || self.page()?.index != page
            || captured.paragraph == 0 || selection.owner() != captured.owner
            || !(self.supports_draft_story(captured.owner, captured.paragraph.checked_add(1)?)
                || self.supports_later_story(captured.owner, captured.paragraph.checked_add(1)?))
        {
            return None;
        }
        let paragraphs = story_paragraphs(&self.editor, version, captured.owner)?;
        if paragraphs.len() != captured.paragraph + 1 || paragraphs.last() != Some(&captured.original) {
            return None;
        }
        restore_story(selection, captured.owner, &paragraphs)
    }

    /// Whether a recovery snapshot may carry `selection` for the displayed story.
    pub(super) fn holds_story_draft(&self, selection: DraftTextBoxSelection) -> bool {
        let owner = selection.owner();
        story_paragraphs(&self.editor, self.version, owner).is_some_and(|paragraphs| {
            self.supports_draft_story(owner, paragraphs.len())
                && restore_story(selection, owner, &paragraphs).is_some()
        })
    }

    /// Reselects the text box of a restored draft when owner, page and the complete
    /// story still match the recorded selection. The document stays restored either way.
    pub(super) fn restore_story_draft(&mut self, version: DocumentVersion, selection: DraftTextBoxSelection) -> bool {
        let owner = selection.owner();
        if self.version != version {
            return false;
        }
        let Some(paragraphs) = story_paragraphs(&self.editor, version, owner) else { return false };
        if restore_story(selection, owner, &paragraphs).is_none() {
            return false;
        }
        let count = paragraphs.len();
        if self.page().is_some_and(|page| page.index == 0) && self.supports_draft_story(owner, count) {
            self.text_box_focus = Some((version, 0, owner));
            self.draft_text_box = Some((version, 0, selection));
            return true;
        }
        let Some((page, caret)) = self.draft_story_second_page(owner, count) else { return false };
        if self.set_pointer_selection(caret, caret).is_none() {
            return false;
        }
        let index = page.index;
        self.page = Some(page);
        self.text_box_focus = Some((version, index, owner));
        self.draft_text_box = Some((version, index, selection));
        true
    }

    /// On the third page and later a story selection is published only as v4 page evidence,
    /// for a page that shows exactly this one direct text box.
    fn supports_later_story(&self, owner: BodyObjectAddress, paragraphs: usize) -> bool {
        self.page().is_some_and(|page| page.index >= 2 && matches!(page.text_boxes.as_slice(), [item]
            if item.owner == owner && story_item_supported(item, paragraphs)))
    }

    /// Whether `selection` describes the displayed later-page story, so the snapshot may
    /// prepare it as captured-page evidence.
    pub(super) fn holds_later_story(&self, current: &SelectedCaptionEdit, selection: DraftTextBoxSelection) -> bool {
        current.paragraph > 0 && selection.owner() == current.owner
            && current.paragraph.checked_add(1).is_some_and(|count| self.supports_later_story(current.owner, count))
            && story_paragraphs(&self.editor, self.version, current.owner).is_some_and(|paragraphs| {
                paragraphs.len() == current.paragraph + 1 && paragraphs.last() == Some(&current.original)
                    && restore_story(selection, current.owner, &paragraphs).is_some()
            })
    }

    /// The restored page and body caret for a v4 story selection on its captured page.
    pub(super) fn later_story_target(
        editor: &Jueony, version: DocumentVersion, page: u32, selection: DraftTextBoxSelection,
    ) -> Option<(DocumentPage, TextPosition)> {
        let owner = selection.owner();
        let paragraphs = story_paragraphs(editor, version, owner)?;
        let layout = super::document_page(editor, version, page).ok()?;
        if page < 2 || !matches!(layout.text_boxes.as_slice(), [item]
            if item.owner == owner && story_item_supported(item, paragraphs.len()))
            || restore_story(selection, owner, &paragraphs).is_none()
        {
            return None;
        }
        let following = Paragraph { index: owner.anchor.index.checked_add(1)?, ..owner.anchor };
        let caret = [owner.anchor, following].into_iter().map(|paragraph| TextPosition { paragraph, byte: 0 })
            .find(|&at| editor.caret_rect(version, at).is_ok_and(|rect| rect.page_index == page))?;
        Some((layout, caret))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, DraftRecovery, DraftSnapshot};

    fn plain_runs(text: &str) -> String {
        format!(r#"<hp:run charPrIDRef="0"><hp:t>{text}</hp:t></hp:run>"#)
    }

    fn two_paragraph_fixture(second: &str) -> Vec<u8> {
        story_fixture(&[plain_runs(second)])
    }

    /// The story of [`story_fixture`] in a text box that also has a bottom caption.
    fn captioned_story_fixture(added: &[String]) -> Vec<u8> {
        use std::io::{Cursor, Read, Write};
        let source = story_fixture(added);
        let mut input = zip::ZipArchive::new(Cursor::new(source.as_slice())).unwrap();
        let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..input.len() {
            let mut entry = input.by_index(index).unwrap();
            if entry.name() == "Contents/section0.xml" {
                let mut xml = String::new();
                entry.read_to_string(&mut xml).unwrap();
                let at = {
                    let document = roxmltree::Document::parse(&xml).unwrap();
                    let drawing = document.descendants().find(|node| node.tag_name().name() == "drawText").unwrap();
                    let rectangle = drawing.parent().filter(|node| node.tag_name().name() == "rect").unwrap();
                    rectangle.children().find(|node| node.tag_name().name() == "shapeComment").unwrap().range().start
                };
                xml.insert_str(at, r#"<hp:caption side="BOTTOM" fullSz="0" width="9000" gap="850" lastWidth="9000"><hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="TOP" linkListIDRef="0" linkListNextIDRef="0" textWidth="0" textHeight="0" hasTextRef="0" hasNumRef="0"><hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>글상자 캡션</hp:t></hp:run></hp:p></hp:subList></hp:caption>"#);
                output.start_file(entry.name(), zip::write::SimpleFileOptions::default()).unwrap();
                output.write_all(xml.as_bytes()).unwrap();
            } else {
                output.raw_copy_file(entry).unwrap();
            }
        }
        output.finish().unwrap().into_inner()
    }

    #[test]
    fn captioned_two_paragraph_text_box_view_and_draft_restore_in_both_formats() {
        let fixture = captioned_story_fixture(&[plain_runs("나😀끝")]);
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("captioned.{extension}"));
            let drafts = scratch.path().join("drafts");
            std::fs::create_dir(&drafts).unwrap();
            let mut writer = jueony_editor_native::open();
            let seed = writer.open_document(&fixture).unwrap();
            let bytes = writer.encode_document(seed, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(source.clone()).unwrap();
            let item = {
                let [item] = preview.page().unwrap().text_boxes.as_slice() else { panic!("{format:?}: one text box") };
                *item
            };
            assert_eq!(item.captioned_story_paragraphs, Some(2), "{format:?} {item:?}");
            assert!(!item.restorable_second_paragraph, "{format:?}");
            let center = (item.bounds.x + item.bounds.width / 2.0, item.bounds.y + item.bounds.height / 4.0);
            assert!(preview.begin_text_drag(center.0, center.1).is_some(), "{format:?}");
            let capture = preview.selected_text_box_for_edit().unwrap();
            assert_eq!((capture.paragraph, capture.original.as_str()), (1, "나😀끝"), "{format:?}");
            assert!(preview.saved_text_box_view_matches(&capture), "{format:?}");
            assert_eq!(preview.selected_text_box_paragraphs().map(|(_, text)| text).as_deref(), Some("가😀다\r\n나😀끝"));
            let owner = capture.owner();

            assert_eq!(preview.apply_selected_text_box_text(capture, "나😀끝!"), Ok(true), "{format:?}");
            let range = (0, "나😀".len());
            preview.remember_draft_text_box(owner, range);
            let snapshot = preview.recovery_snapshot(preview.version).unwrap();
            assert_eq!(snapshot.text_box_selection().and_then(|selection| selection.restore_story(owner, &["가😀다", "나😀끝!"])),
                Some(range), "{format:?}");
            let store = DraftRecovery::open(&drafts).unwrap();
            let id = store.publish(None, &snapshot).unwrap();
            let mut restored = Preview::new().unwrap();
            restored.restore_untitled(&DraftRecovery::open(&drafts).unwrap().read(&id).unwrap().unwrap()).unwrap();
            let capture = restored.selected_text_box_for_edit().unwrap();
            assert_eq!((capture.owner(), capture.original.as_str()), (owner, "나😀끝!"), "{format:?}");
            assert_eq!(restored.draft_text_box_range(&capture), Some(range), "{format:?}");
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{format:?}");
        }
    }

    #[test]
    fn captioned_one_paragraph_text_box_keeps_its_edit_selection_and_draft_without_f2_in_both_formats() {
        let fixture = captioned_story_fixture(&[]);
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("captioned-one.{extension}"));
            let drafts = scratch.path().join("drafts");
            std::fs::create_dir(&drafts).unwrap();
            let mut writer = jueony_editor_native::open();
            let seed = writer.open_document(&fixture).unwrap();
            let bytes = writer.encode_document(seed, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(source.clone()).unwrap();
            let item = {
                let [item] = preview.page().unwrap().text_boxes.as_slice() else { panic!("{format:?}: one text box") };
                *item
            };
            assert_eq!(item.captioned_story_paragraphs, Some(1), "{format:?} {item:?}");
            assert!(!item.restorable_selection, "{format:?}: the plain one-paragraph flags stay unset");
            let center = (item.bounds.x + item.bounds.width / 2.0, item.bounds.y + item.bounds.height / 4.0);
            assert!(preview.begin_text_drag(center.0, center.1).is_some(), "{format:?}");
            let capture = preview.selected_text_box_for_edit().unwrap();
            assert_eq!((capture.paragraph, capture.original.as_str()), (0, "가😀다"), "{format:?}");
            assert!(preview.saved_text_box_view_matches(&capture), "{format:?}");
            assert!(!preview.text_box_view_matches(&capture), "{format:?}: not the plain view path");
            assert!(preview.visible_selected_text_box().is_none(), "{format:?}: no F2 caret");
            assert!(preview.selected_text_box_paragraphs().is_none(), "{format:?}: no story view for one paragraph");
            let owner = capture.owner();

            assert_eq!(preview.apply_selected_text_box_text(capture, "가😀다!"), Ok(true), "{format:?}");
            let range = (0, "가😀".len());
            preview.remember_draft_text_box(owner, range);
            let current = preview.selected_text_box_for_edit().unwrap();
            assert_eq!(preview.draft_text_box_range(&current), Some(range), "{format:?}");
            let snapshot = preview.recovery_snapshot(preview.version).unwrap();
            assert_eq!(snapshot.text_box_selection().and_then(|selection| selection.restore(owner, "가😀다!")),
                Some(range), "{format:?}");
            let store = DraftRecovery::open(&drafts).unwrap();
            let id = store.publish(None, &snapshot).unwrap();
            let mut restored = Preview::new().unwrap();
            restored.restore_untitled(&DraftRecovery::open(&drafts).unwrap().read(&id).unwrap().unwrap()).unwrap();
            let capture = restored.selected_text_box_for_edit().unwrap();
            assert_eq!((capture.owner(), capture.original.as_str()), (owner, "가😀다!"), "{format:?}");
            assert_eq!(restored.draft_text_box_range(&capture), Some(range), "{format:?}");
            assert!(restored.visible_selected_text_box().is_none(), "{format:?}: still no F2 caret after recovery");
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{format:?}");
        }
    }

    /// `object-stories.hwpx` holds one direct text box with the paragraph "가😀다".
    /// Each entry of `added` is the run markup of one more paragraph in that box.
    fn story_fixture(added: &[String]) -> Vec<u8> {
        use std::io::{Cursor, Read, Write};
        let added: String = added.iter().map(|runs| {
            format!(r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0">{runs}</hp:p>"#)
        }).collect();
        let fixture = include_bytes!("../../tests/fixtures/object-stories.hwpx");
        let mut input = zip::ZipArchive::new(Cursor::new(fixture.as_slice())).unwrap();
        let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let mut rewritten = false;
        for index in 0..input.len() {
            let mut entry = input.by_index(index).unwrap();
            if entry.name() == "Contents/section0.xml" {
                let mut xml = String::new();
                entry.read_to_string(&mut xml).unwrap();
                let end = {
                    let document = roxmltree::Document::parse(&xml).unwrap();
                    let drawing = document.descendants().find(|node| node.tag_name().name() == "drawText").unwrap();
                    drawing.descendants().find(|node| node.tag_name().name() == "p").unwrap().range().end
                };
                xml.insert_str(end, &added);
                output.start_file(entry.name(), zip::write::SimpleFileOptions::default()).unwrap();
                output.write_all(xml.as_bytes()).unwrap();
                rewritten = true;
            } else {
                output.raw_copy_file(entry).unwrap();
            }
        }
        assert!(rewritten);
        output.finish().unwrap().into_inner()
    }

    #[test]
    fn n014_story_view_covers_mixed_middle_runs_and_up_to_sixteen_paragraphs_in_both_formats() {
        use jueony_editor_native::view_preferences::text_box_view::TextBoxView;
        let mixed = r#"<hp:run charPrIDRef="0"><hp:t>나</hp:t></hp:run><hp:run charPrIDRef="5"><hp:t>😀끝</hp:t></hp:run>"#;
        let plain = |count: usize| (0..count).map(|index| plain_runs(&format!("문단{index}"))).collect::<Vec<_>>();
        let with = |mut added: Vec<String>, at: usize, runs: &str| {
            added[at] = runs.to_owned();
            added
        };
        // Each case lists the paragraphs after "가😀다" and the paragraph count the engine must report.
        let cases = [
            ("four plain", plain(3), Some(4)),
            ("five with mixed second", with(plain(4), 0, mixed), Some(5)),
            ("eight with mixed seventh", with(plain(7), 5, mixed), Some(8)),
            ("nine plain", plain(8), Some(9)),
            ("sixteen with mixed fourth", with(plain(15), 2, mixed), Some(16)),
            ("seventeen plain", plain(16), None),
            ("five with mixed last", with(plain(4), 3, mixed), None),
            ("five with empty last", with(plain(4), 3, &plain_runs("")), None),
        ];
        for (name, added, expected) in cases {
            let fixture = story_fixture(&added);
            for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let scratch = tempfile::tempdir().unwrap();
                let source = scratch.path().join(format!("story.{extension}"));
                let mut writer = jueony_editor_native::open();
                let seed = writer.open_document(&fixture).unwrap();
                let bytes = writer.encode_document(seed, format).unwrap();
                std::fs::write(&source, &bytes).unwrap();
                let mut preview = Preview::new().unwrap();
                preview.open_file(source.clone()).unwrap();
                let item = {
                    let [item] = preview.page().unwrap().text_boxes.as_slice() else { panic!("{name}: one direct text box") };
                    *item
                };
                assert_eq!(item.restorable_plain_paragraph_count, expected, "{name} {format:?}");
                assert!(!item.restorable_selection && !item.restorable_second_paragraph
                    && !item.restorable_middle_paragraph, "{name} {format:?}");
                let center = (item.bounds.x + item.bounds.width / 2.0, item.bounds.y + item.bounds.height / 2.0);
                assert!(preview.begin_text_drag(center.0, center.1).is_some(), "{name} {format:?}");
                let capture = preview.selected_text_box_for_edit().unwrap();
                assert_eq!(capture.paragraph, added.len(), "{name} {format:?}");
                assert_eq!(preview.saved_text_box_view_matches(&capture), expected.is_some(), "{name} {format:?}");
                let view = preview.selected_text_box_paragraphs();
                assert_eq!(view.is_some(), expected.is_some(), "{name} {format:?}");
                if let Some((_, text)) = view {
                    assert_eq!(text.split("\r\n").count(), added.len() + 1, "{name} {format:?}");
                    assert!(text.starts_with("가😀다\r\n"), "{name} {format:?}");
                    let reverse = (text.len(), "가😀".len());
                    assert!(TextBoxView::story_range_is_valid(&text, reverse), "{name} {format:?}");
                }
                assert!(!preview.has_unsaved_changes(), "{name} {format:?}");
                assert_eq!(std::fs::read(&source).unwrap(), bytes, "{name} {format:?}");
            }
        }
    }

    #[test]
    fn g091_story_draft_restores_last_paragraph_selection_in_both_formats() {
        let fixture = two_paragraph_fixture("나😀끝");
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("story.{extension}"));
            let drafts = scratch.path().join("drafts");
            std::fs::create_dir(&drafts).unwrap();
            let mut writer = jueony_editor_native::open();
            let seed = writer.open_document(&fixture).unwrap();
            let bytes = writer.encode_document(seed, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();

            let mut preview = Preview::new().unwrap();
            preview.open_file(source.clone()).unwrap();
            let item = {
                let [item] = preview.page().unwrap().text_boxes.as_slice() else { panic!("one direct text box") };
                *item
            };
            assert!(item.restorable_second_paragraph && !item.restorable_selection, "{format:?} {item:?}");
            let center = (item.bounds.x + item.bounds.width / 2.0, item.bounds.y + item.bounds.height / 2.0);
            assert!(preview.begin_text_drag(center.0, center.1).is_some(), "{format:?}");
            let capture = preview.selected_text_box_for_edit().unwrap();
            assert_eq!((capture.paragraph, capture.original.as_str()), (1, "나😀끝"), "{format:?}");
            let owner = capture.owner();
            assert_eq!(owner, item.owner);
            // A clean document has no draft range, and remembering one needs unsaved changes.
            assert_eq!(preview.draft_text_box_range(&capture), None);
            assert_eq!(preview.apply_selected_text_box_text(capture, "나😀끝!"), Ok(true), "{format:?}");
            let range = ("나😀".len(), 0);
            preview.remember_draft_text_box(owner, range);
            let capture = preview.selected_text_box_for_edit().unwrap();
            assert_eq!(preview.draft_text_box_range(&capture), Some(range), "{format:?}");
            let snapshot = preview.recovery_snapshot(preview.version).unwrap();
            let recorded = snapshot.text_box_selection().unwrap();
            assert_eq!(recorded.restore_story(owner, &["가😀다", "나😀끝!"]), Some(range), "{format:?}");
            assert_eq!(recorded.restore(owner, "나😀끝!"), None, "{format:?}");
            let store = DraftRecovery::open(&drafts).unwrap();
            let id = store.publish(None, &snapshot).unwrap();
            drop(store);
            drop(preview);

            // A new store handle and a new view stand in for the restarted process.
            let store = DraftRecovery::open(&drafts).unwrap();
            let read = store.read(&id).unwrap().unwrap();
            assert!(read.has_verified_integrity_envelope(), "{format:?}");
            let mut restored = Preview::new().unwrap();
            restored.restore_untitled(&read).unwrap();
            assert!(restored.has_unsaved_changes() && restored.file_path().is_none(), "{format:?}");
            let capture = restored.selected_text_box_for_edit().unwrap();
            assert_eq!((capture.owner(), capture.paragraph, capture.original.as_str()), (owner, 1, "나😀끝!"), "{format:?}");
            assert_eq!(restored.draft_text_box_range(&capture), Some(range), "{format:?}");
            // The restored draft keeps publishing the same verified selection.
            assert_eq!(restored.recovery_snapshot(restored.version).unwrap().text_box_selection(), Some(recorded));

            // A record for another story, another owner or the one-paragraph digest restores
            // the document without selecting the box.
            let other_owner = BodyObjectAddress { control: owner.control + 1, ..owner };
            for forged in [
                DraftTextBoxSelection::capture_story(owner, &["가😀다", "나😀끝"], range).unwrap(),
                DraftTextBoxSelection::capture_story(owner, &["가😀나", "나😀끝!"], range).unwrap(),
                DraftTextBoxSelection::capture_story(other_owner, &["가😀다", "나😀끝!"], range).unwrap(),
                DraftTextBoxSelection::capture(owner, "나😀끝!", range).unwrap(),
            ] {
                let forged_snapshot = DraftSnapshot::capture(&restored.editor, restored.version, format).unwrap()
                    .with_text_box_selection(Some(forged));
                let forged_id = store.publish(None, &forged_snapshot).unwrap();
                let forged_read = store.read(&forged_id).unwrap().unwrap();
                assert!(forged_read.has_verified_integrity_envelope(), "{format:?}");
                let mut rejected = Preview::new().unwrap();
                rejected.restore_untitled(&forged_read).unwrap();
                assert!(rejected.selected_text_box_for_edit().is_err(), "{format:?} {forged:?}");
                assert!(rejected.recovery_snapshot(rejected.version).unwrap().text_box_selection().is_none());
                assert_eq!(rejected.editor.body_object_text(rejected.version, owner, BodyObjectStory::TextBox, 1),
                    Ok("나😀끝!"), "{format:?}");
            }
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{format:?}");
        }
    }

    /// 12-19: a text box of two or three paragraphs whose paragraphs hold a 숨은 설명 is still the
    /// box whose last paragraph takes typing, as Hangul 2024 types in a box holding a comment
    /// (12-18): text typed where the comment sits goes after it, and the comments keep their places.
    #[test]
    fn a_text_box_of_several_paragraphs_holding_comments_takes_typing_in_its_last() {
        use jueony_editor_native::{CommentParagraph, StoryParagraph};
        for added in [vec![plain_runs("나끝")], vec![plain_runs("가운데"), plain_runs("나끝")]] {
            let fixture = story_fixture(&added);
            let mut preview = Preview::new().unwrap();
            let version = preview.editor.open_document(&fixture).unwrap();
            preview.refresh_story_page(version);
            let owner = {
                let [item] = preview.page().unwrap().text_boxes.as_slice() else { panic!("one direct text box") };
                item.owner
            };
            let last = added.len();
            let places = [(0, "가".len()), (last, "나".len())];
            for (paragraph, byte) in places {
                let place = CommentParagraph::Story(StoryParagraph::TextBox { owner, paragraph });
                let (version, _) = preview.editor.insert_hidden_comment_in(preview.version, &place, byte).unwrap();
                preview.refresh_story_page(version);
            }
            let item = {
                let [item] = preview.page().unwrap().text_boxes.as_slice() else { panic!("one direct text box") };
                *item
            };
            assert!(if last == 1 { item.restorable_second_paragraph } else { item.restorable_middle_paragraph }, "{last}: {item:?}");
            let center = (item.bounds.x + item.bounds.width / 2.0, item.bounds.y + item.bounds.height / 2.0);
            assert!(preview.begin_text_drag(center.0, center.1).is_some(), "{last}");
            let capture = preview.selected_text_box_for_edit().unwrap();
            assert_eq!((capture.paragraph, capture.original.as_str()), (last, "나끝"), "{last}");
            assert!(preview.selected_text_box_paragraphs().is_some(), "{last}: the box of its paragraphs opens");
            assert_eq!(preview.apply_selected_text_box_text(capture, "나X끝"), Ok(true), "{last}");
            assert_eq!(preview.editor.body_object_text(preview.version, owner, BodyObjectStory::TextBox, last), Ok("나X끝"), "{last}");
            for (paragraph, byte) in places {
                let place = CommentParagraph::Story(StoryParagraph::TextBox { owner, paragraph });
                let found = preview.editor.hidden_comments_in(preview.version, &place).unwrap();
                assert_eq!(found.iter().map(|(at, _)| *at).collect::<Vec<_>>(), [byte], "{last} {paragraph}: X after the comment");
            }
        }
    }
}
