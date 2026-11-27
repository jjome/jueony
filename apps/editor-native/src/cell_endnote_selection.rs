use super::{footnote_view::ScopedSelectionSnapshot, *};
use rhwp_wrap::DirectCellEndnoteText;

const EXTENSION: &str = "cell-endnote-selection.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellEndnoteSelection {
    fingerprint: CellDocumentFingerprint,
    generation: ViewSourceGeneration,
    cell: crate::CellParagraph,
    note_control: usize,
    note_paragraph: usize,
    text: DocumentContentFingerprint,
    anchor: usize,
    focus: usize,
}

impl CellEndnoteSelection {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        source: DirectCellEndnoteText<'_>, range: (usize, usize),
    ) -> Option<Self> {
        if source.text.is_empty() || source.text.chars().any(char::is_control)
            || !source.contains_selection(range.0, range.1)
        {
            return None;
        }
        Some(Self {
            fingerprint, generation, cell: crate::adapters::app_cell(source.address.cell),
            note_control: source.address.control, note_paragraph: source.address.paragraph,
            text: DocumentContentFingerprint::of(source.text.as_bytes()),
            anchor: range.0, focus: range.1,
        })
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        source: DirectCellEndnoteText<'_>,
    ) -> Option<(usize, usize)> {
        let range = (self.anchor, self.focus);
        (Self::capture(fingerprint, generation, source, range)? == self).then_some(range)
    }
}

pub type CellEndnoteSelectionSnapshot = ScopedSelectionSnapshot<CellEndnoteSelection>;

impl ViewPreferencesStore {
    pub fn load_cell_endnote_selection(&self) -> Result<CellEndnoteSelectionSnapshot, ViewPreferencesError> {
        self.load_scoped_selection(EXTENSION, |selection: &CellEndnoteSelection| {
            selection.fingerprint.scope == self.cell_scope()
        })
    }

    pub fn save_cell_endnote_selection(
        &self, expected: &CellEndnoteSelectionSnapshot, selection: CellEndnoteSelection,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(EXTENSION, expected, selection)
    }
}
