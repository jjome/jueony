use super::{footnote_view::ScopedSelectionSnapshot, *};
use crate::field_editing::{BodyField, CellInputField};

const EXTENSION: &str = "input-field.json";
const CELL_EXTENSION: &str = "cell-input-field.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FieldViewKind {
    BodyInputField,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputFieldView {
    kind: FieldViewKind,
    fingerprint: CellDocumentFingerprint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generation: Option<ViewSourceGeneration>,
    section: usize,
    paragraph: usize,
    control: usize,
    field_id: u32,
    start: usize,
    end: usize,
    value_fingerprint: DocumentContentFingerprint,
    anchor: usize,
    focus: usize,
}

impl InputFieldView {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        field: &BodyField, range: (usize, usize),
    ) -> Option<Self> {
        let value = editor.body_field_view_text(version, field.address).ok()?;
        if value != field.value || !editor.body_fields(version).ok()?.iter().any(|current| current == field)
            || !value.is_char_boundary(range.0) || !value.is_char_boundary(range.1)
        {
            return None;
        }
        Some(Self {
            kind: FieldViewKind::BodyInputField, fingerprint, generation: None,
            section: field.address.anchor.section, paragraph: field.address.anchor.index,
            control: field.address.control, field_id: field.address.field_id,
            start: field.range.bytes.start, end: field.range.bytes.end,
            value_fingerprint: DocumentContentFingerprint::of(value.as_bytes()),
            anchor: range.0, focus: range.1,
        })
    }

    pub fn bind_generation(mut self, generation: ViewSourceGeneration) -> Self {
        self.generation = Some(generation);
        self
    }

    pub fn restore_bound(
        self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        editor: &crate::Jueony, version: crate::DocumentVersion, field: &BodyField,
    ) -> Option<(usize, usize)> {
        let range = (self.anchor, self.focus);
        (Self::capture(fingerprint, editor, version, field, range)?.bind_generation(generation) == self).then_some(range)
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        field: &BodyField,
    ) -> Option<(usize, usize)> {
        let range = (self.anchor, self.focus);
        (Self::capture(fingerprint, editor, version, field, range)? == self).then_some(range)
    }
}

pub type InputFieldViewSnapshot = ScopedSelectionSnapshot<InputFieldView>;

/// Uses its own scoped record so older versions can still read existing views.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellInputFieldView {
    fingerprint: CellDocumentFingerprint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generation: Option<ViewSourceGeneration>,
    section: usize,
    body_paragraph: usize,
    table_control: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    owners: Vec<crate::view_preferences::NestedTableOwner>,
    row: u16,
    column: u16,
    cell_paragraph: usize,
    field_control: usize,
    field_id: u32,
    start: usize,
    end: usize,
    value_fingerprint: DocumentContentFingerprint,
    anchor: usize,
    focus: usize,
}

impl CellInputFieldView {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, field: &CellInputField<'_>, range: (usize, usize),
    ) -> Option<Self> {
        Self::capture_with_owners(fingerprint, field, &[], range)
    }

    pub fn capture_at(
        fingerprint: CellDocumentFingerprint, field: &CellInputField<'_>, path: &crate::view_preferences::CellTablePath,
        range: (usize, usize),
    ) -> Option<Self> {
        (path.root() == field.address.paragraph.table).then_some(())?;
        Self::capture_with_owners(fingerprint, field, path.owners(), range)
    }

    pub fn capture_bound(
        fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, field: &CellInputField<'_>,
        path: &CellTablePath, range: (usize, usize),
    ) -> Option<Self> {
        let mut selection = Self::capture_at(fingerprint, field, path, range)?;
        selection.generation = Some(generation);
        Some(selection)
    }

    pub fn restore_bound(
        self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        field: &CellInputField<'_>, path: &CellTablePath,
    ) -> Option<(usize, usize)> {
        let range = (self.anchor, self.focus);
        (Self::capture_bound(fingerprint, generation, field, path, range)? == self).then_some(range)
    }

    fn capture_with_owners(
        fingerprint: CellDocumentFingerprint, field: &CellInputField<'_>,
        owners: &[crate::view_preferences::NestedTableOwner], range: (usize, usize),
    ) -> Option<Self> {
        if !field.value.is_char_boundary(range.0) || !field.value.is_char_boundary(range.1) {
            return None;
        }
        let owner = field.address.paragraph;
        Some(Self {
            fingerprint, generation: None, section: owner.table.anchor.section, body_paragraph: owner.table.anchor.index,
            table_control: owner.table.control, owners: owners.to_vec(), row: owner.row, column: owner.column,
            cell_paragraph: owner.paragraph, field_control: field.address.control, field_id: field.address.field_id,
            start: field.bytes.start, end: field.bytes.end,
            value_fingerprint: DocumentContentFingerprint::of(field.value.as_bytes()),
            anchor: range.0, focus: range.1,
        })
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, field: &CellInputField<'_>,
    ) -> Option<(usize, usize)> {
        let range = (self.anchor, self.focus);
        (Self::capture(fingerprint, field, range)? == self).then_some(range)
    }

    pub fn restore_at(
        self, fingerprint: CellDocumentFingerprint, field: &CellInputField<'_>, path: &crate::view_preferences::CellTablePath,
    ) -> Option<(usize, usize)> {
        let range = (self.anchor, self.focus);
        (Self::capture_at(fingerprint, field, path, range)? == self).then_some(range)
    }
}

pub type CellInputFieldViewSnapshot = ScopedSelectionSnapshot<CellInputFieldView>;

impl ViewPreferencesStore {
    pub fn load_cell_input_field_view(&self) -> Result<CellInputFieldViewSnapshot, ViewPreferencesError> {
        self.load_scoped_selection(CELL_EXTENSION, |selection: &CellInputFieldView| {
            selection.fingerprint.scope == self.cell_scope()
        })
    }

    pub fn save_cell_input_field_view(
        &self, expected: &CellInputFieldViewSnapshot, selection: CellInputFieldView,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(CELL_EXTENSION, expected, selection)
    }

    pub fn load_input_field_view(&self) -> Result<InputFieldViewSnapshot, ViewPreferencesError> {
        self.load_scoped_selection(EXTENSION, |selection: &InputFieldView| {
            selection.fingerprint.scope == self.cell_scope()
        })
    }

    pub fn save_input_field_view(
        &self, expected: &InputFieldViewSnapshot, selection: InputFieldView,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(EXTENSION, expected, selection)
    }
}
