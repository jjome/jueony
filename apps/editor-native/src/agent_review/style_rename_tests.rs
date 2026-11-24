use super::*;
use jueony_editor_native::Paragraph;
use rhwp_wrap::ParagraphStyleOwners;

struct RenameReview {
    editor: Arc<()>,
    version: DocumentVersion,
    id: u8,
    name: String,
    owners: ParagraphStyleOwners,
}

struct ApprovedRename(RenameReview);

impl RenameReview {
    fn capture(editor: &Jueony, version: DocumentVersion, paragraph: Paragraph, name: &str)
        -> Result<(Self, AgentReviewText), AgentEditError>
    {
        let id = editor.paragraph_style(version, paragraph).map_err(document_error)?;
        if id == 0 {
            return Err(AgentEditError::ProtectedRange);
        }
        let owners = editor.paragraph_style_owners(version, id).map_err(document_error)?;
        let styles = editor.paragraph_style_declarations(version).map_err(document_error)?;
        if styles.iter().any(|(_, label)| label == name) {
            return Err(AgentEditError::InvalidReplacement);
        }
        let old = &styles.iter().find(|(key, _)| *key == id).ok_or(AgentEditError::OutsideScope)?.1;
        let body = owners.body.iter().map(|at| format!("구역 {} 문단 {}", at.section + 1, at.paragraph + 1))
            .collect::<Vec<_>>().join(", ");
        let links = owners.next_style_sources.iter().map(u8::to_string).collect::<Vec<_>>().join(", ");
        let scope = format!("스타일 ID {id}\n본문: {body}\n다음 스타일 링크의 원본 ID: {links}");
        let comparison = AgentReviewText {
            before: format!("{scope}\n이름: {old}"),
            after: format!("{scope}\n이름: {name}"),
            changed: 1,
        };
        Ok((Self { editor: editor.review_identity(), version, id, name: name.into(), owners }, comparison))
    }

    fn approve(self) -> ApprovedRename {
        ApprovedRename(self)
    }
}

impl ApprovedRename {
    fn apply(self, editor: &mut Jueony, version: DocumentVersion, format: DocumentFormat)
        -> Result<DocumentVersion, AgentEditError>
    {
        let review = self.0;
        if !Arc::ptr_eq(&review.editor, &editor.review_identity()) || review.version.document != version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if review.version != version {
            return Err(AgentEditError::StaleRevision);
        }
        let compare = |before: &Jueony, v, after: &Jueony, w| {
            verify_copy(before, v, after, w)?;
            let catalog = |editor: &Jueony, version| editor.paragraph_style_declarations(version).map_err(document_error);
            if catalog(before, v)? != catalog(after, w)?
                || after.paragraph_style_owners(w, review.id).map_err(document_error)? != review.owners
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        };
        preflight_document(editor, version, format,
            |copy, before| {
                let after = copy.rename_paragraph_style(before, review.id, &review.name).map_err(document_error)?;
                verify_copy(editor, version, copy, after)?;
                let mut expected = editor.paragraph_style_declarations(version).map_err(document_error)?;
                expected.iter_mut().find(|(id, _)| *id == review.id).ok_or(AgentEditError::OutsideScope)?.1 = review.name.clone();
                if copy.paragraph_style_declarations(after).map_err(document_error)? != expected {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(after)
            },
            |copy, revision, path| copy.save_new_file(revision, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            compare,
        )?;
        editor.rename_paragraph_style(version, review.id, &review.name).map_err(document_error)
    }
}

#[test]
fn a009_synthetic_style_rename_approval_readback() {
    use rhwp_wrap::{DocumentFormat as WrapFormat, NewDocument, new_document, open_document};

    let mut seed = open();
    // The pinned wrapper accepts this canonical plain-story profile in both formats.
    let blank = new_document(NewDocument::default()).unwrap().encode(WrapFormat::Hwpx).unwrap();
    let blank = open_document(&blank).unwrap().encode(WrapFormat::Hwpx).unwrap();
    let blank = seed.open_document(&blank).unwrap();
    let body = Paragraph { section: 0, index: 0 };
    let at = TextPosition { paragraph: body, byte: 0 };
    let version = seed.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "한🙂글",
    }).unwrap();
    assert!(matches!(RenameReview::capture(&seed, version, body, "새 이름"), Err(AgentEditError::ProtectedRange)));
    let (version, id) = seed.create_paragraph_style(version, 0, "검토 이전").unwrap();
    let (version, link) = seed.create_paragraph_style(version, 0, "다른 정의").unwrap();
    let version = seed.set_next_paragraph_style(version, link, id).unwrap();
    let version = seed.set_paragraph_style(version, body, id).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join(format!("source.{ext}"));
        let original = seed.encode_document(version, format).unwrap();
        std::fs::write(&path, &original).unwrap();
        let mut editor = open();
        let opened = editor.open_file(path.clone()).unwrap();
        let before = Sha256::digest(editor.encode_document(opened, format).unwrap());
        let capture = || RenameReview::capture(&editor, opened, body, "검토 이후").unwrap();
        let (review, shown) = capture();
        assert_eq!(shown.changed, 1);
        assert!(shown.before.contains("검토 이전"));
        assert!(shown.after.contains("검토 이후"));
        assert!(shown.after.contains(&format!("스타일 ID {id}")));
        assert!(shown.after.contains("구역 1 문단 1"));
        assert!(shown.after.lines().nth(2).unwrap().ends_with(&link.to_string()));
        assert!(RenameReview::capture(&editor, opened, body, "다른 정의").is_err());
        assert!(RenameReview::capture(&editor, opened, body, "검토 이전").is_err());
        let stale = capture().0.approve();
        let mut other = open();
        let other_version = other.open_document(&original).unwrap();
        assert_eq!(capture().0.approve().apply(&mut other, other_version, format), Err(AgentEditError::StaleDocument));
        drop(capture());
        assert_eq!(Sha256::digest(editor.encode_document(opened, format).unwrap()), before);
        let applied = review.approve().apply(&mut editor, opened, format).unwrap();
        assert_eq!(applied.revision, opened.revision + 1);
        assert_eq!(stale.apply(&mut editor, applied, format), Err(AgentEditError::StaleRevision));
        assert_eq!(editor.paragraph(applied, body), Ok("한🙂글"));
        assert_eq!(editor.paragraph_style(applied, body), Ok(id));
        assert_eq!(editor.next_paragraph_style(applied, link), Ok(Some(id)));
        let undone = editor.undo(applied).unwrap();
        assert_eq!(Sha256::digest(editor.encode_document(undone, format).unwrap()), before);
        assert_eq!(std::fs::read(path).unwrap(), original);
        let table = editor.insert_table(undone, at, 1, 1).unwrap();
        assert!(RenameReview::capture(&editor, table, body, "검토 이후").is_err());
    }
}
