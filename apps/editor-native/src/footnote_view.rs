use super::*;
use crate::note_editing::{BodyNoteAddress, BodyNoteKind};

const MAX_NOTE_BYTES: u64 = 2048;

/// One saved first-paragraph footnote selection, independent of body and story views.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FootnoteView {
    fingerprint: CellDocumentFingerprint,
    section: usize,
    paragraph: usize,
    control: usize,
    marker_byte: usize,
    anchor: usize,
    focus: usize,
}

impl FootnoteView {
    pub fn capture(
        fingerprint: CellDocumentFingerprint,
        editor: &crate::Jueony,
        version: crate::DocumentVersion,
        address: BodyNoteAddress,
        range: (usize, usize),
    ) -> Option<Self> {
        if address.kind != BodyNoteKind::Footnote || address.paragraph != 0 {
            return None;
        }
        let text = editor.footnote_view_text(version, address).ok()?;
        if !text.is_char_boundary(range.0) || !text.is_char_boundary(range.1) {
            return None;
        }
        let marker = editor.body_note_return_position(version, address).ok()?;
        Some(Self {
            fingerprint, section: address.anchor.section, paragraph: address.anchor.index, control: address.control,
            marker_byte: marker.byte, anchor: range.0, focus: range.1,
        })
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, editor: &crate::Jueony,
        version: crate::DocumentVersion, address: BodyNoteAddress,
    ) -> Option<(usize, usize)> {
        let range = (self.anchor, self.focus);
        (Self::capture(fingerprint, editor, version, address, range)? == self).then_some(range)
    }
}

#[derive(Clone, Debug)]
pub struct FootnoteViewSnapshot {
    target: PathBuf,
    bytes: Option<Vec<u8>>,
    value: Option<FootnoteView>,
}

impl FootnoteViewSnapshot {
    pub fn value(&self) -> Option<FootnoteView> {
        self.value
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    schema: u32,
    selection: FootnoteView,
}

impl ViewPreferencesStore {
    pub fn load_footnote_view(&self) -> Result<FootnoteViewSnapshot, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.target.with_extension("footnote.json");
        let bytes = snapshot_bytes(&target, MAX_NOTE_BYTES)?;
        let value = bytes.as_deref().map(|bytes| {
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
        Ok(FootnoteViewSnapshot { target, bytes, value })
    }

    pub fn save_footnote_view(
        &self, expected: &FootnoteViewSnapshot, selection: FootnoteView,
    ) -> Result<(), ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.target.with_extension("footnote.json");
        if expected.target != target || selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        let _writer = lock_writers(&self.lock)?;
        if snapshot_bytes(&target, MAX_NOTE_BYTES)? != expected.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if expected.value == Some(selection) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&Saved { schema: 1, selection })
            .map_err(|_| ViewPreferencesError::InvalidEntry)?;
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        if snapshot_bytes(&target, MAX_NOTE_BYTES)? != expected.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if expected.bytes.is_some() {
            stage.persist(target)
        } else {
            stage.persist_noclobber(target)
        }.map_err(|error| error.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentFormat, ReplaceText, TextRange};
    use crate::note_editing::ReplaceBodyNoteText;

    #[test]
    fn footnote_view_rejects_other_scope_revision_and_composite_notes_in_both_formats() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        let mut create_workspace = |name| {
            workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name }).unwrap();
            workspaces.state().active_workspace().unwrap()
        };
        let first_workspace = create_workspace("첫 업무");
        let second_workspace = create_workspace("다른 업무");
        let mut editor = crate::open();
        let paragraph = crate::Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "가😀나다",
        }).unwrap();
        let note = editor.add_body_note(version, TextPosition { paragraph, byte: "가😀".len() }, BodyNoteKind::Footnote).unwrap();
        let end = editor.body_note_text(note.version, note.address).unwrap().len();
        let output = editor.replace_body_note_text(ReplaceBodyNoteText {
            version: note.version, address: note.address, bytes: end..end, replacement: "각😀끝",
        }).unwrap();
        for (extension, format, composite) in [
            ("hwp", DocumentFormat::Hwp, include_bytes!("../tests/fixtures/win32-endnote-navigation.hwp").as_slice()),
            ("hwpx", DocumentFormat::Hwpx, include_bytes!("../tests/fixtures/win32-endnote-navigation.hwpx").as_slice()),
        ] {
            let path = root.path().join(format!("note.{extension}"));
            let bytes = editor.encode_document(output.version, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let store = ViewPreferencesStore::open_document(root.path(), first_workspace, &path).unwrap();
            let other = ViewPreferencesStore::open_document(root.path(), second_workspace, &path).unwrap();
            let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
            let version = editor.open_document(&bytes).unwrap();
            let [address] = editor.body_notes(version, paragraph).unwrap().try_into().unwrap();
            let chosen = FootnoteView::capture(fingerprint, &editor, version, address, (9, 2)).unwrap();
            assert_eq!(chosen.restore(fingerprint, &editor, version, address), Some((9, 2)));
            assert_eq!(chosen.restore(fingerprint, &editor, version, BodyNoteAddress { kind: BodyNoteKind::Endnote, ..address }), None);
            assert_eq!(chosen.restore(fingerprint, &editor, version, BodyNoteAddress { control: address.control + 1, ..address }), None);
            assert_eq!(chosen.restore(other.cell_document_fingerprint(&bytes).unwrap(), &editor, version, address), None);
            assert_eq!(chosen.restore(store.cell_document_fingerprint(b"changed file").unwrap(), &editor, version, address), None);
            assert!(FootnoteView::capture(fingerprint, &editor, version, address, (6, 2)).is_none());
            let snapshot = store.load_footnote_view().unwrap();
            store.save_footnote_view(&snapshot, chosen).unwrap();
            assert_eq!(store.load_footnote_view().unwrap().value(), Some(chosen));
            assert!(matches!(store.save_footnote_view(&snapshot, chosen), Err(ViewPreferencesError::Conflict)));
            assert_eq!(other.load_footnote_view().unwrap().value(), None);
            assert_eq!(store.load().unwrap().value(), None);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            let revision = editor.replace_body_note_text(ReplaceBodyNoteText {
                version, address, bytes: 2..5, replacement: "새",
            }).unwrap();
            let changed = editor.encode_document(revision.version, format).unwrap();
            assert_eq!(chosen.restore(store.cell_document_fingerprint(&changed).unwrap(),
                &editor, revision.version, address), None);
            assert_eq!(chosen.restore(fingerprint, &editor, version, address), None);
            let composite_version = editor.open_document(composite).unwrap();
            let notes = editor.body_notes(composite_version, paragraph).unwrap();
            assert!(notes.iter().any(|note| note.kind == BodyNoteKind::Endnote));
            let footnote = *notes.iter().find(|note| note.kind == BodyNoteKind::Footnote).unwrap();
            assert!(FootnoteView::capture(store.cell_document_fingerprint(composite).unwrap(),
                &editor, composite_version, footnote, (0, 0)).is_none());
        }
    }
}
