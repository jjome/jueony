//! Recovery of a document's damaged view records (R14 · N014 · N015).
//!
//! A document's view state in one workspace is its main record
//! `document-view-<digest>.json` and its per-owner records
//! `document-view-<digest>.<record>.json`; the digest covers the workspace and
//! the canonical document path, so other workspaces and documents never share
//! these names. A record that is not JSON with a schema number cannot be read
//! by any version, and while it stays in place its owner can never be saved
//! again. Opening the document moves such records aside, keeping their bytes,
//! so the next confirmed selection starts a fresh record. Records with a schema
//! number, including newer schemas this version refuses, stay where they are.

use super::*;

/// Records above this size are left in place rather than judged.
const MAX_JUDGED_RECORD_BYTES: u64 = 1024 * 1024;

impl ViewPreferencesStore {
    /// Moves this document's main and per-owner view records that are not
    /// JSON with a schema number aside to `<name>.damaged-<sha256 prefix>`,
    /// keeping their bytes, and returns where they went. Identical damaged
    /// bytes keep one copy. Records with a schema number, other documents'
    /// and other workspaces' records, and records too large to judge are not touched.
    pub fn set_aside_damaged_view_records(&self) -> Result<Vec<PathBuf>, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let _writer = lock_writers(&self.lock)?;
        let stem = self.target.file_stem().and_then(|stem| stem.to_str()).ok_or(ViewPreferencesError::InvalidEntry)?;
        let main = format!("{stem}.json");
        let owned = format!("{stem}.");
        let mut moved = Vec::new();
        for entry in std::fs::read_dir(&self.directory)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if !(name == main || (name.starts_with(&owned) && name.ends_with(".json"))) {
                continue;
            }
            // Links and folders are never followed or moved.
            if !entry.file_type()?.is_file() {
                continue;
            }
            let path = entry.path();
            let bytes = match snapshot_bytes(&path, MAX_JUDGED_RECORD_BYTES) {
                Ok(Some(bytes)) => bytes,
                Ok(None) | Err(ViewPreferencesError::TooLarge) => continue,
                Err(error) => return Err(error),
            };
            if serde_json::from_slice::<SnapshotHeader>(&bytes).is_ok() {
                continue;
            }
            let digest = Sha256::digest(&bytes);
            let tag: String = digest[..8].iter().map(|byte| format!("{byte:02x}")).collect();
            let aside = path.with_file_name(format!("{name}.damaged-{tag}"));
            if aside.exists() {
                // The same damaged bytes are already kept.
                std::fs::remove_file(&path)?;
            } else {
                std::fs::rename(&path, &aside)?;
            }
            moved.push(aside);
        }
        Ok(moved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::{WorkspaceCommand, WorkspaceStore};

    fn two_workspaces(root: &Path) -> (WorkspaceId, WorkspaceId) {
        let mut workspaces = WorkspaceStore::open(root).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "첫 업무" }).unwrap();
        let first = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "둘째 업무" }).unwrap();
        let second = workspaces.state().active_workspace().unwrap();
        assert_ne!(first, second);
        (first, second)
    }

    fn record(store: &ViewPreferencesStore, extension: &str) -> PathBuf {
        store.target.with_extension(extension)
    }

    #[test]
    fn r14_damaged_view_records_are_set_aside_with_their_bytes_and_the_owner_can_be_saved_again() {
        use super::super::footnote_view::CellFootnoteSelection;

        let root = tempfile::tempdir().unwrap();
        let (workspace, other) = two_workspaces(root.path());
        let source = root.path().join("fixture.hwpx");
        std::fs::write(&source, b"synthetic damaged records").unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        let foreign = ViewPreferencesStore::open_document(root.path(), other, &source).unwrap();
        assert_ne!(store.target, foreign.target, "each workspace has its own records for one document");

        let damaged: &[u8] = b"{\"schema\": 1, \"selection\": ";
        // N014 text box records, an N015 object set record and a footnote record.
        for extension in ["cell-text-box.json", "deep-group-text-box.json", "rectangle-set.json"] {
            std::fs::write(record(&store, extension), damaged).unwrap();
        }
        let cell = crate::CellParagraph {
            table: crate::TableAddress { anchor: crate::Paragraph { section: 0, index: 1 }, control: 0 },
            row: 0, column: 0, paragraph: 0,
        };
        let footnote = record(&store, "cell-footnote.s0-p1-t0-r0-c0-q0-n0.json");
        std::fs::write(&footnote, b"\xff\xfe not json").unwrap();
        // A record of a newer schema is refused but kept in place.
        let newer = record(&store, "input-field.json");
        std::fs::write(&newer, br#"{"schema": 99, "selection": null}"#).unwrap();
        // The other workspace's damaged record is not this document's to judge.
        let foreign_record = record(&foreign, "cell-text-box.json");
        std::fs::write(&foreign_record, damaged).unwrap();
        assert!(matches!(store.load_cell_text_box_view(), Err(ViewPreferencesError::CorruptSnapshot)));
        assert!(matches!(store.load_rectangle_set_view(), Err(ViewPreferencesError::CorruptSnapshot)));
        assert!(matches!(store.load_cell_footnote(cell, 0), Err(ViewPreferencesError::CorruptSnapshot)));

        let moved = store.set_aside_damaged_view_records().unwrap();
        assert_eq!(moved.len(), 4, "{moved:?}");
        for aside in &moved {
            let name = aside.file_name().unwrap().to_string_lossy().into_owned();
            assert!(name.contains(".damaged-"), "{name}");
            let expected: &[u8] = if name.starts_with(&footnote.file_name().unwrap().to_string_lossy().into_owned()) {
                b"\xff\xfe not json"
            } else {
                damaged
            };
            assert_eq!(std::fs::read(aside).unwrap(), expected, "the damaged bytes are kept");
        }
        assert!(store.load_cell_text_box_view().unwrap().value().is_none());
        assert!(store.load_deep_group_text_box_view().unwrap().value().is_none());
        assert!(store.load_rectangle_set_view().unwrap().value().is_none());
        assert!(matches!(store.load_input_field_view(), Err(ViewPreferencesError::UnsupportedSchema(99))));
        assert_eq!(std::fs::read(&newer).unwrap(), br#"{"schema": 99, "selection": null}"#);
        assert_eq!(std::fs::read(&foreign_record).unwrap(), damaged);
        assert!(matches!(foreign.load_cell_text_box_view(), Err(ViewPreferencesError::CorruptSnapshot)));

        // The owner is saved again and the record lives on in a new store, as after a restart.
        let fingerprint = store.cell_fingerprint_for_content(DocumentContentFingerprint::of(b"synthetic damaged records")).unwrap();
        let generation = ViewSourceGeneration([3; 32]);
        let view = crate::note_editing::CellFootnoteView {
            cell, control: 0, number: 1, text: " 셀 각주".to_owned(), style_fingerprints: vec![[1; 32]],
        };
        let selection = CellFootnoteSelection::capture(fingerprint, generation, 0, &view, (1, 1)).unwrap();
        store.save_cell_footnote(&store.load_cell_footnote(cell, 0).unwrap(), selection.clone()).unwrap();
        let reopened = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        assert_eq!(reopened.load_cell_footnote(cell, 0).unwrap().value(), Some(selection));

        // Nothing is left to move, and the same damage twice keeps one copy.
        assert!(reopened.set_aside_damaged_view_records().unwrap().is_empty());
        std::fs::write(record(&store, "cell-text-box.json"), damaged).unwrap();
        let again = reopened.set_aside_damaged_view_records().unwrap();
        assert_eq!(again.len(), 1);
        assert!(moved.contains(&again[0]));
        assert!(!record(&store, "cell-text-box.json").exists());
        assert_eq!(std::fs::read(&source).unwrap(), b"synthetic damaged records");
    }

    #[test]
    fn r14_a_damaged_main_document_record_is_set_aside_and_a_newer_one_is_kept() {
        let root = tempfile::tempdir().unwrap();
        let (workspace, _) = two_workspaces(root.path());
        let source = root.path().join("fixture.hwp");
        std::fs::write(&source, b"synthetic main record").unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &source).unwrap();
        std::fs::write(&store.target, b"not json").unwrap();
        assert!(matches!(store.load(), Err(ViewPreferencesError::CorruptSnapshot)));
        let moved = store.set_aside_damaged_view_records().unwrap();
        assert_eq!(moved.len(), 1);
        assert_eq!(std::fs::read(&moved[0]).unwrap(), b"not json");
        assert_eq!(store.load().unwrap().value(), None, "a fresh main record can start");

        std::fs::write(&store.target, br#"{"schema": 999}"#).unwrap();
        assert!(store.set_aside_damaged_view_records().unwrap().is_empty());
        assert!(matches!(store.load(), Err(ViewPreferencesError::UnsupportedSchema(999))));
        assert_eq!(std::fs::read(&store.target).unwrap(), br#"{"schema": 999}"#);

        // The profile-level store has no document records to judge.
        let profile = ViewPreferencesStore::open(root.path()).unwrap();
        assert!(matches!(profile.set_aside_damaged_view_records(), Err(ViewPreferencesError::InvalidEntry)));
    }
}
