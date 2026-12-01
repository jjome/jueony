use super::*;
use crate::BodyObjectAddress;

const EXTENSION: &str = "rectangle-set.json";
/// Scoped selection files are read back with a 2048-byte ceiling, including the schema wrapper.
const MAX_RECORD_BYTES: usize = 1984;

/// A page exposes a rectangle set only for four to thirty-two eligible direct rectangles.
pub const MIN_RECTANGLE_SET: usize = 4;
pub const MAX_RECTANGLE_SET: usize = 32;

/// The click order of one to thirty-two eligible direct body Rectangles on one page
/// of a clean, saved document. The last address is the active Rectangle.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredRectangleSet {
    fingerprint: CellDocumentFingerprint,
    page: u32,
    /// How many eligible rectangles the page exposed when the order was captured.
    eligible: u32,
    /// Empty only for a record that clears an earlier selection.
    order: Vec<[u32; 3]>,
}

fn address(owner: BodyObjectAddress) -> Option<[u32; 3]> {
    Some([owner.anchor.section.try_into().ok()?, owner.anchor.index.try_into().ok()?,
        owner.control.try_into().ok()?])
}

fn distinct(addresses: &[[u32; 3]]) -> bool {
    addresses.iter().enumerate().all(|(index, item)| !addresses[..index].contains(item))
}

impl StoredRectangleSet {
    /// `candidates` is the complete eligibility-checked set of the page and
    /// `order` the clicked subset, oldest first.
    pub fn capture(
        fingerprint: CellDocumentFingerprint, page: u32,
        candidates: &[BodyObjectAddress], order: &[BodyObjectAddress],
    ) -> Option<Self> {
        if !(MIN_RECTANGLE_SET..=MAX_RECTANGLE_SET).contains(&candidates.len())
            || order.is_empty() || order.len() > candidates.len()
        {
            return None;
        }
        let candidates = candidates.iter().copied().map(address).collect::<Option<Vec<_>>>()?;
        let order = order.iter().copied().map(address).collect::<Option<Vec<_>>>()?;
        if !distinct(&candidates) || !distinct(&order) || !order.iter().all(|item| candidates.contains(item)) {
            return None;
        }
        let selection = Self { fingerprint, page, eligible: candidates.len() as u32, order };
        selection.fits().then_some(selection)
    }

    /// Replaces an earlier selection of the same file without naming a rectangle.
    pub fn cleared(fingerprint: CellDocumentFingerprint) -> Self {
        Self { fingerprint, page: 0, eligible: 0, order: Vec::new() }
    }

    pub fn has_target(&self) -> bool { !self.order.is_empty() }

    pub fn page(&self) -> u32 { self.page }

    pub fn len(&self) -> usize { self.order.len() }

    pub fn is_empty(&self) -> bool { self.order.is_empty() }

    fn fits(&self) -> bool {
        serde_json::to_vec(self).is_ok_and(|bytes| bytes.len() <= MAX_RECORD_BYTES)
    }

    fn is_well_formed(&self) -> bool {
        if self.order.is_empty() {
            return self.eligible == 0 && self.page == 0;
        }
        (MIN_RECTANGLE_SET..=MAX_RECTANGLE_SET).contains(&(self.eligible as usize))
            && self.order.len() <= self.eligible as usize && distinct(&self.order) && self.fits()
    }

    /// The active (last clicked) rectangle.
    pub fn active(&self) -> Option<BodyObjectAddress> {
        let [section, paragraph, control] = *self.order.last()?;
        Some(BodyObjectAddress {
            anchor: Paragraph { section: section as usize, index: paragraph as usize },
            control: control as usize,
        })
    }

    /// Selecting a rectangle leaves the body caret at the start of the active rectangle's
    /// anchor paragraph, and the ordinary view state stores that caret beside this record.
    /// A record whose clearing failed is stale once the saved body caret moved elsewhere,
    /// so the caller restores the order only when both still describe the same selection.
    pub fn matches_body_caret(&self, body: &super::StoredBodySelection) -> bool {
        let Some(&[section, paragraph, _]) = self.order.last() else { return false };
        body.fingerprint == self.fingerprint.content && body.anchor == body.focus
            && body.focus.section == section && body.focus.paragraph == paragraph && body.focus.byte == 0
    }

    /// Resolves the stored click order against the complete current eligible set.
    /// Returns indices into `candidates`; the last index is the active Rectangle.
    pub fn restore(
        &self, fingerprint: CellDocumentFingerprint, page: u32, candidates: &[BodyObjectAddress],
    ) -> Option<Vec<usize>> {
        if self.fingerprint != fingerprint || self.page != page || !self.has_target() || !self.is_well_formed()
            || candidates.len() != self.eligible as usize
        {
            return None;
        }
        let current = candidates.iter().copied().map(address).collect::<Option<Vec<_>>>()?;
        if !distinct(&current) {
            return None;
        }
        self.order.iter().map(|owner| current.iter().position(|candidate| candidate == owner)).collect()
    }
}

pub type RectangleSetSnapshot = footnote_view::ScopedSelectionSnapshot<StoredRectangleSet>;

impl ViewPreferencesStore {
    pub fn load_rectangle_set_view(&self) -> Result<RectangleSetSnapshot, ViewPreferencesError> {
        self.load_scoped_selection(EXTENSION, |selection: &StoredRectangleSet| {
            selection.fingerprint.scope == self.cell_scope() && selection.is_well_formed()
        })
    }

    pub fn save_rectangle_set_view(
        &self, expected: &RectangleSetSnapshot, selection: StoredRectangleSet,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() || !selection.is_well_formed() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(EXTENSION, expected, selection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::{WorkspaceCommand, WorkspaceStore};
    use std::{fs, os::windows::fs::OpenOptionsExt};

    fn owner(control: usize) -> BodyObjectAddress {
        BodyObjectAddress { anchor: Paragraph { section: 0, index: 0 }, control }
    }

    #[test]
    fn rectangle_set_requires_the_body_caret_saved_with_the_same_selection() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        let mut workspaces = WorkspaceStore::open(root).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "캐럿 대조" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.join("set.hwpx");
        fs::write(&source, b"saved rectangles").unwrap();
        let store = ViewPreferencesStore::open_document(root, workspace, &source).unwrap();
        let fingerprint = store.cell_document_fingerprint(b"saved rectangles").unwrap();
        let content = DocumentContentFingerprint::of(b"saved rectangles");
        let candidates: Vec<_> = (1..=4).map(owner).collect();
        let selection = StoredRectangleSet::capture(fingerprint, 0, &candidates, &[owner(3), owner(2)]).unwrap();
        assert_eq!(selection.active(), Some(owner(2)));
        let text = |_| Some("본문");
        let at = |byte| crate::TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte };
        let caret = StoredBodySelection::capture(content, at(0), at(0), text).unwrap();
        assert!(selection.matches_body_caret(&caret));
        // The body was clicked later: a caret elsewhere, a range, another paragraph or other bytes.
        let moved = StoredBodySelection::capture(content, at(3), at(3), text).unwrap();
        let range = StoredBodySelection::capture(content, at(0), at(3), text).unwrap();
        let next = crate::TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: 0 };
        let other_paragraph = StoredBodySelection::capture(content, next, next, text).unwrap();
        let other_bytes = StoredBodySelection::capture(DocumentContentFingerprint::of(b"changed"), at(0), at(0), text).unwrap();
        for stale in [moved, range, other_paragraph, other_bytes] {
            assert!(!selection.matches_body_caret(&stale), "{stale:?}");
        }
        assert!(!StoredRectangleSet::cleared(fingerprint).matches_body_caret(&caret));
        assert_eq!(StoredRectangleSet::cleared(fingerprint).active(), None);
    }

    #[test]
    fn rectangle_set_restores_click_order_and_rejects_stale_scope() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        let mut workspaces = WorkspaceStore::open(root).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "여러 사각형" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        let other = workspaces.state().active_workspace().unwrap();
        assert_ne!(workspace, other);
        for name in ["set.hwp", "set.hwpx"] {
            let source = root.join(name);
            let copy = root.join(format!("copy-{name}"));
            fs::write(&source, b"saved rectangles").unwrap();
            fs::write(&copy, b"saved rectangles").unwrap();
            let store = ViewPreferencesStore::open_document(root, workspace, &source).unwrap();
            let fingerprint = store.cell_document_fingerprint(b"saved rectangles").unwrap();
            let candidates: Vec<_> = (1..=6).map(owner).collect();
            let clicked = [owner(5), owner(1), owner(3)];

            // Counts outside 4..=32, unknown owners and repeated clicks never produce a record.
            let many: Vec<_> = (0..=MAX_RECTANGLE_SET).map(owner).collect();
            assert!(StoredRectangleSet::capture(fingerprint, 0, &candidates[..3], &candidates[..2]).is_none());
            assert!(StoredRectangleSet::capture(fingerprint, 0, &many, &many[..2]).is_none());
            assert!(StoredRectangleSet::capture(fingerprint, 0, &candidates, &[]).is_none());
            assert!(StoredRectangleSet::capture(fingerprint, 0, &candidates, &[owner(1), owner(9)]).is_none());
            assert!(StoredRectangleSet::capture(fingerprint, 0, &candidates, &[owner(1), owner(1)]).is_none());
            let repeated = [owner(1), owner(2), owner(2), owner(4)];
            assert!(StoredRectangleSet::capture(fingerprint, 0, &repeated, &repeated[..1]).is_none());
            let full: Vec<_> = (0..MAX_RECTANGLE_SET).rev().map(owner).collect();
            let all = StoredRectangleSet::capture(fingerprint, 2, &many[..MAX_RECTANGLE_SET], &full).unwrap();
            assert_eq!(all.len(), MAX_RECTANGLE_SET);
            assert_eq!(all.restore(fingerprint, 2, &many[..MAX_RECTANGLE_SET]),
                Some((0..MAX_RECTANGLE_SET).rev().collect::<Vec<_>>()));

            let selection = StoredRectangleSet::capture(fingerprint, 0, &candidates, &clicked).unwrap();
            assert!(selection.has_target() && selection.page() == 0 && selection.len() == 3);
            assert_eq!(selection.restore(fingerprint, 0, &candidates), Some(vec![4, 0, 2]));
            let reordered: Vec<_> = candidates.iter().rev().copied().collect();
            assert_eq!(selection.restore(fingerprint, 0, &reordered), Some(vec![1, 5, 3]));
            assert_eq!(selection.restore(fingerprint, 1, &candidates), None);
            assert_eq!(selection.restore(fingerprint, 0, &candidates[..5]), None);
            let replaced: Vec<_> = [1, 2, 4, 6, 7, 8].map(owner).to_vec();
            assert_eq!(selection.restore(fingerprint, 0, &replaced), None);
            assert_eq!(selection.restore(store.cell_document_fingerprint(b"changed").unwrap(), 0, &candidates), None);

            let empty = store.load_rectangle_set_view().unwrap();
            assert!(empty.value().is_none());
            for foreign in [
                ViewPreferencesStore::open_document(root, other, &source).unwrap(),
                ViewPreferencesStore::open_document(root, workspace, &copy).unwrap(),
            ] {
                let foreign_fingerprint = foreign.cell_document_fingerprint(b"saved rectangles").unwrap();
                assert_eq!(selection.restore(foreign_fingerprint, 0, &candidates), None);
                let foreign_empty = foreign.load_rectangle_set_view().unwrap();
                assert!(matches!(foreign.save_rectangle_set_view(&foreign_empty, selection.clone()),
                    Err(ViewPreferencesError::Conflict)));
                assert!(foreign.load_rectangle_set_view().unwrap().value().is_none());
            }
            store.save_rectangle_set_view(&empty, selection.clone()).unwrap();
            assert!(matches!(store.save_rectangle_set_view(&empty, all.clone()), Err(ViewPreferencesError::Conflict)));
            let saved = ViewPreferencesStore::open_document(root, workspace, &source).unwrap()
                .load_rectangle_set_view().unwrap();
            assert_eq!(saved.value(), Some(selection.clone()));
            // The ordinary document view record is a separate file and stays untouched.
            assert!(store.load().unwrap().document_state().is_none());

            // A reader may keep the record open; a blocked replacement keeps the last valid order.
            let target = store.target.with_extension(EXTENSION);
            let published = fs::read(&target).unwrap();
            let handle = fs::OpenOptions::new().read(true).share_mode(1).open(&target).unwrap();
            let failure = store.save_rectangle_set_view(&saved, all.clone()).unwrap_err();
            assert!(matches!(&failure, ViewPreferencesError::Publish(error)
                if matches!(error.raw_os_error(), Some(5 | 32))), "{failure:?}");
            assert_eq!(fs::read(&target).unwrap(), published);
            drop(handle);
            store.save_rectangle_set_view(&saved, all.clone()).unwrap();
            let replaced_record = store.load_rectangle_set_view().unwrap();
            assert_eq!(replaced_record.value(), Some(all.clone()));

            let cleared = StoredRectangleSet::cleared(fingerprint);
            assert!(!cleared.has_target() && cleared.is_empty());
            assert_eq!(cleared.restore(fingerprint, 0, &candidates), None);
            store.save_rectangle_set_view(&replaced_record, cleared.clone()).unwrap();
            assert_eq!(store.load_rectangle_set_view().unwrap().value(), Some(cleared));

            // Hand-edited duplicates, an impossible count and a future schema are all refused on read.
            let valid: serde_json::Value = serde_json::from_slice(&published).unwrap();
            assert_eq!(valid["schema"], 1);
            let mut duplicate = valid.clone();
            duplicate["selection"]["order"][1] = valid["selection"]["order"][0].clone();
            let mut impossible = valid.clone();
            impossible["selection"]["eligible"] = 2.into();
            for invalid in [duplicate, impossible] {
                fs::write(&target, serde_json::to_vec(&invalid).unwrap()).unwrap();
                assert!(matches!(store.load_rectangle_set_view(), Err(ViewPreferencesError::Conflict)));
            }
            let mut future = valid;
            future["schema"] = 2.into();
            fs::write(&target, serde_json::to_vec(&future).unwrap()).unwrap();
            assert!(matches!(store.load_rectangle_set_view(), Err(ViewPreferencesError::UnsupportedSchema(2))));
            assert_eq!(fs::read(&source).unwrap(), b"saved rectangles");
        }
    }
}
