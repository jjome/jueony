use super::{body_order, document_page, DocumentError, DocumentVersion, Preview};
use jueony_editor_native::bookmark_editing::BodyBookmark;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BookmarkNavigation {
    Adjacent { forward: bool },
    History { forward: bool },
    Named,
}

#[derive(Default)]
pub(super) struct BookmarkHistory {
    version: Option<DocumentVersion>,
    visits: Vec<BodyBookmark>,
    index: usize,
}

impl BookmarkHistory {
    fn record(&mut self, version: DocumentVersion, bookmark: BodyBookmark) {
        if self.version != Some(version) {
            *self = Self { version: Some(version), ..Self::default() };
        }
        if self.visits.get(self.index) == Some(&bookmark) {
            return;
        }
        self.visits.truncate(self.index + 1);
        if self.visits.len() == 200 {
            self.visits.remove(0);
        }
        self.visits.push(bookmark);
        self.index = self.visits.len() - 1;
    }
}

impl Preview {
    pub(crate) fn bookmark_navigation_owner(&self) -> (Arc<()>, DocumentVersion) {
        (self.formatting_owner.clone(), self.version)
    }

    pub(super) fn verify_bookmark_owner(&self, owner: &(Arc<()>, DocumentVersion)) -> Result<(), DocumentError> {
        if !Arc::ptr_eq(&owner.0, &self.formatting_owner) || owner.1 != self.version {
            return Err(DocumentError::StaleVersion);
        }
        Ok(())
    }

    pub(crate) fn navigate_to_named_bookmark(
        &mut self, owner: (Arc<()>, DocumentVersion), name: &str,
    ) -> Result<bool, DocumentError> {
        self.verify_bookmark_owner(&owner)?;
        self.body_insertion()?;
        let bookmarks = self.editor.body_bookmarks(self.version)?;
        let Some(target) = bookmarks.iter().find(|bookmark| bookmark.name == name) else {
            return Ok(false);
        };
        self.visit_bookmark(&bookmarks, target)?;
        Ok(true)
    }

    pub(crate) fn navigate_bookmarks(&mut self, forward: bool, history: bool) -> Result<bool, DocumentError> {
        let (_, caret) = self.body_insertion()?;
        let bookmarks = self.editor.body_bookmarks(self.version)?;
        if history {
            let trail = &self.bookmark_history;
            if trail.version != Some(self.version) {
                return Ok(false);
            }
            let index = if forward { trail.index.checked_add(1) } else { trail.index.checked_sub(1) };
            let Some((index, target)) = index.and_then(|i| trail.visits.get(i).cloned().map(|target| (i, target))) else {
                return Ok(false);
            };
            self.go_to_bookmark(&bookmarks, &target)?;
            self.bookmark_history.index = index;
            return Ok(true);
        }
        let origin = body_order(caret);
        let key = |bookmark: &&BodyBookmark| body_order(bookmark.position);
        let target = if forward {
            bookmarks.iter().filter(|bookmark| key(bookmark) > origin).min_by_key(key)
        } else {
            bookmarks.iter().filter(|bookmark| key(bookmark) < origin).max_by_key(key)
        };
        let Some(target) = target else { return Ok(false) };
        self.visit_bookmark(&bookmarks, target)?;
        Ok(true)
    }

    fn visit_bookmark(&mut self, bookmarks: &[BodyBookmark], target: &BodyBookmark) -> Result<(), DocumentError> {
        self.go_to_bookmark(bookmarks, target)?;
        self.bookmark_history.record(self.version, target.clone());
        Ok(())
    }

    fn go_to_bookmark(&mut self, bookmarks: &[BodyBookmark], target: &BodyBookmark) -> Result<(), DocumentError> {
        let mut matches = bookmarks.iter().filter(|bookmark| bookmark.name == target.name || bookmark.position == target.position);
        if matches.next() != Some(target) || matches.next().is_some() {
            return Err(DocumentError::Unsupported);
        }
        let caret = target.position;
        let index = self.editor.caret_rect(self.version, caret)?.page_index;
        let page = document_page(&self.editor, self.version, index)?;
        self.set_pointer_selection(caret, caret).ok_or(DocumentError::InvalidRange)?;
        self.page = Some(page);
        Ok(())
    }
}
