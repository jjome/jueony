use super::{
    AgentEditCapture, AgentEditError, AgentReviewText, DocumentFormat, DocumentVersion, EditReceipt,
    Jueony, TextPosition, TextRange, document_error, preflight_document, verify_copy,
};
use jueony_editor_native::bookmark_editing::BodyBookmark;
use std::sync::Arc;

/// The caller cannot supply coordinates through a tool response.
pub(crate) struct AddBookmarkCall {
    pub(crate) slot: usize,
    pub(crate) name: String,
}

pub(crate) struct BookmarkTarget {
    editor: Arc<()>,
    version: DocumentVersion,
    at: TextPosition,
    context: AgentEditCapture,
}

pub(crate) struct BookmarkReview {
    target: BookmarkTarget,
    name: String,
    previous: Option<BodyBookmark>,
}

pub(crate) struct RenameBookmarkTarget {
    point: BookmarkTarget,
    previous: BodyBookmark,
}

pub(crate) struct RenameBookmarkCall {
    pub(crate) slot: usize,
    pub(crate) name: String,
}

pub(crate) struct ApprovedBookmarkReview(BookmarkReview);

pub(crate) struct DeleteBookmarkTarget {
    point: BookmarkTarget,
    bookmark: BodyBookmark,
}

pub(crate) struct DeleteBookmarkCall {
    pub(crate) slot: usize,
}

pub(crate) struct DeleteBookmarkReview(DeleteBookmarkTarget);
pub(crate) struct ApprovedDeleteBookmarkReview(DeleteBookmarkReview);

impl BookmarkTarget {
    pub(crate) fn capture(editor: &Jueony, version: DocumentVersion, at: TextPosition) -> Result<Self, AgentEditError> {
        let paragraph = editor.paragraph(version, at.paragraph).map_err(document_error)?;
        if at.byte >= paragraph.len() {
            return Err(AgentEditError::InvalidRange);
        }
        Self::capture_at(editor, version, at)
    }

    fn capture_at(editor: &Jueony, version: DocumentVersion, at: TextPosition) -> Result<Self, AgentEditError> {
        let context = AgentEditCapture::capture(editor, version, TextRange {
            paragraph: at.paragraph, bytes: at.byte..at.byte,
        })?;
        Ok(Self { editor: editor.review_identity(), version, at, context })
    }

    fn verify(&self, editor: &Jueony, version: DocumentVersion, at: TextPosition) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&self.editor, &editor.review_identity()) || version.document != self.version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if version != self.version {
            return Err(AgentEditError::StaleRevision);
        }
        if at != self.at {
            return Err(AgentEditError::OutsideScope);
        }
        self.context.validate_context(editor, version)
    }

    /// Run the existing structural guard on an in-memory copy before requesting a name.
    pub(crate) fn check_supported(&self, editor: &Jueony, format: DocumentFormat) -> Result<(), AgentEditError> {
        self.probe(editor, format, |copy, version, name| {
            copy.add_body_bookmark(version, self.at, name).map_err(document_error)?;
            Ok(())
        })
    }

    fn probe(&self, editor: &Jueony, format: DocumentFormat,
        edit: impl FnOnce(&mut Jueony, DocumentVersion, &str) -> Result<(), AgentEditError>,
    ) -> Result<(), AgentEditError> {
        let bytes = editor.encode_document(self.version, format).map_err(document_error)?;
        let mut copy = super::open();
        let version = copy.open_document(&bytes).map_err(document_error)?;
        verify_copy(editor, self.version, &copy, version)?;
        let existing = copy.body_bookmarks(version).map_err(document_error)?;
        let name = (0..=existing.len()).map(|index| format!("Jueony Point Bookmark {index}"))
            .find(|name| !existing.iter().any(|bookmark| &bookmark.name == name))
            .expect("more candidate names than existing bookmarks");
        edit(&mut copy, version, &name)
    }

    pub(crate) fn propose(
        self, editor: &Jueony, version: DocumentVersion, at: TextPosition, calls: Vec<AddBookmarkCall>,
    ) -> Result<(BookmarkReview, AgentReviewText), String> {
        self.verify(editor, version, at).map_err(|error| error.to_string())?;
        let [AddBookmarkCall { slot: 0, name }] = calls.as_slice() else {
            return Err("본문 책갈피 슬롯 0에 이름 하나만 제안할 수 있습니다.".into());
        };
        self.review(editor, version, name, None)
    }

    fn review(
        self, editor: &Jueony, version: DocumentVersion, name: &str, previous: Option<BodyBookmark>,
    ) -> Result<(BookmarkReview, AgentReviewText), String> {
        if name.trim().is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
            return Err("책갈피 이름은 제어 문자 없이 1~100자로 입력하세요.".into());
        }
        let existing = editor.body_bookmarks(version).map_err(|error| document_error(error).to_string())?;
        if previous.as_ref().is_some_and(|bookmark| !existing.contains(bookmark)) {
            return Err(AgentEditError::ChangedContext.to_string());
        }
        if previous.as_ref().is_some_and(|bookmark| bookmark.name == name) {
            return Err("책갈피 이름이 바뀌지 않았습니다.".into());
        }
        if existing.iter().any(|bookmark| bookmark.name == name) {
            return Err("이미 같은 이름의 책갈피가 있습니다.".into());
        }
        let text = bookmark_text(self.at, BookmarkChange::Set(previous.as_ref().map(|bookmark| bookmark.name.as_str())), name);
        let comparison = AgentReviewText { before: text.before, after: text.after, changed: 1 };
        Ok((BookmarkReview { target: self, name: name.to_owned(), previous }, comparison))
    }
}

impl RenameBookmarkTarget {
    pub(crate) fn check_supported(&self, editor: &Jueony, format: DocumentFormat) -> Result<(), AgentEditError> {
        self.point.probe(editor, format, |copy, version, name| {
            if !copy.body_bookmarks(version).map_err(document_error)?.contains(&self.previous) {
                return Err(AgentEditError::PreflightReadback);
            }
            copy.rename_body_bookmark(version, self.previous.address, name).map_err(document_error)?;
            Ok(())
        })
    }

    pub(crate) fn capture(editor: &Jueony, version: DocumentVersion, previous: BodyBookmark) -> Result<Self, AgentEditError> {
        let point = BookmarkTarget::capture(editor, version, previous.position)?;
        Ok(Self { point, previous })
    }

    pub(crate) fn propose(
        self, editor: &Jueony, version: DocumentVersion, at: TextPosition, calls: Vec<RenameBookmarkCall>,
    ) -> Result<(BookmarkReview, AgentReviewText), String> {
        self.point.verify(editor, version, at).map_err(|error| error.to_string())?;
        let [RenameBookmarkCall { slot: 0, name }] = calls.as_slice() else {
            return Err("본문 책갈피 슬롯 0에 이름 하나만 제안할 수 있습니다.".into());
        };
        self.point.review(editor, version, name, Some(self.previous))
    }
}

impl BookmarkReview {
    pub(crate) fn approve(self) -> ApprovedBookmarkReview {
        ApprovedBookmarkReview(self)
    }

    /// The added or renamed point bookmark, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        let previous = self.previous.as_ref().map(|bookmark| bookmark.name.as_str());
        bookmark_text(self.target.at, BookmarkChange::Set(previous), &self.name).units
    }

    fn edit(&self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, AgentEditError> {
        if let Some(previous) = &self.previous {
            let mut expected = editor.body_bookmarks(version).map_err(document_error)?;
            let bookmark = expected.iter_mut().find(|bookmark| **bookmark == *previous)
                .ok_or(AgentEditError::ChangedContext)?;
            bookmark.name.clone_from(&self.name);
            let updated = editor.rename_body_bookmark(version, previous.address, &self.name).map_err(document_error)?;
            if updated == version || editor.body_bookmarks(updated).map_err(document_error)? != expected {
                return Err(AgentEditError::PreflightReadback);
            }
            return Ok(updated);
        }
        let receipt = editor.add_body_bookmark(version, self.target.at, &self.name).map_err(document_error)?;
        let bookmarks = editor.body_bookmarks(receipt.version).map_err(document_error)?;
        if !bookmarks.iter().any(|bookmark| bookmark.address == receipt.address
            && bookmark.position == self.target.at && bookmark.name == self.name)
        {
            return Err(AgentEditError::PreflightReadback);
        }
        Ok(receipt.version)
    }
}

impl ApprovedBookmarkReview {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, at: TextPosition, format: DocumentFormat,
    ) -> Result<EditReceipt, AgentEditError> {
        let review = self.0;
        review.target.verify(editor, version, at)?;
        preflight_document(editor, version, format, |copy, version| review.edit(copy, version), |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_bookmark_copy)?;
        let version = if let Some(previous) = &review.previous {
            if !editor.body_bookmarks(version).map_err(document_error)?.contains(previous) {
                return Err(AgentEditError::ChangedContext);
            }
            editor.rename_body_bookmark(version, previous.address, &review.name).map_err(document_error)?
        } else {
            editor.add_body_bookmark(version, at, &review.name).map_err(document_error)?.version
        };
        Ok(EditReceipt { version, caret: at })
    }
}

impl DeleteBookmarkTarget {
    pub(crate) fn check_supported(&self, editor: &Jueony, format: DocumentFormat) -> Result<(), AgentEditError> {
        self.point.probe(editor, format, |copy, version, _| {
            if !copy.body_bookmarks(version).map_err(document_error)?.contains(&self.bookmark) {
                return Err(AgentEditError::PreflightReadback);
            }
            copy.delete_body_bookmark(version, self.bookmark.address).map_err(document_error)?;
            Ok(())
        })
    }

    pub(crate) fn capture(editor: &Jueony, version: DocumentVersion, bookmark: BodyBookmark) -> Result<Self, AgentEditError> {
        let point = BookmarkTarget::capture_at(editor, version, bookmark.position)?;
        Ok(Self { point, bookmark })
    }

    fn verify(
        &self, editor: &Jueony, version: DocumentVersion, at: TextPosition, bookmark: Option<&BodyBookmark>,
    ) -> Result<(), AgentEditError> {
        self.point.verify(editor, version, at)?;
        if bookmark != Some(&self.bookmark) {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(())
    }

    pub(crate) fn propose(
        self, editor: &Jueony, version: DocumentVersion, at: TextPosition, bookmark: Option<&BodyBookmark>,
        calls: Vec<DeleteBookmarkCall>,
    ) -> Result<(DeleteBookmarkReview, AgentReviewText), String> {
        self.verify(editor, version, at, bookmark).map_err(|error| error.to_string())?;
        let [DeleteBookmarkCall { slot: 0 }] = calls.as_slice() else {
            return Err("현재 본문의 점 책갈피 슬롯 0 하나만 삭제할 수 있습니다.".into());
        };
        let text = bookmark_text(at, BookmarkChange::Delete, &self.bookmark.name);
        Ok((DeleteBookmarkReview(self), AgentReviewText { before: text.before, after: text.after, changed: 1 }))
    }
}

/// What happens to the point bookmark at one caret.
enum BookmarkChange<'a> {
    /// Adds a bookmark, or renames the one with this previous name.
    Set(Option<&'a str>),
    Delete,
}

/// Writes the approval text of one point bookmark change and places its unit from the same names.
fn bookmark_text(at: TextPosition, change: BookmarkChange<'_>, name: &str) -> crate::review_structure::BuiltReviewText {
    use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
    let location = format!("본문 · 구역 {} · 문단 {} · UTF-8 위치 {}", at.paragraph.section + 1,
        at.paragraph.index + 1, at.byte);
    let (unit, before, after) = match change {
        BookmarkChange::Set(Some(previous)) => (StructureUnit::replace(StructureKind::Bookmark, &location, previous, name),
            format!("\r\n기존 점 책갈피: {previous}"), format!("\r\n점 책갈피 이름 변경: {name}")),
        BookmarkChange::Set(None) => (StructureUnit::insert(StructureKind::Bookmark, &location, name),
            String::new(), format!("\r\n점 책갈피 추가: {name}")),
        BookmarkChange::Delete => (StructureUnit::delete(StructureKind::Bookmark, &location, name),
            format!("\r\n기존 점 책갈피: {name}"), format!("\r\n점 책갈피 삭제: {name}")),
    };
    let mut text = ReviewTextBuilder::default();
    text.unit(unit).both(&location).sides(&before, &after);
    text.finish()
}

impl DeleteBookmarkReview {
    pub(crate) fn approve(self) -> ApprovedDeleteBookmarkReview {
        ApprovedDeleteBookmarkReview(self)
    }

    /// The deleted point bookmark, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        bookmark_text(self.0.point.at, BookmarkChange::Delete, &self.0.bookmark.name).units
    }
}

impl ApprovedDeleteBookmarkReview {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, at: TextPosition, bookmark: Option<&BodyBookmark>,
        format: DocumentFormat,
    ) -> Result<DocumentVersion, AgentEditError> {
        let Self(DeleteBookmarkReview(target)) = self;
        target.verify(editor, version, at, bookmark)?;
        preflight_document(editor, version, format, |copy, version| {
            let mut expected = copy.body_bookmarks(version).map_err(document_error)?;
            let index = expected.iter().position(|bookmark| *bookmark == target.bookmark)
                .ok_or(AgentEditError::ChangedContext)?;
            expected.remove(index);
            let updated = copy.delete_body_bookmark(version, target.bookmark.address).map_err(document_error)?;
            if updated == version || copy.body_bookmarks(updated).map_err(document_error)? != expected {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(updated)
        }, |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_bookmark_copy)?;
        editor.delete_body_bookmark(version, target.bookmark.address).map_err(document_error)
    }
}

fn verify_bookmark_copy(
    before: &Jueony, version: DocumentVersion, after: &Jueony, reopened: DocumentVersion,
) -> Result<(), AgentEditError> {
    verify_copy(before, version, after, reopened)?;
    let read_error = |_| AgentEditError::PreflightReadback;
    if before.body_bookmarks(version).map_err(read_error)? != after.body_bookmarks(reopened).map_err(read_error)? {
        return Err(AgentEditError::PreflightReadback);
    }
    Ok(())
}
