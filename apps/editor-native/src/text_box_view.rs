use super::*;
use crate::BodyObjectAddress;

const MAX_BYTES: u64 = 2048;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextBoxView {
    fingerprint: CellDocumentFingerprint,
    text: DocumentContentFingerprint,
    section: usize,
    paragraph: usize,
    control: usize,
    anchor: usize,
    focus: usize,
}

impl TextBoxView {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, owner: BodyObjectAddress, text: &str, range: (usize, usize),
    ) -> Option<Self> {
        if !text.is_char_boundary(range.0) || !text.is_char_boundary(range.1) {
            return None;
        }
        Some(Self {
            fingerprint, text: DocumentContentFingerprint::of(text.as_bytes()),
            section: owner.anchor.section, paragraph: owner.anchor.index,
            control: owner.control, anchor: range.0, focus: range.1,
        })
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, owner: BodyObjectAddress, text: &str,
    ) -> Option<(usize, usize)> {
        let range = (self.anchor, self.focus);
        (Self::capture(fingerprint, owner, text, range)? == self).then_some(range)
    }
}

pub struct TextBoxViewSnapshot {
    target: PathBuf,
    bytes: Option<Vec<u8>>,
    pub selection: Option<TextBoxView>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    schema: u32,
    selection: TextBoxView,
}

impl ViewPreferencesStore {
    pub fn load_text_box_view(&self) -> Result<TextBoxViewSnapshot, ViewPreferencesError> {
        self.load_text_box_selection(false)
    }

    pub fn load_text_box_selection(&self, two_paragraphs: bool) -> Result<TextBoxViewSnapshot, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.text_box_selection_path(two_paragraphs);
        let bytes = snapshot_bytes(&target, MAX_BYTES)?;
        let selection = bytes.as_deref().map(|bytes| {
            let invalid = |_| ViewPreferencesError::CorruptSnapshot;
            let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(invalid)?;
            if header.schema != 1 {
                return Err(ViewPreferencesError::UnsupportedSchema(header.schema));
            }
            let saved: Saved = serde_json::from_slice(bytes).map_err(invalid)?;
            if saved.selection.fingerprint.scope != self.cell_scope() {
                return Err(ViewPreferencesError::Conflict);
            }
            Ok(saved.selection)
        }).transpose()?;
        Ok(TextBoxViewSnapshot { target, bytes, selection })
    }

    pub fn save_text_box_view(
        &self, expected: &TextBoxViewSnapshot, selection: TextBoxView,
    ) -> Result<(), ViewPreferencesError> {
        self.save_text_box_selection(false, expected, selection)
    }

    pub fn save_text_box_selection(
        &self, two_paragraphs: bool, expected: &TextBoxViewSnapshot, selection: TextBoxView,
    ) -> Result<(), ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.text_box_selection_path(two_paragraphs);
        if expected.target != target || selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        let _writer = lock_writers(&self.lock)?;
        if snapshot_bytes(&target, MAX_BYTES)? != expected.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if expected.selection == Some(selection) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&Saved { schema: 1, selection }).map_err(|_| ViewPreferencesError::InvalidEntry)?;
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        if snapshot_bytes(&target, MAX_BYTES)? != expected.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if expected.bytes.is_some() {
            stage.persist(target)
        } else {
            stage.persist_noclobber(target)
        }.map_err(|error| error.error)?;
        Ok(())
    }

    fn text_box_selection_path(&self, two_paragraphs: bool) -> PathBuf {
        self.target.with_extension(if two_paragraphs { "text-box-two-paragraphs.json" } else { "text-box.json" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textbox_view_uses_exact_owner_text_file_and_workspace() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        let mut workspace = |name| {
            workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name }).unwrap();
            workspaces.state().active_workspace().unwrap()
        };
        let first = workspace("원래 업무");
        let other = workspace("다른 업무");
        let file = root.path().join("text-box.hwp");
        let store = ViewPreferencesStore::open_document(root.path(), first, &file).unwrap();
        let foreign = ViewPreferencesStore::open_document(root.path(), other, &file).unwrap();
        let fingerprint = store.cell_document_fingerprint(b"first text and style").unwrap();
        let owner = BodyObjectAddress { anchor: Paragraph { section: 0, index: 0 }, control: 2 };
        let text = "가😀다";
        assert!(TextBoxView::capture(fingerprint, owner, text, (4, 0)).is_none());
        let selected = TextBoxView::capture(fingerprint, owner, text, (7, 0)).unwrap();
        assert_eq!(selected.restore(fingerprint, owner, text), Some((7, 0)));
        assert_eq!(selected.restore(fingerprint, owner, "나😀다"), None);
        assert_eq!(selected.restore(fingerprint, BodyObjectAddress { control: 3, ..owner }, text), None);
        assert_eq!(selected.restore(store.cell_document_fingerprint(b"style changed").unwrap(), owner, text), None);
        assert_eq!(selected.restore(foreign.cell_document_fingerprint(b"first text and style").unwrap(), owner, text), None);

        let before = store.load_text_box_view().unwrap();
        store.save_text_box_view(&before, selected).unwrap();
        assert_eq!(store.load_text_box_view().unwrap().selection, Some(selected));
        assert!(matches!(store.save_text_box_view(&before, selected), Err(ViewPreferencesError::Conflict)));
        assert!(matches!(foreign.save_text_box_view(&foreign.load_text_box_view().unwrap(), selected), Err(ViewPreferencesError::Conflict)));
        assert!(foreign.load_text_box_view().unwrap().selection.is_none());
        assert!(store.load().unwrap().story_selection().is_none());
        assert!(store.load_footnote_view().unwrap().value().is_none());
    }
}
