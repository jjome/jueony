//! N013 Agent: the window side of a user style number key reassignment.
//!
//! The keys are read here as the number dialog starts from them: the record saved with a clean
//! saved document, otherwise this session's keys. The reviewed changes are applied to a copy of
//! those keys before the review is shown, applied to the keys once after approval only if they
//! still are what was reviewed, and stored with the saved document as the number dialog stores
//! them. Number keys are not document edits, so the document's Undo does not reach them; the menu
//! "AI 스타일 번호키 재할당 되돌리기" applies the reverse changes once, by the same checks.

use std::cell::RefCell;

use jueony_editor_native::user_style_shortcuts::{AssignmentChange, StyleChoice, UserStyleShortcuts};
use jueony_editor_native::workspaces::WorkspaceStore;

use super::{HWND, STYLE_PROFILE_ERROR, SavedStyleScope, WindowState, user_style_error};
use crate::agent_review::style_shortcut::{Slots, StyleShortcutReview, StyleShortcutState};

const STALE: &str = "문서 또는 활성 업무가 변경되었습니다.";
const CHANGED: &str = "검토한 뒤 번호 배정이 바뀌어 적용하지 않았습니다. 다시 요청하세요.";
/// The menu that reverses an approved reassignment, as its notices name it.
pub(in crate::window) const STYLE_SHORTCUT_UNDO_LABEL: &str = "AI 스타일 번호키 재할당 되돌리기";

thread_local! {
    /// The last approved reassignment of each window (its state's address), which the undo menu
    /// reverses once.
    static APPLIED: RefCell<Vec<(usize, StyleShortcutReview)>> = const { RefCell::new(Vec::new()) };
}

impl WindowState {
    /// The keys of this document and workspace as the number dialog starts from them, the styles
    /// they may name, and the saved record they belong to.
    fn agent_style_shortcuts(
        &self, preview: &crate::preview::Preview, store: &mut WorkspaceStore,
    ) -> Result<(UserStyleShortcuts, Vec<StyleChoice>, Option<SavedStyleScope>), &'static str> {
        let saved = self.saved_user_style_scope(preview, store, true)?;
        let restored = saved.as_ref().map(|saved| saved.restore(preview, store)).transpose()?.flatten();
        let current = self.user_style_shortcuts.borrow();
        let base = if saved.is_some() { restored.as_ref() } else { current.as_ref() };
        let (keys, _, choices, _) = preview.user_style_configuration(base, store, 0).map_err(user_style_error)?;
        Ok((keys, choices, saved))
    }

    /// What a reassignment request reads locally: the current keys and the styles they may name.
    pub(in crate::window) fn agent_style_shortcut_state(&self) -> Result<StyleShortcutState, &'static str> {
        let mut store = self.user_style_workspace().ok_or("번호를 배정할 활성 업무를 확인하세요.")?;
        let preview = self.preview.try_borrow().map_err(|_| STALE)?;
        let (keys, choices, _) = self.agent_style_shortcuts(&preview, &mut store)?;
        Ok(StyleShortcutState { slots: keys.saved_slots(), choices })
    }

    /// The review copy: the reviewed changes, applied to a copy of the keys that is neither
    /// installed nor saved, must give the reviewed keys.
    pub(in crate::window) fn preflight_agent_style_shortcut(&self, review: &StyleShortcutReview) -> Result<(), &'static str> {
        self.replace_agent_style_shortcuts(review.before(), review.changes(), review.after(), false)
    }

    /// Applies `changes` only if the keys still are `expected` and checks they give `after`.
    /// When `publish`, stores them with the saved document as the number dialog does and installs
    /// them in this window.
    fn replace_agent_style_shortcuts(
        &self, expected: &Slots, changes: Vec<AssignmentChange>, after: &Slots, publish: bool,
    ) -> Result<(), &'static str> {
        let mut store = self.user_style_workspace().ok_or(STALE)?;
        let keys = {
            let preview = self.preview.try_borrow().map_err(|_| STALE)?;
            let (mut keys, _, saved) = self.agent_style_shortcuts(&preview, &mut store)?;
            if keys.saved_slots() != *expected {
                return Err(CHANGED);
            }
            for change in changes {
                preview.replace_user_style_shortcut(&mut keys, &mut store, change).map_err(user_style_error)?;
            }
            if keys.saved_slots() != *after {
                return Err(CHANGED);
            }
            if !publish {
                return Ok(());
            }
            if let Some(saved) = saved {
                let (path, content) = preview.view_source().map_err(|_| STYLE_PROFILE_ERROR)?;
                if path != saved.path || Some(content) != saved.content
                    || store.state().active_workspace() != Some(saved.workspace)
                {
                    return Err(STALE);
                }
                saved.store.save_style_shortcuts(saved.snapshot.as_ref(), content, keys.saved_slots())
                    .map_err(|_| STYLE_PROFILE_ERROR)?;
            }
            keys
        };
        self.user_style_shortcuts.replace(Some(keys));
        Ok(())
    }

    /// The tab and revision the reassignment was reviewed for are still the active ones.
    fn agent_style_shortcut_current(&self, review: &StyleShortcutReview) -> bool {
        self.active_document_tab().map(|tab| tab.get()) == Some(review.tab())
            && self.preview.try_borrow().is_ok_and(|preview| preview.is_current_version(review.version()))
    }

    /// The approved reassignment, once, after the tab, revision and keys are rechecked.
    pub(in crate::window) fn apply_agent_style_shortcut(&self, hwnd: HWND, review: StyleShortcutReview) {
        if !self.agent_style_shortcut_current(&review) {
            return self.set_notice(hwnd, "검토한 문서나 탭이 바뀌어 번호 배정을 바꾸지 않았습니다.");
        }
        match self.replace_agent_style_shortcuts(review.before(), review.changes(), review.after(), true) {
            Ok(()) => {
                let notice = format!(
                    "AI 번호 배정을 적용했습니다. {} · 「{STYLE_SHORTCUT_UNDO_LABEL}」로 되돌릴 수 있습니다.", review.summary(),
                );
                let owner = self as *const Self as usize;
                APPLIED.with_borrow_mut(|applied| {
                    applied.retain(|(other, _)| *other != owner);
                    applied.push((owner, review));
                });
                self.set_notice(hwnd, notice);
            }
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    /// Menu entry: reverses this window's last approved reassignment once, if the keys, the tab
    /// and the revision are still what it left.
    pub(in crate::window) fn undo_agent_style_shortcut(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        let owner = self as *const Self as usize;
        let review = APPLIED.with_borrow_mut(|applied| {
            let index = applied.iter().position(|(other, _)| *other == owner)?;
            Some(applied.swap_remove(index).1)
        });
        let Some(review) = review else {
            return self.set_notice(hwnd, "되돌릴 AI 번호 배정이 없습니다.");
        };
        if !self.agent_style_shortcut_current(&review) {
            return self.set_notice(hwnd, "번호를 배정한 문서나 탭이 바뀌어 되돌리지 않았습니다.");
        }
        match self.replace_agent_style_shortcuts(review.after(), review.reverse_changes(), review.before(), true) {
            Ok(()) => self.set_notice(hwnd, "AI 번호 배정을 되돌렸습니다."),
            Err(message) => self.set_notice(hwnd, message),
        }
    }
}
