//! N014·G091: nested group line edits, and the unsaved-restart recovery of the group child
//! last edited through the direct, nested or deep group line edit.
use super::Preview;
use jueony_editor_native::{
    BodyObjectAddress, DeepGroupTextHit, DirectGroupTextHit, DocumentError, DocumentVersion, DraftTextBoxSelection,
    GroupTextHit, NestedGroupTextHit, PageRect,
};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum GroupDraftChild {
    Direct(DirectGroupTextHit),
    Nested(NestedGroupTextHit),
    /// Three or more group levels below the root group.
    Deep(DeepGroupTextHit),
}

impl GroupDraftChild {
    fn group(&self) -> BodyObjectAddress {
        match self {
            Self::Direct(hit) => hit.group,
            Self::Nested(hit) => hit.group,
            Self::Deep(hit) => hit.group,
        }
    }

    fn path(&self) -> Vec<usize> {
        match self {
            Self::Direct(hit) => vec![hit.child],
            Self::Nested(hit) => hit.children.to_vec(),
            Self::Deep(hit) => hit.path.clone(),
        }
    }

    fn bounds(&self) -> PageRect {
        match self {
            Self::Direct(hit) => hit.bounds,
            Self::Nested(hit) => hit.bounds,
            Self::Deep(hit) => hit.bounds,
        }
    }
}

/// The group child edited last in this document revision, with the point that hits it.
#[derive(Clone, Debug)]
pub(super) struct GroupDraft {
    version: DocumentVersion,
    page: u32,
    point: (f64, f64),
    child: GroupDraftChild,
    selection: DraftTextBoxSelection,
}

impl Preview {
    pub(crate) fn replace_nested_group_text_line(
        &mut self, point: (f64, f64), hit: &NestedGroupTextHit, original: &str, replacement: &str, preflight: bool,
    ) -> Result<bool, DocumentError> {
        if self.content_read_only() || self.page().map(|page| page.index) != Some(0) {
            return Err(DocumentError::Unsupported);
        }
        let (updated, changed) = self.editor.replace_nested_group_text_line(
            self.version, point, hit, original, replacement, preflight,
        )?;
        if updated != self.version {
            self.refresh_story_page(updated);
        }
        if changed && !preflight {
            self.remember_group_draft(point, GroupDraftChild::Nested(hit.clone()), replacement);
        }
        Ok(changed)
    }

    /// The text the displayed page shows for `child` at `point`, when it still hits the same child.
    fn group_child_text(&self, point: (f64, f64), child: &GroupDraftChild) -> Option<String> {
        match child {
            GroupDraftChild::Direct(expected) => self.direct_group_text_view(point.0, point.1)
                .filter(|(hit, _)| hit == expected).map(|(_, text)| text),
            GroupDraftChild::Nested(expected) => self.nested_group_text_view(point.0, point.1)
                .filter(|(hit, _)| hit == expected).map(|(_, text)| text),
            GroupDraftChild::Deep(expected) => self.deep_group_text_view(point.0, point.1)
                .filter(|(hit, _)| hit == expected).map(|(_, text)| text),
        }
    }

    /// Records the edited child with a caret after its new line; the line edit keeps the same run.
    pub(super) fn remember_group_draft(&mut self, point: (f64, f64), child: GroupDraftChild, line: &str) {
        let Some(page) = self.page().map(|page| page.index) else { return };
        self.group_draft = self.group_child_text(point, &child).filter(|text| text == line)
            .and_then(|text| DraftTextBoxSelection::capture_group(child.group(), &child.path(), &text, (text.len(), text.len())))
            .map(|selection| GroupDraft { version: self.version, page, point, child, selection });
    }

    /// The group child selection a recovery snapshot of `version` may carry.
    pub(super) fn group_draft_selection(&self, version: DocumentVersion) -> Option<DraftTextBoxSelection> {
        let draft = self.group_draft.as_ref()?;
        if draft.version != version || self.version != version || !self.has_unsaved_changes()
            || self.page()?.index != draft.page
        {
            return None;
        }
        let text = self.group_child_text(draft.point, &draft.child)?;
        draft.selection.restore_group(draft.child.group(), &draft.child.path(), &text).map(|_| draft.selection)
    }

    /// Finds the recorded group child among the visible group runs of the restored first page.
    pub(super) fn restore_group_draft(&mut self, version: DocumentVersion, selection: DraftTextBoxSelection) -> bool {
        let Some(page) = self.page().filter(|page| page.index == 0 && self.version == version) else { return false };
        let points: Vec<(f64, f64)> = page.text.iter()
            .map(|run| (run.bounds.x + run.bounds.width / 2.0, run.bounds.y + run.bounds.height / 2.0)).collect();
        let found = points.into_iter().find_map(|point| {
            let child = match self.group_text_hit(point.0, point.1) {
                Some(GroupTextHit::Direct(hit)) => GroupDraftChild::Direct(hit),
                Some(GroupTextHit::Nested(hit)) => GroupDraftChild::Nested(hit),
                None => GroupDraftChild::Deep(self.deep_group_text_view(point.0, point.1)?.0),
            };
            if child.group() != selection.owner() {
                return None;
            }
            let text = self.group_child_text(point, &child)?;
            selection.restore_group(child.group(), &child.path(), &text).map(|_| (point, child))
        });
        let Some((point, child)) = found else { return false };
        self.restored_group_child = Some((version, 0, child.bounds()));
        // A deep line is selected in the preview itself, so it comes back selected and its
        // line edit opens at the recorded caret.
        if let GroupDraftChild::Deep(hit) = &child {
            self.deep_group_focus = Some((version, 0, point, hit.clone()));
        }
        self.group_draft = Some(GroupDraft { version, page: 0, point, child, selection });
        true
    }

    /// N014·G091: replaces the line of a text box three or more group levels deep and records
    /// the edited child for unsaved-restart recovery.
    pub(crate) fn replace_deep_group_text_line(
        &mut self, point: (f64, f64), hit: &DeepGroupTextHit, original: &str, replacement: &str, preflight: bool,
    ) -> Result<bool, DocumentError> {
        if self.content_read_only() || self.page().map(|page| page.index) != Some(0) {
            return Err(DocumentError::Unsupported);
        }
        let (updated, changed) = self.editor.replace_deep_group_text_line(
            self.version, point, hit, original, replacement, preflight,
        )?;
        if updated != self.version {
            self.refresh_story_page(updated);
        }
        if changed && !preflight {
            self.remember_group_draft(point, GroupDraftChild::Deep(hit.clone()), replacement);
            // The click point still names the edited line, so the deep selection stays.
            self.deep_group_focus = self.deep_group_text_view(point.0, point.1)
                .filter(|(current, _)| current == hit)
                .and_then(|(current, _)| Some((self.version, self.page()?.index, point, current)));
        }
        Ok(changed)
    }

    /// The recorded range for the line edit of the deep group line `hit` while it shows `text`.
    pub(crate) fn deep_group_draft_range(&self, hit: &DeepGroupTextHit, text: &str) -> Option<(usize, usize)> {
        let child = GroupDraftChild::Deep(hit.clone());
        let draft = self.group_draft.as_ref().filter(|draft| draft.child == child)?;
        draft.selection.restore_group(child.group(), &child.path(), text)
    }

    /// The recorded range for the line edit of the group child at `hit` while it shows `text`.
    /// It is offered whenever that child is edited again, also after a recovered draft is saved.
    pub(crate) fn group_draft_range(&self, hit: &GroupTextHit, text: &str) -> Option<(usize, usize)> {
        let child = match hit {
            GroupTextHit::Direct(hit) => GroupDraftChild::Direct(hit.clone()),
            GroupTextHit::Nested(hit) => GroupDraftChild::Nested(hit.clone()),
        };
        // The digest binds the group, child path and line, so a save that only renews the
        // document revision keeps the range.
        let draft = self.group_draft.as_ref().filter(|draft| draft.child == child)?;
        draft.selection.restore_group(child.group(), &child.path(), text)
    }

    /// Moves the recorded caret of the child edited last to `range` in its new line.
    pub(crate) fn set_group_draft_range(&mut self, range: (usize, usize)) {
        let Some(draft) = self.group_draft.clone().filter(|draft| draft.version == self.version) else { return };
        let Some(text) = self.group_child_text(draft.point, &draft.child) else { return };
        if let Some(selection) = DraftTextBoxSelection::capture_group(draft.child.group(), &draft.child.path(), &text, range) {
            self.group_draft = Some(GroupDraft { selection, ..draft });
        }
    }

    /// Outline of the restored group child until another object or the body is clicked.
    pub(crate) fn restored_group_child_bounds(&self) -> Option<PageRect> {
        let (version, page, bounds) = self.restored_group_child?;
        (version == self.version && self.page()?.index == page).then_some(bounds)
    }

    #[cfg_attr(not(all(test, feature = "native-isolated-desktop-tests")), allow(dead_code))]
    pub(crate) fn group_draft_child(&self) -> Option<GroupDraftChild> {
        self.group_draft.as_ref().filter(|draft| draft.version == self.version).map(|draft| draft.child.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, DraftRecovery, DraftSnapshot};

    /// `grouped-textbox.hwpx` with its group moved out of the first paragraph into a new last
    /// paragraph. Group line edits refuse the first paragraph, which carries the section and
    /// column definitions.
    fn group_in_second_paragraph() -> Vec<u8> {
        use std::io::{Cursor, Read, Write};
        let fixture = include_bytes!("../../tests/fixtures/grouped-textbox.hwpx");
        let mut input = zip::ZipArchive::new(Cursor::new(fixture.as_slice())).unwrap();
        let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..input.len() {
            let mut entry = input.by_index(index).unwrap();
            if entry.name() == "Contents/section0.xml" {
                let mut xml = String::new();
                entry.read_to_string(&mut xml).unwrap();
                let start = xml.find("<hp:container ").unwrap();
                let end = xml[start..].find("</hp:container>").unwrap() + start + "</hp:container>".len();
                let group: String = xml.drain(start..end).collect();
                let close = xml.rfind("</hs:sec>").unwrap();
                xml.insert_str(close, &format!(
                    r#"<hp:p id="9" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0">{group}<hp:t>그룹 문단</hp:t></hp:run></hp:p>"#,
                ));
                output.start_file(entry.name(), zip::write::SimpleFileOptions::default()).unwrap();
                output.write_all(xml.as_bytes()).unwrap();
            } else {
                output.raw_copy_file(entry).unwrap();
            }
        }
        output.finish().unwrap().into_inner()
    }

    #[test]
    fn g091_edited_group_child_is_recovered_after_an_unsaved_restart_in_both_formats() {
        const LINE: &str = "그룹 표시";
        const EDITED: &str = "그룹 변경";
        let fixture = group_in_second_paragraph();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("grouped.{extension}"));
            let drafts = scratch.path().join("drafts");
            std::fs::create_dir(&drafts).unwrap();
            let mut writer = jueony_editor_native::open();
            let seed = writer.open_document(&fixture).unwrap();
            let bytes = writer.encode_document(seed, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(source.clone()).unwrap();
            let point = {
                let ink = preview.page().unwrap().text.iter().find(|run| run.text.contains(LINE))
                    .expect("visible group child run").bounds;
                (ink.x + ink.width / 2.0, ink.y + ink.height / 2.0)
            };
            let (hit, text) = preview.direct_group_text_view(point.0, point.1).expect("direct group child line");
            assert_eq!(text, LINE, "{format:?}");
            assert!(preview.group_draft_selection(preview.version).is_none(), "{format:?}: nothing edited yet");
            assert_eq!(preview.replace_group_text_line(point, &hit, LINE, EDITED, true), Ok(true), "{format:?}");
            assert!(preview.group_draft_child().is_none(), "{format:?}: a preflight leaves no draft");
            assert_eq!(preview.replace_group_text_line(point, &hit, LINE, EDITED, false), Ok(true), "{format:?}");
            assert_eq!(preview.group_draft_child(), Some(GroupDraftChild::Direct(hit.clone())), "{format:?}");

            // The record binds the root group, the child path and the edited line, caret after the line.
            let range = (EDITED.len(), EDITED.len());
            let selection = preview.group_draft_selection(preview.version).expect("group child draft selection");
            assert_eq!(selection.restore_group(hit.group, &[hit.child], EDITED), Some(range), "{format:?}");
            assert!(selection.restore_group(hit.group, &[hit.child], LINE).is_none(), "{format:?}");
            assert!(selection.restore_group(hit.group, &[hit.child, 0], EDITED).is_none(), "{format:?}");
            assert!(selection.restore(hit.group, EDITED).is_none(), "{format:?}: not a text box record");
            let snapshot = preview.recovery_snapshot(preview.version).unwrap();
            assert_eq!(snapshot.text_box_selection(), Some(selection), "{format:?}");
            let line_hit = GroupTextHit::Direct(hit.clone());
            assert_eq!(preview.group_draft_range(&line_hit, EDITED), Some(range), "{format:?}: caret after the new line");
            assert_eq!(preview.group_draft_range(&line_hit, LINE), None, "{format:?}");

            let store = DraftRecovery::open(&drafts).unwrap();
            let id = store.publish(None, &snapshot).unwrap();
            let read = DraftRecovery::open(&drafts).unwrap().read(&id).unwrap().unwrap();
            let mut restored = Preview::new().unwrap();
            restored.restore_untitled(&read).unwrap();
            assert_eq!(restored.group_draft_child(), Some(GroupDraftChild::Direct(hit.clone())), "{format:?}");
            assert_eq!(restored.restored_group_child_bounds(), Some(hit.bounds), "{format:?}");
            assert_eq!(restored.ordered_object_bounds(), vec![hit.bounds], "{format:?}");
            assert_eq!(restored.group_draft_selection(restored.version), Some(selection), "{format:?}");
            assert!(restored.selected_text_box_for_edit().is_err(), "{format:?}: no text box caret on a group child");
            assert_eq!(restored.group_draft_range(&line_hit, EDITED), Some(range), "{format:?}: offered to the next line edit");
            let moved = (0, "그룹".len());
            restored.set_group_draft_range(moved);
            assert_eq!(restored.group_draft_range(&line_hit, EDITED), Some(moved), "{format:?}");
            restored.set_group_draft_range(range);

            // Another child path, a nested path or a text box digest over the same line is not applied.
            for forged in [
                DraftTextBoxSelection::capture_group(hit.group, &[hit.child + 1], EDITED, range).unwrap(),
                DraftTextBoxSelection::capture_group(hit.group, &[hit.child, 0], EDITED, range).unwrap(),
                DraftTextBoxSelection::capture(hit.group, EDITED, range).unwrap(),
            ] {
                let forged = DraftSnapshot::capture(&restored.editor, restored.version, format).unwrap()
                    .with_text_box_selection(Some(forged));
                let forged_id = store.publish(None, &forged).unwrap();
                let mut rejected = Preview::new().unwrap();
                rejected.restore_untitled(&store.read(&forged_id).unwrap().unwrap()).unwrap();
                assert!(rejected.group_draft_child().is_none(), "{format:?}");
                assert!(rejected.restored_group_child_bounds().is_none(), "{format:?}");
            }
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{format:?}");
        }
    }
}
