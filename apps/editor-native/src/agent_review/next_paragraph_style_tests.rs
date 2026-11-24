use super::*;
use jueony_editor_native::Paragraph;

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
}

struct ApprovedSyntheticReview(SyntheticReview);

fn style_links(editor: &Jueony, version: DocumentVersion) -> Result<Vec<(u8, String, Option<u8>)>, AgentEditError> {
    editor.paragraph_style_declarations(version).map_err(document_error)?
        .into_iter().map(|(id, name)| {
            Ok((id, name, editor.next_paragraph_style(version, id).map_err(document_error)?))
        }).collect()
}

impl SyntheticReview {
    fn prepare(
        editor: &Jueony, version: DocumentVersion, at: TextPosition,
        source: u8, next: u8, format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        editor.check_body_format_source(version, at).map_err(document_error)?;
        if source == 0 || editor.paragraph_style(version, at.paragraph).map_err(document_error)? != source {
            return Err(AgentEditError::OutsideScope);
        }
        let links = style_links(editor, version)?;
        let current = links.iter().find(|entry| entry.0 == source).ok_or(AgentEditError::OutsideScope)?;
        if !links.iter().any(|entry| entry.0 == next) || current.2 == Some(next) {
            return Err(AgentEditError::OutsideScope);
        }
        let text_len = editor.paragraph(version, at.paragraph).map_err(document_error)?.len();
        let capture = AgentEditCapture::capture(editor, version, TextRange {
            paragraph: at.paragraph, bytes: 0..text_len,
        })?;
        Ok(Self { editor: editor.review_identity(), version, at, capture, source, next, format })
    }

    fn approve(self) -> ApprovedSyntheticReview {
        ApprovedSyntheticReview(self)
    }
}

impl ApprovedSyntheticReview {
    fn apply(self, editor: &mut Jueony, version: DocumentVersion, at: TextPosition) -> Result<DocumentVersion, AgentEditError> {
        let review = self.0;
        if !Arc::ptr_eq(&review.editor, &editor.review_identity()) || review.version.document != version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if review.version != version {
            return Err(AgentEditError::StaleRevision);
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
        let mut editor = open();
        let opened = editor.open_file(path.clone()).unwrap();
        let original_links = style_links(&editor, opened).unwrap();
        assert_eq!(editor.next_paragraph_style(opened, source), Ok(Some(source)));
        assert!(SyntheticReview::prepare(&editor, opened, at, source, u8::MAX, format).is_err());
        assert!(SyntheticReview::prepare(&editor, opened, at, 0, next, format).is_err());
        assert!(SyntheticReview::prepare(&editor, opened, at, next, source, format).is_err());
        assert!(SyntheticReview::prepare(&editor, opened, at, source, source, format).is_err());
        let prepare = |editor: &Jueony| SyntheticReview::prepare(editor, opened, at, source, next, format).unwrap();
        drop(prepare(&editor)); // Dismissal never reaches the approval port.
        let stale = prepare(&editor).approve();
        let approved = prepare(&editor).approve();
        let mut other = open();
        let other_version = other.open_document(&original).unwrap();
        assert_eq!(prepare(&editor).approve().apply(&mut other, other_version, at), Err(AgentEditError::StaleDocument));
        let moved = TextPosition { paragraph, byte: 0 };
        assert_eq!(prepare(&editor).approve().apply(&mut editor, opened, moved), Err(AgentEditError::OutsideScope));
        let applied = approved.apply(&mut editor, opened, at).unwrap();
        assert_eq!(applied.revision, opened.revision + 1);
        assert_eq!(stale.apply(&mut editor, applied, at), Err(AgentEditError::StaleRevision));
        assert_eq!(editor.next_paragraph_style(applied, source), Ok(Some(next)));
        assert_eq!(editor.paragraph_style(applied, paragraph), Ok(source));
        assert_eq!(editor.paragraph(applied, paragraph), Ok(text));
        let undone = editor.undo(applied).unwrap();
        assert_eq!(style_links(&editor, undone).unwrap(), original_links);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.next_paragraph_style(redone, source), Ok(Some(next)));
        assert_eq!(std::fs::read(path).unwrap(), original);
    }
}
