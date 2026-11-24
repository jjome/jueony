//! User paragraph-style number assignments. The host chooses
//! how to present or confirm a number action before calling this model.

use std::{path::PathBuf, sync::Arc};

use super::Jueony;
use crate::{
    DocumentError, DocumentVersion, Paragraph,
    workspaces::{WorkspaceId, WorkspaceStore},
};

#[cfg_attr(windows, derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StyleChoice {
    pub id: u8,
    pub name: String,
}

#[derive(Debug)]
pub struct AssignmentChange {
    pub digit: u8,
    pub expected: Option<u8>,
    pub replacement: Option<StyleChoice>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShortcutError {
    ScopeChanged,
    WorkspaceUnavailable,
    InvalidDigit,
    SlotChanged,
    StyleUnavailable,
    AlreadyAssigned,
    Unassigned,
    Document(DocumentError),
}

/// An approval tied to one editor, document revision and active workspace.
/// It can advance only through an application performed by this instance.
#[derive(Clone, Debug)]
pub struct UserStyleShortcuts {
    owner: Arc<()>,
    version: DocumentVersion,
    profile: PathBuf,
    workspace: WorkspaceId,
    workspace_revision: u64,
    slots: [Option<StyleChoice>; 10],
}

impl UserStyleShortcuts {
    #[cfg(windows)]
    pub fn saved_slots(&self) -> [Option<StyleChoice>; 10] {
        self.slots.clone()
    }

    #[cfg(windows)]
    pub fn restore_slots(
        &mut self, editor: &Jueony, store: &mut WorkspaceStore, version: DocumentVersion,
        slots: &[Option<StyleChoice>; 10],
    ) -> Result<(), ShortcutError> {
        let catalog = self.checked_catalog(editor, store, version)?;
        let mut assigned = [false; 256];
        for style in slots.iter().flatten() {
            validate_style(&catalog, style)?;
            if std::mem::replace(&mut assigned[usize::from(style.id)], true) {
                return Err(ShortcutError::AlreadyAssigned);
            }
        }
        self.slots = slots.clone();
        Ok(())
    }

    pub fn capture(
        editor: &Jueony, store: &mut WorkspaceStore, version: DocumentVersion,
    ) -> Result<Self, ShortcutError> {
        editor.paragraph_style_declarations(version).map_err(ShortcutError::Document)?;
        store.refresh().map_err(|_| ShortcutError::WorkspaceUnavailable)?;
        let state = store.state();
        Ok(Self {
            owner: editor.identity.clone(),
            version,
            profile: store.directory().to_owned(),
            workspace: state.active_workspace().ok_or(ShortcutError::WorkspaceUnavailable)?,
            workspace_revision: state.revision(),
            slots: std::array::from_fn(|_| None),
        })
    }

    /// Compare the slot against the ID shown when the user chose to make a change.
    /// A missing replacement clears the approved slot.
    pub fn replace(
        &mut self, editor: &Jueony, store: &mut WorkspaceStore, version: DocumentVersion,
        change: AssignmentChange,
    ) -> Result<(), ShortcutError> {
        let catalog = self.checked_catalog(editor, store, version)?;
        let index = digit_index(change.digit)?;
        let current = self.slots[index].as_ref().map(|style| style.id);
        if current != change.expected {
            return Err(ShortcutError::SlotChanged);
        }
        if let Some(choice) = &change.replacement {
            validate_style(&catalog, choice)?;
            if self.slots.iter().enumerate().any(|(other, slot)| {
                other != index && slot.as_ref().is_some_and(|style| style.id == choice.id)
            }) {
                return Err(ShortcutError::AlreadyAssigned);
            }
        }
        self.slots[index] = change.replacement;
        Ok(())
    }

    pub fn claims(&self, editor: &Jueony, version: DocumentVersion, digit: u8) -> bool {
        Arc::ptr_eq(&self.owner, &editor.identity)
            && self.version.document == version.document
            && self.slots.get(usize::from(digit)).is_some_and(Option::is_some)
    }

    pub fn choices(
        &self, editor: &Jueony, store: &mut WorkspaceStore, version: DocumentVersion,
    ) -> Result<Vec<StyleChoice>, ShortcutError> {
        let catalog = self.checked_catalog(editor, store, version)?;
        Ok(catalog.iter().filter_map(|(id, name)| {
            let choice = StyleChoice { id: *id, name: name.clone() };
            validate_style(&catalog, &choice).ok().map(|_| choice)
        }).collect())
    }

    pub fn assignment(
        &self, editor: &Jueony, store: &mut WorkspaceStore, version: DocumentVersion, digit: u8,
    ) -> Result<Option<&StyleChoice>, ShortcutError> {
        self.checked_catalog(editor, store, version)?;
        Ok(self.slots[digit_index(digit)?].as_ref())
    }

    /// Apply an assigned digit using the ordinary body style edit and history.
    pub fn apply(
        &mut self, editor: &mut Jueony, store: &mut WorkspaceStore, version: DocumentVersion,
        digit: u8, paragraph: Paragraph,
    ) -> Result<DocumentVersion, ShortcutError> {
        let catalog = self.checked_catalog(editor, store, version)?;
        let style = self.slots[digit_index(digit)?].as_ref().ok_or(ShortcutError::Unassigned)?;
        validate_style(&catalog, style)?;
        let next = editor.set_paragraph_style(version, paragraph, style.id)
            .map_err(ShortcutError::Document)?;
        self.version = next;
        Ok(next)
    }

    fn checked_catalog(
        &self, editor: &Jueony, store: &mut WorkspaceStore, version: DocumentVersion,
    ) -> Result<Vec<(u8, String)>, ShortcutError> {
        if !Arc::ptr_eq(&self.owner, &editor.identity) || version != self.version
            || store.directory() != self.profile.as_path()
        {
            return Err(ShortcutError::ScopeChanged);
        }
        store.refresh().map_err(|_| ShortcutError::WorkspaceUnavailable)?;
        let state = store.state();
        if state.active_workspace() != Some(self.workspace) || state.revision() != self.workspace_revision {
            return Err(ShortcutError::ScopeChanged);
        }
        editor.paragraph_style_declarations(version).map_err(|error| match error {
            DocumentError::StaleVersion | DocumentError::DocumentNotFound => ShortcutError::ScopeChanged,
            other => ShortcutError::Document(other),
        })
    }
}

fn digit_index(digit: u8) -> Result<usize, ShortcutError> {
    if digit > 9 {
        return Err(ShortcutError::InvalidDigit);
    }
    Ok(usize::from(digit))
}

fn validate_style(styles: &[(u8, String)], choice: &StyleChoice) -> Result<(), ShortcutError> {
    let name = choice.name.as_str();
    let default_name = matches!(name, "바탕글" | "본문")
        || name.strip_prefix("개요 ")
            .and_then(|level| level.parse::<u8>().ok())
            .is_some_and(|level| (1..=8).contains(&level));
    if choice.id == 0 || name.trim().is_empty() || default_name {
        return Err(ShortcutError::StyleUnavailable);
    }
    let mut named = styles.iter().filter(|(_, label)| label == name);
    if named.next().is_some_and(|(id, _)| *id == choice.id) && named.next().is_none() {
        Ok(())
    } else {
        Err(ShortcutError::StyleUnavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentFormat, ReplaceText, TextRange, open, workspaces::WorkspaceCommand};
    use std::io::{Cursor, Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

    fn rename_fixture_style(bytes: &[u8], original: &str, replacement: &str) -> Vec<u8> {
        let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            if entry.name() != "Contents/header.xml" {
                output.raw_copy_file(entry).unwrap();
                continue;
            }
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let name = format!(r#" name="{original}""#);
            assert_eq!(xml.matches(&name).count(), 1);
            let xml = xml.replace(&name, &format!(r#" name="{replacement}""#));
            output.start_file(entry.name(), SimpleFileOptions::default()).unwrap();
            output.write_all(xml.as_bytes()).unwrap();
        }
        output.finish().unwrap().into_inner()
    }

    #[test]
    fn n013_session_bindings_replace_and_roundtrip_both_formats() {
        let profile = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(profile.path()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        let workspace_revision = store.state().revision();
        let scratch = tempfile::tempdir().unwrap();

        let mut seed = open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = seed.create_document().unwrap();
        let (version, first) = seed.create_paragraph_style(blank, 0, "N013 first").unwrap();
        let (version, second) = seed.create_paragraph_style(version, 0, "N013 second").unwrap();
        let version = seed.replace_text(ReplaceText {
            version, range: TextRange { paragraph, bytes: 0..0 }, replacement: "합성🙂 원문",
        }).unwrap();
        let first = StyleChoice { id: first, name: "N013 first".into() };
        let second = StyleChoice { id: second, name: "N013 second".into() };
        let change = |digit, expected, replacement| AssignmentChange { digit, expected, replacement };
        let xml = seed.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let duplicate = rename_fixture_style(&xml, "N013 second", "N013 first");

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(version, format).unwrap();
            let input = scratch.path().join(format!("source.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            let mut editor = open();
            let source = editor.open_file(input.clone()).unwrap();
            let before = editor.encode_document(source, format).unwrap();
            let mut keys = UserStyleShortcuts::capture(&editor, &mut store, source).unwrap();
            let default = StyleChoice { id: 0, name: "바탕글".into() };
            assert_eq!(keys.replace(&editor, &mut store, source, change(2, None, Some(default))),
                Err(ShortcutError::StyleUnavailable));
            let missing = StyleChoice { id: u8::MAX, name: "N013 deleted".into() };
            assert_eq!(keys.replace(&editor, &mut store, source, change(2, None, Some(missing))),
                Err(ShortcutError::StyleUnavailable));
            assert_eq!(keys.assignment(&editor, &mut store, source, 10), Err(ShortcutError::InvalidDigit));

            keys.replace(&editor, &mut store, source, change(1, None, Some(first.clone()))).unwrap();
            assert_eq!(keys.replace(&editor, &mut store, source, change(2, None, Some(first.clone()))),
                Err(ShortcutError::AlreadyAssigned));
            assert_eq!(keys.replace(&editor, &mut store, source, change(1, None, Some(second.clone()))),
                Err(ShortcutError::SlotChanged));
            assert_eq!(keys.assignment(&editor, &mut store, source, 1).unwrap(), Some(&first));
            keys.replace(&editor, &mut store, source, change(1, Some(first.id), Some(second.clone()))).unwrap();
            keys.replace(&editor, &mut store, source, change(2, None, Some(first.clone()))).unwrap();
            keys.replace(&editor, &mut store, source, change(2, Some(first.id), None)).unwrap();
            assert_eq!(keys.apply(&mut editor, &mut store, source, 2, paragraph), Err(ShortcutError::Unassigned));
            assert_eq!(editor.encode_document(source, format).unwrap(), before);

            let applied = keys.apply(&mut editor, &mut store, source, 1, paragraph).unwrap();
            assert_eq!(applied.revision, source.revision + 1);
            assert_eq!(keys.apply(&mut editor, &mut store, applied, 1, paragraph), Ok(applied));
            let copy = scratch.path().join(format!("applied.{ext}"));
            editor.save_new_file(applied, copy.clone()).unwrap();
            let mut reader = open();
            let saved = reader.open_file(copy).unwrap();
            assert_eq!(reader.paragraph(saved, paragraph), Ok("합성🙂 원문"));
            assert_eq!(reader.paragraph_style(saved, paragraph), Ok(second.id));
            assert_eq!(reader.paragraph_style_declarations(saved).unwrap(),
                editor.paragraph_style_declarations(applied).unwrap());
            let undone = editor.undo(applied).unwrap();
            assert_eq!(editor.paragraph_style(undone, paragraph), Ok(0));
            assert_eq!(keys.apply(&mut editor, &mut store, undone, 1, paragraph), Err(ShortcutError::ScopeChanged));

            let duplicate = editor.open_document(&duplicate).unwrap();
            let duplicate_bytes = editor.encode_document(duplicate, format).unwrap();
            let duplicate = editor.open_document(&duplicate_bytes).unwrap();
            let before = editor.encode_document(duplicate, format).unwrap();
            let mut ambiguous = UserStyleShortcuts::capture(&editor, &mut store, duplicate).unwrap();
            assert_eq!(ambiguous.replace(&editor, &mut store, duplicate, change(1, None, Some(first.clone()))),
                Err(ShortcutError::StyleUnavailable));
            assert_eq!(editor.encode_document(duplicate, format).unwrap(), before);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
        assert_eq!(store.state().revision(), workspace_revision);
    }

    #[test]
    fn n013_session_scope_rejects_external_document_and_workspace_changes() {
        let profile = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(profile.path()).unwrap();
        let mut editor = open();
        let version = editor.create_document().unwrap();
        assert!(matches!(UserStyleShortcuts::capture(&editor, &mut store, version),
            Err(ShortcutError::WorkspaceUnavailable)));
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        let (version, style) = editor.create_paragraph_style(version, 0, "합성 예약").unwrap();
        let choice = StyleChoice { id: style, name: "합성 예약".into() };
        let mut keys = UserStyleShortcuts::capture(&editor, &mut store, version).unwrap();
        keys.replace(&editor, &mut store, version, AssignmentChange {
            digit: 0, expected: None, replacement: Some(choice.clone()),
        }).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let mut another_editor = open();
        let _ = another_editor.create_document().unwrap();
        assert_eq!(keys.apply(&mut another_editor, &mut store, version, 0, paragraph), Err(ShortcutError::ScopeChanged));
        let other_profile = tempfile::tempdir().unwrap();
        let mut other = WorkspaceStore::open(other_profile.path()).unwrap();
        other.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        assert_eq!(keys.apply(&mut editor, &mut other, version, 0, paragraph), Err(ShortcutError::ScopeChanged));
        assert_eq!(keys.assignment(&editor, &mut other, version, 0), Err(ShortcutError::ScopeChanged));
        let other_document = editor.create_document().unwrap();
        assert_eq!(keys.apply(&mut editor, &mut store, other_document, 0, paragraph), Err(ShortcutError::ScopeChanged));

        let renamed = editor.rename_paragraph_style(version, style, "합성 이름 변경").unwrap();
        assert_eq!(keys.apply(&mut editor, &mut store, version, 0, paragraph), Err(ShortcutError::ScopeChanged));
        let mut current = UserStyleShortcuts::capture(&editor, &mut store, renamed).unwrap();
        assert_eq!(current.replace(&editor, &mut store, renamed, AssignmentChange {
            digit: 0, expected: None, replacement: Some(choice),
        }), Err(ShortcutError::StyleUnavailable));
        current.replace(&editor, &mut store, renamed, AssignmentChange {
            digit: 0, expected: None, replacement: Some(StyleChoice { id: style, name: "합성 이름 변경".into() }),
        }).unwrap();
        let mut external = WorkspaceStore::open(profile.path()).unwrap();
        external.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        assert_eq!(current.apply(&mut editor, &mut store, renamed, 0, paragraph), Err(ShortcutError::ScopeChanged));
        assert_eq!(editor.paragraph_style(renamed, paragraph), Ok(0));

        let mut current = UserStyleShortcuts::capture(&editor, &mut store, renamed).unwrap();
        editor.close_document(renamed).unwrap();
        assert_eq!(current.apply(&mut editor, &mut store, renamed, 0, paragraph), Err(ShortcutError::ScopeChanged));
    }
}
