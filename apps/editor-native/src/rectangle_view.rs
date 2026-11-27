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

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredRectanglePair {
    fingerprint: CellDocumentFingerprint,
    page: u32,
    order: [[u32; 3]; 2],
}

impl StoredRectanglePair {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, page: u32,
        owners: [BodyObjectAddress; 2],
    ) -> Option<Self> {
        let order = [address(owners[0])?, address(owners[1])?];
        (order[0] != order[1]).then_some(Self { fingerprint, page, order })
    }

    pub fn page(self) -> u32 { self.page }

    pub(super) fn scope(self) -> [u8; 32] { self.fingerprint.scope }

    pub(super) fn has_distinct_owners(self) -> bool { self.order[0] != self.order[1] }

    /// Return the click-order indices in a current, eligibility-checked pair.
    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, page: u32,
        owners: [BodyObjectAddress; 2],
    ) -> Option<[usize; 2]> {
        let current = Self::capture(fingerprint, page, owners)?;
        if current == self {
            Some([0, 1])
        } else if current.order == [self.order[1], self.order[0]]
            && current.fingerprint == self.fingerprint && current.page == self.page
        {
            Some([1, 0])
        } else {
            None
        }
    }
}

fn address(owner: BodyObjectAddress) -> Option<[u32; 3]> {
    Some([owner.anchor.section.try_into().ok()?, owner.anchor.index.try_into().ok()?,
        owner.control.try_into().ok()?])
}

/// The click order of exactly three eligible direct body Rectangles on one page.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredRectangleTriple {
    fingerprint: CellDocumentFingerprint,
    page: u32,
    order: [[u32; 3]; 3],
}

impl StoredRectangleTriple {
    /// Owners must come from one eligibility-checked page in the fingerprinted file.
    pub fn capture(
        fingerprint: CellDocumentFingerprint, page: u32, owners: [BodyObjectAddress; 3],
    ) -> Option<Self> {
        let order = [address(owners[0])?, address(owners[1])?, address(owners[2])?];
        let selection = Self { fingerprint, page, order };
        selection.has_distinct_owners().then_some(selection)
    }

    pub fn page(self) -> u32 { self.page }

    pub(super) fn scope(self) -> [u8; 32] { self.fingerprint.scope }

    pub(super) fn has_distinct_owners(self) -> bool {
        let [first, second, third] = self.order;
        first != second && first != third && second != third
    }

    /// Resolve the stored order against the complete current eligible set.
    /// The last returned index identifies the active Rectangle.
    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, page: u32, owners: [BodyObjectAddress; 3],
    ) -> Option<[usize; 3]> {
        if self.fingerprint != fingerprint || self.page != page || !self.has_distinct_owners() {
            return None;
        }
        let current = Self::capture(fingerprint, page, owners)?;
        let find = |owner| current.order.iter().position(|&candidate| candidate == owner);
        Some([find(self.order[0])?, find(self.order[1])?, find(self.order[2])?])
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub(super) enum StoredRectangleView {
    Single(StoredRectangleSelection),
    Pair(StoredRectanglePair),
    Triple(StoredRectangleTriple),
}

impl StoredRectangleView {
    pub(super) fn scope(self) -> [u8; 32] {
        match self {
            Self::Single(selection) => selection.scope(),
            Self::Pair(selection) => selection.scope(),
            Self::Triple(selection) => selection.scope(),
        }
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
            assert!(matches!(
                store.save_document_rectangle_state(&old, ViewPreferences::FitWidth, None, stored),
                Err(ViewPreferencesError::Publish(error)) if matches!(error.raw_os_error(), Some(5 | 32))
            ));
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

    #[test]
    fn rectangle_pair_atomically_restores_order_for_both_formats() {
        let scratch = tempfile::tempdir().unwrap();
        let mut workspaces = WorkspaceStore::open(scratch.path()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "쌍 소유" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        let other = workspaces.state().active_workspace().unwrap();
        let mut editor = open();
        let seed = editor.open_document(include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/direct-body-rectangle-pair.hwpx")).unwrap();
        for (format, name) in [(DocumentFormat::Hwp, "pair.hwp"), (DocumentFormat::Hwpx, "pair.hwpx")] {
            let bytes = editor.encode_document(seed, format).unwrap();
            let source = scratch.path().join(name);
            fs::write(&source, &bytes).unwrap();
            let store = ViewPreferencesStore::open_document(scratch.path(), workspace, &source).unwrap();
            let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
            let version = editor.open_document(&fs::read(&source).unwrap()).unwrap();
            let layout = editor.page_layout(version, 0..1).unwrap();
            let owners = layout.pages[0].basic_rectangle_pair.unwrap().map(|shape| shape.owner);
            assert!(StoredRectanglePair::capture(fingerprint, 0, [owners[0]; 2]).is_none());
            let pair = StoredRectanglePair::capture(fingerprint, 0, [owners[1], owners[0]]).unwrap();
            let empty = store.load().unwrap();
            let committed = store.save_document_rectangle_pair(&empty, ViewPreferences::FitWidth, None, pair).unwrap();
            let reread = ViewPreferencesStore::open_document(scratch.path(), workspace, &source).unwrap().load().unwrap();
            assert_eq!(reread.rectangle_pair(), Some(pair));
            assert_eq!(reread.rectangle_selection(), None);
            assert_eq!(pair.restore(fingerprint, 0, owners), Some([1, 0]));
            assert_eq!(pair.restore(fingerprint, 1, owners), None);
            assert_eq!(pair.restore(store.cell_document_fingerprint(b"changed").unwrap(), 0, owners), None);
            let foreign = ViewPreferencesStore::open_document(scratch.path(), other, &source).unwrap();
            let foreign_empty = foreign.load().unwrap();
            assert!(matches!(foreign.save_document_rectangle_pair(&foreign_empty, ViewPreferences::FitWidth, None, pair), Err(ViewPreferencesError::Conflict)));
            assert!(matches!(store.save_document_rectangle_pair(&empty, ViewPreferences::FitWidth, None, pair), Err(ViewPreferencesError::Conflict)));

            let published = fs::read(&store.target).unwrap();
            let handle = fs::OpenOptions::new().read(true).share_mode(1).open(&store.target).unwrap();
            let plain = DocumentViewState { view: ViewPreferences::ActualSize, scroll: None, selection: None };
            assert!(matches!(
                store.save_document_rectangle_pair(&committed, ViewPreferences::ActualSize, None, pair),
                Err(ViewPreferencesError::Publish(error)) if matches!(error.raw_os_error(), Some(5 | 32))
            ));
            assert!(store.save_document_state(&committed, plain).is_err());
            assert_eq!(fs::read(&store.target).unwrap(), published);
            assert_eq!(store.load().unwrap().rectangle_pair(), Some(pair));
            drop(handle);
            store.save_document_state(&committed, plain).unwrap();
            assert_eq!(store.load().unwrap().rectangle_pair(), None);
            assert_eq!(fs::read(source).unwrap(), bytes);
        }
    }

    #[test]
    fn rectangle_triple_atomically_restores_order_for_both_formats() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        let mut workspaces = WorkspaceStore::open(root).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "세 개 소유" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "별도 업무" }).unwrap();
        let other = workspaces.state().active_workspace().unwrap();
        let mut editor = open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/direct-body-rectangle-triple.hwpx")).unwrap();
        // The port consumes typed owners supplied by the eligibility projection.
        let [a, b, c] = [1, 2, 3].map(|control| BodyObjectAddress {
            anchor: Paragraph { section: 0, index: 0 }, control,
        });
        for (format, name) in [(DocumentFormat::Hwp, "triple.hwp"), (DocumentFormat::Hwpx, "triple.hwpx")] {
            let bytes = editor.encode_document(seed, format).unwrap();
            let source = root.join(name);
            let copy = root.join(format!("copy-{name}"));
            fs::write(&source, &bytes).unwrap();
            fs::write(&copy, &bytes).unwrap();
            let store = ViewPreferencesStore::open_document(root, workspace, &source).unwrap();
            let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
            let pair = StoredRectanglePair::capture(fingerprint, 0, [b, a]).unwrap();
            let empty = store.load().unwrap();
            let prior = store.save_document_rectangle_pair(&empty, ViewPreferences::FitWidth, None, pair).unwrap();
            let prior_bytes = fs::read(&store.target).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&prior_bytes).unwrap()["schema"], 7);
            assert_eq!(store.load().unwrap().rectangle_pair(), Some(pair));

            assert!(StoredRectangleTriple::capture(fingerprint, 0, [a, b, a]).is_none());
            let triple = StoredRectangleTriple::capture(fingerprint, 0, [c, a, b]).unwrap();
            for foreign in [
                ViewPreferencesStore::open_document(root, other, &source).unwrap(),
                ViewPreferencesStore::open_document(root, workspace, &copy).unwrap(),
            ] {
                let foreign_fingerprint = foreign.cell_document_fingerprint(&bytes).unwrap();
                assert_eq!(triple.restore(foreign_fingerprint, 0, [a, b, c]), None);
                assert!(matches!(foreign.save_document_rectangle_triple(&foreign.load().unwrap(),
                    ViewPreferences::ActualSize, None, triple), Err(ViewPreferencesError::Conflict)));
            }
            assert!(matches!(store.save_document_rectangle_triple(&empty, ViewPreferences::ActualSize, None, triple),
                Err(ViewPreferencesError::Conflict)));
            let handle = fs::OpenOptions::new().read(true).share_mode(1).open(&store.target).unwrap();
            assert!(matches!(store.save_document_rectangle_triple(&prior, ViewPreferences::ActualSize, None, triple),
                Err(ViewPreferencesError::Publish(error)) if matches!(error.raw_os_error(), Some(5 | 32))));
            assert_eq!(fs::read(&store.target).unwrap(), prior_bytes);
            drop(handle);

            store.save_document_rectangle_triple(&prior, ViewPreferences::ActualSize, None, triple).unwrap();
            let reopened = ViewPreferencesStore::open_document(root, workspace, &source).unwrap();
            let saved = reopened.load().unwrap();
            assert_eq!(saved.rectangle_pair(), None);
            assert_eq!(saved.rectangle_selection(), None);
            let saved_triple = saved.rectangle_triple().unwrap();
            assert_eq!(saved_triple, triple);
            assert_eq!(saved_triple.restore(fingerprint, 0, [a, b, c]), Some([2, 0, 1]));
            assert_eq!(saved_triple.restore(fingerprint, 1, [a, b, c]), None);
            assert_eq!(saved_triple.restore(fingerprint, 0, [a, b, b]), None);
            assert_eq!(saved_triple.restore(fingerprint, 0, [a, b, BodyObjectAddress { control: 4, ..c }]), None);
            assert_eq!(saved_triple.restore(store.cell_document_fingerprint(b"changed").unwrap(), 0, [a, b, c]), None);

            let published = fs::read(&store.target).unwrap();
            let valid: serde_json::Value = serde_json::from_slice(&published).unwrap();
            assert_eq!(valid["schema"], 8);
            let mut duplicate = valid.clone();
            duplicate["rectangle_selection"]["order"][2] = valid["rectangle_selection"]["order"][0].clone();
            let mut wrong_schema = valid.clone();
            wrong_schema["schema"] = 7.into();
            for invalid in [duplicate, wrong_schema] {
                fs::write(&store.target, serde_json::to_vec(&invalid).unwrap()).unwrap();
                assert!(matches!(reopened.load(), Err(ViewPreferencesError::CorruptSnapshot)));
            }
            let mut future = valid;
            future["schema"] = u32::MAX.into();
            let future_bytes = serde_json::to_vec(&future).unwrap();
            fs::write(&store.target, &future_bytes).unwrap();
            assert!(matches!(reopened.load(), Err(ViewPreferencesError::UnsupportedSchema(u32::MAX))));
            assert!(matches!(reopened.save_document_rectangle_triple(&saved, ViewPreferences::FitWidth, None, triple),
                Err(ViewPreferencesError::UnsupportedSchema(u32::MAX))));
            assert_eq!(fs::read(&store.target).unwrap(), future_bytes);
            assert_eq!(fs::read(source).unwrap(), bytes);
        }
    }
}
