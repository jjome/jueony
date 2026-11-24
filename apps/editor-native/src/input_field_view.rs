use super::{footnote_view::ScopedSelectionSnapshot, *};
use crate::field_editing::BodyField;

const EXTENSION: &str = "input-field.json";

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
            kind: FieldViewKind::BodyInputField, fingerprint,
            section: field.address.anchor.section, paragraph: field.address.anchor.index,
            control: field.address.control, field_id: field.address.field_id,
            start: field.range.bytes.start, end: field.range.bytes.end,
            value_fingerprint: DocumentContentFingerprint::of(value.as_bytes()),
            anchor: range.0, focus: range.1,
        })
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

impl ViewPreferencesStore {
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
