use super::*;
use jueony_editor_native::{Paragraph, workspaces::{WorkspaceCommand, WorkspaceId, WorkspaceStore}};

// Kept behind cfg(test) until the production review contract can authorize
// a shared style definition rather than a paragraph-local edit.
struct SyntheticReview {
    editor: Arc<()>,
    version: DocumentVersion,
    at: TextPosition,
    capture: AgentEditCapture,
    source: u8,
    next: u8,
    format: DocumentFormat,
    workspace: (Option<WorkspaceId>, u64),
}

struct ApprovedSyntheticReview(SyntheticReview);

fn style_links(editor: &Jueony, version: DocumentVersion) -> Result<Vec<(u8, String, Option<u8>)>, AgentEditError> {
    editor.paragraph_style_declarations(version).map_err(document_error)?
        .into_iter().map(|(id, name)| {
            Ok((id, name, editor.next_paragraph_style(version, id).map_err(document_error)?))
        }).collect()
}

fn unique_style_link(links: &[(u8, String, Option<u8>)], id: u8)
    -> Result<&(u8, String, Option<u8>), AgentEditError>
{
    let entry = links.iter().find(|entry| entry.0 == id).ok_or(AgentEditError::OutsideScope)?;
    if entry.1.trim().is_empty() || links.iter().filter(|other| other.1 == entry.1).count() != 1 {
        return Err(AgentEditError::OutsideScope);
    }
    Ok(entry)
}

#[test]
fn synthetic_next_style_rejects_ambiguous_display_names() {
    let links = [(1, "같은 이름".into(), Some(1)), (2, "같은 이름".into(), Some(2)), (3, "고유 이름".into(), None)];
    assert_eq!(unique_style_link(&links, 1), Err(AgentEditError::OutsideScope));
    assert_eq!(unique_style_link(&links, 2), Err(AgentEditError::OutsideScope));
    assert_eq!(unique_style_link(&links, 3), Ok(&links[2]));
}

impl SyntheticReview {
    fn prepare(
        editor: &Jueony, version: DocumentVersion, at: TextPosition,
        source: u8, next: u8, format: DocumentFormat, workspace: (Option<WorkspaceId>, u64),
    ) -> Result<Self, AgentEditError> {
        editor.check_body_format_source(version, at).map_err(document_error)?;
        if source == 0 || editor.paragraph_style(version, at.paragraph).map_err(document_error)? != source {
            return Err(AgentEditError::OutsideScope);
        }
        let links = style_links(editor, version)?;
        let current = unique_style_link(&links, source)?;
        unique_style_link(&links, next)?;
        if current.2 == Some(next) {
            return Err(AgentEditError::OutsideScope);
        }
        let text_len = editor.paragraph(version, at.paragraph).map_err(document_error)?.len();
        let capture = AgentEditCapture::capture(editor, version, TextRange {
            paragraph: at.paragraph, bytes: 0..text_len,
        })?;
        Ok(Self { editor: editor.review_identity(), version, at, capture, source, next, format, workspace })
    }

    fn approve(self) -> ApprovedSyntheticReview {
        ApprovedSyntheticReview(self)
    }
}

impl ApprovedSyntheticReview {
    fn apply(self, editor: &mut Jueony, version: DocumentVersion, at: TextPosition, workspace: (Option<WorkspaceId>, u64)) -> Result<DocumentVersion, AgentEditError> {
        let review = self.0;
        if !Arc::ptr_eq(&review.editor, &editor.review_identity()) || review.version.document != version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if review.version != version {
            return Err(AgentEditError::StaleRevision);
        }
        if review.workspace != workspace {
            return Err(AgentEditError::ChangedContext);
        }
        if review.at != at {
            return Err(AgentEditError::OutsideScope);
        }
        review.capture.validate_context(editor, version)?;
        let mut expected = style_links(editor, version)?;
        expected.iter_mut().find(|entry| entry.0 == review.source)
            .ok_or(AgentEditError::OutsideScope)?.2 = Some(review.next);
        preflight_document(editor, version, review.format,
            |copy, before| {
                let after = copy.set_next_paragraph_style(before, review.source, review.next).map_err(document_error)?;
                verify_copy(editor, version, copy, after)?;
                if after == before || style_links(copy, after)? != expected {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(after)
            },
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, version, after, reopened| {
                verify_copy(before, version, after, reopened)?;
                if style_links(before, version)? != style_links(after, reopened)? {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        )?;
        editor.set_next_paragraph_style(version, review.source, review.next).map_err(document_error)
    }
}

#[test]
fn synthetic_next_style_review_uses_app_revision_and_copy_readback() {
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let text = "본문🙂";
    let at = TextPosition { paragraph, byte: "본문".len() };
    let version = seed.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
    }).unwrap();
    let (version, source) = seed.create_paragraph_style(version, 0, "합성 제목").unwrap();
    let (version, next) = seed.create_paragraph_style(version, 0, "합성 본문").unwrap();
    let version = seed.set_paragraph_style(version, paragraph, source).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join(format!("source.{ext}"));
        let original = seed.encode_document(version, format).unwrap();
        std::fs::write(&path, &original).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무".into() }).unwrap();
        let workspace = store.state().active_workspace();
        let stamp = (workspace, store.state().revision());
        let mut editor = open();
        let opened = editor.open_file(path.clone()).unwrap();
        let original_links = style_links(&editor, opened).unwrap();
        assert_eq!(editor.next_paragraph_style(opened, source), Ok(Some(source)));
        assert!(SyntheticReview::prepare(&editor, opened, at, source, u8::MAX, format, stamp).is_err());
        assert!(SyntheticReview::prepare(&editor, opened, at, 0, next, format, stamp).is_err());
        assert!(SyntheticReview::prepare(&editor, opened, at, next, source, format, stamp).is_err());
        assert!(SyntheticReview::prepare(&editor, opened, at, source, source, format, stamp).is_err());
        let prepare = |editor: &Jueony| SyntheticReview::prepare(editor, opened, at, source, next, format, stamp).unwrap();
        drop(prepare(&editor)); // Dismissal never reaches the approval port.
        let stale = prepare(&editor).approve();
        let mut other = open();
        let other_version = other.open_document(&original).unwrap();
        assert_eq!(prepare(&editor).approve().apply(&mut other, other_version, at, stamp), Err(AgentEditError::StaleDocument));
        let moved = TextPosition { paragraph, byte: 0 };
        assert_eq!(prepare(&editor).approve().apply(&mut editor, opened, moved, stamp), Err(AgentEditError::OutsideScope));
        let character = editor.character_style_declarations(opened).unwrap()[0].0;
        assert!(SyntheticReview::prepare(&editor, opened, at, source, character, format, stamp).is_err());
        assert!(SyntheticReview::prepare(&editor, opened, at, character, next, format, stamp).is_err());
        store.apply(WorkspaceCommand::RenameWorkspace {
            workspace: workspace.unwrap(), name: "수정한 업무".into(),
        }).unwrap();
        let changed_stamp = (store.state().active_workspace(), store.state().revision());
        assert_eq!(prepare(&editor).approve().apply(&mut editor, opened, at, changed_stamp), Err(AgentEditError::ChangedContext));
        let approved = SyntheticReview::prepare(&editor, opened, at, source, next, format, changed_stamp).unwrap().approve();
        let applied = approved.apply(&mut editor, opened, at, changed_stamp).unwrap();
        assert_eq!(applied.revision, opened.revision + 1);
        assert_eq!(stale.apply(&mut editor, applied, at, stamp), Err(AgentEditError::StaleRevision));
        assert_eq!(editor.next_paragraph_style(applied, source), Ok(Some(next)));
        assert_eq!(editor.paragraph_style(applied, paragraph), Ok(source));
        assert_eq!(editor.paragraph(applied, paragraph), Ok(text));
        let undone = editor.undo(applied).unwrap();
        assert_eq!(style_links(&editor, undone).unwrap(), original_links);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.next_paragraph_style(redone, source), Ok(Some(next)));
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let late = SyntheticReview::prepare(&editor, redone, at, source, source, format, changed_stamp).unwrap().approve();
        std::fs::write(&path, b"external replacement").unwrap();
        assert_eq!(late.apply(&mut editor, redone, at, changed_stamp), Err(AgentEditError::SourceChanged));
        assert_eq!(editor.next_paragraph_style(redone, source), Ok(Some(next)));
        assert_eq!(std::fs::read(path).unwrap(), b"external replacement");
    }
}
