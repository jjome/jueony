//! N014: the confirmed read-only selection in the line of a text box three or more group
//! levels below a root body group.
use super::*;
use crate::DeepGroupTextHit;

const EXTENSION: &str = "deep-group-text-box.json";
/// The most group levels a stored path may cross.
pub const MAX_DEEP_GROUP_LEVELS: usize = 8;

/// A directed selection bound to the clean file, the root group, the child path and the line.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DeepGroupTextBoxView {
    fingerprint: CellDocumentFingerprint,
    /// Section, paragraph and control of the root group.
    group: [u32; 3],
    path: Vec<u32>,
    text: DocumentContentFingerprint,
    anchor: u32,
    focus: u32,
}

impl DeepGroupTextBoxView {
    /// `range` is in UTF-8 bytes of `text`, the whole plain line.
    pub fn capture(
        fingerprint: CellDocumentFingerprint, hit: &DeepGroupTextHit, text: &str, range: (usize, usize),
    ) -> Option<Self> {
        let narrow = |value: usize| u32::try_from(value).ok();
        if !(3..=MAX_DEEP_GROUP_LEVELS).contains(&hit.path.len()) || text.is_empty()
            || text.chars().any(char::is_control) || range.0.max(range.1) > text.len()
            || !text.is_char_boundary(range.0) || !text.is_char_boundary(range.1)
        {
            return None;
        }
        Some(Self {
            fingerprint,
            group: [narrow(hit.group.anchor.section)?, narrow(hit.group.anchor.index)?, narrow(hit.group.control)?],
            path: hit.path.iter().map(|&index| narrow(index)).collect::<Option<_>>()?,
            text: DocumentContentFingerprint::of(text.as_bytes()),
            anchor: narrow(range.0)?,
            focus: narrow(range.1)?,
        })
    }

    pub fn restore(
        &self, fingerprint: CellDocumentFingerprint, hit: &DeepGroupTextHit, text: &str,
    ) -> Option<(usize, usize)> {
        let range = (self.anchor as usize, self.focus as usize);
        (Self::capture(fingerprint, hit, text, range).as_ref() == Some(self)).then_some(range)
    }
}

pub type DeepGroupTextBoxViewSnapshot = footnote_view::ScopedSelectionSnapshot<DeepGroupTextBoxView>;

impl ViewPreferencesStore {
    pub fn load_deep_group_text_box_view(&self) -> Result<DeepGroupTextBoxViewSnapshot, ViewPreferencesError> {
        self.load_scoped_selection(EXTENSION, |selection: &DeepGroupTextBoxView| {
            selection.fingerprint.scope == self.cell_scope()
        })
    }

    pub fn save_deep_group_text_box_view(
        &self, expected: &DeepGroupTextBoxViewSnapshot, selection: DeepGroupTextBoxView,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(EXTENSION, expected, selection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::{WorkspaceCommand, WorkspaceStore};
    use crate::{BodyObjectAddress, PageRect};

    fn hit(path: Vec<usize>) -> DeepGroupTextHit {
        DeepGroupTextHit {
            group: BodyObjectAddress { anchor: Paragraph { section: 0, index: 1 }, control: 0 },
            path, utf16: 0..5, bounds: PageRect { x: 10.0, y: 20.0, width: 60.0, height: 12.0 },
        }
    }

    #[test]
    fn n014_deep_group_view_binds_the_root_group_path_and_line() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        let mut workspaces = WorkspaceStore::open(root).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "깊은 그룹" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.join("deep.hwpx");
        std::fs::write(&source, b"saved deep group").unwrap();
        let store = ViewPreferencesStore::open_document(root, workspace, &source).unwrap();
        let fingerprint = store.cell_document_fingerprint(b"saved deep group").unwrap();
        let line = "그룹 표시";
        let range = ("그룹".len(), 0);
        let deep = hit(vec![0, 0, 0]);
        let view = DeepGroupTextBoxView::capture(fingerprint, &deep, line, range).unwrap();
        assert_eq!(view.restore(fingerprint, &deep, line), Some(range));
        assert_eq!(view.restore(fingerprint, &hit(vec![0, 0, 1]), line), None, "another child path");
        assert_eq!(view.restore(fingerprint, &hit(vec![0, 0, 0, 0]), line), None, "a deeper path");
        assert_eq!(view.restore(fingerprint, &deep, "그룹 변경"), None, "another line");
        assert_eq!(view.restore(store.cell_document_fingerprint(b"other").unwrap(), &deep, line), None);
        let mut moved = deep.clone();
        moved.group.control = 1;
        assert_eq!(view.restore(fingerprint, &moved, line), None, "another root group");
        // Two levels belong to the nested view record; partial characters are refused.
        assert!(DeepGroupTextBoxView::capture(fingerprint, &hit(vec![0, 0]), line, range).is_none());
        assert!(DeepGroupTextBoxView::capture(fingerprint, &hit(vec![0; MAX_DEEP_GROUP_LEVELS + 1]), line, range).is_none());
        assert!(DeepGroupTextBoxView::capture(fingerprint, &deep, line, (1, 1)).is_none());

        let empty = store.load_deep_group_text_box_view().unwrap();
        store.save_deep_group_text_box_view(&empty, view.clone()).unwrap();
        assert_eq!(store.load_deep_group_text_box_view().unwrap().value(), Some(view));
        assert_eq!(std::fs::read(&source).unwrap(), b"saved deep group");
    }
}
