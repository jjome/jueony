//! N014: the confirmed read-only selection in a text box story inside a table cell.
use super::*;
use crate::CellTextBoxAddress;
use super::text_box_view::TextBoxView;

const EXTENSION: &str = "cell-text-box.json";

/// A directed selection bound to the clean file, the exact cell text box owner and its whole story.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CellTextBoxView {
    fingerprint: CellDocumentFingerprint,
    /// Section, table paragraph, table control, cell, cell paragraph, shape control.
    owner: [u32; 6],
    text: DocumentContentFingerprint,
    anchor: u32,
    focus: u32,
}

fn owner_key(owner: CellTextBoxAddress) -> Option<[u32; 6]> {
    let narrow = |value: usize| u32::try_from(value).ok();
    Some([
        narrow(owner.table.anchor.section)?, narrow(owner.table.anchor.index)?, narrow(owner.table.control)?,
        narrow(owner.cell)?, narrow(owner.paragraph)?, narrow(owner.control)?,
    ])
}

impl CellTextBoxView {
    /// `text` joins the story paragraphs with CR LF; `range` is in UTF-8 bytes of that text.
    pub fn capture(
        fingerprint: CellDocumentFingerprint, owner: CellTextBoxAddress, text: &str, range: (usize, usize),
    ) -> Option<Self> {
        let valid = if text.contains("\r\n") {
            TextBoxView::story_range_is_valid(text, range)
        } else {
            text.is_char_boundary(range.0) && text.is_char_boundary(range.1) && !text.chars().any(char::is_control)
        };
        if !valid {
            return None;
        }
        Some(Self {
            fingerprint, owner: owner_key(owner)?, text: DocumentContentFingerprint::of(text.as_bytes()),
            anchor: range.0.try_into().ok()?, focus: range.1.try_into().ok()?,
        })
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, owner: CellTextBoxAddress, text: &str,
    ) -> Option<(usize, usize)> {
        let range = (self.anchor as usize, self.focus as usize);
        (Self::capture(fingerprint, owner, text, range)? == self).then_some(range)
    }
}

pub type CellTextBoxViewSnapshot = footnote_view::ScopedSelectionSnapshot<CellTextBoxView>;

impl ViewPreferencesStore {
    pub fn load_cell_text_box_view(&self) -> Result<CellTextBoxViewSnapshot, ViewPreferencesError> {
        self.load_scoped_selection(EXTENSION, |selection: &CellTextBoxView| {
            selection.fingerprint.scope == self.cell_scope()
        })
    }

    pub fn save_cell_text_box_view(
        &self, expected: &CellTextBoxViewSnapshot, selection: CellTextBoxView,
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
    use crate::{BodyObjectAddress, DocumentFormat};

    const CELL_TEXT_BOX: &[u8] = include_bytes!("../tests/fixtures/cell-text-box.hwpx");

    #[test]
    fn cell_text_box_story_is_read_edited_and_its_view_restored_in_both_formats() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        let mut workspaces = WorkspaceStore::open(root).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "셀 글상자" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        let other = workspaces.state().active_workspace().unwrap();
        let mut editor = crate::open();
        let seed = editor.open_document(CELL_TEXT_BOX).unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(seed, format).unwrap();
            let source = root.join(format!("cell.{extension}"));
            std::fs::write(&source, &bytes).unwrap();
            let version = editor.open_document(&bytes).unwrap();
            let page = editor.page_layout(version, 0..1).unwrap().pages.remove(0);
            assert!(page.text_boxes.is_empty(), "{format:?}");
            let [item] = page.cell_text_boxes.as_slice() else { panic!("{format:?}: one cell text box") };
            let owner = item.owner;
            assert_eq!(item.story_paragraphs, Some(1), "{format:?}");
            assert_eq!(editor.cell_text_box_text(version, owner, 0), Ok("가😀다"));
            assert!(editor.cell_text_box_text(version, owner, 1).is_err());

            // The saved read-only selection is bound to file, owner and text.
            let store = ViewPreferencesStore::open_document(root, workspace, &source).unwrap();
            let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
            let reverse = ("가😀".len(), 0);
            assert!(CellTextBoxView::capture(fingerprint, owner, "가😀다", (1, 0)).is_none(), "split scalar");
            let view = CellTextBoxView::capture(fingerprint, owner, "가😀다", reverse).unwrap();
            let empty = store.load_cell_text_box_view().unwrap();
            store.save_cell_text_box_view(&empty, view).unwrap();
            let saved = ViewPreferencesStore::open_document(root, workspace, &source).unwrap()
                .load_cell_text_box_view().unwrap().value().unwrap();
            assert_eq!(saved.restore(fingerprint, owner, "가😀다"), Some(reverse), "{format:?}");
            assert_eq!(saved.restore(fingerprint, owner, "나😀다"), None);
            assert_eq!(saved.restore(fingerprint, CellTextBoxAddress { cell: owner.cell + 1, ..owner }, "가😀다"), None);
            let shifted = CellTextBoxAddress { table: BodyObjectAddress { control: owner.table.control + 1, ..owner.table }, ..owner };
            assert_eq!(saved.restore(fingerprint, shifted, "가😀다"), None);
            assert_eq!(saved.restore(store.cell_document_fingerprint(b"changed").unwrap(), owner, "가😀다"), None);
            let foreign = ViewPreferencesStore::open_document(root, other, &source).unwrap();
            assert_eq!(saved.restore(foreign.cell_document_fingerprint(&bytes).unwrap(), owner, "가😀다"), None);
            assert!(matches!(foreign.save_cell_text_box_view(&foreign.load_cell_text_box_view().unwrap(), view),
                Err(ViewPreferencesError::Conflict)));

            // One recorded edit through the facade, undone as one step.
            let edited = editor.replace_cell_text_box_text(version, owner, 0, 0.."가".len(), "나").unwrap();
            assert_ne!(edited, version);
            assert_eq!(editor.cell_text_box_text(edited, owner, 0), Ok("나😀다"));
            let reopened = editor.open_document(&editor.encode_document(edited, format).unwrap()).unwrap();
            assert_eq!(editor.cell_text_box_text(reopened, owner, 0), Ok("나😀다"), "{format:?}");
            let undone = editor.undo(edited).unwrap();
            assert_eq!(editor.cell_text_box_text(undone, owner, 0), Ok("가😀다"), "{format:?}");
            assert_eq!(editor.replace_cell_text_box_text(undone, owner, 0, 0..1, "x"), Err(crate::DocumentError::InvalidRange));
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{format:?}");
        }
    }
}
