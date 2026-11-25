use super::{
    CellDocumentFingerprint, ViewPreferencesError, ViewPreferencesStore,
    footnote_view::ScopedSelectionSnapshot,
};
use crate::{BodyObjectAddress, DocumentVersion, Jueony, PageLength, Paragraph};
use serde::{Deserialize, Serialize};

const EXTENSION: &str = "rectangle.json";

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

pub struct RectangleViewSnapshot(ScopedSelectionSnapshot<Option<StoredRectangleSelection>>);

impl RectangleViewSnapshot {
    pub fn value(&self) -> Option<StoredRectangleSelection> {
        self.0.value().flatten()
    }
}

impl ViewPreferencesStore {
    pub fn load_rectangle_view(&self) -> Result<RectangleViewSnapshot, ViewPreferencesError> {
        self.load_scoped_selection(EXTENSION, |selection: &Option<StoredRectangleSelection>| {
            selection.is_none_or(|selection| selection.fingerprint.scope == self.cell_scope())
        }).map(RectangleViewSnapshot)
    }

    pub fn save_rectangle_view(
        &self, expected: &RectangleViewSnapshot, selection: StoredRectangleSelection,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(EXTENSION, &expected.0, Some(selection))
    }

    pub fn clear_rectangle_view(&self, expected: &RectangleViewSnapshot) -> Result<(), ViewPreferencesError> {
        if expected.value().is_none() {
            return Ok(());
        }
        self.save_scoped_selection(EXTENSION, &expected.0, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentFormat, open, workspaces::{WorkspaceCommand, WorkspaceStore}};
    use std::fs;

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
            let empty = store.load_rectangle_view().unwrap();
            store.save_rectangle_view(&empty, stored).unwrap();
            assert!(matches!(store.save_rectangle_view(&empty, stored), Err(ViewPreferencesError::Conflict)));

            let mut reopened = open();
            let current = reopened.open_document(&fs::read(&path).unwrap()).unwrap();
            let read = ViewPreferencesStore::open_document(root, first, &path).unwrap();
            let saved = read.load_rectangle_view().unwrap().value().unwrap();
            assert_eq!(saved.restore(fingerprint, &reopened, current).unwrap(),
                reopened.rectangle_selection(current, 0, rectangle.owner).unwrap());
            let wrong_page = StoredRectangleSelection { page: u32::MAX, ..saved };
            assert!(matches!(wrong_page.restore(fingerprint, &reopened, current), Err(ViewPreferencesError::DocumentChanged)));
            let wrong_owner = StoredRectangleSelection { control: u32::MAX, ..saved };
            assert!(matches!(wrong_owner.restore(fingerprint, &reopened, current), Err(ViewPreferencesError::DocumentChanged)));
            let other = ViewPreferencesStore::open_document(root, second, &path).unwrap();
            let other_snapshot = other.load_rectangle_view().unwrap();
            assert_eq!(other_snapshot.value(), None);
            assert!(matches!(other.save_rectangle_view(&other_snapshot, stored), Err(ViewPreferencesError::Conflict)));
            assert_eq!(fs::read(&path).unwrap(), bytes);

            fs::write(&path, &replacement).unwrap();
            let stale = reopened.open_document(&replacement).unwrap();
            let new_fingerprint = read.cell_document_fingerprint(&replacement).unwrap();
            assert!(matches!(saved.restore(new_fingerprint, &reopened, stale), Err(ViewPreferencesError::DocumentChanged)));
            assert_eq!(read.load_rectangle_view().unwrap().value(), Some(saved));
            assert_eq!(fs::read(path).unwrap(), replacement);
        }
    }
}
