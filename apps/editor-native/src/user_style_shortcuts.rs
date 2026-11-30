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
    /// The reviewed institution profile or its workspace changed after the review.
    ProfileChanged,
    /// The institution profile cannot be read or checked.
    ProfileUnavailable,
    Document(DocumentError),
}

/// Why one number declaration of an institution profile can or cannot be bound
/// to a stored paragraph style of the current document.
#[cfg(windows)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DeclaredShortcutStatus {
    /// One stored paragraph style has the declared name and the declared definition.
    Ready(StyleChoice),
    /// The profile declares the same style on more than one number.
    DuplicateDeclaration,
    ProfileDefinitionMissing,
    ProfileDefinitionAmbiguous,
    ProfileCharacterStyle,
    ProfileDefinitionUnsupported,
    DocumentStyleMissing,
    DocumentStyleAmbiguous,
    /// The fallback style and the built-in default names keep their default numbers.
    ReservedStyle,
    /// The stored definition cannot be expressed as a portable definition for comparison.
    DefinitionUnverified,
    /// The shapes, the English name or the next style differ from the profile definition.
    DefinitionDiffers,
}

#[cfg(windows)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeclaredShortcut {
    pub digit: u8,
    pub style_name: String,
    pub status: DeclaredShortcutStatus,
}

/// The slots after binding every declared number. A declared style leaves any
/// other number it held, and numbers the profile does not declare keep theirs.
#[cfg(windows)]
pub fn declared_slots(
    current: &[Option<StyleChoice>; 10], declared: &[(u8, StyleChoice)],
) -> Result<[Option<StyleChoice>; 10], ShortcutError> {
    let mut digits = [false; 10];
    for (digit, style) in declared {
        if std::mem::replace(&mut digits[digit_index(*digit)?], true) {
            return Err(ShortcutError::InvalidDigit);
        }
        if declared.iter().filter(|(_, other)| other.id == style.id).count() != 1 {
            return Err(ShortcutError::AlreadyAssigned);
        }
    }
    let mut next = current.clone();
    for slot in &mut next {
        if slot.as_ref().is_some_and(|held| declared.iter().any(|(_, style)| style.id == held.id)) {
            *slot = None;
        }
    }
    for (digit, style) in declared {
        next[usize::from(*digit)] = Some(style.clone());
    }
    Ok(next)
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

    /// Resolves every number declaration of a reviewed institution profile against
    /// the stored paragraph styles of this revision. Nothing is assigned here.
    #[cfg(windows)]
    pub fn review_declared(
        editor: &Jueony, store: &mut WorkspaceStore, version: DocumentVersion,
        review: &crate::workspaces::StyleGalleryPreview, source: &std::path::Path,
    ) -> Result<Vec<DeclaredShortcut>, ShortcutError> {
        use crate::workspaces::{GalleryShortcutDefinition as Definition, StyleGalleryPreviewError};
        use DeclaredShortcutStatus as Status;

        let catalog = editor.paragraph_style_declarations(version).map_err(|error| match error {
            DocumentError::StaleVersion | DocumentError::DocumentNotFound => ShortcutError::ScopeChanged,
            other => ShortcutError::Document(other),
        })?;
        store.with_reviewed_gallery_shortcuts(review, source, |declarations| {
            declarations.iter().map(|declaration| {
                let repeated = declarations.iter()
                    .filter(|other| other.style_name == declaration.style_name).count() != 1;
                let status = match &declaration.definition {
                    _ if repeated => Status::DuplicateDeclaration,
                    Definition::Missing => Status::ProfileDefinitionMissing,
                    Definition::Ambiguous => Status::ProfileDefinitionAmbiguous,
                    Definition::CharacterStyle => Status::ProfileCharacterStyle,
                    Definition::Unsupported => Status::ProfileDefinitionUnsupported,
                    Definition::Paragraph(expected) => {
                        let mut named = catalog.iter().filter(|(_, name)| declaration.matches_name(name));
                        match (named.next(), named.next()) {
                            (None, _) => Status::DocumentStyleMissing,
                            (Some(_), Some(_)) => Status::DocumentStyleAmbiguous,
                            (Some((id, name)), None) => {
                                let choice = StyleChoice { id: *id, name: name.clone() };
                                if validate_style(&catalog, &choice).is_err() {
                                    Status::ReservedStyle
                                } else {
                                    match editor.host.stored_portable_paragraph_shapes(version, *id) {
                                        Ok(stored) if stored == *expected => Status::Ready(choice),
                                        Ok(_) => Status::DefinitionDiffers,
                                        Err(_) => Status::DefinitionUnverified,
                                    }
                                }
                            }
                        }
                    }
                };
                DeclaredShortcut { digit: declaration.slot, style_name: declaration.style_name.clone(), status }
            }).collect()
        }).map_err(|error| match error {
            StyleGalleryPreviewError::WorkspaceChanged | StyleGalleryPreviewError::SourceChanged =>
                ShortcutError::ProfileChanged,
            _ => ShortcutError::ProfileUnavailable,
        })
    }

    /// Binds every declared number in one step. The slots must still be the ones
    /// shown to the user, and either all declarations are bound or none is.
    #[cfg(windows)]
    pub fn replace_declared(
        &mut self, editor: &Jueony, store: &mut WorkspaceStore, version: DocumentVersion,
        expected: &[Option<StyleChoice>; 10], declared: &[(u8, StyleChoice)],
    ) -> Result<(), ShortcutError> {
        let catalog = self.checked_catalog(editor, store, version)?;
        if &self.slots != expected {
            return Err(ShortcutError::SlotChanged);
        }
        let next = declared_slots(&self.slots, declared)?;
        for (_, style) in declared {
            validate_style(&catalog, style)?;
        }
        self.slots = next;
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
    fn n013_declared_digits_bind_atomically_and_release_moved_styles() {
        let profile = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(profile.path()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        let mut editor = open();
        let version = editor.create_document().unwrap();
        let (version, first) = editor.create_paragraph_style(version, 0, "N013 선언 하나").unwrap();
        let (version, second) = editor.create_paragraph_style(version, 0, "N013 선언 둘").unwrap();
        let (version, third) = editor.create_paragraph_style(version, 0, "N013 기존 배정").unwrap();
        let first = StyleChoice { id: first, name: "N013 선언 하나".into() };
        let second = StyleChoice { id: second, name: "N013 선언 둘".into() };
        let third = StyleChoice { id: third, name: "N013 기존 배정".into() };
        let mut keys = UserStyleShortcuts::capture(&editor, &mut store, version).unwrap();
        for (digit, style) in [(1, &second), (2, &third), (7, &first)] {
            keys.replace(&editor, &mut store, version, AssignmentChange {
                digit, expected: None, replacement: Some(style.clone()),
            }).unwrap();
        }
        let before = keys.saved_slots();
        let declared: [(u8, StyleChoice); 2] = [(2, first.clone()), (3, second.clone())];
        let planned = declared_slots(&before, &declared).unwrap();
        // Declared styles leave the numbers they held; the replaced style falls back to the default action.
        assert_eq!([&planned[1], &planned[7]], [&None, &None]);
        assert_eq!(planned[2].as_ref(), Some(&first));
        assert_eq!(planned[3].as_ref(), Some(&second));
        assert!(planned.iter().flatten().all(|style| style.id != third.id));

        let mut stale = before.clone();
        stale[9] = Some(third.clone());
        assert_eq!(keys.replace_declared(&editor, &mut store, version, &stale, &declared),
            Err(ShortcutError::SlotChanged));
        assert_eq!(keys.replace_declared(&editor, &mut store, version, &before, &[(2, first.clone()), (4, first.clone())]),
            Err(ShortcutError::AlreadyAssigned));
        assert_eq!(keys.replace_declared(&editor, &mut store, version, &before, &[(2, first.clone()), (2, second.clone())]),
            Err(ShortcutError::InvalidDigit));
        assert_eq!(keys.replace_declared(&editor, &mut store, version, &before, &[(10, first.clone())]),
            Err(ShortcutError::InvalidDigit));
        let default = StyleChoice { id: 0, name: "바탕글".into() };
        assert_eq!(keys.replace_declared(&editor, &mut store, version, &before, &[(2, first.clone()), (4, default)]),
            Err(ShortcutError::StyleUnavailable));
        assert_eq!(keys.saved_slots(), before, "a rejected batch leaves every number unchanged");

        keys.replace_declared(&editor, &mut store, version, &before, &declared).unwrap();
        assert_eq!(keys.saved_slots(), planned);
        let paragraph = Paragraph { section: 0, index: 0 };
        let applied = keys.apply(&mut editor, &mut store, version, 3, paragraph).unwrap();
        assert_eq!(editor.paragraph_style(applied, paragraph), Ok(second.id));
        assert_eq!(keys.apply(&mut editor, &mut store, applied, 1, paragraph), Err(ShortcutError::Unassigned));
    }

    #[test]
    fn n013_profile_declarations_resolve_against_stored_definitions_in_both_formats() {
        use serde_json::json;

        let profile = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(profile.path()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            // The institution definition is authored from a stored style of the same format.
            let mut author = open();
            let blank = author.create_document().unwrap();
            let (styled, style) = author.create_paragraph_style(blank, 0, "기관 제목").unwrap();
            let seed = scratch.path().join(format!("seed.{ext}"));
            std::fs::write(&seed, author.encode_document(styled, format).unwrap()).unwrap();
            let seeded = author.open_file(seed).unwrap();
            let package = scratch.path().join(format!("package-{ext}.json"));
            author.export_portable_paragraph_styles(seeded, style, &package).unwrap();
            let package: serde_json::Value = serde_json::from_slice(&std::fs::read(package).unwrap()).unwrap();
            let mut gallery = json!({
                "format": "jueony-style-gallery-profile", "version": 1,
                "id": "test.institution", "name": "합성 기관 보고서", "organization": "합성 기관",
                "gallery": [{ "id": "report", "label": "보고서", "package": package }],
                "shortcuts": [{ "slot": 2, "styleName": "기관 제목" }],
            });
            let write = |name: &str, value: &serde_json::Value| {
                let path = scratch.path().join(format!("{name}-{ext}.json"));
                std::fs::write(&path, serde_json::to_vec(value).unwrap()).unwrap();
                path
            };
            let matching = write("matching", &gallery);

            let mut editor = open();
            let created = editor.create_document().unwrap();
            let created = editor.replace_text(ReplaceText {
                version: created, range: TextRange { paragraph, bytes: 0..0 }, replacement: "합성🙂 원문",
            }).unwrap();
            let input = scratch.path().join(format!("target.{ext}"));
            let bytes = editor.encode_document(created, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let version = editor.open_file(input.clone()).unwrap();

            let review = store.preview_style_gallery(workspace.get(), &matching).unwrap();
            assert_eq!(UserStyleShortcuts::review_declared(&editor, &mut store, version, &review, &matching), Ok(vec![
                DeclaredShortcut { digit: 2, style_name: "기관 제목".into(), status: DeclaredShortcutStatus::DocumentStyleMissing },
            ]), "{format:?}");

            let entry = store.preview_style_gallery(workspace.get(), &matching).unwrap()
                .select_import_entry("report").unwrap();
            let (version, ids) = editor.import_reviewed_gallery_styles(version, &mut store, &entry, &matching).unwrap();
            let [id] = ids.as_slice() else { panic!("{format:?}: one imported style, got {ids:?}") };
            let choice = StyleChoice { id: *id, name: "기관 제목".into() };
            let ready = UserStyleShortcuts::review_declared(&editor, &mut store, version, &review, &matching).unwrap();
            assert_eq!(ready, vec![DeclaredShortcut {
                digit: 2, style_name: "기관 제목".into(), status: DeclaredShortcutStatus::Ready(choice.clone()),
            }], "{format:?}: the imported definition must match the profile it came from");

            // The same local name with another English name is another definition.
            let mut renamed = gallery.clone();
            renamed["gallery"][0]["package"]["styles"][0]["englishName"] = json!("SyntheticOtherTitle");
            let renamed = write("english", &renamed);
            let renamed_review = store.preview_style_gallery(workspace.get(), &renamed).unwrap();
            let differs = UserStyleShortcuts::review_declared(&editor, &mut store, version, &renamed_review, &renamed).unwrap();
            assert_eq!(differs[0].status, DeclaredShortcutStatus::DefinitionDiffers, "{format:?}: English name");

            let alignment = &mut gallery["gallery"][0]["package"]["styles"][0]["para"]["alignment"];
            *alignment = json!(if *alignment == "center" { "left" } else { "center" });
            let different = write("different", &gallery);
            let other = store.preview_style_gallery(workspace.get(), &different).unwrap();
            let differs = UserStyleShortcuts::review_declared(&editor, &mut store, version, &other, &different).unwrap();
            assert_eq!(differs[0].status, DeclaredShortcutStatus::DefinitionDiffers, "{format:?}");

            gallery["shortcuts"] = json!([{ "slot": 2, "styleName": "기관 제목" }, { "slot": 5, "styleName": "기관 제목" },
                { "slot": 6, "styleName": "프로필에 없는 이름" }]);
            let repeated = write("repeated", &gallery);
            let repeated_review = store.preview_style_gallery(workspace.get(), &repeated).unwrap();
            let statuses: Vec<_> = UserStyleShortcuts::review_declared(&editor, &mut store, version, &repeated_review, &repeated)
                .unwrap().into_iter().map(|entry| (entry.digit, entry.status)).collect();
            assert_eq!(statuses, vec![
                (2, DeclaredShortcutStatus::DuplicateDeclaration), (5, DeclaredShortcutStatus::DuplicateDeclaration),
                (6, DeclaredShortcutStatus::ProfileDefinitionMissing),
            ], "{format:?}");

            // Bytes replaced after the review are refused before any number changes.
            let reviewed = std::fs::read(&matching).unwrap();
            std::fs::write(&matching, std::fs::read(&different).unwrap()).unwrap();
            assert_eq!(UserStyleShortcuts::review_declared(&editor, &mut store, version, &review, &matching),
                Err(ShortcutError::ProfileChanged), "{format:?}");
            std::fs::write(&matching, reviewed).unwrap();

            let mut keys = UserStyleShortcuts::capture(&editor, &mut store, version).unwrap();
            let before = keys.saved_slots();
            keys.replace_declared(&editor, &mut store, version, &before, &[(2, choice.clone())]).unwrap();
            let applied = keys.apply(&mut editor, &mut store, version, 2, paragraph).unwrap();
            assert_eq!(editor.paragraph_style(applied, paragraph), Ok(choice.id));
            assert_eq!(editor.paragraph(applied, paragraph), Ok("합성🙂 원문"));
            assert_eq!(std::fs::read(&input).unwrap(), bytes);
        }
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
