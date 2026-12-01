//! N011: an Agent-proposed import of one paragraph style from a source document the user chose.
//!
//! The source file is chosen and read here, and only its paragraph style names and the user's
//! reviewed request are sent. The model names one of those styles and the name it takes in this
//! document. The review pins the source bytes and fingerprint, this document's style list and the
//! tab and workspace scope, imports on a same-format copy, saves and reopens it, and imports into
//! the live document only after approval and only if none of them changed since.

use std::path::Path;

use super::*;
use super::next_paragraph_style::NextStyleScope;
use jueony_editor_native::view_preferences::DocumentContentFingerprint;

/// Longest style name the Agent path proposes, in characters.
const MAX_NAME_CHARS: usize = 64;

/// A parsed tool call. Nothing is resolved against a document yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StyleImportCall {
    style: String,
    name: String,
}

impl StyleImportCall {
    /// Reads the tool arguments: the exact source style name and the name it takes here. Unknown
    /// or missing keys and names with control characters or outer spaces are refused.
    pub(crate) fn parse(arguments: &serde_json::Value) -> Result<Self, AgentEditError> {
        let invalid = AgentEditError::InvalidReplacement;
        let fields = arguments.as_object().ok_or(invalid)?;
        if fields.len() != 2 || fields.keys().any(|key| key != "style" && key != "name") {
            return Err(invalid);
        }
        let text = |key: &str| {
            let value = fields.get(key).and_then(serde_json::Value::as_str).ok_or(invalid)?;
            if value.is_empty() || value.trim() != value || value.chars().count() > MAX_NAME_CHARS
                || value.chars().any(char::is_control)
            {
                return Err(invalid);
            }
            Ok(value.to_owned())
        };
        Ok(Self { style: text("style")?, name: text("name")? })
    }

    pub(crate) fn style(&self) -> &str {
        &self.style
    }
}

/// The source document the user chose, read once. Its bytes are what the review imports from.
pub(crate) struct StyleImportSource {
    path: PathBuf,
    bytes: Vec<u8>,
    fingerprint: DocumentContentFingerprint,
    styles: Vec<(u8, String)>,
}

impl StyleImportSource {
    /// Reads `path` as an HWP or HWPX document whose extension matches its format and lists its
    /// paragraph styles. The opened document must be the bytes read.
    pub(crate) fn read(path: &Path) -> Result<Self, AgentEditError> {
        let bytes = std::fs::read(path).map_err(|_| AgentEditError::SourceUnavailable)?;
        let fingerprint = DocumentContentFingerprint::of(&bytes);
        let mut source = open();
        let version = source.open_file(path.to_owned()).map_err(|_| AgentEditError::SourceUnavailable)?;
        if source.view_source(version).ok().map(|(_, stamp)| stamp) != Some(fingerprint) {
            return Err(AgentEditError::SourceChanged);
        }
        let styles = source.paragraph_style_declarations(version).map_err(document_error)?;
        Ok(Self { path: path.to_owned(), bytes, fingerprint, styles })
    }

    /// Source style names that name exactly one paragraph style, the only ones a call can pick.
    pub(crate) fn names(&self) -> Vec<String> {
        self.styles.iter().map(|(_, name)| name)
            .filter(|name| !name.trim().is_empty() && self.styles.iter().filter(|(_, other)| other == *name).count() == 1)
            .cloned().collect()
    }

    pub(crate) fn file_name(&self) -> String {
        self.path.file_name().map_or_else(|| self.path.display().to_string(), |name| name.to_string_lossy().into_owned())
    }

    /// The file still holds the bytes read at capture.
    fn unchanged(&self) -> Result<(), AgentEditError> {
        let bytes = std::fs::read(&self.path).map_err(|_| AgentEditError::SourceChanged)?;
        if DocumentContentFingerprint::of(&bytes) != self.fingerprint {
            return Err(AgentEditError::SourceChanged);
        }
        Ok(())
    }
}

pub(crate) struct StyleImportReview {
    editor: Arc<()>,
    version: DocumentVersion,
    scope: NextStyleScope,
    format: DocumentFormat,
    source: StyleImportSource,
    style: u8,
    label: String,
    name: String,
    catalog: Vec<(u8, String)>,
    imported: u8,
}

pub(crate) struct ApprovedStyleImport(StyleImportReview);

impl StyleImportReview {
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, scope: NextStyleScope, format: DocumentFormat,
        source: StyleImportSource, call: &StyleImportCall,
    ) -> Result<(Self, AgentReviewText), AgentEditError> {
        if scope.0.is_none() {
            return Err(AgentEditError::ChangedContext);
        }
        let mut named = source.styles.iter().filter(|(_, label)| *label == call.style);
        let (style, label) = named.next().cloned().ok_or(AgentEditError::OutsideScope)?;
        if named.next().is_some() {
            return Err(AgentEditError::OutsideScope);
        }
        let catalog = editor.paragraph_style_declarations(version).map_err(document_error)?;
        // The import refuses a name this document already uses; say so before copying.
        if catalog.iter().any(|(_, existing)| existing.trim().eq_ignore_ascii_case(&call.name)) {
            return Err(AgentEditError::OutsideScope);
        }
        source.unchanged()?;
        let mut review = Self {
            editor: editor.review_identity(), version, scope, format, source, style, label,
            name: call.name.clone(), catalog, imported: 0,
        };
        review.imported = review.preflight(editor)?;
        let text = review.structured();
        Ok((review, AgentReviewText { before: text.before, after: text.after, changed: 1 }))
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
        if self.scope != scope || editor.paragraph_style_declarations(version).map_err(document_error)? != self.catalog {
            return Err(AgentEditError::ChangedContext);
        }
        self.source.unchanged()?;
        verify_bound_source(editor, version)
    }

    pub(crate) fn approve(self) -> ApprovedStyleImport {
        ApprovedStyleImport(self)
    }

    /// The new style and its source, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text of the import and places its unit from the same values.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let location = format!("문단 스타일 ID {}", self.imported);
        let after = format!("새 문단 스타일 {}", self.name);
        let source = format!("원본 {} · 문단 스타일 {} (#{})", self.source.file_name(), self.label, self.style);
        let before = format!("가져오기 전 문단 스타일 {}개", self.catalog.len());
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::insert(StructureKind::Style, &location, &after))
            .both(&source).both("\n").sides(&before, &after);
        text.finish()
    }

    /// Imports on a same-format copy, saves and reopens it, and returns the new style's ID.
    fn preflight(&self, editor: &Jueony) -> Result<u8, AgentEditError> {
        let imported = std::cell::Cell::new(None);
        let catalog = |editor: &Jueony, version| editor.paragraph_style_declarations(version).map_err(document_error);
        preflight_document(editor, self.version, self.format,
            |copy, before| {
                if catalog(copy, before)? != self.catalog {
                    return Err(AgentEditError::PreflightReadback);
                }
                let (after, id) = copy.import_paragraph_style(before, &self.source.bytes, self.style, &self.name)
                    .map_err(document_error)?;
                // Exactly one style is added; one that brings others along is not this review.
                let mut expected = self.catalog.clone();
                expected.push((id, self.name.clone()));
                if catalog(copy, after)? != expected {
                    return Err(AgentEditError::PreflightReadback);
                }
                imported.set(Some(id));
                Ok(after)
            },
            |copy, revision, path| copy.save_new_file(revision, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, v, after, w| {
                verify_copy(before, v, after, w)?;
                if catalog(before, v)? != catalog(after, w)? {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        )?;
        imported.get().ok_or(AgentEditError::PreflightReadback)
    }
}

impl ApprovedStyleImport {
    pub(crate) fn apply(self, editor: &mut Jueony, version: DocumentVersion, scope: NextStyleScope)
        -> Result<DocumentVersion, AgentEditError>
    {
        let review = self.0;
        review.check(editor, version, scope)?;
        editor.import_paragraph_style(version, &review.source.bytes, review.style, &review.name)
            .map(|(version, _)| version).map_err(document_error)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::document_tabs::DocumentTabId;
    use jueony_editor_native::Paragraph;

    pub(crate) const SOURCE_STYLE: &str = "N011 원본 제목";

    /// A source document with one added paragraph style, written as `format` into `folder`.
    pub(crate) fn write_source(folder: &Path, format: DocumentFormat) -> PathBuf {
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let (version, _) = seed.create_paragraph_style(blank, 0, SOURCE_STYLE).unwrap();
        let path = folder.join(match format { DocumentFormat::Hwp => "source.hwp", DocumentFormat::Hwpx => "source.hwpx" });
        std::fs::write(&path, seed.encode_document(version, format).unwrap()).unwrap();
        path
    }

    /// A target document with one body paragraph, opened from a file written as `format`.
    pub(crate) fn open_target(folder: &Path, format: DocumentFormat) -> (Jueony, DocumentVersion) {
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let typed = seed.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "가져올 대상🙂",
        }).unwrap();
        let path = folder.join(match format { DocumentFormat::Hwp => "target.hwp", DocumentFormat::Hwpx => "target.hwpx" });
        std::fs::write(&path, seed.encode_document(typed, format).unwrap()).unwrap();
        let mut editor = open();
        let version = editor.open_file(path).unwrap();
        (editor, version)
    }

    pub(crate) fn scope(tab: u64) -> NextStyleScope {
        (DocumentTabId::new(tab), None)
    }

    #[test]
    fn n011_agent_call_parsing_refuses_unknown_missing_or_padded_fields() {
        let parse = |value: serde_json::Value| StyleImportCall::parse(&value);
        let call = parse(serde_json::json!({"style": SOURCE_STYLE, "name": "가져온 제목"})).unwrap();
        assert_eq!((call.style.as_str(), call.name.as_str()), (SOURCE_STYLE, "가져온 제목"));
        for refused in [
            serde_json::json!({"style": SOURCE_STYLE}),
            serde_json::json!({"name": "가져온 제목"}),
            serde_json::json!({"style": SOURCE_STYLE, "name": ""}),
            serde_json::json!({"style": SOURCE_STYLE, "name": " 가져온 제목"}),
            serde_json::json!({"style": SOURCE_STYLE, "name": "줄\n바꿈"}),
            serde_json::json!({"style": SOURCE_STYLE, "name": "가".repeat(MAX_NAME_CHARS + 1)}),
            serde_json::json!({"style": SOURCE_STYLE, "name": "가져온 제목", "next": "본문"}),
            serde_json::json!({"style": 3, "name": "가져온 제목"}),
            serde_json::json!([SOURCE_STYLE, "가져온 제목"]),
        ] {
            assert_eq!(parse(refused.clone()), Err(AgentEditError::InvalidReplacement), "{refused}");
        }
    }

    #[test]
    fn n011_agent_style_import_is_reviewed_preflighted_and_applied_once_in_both_formats() {
        let call = StyleImportCall::parse(&serde_json::json!({"style": SOURCE_STYLE, "name": "N011 가져온 제목"})).unwrap();
        for (source_format, format) in [
            (DocumentFormat::Hwp, DocumentFormat::Hwp), (DocumentFormat::Hwpx, DocumentFormat::Hwpx),
            (DocumentFormat::Hwp, DocumentFormat::Hwpx), (DocumentFormat::Hwpx, DocumentFormat::Hwp),
        ] {
            let label = format!("{source_format:?}->{format:?}");
            let scratch = tempfile::tempdir().unwrap();
            let source_path = write_source(scratch.path(), source_format);
            let source_bytes = std::fs::read(&source_path).unwrap();
            let read = || StyleImportSource::read(&source_path).unwrap();
            assert!(read().names().contains(&SOURCE_STYLE.to_owned()), "{label}");
            let (mut editor, opened) = open_target(scratch.path(), format);
            let before = editor.encode_document(opened, format).unwrap();
            let catalog = editor.paragraph_style_declarations(opened).unwrap();

            // A style the source does not have, a name this document uses and a missing tab are refused.
            let missing = StyleImportCall::parse(&serde_json::json!({"style": "없는 스타일", "name": "새 이름"})).unwrap();
            assert!(matches!(StyleImportReview::capture(&editor, opened, scope(1), format, read(), &missing),
                Err(AgentEditError::OutsideScope)), "{label}");
            let taken = StyleImportCall::parse(&serde_json::json!({"style": SOURCE_STYLE, "name": catalog[0].1})).unwrap();
            assert!(matches!(StyleImportReview::capture(&editor, opened, scope(1), format, read(), &taken),
                Err(AgentEditError::OutsideScope)), "{label}");
            assert!(matches!(StyleImportReview::capture(&editor, opened, (None, None), format, read(), &call),
                Err(AgentEditError::ChangedContext)), "{label}");

            let (review, shown) = StyleImportReview::capture(&editor, opened, scope(1), format, read(), &call)
                .unwrap_or_else(|error| panic!("{label}: {error}"));
            assert!(shown.after.contains("새 문단 스타일 N011 가져온 제목"), "{label}: {}", shown.after);
            assert!(shown.before.contains(SOURCE_STYLE), "{label}: {}", shown.before);
            assert_eq!(review.structure_units().len(), 1, "{label}");
            // Capturing changes nothing in the live document.
            assert!(editor.encode_document(opened, format).unwrap() == before, "{label}");

            // Another tab, and a source file changed after the review, are refused unchanged.
            let other_tab = StyleImportReview::capture(&editor, opened, scope(1), format, read(), &call).unwrap().0.approve();
            assert_eq!(other_tab.apply(&mut editor, opened, scope(2)), Err(AgentEditError::ChangedContext), "{label}");
            let changed = StyleImportReview::capture(&editor, opened, scope(1), format, read(), &call).unwrap().0.approve();
            std::fs::write(&source_path, b"changed synthetic source").unwrap();
            assert_eq!(changed.apply(&mut editor, opened, scope(1)), Err(AgentEditError::SourceChanged), "{label}");
            std::fs::write(&source_path, &source_bytes).unwrap();
            assert!(editor.encode_document(opened, format).unwrap() == before, "{label}");

            let applied = review.approve().apply(&mut editor, opened, scope(1)).unwrap_or_else(|error| panic!("{label}: {error}"));
            assert_eq!(applied.revision, opened.revision + 1, "{label}: one edit");
            let added = editor.paragraph_style_declarations(applied).unwrap();
            assert_eq!(added.len(), catalog.len() + 1, "{label}");
            assert_eq!(added.last().map(|(_, name)| name.as_str()), Some("N011 가져온 제목"), "{label}");
            let saved = editor.encode_document(applied, format).unwrap();
            let reopened = editor.open_document(&saved).unwrap();
            assert_eq!(editor.paragraph_style_declarations(reopened).unwrap(), added, "{label} reopened");
            // The same request again is refused: the name is now taken.
            assert!(matches!(StyleImportReview::capture(&editor, applied, scope(1), format, read(), &call),
                Err(AgentEditError::OutsideScope)), "{label}");

            // A review of the applied revision is stale once it is undone, and one Undo restores the bytes.
            let again = StyleImportCall::parse(&serde_json::json!({"style": SOURCE_STYLE, "name": "N011 두 번째"})).unwrap();
            let late = StyleImportReview::capture(&editor, applied, scope(1), format, read(), &again).unwrap().0.approve();
            let undone = editor.undo(applied).unwrap();
            assert_eq!(late.apply(&mut editor, undone, scope(1)), Err(AgentEditError::StaleRevision), "{label}");
            assert!(editor.encode_document(undone, format).unwrap() == before, "{label}: one Undo");
            assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes, "{label}: the source is not rewritten");
        }
    }
}
