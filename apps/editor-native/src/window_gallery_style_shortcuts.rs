//! N013: binds every number declaration of a reviewed institution profile in one approval.
//!
//! The profile only names styles. A declaration is bound when exactly one stored
//! paragraph style of the current document has that name and the same portable
//! definition as the profile. One unresolved declaration leaves every number as it was.

use std::{fmt::Write as _, path::Path};

use jueony_editor_native::{
    user_style_shortcuts::{DeclaredShortcutStatus, ShortcutError, StyleChoice, UserStyleShortcuts, declared_slots},
    workspaces::{StyleGalleryPreview, WorkspaceStore},
};

/// Who approves binding the declared numbers: the user here (menu 1705), or the
/// gallery import review that listed them before the import (menu 1899).
#[derive(Clone, Copy, PartialEq, Eq)]
enum DeclaredApproval {
    Ask,
    Approved,
}

use super::{HWND, STYLE_PROFILE_ERROR, WindowState, user_style_error};

pub(super) const DECLARED_KEYS_TITLE: &str = "기관 프로필 번호 선언 확인";
pub(super) const DECLARED_KEYS_REVIEW_TITLE: &str = "기관 프로필 번호 선언 검토";
const DECLARED_KEYS_REJECTED: &str = "적용할 수 없는 번호 선언이 있어 배정을 바꾸지 않았습니다.";
const DECLARED_KEYS_CURRENT: &str = "프로필의 번호 선언이 이미 모두 적용되어 있습니다.";

fn declared_keys_error(error: ShortcutError) -> &'static str {
    match error {
        ShortcutError::ProfileChanged => "기관 프로필 또는 활성 업무가 변경되었습니다. 프로필을 다시 선택하세요.",
        ShortcutError::ProfileUnavailable => "기관 스타일 JSON의 형식, 파일 무결성 또는 업무 범위를 확인할 수 없습니다.",
        other => user_style_error(other),
    }
}

pub(super) fn declared_status_text(status: &DeclaredShortcutStatus) -> String {
    match status {
        DeclaredShortcutStatus::Ready(choice) =>
            format!("문서 스타일 [{}] {} · 프로필 정의와 일치", choice.id, choice.name),
        DeclaredShortcutStatus::DuplicateDeclaration => "프로필이 같은 스타일을 여러 번호에 선언함".into(),
        DeclaredShortcutStatus::ProfileDefinitionMissing => "프로필에 이 이름의 정의 없음".into(),
        DeclaredShortcutStatus::ProfileDefinitionAmbiguous => "프로필에서 참조하는 이름이 모호함".into(),
        DeclaredShortcutStatus::ProfileCharacterStyle => "프로필 참조가 글자 스타일임".into(),
        DeclaredShortcutStatus::ProfileDefinitionUnsupported => "프로필 정의가 가져오기 지원 범위 밖임".into(),
        DeclaredShortcutStatus::DocumentStyleMissing =>
            "문서에 이 이름의 문단 스타일 없음 · 먼저 기관 스타일을 가져오세요".into(),
        DeclaredShortcutStatus::DocumentStyleAmbiguous => "문서 스타일 이름이 모호함".into(),
        DeclaredShortcutStatus::ReservedStyle => "기본 스타일의 번호는 바꿀 수 없음".into(),
        DeclaredShortcutStatus::DefinitionUnverified => "문서 스타일의 전체 정의를 확인할 수 없음".into(),
        DeclaredShortcutStatus::DefinitionDiffers => "같은 이름 · 다른 정의 (서식, 영문 이름 또는 다음 스타일)".into(),
    }
}

fn slot_label(choice: Option<&StyleChoice>) -> String {
    choice.map_or_else(|| "기본 동작".to_owned(), |choice| format!("[{}] {}", choice.id, choice.name))
}

impl WindowState {
    pub(in crate::window) fn apply_gallery_style_shortcuts(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let Some(mut store) = self.user_style_workspace() else {
            return self.set_notice(hwnd, "번호 선언을 적용할 활성 업무를 확인하세요.");
        };
        self.file_prompt.set(true);
        let applied = self.choose_gallery_style_shortcuts(hwnd, &scope, &mut store);
        self.file_prompt.set(false);
        match applied {
            Ok(Some((keys, count))) => {
                self.user_style_shortcuts.replace(Some(keys));
                self.set_notice(hwnd, format!("기관 프로필의 번호 선언 {count}개를 현재 문서와 업무에 적용했습니다."));
            }
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    fn choose_gallery_style_shortcuts(
        &self, hwnd: HWND, scope: &crate::window::window_paragraph_tabs::FormattingTarget, store: &mut WorkspaceStore,
    ) -> Result<Option<(UserStyleShortcuts, usize)>, &'static str> {
        let stale = "문서 또는 활성 업무가 변경되었습니다.";
        let Some(path) = crate::file_dialog::open_style_gallery(hwnd)
            .map_err(|_| "기관 스타일 JSON 선택 창을 열 수 없습니다.")? else { return Ok(None) };
        if self.tsf_is_composing() || !self.formatting_target_matches(&self.preview.borrow(), scope) {
            return Err(stale);
        }
        let workspace_id = store.state().active_workspace().ok_or(stale)?;
        let review = store.preview_style_gallery(workspace_id.get(), &path)
            .map_err(|_| declared_keys_error(ShortcutError::ProfileUnavailable))?;
        if review.declared_shortcuts.is_empty() {
            return Err("이 기관 프로필에는 번호 선언이 없습니다.");
        }
        self.bind_declared_gallery_shortcuts(hwnd, scope, store, &review, &path, DeclaredApproval::Ask)
    }

    /// N013: after the gallery import (1899) the profile's number declarations are
    /// bound in one step. The import review listed them and its approval covers
    /// them. When any declaration does not resolve to exactly one stored paragraph
    /// style with the profile's definition, the reasons are listed and no number
    /// changes. A dirty document keeps the numbers in this session until the next
    /// save stores them with the saved content (`persist_session_user_style_shortcuts`).
    pub(super) fn bind_declared_after_gallery_import(
        &self, hwnd: HWND, store: &mut WorkspaceStore, review: &StyleGalleryPreview, path: &Path,
    ) {
        if review.declared_shortcuts.is_empty() || self.tsf_is_composing() {
            return;
        }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let bound = self.bind_declared_gallery_shortcuts(hwnd, &scope, store, review, path, DeclaredApproval::Approved);
        self.file_prompt.set(false);
        let added = match bound {
            Ok(Some((keys, count))) => {
                self.user_style_shortcuts.replace(Some(keys));
                format!("프로필의 번호 선언 {count}개를 배정했습니다.")
            }
            Ok(None) | Err(DECLARED_KEYS_CURRENT) => return,
            Err(message) => message.to_owned(),
        };
        let earlier = self.preview.borrow().notice().map(str::to_owned).unwrap_or_default();
        self.set_notice(hwnd, if earlier.is_empty() { added } else { format!("{earlier} {added}") });
    }

    /// Resolves, reviews and binds every number declaration of a reviewed profile.
    /// With `Ask` the user approves the listed changes here; with `Approved` the
    /// gallery import review already did.
    fn bind_declared_gallery_shortcuts(
        &self, hwnd: HWND, scope: &crate::window::window_paragraph_tabs::FormattingTarget, store: &mut WorkspaceStore,
        review: &StyleGalleryPreview, path: &Path, approval: DeclaredApproval,
    ) -> Result<Option<(UserStyleShortcuts, usize)>, &'static str> {
        use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_YESNO, MessageBoxW};
        use windows::core::PCWSTR;

        let stale = "문서 또는 활성 업무가 변경되었습니다.";
        let workspace_id = store.state().active_workspace().ok_or(stale)?;
        let (mut keys, before, declared, replaces_scope, document, saved_scope) = {
            let preview = self.preview.borrow();
            if !self.formatting_target_matches(&preview, scope) { return Err(stale) }
            let saved_scope = self.saved_user_style_scope(&preview, store, true)?;
            let restored = saved_scope.as_ref().map(|saved| saved.restore(&preview, store)).transpose()?.flatten();
            let current = self.user_style_shortcuts.borrow();
            let (keys, _, _, replaces_scope) = preview.user_style_configuration(
                if saved_scope.is_some() { restored.as_ref() } else { current.as_ref() }, store, 0,
            ).map_err(declared_keys_error)?;
            let declared = preview.review_gallery_style_shortcuts(store, review, path)
                .map_err(declared_keys_error)?;
            let document = preview.file_path().map_or_else(
                || "제목 없는 현재 문서".to_owned(), |path| path.display().to_string(),
            );
            let before = keys.saved_slots();
            (keys, before, declared, replaces_scope, document, saved_scope)
        };
        let ready: Vec<(u8, StyleChoice)> = declared.iter().filter_map(|entry| match &entry.status {
            DeclaredShortcutStatus::Ready(choice) => Some((entry.digit, choice.clone())),
            _ => None,
        }).collect();
        let profile = format!("기관 프로필: {} · {} ({})", review.organization, review.profile_name, review.profile_id);
        if ready.len() != declared.len() {
            let mut text = format!("{profile}\r\n원본 SHA-256: {}\r\n문서: {document}\r\n\r\n", review.source_sha256);
            for entry in &declared {
                let _ = write!(text, "Ctrl+{}: {}\r\n{}\r\n", entry.digit, entry.style_name,
                    declared_status_text(&entry.status));
            }
            let _ = write!(text, "\r\n{DECLARED_KEYS_REJECTED}\r\n선언한 번호는 모두 적용하거나 하나도 적용하지 않습니다.\r\n");
            crate::story_dialog::inspect_text(hwnd, DECLARED_KEYS_REVIEW_TITLE,
                "읽기 전용 · 번호 배정은 바뀌지 않았습니다.", &text)
                .map_err(|_| "번호 선언 검토 창을 열 수 없습니다.")?;
            return Err(DECLARED_KEYS_REJECTED);
        }
        let after = declared_slots(&before, &ready).map_err(declared_keys_error)?;
        if after == before {
            return Err(DECLARED_KEYS_CURRENT);
        }
        let workspace = store.state().workspace(workspace_id).ok_or(stale)?;
        let workspace = format!("{} (ID {})", workspace.name(), workspace.id().get());
        let mut changes = String::new();
        for (digit, (old, new)) in before.iter().zip(&after).enumerate() {
            if old != new {
                let _ = writeln!(changes, "Ctrl+{digit}: {} → {}", slot_label(old.as_ref()), slot_label(new.as_ref()));
            }
        }
        let reset = if replaces_scope { "이 창의 이전 세션 배정을 비웁니다.\n" } else { "" };
        let lifetime = if saved_scope.is_some() { "이 문서의 현재 저장본에 배정을 저장할까요?" } else { "이번 세션에 적용할까요?" };
        let unsaved = if self.preview.borrow().file_path().is_none() {
            "아직 저장하지 않은 문서라 HWP·HWPX 두 저장 형식의 정의가 모두 프로필과 같을 때만 일치로 봅니다.\n"
        } else { "" };
        let question = format!(
            "업무: {workspace}\n문서: {document}\n{profile}\n원본 SHA-256: {}\n대상: 현재 문서의 문단 스타일 · 프로필 정의와 대조함\n{unsaved}{changes}{reset}{lifetime}",
            review.source_sha256,
        );
        if approval == DeclaredApproval::Ask {
            let question: Vec<_> = question.encode_utf16().chain([0]).collect();
            let title: Vec<_> = DECLARED_KEYS_TITLE.encode_utf16().chain([0]).collect();
            if unsafe { MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), PCWSTR(title.as_ptr()), MB_YESNO | MB_DEFBUTTON2) } != IDYES {
                return Ok(None);
            }
        }
        let preview = self.preview.borrow();
        if self.tsf_is_composing() || !self.formatting_target_matches(&preview, scope) { return Err(stale) }
        let active = self.user_style_workspace().ok_or(stale)?;
        if active.directory() != store.directory() { return Err(stale) }
        // The profile is read again: bytes replaced or edited during the approval are refused,
        // and so is a document whose styles no longer resolve the way the user approved.
        let current = preview.review_gallery_style_shortcuts(store, review, path).map_err(declared_keys_error)?;
        if current != declared {
            return Err(declared_keys_error(ShortcutError::ProfileChanged));
        }
        preview.replace_declared_user_style_shortcuts(&mut keys, store, &before, &ready)
            .map_err(declared_keys_error)?;
        if let Some(saved) = saved_scope {
            let (bound, content) = preview.view_source().map_err(|_| STYLE_PROFILE_ERROR)?;
            if bound != saved.path || Some(content) != saved.content
                || store.state().active_workspace() != Some(saved.workspace)
            {
                return Err(stale);
            }
            saved.store.save_style_shortcuts(saved.snapshot.as_ref(), content, keys.saved_slots())
                .map_err(|_| STYLE_PROFILE_ERROR)?;
        }
        Ok(Some((keys, ready.len())))
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_gallery_style_shortcuts_test.rs"]
mod tests;
