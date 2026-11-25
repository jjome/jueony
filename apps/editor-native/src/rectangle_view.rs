use super::{CellDocumentFingerprint, ViewPreferencesError};
use crate::{BodyObjectAddress, DocumentVersion, Jueony, PageLength, Paragraph};
use serde::{Deserialize, Serialize};

/// One direct body Rectangle from a clean, saved document.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredRectangleSelection {
    fingerprint: CellDocumentFingerprint,
    section: u32,
    paragraph: u32,
    control: u32,
    page: u32,
    width: u32,
    height: u32,
}

impl StoredRectangleSelection {
    pub(super) fn scope(self) -> [u8; 32] {
        self.fingerprint.scope
    }

    pub fn page(self) -> u32 {
        self.page
    }

    /// The caller must supply the fingerprint of the clean file backing this revision.
    pub fn capture(
        fingerprint: CellDocumentFingerprint, editor: &Jueony, version: DocumentVersion,
        page: u32, owner: BodyObjectAddress,
    ) -> Result<Self, ViewPreferencesError> {
        let (PageLength(width), PageLength(height)) = editor.rectangle_selection(version, page, owner)
            .map_err(|_| ViewPreferencesError::InvalidEntry)?.size();
        let checked = |value| u32::try_from(value).map_err(|_| ViewPreferencesError::InvalidEntry);
        Ok(Self {
            fingerprint,
            section: checked(owner.anchor.section)?,
            paragraph: checked(owner.anchor.index)?,
            control: checked(owner.control)?,
            page,
            width,
            height,
        })
    }

    /// Resolve the same typed owner again in the caller's clean reopened revision.
    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, editor: &Jueony, version: DocumentVersion,
    ) -> Result<crate::RectangleSelection, ViewPreferencesError> {
        if self.fingerprint != fingerprint {
            return Err(ViewPreferencesError::DocumentChanged);
        }
        let owner = BodyObjectAddress {
            anchor: Paragraph { section: self.section as usize, index: self.paragraph as usize },
            control: self.control as usize,
        };
        let current = editor.rectangle_selection(version, self.page, owner)
            .map_err(|_| ViewPreferencesError::DocumentChanged)?;
        if current.size() != (PageLength(self.width), PageLength(self.height)) {
            return Err(ViewPreferencesError::DocumentChanged);
        }
        Ok(current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view_preferences::{DocumentViewState, StoredBodySelection, ViewPreferences, ViewPreferencesStore};
    use crate::{DocumentFormat, open, workspaces::{WorkspaceCommand, WorkspaceStore}};
    use std::{fs, os::windows::fs::OpenOptionsExt};

    #[test]
    fn rectangle_view_preserves_exact_owner_and_rejects_stale_file_or_workspace() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        let mut workspaces = WorkspaceStore::open(root).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "원래 업무" }).unwrap();
        let first = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        let second = workspaces.state().active_workspace().unwrap();
        assert_ne!(first, second);

        let mut fixtures = open();
        let original = fixtures.open_document(include_bytes!("../tests/fixtures/basic-rectangle-disjoint.hwpx")).unwrap();
        let changed = fixtures.open_document(include_bytes!("../tests/fixtures/basic-rectangle-overlap.hwpx")).unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = root.join(format!("rectangle.{extension}"));
            let bytes = fixtures.encode_document(original, format).unwrap();
            let replacement = fixtures.encode_document(changed, format).unwrap();
            fs::write(&path, &bytes).unwrap();
            let store = ViewPreferencesStore::open_document(root, first, &path).unwrap();
            let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            let page = editor.page_layout(version, 0..1).unwrap();
            let rectangle = page.pages[0].basic_rectangle.unwrap();
            let stored = StoredRectangleSelection::capture(fingerprint, &editor, version, 0, rectangle.owner).unwrap();
            let empty = store.load().unwrap();
            let caret = crate::TextPosition { paragraph: rectangle.owner.anchor, byte: 0 };
            let body = StoredBodySelection::capture(
                super::super::DocumentContentFingerprint::of(&bytes), caret, caret,
                |paragraph| editor.paragraph(version, paragraph).ok(),
            ).unwrap();
            let old_state = DocumentViewState {
                view: ViewPreferences::ActualSize, scroll: None, selection: Some(body),
            };
            let old = store.save_document_state(&empty, old_state).unwrap();
            assert_eq!(store.load().unwrap().document_state(), Some(old_state));
            assert_eq!(store.load().unwrap().rectangle_selection(), None);
            let locked = || fs::OpenOptions::new().read(true).share_mode(1).open(&store.target).unwrap();
            let old_bytes = fs::read(&store.target).unwrap();
            let handle = locked();
            assert!(store.save_document_rectangle_state(&old, ViewPreferences::FitWidth, None, stored).is_err());
            assert_eq!(fs::read(&store.target).unwrap(), old_bytes);
            assert_eq!(store.load().unwrap().document_state(), Some(old_state));
            drop(handle);

            let committed = store.save_document_rectangle_state(&old, ViewPreferences::FitWidth, None, stored).unwrap();
            assert!(matches!(store.save_document_rectangle_state(&old, ViewPreferences::FitWidth, None, stored), Err(ViewPreferencesError::Conflict)));
            let rectangle_bytes = fs::read(&store.target).unwrap();
            let handle = locked();
            assert!(store.save_document_state(&committed, old_state).is_err());
            assert_eq!(fs::read(&store.target).unwrap(), rectangle_bytes);
            let preserved = store.load().unwrap();
            assert_eq!(preserved.rectangle_selection(), Some(stored));
            assert_eq!(preserved.document_state().unwrap().selection, None);
            assert_eq!(preserved.document_state().unwrap().view, ViewPreferences::FitWidth);
            drop(handle);

            let mut reopened = open();
            let current = reopened.open_document(&fs::read(&path).unwrap()).unwrap();
            let read = ViewPreferencesStore::open_document(root, first, &path).unwrap();
            let saved = read.load().unwrap().rectangle_selection().unwrap();
            assert_eq!(saved.restore(fingerprint, &reopened, current).unwrap(),
                reopened.rectangle_selection(current, 0, rectangle.owner).unwrap());
            let wrong_page = StoredRectangleSelection { page: u32::MAX, ..saved };
            assert!(matches!(wrong_page.restore(fingerprint, &reopened, current), Err(ViewPreferencesError::DocumentChanged)));
            let wrong_owner = StoredRectangleSelection { control: u32::MAX, ..saved };
            assert!(matches!(wrong_owner.restore(fingerprint, &reopened, current), Err(ViewPreferencesError::DocumentChanged)));
            let other = ViewPreferencesStore::open_document(root, second, &path).unwrap();
            let other_snapshot = other.load().unwrap();
            assert_eq!(other_snapshot.rectangle_selection(), None);
            assert!(matches!(other.save_document_rectangle_state(&other_snapshot, ViewPreferences::FitWidth, None, stored), Err(ViewPreferencesError::Conflict)));
            assert_eq!(fs::read(&path).unwrap(), bytes);

            fs::write(&path, &replacement).unwrap();
            let stale = reopened.open_document(&replacement).unwrap();
            let new_fingerprint = read.cell_document_fingerprint(&replacement).unwrap();
            assert!(matches!(saved.restore(new_fingerprint, &reopened, stale), Err(ViewPreferencesError::DocumentChanged)));
            assert_eq!(read.load().unwrap().rectangle_selection(), Some(saved));
            assert_eq!(fs::read(path).unwrap(), replacement);
        }
    }
}
