//! N013: an Agent-proposed import of one entry of an institution style gallery profile.
//!
//! The user chooses the profile and it is previewed locally against the active workspace; only
//! the importable entries' IDs and labels and the user's reviewed request are sent. The model
//! names one entry. The review pins the selected entry, the workspace, this document's paragraph
//! and character style lists and the tab and workspace scope, imports on a same-format copy bound
//! to a file of that format (a never-saved live document's own import is proven in both formats
//! by the engine), saves and reopens it, and
//! imports into the live document only after approval and only if nothing changed since. Number
//! declarations of the profile are not bound by this proposal.

use std::path::Path;

use super::*;
use super::next_paragraph_style::NextStyleScope;
use jueony_editor_native::workspaces::{StyleGalleryPreview, WorkspaceStore};

/// Longest entry ID the Agent path accepts, in characters.
const MAX_ENTRY_CHARS: usize = 128;

/// A parsed tool call. Nothing is resolved against a profile yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GalleryImportCall {
    entry: String,
}

impl GalleryImportCall {
    pub(crate) fn parse(arguments: &serde_json::Value) -> Result<Self, AgentEditError> {
        let invalid = AgentEditError::InvalidReplacement;
        let fields = arguments.as_object().ok_or(invalid)?;
        if fields.len() != 1 {
            return Err(invalid);
        }
        let entry = fields.get("entry").and_then(serde_json::Value::as_str).ok_or(invalid)?;
        if entry.is_empty() || entry.trim() != entry || entry.chars().count() > MAX_ENTRY_CHARS
            || entry.chars().any(char::is_control)
        {
            return Err(invalid);
        }
        Ok(Self { entry: entry.to_owned() })
    }

    pub(crate) fn entry(&self) -> &str {
        &self.entry
    }
}

/// The profile the user chose, previewed once against the active workspace.
pub(crate) struct GalleryImportSource {
    workspace: PathBuf,
    path: PathBuf,
    preview: StyleGalleryPreview,
}

impl GalleryImportSource {
    pub(crate) fn read(workspace: &Path, workspace_id: u64, path: &Path) -> Result<Self, AgentEditError> {
        let mut store = WorkspaceStore::open(workspace).map_err(|_| AgentEditError::SourceUnavailable)?;
        let preview = store.preview_style_gallery(workspace_id, path).map_err(|_| AgentEditError::SourceUnavailable)?;
        Ok(Self { workspace: workspace.to_owned(), path: path.to_owned(), preview })
    }

    /// The importable entries as (ID, label), the only ones a call can name.
    pub(crate) fn entries(&self) -> Vec<(String, String)> {
        self.preview.entries.iter().filter(|entry| entry.supports_style_import())
            .map(|entry| (entry.id.clone(), entry.label.clone())).collect()
    }

    pub(crate) fn profile_label(&self) -> String {
        format!("{} · {}", self.preview.organization, self.preview.profile_name)
    }
}

/// A style the import adds: paragraph or character, its ID and name.
#[derive(Clone, Debug, PartialEq, Eq)]
struct AddedStyle {
    character: bool,
    id: u8,
    name: String,
}

pub(crate) struct GalleryImportReview {
    editor: Arc<()>,
    version: DocumentVersion,
    scope: NextStyleScope,
    format: DocumentFormat,
    bound: bool,
    workspace: PathBuf,
    path: PathBuf,
    preview: StyleGalleryPreview,
    label: String,
    profile: String,
    declared: usize,
    paragraphs: Vec<(u8, String)>,
    characters: Vec<(u8, String)>,
    added: Vec<AddedStyle>,
}

pub(crate) struct ApprovedGalleryImport(GalleryImportReview);

impl GalleryImportReview {
    /// `bound` is whether the live document has a file; a never-saved one imports only what both
    /// save formats accept.
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, scope: NextStyleScope, format: DocumentFormat, bound: bool,
        source: GalleryImportSource, call: &GalleryImportCall,
    ) -> Result<(Self, AgentReviewText), AgentEditError> {
        if scope.0.is_none() {
            return Err(AgentEditError::ChangedContext);
        }
        let (_, label) = source.entries().into_iter().find(|(id, _)| *id == call.entry).ok_or(AgentEditError::OutsideScope)?;
        let profile = source.profile_label();
        let declared = source.preview.declared_shortcuts.len();
        let GalleryImportSource { workspace, path, preview } = source;
        let preview = preview.select_import_entry(&call.entry).map_err(|_| AgentEditError::OutsideScope)?;
        let mut review = Self {
            editor: editor.review_identity(), version, scope, format, bound, workspace, path, preview, label, profile,
            declared,
            paragraphs: editor.paragraph_style_declarations(version).map_err(document_error)?,
            characters: editor.character_style_declarations(version).map_err(document_error)?,
            added: Vec::new(),
        };
        review.added = review.preflight(editor)?;
        let text = review.structured();
        let changed = review.added.len();
        Ok((review, AgentReviewText { before: text.before, after: text.after, changed }))
    }

    pub(crate) fn check(&self, editor: &Jueony, version: DocumentVersion, scope: NextStyleScope)
        -> Result<(), AgentEditError>
    {
        if !Arc::ptr_eq(&self.editor, &editor.review_identity()) || self.version.document != version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.version != version {
            return Err(AgentEditError::StaleRevision);
        }
        if self.scope != scope
            || editor.paragraph_style_declarations(version).map_err(document_error)? != self.paragraphs
            || editor.character_style_declarations(version).map_err(document_error)? != self.characters
        {
            return Err(AgentEditError::ChangedContext);
        }
        verify_bound_source(editor, version)
    }

    pub(crate) fn approve(self) -> ApprovedGalleryImport {
        ApprovedGalleryImport(self)
    }

    /// Every style the import adds, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text of the import and places one unit per added style.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let mut text = ReviewTextBuilder::default();
        text.both(&format!("기관 프로필: {} · 항목: {}\n", self.profile, self.label));
        for style in &self.added {
            let kind = if style.character { "글자" } else { "문단" };
            let location = format!("{kind} 스타일 ID {}", style.id);
            let after = format!("새 {kind} 스타일 {}", style.name);
            text.unit(StructureUnit::insert(StructureKind::Style, &location, &after))
                .both(&location).both(": ").sides("(없음)", &after).both("\n");
        }
        if self.declared > 0 {
            text.both("번호 선언은 이 제안에서 배정하지 않습니다.");
        }
        text.finish()
    }

    /// Imports the reviewed entry into `editor`: through the saved-file path when `bound`, otherwise
    /// through the never-saved path, which the engine proves in both save formats itself.
    fn import(
        &self, editor: &mut Jueony, version: DocumentVersion, bound: bool,
    ) -> Result<(DocumentVersion, Vec<u8>), AgentEditError> {
        let mut store = WorkspaceStore::open(&self.workspace).map_err(|_| AgentEditError::SourceUnavailable)?;
        let imported = if bound {
            editor.import_reviewed_gallery_styles(version, &mut store, &self.preview, &self.path)
        } else {
            editor.import_reviewed_gallery_styles_before_first_save(version, &mut store, &self.preview, &self.path)
        };
        imported.map_err(|error| match error {
            // The profile or the workspace changed since the preview.
            DocumentError::StaleVersion => AgentEditError::SourceChanged,
            error => document_error(error),
        })
    }

    /// Imports on a same-format copy, saves and reopens it, and returns the styles added.
    fn preflight(&self, editor: &Jueony) -> Result<Vec<AddedStyle>, AgentEditError> {
        let added = std::cell::RefCell::new(Vec::new());
        let binding = tempfile::tempdir().map_err(|_| AgentEditError::PreflightSave)?;
        let lists = |editor: &Jueony, version| -> Result<_, AgentEditError> {
            Ok((editor.paragraph_style_declarations(version).map_err(document_error)?,
                editor.character_style_declarations(version).map_err(document_error)?))
        };
        preflight_document(editor, self.version, self.format,
            |copy, before| {
                if lists(copy, before)? != (self.paragraphs.clone(), self.characters.clone()) {
                    return Err(AgentEditError::PreflightReadback);
                }
                // The copy is reopened from the live document's bytes, so the engine treats it as
                // opened from a file and refuses the never-saved path on it. The copy is therefore
                // always bound to a same-format file and imported through the saved-file path. A
                // never-saved live document still takes the never-saved path at apply, which the
                // engine proves in both save formats itself.
                let file = binding.path().join(match self.format {
                    DocumentFormat::Hwp => "binding.hwp",
                    DocumentFormat::Hwpx => "binding.hwpx",
                });
                let before = copy.save_new_file(before, file).map_err(|_| AgentEditError::PreflightSave)?.version;
                let (after, _) = self.import(copy, before, true)?;
                let (paragraphs, characters) = lists(copy, after)?;
                if !paragraphs.starts_with(&self.paragraphs) || !characters.starts_with(&self.characters) {
                    return Err(AgentEditError::PreflightReadback);
                }
                let mut styles: Vec<_> = paragraphs[self.paragraphs.len()..].iter()
                    .map(|(id, name)| AddedStyle { character: false, id: *id, name: name.clone() }).collect();
                styles.extend(characters[self.characters.len()..].iter()
                    .map(|(id, name)| AddedStyle { character: true, id: *id, name: name.clone() }));
                if styles.is_empty() {
                    return Err(AgentEditError::InvalidReplacement);
                }
                *added.borrow_mut() = styles;
                Ok(after)
            },
            |copy, revision, path| copy.save_new_file(revision, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, v, after, w| {
                verify_copy(before, v, after, w)?;
                if lists(before, v)? != lists(after, w)? {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        )?;
        Ok(added.into_inner())
    }
}

impl ApprovedGalleryImport {
    pub(crate) fn apply(self, editor: &mut Jueony, version: DocumentVersion, scope: NextStyleScope)
        -> Result<DocumentVersion, AgentEditError>
    {
        let review = self.0;
        review.check(editor, version, scope)?;
        review.import(editor, version, review.bound).map(|(version, _)| version)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::document_tabs::DocumentTabId;
    use jueony_editor_native::Paragraph;
    use jueony_editor_native::workspaces::WorkspaceCommand;

    /// The importable entries of [`gallery_fixture`]: their IDs and the style each one adds.
    pub(crate) const ENTRIES: [(&str, &str); 2] = [("report", "N013 기관 제목"), ("memo", "N013 기관 메모")];

    /// A workspace with an active workspace and a profile with two entries, each exporting one
    /// paragraph style of `format`. Returns the workspace directory, its active ID and the profile.
    pub(crate) fn gallery_fixture(folder: &Path, format: DocumentFormat) -> (PathBuf, u64, PathBuf) {
        let workspace = folder.join("workspaces");
        std::fs::create_dir_all(&workspace).unwrap();
        let mut store = WorkspaceStore::open(&workspace).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        let active = store.state().active_workspace().unwrap().get();
        (workspace, active, write_gallery_profile(folder, format))
    }

    /// The profile of [`gallery_fixture`] alone, written into `folder` as `gallery.json`.
    pub(crate) fn write_gallery_profile(folder: &Path, format: DocumentFormat) -> PathBuf {
        let mut author = open();
        let blank = author.create_document().unwrap();
        let mut version = blank;
        let mut ids = Vec::new();
        for (_, name) in ENTRIES {
            let (next, id) = author.create_paragraph_style(version, 0, name).unwrap();
            version = next;
            ids.push(id);
        }
        let seed = folder.join(match format { DocumentFormat::Hwp => "seed.hwp", DocumentFormat::Hwpx => "seed.hwpx" });
        std::fs::write(&seed, author.encode_document(version, format).unwrap()).unwrap();
        let seeded = author.open_file(seed).unwrap();
        let gallery: Vec<_> = ENTRIES.iter().zip(&ids).map(|((entry, _), id)| {
            let package = folder.join(format!("package-{entry}.json"));
            author.export_portable_paragraph_styles(seeded, *id, &package).unwrap();
            let package: serde_json::Value = serde_json::from_slice(&std::fs::read(package).unwrap()).unwrap();
            serde_json::json!({ "id": entry, "label": format!("{entry} 항목"), "package": package })
        }).collect();
        let profile = folder.join("gallery.json");
        std::fs::write(&profile, serde_json::to_vec(&serde_json::json!({
            "format": "jueony-style-gallery-profile", "version": 1,
            "id": "test.n013.agent", "name": "합성 기관 보고서", "organization": "합성 기관",
            "gallery": gallery, "shortcuts": [],
        })).unwrap()).unwrap();
        profile
    }

    /// A target document with one body paragraph opened from a file written as `format`, or a
    /// never-saved one when `format` is `None`.
    pub(crate) fn gallery_target(folder: &Path, format: Option<DocumentFormat>) -> (Jueony, DocumentVersion) {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let typed = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "기관 양식 대상🙂",
        }).unwrap();
        let Some(format) = format else { return (editor, typed) };
        let path = folder.join(match format { DocumentFormat::Hwp => "target.hwp", DocumentFormat::Hwpx => "target.hwpx" });
        std::fs::write(&path, editor.encode_document(typed, format).unwrap()).unwrap();
        let mut bound = open();
        let version = bound.open_file(path).unwrap();
        (bound, version)
    }

    pub(crate) fn scope(tab: u64) -> NextStyleScope {
        (DocumentTabId::new(tab), None)
    }

    #[test]
    fn n013_agent_call_parsing_refuses_unknown_or_padded_entries() {
        let parse = |value: serde_json::Value| GalleryImportCall::parse(&value);
        assert_eq!(parse(serde_json::json!({"entry": "report"})).unwrap().entry(), "report");
        for refused in [
            serde_json::json!({}),
            serde_json::json!({"entry": ""}),
            serde_json::json!({"entry": " report"}),
            serde_json::json!({"entry": "re\tport"}),
            serde_json::json!({"entry": "가".repeat(MAX_ENTRY_CHARS + 1)}),
            serde_json::json!({"entry": "report", "apply": true}),
            serde_json::json!({"entry": 1}),
            serde_json::json!(["report"]),
        ] {
            assert_eq!(parse(refused.clone()), Err(AgentEditError::InvalidReplacement), "{refused}");
        }
    }

    #[test]
    fn n013_agent_gallery_import_is_reviewed_preflighted_and_applied_once_in_both_formats() {
        let call = GalleryImportCall::parse(&serde_json::json!({"entry": ENTRIES[0].0})).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let (workspace, active, profile) = gallery_fixture(scratch.path(), format);
            let read = || GalleryImportSource::read(&workspace, active, &profile).unwrap();
            let entries = read().entries();
            assert_eq!(entries.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["report", "memo"], "{format:?}");
            let (mut editor, opened) = gallery_target(scratch.path(), Some(format));
            let before = editor.encode_document(opened, format).unwrap();
            let styles = editor.paragraph_style_declarations(opened).unwrap();

            // An entry the profile does not offer and a missing tab are refused.
            let missing = GalleryImportCall::parse(&serde_json::json!({"entry": "unknown"})).unwrap();
            assert!(matches!(GalleryImportReview::capture(&editor, opened, scope(1), format, true, read(), &missing),
                Err(AgentEditError::OutsideScope)), "{format:?}");
            assert!(matches!(GalleryImportReview::capture(&editor, opened, (None, None), format, true, read(), &call),
                Err(AgentEditError::ChangedContext)), "{format:?}");

            let (review, shown) = GalleryImportReview::capture(&editor, opened, scope(1), format, true, read(), &call)
                .unwrap_or_else(|error| panic!("{format:?}: {error}"));
            assert!(shown.after.contains(&format!("새 문단 스타일 {}", ENTRIES[0].1)), "{format:?}: {}", shown.after);
            assert!(!shown.after.contains(ENTRIES[1].1), "{format:?}: only the chosen entry");
            assert!(shown.before.contains("합성 기관 · 합성 기관 보고서"), "{format:?}: {}", shown.before);
            assert!(!review.structure_units().is_empty(), "{format:?}");
            // Capturing changes nothing in the live document.
            assert!(editor.encode_document(opened, format).unwrap() == before, "{format:?}");

            // Another tab, and a profile changed after the review, are refused unchanged.
            let other_tab = GalleryImportReview::capture(&editor, opened, scope(1), format, true, read(), &call).unwrap().0.approve();
            assert_eq!(other_tab.apply(&mut editor, opened, scope(2)), Err(AgentEditError::ChangedContext), "{format:?}");
            let changed = GalleryImportReview::capture(&editor, opened, scope(1), format, true, read(), &call).unwrap().0.approve();
            let original = std::fs::read(&profile).unwrap();
            let mut replaced: serde_json::Value = serde_json::from_slice(&original).unwrap();
            replaced["organization"] = serde_json::json!("교체된 합성 기관");
            std::fs::write(&profile, serde_json::to_vec(&replaced).unwrap()).unwrap();
            assert_eq!(changed.apply(&mut editor, opened, scope(1)), Err(AgentEditError::SourceChanged), "{format:?}");
            std::fs::write(&profile, &original).unwrap();
            assert!(editor.encode_document(opened, format).unwrap() == before, "{format:?}");

            let applied = review.approve().apply(&mut editor, opened, scope(1)).unwrap_or_else(|error| panic!("{format:?}: {error}"));
            assert_eq!(applied.revision, opened.revision + 1, "{format:?}: one edit");
            let added = editor.paragraph_style_declarations(applied).unwrap();
            assert!(added.starts_with(&styles) && added.iter().any(|(_, name)| name == ENTRIES[0].1), "{format:?}: {added:?}");
            assert!(!added.iter().any(|(_, name)| name == ENTRIES[1].1), "{format:?}: the other entry is not imported");
            let reopened = editor.open_document(&editor.encode_document(applied, format).unwrap()).unwrap();
            assert_eq!(editor.paragraph_style_declarations(reopened).unwrap(), added, "{format:?} reopened");

            // A review of the applied revision is stale once it is undone, and one Undo restores the bytes.
            let other = GalleryImportCall::parse(&serde_json::json!({"entry": ENTRIES[1].0})).unwrap();
            let late = GalleryImportReview::capture(&editor, applied, scope(1), format, true, read(), &other).unwrap().0.approve();
            let undone = editor.undo(applied).unwrap();
            assert_eq!(late.apply(&mut editor, undone, scope(1)), Err(AgentEditError::StaleRevision), "{format:?}");
            assert!(editor.encode_document(undone, format).unwrap() == before, "{format:?}: one Undo");
            assert_eq!(std::fs::read(&profile).unwrap(), original, "{format:?}: the profile is not rewritten");
        }
    }

    #[test]
    fn n013_agent_gallery_import_into_a_never_saved_document_checks_both_formats() {
        let scratch = tempfile::tempdir().unwrap();
        let (workspace, active, profile) = gallery_fixture(scratch.path(), DocumentFormat::Hwpx);
        let (mut editor, created) = gallery_target(scratch.path(), None);
        let call = GalleryImportCall::parse(&serde_json::json!({"entry": ENTRIES[1].0})).unwrap();
        let source = GalleryImportSource::read(&workspace, active, &profile).unwrap();
        let (review, _) = GalleryImportReview::capture(&editor, created, scope(1), DocumentFormat::Hwpx, false, source, &call)
            .unwrap_or_else(|error| panic!("{error}"));
        let applied = review.approve().apply(&mut editor, created, scope(1)).unwrap();
        assert_eq!(applied.revision, created.revision + 1);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let saved = editor.open_document(&editor.encode_document(applied, format).unwrap()).unwrap();
            assert!(editor.paragraph_style_declarations(saved).unwrap().iter().any(|(_, name)| name == ENTRIES[1].1), "{format:?}");
        }
        let undone = editor.undo(applied).unwrap();
        assert!(!editor.paragraph_style_declarations(undone).unwrap().iter().any(|(_, name)| name == ENTRIES[1].1));
    }
}
