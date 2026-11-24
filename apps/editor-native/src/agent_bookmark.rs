use super::{
    AgentEditCapture, AgentEditError, AgentReviewText, DocumentFormat, DocumentVersion, EditReceipt,
    Jueony, TextPosition, TextRange, document_error, preflight_document, verify_copy,
};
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
}

pub(crate) struct ApprovedBookmarkReview(BookmarkReview);

impl BookmarkTarget {
    pub(crate) fn capture(editor: &Jueony, version: DocumentVersion, at: TextPosition) -> Result<Self, AgentEditError> {
        let paragraph = editor.paragraph(version, at.paragraph).map_err(document_error)?;
        if at.byte >= paragraph.len() {
            return Err(AgentEditError::InvalidRange);
        }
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
        let bytes = editor.encode_document(self.version, format).map_err(document_error)?;
        let mut copy = super::open();
        let version = copy.open_document(&bytes).map_err(document_error)?;
        verify_copy(editor, self.version, &copy, version)?;
        let existing = copy.body_bookmarks(version).map_err(document_error)?;
        let name = (0..=existing.len()).map(|index| format!("Jueony Point Bookmark {index}"))
            .find(|name| !existing.iter().any(|bookmark| &bookmark.name == name))
            .expect("more candidate names than existing bookmarks");
        copy.add_body_bookmark(version, self.at, &name).map_err(document_error)?;
        Ok(())
    }

    pub(crate) fn propose(
        self, editor: &Jueony, version: DocumentVersion, at: TextPosition, calls: Vec<AddBookmarkCall>,
    ) -> Result<(BookmarkReview, AgentReviewText), String> {
        self.verify(editor, version, at).map_err(|error| error.to_string())?;
        let [AddBookmarkCall { slot: 0, name }] = calls.as_slice() else {
            return Err("본문 책갈피 슬롯 0에 이름 하나만 제안할 수 있습니다.".into());
        };
        if name.trim().is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
            return Err("책갈피 이름은 제어 문자 없이 1~100자로 입력하세요.".into());
        }
        let existing = editor.body_bookmarks(version).map_err(|error| document_error(error).to_string())?;
        if existing.iter().any(|bookmark| bookmark.name == *name) {
            return Err("이미 같은 이름의 책갈피가 있습니다.".into());
        }
        let location = format!("본문 · 구역 {} · 문단 {} · UTF-8 위치 {}", at.paragraph.section + 1,
            at.paragraph.index + 1, at.byte);
        let comparison = AgentReviewText {
            before: location.clone(),
            after: format!("{location}\r\n점 책갈피 추가: {name}"),
            changed: 1,
        };
        Ok((BookmarkReview { target: self, name: name.clone() }, comparison))
    }
}

impl BookmarkReview {
    pub(crate) fn approve(self) -> ApprovedBookmarkReview {
        ApprovedBookmarkReview(self)
    }
}

impl ApprovedBookmarkReview {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, at: TextPosition, format: DocumentFormat,
    ) -> Result<EditReceipt, AgentEditError> {
        let BookmarkReview { target, name } = self.0;
        target.verify(editor, version, at)?;
        preflight_document(editor, version, format, |copy, version| {
            let receipt = copy.add_body_bookmark(version, at, &name).map_err(document_error)?;
            let bookmarks = copy.body_bookmarks(receipt.version).map_err(document_error)?;
            if !bookmarks.iter().any(|bookmark| bookmark.address == receipt.address
                && bookmark.position == at && bookmark.name == name)
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(receipt.version)
        }, |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, version, after, reopened| {
            verify_copy(before, version, after, reopened)?;
            let read_error = |_| AgentEditError::PreflightReadback;
            if before.body_bookmarks(version).map_err(read_error)? != after.body_bookmarks(reopened).map_err(read_error)? {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        let receipt = editor.add_body_bookmark(version, at, &name).map_err(document_error)?;
        Ok(EditReceipt { version: receipt.version, caret: at })
    }
}
