use std::time::Instant;
use jueony_editor_native::view_preferences::AutoRecoverySchedule;

use crate::auto_recovery::{AutoRecovery, RecoveryUpdate};
use crate::document_tabs::{DocumentTab, DocumentTabId, DocumentTabsError, MAX_LABEL_UNITS};
use crate::page::View;
use crate::preview::Preview;

use super::{DocumentViewBinding, RECOVERY_FAILED};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum TabProtection {
    #[default]
    Unprotected,
    ReadOnly,
    Unavailable,
}

impl TabProtection {
    pub(super) fn label(self) -> Option<&'static str> {
        match self {
            Self::Unprotected => None,
            Self::ReadOnly => Some("읽기 전용"),
            Self::Unavailable => Some("보호 상태 확인 불가"),
        }
    }
}

pub(super) struct TabDocument {
    pub(super) preview: Preview,
    pub(super) view: View,
    pub(super) recovery: Option<AutoRecovery>,
    pub(super) document_view: Option<DocumentViewBinding>,
}

pub(super) struct DocumentTabSession {
    entries: Vec<DocumentTab>,
    active: DocumentTabId,
    next: u64,
    parked: Vec<(DocumentTabId, TabDocument)>,
}

impl DocumentTabSession {
    pub(super) fn new(preview: &Preview) -> Self {
        let active = DocumentTabId::new(1).unwrap();
        Self {
            entries: vec![DocumentTab { id: active, label: tab_label(preview, active) }],
            active,
            next: 2,
            parked: Vec::new(),
        }
    }

    pub(super) fn active(&self) -> DocumentTabId { self.active }

    pub(super) fn entries(&self) -> &[DocumentTab] { &self.entries }

    pub(super) fn neighbor(&self, backwards: bool) -> Option<DocumentTabId> {
        let index = self.entries.iter().position(|entry| entry.id == self.active)?;
        let len = self.entries.len();
        let target = if backwards { (index + len - 1) % len } else { (index + 1) % len };
        (target != index).then_some(self.entries[target].id)
    }

    pub(super) fn refresh_labels(
        &mut self,
        preview: &Preview,
        protected: impl Fn(&Preview) -> TabProtection,
        present: impl FnOnce(&[DocumentTab], DocumentTabId) -> Result<(), DocumentTabsError>,
    ) -> Result<bool, DocumentTabsError> {
        let mut entries = self.entries.clone();
        for entry in &mut entries {
            let document = if entry.id == self.active { preview } else {
                self.parked_preview(entry.id).ok_or(DocumentTabsError::UnknownSelection)?
            };
            entry.label = tab_label_with_protection(document, entry.id, protected(document));
        }
        if entries == self.entries {
            return Ok(false);
        }
        present(&entries, self.active)?;
        self.entries = entries;
        Ok(true)
    }

    // Update the session only after the adapter accepts the new selection or list.
    pub(super) fn open(
        &mut self,
        document: TabDocument,
        present: impl FnOnce(&[DocumentTab], DocumentTabId) -> Result<(), DocumentTabsError>,
        exchange: impl FnOnce(TabDocument) -> TabDocument,
    ) -> Result<(), DocumentTabsError> {
        let id = DocumentTabId::new(self.next).ok_or(DocumentTabsError::TooManyTabs)?;
        let mut entries = self.entries.clone();
        entries.push(DocumentTab { id, label: tab_label(&document.preview, id) });
        present(&entries, id)?;
        self.park_active(exchange(document));
        self.entries = entries;
        self.active = id;
        self.next = self.next.checked_add(1).unwrap_or(0);
        Ok(())
    }

    pub(super) fn activate(
        &mut self,
        id: DocumentTabId,
        present: impl FnOnce(DocumentTabId) -> Result<(), DocumentTabsError>,
        exchange: impl FnOnce(TabDocument) -> TabDocument,
    ) -> Result<(), DocumentTabsError> {
        let index = self.parked_index(id)?;
        present(id)?;
        let (_, document) = self.parked.swap_remove(index);
        self.park_active(exchange(document));
        self.active = id;
        Ok(())
    }

    /// Captures the tab that a multi-tab close will ask the user to confirm.
    pub(super) fn close_target(&self) -> Option<DocumentTabId> {
        (self.entries.len() > 1).then_some(self.active)
    }

    pub(super) fn close_active(
        &mut self,
        target: DocumentTabId,
        present: impl FnOnce(&[DocumentTab], DocumentTabId) -> Result<(), DocumentTabsError>,
        exchange: impl FnOnce(TabDocument) -> TabDocument,
    ) -> Result<(), DocumentTabsError> {
        if self.close_target() != Some(target) {
            return Err(DocumentTabsError::UnknownSelection);
        }
        let position = self.active_index()?;
        let mut entries = self.entries.clone();
        entries.remove(position);
        let neighbor = entries.get(position).or_else(|| entries.last())
            .ok_or(DocumentTabsError::UnknownSelection)?.id;
        let next = self.parked_index(neighbor)?;
        present(&entries, neighbor)?;
        let (_, document) = self.parked.swap_remove(next);
        exchange(document).preview.cancel_pending_input();
        self.entries = entries;
        self.active = neighbor;
        Ok(())
    }

    pub(super) fn dirty_tabs(&self, active: &Preview) -> Vec<DocumentTabId> {
        let mut dirty = Vec::new();
        if active.has_unsaved_changes() {
            dirty.push(self.active);
        }
        dirty.extend(self.parked.iter().filter(|(_, tab)| tab.preview.has_unsaved_changes()).map(|(id, _)| *id));
        dirty
    }

    pub(super) fn poll_parked_recovery(&mut self, now: Instant, schedule: AutoRecoverySchedule) {
        for (_, tab) in &mut self.parked {
            if let Some(recovery) = tab.recovery.as_mut() {
                let preview = &mut tab.preview;
                let state = recovery.poll_with_schedule(now, preview.dirty_version(), schedule, |version| preview.recovery_snapshot(version));
                if state == RecoveryUpdate::Failed {
                    preview.show_notice(RECOVERY_FAILED);
                } else if let RecoveryUpdate::OutOfScope(error) = state {
                    preview.show_notice(RecoveryUpdate::scope_notice(error));
                }
            }
        }
    }

    fn active_index(&self) -> Result<usize, DocumentTabsError> {
        self.entries.iter().position(|entry| entry.id == self.active).ok_or(DocumentTabsError::UnknownSelection)
    }

    pub(super) fn parked_document_mut(&mut self, id: DocumentTabId) -> Option<&mut TabDocument> {
        self.parked.iter_mut().find(|(parked, _)| *parked == id).map(|(_, document)| document)
    }

    pub(super) fn parked_preview(&self, id: DocumentTabId) -> Option<&Preview> {
        self.parked.iter().find(|(key, _)| *key == id).map(|(_, tab)| &tab.preview)
    }

    pub(super) fn parked_document(&self, id: DocumentTabId) -> Option<&TabDocument> {
        self.parked.iter().find(|(key, _)| *key == id).map(|(_, tab)| tab)
    }

    fn parked_index(&self, id: DocumentTabId) -> Result<usize, DocumentTabsError> {
        self.parked.iter().position(|(parked, _)| *parked == id).ok_or(DocumentTabsError::UnknownSelection)
    }

    fn park_active(&mut self, mut document: TabDocument) {
        document.preview.cancel_pending_input();
        self.parked.push((self.active, document));
    }
}

fn tab_label(preview: &Preview, id: DocumentTabId) -> String {
    tab_label_with_protection(preview, id, TabProtection::Unprotected)
}

fn tab_label_with_protection(preview: &Preview, id: DocumentTabId, protection: TabProtection) -> String {
    if let Some(label) = preview.screen_label() {
        return label.to_owned();
    }
    let (name, prefix) = if let Some(name) = preview.linked_original_name() {
        (std::borrow::Cow::Borrowed(name), "[참고 원본 · 읽기 전용] ".to_owned())
    } else {
        let Some(name) = preview.file_path().and_then(|path| path.file_name()) else {
            return format!("빈 문서 {}", id.get());
        };
        (name.to_string_lossy(), protection.label().map_or_else(String::new, |label| format!("[{label}] ")))
    };
    let mut remaining = MAX_LABEL_UNITS;
    prefix.chars().chain(name.chars()).take_while(|character| {
        let needed = character.len_utf16();
        if remaining < needed { return false }
        remaining -= needed;
        true
    }).map(|character| if character.is_control() { ' ' } else { character }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_tab_projection_leaves_the_session_and_documents_unchanged() {
        let new_document = || TabDocument {
            preview: Preview::new().unwrap(),
            view: View::from_preference(jueony_editor_native::view_preferences::ViewPreferences::FitPage),
            recovery: None,
            document_view: None,
        };
        let mut active = new_document();
        let mut session = DocumentTabSession::new(&active.preview);
        let first = session.active();
        let rejected = session.open(
            new_document(),
            |_, _| Err(DocumentTabsError::Unavailable),
            |_| panic!("must preserve the active document on failed insertion"),
        );
        assert!(rejected.is_err());
        assert_eq!(session.active(), first);
        assert_eq!(session.entries().len(), 1);

        session.open(new_document(), |_, _| Ok(()), |target| std::mem::replace(&mut active, target)).unwrap();
        let second = session.active();
        assert_eq!(second.get(), first.get() + 1);
        assert_eq!(session.close_target(), Some(second));
        assert_eq!(session.neighbor(false), Some(first));
        assert!(session.activate(
            first, |_| Err(DocumentTabsError::Unavailable),
            |_| panic!("must preserve the parked document on failed selection"),
        ).is_err());
        assert!(session.close_active(
            second,
            |_, _| Err(DocumentTabsError::Unavailable),
            |_| panic!("must preserve both documents on failed removal"),
        ).is_err());
        assert_eq!(session.entries().len(), 2);
        assert_eq!(session.active(), second);
        session.activate(first, |_| Ok(()), |target| std::mem::replace(&mut active, target)).unwrap();
        assert_eq!(session.active(), first);
        assert!(matches!(session.close_active(
            second,
            |_, _| panic!("must not project a stale close"),
            |_| panic!("must not replace the new active document"),
        ), Err(DocumentTabsError::UnknownSelection)));
        assert_eq!(session.entries().len(), 2);
        assert_eq!(session.active(), first);
        session.close_active(first, |_, _| Ok(()), |target| std::mem::replace(&mut active, target)).unwrap();
        assert_eq!(session.active(), second);
        assert_eq!(session.close_target(), None);
    }
}
