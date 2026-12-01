//! N013: an Agent-proposed import of one entry of an institution style gallery profile.
//!
//! The user chooses the profile and it is previewed locally against the active workspace; only
//! the importable entries' IDs, labels and paragraph style names and the user's reviewed request
//! are sent. The model names one entry and, optionally, one paragraph style of that entry to apply
//! to the caret paragraph right after the import (a linked bundle brings all of its styles; the
//! application is a second edit with its own Undo step, as in the gallery menu). The review pins
//! the selected entry, the paragraph, the workspace, this document's paragraph
//! and character style lists and the tab and workspace scope, imports on a same-format copy bound
//! to a file of that format (a never-saved live document's own import is proven in both formats
//! by the engine), saves and reopens it, and
//! imports into the live document only after approval and only if nothing changed since. Number
//! declarations of the profile are not bound by this proposal.

use std::path::Path;

use super::*;
use super::next_paragraph_style::NextStyleScope;
use jueony_editor_native::Paragraph;
use jueony_editor_native::workspaces::{StyleGalleryPreview, WorkspaceStore};

/// Longest entry ID or style name the Agent path accepts, in characters.
const MAX_ENTRY_CHARS: usize = 128;

/// A parsed tool call. Nothing is resolved against a profile yet. `apply` names one paragraph
/// style of the chosen entry to apply to the reviewed paragraph right after the import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GalleryImportCall {
    entry: String,
    apply: Option<String>,
}

impl GalleryImportCall {
    /// Reads `entry` and an optional `apply`, which a strict reply sends as null when nothing is
    /// to be applied. Unknown keys, empty or padded text and control characters are refused.
    pub(crate) fn parse(arguments: &serde_json::Value) -> Result<Self, AgentEditError> {
        let invalid = AgentEditError::InvalidReplacement;
        let fields = arguments.as_object().ok_or(invalid)?;
        if fields.keys().any(|key| key != "entry" && key != "apply") {
            return Err(invalid);
        }
        let text = |value: &serde_json::Value| {
            let text = value.as_str().ok_or(invalid)?;
            if text.is_empty() || text.trim() != text || text.chars().count() > MAX_ENTRY_CHARS
                || text.chars().any(char::is_control)
            {
                return Err(invalid);
            }
            Ok(text.to_owned())
        };
        let entry = text(fields.get("entry").ok_or(invalid)?)?;
        let apply = match fields.get("apply") {
            None | Some(serde_json::Value::Null) => None,
            Some(value) => Some(text(value)?),
        };
        Ok(Self { entry, apply })
    }

    pub(crate) fn entry(&self) -> &str {
        &self.entry
    }

    pub(crate) fn apply(&self) -> Option<&str> {
        self.apply.as_deref()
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

    /// The paragraph style names an importable entry brings, in package order; one of them may
    /// be applied right after the import.
    pub(crate) fn entry_styles(&self, id: &str) -> Vec<String> {
        self.preview.entries.iter().filter(|entry| entry.id == id && entry.supports_style_import())
            .flat_map(|entry| &entry.styles).filter(|style| style.style_type == 0)
            .map(|style| style.name.clone()).collect()
    }

    /// Every paragraph style name any importable entry brings, once each, in entry order: the
    /// names a call may ask to apply.
    pub(crate) fn applicable_styles(&self) -> Vec<String> {
        let mut names = Vec::new();
        for (id, _) in self.entries() {
            for name in self.entry_styles(&id) {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        names
    }
}

/// The imported paragraph style applied to the reviewed paragraph as the second edit.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DirectApply {
    name: String,
    /// The paragraph's style before.
    before: u8,
    /// The imported style's ID, from the copy.
    id: u8,
}

/// What an approved import changed: the version after it, and whether the direct application
/// that followed it failed. A failed application leaves the import in the document.
#[derive(Debug, PartialEq)]
pub(crate) struct GalleryApplied {
    pub(crate) version: DocumentVersion,
    pub(crate) application: Result<(), AgentEditError>,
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
    /// The paragraph a direct application changes, pinned at capture.
    paragraph: Paragraph,
    apply: Option<DirectApply>,
}

pub(crate) struct ApprovedGalleryImport(GalleryImportReview);

impl GalleryImportReview {
    /// `bound` is whether the live document has a file; a never-saved one imports only what both
    /// save formats accept. `paragraph` is the body paragraph a direct application changes.
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, scope: NextStyleScope, format: DocumentFormat, bound: bool,
        paragraph: Paragraph, source: GalleryImportSource, call: &GalleryImportCall,
    ) -> Result<(Self, AgentReviewText), AgentEditError> {
        if scope.0.is_none() {
            return Err(AgentEditError::ChangedContext);
        }
        let (_, label) = source.entries().into_iter().find(|(id, _)| *id == call.entry).ok_or(AgentEditError::OutsideScope)?;
        // A direct application names one paragraph style the chosen entry brings.
        let apply = match call.apply() {
            Some(name) if source.entry_styles(&call.entry).iter().any(|style| style == name) => Some(DirectApply {
                name: name.to_owned(), before: editor.paragraph_style(version, paragraph).map_err(document_error)?, id: 0,
            }),
            Some(_) => return Err(AgentEditError::OutsideScope),
            None => None,
        };
        let profile = source.profile_label();
        let declared = source.preview.declared_shortcuts.len();
        let GalleryImportSource { workspace, path, preview } = source;
        let preview = preview.select_import_entry(&call.entry).map_err(|_| AgentEditError::OutsideScope)?;
        let mut review = Self {
            editor: editor.review_identity(), version, scope, format, bound, workspace, path, preview, label, profile,
            declared,
            paragraphs: editor.paragraph_style_declarations(version).map_err(document_error)?,
            characters: editor.character_style_declarations(version).map_err(document_error)?,
            added: Vec::new(), paragraph, apply,
        };
        let (added, applied) = review.preflight(editor)?;
        review.added = added;
        if let (Some(apply), Some(id)) = (review.apply.as_mut(), applied) {
            apply.id = id;
        }
        let text = review.structured();
        let changed = review.added.len() + usize::from(review.apply.is_some());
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
        if let Some(apply) = &self.apply {
            // The second edit, with its own Undo step.
            let location = format!("구역 {} · 문단 {}", self.paragraph.section + 1, self.paragraph.index + 1);
            let (before, after) = (format!("문단 스타일 #{}", apply.before), format!("문단 스타일 {} (#{})", apply.name, apply.id));
            text.unit(StructureUnit::replace(StructureKind::Style, &location, &before, &after))
                .both(&location).both(": ").sides(&before, &after).both(" · 가져온 뒤 바로 적용\n");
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

    /// The ID of the paragraph style named `name` among those `paragraphs` adds to this
    /// document's list, the only ones a direct application may use.
    fn imported_paragraph_style(&self, paragraphs: &[(u8, String)], name: &str) -> Result<u8, AgentEditError> {
        paragraphs.get(self.paragraphs.len()..).into_iter().flatten()
            .find(|(_, style)| style == name).map(|(id, _)| *id).ok_or(AgentEditError::OutsideScope)
    }

    /// Imports on a same-format copy, applies the named style there when asked, saves and reopens
    /// it, and returns the styles added and the applied style's ID.
    fn preflight(&self, editor: &Jueony) -> Result<(Vec<AddedStyle>, Option<u8>), AgentEditError> {
        let added = std::cell::RefCell::new(Vec::new());
        let applied = std::cell::Cell::new(None);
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
                let Some(apply) = &self.apply else { return Ok(after) };
                // The direct application is the second edit on the same copy.
                let id = self.imported_paragraph_style(&paragraphs, &apply.name)?;
                let applied_version = copy.set_paragraph_style(after, self.paragraph, id).map_err(document_error)?;
                if copy.paragraph_style(applied_version, self.paragraph).map_err(document_error)? != id {
                    return Err(AgentEditError::PreflightReadback);
                }
                applied.set(Some(id));
                Ok(applied_version)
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
        Ok((added.into_inner(), applied.get()))
    }
}

impl ApprovedGalleryImport {
    /// Imports the entry as one edit and, when the review names a style to apply, applies it to
    /// the reviewed paragraph as a second edit, so each has its own Undo step.
    pub(crate) fn apply(self, editor: &mut Jueony, version: DocumentVersion, scope: NextStyleScope)
        -> Result<GalleryApplied, AgentEditError>
    {
        let review = self.0;
        review.check(editor, version, scope)?;
        let (imported, _) = review.import(editor, version, review.bound)?;
        let Some(apply) = &review.apply else {
            return Ok(GalleryApplied { version: imported, application: Ok(()) });
        };
        let applied = editor.paragraph_style_declarations(imported).map_err(document_error)
            .and_then(|paragraphs| review.imported_paragraph_style(&paragraphs, &apply.name))
            .and_then(|id| editor.set_paragraph_style(imported, review.paragraph, id).map_err(document_error));
        Ok(match applied {
            Ok(version) => GalleryApplied { version, application: Ok(()) },
            Err(error) => GalleryApplied { version: imported, application: Err(error) },
        })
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

    /// The body paragraph of [`gallery_target`], which a direct application changes.
    pub(crate) const PARAGRAPH: Paragraph = Paragraph { section: 0, index: 0 };

    /// The linked paragraph styles of the `bundle` entry of [`write_bundle_profile`], in chain
    /// order: 제목 → 본문 → 끝, and 끝 continues as itself.
    pub(crate) const BUNDLE: [&str; 3] = ["N013 묶음 제목", "N013 묶음 본문", "N013 묶음 끝"];

    /// A profile with two importable entries of `format`: `single`, one self-linked style, and
    /// `bundle`, the three linked styles of [`BUNDLE`] exported from the first of them. Written
    /// into `folder` as `gallery-bundle.json` beside the files of [`gallery_fixture`].
    pub(crate) fn write_bundle_profile(folder: &Path, format: DocumentFormat) -> PathBuf {
        let mut author = open();
        let blank = author.create_document().unwrap();
        let (mut version, single) = author.create_paragraph_style(blank, 0, "N013 묶음 단일").unwrap();
        version = author.set_next_paragraph_style(version, single, single).unwrap();
        let mut chain = Vec::new();
        for name in BUNDLE {
            let (next, id) = author.create_paragraph_style(version, 0, name).unwrap();
            version = next;
            chain.push(id);
        }
        for (style, next) in [(chain[0], chain[1]), (chain[1], chain[2]), (chain[2], chain[2])] {
            version = author.set_next_paragraph_style(version, style, next).unwrap();
        }
        let seed = folder.join(match format {
            DocumentFormat::Hwp => "bundle-seed.hwp",
            DocumentFormat::Hwpx => "bundle-seed.hwpx",
        });
        std::fs::write(&seed, author.encode_document(version, format).unwrap()).unwrap();
        let seeded = author.open_file(seed).unwrap();
        let gallery: Vec<_> = [("single", single), ("bundle", chain[0])].into_iter().map(|(entry, id)| {
            let package = folder.join(format!("bundle-package-{entry}.json"));
            author.export_portable_paragraph_styles(seeded, id, &package).unwrap();
            let package: serde_json::Value = serde_json::from_slice(&std::fs::read(package).unwrap()).unwrap();
            serde_json::json!({ "id": entry, "label": format!("{entry} 묶음 항목"), "package": package })
        }).collect();
        let profile = folder.join("gallery-bundle.json");
        std::fs::write(&profile, serde_json::to_vec(&serde_json::json!({
            "format": "jueony-style-gallery-profile", "version": 1,
            "id": "test.n013.bundle", "name": "합성 기관 묶음", "organization": "합성 기관",
            "gallery": gallery, "shortcuts": [],
        })).unwrap()).unwrap();
        profile
    }

    /// The ID of each of `names` in `declarations`, in order.
    fn ids_of(declarations: &[(u8, String)], names: &[&str]) -> Vec<u8> {
        names.iter().map(|name| declarations.iter().find(|(_, declared)| declared == name).map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("{name} is not declared: {declarations:?}"))).collect()
    }

    #[test]
    fn n013_agent_call_parsing_refuses_unknown_or_padded_entries() {
        let parse = |value: serde_json::Value| GalleryImportCall::parse(&value);
        assert_eq!(parse(serde_json::json!({"entry": "report"})).unwrap().entry(), "report");
        // A strict reply names nothing to apply as null.
        assert_eq!(parse(serde_json::json!({"entry": "report", "apply": null})).unwrap().apply(), None);
        assert_eq!(parse(serde_json::json!({"entry": "bundle", "apply": BUNDLE[1]})).unwrap().apply(), Some(BUNDLE[1]));
        for refused in [
            serde_json::json!({}),
            serde_json::json!({"entry": ""}),
            serde_json::json!({"entry": " report"}),
            serde_json::json!({"entry": "re\tport"}),
            serde_json::json!({"entry": "가".repeat(MAX_ENTRY_CHARS + 1)}),
            serde_json::json!({"entry": "report", "apply": true}),
            serde_json::json!({"entry": "report", "apply": ""}),
            serde_json::json!({"entry": "report", "apply": "제목 "}),
            serde_json::json!({"entry": "report", "apply": "제\n목"}),
            serde_json::json!({"entry": "report", "apply": null, "bind": 2}),
            serde_json::json!({"apply": BUNDLE[0]}),
            serde_json::json!({"entry": 1}),
            serde_json::json!(["report"]),
        ] {
            assert_eq!(parse(refused.clone()), Err(AgentEditError::InvalidReplacement), "{refused}");
        }
    }

    /// 149: "기관 스타일 항목과 묶음 가져오기·바로 적용" through the Agent review. A linked
    /// bundle imports its three styles with their links as one edit; import only leaves the
    /// paragraph, and import with a direct application adds a second edit with its own Undo.
    #[test]
    fn n013_agent_gallery_bundle_imports_linked_styles_and_applies_one_as_a_second_undo_step_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let (workspace, active, _) = gallery_fixture(scratch.path(), format);
            let profile = write_bundle_profile(scratch.path(), format);
            let read = || GalleryImportSource::read(&workspace, active, &profile).unwrap();
            assert_eq!(read().entry_styles("bundle"), BUNDLE, "{format:?}: the linked styles in chain order");
            assert_eq!(read().entry_styles("single"), ["N013 묶음 단일"], "{format:?}");
            assert!(BUNDLE.iter().all(|name| read().applicable_styles().iter().any(|style| style == name)), "{format:?}");
            let (mut editor, opened) = gallery_target(scratch.path(), Some(format));
            let before = editor.encode_document(opened, format).unwrap();
            let styles = editor.paragraph_style_declarations(opened).unwrap();
            let original = editor.paragraph_style(opened, PARAGRAPH).unwrap();
            let call = |apply: Option<&str>| GalleryImportCall::parse(&serde_json::json!({"entry": "bundle", "apply": apply})).unwrap();

            // A style another entry brings is not this entry's to apply.
            let outside = GalleryImportCall::parse(&serde_json::json!({"entry": "bundle", "apply": "N013 묶음 단일"})).unwrap();
            assert!(matches!(GalleryImportReview::capture(&editor, opened, scope(1), format, true, PARAGRAPH, read(), &outside),
                Err(AgentEditError::OutsideScope)), "{format:?}");

            // Import only: the bundle's three styles and their links in one edit.
            let (review, shown) = GalleryImportReview::capture(&editor, opened, scope(1), format, true, PARAGRAPH, read(), &call(None))
                .unwrap_or_else(|error| panic!("{format:?}: {error}"));
            assert_eq!(shown.changed, BUNDLE.len(), "{format:?}: {}", shown.after);
            assert!(!shown.after.contains("바로 적용"), "{format:?}");
            let imported = review.approve().apply(&mut editor, opened, scope(1)).unwrap();
            assert_eq!(imported.application, Ok(()), "{format:?}");
            assert_eq!(imported.version.revision, opened.revision + 1, "{format:?}: import only is one edit");
            let declarations = editor.paragraph_style_declarations(imported.version).unwrap();
            assert!(declarations.starts_with(&styles), "{format:?}");
            let ids = ids_of(&declarations, &BUNDLE);
            for (style, next) in [(ids[0], ids[1]), (ids[1], ids[2]), (ids[2], ids[2])] {
                assert_eq!(editor.next_paragraph_style(imported.version, style), Ok(Some(next)), "{format:?}: the links");
            }
            assert_eq!(editor.paragraph_style(imported.version, PARAGRAPH), Ok(original), "{format:?}: the paragraph is kept");
            let undone = editor.undo(imported.version).unwrap();
            assert!(editor.encode_document(undone, format).unwrap() == before, "{format:?}: one Undo");

            // Import and apply the bundle's middle style to the paragraph: two edits.
            let (review, shown) = GalleryImportReview::capture(&editor, undone, scope(1), format, true, PARAGRAPH, read(), &call(Some(BUNDLE[1])))
                .unwrap_or_else(|error| panic!("{format:?}: {error}"));
            assert_eq!(shown.changed, BUNDLE.len() + 1, "{format:?}: {}", shown.after);
            assert!(shown.after.contains(&format!("문단 스타일 {}", BUNDLE[1])) && shown.after.contains("가져온 뒤 바로 적용"),
                "{format:?}: {}", shown.after);
            assert!(shown.before.contains(&format!("문단 스타일 #{original}")), "{format:?}: {}", shown.before);
            assert!(editor.encode_document(undone, format).unwrap() == before, "{format:?}: capturing changes nothing");
            let applied = review.approve().apply(&mut editor, undone, scope(1)).unwrap();
            assert_eq!(applied.application, Ok(()), "{format:?}");
            assert_eq!(applied.version.revision, undone.revision + 2, "{format:?}: import and application are two edits");
            let declarations = editor.paragraph_style_declarations(applied.version).unwrap();
            let ids = ids_of(&declarations, &BUNDLE);
            assert_eq!(editor.paragraph_style(applied.version, PARAGRAPH), Ok(ids[1]), "{format:?}");
            assert_eq!(editor.paragraph(applied.version, PARAGRAPH), Ok("기관 양식 대상🙂"), "{format:?}: the text is kept");

            // The same format reopens with the definitions, the links and the reference.
            let reopened = editor.open_document(&editor.encode_document(applied.version, format).unwrap()).unwrap();
            assert_eq!(editor.paragraph_style_declarations(reopened).unwrap(), declarations, "{format:?} reopened");
            assert_eq!(editor.paragraph_style(reopened, PARAGRAPH), Ok(ids[1]), "{format:?} reopened");
            assert_eq!(editor.next_paragraph_style(reopened, ids[0]), Ok(Some(ids[1])), "{format:?} reopened");

            // The first Undo takes back the application only, the second the import.
            let first = editor.undo(applied.version).unwrap();
            assert_eq!(editor.paragraph_style(first, PARAGRAPH), Ok(original), "{format:?}: first Undo");
            assert_eq!(editor.paragraph_style_declarations(first).unwrap(), declarations, "{format:?}: the styles stay");
            let second = editor.undo(first).unwrap();
            assert!(editor.encode_document(second, format).unwrap() == before, "{format:?}: second Undo");
        }
    }

    /// A never-saved document takes the bundle and the direct application through the
    /// never-saved path, and either save format keeps both.
    #[test]
    fn n013_agent_gallery_bundle_direct_apply_into_a_never_saved_document_keeps_both_formats() {
        let scratch = tempfile::tempdir().unwrap();
        let (workspace, active, _) = gallery_fixture(scratch.path(), DocumentFormat::Hwpx);
        let profile = write_bundle_profile(scratch.path(), DocumentFormat::Hwpx);
        let (mut editor, created) = gallery_target(scratch.path(), None);
        let original = editor.paragraph_style(created, PARAGRAPH).unwrap();
        let call = GalleryImportCall::parse(&serde_json::json!({"entry": "bundle", "apply": BUNDLE[0]})).unwrap();
        let source = GalleryImportSource::read(&workspace, active, &profile).unwrap();
        let (review, _) = GalleryImportReview::capture(&editor, created, scope(1), DocumentFormat::Hwpx, false, PARAGRAPH, source, &call)
            .unwrap_or_else(|error| panic!("{error}"));
        let applied = review.approve().apply(&mut editor, created, scope(1)).unwrap();
        assert_eq!(applied.application, Ok(()));
        assert_eq!(applied.version.revision, created.revision + 2);
        let ids = ids_of(&editor.paragraph_style_declarations(applied.version).unwrap(), &BUNDLE);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let saved = editor.open_document(&editor.encode_document(applied.version, format).unwrap()).unwrap();
            assert_eq!(ids_of(&editor.paragraph_style_declarations(saved).unwrap(), &BUNDLE), ids, "{format:?}");
            assert_eq!(editor.paragraph_style(saved, PARAGRAPH), Ok(ids[0]), "{format:?}");
            assert_eq!(editor.next_paragraph_style(saved, ids[1]), Ok(Some(ids[2])), "{format:?}");
        }
        let first = editor.undo(applied.version).unwrap();
        assert_eq!(editor.paragraph_style(first, PARAGRAPH), Ok(original));
        let second = editor.undo(first).unwrap();
        assert!(!editor.paragraph_style_declarations(second).unwrap().iter().any(|(_, name)| BUNDLE.contains(&name.as_str())));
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
            assert!(matches!(GalleryImportReview::capture(&editor, opened, scope(1), format, true, PARAGRAPH, read(), &missing),
                Err(AgentEditError::OutsideScope)), "{format:?}");
            assert!(matches!(GalleryImportReview::capture(&editor, opened, (None, None), format, true, PARAGRAPH, read(), &call),
                Err(AgentEditError::ChangedContext)), "{format:?}");

            let (review, shown) = GalleryImportReview::capture(&editor, opened, scope(1), format, true, PARAGRAPH, read(), &call)
                .unwrap_or_else(|error| panic!("{format:?}: {error}"));
            assert!(shown.after.contains(&format!("새 문단 스타일 {}", ENTRIES[0].1)), "{format:?}: {}", shown.after);
            assert!(!shown.after.contains(ENTRIES[1].1), "{format:?}: only the chosen entry");
            assert!(shown.before.contains("합성 기관 · 합성 기관 보고서"), "{format:?}: {}", shown.before);
            assert!(!review.structure_units().is_empty(), "{format:?}");
            // Capturing changes nothing in the live document.
            assert!(editor.encode_document(opened, format).unwrap() == before, "{format:?}");

            // Another tab, and a profile changed after the review, are refused unchanged.
            let other_tab = GalleryImportReview::capture(&editor, opened, scope(1), format, true, PARAGRAPH, read(), &call).unwrap().0.approve();
            assert_eq!(other_tab.apply(&mut editor, opened, scope(2)), Err(AgentEditError::ChangedContext), "{format:?}");
            let changed = GalleryImportReview::capture(&editor, opened, scope(1), format, true, PARAGRAPH, read(), &call).unwrap().0.approve();
            let original = std::fs::read(&profile).unwrap();
            let mut replaced: serde_json::Value = serde_json::from_slice(&original).unwrap();
            replaced["organization"] = serde_json::json!("교체된 합성 기관");
            std::fs::write(&profile, serde_json::to_vec(&replaced).unwrap()).unwrap();
            assert_eq!(changed.apply(&mut editor, opened, scope(1)), Err(AgentEditError::SourceChanged), "{format:?}");
            std::fs::write(&profile, &original).unwrap();
            assert!(editor.encode_document(opened, format).unwrap() == before, "{format:?}");

            let applied = review.approve().apply(&mut editor, opened, scope(1)).unwrap_or_else(|error| panic!("{format:?}: {error}"));
            assert_eq!(applied.application, Ok(()), "{format:?}: nothing to apply");
            let applied = applied.version;
            assert_eq!(applied.revision, opened.revision + 1, "{format:?}: one edit");
            let added = editor.paragraph_style_declarations(applied).unwrap();
            assert!(added.starts_with(&styles) && added.iter().any(|(_, name)| name == ENTRIES[0].1), "{format:?}: {added:?}");
            assert!(!added.iter().any(|(_, name)| name == ENTRIES[1].1), "{format:?}: the other entry is not imported");
            let reopened = editor.open_document(&editor.encode_document(applied, format).unwrap()).unwrap();
            assert_eq!(editor.paragraph_style_declarations(reopened).unwrap(), added, "{format:?} reopened");

            // A review of the applied revision is stale once it is undone, and one Undo restores the bytes.
            let other = GalleryImportCall::parse(&serde_json::json!({"entry": ENTRIES[1].0})).unwrap();
            let late = GalleryImportReview::capture(&editor, applied, scope(1), format, true, PARAGRAPH, read(), &other).unwrap().0.approve();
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
        let (review, _) = GalleryImportReview::capture(&editor, created, scope(1), DocumentFormat::Hwpx, false, PARAGRAPH, source, &call)
            .unwrap_or_else(|error| panic!("{error}"));
        let applied = review.approve().apply(&mut editor, created, scope(1)).unwrap().version;
        assert_eq!(applied.revision, created.revision + 1);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let saved = editor.open_document(&editor.encode_document(applied, format).unwrap()).unwrap();
            assert!(editor.paragraph_style_declarations(saved).unwrap().iter().any(|(_, name)| name == ENTRIES[1].1), "{format:?}");
        }
        let undone = editor.undo(applied).unwrap();
        assert!(!editor.paragraph_style_declarations(undone).unwrap().iter().any(|(_, name)| name == ENTRIES[1].1));
    }
}
